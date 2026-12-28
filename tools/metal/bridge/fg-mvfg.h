// Local (m2pro). WINMAC_FG_ENGINE picks who makes the frame between two real ones on the Metal 4 presenter:
//   unset or metalfx: WinMac's own (MetalFX frame interpolation, with its clean-up and guards);
//   mvfg: ZverDVD's generator (fg-mvfg-source.h): the newer frame's texels carried to the middle by the title's motion
//         vectors and depth, gaps filled from a motion pyramid, each pixel taken from the frame(s) that see it;
//   duck: MetalDuck's passes (fg-duck.h): motion from the pictures (or the game), splatting, artifact guard.
// Included by mtl4-fx.h; its caller holds submit_lock. The frame is made into MetalFX's output texture, so pacing,
// HUD handling and presenting stay WinMac's. Where it cannot run (first frame, a reset, pipelines still building, a
// picture format it does not take) MetalFX makes that frame, as before.
// Sub-switches: WINMAC_METALFX_FG_ZVD_EDGE=1|2 (ZverDVD's VICTORY_FRAMEGEN_EDGE: a shadow's edge that moves with the camera),
// WINMAC_METALFX_FG_ZVD_RIM=1 (VICTORY_FRAMEGEN_RIM: no thin line along the picture's sides when driving ahead).
#include "fg-mvfg-source.h"

static int fg_engine(void)
{
    static int e = -1;
    if (e < 0) {
        const char *v = getenv("WINMAC_FG_ENGINE");
        e = v && !strcmp(v, "mvfg") ? 1 : v && !strcmp(v, "duck") ? 2 : 0;
        if (e) fprintf(stderr, "winmac_metal: frame generator: %s (WINMAC_FG_ENGINE=%s)\n", e == 1 ? "ZverDVD mvfg" : "MetalDuck", v);
    }
    return e;
}

struct fg_mvfg_k { uint32_t rsz[2], rsz_a[2], osz[2]; float vscale[2], vscale_a[2], t; uint32_t level, flags; float nearp, farp; uint32_t pad; };
static id<MTLComputePipelineState> fg_mvfg_pipe[7];
static atomic_int fg_mvfg_state; // 0 not asked for, 1 building, 2 built, 3 failed
static id<MTLTexture> fg_mvfg_da, fg_mvfg_ma, fg_mvfg_dil, fg_mvfg_lvl;
static u64 fg_mvfg_da_w, fg_mvfg_da_h, fg_mvfg_da_f, fg_mvfg_da_u, fg_mvfg_ma_w, fg_mvfg_ma_h, fg_mvfg_ma_f, fg_mvfg_ma_u;
static u64 fg_mvfg_dil_w, fg_mvfg_dil_h, fg_mvfg_dil_f, fg_mvfg_dil_u, fg_mvfg_lvl_w, fg_mvfg_lvl_h, fg_mvfg_lvl_f, fg_mvfg_lvl_u;
static id<MTLBuffer> fg_mvfg_keys;
static float fg_mvfg_sa[2];
static BOOL fg_mvfg_have_a;
static _Atomic u64 fg_mvfg_made, fg_mvfg_fallback;

// Built on another thread the first time they are asked for: built inline they held the presenter for seconds.
static BOOL fg_mvfg_ready(void)
{
    int none = 0;
    if (atomic_compare_exchange_strong(&fg_mvfg_state, &none, 1))
        dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
            NSError *e = nil;
            u64 start = now_ns();
            id<MTLLibrary> l = [device newLibraryWithSource:[NSString stringWithUTF8String:fg_mvfg_source] options:nil error:&e];
            static NSString *const names[7] = {@"mvfg_prep", @"mvfg_keys", @"mvfg_scatter", @"mvfg_tiled", @"mvfg_resolve_sdr", @"mvfg_resolve", @"mvfg_resolve_sdr_edge"};
            BOOL ok = l != nil;
            for (int i = 0; i < 7 && ok; i++) {
                id<MTLFunction> f = [l newFunctionWithName:names[i]];
                fg_mvfg_pipe[i] = f ? [device newComputePipelineStateWithFunction:f error:&e] : nil;
                ok = fg_mvfg_pipe[i] != nil;
            }
            if (ok) fprintf(stderr, "winmac_metal: frame generator mvfg: 7 passes built in %.0f ms\n", (double)(now_ns() - start) * 1e-6);
            else fprintf(stderr, "winmac_metal: frame generator mvfg: passes did not build (%s); MetalFX makes the frames\n", e.localizedDescription.UTF8String ?: "?");
            atomic_store(&fg_mvfg_state, ok ? 2 : 3);
        });
    return atomic_load(&fg_mvfg_state) == 2;
}

static uint32_t fg_mvfg_switches(void)
{
    static int once; static uint32_t flags;
    if (!once) {
        once = 1;
        const char *edge = getenv("WINMAC_METALFX_FG_ZVD_EDGE"), *rim = getenv("WINMAC_METALFX_FG_ZVD_RIM");
        if (edge && (!strcmp(edge, "1") || !strcmp(edge, "2"))) flags |= edge[0] == '2' ? 4096u : 2048u;
        if (rim && !strcmp(rim, "1")) flags |= 8192u;
        // ZverDVD's VICTORY_FRAMEGEN_OFF (rules off for comparing; mvflip: the vectors taken the other way).
        const char *off = getenv("WINMAC_METALFX_FG_ZVD_OFF");
        static const struct { const char *name; uint32_t bit; } all[8] = { {"nogap", 8}, {"noedge", 16}, {"noshade", 32}, {"nocore", 64},
                                                                         {"noboth", 128}, {"mvflip", 256}, {"nofringe", 0x80000000u}, {"nopq", 1024} };
        for (int i = 0; off && i < 8; i++) if (strstr(off, all[i].name)) flags |= all[i].bit;
        if (off) fprintf(stderr, "winmac_metal: frame generator mvfg: rules off by WINMAC_METALFX_FG_ZVD_OFF=%s (flags %#x)\n", off, flags);
        if (flags) fprintf(stderr, "winmac_metal: frame generator mvfg: shadow edges %s, picture rim %s\n",
                           flags & 4096u ? "stronger" : flags & 2048u ? "on" : "off", flags & 8192u ? "on" : "off");
    }
    return flags;
}

// A buffer replaced while frames in flight may still use it stays resident 2 s (the M2 faults on a non-resident one).
static id<MTLAllocation> fg_mvfg_old[8];
static u64 fg_mvfg_old_ns[8];
static void fg_mvfg_retire(id<MTLAllocation> a)
{
    u64 now = now_ns();
    int slot = 0;
    for (int i = 0; i < 8; i++) {
        if (fg_mvfg_old[i] && now - fg_mvfg_old_ns[i] > 2000000000ull) { unresident(fg_mvfg_old[i]); fg_mvfg_old[i] = nil; }
        if (!fg_mvfg_old[i]) slot = i;
        else if (fg_mvfg_old[slot] && fg_mvfg_old_ns[i] < fg_mvfg_old_ns[slot]) slot = i;
    }
    if (fg_mvfg_old[slot]) unresident(fg_mvfg_old[slot]);
    fg_mvfg_old[slot] = a;
    fg_mvfg_old_ns[slot] = now;
}

// Keeps this frame's depth and motion as the next frame's older ones (A), in an encoder of its own.
static void fg_mvfg_keep_encode(id<MTL4ComputeCommandEncoder> ce, id<MTLTexture> depth, id<MTLTexture> mv, float sx, float sy)
    API_AVAILABLE(macos(26.0))
{
    if (!fg_mvfg_da || !fg_mvfg_ma || fg_mvfg_da.width != depth.width || fg_mvfg_da.height != depth.height
        || fg_mvfg_ma.pixelFormat != mv.pixelFormat || fg_mvfg_ma.width != mv.width || fg_mvfg_ma.height != mv.height) {
        fg_mvfg_have_a = NO;
        return;
    }
    [ce copyFromTexture:depth toTexture:fg_mvfg_da];
    [ce copyFromTexture:mv toTexture:fg_mvfg_ma];
    fg_mvfg_sa[0] = sx; fg_mvfg_sa[1] = sy;
    fg_mvfg_have_a = YES;
}

static BOOL fg_mvfg_targets(id<MTLTexture> depth, id<MTLTexture> mv, NSMutableArray *retain)
{
    MTLTextureUsage rw = MTLTextureUsageShaderRead | MTLTextureUsageShaderWrite;
    NSUInteger w = depth.width, h = depth.height;
    id<MTLTexture> was_da = fg_mvfg_da, was_ma = fg_mvfg_ma;
    BOOL ok = mfx_ensure_private_tex(&fg_mvfg_da, &fg_mvfg_da_w, &fg_mvfg_da_h, &fg_mvfg_da_f, &fg_mvfg_da_u, w, h, MTLPixelFormatR32Float, rw, retain)
        && mfx_ensure_private_tex(&fg_mvfg_ma, &fg_mvfg_ma_w, &fg_mvfg_ma_h, &fg_mvfg_ma_f, &fg_mvfg_ma_u, w, h, mv.pixelFormat, rw, retain)
        && mfx_ensure_private_tex(&fg_mvfg_dil, &fg_mvfg_dil_w, &fg_mvfg_dil_h, &fg_mvfg_dil_f, &fg_mvfg_dil_u, w, h, MTLPixelFormatRGBA16Float, rw, retain)
        && mfx_ensure_private_tex(&fg_mvfg_lvl, &fg_mvfg_lvl_w, &fg_mvfg_lvl_h, &fg_mvfg_lvl_f, &fg_mvfg_lvl_u, w, h, MTLPixelFormatRGBA16Float, rw, retain);
    if (fg_mvfg_da != was_da || fg_mvfg_ma != was_ma) fg_mvfg_have_a = NO;
    NSUInteger bytes = w * h * 4;
    if (ok && (!fg_mvfg_keys || fg_mvfg_keys.length < bytes)) {
        if (fg_mvfg_keys) fg_mvfg_retire(fg_mvfg_keys);
        fg_mvfg_keys = [device newBufferWithLength:bytes options:MTLResourceStorageModePrivate | MTLResourceHazardTrackingModeUntracked];
        if (fg_mvfg_keys) make_resident(fg_mvfg_keys);
        ok = fg_mvfg_keys != nil;
    }
    if (ok) {
        os_unfair_lock_lock(&residency_lock);
        drain_pending_residency();
        if (residency_dirty) { pace_residency(residency); if (keep_ms() || detach_on()) keep_resident(); residency_dirty = 0; }
        os_unfair_lock_unlock(&residency_lock);
    }
    return ok;
}

// Starts the encoder the way the presenter's other passes do: after the title's work and any queue-wide barrier.
static id<MTL4ComputeCommandEncoder> fg_mvfg_begin(id<MTL4CommandBuffer> cb) API_AVAILABLE(macos(26.0))
{
    id<MTL4ComputeCommandEncoder> ce = [cb computeCommandEncoder];
    if (!ce) return nil;
    [ce waitForFence:mtl4_fence beforeEncoderStages:(MTLStageBlit | MTLStageDispatch)];
    if (mtl4_rfence_armed) [ce waitForFence:mtl4_rfence beforeEncoderStages:(MTLStageBlit | MTLStageDispatch)];
    if (mtl4_need_queue_bar || atomic_exchange(&mtl4_post_fault_bar, 0)) {
        [ce barrierAfterQueueStages:MTLStageAll beforeStages:(MTLStageBlit | MTLStageDispatch)
                  visibilityOptions:MTL4VisibilityOptionDevice | MTL4VisibilityOptionResourceAlias];
        mtl4_need_queue_bar = 0;
    }
    return ce;
}
static void fg_mvfg_end(id<MTL4ComputeCommandEncoder> ce) API_AVAILABLE(macos(26.0))
{
    [ce updateFence:mtl4_fence afterEncoderStages:(MTLStageBlit | MTLStageDispatch)];
    [ce endEncoding];
    mtl4_rfence_armed = 0;
    mtl4_last_was_render = 0;
    mtl4_need_queue_bar = 0;
}

// On a frame MetalFX makes: still keep its depth and motion, so the next frame has its older ones.
static void fg_mvfg_keep(id<MTL4CommandBuffer> cb, id<MTLTexture> depth, id<MTLTexture> mv, float sx, float sy, NSMutableArray *retain)
    API_AVAILABLE(macos(26.0))
{
    atomic_fetch_add(&fg_mvfg_fallback, 1);
    if (!depth || !mv || !fg_mvfg_targets(depth, mv, retain)) { fg_mvfg_have_a = NO; return; }
    id<MTL4ComputeCommandEncoder> ce = fg_mvfg_begin(cb);
    if (!ce) { fg_mvfg_have_a = NO; return; }
    fg_mvfg_keep_encode(ce, depth, mv, sx, sy);
    fg_mvfg_end(ce);
    if (retain) { [retain addObject:fg_mvfg_da]; [retain addObject:fg_mvfg_ma]; }
}

// The frame half-way between `older` and `newer` (both at the output size) into `dst`. NO where it cannot be made:
// then the caller lets MetalFX make it and calls fg_mvfg_keep.
static BOOL fg_mvfg_encode_mtl4(id<MTL4CommandBuffer> cb, id<MTL4ArgumentTable> at_c, id<MTLBuffer> ubuf, size_t *uused,
    id<MTLTexture> older, id<MTLTexture> newer, id<MTLTexture> depth, id<MTLTexture> mv, id<MTLTexture> dst,
    float sx, float sy, float nearp, float farp, BOOL reverse, BOOL reset, NSMutableArray *retain) API_AVAILABLE(macos(26.0))
{
    if (fg_engine() != 1 || !fg_mvfg_ready() || !cb || !at_c || !ubuf || !older || !newer || !depth || !mv || !dst) return NO;
    MTLPixelFormat pf = dst.pixelFormat;
    // WINMAC_METALFX_FG_ZVD_DEPTH=flip|inverted|normal: which way depth runs, against what the title's upscaler says.
    static int depth_mode = -1;
    if (depth_mode < 0) {
        const char *e = getenv("WINMAC_METALFX_FG_ZVD_DEPTH");
        depth_mode = !e ? 0 : !strcmp(e, "flip") ? 1 : !strcmp(e, "inverted") ? 2 : !strcmp(e, "normal") ? 3 : 0;
    }
    BOOL inv = depth_mode == 1 ? !reverse : depth_mode == 2 ? YES : depth_mode == 3 ? NO : reverse;
    uint32_t flags = fg_mvfg_switches() | (inv ? 1u : 0u);
    if (pf == MTLPixelFormatRGBA16Float) flags |= 2u;
    else if (pf != MTLPixelFormatRGBA8Unorm && pf != MTLPixelFormatBGRA8Unorm && pf != MTLPixelFormatRGB10A2Unorm) {
        static atomic_int said;
        if (!atomic_exchange(&said, 1)) fprintf(stderr, "winmac_metal: frame generator mvfg: picture format %lu not taken; MetalFX makes the frames\n", (unsigned long)pf);
        return NO;
    }
    if (depth.pixelFormat != MTLPixelFormatR32Float || mv.width != depth.width || mv.height != depth.height
        || older.width != dst.width || older.height != dst.height || newer.width != dst.width || newer.height != dst.height
        || (dst.usage & MTLTextureUsageShaderWrite) == 0 || !isfinite(sx) || !isfinite(sy))
        return NO;
    BOOL had_a = fg_mvfg_have_a;
    if (!fg_mvfg_targets(depth, mv, retain)) return NO;
    if (reset || !had_a || !fg_mvfg_have_a) return NO; // MetalFX makes this one; fg_mvfg_keep fills A
    struct fg_mvfg_k k = { { (uint32_t)depth.width, (uint32_t)depth.height }, { (uint32_t)fg_mvfg_da.width, (uint32_t)fg_mvfg_da.height },
                           { (uint32_t)dst.width, (uint32_t)dst.height }, { sx, sy }, { fg_mvfg_sa[0], fg_mvfg_sa[1] }, 0.5f, 0, flags,
                           isfinite(nearp) && nearp > 0.0f ? nearp : 0.1f, isfinite(farp) && farp > 0.0f ? farp : 1000.0f, 0 };
    const uint64_t kaddr = mtl4_pres_push(ubuf, uused, &k, sizeof k, retain, NULL);
    if (!kaddr) return NO;
    id<MTL4ComputeCommandEncoder> ce = fg_mvfg_begin(cb);
    if (!ce) return NO;
    [ce setArgumentTable:at_c];
    [at_c setAddress:kaddr atIndex:0];
    [at_c setAddress:fg_mvfg_keys.gpuAddress atIndex:1];
    [at_c setTexture:older.gpuResourceID atIndex:0];
    [at_c setTexture:newer.gpuResourceID atIndex:1];
    [at_c setTexture:depth.gpuResourceID atIndex:2];
    [at_c setTexture:mv.gpuResourceID atIndex:3];
    [at_c setTexture:fg_mvfg_da.gpuResourceID atIndex:4];
    [at_c setTexture:fg_mvfg_ma.gpuResourceID atIndex:5];
    [at_c setTexture:fg_mvfg_dil.gpuResourceID atIndex:6];
    [at_c setTexture:fg_mvfg_lvl.gpuResourceID atIndex:7];
    [at_c setTexture:dst.gpuResourceID atIndex:8];
    MTLSize g8 = MTLSizeMake(8, 8, 1), rg = MTLSizeMake((k.rsz[0] + 7) / 8, (k.rsz[1] + 7) / 8, 1);
    for (int i = 0; i < 3; i++) {
        [ce setComputePipelineState:fg_mvfg_pipe[i]];
        [ce dispatchThreadgroups:rg threadsPerThreadgroup:g8];
        [ce barrierAfterEncoderStages:MTLStageDispatch beforeEncoderStages:MTLStageDispatch visibilityOptions:MTL4VisibilityOptionDevice];
    }
    [ce setComputePipelineState:fg_mvfg_pipe[3]];
    [ce dispatchThreadgroups:MTLSizeMake((k.rsz[0] + 63) / 64, (k.rsz[1] + 63) / 64, 1) threadsPerThreadgroup:MTLSizeMake(16, 16, 1)];
    [ce barrierAfterEncoderStages:MTLStageDispatch beforeEncoderStages:MTLStageDispatch visibilityOptions:MTL4VisibilityOptionDevice];
    [ce setComputePipelineState:fg_mvfg_pipe[flags == 1u ? 4 : (flags & ~14336u) == 1u ? 6 : 5]];
    [ce dispatchThreadgroups:MTLSizeMake((k.osz[0] + 7) / 8, (k.osz[1] + 7) / 8, 1) threadsPerThreadgroup:g8];
    // The passes read A; only after them is this frame's depth and motion copied over it.
    [ce barrierAfterEncoderStages:MTLStageDispatch beforeEncoderStages:MTLStageBlit visibilityOptions:MTL4VisibilityOptionDevice];
    fg_mvfg_keep_encode(ce, depth, mv, sx, sy);
    fg_mvfg_end(ce);
    if (retain) {
        for (id o in @[fg_mvfg_da, fg_mvfg_ma, fg_mvfg_dil, fg_mvfg_lvl, fg_mvfg_keys, older, newer, depth, mv, dst]) [retain addObject:o];
    }
    u64 n = atomic_fetch_add(&fg_mvfg_made, 1) + 1;
    if (n == 1 || n == 300 || n % 1800 == 0)
        fprintf(stderr, "winmac_metal: frame generator mvfg: %llu frames made, %llu by MetalFX (first frames, resets) render %ux%u -> %ux%u, "
                "title says depth %s, taken %s (mode %d), vectors x%g y%g, planes %g %g, flags %#x\n",
                n, atomic_load(&fg_mvfg_fallback), k.rsz[0], k.rsz[1], k.osz[0], k.osz[1], reverse ? "reversed" : "normal",
                inv ? "reversed" : "normal", depth_mode, (double)sx, (double)sy, (double)k.nearp, (double)k.farp, flags);
    return YES;
}
