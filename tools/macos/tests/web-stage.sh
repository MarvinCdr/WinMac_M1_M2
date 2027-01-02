#!/bin/sh
# The pages of online play (tools/metal/bridge/web-stage.h) in the bridge's own source, over a window that is not shown:
# a page of a server loads from what it was given and can talk to the game, it cannot leave or reach a file outside,
# and Esc held for a second takes the controls back.
set -eu
ROOT=$(cd "$(dirname "$0")/../../.." && pwd)
TMP=$(mktemp -d "${TMPDIR:-/tmp}/winmac-web-stage.XXXXXX")
trap 'rm -rf "$TMP"' EXIT
sed -n "/^cat > .*winmac-family.h.*'HEADER'$/,/^HEADER$/ {/^cat >/d; /^HEADER$/!p; }" "$ROOT/tools/macos/metal-bridge.sh" > "$TMP/winmac-family.h"
{
    sed -n '/^#import <AppKit\/AppKit.h>/,/^OBJC$/p' "$ROOT/tools/macos/metal-bridge.sh" | sed '$d'
    cat <<'OBJC'
static struct mod_nui_args ask(u64 action, const void *p, u64 n, const void *q, u64 m, u64 flags)
{
    struct mod_nui_args a = { .action = action, .ptr = (u64)p, .len = n, .ptr2 = (u64)q, .len2 = m, .flags = flags };
    ((NTSTATUS (*)(void *))__wine_unix_call_funcs[33])(&a);
    return a;
}
static void turn(double s) { [NSRunLoop.mainRunLoop runUntilDate:[NSDate dateWithTimeIntervalSinceNow:s]]; }
static int heard(const char *want)
{
    char got[4096];
    for (int i = 0; i < 200; i++) {
        struct mod_nui_args a = ask(MOD_NUI_ACT_POLL_MESSAGE, got, sizeof(got) - 1, 0, 0, 0);
        got[a.out_len] = 0;
        if (a.out_len) { if (strcmp(got, want) == 0) return 1; fprintf(stderr, "heard %s, not %s\n", got, want); return 0; }
        turn(0.05);
    }
    fprintf(stderr, "never heard %s\n", want);
    return 0;
}
#define CHECK(x) do { if (!(x)) { printf("web-stage: failed: %s\n", #x); return 1; } } while (0)
#define PUT(path, text) ask(MOD_NUI_ACT_SITE_PUT_FILE, "stage-t\0" path, sizeof("stage-t\0" path) - 1, text, strlen(text), 0).ok
#define JS(text) ask(MOD_NUI_ACT_EVAL_JS, text, strlen(text), 0, 0, 0).ok
int main(void)
{
    @autoreleasepool {
        alarm(60);
        [NSApplication sharedApplication];
        NSWindow *w = [[NSWindow alloc] initWithContentRect:NSMakeRect(0, 0, 320, 200) styleMask:NSWindowStyleMaskTitled backing:NSBackingStoreBuffered defer:NO];
        w.releasedWhenClosed = NO;
        NSView *v = [[NSView alloc] initWithFrame:w.contentView.bounds];
        [w.contentView addSubview:v];
        metal_view = (__bridge void *)v;
        mouse_window = w;
        CHECK(!PUT("a.js", "x")); // no site yet
        CHECK(ask(MOD_NUI_ACT_SITE_BEGIN, "stage-t", 7, 0, 0, 0).ok);
        CHECK(!ask(MOD_NUI_ACT_SITE_BEGIN, "a/b", 3, 0, 0, 0).ok);
        CHECK(PUT("index.html", "<script src='js/a.js'></script>") && PUT("js/a.js", "fdsMod.send({hi: 1})"));
        CHECK(!PUT("../up.js", "x"));
        CHECK(!ask(MOD_NUI_ACT_STAGE_START, "https://example.com/", 20, 0, 0, 0).ok);
        const char *url = "fdsnui://stage-t/index.html";
        CHECK(ask(MOD_NUI_ACT_STAGE_START, url, strlen(url), 0, 0, 0).ok && heard("{\"hi\":1}"));
        CHECK(w.contentView.subviews.lastObject == mod_nui_webview && !mod_nui_webview.hidden);
        // Another address is refused, and a file that was not given is not found.
        CHECK(JS("location.href = 'file:///etc/hosts'; setTimeout(() => fdsMod.send(location.href), 300)") && heard(url));
        CHECK(JS("fetch('/js/none.js').then(r => fdsMod.send(String(r.status)))") && heard("404"));
        // The page asks for the cursor and the keys; a tap on Esc leaves them, holding it takes them back.
        CHECK(ask(MOD_NUI_ACT_SET_FOCUS, 0, 0, 0, 0, 3).ok && web_wants_cursor());
        turn(0.1);
        web_note_esc_main(1); web_note_esc_main(0); turn(1.3);
        CHECK(web_has_focus());
        web_note_esc_main(1); turn(1.3);
        CHECK(!web_has_focus() && heard("{\"op\":\"release_focus\"}"));
        CHECK(ask(MOD_NUI_ACT_SET_VISIBLE, 0, 0, 0, 0, 0).ok); turn(0.1); CHECK(mod_nui_webview.hidden);
        CHECK(ask(MOD_NUI_ACT_DESTROY, 0, 0, 0, 0, 0).ok); turn(0.1); CHECK(!mod_nui_webview && w.contentView.subviews.count == 1);
        puts("web-stage: PASS");
        fflush(stdout);
        _exit(0);
    }
}
OBJC
} > "$TMP/t.m"
/usr/bin/clang -include "$TMP/winmac-family.h" -arch arm64 -mmacosx-version-min=15.0 -O1 -g -fobjc-arc -Wno-everything \
    -iquote "$ROOT/tools/metal/frame-replay" -iquote "$ROOT/tools/metal/bridge" -I"$ROOT/tools/metal/bridge" -I"$ROOT" \
    -x objective-c "$TMP/t.m" "$ROOT/tools/metal/bridge/dualsense.m" -x objective-c "$ROOT/tools/metal/bridge/redstone-none.h" -x none -framework Metal -framework MetalFX -framework QuartzCore -framework WebKit \
    -framework Foundation -framework AppKit -framework CoreAudio -framework GameController -framework CoreHaptics -framework IOKit -o "$TMP/t"
"$TMP/t" 2> "$TMP/log" || { tail -12 "$TMP/log"; exit 1; }
