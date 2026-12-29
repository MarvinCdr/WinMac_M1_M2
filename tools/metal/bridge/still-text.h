// WINMAC_METALFX_FG_DUCK_TEXT=1 (off unless set): letters, the map and other things that stand still on screen stay whole in
// the frames MetalDuck makes (fg-duck.h). This title's HUD is part of its picture, so the made frames move it with the world.
// Once for each real frame a mask of what stood still while the world under it moved is made; then each made frame is
// repaired: the letters come from the real frame, and a pixel that took its colour from a letter takes it from the other one.
// The passes are Silvex's still-text.h (engine 1.3-20, the count over three real frames from 1.3-29; GPL-3.0). Included by mtl4-fx.h; its caller holds submit_lock.
static NSString *const STILL_TEXT = @
    "#include <metal_stdlib>\n"
    "using namespace metal;\n"
    "struct Part { float2 scale; float t; };\n"
    "constexpr sampler ps(filter::nearest, address::clamp_to_edge);\n"
    "constexpr sampler ls(filter::linear, address::clamp_to_edge);\n"
    "kernel void still_mask(texture2d<float> a [[texture(0)]], texture2d<float> b [[texture(1)]], texture2d<float> motion [[texture(2)]],\n"
    "    texture2d<float, access::write> out [[texture(3)]], texture2d<float> was [[texture(4)]], constant Part &m [[buffer(0)]], uint2 at [[thread_position_in_grid]]) {\n"
    "    int2 size(b.get_width(), b.get_height());\n"
    "    float2 moved = motion.sample(ps, (float2(at) + 0.5f) / float2(size)).rg * m.scale * float2(size);\n"
    // Two frames are not enough to tell: a dark door that passes is the same black in both by chance, and pieces of it stayed
    // behind as black blocks. So a pixel has to stand still in three real frames, and `was` counts them. While nothing moves
    // there is nothing to tell, and what is known stays.
    "    half3 here = abs(half3(b.read(at).rgb) - half3(a.read(at).rgb));\n"
    "    bool same = max3(here.r, here.g, here.b) < 0.03h;\n"
    "    float still = same ? was.read(at).r : 0;\n"
    "    if (same && dot(moved, moved) > 2) {\n"
    // Standing still explains the 3 x 3 around it, and moving with the world does not. Dark walls and slow turns look nearly
    // the same in both frames, and were taken for text while only the first was asked: patches of them stood still.
    "        float2 to = (float2(at) + 0.5f) / float2(size) + motion.sample(ps, (float2(at) + 0.5f) / float2(size)).rg * m.scale;\n"
    "        half stays = 0, moves = 0;\n"
    "        for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {\n"
    "            uint2 p = uint2(clamp(int2(at) + int2(x, y), 0, size - 1));\n"
    "            half3 c = half3(b.read(p).rgb), d = abs(c - half3(a.read(p).rgb));\n"
    "            half3 e = abs(c - half3(a.sample(ls, to + float2(x, y) / float2(size)).rgb));\n"
    "            half own = x == 0 && y == 0 ? 3 : 1;\n"
    "            stays += own * max3(d.r, d.g, d.b); moves += own * max3(e.r, e.g, e.b);\n"
    "        }\n"
    "        if (moves > 0.6h && moves > 3 * stays) still = min(still + 0.34f, 1.0f);\n"
    "        else if (stays > moves) still = 0;\n"
    "    }\n"
    "    out.write(still, at);\n"
    "}\n"
    // The inside of a letter can look the same under both. It counts when it stands still and such a pixel is close by.
    "inline bool text_at(float2 uv, texture2d<float> a, texture2d<float> b, texture2d<float> mask) {\n"
    "    float2 px = 1 / float2(mask.get_width(), mask.get_height());\n"
    "    float near = mask.sample(ps, uv).r;\n"
    "    for (int i = 0; i < 4; i++) near = max(near, mask.sample(ps, uv + px * float2(i & 1 ? 2 : -2, i & 2 ? 2 : -2)).r);\n"
    "    for (int i = 0; i < 4; i++) near = max(near, mask.sample(ps, uv + px * float2(i < 2 ? (i ? 6 : -6) : 0, i < 2 ? 0 : (i == 2 ? 6 : -6))).r);\n"
    "    if (near < 0.9f) return false;\n"
    "    float3 d = abs(b.sample(ps, uv).rgb - a.sample(ps, uv).rgb);\n"
    "    return max3(d.r, d.g, d.b) < 0.03f;\n"
    "}\n"
    "kernel void still_keep(texture2d<float> a [[texture(0)]], texture2d<float> b [[texture(1)]], texture2d<float> motion [[texture(2)]],\n"
    "    texture2d<float> mask [[texture(3)]], texture2d<float, access::write> out [[texture(4)]], constant Part &m [[buffer(0)]],\n"
    "    uint2 at [[thread_position_in_grid]]) {\n"
    "    float2 p = (float2(at) + 0.5f) / float2(out.get_width(), out.get_height());\n"
    "    if (text_at(p, a, b, mask)) { out.write(b.read(at), at); return; }\n"
    "    float2 d = motion.sample(ps, p).rg * m.scale, q = p - (1 - m.t) * d;\n"
    "    d = motion.sample(ps, q).rg * m.scale; q = p - (1 - m.t) * d;\n"
    "    bool tb = text_at(q, a, b, mask), ta = text_at(q + d, a, b, mask);\n"
    "    if (!ta && !tb) return;\n"
    "    if (ta && tb) out.write(mix(a.read(at), b.read(at), m.t), at);\n"
    "    else out.write(ta ? b.sample(ls, q) : a.sample(ls, q + d), at);\n"
    "}\n";

struct still_part { float scale[2], t, pad; };
static id<MTLComputePipelineState> still_pso[2];
static id<MTLTexture> still_mask_tex[2];    // by turns: this real frame's mask, and the one before's
static u64 still_w[2], still_h[2], still_fmt[2], still_usage[2];
static int still_now;

static BOOL still_text_on(void)
{
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        const char *e = getenv("WINMAC_METALFX_FG_DUCK_TEXT");
        if (!e || strcmp(e, "1")) return;
        NSError *err = nil;
        id<MTLLibrary> lib = [device newLibraryWithSource:STILL_TEXT options:nil error:&err];
        id<MTLComputePipelineState> one = lib ? [device newComputePipelineStateWithFunction:[lib newFunctionWithName:@"still_mask"] error:&err] : nil;
        id<MTLComputePipelineState> two = one ? [device newComputePipelineStateWithFunction:[lib newFunctionWithName:@"still_keep"] error:&err] : nil;
        if (!two) { fprintf(stderr, "winmac_metal: WINMAC_METALFX_FG_DUCK_TEXT is off: %s\n", err.localizedDescription.UTF8String ?: "?"); return; }
        still_pso[0] = one; still_pso[1] = two;
        fprintf(stderr, "winmac_metal: text and map stay whole in MetalDuck's frames (WINMAC_METALFX_FG_DUCK_TEXT)\n");
    });
    return still_pso[1] != nil;
}

// The mask's texture: before the command buffer's residency is settled. NO: nothing to repair with.
static BOOL still_text_ready(NSUInteger w, NSUInteger h, NSMutableArray *retain)
{
    if (!still_text_on()) return NO;
    for (int i = 0; i < 2; i++)
        if (!mfx_ensure_private_tex(&still_mask_tex[i], &still_w[i], &still_h[i], &still_fmt[i], &still_usage[i], w, h, MTLPixelFormatR8Unorm,
                                    MTLTextureUsageShaderRead | MTLTextureUsageShaderWrite, retain)) return NO;
    return YES;
}

// After fg_duck_encode_mtl4, in the same command buffer.
static void still_text_mtl4(id<MTL4CommandBuffer> cb, id<MTL4ArgumentTable> at, id<MTLBuffer> ubuf, size_t *used, id<MTLTexture> older,
    id<MTLTexture> newer, id<MTLTexture> mv, const __strong id<MTLTexture> *made, const double *when, int n, float sx, float sy, NSMutableArray *retain) API_AVAILABLE(macos(26.0))
{
    if (!mv || !isfinite(sx) || !isfinite(sy)) return;
    uint64_t part[FG_MADE_MAX];
    for (int i = 0; i < n; i++) {
        struct still_part p = { { sx / (float)mv.width, sy / (float)mv.height }, (float)when[i], 0 };
        if (!(part[i] = mtl4_pres_push(ubuf, used, &p, sizeof p, retain, NULL))) return;
    }
    id<MTL4ComputeCommandEncoder> ce = fg_mvfg_begin(cb);
    if (!ce) return;
    [ce setArgumentTable:at];
    id<MTLTexture> t[5] = { older, newer, mv, still_mask_tex[still_now], still_mask_tex[!still_now] };
    for (NSUInteger i = 0; i < 5; i++) [at setTexture:t[i].gpuResourceID atIndex:i];
    for (int i = -1; i < n; i++) {
        [ce setComputePipelineState:still_pso[i >= 0]];
        if (i >= 0) [at setTexture:made[i].gpuResourceID atIndex:4];
        [at setAddress:part[i < 0 ? 0 : i] atIndex:0];
        [ce dispatchThreads:MTLSizeMake(newer.width, newer.height, 1) threadsPerThreadgroup:MTLSizeMake(16, 8, 1)];
        if (i < 0) fg_duck_bar(ce);
    }
    fg_mvfg_end(ce);
    still_now = !still_now;
    if (retain) { [retain addObject:t[3]]; [retain addObject:t[4]]; [retain addObject:mv]; }
}
