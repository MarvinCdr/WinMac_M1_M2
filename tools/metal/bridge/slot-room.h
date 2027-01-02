// What the command slots of the Metal 4 queue keep beyond need. An allocator keeps through every reset the memory of the
// largest submission it ever held (tried on an M2 Pro: 3.22 MiB after 20,000 dispatches, and still after 100), and so
// does a slot's argument buffer. With the device nearly full (memory_tight) a slot gives both back when it
// is taken again, at most every five seconds: its last submission is done then. After HybridMac's tight-memory.h.
// WINMAC_METAL_SLOT_TRIM=<s> (off unless set; the memory saver asks for 60): also every so many seconds however full it is.
// On an M2 Pro the 32 slots held 841 MiB after a minute of play, and a 16 GB Mac is full long before "nearly full".
// Included by mtl4-cmd-submit.h; only the thread that holds submit_lock comes here.
static int memory_tight(void);
static _Atomic u64 slot_room_held[MTL4_CMD_RING], slot_room_given;
static int slot_room_due(int tight, u64 trim_ns, u64 now, u64 *last)
{
    if (!tight && trim_ns && !*last) *last = now;       // a slot's first use: it holds nothing yet
    if (tight ? *last && now - *last < 5000000000ull : !trim_ns || now - *last < trim_ns) return 0;
    *last = now;
    return 1;
}
static void slot_room(int slot, size_t want_tlab) API_AVAILABLE(macos(26.0))
{
    static u64 last[MTL4_CMD_RING], trim_ns = ~0ull;
    if (trim_ns == ~0ull) { const char *e = getenv("WINMAC_METAL_SLOT_TRIM"); trim_ns = (e ? strtoull(e, NULL, 10) : 0) * 1000000000ull; }
    u64 held = [(id<MTL4CommandAllocator>)mtl4_alloc[slot] allocatedSize];
    if (slot_room_due(memory_tight(), trim_ns, now_ns(), &last[slot])) {
        id<MTL4CommandAllocator> fresh = held > (1ull << 20) ? [device newCommandAllocator] : nil;
        if (fresh) {
            mtl4_alloc[slot] = fresh;
            atomic_fetch_add(&slot_room_given, held);
            held = fresh.allocatedSize;
        }
        if (mtl4_tlab_buf[slot] && mtl4_tlab_cap[slot] > 2 * want_tlab) {
            atomic_fetch_add(&slot_room_given, mtl4_tlab_cap[slot]);
            unresident(mtl4_tlab_buf[slot]);
            mtl4_tlab_buf[slot] = nil;      // the slot makes one of the size it wants
            mtl4_tlab_cap[slot] = 0;
        }
    }
    atomic_store(&slot_room_held[slot], held + mtl4_tlab_cap[slot]);
}
static void slot_room_say(void)
{
    u64 held = 0;
    for (int i = 0; i < MTL4_CMD_RING; i++) held += atomic_load(&slot_room_held[i]);
    fprintf(stderr, "winmac_metal: command slots hold %llu MiB; given back since the start %llu MiB; mesh pull ring %llu MiB\n",
            held >> 20, atomic_load(&slot_room_given) >> 20, pull_ring_buf ? (u64)pull_ring_buf.length >> 20 : 0ull);
}
