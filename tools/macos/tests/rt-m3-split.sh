#!/bin/sh
# WINMAC_MTL4_RT_M3_SPLIT in the bridge (Metal 4, macOS 26+, M1 and M2): in every round the vertices of many bottom
# levels go through two passes (the second reads what the first wrote), the levels are built or refitted, in some rounds
# twice (first of the wrong vertices), and a top level over all of them is traced. How many rays hit is
# known. Prints the GPU time of the runs with the switch and without it.
# BRIDGE=<winmac_metal.dylib> tests one that is built; else the bridge is built here.
set -eu
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
TMP=$(mktemp -d "${TMPDIR:-/tmp}/rt-m3-split.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
if [ -z "${BRIDGE:-}" ]; then
    WINMAC_BRIDGE_ARCH=arm64 sh "$ROOT/tools/macos/metal-bridge.sh" "$TMP/out" none
    BRIDGE="$TMP/out/arm64-unix/winmac_metal.dylib"
fi
{
    cat <<'HDR'
#import <Foundation/Foundation.h>
#include <dlfcn.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
typedef uint64_t u64;
HDR
    sed -n '/^#define ABI /p; /^#define OP_/p; /^struct init_args /p; /^struct submit_args /p; /^struct wait_args /p; /^struct new_buffer_args /p; /^struct rt_desc /p; /^struct structure_args /p' "$ROOT/tools/macos/metal-bridge.sh"
    cat <<'OBJC'
enum { ROUNDS = 24, LEVELS = 96, PARTS = 3, TRIS = 128, DECODE = 32 };
struct record { float m[12]; uint32_t options, mask, table, user; u64 bottom; };
static uint32_t (**calls)(void *);
static struct new_buffer_args buffer(u64 len)
{
    struct new_buffer_args b = { .len = len };
    if (calls[16](&b) || !b.ok) { fprintf(stderr, "no buffer\n"); exit(6); }
    memset((void *)(uintptr_t)b.cpu, 0, len);
    return b;
}
static u64 fl(float a, float b) { uint32_t u[2]; memcpy(u, &a, 4); memcpy(u + 1, &b, 4); return u[0] | (u64)u[1] << 32; }
int main(int argc, char **argv)
{
    @autoreleasepool {
        void *lib = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
        calls = lib ? dlsym(lib, "__wine_unix_call_funcs") : NULL;
        if (!calls) { fprintf(stderr, "no bridge: %s\n", dlerror()); return 3; }
        static _Atomic u64 comp, errs, gpu_ns;
        struct init_args ia = { .abi = ABI, .completion = (u64)&comp, .errors = (u64)&errs, .gpu_ns = (u64)&gpu_ns };
        if (calls[0](&ia) || !ia.ok) { fprintf(stderr, "init failed: %s\n", ia.err); return 5; }
        // Level k is a column of the sheet x 0..LEVELS, each of its PARTS a third of the height 0..96. In round r a part
        // is there (z 0) or far to the side, by a pattern of r, k and the part.
        const u64 part = TRIS * 36, all = part * PARTS * LEVELS;
        struct new_buffer_args src = buffer(all * 8), mid = buffer(all), out = buffer(all), counts = buffer(65536), inst = buffer((sizeof(struct record) * LEVELS + 256));
        #define THERE(r, k, p) (((r) * 7 + (k) * 3 + (p) * 5) % 4 != 0)
        for (int r = 0; r < 8; r++) for (int k = 0; k < LEVELS; k++) for (int p = 0; p < PARTS; p++) {
            float *v = (float *)(uintptr_t)(src.cpu + all * r + part * (k * PARTS + p));
            float x = k + (THERE(r, k, p) ? 0 : 5000);
            for (int t = 0; t < TRIS / 2; t++) {
                float y0 = 32 * p + 32.0f * t / (TRIS / 2), y1 = 32 * p + 32.0f * (t + 1) / (TRIS / 2);
                float q[18] = { x, y0, 0, x + 1, y0, 0, x, y1, 0, x + 1, y0, 0, x + 1, y1, 0, x, y1, 0 };
                memcpy(v, q, sizeof(q)); v += 18;
            }
        }
        u64 g[LEVELS][PARTS][13];
        struct rt_desc d[2] = { { .count = PARTS, .geometries = (u64)g[0], .usage = 1 }, { .top = 1, .count = LEVELS } };
        for (int k = 0; k < LEVELS; k++) for (int p = 0; p < PARTS; p++) {
            u64 one[13] = { out.handle, part * (k * PARTS + p), 12, 30, 0, 0, 0, TRIS, 1, 0, 0, part, 0 };
            memcpy(g[k][p], one, sizeof(one));
        }
        struct structure_args sz = { .op = 0, .count = 2, .descs = (u64)d };
        if (calls[22](&sz) || !sz.ok) { printf("no ray tracing here: skipped\n"); return 0; }
        struct structure_args blas[LEVELS], tlas = { .op = 1, .size = d[1].size };
        if (calls[22](&tlas) || !tlas.ok) return 7;
        *(uint32_t *)(uintptr_t)inst.cpu = LEVELS;
        for (int k = 0; k < LEVELS; k++) {
            blas[k] = (struct structure_args){ .op = 1, .size = d[0].size };
            if (calls[22](&blas[k]) || !blas[k].ok) return 7;
            ((struct record *)(uintptr_t)(inst.cpu + 64))[k] = (struct record){ .m = { 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0 }, .mask = 255, .user = (uint32_t)(k + 1), .bottom = blas[k].resource_id };
        }
        static u64 s[65536];
        int bad = 0;
        u64 g0 = 0;
        for (int r = 0; r < ROUNDS; r++) {
            u64 n = 0, last;
            if (r == 4) g0 = atomic_load(&gpu_ns);
            #define BOTTOM(k, how, off) do { s[n++] = 29 | (u64)(6 + 13 * PARTS) << 16; s[n++] = blas[k].handle; s[n++] = 1 | (how); s[n++] = d[0].scratch; s[n++] = PARTS; s[n++] = 0; \
                memcpy(s + n, g[k], sizeof(g[k])); for (int p = 0; p < PARTS; p++) s[n + 13 * p + 1] = (g[k][p][1] + (off)) % all; n += 13 * PARTS; } while (0)
            // (A first structure command opens the run the passes join.)
            BOTTOM(0, 0, 0);
            // The first step in as many passes as the second, or (odd rounds) in one large pass, the second step from the
            // last part on: without a barrier it reads what the large pass has not written yet.
            #define PASS(from, fat, to, tat, triangles) do { s[n++] = DECODE | 10ull << 16; s[n++] = 4; s[n++] = (from).handle; s[n++] = (fat); \
                s[n++] = (to).handle; s[n++] = (tat); s[n++] = (triangles) * 3; s[n++] = 12; s[n++] = 0; s[n++] = 0; } while (0)
            if (r & 1) PASS(src, all * (r % 8), mid, 0, (u64)TRIS * PARTS * LEVELS);
            else for (int i = 0; i < LEVELS * PARTS; i++) PASS(src, all * (r % 8) + part * i, mid, part * i, TRIS);
            for (int i = LEVELS * PARTS - 1; i >= 0; i--) PASS(mid, part * i, out, part * i, TRIS);
            // (Every fourth round eight levels of the wrong vertices, then the same eight of the right ones, last one first:
            // side by side, the wrong one would end after the right one.)
            for (int k = 0; k < LEVELS; k += 8)
                for (int again = r % 4 == 3; again >= 0; again--)
                    for (int i = 0; i < 8; i++) BOTTOM(again ? k + i : k + 7 - i, r % 3 == 1 ? 0x100 : 0, again ? part * PARTS * 41 : 0);
            s[n++] = 30 | 9ull << 16;
            s[n++] = tlas.handle; s[n++] = 0; s[n++] = d[1].scratch; s[n++] = inst.handle; s[n++] = 64; s[n++] = inst.handle; s[n++] = 0; s[n++] = LEVELS;
            s[n++] = 2 | 1ull << 16;
            s[n++] = 31 | 8ull << 16;
            s[n++] = tlas.handle; s[n++] = counts.handle; s[n++] = 16 * r; s[n++] = 768ull | 768ull << 32;
            s[n++] = fl(LEVELS / 2, LEVELS / 2); s[n++] = fl(LEVELS / 2, 10); s[n++] = fl(-1, 1);
            struct submit_args sa = { .stream = (u64)s, .words = n };
            if (calls[7](&sa) || !sa.ok) { fprintf(stderr, "submit failed at %llu\n", sa.bad); return 8; }
            last = sa.serial;
            struct wait_args w = { .serial = last, .timeout_ms = 10000 };
            if (calls[8](&w) || w.done < last) { fprintf(stderr, "a wait timed out\n"); return 9; }
            uint32_t want = 0, *c = (uint32_t *)(uintptr_t)counts.cpu;
            u64 ids = 0;
            for (int k = 0; k < LEVELS; k++) for (int p = 0; p < PARTS; p++) if (THERE(r % 8, k, p)) { want += 8 * 256; ids += 8 * 256 * (u64)(k + 1); }
            (void)ids;
            if (c[4 * r] != want && bad++ < 8) fprintf(stderr, "round %d: %u rays hit, %u should\n", r, c[4 * r], want);
        }
        double ms[2] = { (atomic_load(&gpu_ns) - g0) / 1e6 / (ROUNDS - 4), 0 };
        if (atomic_load(&errs)) { fprintf(stderr, "%llu GPU errors\n", atomic_load(&errs)); return 11; }
        printf("%.2f ms of GPU a round; %d wrong traces of %d\n", ms[0], bad, ROUNDS);
        return bad ? 1 : 0;
    }
}
OBJC
} > "$TMP/t.m"
/usr/bin/clang -arch arm64 -O2 -fobjc-arc -framework Foundation -x objective-c "$TMP/t.m" -o "$TMP/t"
for split in 0 1; do
    WINMAC_MTL4_RT_M3=2 WINMAC_MTL4_RT_M3_LEAN=1 WINMAC_MTL4_RT_M3_SPLIT=$split WINMAC_METAL_AS_HEAP=1 WINMAC_METAL4_CMD=1 WINMAC_METAL_NO_CACHE=1 \
        "$TMP/t" "$BRIDGE" > "$TMP/log" 2>&1 || { cat "$TMP/log"; exit 1; }
    echo "split $split: $(grep 'ms of GPU a round' "$TMP/log")"
done
echo "rt-m3-split.sh passed"
