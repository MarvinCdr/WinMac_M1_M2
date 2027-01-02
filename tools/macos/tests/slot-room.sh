#!/bin/sh
# A command slot gives its memory back only with the device nearly full, once in five seconds, and works on (slot-room.h).
set -eu
root="$(cd "$(dirname "$0")/../../.." && pwd)"
tmp="$(mktemp -d "${TMPDIR:-/tmp}/winmac-slot-room.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT
cat > "$tmp/t.m" <<'C'
#import <Metal/Metal.h>
#include <assert.h>
#include <stdatomic.h>
#include <stdio.h>
typedef unsigned long long u64;
enum { MTL4_CMD_RING = 2 };
static id<MTLDevice> device;
static __strong id mtl4_alloc[MTL4_CMD_RING];
static id<MTLBuffer> mtl4_tlab_buf[MTL4_CMD_RING], pull_ring_buf;
static size_t mtl4_tlab_cap[MTL4_CMD_RING];
static u64 clock_ns = 1;
static int tight, left;
static u64 now_ns(void) { return clock_ns; }
static void unresident(id<MTLAllocation> a) { left += a != nil; }
#include "slot-room.h"
static int memory_tight(void) { return tight; }
static id<MTL4CommandQueue> queue;
static id<MTL4ArgumentTable> table;
static id<MTLComputePipelineState> state;
static id<MTLSharedEvent> event;
static id<MTLBuffer> out;
static void run(int n)
{
    static u64 serial;
    id<MTL4CommandBuffer> cb = [device newCommandBuffer];
    [mtl4_alloc[0] reset];
    [cb beginCommandBufferWithAllocator:mtl4_alloc[0]];
    id<MTL4ComputeCommandEncoder> e = [cb computeCommandEncoder];
    [e setComputePipelineState:state];
    [e setArgumentTable:table];
    for (int i = 0; i < n; i++) {
        [table setAddress:out.gpuAddress atIndex:0];
        [e dispatchThreads:MTLSizeMake(1, 1, 1) threadsPerThreadgroup:MTLSizeMake(1, 1, 1)];
        [e barrierAfterEncoderStages:MTLStageDispatch beforeEncoderStages:MTLStageDispatch visibilityOptions:MTL4VisibilityOptionDevice];
    }
    [e endEncoding];
    [cb endCommandBuffer];
    [queue commit:&cb count:1];
    [queue signalEvent:event value:++serial];
    assert([event waitUntilSignaledValue:serial timeoutMS:20000]);
}
int main(void)
{
    @autoreleasepool {
        u64 last = 0;                                           // WINMAC_METAL_SLOT_TRIM: every so often, however full
        assert(!slot_room_due(0, 15, 1, &last) && !slot_room_due(0, 15, 15, &last) && slot_room_due(0, 15, 16, &last) && !slot_room_due(0, 15, 17, &last));
        last = 0;
        assert(!slot_room_due(0, 0, 1ull << 60, &last));        // unset: never
        device = MTLCreateSystemDefaultDevice();
        if (![device supportsFamily:MTLGPUFamilyMetal4]) { puts("slot-room.sh: SKIPPED, no Metal 4"); return 0; }
        NSError *err = nil;
        id<MTLLibrary> lib = [device newLibraryWithSource:@"kernel void k(device uint *o [[buffer(0)]]) { o[0] += 1; }" options:nil error:&err];
        state = [device newComputePipelineStateWithFunction:[lib newFunctionWithName:@"k"] error:&err];
        out = [device newBufferWithLength:16 options:MTLResourceStorageModeShared];
        event = [device newSharedEvent];
        queue = [device newMTL4CommandQueue];
        id<MTLResidencySet> set = [device newResidencySetWithDescriptor:[MTLResidencySetDescriptor new] error:&err];
        [set addAllocation:out]; [set commit]; [queue addResidencySet:set];
        MTL4ArgumentTableDescriptor *d = [MTL4ArgumentTableDescriptor new];
        d.maxBufferBindCount = 1;
        table = [device newArgumentTableWithDescriptor:d error:&err];
        for (int i = 0; i < MTL4_CMD_RING; i++) mtl4_alloc[i] = [device newCommandAllocator];
        mtl4_tlab_buf[0] = [device newBufferWithLength:8 << 20 options:0];
        mtl4_tlab_cap[0] = 8 << 20;

        run(20000);
        const u64 full = [mtl4_alloc[0] allocatedSize];
        assert(full > 1 << 20);
        id before = mtl4_alloc[0];
        slot_room(0, 1 << 20);                                  // enough memory: nothing goes
        assert(mtl4_alloc[0] == before && mtl4_tlab_buf[0] && !left);
        tight = 1;
        slot_room(0, 1 << 20);                                  // tight: both go
        assert(mtl4_alloc[0] != before && [mtl4_alloc[0] allocatedSize] < full / 2 && !mtl4_tlab_buf[0] && !mtl4_tlab_cap[0] && left == 1);
        run(20000);
        before = mtl4_alloc[0];
        slot_room(0, 1 << 20);                                  // too soon
        assert(mtl4_alloc[0] == before);
        clock_ns += 5000000000ull;
        slot_room(0, 1 << 20);
        assert(mtl4_alloc[0] != before);
        run(100);
        assert(((unsigned *)out.contents)[0] == 40100);         // every dispatch ran
        slot_room_say();
        puts("slot-room.sh passed");
    }
}
C
xcrun clang -fobjc-arc -Wall -Werror -Wno-unguarded-availability-new -mmacosx-version-min=15.0 -I "$root/tools/metal/bridge" -framework Metal -framework Foundation "$tmp/t.m" -o "$tmp/t"
"$tmp/t"
