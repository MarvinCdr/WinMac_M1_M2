//! Opt-in native mod loader for `.dll` and `.asi` plugins via `LoadLibraryW`.
//!
//! Covered by `NOTICE` for earlier GPL-3.0-or-later sources.
//! Opt-in on macOS: set `WINMAC_MODS=1` (loads from `mods/` beside the
//! executable) or `WINMAC_MODS_DIR=<path>`.
//!
//! Note: script and gameplay mods work under Wine, while mods that hook
//! Windows D3D12 APIs directly will not work on the native Metal backend.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Plugin hosts that load the `.asi` files beside them themselves.
const ASI_HOSTS: &[&str] = &["vicehook.dll"];

/// The mapped title, and where this run keeps its data.
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Title<'a> {
    pub base: usize,
    pub size: usize,
    pub data_dir: &'a Path,
}

/// What happened to one mod file in [`load_folders`].
#[derive(Debug, PartialEq, Eq)]
enum ModEvent {
    /// Loaded.
    Loaded(PathBuf),
    /// `LoadLibraryW` failed with this Windows error.
    Failed(PathBuf, u32),
    /// An `.asi` beside a plugin host that loaded: the host loads it.
    LeftToHost { asi: PathBuf, host: PathBuf },
}

#[cfg(windows)]
fn load_library(path: &Path, title: &Title) -> Result<(), u32> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(name: *const u16) -> *mut std::ffi::c_void;
        fn GetProcAddress(module: *mut std::ffi::c_void, name: *const u8) -> *mut std::ffi::c_void;
        fn GetLastError() -> u32;
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY: a NUL-terminated UTF-16 path; the module stays loaded for the process.
    let handle = unsafe { LoadLibraryW(wide.as_ptr()) };
    if handle.is_null() {
        // SAFETY: plain query of this thread's last error.
        return Err(unsafe { GetLastError() });
    }
    // BBC-style mods (VISF): their LARP/VODKA loader calls `bbc_mod_init(title base, TLS index)`
    // right before the title's first instruction; here that moment is now.
    // SAFETY: a loaded module and a NUL-terminated export name.
    let init = unsafe { GetProcAddress(handle, c"bbc_mod_init".as_ptr().cast()) };
    if !init.is_null() {
        if let Some(dir) = path.parent() {
            // Their settings live beside the DLL, not beside winmac.exe.
            for (var, file) in [("BBC_MODS_INI", "mods.ini"), ("BBC_INTIMACY_KEYS_INI", "intimacy-keys.ini")] {
                if std::env::var_os(var).is_none() {
                    // SAFETY: no title thread runs yet.
                    unsafe { std::env::set_var(var, dir.join(file)) };
                }
            }
        }
        let tls = winmac_loader::title_tls_index().unwrap_or(u32::MAX);
        // SAFETY: the export's documented signature; called once, before the title runs.
        let init: extern "C" fn(usize, u32) = unsafe { std::mem::transmute(init) };
        init(title.base, tls);
        println!("mod            bbc_mod_init called for {}", path.display());
    }
    // Mod API v4 (FasterMP, `WINMAC_ONLINE=1`): its host is `crate::online`.
    if online() {
        // SAFETY: as above.
        let main = unsafe { GetProcAddress(handle, c"larp_mod_main".as_ptr().cast()) };
        if !main.is_null() {
            let file = path.file_name().unwrap_or_default().to_string_lossy();
            let ok = crate::online::install(title.base, title.size)
                && crate::online::init_plugin(&file, &file, handle, main, title.data_dir);
            println!("online         {} {}", if ok { "Mod API v4 started for" } else { "could not start" }, path.display());
        }
    }
    Ok(())
}

/// The Online page started the game (`WINMAC_ONLINE=1`).
fn online() -> bool {
    std::env::var("WINMAC_ONLINE").is_ok_and(|v| v.trim() == "1")
}

#[cfg(not(windows))]
fn load_library(_path: &Path, _title: &Title) -> Result<(), u32> {
    Err(0)
}

fn has_ext(path: &Path, ext: &str) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

fn load_folders(
    folders: Vec<Vec<PathBuf>>,
    mut load: impl FnMut(&Path) -> Result<(), u32>,
    mut event: impl FnMut(ModEvent),
) {
    let lower = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase());
    let mut seen: HashSet<String> = HashSet::new();
    let mut load_one = |path: PathBuf, event: &mut dyn FnMut(ModEvent)| -> bool {
        match load(&path) {
            Ok(()) => {
                event(ModEvent::Loaded(path));
                true
            }
            Err(code) => {
                event(ModEvent::Failed(path, code));
                false
            }
        }
    };
    for mut files in folders {
        files.sort_by(|a, b| lower(a).cmp(&lower(b)).then_with(|| a.cmp(b)));
        let host = files
            .iter()
            .find(|p| lower(p).is_some_and(|n| ASI_HOSTS.contains(&n.as_str()) && !seen.contains(&n)))
            .cloned();
        let mut waiting: Vec<PathBuf> = Vec::new();
        let mut host_loaded = false;
        for path in files {
            let Some(name) = lower(&path) else { continue };
            if !seen.insert(name) {
                continue;
            }
            if host.is_some() && has_ext(&path, "asi") {
                waiting.push(path);
            } else if host.as_ref() == Some(&path) {
                host_loaded = load_one(path, &mut event);
            } else {
                load_one(path, &mut event);
            }
        }
        for asi in waiting {
            match &host {
                Some(host) if host_loaded => event(ModEvent::LeftToHost { asi, host: host.clone() }),
                _ => {
                    load_one(asi, &mut event);
                }
            }
        }
    }
}

fn mod_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(dir) = std::env::var_os("WINMAC_MODS_DIR").filter(|v| !v.is_empty()) {
        dirs.push(PathBuf::from(dir));
    }
    if std::env::var("WINMAC_MODS").is_ok_and(|v| matches!(v.trim(), "1" | "on" | "true"))
        && let Some(dir) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join("mods")))
        && !dirs.contains(&dir)
    {
        dirs.push(dir);
    }
    dirs
}

fn discover_dir(dir: &Path) -> Option<Vec<PathBuf>> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        // FasterMP's own host draws through DXGI, which Metal does not show; `crate::online` is its host here.
        if online() && path.file_name().is_some_and(|n| n.eq_ignore_ascii_case("sixm_host.dll")) {
            continue;
        }
        if path.is_file() && (has_ext(&path, "dll") || has_ext(&path, "asi")) {
            files.push(path);
        }
    }
    Some(files)
}

/// Loads `.dll` and `.asi` plugins when `WINMAC_MODS=1` or `WINMAC_MODS_DIR` is set.
pub fn load_mods(title: &Title) {
    let dirs = mod_dirs();
    if dirs.is_empty() {
        return;
    }
    let folders: Vec<Vec<PathBuf>> = dirs.iter().filter_map(|dir| discover_dir(dir)).collect();
    if folders.iter().all(Vec::is_empty) {
        return;
    }
    #[cfg(all(windows, target_arch = "arm64ec"))]
    println!("mods           ARM64 engine: {}", if winmac_hle::modules::dstorage::let_mods_patch() {
        "x86-64 entries for mods that patch it"
    } else {
        "no x86-64 entries: a mod that patches it will stop the game"
    });
    load_folders(folders, |p| load_library(p, title), |ev| match ev {
        ModEvent::Loaded(path) => {
            println!("mod            loaded {}", path.display());
            tracing::info!(path = %path.display(), "mods: loaded");
        }
        ModEvent::Failed(path, code) => {
            println!("mod            failed ({code}) {}", path.display());
            tracing::warn!(path = %path.display(), code, "mods: LoadLibraryW failed");
        }
        ModEvent::LeftToHost { asi, host } => {
            println!("mod            left to {} {}", host.file_name().unwrap_or_default().display(), asi.display());
            tracing::info!(
                asi = %asi.display(),
                host = %host.display(),
                "mods: deferred .asi to plugin host"
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defers_asi_to_loaded_host_and_deduplicates_across_folders() {
        let f1 = vec![
            PathBuf::from("/a/alpha.asi"),
            PathBuf::from("/a/vicehook.dll"),
            PathBuf::from("/a/helper.dll"),
        ];
        let f2 = vec![PathBuf::from("/b/helper.dll"), PathBuf::from("/b/extra.asi")];
        let mut events = Vec::new();
        load_folders(vec![f1, f2], |_| Ok(()), |e| events.push(e));
        assert_eq!(
            events,
            vec![
                ModEvent::Loaded(PathBuf::from("/a/helper.dll")),
                ModEvent::Loaded(PathBuf::from("/a/vicehook.dll")),
                ModEvent::LeftToHost {
                    asi: PathBuf::from("/a/alpha.asi"),
                    host: PathBuf::from("/a/vicehook.dll"),
                },
                ModEvent::Loaded(PathBuf::from("/b/extra.asi")),
            ]
        );
    }

    #[test]
    fn loads_asi_directly_when_host_fails() {
        let f1 = vec![PathBuf::from("/a/alpha.asi"), PathBuf::from("/a/vicehook.dll")];
        let mut events = Vec::new();
        load_folders(
            vec![f1],
            |p| if p.ends_with("vicehook.dll") { Err(126) } else { Ok(()) },
            |e| events.push(e),
        );
        assert_eq!(
            events,
            vec![
                ModEvent::Failed(PathBuf::from("/a/vicehook.dll"), 126),
                ModEvent::Loaded(PathBuf::from("/a/alpha.asi")),
            ]
        );
    }

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "winmac-mods-test-{label}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("create temp test dir");
        dir
    }

    #[test]
    fn discovers_mixed_case_plugins_and_sorts_case_insensitively() {
        let dir = unique_temp_dir("discover");
        std::fs::write(dir.join("z_second.asi"), b"").unwrap();
        std::fs::write(dir.join("A_first.DLL"), b"").unwrap();
        std::fs::write(dir.join("m_middle.Asi"), b"").unwrap();
        std::fs::write(dir.join("notes.txt"), b"").unwrap();
        std::fs::write(dir.join("no_ext"), b"").unwrap();
        std::fs::create_dir(dir.join("nested")).unwrap();
        std::fs::write(dir.join("nested").join("ignored.asi"), b"").unwrap();

        let files = discover_dir(&dir).expect("existing directory");
        let mut loaded = Vec::new();
        load_folders(vec![files], |_| Ok(()), |ev| {
            if let ModEvent::Loaded(path) = ev {
                loaded.push(path.file_name().unwrap().to_string_lossy().into_owned());
            }
        });
        assert_eq!(loaded, vec!["A_first.DLL", "m_middle.Asi", "z_second.asi"]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn defers_mixed_case_asi_to_mixed_case_host() {
        let dir = unique_temp_dir("mixed-host");
        std::fs::write(dir.join("Alpha.ASI"), b"").unwrap();
        std::fs::write(dir.join("ViceHook.DLL"), b"").unwrap();

        let files = discover_dir(&dir).expect("existing directory");
        let mut events = Vec::new();
        load_folders(vec![files], |_| Ok(()), |ev| events.push(ev));
        assert_eq!(
            events,
            vec![
                ModEvent::Loaded(dir.join("ViceHook.DLL")),
                ModEvent::LeftToHost {
                    asi: dir.join("Alpha.ASI"),
                    host: dir.join("ViceHook.DLL"),
                },
            ]
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn discover_dir_returns_none_for_missing_directory() {
        let missing = std::env::temp_dir().join("winmac-mods-definitely-missing-dir");
        assert_eq!(discover_dir(&missing), None);
    }
}

/// mac: the outside-overlay calls a mod finds on the executable (`GetProcAddress(GetModuleHandle(NULL), ...)`),
/// as ViceHook calls them under WinMac's Metal backend (its WinMac ABI, from the WinMac-flash fork); exported by
/// `winmac.def`. They draw through `winmac_gpu::overlay::external`.
#[cfg(windows)]
mod overlay_exports {
    use std::ffi::c_void;
    use winmac_gpu::overlay::external;

    /// A vertex: position in the drawable's pixels, texture position, colour (ABGR).
    #[repr(C)]
    pub struct Vert {
        x: f32,
        y: f32,
        _u: f32,
        _v: f32,
        _rgba: u32,
    }

    /// A draw: clip (left, top, right, bottom), texture, then which indices.
    #[repr(C)]
    pub struct Cmd {
        _clip: [f32; 4],
        texture: u64,
        elems: u32,
        idx_offset: u32,
        vtx_offset: i32,
        _pad: u32,
    }

    const _: () = assert!(size_of::<Vert>() == 20 && size_of::<Cmd>() == 40);

    #[unsafe(no_mangle)]
    pub extern "C" fn winmac_overlay_register(tick: Option<external::Tick>, user: *mut c_void) -> i32 {
        tick.is_some_and(|tick| external::register(tick, user)) as i32
    }

    /// # Safety
    /// `rgba` is `width * height * 4` readable bytes, or null.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn winmac_overlay_create_texture(width: u32, height: u32, rgba: *const u8) -> u64 {
        if rgba.is_null() {
            return 0;
        }
        // SAFETY: the caller's texels, as the ABI has them.
        external::create(width, height, unsafe { std::slice::from_raw_parts(rgba, width as usize * height as usize * 4) })
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn winmac_overlay_destroy_texture(texture: u64) {
        external::destroy(texture);
    }

    /// # Safety
    /// Each pointer is its count of readable items, or null with a count of 0.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn winmac_overlay_submit(
        _width: f32,
        _height: f32,
        verts: *const Vert,
        vert_count: u32,
        idx: *const u16,
        idx_count: u32,
        cmds: *const Cmd,
        cmd_count: u32,
    ) {
        /// # Safety
        /// `p` is `n` readable items, or null.
        unsafe fn slice<'a, T>(p: *const T, n: u32) -> &'a [T] {
            if p.is_null() || n == 0 { &[] } else { unsafe { std::slice::from_raw_parts(p, n as usize) } }
        }
        // SAFETY: as the caller promises.
        let (verts, idx, cmds) = unsafe { (slice(verts, vert_count), slice(idx, idx_count), slice(cmds, cmd_count)) };
        // The first textured draw, by the box around its vertices.
        let shown = cmds.iter().filter(|c| c.texture != 0).find_map(|c| {
            let at = c.idx_offset as usize;
            let used = idx.get(at..at.checked_add(c.elems as usize)?)?;
            let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for &i in used {
                let v = verts.get(usize::try_from(i64::from(i) + i64::from(c.vtx_offset)).ok()?)?;
                (x0, y0, x1, y1) = (x0.min(v.x), y0.min(v.y), x1.max(v.x), y1.max(v.y));
            }
            (x1 > x0 && y1 > y0).then_some((c.texture, x0, y0, x1, y1))
        });
        external::show(shown);
    }
}
