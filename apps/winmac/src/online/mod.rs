// Adapted, December 2026, from Florida Driving Sim (GPL-3.0-or-later, see NOTICE).
//! Clean-room Mod API v4 host runtime (`FasterMP` / `larp_mod_api` v4, Task 155).
//!
//! Supplies the exact C ABI v4 table (`VERSION = 4`, 184 bytes) to plugins
//! exporting `larp_mod_main(const Api*)` on verified build `1.0.2.1`:
//! - Hooks `scr_thread_update_all`, `mode_content_find`, and
//!   `START_NEW_SCRIPT_WITH_NAME_HASH` via BLAKE3-verified `EntryCheck`s;
//! - Discovers all title native handlers dynamically from the mapped PE
//!   exception table (`.pdata`);
//! - Routes `capture_input` / `want_text` / `typed` through `winmac_hle::mod_input`
//!   and `winmac_gpu::web_stage`;
//! - Rasterizes `show_panel` / `notify` straight into Task 156's Direct-Metal
//!   RGBA8 overlay (`panel_render`) with zero DXGI or WebView2 dependency.

#[cfg(windows)]
mod hooks;
pub mod nui;
pub mod panel_render;

use std::ffi::{c_char, c_void};

#[cfg(windows)]
use std::cell::{Cell, RefCell, UnsafeCell};
#[cfg(windows)]
use std::collections::{BTreeSet, HashMap};
#[cfg(windows)]
use std::ffi::{CStr, CString};
#[cfg(windows)]
use std::path::Path;
#[cfg(windows)]
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
#[cfg(windows)]
use std::sync::{Mutex, OnceLock};
#[cfg(windows)]
use std::time::{Duration, Instant};

#[cfg(windows)]
use hooks::ScriptHooks;

use panel_render::{Band, Panel, Row, Span, Tone};
#[cfg(windows)]
use panel_render::SurfaceKind;

/// Mod API ABI version implemented by this host.
pub const API_VERSION: u32 = 4;

/// Game-mode content table hashes (`Story000` -> bare content override).
#[cfg(windows)]
const GAME_MODE_STORY000: u32 = 0x5B5E_EFFE;
#[cfg(windows)]
const GAME_MODE_BARE: u32 = 0xFF2E_93E0;

/// Waypoint natives that must execute without a synthetic script run context so
/// event dispatch queues instead of invoking a script callback on our frame stack.
const OUTSIDE_A_RUN_NATIVES: &[u64] = &[
    0x43D5_F41A_ED04_7FF0, // _SET_NEW_WAYPOINT_AT_COORD
    0xFDF2_CBC6_0573_BE17, // SET_WAYPOINT_OFF
];

#[cfg(windows)]
const RECOVERABLE_MAX: u32 = 2000;
#[cfg(windows)]
const RECOVERED_LOG_FIRST: u32 = 20;
#[cfg(windows)]
const RECOVERED_LOG_EVERY: u32 = 100;

/// Per-frame tick or unload callback.
pub type TickFn = extern "C" fn(user: *mut c_void);
/// Named console/control command callback.
pub type CommandFn = extern "C" fn(args: *const c_char, user: *mut c_void);
/// Script-start filter callback (`false` denies starting the script).
pub type ScriptStartFn = extern "C" fn(name_hash: u32, user: *mut c_void) -> bool;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawSpan {
    pub text: *const c_char,
    pub column: u16,
    pub tone: u8,
    pub rgb: [u8; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct RawRow {
    pub spans: *const RawSpan,
    pub span_count: u32,
    pub band: u8,
    pub rgb: [u8; 3],
    pub value: u16,
    pub thick: u8,
    pub reserved: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RawPad {
    pub connected: u32,
    pub buttons: u32,
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub left_x: f32,
    pub left_y: f32,
    pub right_x: f32,
    pub right_y: f32,
}

/// Complete C ABI v4 table passed to `larp_mod_main(const Api*)`.
#[repr(C)]
pub struct Api {
    pub size: u32,
    pub version: u32,
    pub log: extern "C" fn(module: *const c_char, text: *const c_char),
    pub on_tick: extern "C" fn(tick: TickFn, user: *mut c_void),
    pub invoke:
        extern "C" fn(hash: u64, args: *const u64, count: u32, result: *mut u64) -> bool,
    pub key_pressed: extern "C" fn(virtual_key: u32) -> bool,
    pub key_down: extern "C" fn(virtual_key: u32) -> bool,
    pub native_exists: extern "C" fn(hash: u64) -> bool,
    pub tick_count: extern "C" fn() -> u64,
    // Version 2
    pub on_command: extern "C" fn(name: *const c_char, command: CommandFn, user: *mut c_void),
    pub reply: extern "C" fn(text: *const c_char),
    pub show_panel:
        extern "C" fn(surface: u32, columns: u16, rows: *const RawRow, row_count: u32) -> bool,
    pub hide_panel: extern "C" fn(surface: u32),
    pub notify: extern "C" fn(text: *const c_char, ms: u32),
    pub capture_input: extern "C" fn(on: bool),
    pub pad: extern "C" fn(out: *mut RawPad) -> bool,
    pub pad_pressed: extern "C" fn(buttons: u32) -> bool,
    pub data_dir: extern "C" fn() -> *const c_char,
    pub on_unload: extern "C" fn(unload: TickFn, user: *mut c_void),
    pub seconds: extern "C" fn() -> f64,
    // Version 3
    pub on_script_start: extern "C" fn(filter: ScriptStartFn, user: *mut c_void),
    pub bare_content: extern "C" fn(on: bool),
    // Version 4
    pub want_text: extern "C" fn(on: bool),
    pub typed: extern "C" fn(out: *mut u32, max: u32) -> u32,
}

const _: () = {
    assert!(size_of::<RawSpan>() == 16);
    assert!(size_of::<RawRow>() == 24);
    assert!(size_of::<RawPad>() == 32);
    assert!(size_of::<Api>() == 184);
};

/// Signals to FasterMP (`map_icons`, `map_objects`) that this host never
/// force-unloads DLLs mid-session while game-owned references remain live.
#[unsafe(no_mangle)]
pub extern "C" fn larp_host_deferred_unload_v1() {}

/// Scans an x86-64 function prefix (`code`, mapped at `at`) for the RAGE
/// native stub pattern (`cmp dword [rcx+0x10], 0` -> `js` -> `mov r64, imm64`)
/// and returns its 64-bit native hash if present.
pub fn stub_hash_in_slice(image: &[u8], begin_rva: usize, end_rva: usize) -> Option<u64> {
    if end_rva <= begin_rva || end_rva > image.len() {
        return None;
    }
    let code = &image[begin_rva..end_rva.min(begin_rva + 64)];
    let cmp = code.windows(4).position(|w| w == [0x83, 0x79, 0x10, 0x00])?;
    let after = cmp + 4;
    let target_rva = (after..(after + 16).min(code.len())).find_map(|i| match code.get(i..)? {
        [0x78, disp, ..] => {
            usize::try_from(begin_rva as i64 + i as i64 + 2 + i64::from(*disp as i8)).ok()
        }
        [0x0F, 0x88, a, b, c, d, ..] => {
            let rel = i32::from_le_bytes([*a, *b, *c, *d]);
            usize::try_from(begin_rva as i64 + i as i64 + 6 + i64::from(rel)).ok()
        }
        _ => None,
    })?;
    let tail_end = target_rva.checked_add(26)?.min(image.len());
    let tail = image.get(target_rva..tail_end)?;
    (0..tail.len().saturating_sub(9).min(16)).find_map(|i| match tail.get(i..i + 10)? {
        [0x48, 0xB8..=0xBF, rest @ ..] => Some(u64::from_le_bytes(rest.try_into().ok()?)),
        _ => None,
    })
}

/// Discovers `native_hash -> handler_rva` by walking the PE `.pdata` exception
/// directory inside a mapped image slice.
pub fn find_native_rvas_in_image(image: &[u8]) -> Result<Vec<(u64, usize)>, &'static str> {
    let u16_at = |o: usize| -> Option<usize> {
        let b = image.get(o..o + 2)?;
        Some(usize::from(u16::from_le_bytes([b[0], b[1]])))
    };
    let u32_at = |o: usize| -> Option<usize> {
        let b = image.get(o..o + 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    };
    if image.get(0..2) != Some(b"MZ") {
        return Err("missing_mz_header");
    }
    let pe = u32_at(0x3C).ok_or("missing_pe_offset")?;
    if image.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err("missing_pe_signature");
    }
    let opt = pe + 24;
    if u16_at(opt) != Some(0x20B) {
        return Err("not_pe32_plus");
    }
    // OptionalHeader64 DataDirectory[3] = IMAGE_DIRECTORY_ENTRY_EXCEPTION (.pdata).
    let exc_rva = u32_at(opt + 112 + 3 * 8).ok_or("missing_exception_dir")?;
    let exc_size = u32_at(opt + 112 + 3 * 8 + 4).ok_or("missing_exception_size")?;
    if exc_rva == 0 || exc_size < 12 || exc_rva.saturating_add(exc_size) > image.len() {
        return Err("invalid_exception_dir");
    }
    let mut found = Vec::with_capacity(4096);
    for i in 0..(exc_size / 12) {
        let entry = exc_rva + i * 12;
        let (Some(begin), Some(end)) = (u32_at(entry), u32_at(entry + 4)) else {
            break;
        };
        if let Some(hash) = stub_hash_in_slice(image, begin, end) {
            found.push((hash, begin));
        }
    }
    if found.is_empty() {
        return Err("no_native_stubs_found");
    }
    Ok(found)
}

/// Converts raw Mod API v4 panel rows into an owned [`Panel`].
///
/// # Safety
/// `rows` must point to `count` valid [`RawRow`] entries whose `spans` pointers
/// and UTF-8 NUL-terminated strings uphold the Mod API v4 ABI.
pub unsafe fn parse_raw_panel(columns: u16, rows: *const RawRow, count: u32) -> Option<Panel> {
    if !(4..=120).contains(&columns) || count > 64 || (count > 0 && rows.is_null()) {
        return None;
    }
    let slice: &[RawRow] = if count == 0 {
        &[]
    } else {
        // SAFETY: caller contract.
        unsafe { std::slice::from_raw_parts(rows, count as usize) }
    };
    let mut out = Vec::with_capacity(slice.len());
    for r in slice {
        if r.span_count > 16 || (r.span_count > 0 && r.spans.is_null()) {
            return None;
        }
        let raw_spans: &[RawSpan] = if r.span_count == 0 {
            &[]
        } else {
            // SAFETY: caller contract.
            unsafe { std::slice::from_raw_parts(r.spans, r.span_count as usize) }
        };
        let spans = raw_spans
            .iter()
            .map(|s| {
                let text = if s.text.is_null() {
                    String::new()
                } else {
                    // SAFETY: NUL-terminated UTF-8 C string per ABI.
                    unsafe { std::ffi::CStr::from_ptr(s.text) }
                        .to_string_lossy()
                        .chars()
                        .take(200)
                        .collect()
                };
                Span {
                    column: s.column.min(columns),
                    text,
                    tone: Tone::from_raw(s.tone, s.rgb),
                }
            })
            .collect();
        let band = match r.band {
            0 => Band::Plain,
            1 => Band::Title,
            2 => Band::Selected,
            3 => Band::Rule,
            4 => Band::Head,
            5 => Band::Meter {
                value: r.value,
                rgb: r.rgb,
                thick: r.thick.clamp(1, 24),
            },
            _ => return None,
        };
        out.push(Row { band, spans });
    }
    Some(Panel { columns, rows: out })
}

fn should_run_outside_context(hash: u64, synthetic_context: bool) -> bool {
    synthetic_context && OUTSIDE_A_RUN_NATIVES.contains(&hash)
}

#[cfg(windows)]
mod runtime {
    use super::*;

    struct ScriptRuntime {
        base: usize,
        image_size: usize,
        hooks: ScriptHooks,
        natives: HashMap<u64, usize>,
    }

    struct LoadedMod {
        id: u32,
        ticks: Vec<(TickFn, usize)>,
        unloads: Vec<(TickFn, usize)>,
        commands: Vec<(String, CommandFn, usize)>,
        script_filters: Vec<(ScriptStartFn, usize)>,
        bare: bool,
        capture: bool,
        text: bool,
        data_dir: CString,
    }

    struct ModRegistry {
        loaded: Vec<LoadedMod>,
        next_id: u32,
    }

    static RUNTIME: OnceLock<ScriptRuntime> = OnceLock::new();
    static START_TIME: OnceLock<Instant> = OnceLock::new();
    static ACTIVE: AtomicBool = AtomicBool::new(false);
    static BARE_WANTED: AtomicBool = AtomicBool::new(false);
    static UPDATE_ALL_ORIG: AtomicUsize = AtomicUsize::new(0);
    static START_SCRIPT_ORIG: AtomicUsize = AtomicUsize::new(0);
    static TICK_COUNT: AtomicU64 = AtomicU64::new(0);
    static CONTENT_SWAPPED: AtomicU64 = AtomicU64::new(0);
    static RECOVERED_FAULTS: AtomicU32 = AtomicU32::new(0);

    static MODS: Mutex<ModRegistry> = Mutex::new(ModRegistry {
        loaded: Vec::new(),
        next_id: 1,
    });
    static SEEN: Mutex<winmac_hle::mod_input::Seen> = Mutex::new(winmac_hle::mod_input::Seen {
        down: [0; 4],
        pressed: [0; 4],
        pad_pressed: 0,
        pad: winmac_hle::mod_input::PadSnapshot {
            connected: false,
            buttons: 0,
            left_trigger: 0.0,
            right_trigger: 0.0,
            left_x: 0.0,
            left_y: 0.0,
            right_x: 0.0,
            right_y: 0.0,
        },
    });
    static FAULTED_NATIVES: Mutex<BTreeSet<u64>> = Mutex::new(BTreeSet::new());

    thread_local! {
        static ON_GAME_THREAD: Cell<bool> = const { Cell::new(false) };
        static CURRENT_MOD_ID: Cell<u32> = const { Cell::new(0) };
        static REPLY_BUF: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
    }

    static API_TABLE: Api = Api {
        size: size_of::<Api>() as u32,
        version: API_VERSION,
        log: api_log,
        on_tick: api_on_tick,
        invoke: api_invoke,
        key_pressed: api_key_pressed,
        key_down: api_key_down,
        native_exists: api_native_exists,
        tick_count: api_tick_count,
        on_command: api_on_command,
        reply: api_reply,
        show_panel: api_show_panel,
        hide_panel: api_hide_panel,
        notify: api_notify,
        capture_input: api_capture_input,
        pad: api_pad,
        pad_pressed: api_pad_pressed,
        data_dir: api_data_dir,
        on_unload: api_on_unload,
        seconds: api_seconds,
        on_script_start: api_on_script_start,
        bare_content: api_bare_content,
        want_text: api_want_text,
        typed: api_typed,
    };

    pub fn is_active() -> bool {
        ACTIVE.load(Ordering::Acquire)
    }

    /// Installs the build-keyed Mod API v4 script hooks, scans native stubs
    /// from the mapped PE `.pdata`, sets `SIXM_TITLE_BASE`, and registers the
    /// Direct-Metal overlay sync callback on present.
    pub fn install(
        image_base: usize,
        image_size: usize,
    ) -> bool {
        if ACTIVE.load(Ordering::Acquire) {
            return true;
        }
        let hooks = super::hooks::BUILD_1_0_2_1;
        // Another build of the title has other code there: nothing is patched before all three are the known ones.
        for site in [hooks.update_all, hooks.content_find, hooks.start_script] {
            // SAFETY: inside the mapped image, or refused.
            let known = site.rva + site.len <= image_size
                && blake3::hash(unsafe { std::slice::from_raw_parts((image_base + site.rva) as *const u8, site.len) })
                    .to_hex()[..16]
                    == *site.hash;
            if !known {
                println!("online         not for this build of the game ({})", site.name);
                return false;
            }
        }

        // SAFETY: `image_base..image_base + image_size` is the freshly mapped title PE
        // image before any title thread starts.
        let image_slice =
            unsafe { std::slice::from_raw_parts(image_base as *const u8, image_size) };
        let native_rvas = match find_native_rvas_in_image(image_slice) {
            Ok(v) => v,
            Err(reason) => {
                tracing::warn!(reason, "mod_api_v4_natives_failed");
                return false;
            }
        };
        let natives: HashMap<u64, usize> = native_rvas
            .into_iter()
            .map(|(h, rva)| (h, image_base + rva))
            .collect();

        // Hook 1: `scr_thread_update_all` (per-frame game-thread tick).
        if let Err(error) = unsafe {
            winmac_loader::detour_hashed(
                image_base + hooks.update_all.rva,
                hooks.update_all.len,
                hooks.update_all.hash,
                update_all_hook as *const () as usize,
                &UPDATE_ALL_ORIG,
            )
        } {
            tracing::warn!(site = hooks.update_all.name, %error, "mod_api_v4_hook_failed");
            return false;
        }

        // Hook 2: `mode_content_find` (bare-content override for free-roam MP).
        if let Err(error) = unsafe {
            winmac_loader::replace_hashed(
                image_base + hooks.content_find.rva,
                hooks.content_find.len,
                hooks.content_find.hash,
                content_find_hook as *const () as usize,
            )
        } {
            tracing::warn!(
                site = hooks.content_find.name,
                %error,
                "mod_api_v4_hook_failed"
            );
            return false;
        }

        // Hook 3: `START_NEW_SCRIPT_WITH_NAME_HASH` handler (script-start filters).
        if let Err(error) = unsafe {
            winmac_loader::detour_hashed(
                image_base + hooks.start_script.rva,
                hooks.start_script.len,
                hooks.start_script.hash,
                start_script_hook as *const () as usize,
                &START_SCRIPT_ORIG,
            )
        } {
            tracing::warn!(site = hooks.start_script.name, %error, "mod_api_v4_hook_failed");
            return false;
        }

        let native_count = natives.len();
        let _ = RUNTIME.set(ScriptRuntime {
            base: image_base,
            image_size,
            hooks,
            natives,
        });
        let _ = START_TIME.set(Instant::now());

        // Expose `SIXM_TITLE_BASE` so FasterMP (`pool.rs`) locates the mapped title
        // immediately without scanning the address space.
        // SAFETY: called on the single startup thread before plugins or title threads run.
        unsafe {
            std::env::set_var("SIXM_TITLE_BASE", format!("{image_base:#x}"));
        }

        // Register Direct-Metal overlay sync callback on present (no-op when hidden).
        winmac_gpu::overlay::external::register(on_present_sync, std::ptr::null_mut());

        ACTIVE.store(true, Ordering::Release);
        winmac_hle::mod_input::watch();
        tracing::info!(
            version = API_VERSION,
            natives = native_count,
            "mod_api_v4_installed"
        );
        true
    }

    /// Registers a plugin DLL that exports `larp_mod_main` and invokes it with
    /// our Mod API v4 table.
    pub fn init_plugin(
        mod_name: &str,
        rel_file: &str,
        hmod: *mut c_void,
        main_ptr: *const c_void,
        data_dir: &Path,
    ) -> bool {
        if !is_active() || main_ptr.is_null() {
            return false;
        }
        let stem = Path::new(rel_file)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(mod_name)
            .to_owned();
        let mod_data_dir = data_dir.join("mods-data").join(&stem);
        let _ = std::fs::create_dir_all(&mod_data_dir);

        // On Direct Metal, intercept FasterMP's `sixm-nui-host.exe` (Edge WebView2)
        // in-process so server NUI pages render natively in our shared lazy
        // `WKWebView` stage, while keeping F8/F9 on zero-WebKit Direct-Metal panels.
        // Also clear any leftover `mode.txt` world-up marker (e.g. `free 32 up`) from
        // a prior session so `sixm.dll` does not refuse startup scripts on CLI or
        // manual launches (Codeberg #22 / PR #30).
        if stem.eq_ignore_ascii_case("sixm") {
            if let Some(prev) = super::clear_stale_sixm_mode_state(&mod_data_dir) {
                tracing::info!(prev = %prev, "mod_api_v4_sixm_stale_mode_cleared");
            }
            if winmac_gpu::web_stage::metal_on() {
                let _ = super::nui::install_iat_hooks(hmod);
                if should_seed_metal_panel_markers() {
                    seed_sixm_direct_metal_markers(&mod_data_dir);
                }
            }
        }

        let data_cstr =
            CString::new(mod_data_dir.to_string_lossy().replace('\0', "")).unwrap_or_default();
        let id = {
            let mut reg = MODS.lock().unwrap_or_else(|e| e.into_inner());
            let id = reg.next_id;
            reg.next_id += 1;
            reg.loaded.push(LoadedMod {
                id,
                ticks: Vec::new(),
                unloads: Vec::new(),
                commands: Vec::new(),
                script_filters: Vec::new(),
                bare: false,
                capture: false,
                text: false,
                data_dir: data_cstr,
            });
            id
        };

        // SAFETY: symbol explicitly exported as `larp_mod_main(const Api*)`.
        let main_fn: extern "C" fn(*const Api) = unsafe { std::mem::transmute(main_ptr) };
        let res = run_as_mod(id, || main_fn(&API_TABLE));
        if res.is_err() {
            tracing::warn!(mod_name, file = rel_file, "mod_api_v4_main_panicked");
            return false;
        }
        let (ticks, commands, filters, bare) = {
            let reg = MODS.lock().unwrap_or_else(|e| e.into_inner());
            reg.loaded
                .iter()
                .find(|l| l.id == id)
                .map_or((0, 0, 0, false), |l| {
                    (
                        l.ticks.len(),
                        l.commands.len(),
                        l.script_filters.len(),
                        l.bare,
                    )
                })
        };
        let launch_join = std::env::var("SIXM_LAUNCH_JOIN")
            .ok()
            .is_some_and(|v| v.trim() == "1");
        tracing::info!(
            mod_name,
            file = rel_file,
            mod_id = id,
            ticks,
            commands,
            filters,
            bare_content = bare,
            launch_join,
            "mod_api_v4_plugin_initialized"
        );
        true
    }

    fn should_seed_metal_panel_markers() -> bool {
        winmac_gpu::web_stage::metal_on()
            && !std::env::var("WINMAC_ONLINE_WEB_MENU")
                .ok()
                .is_some_and(|v| matches!(v.trim(), "1" | "true" | "on"))
    }

    fn seed_sixm_direct_metal_markers(dir: &Path) {
        let mut created = 0usize;
        for marker in ["no-egui.txt", "no-nui-browser.txt", "no-nui-console.txt"] {
            let path = dir.join(marker);
            if !path.exists()
                && std::fs::write(&path, b"Direct Metal panel mode (managed by WinMac)\n").is_ok()
            {
                created += 1;
            }
        }
        if created > 0 {
            tracing::info!(created, "mod_api_v4_sixm_metal_markers_seeded");
        }
    }

    /// Runs registered `on_unload` callbacks cleanly on title exit.
    pub fn shutdown() {
        if !is_active() {
            return;
        }
        let unloads: Vec<(u32, Vec<(TickFn, usize)>)> = {
            let reg = MODS.lock().unwrap_or_else(|e| e.into_inner());
            reg.loaded
                .iter()
                .map(|l| (l.id, l.unloads.clone()))
                .collect()
        };
        for (id, cbs) in unloads {
            for (cb, user) in cbs {
                let _ = run_as_mod(id, || cb(user as *mut c_void));
            }
            panel_render::clear_owner(id);
        }
        tracing::info!(
            ticks = TICK_COUNT.load(Ordering::Relaxed),
            "mod_api_v4_shutdown"
        );
        super::nui::shutdown();
    }

    unsafe extern "C" fn on_present_sync(_user: *mut c_void, _window: *mut c_void, width: u32, height: u32) {
        panel_render::sync_to_overlay(width, height);
    }

    extern "system" fn update_all_hook(collection: usize) {
        // SAFETY: trampoline of `detour_hashed`.
        let orig: extern "system" fn(usize) =
            unsafe { std::mem::transmute(UPDATE_ALL_ORIG.load(Ordering::Acquire)) };
        orig(collection);
        let _ = std::panic::catch_unwind(run_tick);
    }

    fn run_tick() {
        let tick = TICK_COUNT.fetch_add(1, Ordering::Relaxed) + 1;
        if tick == 1 {
            tracing::info!("mod_api_v4_first_tick");
        } else if tick == 60 || tick.is_multiple_of(600) {
            tracing::info!(ticks = tick, "mod_api_v4_tick_sampled");
        }
        let seen = winmac_hle::mod_input::take();
        *SEEN.lock().unwrap_or_else(|e| e.into_inner()) = seen;

        let ticks: Vec<(u32, TickFn, usize)> = {
            let reg = MODS.lock().unwrap_or_else(|e| e.into_inner());
            reg.loaded
                .iter()
                .flat_map(|l| l.ticks.iter().map(move |&(f, u)| (l.id, f, u)))
                .collect()
        };
        ON_GAME_THREAD.with(|flag| flag.set(true));
        for (id, f, user) in ticks {
            if run_as_mod(id, || f(user as *mut c_void)).is_err() {
                tracing::warn!(mod_id = id, tick, "mod_api_v4_tick_panicked");
            }
        }
        ON_GAME_THREAD.with(|flag| flag.set(false));
        panel_render::tick_notices();
    }

    extern "system" fn content_find_hook(count: u32, entries: usize, hash: u32) -> usize {
        let find = |want: u32| -> usize {
            if entries == 0 {
                return 0;
            }
            for i in 0..count as usize {
                let entry = entries + i * 0x48;
                // SAFETY: title's `count` 0x48-byte content table entries (`+0` = mode hash).
                if unsafe { (entry as *const u32).read() } == want {
                    return entry;
                }
            }
            0
        };
        if hash == GAME_MODE_STORY000 && BARE_WANTED.load(Ordering::Acquire) {
            let bare = find(GAME_MODE_BARE);
            if bare != 0 {
                if CONTENT_SWAPPED.fetch_add(1, Ordering::Relaxed) == 0 {
                    tracing::info!("mod_api_v4_bare_content_applied");
                }
                return bare;
            }
        }
        find(hash)
    }

    extern "system" fn start_script_hook(context: *mut usize) {
        if context.is_null() {
            return;
        }
        // SAFETY: title script-native CallContext (`+0` = args ptr, `+8` = result ptr).
        let name_hash = unsafe { (*context as *const u32).read() };
        if !script_may_start(name_hash) {
            // SAFETY: write thread id `0` (refused) to result slot 0.
            unsafe { (*context.add(1) as *mut u64).write(0) };
            return;
        }
        // SAFETY: original `START_NEW_SCRIPT_WITH_NAME_HASH` handler trampoline.
        let orig: extern "system" fn(*mut usize) =
            unsafe { std::mem::transmute(START_SCRIPT_ORIG.load(Ordering::Acquire)) };
        orig(context);
    }

    fn script_may_start(name_hash: u32) -> bool {
        let filters: Vec<(u32, ScriptStartFn, usize)> = {
            let reg = MODS.lock().unwrap_or_else(|e| e.into_inner());
            reg.loaded
                .iter()
                .flat_map(|l| l.script_filters.iter().map(move |&(f, u)| (l.id, f, u)))
                .collect()
        };
        let mut allowed = true;
        for (id, filter, user) in filters {
            match run_as_mod(id, || filter(name_hash, user as *mut c_void)) {
                Ok(true) => {}
                Ok(false) => allowed = false,
                Err(_) => tracing::warn!(mod_id = id, name_hash, "mod_api_v4_filter_panicked"),
            }
        }
        allowed
    }

    fn run_as_mod<R>(id: u32, f: impl FnOnce() -> R) -> std::thread::Result<R> {
        let prev = CURRENT_MOD_ID.with(|c| c.replace(id));
        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
        CURRENT_MOD_ID.with(|c| c.set(prev));
        out
    }

    fn with_current_mod<R>(what: &str, f: impl FnOnce(&mut LoadedMod) -> R) -> Option<R> {
        let id = CURRENT_MOD_ID.with(Cell::get);
        let mut reg = MODS.lock().unwrap_or_else(|e| e.into_inner());
        let res = reg.loaded.iter_mut().find(|l| l.id == id).map(f);
        if res.is_none() {
            tracing::warn!(call = what, "mod_api_v4_called_outside_mod_context");
        }
        res
    }

    fn cstr_to_string(ptr: *const c_char) -> String {
        if ptr.is_null() {
            return String::new();
        }
        // SAFETY: NUL-terminated UTF-8 C string per ABI.
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    }

    fn refresh_bare_flag() {
        let any = MODS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .loaded
            .iter()
            .any(|l| l.bare);
        if BARE_WANTED.swap(any, Ordering::AcqRel) != any {
            tracing::info!(bare_content = any, "mod_api_v4_bare_content_changed");
        }
    }

    extern "C" fn api_log(module: *const c_char, text: *const c_char) {
        let mod_name = cstr_to_string(module);
        let detail = cstr_to_string(text);
        tracing::info!(mod_name = %mod_name, detail = %detail, "mod_api_v4_logged");
    }

    extern "C" fn api_on_tick(tick: TickFn, user: *mut c_void) {
        with_current_mod("on_tick", |l| l.ticks.push((tick, user as usize)));
    }

    extern "C" fn api_on_unload(unload: TickFn, user: *mut c_void) {
        with_current_mod("on_unload", |l| l.unloads.push((unload, user as usize)));
    }

    extern "C" fn api_on_command(name: *const c_char, command: CommandFn, user: *mut c_void) {
        let name = cstr_to_string(name).trim().to_ascii_lowercase();
        if name.is_empty() || name.contains(char::is_whitespace) {
            return;
        }
        with_current_mod("on_command", |l| {
            l.commands.retain(|(n, _, _)| *n != name);
            l.commands.push((name, command, user as usize));
        });
    }

    extern "C" fn api_reply(line: *const c_char) {
        let line = cstr_to_string(line);
        REPLY_BUF.with(|buf| match buf.borrow_mut().as_mut() {
            Some(lines) => lines.push(line),
            None => tracing::info!(detail = %line, "mod_api_v4_reply"),
        });
    }

    extern "C" fn api_on_script_start(filter: ScriptStartFn, user: *mut c_void) {
        with_current_mod("on_script_start", |l| {
            l.script_filters.push((filter, user as usize));
        });
    }

    extern "C" fn api_bare_content(on: bool) {
        if with_current_mod("bare_content", |l| l.bare = on).is_some() {
            refresh_bare_flag();
        }
    }

    extern "C" fn api_tick_count() -> u64 {
        TICK_COUNT.load(Ordering::Relaxed)
    }

    extern "C" fn api_seconds() -> f64 {
        START_TIME.get().map_or(0.0, |t| t.elapsed().as_secs_f64())
    }

    extern "C" fn api_native_exists(hash: u64) -> bool {
        RUNTIME.get().is_some_and(|r| r.natives.contains_key(&hash))
    }

    /// Copies `out.len()` bytes at `addr`; false, without a fault, when they cannot be read.
    fn read_process_memory(addr: usize, out: &mut [u8]) -> bool {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut c_void;
            fn ReadProcessMemory(process: *mut c_void, at: *const c_void, to: *mut c_void, len: usize, done: *mut usize) -> i32;
        }
        let mut done = 0;
        // SAFETY: the kernel checks `addr`; `out` is ours.
        addr != 0
            && unsafe { ReadProcessMemory(GetCurrentProcess(), addr as _, out.as_mut_ptr().cast(), out.len(), &mut done) } != 0
            && done == out.len()
    }

    fn key_bit(mask: &[u64; 4], vk: u32) -> bool {
        vk < 256 && (mask[vk as usize / 64] & (1u64 << (vk % 64))) != 0
    }

    extern "C" fn api_key_pressed(vk: u32) -> bool {
        let seen = *SEEN.lock().unwrap_or_else(|e| e.into_inner());
        key_bit(&seen.pressed, vk)
    }

    extern "C" fn api_key_down(vk: u32) -> bool {
        let seen = *SEEN.lock().unwrap_or_else(|e| e.into_inner());
        key_bit(&seen.down, vk)
    }

    extern "C" fn api_pad(out: *mut RawPad) -> bool {
        let p = SEEN.lock().unwrap_or_else(|e| e.into_inner()).pad;
        if !out.is_null() {
            // SAFETY: caller provides writable `RawPad` per ABI.
            unsafe {
                out.write(RawPad {
                    connected: u32::from(p.connected),
                    buttons: p.buttons,
                    left_trigger: p.left_trigger,
                    right_trigger: p.right_trigger,
                    left_x: p.left_x,
                    left_y: p.left_y,
                    right_x: p.right_x,
                    right_y: p.right_y,
                });
            }
        }
        p.connected
    }

    extern "C" fn api_pad_pressed(buttons: u32) -> bool {
        (SEEN.lock().unwrap_or_else(|e| e.into_inner()).pad_pressed & buttons) != 0
    }

    extern "C" fn api_capture_input(on: bool) {
        let changed = with_current_mod("capture_input", |l| {
            std::mem::replace(&mut l.capture, on) != on
        });
        if changed == Some(true) {
            winmac_hle::mod_input::set_capture(on);
        }
    }

    extern "C" fn api_want_text(on: bool) {
        let changed = with_current_mod("want_text", |l| std::mem::replace(&mut l.text, on) != on);
        if changed == Some(true) {
            winmac_hle::mod_input::set_text_wanted(on);
        }
    }

    extern "C" fn api_typed(out: *mut u32, max: u32) -> u32 {
        if out.is_null() || with_current_mod("typed", |l| l.text) != Some(true) {
            return 0;
        }
        let chars = winmac_hle::mod_input::take_typed();
        let n = chars.len().min(max as usize);
        // SAFETY: caller provides room for `max` `u32` Unicode scalar values.
        unsafe {
            for (i, &c) in chars[..n].iter().enumerate() {
                out.add(i).write(c as u32);
            }
        }
        n as u32
    }

    extern "C" fn api_data_dir() -> *const c_char {
        let id = CURRENT_MOD_ID.with(Cell::get);
        let reg = MODS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = reg.loaded.iter().find(|l| l.id == id) {
            return m.data_dir.as_ptr();
        }
        // Background threads spawned by a single loaded mod (e.g. `sixm-save`)
        // have no `CURRENT_MOD_ID` TLS; resolve unambiguously to that mod.
        if reg.loaded.len() == 1 {
            return reg.loaded[0].data_dir.as_ptr();
        }
        tracing::warn!(
            call = "data_dir",
            loaded = reg.loaded.len(),
            "mod_api_v4_called_outside_mod_context"
        );
        c"".as_ptr()
    }

    extern "C" fn api_show_panel(
        surface: u32,
        columns: u16,
        rows: *const RawRow,
        row_count: u32,
    ) -> bool {
        let kind = match surface {
            0 => SurfaceKind::Menu,
            1 => SurfaceKind::Hud,
            _ => return false,
        };
        // SAFETY: Mod API v4 caller provides valid `RawRow` array.
        let Some(panel) = (unsafe { parse_raw_panel(columns, rows, row_count) }) else {
            return false;
        };
        let owner = CURRENT_MOD_ID.with(Cell::get);
        let _ = panel_render::set_panel(kind, owner, panel);
        true
    }

    extern "C" fn api_hide_panel(surface: u32) {
        let kind = match surface {
            0 => SurfaceKind::Menu,
            1 => SurfaceKind::Hud,
            _ => return,
        };
        panel_render::hide_panel(kind);
    }

    extern "C" fn api_notify(text: *const c_char, ms: u32) {
        let msg = cstr_to_string(text);
        panel_render::push_notice(msg, Duration::from_millis(u64::from(ms.clamp(500, 60_000))));
    }

    // ------------------------------------------------------------------------
    // Script thread context, arena entry, entity unboxing, and guarded invoke
    // ------------------------------------------------------------------------

    #[repr(C)]
    struct CallContext {
        args: *mut u64,
        result: *mut u64,
        count: i32,
        reserved: u32,
    }

    #[repr(C, align(16))]
    struct AlignedSlots<const N: usize>([u64; N]);

    const FRAMES_AT: usize = 0x40;
    const FRAME_TOP_AT: usize = 0x48;
    const FRAME_SIZE: usize = 0x38;
    const PROGRAM_CODE_AT: usize = 0xE8;

    #[repr(C, align(16))]
    struct SyntheticContext([usize; 128]);

    #[repr(C, align(16))]
    struct SyntheticFrame {
        frame: [u64; FRAME_SIZE / 8 + 1],
        locals: [u64; 64],
    }

    thread_local! {
        static SYNTH_CONTEXT: UnsafeCell<SyntheticContext> =
            const { UnsafeCell::new(SyntheticContext([0; 128])) };
        static SYNTH_FRAME: UnsafeCell<SyntheticFrame> =
            const { UnsafeCell::new(SyntheticFrame { frame: [0; FRAME_SIZE / 8 + 1], locals: [0; 64] }) };
    }

    struct CurrentThreadGuard {
        slot: usize,
        before: usize,
        synthetic: bool,
        arena: Option<(usize, ScriptHooks, Box<[u32; 4]>)>,
    }

    impl CurrentThreadGuard {
        fn enter(rt: &ScriptRuntime) -> Option<Self> {
            let block = winmac_loader::title_tls_block();
            if block == 0 {
                return None;
            }
            let h = &rt.hooks;
            let slot = block + h.holder_at;
            // SAFETY: calling thread's own title static TLS block on the game thread.
            unsafe {
                let before = (slot as *const usize).read();
                if before != 0 && ((before + 8) as *const usize).read() != 0 {
                    return Some(Self {
                        slot,
                        before,
                        synthetic: false,
                        arena: None,
                    });
                }
                let (plain, own_ctx) = find_live_thread(rt.base, h)?;
                let owner = find_entity_owning_thread(rt.base, h, plain);
                let thread = owner.unwrap_or(plain);
                let vtable = own_ctx.map_or(0, |c| (c as *const usize).read());
                let mut program = ((thread + h.thread_program_at) as *const usize).read();
                if program == 0 {
                    program = ((plain + h.thread_program_at) as *const usize).read();
                }
                let arena = enter_arena(rt.base, block, thread, h, owner.map(|_| h.creating_arena))
                    .map(|guard| (rt.base, *h, guard));
                let ctx_ptr = build_synthetic_context(vtable, thread, program);
                (slot as *mut usize).write(ctx_ptr);
                Some(Self {
                    slot,
                    before,
                    synthetic: true,
                    arena,
                })
            }
        }
    }

    impl Drop for CurrentThreadGuard {
        fn drop(&mut self) {
            if let Some((base, hooks, mut guard)) = self.arena.take() {
                // SAFETY: leaves the arena entered in `CurrentThreadGuard::enter`.
                unsafe {
                    let end: extern "system" fn() = std::mem::transmute(base + hooks.arena_end_rva);
                    let leave: extern "system" fn(*mut u32) =
                        std::mem::transmute(base + hooks.arena_leave_rva);
                    end();
                    leave(guard.as_mut_ptr());
                }
            }
            if self.synthetic {
                // SAFETY: restores the calling thread's TLS slot.
                unsafe { (self.slot as *mut usize).write(self.before) };
            }
        }
    }

    unsafe fn build_synthetic_context(vtable: usize, thread: usize, program: usize) -> usize {
        unsafe {
            let ctx = SYNTH_CONTEXT.with(|c| c.get());
            let frm = SYNTH_FRAME.with(|f| f.get());
            (*frm).frame = [0; FRAME_SIZE / 8 + 1];
            (*frm).locals = [0; 64];
            let locals = (&raw mut (*frm).locals) as u64;
            let frame_addr = (&raw mut (*frm).frame) as usize;
            if program != 0 {
                (*frm).frame[0] = ((program + PROGRAM_CODE_AT) as *const u64).read();
                (*frm).frame[1] = program as u64;
            }
            (*frm).frame[2] = locals;
            (*frm).frame[3] = locals;
            (*ctx).0 = [0; 128];
            (*ctx).0[0] = vtable;
            (*ctx).0[1] = thread;
            (*ctx).0[FRAMES_AT / 8] = frame_addr;
            (*ctx).0[FRAME_TOP_AT / 8] = frame_addr;
            ctx as usize
        }
    }

    unsafe fn find_live_thread(base: usize, h: &ScriptHooks) -> Option<(usize, Option<usize>)> {
        unsafe {
            let count = ((base + h.thread_count_rva) as *const u32).read_volatile() as usize;
            let table = ((base + h.thread_table_rva) as *const usize).read_volatile();
            if table == 0 || count == 0 || count > (1 << 16) {
                return None;
            }
            let mut fallback = None;
            for i in 0..count {
                let slot = table + i * 16;
                let id = (slot as *const u32).read();
                let thread = ((slot + 8) as *const usize).read();
                if id == 0 || thread == 0 {
                    continue;
                }
                if ((thread + h.thread_state_at) as *const u8).read() == h.killed {
                    continue;
                }
                let ctx = ((thread + h.thread_context_at) as *const usize).read();
                if ctx != 0 && ((ctx + 8) as *const usize).read() == thread {
                    return Some((thread, Some(ctx)));
                }
                fallback.get_or_insert((thread, None));
            }
            fallback
        }
    }

    unsafe fn find_entity_owning_thread(
        base: usize,
        h: &ScriptHooks,
        current: usize,
    ) -> Option<usize> {
        let may_own = |t: usize| unsafe {
            let vt = (t as *const usize).read();
            vt != 0 && ((vt + h.may_own_slot) as *const usize).read() == base + h.returns_true_rva
        };
        unsafe {
            if may_own(current) {
                return None;
            }
            let count = ((base + h.thread_count_rva) as *const u32).read_volatile() as usize;
            let table = ((base + h.thread_table_rva) as *const usize).read_volatile();
            if table == 0 || count == 0 || count > (1 << 16) {
                return None;
            }
            for i in 0..count {
                let slot = table + i * 16;
                let id = (slot as *const u32).read();
                let t = ((slot + 8) as *const usize).read();
                if id == 0 || t == 0 {
                    continue;
                }
                let alive = ((t + h.thread_state_at) as *const u8).read() != h.killed;
                if alive && may_own(t) && ((t + h.thread_id_at) as *const u32).read() != 0 {
                    return Some(t);
                }
            }
            None
        }
    }

    unsafe fn enter_arena(
        base: usize,
        block: usize,
        thread: usize,
        h: &ScriptHooks,
        override_id: Option<u32>,
    ) -> Option<Box<[u32; 4]>> {
        unsafe {
            if ((block + h.tls_arena_at) as *const usize).read() != 0 {
                return None;
            }
            let raw_id =
                override_id.unwrap_or_else(|| ((thread + h.thread_arena_id_at) as *const u32).read());
            let id = if raw_id < 4 { raw_id } else { 0 };
            let mut guard = Box::new([0u32; 4]);
            let enter: extern "system" fn(*mut u32, u32) -> *mut u32 =
                std::mem::transmute(base + h.arena_enter_rva);
            let begin: extern "system" fn() = std::mem::transmute(base + h.arena_begin_rva);
            enter(guard.as_mut_ptr(), id);
            begin();
            Some(guard)
        }
    }

    /// Reads an arena-boxed 16-byte entity GUID via `ReadProcessMemory` (never
    /// `VirtualQuery`, avoiding multi-millisecond heap walks).
    fn unbox_arena_payload(at: usize) -> Option<[u64; 2]> {
        if at < 0x1_0000 || (at & 7) != 0 {
            return None;
        }
        let mut ty_bytes = [0u8; 8];
        if !read_process_memory(at, &mut ty_bytes) {
            return None;
        }
        let ty = usize::from_le_bytes(ty_bytes);
        if ty < 0x1_0000 {
            return None;
        }
        let mut align_buf = [0u8; 1];
        if !read_process_memory(ty.checked_add(0x72)?, &mut align_buf) {
            return None;
        }
        let align = align_buf[0];
        let pad = if align == 3 {
            16usize
        } else {
            1usize << (align & 7)
        };
        let data_addr = at.checked_add(24)?.checked_add(pad)?;
        let mut payload = [0u8; 16];
        if !read_process_memory(data_addr, &mut payload) {
            return None;
        }
        Some([
            u64::from_le_bytes(payload[0..8].try_into().ok()?),
            u64::from_le_bytes(payload[8..16].try_into().ok()?),
        ])
    }

    extern "C" fn api_invoke(
        hash: u64,
        args: *const u64,
        count: u32,
        result: *mut u64,
    ) -> bool {
        if !ON_GAME_THREAD.with(Cell::get) || count > 32 || (count > 0 && args.is_null()) {
            return false;
        }
        let Some(rt) = RUNTIME.get() else {
            return false;
        };
        let Some(&handler) = rt.natives.get(&hash) else {
            return false;
        };
        if FAULTED_NATIVES
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(&hash)
        {
            return false;
        }
        let Some(current) = CurrentThreadGuard::enter(rt) else {
            return false;
        };
        if should_run_outside_context(hash, current.synthetic) {
            // SAFETY: clears synthetic TLS context for waypoint natives; restored by Drop.
            unsafe { (current.slot as *mut usize).write(0) };
        }
        let mut in_slots = AlignedSlots([0u64; 32]);
        if count > 0 {
            // SAFETY: caller provides `count` u64 argument slots per ABI.
            let src = unsafe { std::slice::from_raw_parts(args, count as usize) };
            in_slots.0[..count as usize].copy_from_slice(src);
        }
        let mut out_slots = AlignedSlots([0u64; 16]);
        let mut ctx = CallContext {
            args: in_slots.0.as_mut_ptr(),
            result: out_slots.0.as_mut_ptr(),
            count: count as i32,
            reserved: 0,
        };
        let locks = [
            rt.base + rt.hooks.native_lock_rva,
            rt.base + rt.hooks.script_thread_map_lock_rva,
        ];
        // SAFETY: invokes verified native stub under VEH guard and lock unwinding.
        let called = unsafe {
            winmac_loader::guarded_call::call(
                handler,
                (&raw mut ctx).cast(),
                &locks,
                rt.base + rt.hooks.native_unlock_rva,
            )
        };
        if let Err(fault) = called {
            let fault_rva = (fault.address as usize).wrapping_sub(rt.base);
            if fault_rva == rt.hooks.recoverable_task_fault_rva {
                let n = RECOVERED_FAULTS.fetch_add(1, Ordering::Relaxed) + 1;
                if n <= RECOVERABLE_MAX {
                    if n <= RECOVERED_LOG_FIRST || n.is_multiple_of(RECOVERED_LOG_EVERY) {
                        tracing::warn!(
                            native = format_args!("{hash:016x}"),
                            recovered = n,
                            detail = %fault.describe(rt.base, rt.image_size),
                            "mod_api_v4_native_fault_recovered"
                        );
                    }
                    return false;
                }
            }
            FAULTED_NATIVES
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(hash);
            tracing::warn!(
                native = format_args!("{hash:016x}"),
                detail = %fault.describe(rt.base, rt.image_size),
                "mod_api_v4_native_fault_blocked"
            );
            return false;
        }
        if current.arena.is_some()
            && out_slots.0[1..4].iter().all(|&v| v == 0)
            && let Some(payload) = unbox_arena_payload(out_slots.0[0] as usize)
        {
            out_slots.0[2] = payload[0];
            out_slots.0[3] = payload[1];
        }
        if !result.is_null() {
            // SAFETY: caller provides room for 4 u64 result slots per ABI.
            unsafe { std::ptr::copy_nonoverlapping(out_slots.0.as_ptr(), result, 4) };
        }
        true
    }
}

/// Removes FasterMP's `mode.txt` when it carries a stale world-up marker
/// (`<mode> <proto> up`), returning the trimmed previous contents if removed.
/// Leaves non-`up` mode files untouched.
pub(crate) fn clear_stale_sixm_mode_state(mod_data_dir: &std::path::Path) -> Option<String> {
    let path = mod_data_dir.join("mode.txt");
    let raw = std::fs::read_to_string(&path).ok()?;
    let trimmed = raw.trim();
    if !trimmed
        .split_whitespace()
        .any(|tok| tok.eq_ignore_ascii_case("up"))
    {
        return None;
    }
    std::fs::remove_file(&path).ok()?;
    Some(trimmed.to_owned())
}

#[cfg(windows)]
pub use runtime::{init_plugin, install, shutdown};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abi_v4_sizes_and_offsets_match_fastermp() {
        assert_eq!(API_VERSION, 4);
        assert_eq!(size_of::<Api>(), 184);
        assert_eq!(std::mem::offset_of!(Api, version), 4);
        assert_eq!(std::mem::offset_of!(Api, tick_count), 56);
        assert_eq!(std::mem::offset_of!(Api, seconds), 144);
        assert_eq!(std::mem::offset_of!(Api, bare_content), 160);
        assert_eq!(std::mem::offset_of!(Api, want_text), 168);
        assert_eq!(std::mem::offset_of!(Api, typed), 176);
        assert_eq!(std::mem::offset_of!(Api, typed) + 8, size_of::<Api>());
    }

    #[test]
    fn discovers_native_stub_from_synthetic_pe_pdata() {
        // Minimal PE32+ image with one `.pdata` entry pointing to a synthetic
        // native stub (`cmp dword [rcx+0x10], 0; js +4; ret; nop; nop; nop; mov rax, imm64`).
        let mut img = vec![0u8; 0x1000];
        img[0..2].copy_from_slice(b"MZ");
        img[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        let pe = 0x80usize;
        img[pe..pe + 4].copy_from_slice(b"PE\0\0");
        let opt = pe + 24;
        img[opt..opt + 2].copy_from_slice(&0x020Bu16.to_le_bytes());
        // Exception directory (DataDirectory[3]) at RVA 0x400, size 12.
        img[opt + 112 + 24..opt + 112 + 28].copy_from_slice(&0x400u32.to_le_bytes());
        img[opt + 112 + 28..opt + 112 + 32].copy_from_slice(&12u32.to_le_bytes());
        // RUNTIME_FUNCTION: begin=0x500, end=0x540, unwind=0.
        img[0x400..0x404].copy_from_slice(&0x500u32.to_le_bytes());
        img[0x404..0x408].copy_from_slice(&0x540u32.to_le_bytes());
        // Stub at 0x500:
        // 0x500: 83 79 10 00   cmp dword ptr [rcx+0x10], 0
        // 0x504: 78 04         js 0x50A
        // 0x506: C3 90 90 90   ret; nop*3
        // 0x50A: 48 B8 <hash>  mov rax, 0x43D5F41AED047FF0
        let expected_hash: u64 = 0x43D5_F41A_ED04_7FF0;
        img[0x500..0x50A].copy_from_slice(&[0x83, 0x79, 0x10, 0x00, 0x78, 0x04, 0xC3, 0x90, 0x90, 0x90]);
        img[0x50A..0x50C].copy_from_slice(&[0x48, 0xB8]);
        img[0x50C..0x514].copy_from_slice(&expected_hash.to_le_bytes());

        let found = find_native_rvas_in_image(&img).expect("should find stub");
        assert_eq!(found, vec![(expected_hash, 0x500)]);
    }

    #[test]
    fn parses_raw_panel_and_rejects_malformed_inputs() {
        let title = std::ffi::CString::new("FASTERMP").unwrap();
        let span = RawSpan {
            text: title.as_ptr(),
            column: 2,
            tone: 1,
            rgb: [0; 3],
        };
        let rows = [
            RawRow {
                spans: &span,
                span_count: 1,
                band: 1,
                rgb: [0; 3],
                value: 0,
                thick: 0,
                reserved: 0,
            },
            RawRow {
                spans: std::ptr::null(),
                span_count: 0,
                band: 5,
                rgb: [10, 200, 30],
                value: 32_768,
                thick: 6,
                reserved: 0,
            },
        ];
        // SAFETY: stack-allocated valid `RawRow` / `RawSpan` / `CString`.
        let parsed = unsafe { parse_raw_panel(48, rows.as_ptr(), rows.len() as u32) }.unwrap();
        assert_eq!(parsed.columns, 48);
        assert_eq!(parsed.rows.len(), 2);
        assert_eq!(parsed.rows[0].band, Band::Title);
        assert_eq!(parsed.rows[0].spans[0].text, "FASTERMP");
        assert_eq!(
            parsed.rows[1].band,
            Band::Meter {
                value: 32_768,
                rgb: [10, 200, 30],
                thick: 6
            }
        );

        // Reject invalid column widths or unknown band codes.
        // SAFETY: `rows` is a valid stack array of 2 `RawRow` values.
        assert!(unsafe { parse_raw_panel(2, rows.as_ptr(), 1) }.is_none());
        let bad_row = RawRow { band: 9, ..rows[1] };
        // SAFETY: `bad_row` is a valid single `RawRow` on the stack.
        assert!(unsafe { parse_raw_panel(40, &bad_row, 1) }.is_none());
    }

    #[test]
    fn waypoint_natives_run_outside_synthetic_context() {
        assert!(should_run_outside_context(0x43D5_F41A_ED04_7FF0, true));
        assert!(should_run_outside_context(0xFDF2_CBC6_0573_BE17, true));
        assert!(!should_run_outside_context(0x43D5_F41A_ED04_7FF0, false));
        assert!(!should_run_outside_context(0x1111_2222_3333_4444, true));
    }

    #[test]
    fn clears_only_stale_sixm_mode_state_with_up_marker() {
        let dir = std::env::temp_dir().join(format!(
            "fds-sixm-mode-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let mode_path = dir.join("mode.txt");

        assert!(clear_stale_sixm_mode_state(&dir).is_none());

        std::fs::write(&mode_path, "free 32 up\n").unwrap();
        assert_eq!(
            clear_stale_sixm_mode_state(&dir).as_deref(),
            Some("free 32 up")
        );
        assert!(!mode_path.exists());

        std::fs::write(&mode_path, "story\n").unwrap();
        assert!(clear_stale_sixm_mode_state(&dir).is_none());
        assert!(mode_path.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
