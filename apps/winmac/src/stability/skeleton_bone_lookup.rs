// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
//! Bounds and null guards for the attachment break-transfer skeleton bone
//! lookup (`+0x131_A310` -> `+0x4DA_1090`; clean-room port of
//! `PengVIn`, GPL-3.0-or-later).
//!
//! `+0x131_A310` transfers attachments from `entity_A` to `entity_B` without
//! checking `entity_A != 0`, `entity_B != 0`, `skeleton_A != 0`, `skeleton_B != 0`,
//! or `0 <= bone_index < m_NumBones`, and calls `+0x4DA_1090` whose chunk loop
//! never bounds against `m_NumChunks` (`[skeleton + 0x14]`), faulting on stale
//! dropped `crSkeletonData*` pointers after skeleton shrink. Three near jump
//! stubs guard all three sites with atomic rollback on failure.

#[cfg(windows)]
use super::game::{SkeletonBoneLookupHooks, verify_entries, verify_refs};

use super::absolute_jump;

/// Inline `crSkeletonData*` pointer capacity in `crSkeleton` (`+0x18 .. +0x198`).
const MAX_SKELETON_CHUNKS: u8 = 48;

#[cfg(any(windows, test))]
fn patch_rel8(code: &mut [u8], pos: usize, target: usize) {
    let rel = target as isize - (pos + 1) as isize;
    code[pos] = i8::try_from(rel).expect("rel8 in range") as u8;
}

/// Guards `+0x131_A8B8`: skips cleanly if either `entity_A` (`rcx`) or
/// `entity_B` (`[rsp + 0x80]`) resolved to null, then replays `verified_10`.
#[cfg(any(windows, test))]
pub(crate) fn entity_guard_stub(
    verified_10: &[u8],
    cont_addr: usize,
    skip_addr: usize,
) -> Option<Vec<u8>> {
    if verified_10.len() != 10 {
        return None;
    }
    let mut code = Vec::with_capacity(64);
    // test rcx, rcx; je skip
    code.extend_from_slice(&[0x48, 0x85, 0xC9, 0x74, 0x00]);
    let je_entity_a = code.len() - 1;
    // cmp qword ptr [rsp + 0x80], 0; je skip
    code.extend_from_slice(&[
        0x48, 0x83, 0xBC, 0x24, 0x80, 0x00, 0x00, 0x00, 0x00, 0x74, 0x00,
    ]);
    let je_entity_b = code.len() - 1;
    code.extend_from_slice(verified_10);
    code.extend_from_slice(&absolute_jump(cont_addr));
    let skip = code.len();
    code.extend_from_slice(&absolute_jump(skip_addr));
    patch_rel8(&mut code, je_entity_a, skip);
    patch_rel8(&mut code, je_entity_b, skip);
    Some(code)
}

/// Bounded `crSkeleton` bone lookup replacing the unguarded `+0x4DA_1090` call
/// at `+0x131_A8EB`: validates `skeleton_A != NULL`, `0 <= bone_index < m_NumBones`,
/// `0 < m_NumChunks <= 48`, walks `chunks[0..m_NumChunks]` with null checks on
/// each chunk and its `m_Bones` array (`+0x28`), loads `m_BoneId` (`+0x1C`)
/// into `ecx`, and continues at `cont_addr` (or jumps to `skip_addr`).
#[cfg(any(windows, test))]
pub(crate) fn bone_lookup_guard_stub(cont_addr: usize, skip_addr: usize) -> Vec<u8> {
    let mut code = Vec::with_capacity(144);
    let mut skips = Vec::with_capacity(8);

    // test rax, rax; je skip
    code.extend_from_slice(&[0x48, 0x85, 0xC0, 0x74, 0x00]);
    skips.push(code.len() - 1);
    // mov edx, dword ptr [rsp + 0x74] (bone_index)
    code.extend_from_slice(&[0x8B, 0x54, 0x24, 0x74]);
    // mov r9d, dword ptr [rax + 0x1D4] (m_NumBones); test r9d, r9d; jle skip
    code.extend_from_slice(&[
        0x44, 0x8B, 0x88, 0xD4, 0x01, 0x00, 0x00, 0x45, 0x85, 0xC9, 0x7E, 0x00,
    ]);
    skips.push(code.len() - 1);
    // cmp edx, r9d; jae skip
    code.extend_from_slice(&[0x44, 0x39, 0xCA, 0x73, 0x00]);
    skips.push(code.len() - 1);
    // mov r10d, dword ptr [rax + 0x14] (m_NumChunks); test r10d, r10d; jle skip
    code.extend_from_slice(&[0x44, 0x8B, 0x50, 0x14, 0x45, 0x85, 0xD2, 0x7E, 0x00]);
    skips.push(code.len() - 1);
    // cmp r10d, MAX_SKELETON_CHUNKS; ja skip
    code.extend_from_slice(&[0x41, 0x83, 0xFA, MAX_SKELETON_CHUNKS, 0x77, 0x00]);
    skips.push(code.len() - 1);
    // xor r9d, r9d
    code.extend_from_slice(&[0x45, 0x31, 0xC9]);

    let chunk_loop = code.len();
    // mov r11, qword ptr [rax + 8*r9 + 0x18]; test r11, r11; je skip
    code.extend_from_slice(&[0x4E, 0x8B, 0x5C, 0xC8, 0x18, 0x4D, 0x85, 0xDB, 0x74, 0x00]);
    skips.push(code.len() - 1);
    // movzx ecx, word ptr [r11 + 0x6C]; cmp edx, ecx; jb found
    code.extend_from_slice(&[0x41, 0x0F, 0xB7, 0x4B, 0x6C, 0x39, 0xCA, 0x72, 0x00]);
    let jb_found = code.len() - 1;
    // sub edx, ecx; inc r9d; cmp r9d, r10d; jb chunk_loop
    code.extend_from_slice(&[0x29, 0xCA, 0x41, 0xFF, 0xC1, 0x45, 0x39, 0xD1, 0x72, 0x00]);
    let jb_loop = code.len() - 1;
    // jmp skip
    code.extend_from_slice(&[0xEB, 0x00]);
    skips.push(code.len() - 1);

    let found = code.len();
    // mov rcx, qword ptr [r11 + 0x28]; test rcx, rcx; je skip
    code.extend_from_slice(&[0x49, 0x8B, 0x4B, 0x28, 0x48, 0x85, 0xC9, 0x74, 0x00]);
    skips.push(code.len() - 1);
    // movsxd rdx, edx; lea rdx, [rdx + 4*rdx]; shl rdx, 4; mov ecx, dword ptr [rcx + rdx + 0x1C]
    code.extend_from_slice(&[
        0x48, 0x63, 0xD2, 0x48, 0x8D, 0x14, 0x92, 0x48, 0xC1, 0xE2, 0x04, 0x8B, 0x4C, 0x11, 0x1C,
    ]);
    code.extend_from_slice(&absolute_jump(cont_addr));

    let skip = code.len();
    code.extend_from_slice(&absolute_jump(skip_addr));

    patch_rel8(&mut code, jb_found, found);
    patch_rel8(&mut code, jb_loop, chunk_loop);
    for pos in skips {
        patch_rel8(&mut code, pos, skip);
    }
    code
}

/// Guards `+0x131_A930`: skips cleanly if `entity_B->GetSkeleton()` returned
/// null before calling `+0x06E_840`, otherwise replays `verified_8`.
#[cfg(any(windows, test))]
pub(crate) fn target_skeleton_guard_stub(
    verified_8: &[u8],
    cont_addr: usize,
    skip_addr: usize,
) -> Option<Vec<u8>> {
    if verified_8.len() != 8 {
        return None;
    }
    let mut code = Vec::with_capacity(48);
    // test rax, rax; je skip
    code.extend_from_slice(&[0x48, 0x85, 0xC0, 0x74, 0x00]);
    let je_null = code.len() - 1;
    code.extend_from_slice(verified_8);
    code.extend_from_slice(&absolute_jump(cont_addr));
    let skip = code.len();
    code.extend_from_slice(&absolute_jump(skip_addr));
    patch_rel8(&mut code, je_null, skip);
    Some(code)
}

#[cfg(windows)]
pub(crate) fn install(image_base: usize, mapped: &[u8], h: SkeletonBoneLookupHooks) -> bool {
    if h.entity_cont_rva >= mapped.len()
        || h.bone_cont_rva >= mapped.len()
        || h.skel_b_cont_rva >= mapped.len()
        || h.skip_target_rva >= mapped.len()
    {
        tracing::warn!(
            guard = "skeleton_bone_lookup",
            reason = "out_of_bounds",
            "stability_guard_skipped"
        );
        return false;
    }
    if let Err(error) = verify_entries(mapped, h.anchors)
        .and_then(|()| verify_entries(mapped, &[h.entity_guard, h.bone_lookup, h.skel_b_guard]))
        .and_then(|()| verify_refs(mapped, h.refs))
    {
        tracing::warn!(guard = "skeleton_bone_lookup", %error, "stability_guard_skipped");
        return false;
    }

    let read = |site: super::game::EntryCheck| -> Option<Vec<u8>> {
        // SAFETY: verified mapped `.text` before title threads start.
        unsafe { super::host::read_verified_bytes(image_base + site.rva, site.len, site.hash) }.ok()
    };

    let (Some(orig_ent), Some(orig_bone), Some(orig_sb)) = (
        read(h.entity_guard),
        read(h.bone_lookup),
        read(h.skel_b_guard),
    ) else {
        return false;
    };

    let skip_addr = image_base + h.skip_target_rva;
    let (Some(ent_stub), Some(sb_stub)) = (
        entity_guard_stub(&orig_ent, image_base + h.entity_cont_rva, skip_addr),
        target_skeleton_guard_stub(&orig_sb, image_base + h.skel_b_cont_rva, skip_addr),
    ) else {
        return false;
    };
    let bone_stub = bone_lookup_guard_stub(image_base + h.bone_cont_rva, skip_addr);

    let mut backups: Vec<(usize, Vec<u8>)> = Vec::with_capacity(3);
    for (name, site, orig, stub) in [
        ("entity_guard", h.entity_guard, orig_ent, ent_stub),
        ("bone_lookup", h.bone_lookup, orig_bone, bone_stub),
        ("skel_b_guard", h.skel_b_guard, orig_sb, sb_stub),
    ] {
        let addr = image_base + site.rva;
        // SAFETY: verified whole instructions with no interior branch targets.
        if let Err(error) =
            unsafe { super::host::hook_jump_stub_hashed(addr, site.len, site.hash, &stub) }
        {
            tracing::warn!(guard = "skeleton_bone_lookup", site = name, %error, "stability_guard_skipped");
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
    fn skeleton_stubs_resolve_all_branches_and_lengths() {
        let ent = entity_guard_stub(&[0x90; 10], 0x1_4131_A8C2, 0x1_4131_AB2A).unwrap();
        let ent_skip = ent.len() - 14;
        assert_eq!(4 + 1 + ent[4] as usize, ent_skip);
        assert_eq!(15 + 1 + ent[15] as usize, ent_skip);
        assert_eq!(&ent[ent_skip - 14..ent_skip], &absolute_jump(0x1_4131_A8C2));
        assert_eq!(&ent[ent_skip..], &absolute_jump(0x1_4131_AB2A));
        assert!(entity_guard_stub(&[0x90; 9], 0x1000, 0x2000).is_none());

        let bone = bone_lookup_guard_stub(0x1_4131_A902, 0x1_4131_AB2A);
        let bone_skip = bone.len() - 14;
        assert_eq!(4 + 1 + bone[4] as usize, bone_skip);
        assert_eq!(
            &bone[bone_skip - 14..bone_skip],
            &absolute_jump(0x1_4131_A902)
        );
        assert_eq!(&bone[bone_skip..], &absolute_jump(0x1_4131_AB2A));

        let sb = target_skeleton_guard_stub(&[0x90; 8], 0x1_4131_A938, 0x1_4131_AB2A).unwrap();
        let sb_skip = sb.len() - 14;
        assert_eq!(4 + 1 + sb[4] as usize, sb_skip);
        assert_eq!(&sb[sb_skip - 14..sb_skip], &absolute_jump(0x1_4131_A938));
        assert_eq!(&sb[sb_skip..], &absolute_jump(0x1_4131_AB2A));
        assert!(target_skeleton_guard_stub(&[0x90; 7], 0x1000, 0x2000).is_none());
    }

    #[cfg(windows)]
    #[test]
    fn bone_lookup_stub_resolves_multi_chunk_and_rejects_stale_indices() {
        // Fake `crBoneData` stride 0x50 with `m_BoneId` at `+0x1C`.
        #[repr(C)]
        struct FakeBone {
            _pad0: [u8; 0x1C],
            bone_id: u32,
            _pad1: [u8; 0x50 - 0x20],
        }
        // Fake `crSkeletonData` with `m_Bones` at `+0x28` and `m_NumBones` (u16) at `+0x6C`.
        #[repr(C)]
        struct FakeChunk {
            _pad0: [u8; 0x28],
            bones: *const FakeBone,
            _pad1: [u8; 0x6C - 0x30],
            num_bones: u16,
            _pad2: [u8; 2],
        }
        // Fake `crSkeleton`: `m_NumChunks` at `+0x14`, `chunks[48]` at `+0x18`, `m_NumBones` at `+0x1D4`.
        #[repr(C)]
        struct FakeSkeleton {
            _pad0: [u8; 0x14],
            num_chunks: i32,
            chunks: [*const FakeChunk; 48],
            _pad1: [u8; 0x1D4 - 0x198],
            num_bones: i32,
        }

        // Cont returns `ecx` (the loaded bone_id) in `eax`; skip returns `0xDEAD_BEEF`.
        let cont_code: [u8; 3] = [0x89, 0xC8, 0xC3]; // mov eax, ecx; ret
        let skip_code: [u8; 6] = [0xB8, 0xEF, 0xBE, 0xAD, 0xDE, 0xC3]; // mov eax, 0xDEADBEEF; ret
        let anchor = bone_lookup_guard_stub as *const () as usize;
        let cont_addr = super::super::host::place_near_code(anchor, &cont_code).expect("cont");
        let skip_addr = super::super::host::place_near_code(anchor, &skip_code).expect("skip");
        let stub = bone_lookup_guard_stub(cont_addr, skip_addr);
        let stub_addr = super::super::host::place_near_code(anchor, &stub).expect("stub");

        // Wrapper `(rcx = skeleton, edx = bone_index) -> eax`:
        // `call r8` decrements `rsp` by 8, so `[rsp_inside + 0x74]` maps to
        // `[rsp_before + 0x6C]`.
        let mut wrap = vec![
            0x48, 0x81, 0xEC, 0x98, 0x00, 0x00, 0x00, // sub rsp, 0x98
            0x89, 0x54, 0x24, 0x6C, // mov dword ptr [rsp + 0x6C], edx
            0x48, 0x89, 0xC8, // mov rax, rcx
            0x49, 0xB8, // movabs r8, stub_addr
        ];
        wrap.extend_from_slice(&(stub_addr as u64).to_le_bytes());
        wrap.extend_from_slice(&[
            0x41, 0xFF, 0xD0, // call r8
            0x48, 0x81, 0xC4, 0x98, 0x00, 0x00, 0x00, // add rsp, 0x98
            0xC3, // ret
        ]);
        let wrap_addr = super::super::host::place_near_code(stub_addr, &wrap).expect("wrap");
        // SAFETY: wrapper follows Win64 ABI and forwards into verified near stub.
        let run: unsafe extern "system" fn(*const FakeSkeleton, i32) -> u32 =
            unsafe { std::mem::transmute(wrap_addr) };

        let bones0 = [
            FakeBone {
                _pad0: [0; 0x1C],
                bone_id: 101,
                _pad1: [0; 0x30],
            },
            FakeBone {
                _pad0: [0; 0x1C],
                bone_id: 102,
                _pad1: [0; 0x30],
            },
        ];
        let bones1 = [FakeBone {
            _pad0: [0; 0x1C],
            bone_id: 201,
            _pad1: [0; 0x30],
        }];
        let chunk0 = FakeChunk {
            _pad0: [0; 0x28],
            bones: bones0.as_ptr(),
            _pad1: [0; 0x3C],
            num_bones: 2,
            _pad2: [0; 2],
        };
        let chunk1 = FakeChunk {
            _pad0: [0; 0x28],
            bones: bones1.as_ptr(),
            _pad1: [0; 0x3C],
            num_bones: 1,
            _pad2: [0; 2],
        };
        let mut skel = FakeSkeleton {
            _pad0: [0; 0x14],
            num_chunks: 2,
            chunks: [std::ptr::null(); 48],
            _pad1: [0; 0x3C],
            num_bones: 3,
        };
        skel.chunks[0] = &chunk0;
        skel.chunks[1] = &chunk1;

        // SAFETY: stack-allocated `FakeSkeleton` and chunks remain valid during each call.
        assert_eq!(unsafe { run(&skel, 0) }, 101);
        // SAFETY: same as above.
        assert_eq!(unsafe { run(&skel, 1) }, 102);
        // SAFETY: same as above.
        assert_eq!(unsafe { run(&skel, 2) }, 201);
        // SAFETY: same as above.
        assert_eq!(unsafe { run(&skel, -1) }, 0xDEAD_BEEF);
        // SAFETY: same as above.
        assert_eq!(unsafe { run(&skel, 3) }, 0xDEAD_BEEF);
        // SAFETY: null skeleton is checked before dereferencing.
        assert_eq!(unsafe { run(std::ptr::null(), 0) }, 0xDEAD_BEEF);

        // Simulated skeleton shrink: `m_NumChunks` drops to 1 while `chunks[1]` holds stale pointer.
        skel.num_chunks = 1;
        skel.chunks[1] = 0x1000 as *const FakeChunk;
        // SAFETY: stub stops at `num_chunks == 1` and never dereferences stale `chunks[1]`.
        assert_eq!(unsafe { run(&skel, 2) }, 0xDEAD_BEEF);
    }
}
