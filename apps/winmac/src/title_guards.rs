//! `WINMAC_TITLE_GUARDS=1` (off unless set): three faults in the title's own code that damage its memory or end the run,
//! for the supported build only. Which places to look at comes from Florida Driving Sim (see NOTICE); each fault was then
//! read in the title's code.
//!
//! - **Notes for batches of jobs** ([`POOLS`]). Free ones are bits of a 64-bit word: the lowest is taken, and its bit
//!   cleared with a mask that is 32 bits wide and then widened with its sign. Taking number 31 of the 40 events thus
//!   clears 32 to 39 too, for good, and with none free the function answers "number 64", which lies among the locks behind
//!   the events: whoever uses it writes over a lock. Here each takes its own bit, and waits while there is none.
//! - **The far end of a road's link** ([`LINK`]). Of the two ends a link can have, the title checks the first one's region
//!   against its table's 0x12c0 places and not the second's. The second takes the first's way.
//! - **A place in the world's list with nothing in it** ([`BOUNDS_CALL`]). Its bounds are read through a null address.
//!   Here such a place has bounds that meet nothing.

#[cfg_attr(not(windows), allow(unused_imports))]
use crate::code_sites::Site;
use std::sync::atomic::{AtomicU64, Ordering};

/// A pool of notes: its take function, the word of free bits, the first note, a note's size and how many there are.
struct Pool {
    take: Site,
    free: usize,
    notes: usize,
    stride: usize,
    count: u32,
}

const POOLS: [Pool; 2] = [
    Pool {
        take: Site {
            rva: 0x55d_43a0,
            bytes: &[
                0x48, 0x8b, 0x05, 0x59, 0x1b, 0xa1, 0x04, 0xf3, 0x48, 0x0f, 0xbc, 0xc8, 0xba, 0xfe, 0xff, 0xff, 0xff, 0xd3,
                0xc2, 0x48, 0x63, 0xd2, 0x48, 0x21, 0xc2, 0xf0, 0x48, 0x0f, 0xb1, 0x15, 0x3e, 0x1b, 0xa1, 0x04, 0x75, 0xe3,
                0x48, 0x8d, 0x05, 0xf5, 0x17, 0xa1, 0x04, 0x48, 0x8d, 0x04, 0xc8, 0xc3,
            ],
        },
        free: 0x9fe_5f00,
        notes: 0x9fe_5bc0,
        stride: 8,
        count: 40,
    },
    Pool {
        take: Site {
            rva: 0xad_5db0,
            bytes: &[
                0x48, 0x8b, 0x05, 0x51, 0x01, 0x51, 0x09, 0xf3, 0x48, 0x0f, 0xbc, 0xc8, 0xba, 0xfe, 0xff, 0xff, 0xff, 0xd3,
                0xc2, 0x48, 0x63, 0xd2, 0x48, 0x21, 0xc2, 0xf0, 0x48, 0x0f, 0xb1, 0x15, 0x36, 0x01, 0x51, 0x09, 0x75, 0xe3,
                0xc1, 0xe1, 0x05, 0x48, 0x8d, 0x05, 0xe2, 0xfd, 0x50, 0x09, 0x48, 0x8d, 0x84, 0x01, 0x40, 0x01, 0x00, 0x00,
                0xc3,
            ],
        },
        free: 0x9fe_5f08,
        notes: 0x9fe_5d00,
        stride: 0x20,
        count: 16,
    },
];

/// From the first end's checks to the second end's first use: the checked way, and where the other skips it.
const LINK: Site = Site {
    rva: 0x51b_6966,
    bytes: &[
        0x0f, 0xb7, 0xc2, 0x48, 0x3d, 0xff, 0xff, 0x00, 0x00, 0x74, 0x62, 0x3d, 0xbf, 0x12, 0x00, 0x00, 0x77, 0x5b, 0x48, 0x8b,
        0x8c, 0xc1, 0x30, 0x0c, 0x00, 0x00, 0x48, 0x85, 0xc9, 0x74, 0x4e,
    ],
};
const LINK_SECOND: Site = Site {
    rva: 0x51b_69b1,
    bytes: &[
        0x41, 0x8b, 0x54, 0x01, 0x04, 0x0f, 0xb7, 0xc2, 0x48, 0x8b, 0x8c, 0xc1, 0x30, 0x0c, 0x00, 0x00, 0x48, 0x85, 0xc9, 0x74,
        0x0d,
    ],
};
const LINK_USE: usize = 0x51b_69b6;
/// `movzx eax, dx` there, and `jmp` to [`LINK`] (which begins with it) with a `nop`.
const LINK_HAS: [u8; 3] = [0x0f, 0xb7, 0xc2];
const LINK_GETS: [u8; 3] = [0xeb, (LINK.rva as i64 - (LINK_USE as i64 + 2)) as u8, 0x90];

/// The load of the place's object and the call for its bounds, and the function called: `lea rax, [rcx+70h]; ret`.
const BOUNDS_CALL: Site =
    Site { rva: 0x50e_7321, bytes: &[0x4a, 0x8b, 0x8c, 0x2b, 0x88, 0x01, 0x00, 0x00, 0xe8, 0xe2, 0x02, 0x00, 0x00] };
const BOUNDS_OF: Site = Site { rva: 0x50e_7610, bytes: &[0x48, 0x8d, 0x41, 0x70, 0xc3] };

/// The lowest free one of `count` notes, its own bit cleared; waits while there is none.
fn take(free: &AtomicU64, count: u32) -> usize {
    let ours = (1u64 << count) - 1;
    let mut tries = 0u32;
    let mut word = free.load(Ordering::Acquire);
    loop {
        if word & ours == 0 {
            tries = tries.saturating_add(1);
            match tries {
                0..64 => std::hint::spin_loop(),
                64..256 => std::thread::yield_now(),
                _ => std::thread::sleep(std::time::Duration::from_micros(50)),
            }
            word = free.load(Ordering::Acquire);
            continue;
        }
        let note = (word & ours).trailing_zeros();
        match free.compare_exchange_weak(word, word & !(1u64 << note), Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return note as usize,
            Err(now) => word = now,
        }
    }
}

#[cfg(windows)]
pub use title::install;

#[cfg(windows)]
mod title {
    use super::*;
    use crate::code_sites;
    use std::sync::atomic::AtomicUsize;
    use winmac_loader::detour;

    static BASE: AtomicUsize = AtomicUsize::new(0);

    extern "system" fn take_note<const POOL: usize>() -> usize {
        let (base, pool) = (BASE.load(Ordering::Relaxed), &POOLS[POOL]);
        // SAFETY: the pool's word of free bits in the mapped image, eight bytes on eight, changed only by atomics.
        let free = unsafe { AtomicU64::from_ptr((base + pool.free) as *mut u64) };
        base + pool.notes + take(free, pool.count) * pool.stride
    }

    /// Bounds whose least corner lies past their greatest.
    #[repr(C, align(16))]
    struct Bounds([f32; 8]);
    static NOWHERE: Bounds = Bounds([1.0, 1.0, 1.0, 1.0, -1.0, -1.0, -1.0, -1.0]);

    extern "system" fn bounds_of(object: usize) -> usize {
        if object == 0 { std::ptr::addr_of!(NOWHERE) as usize } else { object + 0x70 }
    }

    /// # Safety
    /// `base` is the title's image of `size` bytes, mapped, and none of its threads runs yet.
    pub unsafe fn install(base: usize, size: usize) {
        if !code_sites::on_if_asked(std::env::var("WINMAC_TITLE_GUARDS").ok().as_deref()) {
            return;
        }
        let sites = [POOLS[0].take, POOLS[1].take, LINK, LINK_SECOND, BOUNDS_CALL, BOUNDS_OF];
        // SAFETY: the caller's promise.
        if let Err(why) = unsafe { code_sites::compare_mapped(base, size, &sites) } {
            println!("title guards   not applied: {why}");
            return;
        }
        BASE.store(base, Ordering::Relaxed);
        let call: [u8; 5] = BOUNDS_CALL.bytes[8..].try_into().expect("a call's five bytes");
        // SAFETY: every place was compared above, holds whole instructions no branch enters in the middle, and nothing
        // runs yet. The hooks have the signatures of what they stand in for.
        let placed = unsafe {
            [
                ("batch events", detour::replace(base + POOLS[0].take.rva, &POOLS[0].take.bytes[..7], take_note::<0> as *const () as usize)),
                ("batch locks", detour::replace(base + POOLS[1].take.rva, &POOLS[1].take.bytes[..7], take_note::<1> as *const () as usize)),
                ("road links", detour::patch(base + LINK_USE, &LINK_HAS, &LINK_GETS)),
                ("empty places", detour::call_site(base + BOUNDS_CALL.rva + 8, &call, bounds_of as *const () as usize)),
            ]
        };
        for (what, result) in placed {
            match result {
                Ok(()) => println!("title guards   {what}"),
                Err(why) => println!("title guards   {what} not guarded: {why}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The title's own mask: `mov edx, -2; rol edx, cl; movsxd rdx, edx`.
    fn titles_mask(note: u32) -> u64 {
        i64::from((!1u32).rotate_left(note) as i32) as u64
    }

    #[test]
    fn the_fault_and_its_repair() {
        let all = (1u64 << 40) - 1;
        assert_eq!(titles_mask(5) & all, all & !(1 << 5));
        assert_eq!(titles_mask(31) & all, (1 << 31) - 1, "31 takes 32 to 39 with it");
        // "Number 64" of the events lies inside the locks.
        let past = POOLS[0].notes + 64 * POOLS[0].stride;
        assert!((POOLS[1].notes..POOLS[1].notes + 16 * POOLS[1].stride).contains(&past));

        let free = AtomicU64::new(all);
        for note in 0..40 {
            assert_eq!(take(&free, 40), note);
        }
        assert_eq!(free.load(Ordering::Relaxed), 0);
        free.store(1 << 33 | 1 << 40, Ordering::Relaxed);
        assert_eq!(take(&free, 40), 33);
        assert_eq!(free.load(Ordering::Relaxed), 1 << 40, "not one of the pool's");
    }

    #[test]
    fn an_empty_pool_waits_and_no_two_share_a_note() {
        let (free, held) = (AtomicU64::new(0xff), AtomicU64::new(0));
        std::thread::scope(|s| {
            for _ in 0..16 {
                s.spawn(|| {
                    for _ in 0..2000 {
                        let bit = 1u64 << take(&free, 8);
                        assert_eq!(held.fetch_or(bit, Ordering::AcqRel) & bit, 0);
                        held.fetch_and(!bit, Ordering::AcqRel);
                        free.fetch_or(bit, Ordering::AcqRel);
                    }
                });
            }
        });
        assert_eq!(free.load(Ordering::Relaxed), 0xff);
    }

    #[test]
    fn the_jump_and_the_words_are_where_the_code_says() {
        assert_eq!(LINK_USE as i64 + 2 + i64::from(LINK_GETS[1] as i8), LINK.rva as i64);
        assert_eq!(LINK.bytes[..3], LINK_HAS);
        assert_eq!(LINK_SECOND.bytes[LINK_USE - LINK_SECOND.rva..][..3], LINK_HAS);
        let target = |rva: usize, bytes: &[u8], at: usize| {
            (rva as i64 + at as i64 + 4 + i64::from(i32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()))) as usize
        };
        for pool in &POOLS {
            assert_eq!(target(pool.take.rva, pool.take.bytes, 3), pool.free);
        }
        assert_eq!(target(POOLS[0].take.rva, POOLS[0].take.bytes, 39), POOLS[0].notes);
        assert_eq!(target(POOLS[1].take.rva, POOLS[1].take.bytes, 42) + 0x140, POOLS[1].notes);
        assert_eq!(target(BOUNDS_CALL.rva, BOUNDS_CALL.bytes, 9), BOUNDS_OF.rva);
    }
}
