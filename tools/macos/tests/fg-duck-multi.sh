#!/bin/sh
# MetalDuck's 1.5x to 6.5x (WINMAC_METALFX_FG_DUCK_MULT; fg-duck.h, fg-line.h): each made frame shows its own moment of a moving
# picture, and what one to six of them cost on this GPU.
set -eu
cd "$(dirname "$0")/../../.."
t=$(mktemp -d "${TMPDIR:-/tmp}/winmac-duck.XXXXXX")
trap 'rm -rf "$t"' EXIT
cat > "$t/t.m" <<'C'
#import <Metal/Metal.h>
#import <QuartzCore/QuartzCore.h>
#import <CoreGraphics/CoreGraphics.h>
#include <stdatomic.h>
#include <os/lock.h>
#include <math.h>
typedef uint64_t u64;
static id<MTLDevice> device;
static CAMetalLayer *layer;
static id<MTLResidencySet> residency;
static os_unfair_lock residency_lock = OS_UNFAIR_LOCK_INIT;
static int residency_dirty;
static _Atomic u64 *error_word;
static u64 now_ns(void) { return clock_gettime_nsec_np(CLOCK_UPTIME_RAW); }
static void drain_pending_residency(void) {}
static void pace_residency(id<MTLResidencySet> r) { [r commit]; }
static int keep_ms(void) { return 0; }
static int detach_on(void) { return 0; }
static void keep_resident(void) {}
static void make_resident(id<MTLAllocation> a) { [residency addAllocation:a]; residency_dirty = 1; }
static void defer_unresident(id<MTLAllocation> a) { (void)a; }
static void fg_mvfg_retire(id<MTLBuffer> b) { (void)b; }
static int pace_on(void) { return 0; }
static void pace_display(id<MTLDrawable> d, u64 f, int g) { (void)d; (void)f; (void)g; }
static void fg_note_shown(void) {}
static int fg_engine(void) { return 2; }
static id<MTLTexture> mfx_ensure_private_tex(__strong id<MTLTexture> *slot, u64 *sw, u64 *sh, u64 *sf, u64 *su, NSUInteger w, NSUInteger h,
                                             MTLPixelFormat f, MTLTextureUsage u, NSMutableArray *keep)
{
    (void)sw; (void)sh; (void)sf; (void)su; (void)keep;
    if (*slot) return *slot;
    MTLTextureDescriptor *d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:f width:w height:h mipmapped:NO];
    d.storageMode = MTLStorageModePrivate; d.usage = u; d.hazardTrackingMode = MTLHazardTrackingModeUntracked;
    make_resident(*slot = [device newTextureWithDescriptor:d]);
    return *slot;
}
static uint64_t mtl4_pres_push(id<MTLBuffer> b, size_t *used, const void *p, size_t n, NSMutableArray *k, NSMutableArray * __strong *u)
{
    (void)k; (void)u;
    size_t at = (*used + 255) & ~(size_t)255;
    memcpy((char *)b.contents + at, p, n); *used = at + n;
    return b.gpuAddress + at;
}
static id<MTL4ComputeCommandEncoder> fg_mvfg_begin(id<MTL4CommandBuffer> cb) { return [cb computeCommandEncoder]; }
static void fg_mvfg_end(id<MTL4ComputeCommandEncoder> e) { [e endEncoding]; }
#include "fg-line.h"
#include "fg-duck.h"
#include "still-text.h"

enum { W = 1920, H = 1080, MOVE = 34 };
// A picture with detail at several sizes, `shift` pixels along.
static float at(float x, float y) { return 0.5f + 0.16f * sinf(x * 0.071f + 1.7f * sinf(y * 0.013f)) + 0.14f * sinf(y * 0.093f + 2.1f * sinf(x * 0.017f)) + 0.12f * sinf((x + y) * 0.031f) * sinf((x - 2 * y) * 0.0071f); }
static void paint(uint8_t *p, float shift)
{
    for (int y = 0; y < H; y++) for (int x = 0; x < W; x++, p += 4) {
        float v = at((float)x - shift, (float)y);
        p[0] = (uint8_t)(v * 255); p[1] = (uint8_t)(v * 200); p[2] = (uint8_t)(255 - v * 255); p[3] = 255;
    }
}
// Letters that stand still over it: bars and gaps of 3 pixels, in lines, white with a black edge.
static int letter(int x, int y)
{
    if (x < 300 || x >= 1500 || y < 200 || y >= 900 || (y - 200) % 60 >= 18 || ((x - 300) / 14) % 6 == 5) return -1;
    int cx = (x - 300) % 14, cy = (y - 200) % 60, k = (x - 300) / 14 + (y - 200) / 60 * 7;
    if (cx >= 11) return -1;
    int on = cx < 3 || (k & 1 && cx >= 8) || (k & 2 && cy < 3) || (k & 4 && cy >= 15) || (cy >= 7 && cy < 10);
    return on ? 255 : -1;
}
static void hud(uint8_t *p) { for (int y = 0; y < H; y++) for (int x = 0; x < W; x++, p += 4) if (letter(x, y) >= 0) p[0] = p[1] = p[2] = 255; }
// How far off, within 12 pixels of a letter's line.
static double away_text(const uint8_t *a, const uint8_t *b)
{
    double sum = 0; long n = 0;
    for (int y = 200; y < 900; y++) for (int x = 290; x < 1512 && (y - 200) % 60 < 24; x++, n++) { double d = (double)a[(y * W + x) * 4] - b[(y * W + x) * 4]; sum += d * d; }
    return sqrt(sum / (double)n);
}
static double away(const uint8_t *a, const uint8_t *b)
{
    double sum = 0; long n = 0;
    for (int y = 80; y < H - 80; y++) for (int x = 160; x < W - 160; x++, n++) { double d = (double)a[(y * W + x) * 4] - b[(y * W + x) * 4]; sum += d * d; }
    return sqrt(sum / (double)n);
}
// Three real frames in flight, three pictures each: none is late while the GPU is still on its way, one is as soon as the
// picture a whole real frame after it is drawn.
static int line_test(void)
{
    for (u64 i = 0; i < 9; i++) { atomic_store(&fg_line_value[i], i + 1); atomic_store(&fg_line_in, i + 1); }
    for (u64 n = 0; n < 9; n++) for (u64 reached = n + 1; reached <= 9; reached++)
        if (fg_line_late(n, 3, reached) != (n + 3 < 9 && reached >= n + 4)) {
            printf("picture %llu with %llu drawn: late is %d\n", n, reached, fg_line_late(n, 3, reached)); return 1; }
    atomic_store(&fg_line_in, 0);
    return 0;
}
int main(void) { if (line_test()) return 1;
    { int all = 0; for (int i = 0; i < 4; i++) all += fg_multi_next(); if (all != 22) { printf("6.5x made %d frames for 4\n", all); return 1; } }
    @autoreleasepool {
    double after[FG_MADE_MAX + 1], when[FG_MADE_MAX];
    for (int hz = 60; hz <= 165; hz += 15) for (int ms = 8; ms < 130; ms++) for (int n = 1; n <= FG_MADE_MAX; n++) {
        fg_multi_share(ms * 1e-3, 1.0 / hz, n, after, when);
        double all = 0, last = 0;
        for (int i = 0; i <= n; i++) all += after[i];
        if (all > ms * 1e-3 + 0.5 / hz) { printf("holds of %.1f ms for a frame of %d\n", all * 1e3, ms); return 1; }
        for (int i = 0; i < n; i++) { if (!(when[i] > last && when[i] < 1)) { printf("moment %d of %d at %g\n", i, n, when[i]); return 1; } last = when[i]; }
    }
    device = MTLCreateSystemDefaultDevice();
    if (![device supportsFamily:MTLGPUFamilyMetal4]) { puts("no Metal 4 here"); return 0; }
    residency = [device newResidencySetWithDescriptor:[MTLResidencySetDescriptor new] error:nil];
    id<MTL4CommandQueue> q = [device newMTL4CommandQueue];
    [q addResidencySet:residency];
    MTL4ArgumentTableDescriptor *ad = [MTL4ArgumentTableDescriptor new];
    ad.maxBufferBindCount = 8; ad.maxTextureBindCount = 16;
    id<MTL4ArgumentTable> table = [device newArgumentTableWithDescriptor:ad error:nil];
    id<MTLBuffer> args = [device newBufferWithLength:65536 options:MTLResourceStorageModeShared];
    make_resident(args);
    const size_t bytes = (size_t)W * H * 4;
    MTLTextureDescriptor *d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatRGBA8Unorm width:W height:H mipmapped:NO];
    d.usage = MTLTextureUsageShaderRead | MTLTextureUsageShaderWrite; d.storageMode = MTLStorageModeShared;
    id<MTLTexture> older = [device newTextureWithDescriptor:d], newer = [device newTextureWithDescriptor:d], made[FG_MADE_MAX];
    make_resident(older); make_resident(newer);
    for (int i = 0; i < FG_MADE_MAX; i++) make_resident(made[i] = [device newTextureWithDescriptor:d]);
    uint8_t *a = malloc(bytes), *b = malloc(bytes), *truth = malloc(bytes), *got = malloc(bytes);
    paint(a, 0); paint(b, MOVE);
    [older replaceRegion:MTLRegionMake2D(0, 0, W, H) mipmapLevel:0 withBytes:a bytesPerRow:W * 4];
    [newer replaceRegion:MTLRegionMake2D(0, 0, W, H) mipmapLevel:0 withBytes:b bytesPerRow:W * 4];
    while (!fg_duck_ready() && atomic_load(&fg_duck_state) != 3) usleep(1000);
    if (atomic_load(&fg_duck_state) == 3) { puts("the passes did not build"); return 1; }
    int wrong = 0;
    for (int n = 1; n <= FG_MADE_MAX; n++) {
        for (int i = 0; i < n; i++) when[i] = (double)(i + 1) / (n + 1);
        double ms[40];
        for (int round = 0; round < 40; round++) @autoreleasepool {
            id<MTL4CommandAllocator> al = [device newCommandAllocator];
            id<MTL4CommandBuffer> cb = [device newCommandBuffer];
            size_t used = 0;
            [cb beginCommandBufferWithAllocator:al];
            if (!fg_duck_encode_mtl4(cb, table, args, &used, older, newer, nil, made, when, n, 1, 1, NO, nil)) { puts("not made"); return 1; }
            [cb endCommandBuffer];
            [residency commit]; [residency requestResidency];
            dispatch_semaphore_t done = dispatch_semaphore_create(0);
            __block double took = 0; __block NSError *error = nil;
            MTL4CommitOptions *o = [MTL4CommitOptions new];
            [o addFeedbackHandler:^(id<MTL4CommitFeedback> f) { took = (f.GPUEndTime - f.GPUStartTime) * 1e3; error = f.error; dispatch_semaphore_signal(done); }];
            [q commit:&cb count:1 options:o];
            dispatch_semaphore_wait(done, DISPATCH_TIME_FOREVER);
            if (error) { printf("GPU: %s\n", error.localizedDescription.UTF8String); return 1; }
            ms[round] = took;
        }
        qsort_b(ms, 40, sizeof *ms, ^int(const void *x, const void *y) { double p = *(const double *)x - *(const double *)y; return p < 0 ? -1 : p > 0; });
        printf("%dx: %.2f ms of GPU for %d made frame%s\n", n + 1, ms[20], n, n > 1 ? "s" : "");
        for (int i = 0; i < n; i++) {
            [made[i] getBytes:got bytesPerRow:W * 4 fromRegion:MTLRegionMake2D(0, 0, W, H) mipmapLevel:0];
            paint(truth, (float)(MOVE * when[i]));
            double off = away(got, truth), repeat = fmin(away(a, truth), away(b, truth));
            printf("   at %.2f: %.3f from the true picture, the nearer real one %.2f\n", when[i], off, repeat);
            if (!(off < repeat * 0.35)) wrong++;
        }
    }
    // The same picture under letters that stand still, with the game's motion (render size 848x480, in its pixels).
    MTLTextureDescriptor *md = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatRG16Float width:848 height:480 mipmapped:NO];
    md.usage = MTLTextureUsageShaderRead; md.storageMode = MTLStorageModeShared;
    id<MTLTexture> mv = [device newTextureWithDescriptor:md];
    make_resident(mv);
    __fp16 *move = malloc(848 * 480 * 4);
    for (int i = 0; i < 848 * 480; i++) { move[i * 2] = (__fp16)(-MOVE * 848.0 / W); move[i * 2 + 1] = 0; } // from this frame back to the one before
    [mv replaceRegion:MTLRegionMake2D(0, 0, 848, 480) mipmapLevel:0 withBytes:move bytesPerRow:848 * 4];
    hud(a); hud(b);
    [older replaceRegion:MTLRegionMake2D(0, 0, W, H) mipmapLevel:0 withBytes:a bytesPerRow:W * 4];
    [newer replaceRegion:MTLRegionMake2D(0, 0, W, H) mipmapLevel:0 withBytes:b bytesPerRow:W * 4];
    if (!still_text_ready(W, H, nil)) { puts("the text passes did not build"); return 1; }
    double text[2][FG_MADE_MAX], took_ms[2];
    for (int i = 0; i < FG_MADE_MAX; i++) when[i] = (i + 1) / (FG_MADE_MAX + 1.0);
    for (int keep = 0; keep < 2; keep++) {
        double ms[20];
        for (int round = 0; round < 20; round++) @autoreleasepool {
            id<MTL4CommandAllocator> al = [device newCommandAllocator];
            id<MTL4CommandBuffer> cb = [device newCommandBuffer];
            size_t used = 0;
            [cb beginCommandBufferWithAllocator:al];
            fg_duck_encode_mtl4(cb, table, args, &used, older, newer, nil, made, when, FG_MADE_MAX, 1, 1, NO, nil);
            if (keep) { // the bridge's fence orders these two encoders
                id<MTL4ComputeCommandEncoder> e = [cb computeCommandEncoder];
                [e barrierAfterQueueStages:MTLStageDispatch beforeStages:MTLStageDispatch visibilityOptions:MTL4VisibilityOptionDevice];
                [e endEncoding];
                still_text_mtl4(cb, table, args, &used, older, newer, mv, made, when, FG_MADE_MAX, 1, 1, nil);
            }
            [cb endCommandBuffer];
            [residency commit]; [residency requestResidency];
            dispatch_semaphore_t done = dispatch_semaphore_create(0);
            __block double took = 0; __block NSError *error = nil;
            MTL4CommitOptions *o = [MTL4CommitOptions new];
            [o addFeedbackHandler:^(id<MTL4CommitFeedback> f) { took = (f.GPUEndTime - f.GPUStartTime) * 1e3; error = f.error; dispatch_semaphore_signal(done); }];
            [q commit:&cb count:1 options:o];
            dispatch_semaphore_wait(done, DISPATCH_TIME_FOREVER);
            if (error) { printf("GPU: %s\n", error.localizedDescription.UTF8String); return 1; }
            ms[round] = took;
        }
        qsort_b(ms, 20, sizeof *ms, ^int(const void *x, const void *y) { double p = *(const double *)x - *(const double *)y; return p < 0 ? -1 : p > 0; });
        took_ms[keep] = ms[10];
        for (int i = 0; i < FG_MADE_MAX; i++) {
            [made[i] getBytes:got bytesPerRow:W * 4 fromRegion:MTLRegionMake2D(0, 0, W, H) mipmapLevel:0];
            paint(truth, (float)(MOVE * when[i])); hud(truth);
            text[keep][i] = away_text(got, truth);
        }
    }
    printf("text: %.1f %.1f %.1f from the true picture as made, %.1f %.1f %.1f kept whole; %.2f ms more for all\n",
           text[0][0], text[0][1], text[0][2], text[1][0], text[1][1], text[1][2], took_ms[1] - took_ms[0]);
    for (int i = 0; i < FG_MADE_MAX; i++) if (!(text[1][i] < text[0][i] * 0.6)) { puts("the text is not kept whole"); return 1; }
    if (wrong) { printf("%d made frames are not at their moment\n", wrong); return 1; }
    puts("fg-duck-multi: every made frame is at its own moment");
    return 0;
} }
C
clang -fobjc-arc -O2 -mmacosx-version-min=26.0 -Wall -Wno-unused-function -Wno-unused-variable -Itools/metal/bridge -o "$t/t" "$t/t.m" \
    -framework Metal -framework QuartzCore -framework CoreGraphics -framework Foundation
WINMAC_FG_ENGINE=duck WINMAC_METALFX_FG_DUCK_GUARD=off WINMAC_METALFX_FG_DUCK_MULT=6.5 WINMAC_METALFX_FG_DUCK_TEXT=1 "$t/t"
