// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
// m2pro, WINMAC_METAL_GPU_WORK=1 with WINMAC_METAL_GPU_TIMES=1 (a diagnostic, Metal 4 queue): beside each compute program's time in
// the last 5 s, how many threads its encoders' indirect dispatches asked for, and for how much of that time the GPU was also in a run
// of ray-structure builds (WINMAC_MTL4_RT_M3) or in a render pass. Longer with the same threads and nothing beside it: the work
// itself costs more. More threads: the title asks for more. The arguments are read once the submission is done: where the title has
// written the next frame's over them by then, those count.
struct gw_ask { const uint32_t *args; uint64_t tg; int rec; };
struct gw_list { int n, cap; struct gw_ask *a; };
struct gw_span { double a, b; };
struct gw_enc { struct gw_span s; u64 pipe, threads; int kind, asks; };
#define GW_ENCS 32768
#define GW_RUNS 1024
static os_unfair_lock gw_lock = OS_UNFAIR_LOCK_INIT;
static struct { struct gw_enc *e; int n; struct gw_span runs[GW_RUNS]; int runs_n; u64 last_ns; } gw;

static int gw_on(void)
{
    static int on = -1;
    if (on < 0) { const char *e = getenv("WINMAC_METAL_GPU_WORK"); on = e && atoi(e) == 1 && gt_env_level() > 0; }
    return on;
}
static void gw_note(struct gw_list **l, int rec, const void *args, uint64_t tg)
{
    if (!args) return;
    if (!*l) *l = calloc(1, sizeof **l);
    struct gw_list *p = *l;
    if (!p) return;
    if (p->n == p->cap) {
        int cap = p->cap ? 2 * p->cap : 256;
        struct gw_ask *a = realloc(p->a, (size_t)cap * sizeof *a);
        if (!a) return;
        p->a = a; p->cap = cap;
    }
    p->a[p->n++] = (struct gw_ask){ args, tg, rec };
}
static void gw_free(struct gw_list *l) { if (l) { free(l->a); free(l); } }
static void gw_run(double a, double b)
{
    if (!gw_on() || !(b > a)) return;
    os_unfair_lock_lock(&gw_lock);
    if (gw.runs_n < GW_RUNS) gw.runs[gw.runs_n++] = (struct gw_span){ a, b };
    os_unfair_lock_unlock(&gw_lock);
}
static int gw_by_start(const void *x, const void *y)
{
    double a = ((const struct gw_span *)x)->a, b = ((const struct gw_span *)y)->a;
    return a < b ? -1 : a > b;
}
// Sorted, those that touch made one.
static int gw_union(struct gw_span *s, int n)
{
    qsort(s, (size_t)n, sizeof *s, gw_by_start);
    int m = 0;
    for (int i = 0; i < n; i++) {
        if (m && s[i].a <= s[m - 1].b) { if (s[i].b > s[m - 1].b) s[m - 1].b = s[i].b; }
        else s[m++] = s[i];
    }
    return m;
}
// How much of `x` lies in the spans of a union.
static double gw_shared(struct gw_span x, const struct gw_span *s, int n)
{
    int lo = 0, hi = n;
    while (lo < hi) { int mid = (lo + hi) / 2; if (s[mid].b <= x.a) lo = mid + 1; else hi = mid; }
    double t = 0;
    for (; lo < n && s[lo].a < x.b; lo++) t += (s[lo].b < x.b ? s[lo].b : x.b) - (s[lo].a > x.a ? s[lo].a : x.a);
    return t;
}
static void gw_say(void)
{
    struct gw_span *r = malloc((size_t)(gw.n + 1) * sizeof *r);
    if (!r) return;
    int rn = 0, pn = 0;
    for (int i = 0; i < gw.n; i++) if (gw.e[i].kind == 1) r[rn++] = gw.e[i].s;
    rn = gw_union(r, rn);
    gw.runs_n = gw_union(gw.runs, gw.runs_n);
    static struct { u64 pipe, threads; int encs, asks; double ms, runs, render, most; } p[512];
    memset(p, 0, sizeof p);
    for (int i = 0; i < gw.n; i++) {
        const struct gw_enc *e = &gw.e[i];
        if (e->kind != 0 || !e->pipe) continue;
        int k = 0;
        while (k < pn && p[k].pipe != e->pipe) k++;
        if (k == pn) { if (pn == 512) continue; p[pn++].pipe = e->pipe; }
        double ms = (e->s.b - e->s.a) * 1e3;
        p[k].encs++; p[k].asks += e->asks; p[k].threads += e->threads; p[k].ms += ms;
        p[k].runs += 1e3 * gw_shared(e->s, gw.runs, gw.runs_n); p[k].render += 1e3 * gw_shared(e->s, r, rn);
        if (ms > p[k].most) p[k].most = ms;
    }
    for (int shown = 0; shown < 16; shown++) {
        int best = -1;
        for (int k = 0; k < pn; k++) if (p[k].ms > 0 && (best < 0 || p[k].ms > p[best].ms)) best = k;
        if (best < 0) break;
        fprintf(stderr, "winmac_metal:   work %#llx: %.1f ms in %d encoders (longest %.1f), %.3f M threads in %d indirect dispatches; beside builds %.1f ms, beside render %.1f ms\n",
                p[best].pipe, p[best].ms, p[best].encs, p[best].most, p[best].threads / 1e6, p[best].asks, p[best].runs, p[best].render);
        p[best].ms = 0;
    }
    free(r);
}
// A submission's encoders, done: their ticks put on the host's clock by the submission's own end (`end`, in seconds).
static void gw_account(const uint64_t *t, const struct gt_rec *rec, int n, double end, const struct gw_list *l)
{
    if (!gw_on() || !(end > 0) || n <= 0) return;
    static double tick;
    if (!(tick > 0)) { if (@available(macOS 26.0, *)) { uint64_t f = [device queryTimestampFrequency]; if (f) tick = 1.0 / (double)f; } }
    uint64_t last = 0;
    for (int i = 0; i < n; i++) if (t[2 * i + 1] != ~0ull && t[2 * i + 1] > last) last = t[2 * i + 1];
    if (!last || !(tick > 0)) return;
    os_unfair_lock_lock(&gw_lock);
    if (!gw.e) gw.e = malloc(GW_ENCS * sizeof *gw.e);
    int from = gw.n;
    for (int i = 0; gw.e && i < n && gw.n < GW_ENCS; i++) {
        uint64_t a = t[2 * i], b = t[2 * i + 1];
        int good = a && a != ~0ull && b != ~0ull && b >= a;
        gw.e[gw.n++] = (struct gw_enc){ { good ? end - (double)(last - a) * tick : 0, good ? end - (double)(last - b) * tick : 0 }, good ? rec[i].pipe : 0, 0, good ? (int)rec[i].kind : 2, 0 };
    }
    for (int i = 0; l && i < l->n; i++) {
        const struct gw_ask *q = &l->a[i];
        if (from + q->rec >= gw.n) continue;
        uint64_t groups = (uint64_t)q->args[0] * q->args[1] * q->args[2];
        // (What another use of the memory left there is no count.)
        if (q->args[0] > 65535 || q->args[1] > 65535 || q->args[2] > 65535 || groups > 4000000) continue;
        gw.e[from + q->rec].threads += groups * q->tg; gw.e[from + q->rec].asks++;
    }
    u64 now = now_ns();
    if (now - gw.last_ns > 5000000000ull) {
        if (gw.last_ns) gw_say();
        gw.last_ns = now; gw.n = 0; gw.runs_n = 0;
    }
    os_unfair_lock_unlock(&gw_lock);
}
