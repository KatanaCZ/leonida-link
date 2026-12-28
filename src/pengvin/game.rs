//! The functions of the game the markers call, through PengVIn. ViceHook has them ready on Windows; here they are made from
//! the game's own natives. What each takes, the record of a marker and the entry of a text were found by VISE and ViceHook (MIT).

use std::ffi::{c_char, CStr};
use std::sync::atomic::{AtomicPtr, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, Once, OnceLock};

use super::abi::{Host, Utf8};
use super::{host, log};
use crate::ingame::lock;
use crate::markers::{Info, POOLS};

const BLIP_ADD_FOR_COORDS: u64 = 0x0969_2FFD_AAB2_62AC;
const REMOVE_BLIP: u64 = 0xB855_5AB5_0D3C_3625;
const BLIP_SET_TEXT_BY_HASH: u64 = 0xDDBB_343E_2839_E45E;
const SET_BLIP_SPRITE: u64 = 0xF812_ADA3_8B08_B2CD;
const BLIP_ADD_MODIFIER: u64 = 0x40E9_21D0_99D2_C9B5;

/// The function of the game that finds the text of a label, by its first bytes.
const TEXT_LOOKUP: &str = "41 57 41 56 41 55 41 54 56 57 55 53 48 83 EC 78 C5 F9 7F 74 24 60 4C 89";
/// Whole instructions of it: the detour takes their place.
const TEXT_LOOKUP_START: [u8; 6] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55];
/// The number of a text table that the game takes for any.
const ANY_TABLE: u64 = 0xFFFF_FFFE_A5B6_7FD4;

/// Where the game keeps the address of each of `POOLS`. None: not found on this game.
static POOLS_AT: OnceLock<[Option<usize>; POOLS.len()]> = OnceLock::new();
static TEXT_LOOKUP_AT: OnceLock<Option<usize>> = OnceLock::new();

pub struct Calls(&'static Host);

/// Looks in the code of the game while it loads: it takes a moment, too long for a frame. On a thread of its own.
/// `markers`: the player has them on, so their names are made ready before the game is played.
pub fn prepare(markers: bool) {
    let Some(host) = host() else { return };
    POOLS_AT.get_or_init(|| find_pools(host));
    TEXT_LOOKUP_AT.get_or_init(|| find(host, TEXT_LOOKUP));
    if markers {
        give_names(host);
    }
}

/// Puts the texts of the mod among those of the game, once. Not before the player has the markers on: without them, the mod
/// changes nothing in the game.
fn give_names(host: &Host) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let at = *TEXT_LOOKUP_AT.get_or_init(|| find(host, TEXT_LOOKUP));
        let done = at.zip(host.install_detour).is_some_and(|(at, install)| {
            install(host.hooks_ctx, at, TEXT_LOOKUP_START.as_ptr(), TEXT_LOOKUP_START.len(), text_lookup as *const () as usize, TEXT_LOOKUP_GAME.as_ptr())
        });
        if !done {
            log(c"Leonida Link: the markers have no names on this game, or with another mod that changes its texts");
        }
    });
}

/// The one place of the game with these bytes.
fn find(host: &Host, pattern: &str) -> Option<usize> {
    let mut at = [0usize; 2];
    let found = host.find_pattern_all?(host.natives_ext_ctx, host.title_base, host.title_image_size as usize, Utf8::of(pattern), at.as_mut_ptr(), at.len());
    (found == 1).then_some(at[0])
}

fn find_pools(host: &'static Host) -> [Option<usize>; POOLS.len()] {
    POOLS.map(|pool| {
        let at = find(host, pool.code.to_str().ok()?)?;
        // The address is relative to the end of the instruction, 7 bytes long
        let far = Calls(host).value::<i32>(at + 3)?;
        Some((at + 7).wrapping_add_signed(far as isize))
    })
}

impl Calls {
    pub fn find() -> Option<Self> {
        host().filter(|h| h.native_exists.is_some() && h.native_invoke.is_some() && h.read.is_some()).map(Calls)
    }

    /// A number in the memory of the game. PengVIn checks the address.
    pub fn value<T: Copy + Default>(&self, at: usize) -> Option<T> {
        let mut out = T::default();
        self.0.read?(at, (&raw mut out).cast(), size_of::<T>()).then_some(out)
    }

    /// Where the game keeps the address of `POOLS[i]`.
    pub fn pool(&self, i: usize) -> Option<usize> {
        POOLS_AT.get_or_init(|| find_pools(self.0))[i]
    }

    /// The first two cells of the answer. Only during a tick.
    pub fn native(&self, id: u64, cells: &[u64]) -> Option<[u64; 2]> {
        if !self.0.native_exists?(id) {
            return None;
        }
        let mut out = [0u64; 2];
        self.0.native_invoke?(id, cells.as_ptr(), cells.len(), out.as_mut_ptr(), out.len()).then_some(out)
    }

    /// What the game holds for a marker. None when it is gone.
    pub fn info(&self, id: i32) -> Option<Info> {
        let pool = self.value::<u64>(self.pool(0)?)? as usize;
        let entries = self.value::<u64>(pool)? as usize;
        let [entry, size] = self.value::<[u32; 2]>(pool.checked_add(8)?)?;
        let slot = id as u32 >> 8;
        if id == 0 || entries == 0 || entry != POOLS[0].entry || slot >= size {
            return None;
        }
        let at = entries.checked_add(slot as usize * entry as usize)?;
        // Another marker in its place, or one just removed
        if self.value::<i32>(at + 0x140)? != id || self.value::<u8>(at + 0x14A)? != 0 {
            return None;
        }
        let sprite = self.value::<u64>(at + 0x128)? as usize;
        Some(Info {
            style: self.value(at + 0x88)?,
            sprite: if sprite == 0 { 0 } else { self.value(sprite.wrapping_add(8)).unwrap_or(0) },
            category: self.value(at + 0x110)?,
            scale: self.value(at + 0xE8)?,
        })
    }

    /// The number of the new marker, 0 when the game made none.
    pub fn add(&self, (x, y): (f32, f32), style: u32) -> i32 {
        let place = x.to_bits() as u64 | (y.to_bits() as u64) << 32;
        self.native(BLIP_ADD_FOR_COORDS, &[style as u64, place, 0]).map_or(0, |out| out[0] as i32)
    }

    /// False when the game kept it. It writes 0 over the number of one it removed.
    pub fn remove(&self, id: i32) -> bool {
        let cell = AtomicU64::new(id as u32 as u64);
        self.native(REMOVE_BLIP, &[cell.as_ptr().expose_provenance() as u64]);
        cell.load(Ordering::SeqCst) as u32 == 0
    }

    pub fn sprite(&self, id: i32, sprite: u32) {
        self.native(SET_BLIP_SPRITE, &[id as u32 as u64, sprite as u64, 1]);
    }

    pub fn colour(&self, id: i32, colour: u32) {
        self.native(BLIP_ADD_MODIFIER, &[id as u32 as u64, colour as u64]);
    }

    pub fn name(&self, id: i32, label: u32) {
        self.native(BLIP_SET_TEXT_BY_HASH, &[id as u32 as u64, label as u64]);
    }

    /// The text the game shows for this label.
    pub fn label(&self, label: u32, text: &CStr) {
        LABELS.set(label, text);
        give_names(self.0);
    }
}

// The labels of the mod. Many threads of the game look texts up, with no lock, and the game keeps the address of the one it
// shows: an entry never moves, and a text is never freed.

/// A text as the game has them: a table of 16 functions, whose second gives the text.
#[repr(C)]
struct Entry {
    functions: AtomicPtr<[EntryFunction; 16]>,
    text: AtomicPtr<c_char>,
}
type EntryFunction = extern "win64" fn(*const Entry, i32, *mut u8) -> bool;

extern "win64" fn entry_no(_: *const Entry, _: i32, _: *mut u8) -> bool {
    false
}
extern "win64" fn entry_text(entry: *const Entry, _: i32, record: *mut u8) -> bool {
    // SAFETY: the game calls it with an entry `text_lookup` gave, and its own record to fill.
    unsafe { record.add(0x18).cast::<*const c_char>().write_unaligned((*entry).text.load(Ordering::Acquire)) };
    true
}
static ENTRY_FUNCTIONS: [EntryFunction; 16] = {
    let mut all: [EntryFunction; 16] = [entry_no; 16];
    all[1] = entry_text;
    all
};

const ROOM: usize = 256; // a power of 2, several times the labels of the mod
struct Labels {
    /// The label of each entry, 0 for none: at the place its number gives, or the next free one.
    of: [AtomicU32; ROOM],
    entries: [Entry; ROOM],
    /// Every text given, to use again when the player changes the language back.
    texts: Mutex<Vec<&'static CStr>>,
}
static LABELS: Labels = Labels {
    of: [const { AtomicU32::new(0) }; ROOM],
    entries: [const { Entry { functions: AtomicPtr::new(std::ptr::null_mut()), text: AtomicPtr::new(std::ptr::null_mut()) } }; ROOM],
    texts: Mutex::new(Vec::new()),
};

impl Labels {
    fn find(&self, label: u32) -> Option<&Entry> {
        for i in 0..ROOM {
            let at = (label as usize + i) % ROOM;
            match self.of[at].load(Ordering::Acquire) {
                0 => return None,
                there if there == label => return Some(&self.entries[at]),
                _ => {}
            }
        }
        None
    }

    fn set(&self, label: u32, text: &CStr) {
        if label == 0 {
            return;
        }
        let mut texts = lock(&self.texts);
        let text = texts.iter().find(|t| **t == text).copied().unwrap_or_else(|| {
            let kept: &'static CStr = Box::leak(text.to_owned().into_boxed_c_str());
            texts.push(kept);
            kept
        });
        let free = (0..ROOM).map(|i| (label as usize + i) % ROOM).find(|at| [0, label].contains(&self.of[*at].load(Ordering::Acquire)));
        if let Some(at) = free {
            self.entries[at].text.store(text.as_ptr().cast_mut(), Ordering::Release);
            self.entries[at].functions.store((&raw const ENTRY_FUNCTIONS).cast_mut(), Ordering::Release);
            self.of[at].store(label, Ordering::Release); // last: the game can find it from here
        }
    }
}

type TextLookup = extern "win64" fn(*mut u64, u32, u8, *mut u64) -> *const Entry;
/// The game's own function, once the detour is in.
static TEXT_LOOKUP_GAME: AtomicUsize = AtomicUsize::new(0);

extern "win64" fn text_lookup(table: *mut u64, label: u32, exact: u8, found: *mut u64) -> *const Entry {
    if let Some(entry) = LABELS.find(label) {
        for out in [table, found] {
            if !out.is_null() {
                // SAFETY: the game lends both for this call.
                unsafe { out.write_unaligned(ANY_TABLE) };
            }
        }
        return entry;
    }
    let mut game = TEXT_LOOKUP_GAME.load(Ordering::Acquire);
    while game == 0 {
        std::hint::spin_loop(); // PengVIn is putting the detour in
        game = TEXT_LOOKUP_GAME.load(Ordering::Acquire);
    }
    // SAFETY: PengVIn made it from the function with these arguments.
    unsafe { std::mem::transmute::<usize, TextLookup>(game)(table, label, exact, found) }
}
