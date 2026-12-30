// Adapted, December 2026, from Florida Driving Sim (GPL-3.0-or-later, see NOTICE).
//! Host keyboard, first-pad, and typed-text bridge for Mod API v4 (Task 155).
//!
//! `gameinput.rs` feeds real host keyboard states and pad slot 0 here on every
//! 8 ms poll *before* applying mod input suppression, so mods continue to read
//! navigation keys and controller buttons while holding [`set_capture`].
//! `lifecycle.rs` forwards `WM_CHAR` messages here whenever [`text_wanted`] is
//! active so chat boxes and name prompts receive layout-aware Unicode text.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Maximum queued typed characters before dropping overflow.
const MAX_TYPED_CHARS: usize = 512;

/// First host gamepad snapshot matching `larp_mod_api::RawPad` bit layout.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadSnapshot {
    pub connected: bool,
    pub buttons: u32,
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub left_x: f32,
    pub left_y: f32,
    pub right_x: f32,
    pub right_y: f32,
}

/// Snapshot taken at the start of each Mod API v4 tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Seen {
    /// Virtual keys currently held down (bit `vk` in `down[vk / 64]`).
    pub down: [u64; 4],
    /// Virtual keys that transitioned up -> down since the previous [`take`].
    pub pressed: [u64; 4],
    /// Pad buttons that transitioned up -> down since the previous [`take`].
    pub pad_pressed: u32,
    /// Latest snapshot of host pad slot 0.
    pub pad: PadSnapshot,
}

struct InputState {
    seen: Seen,
    pad_held: u32,
}

static INPUT: Mutex<InputState> = Mutex::new(InputState {
    seen: Seen {
        down: [0; 4],
        pressed: [0; 4],
        pad_pressed: 0,
        pad: PadSnapshot {
            connected: false,
            buttons: 0,
            left_trigger: 0.0,
            right_trigger: 0.0,
            left_x: 0.0,
            left_y: 0.0,
            right_x: 0.0,
            right_y: 0.0,
        },
    },
    pad_held: 0,
});

/// Active `capture_input` hold count across loaded Mod API v4 plugins.
static CAPTURE_COUNT: AtomicU32 = AtomicU32::new(0);
/// Active `want_text` hold count across loaded Mod API v4 plugins.
static TEXT_WANTED_COUNT: AtomicU32 = AtomicU32::new(0);
/// Online is on: only then are the keys and the pad copied.
static WATCHING: AtomicBool = AtomicBool::new(false);
struct TypedQueue {
    chars: Vec<char>,
    pending_high_surrogate: Option<u16>,
}

static TYPED: Mutex<TypedQueue> = Mutex::new(TypedQueue {
    chars: Vec::new(),
    pending_high_surrogate: None,
});

/// Records the raw held virtual keys from the latest host input poll.
pub fn observe_keys(virtual_keys: impl IntoIterator<Item = u8>) {
    let mut down = [0u64; 4];
    for vk in virtual_keys {
        down[usize::from(vk) / 64] |= 1u64 << (vk % 64);
    }
    let mut state = INPUT.lock().unwrap_or_else(|e| e.into_inner());
    let prev_down = state.seen.down;
    for (pressed, (cur, prev)) in state.seen.pressed.iter_mut().zip(down.into_iter().zip(prev_down)) {
        *pressed |= cur & !prev;
    }
    state.seen.down = down;
}

/// Records the raw state of host pad slot 0 from the latest input poll.
pub fn observe_pad(pad: Option<PadSnapshot>) {
    let pad = pad.unwrap_or_default();
    let mut state = INPUT.lock().unwrap_or_else(|e| e.into_inner());
    state.seen.pad_pressed |= pad.buttons & !state.pad_held;
    state.pad_held = pad.buttons;
    state.seen.pad = pad;
}

/// Returns the latest observed input and clears edge-triggered press bits.
pub fn take() -> Seen {
    let mut state = INPUT.lock().unwrap_or_else(|e| e.into_inner());
    let seen = state.seen;
    state.seen.pressed = [0; 4];
    state.seen.pad_pressed = 0;
    seen
}

/// Adds (`on == true`) or releases (`on == false`) an input-capture hold.
pub fn set_capture(on: bool) {
    if on {
        CAPTURE_COUNT.fetch_add(1, Ordering::AcqRel);
    } else {
        let _ = CAPTURE_COUNT.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_sub(1));
    }
}

/// Copies the keys and the pad from now on.
pub fn watch() {
    WATCHING.store(true, Ordering::Release);
}

#[inline]
pub fn watching() -> bool {
    WATCHING.load(Ordering::Acquire)
}

/// True while any Mod API v4 plugin captures input away from GTA VI.
#[inline]
pub fn captured() -> bool {
    CAPTURE_COUNT.load(Ordering::Acquire) > 0
}

/// Adds (`on == true`) or releases (`on == false`) a typed-text subscription.
/// Clears buffered characters when the last subscriber turns text off.
pub fn set_text_wanted(on: bool) {
    if on {
        TEXT_WANTED_COUNT.fetch_add(1, Ordering::AcqRel);
    } else if TEXT_WANTED_COUNT
        .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_sub(1))
        == Ok(1)
    {
        let mut q = TYPED.lock().unwrap_or_else(|e| e.into_inner());
        q.chars.clear();
        q.pending_high_surrogate = None;
    }
}

/// True while any Mod API v4 plugin wants typed Unicode characters.
#[inline]
pub fn text_wanted() -> bool {
    TEXT_WANTED_COUNT.load(Ordering::Acquire) > 0
}

/// Handles one UTF-16 code unit from Win32 `WM_CHAR` (handling surrogate pairs
/// and filtering control characters other than Enter/Backspace/Escape/Tab).
pub fn note_wm_char(utf16_unit: u16, ctrl_held: bool) {
    if !text_wanted() {
        return;
    }
    let mut q = TYPED.lock().unwrap_or_else(|e| e.into_inner());
    if (0xD800..=0xDBFF).contains(&utf16_unit) {
        q.pending_high_surrogate = Some(utf16_unit);
        return;
    }
    let ch = if (0xDC00..=0xDFFF).contains(&utf16_unit) {
        let Some(hi) = q.pending_high_surrogate.take() else {
            return;
        };
        let scalar = 0x1_0000 + ((u32::from(hi - 0xD800) << 10) | u32::from(utf16_unit - 0xDC00));
        char::from_u32(scalar)
    } else {
        q.pending_high_surrogate = None;
        char::from_u32(u32::from(utf16_unit))
    };
    let Some(c) = ch else {
        return;
    };
    if ctrl_held && c.is_control() {
        return;
    }
    if (!c.is_control() || matches!(c, '\r' | '\u{8}' | '\u{1b}' | '\t'))
        && q.chars.len() < MAX_TYPED_CHARS
    {
        q.chars.push(c);
    }
}

/// Drains all typed characters queued since the previous call.
pub fn take_typed() -> Vec<char> {
    let mut q = TYPED.lock().unwrap_or_else(|e| e.into_inner());
    std::mem::take(&mut q.chars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_and_pad_edges_accumulate_until_taken() {
        observe_keys([0x77u8]); // F8 down
        observe_keys([]);
        observe_pad(Some(PadSnapshot {
            connected: true,
            buttons: 0x0840, // RB + D-pad Up
            ..Default::default()
        }));
        observe_pad(Some(PadSnapshot {
            connected: true,
            buttons: 0x0800,
            ..Default::default()
        }));
        let seen = take();
        assert_ne!(seen.pressed[1] & (1u64 << (0x77 % 64)), 0);
        assert_eq!(seen.down, [0; 4]);
        assert_eq!(seen.pad_pressed, 0x0840);
        assert!(seen.pad.connected);
        assert_eq!(seen.pad.buttons, 0x0800);

        let next = take();
        assert_eq!(next.pressed, [0; 4]);
        assert_eq!(next.pad_pressed, 0);
    }

    #[test]
    fn wm_char_queues_text_surrogates_and_control_keys_when_wanted() {
        // Ignored when nobody wants text.
        note_wm_char(b'a' as u16, false);
        assert!(take_typed().is_empty());

        set_text_wanted(true);
        note_wm_char(b'H' as u16, false);
        note_wm_char(b'i' as u16, false);
        note_wm_char(0x000D, false); // Enter
        note_wm_char(0x0008, false); // Backspace
        note_wm_char(0x001B, false); // Escape
        note_wm_char(0x0009, false); // Tab
        note_wm_char(0x0003, true); // Ctrl+C filtered
        note_wm_char(0x0008, true); // Ctrl+H filtered
        // U+1F697 AUTOMOBILE surrogate pair: 0xD83D 0xDE97
        note_wm_char(0xD83D, false);
        note_wm_char(0xDE97, false);
        assert_eq!(
            take_typed(),
            vec!['H', 'i', '\r', '\u{8}', '\u{1b}', '\t', '\u{1F697}']
        );
        assert!(take_typed().is_empty());

        note_wm_char(b'x' as u16, false);
        set_text_wanted(false);
        assert!(take_typed().is_empty());
    }
}
