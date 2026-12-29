// WINMAC_METALFX_FG_DUCK_MULT=1.5 to 6.5 in halves (2 unless set): MetalDuck makes up to six frames between two real ones, and a thread of
// their own shows them. After Silvex's fg-line.h and fg-multi.h (engine 1.3-20, GPL-3.0), for MetalDuck's passes.
//
// A layer has three drawables and 4x shows four pictures a rendered frame: taken one by one on the submit thread, that
// thread would stand in nextDrawable and the GPU would go without work. So every picture is drawn into a texture of the
// drawable's size, and this thread copies it to a drawable in its turn. It adds one copy for each picture shown. While it
// is on, all pictures go this way, also those without frame generation: two ways to the screen would mix up their order.
enum { FG_LINE_TEX = 16, FG_MADE_MAX = 6 };

static __strong id<MTLTexture> fg_line_tex[FG_LINE_TEX];
static dispatch_semaphore_t fg_line_sem[FG_LINE_TEX];
static dispatch_queue_t fg_line_queue;
static id<MTLCommandQueue> fg_line_gpu;
static id<MTLRenderPipelineState> fg_line_copy;
static MTLPixelFormat fg_line_format;
static u64 fg_line_next;                                // the presenting thread's
static _Atomic u64 fg_line_in;                          // pictures handed to the line
static _Atomic u64 fg_line_value[64];                   // the event's value each of the last of them waits for
static _Atomic u64 fg_line_shown, fg_line_dropped;
static id<MTLTexture> fg_multi_tex[FG_MADE_MAX - 1];    // the made frames after the first
static u64 fg_multi_w[FG_MADE_MAX - 1], fg_multi_h[FG_MADE_MAX - 1], fg_multi_fmt[FG_MADE_MAX - 1], fg_multi_usage[FG_MADE_MAX - 1];

// Half steps too: 1.5 to 6.5. With 2.5 one real frame gets one made frame after it and the next gets two.
static double fg_multi_asked(void)
{
    static double m;
    if (!m) {
        const char *e = getenv("WINMAC_METALFX_FG_DUCK_MULT");
        double asked = fg_engine() == 2 && e ? atof(e) : 2;
        m = asked >= 1.25 ? floor(asked * 2 + 0.5) / 2 : 2; // to the nearest half; also what is no number
        if (m > FG_MADE_MAX + 0.5) m = FG_MADE_MAX + 0.5;
    }
    return m;
}
static BOOL fg_multi_on(void) { return fg_multi_asked() != 2; }
static int fg_multiplier(void) { return (int)ceil(fg_multi_asked()); } // the most pictures one real frame gives
// Made frames for the next real one, 0 to FG_MADE_MAX. The presenting thread's.
static int fg_multi_next(void)
{
    static double owed;
    owed += fg_multi_asked() - 1;
    int n = (int)owed;
    owed -= n;
    return n;
}

static BOOL fg_line_setup(MTLPixelFormat format)
{
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        NSError *err = nil;
        id<MTLLibrary> lib = [device newLibraryWithSource:@
            "#include <metal_stdlib>\n"
            "using namespace metal;\n"
            "vertex float4 line_v(uint i [[vertex_id]]) {\n"
            "    return float4(float2((i << 1) & 2, i & 2) * float2(2, -2) + float2(-1, 1), 0, 1);\n"
            "}\n"
            "fragment float4 line_f(float4 p [[position]], texture2d<float, access::read> t [[texture(0)]]) {\n"
            "    return t.read(min(uint2(p.xy), uint2(t.get_width(), t.get_height()) - 1));\n"
            "}\n" options:nil error:&err];
        MTLRenderPipelineDescriptor *pd = [MTLRenderPipelineDescriptor new];
        pd.vertexFunction = [lib newFunctionWithName:@"line_v"];
        pd.fragmentFunction = [lib newFunctionWithName:@"line_f"];
        pd.colorAttachments[0].pixelFormat = format;
        id<MTLRenderPipelineState> pso = lib ? [device newRenderPipelineStateWithDescriptor:pd error:&err] : nil;
        id<MTLCommandQueue> gpu = [device newCommandQueue];
        if (!pso || !gpu) {
            fprintf(stderr, "winmac_metal: WINMAC_METALFX_FG_DUCK_MULT is off: %s\n", err.localizedDescription.UTF8String ?: "no queue");
            return;
        }
        for (int i = 0; i < FG_LINE_TEX; i++) fg_line_sem[i] = dispatch_semaphore_create(1);
        fg_line_queue = dispatch_queue_create("winmac.fg-line", dispatch_queue_attr_make_with_qos_class(
            DISPATCH_QUEUE_SERIAL, QOS_CLASS_USER_INTERACTIVE, 0));
        fg_line_format = format;
        fg_line_gpu = gpu;
        fg_line_copy = pso;
        fprintf(stderr, "winmac_metal: MetalDuck makes %.1f frames for each real one, shown from a thread of their own (WINMAC_METALFX_FG_DUCK_MULT=%.1f)\n",
                fg_multi_asked() - 1, fg_multi_asked());
    });
    return fg_line_copy && fg_line_format == format;
}

// Two real frames' pictures and two more: 8 textures up to 3x, 16 with 6.5x.
static int fg_line_places(void) { int n = fg_multiplier() * 2 + 2; return n < 8 ? 8 : n; }

// A texture to draw the next picture into, and its place. nil: none came free in time.
static id<MTLTexture> fg_line_take(int *place)
{
    int i = (int)(fg_line_next % (u64)fg_line_places());
    if (dispatch_semaphore_wait(fg_line_sem[i], dispatch_time(DISPATCH_TIME_NOW, NSEC_PER_SEC))) return nil;
    CGSize size = layer.drawableSize;
    NSUInteger w = (NSUInteger)size.width, h = (NSUInteger)size.height;
    id<MTLTexture> t = fg_line_tex[i];
    if (!t || t.width != w || t.height != h) {
        if (t) defer_unresident(t);
        t = nil;
        if (w && h) {
            MTLTextureDescriptor *td = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:fg_line_format width:w height:h mipmapped:NO];
            td.storageMode = MTLStorageModePrivate;
            td.hazardTrackingMode = MTLHazardTrackingModeUntracked;
            td.usage = MTLTextureUsageRenderTarget | MTLTextureUsageShaderRead;
            t = [device newTextureWithDescriptor:td];
        }
        fg_line_tex[i] = t;
        if (!t) { dispatch_semaphore_signal(fg_line_sem[i]); return nil; }
        make_resident(t);
    }
    fg_line_next++;
    *place = i;
    return t;
}
static void fg_line_give_back(int place) { dispatch_semaphore_signal(fg_line_sem[place]); }

// Whether picture `n` comes too late to be worth showing: the one a whole real frame (`worth` pictures) after it is drawn
// already. Pictures handed over that the GPU has not drawn yet do not count: with two or three real frames in flight there
// are always some, and counting them left out 15% of the pictures that were in time.
static BOOL fg_line_late(u64 n, int worth, u64 reached)
{
    return atomic_load(&fg_line_in) > n + (u64)worth && atomic_load(&fg_line_value[(n + (u64)worth) % 64]) <= reached;
}

// Shows `t` once `ev` has reached `value`, `apart` seconds or more after the picture before. A made frame that is late is
// left out, so what is shown never falls far behind.
static void fg_line_show(id<MTLTexture> t, int place, id<MTLSharedEvent> ev, u64 value, int limit_s, double apart, BOOL made, int worth)
{
    CAMetalLayer *to = layer;
    const u64 n_in = atomic_load(&fg_line_in); // one thread hands them over
    atomic_store(&fg_line_value[n_in % 64], value);
    atomic_store(&fg_line_in, n_in + 1);
    dispatch_async(fg_line_queue, ^{
        @autoreleasepool {
            BOOL done = [ev waitUntilSignaledValue:value timeoutMS:(u64)limit_s * 1000ull];
            BOOL late = made && fg_line_late(n_in, worth, ev.signaledValue);
            id<CAMetalDrawable> drawable = done && !late ? [to nextDrawable] : nil;
            id<MTLCommandBuffer> cb = drawable ? [fg_line_gpu commandBuffer] : nil;
            if (!cb) {
                atomic_fetch_add(&fg_line_dropped, 1);
                fg_line_give_back(place);
                return;
            }
            MTLRenderPassDescriptor *pass = [MTLRenderPassDescriptor renderPassDescriptor];
            pass.colorAttachments[0].texture = drawable.texture;
            pass.colorAttachments[0].loadAction = MTLLoadActionDontCare;
            pass.colorAttachments[0].storeAction = MTLStoreActionStore;
            id<MTLRenderCommandEncoder> enc = [cb renderCommandEncoderWithDescriptor:pass];
            [enc setRenderPipelineState:fg_line_copy];
            [enc setFragmentTexture:t atIndex:0];
            [enc drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:3];
            [enc endEncoding];
            [cb addCompletedHandler:^(id<MTLCommandBuffer> ended) {
                if (ended.error && error_word) atomic_fetch_add(error_word, 1);
                fg_line_give_back(place);
            }];
            if (pace_on()) pace_display(drawable, value, made);
            if (apart > 0) [cb presentDrawable:drawable afterMinimumDuration:apart];
            else [cb presentDrawable:drawable];
            [cb commit];
            if (made) fg_note_shown();
            u64 n = atomic_fetch_add(&fg_line_shown, 1) + 1;
            if (n % 1800 == 0)
                fprintf(stderr, "winmac_metal: display line: %llu pictures shown, %llu left out\n", n, atomic_load(&fg_line_dropped));
        }
    });
}

// Seconds between two refreshes of the screen; 60 a second where macOS does not say.
static double fg_refresh(void)
{
    static dispatch_once_t once;
    static double dt = 1.0 / 60.0;
    dispatch_once(&once, ^{
        CGDisplayModeRef mode = CGDisplayCopyDisplayMode(CGMainDisplayID());
        double hz = mode ? CGDisplayModeGetRefreshRate(mode) : 0;
        if (mode) CGDisplayModeRelease(mode);
        if (hz >= 24 && hz <= 480) dt = 1.0 / hz;
    });
    return dt;
}

// Shares a real frame's time, in whole refreshes, among `n` made frames and the real one. `at`: each made frame's moment
// between the two real ones, the one it is on screen for: at equal steps shown for unequal times, even motion looks uneven.
// `after`: the least seconds the picture before each stays, a little under whole refreshes so that being a touch late does
// not cost one more, and all together under the frame's time so that the holds never slow the title down.
static void fg_multi_share(double frame, double refresh, int n, double *after, double *at)
{
    int total = (int)lrint(frame / refresh);
    if (total < 1) total = 1;
    after[0] = 0;
    for (int i = 1; i <= n; i++) {
        int hold = i * total / (n + 1) - (i - 1) * total / (n + 1);
        after[i] = hold > 1 ? (hold - 0.3) * refresh : hold ? 0.7 * refresh : 0;
    }
    const int own = total - n * total / (n + 1); // refreshes the frame before stays
    for (int i = 0; i < n; i++)
        at[i] = total > n ? (double)(own + i * total / (n + 1)) / total : (double)(i + 1) / (n + 1);
}
