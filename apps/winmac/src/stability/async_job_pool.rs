// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
//! Retail `1.0.2.1` overflow slab fallback for the lock-free async job pool
//! (`+0x764_A8F0`, prevents `int3 @ +0x54_A19`; clean-room
//! port of `PengVIn`, GPL-3.0-or-later).
//!
//! `+0x54_8C0` allocates `0x130`-byte async jobs from `[+0x764_A8F0]` (empty
//! sentinel `0x1FFFE`) and submits them to `QUEUES[queue].rings[priority]`.
//! High-priority Ped AI jobs (priority 4) enqueue priority-0 cleanup jobs onto
//! `QUEUES[0].rings[0]`; because workers strictly drain `6..=0`, exhausting the
//! pool puts every worker into the blind retry loop at `+0x54_982` until `int3`
//! at `+0x54_A19` with zero workers left to free a slot.
//!
//! Leaves the lock-free fast path (`+0x54_907..+0x54_97C`) untouched and
//! replaces only:
//! - the empty-pool slow path (`+0x54_982..+0x54_A45`) to retry briefly and
//!   then hand out a reusable 64-byte-aligned `0x130`-byte overflow slot when
//!   `flags & 0x10 == 0` (true for all retail callers), letting workers finish
//!   their current job and drain the queue;
//! - the slot release block (`+0x256_FD63..+0x256_FDF5`) to return retail slots
//!   with the exact generation-tagged Treiber push and return overflow slots to
//!   the overflow free list.

use std::sync::Mutex;
#[cfg(windows)]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

#[cfg(windows)]
use super::game::{AsyncJobPoolHooks, verify_entries, verify_refs};

const JOB_SIZE: usize = 0x130;
const EMPTY_SLOT: u32 = 0x1_FFFE;
const SLOT_MASK: u32 = 0x1_FFFF;
const GEN_MASK: u32 = 0xFFFE_0000;
const GEN_STEP: u32 = 0x0002_0000;
const TAG_MASK: u64 = 0xFFFF_FFFF_0000_0000;
const TAG_STEP: u64 = 1u64 << 32;
const FLAG_RETURN_HANDLE: u32 = 0x10;

const BRIEF_SPINS: u32 = 16;
const SLAB_SLOTS: usize = 256;
const MAX_OVERFLOW_SLOTS: usize = 65_536;

#[cfg(windows)]
type TrackFn = unsafe extern "system" fn(*mut AsyncJobPool, *mut u8);

#[repr(C)]
struct AsyncJobPool {
    base: usize,
    stride: u32,
    count: u32,
    used: AtomicU32,
    _pad14: u32,
    tracker: usize,
    head: AtomicU64,
    links: *mut AtomicU32,
    live_mask: u32,
    _pad34: u32,
}

const _: () = {
    assert!(std::mem::size_of::<AsyncJobPool>() == 0x38);
    assert!(std::mem::offset_of!(AsyncJobPool, stride) == 0x08);
    assert!(std::mem::offset_of!(AsyncJobPool, count) == 0x0C);
    assert!(std::mem::offset_of!(AsyncJobPool, used) == 0x10);
    assert!(std::mem::offset_of!(AsyncJobPool, tracker) == 0x18);
    assert!(std::mem::offset_of!(AsyncJobPool, head) == 0x20);
    assert!(std::mem::offset_of!(AsyncJobPool, links) == 0x28);
    assert!(std::mem::offset_of!(AsyncJobPool, live_mask) == 0x30);
};

#[derive(Clone, Copy)]
#[repr(C, align(64))]
struct OverflowSlot {
    bytes: [u8; JOB_SIZE],
}

struct OverflowPool {
    free: Vec<usize>,
    allocated: usize,
    in_use: usize,
    peak: usize,
    total_allocs: u64,
    max_slots: usize,
}

impl OverflowPool {
    const fn new(max_slots: usize) -> Self {
        Self {
            free: Vec::new(),
            allocated: 0,
            in_use: 0,
            peak: 0,
            total_allocs: 0,
            max_slots,
        }
    }

    fn alloc(&mut self) -> Option<(*mut u8, usize, usize, u64, bool)> {
        let mut grew = false;
        if self.free.is_empty() {
            if self.allocated >= self.max_slots {
                return None;
            }
            let batch = SLAB_SLOTS.min(self.max_slots - self.allocated);
            let slab = Box::leak(
                vec![
                    OverflowSlot {
                        bytes: [0; JOB_SIZE]
                    };
                    batch
                ]
                .into_boxed_slice(),
            );
            self.free.reserve(batch);
            for slot in slab.iter_mut().rev() {
                self.free.push(slot.bytes.as_mut_ptr() as usize);
            }
            self.allocated += batch;
            grew = true;
        }
        let ptr = self.free.pop()?;
        self.in_use += 1;
        self.peak = self.peak.max(self.in_use);
        self.total_allocs += 1;
        Some((
            ptr as *mut u8,
            self.in_use,
            self.peak,
            self.total_allocs,
            grew,
        ))
    }

    fn free(&mut self, job: *mut u8) {
        self.free.push(job as usize);
        self.in_use = self.in_use.saturating_sub(1);
    }
}

#[cfg(windows)]
static TRACK_ALLOC_ADDR: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static TRACK_FREE_ADDR: AtomicUsize = AtomicUsize::new(0);
static OVERFLOW: Mutex<OverflowPool> = Mutex::new(OverflowPool::new(MAX_OVERFLOW_SLOTS));

unsafe fn try_pop_pool(pool: *mut AsyncJobPool) -> *mut u8 {
    if pool.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: `pool` is the title's live `AsyncJobPool` (or test fixture).
    unsafe {
        let base = (*pool).base;
        if base == 0 || (*pool).links.is_null() {
            return std::ptr::null_mut();
        }
        let links = (*pool).links;
        let mut head = (*pool).head.load(Ordering::Acquire);
        loop {
            let slot = head as u32;
            if slot == EMPTY_SLOT {
                return std::ptr::null_mut();
            }
            let next = (*links.add(slot as usize)).load(Ordering::Relaxed) & SLOT_MASK;
            let new_head = (head & TAG_MASK) | u64::from(next);
            match (*pool).head.compare_exchange_weak(
                head,
                new_head,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    (*pool).used.fetch_add(1, Ordering::AcqRel);
                    let live = (*pool).live_mask;
                    (*links.add(slot as usize)).fetch_or(live, Ordering::Relaxed);
                    let job =
                        (base + ((*pool).stride as usize).wrapping_mul(slot as usize)) as *mut u8;
                    #[cfg(windows)]
                    if (*pool).tracker != 0 {
                        let addr = TRACK_ALLOC_ADDR.load(Ordering::Acquire);
                        if addr != 0 {
                            let track: TrackFn = std::mem::transmute(addr);
                            track(pool, job);
                        }
                    }
                    return job;
                }
                Err(now) => head = now,
            }
        }
    }
}

extern "system" fn alloc_slow(pool: *mut AsyncJobPool, flags: u32) -> *mut u8 {
    for _ in 0..BRIEF_SPINS {
        std::hint::spin_loop();
        // SAFETY: `pool` comes from `[base + pool_global_rva]` in `+0x54_8C0`.
        let job = unsafe { try_pop_pool(pool) };
        if !job.is_null() {
            return job;
        }
    }

    if flags & FLAG_RETURN_HANDLE == 0 {
        let allocated = OVERFLOW.lock().unwrap_or_else(|e| e.into_inner()).alloc();
        if let Some((job, in_use, peak, total, grew)) = allocated {
            if total == 1 || grew || total.is_power_of_two() {
                let (pool_used, pool_count) = if pool.is_null() {
                    (0, 0)
                } else {
                    // SAFETY: `pool` is non-null and points to the live `AsyncJobPool`.
                    unsafe { ((*pool).used.load(Ordering::Relaxed), (*pool).count) }
                };
                tracing::info!(
                    pool_used,
                    pool_count,
                    overflow_in_use = in_use,
                    overflow_peak = peak,
                    overflow_total = total,
                    "async_job_pool_overflow_allocated"
                );
            }
            return job;
        }
    }

    // Only reached if a caller requests a pool-index handle (`flags & 0x10`,
    // unused in retail) or all 65,536 overflow slots are simultaneously live.
    let mut tries = 0u32;
    loop {
        tries = tries.wrapping_add(1);
        if tries & 0xf == 0 {
            std::thread::sleep(std::time::Duration::from_millis(1));
        } else {
            std::hint::spin_loop();
        }
        // SAFETY: as above.
        let job = unsafe { try_pop_pool(pool) };
        if !job.is_null() {
            return job;
        }
    }
}

extern "system" fn release_job(pool: *mut AsyncJobPool, job: *mut u8) {
    if job.is_null() {
        return;
    }
    if !pool.is_null() {
        // SAFETY: `pool` is `[base + pool_global_rva]` loaded in `+0x256_FA70`.
        unsafe {
            let base = (*pool).base;
            let stride = (*pool).stride as usize;
            let count = (*pool).count as usize;
            let off = (job as usize).wrapping_sub(base);
            if base != 0
                && stride != 0
                && !(*pool).links.is_null()
                && off < stride.saturating_mul(count)
                && off.is_multiple_of(stride)
            {
                let slot = (off / stride) as u32;
                let link = &*(*pool).links.add(slot as usize);
                let old_gen = link.load(Ordering::Relaxed) & GEN_MASK;
                let new_gen = if old_gen < GEN_MASK {
                    old_gen.wrapping_add(GEN_STEP)
                } else {
                    GEN_STEP
                };
                (*pool).used.fetch_sub(1, Ordering::AcqRel);
                let mut head = (*pool).head.load(Ordering::Acquire);
                loop {
                    let head_idx = (head as u32) & SLOT_MASK;
                    let new_tag = (head & TAG_MASK).wrapping_add(TAG_STEP);
                    let new_head = new_tag | u64::from(slot);
                    link.store(new_gen | head_idx, Ordering::Relaxed);
                    match (*pool).head.compare_exchange_weak(
                        head,
                        new_head,
                        Ordering::AcqRel,
                        Ordering::Acquire,
                    ) {
                        Ok(_) => break,
                        Err(now) => head = now,
                    }
                }
                #[cfg(windows)]
                if (*pool).tracker != 0 {
                    let addr = TRACK_FREE_ADDR.load(Ordering::Acquire);
                    if addr != 0 {
                        let track: TrackFn = std::mem::transmute(addr);
                        track(pool, job);
                    }
                }
                return;
            }
        }
    }

    OVERFLOW.lock().unwrap_or_else(|e| e.into_inner()).free(job);
}

/// Builds the in-place slow-path patch replacing `+0x54_982..+0x54_A45`:
/// calls `alloc_slow(r12, [rsi+8])`, moves return value to `rbx`, and jumps to
/// `alloc_cont_rva`.
#[cfg(any(windows, test))]
fn build_alloc_slow_patch(
    alloc_slow_rva: usize,
    alloc_cont_rva: usize,
    len: usize,
    fn_addr: usize,
) -> Option<Vec<u8>> {
    if len < 26 {
        return None;
    }
    let mut patch = vec![0x90u8; len];
    let mut i = 0;
    // mov rcx, r12
    patch[i..i + 3].copy_from_slice(&[0x4C, 0x89, 0xE1]);
    i += 3;
    // mov edx, dword ptr [rsi + 0x8]
    patch[i..i + 3].copy_from_slice(&[0x8B, 0x56, 0x08]);
    i += 3;
    // movabs rax, fn_addr
    patch[i..i + 2].copy_from_slice(&[0x48, 0xB8]);
    i += 2;
    patch[i..i + 8].copy_from_slice(&(fn_addr as u64).to_le_bytes());
    i += 8;
    // call rax
    patch[i..i + 2].copy_from_slice(&[0xFF, 0xD0]);
    i += 2;
    // mov rbx, rax
    patch[i..i + 3].copy_from_slice(&[0x48, 0x89, 0xC3]);
    i += 3;
    // jmp rel32 -> alloc_cont_rva
    let rel = (alloc_cont_rva as isize).checked_sub((alloc_slow_rva + i + 5) as isize)?;
    let rel = i32::try_from(rel).ok()?;
    patch[i] = 0xE9;
    patch[i + 1..i + 5].copy_from_slice(&rel.to_le_bytes());
    Some(patch)
}

/// Builds the in-place release patch replacing `+0x256_FD63..+0x256_FDF5`:
/// loads `rcx = *[pool_global_addr]`, `rdx = rsi`, calls `release_job`, and
/// jumps to `release_cont_rva`.
#[cfg(any(windows, test))]
fn build_release_pool_patch(
    release_rva: usize,
    release_cont_rva: usize,
    len: usize,
    pool_global_addr: usize,
    fn_addr: usize,
) -> Option<Vec<u8>> {
    if len < 33 {
        return None;
    }
    let mut patch = vec![0x90u8; len];
    let mut i = 0;
    // movabs rcx, pool_global_addr; mov rcx, qword ptr [rcx]
    patch[i..i + 2].copy_from_slice(&[0x48, 0xB9]);
    i += 2;
    patch[i..i + 8].copy_from_slice(&(pool_global_addr as u64).to_le_bytes());
    i += 8;
    patch[i..i + 3].copy_from_slice(&[0x48, 0x8B, 0x09]);
    i += 3;
    // mov rdx, rsi
    patch[i..i + 3].copy_from_slice(&[0x48, 0x89, 0xF2]);
    i += 3;
    // movabs rax, fn_addr
    patch[i..i + 2].copy_from_slice(&[0x48, 0xB8]);
    i += 2;
    patch[i..i + 8].copy_from_slice(&(fn_addr as u64).to_le_bytes());
    i += 8;
    // call rax
    patch[i..i + 2].copy_from_slice(&[0xFF, 0xD0]);
    i += 2;
    // jmp rel32 -> release_cont_rva
    let rel = (release_cont_rva as isize).checked_sub((release_rva + i + 5) as isize)?;
    let rel = i32::try_from(rel).ok()?;
    patch[i] = 0xE9;
    patch[i + 1..i + 5].copy_from_slice(&rel.to_le_bytes());
    Some(patch)
}

#[cfg(windows)]
pub(crate) fn install(image_base: usize, mapped: &[u8], h: AsyncJobPoolHooks) -> bool {
    if h.pool_global_rva + 8 > mapped.len()
        || h.alloc_cont_rva > mapped.len()
        || h.release_cont_rva > mapped.len()
        || h.alloc_slow.rva + h.alloc_slow.len != h.alloc_cont_rva
        || h.release_pool.rva + h.release_pool.len != h.release_cont_rva
    {
        tracing::warn!(
            guard = "async_job_pool",
            reason = "invalid_layout",
            "stability_guard_skipped"
        );
        return false;
    }
    if let Err(error) = verify_entries(
        mapped,
        &[
            h.empty_check,
            h.alloc_slow,
            h.release_pool,
            h.track_alloc,
            h.track_free,
        ],
    )
    .and_then(|()| verify_refs(mapped, h.refs))
    {
        tracing::warn!(guard = "async_job_pool", %error, "stability_guard_skipped");
        return false;
    }

    let alloc_addr = image_base + h.alloc_slow.rva;
    let release_addr = image_base + h.release_pool.rva;
    // SAFETY: verified mapped `.text` before title threads start.
    let Ok(orig_alloc) = (unsafe {
        super::host::read_verified_bytes(alloc_addr, h.alloc_slow.len, h.alloc_slow.hash)
    }) else {
        return false;
    };

    let Some(slow_patch) = build_alloc_slow_patch(
        h.alloc_slow.rva,
        h.alloc_cont_rva,
        h.alloc_slow.len,
        alloc_slow as *const () as usize,
    ) else {
        return false;
    };
    let Some(rel_patch) = build_release_pool_patch(
        h.release_pool.rva,
        h.release_cont_rva,
        h.release_pool.len,
        image_base + h.pool_global_rva,
        release_job as *const () as usize,
    ) else {
        return false;
    };

    TRACK_ALLOC_ADDR.store(image_base + h.track_alloc_rva, Ordering::Release);
    TRACK_FREE_ADDR.store(image_base + h.track_free_rva, Ordering::Release);

    // SAFETY: verified exact retail slow-path span with no interior entry points.
    if let Err(error) =
        unsafe { super::host::patch_bytes_hashed(alloc_addr, h.alloc_slow.hash, &slow_patch) }
    {
        tracing::warn!(guard = "async_job_pool", step = "alloc_slow", %error, "stability_guard_skipped");
        return false;
    }
    // SAFETY: verified exact retail release span with no interior entry points.
    if let Err(error) =
        unsafe { super::host::patch_bytes_hashed(release_addr, h.release_pool.hash, &rel_patch) }
    {
        // SAFETY: restoring idle verified `.text` bytes on install failure.
        let _ = unsafe { super::host::write_code_bytes(alloc_addr, &orig_alloc) };
        tracing::warn!(guard = "async_job_pool", step = "release_pool", %error, "stability_guard_skipped");
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overflow_pool_allocates_aligned_slots_reuses_and_caps() {
        let mut pool = OverflowPool::new(4);
        let mut ptrs = Vec::new();
        for i in 0..4 {
            let (ptr, in_use, peak, total, grew) = pool.alloc().expect("slot");
            assert_eq!(ptr as usize % 64, 0, "64-byte aligned");
            assert_eq!(in_use, i + 1);
            assert_eq!(peak, i + 1);
            assert_eq!(total, (i + 1) as u64);
            assert_eq!(grew, i == 0);
            ptrs.push(ptr);
        }
        assert!(pool.alloc().is_none(), "capped at max_slots");

        pool.free(ptrs[1]);
        let (reused, in_use, peak, total, grew) = pool.alloc().expect("reused");
        assert_eq!(reused, ptrs[1]);
        assert_eq!(in_use, 4);
        assert_eq!(peak, 4);
        assert_eq!(total, 5);
        assert!(!grew);
    }

    #[test]
    fn retail_pool_pop_release_and_overflow_fallback_round_trip() {
        let mut backing = vec![0u8; JOB_SIZE * 2];
        let mut links = [AtomicU32::new(1), AtomicU32::new(EMPTY_SLOT)];
        let mut pool = AsyncJobPool {
            base: backing.as_mut_ptr() as usize,
            stride: JOB_SIZE as u32,
            count: 2,
            used: AtomicU32::new(0),
            _pad14: 0,
            tracker: 0,
            head: AtomicU64::new(0),
            links: links.as_mut_ptr(),
            live_mask: 0x0002_0000,
            _pad34: 0,
        };

        // Pop both retail slots through `alloc_slow`.
        let p0 = alloc_slow(&mut pool, 0);
        let p1 = alloc_slow(&mut pool, 0);
        assert_eq!(p0 as usize, backing.as_ptr() as usize);
        assert_eq!(p1 as usize, backing.as_ptr() as usize + JOB_SIZE);
        assert_eq!(pool.used.load(Ordering::Acquire), 2);
        assert_eq!(pool.head.load(Ordering::Acquire) as u32, EMPTY_SLOT);

        // Next allocation spills into a 64-byte-aligned overflow slot.
        let p_over = alloc_slow(&mut pool, 0);
        assert!(!p_over.is_null());
        assert_eq!(p_over as usize % 64, 0);
        assert!(
            (p_over as usize) < backing.as_ptr() as usize
                || (p_over as usize) >= backing.as_ptr() as usize + backing.len()
        );

        // Releasing overflow slot does not touch retail pool; releasing retail slot
        // pushes it back with incremented tag & generation.
        release_job(&mut pool, p_over);
        assert_eq!(pool.used.load(Ordering::Acquire), 2);
        release_job(&mut pool, p1);
        assert_eq!(pool.used.load(Ordering::Acquire), 1);
        assert_eq!(pool.head.load(Ordering::Acquire), TAG_STEP | 1);
        assert_eq!(
            links[1].load(Ordering::Acquire),
            (GEN_STEP * 2) | EMPTY_SLOT
        );

        // Subsequent `alloc_slow` gets the freed retail slot back.
        let p1_again = alloc_slow(&mut pool, 0);
        assert_eq!(p1_again, p1);
        release_job(&mut pool, p1_again);
        release_job(&mut pool, p0);
        assert_eq!(pool.used.load(Ordering::Acquire), 0);
    }

    #[test]
    fn alloc_and_release_patches_encode_exact_jumps() {
        let slow = build_alloc_slow_patch(0x54_982, 0x54_A45, 195, 0x1122_3344_5566_7788)
            .expect("slow patch");
        assert_eq!(slow.len(), 195);
        assert_eq!(&slow[0..6], &[0x4C, 0x89, 0xE1, 0x8B, 0x56, 0x08]);
        assert_eq!(slow[21], 0xE9);
        let rel = i32::from_le_bytes(slow[22..26].try_into().unwrap());
        assert_eq!((0x54_982isize + 26 + rel as isize) as usize, 0x54_A45);
        assert!(slow[26..].iter().all(|&b| b == 0x90));

        let release = build_release_pool_patch(
            0x256_FD63,
            0x256_FDF5,
            146,
            0x1_4764_A8F0,
            0x8877_6655_4433_2211,
        )
        .expect("release patch");
        assert_eq!(release.len(), 146);
        assert_eq!(&release[0..2], &[0x48, 0xB9]);
        assert_eq!(
            u64::from_le_bytes(release[2..10].try_into().unwrap()),
            0x1_4764_A8F0
        );
        assert_eq!(&release[10..16], &[0x48, 0x8B, 0x09, 0x48, 0x89, 0xF2]);
        assert_eq!(release[28], 0xE9);
        let rel = i32::from_le_bytes(release[29..33].try_into().unwrap());
        assert_eq!((0x256_FD63isize + 33 + rel as isize) as usize, 0x256_FDF5);
        assert!(release[33..].iter().all(|&b| b == 0x90));
    }
}
