#!/bin/sh
# MetalDuck's 1.5x to 6.5x through the whole present path (present() and present_mtl4_body, fg-line.h): the bridge's own
# source, a layer without a window, and real frames. Every picture asked for must be made and the presents must go on.
# 5x and 6.5x once read past the end of a list sized for two made frames, and the present died with its lock held.
set -eu
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
TMP=$(mktemp -d "${TMPDIR:-/tmp}/winmac-fg-line-live.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
sed -n "/^cat > .*winmac-family.h.*'HEADER'$/,/^HEADER$/ {/^cat >/d; /^HEADER$/!p; }" "$ROOT/tools/macos/metal-bridge.sh" > "$TMP/winmac-family.h"
{
    sed -n '/^#import <AppKit\/AppKit.h>/,/^OBJC$/p' "$ROOT/tools/macos/metal-bridge.sh" | sed '$d'
    cat <<'OBJC'
enum { IN = 128, OUT = 256, FRAMES = 24 };
static u64 bits(float v) { uint32_t u; memcpy(&u, &v, 4); return u; }
#define CALL(f, a) do { if (f(&a) || !(a).ok) { fprintf(stderr, "fg-line-live: " #f " failed\n"); return 1; } } while (0)
int main(void)
{
    @autoreleasepool {
        static _Atomic u64 comp, errs, gpu;
        struct init_args ia = { .abi = ABI, .completion = (u64)&comp, .errors = (u64)&errs, .gpu_ns = (u64)&gpu };
        CALL(init, ia);
        CAMetalLayer *made = [CAMetalLayer layer];
        made.device = device; made.pixelFormat = MTLPixelFormatBGRA8Unorm; made.framebufferOnly = NO; made.maximumDrawableCount = 3;
        made.drawableSize = CGSizeMake(OUT, OUT);
        layer = made;
        struct new_buffer_args col = { .len = IN * IN * 8 }, dep = { .len = IN * IN * 4 }, mv = { .len = IN * IN * 4 };
        CALL(make_buffer, col); CALL(make_buffer, dep); CALL(make_buffer, mv);
        for (int i = 0; i < IN * IN; i++) ((float *)dep.cpu)[i] = 0.5f;
        struct texture_args tc = { .type = 2, .format = 115, .width = IN, .height = IN, .depth = 1, .layers = 1, .levels = 1, .samples = 1, .usage = 7, .storage = 2 };
        struct texture_args td = tc, tm = tc, to = tc, tl = tc; // tl: the overlay on top (the counter, a mod's menu)
        td.format = 55; td.usage = 5; tm.format = 65; tm.usage = 5; to.width = to.height = tl.width = tl.height = OUT; tl.format = 80;
        CALL(make_texture, tc); CALL(make_texture, td); CALL(make_texture, tm); CALL(make_texture, to); CALL(make_texture, tl);
        // A mod's menu (winmac_overlay_*, place 3): red, 16 x 16, 40 from the left and 20 from the top.
        static uint32_t red[16 * 16];
        for (int i = 0; i < 16 * 16; i++) red[i] = 0xffff0000u;
        struct panel_args menu = { .op = 0, .slot = 3, .width = 16, .height = 16, .pitch = 64, .pixels = (u64)red, .place = 3, .inset = 40 | 20ull << 32 };
        CALL(panel, menu);
        for (int f = 1; f <= FRAMES; f++) {
            alarm(8); // a present that stands still ends the test
            for (int i = 0; i < IN * IN; i++)
                for (int c = 0; c < 4; c++) ((_Float16 *)col.cpu)[4 * i + c] = c == 3 ? 1 : (_Float16)(0.5 + 0.4 * sin((i % IN + f) * 0.3 + c));
            u64 s[80], n = 0;
            const u64 from[3] = { col.handle, dep.handle, mv.handle }, into[3] = { tc.handle, td.handle, tm.handle }, px[3] = { 8, 4, 4 };
            for (int k = 0; k < 3; k++) {
                const u64 w[14] = { 17ull | 14ull << 16, from[k], 0, IN * px[k], IN * IN * px[k], into[k], 0, 0, 0, 0, 0, IN, IN, 1 };
                memcpy(s + n, w, sizeof(w)); n += 14;
            }
            const u64 up[16] = { 28ull | 16ull << 16, tc.handle, td.handle, tm.handle, 0, 0, to.handle, IN | (u64)IN << 32, OUT | (u64)OUT << 32,
                IN | (u64)IN << 32, 0, bits(1) | bits(1) << 32, bits(1), (f == 1 ? 1ull << 16 : 0) | 8, bits(0.1f) | bits(1000) << 32, bits(60) | bits(1 / 30.f) << 32 };
            memcpy(s + n, up, sizeof(up)); n += 16;
            struct submit_args sa = { .stream = (u64)s, .words = n };
            CALL(submit, sa);
            struct present_args pa = { .frame = (u64)f, .texture = to.handle, .overlay = tl.handle };
            CALL(present, pa);
            usleep(60000); // as the game: 16 real frames a second, so that 6.5x stays under 120 pictures
        }
        usleep(300000);
        const u64 in = atomic_load(&fg_line_in), out = atomic_load(&fg_line_shown) + atomic_load(&fg_line_dropped);
        printf("fg-line-live: %sx: %d real frames, %llu pictures handed over, %llu shown, %llu left out, %llu GPU errors\n",
               getenv("WINMAC_METALFX_FG_DUCK_MULT"), FRAMES, in, atomic_load(&fg_line_shown), atomic_load(&fg_line_dropped), atomic_load(&errs));
        if (atomic_load(&errs) || in != out || (double)in < (FRAMES - 6) * fg_multi_asked()) return 1;
        // The last picture has the menu where the mod put it, and nowhere else.
        id<MTLBuffer> seen = [device newBufferWithLength:OUT * OUT * 4 options:MTLResourceStorageModeShared];
        id<MTLCommandBuffer> cb = [fg_line_gpu commandBuffer];
        id<MTLBlitCommandEncoder> be = [cb blitCommandEncoder];
        [be copyFromTexture:fg_line_tex[(fg_line_next - 1) % (u64)fg_line_places()] sourceSlice:0 sourceLevel:0 sourceOrigin:MTLOriginMake(0, 0, 0)
                 sourceSize:MTLSizeMake(OUT, OUT, 1) toBuffer:seen destinationOffset:0 destinationBytesPerRow:OUT * 4 destinationBytesPerImage:OUT * OUT * 4];
        [be endEncoding]; [cb commit]; [cb waitUntilCompleted];
        int in_place = 0, elsewhere = 0;
        for (int y = 0; y < OUT; y++) for (int x = 0; x < OUT; x++)
            if ((((uint32_t *)seen.contents)[y * OUT + x] & 0xffffff) == 0xff0000) { if (x >= 40 && x < 56 && y >= 20 && y < 36) in_place++; else elsewhere++; }
        if (in_place != 256 || elsewhere) { printf("fg-line-live: the mod's menu: %d of 256 pixels in place, %d elsewhere\n", in_place, elsewhere); return 1; }
        fflush(stdout);
        _exit(0);
    }
}
OBJC
} > "$TMP/t.m"
/usr/bin/clang -include "$TMP/winmac-family.h" -arch arm64 -mmacosx-version-min=15.0 -O1 -g -fobjc-arc -fsanitize=bounds -fsanitize-trap=bounds -Wno-unused-function \
    -iquote "$ROOT/tools/metal/frame-replay" -iquote "$ROOT/tools/metal/bridge" -I"$ROOT/tools/metal/bridge" -I"$ROOT" \
    -x objective-c "$TMP/t.m" "$ROOT/tools/metal/bridge/dualsense.m" -x objective-c "$ROOT/tools/metal/bridge/redstone-none.h" -x none -framework Metal -framework MetalFX -framework QuartzCore \
    -framework Foundation -framework AppKit -framework WebKit -framework CoreAudio -framework GameController -framework CoreHaptics -framework IOKit -o "$TMP/t"
for m in ${MULTS:-2.5 3 4 6.5}; do
    WINMAC_METAL4_CMD=1 WINMAC_METAL_NO_CACHE=1 WINMAC_METALFX_FG=1 WINMAC_FG_ENGINE=duck WINMAC_METALFX_FG_DUCK_MULT=$m \
        WINMAC_METALFX_FG_DUCK_TEXT=1 WINMAC_MTL4_PRESENT_WHEN_DONE=${DONE:-1} "$TMP/t" 2> "$TMP/$m.log" || {
        echo "fg-line-live: ${m}x FAILED (exit $?)"; tail -${TAIL:-12} "$TMP/$m.log"; exit 1; }
    if grep -E 'mtl4 .* failed|CommandQueueError|late command' "$TMP/$m.log"; then exit 1; fi
done
echo "fg-line-live: PASS"
