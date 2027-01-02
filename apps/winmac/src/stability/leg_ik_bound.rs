// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
//! Null physics-bound guards across all 6 Leg/Foot IK solver functions
//! (`CLegIkSolver`; clean-room port of `PengVIn`,
//! GPL-3.0-or-later).
//!
//! `CLegIkSolver` caches mover component `0x32` whose `+0x928` physics-bound
//! pointer can be concurrently cleared to null during teardown/reset. Six
//! functions (`+0x202_1010`, `+0x340_A190`, `+0x00D_5BE0`, `+0x00D_1530`,
//! `+0x00C_A9A0`, `+0x202_6F30`) dereference `[[comp + 0x928] + 0x28]` without
//! testing `[comp + 0x928] != 0`. Eleven near jump stubs guard both entry
//! checks and local dereferences (replaying verified title slices dynamically
//! with zero title bytes in source control and atomic rollback on failure).

#[cfg(windows)]
use super::game::{LegIkBoundHooks, verify_entries};

use super::absolute_jump;

/// Loads `[state + 0x8]` (`load_modrm`: `0x46` = `rsi`, `0x47` = `rdi`), jumps
/// to `fallback_addr` if `comp == 0 || [comp + 0x928] == 0`, else continues to
/// `cont_addr`. Clobbers `rax` and flags (both dead at all 4 entry checks).
#[cfg(any(windows, test))]
pub(crate) fn state_bound_check_stub(
    load_modrm: u8,
    cont_addr: usize,
    fallback_addr: usize,
) -> Vec<u8> {
    let mut code = Vec::with_capacity(64);
    code.extend_from_slice(&[
        0x48, 0x8B, load_modrm, 0x08, // mov rax, [rsi|rdi + 0x8]
        0x48, 0x85, 0xC0, // test rax, rax
        0x74, 0x00, // je fallback
    ]);
    let je_null_comp = code.len() - 1;
    code.extend_from_slice(&[
        0x48, 0x83, 0xB8, 0x28, 0x09, 0x00, 0x00, 0x00, // cmp qword ptr [rax + 0x928], 0
        0x74, 0x00, // je fallback
    ]);
    let je_null_bound = code.len() - 1;
    code.extend_from_slice(&absolute_jump(cont_addr));
    let fb = code.len();
    code.extend_from_slice(&absolute_jump(fallback_addr));
    code[je_null_comp] = (fb - (je_null_comp + 1)) as u8;
    code[je_null_bound] = (fb - (je_null_bound + 1)) as u8;
    code
}

/// Guards the verified 17-byte pelvis deref sequence (`mov rax, [rax+0x928]`
/// [0..7], `vfmsub213ss` [7..12], `vaddss xmm0, xmm1, [rax+0x28]` [12..17]):
/// copies `xmm1 -> xmm0` (`+ 0.0`) when `[rax + 0x928]` is null.
#[cfg(any(windows, test))]
pub(crate) fn pelvis_deref_stub(verified_17: &[u8], cont_addr: usize) -> Option<Vec<u8>> {
    if verified_17.len() != 17 {
        return None;
    }
    let mut code = Vec::with_capacity(64);
    code.extend_from_slice(&verified_17[0..12]);
    code.extend_from_slice(&[
        0x48, 0x85, 0xC0, // test rax, rax
        0x74, 0x00, // je null_bound
    ]);
    let je_null = code.len() - 1;
    code.extend_from_slice(&verified_17[12..17]);
    code.extend_from_slice(&absolute_jump(cont_addr));
    let null_bound = code.len();
    code.extend_from_slice(&[0xC5, 0xF8, 0x28, 0xC1]); // vmovaps xmm0, xmm1
    code.extend_from_slice(&absolute_jump(cont_addr));
    code[je_null] = (null_bound - (je_null + 1)) as u8;
    Some(code)
}

/// Guards the verified 12-byte foot deref sequence (`mov rax, [rax+0x928]`
/// [0..7], `vmovss xmm10|11, [rax+0x28]` [7..12]): zeroes the target XMM
/// register when `[rax + 0x928]` is null.
#[cfg(any(windows, test))]
pub(crate) fn foot_deref_stub(
    verified_12: &[u8],
    vxorps_bytes: &[u8; 5],
    cont_addr: usize,
) -> Option<Vec<u8>> {
    if verified_12.len() != 12 {
        return None;
    }
    let mut code = Vec::with_capacity(64);
    code.extend_from_slice(&verified_12[0..7]);
    code.extend_from_slice(&[
        0x48, 0x85, 0xC0, // test rax, rax
        0x74, 0x00, // je null_bound
    ]);
    let je_null = code.len() - 1;
    code.extend_from_slice(&verified_12[7..12]);
    code.extend_from_slice(&absolute_jump(cont_addr));
    let null_bound = code.len();
    code.extend_from_slice(vxorps_bytes);
    code.extend_from_slice(&absolute_jump(cont_addr));
    code[je_null] = (null_bound - (je_null + 1)) as u8;
    Some(code)
}

/// Entry guard for `+0x00C_AA2A`: routes to `fallback_addr` if
/// `al != 0 || r14 == 0 || [r14+0x928] == 0`.
#[cfg(any(windows, test))]
pub(crate) fn root_helper_check_stub(cont_addr: usize, fallback_addr: usize) -> Vec<u8> {
    let mut code = Vec::with_capacity(64);
    code.extend_from_slice(&[0x84, 0xC0, 0x75, 0x00]); // test al, al; jne fallback
    let jne_al = code.len() - 1;
    code.extend_from_slice(&[0x4D, 0x85, 0xF6, 0x74, 0x00]); // test r14, r14; je fallback
    let je_r14 = code.len() - 1;
    code.extend_from_slice(&[
        0x49, 0x83, 0xBE, 0x28, 0x09, 0x00, 0x00, 0x00, // cmp qword ptr [r14+0x928], 0
        0x74, 0x00, // je fallback
    ]);
    let je_bound = code.len() - 1;
    code.extend_from_slice(&absolute_jump(cont_addr));
    let fb = code.len();
    code.extend_from_slice(&absolute_jump(fallback_addr));
    code[jne_al] = (fb - (jne_al + 1)) as u8;
    code[je_r14] = (fb - (je_r14 + 1)) as u8;
    code[je_bound] = (fb - (je_bound + 1)) as u8;
    code
}

/// Deref guard for `+0x00C_AA76` (verified 27 B: `[0..11]` loads bound +
/// `vmulps xmm0, xmm0, xmm6`; `[11..27]` subtracts `[rax+0x28]` into lane 2 of
/// `xmm7`): copies `xmm0 -> xmm7` when `[r14 + 0x928]` is null.
#[cfg(any(windows, test))]
pub(crate) fn root_helper_deref_stub(verified_27: &[u8], cont_addr: usize) -> Option<Vec<u8>> {
    if verified_27.len() != 27 {
        return None;
    }
    let mut code = Vec::with_capacity(80);
    code.extend_from_slice(&verified_27[0..11]);
    code.extend_from_slice(&[
        0x48, 0x85, 0xC0, // test rax, rax
        0x74, 0x00, // je null_bound
    ]);
    let je_null = code.len() - 1;
    code.extend_from_slice(&verified_27[11..27]);
    code.extend_from_slice(&absolute_jump(cont_addr));
    let null_bound = code.len();
    code.extend_from_slice(&[0xC5, 0xF8, 0x28, 0xF8]); // vmovaps xmm7, xmm0
    code.extend_from_slice(&absolute_jump(cont_addr));
    code[je_null] = (null_bound - (je_null + 1)) as u8;
    Some(code)
}

/// Deref guard for `+0x202_6FD2` (verified 17 B: `[0..7]` loads bound,
/// `[7..17]` `vshufpd + vaddss`): skips to `skip_addr` leaving `xmm7`
/// unchanged if either `rax` or `[rax + 0x928]` is null.
#[cfg(any(windows, test))]
pub(crate) fn contact_z_deref_stub(
    verified_17: &[u8],
    insert_addr: usize,
    skip_addr: usize,
) -> Option<Vec<u8>> {
    if verified_17.len() != 17 {
        return None;
    }
    let mut code = Vec::with_capacity(64);
    code.extend_from_slice(&[0x48, 0x85, 0xC0, 0x74, 0x00]); // test rax, rax; je skip
    let je_comp = code.len() - 1;
    code.extend_from_slice(&verified_17[0..7]);
    code.extend_from_slice(&[0x48, 0x85, 0xC0, 0x74, 0x00]); // test rax, rax; je skip
    let je_bound = code.len() - 1;
    code.extend_from_slice(&verified_17[7..17]);
    code.extend_from_slice(&absolute_jump(insert_addr));
    let skip = code.len();
    code.extend_from_slice(&absolute_jump(skip_addr));
    code[je_comp] = (skip - (je_comp + 1)) as u8;
    code[je_bound] = (skip - (je_bound + 1)) as u8;
    Some(code)
}

#[cfg(windows)]
pub(crate) fn install(image_base: usize, mapped: &[u8], h: LegIkBoundHooks) -> bool {
    if h.async_pelvis_fallback_rva >= mapped.len()
        || h.async_foot_fallback_rva >= mapped.len()
        || h.sync_pelvis_fallback_rva >= mapped.len()
        || h.sync_foot_fallback_rva >= mapped.len()
        || h.root_helper_fallback_rva >= mapped.len()
        || h.contact_z_skip_rva >= mapped.len()
    {
        tracing::warn!(
            guard = "leg_ik_bound",
            reason = "out_of_bounds",
            "stability_guard_skipped"
        );
        return false;
    }
    if let Err(error) = verify_entries(
        mapped,
        &[
            h.async_pelvis_check,
            h.async_pelvis_deref,
            h.async_foot_check,
            h.async_foot_deref,
            h.sync_pelvis_check,
            h.sync_pelvis_deref,
            h.sync_foot_check,
            h.sync_foot_deref,
            h.root_helper_check,
            h.root_helper_deref,
            h.contact_z_deref,
            h.contact_z_insert,
        ],
    ) {
        tracing::warn!(guard = "leg_ik_bound", %error, "stability_guard_skipped");
        return false;
    }

    let read = |site: super::game::EntryCheck| -> Option<Vec<u8>> {
        // SAFETY: verified mapped `.text` before title threads start.
        unsafe { super::host::read_verified_bytes(image_base + site.rva, site.len, site.hash) }.ok()
    };

    let (
        Some(ap_deref),
        Some(af_deref),
        Some(sp_deref),
        Some(sf_deref),
        Some(rh_deref),
        Some(cz_deref),
    ) = (
        read(h.async_pelvis_deref),
        read(h.async_foot_deref),
        read(h.sync_pelvis_deref),
        read(h.sync_foot_deref),
        read(h.root_helper_deref),
        read(h.contact_z_deref),
    )
    else {
        return false;
    };

    // `vxorps xmm11, xmm11, xmm11` / `vxorps xmm10, xmm10, xmm10`
    const VXORPS_XMM11: [u8; 5] = [0xC4, 0x41, 0x20, 0x57, 0xDB];
    const VXORPS_XMM10: [u8; 5] = [0xC4, 0x41, 0x28, 0x57, 0xD2];

    let (
        Some(ap_deref_stub),
        Some(af_deref_stub),
        Some(sp_deref_stub),
        Some(sf_deref_stub),
        Some(rh_deref_stub),
        Some(cz_deref_stub),
    ) = (
        pelvis_deref_stub(
            &ap_deref,
            image_base + h.async_pelvis_deref.rva + h.async_pelvis_deref.len,
        ),
        foot_deref_stub(
            &af_deref,
            &VXORPS_XMM11,
            image_base + h.async_foot_deref.rva + h.async_foot_deref.len,
        ),
        pelvis_deref_stub(
            &sp_deref,
            image_base + h.sync_pelvis_deref.rva + h.sync_pelvis_deref.len,
        ),
        foot_deref_stub(
            &sf_deref,
            &VXORPS_XMM10,
            image_base + h.sync_foot_deref.rva + h.sync_foot_deref.len,
        ),
        root_helper_deref_stub(
            &rh_deref,
            image_base + h.root_helper_deref.rva + h.root_helper_deref.len,
        ),
        contact_z_deref_stub(
            &cz_deref,
            image_base + h.contact_z_insert.rva,
            image_base + h.contact_z_skip_rva,
        ),
    )
    else {
        return false;
    };

    let patches = [
        (
            "async_pelvis_check",
            h.async_pelvis_check,
            state_bound_check_stub(
                0x46,
                image_base + h.async_pelvis_check.rva + h.async_pelvis_check.len,
                image_base + h.async_pelvis_fallback_rva,
            ),
        ),
        ("async_pelvis_deref", h.async_pelvis_deref, ap_deref_stub),
        (
            "async_foot_check",
            h.async_foot_check,
            state_bound_check_stub(
                0x47,
                image_base + h.async_foot_check.rva + h.async_foot_check.len,
                image_base + h.async_foot_fallback_rva,
            ),
        ),
        ("async_foot_deref", h.async_foot_deref, af_deref_stub),
        (
            "sync_pelvis_check",
            h.sync_pelvis_check,
            state_bound_check_stub(
                0x46,
                image_base + h.sync_pelvis_check.rva + h.sync_pelvis_check.len,
                image_base + h.sync_pelvis_fallback_rva,
            ),
        ),
        ("sync_pelvis_deref", h.sync_pelvis_deref, sp_deref_stub),
        (
            "sync_foot_check",
            h.sync_foot_check,
            state_bound_check_stub(
                0x47,
                image_base + h.sync_foot_check.rva + h.sync_foot_check.len,
                image_base + h.sync_foot_fallback_rva,
            ),
        ),
        ("sync_foot_deref", h.sync_foot_deref, sf_deref_stub),
        (
            "root_helper_check",
            h.root_helper_check,
            root_helper_check_stub(
                image_base + h.root_helper_check.rva + h.root_helper_check.len,
                image_base + h.root_helper_fallback_rva,
            ),
        ),
        ("root_helper_deref", h.root_helper_deref, rh_deref_stub),
        ("contact_z_deref", h.contact_z_deref, cz_deref_stub),
    ];

    let mut backups: Vec<(usize, Vec<u8>)> = Vec::with_capacity(patches.len());
    for (name, site, stub) in &patches {
        let addr = image_base + site.rva;
        let Some(orig) = read(*site) else {
            for (prev_addr, prev_bytes) in backups.into_iter().rev() {
                // SAFETY: reverting idle sites placed earlier in this call.
                let _ = unsafe { super::host::write_code_bytes(prev_addr, &prev_bytes) };
            }
            return false;
        };
        // SAFETY: verified whole instructions with no interior branch targets.
        if let Err(error) =
            unsafe { super::host::hook_jump_stub_hashed(addr, site.len, site.hash, stub) }
        {
            tracing::warn!(guard = "leg_ik_bound", site = *name, %error, "stability_guard_skipped");
            for (prev_addr, prev_bytes) in backups.into_iter().rev() {
                // SAFETY: reverting idle sites placed earlier in this call.
                let _ = unsafe { super::host::write_code_bytes(prev_addr, &prev_bytes) };
            }
            return false;
        }
        backups.push((addr, orig));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leg_ik_stubs_resolve_all_branches_and_lengths() {
        let check = state_bound_check_stub(0x46, 0x1_4202_15D0, 0x1_4202_16DD);
        let fb = check.len() - 14;
        assert_eq!(8 + 1 + check[8] as usize, fb);
        assert_eq!(18 + 1 + check[18] as usize, fb);
        assert_eq!(&check[fb - 14..fb], &absolute_jump(0x1_4202_15D0));
        assert_eq!(&check[fb..], &absolute_jump(0x1_4202_16DD));

        let pd = pelvis_deref_stub(&[0x90; 17], 0x1_4202_166A).unwrap();
        let pd_null = pd.len() - 18;
        assert_eq!(16 + 1 + pd[16] as usize, pd_null);
        assert_eq!(&pd[pd_null..pd_null + 4], &[0xC5, 0xF8, 0x28, 0xC1]);
        assert!(pelvis_deref_stub(&[0x90; 16], 0x1000).is_none());

        let fd =
            foot_deref_stub(&[0x90; 12], &[0xC4, 0x41, 0x20, 0x57, 0xDB], 0x1_4340_A48E).unwrap();
        let fd_null = fd.len() - 19;
        assert_eq!(11 + 1 + fd[11] as usize, fd_null);
        assert_eq!(&fd[fd_null..fd_null + 5], &[0xC4, 0x41, 0x20, 0x57, 0xDB]);

        let rhc = root_helper_check_stub(0x1_400C_AA34, 0x1_400C_AA93);
        let rh_fb = rhc.len() - 14;
        assert_eq!(3 + 1 + rhc[3] as usize, rh_fb);
        assert_eq!(8 + 1 + rhc[8] as usize, rh_fb);
        assert_eq!(18 + 1 + rhc[18] as usize, rh_fb);

        let rhd = root_helper_deref_stub(&[0x90; 27], 0x1_400C_AA91).unwrap();
        let rhd_null = rhd.len() - 18;
        assert_eq!(15 + 1 + rhd[15] as usize, rhd_null);
        assert_eq!(&rhd[rhd_null..rhd_null + 4], &[0xC5, 0xF8, 0x28, 0xF8]);

        let cz = contact_z_deref_stub(&[0x90; 17], 0x1_4202_6FE3, 0x1_4202_6FE9).unwrap();
        let cz_skip = cz.len() - 14;
        assert_eq!(4 + 1 + cz[4] as usize, cz_skip);
        assert_eq!(16 + 1 + cz[16] as usize, cz_skip);
        assert_eq!(&cz[cz_skip - 14..cz_skip], &absolute_jump(0x1_4202_6FE3));
        assert_eq!(&cz[cz_skip..], &absolute_jump(0x1_4202_6FE9));
    }

    #[cfg(windows)]
    #[test]
    fn state_bound_check_routes_null_comp_and_null_bound_to_fallback() {
        #[repr(C)]
        struct FakeComp32 {
            _pad: [u8; 0x928],
            bound: *const u8,
        }
        #[repr(C)]
        struct FakeState {
            _pad: u64,
            comp: *const FakeComp32,
        }
        extern "system" fn cont_fn() -> u32 {
            1
        }
        extern "system" fn fb_fn() -> u32 {
            2
        }

        let stub = state_bound_check_stub(
            0x46,
            cont_fn as *const () as usize,
            fb_fn as *const () as usize,
        );
        let stub_addr =
            super::super::host::place_near_code(cont_fn as *const () as usize, &stub).expect("stub");
        // Wrapper: `push rsi; mov rsi, rcx; sub rsp, 0x20; call stub; add rsp, 0x20; pop rsi; ret`
        let mut wrap = vec![0x56, 0x48, 0x89, 0xCE, 0x48, 0x83, 0xEC, 0x20, 0x48, 0xB8];
        wrap.extend_from_slice(&(stub_addr as u64).to_le_bytes());
        wrap.extend_from_slice(&[0xFF, 0xD0, 0x48, 0x83, 0xC4, 0x20, 0x5E, 0xC3]);
        let wrap_addr = super::super::host::place_near_code(stub_addr, &wrap).expect("wrap");
        // SAFETY: wrapper follows Win64 ABI and preserves callee-saved `rsi`.
        let run: unsafe extern "system" fn(*const FakeState) -> u32 =
            unsafe { std::mem::transmute(wrap_addr) };

        let dummy_bound = 0u8;
        let comp_ok = FakeComp32 {
            _pad: [0; 0x928],
            bound: &dummy_bound,
        };
        let comp_null = FakeComp32 {
            _pad: [0; 0x928],
            bound: std::ptr::null(),
        };
        let s_null_comp = FakeState {
            _pad: 0,
            comp: std::ptr::null(),
        };
        let s_null_bound = FakeState {
            _pad: 0,
            comp: &comp_null,
        };
        let s_ok = FakeState {
            _pad: 0,
            comp: &comp_ok,
        };

        // SAFETY: stack-allocated `FakeState` structs live across each call.
        assert_eq!(unsafe { run(&s_null_comp) }, 2);
        // SAFETY: same as above.
        assert_eq!(unsafe { run(&s_null_bound) }, 2);
        // SAFETY: same as above.
        assert_eq!(unsafe { run(&s_ok) }, 1);
    }
}
