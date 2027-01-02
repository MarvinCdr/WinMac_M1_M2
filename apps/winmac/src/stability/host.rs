// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
//! What the fixes beside this file use of `winmac_loader::detour`, by the names and the contracts they were written for:
//! every place is compared by a hash of its bytes before anything is written.

use std::sync::atomic::{AtomicUsize, Ordering};

use winmac_loader::DetourError;

/// The `len` bytes at `site`, when `hash` (16 hex digits of their BLAKE3) was made from them.
///
/// # Safety
/// `len` readable bytes at `site`.
pub unsafe fn read_verified_bytes(site: usize, len: usize, hash: &str) -> Result<Vec<u8>, DetourError> {
    // SAFETY: by contract.
    let found = unsafe { std::slice::from_raw_parts(site as *const u8, len) };
    if blake3::hash(found).to_hex()[..16] != *hash {
        return Err(DetourError::OtherCode(site));
    }
    Ok(found.to_vec())
}

/// `code` in an executable page of its own within reach of `near`; never freed.
pub fn place_near_code(near: usize, code: &[u8]) -> Result<usize, DetourError> {
    use core::ffi::c_void;
    const PAGE_EXECUTE_READ: u32 = 0x20;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn VirtualProtect(addr: *mut c_void, size: usize, prot: u32, old: *mut u32) -> i32;
        fn FlushInstructionCache(process: *mut c_void, base: *const c_void, size: usize) -> i32;
        fn GetCurrentProcess() -> *mut c_void;
    }

    const PAGE: usize = 0x1000;
    if code.is_empty() || code.len() > PAGE {
        return Err(DetourError::Length(code.len()));
    }
    let page = winmac_loader::near_data(near, PAGE)?;
    // SAFETY: a fresh page of ours, filled before anything runs it.
    unsafe {
        std::ptr::copy_nonoverlapping(code.as_ptr(), page as *mut u8, code.len());
        let mut old = 0;
        if VirtualProtect(page as *mut _, PAGE, PAGE_EXECUTE_READ, &mut old) == 0 {
            return Err(DetourError::Protect(page));
        }
        FlushInstructionCache(GetCurrentProcess(), page as *const _, code.len());
    }
    Ok(page)
}

/// Writes `bytes` at `site`, whatever is there: only to put back what a fix half placed took.
///
/// # Safety
/// `site` is mapped code no thread is executing.
pub unsafe fn write_code_bytes(site: usize, bytes: &[u8]) -> bool {
    // SAFETY: by contract.
    unsafe {
        let now = std::slice::from_raw_parts(site as *const u8, bytes.len()).to_vec();
        winmac_loader::patch(site, &now, bytes).is_ok()
    }
}

/// `new` over the bytes at `site` that `hash` was made from.
///
/// # Safety
/// As `winmac_loader::patch`.
pub unsafe fn patch_bytes_hashed(site: usize, hash: &str, new: &[u8]) -> Result<(), DetourError> {
    // SAFETY: by contract.
    unsafe { winmac_loader::patch(site, &read_verified_bytes(site, new.len(), hash)?, new) }
}

/// A call (`opcode` E8) or jump (E9) to `stub`, in a page of ours, over the `len` bytes at `site`; `rest` fills what is left.
unsafe fn stub_hashed(site: usize, len: usize, hash: &str, stub: &[u8], opcode: u8, rest: u8) -> Result<(), DetourError> {
    if len < 5 {
        return Err(DetourError::Length(len));
    }
    // SAFETY: by contract.
    let old = unsafe { read_verified_bytes(site, len, hash)? };
    let at = place_near_code(site, stub)?;
    let to = i32::try_from(at as i64 - (site as i64 + 5)).map_err(|_| DetourError::Reach(at))?;
    let mut new = vec![rest; len];
    new[0] = opcode;
    new[1..5].copy_from_slice(&to.to_le_bytes());
    // SAFETY: by contract.
    unsafe { winmac_loader::patch(site, &old, &new) }
}

/// Calls `stub` (ends in `ret`) in place of the `len` bytes at `site`.
///
/// # Safety
/// As `winmac_loader::call_stub`.
pub unsafe fn hook_call_stub_hashed(site: usize, len: usize, hash: &str, stub: &[u8]) -> Result<(), DetourError> {
    // SAFETY: by contract.
    unsafe { stub_hashed(site, len, hash, stub, 0xE8, 0x90) }
}

/// Jumps to `stub` (leaves by a jump of its own) in place of the `len` bytes at `site`.
///
/// # Safety
/// The bytes are whole instructions entered only at the first; no thread is executing them.
pub unsafe fn hook_jump_stub_hashed(site: usize, len: usize, hash: &str, stub: &[u8]) -> Result<(), DetourError> {
    // SAFETY: by contract.
    unsafe { stub_hashed(site, len, hash, stub, 0xE9, 0xCC) }
}

/// The direct call at `site` calls `target`.
///
/// # Safety
/// As `winmac_loader::call_site`.
pub unsafe fn hook_call_site_hashed(site: usize, hash: &str, target: usize) -> Result<(), DetourError> {
    // SAFETY: by contract.
    unsafe {
        let old: [u8; 5] = read_verified_bytes(site, 5, hash)?.try_into().expect("five bytes");
        winmac_loader::call_site(site, &old, target)
    }
}

/// `hook` in place of the function at `entry` for good.
///
/// # Safety
/// As `winmac_loader::replace`.
pub unsafe fn hook_replace_hashed(entry: usize, len: usize, hash: &str, hook: usize) -> Result<(), DetourError> {
    // SAFETY: by contract.
    unsafe { winmac_loader::replace(entry, &read_verified_bytes(entry, len, hash)?, hook) }
}

/// `hook` in place of the function at `entry`; gives what to call for the function as it was.
///
/// # Safety
/// As `winmac_loader::detour`.
pub unsafe fn hook_detour_hashed(entry: usize, len: usize, hash: &str, hook: usize) -> Result<usize, DetourError> {
    let original = AtomicUsize::new(0);
    // SAFETY: by contract.
    unsafe { winmac_loader::detour(entry, &read_verified_bytes(entry, len, hash)?, &[], hook, &original)? };
    Ok(original.load(Ordering::Acquire))
}
