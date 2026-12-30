#!/bin/sh
# WINMAC_AMBIENT_FILL (ambient_sky and ambient_raise in tools/metal/bridge/ambient-source.h): a road under an open sky with a wall
# beside it; where a car stood in the last frames the title's light is nearly gone. Without the fill that place stays dark (the
# estimate alone); with it, it is within a tenth of the road around it, in the sky's colour, and the rest is as it was.
set -eu
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
TMP=$(mktemp -d "${TMPDIR:-/tmp}/ambient-fill.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
cat > "$TMP/test.m" <<'OBJC'
#import <Foundation/Foundation.h>
#import <Metal/Metal.h>
#include <assert.h>
#include <math.h>
#include "ambient-source.h"
enum { W = 800, H = 464, CELLS = 2304, FLOOR_AT = 2 * CELLS + 1 };
static float raw[H][W]; static uint32_t in[H][W], px[H][W];
static uint32_t pack(float r, float g, float b) { return (uint32_t)(r * 256) | (uint32_t)(g * 256) << 9 | (uint32_t)(b * 256) << 18 | 16u << 27; }
static float part(uint32_t v, int k) { return ((v >> (9 * k)) & 511) * exp2f((float)(v >> 27) - 24); }
int main(void) { @autoreleasepool {
    id<MTLDevice> d = MTLCreateSystemDefaultDevice(); id<MTLCommandQueue> q = [d newCommandQueue]; NSError *e = nil;
    MTLCompileOptions *co = [MTLCompileOptions new]; co.mathMode = MTLMathModeSafe;
    co.preprocessorMacros = @{ @"AMBIENT_SHADE": @1, @"AMBIENT_RECIP": @1, @"AMBIENT_SMOOTH": @0, @"AMBIENT_DEPTH_CACHE": @0, @"AMBIENT_UNROLL": @0, @"AMBIENT_UNROLL_AO": @0, @"AMBIENT_OCCLUSION_UNROLL": @0 };
    id<MTLLibrary> l = [d newLibraryWithSource:@(AMBIENT_SOURCE) options:co error:&e];
    if (!l) { NSLog(@"%@", e); return 1; }
    id<MTLComputePipelineState> sky = [d newComputePipelineStateWithFunction:[l newFunctionWithName:@"ambient_sky"] error:&e], raise = [d newComputePipelineStateWithFunction:[l newFunctionWithName:@"ambient_raise"] error:&e];
    assert(sky && raise);
    const float near = 0.1f, tan_y = 0.45f;
    // The road 1.5 m below the eye, a wall 4 m to the right, sky above. The road's own light is blue, the wall's half as much.
    for (int y = 0; y < H; y++) for (int x = 0; x < W; x++) {
        float dx = ((x + 0.5f) / W * 2 - 1) * tan_y * W / H, dy = -((y + 0.5f) / H * 2 - 1) * tan_y;
        float road = dy < 0 ? 1.5f / -dy : 1e9f, wall = dx > 0 ? 4 / dx : 1e9f, z = fminf(road, wall);
        raw[y][x] = z > 300 ? 0 : near / z;
        in[y][x] = z > 300 ? 0 : road < wall ? pack(0.5f, 0.6f, 0.8f) : pack(0.25f, 0.3f, 0.4f);
        if (z <= 300 && x > 250 && x < 400 && y > 330 && y < 400) in[y][x] = pack(0.05f, 0.06f, 0.08f); // the car was here
    }
    id<MTLTexture> (^tex)(MTLPixelFormat) = ^(MTLPixelFormat f) { MTLTextureDescriptor *t = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:f width:W height:H mipmapped:NO]; t.usage = MTLTextureUsageShaderRead | MTLTextureUsageShaderWrite; t.storageMode = MTLStorageModeShared; return [d newTextureWithDescriptor:t]; };
    id<MTLTexture> depth = tex(MTLPixelFormatR32Float), light = tex(MTLPixelFormatR32Uint);
    [depth replaceRegion:MTLRegionMake2D(0, 0, W, H) mipmapLevel:0 withBytes:raw bytesPerRow:W * 4];
    id<MTLBuffer> cells = [d newBufferWithLength:(2 * CELLS + 2 + 4 * 144 + 6) * 16 options:0], points = [d newBufferWithLength:160 * 90 * 48 options:0];
    float *c = cells.contents; for (int i = 0; i < 3; i++) { c[FLOOR_AT * 4 + i] = 0.25f; c[CELLS * 4 + i] = 0.25f; }
    float at[3][4]; double ms = 1e9;
    for (int fill = 0; fill < 3; fill++) for (int r = 0; r < 8; r++) {
        [light replaceRegion:MTLRegionMake2D(0, 0, W, H) mipmapLevel:0 withBytes:in bytesPerRow:W * 4];
        float s[32] = { 0, 1, 0.6f, near, tan_y }; s[6] = 3; uint32_t *u = (uint32_t *)s; u[7] = W; u[8] = H; s[30] = 0.9f * (fill > 0); s[31] = 0.5f * (fill > 1); // after a door: half of it the title's own
        for (int pass = 0; pass < 2; pass++) {
            id<MTLCommandBuffer> cb = [q commandBuffer]; id<MTLComputeCommandEncoder> en = [cb computeCommandEncoder]; [en setComputePipelineState:pass ? raise : sky];
            [en setBuffer:cells offset:0 atIndex:0]; [en setBuffer:points offset:0 atIndex:1]; [en setBytes:s length:sizeof s atIndex:2];
            [en setTexture:light atIndex:0]; [en setTexture:depth atIndex:1];
            if (pass) [en dispatchThreadgroups:MTLSizeMake((W + 7) / 8, (H + 7) / 8, 1) threadsPerThreadgroup:MTLSizeMake(8, 8, 1)];
            else [en dispatchThreadgroups:MTLSizeMake(1, 1, 1) threadsPerThreadgroup:MTLSizeMake(sky.threadExecutionWidth, 1, 1)];
            [en endEncoding]; [cb commit]; [cb waitUntilCompleted]; assert(cb.status == MTLCommandBufferStatusCompleted);
            if (!pass) ms = fmin(ms, 1000 * (cb.GPUEndTime - cb.GPUStartTime));
        }
        [light getBytes:px bytesPerRow:W * 4 fromRegion:MTLRegionMake2D(0, 0, W, H) mipmapLevel:0];
        at[fill][0] = part(px[365][325], 1); at[fill][1] = part(px[365][200], 1); at[fill][2] = part(px[200][780], 1); at[fill][3] = part(px[365][325], 2) / part(px[365][325], 0);
    }
    printf("where the car stood %.3f -> %.3f, the road %.3f -> %.3f, the wall %.3f -> %.3f, blue to red there %.2f; ambient_sky %.3f ms\n", at[0][0], at[1][0], at[0][1], at[1][1], at[0][2], at[1][2], at[1][3], ms);
    assert(at[0][0] < 0.5f * at[0][1] && at[1][0] > 0.85f * at[1][1] && fabsf(at[1][1] - at[0][1]) < 0.01f && fabsf(at[1][2] - at[0][2]) < 0.03f && at[1][3] > 1.4f);
    printf("half of it the title's own: %.3f, between %.3f and %.3f\n", at[2][0], at[1][0], part(in[365][325], 1));
    assert(fabsf(at[2][0] - 0.5f * (at[1][0] + part(in[365][325], 1))) < 0.01f);
    puts("ambient-fill: PASS"); return 0;
} }
OBJC
clang -fobjc-arc -O1 -Wno-unused -I "$ROOT/tools/metal/bridge" "$TMP/test.m" -framework Foundation -framework Metal -framework CoreGraphics -o "$TMP/test"
"$TMP/test"
