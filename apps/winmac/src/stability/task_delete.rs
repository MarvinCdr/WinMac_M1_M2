// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
//! Unified `g_bAllowImmediateTaskDelete` synchronization gate across all four
//! retail `1.0.2.1` writers (`task_delete_sync`; clean-room port of
//! `PengVIn`, GPL-3.0-or-later).
//!
//! Fixes the open `BP @ +0x3bf4` field crash (`F0D0Y8DEVE1`): whenever the
//! refcounted World/Entity DAG finishes while Ped AI Phase 0 is still running
//! `aiTaskTree::UpdateTask`, the stock refcount release flipped
//! `g_bAllowImmediateTaskDelete` (`+0x6C6_FA55`) back to `1`, letting a
//! concurrent `CTask::Delete` destroy a live task mid-update.
//!
//! All seven callers across the four subsystems (refcounted DAGs, Ped AI
//! Phase 0, Simulation DAG `[0xAB7_60A0]`, and the scoped guard) are linearized
//! behind one mutex `Gate` while keeping `CTask::Delete`'s hot-path read
//! lock-free.

use std::sync::Mutex;
#[cfg(windows)]
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

#[cfg(windows)]
use super::game::{TaskDeleteSyncHooks, verify_entries, verify_refs};

/// Pure hold state across all four subsystems controlling `g_bAllowImmediateTaskDelete`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct GateState {
    dag_holds: u32,
    ped_ai_phase0: bool,
    sim_dag_disable: bool,
    scoped_holds: u32,
}

impl GateState {
    const fn new() -> Self {
        Self {
            dag_holds: 0,
            ped_ai_phase0: false,
            sim_dag_disable: false,
            scoped_holds: 0,
        }
    }

    #[inline]
    const fn allows_immediate_delete(&self) -> bool {
        self.dag_holds == 0
            && !self.ped_ai_phase0
            && !self.sim_dag_disable
            && self.scoped_holds == 0
    }

    /// `[dag + 0x480]` disables immediate delete only when the simulation DAG
    /// is both running (bit 0) and in a non-immediate-delete stage (bit 1).
    #[inline]
    const fn sim_dag_disables(flags: u32) -> bool {
        (flags & 0x3) == 0x3
    }
}

struct Gate {
    state: Mutex<GateState>,
    underflows: AtomicU64,
}

impl Gate {
    const fn new() -> Self {
        Self {
            state: Mutex::new(GateState::new()),
            underflows: AtomicU64::new(0),
        }
    }

    fn update(
        &self,
        flag: &AtomicU8,
        refcount: &AtomicU32,
        mutate: impl FnOnce(&mut GateState) -> bool,
    ) {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let underflow = mutate(&mut guard);
        refcount.store(guard.dag_holds, Ordering::Release);
        flag.store(u8::from(guard.allows_immediate_delete()), Ordering::Release);
        drop(guard);
        if underflow {
            let count = self.underflows.fetch_add(1, Ordering::Relaxed) + 1;
            if count.is_power_of_two() {
                tracing::warn!(count, "task_delete_sync_underflow_saturated");
            }
        }
    }

    fn dag_acquire(&self, flag: &AtomicU8, refcount: &AtomicU32) {
        self.update(flag, refcount, |s| {
            s.dag_holds = s.dag_holds.saturating_add(1);
            false
        });
    }

    fn dag_release(&self, flag: &AtomicU8, refcount: &AtomicU32) {
        self.update(flag, refcount, |s| {
            if let Some(next) = s.dag_holds.checked_sub(1) {
                s.dag_holds = next;
                false
            } else {
                true
            }
        });
    }

    fn ped_ai_enter(&self, flag: &AtomicU8, refcount: &AtomicU32) {
        self.update(flag, refcount, |s| {
            s.ped_ai_phase0 = true;
            false
        });
    }

    fn ped_ai_leave(&self, flag: &AtomicU8, refcount: &AtomicU32) {
        self.update(flag, refcount, |s| {
            s.ped_ai_phase0 = false;
            false
        });
    }

    fn sim_dag_set_flags(&self, flag: &AtomicU8, refcount: &AtomicU32, new_flags: u32) {
        self.update(flag, refcount, |s| {
            s.sim_dag_disable = GateState::sim_dag_disables(new_flags);
            false
        });
    }

    fn scoped_acquire(&self, flag: &AtomicU8, refcount: &AtomicU32) {
        self.update(flag, refcount, |s| {
            s.scoped_holds = s.scoped_holds.saturating_add(1);
            false
        });
    }

    fn scoped_release(&self, flag: &AtomicU8, refcount: &AtomicU32) {
        self.update(flag, refcount, |s| {
            if let Some(next) = s.scoped_holds.checked_sub(1) {
                s.scoped_holds = next;
                false
            } else {
                true
            }
        });
    }
}

#[cfg(windows)]
static GATE: Gate = Gate::new();
#[cfg(windows)]
static FLAG_ADDR: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static REFCOUNT_ADDR: AtomicUsize = AtomicUsize::new(0);
#[cfg(windows)]
static SIM_DAG_FLAGS_OFFSET: AtomicUsize = AtomicUsize::new(0x480);

#[cfg(windows)]
#[inline]
fn guest_targets() -> (&'static AtomicU8, &'static AtomicU32) {
    let flag_ptr = FLAG_ADDR.load(Ordering::Acquire) as *mut u8;
    let refcount_ptr = REFCOUNT_ADDR.load(Ordering::Acquire) as *mut u32;
    // SAFETY: `install` verifies both aligned RVAs inside the mapped image and
    // stores them with Release ordering before patching any site.
    unsafe {
        (
            AtomicU8::from_ptr(flag_ptr),
            AtomicU32::from_ptr(refcount_ptr),
        )
    }
}

#[cfg(windows)]
extern "system" fn dag_acquire_hook() {
    let (flag, refcount) = guest_targets();
    GATE.dag_acquire(flag, refcount);
}

#[cfg(windows)]
extern "system" fn dag_release_hook() {
    let (flag, refcount) = guest_targets();
    GATE.dag_release(flag, refcount);
}

#[cfg(windows)]
extern "system" fn ped_ai_enter_hook(_allow: u8) {
    let (flag, refcount) = guest_targets();
    GATE.ped_ai_enter(flag, refcount);
}

#[cfg(windows)]
extern "system" fn ped_ai_leave_hook(_allow: u8) {
    let (flag, refcount) = guest_targets();
    GATE.ped_ai_leave(flag, refcount);
}

#[cfg(windows)]
extern "system" fn sim_dag_set_flags_hook(dag: *mut u8, new_flags: u32) {
    let (flag, refcount) = guest_targets();
    GATE.sim_dag_set_flags(flag, refcount, new_flags);
    if !dag.is_null() {
        let off = SIM_DAG_FLAGS_OFFSET.load(Ordering::Relaxed);
        // SAFETY: title's simulation DAG instance; original unconditionally writes `[dag+0x480]`.
        unsafe {
            dag.add(off).cast::<u32>().write(new_flags);
        }
    }
}

#[cfg(windows)]
extern "system" fn scoped_acquire_hook(_allow: u8) {
    let (flag, refcount) = guest_targets();
    GATE.scoped_acquire(flag, refcount);
}

#[cfg(windows)]
extern "system" fn scoped_release_hook(_allow: u8) {
    let (flag, refcount) = guest_targets();
    GATE.scoped_release(flag, refcount);
}

#[cfg(windows)]
pub(crate) fn install(image_base: usize, mapped: &[u8], h: TaskDeleteSyncHooks) -> bool {
    if h.flag_rva >= mapped.len()
        || h.refcount_rva + 4 > mapped.len()
        || !h.refcount_rva.is_multiple_of(4)
        || h.ped_ai_enter_jne.len != 2
        || h.scoped_enter_load.len != 7
    {
        tracing::warn!(
            guard = "task_delete_sync",
            reason = "invalid_layout",
            "stability_guard_skipped"
        );
        return false;
    }

    let targets = [
        h.dag_acquire,
        h.dag_release,
        h.sim_dag_flags,
        h.ped_ai_enter_jne,
        h.ped_ai_enter_jmp,
        h.ped_ai_leave_call,
        h.scoped_enter_load,
        h.scoped_enter_call,
        h.scoped_leave_call,
    ];
    if let Err(error) = verify_entries(mapped, h.anchors)
        .and_then(|()| verify_entries(mapped, &targets))
        .and_then(|()| verify_refs(mapped, h.refs))
    {
        tracing::warn!(guard = "task_delete_sync", %error, "stability_guard_skipped");
        return false;
    }

    FLAG_ADDR.store(image_base + h.flag_rva, Ordering::Release);
    REFCOUNT_ADDR.store(image_base + h.refcount_rva, Ordering::Release);
    SIM_DAG_FLAGS_OFFSET.store(h.sim_dag_flags_offset, Ordering::Release);

    // Snapshot original bytes at all 9 patched sites for atomic rollback.
    let mut backups: Vec<(usize, Vec<u8>)> = Vec::with_capacity(targets.len());
    for site in targets {
        let addr = image_base + site.rva;
        // SAFETY: verified mapped `.text` before any title thread starts.
        match unsafe { super::host::read_verified_bytes(addr, site.len, site.hash) } {
            Ok(bytes) => backups.push((addr, bytes)),
            Err(error) => {
                tracing::warn!(guard = "task_delete_sync", site = site.name, %error, "stability_guard_skipped");
                return false;
            }
        }
    }

    let replacements: [(super::game::EntryCheck, usize); 4] = [
        (h.dag_acquire, dag_acquire_hook as *const () as usize),
        (h.dag_release, dag_release_hook as *const () as usize),
        (
            h.sim_dag_flags,
            sim_dag_set_flags_hook as *const () as usize,
        ),
        (h.ped_ai_enter_jmp, ped_ai_enter_hook as *const () as usize),
    ];
    let calls: [(super::game::EntryCheck, usize); 3] = [
        (h.ped_ai_leave_call, ped_ai_leave_hook as *const () as usize),
        (
            h.scoped_enter_call,
            scoped_acquire_hook as *const () as usize,
        ),
        (
            h.scoped_leave_call,
            scoped_release_hook as *const () as usize,
        ),
    ];

    let mut applied: Vec<(usize, Vec<u8>)> = Vec::with_capacity(9);
    let rollback_applied = |applied: &[(usize, Vec<u8>)]| {
        for (addr, orig) in applied.iter().rev() {
            // SAFETY: restoring idle `.text` bytes before any title thread starts.
            let _ = unsafe { super::host::write_code_bytes(*addr, orig) };
        }
    };

    for (site, hook) in replacements {
        let addr = image_base + site.rva;
        let orig = backups.iter().find(|(a, _)| *a == addr).unwrap().1.clone();
        // SAFETY: verified entry/tail-jmp site before title threads run.
        if let Err(error) =
            unsafe { super::host::hook_replace_hashed(addr, site.len, site.hash, hook) }
        {
            rollback_applied(&applied);
            tracing::warn!(guard = "task_delete_sync", site = site.name, %error, "stability_guard_skipped");
            return false;
        }
        applied.push((addr, orig));
    }

    for (site, hook) in calls {
        let addr = image_base + site.rva;
        let orig = backups.iter().find(|(a, _)| *a == addr).unwrap().1.clone();
        // SAFETY: verified 5-byte `call rel32` site before title threads run.
        if let Err(error) = unsafe { super::host::hook_call_site_hashed(addr, site.hash, hook) } {
            rollback_applied(&applied);
            tracing::warn!(guard = "task_delete_sync", site = site.name, %error, "stability_guard_skipped");
            return false;
        }
        applied.push((addr, orig));
    }

    // Patch unconditional branch guards:
    // 1. Ped AI enter: `jne +0xC` -> `nop; nop`
    let jne_addr = image_base + h.ped_ai_enter_jne.rva;
    let jne_orig = backups
        .iter()
        .find(|(a, _)| *a == jne_addr)
        .unwrap()
        .1
        .clone();
    // SAFETY: verified 2-byte `jne` before title threads run.
    if let Err(error) =
        unsafe { super::host::patch_bytes_hashed(jne_addr, h.ped_ai_enter_jne.hash, &[0x90, 0x90]) }
    {
        rollback_applied(&applied);
        tracing::warn!(guard = "task_delete_sync", site = "ped_ai_enter_jne", %error, "stability_guard_skipped");
        return false;
    }
    applied.push((jne_addr, jne_orig));

    // 2. Scoped guard enter: `mov bpl, [flag]` -> `mov bpl, 1; nop*4`
    const MOV_BPL_1_NOP4: [u8; 7] = [0x40, 0xB5, 0x01, 0x90, 0x90, 0x90, 0x90];
    let load_addr = image_base + h.scoped_enter_load.rva;
    // SAFETY: verified 7-byte load before title threads run.
    if let Err(error) = unsafe {
        super::host::patch_bytes_hashed(load_addr, h.scoped_enter_load.hash, &MOV_BPL_1_NOP4)
    } {
        rollback_applied(&applied);
        tracing::warn!(guard = "task_delete_sync", site = "scoped_enter_load", %error, "stability_guard_skipped");
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Barrier};

    use super::*;

    #[test]
    fn dag_release_keeps_immediate_delete_disabled_while_ped_ai_phase0_active() {
        let gate = Gate::new();
        let flag = AtomicU8::new(1);
        let refcount = AtomicU32::new(0);

        gate.sim_dag_set_flags(&flag, &refcount, 3);
        gate.dag_acquire(&flag, &refcount);
        assert_eq!(
            (
                flag.load(Ordering::Acquire),
                refcount.load(Ordering::Acquire)
            ),
            (0, 1)
        );

        gate.sim_dag_set_flags(&flag, &refcount, 0);
        assert_eq!(flag.load(Ordering::Acquire), 0);
        gate.ped_ai_enter(&flag, &refcount);
        assert_eq!(flag.load(Ordering::Acquire), 0);

        // World/Entity DAG finishes before Ped AI Phase 0: must stay 0.
        gate.dag_release(&flag, &refcount);
        assert_eq!(refcount.load(Ordering::Acquire), 0);
        assert_eq!(flag.load(Ordering::Acquire), 0);

        // Ped AI Phase 0 finishes: re-enables immediate delete.
        gate.ped_ai_leave(&flag, &refcount);
        assert_eq!(flag.load(Ordering::Acquire), 1);
    }

    #[test]
    fn sim_dag_transitions_never_leak_and_underflow_saturates() {
        let gate = Gate::new();
        let flag = AtomicU8::new(1);
        let refcount = AtomicU32::new(0);

        // Extra release saturates cleanly at 0.
        gate.dag_release(&flag, &refcount);
        gate.scoped_release(&flag, &refcount);
        assert_eq!(flag.load(Ordering::Acquire), 1);
        assert_eq!(refcount.load(Ordering::Acquire), 0);

        for _ in 0..3 {
            gate.sim_dag_set_flags(&flag, &refcount, 3);
            gate.dag_acquire(&flag, &refcount);
            assert_eq!(flag.load(Ordering::Acquire), 0);

            gate.sim_dag_set_flags(&flag, &refcount, 0);
            gate.ped_ai_enter(&flag, &refcount);
            gate.ped_ai_leave(&flag, &refcount);
            assert_eq!(flag.load(Ordering::Acquire), 0);

            gate.sim_dag_set_flags(&flag, &refcount, 3);
            gate.dag_release(&flag, &refcount);
            assert_eq!(flag.load(Ordering::Acquire), 0);

            // Bit 0 cleared (flags = 2) at DAG end releases sim_dag_disable.
            gate.sim_dag_set_flags(&flag, &refcount, 2);
            assert_eq!(flag.load(Ordering::Acquire), 1);
        }
    }

    #[test]
    fn concurrent_writers_never_publish_allow_while_ped_ai_holds_gate() {
        let gate = Arc::new(Gate::new());
        let flag = Arc::new(AtomicU8::new(1));
        let refcount = Arc::new(AtomicU32::new(0));
        let start = Arc::new(Barrier::new(4));

        gate.ped_ai_enter(&flag, &refcount);
        let observed_one = Arc::new(AtomicU8::new(0));
        let mut handles = Vec::new();

        for kind in 0..3 {
            let (gate, flag, refcount, start) = (
                Arc::clone(&gate),
                Arc::clone(&flag),
                Arc::clone(&refcount),
                Arc::clone(&start),
            );
            handles.push(std::thread::spawn(move || {
                start.wait();
                for _ in 0..2_000 {
                    match kind {
                        0 => {
                            gate.dag_acquire(&flag, &refcount);
                            gate.dag_release(&flag, &refcount);
                        }
                        1 => {
                            gate.sim_dag_set_flags(&flag, &refcount, 3);
                            gate.sim_dag_set_flags(&flag, &refcount, 0);
                            gate.sim_dag_set_flags(&flag, &refcount, 2);
                        }
                        _ => {
                            gate.scoped_acquire(&flag, &refcount);
                            gate.scoped_release(&flag, &refcount);
                        }
                    }
                }
            }));
        }

        start.wait();
        for _ in 0..4_000 {
            if flag.load(Ordering::Acquire) != 0 {
                observed_one.store(1, Ordering::Relaxed);
            }
        }
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(observed_one.load(Ordering::Relaxed), 0);
        gate.ped_ai_leave(&flag, &refcount);
        assert_eq!(flag.load(Ordering::Acquire), 1);
        assert_eq!(refcount.load(Ordering::Acquire), 0);
    }
}
