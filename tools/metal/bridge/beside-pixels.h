// WINMAC_MTL4_BESIDE_PIXELS (Metal 4 command path): work in compute encoders starts while pixels of the passes before it
// are still being drawn, where nothing says that it has to wait. After Silica's switch of the same name (Silica Dev,
// GPL-3.0-or-later); the geometry half and the notes are ours.
//
// Every compute encoder waited for all render passes before it. Two kinds need not:
// - BP_COMPUTE, the title's own dispatches: the title puts a barrier between a pass and a dispatch that depends on it.
// - BP_GEOMETRY, what this layer does for a pass's vertices before it (mesh draws as compute, WINMAC_METAL_MESH_PULL;
//   argument clamps; rectangles): it is the pass's vertex work, which on the console runs beside the pixels before it.
// Each waits after all when
// - a barrier with drawing before it and its stage after it stands in the stream (`bp_barrier`; the recorder also notes
//   those from one read to another, which are otherwise left out, and where a list begins),
// - a pass before it wrote to anything but its targets, or drew nothing (a clear the recorder kept until it was needed,
//   behind the barrier that was about it),
// - a submission begins, or a barrier over the whole queue is due.
// Anything else (copies, upscalers, clears, structures) waits as ever. All wait for the compute work before them, and so
// do later passes. A reason that comes up while such an encoder is open ends it, and the next one waits.
//
// 0 or unset: off. 1: both. compute, geometry: one of the two.
#ifndef WINMAC_BESIDE_PIXELS_H
#define WINMAC_BESIDE_PIXELS_H

enum { BP_COMPUTE = 1, BP_GEOMETRY = 2 };
// Bits of a K_BARRIER besides its stages (crates/winmac-gpu/src/list/metal.rs, SCOPE_PIXELS and SCOPE_NOTE).
#define BP_PIXELS (1ULL << 10) // of the drawing after it only the pixels wait
// The kinds that wait for the drawing before it. Such a barrier has no stages: it orders nothing by itself.
#define BP_NOTE(f) ((int)((f) >> 11) & (BP_COMPUTE | BP_GEOMETRY))

// Under `submit_lock`.
static int bp_due = BP_COMPUTE | BP_GEOMETRY; // the kinds whose next encoder waits for the pixels before it
static int bp_open;                           // the open compute encoder has not waited for them
static int bp_kind;                           // what is being encoded (0: neither kind)
static u64 bp_n[3];                           // encoders that did not wait, that were ended for one that waits, that waited

static int bp_mode(void)
{
    static int mode = -1;
    if (mode < 0) {
        const char *e = getenv("WINMAC_MTL4_BESIDE_PIXELS");
        mode = !e || !*e || !strcmp(e, "0") ? 0 : !strcmp(e, "compute") ? BP_COMPUTE : !strcmp(e, "geometry") ? BP_GEOMETRY
             : BP_COMPUTE | BP_GEOMETRY;
        if (mode) fprintf(stderr, "winmac_metal: compute work runs beside the pixels before it (WINMAC_MTL4_BESIDE_PIXELS=%s)\n", e);
    }
    return mode;
}

// A barrier's bits: stages before 0-3, after 4-7 (dispatch, copy, build, draw).
static void bp_barrier(u64 f)
{
    bp_due |= BP_NOTE(f);
    if (!(f & 8ULL)) return;
    if (f & (16ULL | 32ULL | 64ULL)) bp_due |= BP_COMPUTE;
    if ((f & 128ULL) && !(f & BP_PIXELS)) bp_due |= BP_GEOMETRY;
}

static int bp_may(void) { return bp_kind && (bp_mode() & bp_kind) && !(bp_due & bp_kind); }

static void bp_report(u64 now)
{
    static u64 last;
    if (!bp_mode() || now - last < 10000000000ull) return;
    if (last) fprintf(stderr, "winmac_metal: beside pixels (10 s): %llu encoders did not wait, %llu of them ended for work that does, %llu waited\n",
                      bp_n[0], bp_n[1], bp_n[2]);
    last = now;
    memset(bp_n, 0, sizeof(bp_n));
}
#endif
