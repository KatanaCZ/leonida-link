//! The markers on the two maps of the game: every place left on the map of the pause menu, the nearest on the minimap. The game draws
//! them. This is the only part of the mod that changes something in the game, and only while the player has it switched on: it
//! puts or removes markers. Nothing of it goes in the save.

use std::collections::HashSet;
use std::ffi::{CStr, CString};
use std::time::{Duration, Instant};

use crate::host::{log, Calls};
use crate::places::{self, joaat, Maps, Mark, Place, ITEMS};

const PLAYER_PED_ID: u64 = 0x6471_F11F_F69D_8A77;
/// The game's count for one item. Its use was found by LeonidaInteractiveMap and Leonida-Map-Tracker, by Dimouch (MIT).
const COLLECTABLE_GET_NUM_FOUND: u64 = 0xB2C3_7E96_07C2_C225;
const GET_ENTITY_COORDS: u64 = 0x6C66_0BB2_5792_A0F9;
const BLIP_ADD_MODIFIER: u64 = 0x40E9_21D0_99D2_C9B5;
/// Drawn on the map of the pause menu, not on the minimap.
const MENU_ONLY: u32 = joaat("blip_modifier_pause_map_only");
/// Drawn on that map from farther away: without it, only the part around the player has its markers.
const FROM_AFAR: u32 = 0x7B0A_0257; // found by hidden-map-blips, by wuruoye (MIT)
const STYLE: u32 = joaat("blip_style_pickup_object"); // found by Leonida-Map-Tracker, by Dimouch (MIT)

const PUT_AT_ONCE: usize = 16; // markers put in one frame
/// Removed in one frame. Many: the game stands still while its map is open, and shows what was not removed by then.
const REMOVED_AT_ONCE: usize = 250;
/// A key that can open the map was pressed: the map is open once the game stands still this long, or not at all.
const STILL: Duration = Duration::from_millis(500);
const NOT_OPENED: Duration = Duration::from_millis(1500);
const MOVED: f32 = 25.0;
const LOOK: Duration = Duration::from_millis(1000);
/// How long the game can take to set a new marker up.
const SET_UP: Duration = Duration::from_secs(1);
const AGAIN: Duration = Duration::from_secs(10);
/// The most markers when the pool of the markers cannot be read, on another build of the game.
const BLIND: usize = 100;
/// The room must grow by more than this before the mod takes it back.
const MORE: usize = 32;

/// A pool of the game, of a fixed size. The game can crash when it finds one full.
pub struct Pool {
    /// The code of the game that names it. It starts with the instruction that has its address.
    pub code: &'static CStr,
    /// The size of one place in it, to know that it is the right one.
    pub entry: u32,
    /// This many places in it always stay free.
    spare: usize,
    /// Fewer free than this: the game needed some, and markers of the mod give way.
    too_few: usize,
}
/// Each marker of a script takes a place in both.
pub const POOLS: [Pool; 2] = [
    // All the markers, the game's own too. Found by VISE and ViceHook (MIT)
    Pool { code: c"4C 8B 35 ? ? ? ? 49 8B 56 28 89 D9 49 8B 3E 81 E1 FF FF FF 00 8B", entry: 0x150, spare: 96, too_few: 64 },
    // CGameScriptResource: all that the scripts of the game hold. A mission can take many at once. When it is full, the game
    // makes no marker, and crashes at the next thing one of its own scripts asks for
    Pool { code: c"48 8B 05 ? ? ? ? 8B 48 0C 3B 48 10 75 05 45 31 FF EB 11", entry: 0x50, spare: 256, too_few: 192 },
];
/// The places used in each of `POOLS`, and how many there are. None: it cannot be read.
type Used = [Option<(usize, usize)>; POOLS.len()];

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Info {
    pub style: u32,
    pub sprite: u32,
    pub category: u32,
    pub scale: f32,
}

/// The rest is in `host`: what calls the game.
impl Calls {
    fn used(&self) -> Used {
        std::array::from_fn(|i| {
            let pool = self.value::<u64>(self.pool(i)?)? as usize;
            let [entry, size, used] = self.value::<[u32; 3]>(pool.checked_add(8)?)?;
            (entry == POOLS[i].entry && used <= size && size < 100_000).then_some((used as usize, size as usize))
        })
    }

    /// The game has nearly no place left in one of them.
    fn tight(&self) -> bool {
        tight(&self.used())
    }

    /// Where the player stands. None while the game loads.
    pub fn player(&self) -> Option<(f32, f32)> {
        let ped = self.native(PLAYER_PED_ID, &[])?;
        if ped == [0, 0] {
            return None;
        }
        let at = self.native(GET_ENTITY_COORDS, &[ped[0], ped[1], 1])?[0];
        let (x, y) = (f32::from_bits(at as u32), f32::from_bits((at >> 32) as u32));
        (x.is_finite() && y.is_finite() && (x, y) != (0.0, 0.0)).then_some((x, y))
    }

    /// The player has found this item.
    pub fn found(&self, item: u32) -> bool {
        self.native(COLLECTABLE_GET_NUM_FOUND, &[item as u64]).is_some_and(|out| out[0] as i32 > 0)
    }

    /// False when the game did not take it.
    fn modify(&self, id: i32, modifier: u32) -> bool {
        self.native(BLIP_ADD_MODIFIER, &[id as u32 as u64, modifier as u64]).is_some_and(|out| out[0] as u8 != 0)
    }
}

fn tight(used: &Used) -> bool {
    POOLS.iter().zip(used).any(|(pool, used)| used.is_some_and(|(used, size)| size - used < pool.too_few))
}

/// A place, and how its marker is.
type Spot = ((u8, u32, u32), bool, bool);
fn spot(m: &Mark) -> Spot {
    (m.place.key(), m.menu_only, m.several)
}

struct Marker {
    spot: Spot,
    id: i32,
    since: Instant,
    /// What the game said of it once it was set up. The game does that a little after the marker is made.
    was: Option<Info>,
}

/// How the markers the player wants fit in the game.
#[derive(Clone, Copy, PartialEq)]
pub enum Fits {
    All,
    /// Those far from the player are grouped.
    Grouped,
    Nothing,
}

/// What the player chose.
#[derive(Clone, Copy, PartialEq)]
pub struct Choice {
    pub maps: Maps,
    pub french: bool,
}

impl Choice {
    fn on(&self) -> bool {
        self.maps.menu | self.maps.mini != 0
    }
}

pub struct Markers {
    pub calls: Calls,
    choice: Choice,
    left: Vec<Place>,
    wanted: Vec<Mark>,
    wanted_spots: HashSet<Spot>,
    placed: Vec<Marker>,
    /// The markers are those wanted: nothing to do until the list or the player's place changes.
    settled: bool,
    at: Option<(f32, f32)>,
    looked: Option<Instant>,
    dirty: bool,
    /// The most markers the mod can have now.
    room: usize,
    /// The game refused one with this many: never more again.
    refused: Option<usize>,
    rest: Option<Instant>,
    said: bool,
    /// Since when the markers of the minimap alone are away, because the map of the menu opens.
    away: Option<Instant>,
    last_frame: Instant,
    frames: u32,
}

impl Markers {
    /// None: the host cannot put any.
    pub fn new() -> Option<Self> {
        let choice = Choice { maps: Maps { menu: 0, mini: 0, around: 0, within: 0.0 }, french: false };
        Some(Markers { calls: Calls::find()?, choice, left: Vec::new(), wanted: Vec::new(), wanted_spots: HashSet::new(), placed: Vec::new(), settled: true, at: None, looked: None, dirty: false, room: 0, refused: None, rest: None, said: false, away: None, last_frame: Instant::now(), frames: 0 })
    }

    pub fn fits(&self) -> Fits {
        match () {
            _ if !self.choice.on() || self.left.is_empty() || self.looked.is_none() => Fits::All,
            _ if self.room == 0 => Fits::Nothing,
            _ if self.wanted.iter().any(|m| m.several) => Fits::Grouped,
            _ => Fits::All,
        }
    }

    pub fn places(&mut self, left: Vec<Place>) {
        self.left = left;
        self.dirty = true;
    }

    /// The game has no marker for the minimap alone: those the player does not want on the map of the menu go away while
    /// it is open.
    fn map_opens(&mut self, key_pressed: bool) {
        let still = std::mem::replace(&mut self.last_frame, Instant::now()).elapsed();
        self.frames += 1;
        if let Some(since) = self.away {
            if still >= STILL || since.elapsed() >= NOT_OPENED {
                if still >= STILL {
                    say(format!("the map was opened {} frames after the key", self.frames - 1));
                }
                self.away = None;
                self.dirty = true;
            }
        } else if key_pressed && self.choice.maps.mini & !self.choice.maps.menu != 0 {
            (self.away, self.frames) = (Some(Instant::now()), 0);
            let menu = self.choice.maps.menu;
            let stay = self.wanted.iter().filter(|m| m.menu_only || menu >> m.place.item & 1 == 1).copied().collect();
            self.want(stay);
        }
    }

    /// Once a frame, on the script's thread. `map_key`: the player pressed a key that can open the map of the menu.
    pub fn frame(&mut self, choice: Choice, map_key: bool) {
        self.map_opens(map_key);
        if choice != self.choice {
            if choice.on() && (!self.choice.on() || choice.french != self.choice.french) {
                self.words(choice.french);
                self.looked = None;
            }
            if !choice.on() && self.choice.on() {
                say(format!("markers off, {} to remove", self.placed.len()));
                self.want(Vec::new());
            }
            self.choice = choice;
            self.dirty = true;
        }
        // A mission can take many places at once: this cannot wait for the next look
        if choice.on() && !self.placed.is_empty() && self.calls.tight() {
            self.measure();
        }
        if choice.on() && self.away.is_none() && (self.looked.is_none_or(|t| t.elapsed() >= LOOK) || self.dirty) {
            self.look();
        }
        if !self.settled {
            let clean = self.remove_unwanted();
            self.settled = self.add_missing() && clean;
            if self.settled && !choice.on() {
                say(format!("no marker left, {}", held(&self.calls.used())));
            }
        }
    }

    /// The names the map shows for each item, on labels of the mod's own.
    fn words(&self, french: bool) {
        for item in &ITEMS {
            let name = if french { item.fr } else { item.en };
            let more = if french { "plusieurs ici" } else { "several here" };
            for (several, text) in [(false, name.to_owned()), (true, format!("{name} ({more})"))] {
                if let Ok(text) = CString::new(text) {
                    self.calls.label(label(item.id, several), &text);
                }
            }
        }
    }

    fn look(&mut self) {
        let Some(at) = self.calls.player() else { return };
        self.notice_a_loaded_game();
        self.measure();
        self.looked = Some(Instant::now());
        if self.dirty || self.at.is_none_or(|b| places::far(b.0 - at.0, b.1 - at.1) > MOVED) {
            self.want(places::choose(&self.left, &self.choice.maps, at, self.room));
            self.at = Some(at);
            self.dirty = false;
        }
    }

    /// How many markers the mod can have. It changes with what the game needs for itself.
    fn measure(&mut self) {
        let used = self.calls.used();
        let mut room = self.refused.unwrap_or(usize::MAX);
        if used[0].is_none() {
            room = room.min(BLIND);
        }
        for (pool, used) in POOLS.iter().zip(&used) {
            if let Some((used, size)) = used {
                room = room.min((self.placed.len() + size - used).saturating_sub(pool.spare));
            }
        }
        let first = self.looked.is_none();
        let less = room < self.room && tight(&used);
        if first || less || room > self.room + MORE {
            self.room = room;
            self.dirty = true;
            if first || less {
                say(format!("{}: {room} markers at most for the mod", held(&used)));
            }
        }
    }

    fn want(&mut self, wanted: Vec<Mark>) {
        self.wanted_spots = wanted.iter().map(spot).collect();
        self.wanted = wanted;
        self.settled = false;
    }

    /// Another save was loaded: the game has dropped markers, and may give their numbers to its own. Those are no longer
    /// the mod's to remove; all the others are, always.
    fn notice_a_loaded_game(&mut self) {
        let before = self.placed.len();
        let calls = &self.calls;
        self.placed.retain_mut(|m| {
            let now = calls.info(m.id);
            match (m.was, now) {
                (None, _) if m.since.elapsed() < SET_UP => true,
                (None, Some(_)) => {
                    m.was = now;
                    true
                }
                (None, None) => calls.used()[0].is_none(), // on another build of the game, the host cannot tell
                (Some(_), None) => false,
                (Some(was), Some(now)) => was.style == now.style || was.sprite == now.sprite,
            }
        });
        self.dirty |= self.placed.len() != before;
    }

    /// True when no unwanted one is left.
    fn remove_unwanted(&mut self) -> bool {
        let mut tries = 0;
        let mut i = 0;
        while i < self.placed.len() {
            if self.wanted_spots.contains(&self.placed[i].spot) {
                i += 1;
                continue;
            }
            if tries == REMOVED_AT_ONCE {
                return false;
            }
            tries += 1;
            // One the game keeps stays in the list, to try again: forgotten, it would stay on the map for good
            if self.calls.remove(self.placed[i].id) || self.calls.info(self.placed[i].id).is_none() {
                self.placed.swap_remove(i);
            } else {
                let last = self.placed.len() - 1;
                self.placed.swap(i, last);
                return false;
            }
        }
        true
    }

    /// True when none is missing.
    fn add_missing(&mut self) -> bool {
        if self.rest.is_some_and(|t| t.elapsed() < AGAIN) {
            return false;
        }
        let there: HashSet<Spot> = self.placed.iter().map(|m| m.spot).collect();
        let missing: Vec<Mark> = self.wanted.iter().filter(|w| !there.contains(&spot(w))).take(PUT_AT_ONCE).copied().collect();
        let none = missing.is_empty();
        for want in missing {
            // The ones just removed leave the pool a little later
            if self.placed.len() >= self.room || self.calls.tight() {
                return false;
            }
            let Mark { place, menu_only, several } = want;
            let item = &ITEMS[place.item as usize];
            let id = self.calls.add((place.x, place.y), STYLE);
            if id == 0 {
                self.refused();
                return false;
            }
            self.placed.push(Marker { spot: spot(&want), id, since: Instant::now(), was: None });
            self.calls.sprite(id, item.icon);
            if menu_only {
                if !self.calls.modify(id, MENU_ONLY) && !std::mem::replace(&mut self.said, true) {
                    log(c"Leonida Link: this game does not keep markers off the minimap");
                }
                self.calls.modify(id, FROM_AFAR);
            }
            self.calls.colour(id, item.colour);
            self.calls.name(id, label(item.id, several));
        }
        none
    }

    /// The game made no marker: it is loading, or it has no room for more. Then it needs places back before it asks for one.
    fn refused(&mut self) {
        self.rest = Some(Instant::now());
        let had = self.placed.len();
        let used = self.calls.used();
        if had == 0 || used.iter().all(|used| used.is_some_and(|(used, size)| used < size)) {
            return;
        }
        let most = had.saturating_sub(POOLS[1].spare);
        self.refused = Some(most);
        self.room = most;
        self.dirty = true;
        say(format!("the game refused a marker after {had}, {}: {most} at most from now on", held(&used)));
    }
}

/// What is used in each pool, for the log.
fn held(used: &Used) -> String {
    let [markers, resources] = used.map(|used| used.map_or("unknown".to_owned(), |(used, size)| format!("{used} of {size}")));
    format!("markers of the game {markers}, script resources {resources}")
}

fn say(line: String) {
    if let Ok(line) = CString::new(format!("Leonida Link: {line}")) {
        log(&line);
    }
}

fn label(id: &str, several: bool) -> u32 {
    joaat(&format!("leonida_link_{id}{}", if several { "_more" } else { "" }))
}
