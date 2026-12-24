//! `WINMAC_THREAD_PRIORITY` (off by default; from ZverDVD's `VICTORY_THREAD_PRIORITY`, GPL-3.0): the title's
//! recording threads above WinMac's own.
//!
//! Wine's server turns a Windows priority into a Mach one: below normal 27, normal 31, above normal 36, highest 40.
//! The title records its command lists on threads at normal, level with WinMac's streaming workers and rayon's pool
//! (31), so a frame's recording waits for cores behind them.
//!
//! - `record`: a thread of the title's at normal that starts a command list's recording runs above normal from then
//!   on (31 -> 36); `GetThreadPriority` still answers normal for it.
//! - `record_frame`: and the thread that presents, which the title sets above normal, runs highest (40).
//! - `record_feed`: `record`, and the DirectStorage workers run above normal (level with the recording threads, so
//!   streaming is not starved), and the title's thread that orders reads, set idle (0 on macOS), runs at normal.
//! - `record_all`: `record_frame` and `record_feed`. `record_feed_pool`, `record_all_pool`: and rayon's global pool
//!   runs above normal too (ZverDVD: with `record_all` the heap sync took 3.2 ms a frame more, its pool under the
//!   lifted threads).
//! - `record_high`: `record_all_pool`, the recording threads at highest (40), one step above the workers and the pool
//!   (ZverDVD, M1 Max: frame 59.0 -> 53.2 ms; its Pro mode 21.1 -> 23.1 fps at 720p. Streaming reads take longer on a
//!   motorway: `record_all_pool` is the value for a Mac with fewer performance cores).
//!
//! A thread is lifted once, on its own thread, and only from what the title asked of it; whatever the title asks of
//! it later is what it has. Off with `WINMAC_THREAD_ORDER=1`, which ranks the same threads the other way.

#![cfg_attr(not(windows), allow(dead_code))]

use std::ffi::c_void;
use std::sync::OnceLock;

pub(crate) const NORMAL: i32 = 0;
pub(crate) const ABOVE_NORMAL: i32 = 1;
pub(crate) const HIGHEST: i32 = 2;
/// `THREAD_PRIORITY_IDLE`.
pub(crate) const IDLE: i32 = -15;

/// What the switch lifts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Mode {
    /// The recording threads.
    pub record: bool,
    /// The frame thread, to highest.
    pub frame: bool,
    /// The DirectStorage workers, and the title's read orderer to normal.
    pub feed: bool,
    /// rayon's global pool.
    pub pool: bool,
    /// The recording threads to highest, not above normal.
    pub high: bool,
}

/// The switch's value; anything else is off.
pub(crate) fn parse(value: Option<&str>) -> Mode {
    let record = Mode { record: true, ..Mode::default() };
    match value.map(str::trim) {
        Some("record") => record,
        Some("record_frame") => Mode { frame: true, ..record },
        Some("record_feed") => Mode { feed: true, ..record },
        Some("record_all") => Mode { frame: true, feed: true, ..record },
        Some("record_feed_pool") => Mode { feed: true, pool: true, ..record },
        Some("record_all_pool") => Mode { frame: true, feed: true, pool: true, ..record },
        Some("record_high") => Mode { frame: true, feed: true, pool: true, high: true, ..record },
        _ => Mode::default(),
    }
}

/// The switch, read once; the first reading tells `winmac_gpu` of the recording and frame threads.
pub(crate) fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| {
        let value = std::env::var("WINMAC_THREAD_PRIORITY").ok();
        let mut mode = parse(value.as_deref());
        if mode == Mode::default() {
            if value.as_deref().is_some_and(|v| !matches!(v.trim(), "" | "0")) {
                tracing::warn!(value, "WINMAC_THREAD_PRIORITY: unknown value (record, record_frame, record_feed, record_all, record_feed_pool, record_all_pool, record_high): off");
            }
            return mode;
        }
        if winmac_gpu::thread_order::on() {
            tracing::warn!("WINMAC_THREAD_PRIORITY is off: WINMAC_THREAD_ORDER=1 ranks the threads the other way");
            mode = Mode::default();
            return mode;
        }
        tracing::info!(?mode, "WINMAC_THREAD_PRIORITY: the title's recording threads above our own (GetThreadPriority still answers what the title asked)");
        #[cfg(windows)]
        {
            winmac_gpu::on_title_recording(host::recording);
            if mode.frame {
                winmac_gpu::on_title_present(host::presenting);
            }
        }
        mode
    })
}

/// Whether the switch is on (the title's priority calls then pass through [`set`] and [`get`]).
pub(crate) fn on() -> bool {
    mode().record
}

/// Whether the DirectStorage workers run above normal.
pub(crate) fn feeds() -> bool {
    mode().feed
}

/// The title's `SetThreadPriority` (`host` the system's): given as asked, and a lift of ours of that thread ends.
pub(crate) fn set(thread: *mut c_void, asked: i32, host: impl FnOnce(*mut c_void, i32) -> i32) -> i32 {
    #[cfg(windows)]
    {
        host::asked(thread, || host(thread, asked))
    }
    #[cfg(not(windows))]
    {
        host(thread, asked)
    }
}

/// The title's `GetThreadPriority` of a thread that has `now`: what the title asked for a thread we lifted.
pub(crate) fn get(thread: *mut c_void, now: i32) -> i32 {
    #[cfg(windows)]
    {
        host::read_back(thread, now)
    }
    #[cfg(not(windows))]
    {
        let _ = thread;
        now
    }
}

/// `record_feed`: the calling thread, one of the title's, orders a read: idle as the title set it, it runs at normal.
/// Looked at once a thread, and again only after the title has asked a priority since.
pub(crate) fn ordering() {
    #[cfg(windows)]
    if mode().feed {
        host::ordering();
    }
}

/// The level a recording thread is lifted to.
fn record_level(mode: Mode) -> i32 {
    if mode.high { HIGHEST } else { ABOVE_NORMAL }
}

#[cfg(windows)]
mod host {
    use std::ffi::c_void;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{
        GetCurrentThread, GetCurrentThreadId, GetThreadId, GetThreadPriority as get, OpenThread, SetThreadPriority as set,
        THREAD_QUERY_LIMITED_INFORMATION, THREAD_SET_INFORMATION, WaitForSingleObject,
    };

    use super::{ABOVE_NORMAL, HIGHEST, IDLE, NORMAL, mode, record_level};

    /// `SYNCHRONIZE`: the right to wait for a thread's end.
    const SYNCHRONIZE: u32 = 0x0010_0000;

    /// A thread given another priority than the title asked.
    struct Lifted {
        id: u32,
        /// What the title asked (and reads back).
        asked: i32,
        /// A handle of ours, open while listed: the thread's number is not given to another thread meanwhile.
        handle: usize,
    }

    impl Drop for Lifted {
        fn drop(&mut self) {
            // SAFETY: a handle of ours, closed once.
            unsafe { CloseHandle(self.handle as *mut c_void) };
        }
    }

    /// The threads lifted (few). The title's asks and our lifts are made under its lock, so neither comes between
    /// the other's look and change.
    static LIFTED: Mutex<Vec<Lifted>> = Mutex::new(Vec::new());

    fn lifted() -> std::sync::MutexGuard<'static, Vec<Lifted>> {
        LIFTED.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Steps at every ask of the title's: a frame thread or read orderer looks again after it has.
    static ASKS: AtomicU64 = AtomicU64::new(0);

    pub(super) fn asked(thread: *mut c_void, give: impl FnOnce() -> i32) -> i32 {
        let mut list = lifted();
        ASKS.fetch_add(1, Ordering::Relaxed);
        let ok = give();
        // SAFETY: the title's own handle; 0 for one that is not a thread's.
        let id = unsafe { GetThreadId(thread) };
        if ok != 0 && id != 0 {
            list.retain(|t| t.id != id);
        }
        ok
    }

    pub(super) fn read_back(thread: *mut c_void, now: i32) -> i32 {
        // SAFETY: the title's own handle; 0 for one that is not a thread's.
        let id = unsafe { GetThreadId(thread) };
        if id == 0 {
            return now;
        }
        lifted().iter().find(|t| t.id == id).map_or(now, |t| t.asked)
    }

    /// The calling thread, at `from` as the title asked, runs at `to` and is listed; `what` names it in the log.
    /// False where it is not at `from` (or listed already, or the system refused).
    fn lift(from: i32, to: i32, what: &'static str) -> bool {
        // SAFETY: plain calls on the calling thread.
        let (me, id) = unsafe { (GetCurrentThread(), GetCurrentThreadId()) };
        let mut list = lifted();
        // SAFETY: as above.
        if list.iter().any(|t| t.id == id) || unsafe { get(me) } != from {
            return false;
        }
        // SAFETY: the calling thread's own number; null if refused.
        let handle = unsafe { OpenThread(THREAD_SET_INFORMATION | THREAD_QUERY_LIMITED_INFORMATION | SYNCHRONIZE, 0, id) } as usize;
        if handle == 0 {
            return false;
        }
        // SAFETY: as above.
        if unsafe { set(me, to) } == 0 {
            // SAFETY: ours, unlisted.
            unsafe { CloseHandle(handle as *mut c_void) };
            tracing::warn!(thread = id, what, "WINMAC_THREAD_PRIORITY: a thread was not lifted");
            return false;
        }
        // Threads that ended go (their handles are closed with them).
        // SAFETY: handles of ours, open while listed; a wait of no time.
        list.retain(|t| unsafe { WaitForSingleObject(t.handle as *mut c_void, 0) } != WAIT_OBJECT_0);
        list.push(Lifted { id, asked: from, handle });
        drop(list);
        static SAID: AtomicU32 = AtomicU32::new(0);
        if SAID.fetch_add(1, Ordering::Relaxed) < 32 {
            tracing::info!(thread = id, what, from, to, "WINMAC_THREAD_PRIORITY: a thread of the title's is lifted");
        }
        true
    }

    /// `winmac_gpu::on_title_recording`: the calling thread starts its first recording.
    pub(super) fn recording() {
        lift(NORMAL, record_level(mode()), "recording");
        if mode().pool {
            static POOL: std::sync::Once = std::sync::Once::new();
            // (Not on this thread: the broadcast waits for every thread of the pool, which may wait on this one.)
            POOL.call_once(|| {
                let raise = || {
                    let raised = AtomicU32::new(0);
                    winmac_gpu::pool_threads(|| {
                        // SAFETY: a plain call on a pool thread.
                        if unsafe { set(GetCurrentThread(), ABOVE_NORMAL) } != 0 {
                            raised.fetch_add(1, Ordering::Relaxed);
                        }
                    });
                    tracing::info!(threads = raised.into_inner(), "WINMAC_THREAD_PRIORITY: rayon's pool runs above normal");
                };
                if std::thread::Builder::new().name("winmac pool priority".into()).spawn(raise).is_err() {
                    tracing::warn!("WINMAC_THREAD_PRIORITY: rayon's pool was not raised");
                }
            });
        }
    }

    /// Looks again at the calling thread only when the title has asked a priority since it last looked.
    fn fresh(seen: &'static std::thread::LocalKey<std::cell::Cell<u64>>) -> bool {
        let asks = ASKS.load(Ordering::Relaxed).wrapping_add(1);
        seen.with(|s| s.replace(asks) != asks)
    }

    /// `winmac_gpu::on_title_present`: above normal as the title set it, the frame thread runs highest.
    pub(super) fn presenting() {
        thread_local! {
            static SEEN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
        }
        if fresh(&SEEN) {
            lift(ABOVE_NORMAL, HIGHEST, "frame");
        }
    }

    pub(super) fn ordering() {
        thread_local! {
            static SEEN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
        }
        if fresh(&SEEN) {
            lift(IDLE, NORMAL, "read orderer");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values() {
        assert_eq!(parse(None), Mode::default());
        assert_eq!(parse(Some("1")), Mode::default());
        assert_eq!(parse(Some("record")), Mode { record: true, ..Mode::default() });
        assert_eq!(parse(Some("record_all_pool")), Mode { record: true, frame: true, feed: true, pool: true, high: false });
        assert_eq!(parse(Some(" record_high ")), Mode { record: true, frame: true, feed: true, pool: true, high: true });
        assert_eq!(record_level(parse(Some("record_high"))), HIGHEST);
        assert_eq!(record_level(parse(Some("record_all"))), ABOVE_NORMAL);
    }
}
