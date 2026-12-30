// Adapted, December 2026, from Florida Driving Sim (GPL-3.0-or-later, see NOTICE).
//! Win64 SEH/VEH-guarded title function invocation (Task 155).
//!
//! Calls a title native handler `extern "system" fn(*mut u8)` inside an assembly
//! trampoline that preserves all Win64 non-volatile registers (`rbx`, `rbp`,
//! `rdi`, `rsi`, `r12..r15`, `xmm6..xmm15`) and records `rsp` in a thread-local
//! cell. A vectored exception handler registered last (`First = 0`) catches
//! hardware faults on that thread, jumps back to the trampoline's fault return,
//! and unwinds any listed recursive title locks back to their pre-call depth.

use std::cell::Cell;
use std::sync::Once;

#[cfg(target_arch = "x86_64")]
std::arch::global_asm!(
    ".section .text,\"xr\"",
    ".p2align 4",
    ".globl winmac_native_guarded",
    ".def winmac_native_guarded; .scl 2; .type 32; .endef",
    ".seh_proc winmac_native_guarded",
    // rcx = handler, rdx = context, r8 = &mut guarded_rsp
    "winmac_native_guarded:",
    "push rbx",
    ".seh_pushreg rbx",
    "push rbp",
    ".seh_pushreg rbp",
    "push rdi",
    ".seh_pushreg rdi",
    "push rsi",
    ".seh_pushreg rsi",
    "push r12",
    ".seh_pushreg r12",
    "push r13",
    ".seh_pushreg r13",
    "push r14",
    ".seh_pushreg r14",
    "push r15",
    ".seh_pushreg r15",
    "sub rsp, 0xC8",
    ".seh_stackalloc 0xC8",
    "movaps [rsp+0x20], xmm6",
    ".seh_savexmm xmm6, 0x20",
    "movaps [rsp+0x30], xmm7",
    ".seh_savexmm xmm7, 0x30",
    "movaps [rsp+0x40], xmm8",
    ".seh_savexmm xmm8, 0x40",
    "movaps [rsp+0x50], xmm9",
    ".seh_savexmm xmm9, 0x50",
    "movaps [rsp+0x60], xmm10",
    ".seh_savexmm xmm10, 0x60",
    "movaps [rsp+0x70], xmm11",
    ".seh_savexmm xmm11, 0x70",
    "movaps [rsp+0x80], xmm12",
    ".seh_savexmm xmm12, 0x80",
    "movaps [rsp+0x90], xmm13",
    ".seh_savexmm xmm13, 0x90",
    "movaps [rsp+0xA0], xmm14",
    ".seh_savexmm xmm14, 0xA0",
    "movaps [rsp+0xB0], xmm15",
    ".seh_savexmm xmm15, 0xB0",
    ".seh_endprologue",
    "mov [r8], rsp",
    "mov rax, rcx",
    "mov rcx, rdx",
    "call rax",
    "xor eax, eax",
    "jmp 2f",
    ".globl winmac_native_guarded_fault",
    "winmac_native_guarded_fault:",
    "mov eax, 1",
    "2:",
    "movaps xmm6, [rsp+0x20]",
    "movaps xmm7, [rsp+0x30]",
    "movaps xmm8, [rsp+0x40]",
    "movaps xmm9, [rsp+0x50]",
    "movaps xmm10, [rsp+0x60]",
    "movaps xmm11, [rsp+0x70]",
    "movaps xmm12, [rsp+0x80]",
    "movaps xmm13, [rsp+0x90]",
    "movaps xmm14, [rsp+0xA0]",
    "movaps xmm15, [rsp+0xB0]",
    "add rsp, 0xC8",
    "pop r15",
    "pop r14",
    "pop r13",
    "pop r12",
    "pop rsi",
    "pop rdi",
    "pop rbp",
    "pop rbx",
    "ret",
    ".seh_endproc",
);

#[cfg(target_arch = "x86_64")]
unsafe extern "C" {
    fn winmac_native_guarded(handler: usize, context: *mut u8, rsp_slot: *mut u64) -> u32;
    static winmac_native_guarded_fault: u8;
}

/// Encodes the Win64 `winmac_native_guarded` trampoline as raw x86-64 machine code
/// (`(bytes, fault_label_offset)`). Used on `arm64ec` where `global_asm!` is
/// ARM64 while title handlers and VEH `CONTEXT.{Rsp,Rip}` are x86-64.
#[cfg(any(not(target_arch = "x86_64"), test))]
fn encode_native_guarded_stub() -> (Vec<u8>, usize) {
    let mut c = Vec::with_capacity(256);
    // push rbx, rbp, rdi, rsi, r12..r15 (8 * 8 = 64 B)
    c.extend_from_slice(&[
        0x53, 0x55, 0x57, 0x56, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57,
    ]);
    // sub rsp, 0xC8 (keeps 16-byte alignment: 8 + 64 + 0xC8 = 0x110)
    c.extend_from_slice(&[0x48, 0x81, 0xEC, 0xC8, 0x00, 0x00, 0x00]);
    // Save xmm6..xmm15 at [rsp+0x20 .. rsp+0xB0] using movups (safe under any alignment).
    for i in 0u8..10 {
        let reg = 6 + i;
        let disp = (0x20u32 + u32::from(i) * 16) as i32;
        if reg >= 8 {
            c.push(0x44); // REX.R
        }
        let low = reg & 7;
        // movups [rsp + disp], xmm{reg}
        if disp <= 0x7F {
            c.extend_from_slice(&[0x0F, 0x11, 0x44 | (low << 3), 0x24, disp as u8]);
        } else {
            c.extend_from_slice(&[0x0F, 0x11, 0x84 | (low << 3), 0x24]);
            c.extend_from_slice(&disp.to_le_bytes());
        }
    }
    // mov [r8], rsp
    c.extend_from_slice(&[0x49, 0x89, 0x20]);
    // mov rax, rcx ; mov rcx, rdx ; call rax
    c.extend_from_slice(&[0x48, 0x89, 0xC8, 0x48, 0x89, 0xD1, 0xFF, 0xD0]);
    // xor eax, eax ; jmp +5 (skip `mov eax, 1`)
    c.extend_from_slice(&[0x31, 0xC0, 0xEB, 0x05]);
    let fault_off = c.len();
    // mov eax, 1
    c.extend_from_slice(&[0xB8, 0x01, 0x00, 0x00, 0x00]);
    // Restore xmm6..xmm15 from [rsp+0x20 .. rsp+0xB0].
    for i in 0u8..10 {
        let reg = 6 + i;
        let disp = (0x20u32 + u32::from(i) * 16) as i32;
        if reg >= 8 {
            c.push(0x44); // REX.R
        }
        let low = reg & 7;
        // movups xmm{reg}, [rsp + disp]
        if disp <= 0x7F {
            c.extend_from_slice(&[0x0F, 0x10, 0x44 | (low << 3), 0x24, disp as u8]);
        } else {
            c.extend_from_slice(&[0x0F, 0x10, 0x84 | (low << 3), 0x24]);
            c.extend_from_slice(&disp.to_le_bytes());
        }
    }
    // add rsp, 0xC8 ; pop r15..r12, rsi, rdi, rbp, rbx ; ret
    c.extend_from_slice(&[
        0x48, 0x81, 0xC4, 0xC8, 0x00, 0x00, 0x00, 0x41, 0x5F, 0x41, 0x5E, 0x41, 0x5D, 0x41, 0x5C,
        0x5E, 0x5F, 0x5D, 0x5B, 0xC3,
    ]);
    (c, fault_off)
}

#[cfg(not(target_arch = "x86_64"))]
fn guarded_stub_addrs() -> (usize, usize) {
    use std::sync::OnceLock;
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READ, PAGE_READWRITE, VirtualAlloc, VirtualProtect,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    static STUB: OnceLock<(usize, usize)> = OnceLock::new();
    *STUB.get_or_init(|| {
        let (code, fault_off) = encode_native_guarded_stub();
        // SAFETY: allocates a private executable page for the x86-64 VEH trampoline.
        unsafe {
            let mem = VirtualAlloc(
                std::ptr::null(),
                4096,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            ) as *mut u8;
            assert!(!mem.is_null(), "VirtualAlloc failed for winmac_native_guarded stub");
            std::ptr::copy_nonoverlapping(code.as_ptr(), mem, code.len());
            let mut old = 0;
            VirtualProtect(mem.cast(), 4096, PAGE_EXECUTE_READ, &mut old);
            FlushInstructionCache(GetCurrentProcess(), mem.cast(), code.len());
            (mem as usize, mem as usize + fault_off)
        }
    })
}

#[inline]
fn fault_return_rip() -> u64 {
    #[cfg(target_arch = "x86_64")]
    {
        std::ptr::addr_of!(winmac_native_guarded_fault) as u64
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        guarded_stub_addrs().1 as u64
    }
}

#[inline]
unsafe fn invoke_native_guarded(handler: usize, context: *mut u8, rsp_slot: *mut u64) -> u32 {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: caller upholds `winmac_native_guarded` preconditions.
    unsafe {
        winmac_native_guarded(handler, context, rsp_slot)
    }
    #[cfg(not(target_arch = "x86_64"))]
    // SAFETY: `guarded_stub_addrs().0` is an x86-64 Win64 stub executed via ARM64EC exit thunk.
    unsafe {
        let f: unsafe extern "C" fn(usize, *mut u8, *mut u64) -> u32 =
            std::mem::transmute(guarded_stub_addrs().0);
        f(handler, context, rsp_slot)
    }
}

thread_local! {
    static GUARDED_RSP: Cell<u64> = const { Cell::new(0) };
    static LAST_FAULT: Cell<(u32, u64)> = const { Cell::new((0, 0)) };
}

/// Hardware exception caught during [`call`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fault {
    pub code: u32,
    pub address: u64,
}

impl Fault {
    /// Human-readable fault description with `title+<rva>` when inside the image.
    pub fn describe(&self, base: usize, image_size: usize) -> String {
        let kind = match self.code {
            0xC000_0005 => "access_violation",
            0x8000_0003 => "breakpoint",
            0xC000_001D => "illegal_instruction",
            0xC000_0094 => "divide_by_zero",
            0xC000_0409 => "fail_fast",
            0xC000_0006 => "in_page_error",
            _ => "fault",
        };
        let at = self.address as usize;
        if at >= base && at < base.saturating_add(image_size) {
            format!("{kind} ({:#x}) at title+{:#x}", self.code, at - base)
        } else {
            format!("{kind} ({:#x}) at {at:#x}", self.code)
        }
    }
}

fn ensure_veh_installed() {
    use windows_sys::Win32::Foundation::{
        EXCEPTION_ACCESS_VIOLATION, EXCEPTION_ARRAY_BOUNDS_EXCEEDED, EXCEPTION_BREAKPOINT,
        EXCEPTION_DATATYPE_MISALIGNMENT, EXCEPTION_ILLEGAL_INSTRUCTION, EXCEPTION_IN_PAGE_ERROR,
        EXCEPTION_INT_DIVIDE_BY_ZERO, EXCEPTION_PRIV_INSTRUCTION, NTSTATUS,
        STATUS_FAIL_FAST_EXCEPTION, STATUS_STACK_BUFFER_OVERRUN,
    };
    use windows_sys::Win32::System::Diagnostics::Debug::{
        AddVectoredExceptionHandler, EXCEPTION_CONTINUE_EXECUTION, EXCEPTION_CONTINUE_SEARCH,
        EXCEPTION_POINTERS,
    };

    unsafe extern "system" fn handler(info: *mut EXCEPTION_POINTERS) -> i32 {
        let rsp = GUARDED_RSP.with(Cell::get);
        if rsp == 0 || info.is_null() {
            return EXCEPTION_CONTINUE_SEARCH;
        }
        // SAFETY: OS exception dispatch provides valid ExceptionRecord & ContextRecord.
        unsafe {
            let record = &*(*info).ExceptionRecord;
            let code = record.ExceptionCode;
            const HANDLED: &[NTSTATUS] = &[
                EXCEPTION_ACCESS_VIOLATION,
                EXCEPTION_IN_PAGE_ERROR,
                EXCEPTION_ILLEGAL_INSTRUCTION,
                EXCEPTION_PRIV_INSTRUCTION,
                EXCEPTION_INT_DIVIDE_BY_ZERO,
                EXCEPTION_ARRAY_BOUNDS_EXCEEDED,
                EXCEPTION_DATATYPE_MISALIGNMENT,
                EXCEPTION_BREAKPOINT,
                STATUS_STACK_BUFFER_OVERRUN,
                STATUS_FAIL_FAST_EXCEPTION,
            ];
            if !HANDLED.contains(&code) {
                return EXCEPTION_CONTINUE_SEARCH;
            }
            LAST_FAULT.with(|f| f.set((code as u32, record.ExceptionAddress as u64)));
            GUARDED_RSP.with(|g| g.set(0));
            let ctx = &mut *(*info).ContextRecord;
            ctx.Rsp = rsp;
            ctx.Rip = fault_return_rip();
            EXCEPTION_CONTINUE_EXECUTION
        }
    }

    static INSTALLED: Once = Once::new();
    INSTALLED.call_once(|| {
        // SAFETY: First = 0 places this handler last so write-watch and entity_test
        // handlers run first.
        unsafe {
            AddVectoredExceptionHandler(0, Some(handler));
        }
    });
}

fn lock_depth(lock_addr: usize) -> u32 {
    if lock_addr == 0 {
        return 0;
    }
    // SAFETY: caller provides a valid title recursive lock global (`+0` owner/tid, `+0x10` depth).
    unsafe {
        let word = (lock_addr as *const u64).read_volatile();
        let tid = windows_sys::Win32::System::Threading::GetCurrentThreadId();
        if (word >> 32) as u32 == tid {
            ((lock_addr + 0x10) as *const u32).read_volatile()
        } else {
            0
        }
    }
}

unsafe fn unwind_lock(lock_addr: usize, unlock_fn: usize, depth_before: u32) {
    if lock_addr == 0 || unlock_fn == 0 {
        return;
    }
    // SAFETY: title's recursive lock leave function (`fn(lock)`).
    let leave: extern "system" fn(usize) = unsafe { std::mem::transmute(unlock_fn) };
    for _ in 0..16 {
        if lock_depth(lock_addr) <= depth_before {
            return;
        }
        leave(lock_addr);
    }
}

/// Invokes `handler(context)` under VEH protection. On hardware fault, unwinds
/// every lock in `locks` (up to 8) back to its pre-call recursion depth using
/// `unlock_fn` and returns `Err(Fault)`.
///
/// # Safety
/// `handler` must be a valid Win64 `extern "system" fn(*mut u8)` and `locks`
/// must point to valid title recursive-lock globals paired with `unlock_fn`.
pub unsafe fn call(
    handler: usize,
    context: *mut u8,
    locks: &[usize],
    unlock_fn: usize,
) -> Result<(), Fault> {
    ensure_veh_installed();
    let mut depths_before = [0u32; 8];
    for (dst, &lock) in depths_before.iter_mut().zip(locks.iter()) {
        *dst = lock_depth(lock);
    }
    let faulted = GUARDED_RSP.with(|slot| {
        // SAFETY: trampoline saves/restores non-volatile state and calls `handler(context)`.
        let rc = unsafe { invoke_native_guarded(handler, context, slot.as_ptr()) };
        slot.set(0);
        rc
    });
    if faulted == 0 {
        return Ok(());
    }
    for (&lock, &before) in locks.iter().zip(depths_before.iter()).rev() {
        // SAFETY: unwinds locks still held by this thread after the faulted call.
        unsafe { unwind_lock(lock, unlock_fn, before) };
    }
    let (code, address) = LAST_FAULT.with(Cell::get);
    Err(Fault { code, address })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_guarded_stub_layout_matches_veh_fault_contract() {
        let (code, fault_off) = encode_native_guarded_stub();
        // Starts with push rbx..r15 + sub rsp, 0xC8.
        assert_eq!(
            &code[..19],
            &[
                0x53, 0x55, 0x57, 0x56, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57, 0x48, 0x81,
                0xEC, 0xC8, 0x00, 0x00, 0x00,
            ]
        );
        // Normal path jumps directly over `mov eax, 1` (`0xB8 0x01 0x00 0x00 0x00`).
        assert_eq!(&code[fault_off - 4..fault_off], &[0x31, 0xC0, 0xEB, 0x05]);
        assert_eq!(&code[fault_off..fault_off + 5], &[0xB8, 0x01, 0x00, 0x00, 0x00]);
        // Ends with pop r15..rbx + ret.
        assert!(code.ends_with(&[
            0x48, 0x81, 0xC4, 0xC8, 0x00, 0x00, 0x00, 0x41, 0x5F, 0x41, 0x5E, 0x41, 0x5D, 0x41,
            0x5C, 0x5E, 0x5F, 0x5D, 0x5B, 0xC3,
        ]));
    }
}
