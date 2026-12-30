// The bridge's heap pools' memory policy: empty heaps given back, the budget and the governor's target, and
// how many empty heaps each pool keeps. Included by tools/macos/metal-bridge.sh where these stood.
// Bytes of empty heaps given back since the start (the governor's line, entry 20).
static _Atomic u64 pruned_bytes;
static void prune_heap_pool_locked(NSMutableArray<id<MTLHeap>> *pool, NSUInteger keep)
{
    if (!pool || pool.count <= keep) return;
    int removed = 0;
    for (NSInteger k = (NSInteger)pool.count - 1; k >= 0 && pool.count > keep; k--) {
        id<MTLHeap> eh = pool[(NSUInteger)k];
        if (eh.usedSize == 0) {
            atomic_fetch_add(&pruned_bytes, (u64)eh.size);
            unresident(eh);
            [pool removeObjectAtIndex:(NSUInteger)k];
            removed = 1;
        }
    }
    if (removed && (pool == tex_heaps || pool == rt_heaps)) {
        atomic_fetch_add_explicit(&tex_heap_free_gen, 1, memory_order_release);
    }
}

// Memory policy (24 GB Macs): WINMAC_METAL_BUDGET_GB caps the device's
// allocated size. Above it, empty heaps are given back at once (keep 0) instead
// of staying resident. WINMAC_METAL_KEEP_HEAPS=<tex>,<rt>,<buf> sets how many
// empty heaps each pool keeps below the budget (default 2,1,2).
static double budget_gb(void)
{
    static double v = -1;
    if (v < 0) { const char *e = getenv("WINMAC_METAL_BUDGET_GB"); v = e ? atof(e) : 0; }
    return v;
}
// WINMAC_METAL_GOVERNOR=1: the target the layer aims to keep the device's allocated size under, in bytes, as the
// caller last gave it (entry 20); 0: none. Above it empty heaps are given back at once, as above the budget.
static _Atomic u64 governor_target;
// What the residency set holds, 0 unless WINMAC_METAL_GOVERNOR_RESIDENT=1 (winmac-gpu metal/governor.rs says why it is
// then, with 3 GiB beside it, the use the governor goes by). The last figure read where another thread has the set: nobody waits for it.
static u64 governor_resident(void)
{
    static dispatch_once_t once;
    static bool on;
    static _Atomic u64 last;
    dispatch_once(&once, ^{ const char *e = getenv("WINMAC_METAL_GOVERNOR_RESIDENT"); on = e && *e && strcmp(e, "0") != 0; });
    if (!on) return 0;
    if (os_unfair_lock_trylock(&residency_lock)) {
        atomic_store(&last, residency.allocatedSize);
        os_unfair_lock_unlock(&residency_lock);
    }
    return atomic_load(&last);
}
static u64 governor_use(void)
{
    u64 allocated = device.currentAllocatedSize, resident = governor_resident();
    const u64 beside = 3ull << 30;      // BESIDE there
    return resident && resident + beside < allocated ? resident + beside : allocated;
}
// Past fifteen sixteenths of what macOS lets the device use, on any Mac and with no switch: work that needs more is
// ended with "out of memory" (iogpu=8), so what costs the picture nothing goes first.
static int memory_tight(void)
{
    static u64 most;
    if (!most) most = device.recommendedMaxWorkingSetSize;
    return most && governor_use() > most / 16 * 15;
}
static int over_budget(void)
{
    double b = budget_gb();
    u64 t = atomic_load(&governor_target);
    if (b <= 0 && !t) return 0;
    u64 now = governor_use();
    return (b > 0 && now / 1073741824.0 > b) || (t && now > t);
}
static void keep_heaps(NSUInteger out[3])
{
    static NSUInteger k[3] = {2, 1, 2};
    static int init;
    if (!init) {
        init = 1;
        const char *e = getenv("WINMAC_METAL_KEEP_HEAPS");
        if (e) sscanf(e, "%lu,%lu,%lu", (unsigned long *)&k[0], (unsigned long *)&k[1], (unsigned long *)&k[2]);
    }
    int over = over_budget();
    for (int i = 0; i < 3; i++) out[i] = over ? 0 : k[i];
}

static void prune_empty_tex_heaps(void)
{
    static _Atomic u64 last_say;
    if (getenv("WINMAC_METAL_MEMLOG")) {
        u64 n = now_ns(), l = atomic_load(&last_say);
        if (n - l > 5000000000ull) { atomic_store(&last_say, n); say_memory("periodic"); tex_census_say(); }
    }
    NSUInteger keep[3];
    keep_heaps(keep);
    os_unfair_lock_lock(&tex_heap_lock);
    prune_heap_pool_locked(tex_heaps, keep[0]);
    prune_heap_pool_locked(rt_heaps, keep[1]);
    os_unfair_lock_unlock(&tex_heap_lock);
    os_unfair_lock_lock(&buf_heap_lock);
    prune_heap_pool_locked(buf_heaps, keep[2]);
    os_unfair_lock_unlock(&buf_heap_lock);
    if (as_heaps) {
        os_unfair_lock_lock(&as_heap_lock);
        prune_heap_pool_locked(as_heaps, over_budget() ? 0 : 1);
        os_unfair_lock_unlock(&as_heap_lock);
    }
}
