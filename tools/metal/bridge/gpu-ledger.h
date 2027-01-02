// WINMAC_METAL_GPU_LEDGER=<file> (diagnostic, off by default): what stood at which GPU address and when it was given back,
// written to the file at the first GPU error, or when a file <file>.now appears. macOS names the address of a page fault in its own report
// (/Library/Logs/DiagnosticReports/gpuEvent-wine-*.ips, bif0_fault.address); tools/macos/gpu-fault.py looks it up here.
// Lines: L address bytes class (in the residency set at the error) and + - e z seconds-before address bytes class serial
// (made resident; taken out; a resource inside a heap let go; wrapped and not resident yet), serial the last submission handed over by then;
// and n d: every buffer, texture, heap and ray structure Metal makes and ends, Apple's own frameworks' among them. Last, a
// texture's resource id: <file>.slots (`descriptor::metal::dump_slots`) has what each descriptor named at the error.
// Included by tools/macos/metal-bridge.sh before the residency functions.
#import <objc/runtime.h>
struct ledger_line { u64 ns, at, bytes, serial, view; const char *kind; char op; };
enum { LEDGER = 1 << 20 };
static struct ledger_line *ledger;
static _Atomic u64 ledger_n;
static _Atomic u64 *ledger_serial;  // the Metal 4 path's last submission, once it has one
static u64 ledger_address(__unsafe_unretained id object)
{
    // Heaps, textures and ray structures have it too, without saying so in the headers: a diagnostic may ask.
    return [object respondsToSelector:@selector(gpuAddress)] ? [(id<MTLBuffer>)object gpuAddress] : 0;
}
static void ledger_write(id<MTLResidencySet> set);
static void ledger_line_at(char op, __unsafe_unretained id object, u64 at)
{
    u64 bytes = [object respondsToSelector:@selector(allocatedSize)] ? [(id<MTLAllocation>)object allocatedSize] : 0;
    ledger[atomic_fetch_add(&ledger_n, 1) & (LEDGER - 1)] = (struct ledger_line){ now_ns(), at, bytes, ledger_serial ? atomic_load(ledger_serial) : 0,
        [object conformsToProtocol:@protocol(MTLTexture)] ? [(id<MTLTexture>)object gpuResourceID]._impl : 0, object_getClassName(object), op };
}
// `class`'s method `name` does as before and notes what it gives back; its class's `dealloc` notes the end.
static void ledger_ends(Class class)
{
    static Class seen[32]; static int n; static os_unfair_lock lock = OS_UNFAIR_LOCK_INIT;
    os_unfair_lock_lock(&lock);
    for (int i = 0; i < n; i++) if (seen[i] == class) { os_unfair_lock_unlock(&lock); return; }
    if (n == 32) { os_unfair_lock_unlock(&lock); return; }
    seen[n++] = class;
    SEL name = sel_registerName("dealloc");
    Method m = class_getInstanceMethod(class, name);
    void (*was)(void *, SEL) = (void (*)(void *, SEL))method_getImplementation(m);
    IMP now = imp_implementationWithBlock(^(void *object) {
        // Unretained: a retain and release here could end the object again.
        __unsafe_unretained id ending = (__bridge __unsafe_unretained id)object;
        @autoreleasepool { ledger_line_at('d', ending, ledger_address(ending)); }
        was(object, name);
    });
    if (!class_addMethod(class, name, now, method_getTypeEncoding(m))) method_setImplementation(m, now);
    os_unfair_lock_unlock(&lock);
}
static void *ledger_made(void *made, u64 at)
{
    if (!made) return made;
    id object = (__bridge id)made;
    ledger_line_at('n', object, at ?: ledger_address(object));
    ledger_ends(object_getClass(object));
    return made;
}
static void ledger_follow(Class class, const char *name, IMP (^with)(IMP was, SEL name))
{
    Method m = class_getInstanceMethod(class, sel_registerName(name));
    if (!m) return;
    IMP now = with(method_getImplementation(m), method_getName(m));
    if (!class_addMethod(class, method_getName(m), now, method_getTypeEncoding(m))) method_setImplementation(m, now);
}
static void ledger_start(void)
{
    Class d = object_getClass(device);
    IMP (^one)(IMP, SEL) = ^(IMP was, SEL n) { return imp_implementationWithBlock(^(void *me, void *a) {
        return ledger_made(((void *(*)(void *, SEL, void *))was)(me, n, a), 0); }); };
    IMP (^two)(IMP, SEL) = ^(IMP was, SEL n) { return imp_implementationWithBlock(^(void *me, void *a, u64 b) {
        return ledger_made(((void *(*)(void *, SEL, void *, u64))was)(me, n, a, b), 0); }); };
    IMP (^four)(IMP, SEL) = ^(IMP was, SEL n) { return imp_implementationWithBlock(^(void *me, void *a, u64 b, u64 c, void *e) {
        return ledger_made(((void *(*)(void *, SEL, void *, u64, u64, void *))was)(me, n, a, b, c, e), 0); }); };
    IMP (^surface)(IMP, SEL) = ^(IMP was, SEL n) { return imp_implementationWithBlock(^(void *me, void *a, void *b, u64 c) {
        return ledger_made(((void *(*)(void *, SEL, void *, void *, u64))was)(me, n, a, b, c), 0); }); };
    IMP (^over)(IMP, SEL) = ^(IMP was, SEL n) { return imp_implementationWithBlock(^(void *me, void *a, u64 b, u64 c) {
        return ledger_made(((void *(*)(void *, SEL, void *, u64, u64))was)(me, n, a, b, c), ledger_address((__bridge id)me) + b); }); };
    ledger_follow(d, "newBufferWithLength:options:", two);
    ledger_follow(d, "newBufferWithBytes:length:options:", surface);
    ledger_follow(d, "newBufferWithBytesNoCopy:length:options:deallocator:", four);
    ledger_follow(d, "newTextureWithDescriptor:", one);
    ledger_follow(d, "newTextureWithDescriptor:iosurface:plane:", surface);
    ledger_follow(d, "newHeapWithDescriptor:", one);
    ledger_follow(d, "newAccelerationStructureWithSize:", one);
    id<MTLBuffer> b = [device newBufferWithLength:16 options:MTLResourceStorageModeShared];
    ledger_follow(object_getClass(b), "newTextureWithDescriptor:offset:bytesPerRow:", over);
    // Views and textures inside a heap take resource ids too, and ids are used again: without them a live view looks like a dead texture.
    IMP (^view)(IMP, SEL) = ^(IMP was, SEL n) { return imp_implementationWithBlock(^(void *me, u64 f, u64 t, NSRange l, NSRange s, MTLTextureSwizzleChannels w) {
        return ledger_made(((void *(*)(void *, SEL, u64, u64, NSRange, NSRange, MTLTextureSwizzleChannels))was)(me, n, f, t, l, s, w), 0); }); };
    IMP (^format)(IMP, SEL) = ^(IMP was, SEL n) { return imp_implementationWithBlock(^(void *me, u64 f) {
        return ledger_made(((void *(*)(void *, SEL, u64))was)(me, n, f), 0); }); };
    MTLTextureDescriptor *td = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:MTLPixelFormatR8Unorm width:16 height:16 mipmapped:NO];
    td.storageMode = MTLStorageModePrivate;
    id<MTLTexture> t = [device newTextureWithDescriptor:td];
    ledger_follow(object_getClass(t), "newTextureViewWithPixelFormat:textureType:levels:slices:swizzle:", view);
    ledger_follow(object_getClass(t), "newTextureViewWithPixelFormat:", format);
    MTLHeapDescriptor *hd = [MTLHeapDescriptor new];
    hd.type = MTLHeapTypePlacement; hd.size = 1 << 16; hd.storageMode = MTLStorageModePrivate;
    id<MTLHeap> h = [device newHeapWithDescriptor:hd];
    ledger_follow(object_getClass(h), "newTextureWithDescriptor:offset:", two);
}
static void *ledger_waits(void *asked)
{
    while (access(asked, F_OK)) usleep(50000);
    ledger_write(residency);
    return NULL;
}
static void ledger_note(char op, id object)
{
    static dispatch_once_t once;
    dispatch_once(&once, ^{
        const char *path = getenv("WINMAC_METAL_GPU_LEDGER");
        if (path && *path) { ledger = calloc(LEDGER, sizeof(*ledger)); ledger_start();
            static char asked[1024]; snprintf(asked, sizeof asked, "%s.now", path);
            pthread_t t; pthread_create(&t, NULL, ledger_waits, asked); }
    });
    if (ledger && object) ledger_line_at(op, object, ledger_address(object));
}
static void ledger_write(id<MTLResidencySet> set)
{
    static _Atomic int done;
    if (!ledger || atomic_exchange(&done, 1)) return;
    FILE *f = fopen(getenv("WINMAC_METAL_GPU_LEDGER"), "w");
    if (!f) return;
    u64 now = now_ns(), n = atomic_load(&ledger_n);
    if (os_unfair_lock_trylock(&residency_lock)) {
        for (id<MTLAllocation> a in set.allAllocations)
            fprintf(f, "L %llx %llu %s\n", ledger_address(a), (u64)a.allocatedSize, object_getClassName(a));
        os_unfair_lock_unlock(&residency_lock);
    }
    for (u64 i = n > LEDGER ? n - LEDGER : 0; i < n; i++) {
        struct ledger_line *l = &ledger[i & (LEDGER - 1)];
        fprintf(f, "%c %.3f %llx %llu %s %llu %llx\n", l->op, (now - l->ns) / 1e9, l->at, l->bytes, l->kind ?: "?", l->serial, l->view);
    }
    fclose(f);
}
