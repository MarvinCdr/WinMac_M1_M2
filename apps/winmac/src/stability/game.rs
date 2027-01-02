// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
//! The places of the title that the fixes beside this file need, as Florida Driving Sim describes them, and their check.

/// Verified function entry bytes checked by BLAKE3 [`short_hash`] before
/// hooking or calling a title routine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryCheck {
    pub name: &'static str,
    pub rva: usize,
    pub len: usize,
    /// First 16 hex digits of the BLAKE3 of the expected bytes at `rva..rva + len`.
    pub hash: &'static str,
}

/// Verified RIP-relative reference in title code: confirms the instruction at
/// `rva` begins with opcode prefix `op` and its 32-bit displacement at
/// `disp_offset` resolves to `target_rva`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefCheck {
    pub name: &'static str,
    pub rva: usize,
    pub insn_len: usize,
    pub disp_offset: usize,
    pub op: &'static [u8],
    pub target_rva: usize,
}

/// Build-keyed deferred ambient-pool publication & missing simulation DAG edge
/// (`world_clear_sync`, fixes `AV @ +0x43b750`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldClearSyncHooks {
    pub pool_global_rva: usize,
    pub add_dependency_rva: usize,
    pub current_node_rva: usize,
    pub caller_node13_rsp_offset: u32,
    pub alloc_premature: EntryCheck,
    pub alloc_publish_call: EntryCheck,
    pub dag_node18_current_call: EntryCheck,
    pub anchors: &'static [EntryCheck],
    pub refs: &'static [RefCheck],
}

/// Build-keyed unified `g_bAllowImmediateTaskDelete` gate across all 4 writers
/// (`task_delete_sync`, fixes `BP @ +0x3bf4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskDeleteSyncHooks {
    pub flag_rva: usize,
    pub refcount_rva: usize,
    pub sim_dag_flags_offset: usize,
    pub dag_acquire: EntryCheck,
    pub dag_release: EntryCheck,
    pub sim_dag_flags: EntryCheck,
    pub ped_ai_enter_jne: EntryCheck,
    pub ped_ai_enter_jmp: EntryCheck,
    pub ped_ai_leave_call: EntryCheck,
    pub scoped_enter_load: EntryCheck,
    pub scoped_enter_call: EntryCheck,
    pub scoped_leave_call: EntryCheck,
    pub anchors: &'static [EntryCheck],
    pub refs: &'static [RefCheck],
}

/// Build-keyed job-worker lost-wakeup reorder (`job_workers`, `+0x221_C381`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobWorkersHooks {
    pub before_sleep: EntryCheck,
    pub idle_reorder: EntryCheck,
    pub refs: &'static [RefCheck],
}

/// Build-keyed graphics-reset ordering guard (`apply_reset_order`, `+0x23CF_562`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResetOrderHooks {
    pub second_query: EntryCheck,
    pub second_test: EntryCheck,
}

/// Build-keyed session-shutdown async script callback & multi-pass GC drain
/// (`script_shutdown_gc`, prevents `int3 @ +0x3DD_E8AD`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptShutdownGcHooks {
    pub shutdown_gc_rva: usize,
    pub drain_async_queue_rva: usize,
    pub renew_handles_rva: usize,
    pub pools_rva: usize,
    pub pool_count_rva: usize,
    pub shutdown_gc_call: EntryCheck,
    pub renew_handles_call: EntryCheck,
    pub anchors: &'static [EntryCheck],
    pub refs: &'static [RefCheck],
}

/// Build-keyed UI page-transition stale animation-manager guard (`page_transitions`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageTransitionsHooks {
    pub play: EntryCheck,
    pub enters: EntryCheck,
    pub leaves: EntryCheck,
    pub widget_of: EntryCheck,
    pub animations_of: EntryCheck,
    pub refs: &'static [RefCheck],
}

/// Build-keyed pool-size expansion (`JOB_CONTEXTS`/`INTERIORS`/`ASYNC_JOBS`),
/// redundant `LOAD_JOB` fast-return, and lock-free `fwPool` pending-bit check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JobContextsHooks {
    pub pool_size: EntryCheck,
}

/// Build-keyed atomic audio-chain clear counter (`mixer/chains`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MixerChainsHooks {
    pub swap_rva: usize,
    pub tune_rva: usize,
    pub clear: EntryCheck,
    pub cleared: EntryCheck,
    pub first_swap: EntryCheck,
    pub first_tune: EntryCheck,
    pub later_swap: EntryCheck,
    pub refs: &'static [RefCheck],
}

/// Build-keyed map-types reserve overflow guard (`map_types`, `+0x96_2D70`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapTypesHooks {
    pub fits_full: EntryCheck,
    pub fits_entry: EntryCheck,
    pub find: EntryCheck,
    pub global_index_rva: usize,
    pub placed_rva: usize,
    pub reserve_rva: usize,
    pub refs: &'static [RefCheck],
}

/// Build-keyed entity component null guards (`entity_components`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityComponentsHooks {
    pub inactive: EntryCheck,
    pub writhe: EntryCheck,
    pub inherit: EntryCheck,
    pub local: EntryCheck,
}

/// Build-keyed render-pool loading-draw readiness defer (`at_pool`, `+0x4FD_1C39`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtPoolDeferHooks {
    pub ready_rva: usize,
    pub loading_draw_target_rva: usize,
    pub publish: EntryCheck,
    pub loading_draw: EntryCheck,
    pub refs: &'static [RefCheck],
}

/// Build-keyed overflow slab fallback for the lock-free async job pool
/// (`async_job_pool`, prevents `int3 @ +0x54_A19`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AsyncJobPoolHooks {
    pub pool_global_rva: usize,
    pub track_alloc_rva: usize,
    pub track_free_rva: usize,
    pub alloc_cont_rva: usize,
    pub release_cont_rva: usize,
    pub empty_check: EntryCheck,
    pub alloc_slow: EntryCheck,
    pub release_pool: EntryCheck,
    pub track_alloc: EntryCheck,
    pub track_free: EntryCheck,
    pub refs: &'static [RefCheck],
}

/// Build-keyed bounds, generation, null, and sentinel guards for the physics
/// CCD pair-list worker pass (`ccd_pair_lookup`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcdPairLookupHooks {
    pub ph_level_rva: usize,
    pub walker_advance: EntryCheck,
    pub walker_call_rva: usize,
    pub walker_epilogue_rva: usize,
    pub ccd_lookup_1: EntryCheck,
    pub ccd_cont_rva: usize,
    pub ccd_exit_zero_rva: usize,
    pub process_lookup: EntryCheck,
    pub process_clear_call_rva: usize,
    pub process_epilogue_rva: usize,
    pub process_hit_cont_rva: usize,
    pub process_tail_idx: EntryCheck,
    pub process_tail_table_rva: usize,
    pub anchors: &'static [EntryCheck],
    pub refs: &'static [RefCheck],
}

/// Build-keyed null physics-bound guards across all 6 Leg/Foot IK solver
/// functions (`leg_ik_bound`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegIkBoundHooks {
    pub async_pelvis_check: EntryCheck,
    pub async_pelvis_fallback_rva: usize,
    pub async_pelvis_deref: EntryCheck,
    pub async_foot_check: EntryCheck,
    pub async_foot_fallback_rva: usize,
    pub async_foot_deref: EntryCheck,
    pub sync_pelvis_check: EntryCheck,
    pub sync_pelvis_fallback_rva: usize,
    pub sync_pelvis_deref: EntryCheck,
    pub sync_foot_check: EntryCheck,
    pub sync_foot_fallback_rva: usize,
    pub sync_foot_deref: EntryCheck,
    pub root_helper_check: EntryCheck,
    pub root_helper_fallback_rva: usize,
    pub root_helper_deref: EntryCheck,
    pub contact_z_deref: EntryCheck,
    pub contact_z_insert: EntryCheck,
    pub contact_z_skip_rva: usize,
}

/// Build-keyed Swiss-table dirty-rebuild & invalidation fixes for
/// `CAnimDirectorComponentSecMo` collider overlap (`secmo_colliders`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SecmoCollidersHooks {
    pub overlap_load: EntryCheck,
    pub overlap_cont_rva: usize,
    pub rebuild_prologue_rva: usize,
    pub realloc_colliders_write: EntryCheck,
    pub realloc_colliders_epilogue_rva: usize,
    pub realloc_cloths_write: EntryCheck,
    pub realloc_cloths_epilogue_rva: usize,
    pub preserve_patches: [EntryCheck; 4],
    pub add_skips: [EntryCheck; 4],
    pub anchors: &'static [EntryCheck],
    pub refs: &'static [RefCheck],
}

/// Build-keyed bounds and null guards for attachment break-transfer skeleton
/// bone lookup (`skeleton_bone_lookup`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkeletonBoneLookupHooks {
    pub entity_guard: EntryCheck,
    pub entity_cont_rva: usize,
    pub bone_lookup: EntryCheck,
    pub bone_cont_rva: usize,
    pub skel_b_guard: EntryCheck,
    pub skel_b_cont_rva: usize,
    pub skip_target_rva: usize,
    pub anchors: &'static [EntryCheck],
    pub refs: &'static [RefCheck],
}

/// Build-keyed retail crash & deadlock fix pack (Waves 1 & 2; gated by `WINMAC_STABILITY`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StabilityPack {
    pub world_clear_sync: WorldClearSyncHooks,
    pub task_delete_sync: TaskDeleteSyncHooks,
    pub job_workers: JobWorkersHooks,
    pub reset_order: ResetOrderHooks,
    pub script_shutdown_gc: ScriptShutdownGcHooks,
    pub page_transitions: PageTransitionsHooks,
    pub job_contexts: JobContextsHooks,
    pub mixer_chains: MixerChainsHooks,
    pub map_types: MapTypesHooks,
    pub entity_components: EntityComponentsHooks,
    pub at_pool_defer: AtPoolDeferHooks,
    // Wave 2
    pub async_job_pool: AsyncJobPoolHooks,
    pub ccd_pair_lookup: CcdPairLookupHooks,
    pub leg_ik_bound: LegIkBoundHooks,
    pub secmo_colliders: SecmoCollidersHooks,
    pub skeleton_bone_lookup: SkeletonBoneLookupHooks,
}

/// Verifies every [`EntryCheck`] against a mapped image slice.
pub fn verify_entries(image: &[u8], checks: &[EntryCheck]) -> Result<(), String> {
    for check in checks {
        let Some(end) = check.rva.checked_add(check.len) else {
            return Err(format!("{} at title+{:#x} overflows", check.name, check.rva));
        };
        let Some(bytes) = image.get(check.rva..end) else {
            return Err(format!(
                "{} at title+{:#x} is outside the mapped image",
                check.name, check.rva
            ));
        };
        let actual = blake3::hash(bytes).to_hex()[..16].to_owned();
        if !actual.eq_ignore_ascii_case(check.hash) {
            return Err(format!(
                "{} at title+{:#x} hashed to {actual}, expected {}",
                check.name,
                check.rva,
                check.hash.to_ascii_lowercase()
            ));
        }
    }
    Ok(())
}

/// Verifies every RIP-relative [`RefCheck`] against a mapped image slice.
pub fn verify_refs(image: &[u8], refs: &[RefCheck]) -> Result<(), String> {
    for check in refs {
        let Some(end) = check.rva.checked_add(check.insn_len) else {
            return Err(format!(
                "{} at title+{:#x} overflows",
                check.name, check.rva
            ));
        };
        let Some(bytes) = image.get(check.rva..end) else {
            return Err(format!(
                "{} at title+{:#x} is outside the mapped image",
                check.name, check.rva
            ));
        };
        if check.disp_offset + 4 > check.insn_len || !bytes.starts_with(check.op) {
            return Err(format!(
                "{} at title+{:#x} has unexpected opcode",
                check.name, check.rva
            ));
        }
        let disp = i32::from_le_bytes([
            bytes[check.disp_offset],
            bytes[check.disp_offset + 1],
            bytes[check.disp_offset + 2],
            bytes[check.disp_offset + 3],
        ]);
        let resolved = (check.rva as i64 + check.insn_len as i64 + i64::from(disp)) as usize;
        if resolved != check.target_rva {
            return Err(format!(
                "{} at title+{:#x} targets title+{resolved:#x}, expected title+{:#x}",
                check.name, check.rva, check.target_rva
            ));
        }
    }
    Ok(())
}
