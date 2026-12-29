// Local (m2pro). WINMAC_FG_ENGINE=duck: MetalDuck's frame generation (fg-duck-source.h) on WinMac's Metal 4 presenter.
// MetalDuck captures a window, so it only has pictures: Vision's optical flow for the camera, a block search for things
// moving on their own, splatting of both frames' motion to the middle, and an artifact guard that draws hard pairs
// toward the nearer real frame. Here the same GPU passes run on the two real frames WinMac already holds. Vision is not
// used (it takes ~20 ms a pair on the CPU/Neural Engine, far too long inside a frame); its dense motion comes from:
//   WINMAC_METALFX_FG_DUCK_FLOW=picture (default): the block search itself, spread smoothly (pictures only, like MetalDuck);
//   WINMAC_METALFX_FG_DUCK_FLOW=game: the game's motion vectors, with the block search correcting where they are wrong.
// WINMAC_METALFX_FG_DUCK_GUARD=balanced (default, MetalDuck's 0.3% -> 1.5%) | strong (0.1% -> 0.6%) | off.
// Not used here: the interpolation network (VideoToolbox, macOS 26, Neural Engine), the scene-cut counter (WinMac
// resets on cuts itself). Included by mtl4-fx.h after fg-mvfg.h; its caller holds submit_lock.
#include "fg-duck-source.h"

enum { DK_LUMA_Q, DK_LUMA_H, DK_COARSE, DK_REFINE, DK_CONSIST, DK_MEDIAN, DK_VERSUS, DK_GATE, DK_DIFFICULTY, DK_FUSE, DK_SPLAT,
       DK_RESOLVE, DK_INTERP, DK_FROM_BLOCKS, DK_FROM_GAME, DK_N };
static id<MTLComputePipelineState> fg_duck_pipe[DK_N];
static atomic_int fg_duck_state;
static _Atomic u64 fg_duck_made, fg_duck_fallback;

struct dk_search { int32_t block, radius; float penalty; int32_t scale; };
struct dk_fuse { float gain, block_to_flow; };
struct dk_splat { float t, gain, colour, round_trip, calm_from, calm_full, dscale, pdscale; };
struct dk_interp { float t, vision_gain, block_to_capture, match_limit, calm_from, calm_full, dscale, pdscale, splat_on, guided; };
struct dk_flow { float block_to_flow, pad; float mv_scale[2]; float render_to_flow_x, render_to_flow_y; };

// Every texture of ours: [name] = slot, with mfx_ensure_private_tex's bookkeeping.
enum { DT_QA, DT_EA, DT_QB, DT_EB, DT_CF, DT_CB, DT_FF, DT_FB, DT_KF, DT_KB, DT_BF, DT_BB, DT_GF, DT_GB, DT_MASK,
       DT_VF, DT_VB, DT_UF, DT_UB, DT_MOTION, DT_N };
static id<MTLTexture> fg_duck_tex[DT_N];
static u64 fg_duck_tw[DT_N], fg_duck_th[DT_N], fg_duck_tf[DT_N], fg_duck_tu[DT_N];
static id<MTLBuffer> fg_duck_sums, fg_duck_diff[2];
static u64 fg_duck_pairs;

static int fg_duck_flow_game(void)
{
    static int v = -1;
    if (v < 0) { const char *e = getenv("WINMAC_METALFX_FG_DUCK_FLOW"); v = e && !strcmp(e, "game"); }
    return v;
}
static void fg_duck_calm(float *from, float *full)
{
    // MetalDuck's two steps were set for video at 24-60 fps; at ~13 real fps nearly every pair passes them, so the
    // made frame sits on a real one. soft: from 2% of the picture unmatched to 8%; or "<from>,<full>" in percent.
    const char *e = getenv("WINMAC_METALFX_FG_DUCK_GUARD");
    float a = 0, b = 0;
    if (e && !strcmp(e, "off")) { *from = 0; *full = 0; }
    else if (e && !strcmp(e, "strong")) { *from = 0.001f; *full = 0.006f; }
    else if (e && !strcmp(e, "soft")) { *from = 0.02f; *full = 0.08f; }
    else if (e && sscanf(e, "%f,%f", &a, &b) == 2 && a >= 0 && b > a) { *from = a * 0.01f; *full = b * 0.01f; }
    else { *from = 0.003f; *full = 0.015f; }
}

static BOOL fg_duck_ready(void)
{
    int none = 0;
    if (atomic_compare_exchange_strong(&fg_duck_state, &none, 1))
        dispatch_async(dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0), ^{
            NSError *e = nil;
            u64 start = now_ns();
            id<MTLLibrary> l = [device newLibraryWithSource:[NSString stringWithUTF8String:fg_duck_source] options:nil error:&e];
            static NSString *const names[DK_N] = {@"blockLumaQuarter", @"blockLumaHalf", @"blockSearchCoarse", @"blockSearchRefine",
                @"blockConsistency", @"blockMedian", @"blockVersusVision", @"blockGateMask", @"pairDifficulty", @"fuseFlow", @"splatFlow",
                @"resolveSplatFlow", @"flowInterpolateBlocks", @"duckFlowFromBlocks", @"duckFlowFromGame"};
            BOOL ok = l != nil;
            for (int i = 0; i < DK_N && ok; i++) {
                id<MTLFunction> f = [l newFunctionWithName:names[i]];
                fg_duck_pipe[i] = f ? [device newComputePipelineStateWithFunction:f error:&e] : nil;
                ok = fg_duck_pipe[i] != nil;
            }
            float a, b; fg_duck_calm(&a, &b);
            if (ok) fprintf(stderr, "winmac_metal: frame generator MetalDuck: %d passes built in %.0f ms (motion from %s, artifact guard %s)\n", DK_N,
                            (double)(now_ns() - start) * 1e-6, fg_duck_flow_game() ? "the game's vectors + block search" : "the pictures (block search)",
                            b == 0 ? "off" : a < 0.002f ? "strong" : a < 0.005f ? "balanced" : "soft or own");
            else fprintf(stderr, "winmac_metal: frame generator MetalDuck: passes did not build (%s); MetalFX makes the frames\n", e.localizedDescription.UTF8String ?: "?");
            atomic_store(&fg_duck_state, ok ? 2 : 3);
        });
    return atomic_load(&fg_duck_state) == 2;
}

static id<MTLTexture> fg_duck_t(int i, NSUInteger w, NSUInteger h, MTLPixelFormat f, NSMutableArray *retain)
{
    return mfx_ensure_private_tex(&fg_duck_tex[i], &fg_duck_tw[i], &fg_duck_th[i], &fg_duck_tf[i], &fg_duck_tu[i], w ? w : 1, h ? h : 1, f,
                                  MTLTextureUsageShaderRead | MTLTextureUsageShaderWrite, retain);
}
static id<MTLBuffer> fg_duck_buf(id<MTLBuffer> have, NSUInteger bytes, BOOL *made)
{
    if (have && have.length >= bytes) return have;
    if (have) fg_mvfg_retire(have);
    id<MTLBuffer> b = [device newBufferWithLength:bytes options:MTLResourceStorageModePrivate | MTLResourceHazardTrackingModeUntracked];
    if (b) { make_resident(b); *made = YES; }
    return b;
}

static void fg_duck_threads(id<MTL4ComputeCommandEncoder> ce, int p, NSUInteger w, NSUInteger h, NSUInteger d) API_AVAILABLE(macos(26.0))
{
    [ce setComputePipelineState:fg_duck_pipe[p]];
    [ce dispatchThreads:MTLSizeMake(w, h, d) threadsPerThreadgroup:MTLSizeMake(16, 8, 1)];
}
static void fg_duck_bar(id<MTL4ComputeCommandEncoder> ce) API_AVAILABLE(macos(26.0))
{
    [ce barrierAfterEncoderStages:MTLStageDispatch | MTLStageBlit beforeEncoderStages:MTLStageDispatch | MTLStageBlit
                visibilityOptions:MTL4VisibilityOptionDevice];
}

// `n` frames between `older` and `newer`, each at its moment `when` (0 older, 1 newer), into `made`; the motion is searched
// once for all of them. NO where they cannot be made (MetalFX makes one then).
static BOOL fg_duck_encode_mtl4(id<MTL4CommandBuffer> cb, id<MTL4ArgumentTable> at, id<MTLBuffer> ubuf, size_t *uused,
    id<MTLTexture> older, id<MTLTexture> newer, id<MTLTexture> mv, const __strong id<MTLTexture> *made, const double *when, int n, float sx, float sy, BOOL reset,
    NSMutableArray *retain) API_AVAILABLE(macos(26.0))
{
    if (fg_engine() != 2) return NO;
    id<MTLTexture> dst = made[0]; // the others are made like it
    if (!fg_duck_ready() || !cb || !at || !ubuf || !older || !newer || !dst || reset
        || older.width != dst.width || older.height != dst.height || newer.width != dst.width || newer.height != dst.height
        || (dst.usage & MTLTextureUsageShaderWrite) == 0 || (fg_duck_flow_game() && (!mv || !isfinite(sx) || !isfinite(sy)))) {
        atomic_fetch_add(&fg_duck_fallback, 1);
        return NO;
    }
    MTLPixelFormat pf = dst.pixelFormat;
    if (pf != MTLPixelFormatRGBA8Unorm && pf != MTLPixelFormatBGRA8Unorm && pf != MTLPixelFormatRGB10A2Unorm && pf != MTLPixelFormatRGBA16Float) {
        static atomic_int said;
        if (!atomic_exchange(&said, 1)) fprintf(stderr, "winmac_metal: frame generator MetalDuck: picture format %lu not taken\n", (unsigned long)pf);
        return NO;
    }
    // Sizes as MetalDuck has them: luma at 1/4 and 1/8, 8x8 blocks of each, the flow at most 640 wide (its 800/640/512 steps).
    if (n < 1) return YES; // 1.5x: this real frame gets none
    NSUInteger W = dst.width, H = dst.height;
    NSUInteger qw = (W + 3) / 4, qh = (H + 3) / 4, ew = (qw + 1) / 2, eh = (qh + 1) / 2;
    NSUInteger cw = (ew + 7) / 8, chh = (eh + 7) / 8, fw = (qw + 7) / 8, fh = (qh + 7) / 8;
    NSUInteger lw = W > 640 ? 640 : W, lh = (NSUInteger)((double)H * lw / W + 0.5);
    MTLPixelFormat L = MTLPixelFormatR16Float, F = MTLPixelFormatRGBA32Float, V = MTLPixelFormatRGBA16Float;
    BOOL ok = fg_duck_t(DT_QA, qw, qh, L, retain) && fg_duck_t(DT_EA, ew, eh, L, retain) && fg_duck_t(DT_QB, qw, qh, L, retain)
        && fg_duck_t(DT_EB, ew, eh, L, retain);
    for (int i = DT_CF; ok && i <= DT_CB; i++) ok = fg_duck_t(i, cw, chh, F, retain) != nil;
    for (int i = DT_FF; ok && i <= DT_MASK; i++) ok = fg_duck_t(i, fw, fh, F, retain) != nil;
    for (int i = DT_VF; ok && i <= DT_MOTION; i++) ok = fg_duck_t(i, lw, lh, V, retain) != nil;
    BOOL fresh = NO;
    if (ok) fg_duck_sums = fg_duck_buf(fg_duck_sums, lw * lh * 8, &fresh);
    for (int i = 0; i < 2 && ok; i++)
        if (!fg_duck_diff[i]) { // shared: the CPU reads each pair's difficulty two pairs later, for the log
            fg_duck_diff[i] = [device newBufferWithLength:16 options:MTLResourceStorageModeShared | MTLResourceHazardTrackingModeUntracked];
            if (fg_duck_diff[i]) { memset(fg_duck_diff[i].contents, 0, 16); make_resident(fg_duck_diff[i]); fresh = YES; }
        }
    ok = ok && fg_duck_sums && fg_duck_diff[0] && fg_duck_diff[1];
    if (!ok) return NO;
    os_unfair_lock_lock(&residency_lock);
    drain_pending_residency();
    if (residency_dirty) { pace_residency(residency); if (keep_ms() || detach_on()) keep_resident(); residency_dirty = 0; }
    os_unfair_lock_unlock(&residency_lock);

    __strong id<MTLTexture> *T = fg_duck_tex;
    id<MTLBuffer> diff = fg_duck_diff[fg_duck_pairs & 1], before = fg_duck_diff[(fg_duck_pairs + 1) & 1];
    float calm_from, calm_full; fg_duck_calm(&calm_from, &calm_full);
    const float dscale = 1.0f / (1024.0f * (float)(qw * qh));
    // The share of the picture no motion fits, of the pair two before (its buffer is about to be cleared), counted.
    {
        static u64 bins[6], counted;
        static const float edge[5] = { 0.003f, 0.015f, 0.04f, 0.08f, 0.15f };
        if (fg_duck_pairs >= 2) {
            float share = (float)*(const uint32_t *)diff.contents * dscale;
            int i = 0; while (i < 5 && share >= edge[i]) i++;
            bins[i]++; counted++;
            if (counted % 300 == 0) {
                fprintf(stderr, "winmac_metal: frame generator MetalDuck: pair difficulty (share unmatched) of the last 300: <0.3%% %llu, 0.3-1.5%% %llu, "
                        "1.5-4%% %llu, 4-8%% %llu, 8-15%% %llu, >15%% %llu (guard %.1f%% -> %.1f%%)\n", bins[0], bins[1], bins[2], bins[3], bins[4], bins[5],
                        calm_from * 100.0, calm_full * 100.0);
                memset(bins, 0, sizeof bins);
            }
        }
    }
    struct dk_search coarse = { 8, 40, 0.0004f, 0 }, fine = { 8, 2, 0.0002f, 2 }, zero = { 8, 0, 0, 0 };
    struct dk_flow flow = { (float)lw / (float)qw, 0, { sx, sy }, mv ? (float)lw / (float)mv.width : 1, mv ? (float)lh / (float)mv.height : 1 };
    float block_to_vision = (float)qw / (float)lw; // flow pixels -> 1/4-size pixels (MetalDuck's visionToBlockPixels with gain 1)
    struct dk_fuse fuse = { 1.0f, (float)lw / (float)qw };
    struct dk_splat splat[FG_MADE_MAX] = {{ 0.5f, 1.0f, 25.0f, 0.7f, calm_from, calm_full, dscale, dscale }};
    struct dk_interp ip[FG_MADE_MAX] = {{ 0.5f, 1.0f, (float)W / (float)qw, 0.10f, calm_from, calm_full, dscale, dscale, 1.0f, 0.0f }};
    uint64_t a_coarse = mtl4_pres_push(ubuf, uused, &coarse, sizeof coarse, retain, NULL);
    uint64_t a_fine = mtl4_pres_push(ubuf, uused, &fine, sizeof fine, retain, NULL);
    uint64_t a_zero = mtl4_pres_push(ubuf, uused, &zero, sizeof zero, retain, NULL);
    uint64_t a_flow = mtl4_pres_push(ubuf, uused, &flow, sizeof flow, retain, NULL);
    uint64_t a_vis = mtl4_pres_push(ubuf, uused, &block_to_vision, sizeof block_to_vision, retain, NULL);
    uint64_t a_fuse = mtl4_pres_push(ubuf, uused, &fuse, sizeof fuse, retain, NULL);
    uint64_t a_splat[FG_MADE_MAX], a_ip[FG_MADE_MAX];
    for (int k = 0; k < n; k++) {
        splat[k] = splat[0]; ip[k] = ip[0];
        splat[k].t = ip[k].t = (float)when[k];
        a_splat[k] = mtl4_pres_push(ubuf, uused, &splat[k], sizeof splat[k], retain, NULL);
        a_ip[k] = mtl4_pres_push(ubuf, uused, &ip[k], sizeof ip[k], retain, NULL);
        if (!a_splat[k] || !a_ip[k]) return NO;
    }
    float one = 1.0f;
    uint64_t a_one = mtl4_pres_push(ubuf, uused, &one, sizeof one, retain, NULL);
    if (!a_coarse || !a_fine || !a_zero || !a_flow || !a_vis || !a_fuse || !a_one) return NO;

    id<MTL4ComputeCommandEncoder> ce = fg_mvfg_begin(cb);
    if (!ce) return NO;
    if (fresh) { [ce fillBuffer:fg_duck_diff[0] range:NSMakeRange(0, 16) value:0]; [ce fillBuffer:fg_duck_diff[1] range:NSMakeRange(0, 16) value:0]; }
    [ce fillBuffer:diff range:NSMakeRange(0, 16) value:0];
    if (n == 1) [ce fillBuffer:fg_duck_sums range:NSMakeRange(0, lw * lh * 8) value:0];
    [ce setArgumentTable:at];
    #define TX(i, t) [at setTexture:(t).gpuResourceID atIndex:(i)]
    #define BF(i, a) [at setAddress:(a) atIndex:(i)]
    // Luma pyramids of both frames.
    TX(0, older); TX(1, T[DT_QA]); fg_duck_threads(ce, DK_LUMA_Q, qw, qh, 1);
    TX(0, newer); TX(1, T[DT_QB]); fg_duck_threads(ce, DK_LUMA_Q, qw, qh, 1);
    fg_duck_bar(ce);
    TX(0, T[DT_QA]); TX(1, T[DT_EA]); fg_duck_threads(ce, DK_LUMA_H, ew, eh, 1);
    TX(0, T[DT_QB]); TX(1, T[DT_EB]); fg_duck_threads(ce, DK_LUMA_H, ew, eh, 1);
    fg_duck_bar(ce);
    // The block search both ways: full at 1/8, refined at 1/4, round trip, median.
    [ce setComputePipelineState:fg_duck_pipe[DK_COARSE]];
    BF(0, a_coarse);
    TX(0, T[DT_EA]); TX(1, T[DT_EB]); TX(2, T[DT_CF]);
    [ce dispatchThreadgroups:MTLSizeMake(cw, chh, 1) threadsPerThreadgroup:MTLSizeMake(256, 1, 1)];
    TX(0, T[DT_EB]); TX(1, T[DT_EA]); TX(2, T[DT_CB]);
    [ce dispatchThreadgroups:MTLSizeMake(cw, chh, 1) threadsPerThreadgroup:MTLSizeMake(256, 1, 1)];
    fg_duck_bar(ce);
    BF(0, a_fine);
    TX(0, T[DT_QA]); TX(1, T[DT_QB]); TX(2, T[DT_CF]); TX(3, T[DT_FF]); fg_duck_threads(ce, DK_REFINE, fw, fh, 1);
    TX(0, T[DT_QB]); TX(1, T[DT_QA]); TX(2, T[DT_CB]); TX(3, T[DT_FB]); fg_duck_threads(ce, DK_REFINE, fw, fh, 1);
    fg_duck_bar(ce);
    TX(0, T[DT_FF]); TX(1, T[DT_FB]); TX(2, T[DT_KF]); fg_duck_threads(ce, DK_CONSIST, fw, fh, 1);
    TX(0, T[DT_FB]); TX(1, T[DT_FF]); TX(2, T[DT_KB]); fg_duck_threads(ce, DK_CONSIST, fw, fh, 1);
    fg_duck_bar(ce);
    TX(0, T[DT_KF]); TX(1, T[DT_BF]); fg_duck_threads(ce, DK_MEDIAN, fw, fh, 1);
    TX(0, T[DT_KB]); TX(1, T[DT_BB]); fg_duck_threads(ce, DK_MEDIAN, fw, fh, 1);
    fg_duck_bar(ce);
    // The dense motion (Vision's place): from the blocks, or the game's vectors.
    BF(0, a_flow);
    if (fg_duck_flow_game()) { TX(0, mv); TX(2, T[DT_VF]); TX(3, T[DT_VB]); fg_duck_threads(ce, DK_FROM_GAME, lw, lh, 1); }
    else { TX(0, T[DT_BF]); TX(1, T[DT_BB]); TX(2, T[DT_VF]); TX(3, T[DT_VB]); fg_duck_threads(ce, DK_FROM_BLOCKS, lw, lh, 1); }
    fg_duck_bar(ce);
    // Blocks that move on their own (against that motion), their mask, and how hard the pair is.
    BF(0, a_zero); BF(1, a_vis);
    TX(0, T[DT_QA]); TX(1, T[DT_QB]); TX(2, T[DT_BF]); TX(3, T[DT_VF]); TX(4, T[DT_GF]); fg_duck_threads(ce, DK_VERSUS, fw, fh, 1);
    TX(0, T[DT_QB]); TX(1, T[DT_QA]); TX(2, T[DT_BB]); TX(3, T[DT_VB]); TX(4, T[DT_GB]); fg_duck_threads(ce, DK_VERSUS, fw, fh, 1);
    fg_duck_bar(ce);
    TX(0, T[DT_GF]); TX(1, T[DT_GB]); TX(2, T[DT_MASK]); fg_duck_threads(ce, DK_GATE, fw, fh, 1);
    BF(0, diff.gpuAddress); BF(1, a_vis);
    TX(0, T[DT_QA]); TX(1, T[DT_QB]); TX(2, T[DT_VF]); TX(3, T[DT_GF]); TX(4, T[DT_GB]); fg_duck_threads(ce, DK_DIFFICULTY, qw, qh, 1);
    fg_duck_bar(ce);
    // Each pixel's motion, then both frames' motion carried to the middle.
    BF(0, a_fuse);
    TX(0, older); TX(1, newer); TX(2, T[DT_VF]); TX(3, T[DT_VB]); TX(4, T[DT_GF]); TX(5, T[DT_GB]); TX(6, T[DT_MASK]);
    TX(7, T[DT_UF]); TX(8, T[DT_UB]); fg_duck_threads(ce, DK_FUSE, lw, lh, 2);
    fg_duck_bar(ce);
    for (int k = 0; k < n; k++) {
        if (n > 1) { // the sums start over for each moment, once the frame before has read them
            [ce fillBuffer:fg_duck_sums range:NSMakeRange(0, lw * lh * 8) value:0];
            fg_duck_bar(ce);
        }
        BF(0, fg_duck_sums.gpuAddress); BF(1, a_splat[k]); BF(2, diff.gpuAddress); BF(3, before.gpuAddress);
        TX(0, older); TX(1, newer); TX(2, T[DT_UF]); TX(3, T[DT_UB]); fg_duck_threads(ce, DK_SPLAT, lw, lh, 2);
        fg_duck_bar(ce);
        BF(0, fg_duck_sums.gpuAddress); BF(1, a_one);
        TX(0, T[DT_MOTION]); TX(1, T[DT_UF]); TX(2, T[DT_UB]); fg_duck_threads(ce, DK_RESOLVE, lw, lh, 1);
        fg_duck_bar(ce);
        // The frame: the splatted motion, and the block candidates where blocks move on their own.
        BF(0, a_ip[k]); BF(1, diff.gpuAddress); BF(2, before.gpuAddress);
        TX(0, older); TX(1, newer); TX(2, T[DT_VF]); TX(3, T[DT_VB]); TX(4, made[k]); TX(5, T[DT_GF]); TX(6, T[DT_GB]); TX(7, T[DT_MASK]);
        TX(8, T[DT_MOTION]); fg_duck_threads(ce, DK_INTERP, W, H, 1);
        if (k + 1 < n) fg_duck_bar(ce);
    }
    #undef TX
    #undef BF
    fg_mvfg_end(ce);
    if (retain) {
        for (int i = 0; i < DT_N; i++) [retain addObject:T[i]];
        for (id o in @[fg_duck_sums, fg_duck_diff[0], fg_duck_diff[1], older, newer, dst]) [retain addObject:o];
        for (int k = 1; k < n; k++) [retain addObject:made[k]];
        if (mv) [retain addObject:mv];
    }
    fg_duck_pairs++;
    u64 all = atomic_fetch_add(&fg_duck_made, (u64)n) + (u64)n;
    if (all == (u64)n || all % 1800 < (u64)n)
        fprintf(stderr, "winmac_metal: frame generator MetalDuck: %llu frames made, %llu by MetalFX (first frames, resets) %lux%lu, flow %lux%lu\n",
                all, atomic_load(&fg_duck_fallback), (unsigned long)W, (unsigned long)H, (unsigned long)lw, (unsigned long)lh);
    return YES;
}
