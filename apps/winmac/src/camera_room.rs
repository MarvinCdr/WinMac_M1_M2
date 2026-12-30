//! Hands the engine the place where the title keeps the camera's room (`WINMAC_RAYS_INDOORS`, crates/winmac-gpu/src/
//! rays_indoors.rs). Nothing of the title is changed. The place comes from Florida Driving Sim (see NOTICE).

use crate::code_sites::{Site, compare_mapped};

/// The function that sets both: `mov [INTERIOR], rcx; mov [ROOM], edx`.
const SETS: Site =
    Site { rva: 0x4e_5aa0, bytes: &[0x48, 0x89, 0x0d, 0x31, 0xee, 0xa2, 0x09, 0x89, 0x15, 0x8f, 0x26, 0x97, 0x09] };
const INTERIOR: usize = 0x9f1_48d8;
const ROOM: usize = 0x9e5_813c;

pub fn install(base: usize, size: usize) {
    if !winmac_gpu::rays_indoors::asked() {
        return;
    }
    // SAFETY: the mapped title, before its threads run. Its data stays mapped to the end.
    match unsafe { compare_mapped(base, size, &[SETS]) } {
        Ok(()) if INTERIOR + 8 <= size => {
            unsafe { winmac_gpu::rays_indoors::set_room(base + INTERIOR, base + ROOM) };
            println!("rays           only in rooms (WINMAC_RAYS_INDOORS=1)");
        }
        Ok(()) => println!("rays           everywhere: the title's image is smaller than expected"),
        Err(why) => println!("rays           everywhere: {why}"),
    }
}
