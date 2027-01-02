//! `WINMAC_RAYS_INDOORS=1` (off unless set): rays only while the title's camera is inside a room. Outdoors the
//! rays of reflections, glass, screen probes and the sun's far shadows get the empty top level, so they miss at once, and the estimate from the picture (`crate::ambient_estimate`,
//! turned on by tools/macos/rays.sh) holds the light; in a room rays run as without the switch and the estimate leaves the
//! title's light alone, unless `WINMAC_RT_FILL=1` asks for both. The light volume of smoke, fog and glass is cleared outdoors
//! too (`WINMAC_ALPHA_LIGHT=0`): with rays that miss it is all open sky, and smoke in the shade was white. The two caches of bounced light ([`STORED`]) keep their
//! rays on foot: what a ray that misses brings is the sky's light, and the title stores it by place, so rooms were blue,
//! purple or red for a minute after the door. Nobody enters a room at the controls of a vehicle, so there they miss too, and
//! once they are back the title renews more of what it stored a frame for a while ([`cells`]; from three seconds later, since
//! at the door the room's geometry is being built). `WINMAC_RAYS_INDOORS=2` lets them miss outdoors on foot as well, which is faster there, from seven
//! seconds after the last room on (so not in the halls between two rooms), and renews for longer. `=3` stops those only and lets every other ray run
//! outdoors, with no estimate. After a door the estimate comes in, and goes, over seconds ([`estimate_part`]). The scene is kept ready for rays all the time, so that a
//! room is right from its first frame.
//!
//! `=4` is for a Mac without room for the scene (tools/macos/rays.sh sets it under `WINMAC_RAYS_QUALITY=10`): the other way
//! round. No scene is built and every ray misses, so the streets have the title's own light with the whole sky in it, and the
//! estimate takes over in rooms, where that sky would be wrong.
//!
//! The idea and where the title keeps the camera's room come from Florida Driving Sim (see NOTICE); apps/winmac checks the
//! title's code there before it hands the two addresses over. Without them nothing changes: rays run everywhere.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

/// How long the camera must be outdoors before rays stop, so that a doorway does not switch them back and forth.
const AFTER_MS: u64 = 500;

/// The same for the stored light: between two rooms (a hall, a landing) the title has the camera outdoors for seconds, and what
/// it stored of the next room then was the sky's light, blue or purple by place for most of a minute.
const AFTER_ROOM_MS: u64 = 7000;

/// How long the estimate takes to come in after the door, with rays still on, and to go again in a room, while the title's own
/// light settles: a switch from one frame to the next is seen as the sun going down.
const IN_MS: f32 = 2500.0;
const OUT_MS: f32 = 1500.0;

/// `CS_IrradianceCache_GatherVBuffer_WithFar` and `_ShadowTrace_WithFar`, and `CS_Primary_GatherVBuffer_WithFar`.
const STORED: [&str; 3] = ["b58eb3ca6ee46427", "f607780aa8e502d0", "3592426e3e9142d8"];

/// `CS_IrradianceCache_Schedule` and `CS_Primary_Schedule`, and the constant with how many stored cells they renew a frame.
const SCHEDULERS: [&str; 2] = ["29cb081b31c4db70", "321cc098721d9ca3"];
pub(crate) const CELLS_WORD: u32 = 7;
/// For how long, and how many times the title's number, once the caches' rays are back.
const RENEW_MS: u64 = 5000;
/// With `WINMAC_RAYS_INDOORS=2`: a whole room's light is to be replaced. shortcut: a guess, set it by how long a room stays blue.
const RENEW_ROOM_MS: u64 = 20_000;
const RENEW_TIMES: u32 = 4;
/// Not at the door itself: the room's thousands of ray structures are built in these seconds.
const RENEW_LATER_MS: u64 = 3000;

/// The player is at the controls of a vehicle.
static SEATED: AtomicBool = AtomicBool::new(false);
/// When the renewing began, in ms and one more (0: never).
static RENEW: AtomicU64 = AtomicU64::new(0);

static ROOM: OnceLock<(usize, usize)> = OnceLock::new();

/// Only with rays on: without them the estimate is all the light there is, in rooms too.
pub fn asked() -> bool {
    mode() != 0
}

/// 0: off. 1: the caches' rays run on foot. 2: they miss everywhere outdoors. 3: as 2, and every other ray runs outdoors too, with no estimate.
/// 4: no scene, the estimate in rooms only.
fn mode() -> u8 {
    static MODE: OnceLock<u8> = OnceLock::new();
    *MODE.get_or_init(|| match std::env::var("WINMAC_RAYS_INDOORS") {
        Ok(v) if crate::mac_switches::metal_rt() => match v.trim() {
            "1" => 1,
            "2" => 2,
            "3" => 3,
            "4" => 4,
            _ => 0,
        },
        _ => 0,
    })
}

/// `WINMAC_RAYS_INDOORS=4`: nothing for rays to meet is built.
pub(crate) fn no_scene() -> bool {
    mode() == 4
}

/// Where the title keeps the interior the camera is in (a pointer, null outdoors) and its room there (an `i32`).
///
/// # Safety
/// Both stay readable, and aligned, for the rest of the run.
pub unsafe fn set_room(interior: usize, room: usize) {
    let _ = ROOM.set((interior, room));
}

/// Whether the player is at the controls of a vehicle (the input poll says so).
pub fn set_seated(seated: bool) {
    SEATED.store(seated, Ordering::Relaxed);
}

fn now_ms() -> u64 {
    static FROM: OnceLock<Instant> = OnceLock::new();
    FROM.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// The title's own test of a place in an interior: room 0 is the threshold.
fn is_room(interior: u64, room: i32) -> bool {
    interior != 0 && (0..=30).contains(&room)
}

/// The last moment in a room, in ms and one more (0: never).
struct Last(AtomicU64);

impl Last {
    fn outdoors(&self, in_room: bool, now: u64, after: u64) -> bool {
        if in_room {
            self.0.store(now + 1, Ordering::Relaxed);
            return false;
        }
        let last = self.0.load(Ordering::Relaxed);
        last == 0 || (now + 1).saturating_sub(last) >= after
    }
}

/// Whether the rays of program `hash` are to miss now.
pub(crate) fn miss(hash: &str) -> bool {
    static LAST: Last = Last(AtomicU64::new(0));
    static OUT: AtomicBool = AtomicBool::new(false);
    if no_scene() {
        return true;
    }
    if !STORED.contains(&hash) {
        return rays_off();
    }
    let outdoors = outdoors();
    let (now, seated) = (now_ms(), SEATED.load(Ordering::Relaxed));
    let out = LAST.outdoors(!stored_miss(mode(), outdoors, seated), now, if seated { AFTER_MS } else { AFTER_ROOM_MS });
    if OUT.swap(out, Ordering::Relaxed) != out {
        tracing::info!("WINMAC_RAYS_INDOORS: {}", if out { "bounced light's rays stop too" } else { "bounced light's rays are back" });
        if !out {
            RENEW.store(now + 1 + RENEW_LATER_MS, Ordering::Relaxed);
        }
    }
    out
}

fn stored_miss(mode: u8, outdoors: bool, seated: bool) -> bool {
    outdoors && (seated || mode >= 2)
}

fn renewed(cells: u32, began: u64, now: u64, lasts: u64) -> u32 {
    if began != 0 && now + 1 >= began && now + 1 - began < lasts { cells.saturating_mul(RENEW_TIMES) } else { cells }
}

/// How many stored cells scheduler `hash` renews in this frame, where the title says `cells`.
pub(crate) fn cells(hash: &str, cells: u32) -> u32 {
    if !SCHEDULERS.contains(&hash) || !asked() {
        return cells;
    }
    renewed(cells, RENEW.load(Ordering::Relaxed), now_ms(), if mode() >= 2 { RENEW_ROOM_MS } else { RENEW_MS })
}

/// Whether the camera is outdoors, for a moment now. Always false without the switch.
fn outdoors() -> bool {
    static LAST: Last = Last(AtomicU64::new(0));
    static SAID: AtomicBool = AtomicBool::new(false);
    if !asked() {
        return false;
    }
    let Some(&(interior, room)) = ROOM.get() else {
        return false;
    };
    // SAFETY: `set_room`'s promise; the pointer read is only compared with null.
    let (inside, room) = unsafe { ((interior as *const u64).read_volatile(), (room as *const i32).read_volatile()) };
    let in_room = is_room(inside, room);
    let out = LAST.outdoors(in_room, now_ms(), AFTER_MS);
    if SAID.swap(out, Ordering::Relaxed) != out {
        tracing::info!(interior = inside != 0, room, "WINMAC_RAYS_INDOORS: {}", match (no_scene(), out) {
            (false, true) => "outdoors, rays stop",
            (false, false) => "in a room, rays run",
            (true, true) => "outdoors, the title's own light",
            (true, false) => "in a room, the estimate",
        });
    }
    out
}

/// Whether the streets have their rays now: `WINMAC_RAYS_INDOORS=3`, or by turns so many seconds long
/// (`WINMAC_RAYS_INDOORS_AB`, to compare in one place).
fn streets_traced() -> bool {
    static EVERY: OnceLock<u64> = OnceLock::new();
    static TURN: AtomicU64 = AtomicU64::new(u64::MAX);
    let every = *EVERY.get_or_init(|| std::env::var("WINMAC_RAYS_INDOORS_AB").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0));
    if every == 0 {
        return mode() == 3;
    }
    let turn = now_ms() / 1000 / every;
    let traced = turn % 2 == 1;
    if TURN.swap(turn, Ordering::Relaxed) != turn {
        tracing::info!("WINMAC_RAYS_INDOORS_AB: turn {turn}: streets {}", if traced { "traced" } else { "estimated" });
    }
    traced
}

/// `part` after `ms` more on its way to 1 (`estimated`) or to 0.
fn faded(part: f32, estimated: bool, ms: u64) -> f32 {
    if estimated { (part + ms as f32 / IN_MS).min(1.0) } else { (part - ms as f32 / OUT_MS).max(0.0) }
}

fn estimated(mode: u8, outdoors: bool, streets_traced: bool) -> bool {
    if mode == 4 { !outdoors } else { outdoors && !streets_traced }
}

/// How much of the light is the estimate's: 1 in the streets, 0 in rooms (`=4`: the other way round), between them after a door. 1 without the switch.
pub(crate) fn estimate_part() -> f32 {
    static PART: std::sync::Mutex<(f32, u64)> = std::sync::Mutex::new((0.0, 0));
    if !asked() {
        return 1.0;
    }
    let estimated = estimated(mode(), outdoors(), streets_traced());
    let mut part = PART.lock().unwrap_or_else(|e| e.into_inner());
    let now = now_ms();
    *part = (faded(part.0, estimated, now.saturating_sub(part.1)), now);
    part.0
}

/// Whether the rays outside the stored light miss: only once the estimate holds all the light, or with no scene.
pub(crate) fn rays_off() -> bool {
    asked() && (no_scene() || estimate_part() >= 1.0)
}

/// Whether the title's own light stands as it is: in a room, with real rays, and no estimate asked for beside them.
pub(crate) fn own_light() -> bool {
    static FILL: OnceLock<bool> = OnceLock::new();
    asked() && !*FILL.get_or_init(|| std::env::var("WINMAC_RT_FILL").is_ok_and(|v| v.trim() == "1")) && estimate_part() <= 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rays_run_at_once_in_a_room_and_stop_a_moment_after_it() {
        assert!(is_room(1, 0) && is_room(1, 30) && !is_room(0, 3) && !is_room(1, -1) && !is_room(1, 31));
        let last = Last(AtomicU64::new(0));
        assert!(last.outdoors(false, 0, AFTER_MS), "outdoors from the start");
        assert!(!last.outdoors(true, 100, AFTER_MS));
        assert!(!last.outdoors(false, 599, AFTER_MS), "a doorway");
        assert!(last.outdoors(false, 600, AFTER_MS));
        assert!(!last.outdoors(false, 600, AFTER_ROOM_MS), "the stored light waits through a hall");
        assert!(!last.outdoors(true, 601, AFTER_MS), "back in at once");
        assert!(!miss(STORED[0]), "off without the switch");
    }

    #[test]
    fn the_estimate_comes_and_goes_little_by_little() {
        assert_eq!([faded(0.0, true, 0), faded(0.0, true, 1250), faded(0.9, true, 9000)], [0.0, 0.5, 1.0]);
        assert_eq!([faded(1.0, false, 750), faded(0.2, false, 9000)], [0.5, 0.0]);
        assert_eq!(estimate_part(), 1.0, "all of it without the switch");
        assert!(!rays_off());
    }

    #[test]
    fn without_a_scene_rooms_have_the_estimate_and_streets_the_titles_light() {
        assert!(estimated(4, false, false) && !estimated(4, true, false));
        for mode in [1, 2] {
            assert!(!estimated(mode, false, false) && estimated(mode, true, false));
        }
        assert!(!estimated(3, true, true) && !estimated(3, false, true));
        assert!(!no_scene());
    }

    #[test]
    fn stored_light_keeps_its_rays_in_rooms_and_on_foot_unless_asked_for_speed() {
        for mode in [1, 2, 3] {
            assert!(!stored_miss(mode, false, false) && !stored_miss(mode, false, true), "a room");
            assert!(stored_miss(mode, true, true), "a vehicle");
        }
        assert!(!stored_miss(1, true, false) && stored_miss(2, true, false), "on foot");
    }

    #[test]
    fn stored_light_is_renewed_faster_for_a_while_only() {
        let at = |began, now| renewed(256, began, now, RENEW_MS);
        assert_eq!(at(3001, 2999), 256, "not at the door");
        assert_eq!([at(0, 9), at(1, 0), at(1, 4999), at(1, 5000)], [256, 1024, 1024, 256]);
        assert_eq!(renewed(u32::MAX, 1, 0, RENEW_MS), u32::MAX, "the title's own `all of them` stays");
        assert_eq!(cells(STORED[0], 7), 7, "other programs keep theirs");
    }
}
