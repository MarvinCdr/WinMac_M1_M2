// Adapted, December 2026, from Florida Driving Sim (GPL-3.0-or-later, see NOTICE).
//! Where Online hooks the title's script runtime. Build 1.0.2.1 only: every place is checked by a hash of its bytes.

/// A function known by the first 16 hex digits of the BLAKE3 of its first `len` bytes.
#[derive(Clone, Copy, Debug)]
pub struct EntryCheck {
    pub name: &'static str,
    pub rva: usize,
    pub len: usize,
    pub hash: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct ScriptHooks {
    /// `scr_thread_update_all(collection)`: runs every script thread once per frame.
    pub update_all: EntryCheck,
    /// `mode_content_find(count, entries, hash)`: looks up a game mode's content entry.
    pub content_find: EntryCheck,
    /// `START_NEW_SCRIPT_WITH_NAME_HASH` handler: filters script starts.
    pub start_script: EntryCheck,
    /// Static TLS offsets for the current script run context holder and memory arena.
    pub holder_at: usize,
    pub tls_arena_at: usize,
    /// Global script thread table slot count (`u32`) and table pointer (`usize`).
    pub thread_count_rva: usize,
    pub thread_table_rva: usize,
    /// Per-thread field offsets (`state` byte, `killed` state value, `id`, `arena_id`,
    /// `program`, and owned run `context`).
    pub thread_state_at: usize,
    pub killed: u8,
    pub thread_id_at: usize,
    pub thread_arena_id_at: usize,
    pub thread_program_at: usize,
    pub thread_context_at: usize,
    /// Vtable slot and `return true` stub identifying threads allowed to own entities.
    pub may_own_slot: usize,
    pub returns_true_rva: usize,
    pub creating_arena: u32,
    /// Recursive locks held by native handlers and their leave function.
    pub native_lock_rva: usize,
    pub script_thread_map_lock_rva: usize,
    pub native_unlock_rva: usize,
    /// Script memory arena lifecycle routines (`enter`, `begin`, `end`, `leave`).
    pub arena_enter_rva: usize,
    pub arena_begin_rva: usize,
    pub arena_end_rva: usize,
    pub arena_leave_rva: usize,
    /// Known harmless weak-ref read fault RVA inside `TASK_*` ped-task assignment.
    pub recoverable_task_fault_rva: usize,
}

pub const BUILD_1_0_2_1: ScriptHooks = ScriptHooks {
    update_all: EntryCheck {
        name: "scr_thread_update_all",
        rva: 0x04f6_77a0,
        len: 6,
        hash: "cb9ca5f504cb8916",
    },
    content_find: EntryCheck {
        name: "mode_content_find",
        rva: 0x0060_4f30,
        len: 6,
        hash: "d19aeda11887a5bf",
    },
    start_script: EntryCheck {
        name: "start_script_with_name_hash",
        rva: 0x03dd_f420,
        len: 12,
        hash: "c99d205f4a9c1f1f",
    },
    holder_at: 0x1478,
    tls_arena_at: 0x1470,
    thread_count_rva: 0x098c_1840,
    thread_table_rva: 0x098c_1848,
    thread_state_at: 0x344,
    killed: 7,
    thread_id_at: 0x348,
    thread_arena_id_at: 0x378,
    thread_program_at: 0x380,
    thread_context_at: 0x388,
    may_own_slot: 0x58,
    returns_true_rva: 0x4870,
    creating_arena: 2,
    native_lock_rva: 0x0aad_44e0,
    script_thread_map_lock_rva: 0x098c_1878,
    native_unlock_rva: 0x04d9_dab0,
    arena_enter_rva: 0x0064_4b10,
    arena_begin_rva: 0x0064_4ef0,
    arena_end_rva: 0x0064_5130,
    arena_leave_rva: 0x0064_4920,
    recoverable_task_fault_rva: 0x013b_42cf,
};
