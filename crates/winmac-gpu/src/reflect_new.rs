//! `WINMAC_REFLECT_NEW=<0|1|2>` and `WINMAC_REFLECT_MOST=<thousands of rays>` (both off unless set): how many reflection
//! rays a heavy frame may trace, by the title's own ray budget.
//!
//! The title gives each 8x8 pixels a share of a budget of rays a frame: all their pixels, three of four, half or a quarter
//! get a ray of their own (its levels 3, 2, 1 and 0), and the others take a neighbour's (`CS_RayBudgeting_Cull_RayBinning`,
//! `CS_RayBudgeting_Fill`). `WINMAC_REFLECT_MOST` lowers the budget: a frame that asks for fewer rays is as it was.
//!
//! A pixel that was not on screen a frame ago, or was hidden, always gets a ray, whatever the budget says. With
//! `WINMAC_REFLECT_NEW` it gets the budget's level or this one, whichever is more. Pixels with a past are as they were.
//!
//! The program is changed ([`edits`]) to take both from the bits of its constant above the kind of ray (0 to 2) it holds:
//! bits 8 and 9 the level (the title's is 3), bits 16 to 31 the upper half of the budget as a float (infinity: the
//! title's). So `WINMAC_REFLECT_NEW_AB=<seconds>` (a diagnostic) changes to the title's own and back by turns with one program.

use std::sync::OnceLock;
#[cfg(windows)]
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// `CS_RayBudgeting_Cull_RayBinning`, the form the title runs.
const CULL: &str = "03e3e26783a5799b";
/// The user data register with the kind of ray.
#[cfg(windows)]
pub(crate) const WORD: u32 = 6;

fn number(name: &str) -> Option<u32> {
    std::env::var(name).ok()?.trim().parse().ok()
}

/// The least level of a pixel with no past, and the most rays a frame; `None` with neither switch.
fn asked_for() -> Option<(u32, f32)> {
    static ASKED: OnceLock<Option<(u32, f32)>> = OnceLock::new();
    *ASKED.get_or_init(|| {
        let level = number("WINMAC_REFLECT_NEW").filter(|l| *l <= 2);
        let most = number("WINMAC_REFLECT_MOST").filter(|m| *m > 0);
        (level.is_some() || most.is_some())
            .then(|| (level.unwrap_or(3), most.map_or(f32::INFINITY, |m| m as f32 * 1000.0)))
    })
}

/// The kind of ray with a level and a budget above it. The budget loses its lower 16 bits (less than 1 %).
#[cfg(any(windows, test))]
fn packed(kind: u32, (level, most): (u32, f32)) -> u32 {
    kind & 3 | level << 8 | most.to_bits() & 0xFFFF_0000
}

type Words = &'static [u32];

/// The code words changed: old, new. `v12` is the budget's level, below 3 here.
const EDITS: [(Words, Words); 5] = [
    // Two v_nop with literals (12 bytes each) before the first s_inst_prefetch.
    (&[0xD580_DE3A, 0x03FF_694D, 0x02EF_0F14, 0xD580_C3CF, 0x03FF_812E, 0xBE63_C3AA], &[
        0x93BA_FF06, 0x0002_0008, // s_bfe_u32 s58, s6, 0x20008
        0x873B_FF06, 0xFFFF_0000, // s_and_b32 s59, s6, 0xffff0000
        0x8706_8306, // s_and_b32 s6, s6, 3
        0xBF80_0000, // s_nop 0
    ]),
    // s_waitcnt before v_mul_legacy_f32 v13, s8, v13 clamp: the budget (s8) over the rays asked for. The translator
    // drops waits; positive floats order as their bits do.
    (&[0xBF8C_C07F, 0xD507_800D, 0x0002_1A08], &[0x8388_3B08, 0xD507_800D, 0x0002_1A08]), // s_min_u32 s8, s8, s59
    // v_mov_b32 v10, 3: off the screen a frame ago.
    (&[0x7E14_0283, 0x0E10_1026], &[0x2814_183A, 0x0E10_1026]), // v_max_u32 v10, s58, v12
    // The same again, of the lanes that go on and use v10 for other things.
    (&[0x7E14_0283, 0x8784_046A], &[0x2824_183A, 0x8784_046A]), // v_max_u32 v18, s58, v12
    // v_cndmask_b32 v10, 3, v12, vcc: hidden a frame ago.
    (&[0x0214_1883], &[0x0214_1912]), // v_cndmask_b32 v10, v18, v12, vcc
];

/// The changes of the program whose container has the BLAKE3 `hash`, if it is the one and the switch asks.
pub(crate) fn edits(hash: &str) -> Option<&'static [(Words, Words)]> {
    (asked() && hash.starts_with(CULL)).then_some(&EDITS)
}

pub(crate) fn asked() -> bool {
    asked_for().is_some()
}

/// The constant program `hash` gets where the title gives `kind`.
#[cfg(windows)]
pub(crate) fn constant(hash: &str, kind: u32) -> u32 {
    match asked_for() {
        Some(asked) if hash == CULL => packed(kind, if own_turn() { (3, f32::INFINITY) } else { asked }),
        _ => kind,
    }
}

#[cfg(windows)]
fn own_turn() -> bool {
    static EVERY: OnceLock<u64> = OnceLock::new();
    static FROM: OnceLock<std::time::Instant> = OnceLock::new();
    static TURN: AtomicU64 = AtomicU64::new(u64::MAX);
    let every = *EVERY.get_or_init(|| std::env::var("WINMAC_REFLECT_NEW_AB").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0));
    let turn = FROM.get_or_init(std::time::Instant::now).elapsed().as_secs().checked_div(every).unwrap_or(0);
    let own = turn % 2 == 1;
    if TURN.swap(turn, Relaxed) != turn {
        tracing::info!("WINMAC_REFLECT_NEW: turn {turn}: {}", if own { "every new pixel" } else { "limited" });
    }
    own
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_keep_the_programs_length() {
        assert!(EDITS.iter().all(|(old, new)| old.len() == new.len() && old != new));
    }

    #[test]
    fn the_constant_holds_the_kind_the_level_and_the_budget() {
        let c = packed(2, (1, 60_000.0));
        assert_eq!((c & 3, c >> 8 & 3), (2, 1));
        let budget = f32::from_bits(c & 0xFFFF_0000);
        assert!(budget <= 60_000.0 && budget > 59_400.0);
        assert_eq!(f32::from_bits(packed(0, (3, f32::INFINITY)) & 0xFFFF_0000), f32::INFINITY);
    }
}
