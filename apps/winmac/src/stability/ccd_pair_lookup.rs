// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
//! Bounds, generation, null, and sentinel guards for the physics CCD pair-list
//! worker pass (`+0x573_7D0 -> +0x51C_3480 -> +0x2FE_AC0`;
//! clean-room port of `PengVIn`, GPL-3.0-or-later).
//!
//! While CCD workers walk `g_phLevel`'s active-pair list unlocked, concurrent
//! threads can delete physics instances (`instTable[idx].inst = 0`, increment
//! `gen`) and unlink/free pairs (writing `0xFFFF` into `word [pair + 0]`),
//! faulting on `[rdx + 0x156]` at `+0x51C_3516` or walking onto sentinel
//! `pair[0]`. Four near jump stubs guard all four unguarded sites with atomic
//! rollback on partial install failure.

#[cfg(windows)]
use super::game::{CcdPairLookupHooks, verify_entries, verify_refs};

use super::absolute_jump;

#[cfg(any(windows, test))]
fn patch_rel8(code: &mut [u8], pos: usize, target: usize) {
    let rel = isize::try_from(target)
        .expect("target fits isize")
        .checked_sub(isize::try_from(pos + 1).expect("pos fits isize"))
        .expect("rel8 diff fits isize");
    code[pos] = i8::try_from(rel).expect("rel8 in range") as u8;
}

#[cfg(any(windows, test))]
fn patch_rel32(code: &mut [u8], pos: usize, target: usize) {
    let rel = isize::try_from(target)
        .expect("target fits isize")
        .checked_sub(isize::try_from(pos + 4).expect("pos fits isize"))
        .expect("rel32 diff fits isize");
    let bytes = i32::try_from(rel).expect("rel32 in range").to_le_bytes();
    code[pos..pos + 4].copy_from_slice(&bytes);
}

/// Guards `+0x573_7D0`'s active-pair linked-list advance loop against reaching
/// sentinel `pair[0]` (`bp == 0`).
#[cfg(any(windows, test))]
pub(crate) fn walker_guard_stub(call_addr: usize, epilogue_addr: usize) -> Vec<u8> {
    let mut code = Vec::with_capacity(80);
    // test bp, bp; je epilogue
    code.extend_from_slice(&[0x66, 0x85, 0xED, 0x74, 0x00]);
    let je_ep1 = code.len() - 1;
    // mov ecx, eax; sub ecx, r14d; jbe done
    code.extend_from_slice(&[0x89, 0xC1, 0x44, 0x29, 0xF1, 0x76, 0x00]);
    let jbe_done = code.len() - 1;
    let loop_top = code.len();
    // movzx edx, bp; lea rdx, [rdx + rdx*8]; shl edx, 4; movzx ebp, word ptr [rbx + rdx + 0x4E]
    code.extend_from_slice(&[
        0x0F, 0xB7, 0xD5, 0x48, 0x8D, 0x14, 0xD2, 0xC1, 0xE2, 0x04, 0x0F, 0xB7, 0x6C, 0x13, 0x4E,
    ]);
    // test bp, bp; je epilogue
    code.extend_from_slice(&[0x66, 0x85, 0xED, 0x74, 0x00]);
    let je_ep2 = code.len() - 1;
    // dec ecx; jne loop_top; mov r14d, eax
    code.extend_from_slice(&[0xFF, 0xC9, 0x75, 0x00]);
    let jne_loop = code.len() - 1;
    code.extend_from_slice(&[0x41, 0x89, 0xC6]);
    let done = code.len();
    code.extend_from_slice(&absolute_jump(call_addr));
    let epilogue = code.len();
    code.extend_from_slice(&absolute_jump(epilogue_addr));
    patch_rel8(&mut code, je_ep1, epilogue);
    patch_rel8(&mut code, jbe_done, done);
    patch_rel8(&mut code, je_ep2, epilogue);
    patch_rel8(&mut code, jne_loop, loop_top);
    code
}

/// Checks the CCD flag first, then bounds-, generation-, and null-checks both
/// `instTable` lookups in `+0x2FE_AC0`, returning `0` via `exit_zero_addr` on
/// any miss.
#[cfg(any(windows, test))]
pub(crate) fn ccd_lookup_guard_stub(cont_addr: usize, exit_zero_addr: usize) -> Vec<u8> {
    let mut code = Vec::with_capacity(200);
    let mut to_zero = Vec::new();
    let emit_jcc_zero = |code: &mut Vec<u8>, to_zero: &mut Vec<usize>, op: [u8; 2]| {
        code.extend_from_slice(&op);
        to_zero.push(code.len());
        code.extend_from_slice(&[0; 4]);
    };

    // test byte ptr [r14 + 0x68], 4; je exit_zero
    code.extend_from_slice(&[0x41, 0xF6, 0x46, 0x68, 0x04]);
    emit_jcc_zero(&mut code, &mut to_zero, [0x0F, 0x84]);
    // test rdx, rdx; je exit_zero
    code.extend_from_slice(&[0x48, 0x85, 0xD2]);
    emit_jcc_zero(&mut code, &mut to_zero, [0x0F, 0x84]);
    // mov r9d, [rdx + 0x24]; mov r11, [rdx + 0x28]; test r11, r11; je exit_zero
    code.extend_from_slice(&[
        0x44, 0x8B, 0x4A, 0x24, 0x4C, 0x8B, 0x5A, 0x28, 0x4D, 0x85, 0xDB,
    ]);
    emit_jcc_zero(&mut code, &mut to_zero, [0x0F, 0x84]);

    // handle1 (eax) -> r15
    code.extend_from_slice(&[0x0F, 0xB7, 0xC8, 0x44, 0x39, 0xC9]); // movzx ecx, ax; cmp ecx, r9d
    emit_jcc_zero(&mut code, &mut to_zero, [0x0F, 0x83]); // jae exit_zero
    code.extend_from_slice(&[
        0x41, 0x89, 0xC0, // mov r8d, eax
        0x41, 0xC1, 0xE8, 0x10, // shr r8d, 0x10
        0xC1, 0xE1, 0x04, // shl ecx, 4
        0x66, 0x45, 0x39, 0x44, 0x0B, 0x08, // cmp word ptr [r11 + rcx + 8], r8w
    ]);
    emit_jcc_zero(&mut code, &mut to_zero, [0x0F, 0x85]); // jne exit_zero
    code.extend_from_slice(&[0x4D, 0x8B, 0x3C, 0x0B, 0x4D, 0x85, 0xFF]); // mov r15, [r11+rcx]; test r15, r15
    emit_jcc_zero(&mut code, &mut to_zero, [0x0F, 0x84]); // je exit_zero

    // handle0 ([r14]) -> r13
    code.extend_from_slice(&[
        0x41, 0x8B, 0x16, // mov edx, dword ptr [r14]
        0x0F, 0xB7, 0xCA, // movzx ecx, dx
        0x44, 0x39, 0xC9, // cmp ecx, r9d
    ]);
    emit_jcc_zero(&mut code, &mut to_zero, [0x0F, 0x83]); // jae exit_zero
    code.extend_from_slice(&[
        0xC1, 0xEA, 0x10, // shr edx, 0x10
        0xC1, 0xE1, 0x04, // shl ecx, 4
        0x66, 0x41, 0x39, 0x54, 0x0B, 0x08, // cmp word ptr [r11 + rcx + 8], dx
    ]);
    emit_jcc_zero(&mut code, &mut to_zero, [0x0F, 0x85]); // jne exit_zero
    code.extend_from_slice(&[0x4D, 0x8B, 0x2C, 0x0B, 0x4D, 0x85, 0xED]); // mov r13, [r11+rcx]; test r13, r13
    emit_jcc_zero(&mut code, &mut to_zero, [0x0F, 0x84]); // je exit_zero

    // Complete register and stack state expected at `cont_addr`.
    code.extend_from_slice(&[
        0x45, 0x31, 0xE4, // xor r12d, r12d
        0x4C, 0x89, 0x94, 0x24, 0xF0, 0x00, 0x00, 0x00, // mov [rsp + 0xF0], r10
        0x4C, 0x89, 0xAC, 0x24, 0x88, 0x00, 0x00, 0x00, // mov [rsp + 0x88], r13
        0x4C, 0x89, 0xBC, 0x24, 0x90, 0x00, 0x00, 0x00, // mov [rsp + 0x90], r15
    ]);
    code.extend_from_slice(&absolute_jump(cont_addr));
    let exit_zero = code.len();
    code.extend_from_slice(&absolute_jump(exit_zero_addr));
    for pos in to_zero {
        patch_rel32(&mut code, pos, exit_zero);
    }
    code
}

/// Skips unused `instTable` lookups in `+0x51C_3480` when `+0x2FE_AC0`
/// returned `0`, and bounds/gen/null-checks both handles on the hit path.
#[cfg(any(windows, test))]
pub(crate) fn process_lookup_guard_stub(
    ph_level_addr: usize,
    hit_cont_addr: usize,
    clear_call_addr: usize,
    epilogue_addr: usize,
) -> Vec<u8> {
    let mut code = Vec::with_capacity(256);
    let mut to_epilogue = Vec::new();
    let emit_jcc_ep = |code: &mut Vec<u8>, to_epilogue: &mut Vec<usize>, op: [u8; 2]| {
        code.extend_from_slice(&op);
        to_epilogue.push(code.len());
        code.extend_from_slice(&[0; 4]);
    };

    // mov rcx, rsi; test eax, eax; je call_clear
    code.extend_from_slice(&[0x48, 0x89, 0xF1, 0x85, 0xC0, 0x0F, 0x84, 0, 0, 0, 0]);
    let je_clear = code.len() - 4;

    // movabs rsi, ph_level_addr; mov rsi, [rsi]; test rsi, rsi; je epilogue
    code.extend_from_slice(&[0x48, 0xBE]);
    code.extend_from_slice(&(ph_level_addr as u64).to_le_bytes());
    code.extend_from_slice(&[0x48, 0x8B, 0x36, 0x48, 0x85, 0xF6]);
    emit_jcc_ep(&mut code, &mut to_epilogue, [0x0F, 0x84]);
    // mov r10d, [rsi + 0x24]; mov r11, [rsi + 0x28]; test r11, r11; je epilogue
    code.extend_from_slice(&[
        0x44, 0x8B, 0x56, 0x24, 0x4C, 0x8B, 0x5E, 0x28, 0x4D, 0x85, 0xDB,
    ]);
    emit_jcc_ep(&mut code, &mut to_epilogue, [0x0F, 0x84]);

    // handle1 ([rcx + 4]) -> r8
    code.extend_from_slice(&[
        0x8B, 0x51, 0x04, // mov edx, dword ptr [rcx + 4]
        0x44, 0x0F, 0xB7, 0xC2, // movzx r8d, dx
        0x45, 0x39, 0xD0, // cmp r8d, r10d
    ]);
    emit_jcc_ep(&mut code, &mut to_epilogue, [0x0F, 0x83]); // jae epilogue
    code.extend_from_slice(&[
        0x41, 0x89, 0xD1, // mov r9d, edx
        0x41, 0xC1, 0xE9, 0x10, // shr r9d, 0x10
        0x41, 0xC1, 0xE0, 0x04, // shl r8d, 4
        0x66, 0x47, 0x39, 0x4C, 0x03, 0x08, // cmp word ptr [r11 + r8 + 8], r9w
    ]);
    emit_jcc_ep(&mut code, &mut to_epilogue, [0x0F, 0x85]); // jne epilogue
    code.extend_from_slice(&[0x4F, 0x8B, 0x04, 0x03, 0x4D, 0x85, 0xC0]); // mov r8, [r11+r8]; test r8, r8
    emit_jcc_ep(&mut code, &mut to_epilogue, [0x0F, 0x84]); // je epilogue

    // handle0 ([rcx]) -> rdx
    code.extend_from_slice(&[
        0x44, 0x8B, 0x09, // mov r9d, dword ptr [rcx]
        0x41, 0x0F, 0xB7, 0xD1, // movzx edx, r9w
        0x44, 0x39, 0xD2, // cmp edx, r10d
    ]);
    emit_jcc_ep(&mut code, &mut to_epilogue, [0x0F, 0x83]); // jae epilogue
    code.extend_from_slice(&[
        0x41, 0xC1, 0xE9, 0x10, // shr r9d, 0x10
        0xC1, 0xE2, 0x04, // shl edx, 4
        0x66, 0x45, 0x39, 0x4C, 0x13, 0x08, // cmp word ptr [r11 + rdx + 8], r9w
    ]);
    emit_jcc_ep(&mut code, &mut to_epilogue, [0x0F, 0x85]); // jne epilogue
    code.extend_from_slice(&[0x49, 0x8B, 0x14, 0x13, 0x48, 0x85, 0xD2]); // mov rdx, [r11+rdx]; test rdx, rdx
    emit_jcc_ep(&mut code, &mut to_epilogue, [0x0F, 0x84]); // je epilogue

    // Fixed-vs-dynamic collider selection matching retail +0x51C_3516..+0x51C_3550.
    code.extend_from_slice(&[0x80, 0xBA, 0x56, 0x01, 0x00, 0x00, 0x03, 0x74, 0x00]);
    let je_inst0 = code.len() - 1;
    code.extend_from_slice(&[0x41, 0x80, 0xB8, 0x56, 0x01, 0x00, 0x00, 0x03, 0x75, 0x00]);
    let jne_none = code.len() - 1;
    code.extend_from_slice(&[0x48, 0x8B, 0x52, 0x20, 0x41, 0xB0, 0x01, 0xEB, 0x00]);
    let jmp_hit1 = code.len() - 1;

    let inst0_fixed = code.len();
    code.extend_from_slice(&[0x49, 0x8B, 0x50, 0x20, 0x41, 0xB0, 0x01, 0xEB, 0x00]);
    let jmp_hit2 = code.len() - 1;

    let no_fixed = code.len();
    code.extend_from_slice(&[0x45, 0x31, 0xC0, 0x31, 0xD2]); // xor r8d, r8d; xor edx, edx

    let hit_cont = code.len();
    code.extend_from_slice(&absolute_jump(hit_cont_addr));
    let call_clear = code.len();
    code.extend_from_slice(&absolute_jump(clear_call_addr));
    let epilogue = code.len();
    code.extend_from_slice(&absolute_jump(epilogue_addr));

    patch_rel32(&mut code, je_clear, call_clear);
    for pos in to_epilogue {
        patch_rel32(&mut code, pos, epilogue);
    }
    patch_rel8(&mut code, je_inst0, inst0_fixed);
    patch_rel8(&mut code, jne_none, no_fixed);
    patch_rel8(&mut code, jmp_hit1, hit_cont);
    patch_rel8(&mut code, jmp_hit2, hit_cont);
    code
}

/// Bounds-checks the tail `instTable` index at `+0x51C_3608` against
/// `[g_phLevel + 0x24]`.
#[cfg(any(windows, test))]
pub(crate) fn process_tail_guard_stub(tail_table_addr: usize, epilogue_addr: usize) -> Vec<u8> {
    let mut code = Vec::with_capacity(48);
    // movzx eax, cx; mov edx, ecx; cmp eax, dword ptr [rsi + 0x24]; jae epilogue
    code.extend_from_slice(&[0x0F, 0xB7, 0xC1, 0x89, 0xCA, 0x3B, 0x46, 0x24, 0x73, 0x00]);
    let jae_ep = code.len() - 1;
    code.extend_from_slice(&absolute_jump(tail_table_addr));
    let epilogue = code.len();
    code.extend_from_slice(&absolute_jump(epilogue_addr));
    patch_rel8(&mut code, jae_ep, epilogue);
    code
}

#[cfg(windows)]
pub(crate) fn install(image_base: usize, mapped: &[u8], h: CcdPairLookupHooks) -> bool {
    if h.ph_level_rva + 8 > mapped.len()
        || h.walker_call_rva >= mapped.len()
        || h.walker_epilogue_rva >= mapped.len()
        || h.ccd_cont_rva >= mapped.len()
        || h.ccd_exit_zero_rva >= mapped.len()
        || h.process_clear_call_rva >= mapped.len()
        || h.process_epilogue_rva >= mapped.len()
        || h.process_hit_cont_rva >= mapped.len()
        || h.process_tail_table_rva >= mapped.len()
    {
        tracing::warn!(
            guard = "ccd_pair_lookup",
            reason = "out_of_bounds",
            "stability_guard_skipped"
        );
        return false;
    }
    if let Err(error) = verify_entries(mapped, h.anchors)
        .and_then(|()| {
            verify_entries(
                mapped,
                &[
                    h.walker_advance,
                    h.ccd_lookup_1,
                    h.process_lookup,
                    h.process_tail_idx,
                ],
            )
        })
        .and_then(|()| verify_refs(mapped, h.refs))
    {
        tracing::warn!(guard = "ccd_pair_lookup", %error, "stability_guard_skipped");
        return false;
    }

    let sites = [
        (
            "walker",
            h.walker_advance,
            walker_guard_stub(
                image_base + h.walker_call_rva,
                image_base + h.walker_epilogue_rva,
            ),
        ),
        (
            "ccd_lookup",
            h.ccd_lookup_1,
            ccd_lookup_guard_stub(
                image_base + h.ccd_cont_rva,
                image_base + h.ccd_exit_zero_rva,
            ),
        ),
        (
            "process_lookup",
            h.process_lookup,
            process_lookup_guard_stub(
                image_base + h.ph_level_rva,
                image_base + h.process_hit_cont_rva,
                image_base + h.process_clear_call_rva,
                image_base + h.process_epilogue_rva,
            ),
        ),
        (
            "process_tail",
            h.process_tail_idx,
            process_tail_guard_stub(
                image_base + h.process_tail_table_rva,
                image_base + h.process_epilogue_rva,
            ),
        ),
    ];

    let mut backups: Vec<(usize, Vec<u8>)> = Vec::with_capacity(sites.len());
    for (name, site, stub) in &sites {
        let addr = image_base + site.rva;
        // SAFETY: verified mapped `.text` before title threads start.
        let Ok(orig) = (unsafe { super::host::read_verified_bytes(addr, site.len, site.hash) })
        else {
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
            tracing::warn!(guard = "ccd_pair_lookup", site = *name, %error, "stability_guard_skipped");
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
    fn ccd_stubs_resolve_all_jumps_and_exits() {
        let w = walker_guard_stub(0x1_4057_3839, 0x1_4057_386C);
        let w_epi = w.len() - 14;
        let w_done = w_epi - 14;
        assert_eq!(&w[w_done..w_epi], &absolute_jump(0x1_4057_3839));
        assert_eq!(&w[w_epi..], &absolute_jump(0x1_4057_386C));
        assert_eq!(4 + 1 + w[4] as usize, w_epi);

        let ccd = ccd_lookup_guard_stub(0x1_402F_EBB0, 0x1_402F_F164);
        let ccd_zero = ccd.len() - 14;
        let ccd_cont = ccd_zero - 14;
        assert_eq!(&ccd[ccd_cont..ccd_zero], &absolute_jump(0x1_402F_EBB0));
        assert_eq!(&ccd[ccd_zero..], &absolute_jump(0x1_402F_F164));

        let proc_s =
            process_lookup_guard_stub(0x1_4ABB_F348, 0x1_451C_3556, 0x1_451C_3534, 0x1_451C_3539);
        let p_epi = proc_s.len() - 14;
        let p_clear = p_epi - 14;
        let p_hit = p_clear - 14;
        assert_eq!(&proc_s[p_hit..p_clear], &absolute_jump(0x1_451C_3556));
        assert_eq!(&proc_s[p_clear..p_epi], &absolute_jump(0x1_451C_3534));
        assert_eq!(&proc_s[p_epi..], &absolute_jump(0x1_451C_3539));

        let tail = process_tail_guard_stub(0x1_451C_360D, 0x1_451C_3539);
        let t_epi = tail.len() - 14;
        assert_eq!(9 + 1 + tail[9] as usize, t_epi);
        assert_eq!(&tail[t_epi..], &absolute_jump(0x1_451C_3539));
    }

    #[cfg(windows)]
    #[test]
    fn process_tail_stub_bounds_checks_16bit_index() {
        extern "system" fn ok_path() -> u32 {
            1
        }
        extern "system" fn epi_path() -> u32 {
            2
        }

        let stub = process_tail_guard_stub(
            ok_path as *const () as usize,
            epi_path as *const () as usize,
        );
        let stub_addr =
            super::super::host::place_near_code(ok_path as *const () as usize, &stub).expect("place stub");
        // Wrapper: `push rsi; mov rsi, rdx; call stub_with_ret; pop rsi; ret`
        // Simpler: `push rsi; mov rsi, rdx; sub rsp, 0x20; call stub; add rsp, 0x20; pop rsi; ret`
        let mut wrap = vec![0x56, 0x48, 0x89, 0xD6, 0x48, 0x83, 0xEC, 0x20];
        wrap.extend_from_slice(&[0x48, 0xB8]);
        wrap.extend_from_slice(&(stub_addr as u64).to_le_bytes());
        wrap.extend_from_slice(&[0xFF, 0xD0, 0x48, 0x83, 0xC4, 0x20, 0x5E, 0xC3]);
        let wrap_addr = super::super::host::place_near_code(stub_addr, &wrap).expect("place wrap");
        // SAFETY: Win64 fn `(rcx = handle, rdx = fake_ph_level)` -> `eax`.
        let run: unsafe extern "system" fn(u32, *const u8) -> u32 =
            unsafe { std::mem::transmute(wrap_addr) };

        let mut ph_level = [0u8; 0x30];
        ph_level[0x24..0x28].copy_from_slice(&100u32.to_le_bytes());
        // SAFETY: `ph_level` has valid count at `+0x24` and wrapper restores `rsi`.
        assert_eq!(unsafe { run(0x0003_0063, ph_level.as_ptr()) }, 1);
        // SAFETY: same as above.
        assert_eq!(unsafe { run(0x0003_0064, ph_level.as_ptr()) }, 2);
        // SAFETY: same as above.
        assert_eq!(unsafe { run(0x0000_FFFF, ph_level.as_ptr()) }, 2);
    }
}
