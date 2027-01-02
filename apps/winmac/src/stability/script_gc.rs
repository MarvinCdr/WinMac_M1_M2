// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
//! Session-shutdown async script-callback drain and multi-pass GC finalizer
//! loop (`script_shutdown_gc`; clean-room port of `PengVIn`,
//! GPL-3.0-or-later).
//!
//! Prevents save-switch `int3 @ +0x3DD_E8AD` (`STATUS_BREAKPOINT`) during
//! `CGame::ShutdownSession` (`+0x29D_FAF0(8)`):
//! 1. Drains pending async script callbacks (`+0x67_1F60`) after script threads
//!    are destroyed so their strong GC handles are released before GC runs.
//! 2. Clears lingering script-task handles pointing into custom task pools (and
//!    preserves their slot indices across `renew_handles` at `+0x29D_FB73` so
//!    late releases never double-free into active slots).
//! 3. Loops `ShutdownGC()` (`+0x404_6C20`) until `RunFinalizers()` returns `0`
//!    (capped at `64` passes), matching every other shutdown drain in the title.

#[cfg(windows)]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
#[cfg(windows)]
use std::sync::{Mutex, PoisonError};

#[cfg(windows)]
use super::game::{ScriptShutdownGcHooks, verify_entries, verify_refs};

#[cfg(windows)]
const TLS_HEAP: usize = 0x1470;
#[cfg(windows)]
const HEAP_HOLDS: usize = 0x1608;
const HELD_OBJECT: u64 = (1 << 56) - 1;
const NO_SLOT: u16 = u16::MAX;
#[cfg(windows)]
const MAX_GC_PASSES: u32 = 64;

#[repr(C)]
struct TaskPool {
    region: u32,
    places: u32,
    place_size: u32,
    align: u32,
    layout: u64,
    memory: u64,
    used: u64,
    used_words: u32,
    used_bits: u32,
}

impl TaskPool {
    fn contains(&self, object: u64) -> bool {
        let size = u64::from(self.places) * u64::from(self.place_size);
        self.memory != 0 && object.checked_sub(self.memory).is_some_and(|at| at < size)
    }
}

#[repr(C)]
struct Holds {
    free: u64,
    slots: usize,
    capacity: u32,
    stride: u32,
    used: usize,
    used_size: [u32; 2],
    locks: usize,
    locks_size: [u32; 2],
    end: u32,
}

const _: () = assert!(size_of::<TaskPool>() == 0x30);
const _: () = assert!(std::mem::offset_of!(Holds, end) == 0x38);

impl Holds {
    fn slot(&self, index: u16) -> *mut u64 {
        (self.slots + usize::from(index) * self.stride as usize) as *mut u64
    }

    fn is_used(&self, index: u16) -> bool {
        // SAFETY: `index < self.end <= self.capacity` within title's `used` bitmap.
        let word = unsafe { &*(self.used as *const AtomicU32).add(usize::from(index) / 32) };
        (word.load(Ordering::Acquire) >> (index % 32)) & 1 == 1
    }
}

struct Left {
    index: u16,
    empty: u64,
}

unsafe fn empty_task_holds(pools: &[TaskPool], holds: &Holds, left: &mut Vec<Left>) -> usize {
    left.retain_mut(|item| {
        // SAFETY: `item.index` came from a valid slot in `holds`.
        let held =
            unsafe { (*(holds.slot(item.index) as *const AtomicU64)).load(Ordering::Acquire) };
        item.empty = held;
        holds.is_used(item.index) && (held & HELD_OBJECT) == 0
    });
    let mut emptied = 0;
    let limit = (holds.end as usize)
        .min(holds.capacity as usize)
        .min(usize::from(u16::MAX));
    for index in 0..limit as u16 {
        if !holds.is_used(index) {
            continue;
        }
        // SAFETY: `index < limit <= capacity` inside `holds.slots`.
        let slot = unsafe { &*(holds.slot(index) as *const AtomicU64) };
        let held = slot.load(Ordering::Acquire);
        if !pools.iter().any(|pool| pool.contains(held & HELD_OBJECT)) {
            continue;
        }
        let empty = held & !HELD_OBJECT;
        if slot
            .compare_exchange(held, empty, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            left.push(Left { index, empty });
            emptied += 1;
        }
    }
    emptied
}

unsafe fn keep_left_slots(holds: &mut Holds, left: &[Left]) -> usize {
    let mut first = (holds.free >> 32) as u16;
    let mut before: Option<u16> = None;
    let mut index = first;
    let mut kept = 0;
    let mut steps = 0usize;
    let max_steps = (holds.capacity as usize).max(1);
    while index != NO_SLOT && kept < left.len() && steps < max_steps {
        steps += 1;
        let slot = holds.slot(index);
        // SAFETY: `index` is a valid free-list slot inside `holds.slots`.
        let next = unsafe { slot.cast::<u16>().read() };
        if let Some(item) = left.iter().find(|item| item.index == index) {
            match before {
                Some(prev) => {
                    // SAFETY: `prev` is a valid free-list slot inside `holds.slots`.
                    unsafe { holds.slot(prev).cast::<u16>().write(next) };
                }
                None => first = next,
            }
            let (word, bit) = (usize::from(index) / 32, 1u32 << (index % 32));
            // SAFETY: `index < capacity` and `holds.{slots,used,locks}` are exclusively owned on this thread.
            unsafe {
                slot.write(item.empty);
                *(holds.used as *mut u32).add(word) |= bit;
                *(holds.locks as *mut u32).add(word) &= !bit;
            }
            holds.end = holds.end.max(u32::from(index) + 1);
            kept += 1;
        } else {
            before = Some(index);
        }
        index = next;
    }
    let free = (holds.free >> 48).saturating_sub(kept as u64);
    holds.free = (holds.free & 0xFFFF_FFFF) | (u64::from(first) << 32) | (free << 48);
    kept
}

#[cfg(windows)]
static LEFT: Mutex<Vec<Left>> = Mutex::new(Vec::new());
#[cfg(windows)]
static DRAIN_ASYNC_QUEUE: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static SHUTDOWN_GC: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static RENEW_HANDLES: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static POOLS_ADDR: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static POOL_COUNT_ADDR: AtomicUsize = AtomicUsize::new(0);

#[cfg(windows)]
fn session_holds() -> Option<*mut Holds> {
    let block = winmac_loader::title_tls_block();
    if block == 0 {
        return None;
    }
    // SAFETY: calling thread's static TLS block for the mapped title image.
    let heap = unsafe { *((block + TLS_HEAP) as *const usize) };
    (heap != 0).then_some((heap + HEAP_HOLDS) as *mut Holds)
}

#[cfg(windows)]
fn empty_left_task_holds() -> usize {
    let pools_ptr = POOLS_ADDR.load(Ordering::Acquire);
    let count_ptr = POOL_COUNT_ADDR.load(Ordering::Acquire);
    let Some(holds) = session_holds().filter(|_| pools_ptr != 0 && count_ptr != 0) else {
        return 0;
    };
    // SAFETY: verified globals inside mapped title `.bss`/`.data`.
    let pools = unsafe {
        let count = (*(count_ptr as *const u32) as usize).min(64);
        std::slice::from_raw_parts(pools_ptr as *const TaskPool, count)
    };
    let mut left = LEFT.lock().unwrap_or_else(PoisonError::into_inner);
    // SAFETY: `holds` points to the current session's live handle table on the shutdown thread.
    let emptied = unsafe { empty_task_holds(pools, &*holds, &mut left) };
    if emptied != 0 {
        tracing::info!(tasks = emptied, "script_shutdown_gc_cleared_task_holds");
    }
    emptied
}

#[cfg(windows)]
extern "system" fn renew_handles_hook() {
    let renew = RENEW_HANDLES.load(Ordering::Acquire);
    if renew == 0 {
        return;
    }
    // SAFETY: verified `+0x404_6C40` stored before patching call site.
    let orig: unsafe extern "system" fn() = unsafe { std::mem::transmute(renew) };
    unsafe { orig() };
    let left = LEFT.lock().unwrap_or_else(PoisonError::into_inner);
    if left.is_empty() {
        return;
    }
    if let Some(holds) = session_holds() {
        // SAFETY: `holds` was just reset by `orig()` on this shutdown thread.
        let kept = unsafe { keep_left_slots(&mut *holds, &left) };
        tracing::info!(
            kept,
            left = left.len(),
            "script_shutdown_gc_preserved_late_slots"
        );
    }
}

#[cfg(windows)]
extern "system" fn drain_session_gc_hook() -> u8 {
    let drain_addr = DRAIN_ASYNC_QUEUE.load(Ordering::Acquire);
    if drain_addr != 0 {
        // SAFETY: verified `+0x67_1F60` called on shutdown thread after script threads ended.
        let drain: unsafe extern "system" fn() = unsafe { std::mem::transmute(drain_addr) };
        unsafe { drain() };
    }
    let least = if empty_left_task_holds() == 0 { 1 } else { 2 };

    let gc_addr = SHUTDOWN_GC.load(Ordering::Acquire);
    if gc_addr == 0 {
        return 0;
    }
    // SAFETY: verified `+0x404_6C20` stored before patching call site.
    let shutdown_gc: unsafe extern "system" fn() -> u8 = unsafe { std::mem::transmute(gc_addr) };

    let mut passes = 0u32;
    let mut last = 0u8;
    while passes < MAX_GC_PASSES {
        passes += 1;
        last = unsafe { shutdown_gc() };
        if last == 0 && passes >= least {
            break;
        }
    }
    if last != 0 {
        tracing::warn!(passes, "script_shutdown_gc_pass_limit_reached");
    } else if passes > least {
        tracing::info!(passes, "script_shutdown_gc_drained_finalizers");
    }
    last
}

#[cfg(windows)]
pub(crate) fn install(image_base: usize, mapped: &[u8], h: ScriptShutdownGcHooks) -> bool {
    if h.shutdown_gc_rva >= mapped.len()
        || h.drain_async_queue_rva >= mapped.len()
        || h.renew_handles_rva >= mapped.len()
        || h.pools_rva >= mapped.len()
        || h.pool_count_rva + 4 > mapped.len()
    {
        tracing::warn!(
            guard = "script_shutdown_gc",
            reason = "out_of_bounds",
            "stability_guard_skipped"
        );
        return false;
    }
    if let Err(error) = verify_entries(mapped, h.anchors)
        .and_then(|()| verify_entries(mapped, &[h.shutdown_gc_call, h.renew_handles_call]))
        .and_then(|()| verify_refs(mapped, h.refs))
    {
        tracing::warn!(guard = "script_shutdown_gc", %error, "stability_guard_skipped");
        return false;
    }

    let gc_site = image_base + h.shutdown_gc_call.rva;
    let renew_site = image_base + h.renew_handles_call.rva;
    // SAFETY: verified mapped `.text` before title threads start.
    let Ok(orig_gc_call) = (unsafe {
        super::host::read_verified_bytes(gc_site, h.shutdown_gc_call.len, h.shutdown_gc_call.hash)
    }) else {
        return false;
    };

    DRAIN_ASYNC_QUEUE.store(image_base + h.drain_async_queue_rva, Ordering::Release);
    SHUTDOWN_GC.store(image_base + h.shutdown_gc_rva, Ordering::Release);
    RENEW_HANDLES.store(image_base + h.renew_handles_rva, Ordering::Release);
    POOLS_ADDR.store(image_base + h.pools_rva, Ordering::Release);
    POOL_COUNT_ADDR.store(image_base + h.pool_count_rva, Ordering::Release);

    // SAFETY: verified 5-byte `call rel32` sites before title threads start.
    if let Err(error) = unsafe {
        super::host::hook_call_site_hashed(
            gc_site,
            h.shutdown_gc_call.hash,
            drain_session_gc_hook as *const () as usize,
        )
    } {
        tracing::warn!(guard = "script_shutdown_gc", step = "shutdown_gc_call", %error, "stability_guard_skipped");
        return false;
    }
    if let Err(error) = unsafe {
        super::host::hook_call_site_hashed(
            renew_site,
            h.renew_handles_call.hash,
            renew_handles_hook as *const () as usize,
        )
    } {
        let _ = unsafe { super::host::write_code_bytes(gc_site, &orig_gc_call) };
        tracing::warn!(guard = "script_shutdown_gc", step = "renew_handles_call", %error, "stability_guard_skipped");
        return false;
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_task_holds_clears_pool_objects_and_keep_left_slots_reserves_them() {
        let pools = [TaskPool {
            region: 0,
            places: 4,
            place_size: 64,
            align: 16,
            layout: 0,
            memory: 0x1000_0000,
            used: 0,
            used_words: 1,
            used_bits: 4,
        }];
        let mut slots: [u64; 4] = [
            (0xAAu64 << 56) | 0x1000_0040, // in pool -> cleared
            (0xBBu64 << 56) | 0x2000_0000, // outside pool -> kept
            (0xCCu64 << 56) | 0x1000_00C0, // in pool -> cleared
            0,
        ];
        let mut used_bits: [u32; 1] = [0b0111];
        let mut lock_bits: [u32; 1] = [0b0111];
        let mut holds = Holds {
            free: 0,
            slots: slots.as_mut_ptr() as usize,
            capacity: 4,
            stride: 8,
            used: used_bits.as_mut_ptr() as usize,
            used_size: [1, 4],
            locks: lock_bits.as_mut_ptr() as usize,
            locks_size: [1, 4],
            end: 4,
        };
        let mut left = Vec::new();
        // SAFETY: synthetic arrays above match `Holds` layout.
        let emptied = unsafe { empty_task_holds(&pools, &holds, &mut left) };
        assert_eq!(emptied, 2);
        assert_eq!(left.len(), 2);
        assert_eq!(slots[0], 0xAAu64 << 56);
        assert_eq!(slots[1], (0xBBu64 << 56) | 0x2000_0000);
        assert_eq!(slots[2], 0xCCu64 << 56);

        // Simulate `renew_handles` resetting the free list to 0 -> 1 -> 2 -> 3 -> NO_SLOT.
        slots = [1, 2, 3, u64::from(NO_SLOT)];
        used_bits[0] = 0;
        lock_bits[0] = 0b1111;
        holds.free = 4u64 << 48;
        holds.end = 0;

        // SAFETY: synthetic arrays above match `Holds` layout.
        let kept = unsafe { keep_left_slots(&mut holds, &left) };
        assert_eq!(kept, 2);
        assert_eq!((holds.free >> 32) as u16, 1, "head skips reserved slot 0");
        assert_eq!((holds.free >> 48) as u16, 2, "two slots remain free");
        assert_eq!(slots[0], 0xAAu64 << 56);
        assert_eq!(slots[1] as u16, 3, "slot 1 skips reserved slot 2");
        assert_eq!(slots[2], 0xCCu64 << 56);
        assert_eq!(used_bits[0], 0b0101);
        assert_eq!(lock_bits[0] & 0b0101, 0);
        assert_eq!(holds.end, 3);
    }
}
