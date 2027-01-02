// WinMac by sahib453 and the WinMac contributors, https://github.com/sahib453/WinMac. GPL-3.0-or-later, credit required: see NOTICE.
//! Four more faults of the title, found by Florida Driving Sim (commits 464f833 and feeb231, GPL-3.0-or-later, see NOTICE);
//! each was read again in the supported build before it was taken.
//!
//! - **Lists of what to give back** ([`LISTS`]). Everything of two kinds that goes in a frame is written down in a list of
//!   40,000 places, two frames each, and nobody asks whether there is room. Right behind each list are how many entries its
//!   frames have, and behind the second the number of the frame: one entry too many, and the next ones land anywhere. Here
//!   they get 262,144 places in memory of ours (only what is used of it takes room).
//! - **What a vehicle's wheels touch** ([`LET_GO`]). Two threads may let go of it at once. The title reads the address, ends
//!   the object and only then forgets the address, so both end it. Here whoever takes the address first ends it.
//! - **Memory refused while streaming** ([`REFUSED`]). After a few refusals in a row the title stops at a breakpoint for its
//!   makers, one byte ahead of the jump that goes on as if nothing were wrong. That byte does nothing here.
//! - **Things drawn beside where they are** ([`BESIDE`]). How far a thing moved is worked out as where it is now less where
//!   its drawing was. Goods on a shelf are drawn beside their own place, so they seem to move without end, and the light
//!   that rays found on them starts anew each frame: it flickers. Here those are compared with where their drawing is.

use std::sync::atomic::{AtomicUsize, Ordering::*};

#[cfg(windows)]
use super::{
    game::{EntryCheck, RefCheck, verify_entries, verify_refs},
    host,
};

const PLACES: usize = 1 << 18;
/// A frame's part of a list: eight bytes, then the places.
const fn frame_bytes(places: usize) -> usize {
    8 + 4 * places
}

/// The seven bytes of `lea reg, [rip + d]` or `imul reg, reg, d` with another `d`.
fn with_last_four(code: [u8; 7], value: i32) -> [u8; 7] {
    let mut out = code;
    out[3..].copy_from_slice(&value.to_le_bytes());
    out
}

#[cfg(windows)]
const fn at(name: &'static str, rva: usize, len: usize, hash: &'static str) -> EntryCheck {
    EntryCheck { name, rva, len, hash }
}
#[cfg(windows)]
const fn lea(rva: usize, op: &'static [u8], target_rva: usize) -> RefCheck {
    RefCheck { name: "release list", rva, insn_len: 7, disp_offset: 3, op, target_rva }
}

/// Where each list's address is taken, and where a frame's length is multiplied: one of each for writing, one for reading.
#[cfg(windows)]
const LISTS: [([EntryCheck; 2], [EntryCheck; 2]); 2] = [
    (
        [at("pools: write", 0x000b_44b5, 7, "fc54739fbc6baa76"), at("pools: read", 0x0524_4dc6, 7, "14f60b42acf4785e")],
        [at("pools: write frame", 0x000b_44d3, 7, "4a0dbd0e648f5ba2"), at("pools: read frame", 0x0524_4de6, 7, "8cb3078a9d3a3e81")],
    ),
    (
        [at("draws: write", 0x000b_4485, 7, "32790c4a0bd26989"), at("draws: read", 0x0524_4ea3, 7, "51bcc09613222121")],
        [at("draws: write frame", 0x000b_449a, 7, "3e30a40eed769144"), at("draws: read frame", 0x0524_4ebd, 7, "8cb3078a9d3a3e81")],
    ),
];
#[cfg(windows)]
const LIST_REFS: [RefCheck; 4] = [
    lea(0x000b_44b5, &[0x4C, 0x8D, 0x0D], 0x08f2_3d30),
    lea(0x0524_4dc6, &[0x48, 0x8D, 0x3D], 0x08f2_3d30),
    lea(0x000b_4485, &[0x4C, 0x8D, 0x05], 0x08f7_1f50),
    lea(0x0524_4ea3, &[0x48, 0x8D, 0x35], 0x08f7_1f50),
];
/// What empties both lists at a frame's end, and how many entries the frame has by then.
#[cfg(windows)]
const FRAME_ENDS: EntryCheck = at("frame ends", 0x0524_4d50, 6, "63b37a95c5b17c7e");
#[cfg(windows)]
const COUNTS: [usize; 2] = [0x08fc_0174, 0x08fc_0178];

#[cfg(windows)]
static COUNTS_AT: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
#[cfg(windows)]
static FRAME_ENDS_AS_IT_WAS: AtomicUsize = AtomicUsize::new(0);

#[cfg(windows)]
extern "system" fn frame_ends() {
    static MOST: [AtomicUsize; 2] = [const { AtomicUsize::new(1024) }; 2];
    for ((count, most), list) in COUNTS_AT.iter().zip(&MOST).zip(["pools", "draws"]) {
        // SAFETY: a counter in the title's image, which stays mapped.
        let count = unsafe { (count.load(Relaxed) as *const u32).read_volatile() } as usize;
        // Each doubling, so a few lines in all: whether anybody ever passes 40,000 is not known.
        if count >= 2 * most.load(Relaxed) {
            most.store(count, Relaxed);
            tracing::info!(list, count, the_titles_own_room = 40_000, "release lists: the most in a frame so far");
        }
    }
    // SAFETY: the title's function, as `hook_detour_hashed` gave it.
    unsafe { std::mem::transmute::<usize, extern "system" fn()>(FRAME_ENDS_AS_IT_WAS.load(Acquire))() };
}

#[cfg(windows)]
pub(super) fn release_lists(base: usize, mapped: &[u8]) -> bool {
    place("release_lists", || {
        let all: Vec<EntryCheck> = LISTS.iter().flat_map(|(a, b)| a.iter().chain(b)).copied().chain([FRAME_ENDS]).collect();
        verify_entries(mapped, &all)?;
        verify_refs(mapped, &LIST_REFS)?;
        let list_bytes = 2 * frame_bytes(PLACES);
        let room = winmac_loader::near_data(base, 2 * list_bytes).map_err(|e| e.to_string())?;
        let mut new = Vec::new();
        for (n, (addresses, lengths)) in LISTS.iter().enumerate() {
            let old = |e: &EntryCheck| <[u8; 7]>::try_from(&mapped[e.rva..e.rva + 7]).expect("seven bytes");
            for e in addresses {
                let to = (room + n * list_bytes) as i64 - (base + e.rva + 7) as i64;
                new.push((e, old(e), i32::try_from(to).map_err(|_| "the new room is out of reach")?));
            }
            new.extend(lengths.iter().map(|e| (e, old(e), frame_bytes(PLACES) as i32)));
        }
        for (n, (e, old, value)) in new.iter().enumerate() {
            // SAFETY: a whole instruction, compared above; no thread of the title runs yet.
            if let Err(error) = unsafe { host::patch_bytes_hashed(base + e.rva, e.hash, &with_last_four(*old, *value)) } {
                for (e, old, _) in &new[..n] {
                    // SAFETY: as above; what stood there.
                    unsafe { host::write_code_bytes(base + e.rva, old) };
                }
                return Err(error.to_string());
            }
        }
        for (to, rva) in COUNTS_AT.iter().zip(COUNTS) {
            to.store(base + rva, Relaxed);
        }
        // Only counts: the lists are in place without it.
        detour(base, FRAME_ENDS, frame_ends as *const () as usize, &FRAME_ENDS_AS_IT_WAS)
    })
}

#[cfg(windows)]
const LET_GO: [EntryCheck; 3] = [
    at("wheels: let go", 0x0518_d310, 7, "b5f350944d522a79"),
    at("wheels: reads", 0x0518_d317, 23, "b5a85a746b727b45"),
    at("wheels: ends", 0x0518_d378, 18, "56aecadf091f0af7"),
];
/// Where the wheels have the address of what they touch.
const TOUCHED: usize = 0xC0;
static LET_GO_AS_IT_WAS: AtomicUsize = AtomicUsize::new(0);

/// # Safety
/// As the title's own: `wheels` is a vehicle's.
unsafe extern "system" fn let_go(wheels: usize) {
    // SAFETY: the field the title's function reads and then empties, and the call it makes with what it read.
    unsafe {
        let object = AtomicUsize::from_ptr((wheels + TOUCHED) as *mut usize).swap(0, AcqRel);
        if object != 0 {
            let end = ((*(object as *const usize) + 8) as *const usize).read();
            std::mem::transmute::<usize, unsafe extern "system" fn(usize, u32) -> usize>(end)(object, 1);
        }
        // The rest of it, which finds nothing to end.
        std::mem::transmute::<usize, unsafe extern "system" fn(usize)>(LET_GO_AS_IT_WAS.load(Acquire))(wheels);
    }
}

#[cfg(windows)]
pub(super) fn wheel_contacts(base: usize, mapped: &[u8]) -> bool {
    place("wheel_contacts", || {
        verify_entries(mapped, &LET_GO)?;
        detour(base, LET_GO[0], let_go as *const () as usize, &LET_GO_AS_IT_WAS)
    })
}

/// The end of the function, from its last look at the clock to the jump back, and the breakpoint in it.
#[cfg(windows)]
const REFUSED: [EntryCheck; 2] =
    [at("streaming: refused", 0x0227_9d93, 26, "22087ff79f53e772"), at("streaming: stop", 0x0227_9daa, 1, "e18731cea75547b5")];

#[cfg(windows)]
pub(super) fn stream_refused(base: usize, mapped: &[u8]) -> bool {
    place("stream_refused", || {
        verify_entries(mapped, &REFUSED)?;
        // SAFETY: one `int3`, compared above; no thread of the title runs yet.
        unsafe { host::patch_bytes_hashed(base + REFUSED[1].rva, REFUSED[1].hash, &[0x90]) }.map_err(|e| e.to_string())
    })
}

/// `vmovdqa xmm0, [rbx+70h]`, where the thing is; what follows it, up to the question where its drawing was; and the answer
/// of those that are drawn beside it.
#[cfg(windows)]
const BESIDE: [EntryCheck; 4] = [
    at("beside: now", 0x0008_faa3, 5, "1eb6812617c55883"),
    at("beside: behind", 0x0008_faa8, 22, "925ca839d7596cb0"),
    at("beside: asks", 0x0008_fad5, 6, "5c51b682bb95d70d"),
    at("beside: own", 0x055b_f750, 16, "7d00e7fe49778da5"),
];

/// In place of the first of [`BESIDE`]. `rax` and `rcx` are written right behind it and the flags read by nobody.
#[rustfmt::skip]
fn beside_stub(own: usize) -> Vec<u8> {
    let mut code = vec![
        0xC5, 0xF9, 0x6F, 0x43, 0x70, // vmovdqa xmm0, [rbx+70h]
        0x48, 0x8B, 0x07,             // mov rax, [rdi]
        0x48, 0xB9,                   // mov rcx, own
    ];
    code.extend_from_slice(&(own as u64).to_le_bytes());
    code.extend_from_slice(&[
        0x48, 0x39, 0x88, 0xB8, 0, 0, 0,             // cmp [rax+0B8h], rcx
        0x75, 0x08,                                  // jne ret
        0xC5, 0xF9, 0x6F, 0x87, 0x90, 0x01, 0, 0,    // vmovdqa xmm0, [rdi+190h]
        0xC3,                                        // ret
    ]);
    code
}

#[cfg(windows)]
pub(super) fn drawn_beside(base: usize, mapped: &[u8]) -> bool {
    place("drawn_beside", || {
        verify_entries(mapped, &BESIDE)?;
        let (now, stub) = (BESIDE[0], beside_stub(base + BESIDE[3].rva));
        // SAFETY: one whole instruction, compared above; no thread of the title runs yet.
        unsafe { host::hook_call_stub_hashed(base + now.rva, now.len, now.hash, &stub) }.map_err(|e| e.to_string())
    })
}

#[cfg(windows)]
fn detour(base: usize, entry: EntryCheck, hook: usize, as_it_was: &AtomicUsize) -> Result<(), String> {
    // SAFETY: a function's first whole instructions, compared by hash; no thread of the title runs yet.
    let original = unsafe { host::hook_detour_hashed(base + entry.rva, entry.len, entry.hash, hook) }.map_err(|e| e.to_string())?;
    as_it_was.store(original, Release);
    Ok(())
}

#[cfg(windows)]
fn place(guard: &str, how: impl FnOnce() -> Result<(), String>) -> bool {
    how().inspect_err(|error| tracing::warn!(guard, %error, "stability_guard_skipped")).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_holds_its_places_and_an_instruction_keeps_its_first_bytes() {
        assert_eq!(frame_bytes(40_000), 160_008); // what the title multiplies by
        assert_eq!(with_last_four([0x4D, 0x69, 0xC0, 0x08, 0x71, 0x02, 0], frame_bytes(PLACES) as i32), [0x4D, 0x69, 0xC0, 0x08, 0, 0x10, 0]);
    }

    #[test]
    fn the_stub_jumps_to_its_return() {
        let code = beside_stub(0x1_455B_F750);
        assert_eq!((code.len(), code[25], code[27 + code[26] as usize]), (36, 0x75, 0xC3));
    }

    /// The title's function as it is, and two threads that let go of the same thing.
    #[test]
    fn what_wheels_touch_is_ended_once() {
        static ENDED: AtomicUsize = AtomicUsize::new(0);
        unsafe extern "system" fn end(_object: usize, _free: u32) -> usize {
            ENDED.fetch_add(1, Relaxed)
        }
        unsafe extern "system" fn as_it_was(wheels: usize) {
            // SAFETY: the test's own wheels.
            unsafe {
                let field = AtomicUsize::from_ptr((wheels + TOUCHED) as *mut usize);
                let object = field.load(Relaxed);
                if object != 0 {
                    end(object, 1);
                }
                field.store(0, Relaxed);
            }
        }
        LET_GO_AS_IT_WAS.store(as_it_was as *const () as usize, Release);
        let table = [0, end as *const () as usize];
        let object = [table.as_ptr() as usize];
        let wheels: [AtomicUsize; 32] = [const { AtomicUsize::new(0) }; 32];
        let (at, turn) = (wheels.as_ptr() as usize, std::sync::Barrier::new(3));
        std::thread::scope(|s| {
            for _ in 0..2 {
                s.spawn(|| {
                    for _ in 0..1000 {
                        turn.wait();
                        // SAFETY: `wheels` outlives the scope.
                        unsafe { let_go(at) };
                        turn.wait();
                    }
                });
            }
            for n in 1..=1000 {
                wheels[TOUCHED / 8].store(object.as_ptr() as usize, Release);
                turn.wait();
                turn.wait();
                assert_eq!((ENDED.load(Relaxed), wheels[TOUCHED / 8].load(Acquire)), (n, 0));
            }
        });
    }
}
