// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
//! Deferred ambient-pool slot publication & simulation DAG ordering
//! (`world_clear_sync`; clean-room port of `PengVIn`, GPL-3.0-or-later).
//!
//! Fixes the open 3-Mac `AV @ +0x43b750` field crash cluster:
//! 1. NOPs the premature 11-byte active-bit store at `+0xE5_0F92` (which
//!    published `pool->flags[slot]` before demand-committing the 64 KiB page
//!    and initializing `[elem+0xC38]`) and publishes it with `lock or` at
//!    `+0xE5_1040` after construction finishes.
//! 2. Hooks `call CurrentNode()` at `+0x2E1_DD38` to call
//!    `AddDependency(node13, 1)` so the world-clear DAG node (Node 18) always
//!    runs after the ambient spawner node (Node 13).

#[cfg(windows)]
use super::game::{WorldClearSyncHooks, verify_entries, verify_refs};

use super::absolute_jump;

/// Emits the replacement stub called from `+0xE5_1040` (`rcx = elem + 0xA80`,
/// `rdx = slot_index`): runs the original `mov [rcx], rdx`, then atomically
/// publishes `pool->flags[rdx] |= pool->active_mask` with `lock or`.
#[cfg(any(windows, test))]
pub(crate) fn publish_slot_stub(pool_global: usize) -> Vec<u8> {
    let mut code = Vec::with_capacity(30);
    // mov qword ptr [rcx], rdx
    code.extend_from_slice(&[0x48, 0x89, 0x11]);
    // mov rax, imm64 (pool_global)
    code.extend_from_slice(&[0x48, 0xB8]);
    code.extend_from_slice(&(pool_global as u64).to_le_bytes());
    // mov rax, qword ptr [rax]               ; pool = *pool_global
    code.extend_from_slice(&[0x48, 0x8B, 0x00]);
    // mov r8d, dword ptr [rax + 0x30]        ; active_mask = pool->active_mask
    code.extend_from_slice(&[0x44, 0x8B, 0x40, 0x30]);
    // mov rax, qword ptr [rax + 0x28]        ; flags = pool->flags
    code.extend_from_slice(&[0x48, 0x8B, 0x40, 0x28]);
    // lock or dword ptr [rax + 4*rdx], r8d   ; release-publish slot active
    code.extend_from_slice(&[0xF0, 0x44, 0x09, 0x04, 0x90]);
    // ret
    code.push(0xC3);
    code
}

/// Emits the stub called from `+0x2E1_DD38` (replacing `call CurrentNode`):
/// reads spilled Node 13 from `[caller_rsp + caller_node13_rsp_offset]`, calls
/// `AddDependency(node13, 1)`, and tail-jumps to `CurrentNode()`.
#[cfg(any(windows, test))]
pub(crate) fn dag_dependency_stub(
    caller_node13_rsp_offset: u32,
    add_dependency: usize,
    current_node: usize,
) -> Vec<u8> {
    // `call stub` pushes 8 B; `sub rsp, 0x28` restores 16-byte alignment and
    // reserves Win64 shadow space, shifting caller frame by 0x30 B.
    const FRAME_SHIFT: u32 = 8 + 0x28;
    let node13_disp = caller_node13_rsp_offset + FRAME_SHIFT;

    let mut code = Vec::with_capacity(47);
    // sub rsp, 0x28
    code.extend_from_slice(&[0x48, 0x83, 0xEC, 0x28]);
    // mov rcx, qword ptr [rsp + node13_disp]
    code.extend_from_slice(&[0x48, 0x8B, 0x8C, 0x24]);
    code.extend_from_slice(&node13_disp.to_le_bytes());
    // mov edx, 1
    code.extend_from_slice(&[0xBA, 0x01, 0x00, 0x00, 0x00]);
    // mov rax, imm64 (add_dependency)
    code.extend_from_slice(&[0x48, 0xB8]);
    code.extend_from_slice(&(add_dependency as u64).to_le_bytes());
    // call rax
    code.extend_from_slice(&[0xFF, 0xD0]);
    // add rsp, 0x28
    code.extend_from_slice(&[0x48, 0x83, 0xC4, 0x28]);
    // jmp [rip+0]; imm64 (current_node)
    code.extend_from_slice(&absolute_jump(current_node));
    code
}

#[cfg(windows)]
pub(crate) fn install(image_base: usize, mapped: &[u8], h: WorldClearSyncHooks) -> bool {
    if h.pool_global_rva + 8 > mapped.len()
        || h.add_dependency_rva >= mapped.len()
        || h.current_node_rva >= mapped.len()
        || h.alloc_premature.len != 11
    {
        tracing::warn!(
            guard = "world_clear_sync",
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
                    h.alloc_premature,
                    h.alloc_publish_call,
                    h.dag_node18_current_call,
                ],
            )
        })
        .and_then(|()| verify_refs(mapped, h.refs))
    {
        tracing::warn!(guard = "world_clear_sync", %error, "stability_guard_skipped");
        return false;
    }

    let publish_addr = image_base + h.alloc_publish_call.rva;
    let dag_addr = image_base + h.dag_node18_current_call.rva;
    let premature_addr = image_base + h.alloc_premature.rva;

    // Snapshot original bytes for clean rollback if a later patch fails.
    // SAFETY: verified mapped `.text` before any title thread runs.
    let Ok(orig_publish) = (unsafe {
        super::host::read_verified_bytes(
            publish_addr,
            h.alloc_publish_call.len,
            h.alloc_publish_call.hash,
        )
    }) else {
        return false;
    };
    // SAFETY: verified mapped `.text` before any title thread runs.
    let Ok(orig_dag) = (unsafe {
        super::host::read_verified_bytes(
            dag_addr,
            h.dag_node18_current_call.len,
            h.dag_node18_current_call.hash,
        )
    }) else {
        return false;
    };

    let publish_stub = publish_slot_stub(image_base + h.pool_global_rva);
    let dag_stub = dag_dependency_stub(
        h.caller_node13_rsp_offset,
        image_base + h.add_dependency_rva,
        image_base + h.current_node_rva,
    );

    // Place both call stubs first so a near-alloc failure never removes early
    // slot publication without deferred publication in place.
    // SAFETY: verified 5-byte `call rel32` sites before title threads start.
    if let Err(error) = unsafe {
        super::host::hook_call_stub_hashed(
            publish_addr,
            h.alloc_publish_call.len,
            h.alloc_publish_call.hash,
            &publish_stub,
        )
    } {
        tracing::warn!(guard = "world_clear_sync", step = "publish_stub", %error, "stability_guard_skipped");
        return false;
    }

    // SAFETY: verified 5-byte `call rel32` site before title threads start.
    if let Err(error) = unsafe {
        super::host::hook_call_stub_hashed(
            dag_addr,
            h.dag_node18_current_call.len,
            h.dag_node18_current_call.hash,
            &dag_stub,
        )
    } {
        // SAFETY: restoring idle verified `.text` bytes on install failure.
        let _ = unsafe { super::host::write_code_bytes(publish_addr, &orig_publish) };
        tracing::warn!(guard = "world_clear_sync", step = "dag_stub", %error, "stability_guard_skipped");
        return false;
    }

    // SAFETY: verified 11-byte premature publish before title threads start.
    if let Err(error) = unsafe {
        super::host::patch_bytes_hashed(premature_addr, h.alloc_premature.hash, &[0x90; 11])
    } {
        // SAFETY: restoring idle verified `.text` bytes on install failure.
        let _ = unsafe { super::host::write_code_bytes(dag_addr, &orig_dag) };
        // SAFETY: restoring idle verified `.text` bytes on install failure.
        let _ = unsafe { super::host::write_code_bytes(publish_addr, &orig_publish) };
        tracing::warn!(guard = "world_clear_sync", step = "nop_premature", %error, "stability_guard_skipped");
        return false;
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publish_slot_stub_encodes_store_and_lock_or() {
        let stub = publish_slot_stub(0x1_4A04_EC10);
        assert_eq!(&stub[0..3], &[0x48, 0x89, 0x11]); // mov [rcx], rdx
        assert_eq!(&stub[3..5], &[0x48, 0xB8]); // mov rax, imm64
        assert_eq!(
            u64::from_le_bytes(stub[5..13].try_into().unwrap()),
            0x1_4A04_EC10
        );
        assert_eq!(
            &stub[13..24],
            &[
                0x48, 0x8B, 0x00, // mov rax, [rax]
                0x44, 0x8B, 0x40, 0x30, // mov r8d, [rax+0x30]
                0x48, 0x8B, 0x40, 0x28, // mov rax, [rax+0x28]
            ]
        );
        assert_eq!(&stub[24..30], &[0xF0, 0x44, 0x09, 0x04, 0x90, 0xC3]);
    }

    #[test]
    fn dag_dependency_stub_encodes_spilled_node13_call_and_tail_jump() {
        let stub = dag_dependency_stub(0x50, 0x1_4190_2FD0, 0x1_412E_C1F0);
        assert_eq!(&stub[0..4], &[0x48, 0x83, 0xEC, 0x28]);
        assert_eq!(&stub[4..8], &[0x48, 0x8B, 0x8C, 0x24]);
        assert_eq!(
            u32::from_le_bytes(stub[8..12].try_into().unwrap()),
            0x50 + 0x30
        );
        assert_eq!(&stub[12..17], &[0xBA, 0x01, 0x00, 0x00, 0x00]);
        assert_eq!(&stub[17..19], &[0x48, 0xB8]);
        assert_eq!(
            u64::from_le_bytes(stub[19..27].try_into().unwrap()),
            0x1_4190_2FD0
        );
        assert_eq!(&stub[27..33], &[0xFF, 0xD0, 0x48, 0x83, 0xC4, 0x28]);
        assert_eq!(&stub[33..47], &absolute_jump(0x1_412E_C1F0));
    }

    #[cfg(windows)]
    #[test]
    fn publish_slot_stub_executes_store_and_publishes_target_slot_only() {
        #[repr(C)]
        struct SyntheticPool {
            storage: usize,
            stride: u32,
            capacity: u32,
            used: u32,
            pad14: u32,
            page_refs: usize,
            head: u64,
            flags: *mut u32,
            active_mask: u32,
        }

        let mut flags = [0x0002_0001u32, 0x0004_03BC, 0x0006_03BD, 0x0008_03BE];
        let mut pool = SyntheticPool {
            storage: 0,
            stride: 0xCB0,
            capacity: flags.len() as u32,
            used: 1,
            pad14: 0,
            page_refs: 0,
            head: 0,
            flags: flags.as_mut_ptr(),
            active_mask: 0x0001_FFFF,
        };
        let mut pool_global: *mut SyntheticPool = &mut pool;
        let stub = publish_slot_stub((&raw mut pool_global) as usize);
        let addr = super::super::host::place_near_code(publish_slot_stub as *const () as usize, &stub)
            .expect("near executable stub");
        // SAFETY: `publish_slot_stub` uses Win64 ABI `(rcx: *mut u64, rdx: u64)`.
        let run: unsafe extern "system" fn(*mut u64, u64) = unsafe { std::mem::transmute(addr) };

        let mut field_a80 = u64::MAX;
        unsafe { run(&raw mut field_a80, 1) };
        assert_eq!(field_a80, 1);
        assert_eq!(flags[0], 0x0002_0001);
        assert_eq!(flags[1], 0x0005_FFFF);
        assert_eq!(flags[2], 0x0006_03BD);
        assert_eq!(flags[3], 0x0008_03BE);
    }
}
