//! `WINMAC_TITLE_GUARDS` (`0` leaves them out): five faults in the title's own code that damage its memory or end the run,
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
//! - **Sets of records** ([`Set`]). A set grows by a 32-bit size and keeps it in 16 bits (`mov [r14+28h], di` at
//!   +0x4da2eb0). Past 64 KiB the size wraps to almost nothing, and since records are laid down from the set's end, the
//!   next ones land up to 64 KiB before its memory. One type of record is never merged with its like and so piles up.
//!   Here a set about to pass 0xff00 bytes first loses its dead records, then its oldest of that type.
//! - **The loaders' shared table** ([`LOADS`]). Eight threads that finish loads go through one table and one word of
//!   bits, neither made for more than one at a time. They take turns.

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

/// A function of the title: where it is, and how many of its first bytes give which BLAKE3 (16 digits).
#[derive(Clone, Copy)]
struct Known {
    rva: usize,
    len: usize,
    hash: &'static str,
}

/// Lays a record of [`PILING`] type down in a set.
const PUSH: Known = Known { rva: 0x4e4_e010, len: 9, hash: "41a222f6d70abc6d" };
/// Marks a record as dead, and moves a set's living records together.
const KILL: Known = Known { rva: 0x4e4_e790, len: 21, hash: "80ecc050be76ef0a" };
const COMPACT: Known = Known { rva: 0x529_6600, len: 16, hash: "5c019f59755e0c89" };
/// Finishes the loads of one word of [`LOADS_PENDING`]'s bits.
const LOADS: Known = Known { rva: 0x524_7960, len: 16, hash: "472e86cc2138780c" };
const LOADS_PENDING: usize = 0x77a_ccd8;

/// The type of record nothing merges, the bytes one takes, and the bytes a set may reach and is brought back to.
const PILING: u8 = 0x1a;
const RECORD: u32 = 0x30;
const MOST: u32 = 0xff00;
const KEEP: u32 = 0x8000;

/// A set of records, in its owner's 0x30 bytes: they fill `base..base + room` from the end, the newest first.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Set {
    base: usize,
    count: u16,
    used: u16,
    room: u16,
}

impl Set {
    fn of(head: &[u8; 0x30]) -> Self {
        let word = |at: usize| u16::from_le_bytes([head[at], head[at + 1]]);
        let base = u64::from_le_bytes(head[8..16].try_into().expect("eight bytes")) as usize;
        Self { base, count: word(0x24), used: word(0x26), room: word(0x28) }
    }

    /// Whether one more record goes past [`MOST`].
    fn full(&self) -> bool {
        u32::from(self.used) + RECORD > MOST
    }

    /// The living records to give up, the oldest first and [`PILING`] ones before others, until [`KEEP`] bytes are left.
    /// `record` reads the 16 bytes at an address. None where the set is not laid out as expected.
    fn oldest(&self, record: impl Fn(usize) -> [u8; 16]) -> Option<Vec<usize>> {
        let end = self.base.checked_add(usize::from(self.room))?;
        let mut at = end.checked_sub(usize::from(self.used)).filter(|at| self.base != 0 && *at >= self.base)?;
        let mut living = Vec::new();
        for _ in 0..self.count {
            if at + 16 > end {
                return None;
            }
            let (size, kind) = (record(at)[14], record(at)[15]);
            if size < 16 || at + usize::from(size) > end {
                return None;
            }
            if kind != 0 {
                living.push((at, u32::from(size), kind));
            }
            at += usize::from(size);
        }
        if at != end {
            return None;
        }
        let mut left: u32 = living.iter().map(|r| r.1).sum();
        let mut gone = Vec::new();
        for piling in [true, false] {
            for &(at, size, kind) in living.iter().rev() {
                if left > KEEP && (kind == PILING) == piling {
                    gone.push(at);
                    left -= size;
                }
            }
        }
        Some(gone)
    }
}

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
    use std::cell::Cell;
    use std::sync::Mutex;
    use std::sync::atomic::AtomicUsize;
    use winmac_loader::detour;

    static BASE: AtomicUsize = AtomicUsize::new(0);
    static PUSH_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
    static LOADS_ORIGINAL: AtomicUsize = AtomicUsize::new(0);
    static LOADS_TURN: Mutex<()> = Mutex::new(());
    static TRIMMED: AtomicUsize = AtomicUsize::new(0);

    thread_local! {
        static LOADING: Cell<bool> = const { Cell::new(false) };
    }

    /// # Safety
    /// `set` is a set the calling thread is about to add to.
    unsafe fn make_room(set: usize) {
        // SAFETY: a set's owner is 0x30 bytes, and this thread is the one that changes it now.
        let read = || Set::of(&unsafe { std::ptr::read_volatile(set as *const [u8; 0x30]) });
        let before = read();
        if !before.full() {
            return;
        }
        let base = BASE.load(Ordering::Relaxed);
        // SAFETY: the title's own functions, compared at the start, called with what they take.
        let (kill, compact): (extern "system" fn(usize), extern "system" fn(usize)) =
            unsafe { (std::mem::transmute(base + KILL.rva), std::mem::transmute(base + COMPACT.rva)) };
        compact(set);
        let mut gone = 0;
        if read().full() {
            // SAFETY: `oldest` reads inside the set's memory only.
            let Some(oldest) = read().oldest(|at| unsafe { std::ptr::read_unaligned(at as *const [u8; 16]) }) else {
                return;
            };
            gone = oldest.len();
            oldest.into_iter().for_each(|at| kill(at));
            compact(set);
        }
        let times = TRIMMED.fetch_add(1, Ordering::Relaxed) + 1;
        if times.is_power_of_two() {
            println!("title guards   a set of records was about to pass 64 KiB ({times} so far): {before:?}, {gone} let go, now {:?}", read());
        }
    }

    extern "system" fn push(set: usize, b: usize, c: usize, d: usize) -> usize {
        if set != 0 {
            // SAFETY: the function's first argument.
            unsafe { make_room(set) };
        }
        // SAFETY: stored before the hook goes in; the function's own signature.
        let original: extern "system" fn(usize, usize, usize, usize) -> usize =
            unsafe { std::mem::transmute(PUSH_ORIGINAL.load(Ordering::Acquire)) };
        original(set, b, c, d)
    }

    extern "system" fn loads(index: u32) {
        // SAFETY: as in `push`.
        let original: extern "system" fn(u32) = unsafe { std::mem::transmute(LOADS_ORIGINAL.load(Ordering::Acquire)) };
        // SAFETY: the function's own first test: nothing to do for a bit that is not set, so no turn to wait for.
        let idle = unsafe {
            let bits = std::ptr::read_volatile((BASE.load(Ordering::Relaxed) + LOADS_PENDING) as *const *const u32);
            !bits.is_null() && std::ptr::read_volatile(bits.add(index as usize >> 5)) >> (index & 31) & 1 == 0
        };
        if idle || LOADING.get() {
            return original(index);
        }
        let _turn = LOADS_TURN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        LOADING.set(true);
        original(index);
        LOADING.set(false);
    }

    /// Whether `it` is in the image as expected.
    ///
    /// # Safety
    /// As [`install`].
    unsafe fn is_there(base: usize, size: usize, it: Known) -> bool {
        // SAFETY: inside the image.
        it.rva + it.len <= size
            && blake3::hash(unsafe { std::slice::from_raw_parts((base + it.rva) as *const u8, it.len) }).to_hex()[..16] == *it.hash
    }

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
        if !code_sites::on_unless_zero(std::env::var("WINMAC_TITLE_GUARDS").ok().as_deref()) {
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
                ("loaders' table", detour::detour_hashed(base + LOADS.rva, LOADS.len, LOADS.hash, loads as *const () as usize, &LOADS_ORIGINAL)),
                (
                    "sets of records",
                    if is_there(base, size, KILL) && is_there(base, size, COMPACT) {
                        detour::detour_hashed(base + PUSH.rva, PUSH.len, PUSH.hash, push as *const () as usize, &PUSH_ORIGINAL)
                    } else {
                        Err(detour::DetourError::OtherCode(base + KILL.rva))
                    },
                ),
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

    /// A set of `kinds`, the newest first, each [`RECORD`] bytes: its owner's view and its memory.
    fn set(kinds: &[u8]) -> (Set, Vec<u8>) {
        let (room, used) = (0xffe0usize, kinds.len() * RECORD as usize);
        let mut memory = vec![0u8; room];
        for (i, kind) in kinds.iter().enumerate() {
            let at = room - used + i * RECORD as usize;
            memory[at + 14] = RECORD as u8;
            memory[at + 15] = *kind;
        }
        (Set { base: 0x10000, count: kinds.len() as u16, used: used as u16, room: room as u16 }, memory)
    }

    #[test]
    fn a_full_set_gives_up_its_oldest() {
        let mut head = [0u8; 0x30];
        head[8..16].copy_from_slice(&0x1234_5678u64.to_le_bytes());
        head[0x24..0x2a].copy_from_slice(&[3, 0, 0x90, 0, 0xe0, 0]);
        assert_eq!(Set::of(&head), Set { base: 0x1234_5678, count: 3, used: 0x90, room: 0xe0 });

        // What the title does: the room of the next step up does not fit its 16 bits.
        assert_eq!((0xffe0u32 + 0x40) as u16, 0x20);

        let mut kinds = [PILING; 1360];
        kinds[1359] = 5; // The oldest is of another type: it stays.
        kinds[0] = 0; // A dead one does not count.
        let (set, mut memory) = set(&kinds);
        let read = |memory: &[u8], at: usize| <[u8; 16]>::try_from(&memory[at - 0x10000..][..16]).unwrap();
        assert!(set.full() && !Set { used: 0x8000, ..set }.full());
        let gone = set.oldest(|at| read(&memory, at)).unwrap();
        let left = (1359 - gone.len() as u32) * RECORD;
        assert!(left <= KEEP && left + RECORD > KEEP, "{left:#x}");
        assert_eq!(gone[0], 0x10000 + 0xffe0 - 2 * RECORD as usize, "the oldest but one");

        memory[0xffe0 - RECORD as usize + 14] = 0x40; // One record reaches past the end.
        assert_eq!(set.oldest(|at| read(&memory, at)), None);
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
