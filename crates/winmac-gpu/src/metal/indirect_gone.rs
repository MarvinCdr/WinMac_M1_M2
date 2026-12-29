//! `WINMAC_METAL_INDIRECT_ZEROS=1` (off by default; from ZverDVD 0.6.0 and HybridMac, GPL-3.0-or-later): an indirect
//! command whose counts are in memory no wrap of ours holds any more when its list is submitted reads zeros, and so
//! runs nothing. Without it, it reads our scratch (`super::memory::resolve`), where earlier writes to memory that was
//! gone are, and the GPU takes those for a number of groups or vertices.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use super::Handle;

/// The zeros' length ([`super::pages::zeros`]): records longer than that stay on the scratch.
const ZEROS_LEN: u64 = 1 << 16;

fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = crate::switch::on("WINMAC_METAL_INDIRECT_ZEROS");
        if on {
            tracing::info!("WINMAC_METAL_INDIRECT_ZEROS=1: an indirect command without its memory at submission runs nothing");
        }
        on
    })
}

/// Where an indirect command reads its `len` bytes of counts of title address `va`, which the lookup finds at
/// `offset` of `handle`: there, or the zeros where the lookup gave the scratch.
pub(super) fn counts_place(handle: Handle, offset: u64, va: u64, len: u64) -> (Handle, u64) {
    let scratch = || super::pages::scratch().map_or(0, |(scratch, _)| scratch);
    if !on() || len > ZEROS_LEN || (handle != 0 && handle != scratch()) {
        return (handle, offset);
    }
    static GONE: AtomicU64 = AtomicU64::new(0);
    let n = GONE.fetch_add(1, Relaxed) + 1;
    if n.is_power_of_two() {
        tracing::warn!(frame = crate::frame::current(), n, "indirect command without its memory at {va:#x} ({len} bytes): it runs nothing");
    }
    super::pages::zeros().map_or((handle, offset), |zeros| (zeros, 0))
}
