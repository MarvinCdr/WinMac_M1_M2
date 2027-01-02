// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
//! Dirty-table rebuild and invalidation fixes for `CAnimDirectorComponentSecMo`
//! collider overlap (`+0x4F0_14E0`; clean-room port of
//! `PengVIn`, GPL-3.0-or-later).
//!
//! Three bugs leave `[obj + 0x80]` (Table 1 read by `+0x4F0_14E0 -> +0x88AA0`)
//! holding dangling pointers into freed/shifted `atArray` buffers:
//! 1. `+0x4F0_14E0` reads `[obj + 0x78/0x80]` without checking dirty bit `0x40`
//!    at `[obj + 0x204]`.
//! 2. Out-of-line (`+0x1FC_9800`, `+0x1D3_DAC0`) and inline (`+0x2B9_9620` × 4)
//!    pre-reserve reallocations omit setting `byte [obj + 0x204] |= 0x40` (and
//!    `parent->0x204 |= 0x40` for `+0xC8`).
//! 3. Four `add_*` helpers skip setting `0x204 |= 0x40` when `[obj + 0xCC] == 0`,
//!    missing colliders borrowed from linked `[obj + 0xE8]`.

#[cfg(windows)]
use super::game::{SecmoCollidersHooks, verify_entries, verify_refs};

use super::absolute_jump;

/// Exact 8-byte replacement for the 4 redundant `r15` reloads in `+0x2B9_9620`:
/// `or byte ptr [r15 + 0x204], 0x40`.
#[cfg(windows)]
const OR_R15_DIRTY: [u8; 8] = [0x41, 0x80, 0x8F, 0x04, 0x02, 0x00, 0x00, 0x40];

/// 2-byte `nop; nop` replacing `je +7` in the 4 `add_*` helpers.
#[cfg(windows)]
const NOP_2: [u8; 2] = [0x90, 0x90];

/// Checks `byte [rcx + 0x204] & 0x40` before `+0x4F0_14E0` reads `[rcx+0x78/0x80]`.
/// When dirty, calls `rebuild_addr` (`+0x509_0B80`), clears bit `0x40`, and
/// reloads `[rcx + 0x78/0x80]`.
#[cfg(any(windows, test))]
pub(crate) fn overlap_rebuild_stub(cont_addr: usize, rebuild_addr: usize) -> Vec<u8> {
    let mut code = Vec::with_capacity(144);
    code.extend_from_slice(&[
        0x4C, 0x89, 0xC6, // mov rsi, r8
        0x48, 0x89, 0xD7, // mov rdi, rdx
        0xF6, 0x81, 0x04, 0x02, 0x00, 0x00, 0x40, // test byte ptr [rcx + 0x204], 0x40
        0x75, 0x00, // jne rebuild
    ]);
    let jne_rebuild = code.len() - 1;
    let after_rebuild = code.len();
    code.extend_from_slice(&[
        0x8B, 0x59, 0x78, // mov ebx, dword ptr [rcx + 0x78]
        0x4C, 0x8B, 0xB1, 0x80, 0x00, 0x00, 0x00, // mov r14, qword ptr [rcx + 0x80]
    ]);
    code.extend_from_slice(&absolute_jump(cont_addr));

    let rebuild = code.len();
    code[jne_rebuild] = (rebuild - (jne_rebuild + 1)) as u8;
    code.extend_from_slice(&[
        0x48, 0x89, 0xCB, // mov rbx, rcx
        0x48, 0x8B, 0x83, 0xE8, 0x00, 0x00, 0x00, // mov rax, qword ptr [rbx + 0xe8]
        0x48, 0x85, 0xC0, // test rax, rax
        0x74, 0x00, // je no_child
    ]);
    let je_no_child = code.len() - 1;
    code.extend_from_slice(&[0x48, 0x05, 0xC8, 0x00, 0x00, 0x00]); // add rax, 0xc8
    let no_child = code.len();
    code[je_no_child] = (no_child - (je_no_child + 1)) as u8;

    code.extend_from_slice(&[
        0x48, 0x8D, 0x4B, 0x68, // lea rcx, [rbx + 0x68]
        0x48, 0x8D, 0x93, 0x88, 0x00, 0x00, 0x00, // lea rdx, [rbx + 0x88]
        0x4C, 0x8D, 0x83, 0x98, 0x00, 0x00, 0x00, // lea r8, [rbx + 0x98]
        0x4C, 0x8D, 0x8B, 0xA8, 0x00, 0x00, 0x00, // lea r9, [rbx + 0xa8]
        0x4C, 0x8D, 0x93, 0xC8, 0x00, 0x00, 0x00, // lea r10, [rbx + 0xc8]
        0x48, 0x83, 0xEC, 0x30, // sub rsp, 0x30
        0x4C, 0x89, 0x54, 0x24, 0x20, // mov qword ptr [rsp + 0x20], r10
        0x48, 0x89, 0x44, 0x24, 0x28, // mov qword ptr [rsp + 0x28], rax
        0x48, 0xB8, // movabs rax, rebuild_addr
    ]);
    code.extend_from_slice(&(rebuild_addr as u64).to_le_bytes());
    code.extend_from_slice(&[
        0xFF, 0xD0, // call rax
        0x48, 0x83, 0xC4, 0x30, // add rsp, 0x30
        0x80, 0xA3, 0x04, 0x02, 0x00, 0x00, 0xBF, // and byte ptr [rbx + 0x204], 0xbf
        0x48, 0x89, 0xD9, // mov rcx, rbx
        0xEB, 0x00, // jmp after_rebuild
    ]);
    let jmp_back = code.len() - 1;
    let rel = (after_rebuild as isize) - ((jmp_back + 1) as isize);
    code[jmp_back] = i8::try_from(rel).expect("rel8 in range") as u8;
    code
}

/// Marks `obj` (`rdi - 0xC8`, so `obj+0x204 == rdi+0x13C`) and `obj->parent`
/// (`[rdi + 0x28]`) dirty at the exit of `+0x1FC_9800`.
#[cfg(any(windows, test))]
pub(crate) fn realloc_colliders_stub(
    verified_write_6: &[u8],
    epilogue_addr: usize,
) -> Option<Vec<u8>> {
    if verified_write_6.len() != 6 {
        return None;
    }
    let mut code = Vec::with_capacity(48);
    code.extend_from_slice(verified_write_6);
    code.extend_from_slice(&[
        0x80, 0x8F, 0x3C, 0x01, 0x00, 0x00, 0x40, // or byte ptr [rdi + 0x13c], 0x40
        0x48, 0x8B, 0x47, 0x28, // mov rax, qword ptr [rdi + 0x28]
        0x48, 0x85, 0xC0, // test rax, rax
        0x74, 0x00, // je done
    ]);
    let je_done = code.len() - 1;
    code.extend_from_slice(&[0x80, 0x88, 0x04, 0x02, 0x00, 0x00, 0x40]); // or byte ptr [rax + 0x204], 0x40
    let done = code.len();
    code[je_done] = (done - (je_done + 1)) as u8;
    code.extend_from_slice(&absolute_jump(epilogue_addr));
    Some(code)
}

/// Marks `obj` (`rdi - 0x98`, so `obj+0x204 == rdi+0x16C`) dirty at the exit of
/// `+0x1D3_DAC0`.
#[cfg(any(windows, test))]
pub(crate) fn realloc_cloths_stub(
    verified_write_6: &[u8],
    epilogue_addr: usize,
) -> Option<Vec<u8>> {
    if verified_write_6.len() != 6 {
        return None;
    }
    let mut code = Vec::with_capacity(32);
    code.extend_from_slice(verified_write_6);
    code.extend_from_slice(&[0x80, 0x8F, 0x6C, 0x01, 0x00, 0x00, 0x40]); // or byte ptr [rdi + 0x16c], 0x40
    code.extend_from_slice(&absolute_jump(epilogue_addr));
    Some(code)
}

#[cfg(windows)]
pub(crate) fn install(image_base: usize, mapped: &[u8], h: SecmoCollidersHooks) -> bool {
    if h.overlap_cont_rva >= mapped.len()
        || h.rebuild_prologue_rva >= mapped.len()
        || h.realloc_colliders_epilogue_rva >= mapped.len()
        || h.realloc_cloths_epilogue_rva >= mapped.len()
    {
        tracing::warn!(
            guard = "secmo_colliders",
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
                    h.overlap_load,
                    h.realloc_colliders_write,
                    h.realloc_cloths_write,
                ],
            )
        })
        .and_then(|()| verify_entries(mapped, &h.preserve_patches))
        .and_then(|()| verify_entries(mapped, &h.add_skips))
        .and_then(|()| verify_refs(mapped, h.refs))
    {
        tracing::warn!(guard = "secmo_colliders", %error, "stability_guard_skipped");
        return false;
    }

    let read = |site: super::game::EntryCheck| -> Option<Vec<u8>> {
        // SAFETY: verified mapped `.text` before title threads start.
        unsafe { super::host::read_verified_bytes(image_base + site.rva, site.len, site.hash) }.ok()
    };

    let (Some(orig_overlap), Some(orig_coll), Some(orig_cloth)) = (
        read(h.overlap_load),
        read(h.realloc_colliders_write),
        read(h.realloc_cloths_write),
    ) else {
        return false;
    };

    let (Some(coll_stub), Some(cloth_stub)) = (
        realloc_colliders_stub(&orig_coll, image_base + h.realloc_colliders_epilogue_rva),
        realloc_cloths_stub(&orig_cloth, image_base + h.realloc_cloths_epilogue_rva),
    ) else {
        return false;
    };
    let overlap_stub = overlap_rebuild_stub(
        image_base + h.overlap_cont_rva,
        image_base + h.rebuild_prologue_rva,
    );

    let mut backups: Vec<(usize, Vec<u8>)> = Vec::with_capacity(11);
    let rollback = |backups: Vec<(usize, Vec<u8>)>| {
        for (addr, old) in backups.into_iter().rev() {
            // SAFETY: reverting idle sites placed earlier in this call.
            let _ = unsafe { super::host::write_code_bytes(addr, &old) };
        }
    };

    for (name, site, orig, stub) in [
        (
            "overlap_rebuild",
            h.overlap_load,
            orig_overlap,
            overlap_stub,
        ),
        (
            "realloc_colliders",
            h.realloc_colliders_write,
            orig_coll,
            coll_stub,
        ),
        (
            "realloc_cloths",
            h.realloc_cloths_write,
            orig_cloth,
            cloth_stub,
        ),
    ] {
        let addr = image_base + site.rva;
        // SAFETY: verified whole instructions with no interior branch targets.
        if let Err(error) =
            unsafe { super::host::hook_jump_stub_hashed(addr, site.len, site.hash, &stub) }
        {
            tracing::warn!(guard = "secmo_colliders", site = name, %error, "stability_guard_skipped");
            rollback(backups);
            return false;
        }
        backups.push((addr, orig));
    }

    for site in h.preserve_patches {
        let addr = image_base + site.rva;
        let Some(orig) = read(site) else {
            rollback(backups);
            return false;
        };
        // SAFETY: verified 8-byte redundant reload; `r15` unchanged and `rax` dead.
        if let Err(error) =
            unsafe { super::host::patch_bytes_hashed(addr, site.hash, &OR_R15_DIRTY) }
        {
            tracing::warn!(guard = "secmo_colliders", site = site.name, %error, "stability_guard_skipped");
            rollback(backups);
            return false;
        }
        backups.push((addr, orig));
    }

    for site in h.add_skips {
        let addr = image_base + site.rva;
        let Some(orig) = read(site) else {
            rollback(backups);
            return false;
        };
        // SAFETY: verified 2-byte `je +7` skip inside `add_*` helper.
        if let Err(error) = unsafe { super::host::patch_bytes_hashed(addr, site.hash, &NOP_2) } {
            tracing::warn!(guard = "secmo_colliders", site = site.name, %error, "stability_guard_skipped");
            rollback(backups);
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
    fn secmo_stubs_encode_dirty_checks_and_back_jump() {
        let ov = overlap_rebuild_stub(0x1_44F0_1517, 0x1_4509_0B80);
        // `jne rebuild` at index 14 lands after `after_rebuild` (10 B) + `absolute_jump` (14 B) = 39.
        let after_rebuild = 15;
        let rebuild = after_rebuild + 10 + 14;
        assert_eq!(ov[13], 0x75);
        assert_eq!(14 + 1 + ov[14] as usize, rebuild);
        assert_eq!(
            &ov[after_rebuild + 10..rebuild],
            &absolute_jump(0x1_44F0_1517)
        );
        // Trailing `jmp after_rebuild` (`EB rel8`) jumps back cleanly to `after_rebuild`.
        let jmp_pos = ov.len() - 1;
        assert_eq!(ov[jmp_pos - 1], 0xEB);
        let rel = ov[jmp_pos] as i8 as isize;
        assert_eq!((jmp_pos as isize + 1 + rel) as usize, after_rebuild);

        let coll = realloc_colliders_stub(&[0x90; 6], 0x1_41FC_984D).unwrap();
        let done = coll.len() - 14;
        assert_eq!(&coll[done..], &absolute_jump(0x1_41FC_984D));
        assert!(realloc_colliders_stub(&[0x90; 5], 0x1000).is_none());

        let cloth = realloc_cloths_stub(&[0x90; 6], 0x1_41D3_DB11).unwrap();
        assert_eq!(&cloth[cloth.len() - 14..], &absolute_jump(0x1_41D3_DB11));
        assert!(realloc_cloths_stub(&[0x90; 7], 0x1000).is_none());
    }
}
