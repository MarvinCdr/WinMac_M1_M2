// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
//! `WINMAC_STABILITY` (`0` leaves them out): faults in the title's own code that crash or stall it, for the supported build only.
//!
//! Every fix here is Florida Driving Sim's (GPL-3.0-or-later, see NOTICE), who took part of them from PengVIn; only the
//! calls into the loader are ours ([`host`]). Each place is compared by hash, and what refers to it checked, before a
//! byte is written; one that does not match is left out with a warning.
//!
//! - `world_clear`: a new pool of ambient objects is seen by other threads before it is filled (fault at +0x43b750).
//! - `task_delete`: four writers of one "tasks may be deleted now" flag each keep their own idea of it (+0x3bf4).
//! - `job_workers`: a worker that marks itself idle after it looked for work can sleep through work.
//! - `reset_order`: a graphics reset asked for off the main thread.
//! - `script_gc`: callbacks of scripts still waiting when their pools go (switching saves).
//! - `page_transitions`: a widget keeps the animations of the page it left.
//! - `job_contexts`: three fixed pools that run full.
//! - `mixer_chains`: an audio chain used while its effects are being cleared.
//! - `map_types`: a table's room worked out wrongly when nothing in it is kept.
//! - `entity_components`: three components read without a look whether they are there.
//! - `at_pool_defer`: the loading picture drawn before its pools exist.
//! - `async_job_pool`: a pool of jobs that stops the title when it runs out gets more room.
//! - `ccd_pair_lookup`: physics pairs looked up while another thread takes them away.
//! - `leg_ik_bound`: legs solved for somebody whose physics has gone.
//! - `secmo_colliders`: a table of colliders for hair and cloth read after its memory was given back.
//! - `skeleton_bone_lookup`: a bone looked for in a skeleton that has gone.
//! - `release_lists`, `wheel_contacts`, `stream_refused`, `drawn_beside`: see `four_more`.
//!
//! Left out: their `entity_lookup` and watchdog (we have our own), and the loaders' part of `job_contexts`
//! (`title_guards`' `LOADS`).

mod async_job_pool;
mod build;
mod ccd_pair_lookup;
mod four_more;
mod game;
#[cfg(windows)]
mod host;
mod leg_ik_bound;
mod runtime_races;
mod script_gc;
mod secmo_colliders;
mod skeleton_bone_lookup;
mod task_delete;
mod world_clear;

#[cfg(windows)]
use game::{AtPoolDeferHooks, EntityComponentsHooks, JobWorkersHooks, ResetOrderHooks, verify_entries, verify_refs};

/// Emits an indirect 64-bit absolute jump `jmp qword ptr [rip+0]; imm64` (14 B).
#[cfg(any(windows, test))]
pub(crate) fn absolute_jump(target: usize) -> [u8; 14] {
    let mut out = [0xFF, 0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    out[6..14].copy_from_slice(&(target as u64).to_le_bytes());
    out
}

/// Reorders the verified 28-byte `job_workers` sequence at `+0x221_C381` so
/// `xor eax, eax; xchg [rsi+0x10], eax` (`[23..28]`) runs before polling the
/// linked queue (`[0..23]`), shifting `call rel32` by `-5` and redirecting the
/// `jne rel32` hit path `+0x0D` forward onto `mov rbx, rax; mov [rsi+0x10], 1`.
#[cfg(any(windows, test))]
fn build_job_workers_patch(verified_28: &[u8]) -> Option<[u8; 28]> {
    if verified_28.len() != 28 {
        return None;
    }
    if verified_28[9] != 0xE8 || verified_28[17] != 0x0F || verified_28[18] != 0x85 {
        return None;
    }
    let orig_call_disp = i32::from_le_bytes(verified_28[10..14].try_into().ok()?);
    let new_call_disp = orig_call_disp.checked_sub(5)?;
    let mut out = [0u8; 28];
    out[0..5].copy_from_slice(&verified_28[23..28]);
    out[5..14].copy_from_slice(&verified_28[0..9]);
    out[14] = 0xE8;
    out[15..19].copy_from_slice(&new_call_disp.to_le_bytes());
    out[19..22].copy_from_slice(&verified_28[14..17]);
    out[22..28].copy_from_slice(&[0x0F, 0x85, 0x0D, 0x00, 0x00, 0x00]);
    Some(out)
}

/// Builds a null-guarded component-test stub around `verified_orig`:
/// `test rax, rax; je +read_len; <verified_orig>; ret`.
#[cfg(any(windows, test))]
fn build_component_test_stub(verified_orig: &[u8], read_len: u8) -> Vec<u8> {
    let mut code = Vec::with_capacity(6 + verified_orig.len());
    code.extend_from_slice(&[0x48, 0x85, 0xC0, 0x74, read_len]);
    code.extend_from_slice(verified_orig);
    code.push(0xC3);
    code
}

/// Builds the inherited-opacity null guard from the verified 19-byte `inherit`
/// sequence (`test r15b, r15b` [0..3], `lea r13, [rdi+0xc4]` [3..10],
/// `cmove r12, rbx; mov rax, [r12+0x28]` [10..19]): executes `[0..3]`,
/// `[10..19]`, checks `rax != 0` (jumping to `local_addr` if null), executes
/// `[3..10]`, and jumps to `resume_addr`.
#[cfg(any(windows, test))]
fn build_opacity_guard_stub(
    verified_inherit: &[u8],
    resume_addr: usize,
    local_addr: usize,
) -> Option<Vec<u8>> {
    if verified_inherit.len() != 19 {
        return None;
    }
    let (test, rest) = verified_inherit.split_at(3);
    let (destination, source) = rest.split_at(7);
    let local = absolute_jump(local_addr);
    let mut code = Vec::with_capacity(64);
    code.extend_from_slice(test);
    code.extend_from_slice(source);
    code.extend_from_slice(&[0x48, 0x85, 0xC0, 0x75, local.len() as u8]);
    code.extend_from_slice(&local);
    code.extend_from_slice(destination);
    code.extend_from_slice(&absolute_jump(resume_addr));
    Some(code)
}

/// Builds the `at_pool` loading-draw readiness guard:
/// `mov rax, ready_addr; cmp byte ptr [rax], 1; je +1; ret; jmp [rip] -> target_addr`.
#[cfg(any(windows, test))]
fn build_loading_draw_ready_stub(ready_addr: usize, target_addr: usize) -> Vec<u8> {
    let mut code = Vec::with_capacity(30);
    code.extend_from_slice(&[0x48, 0xB8]);
    code.extend_from_slice(&(ready_addr as u64).to_le_bytes());
    code.extend_from_slice(&[0x80, 0x38, 0x01, 0x74, 0x01, 0xC3]);
    code.extend_from_slice(&absolute_jump(target_addr));
    code
}

#[cfg(windows)]
fn install_job_workers(image_base: usize, mapped: &[u8], h: JobWorkersHooks) -> bool {
    if let Err(error) = verify_entries(mapped, &[h.before_sleep, h.idle_reorder])
        .and_then(|()| verify_refs(mapped, h.refs))
    {
        tracing::warn!(guard = "job_workers", %error, "stability_guard_skipped");
        return false;
    }
    let site = image_base + h.idle_reorder.rva;
    // SAFETY: verified readable mapped `.text` before title threads start.
    let orig = match unsafe {
        host::read_verified_bytes(site, h.idle_reorder.len, h.idle_reorder.hash)
    } {
        Ok(b) => b,
        Err(error) => {
            tracing::warn!(guard = "job_workers", %error, "stability_guard_skipped");
            return false;
        }
    };
    let Some(patch) = build_job_workers_patch(&orig) else {
        tracing::warn!(
            guard = "job_workers",
            reason = "unexpected_opcodes",
            "stability_guard_skipped"
        );
        return false;
    };
    // SAFETY: verified 28-byte sequence before any title thread runs.
    match unsafe { host::patch_bytes_hashed(site, h.idle_reorder.hash, &patch) } {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(guard = "job_workers", %error, "stability_guard_skipped");
            false
        }
    }
}

#[cfg(windows)]
fn install_reset_order(image_base: usize, mapped: &[u8], h: ResetOrderHooks) -> bool {
    if let Err(error) = verify_entries(mapped, &[h.second_query, h.second_test]) {
        tracing::warn!(guard = "reset_order", %error, "stability_guard_skipped");
        return false;
    }
    // `and al, bl` (0x20, 0xD8) replaces `test al, al` (0x84, 0xC0) so a
    // graphics reset runs only when the 1st query (`bl`) also held main thread.
    const AND_AL_BL: [u8; 2] = [0x20, 0xD8];
    // SAFETY: verified 2-byte instruction inside verified 10-byte context before title threads start.
    match unsafe {
        host::patch_bytes_hashed(
            image_base + h.second_test.rva,
            h.second_test.hash,
            &AND_AL_BL,
        )
    } {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(guard = "reset_order", %error, "stability_guard_skipped");
            false
        }
    }
}

#[cfg(windows)]
fn install_entity_components(image_base: usize, mapped: &[u8], h: EntityComponentsHooks) -> bool {
    let mut any = false;
    for (site, read_len) in [(h.inactive, 4u8), (h.writhe, 6u8)] {
        if let Err(error) = verify_entries(mapped, &[site]) {
            tracing::warn!(guard = site.name, %error, "stability_guard_skipped");
            continue;
        }
        let addr = image_base + site.rva;
        // SAFETY: verified mapped `.text` before title threads start.
        let Ok(orig) = (unsafe { host::read_verified_bytes(addr, site.len, site.hash) })
        else {
            continue;
        };
        let stub = build_component_test_stub(&orig, read_len);
        // SAFETY: verified whole instructions entered only at `site.rva`.
        match unsafe { host::hook_call_stub_hashed(addr, site.len, site.hash, &stub) } {
            Ok(()) => any = true,
            Err(error) => tracing::warn!(guard = site.name, %error, "stability_guard_skipped"),
        }
    }
    if let Err(error) = verify_entries(mapped, &[h.inherit, h.local]) {
        tracing::warn!(guard = "ec_inherit", %error, "stability_guard_skipped");
        return any;
    }
    let inherit_addr = image_base + h.inherit.rva;
    // SAFETY: verified mapped `.text` before title threads start.
    let Ok(orig) =
        (unsafe { host::read_verified_bytes(inherit_addr, h.inherit.len, h.inherit.hash) })
    else {
        return any;
    };
    let Some(stub) = build_opacity_guard_stub(
        &orig,
        inherit_addr + h.inherit.len,
        image_base + h.local.rva,
    ) else {
        return any;
    };
    // SAFETY: verified 19-byte sequence entered only at `h.inherit.rva`.
    match unsafe {
        host::hook_jump_stub_hashed(inherit_addr, h.inherit.len, h.inherit.hash, &stub)
    } {
        Ok(()) => any = true,
        Err(error) => tracing::warn!(guard = "ec_inherit", %error, "stability_guard_skipped"),
    }
    any
}

#[cfg(windows)]
fn install_at_pool_defer(image_base: usize, mapped: &[u8], h: AtPoolDeferHooks) -> bool {
    if h.ready_rva >= mapped.len() || h.loading_draw_target_rva >= mapped.len() {
        tracing::warn!(
            guard = "at_pool_defer",
            reason = "out_of_bounds",
            "stability_guard_skipped"
        );
        return false;
    }
    if let Err(error) = verify_entries(mapped, &[h.publish, h.loading_draw])
        .and_then(|()| verify_refs(mapped, h.refs))
    {
        tracing::warn!(guard = "at_pool_defer", %error, "stability_guard_skipped");
        return false;
    }
    let stub = build_loading_draw_ready_stub(
        image_base + h.ready_rva,
        image_base + h.loading_draw_target_rva,
    );
    // SAFETY: verified 5-byte `call rel32` site before title threads start.
    match unsafe {
        host::hook_call_stub_hashed(
            image_base + h.loading_draw.rva,
            h.loading_draw.len,
            h.loading_draw.hash,
            &stub,
        )
    } {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!(guard = "at_pool_defer", %error, "stability_guard_skipped");
            false
        }
    }
}

/// Places the fixes, unless `WINMAC_STABILITY=0`.
///
/// # Safety
/// `base` is the title's mapped image of `size` bytes, and no thread of it runs yet.
#[cfg(windows)]
pub unsafe fn install(base: usize, size: usize) {
    if !crate::code_sites::on_unless_zero(std::env::var("WINMAC_STABILITY").ok().as_deref()) {
        return;
    }
    // SAFETY: by contract.
    let mapped = unsafe { std::slice::from_raw_parts(base as *const u8, size) };
    let p = build::PACK;
    let placed: Vec<&str> = [
        ("world_clear", world_clear::install(base, mapped, p.world_clear_sync)),
        ("task_delete", task_delete::install(base, mapped, p.task_delete_sync)),
        ("job_workers", install_job_workers(base, mapped, p.job_workers)),
        ("reset_order", install_reset_order(base, mapped, p.reset_order)),
        ("script_gc", script_gc::install(base, mapped, p.script_shutdown_gc)),
        ("page_transitions", runtime_races::install_page_transitions(base, mapped, p.page_transitions)),
        ("job_contexts", runtime_races::install_job_contexts(base, mapped, p.job_contexts)),
        ("mixer_chains", runtime_races::install_mixer_chains(base, mapped, p.mixer_chains)),
        ("map_types", runtime_races::install_map_types(base, mapped, p.map_types)),
        ("entity_components", install_entity_components(base, mapped, p.entity_components)),
        ("at_pool_defer", install_at_pool_defer(base, mapped, p.at_pool_defer)),
        ("async_job_pool", async_job_pool::install(base, mapped, p.async_job_pool)),
        ("ccd_pair_lookup", ccd_pair_lookup::install(base, mapped, p.ccd_pair_lookup)),
        ("leg_ik_bound", leg_ik_bound::install(base, mapped, p.leg_ik_bound)),
        ("secmo_colliders", secmo_colliders::install(base, mapped, p.secmo_colliders)),
        ("skeleton_bone_lookup", skeleton_bone_lookup::install(base, mapped, p.skeleton_bone_lookup)),
        ("release_lists", four_more::release_lists(base, mapped)),
        ("wheel_contacts", four_more::wheel_contacts(base, mapped)),
        ("stream_refused", four_more::stream_refused(base, mapped)),
        ("drawn_beside", four_more::drawn_beside(base, mapped)),
    ]
    .into_iter()
    .filter_map(|(name, done)| done.then_some(name))
    .collect();
    println!("stability      {} of 20 fixes placed: {}", placed.len(), placed.join(" "));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_workers_patch_moves_idle_xchg_before_linked_poll_and_adjusts_call() {
        // Synthetic 28-byte block matching the exact layout of `+0x221_C381`:
        // [0..9]   9-byte prefix (`je +0x0e`)
        // [9..14]  `call +0x0100`
        // [14..17] `test rax, rax`
        // [17..23] `jne -0x100`
        // [23..28] 5-byte idle xchg
        let mut orig = [0u8; 28];
        orig[0..9].copy_from_slice(&[0x48, 0x8B, 0x4F, 0x30, 0x48, 0x85, 0xC9, 0x74, 0x0E]);
        orig[9] = 0xE8;
        orig[10..14].copy_from_slice(&0x0001_0000i32.to_le_bytes());
        orig[14..17].copy_from_slice(&[0x48, 0x85, 0xC0]);
        orig[17..19].copy_from_slice(&[0x0F, 0x85]);
        orig[19..23].copy_from_slice(&(-0x100i32).to_le_bytes());
        orig[23..28].copy_from_slice(&[0x31, 0xC0, 0x87, 0x46, 0x10]);

        let patched = build_job_workers_patch(&orig).expect("valid patch");
        assert_eq!(&patched[0..5], &[0x31, 0xC0, 0x87, 0x46, 0x10]);
        assert_eq!(&patched[5..14], &orig[0..9]);
        assert_eq!(patched[14], 0xE8);
        assert_eq!(
            i32::from_le_bytes(patched[15..19].try_into().unwrap()),
            0x0001_0000 - 5
        );
        assert_eq!(&patched[19..22], &[0x48, 0x85, 0xC0]);
        assert_eq!(&patched[22..28], &[0x0F, 0x85, 0x0D, 0x00, 0x00, 0x00]);

        // Rejects wrong opcode at call slot.
        orig[9] = 0x90;
        assert!(build_job_workers_patch(&orig).is_none());
    }

    #[test]
    fn component_test_and_opacity_and_loading_draw_stubs_encode_cleanly() {
        let comp = build_component_test_stub(&[0xF6, 0x40, 0x20, 0x01, 0x0F, 0x94, 0xC0], 4);
        assert_eq!(&comp[..5], &[0x48, 0x85, 0xC0, 0x74, 0x04]);
        assert_eq!(*comp.last().unwrap(), 0xC3);

        let fake_inherit = [
            0x45, 0x84, 0xFF, // test [0..3]
            0x4C, 0x8D, 0xAF, 0xC4, 0, 0, 0, // dest [3..10]
            0x4C, 0x0F, 0x44, 0xE3, 0x49, 0x8B, 0x44, 0x24, 0x28, // source [10..19]
        ];
        let op = build_opacity_guard_stub(&fake_inherit, 0x1_4008_F26E, 0x1_4008_F2CD).unwrap();
        assert_eq!(&op[0..3], &fake_inherit[0..3]);
        assert_eq!(&op[3..12], &fake_inherit[10..19]);
        assert_eq!(&op[12..17], &[0x48, 0x85, 0xC0, 0x75, 14]);
        assert_eq!(&op[17..31], &absolute_jump(0x1_4008_F2CD));
        assert_eq!(&op[31..38], &fake_inherit[3..10]);
        assert_eq!(&op[38..52], &absolute_jump(0x1_4008_F26E));

        let draw = build_loading_draw_ready_stub(0x1_48FC_017C, 0x1_4012_2190);
        assert_eq!(&draw[0..2], &[0x48, 0xB8]);
        assert_eq!(
            u64::from_le_bytes(draw[2..10].try_into().unwrap()),
            0x1_48FC_017C
        );
        assert_eq!(&draw[10..16], &[0x80, 0x38, 0x01, 0x74, 0x01, 0xC3]);
        assert_eq!(&draw[16..30], &absolute_jump(0x1_4012_2190));
    }

    #[cfg(windows)]
    #[test]
    fn loading_draw_ready_stub_skips_until_ready_flag_is_one() {
        use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};

        static CALLS: AtomicU32 = AtomicU32::new(0);
        extern "system" fn draw_target(arg: u64) {
            CALLS.fetch_add(arg as u32, Ordering::SeqCst);
        }

        let ready = AtomicU8::new(0);
        let stub = build_loading_draw_ready_stub(
            ready.as_ptr() as usize,
            draw_target as *const () as usize,
        );
        let addr =
            host::place_near_code(draw_target as *const () as usize, &stub).expect("stub");
        // SAFETY: stub forwards Win64 `(rcx)` cleanly to `draw_target` when ready == 1.
        let run: unsafe extern "system" fn(u64) = unsafe { std::mem::transmute(addr) };

        CALLS.store(0, Ordering::SeqCst);
        // SAFETY: `ready` stays alive on stack across both calls.
        unsafe { run(5) };
        assert_eq!(CALLS.load(Ordering::SeqCst), 0);
        ready.store(1, Ordering::Release);
        // SAFETY: `ready` stays alive on stack across both calls.
        unsafe { run(5) };
        assert_eq!(CALLS.load(Ordering::SeqCst), 5);
    }

    #[cfg(windows)]
    #[test]
    fn component_test_stubs_handle_null_and_non_null_objects() {
        // Wrapper: `mov rax, rcx; jmp stub` so Win64 first arg lands in `rax`.
        let wrap = |stub_addr: usize| -> unsafe extern "system" fn(usize) -> u8 {
            let mut code = vec![0x48, 0x89, 0xC8]; // mov rax, rcx
            code.extend_from_slice(&absolute_jump(stub_addr));
            let addr = host::place_near_code(stub_addr, &code).expect("wrapper");
            // SAFETY: valid Win64 function returning `al`.
            unsafe { std::mem::transmute(addr) }
        };

        // Inactive: `test byte ptr [rax+0x20], 1; sete al`
        let inactive_stub =
            build_component_test_stub(&[0xF6, 0x40, 0x20, 0x01, 0x0F, 0x94, 0xC0], 4);
        let inactive_addr = host::place_near_code(
            build_component_test_stub as *const () as usize,
            &inactive_stub,
        )
        .expect("inactive stub");
        let run_inactive = wrap(inactive_addr);
        let mut obj = [0u8; 0x30];
        assert_eq!(unsafe { run_inactive(0) }, 1, "null treated as inactive");
        assert_eq!(unsafe { run_inactive(obj.as_ptr() as usize) }, 1);
        obj[0x20] = 1;
        assert_eq!(unsafe { run_inactive(obj.as_ptr() as usize) }, 0);

        // Writhe: `mov al, [rax+0xe5d]; and al, 0x40; shr al, 6`
        let writhe_stub = build_component_test_stub(
            &[0x8A, 0x80, 0x5D, 0x0E, 0, 0, 0x24, 0x40, 0xC0, 0xE8, 6],
            6,
        );
        let writhe_addr = host::place_near_code(
            build_component_test_stub as *const () as usize,
            &writhe_stub,
        )
        .expect("writhe stub");
        let run_writhe = wrap(writhe_addr);
        let mut ped = vec![0u8; 0x1000];
        assert_eq!(unsafe { run_writhe(0) }, 0, "null treated as not writhing");
        assert_eq!(unsafe { run_writhe(ped.as_ptr() as usize) }, 0);
        ped[0x0e5d] = 0x40;
        assert_eq!(unsafe { run_writhe(ped.as_ptr() as usize) }, 1);
    }
}
