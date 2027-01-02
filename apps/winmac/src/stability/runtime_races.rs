// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
//! Runtime race & capacity guards (`page_transitions`, `job_contexts`/`LOAD_JOB`,
//! `mixer/chains`, `map_types`; clean-room port of `PengVIn`,
//! GPL-3.0-or-later).

#[cfg(windows)]
use std::sync::atomic::{AtomicU8, AtomicUsize};
use std::sync::atomic::{AtomicU32, Ordering};

#[cfg(windows)]
use super::game::{
    JobContextsHooks, MapTypesHooks, MixerChainsHooks, PageTransitionsHooks, verify_entries,
    verify_refs,
};

// --- 1. Page transitions stale animation-manager guard ---

#[cfg(windows)]
const PT_PLAYING_OFF: usize = 0x2d8;
#[cfg(windows)]
const PT_ANIMATED_OFF: usize = 0x308;

#[cfg(windows)]
#[repr(C)]
struct Playing {
    id: u32,
    animations: usize,
}

#[cfg(windows)]
const PT_NOTHING: Playing = Playing {
    id: u32::MAX,
    animations: 0,
};

#[cfg(windows)]
static PT_PLAY_ADDR: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static PT_WIDGET_OF_ADDR: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static PT_ANIMATIONS_OF_ADDR: AtomicUsize = AtomicUsize::new(0);

#[cfg(windows)]
extern "system" fn page_transition_play_guarded(container: usize, started: usize, name: u32) {
    type PlayFn = unsafe extern "system" fn(usize, usize, u32);
    type LookupFn = unsafe extern "system" fn(usize) -> usize;

    // SAFETY: verified title routines stored before patching `enters`/`leaves`.
    unsafe {
        let original: PlayFn = std::mem::transmute(PT_PLAY_ADDR.load(Ordering::Acquire));
        if container != 0 {
            let widget_of: LookupFn =
                std::mem::transmute(PT_WIDGET_OF_ADDR.load(Ordering::Acquire));
            let animations_of: LookupFn =
                std::mem::transmute(PT_ANIMATIONS_OF_ADDR.load(Ordering::Acquire));
            let animated = widget_of(*((container + PT_ANIMATED_OFF) as *const usize));
            let playing = (container + PT_PLAYING_OFF) as *mut Playing;
            if animated != 0
                && (*playing).animations != 0
                && (*playing).animations != animations_of(animated)
            {
                *playing = PT_NOTHING;
                tracing::info!("page_transition_stale_animation_cleared");
            }
        }
        original(container, started, name);
    }
}

#[cfg(windows)]
pub(crate) fn install_page_transitions(
    image_base: usize,
    mapped: &[u8],
    h: PageTransitionsHooks,
) -> bool {
    if let Err(error) = verify_entries(
        mapped,
        &[h.play, h.enters, h.leaves, h.widget_of, h.animations_of],
    )
    .and_then(|()| verify_refs(mapped, h.refs))
    {
        tracing::warn!(guard = "page_transitions", %error, "stability_guard_skipped");
        return false;
    }

    let enters_addr = image_base + h.enters.rva;
    let leaves_addr = image_base + h.leaves.rva;
    // SAFETY: verified mapped `.text` before title threads start.
    let Ok(orig_enters) =
        (unsafe { super::host::read_verified_bytes(enters_addr, h.enters.len, h.enters.hash) })
    else {
        return false;
    };

    PT_PLAY_ADDR.store(image_base + h.play.rva, Ordering::Release);
    PT_WIDGET_OF_ADDR.store(image_base + h.widget_of.rva, Ordering::Release);
    PT_ANIMATIONS_OF_ADDR.store(image_base + h.animations_of.rva, Ordering::Release);

    let hook = page_transition_play_guarded as *const () as usize;
    // SAFETY: verified 5-byte `call rel32` sites before title threads start.
    if let Err(error) =
        unsafe { super::host::hook_call_site_hashed(enters_addr, h.enters.hash, hook) }
    {
        tracing::warn!(guard = "page_transitions", site = "enters", %error, "stability_guard_skipped");
        return false;
    }
    if let Err(error) =
        unsafe { super::host::hook_call_site_hashed(leaves_addr, h.leaves.hash, hook) }
    {
        let _ = unsafe { super::host::write_code_bytes(enters_addr, &orig_enters) };
        tracing::warn!(guard = "page_transitions", site = "leaves", %error, "stability_guard_skipped");
        return false;
    }
    true
}

// --- 2. Pool-size expansion (`JOB_CONTEXTS` / `INTERIORS` / `ASYNC_JOBS`) & `LOAD_JOB` fast-return ---

const JOB_CONTEXTS_HASH: u32 = 0x2B86_8553;
const JOB_CONTEXTS_MIN: u32 = 16;
const INTERIORS_HASH: u32 = 0xDA79_3F18;
const INTERIORS_MIN: u32 = 256;
const ASYNC_JOBS_HASH: u32 = 0xD984_B168;
const ASYNC_JOBS_MIN: u32 = 2048;

#[repr(C)]
struct PoolSize {
    hash: u32,
    size: i32,
    next: *const PoolSize,
}

extern "system" fn pool_size_hook(
    table: *const *const PoolSize,
    buckets: u32,
    hash: u32,
    default: u32,
) -> u32 {
    let mut size = default;
    if buckets != 0 && !table.is_null() {
        // SAFETY: title's chained pool-size lookup table with `buckets` heads.
        unsafe {
            let mut entry = *table.add((hash % buckets) as usize);
            while !entry.is_null() {
                if (*entry).hash == hash {
                    if (*entry).size != -1 {
                        size = (*entry).size as u32;
                    }
                    break;
                }
                entry = (*entry).next;
            }
        }
    }
    match hash {
        JOB_CONTEXTS_HASH => size.max(JOB_CONTEXTS_MIN),
        INTERIORS_HASH => size.max(INTERIORS_MIN),
        ASYNC_JOBS_HASH => size.max(ASYNC_JOBS_MIN),
        _ => size,
    }
}

#[cfg(windows)]
pub(crate) fn install_job_contexts(
    image_base: usize,
    mapped: &[u8],
    h: JobContextsHooks,
) -> bool {
    let mut any = false;

    if let Err(error) = verify_entries(mapped, &[h.pool_size]) {
        tracing::warn!(guard = "job_contexts", %error, "stability_guard_skipped");
    } else {
        // SAFETY: verified leaf lookup function before title threads start.
        match unsafe {
            super::host::hook_replace_hashed(
                image_base + h.pool_size.rva,
                h.pool_size.len,
                h.pool_size.hash,
                pool_size_hook as *const () as usize,
            )
        } {
            Ok(()) => any = true,
            Err(error) => tracing::warn!(guard = "job_contexts", %error, "stability_guard_skipped"),
        }
    }

    any
}

// --- 3. Atomic audio-chain clear counter (`mixer/chains`) ---

#[cfg(windows)]
const MC_CLEARS_ON_THE_WAY: usize = 0x80d;
#[cfg(windows)]
const MC_NUMBERS: usize = 0x38;
#[cfg(windows)]
const MC_IN_PLACE: usize = 0xd4;
#[cfg(windows)]
const MC_HOLDS_EARLIER: usize = 0xd5;

/// `mov byte [rsi+0x80c], 0; lock inc byte [rsi+0x80d]; 9-byte nop` (23 B).
#[cfg(windows)]
const MC_COUNTS_A_CLEAR: [u8; 23] = [
    0xC6, 0x86, 0x0C, 0x08, 0x00, 0x00, 0x00, 0xF0, 0xFE, 0x86, 0x0D, 0x08, 0x00, 0x00, 0x66, 0x0F,
    0x1F, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00,
];
/// `lock dec byte [rcx+0x80d]` (7 B).
#[cfg(windows)]
const MC_FORGETS_ONE_CLEAR: [u8; 7] = [0xF0, 0xFE, 0x89, 0x0D, 0x08, 0x00, 0x00];

#[cfg(windows)]
static MC_SWAP_ADDR: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static MC_TUNE_ADDR: AtomicUsize = AtomicUsize::new(0);

#[cfg(windows)]
extern "system" fn mixer_chain_swap_guarded(
    chain: usize,
    effects: usize,
    group: usize,
    values: usize,
) {
    type StepFn = unsafe extern "system" fn(usize, usize, usize, usize);
    // SAFETY: verified audio-chain pointers; `CLEARS_ON_THE_WAY` is maintained atomically.
    unsafe {
        if chain != 0 && group != 0 {
            let holds_earlier = ((chain + MC_HOLDS_EARLIER) as *const u8).read() != 0;
            let clears = AtomicU8::from_ptr((group + MC_CLEARS_ON_THE_WAY) as *mut u8);
            if !holds_earlier && clears.load(Ordering::Acquire) != 0 {
                return;
            }
        }
        let original: StepFn = std::mem::transmute(MC_SWAP_ADDR.load(Ordering::Acquire));
        original(chain, effects, group, values);
    }
}

#[cfg(windows)]
extern "system" fn mixer_chain_tune_guarded(
    group: usize,
    values: usize,
    effects: usize,
    numbers: usize,
) {
    type StepFn = unsafe extern "system" fn(usize, usize, usize, usize);
    // SAFETY: `numbers` points to `chain + 0x38` on the title's mixer call path.
    unsafe {
        if numbers >= MC_NUMBERS && ((numbers - MC_NUMBERS + MC_IN_PLACE) as *const u8).read() == 0
        {
            return;
        }
        let original: StepFn = std::mem::transmute(MC_TUNE_ADDR.load(Ordering::Acquire));
        original(group, values, effects, numbers);
    }
}

#[cfg(windows)]
pub(crate) fn install_mixer_chains(image_base: usize, mapped: &[u8], h: MixerChainsHooks) -> bool {
    if h.swap_rva >= mapped.len()
        || h.tune_rva >= mapped.len()
        || h.clear.len != MC_COUNTS_A_CLEAR.len()
        || h.cleared.len != MC_FORGETS_ONE_CLEAR.len()
    {
        tracing::warn!(
            guard = "mixer_chains",
            reason = "invalid_layout",
            "stability_guard_skipped"
        );
        return false;
    }
    if let Err(error) = verify_entries(
        mapped,
        &[h.clear, h.cleared, h.first_swap, h.first_tune, h.later_swap],
    )
    .and_then(|()| verify_refs(mapped, h.refs))
    {
        tracing::warn!(guard = "mixer_chains", %error, "stability_guard_skipped");
        return false;
    }

    let clear_addr = image_base + h.clear.rva;
    let cleared_addr = image_base + h.cleared.rva;
    let first_swap_addr = image_base + h.first_swap.rva;
    let first_tune_addr = image_base + h.first_tune.rva;
    let later_swap_addr = image_base + h.later_swap.rva;

    // SAFETY: verified mapped `.text` before title threads start.
    let Ok(orig_clear) =
        (unsafe { super::host::read_verified_bytes(clear_addr, h.clear.len, h.clear.hash) })
    else {
        return false;
    };
    // SAFETY: verified mapped `.text` before title threads start.
    let Ok(orig_cleared) =
        (unsafe { super::host::read_verified_bytes(cleared_addr, h.cleared.len, h.cleared.hash) })
    else {
        return false;
    };
    // SAFETY: verified mapped `.text` before title threads start.
    let Ok(orig_first_swap) = (unsafe {
        super::host::read_verified_bytes(first_swap_addr, h.first_swap.len, h.first_swap.hash)
    }) else {
        return false;
    };
    // SAFETY: verified mapped `.text` before title threads start.
    let Ok(orig_first_tune) = (unsafe {
        super::host::read_verified_bytes(first_tune_addr, h.first_tune.len, h.first_tune.hash)
    }) else {
        return false;
    };

    MC_SWAP_ADDR.store(image_base + h.swap_rva, Ordering::Release);
    MC_TUNE_ADDR.store(image_base + h.tune_rva, Ordering::Release);

    let swap_hook = mixer_chain_swap_guarded as *const () as usize;
    let tune_hook = mixer_chain_tune_guarded as *const () as usize;

    // SAFETY: all 5 sites verified above before title threads start; rollback on any failure.
    if let Err(error) =
        unsafe { super::host::patch_bytes_hashed(clear_addr, h.clear.hash, &MC_COUNTS_A_CLEAR) }
    {
        tracing::warn!(guard = "mixer_chains", step = "clear", %error, "stability_guard_skipped");
        return false;
    }
    if let Err(error) = unsafe {
        super::host::patch_bytes_hashed(cleared_addr, h.cleared.hash, &MC_FORGETS_ONE_CLEAR)
    } {
        // SAFETY: restoring idle verified `.text` bytes on install failure.
        let _ = unsafe { super::host::write_code_bytes(clear_addr, &orig_clear) };
        tracing::warn!(guard = "mixer_chains", step = "cleared", %error, "stability_guard_skipped");
        return false;
    }
    // SAFETY: verified 5-byte `call rel32` site before title threads start.
    if let Err(error) =
        unsafe { super::host::hook_call_site_hashed(first_swap_addr, h.first_swap.hash, swap_hook) }
    {
        // SAFETY: restoring idle verified `.text` bytes on install failure.
        let _ = unsafe { super::host::write_code_bytes(cleared_addr, &orig_cleared) };
        // SAFETY: restoring idle verified `.text` bytes on install failure.
        let _ = unsafe { super::host::write_code_bytes(clear_addr, &orig_clear) };
        tracing::warn!(guard = "mixer_chains", step = "first_swap", %error, "stability_guard_skipped");
        return false;
    }
    // SAFETY: verified 5-byte `call rel32` site before title threads start.
    if let Err(error) =
        unsafe { super::host::hook_call_site_hashed(first_tune_addr, h.first_tune.hash, tune_hook) }
    {
        // SAFETY: restoring idle verified `.text` bytes on install failure.
        let _ = unsafe { super::host::write_code_bytes(first_swap_addr, &orig_first_swap) };
        // SAFETY: restoring idle verified `.text` bytes on install failure.
        let _ = unsafe { super::host::write_code_bytes(cleared_addr, &orig_cleared) };
        // SAFETY: restoring idle verified `.text` bytes on install failure.
        let _ = unsafe { super::host::write_code_bytes(clear_addr, &orig_clear) };
        tracing::warn!(guard = "mixer_chains", step = "first_tune", %error, "stability_guard_skipped");
        return false;
    }
    // SAFETY: verified 5-byte `call rel32` site before title threads start.
    if let Err(error) =
        unsafe { super::host::hook_call_site_hashed(later_swap_addr, h.later_swap.hash, swap_hook) }
    {
        // SAFETY: restoring idle verified `.text` bytes on install failure.
        let _ = unsafe { super::host::write_code_bytes(first_tune_addr, &orig_first_tune) };
        // SAFETY: restoring idle verified `.text` bytes on install failure.
        let _ = unsafe { super::host::write_code_bytes(first_swap_addr, &orig_first_swap) };
        // SAFETY: restoring idle verified `.text` bytes on install failure.
        let _ = unsafe { super::host::write_code_bytes(cleared_addr, &orig_cleared) };
        // SAFETY: restoring idle verified `.text` bytes on install failure.
        let _ = unsafe { super::host::write_code_bytes(clear_addr, &orig_clear) };
        tracing::warn!(guard = "mixer_chains", step = "later_swap", %error, "stability_guard_skipped");
        return false;
    }
    true
}

// --- 4. Map-types reserve overflow guard (`+0x96_2D70`) ---

#[cfg(windows)]
const MT_RESERVE_SIZE: usize = 0xc;
#[cfg(windows)]
const MT_RESERVE_USED: usize = 0x10;
#[cfg(windows)]
const MT_FIRST_INDEX: usize = 0x8;
#[cfg(windows)]
const MT_KEPT: usize = 0xdc;
#[cfg(windows)]
const MT_ADMITTED: usize = 0xe0;
#[cfg(windows)]
const MT_FULL: usize = 0xe4;
#[cfg(windows)]
const MT_TYPES: usize = 0x18;
#[cfg(windows)]
const MT_TYPE_COUNT: usize = 0x20;
#[cfg(windows)]
const MT_NAME: usize = 0x8;

#[cfg(windows)]
static MT_ORIG: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static MT_FIND_ADDR: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static MT_GLOBAL_INDEX_ADDR: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static MT_PLACED_ADDR: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static MT_RESERVE_ADDR: AtomicUsize = AtomicUsize::new(0);

#[cfg(windows)]
unsafe fn map_types_missing(store: usize, file: u32) -> u32 {
    type GlobalIndexFn = unsafe extern "system" fn(u32, *mut u32, u32) -> *mut u32;
    type PlacedFn = unsafe extern "system" fn(*mut [usize; 19], u32);
    type FindFn = unsafe extern "system" fn(u64, *mut u32, u8) -> usize;

    // SAFETY: verified title functions and `store` layout from `+0x96_2D70`.
    unsafe {
        let global_index: GlobalIndexFn =
            std::mem::transmute(MT_GLOBAL_INDEX_ADDR.load(Ordering::Acquire));
        let placed: PlacedFn = std::mem::transmute(MT_PLACED_ADDR.load(Ordering::Acquire));
        let find: FindFn = std::mem::transmute(MT_FIND_ADDR.load(Ordering::Acquire));
        let mut index = 0u32;
        global_index(
            ((store + MT_FIRST_INDEX) as *const u32).read(),
            &mut index,
            file,
        );
        let mut resource = [0usize; 19];
        placed(&mut resource, index);
        let contents = resource[2];
        if contents == 0 {
            return 0;
        }
        let types = ((contents + MT_TYPES) as *const *const usize).read();
        let count = ((contents + MT_TYPE_COUNT) as *const u16).read();
        if types.is_null() || count == 0 {
            return 0;
        }
        (0..usize::from(count))
            .filter(|&at| {
                let entry = types.add(at).read();
                entry != 0
                    && find(
                        ((entry + MT_NAME) as *const u64).read(),
                        std::ptr::null_mut(),
                        1,
                    ) == 0
            })
            .count() as u32
    }
}

/// Pure admission check shared by `map_types_fits_guarded` and unit tests.
#[cfg(any(windows, test))]
fn try_admit_map_types(
    admitted: &AtomicU32,
    new_count: u32,
    reserve_used: u32,
    reserve_size: u32,
) -> bool {
    let before = admitted.fetch_add(new_count, Ordering::AcqRel);
    if u64::from(reserve_used) + u64::from(before) + u64::from(new_count) <= u64::from(reserve_size)
    {
        true
    } else {
        admitted.fetch_sub(new_count, Ordering::AcqRel);
        false
    }
}

#[cfg(windows)]
extern "system" fn map_types_fits_guarded(store: usize, file: u32) -> u8 {
    type FitsFn = unsafe extern "system" fn(usize, u32) -> u8;
    // SAFETY: verified `fits` detour trampoline and `store`/`RESERVE` layout.
    unsafe {
        let original: FitsFn = std::mem::transmute(MT_ORIG.load(Ordering::Acquire));
        if store == 0 {
            return original(store, file);
        }
        let kept = AtomicU32::from_ptr((store + MT_KEPT) as *mut u32);
        let counted = kept.load(Ordering::Acquire) != 0;
        if original(store, file) == 0 {
            return 0;
        }
        if counted && kept.load(Ordering::Acquire) != 0 {
            return 1;
        }
        let reserve = *(MT_RESERVE_ADDR.load(Ordering::Acquire) as *const usize);
        if reserve == 0 {
            return 1;
        }
        let new_count = map_types_missing(store, file);
        let admitted = AtomicU32::from_ptr((store + MT_ADMITTED) as *mut u32);
        let size = ((reserve + MT_RESERVE_SIZE) as *const u32).read();
        let used =
            AtomicU32::from_ptr((reserve + MT_RESERVE_USED) as *mut u32).load(Ordering::Acquire);
        if try_admit_map_types(admitted, new_count, used, size) {
            1
        } else {
            AtomicU8::from_ptr((store + MT_FULL) as *mut u8).store(1, Ordering::Release);
            0
        }
    }
}

#[cfg(windows)]
pub(crate) fn install_map_types(image_base: usize, mapped: &[u8], h: MapTypesHooks) -> bool {
    if h.global_index_rva >= mapped.len()
        || h.placed_rva >= mapped.len()
        || h.reserve_rva + 8 > mapped.len()
    {
        tracing::warn!(
            guard = "map_types",
            reason = "out_of_bounds",
            "stability_guard_skipped"
        );
        return false;
    }
    if let Err(error) = verify_entries(mapped, &[h.fits_full, h.fits_entry, h.find])
        .and_then(|()| verify_refs(mapped, h.refs))
    {
        tracing::warn!(guard = "map_types", %error, "stability_guard_skipped");
        return false;
    }

    MT_FIND_ADDR.store(image_base + h.find.rva, Ordering::Release);
    MT_GLOBAL_INDEX_ADDR.store(image_base + h.global_index_rva, Ordering::Release);
    MT_PLACED_ADDR.store(image_base + h.placed_rva, Ordering::Release);
    MT_RESERVE_ADDR.store(image_base + h.reserve_rva, Ordering::Release);

    // SAFETY: verified 15-byte position-independent prologue before title threads start.
    match unsafe {
        super::host::hook_detour_hashed(
            image_base + h.fits_entry.rva,
            h.fits_entry.len,
            h.fits_entry.hash,
            map_types_fits_guarded as *const () as usize,
        )
    } {
        Ok(tramp) => {
            MT_ORIG.store(tramp, Ordering::Release);
            true
        }
        Err(error) => {
            tracing::warn!(guard = "map_types", %error, "stability_guard_skipped");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_size_hook_raises_only_target_hashes() {
        let e3 = PoolSize {
            hash: ASYNC_JOBS_HASH,
            size: 448,
            next: std::ptr::null(),
        };
        let e2 = PoolSize {
            hash: INTERIORS_HASH,
            size: 64,
            next: &e3,
        };
        let e1 = PoolSize {
            hash: JOB_CONTEXTS_HASH,
            size: 3,
            next: &e2,
        };
        let other = PoolSize {
            hash: 0x1234_5678,
            size: 5,
            next: &e1,
        };
        let buckets = [&other as *const PoolSize];
        assert_eq!(
            pool_size_hook(buckets.as_ptr(), 1, JOB_CONTEXTS_HASH, 1),
            16
        );
        assert_eq!(pool_size_hook(buckets.as_ptr(), 1, INTERIORS_HASH, 1), 256);
        assert_eq!(
            pool_size_hook(buckets.as_ptr(), 1, ASYNC_JOBS_HASH, 1),
            2048
        );
        assert_eq!(pool_size_hook(buckets.as_ptr(), 1, 0x1234_5678, 1), 5);
        assert_eq!(pool_size_hook(std::ptr::null(), 0, 0x9999_9999, 7), 7);
    }

    #[test]
    fn map_types_admission_backs_out_on_overflow() {
        let admitted = AtomicU32::new(10);
        assert!(try_admit_map_types(&admitted, 5, 80, 100));
        assert_eq!(admitted.load(Ordering::SeqCst), 15);
        assert!(!try_admit_map_types(&admitted, 6, 80, 100));
        assert_eq!(admitted.load(Ordering::SeqCst), 15);
    }
}
