// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
//! Where the supported build has what [`super`] fixes: offsets, lengths and hashes, no bytes of the title but opcodes.

use super::game::*;

const BUILD_1021_WCS_ANCHORS: &[EntryCheck] = &[
    EntryCheck { name: "wcs_alloc_context", rva: 0x00e5_0f86, len: 30, hash: "e26d957457d5d496" },
    EntryCheck { name: "wcs_alloc_tail", rva: 0x00e5_1011, len: 62, hash: "54015e0579ec8062" },
    EntryCheck { name: "wcs_store_a80_fn", rva: 0x04ea_3f00, len: 4, hash: "33fe88ceb745ba11" },
    EntryCheck { name: "wcs_dag_node13_save", rva: 0x02e1_db5f, len: 10, hash: "27ec07b257b72272" },
    EntryCheck { name: "wcs_dag_node18_context", rva: 0x02e1_dcfb, len: 69, hash: "278fb772c8526ddf" },
    EntryCheck { name: "wcs_add_dependency_fn", rva: 0x0190_2fd0, len: 16, hash: "08094ad757239b26" },
    EntryCheck { name: "wcs_current_node_fn", rva: 0x012e_c1f0, len: 16, hash: "28f74659368bb0b3" },
];

const BUILD_1021_WCS_REFS: &[RefCheck] = &[
    RefCheck { name: "wcs_call_store_a80", rva: 0x00e5_1040, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x04ea_3f00 },
    RefCheck { name: "wcs_call_current_node", rva: 0x02e1_dd38, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x012e_c1f0 },
];

const BUILD_1021_TDS_ANCHORS: &[EntryCheck] = &[
    EntryCheck { name: "tds_set_immediate", rva: 0x051e_e620, len: 7, hash: "ddd9009758a21ff6" },
    EntryCheck { name: "tds_ped_ai_enter_ctx", rva: 0x0009_383f, len: 21, hash: "eada6295436e7d1f" },
    EntryCheck { name: "tds_scoped_enter_ctx", rva: 0x05ba_6ed7, len: 20, hash: "0e887c74f53bf940" },
    EntryCheck { name: "tds_scoped_leave_ctx", rva: 0x05ba_6f78, len: 12, hash: "a2a7228cb097dbb7" },
];

const BUILD_1021_TDS_REFS: &[RefCheck] = &[
    RefCheck { name: "tds_flag_store", rva: 0x051e_e620, insn_len: 6, disp_offset: 2, op: &[0x88, 0x0D], target_rva: 0x06c6_fa55 },
    RefCheck { name: "tds_refcount_xadd", rva: 0x051e_e605, insn_len: 8, disp_offset: 4, op: &[0xF0, 0x0F, 0xC1, 0x05], target_rva: 0x0712_77d8 },
    RefCheck { name: "tds_refcount_dec", rva: 0x0509_8920, insn_len: 7, disp_offset: 3, op: &[0xF0, 0xFF, 0x0D], target_rva: 0x0712_77d8 },
];

const BUILD_1021_JW_REFS: &[RefCheck] = &[
    RefCheck { name: "jw_call_dequeue_linked", rva: 0x0221_c38a, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x04d9_d9f0 },
    RefCheck { name: "jw_call_dequeue_own", rva: 0x0221_c3a0, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x04d9_d9f0 },
];

const BUILD_1021_SSG_ANCHORS: &[EntryCheck] = &[
    EntryCheck { name: "ssg_shutdown_ctx", rva: 0x029d_fb5a, len: 35, hash: "0bd4f73b81030db3" },
    EntryCheck { name: "ssg_shutdown_gc_fn", rva: 0x0404_6c20, len: 31, hash: "3bb2918320f1bfc4" },
    EntryCheck { name: "ssg_drain_async_fn", rva: 0x0067_1f60, len: 32, hash: "cbf22c508902ea08" },
    EntryCheck { name: "ssg_teardown_pools_fn", rva: 0x03e0_8e30, len: 36, hash: "68c221277ee9962b" },
    EntryCheck { name: "ssg_check_pools_fn", rva: 0x03de_0510, len: 44, hash: "e94bac5adef370fd" },
    EntryCheck { name: "ssg_pool_place", rva: 0x00ec_299c, len: 14, hash: "fd19c3585217ccee" },
    EntryCheck { name: "ssg_hold_task_slot", rva: 0x0381_a207, len: 28, hash: "23598aaf83ba2014" },
    EntryCheck { name: "ssg_hold_task_used", rva: 0x0381_a2f3, len: 70, hash: "036091db7e3a0d27" },
    EntryCheck { name: "ssg_renew_holds_call", rva: 0x03e1_abd4, len: 12, hash: "b57e7718ef695d1c" },
    EntryCheck { name: "ssg_renew_holds_free", rva: 0x03e1_ade1, len: 111, hash: "9c858b1bfed40daf" },
];

const BUILD_1021_SSG_REFS: &[RefCheck] = &[
    RefCheck { name: "ssg_call_shutdown_gc", rva: 0x029d_fb69, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x0404_6c20 },
    RefCheck { name: "ssg_call_renew_handles", rva: 0x029d_fb73, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x0404_6c40 },
    RefCheck { name: "ssg_pool_count_ref", rva: 0x03de_0516, insn_len: 6, disp_offset: 2, op: &[0x8B, 0x05], target_rva: 0x098c_16ec },
    RefCheck { name: "ssg_pools_ref", rva: 0x03de_0525, insn_len: 7, disp_offset: 3, op: &[0x48, 0x8D, 0x35], target_rva: 0x098c_16f0 },
];

const BUILD_1021_PT_REFS: &[RefCheck] = &[
    RefCheck { name: "pt_call_enters", rva: 0x02a2_e99a, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x02a2_ecf0 },
    RefCheck { name: "pt_call_leaves", rva: 0x02a2_ebee, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x02a2_ecf0 },
];

const BUILD_1021_MC_REFS: &[RefCheck] = &[
    RefCheck { name: "mc_call_clear_fn", rva: 0x0083_fc7b, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x0007_b980 },
    RefCheck { name: "mc_call_first_swap", rva: 0x0083_fb31, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x0083_fbc0 },
    RefCheck { name: "mc_call_first_tune", rva: 0x0083_fb44, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x050e_5c00 },
    RefCheck { name: "mc_call_later_swap", rva: 0x050e_5bb6, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x0083_fbc0 },
];

const BUILD_1021_MT_REFS: &[RefCheck] = &[
    RefCheck { name: "mt_call_global_index", rva: 0x0096_2d94, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x04d9_edb0 },
    RefCheck { name: "mt_call_placed", rva: 0x0096_2da3, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x0540_67b0 },
];

const BUILD_1021_AP_REFS: &[RefCheck] = &[
    RefCheck { name: "ap_publish_ready", rva: 0x00cc_138c, insn_len: 7, disp_offset: 2, op: &[0xC6, 0x05], target_rva: 0x08fc_017c },
    RefCheck { name: "ap_call_loading_draw", rva: 0x04fd_1c39, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x0012_2190 },
];

const BUILD_1021_AJP_REFS: &[RefCheck] = &[
    RefCheck { name: "ajp_release_pool_global", rva: 0x0256_fd63, insn_len: 7, disp_offset: 3, op: &[0x48, 0x8B, 0x0D], target_rva: 0x0764_a8f0 },
];

const BUILD_1021_CCD_ANCHORS: &[EntryCheck] = &[
    EntryCheck { name: "ccd_walker_loop", rva: 0x0057_3823, len: 22, hash: "7a324d151052d6a3" },
    EntryCheck { name: "ccd_walker_call", rva: 0x0057_3839, len: 21, hash: "b58ca49fc96f2062" },
    EntryCheck { name: "ccd_walker_epilogue", rva: 0x0057_386c, len: 11, hash: "3f977c1014adfb01" },
    EntryCheck { name: "ccd_head", rva: 0x002f_eb2d, len: 27, hash: "8fe3e6c25859e867" },
    EntryCheck { name: "ccd_flag_test", rva: 0x002f_eba5, len: 11, hash: "3d568c9f2e6bd896" },
    EntryCheck { name: "ccd_cont", rva: 0x002f_ebb0, len: 11, hash: "8b1b96bd33af485b" },
    EntryCheck { name: "ccd_exit_zero", rva: 0x002f_f164, len: 12, hash: "1eebdb6bb96c833b" },
    EntryCheck { name: "ccd_process_call", rva: 0x051c_34d7, len: 5, hash: "70b1698e1af639bd" },
    EntryCheck { name: "ccd_process_level_load", rva: 0x051c_34e2, len: 7, hash: "4bcc590c983ea280" },
    EntryCheck { name: "ccd_process_fault_site", rva: 0x051c_350a, len: 38, hash: "d3303097719cb64b" },
    EntryCheck { name: "ccd_process_clear_call", rva: 0x051c_3534, len: 17, hash: "ed8b90740fcb860c" },
    EntryCheck { name: "ccd_process_hit_cont", rva: 0x051c_3556, len: 13, hash: "5bd821da35ba8d66" },
    EntryCheck { name: "ccd_process_tail_table", rva: 0x051c_360d, len: 15, hash: "86644f67bc30f266" },
];

const BUILD_1021_CCD_REFS: &[RefCheck] = &[
    RefCheck { name: "ccd_head_ph_level", rva: 0x002f_eb33, insn_len: 7, disp_offset: 3, op: &[0x48, 0x8B, 0x15], target_rva: 0x0abb_f348 },
    RefCheck { name: "ccd_process_ph_level", rva: 0x051c_34e2, insn_len: 7, disp_offset: 3, op: &[0x48, 0x8B, 0x35], target_rva: 0x0abb_f348 },
    RefCheck { name: "ccd_process_call_2feac0", rva: 0x051c_34d7, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x002f_eac0 },
    RefCheck { name: "ccd_walker_call_51c3480", rva: 0x0057_3849, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x051c_3480 },
];

const BUILD_1021_SECMO_ANCHORS: &[EntryCheck] = &[
    EntryCheck { name: "sm_overlap_entry", rva: 0x04f0_14e0, len: 26, hash: "b79fe2f06b327211" },
    EntryCheck { name: "sm_overlap_cont", rva: 0x04f0_1517, len: 14, hash: "ecbd4408e1a0e2d9" },
    EntryCheck { name: "sm_rebuild_prologue", rva: 0x0509_0b80, len: 16, hash: "a7c1a235da5afd3a" },
    EntryCheck { name: "sm_realloc_colliders_epilogue", rva: 0x01fc_984d, len: 17, hash: "3a9b521f40ea3a2a" },
    EntryCheck { name: "sm_realloc_cloths_epilogue", rva: 0x01d3_db11, len: 17, hash: "a3442b14e0cb2513" },
    EntryCheck { name: "sm_preserve_chains_ctx", rva: 0x02b9_9e8b, len: 22, hash: "ae40b94f85290763" },
    EntryCheck { name: "sm_preserve_sim0_a_ctx", rva: 0x02b9_9f24, len: 22, hash: "1de25a2a3842b3c0" },
    EntryCheck { name: "sm_preserve_sim0_b_ctx", rva: 0x02b9_9fa7, len: 22, hash: "1de25a2a3842b3c0" },
    EntryCheck { name: "sm_preserve_sim0_c_ctx", rva: 0x02b9_a027, len: 22, hash: "1de25a2a3842b3c0" },
    EntryCheck { name: "sm_add_chains_ctx", rva: 0x0060_46d8, len: 19, hash: "9db67170cf451be2" },
    EntryCheck { name: "sm_add_sim0_ctx", rva: 0x0086_95bc, len: 16, hash: "a15edcdcc3dc56bc" },
    EntryCheck { name: "sm_add_cloths_ctx", rva: 0x042a_805a, len: 16, hash: "a15edcdcc3dc56bc" },
    EntryCheck { name: "sm_add_aux_ctx", rva: 0x042a_8240, len: 16, hash: "a15edcdcc3dc56bc" },
];

const BUILD_1021_SECMO_REFS: &[RefCheck] = &[
    RefCheck { name: "sm_overlap_cont_call", rva: 0x04f0_1520, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x04f0_15d0 },
];

const BUILD_1021_SKEL_ANCHORS: &[EntryCheck] = &[
    EntryCheck { name: "sk_entity_cont", rva: 0x0131_a8c2, len: 12, hash: "373d33af5ad1694e" },
    EntryCheck { name: "sk_skel_a_call", rva: 0x0131_a8dd, len: 14, hash: "dd1fe8996cb60b5b" },
    EntryCheck { name: "sk_bone_cont", rva: 0x0131_a902, len: 12, hash: "bd77ba898285576a" },
    EntryCheck { name: "sk_skel_b_call", rva: 0x0131_a927, len: 9, hash: "0bd3b3c76205220a" },
    EntryCheck { name: "sk_skel_b_cont", rva: 0x0131_a938, len: 13, hash: "4ab66eaa013af230" },
    EntryCheck { name: "sk_skip_target", rva: 0x0131_ab2a, len: 15, hash: "0cea065a75d1168d" },
];

const BUILD_1021_SKEL_REFS: &[RefCheck] = &[
    RefCheck { name: "sk_bone_lookup_call", rva: 0x0131_a8fa, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x04da_1090 },
    RefCheck { name: "sk_skel_b_call_6e840", rva: 0x0131_a940, insn_len: 5, disp_offset: 1, op: &[0xE8], target_rva: 0x0006_e840 },
];

pub const PACK: StabilityPack = StabilityPack {
        world_clear_sync: WorldClearSyncHooks {
            pool_global_rva: 0x0a04_ec10,
            add_dependency_rva: 0x0190_2fd0,
            current_node_rva: 0x012e_c1f0,
            caller_node13_rsp_offset: 0x50,
            alloc_premature: EntryCheck {
                name: "wcs_alloc_premature",
                rva: 0x00e5_0f92,
                len: 11,
                hash: "1e9dd45b8256e7fc",
            },
            alloc_publish_call: EntryCheck {
                name: "wcs_alloc_publish_call",
                rva: 0x00e5_1040,
                len: 5,
                hash: "7e681b0ad8f26e5a",
            },
            dag_node18_current_call: EntryCheck {
                name: "wcs_dag_node18_current_call",
                rva: 0x02e1_dd38,
                len: 5,
                hash: "7e54fcc5a35a0778",
            },
            anchors: BUILD_1021_WCS_ANCHORS,
            refs: BUILD_1021_WCS_REFS,
        },
        task_delete_sync: TaskDeleteSyncHooks {
            flag_rva: 0x06c6_fa55,
            refcount_rva: 0x0712_77d8,
            sim_dag_flags_offset: 0x480,
            dag_acquire: EntryCheck {
                name: "tds_dag_acquire",
                rva: 0x051e_e600,
                len: 25,
                hash: "f244d2a93abd78ad",
            },
            dag_release: EntryCheck {
                name: "tds_dag_release",
                rva: 0x0509_8920,
                len: 17,
                hash: "a5bf2316131461d9",
            },
            sim_dag_flags: EntryCheck {
                name: "tds_sim_dag_flags",
                rva: 0x020a_6230,
                len: 51,
                hash: "65f03c566b12bbab",
            },
            ped_ai_enter_jne: EntryCheck {
                name: "tds_ped_ai_enter_jne",
                rva: 0x0009_3846,
                len: 2,
                hash: "2b7a7c8a4a1da0df",
            },
            ped_ai_enter_jmp: EntryCheck {
                name: "tds_ped_ai_enter_jmp",
                rva: 0x0009_384f,
                len: 5,
                hash: "272f91f927c73f2c",
            },
            ped_ai_leave_call: EntryCheck {
                name: "tds_ped_ai_leave_call",
                rva: 0x0009_36df,
                len: 5,
                hash: "9bc6af3b2798431a",
            },
            scoped_enter_load: EntryCheck {
                name: "tds_scoped_enter_load",
                rva: 0x05ba_6ed7,
                len: 7,
                hash: "5969c2758bdc640b",
            },
            scoped_enter_call: EntryCheck {
                name: "tds_scoped_enter_call",
                rva: 0x05ba_6ee6,
                len: 5,
                hash: "295ee89a8c8f1d2d",
            },
            scoped_leave_call: EntryCheck {
                name: "tds_scoped_leave_call",
                rva: 0x05ba_6f7f,
                len: 5,
                hash: "fb03e295e9f5174f",
            },
            anchors: BUILD_1021_TDS_ANCHORS,
            refs: BUILD_1021_TDS_REFS,
        },
        job_workers: JobWorkersHooks {
            before_sleep: EntryCheck {
                name: "jw_before_sleep",
                rva: 0x0221_c381,
                len: 51,
                hash: "16221fc87f3cf918",
            },
            idle_reorder: EntryCheck {
                name: "jw_idle_reorder",
                rva: 0x0221_c381,
                len: 28,
                hash: "dcc3d9f2fd3d760b",
            },
            refs: BUILD_1021_JW_REFS,
        },
        reset_order: ResetOrderHooks {
            second_query: EntryCheck {
                name: "ro_second_query",
                rva: 0x023c_f562,
                len: 10,
                hash: "f260513c4707c296",
            },
            second_test: EntryCheck {
                name: "ro_second_test",
                rva: 0x023c_f568,
                len: 2,
                hash: "1536ecbbf291744d",
            },
        },
        script_shutdown_gc: ScriptShutdownGcHooks {
            shutdown_gc_rva: 0x0404_6c20,
            drain_async_queue_rva: 0x0067_1f60,
            renew_handles_rva: 0x0404_6c40,
            pools_rva: 0x098c_16f0,
            pool_count_rva: 0x098c_16ec,
            shutdown_gc_call: EntryCheck {
                name: "ssg_shutdown_gc_call",
                rva: 0x029d_fb69,
                len: 5,
                hash: "8453f956b1d5e4cd",
            },
            renew_handles_call: EntryCheck {
                name: "ssg_renew_handles_call",
                rva: 0x029d_fb73,
                len: 5,
                hash: "aacfe77a07232cb9",
            },
            anchors: BUILD_1021_SSG_ANCHORS,
            refs: BUILD_1021_SSG_REFS,
        },
        page_transitions: PageTransitionsHooks {
            play: EntryCheck {
                name: "pt_play",
                rva: 0x02a2_ecf0,
                len: 90,
                hash: "79384969a57f7f60",
            },
            enters: EntryCheck {
                name: "pt_enters",
                rva: 0x02a2_e99a,
                len: 5,
                hash: "1f240d2626e27762",
            },
            leaves: EntryCheck {
                name: "pt_leaves",
                rva: 0x02a2_ebee,
                len: 5,
                hash: "8e994509105db596",
            },
            widget_of: EntryCheck {
                name: "pt_widget_of",
                rva: 0x02a2_c040,
                len: 17,
                hash: "eab62cf89f95939e",
            },
            animations_of: EntryCheck {
                name: "pt_animations_of",
                rva: 0x01a3_47f0,
                len: 21,
                hash: "341c545ef597171b",
            },
            refs: BUILD_1021_PT_REFS,
        },
        job_contexts: JobContextsHooks {
            pool_size: EntryCheck {
                name: "jc_pool_size",
                rva: 0x050c_ef40,
                len: 7,
                hash: "368a83f488946965",
            },
        },
        mixer_chains: MixerChainsHooks {
            swap_rva: 0x0083_fbc0,
            tune_rva: 0x050e_5c00,
            clear: EntryCheck {
                name: "mc_clear",
                rva: 0x0083_fc69,
                len: 23,
                hash: "ebf9b12aba215a6a",
            },
            cleared: EntryCheck {
                name: "mc_cleared",
                rva: 0x0007_b99d,
                len: 7,
                hash: "9f71c4bdc4ec7477",
            },
            first_swap: EntryCheck {
                name: "mc_first_swap",
                rva: 0x0083_fb31,
                len: 5,
                hash: "f553eb04cb3ddf81",
            },
            first_tune: EntryCheck {
                name: "mc_first_tune",
                rva: 0x0083_fb44,
                len: 5,
                hash: "ede0f7bf4b4f7bc1",
            },
            later_swap: EntryCheck {
                name: "mc_later_swap",
                rva: 0x050e_5bb6,
                len: 5,
                hash: "5ddf09cb567a9c50",
            },
            refs: BUILD_1021_MC_REFS,
        },
        map_types: MapTypesHooks {
            fits_full: EntryCheck {
                name: "mt_fits_full",
                rva: 0x0096_2d70,
                len: 117,
                hash: "8773e7b74f247768",
            },
            fits_entry: EntryCheck {
                name: "mt_fits_entry",
                rva: 0x0096_2d70,
                len: 15,
                hash: "b93e87767326f609",
            },
            find: EntryCheck {
                name: "mt_find",
                rva: 0x000b_f810,
                len: 16,
                hash: "8ee5f020d41095de",
            },
            global_index_rva: 0x04d9_edb0,
            placed_rva: 0x0540_67b0,
            reserve_rva: 0x098f_14d0,
            refs: BUILD_1021_MT_REFS,
        },
        entity_components: EntityComponentsHooks {
            inactive: EntryCheck {
                name: "ec_inactive",
                rva: 0x0069_af23,
                len: 7,
                hash: "9fe903e04ce033bd",
            },
            writhe: EntryCheck {
                name: "ec_writhe",
                rva: 0x044f_41a4,
                len: 11,
                hash: "71e9a5b0401f1fc3",
            },
            inherit: EntryCheck {
                name: "ec_inherit",
                rva: 0x0008_f25b,
                len: 19,
                hash: "523e9d4dcb2dcdee",
            },
            local: EntryCheck {
                name: "ec_local",
                rva: 0x0008_f2cd,
                len: 9,
                hash: "8cf83d5cb3462fdc",
            },
        },
        at_pool_defer: AtPoolDeferHooks {
            ready_rva: 0x08fc_017c,
            loading_draw_target_rva: 0x0012_2190,
            publish: EntryCheck {
                name: "ap_publish",
                rva: 0x00cc_138c,
                len: 7,
                hash: "4e5789288dc162be",
            },
            loading_draw: EntryCheck {
                name: "ap_loading_draw",
                rva: 0x04fd_1c39,
                len: 5,
                hash: "19eca02c6f137de0",
            },
            refs: BUILD_1021_AP_REFS,
        },
        async_job_pool: AsyncJobPoolHooks {
            pool_global_rva: 0x0764_a8f0,
            track_alloc_rva: 0x0004_c030,
            track_free_rva: 0x0018_9080,
            alloc_cont_rva: 0x0005_4a45,
            release_cont_rva: 0x0256_fdf5,
            empty_check: EntryCheck {
                name: "ajp_empty_check",
                rva: 0x0005_4907,
                len: 12,
                hash: "9833cd7a6c944bb4",
            },
            alloc_slow: EntryCheck {
                name: "ajp_alloc_slow",
                rva: 0x0005_4982,
                len: 195,
                hash: "ff1b52994df433e9",
            },
            release_pool: EntryCheck {
                name: "ajp_release_pool",
                rva: 0x0256_fd63,
                len: 146,
                hash: "182594ffac7fac10",
            },
            track_alloc: EntryCheck {
                name: "ajp_track_alloc",
                rva: 0x0004_c030,
                len: 8,
                hash: "d71caba9b4846a9f",
            },
            track_free: EntryCheck {
                name: "ajp_track_free",
                rva: 0x0018_9080,
                len: 8,
                hash: "d71caba9b4846a9f",
            },
            refs: BUILD_1021_AJP_REFS,
        },
        ccd_pair_lookup: CcdPairLookupHooks {
            ph_level_rva: 0x0abb_f348,
            walker_advance: EntryCheck {
                name: "ccd_walker_advance",
                rva: 0x0057_381c,
                len: 7,
                hash: "2be4fc267dc5e2e4",
            },
            walker_call_rva: 0x0057_3839,
            walker_epilogue_rva: 0x0057_386c,
            ccd_lookup_1: EntryCheck {
                name: "ccd_lookup_1",
                rva: 0x002f_eb48,
                len: 6,
                hash: "4765ae16c41c06d5",
            },
            ccd_cont_rva: 0x002f_ebb0,
            ccd_exit_zero_rva: 0x002f_f164,
            process_lookup: EntryCheck {
                name: "ccd_process_lookup",
                rva: 0x051c_34dc,
                len: 6,
                hash: "cef207aff45f011a",
            },
            process_clear_call_rva: 0x051c_3534,
            process_epilogue_rva: 0x051c_3539,
            process_hit_cont_rva: 0x051c_3556,
            process_tail_idx: EntryCheck {
                name: "ccd_process_tail_idx",
                rva: 0x051c_3608,
                len: 5,
                hash: "256bd142175ea9aa",
            },
            process_tail_table_rva: 0x051c_360d,
            anchors: BUILD_1021_CCD_ANCHORS,
            refs: BUILD_1021_CCD_REFS,
        },
        leg_ik_bound: LegIkBoundHooks {
            async_pelvis_check: EntryCheck {
                name: "lik_async_pelvis_check",
                rva: 0x0202_15c5,
                len: 11,
                hash: "2e9e7fab325c0d98",
            },
            async_pelvis_fallback_rva: 0x0202_16dd,
            async_pelvis_deref: EntryCheck {
                name: "lik_async_pelvis_deref",
                rva: 0x0202_1659,
                len: 17,
                hash: "54812a51ddef05f5",
            },
            async_foot_check: EntryCheck {
                name: "lik_async_foot_check",
                rva: 0x0340_a363,
                len: 7,
                hash: "411aa0b09a4cbe5c",
            },
            async_foot_fallback_rva: 0x0340_a386,
            async_foot_deref: EntryCheck {
                name: "lik_async_foot_deref",
                rva: 0x0340_a482,
                len: 12,
                hash: "e84378825ec37211",
            },
            sync_pelvis_check: EntryCheck {
                name: "lik_sync_pelvis_check",
                rva: 0x000d_6243,
                len: 7,
                hash: "2928e139875431d9",
            },
            sync_pelvis_fallback_rva: 0x000d_6262,
            sync_pelvis_deref: EntryCheck {
                name: "lik_sync_pelvis_deref",
                rva: 0x000d_644c,
                len: 17,
                hash: "7a3ec6a75b50f0c1",
            },
            sync_foot_check: EntryCheck {
                name: "lik_sync_foot_check",
                rva: 0x000d_16ff,
                len: 7,
                hash: "69233b2c68a4963a",
            },
            sync_foot_fallback_rva: 0x000d_171f,
            sync_foot_deref: EntryCheck {
                name: "lik_sync_foot_deref",
                rva: 0x000d_181c,
                len: 12,
                hash: "0c24cf12f456ac9a",
            },
            root_helper_check: EntryCheck {
                name: "lik_root_helper_check",
                rva: 0x000c_aa2a,
                len: 10,
                hash: "4499e869062fb793",
            },
            root_helper_fallback_rva: 0x000c_aa93,
            root_helper_deref: EntryCheck {
                name: "lik_root_helper_deref",
                rva: 0x000c_aa76,
                len: 27,
                hash: "e246aee994eaa24f",
            },
            contact_z_deref: EntryCheck {
                name: "lik_contact_z_deref",
                rva: 0x0202_6fd2,
                len: 17,
                hash: "c69f4f0b83642b3c",
            },
            contact_z_insert: EntryCheck {
                name: "lik_contact_z_insert",
                rva: 0x0202_6fe3,
                len: 6,
                hash: "a38ce6f8387ca7b2",
            },
            contact_z_skip_rva: 0x0202_6fe9,
        },
        secmo_colliders: SecmoCollidersHooks {
            overlap_load: EntryCheck {
                name: "sm_overlap_load",
                rva: 0x04f0_1507,
                len: 16,
                hash: "e278e9998b6cf625",
            },
            overlap_cont_rva: 0x04f0_1517,
            rebuild_prologue_rva: 0x0509_0b80,
            realloc_colliders_write: EntryCheck {
                name: "sm_realloc_colliders_write",
                rva: 0x01fc_9847,
                len: 6,
                hash: "c9f319fa4829e961",
            },
            realloc_colliders_epilogue_rva: 0x01fc_984d,
            realloc_cloths_write: EntryCheck {
                name: "sm_realloc_cloths_write",
                rva: 0x01d3_db0b,
                len: 6,
                hash: "a0320021bfcc54b0",
            },
            realloc_cloths_epilogue_rva: 0x01d3_db11,
            preserve_patches: [
                EntryCheck {
                    name: "sm_preserve_chains_patch",
                    rva: 0x02b9_9e99,
                    len: 8,
                    hash: "9695e8beea99f633",
                },
                EntryCheck {
                    name: "sm_preserve_sim0_a_patch",
                    rva: 0x02b9_9f32,
                    len: 8,
                    hash: "9695e8beea99f633",
                },
                EntryCheck {
                    name: "sm_preserve_sim0_b_patch",
                    rva: 0x02b9_9fb5,
                    len: 8,
                    hash: "9695e8beea99f633",
                },
                EntryCheck {
                    name: "sm_preserve_sim0_c_patch",
                    rva: 0x02b9_a035,
                    len: 8,
                    hash: "9695e8beea99f633",
                },
            ],
            add_skips: [
                EntryCheck {
                    name: "sm_add_chains_skip",
                    rva: 0x0060_46e2,
                    len: 2,
                    hash: "a34180faf13efb5b",
                },
                EntryCheck {
                    name: "sm_add_sim0_skip",
                    rva: 0x0086_95c3,
                    len: 2,
                    hash: "a34180faf13efb5b",
                },
                EntryCheck {
                    name: "sm_add_cloths_skip",
                    rva: 0x042a_8061,
                    len: 2,
                    hash: "a34180faf13efb5b",
                },
                EntryCheck {
                    name: "sm_add_aux_skip",
                    rva: 0x042a_8247,
                    len: 2,
                    hash: "a34180faf13efb5b",
                },
            ],
            anchors: BUILD_1021_SECMO_ANCHORS,
            refs: BUILD_1021_SECMO_REFS,
        },
        skeleton_bone_lookup: SkeletonBoneLookupHooks {
            entity_guard: EntryCheck {
                name: "sk_entity_guard",
                rva: 0x0131_a8b8,
                len: 10,
                hash: "208dd25df8ffe819",
            },
            entity_cont_rva: 0x0131_a8c2,
            bone_lookup: EntryCheck {
                name: "sk_bone_lookup",
                rva: 0x0131_a8eb,
                len: 23,
                hash: "ea3618280aec8be6",
            },
            bone_cont_rva: 0x0131_a902,
            skel_b_guard: EntryCheck {
                name: "sk_skel_b_guard",
                rva: 0x0131_a930,
                len: 8,
                hash: "c290f07732c76dc9",
            },
            skel_b_cont_rva: 0x0131_a938,
            skip_target_rva: 0x0131_ab2a,
            anchors: BUILD_1021_SKEL_ANCHORS,
            refs: BUILD_1021_SKEL_REFS,
        },
};
