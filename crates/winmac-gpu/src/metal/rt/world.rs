// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
//! m2pro, `WINMAC_METAL_RT_WORLD=1`: the merged world. A GPU that walks structures in software spends most of a ray's time going in
//! and out of the instances whose boxes overlap. The title's top levels get a second form beside the plain one ([`Variant`]): its
//! largest standing objects are one bottom level, each of their geometries a geometry of it, and the rest are instances as before.
//! What a hit is of comes out of a table, an entry a geometry (`winmac_shader::emit::queries::SLOT_WORLD`). Only the translated
//! queries whose stepping code can stand for the host's trace it, every triangle a candidate: it steps over what is gone, what the
//! mask leaves out and back faces, and takes what is opaque; every other query has the plain level.
//!
//! It has two layers, a merged level each: the base holds what stood when it was built, the fresh one what came to stand since. A
//! few hundred objects apart cost a ray nearly all it gained; as a second level they do not, and only that small one is built again
//! as the player moves. Both are built over the positions' pool on a queue of their own, by a thread ([`prepare`]), while those
//! before them serve: an object that moved or came since is an instance of its own, one that went an entry no ray meets.
//! The tiny ones are a third layer, built with every top level: the shade of the trees is a square each that turns with the sun, a
//! fifth of the instances, and never stands.

use super::*;
use winmac_shader::emit::queries;

/// Dwords of a table's entry (`winmac_shader::emit::queries::WORLD_ENTRY`).
const ENTRY: usize = 16;
/// A top level of fewer instances is not merged.
const LEAST: usize = 200;
/// The most triangles of a world, the largest boxes first (the title's fullest top levels had 2.3 M): 70 bytes each once
/// compacted, 170 while it is built.
const TRIANGLES: u64 = 4_000_000;
/// The most triangles of an object of the live layer, and the fewest objects of one.
const TINY: u64 = 8;
const FEW: usize = 16;
/// How far apart an object's place and its place in the world may be, in metres: the title gives both relative to an origin
/// that moves, rounded.
const NEAR: f32 = 2e-3;

/// An instance as it stands in a top level: which copy of positions, turned how, where.
#[derive(Clone)]
struct Placement {
    range: Arc<Range>,
    turn: [u32; 9],
    at: [f32; 3],
}

impl Placement {
    fn key(&self) -> u64 {
        let mut h = Mix::default();
        std::hash::Hasher::write_u64(&mut h, Arc::as_ptr(&self.range) as u64);
        self.turn.iter().for_each(|&w| std::hash::Hasher::write_u64(&mut h, u64::from(w)));
        std::hash::Hasher::finish(&h)
    }
    fn same(&self, other: &Placement) -> bool {
        Arc::ptr_eq(&self.range, &other.range) && self.turn == other.turn
    }
    /// The geometry transform that puts it in the world, and whether it mirrors.
    fn matrix(&self) -> ([u32; 12], bool) {
        let t = self.turn.map(f32::from_bits);
        let across = t[0] * (t[4] * t[8] - t[5] * t[7]) - t[1] * (t[3] * t[8] - t[5] * t[6]) + t[2] * (t[3] * t[7] - t[4] * t[6]);
        let m = std::array::from_fn(|i| if i % 4 == 3 { self.at[i / 4].to_bits() } else { self.turn[i / 4 * 3 + i % 4] });
        (m, across < 0.0)
    }
}

/// The geometries of the object at `p`, appended to `words`, its matrix being at `matrix` (buffer, offset).
fn geometries(p: &Placement, matrix: (Handle, u64), words: &mut Vec<RtGeometry>) -> Option<()> {
    let (pool, head) = (pool()?, header(&p.range)?);
    let at = p.range.at + 4 * (head.len() as u64 + 1);
    for t in head.windows(2) {
        let n = u64::from(t[1] - t[0]);
        words.push([pool.buffer.handle(), at + 36 * u64::from(t[0]), 12, FLOAT3, 0, 0, 0, n, 0, matrix.0, matrix.1, 36 * n, 0]);
    }
    Some(())
}

/// Placements to find others in.
struct Layout {
    items: Vec<Placement>,
    by: Mixed<u64, Vec<u32>>,
}

impl Layout {
    fn new(items: Vec<Placement>) -> Self {
        let mut by: Mixed<u64, Vec<u32>> = Mixed::default();
        for (i, p) in items.iter().enumerate() {
            by.entry(p.key()).or_default().push(i as u32);
        }
        Layout { items, by }
    }

    /// How far the title's origin has moved since: the median over the first placements that can be only one of these.
    fn moved<'a>(&self, now: impl Iterator<Item = &'a Placement>) -> Option<[f32; 3]> {
        let mut far: Vec<[f32; 3]> = now
            .filter_map(|p| match self.by.get(&p.key())?.as_slice() {
                [one] if self.items[*one as usize].same(p) => Some(std::array::from_fn(|k| p.at[k] - self.items[*one as usize].at[k])),
                _ => None,
            })
            .take(65)
            .collect();
        if far.is_empty() {
            return None;
        }
        Some(std::array::from_fn(|k| {
            far.sort_by(|a, b| a[k].total_cmp(&b[k]));
            far[far.len() / 2][k]
        }))
    }

    /// The item `p` is, the origin having moved by `by`, among those not `taken` yet.
    fn find(&self, p: &Placement, by: [f32; 3], taken: &mut [bool]) -> Option<usize> {
        let found = self.by.get(&p.key())?.iter().map(|&i| i as usize).find(|&i| {
            let it = &self.items[i];
            !taken[i] && it.same(p) && (0..3).all(|k| (p.at[k] - by[k] - it.at[k]).abs() <= NEAR)
        })?;
        taken[found] = true;
        Some(found)
    }
}

/// A merged level the GPU has built: a layer.
struct World {
    layout: Layout,
    /// Each item's first geometry.
    first: Vec<u32>,
    geometries: u32,
    object: Arc<Object>,
    made: Instant,
}

/// The form of a top level that the queries of the merged world trace.
pub(super) struct Variant {
    data: Arc<Buffer>,
    #[allow(dead_code)]
    object: Arc<Object>,
    #[allow(dead_code)]
    layers: [Option<Arc<World>>; 2],
    #[allow(dead_code)]
    live: Option<Arc<Object>>,
    /// The table's GPU address.
    pub(super) table: u64,
}

impl Variant {
    pub(super) fn header(&self) -> u64 {
        self.data.gpu
    }
}

type Resting = Vec<(Arc<Object>, Option<u64>)>;

/// What is kept of one of the title's top levels, by the address it builds it at.
#[derive(Default)]
struct Role {
    /// Its variants' objects, each with the frame nothing held it any more in: built into again once the GPU is done with it.
    tops: Resting,
    /// The live layers', the same way.
    lives: Resting,
    /// The base and the fresh layer.
    layers: [Option<Arc<World>>; 2],
    /// The placements some time ago: what stands there still is what a world is made of.
    before: Option<(Instant, Arc<Layout>)>,
    asked: Option<Instant>,
}

static ROLES: Mutex<BTreeMap<u64, Role>> = Mutex::new(BTreeMap::new());
/// Layers the GPU has built and no top level has taken yet: whose, and which of the two.
static MADE: Mutex<Vec<(u64, usize, Arc<World>)>> = Mutex::new(Vec::new());
static PREPARING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Since the last line: top levels; instances; of them in the base and in the fresh layer, and with no copy; bases and fresh
/// layers built; their GPU microseconds; failed; instances in the live layer.
static COUNTS: [AtomicU64; 10] = [const { AtomicU64::new(0) }; 10];
/// Of the last look: instances with a copy, those that stood, those that fit; the last base's MiB.
static LAST: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

pub(super) fn say() {
    let c: [u64; 10] = std::array::from_fn(|i| COUNTS[i].swap(0, Ordering::Relaxed));
    if c[0] > 0 {
        let share = |n: u64| 100.0 * n as f64 / c[1].max(1) as f64;
        let [now, still, fit, mib] = std::array::from_fn(|i| LAST[i].load(Ordering::Relaxed));
        tracing::info!(
            "metal rt: merged world: {} top levels, {:.0} instances each, {:.0} % of them in it ({:.0} base, {:.0} fresh, {:.0} live; {:.0} with no copy); last look: {now}, {still} stood, {fit} fit; built bases {} ({mib} MiB), fresh {} ({:.1} ms of GPU), failed {}",
            c[0], c[1] as f64 / c[0] as f64, share(c[2] + c[3] + c[9]), share(c[2]), share(c[3]), share(c[9]), share(c[4]), c[5], c[6], c[7] as f64 / 1e3, c[8]
        );
    }
}

/// `WINMAC_METAL_RT_WORLD_AB=<seconds>` (a diagnostic, off unless set): by turns so long the world is left out, every object an
/// instance of its own for the same programs, and said at each turn: its cost and its picture side by side, in one place.
fn left_out() -> bool {
    static EVERY: OnceLock<u64> = OnceLock::new();
    static FROM: OnceLock<Instant> = OnceLock::new();
    static TURN: AtomicU64 = AtomicU64::new(u64::MAX);
    let every = *EVERY.get_or_init(|| std::env::var("WINMAC_METAL_RT_WORLD_AB").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0));
    if every == 0 {
        return false;
    }
    let turn = FROM.get_or_init(Instant::now).elapsed().as_secs() / every;
    let out = turn % 2 == 1;
    if TURN.swap(turn, Ordering::Relaxed) != turn {
        tracing::info!("WINMAC_METAL_RT_WORLD_AB: turn {turn}: the merged world is {}", if out { "left out" } else { "in" });
    }
    out
}

/// The geometries of a copy, from its header: their first triangles, and the triangles after the last.
fn header(range: &Range) -> Option<&'static [u32]> {
    let p = pool()?;
    // SAFETY: the copy's range lies in the pool, which is never freed; its header was written before the range was handed out
    // and stays while something holds the range, as the callers do.
    unsafe {
        let head = p.buffer.at.add(range.at as usize).cast::<u32>();
        let n = head.read() as usize;
        (4 * (n as u64 + 2) <= range.len).then(|| std::slice::from_raw_parts(head.add(1), n + 1))
    }
}

struct Seen {
    index: u32,
    mask: u32,
    id: u64,
    placement: Option<Placement>,
    geometries: u32,
    /// Its geometries' layouts (`super::layout`): the fifth word, opaque.
    shape: Arc<Built>,
}

/// The second form of the top level `job` describes, its build recorded into `stream`. `None` without memory: the queries that
/// need it then meet nothing.
pub(super) fn variant(m: &'static Metal, stream: &mut Stream, job: &Job, usage: u64) -> Option<Arc<Variant>> {
    let mut seen: Vec<Seen> = Vec::with_capacity(job.instances.len());
    {
        let map = map_read();
        for (i, d) in job.instances.iter().enumerate() {
            let bottom = u64::from(d[14]) | u64::from(d[15]) << 32;
            let Some(b) = map.get(&bottom).filter(|b| bottom != 0 && !b.top && !b.empty) else { continue };
            let transform: [u32; 12] = std::array::from_fn(|k| d[k]);
            if d[12] >> 24 == 0 || !transform_finite_and_bounded(&transform) {
                continue;
            }
            let placement = b.positions.as_ref().map(|r| Placement {
                range: r.clone(),
                turn: std::array::from_fn(|k| d[k / 3 * 4 + k % 3]),
                at: [d[3], d[7], d[11]].map(f32::from_bits),
            });
            seen.push(Seen { index: i as u32, mask: d[12] >> 24, id: b.object.id, placement, geometries: b.shape.len().max(1) as u32, shape: b.clone() });
        }
    }
    let mut roles = ROLES.lock().unwrap_or_else(|e| e.into_inner());
    let role = roles.entry(job.dest).or_default();
    for (_, layer, made) in MADE.lock().unwrap_or_else(|e| e.into_inner()).extract_if(.., |w| w.0 == job.dest) {
        role.layers[layer] = Some(made);
    }
    if seen.len() < LEAST {
        role.layers = [None, None];
        role.before = None;
    }
    let placements = || seen.iter().filter_map(|s| s.placement.as_ref());
    // Which layer's object each instance is: the base's before the fresh one's, which a new base has taken in.
    let mut of: Vec<Option<(usize, usize)>> = vec![None; seen.len()];
    let mut layers: [Option<Arc<World>>; 2] = [None, None];
    let mut by = [[0.0f32; 3]; 2];
    let mut merged = [0usize; 2];
    let out = seen.len() >= LEAST && left_out();
    for l in 0..if out { 0 } else { 2 } {
        let Some(w) = role.layers[l].clone() else { continue };
        let Some(far) = w.layout.moved(placements()) else { continue };
        let mut taken = vec![false; w.layout.items.len()];
        let mut found = Vec::new();
        for (i, s) in seen.iter().enumerate().filter(|(i, _)| of[*i].is_none()) {
            found.extend(s.placement.as_ref().and_then(|p| w.layout.find(p, far, &mut taken)).map(|k| (i, k)));
        }
        // (A fresh layer mostly of what went, or is in the base by now, costs more than it gives.)
        if found.is_empty() || l == 1 && 3 * found.len() < w.layout.items.len() {
            continue;
        }
        merged[l] = found.len();
        for (i, k) in found {
            of[i] = Some((l, k));
        }
        by[l] = far;
        layers[l] = Some(w);
    }
    if layers[1].is_none() && !out {
        role.layers[1] = None;
    }

    // The live layer: the tiny ones whose copies the GPU has written in a frame that is done.
    let done = super::super::memory::finished_frame();
    let mut live: Vec<(usize, &Placement)> = Vec::new();
    for (i, s) in seen.iter().enumerate().filter(|(i, _)| of[*i].is_none()) {
        live.extend(s.placement.as_ref().filter(|p| (1..=TINY).contains(&p.range.triangles) && p.range.born < done && header(&p.range).is_some()).map(|p| (i, p)));
    }
    if live.len() < FEW || out {
        live.clear();
    }
    let mut live_first = Vec::with_capacity(live.len());
    let mut live_geometries = 0;
    for (k, (i, p)) in live.iter().enumerate() {
        of[*i] = Some((2, k));
        live_first.push(live_geometries);
        live_geometries += header(&p.range)?.len() as u32 - 1;
    }

    let most = (seen.len() - merged[0] - merged[1] - live.len() + 3).next_multiple_of(64);
    let count = |l: usize| layers[l].as_ref().map_or(0, |w| w.geometries);
    let starts = [0, count(0), count(0) + count(1)];
    let base = starts[2] + live_geometries;
    let entries = base as usize + seen.iter().zip(&of).filter(|x| x.1.is_none()).map(|x| x.0.geometries as usize).sum::<usize>();
    let table_at = (records_at(most) + 72 * most).next_multiple_of(256);
    let matrices_at = table_at + 4 * ENTRY * entries.max(1);
    let mut desc = [RtDesc { top: 1, count: most as u64, usage, ..Default::default() }];
    if !m.structure_sizes(&mut desc) || desc[0].size == 0 {
        return None;
    }
    let data = Buffer::new(m, matrices_at + 48 * live.len())?;
    let object = resting(&mut role.tops, m, desc[0].size)?;
    let mut live_object = None;
    if !live.is_empty() {
        let mut words: Vec<RtGeometry> = Vec::with_capacity(live_geometries as usize);
        for (k, (_, p)) in live.iter().enumerate() {
            data.write(matrices_at + 48 * k, &p.matrix().0);
            geometries(p, (data.handle, (matrices_at + 48 * k) as u64), &mut words)?;
        }
        let mut desc = [RtDesc { top: 0, count: words.len() as u64, geometries: words.as_ptr() as u64, usage: 2, ..Default::default() }];
        if !m.structure_sizes(&mut desc) || desc[0].size == 0 {
            return None;
        }
        let object = resting(&mut role.lives, m, desc[0].size)?;
        stream.build_bottom(object.handle, 2, desc[0].scratch, 0, &words);
        live_object = Some(object);
    }

    let mut table = vec![[0u32; ENTRY]; entries.max(1)];
    let mut records: Vec<Record> = Vec::with_capacity(most);
    let mut firsts: Vec<u32> = Vec::with_capacity(most);
    // (A layer's mask is all of its objects': a ray that sees none of them steps over it.)
    let mut masks = [0u32; 3];
    for (s, of) in seen.iter().zip(&of) {
        if let Some((l, _)) = of {
            masks[*l] |= s.mask;
        }
    }
    for l in 0..3 {
        let Some(bottom) = (if l < 2 { layers[l].as_ref().map(|w| w.object.id) } else { live_object.as_ref().map(|o| o.id) }) else { continue };
        let by = if l < 2 { by[l] } else { [0.0; 3] };
        let transform = [1.0, 0.0, 0.0, by[0], 0.0, 1.0, 0.0, by[1], 0.0, 0.0, 1.0, by[2]].map(f32::to_bits);
        records.push(Record { transform, options: 0, mask: masks[l], table: 0, user: 0, bottom });
        firsts.push(starts[l]);
    }
    let mut next = base;
    for (s, of) in seen.iter().zip(&of) {
        let d = &job.instances[s.index as usize];
        let transform: [u32; 12] = std::array::from_fn(|k| d[k]);
        // (Metal tells a triangle's facing before its instance's transform and after its geometry's: a merged object that the
        // transform mirrors, or whose instance turns the winding round, faces the other way.)
        let (first, turned) = match of {
            Some((l, i)) => {
                let mirrored = s.placement.as_ref().is_some_and(|p| p.matrix().1);
                (starts[*l] + if *l < 2 { layers[*l].as_ref()?.first[*i] } else { live_first[*i] }, mirrored != (d[13] >> 24 & 2 != 0))
            }
            None => {
                records.push(Record { transform, options: d[13] >> 24 & 0xF, mask: s.mask, table: 0, user: 0, bottom: s.id });
                firsts.push(next);
                next += s.geometries;
                (next - s.geometries, false)
            }
        };
        let geometries = match of {
            Some(_) => s.placement.as_ref().and_then(|p| header(&p.range)).map_or(0, |h| h.len() as u32 - 1),
            None => s.geometries,
        };
        // (The instance's flags: 1 no culling, 4 opaque, 8 not opaque, over the geometry's own.)
        let options = d[13] >> 24;
        let unculled = if options & 1 != 0 { queries::WORLD_UNCULLED } else { 0 };
        for g in 0..geometries {
            let own = s.shape.shape.get(g as usize).is_some_and(|w| w[4] != 0);
            let opaque = if options & 4 != 0 || own && options & 8 == 0 { queries::WORLD_OPAQUE } else { 0 };
            let e = &mut table[(first + g) as usize];
            e[0] = d[13] & 0x00FF_FFFF;
            e[1] = s.index;
            e[2] = g | opaque | unculled | if turned { queries::WORLD_TURNED } else { 0 };
            e[3] = d[12];
            e[4..].copy_from_slice(&transform);
        }
    }
    data.write(0, &[object.id, data.gpu + CONTRIBUTIONS_AT as u64]);
    data.write(COUNT_AT, &[records.len() as u32]);
    data.write(CONTRIBUTIONS_AT, &firsts);
    data.write(records_at(most), &records);
    data.write(table_at, &table);
    stream.build_top(object.handle, usage, desc[0].scratch, (data.handle, records_at(most) as u64), (data.handle, COUNT_AT as u64), most as u64);
    if seen.len() >= LEAST {
        COUNTS[0].fetch_add(1, Ordering::Relaxed);
        COUNTS[1].fetch_add(seen.len() as u64, Ordering::Relaxed);
        COUNTS[2].fetch_add(merged[0] as u64, Ordering::Relaxed);
        COUNTS[3].fetch_add(merged[1] as u64, Ordering::Relaxed);
        COUNTS[4].fetch_add((seen.len() - placements().count()) as u64, Ordering::Relaxed);
        COUNTS[9].fetch_add(live.len() as u64, Ordering::Relaxed);
        ask(role, m, job.dest, placements());
    }
    let table = data.gpu + table_at as u64;
    Some(Arc::new(Variant { data, object, layers, live: live_object, table }))
}

/// An object of at least `size` bytes that no list and no submission names, or a new one.
fn resting(objects: &mut Resting, m: &Metal, size: u64) -> Option<Arc<Object>> {
    let (now, done) = (crate::frame::current(), super::super::memory::finished_frame());
    let mut free = None;
    for (i, (o, since)) in objects.iter_mut().enumerate() {
        if Arc::strong_count(o) > 1 {
            *since = None;
        } else if *since.get_or_insert(now) + RESTING_FRAMES <= done && o.size >= size {
            free = Some(i);
        }
    }
    let object = match free {
        Some(i) => objects.swap_remove(i).0,
        None => {
            // (What is too small, or more than the frames in flight need, goes.)
            objects.retain(|(o, since)| o.size >= size || since.is_none());
            Object::new(m, size + size / 8)?
        }
    };
    object.submitted.store(false, Ordering::Relaxed);
    objects.push((object.clone(), None));
    Some(object)
}

/// Now and then: a thread looks whether what stands here wants another layer, and makes it.
fn ask<'a>(role: &mut Role, m: &'static Metal, dest: u64, now: impl Iterator<Item = &'a Placement>) {
    let Some((since, before)) = role.before.clone() else {
        role.before = Some((Instant::now(), Arc::new(Layout::new(now.cloned().collect()))));
        return;
    };
    if since.elapsed() < Duration::from_millis(700)
        || role.asked.is_some_and(|at| at.elapsed() < Duration::from_millis(1500))
        || PREPARING.swap(true, Ordering::AcqRel)
    {
        return;
    }
    role.asked = Some(Instant::now());
    let now: Vec<Placement> = now.cloned().collect();
    role.before = Some((Instant::now(), Arc::new(Layout::new(now.clone()))));
    let (layers, frame) = (role.layers.clone(), crate::frame::current());
    let spawned = std::thread::Builder::new().name("winmac-rt-world".into()).spawn(move || {
        if let Some((layer, made)) = prepare(m, &before, now, layers, frame) {
            MADE.lock().unwrap_or_else(|e| e.into_inner()).push((dest, layer, Arc::new(made)));
        }
        PREPARING.store(false, Ordering::Release);
    });
    if spawned.is_err() {
        PREPARING.store(false, Ordering::Release);
    }
}

/// The box of a copy's triangles, corner by corner; `None` where no triangle has finite ones.
pub(super) fn bounds(range: &Range) -> Option<[f32; 6]> {
    *range.bounds.get_or_init(|| {
        let (p, head) = (pool()?, header(range)?);
        let triangles = *head.last()? as u64;
        let at = range.at + 4 * (head.len() as u64 + 1);
        if at + 36 * triangles > range.at + range.len {
            return None;
        }
        // SAFETY: inside the copy's range, held by the caller; the GPU wrote it in a frame that is done ([`prepare`]).
        let v = unsafe { std::slice::from_raw_parts(p.buffer.at.add(at as usize).cast::<[f32; 3]>(), 3 * triangles as usize) };
        let mut b = [f32::INFINITY, f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY];
        for v in v {
            for k in 0..3 {
                b[k] = b[k].min(v[k]);
                b[k + 3] = b[k + 3].max(v[k]);
            }
        }
        (0..3).all(|k| b[k] <= b[k + 3]).then_some(b)
    })
}

/// Half the surface of a placement's box in the world.
fn surface(p: &Placement) -> f32 {
    let Some(b) = bounds(&p.range) else { return 0.0 };
    let t = p.turn.map(f32::from_bits);
    let s: [f32; 3] = std::array::from_fn(|r| (0..3).map(|c| t[3 * r + c].abs() * (b[c + 3] - b[c])).sum());
    s[0] * s[1] + s[1] * s[2] + s[2] * s[0]
}

/// The largest first, as many as a world takes.
fn choose(mut by_size: Vec<(f32, u64, Placement)>) -> Vec<(f32, Placement)> {
    by_size.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut triangles = 0;
    by_size.retain(|(_, n, _)| {
        let fits = triangles + n <= TRIANGLES;
        triangles += if fits { *n } else { 0 };
        fits
    });
    by_size.into_iter().map(|(s, _, p)| (s, p)).collect()
}

/// Those of `chosen` that a layer does not hold.
fn outside(layer: Option<&Layout>, chosen: Vec<Placement>) -> Vec<Placement> {
    let Some((w, by)) = layer.and_then(|w| Some((w, w.moved(chosen.iter())?))) else { return chosen };
    let mut taken = vec![false; w.items.len()];
    chosen.into_iter().filter(|p| w.find(p, by, &mut taken).is_none()).collect()
}

/// Whether a base of `items` objects is due again: over a quarter of the `all` that stand are the `rest` it has not, or over a
/// third of its own went.
fn worn(items: usize, all: usize, rest: usize) -> bool {
    4 * rest > all || 3 * (items + rest).saturating_sub(all) > items
}

/// The layer that what stood at `before` and still does wants, built: 0 a base of it all, 1 a fresh one of what the base has not.
/// `None` where those there are do, or on a failure.
fn prepare(m: &'static Metal, before: &Layout, now: Vec<Placement>, layers: [Option<Arc<World>>; 2], frame: u64) -> Option<(usize, World)> {
    // The copies named were recorded by `frame`: once it is done the GPU has written them.
    let asked = Instant::now();
    while super::super::memory::finished_frame() <= frame {
        if asked.elapsed() > Duration::from_secs(5) {
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let by = before.moved(now.iter())?;
    let mut taken = vec![false; before.items.len()];
    LAST[0].store(now.len() as u64, Ordering::Relaxed);
    let still: Vec<Placement> = now.into_iter().filter(|p| p.range.triangles > TINY && before.find(p, by, &mut taken).is_some()).collect();
    LAST[1].store(still.len() as u64, Ordering::Relaxed);
    let chosen: Vec<Placement> =
        choose(still.into_iter().map(|p| (surface(&p), p.range.triangles, p)).filter(|x| x.0 > 0.0).collect()).into_iter().map(|c| c.1).collect();
    LAST[2].store(chosen.len() as u64, Ordering::Relaxed);
    if chosen.len() < LEAST / 4 {
        return None;
    }
    let all = chosen.len();
    let [base, fresh] = &layers;
    let rest = outside(base.as_ref().map(|w| &w.layout), chosen.clone());
    let again = base.as_ref().is_none_or(|w| w.made.elapsed() > Duration::from_secs(4) && worn(w.layout.items.len(), all, rest.len()));
    if again {
        return Some((0, build(m, chosen, 0)?));
    }
    let new = outside(fresh.as_ref().map(|w| &w.layout), rest.clone()).len();
    (new >= (all / 50).max(16)).then(|| build(m, rest, 1)).flatten().map(|w| (1, w))
}

/// A merged level of `items`: the base (`layer` 0) at full quality, the fresh one, soon built again, fast.
fn build(m: &'static Metal, items: Vec<Placement>, layer: usize) -> Option<World> {
    let matrices = Buffer::new(m, 48 * items.len())?;
    let (mut words, mut first): (Vec<RtGeometry>, Vec<u32>) = (Vec::new(), Vec::with_capacity(items.len()));
    for (i, it) in items.iter().enumerate() {
        first.push(words.len() as u32);
        matrices.write(48 * i, &it.matrix().0);
        geometries(it, (matrices.handle, 48 * i as u64), &mut words)?;
    }
    let mut desc = [RtDesc { top: 0, count: words.len() as u64, geometries: words.as_ptr() as u64, usage: if layer == 0 { 0 } else { 2 }, ..Default::default() }];
    if !m.structure_sizes(&mut desc) || desc[0].size == 0 {
        return None;
    }
    let built = m.build_apart(&desc[0]);
    // (The matrices and the copies are held to here: the GPU is done with them.)
    drop(matrices);
    let Some((made, size, microseconds)) = built else {
        COUNTS[8].fetch_add(1, Ordering::Relaxed);
        return None;
    };
    let object = Object::of(made, size);
    object.submitted.store(true, Ordering::Relaxed);
    COUNTS[5 + layer].fetch_add(1, Ordering::Relaxed);
    COUNTS[7].fetch_add(microseconds, Ordering::Relaxed);
    if layer == 0 {
        LAST[3].store(size >> 20, Ordering::Relaxed);
    }
    Some(World { layout: Layout::new(items), first, geometries: words.len() as u32, object, made: Instant::now() })
}
