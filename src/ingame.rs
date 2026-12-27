//! What the player sees in the game: a small menu, and a notification each time the page has shown something new. `host`
//! draws it and gives the keys: ViceHook on Windows, PengVIn on Linux.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::finds::Watch;
use crate::host::{found, log, open_site, system_french, Hook, NO_MARKERS};
use crate::markers::{Choice, Fits, Markers};
use crate::places::{Place, ITEMS, KINDS};
use crate::raster::{self, Picture};
use crate::server;
use crate::settings::{items_of, updated_words, Settings, Spot, ALL_ITEMS, AROUND, CORNERS, OPACITIES, SIZES, TIMES, WITHIN};

const WORDMARK: &[u8] = include_bytes!("../assets/wordmark.bgra"); // drawn by tools/readme_art of the tracker
const WORDMARK_WIDTH: usize = 480;

const SAND: u32 = 0xFFF7_EFFF;
const DIM: u32 = 0xC8BD_DBFF;
const NIGHT: u32 = 0x120A_26FF;
const GULF: raster::Colour = [102.0, 240.0, 220.0];
const SUNSET: raster::Colour = [255.0, 179.0, 124.0];
/// The track of a switch that is off, then of any on the line the player is on.
const OFF: raster::Colour = [84.0, 70.0, 124.0];
const DEEP: raster::Colour = [18.0, 10.0, 38.0];
/// Fonts, by the numbers of ViceHook: Segoe UI SemiBold, and Bahnschrift SemiBold SemiCondensed. PengVIn has one of its own.
const PLAIN: i32 = 0;
const TITLE: i32 = 3;

const ENTER: u32 = 0x0D;
const ESCAPE: u32 = 0x1B;
const BACK: u32 = 0x08;
pub const TAB: u32 = 0x09;
const LEFT: u32 = 0x25;
const UP: u32 = 0x26;
const RIGHT: u32 = 0x27;
const DOWN: u32 = 0x28;
const PAD_A: u32 = 0xC3;
const PAD_B: u32 = 0xC4;
const PAD_UP: u32 = 0xCB;
const PAD_DOWN: u32 = 0xCC;
const PAD_LEFT: u32 = 0xCD;
const PAD_RIGHT: u32 = 0xCE;
/// The keys that open the menu of the game or its map: Escape, M, and the two in the middle of a pad.
pub const MAP_KEYS: [u32; 4] = [ESCAPE, 'M' as u32, 0xCF, 0xD0];
/// The keys of the menu while it is open, besides the one that opens it.
pub const MENU_KEYS: [u32; 8] = [ENTER, ESCAPE, BACK, TAB, LEFT, UP, RIGHT, DOWN];
#[cfg(target_os = "linux")] // ViceHook keeps them all at once
pub const MENU_PAD: [u32; 6] = [PAD_A, PAD_B, PAD_UP, PAD_DOWN, PAD_LEFT, PAD_RIGHT];

/// A page asks every 5 seconds; browsers slow down a page that stays hidden, to once a minute at most.
const CONNECTED: Duration = Duration::from_secs(75);

static PRESSED: Mutex<Vec<u32>> = Mutex::new(Vec::new());
/// The player moves something on the screen: an arrow held down goes on.
static MOVES: AtomicBool = AtomicBool::new(false);
/// Items the page has shown since the last notification, and when the last ones came.
static NEW: Mutex<(u32, Option<Instant>)> = Mutex::new((0, None));

/// The places the page sent, until the script takes them.
static PLACES: Mutex<Option<Vec<Place>>> = Mutex::new(None);

/// The items the page follows, until the script takes them.
static WATCH: Mutex<Option<Vec<u32>>> = Mutex::new(None);
/// Items to ask the game about in a frame: a round of all of them takes a second or two.
const ASKED_AT_ONCE: usize = 16;
/// How long the player must be in the world first: a save may be coming in.
const IN_WORLD: Duration = Duration::from_secs(2);

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The page has shown this many new items.
pub fn updated(found: u32) {
    let mut new = lock(&NEW);
    *new = (new.0.saturating_add(found), Some(Instant::now()));
}

fn connected() -> bool {
    server::page_seen().is_some_and(|t| t.elapsed() < CONNECTED)
}

/// What is left to find or do, for the next frame.
pub fn places(list: Vec<Place>) {
    *lock(&PLACES) = Some(list);
}

/// The items the page follows, for the next frame.
pub fn watch(list: Vec<u32>) {
    *lock(&WATCH) = Some(list);
}

/// The player pressed this key, or this button of a pad.
pub fn pressed(key: u32) {
    let mut pressed = lock(&PRESSED);
    if pressed.len() < 16 {
        pressed.push(key);
    }
}

/// The system says again that this key is down.
pub fn held(key: u32) {
    if MOVES.load(Ordering::Relaxed) && [LEFT, UP, RIGHT, DOWN].contains(&key) {
        pressed(key);
    }
}

#[derive(Clone, Copy)]
struct Pictures {
    /// What they were made for: the height of the screen, the size of the menu, the size of the notification.
    of: (i32, u32, u32),
    head: i32,
    body: i32,
    foot: i32,
    /// Behind what the player is on: a tab, a row, a cell of the table.
    tab: i32,
    row: i32,
    cell: i32,
    band: i32,
    track_on: i32,
    track_off: i32,
    track_deep: i32,
    knob: i32,
    on: i32,
    off: i32,
    toast: i32,
    wordmark: i32,
}

/// A line of a page of the menu.
#[derive(Clone, Copy, PartialEq)]
enum Row {
    Markers,
    Around,
    Within,
    /// The table: what each map of the game shows.
    All,
    Kind(usize),
    Item(usize),
    Notifications,
    ToastTime,
    ToastSpot,
    ToastSize,
    Example,
    MenuSpot,
    MenuSize,
    Opacity,
    Motion,
    Language,
    Site,
    Reset,
}

impl Row {
    fn in_table(self) -> bool {
        matches!(self, Row::All | Row::Kind(_) | Row::Item(_))
    }

    /// The items a row of the table stands for, one bit each.
    fn items(self) -> u32 {
        match self {
            Row::All => ALL_ITEMS,
            Row::Kind(k) => items_of(k),
            Row::Item(i) => 1 << i,
            _ => 0,
        }
    }
}

const TABS: [(&str, &str, &[Row]); 4] = [
    ("Repères", "Markers", &[Row::Markers, Row::Around, Row::Within, Row::All]), // then the kinds
    ("Notifications", "Notifications", &[Row::Notifications, Row::ToastTime, Row::ToastSpot, Row::ToastSize, Row::Example]),
    ("Affichage", "Display", &[Row::MenuSpot, Row::MenuSize, Row::Opacity, Row::Motion]),
    ("Général", "General", &[Row::Language, Row::Site, Row::Reset]),
];

/// The page the player is on, and where on it.
#[derive(Clone, Copy, PartialEq)]
struct Page {
    /// Its rank in TABS.
    tab: usize,
    /// The items of this kind, in place of the kinds.
    kind: Option<usize>,
}

/// Something that goes where it should be in a moment, not at once.
#[derive(Default)]
struct Glide {
    set: Option<(Spot, u32)>,
    at: (f32, f32),
    late: (f32, f32),
}

impl Glide {
    /// `to`: where it should be; `set`: what the player chose for it. It glides when that changes, inside `room`.
    fn go(&mut self, set: (Spot, u32), to: (f32, f32), room: (f32, f32), time: f32) -> (f32, f32) {
        if self.set.is_some_and(|before| before != set) {
            self.late = (self.at.0 - to.0, self.at.1 - to.1);
        }
        self.set = Some(set);
        self.late = (near(self.late.0, 0.0, time * 20.0), near(self.late.1, 0.0, time * 20.0));
        self.at = ((to.0 + self.late.0).clamp(0.0, room.0.max(0.0)), (to.1 + self.late.1).clamp(0.0, room.1.max(0.0)));
        self.at
    }
}

/// From `at` towards `to`, nearer at each frame. An endless `step` is there at once.
fn near(at: f32, to: f32, step: f32) -> f32 {
    let left = (at - to) / (1.0 + step);
    if left.abs() < 0.01 { to } else { to + left }
}

/// What moves in the menu, as it was at the last frame.
struct Motion {
    last: Instant,
    open: f32,
    /// How much of the page is there, since it was opened.
    page: f32,
    height: f32,
    /// What the player is on: its picture, and where.
    focus: Option<(i32, f32, f32)>,
    /// The switches of the page, two a row: 0 is off, 1 is on.
    knobs: Vec<[f32; 2]>,
    menu: Glide,
    toast: Glide,
}

/// Where a part of the screen is drawn, and how big. Its own measures are in units, 1080 to the height of the screen.
#[derive(Clone, Copy)]
struct Pen {
    x: f32,
    y: f32,
    scale: f32,
    opacity: f32,
}

pub struct Screen {
    hook: &'static Hook,
    folder: PathBuf,
    settings: Settings,
    system_french: bool,
    size: (i32, i32),
    pictures: Option<Pictures>,
    open: bool,
    /// The keys of the menu stay kept from the game a moment after it closes, until they are up again.
    keep_until: Option<Instant>,
    page: Page,
    /// 0 for the tabs, then the rows of the page.
    line: usize,
    /// In the table: 0 the map of the menu, 1 the minimap, 2 the items of the kind.
    column: usize,
    /// The player moves the menu, or the notification. It was there before.
    moves: Option<(Row, Spot)>,
    /// The player pressed Reset once.
    sure: bool,
    motion: Motion,
    markers: Option<Markers>,
    watch: Watch,
    /// Since when the player is in the world.
    in_world: Option<Instant>,
    /// The places left, of each item.
    left: [usize; ITEMS.len()],
    /// Since when, and how many new items. 0 for the example.
    toast: Option<(Instant, u32)>,
}

// The menu, in units
const WIDTH: f32 = 660.0;
const HEADER: f32 = 108.0;
const PAD: f32 = 26.0;
const SIDE: f32 = 14.0; // from the edge of the menu to what the player is on
const TAB_TOP: f32 = 176.0;
const TAB_HEIGHT: f32 = 34.0;
const TAB_WIDTH: f32 = (WIDTH - 2.0 * SIDE) / TABS.len() as f32;
const ROWS: f32 = TAB_TOP + TAB_HEIGHT + 12.0;
const ROW: f32 = 32.0;
const TABLE_HEAD: f32 = 34.0;
const FOOT: f32 = 24.0;
const HELP: f32 = 46.0;
const COLUMN: f32 = 96.0;
const TRACK: (f32, f32) = (38.0, 20.0);
const KNOB: f32 = 14.0;
const TOAST: (f32, f32) = (400.0, 84.0);
const FADE: f32 = 0.28;
const STEP: f32 = 20.0; // how far an arrow moves something on the screen

/// When a notification that is all there now came up.
fn faded_in() -> Instant {
    let now = Instant::now();
    now.checked_sub(Duration::from_secs_f32(FADE)).unwrap_or(now)
}

/// Where a column of the table starts.
fn column(c: usize) -> f32 {
    WIDTH - SIDE - (3 - c) as f32 * COLUMN
}

/// The next of a list, or the one before.
fn next<T: Copy + PartialEq>(all: &[T], now: T, back: bool) -> T {
    let at = all.iter().position(|v| *v == now).unwrap_or(0);
    all[(at + if back { all.len() - 1 } else { 1 }) % all.len()]
}

/// The same, without going round: the last size is not followed by the first.
fn step(all: &[u32], now: u32, back: bool) -> u32 {
    let at = all.iter().position(|v| *v == now).unwrap_or(0);
    all[if back { at.saturating_sub(1) } else { (at + 1).min(all.len() - 1) }]
}

impl Screen {
    pub fn new(hook: &'static Hook, folder: PathBuf) -> Self {
        let settings = Settings::read(&folder);
        Screen {
            hook,
            folder,
            settings,
            system_french: system_french(),
            size: (1920, 1080),
            pictures: None,
            open: false,
            keep_until: None,
            page: Page { tab: 0, kind: None },
            line: 0,
            column: 0,
            moves: None,
            sure: false,
            motion: Motion { last: Instant::now(), open: 0.0, page: 1.0, height: 0.0, focus: None, knobs: Vec::new(), menu: Glide::default(), toast: Glide::default() },
            markers: Markers::new(),
            watch: Watch::default(),
            in_world: None,
            left: [0; ITEMS.len()],
            toast: None,
        }
    }

    fn french(&self) -> bool {
        self.settings.french.unwrap_or(self.system_french)
    }

    fn t<'a>(&self, fr: &'a str, en: &'a str) -> &'a str {
        if self.french() { fr } else { en }
    }

    /// The menu is open: its keys are not for the game.
    #[cfg(target_os = "linux")]
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Once a frame, on the script's thread. `playing`: the player is in the world, where markers can be put.
    pub fn frame(&mut self, playing: bool) {
        if let Some(on) = self.hook.notifications() {
            self.settings.notifications = on;
        }
        if let Some(list) = lock(&PLACES).take() {
            self.left = [0; ITEMS.len()];
            list.iter().for_each(|p| self.left[p.item as usize] += 1);
            if let Some(m) = &mut self.markers {
                m.places(list);
            }
        }
        let keys = std::mem::take(&mut *lock(&PRESSED));
        // With the menu of the mod open, the game does not get Escape
        let map_key = !self.open && self.keep_until.is_none_or(|t| Instant::now() >= t) && keys.iter().any(|k| MAP_KEYS.contains(k));
        for key in keys {
            self.press(key);
        }
        let choice = Choice { maps: self.settings.maps(), french: self.french() };
        if let Some(m) = self.markers.as_mut().filter(|_| playing) {
            m.frame(choice, map_key);
        }
        self.look_for_finds(playing);
        let new = std::mem::take(&mut lock(&NEW).0);
        if new > 0 && self.settings.notifications {
            let before = self.toast.filter(|t| t.0.elapsed() < self.settings.toast_shown()).map_or(0, |t| t.1);
            self.toast = Some((Instant::now(), before + new));
        }
        if self.open || self.keep_until.is_some_and(|t| Instant::now() < t) {
            self.hook.keep(&MENU_KEYS, self.settings.key);
        }
        if self.toast.is_some_and(|t| t.0.elapsed() >= self.settings.toast_shown()) {
            self.toast = None;
            self.motion.toast = Glide::default();
        }
        if self.open || self.toast.is_some() {
            self.size = self.hook.size().unwrap_or(self.size);
            self.draw();
        }
    }

    /// Tells the page what the player picks up, while a page is there to show it.
    fn look_for_finds(&mut self, playing: bool) {
        if let Some(list) = lock(&WATCH).take() {
            self.watch.items(list);
        }
        let Some(calls) = self.markers.as_ref().map(|m| &m.calls).filter(|c| playing && connected() && c.player().is_some()) else {
            self.in_world = None;
            self.watch.start_over();
            return;
        };
        if self.in_world.get_or_insert_with(Instant::now).elapsed() >= IN_WORLD {
            if let Some(list) = self.watch.ask(ASKED_AT_ONCE, |item| calls.found(item)) {
                found(list);
            }
        }
    }

    fn rows(&self) -> Vec<Row> {
        let kinds = (0..KINDS.len()).map(Row::Kind);
        match self.page.kind {
            Some(k) => [Row::Kind(k)].into_iter().chain((0..ITEMS.len()).filter(|i| ITEMS[*i].kind == k).map(Row::Item)).collect(),
            None if self.page.tab == 0 => TABS[0].2.iter().copied().chain(kinds).collect(),
            None => TABS[self.page.tab].2.to_vec(),
        }
    }

    /// The row the player is on. None: the tabs.
    fn row(&self) -> Option<Row> {
        self.rows().get(self.line.checked_sub(1)?).copied()
    }

    /// The columns a row of the table has: the third opens the items of a kind that has several.
    fn columns(&self, row: Row) -> usize {
        match row {
            Row::Kind(k) if self.page.kind.is_none() && items_of(k).count_ones() > 1 => 3,
            _ => 2,
        }
    }

    fn column_on(&self, row: Row) -> usize {
        self.column.min(self.columns(row) - 1)
    }

    fn press(&mut self, key: u32) {
        if key == self.settings.key {
            return self.show(!self.open);
        }
        if !self.open {
            return;
        }
        if self.moves.is_some() {
            return self.move_with(key);
        }
        let lines = 1 + self.rows().len();
        if !matches!(key, ENTER | PAD_A) {
            self.sure = false;
        }
        match key {
            ESCAPE | BACK | PAD_B => match self.page.kind {
                Some(k) => self.turn_to(Page { tab: 0, kind: None }, 1 + TABS[0].2.len() + k),
                None => self.show(false),
            },
            TAB => self.turn_to(Page { tab: (self.page.tab + 1) % TABS.len(), kind: None }, 0),
            UP | PAD_UP => self.line = (self.line + lines - 1) % lines,
            DOWN | PAD_DOWN => self.line = (self.line + 1) % lines,
            LEFT | RIGHT | PAD_LEFT | PAD_RIGHT => {
                let back = matches!(key, LEFT | PAD_LEFT);
                match self.row() {
                    None => self.turn_to(Page { tab: (self.page.tab + if back { TABS.len() - 1 } else { 1 }) % TABS.len(), kind: None }, 0),
                    Some(row) if row.in_table() => {
                        let at = self.column_on(row);
                        self.column = if back { at.saturating_sub(1) } else { (at + 1).min(self.columns(row) - 1) };
                    }
                    Some(row) => self.change(row, back),
                }
            }
            ENTER | PAD_A => match self.row() {
                None => self.line = 1,
                Some(row) => self.pick(row),
            },
            _ => {}
        }
    }

    fn show(&mut self, open: bool) {
        self.stop_moving(true);
        self.open = open;
        self.sure = false;
        self.keep_until = Some(Instant::now() + Duration::from_millis(350));
        if open {
            let motion = &mut self.motion;
            (motion.open, motion.page, motion.height, motion.focus, motion.menu) = (0.0, 1.0, 0.0, None, Glide::default());
            motion.knobs.clear();
            motion.last = Instant::now(); // it opens from here, not from the last time it was drawn
        }
    }

    fn turn_to(&mut self, page: Page, line: usize) {
        (self.page, self.line) = (page, line);
        self.motion.page = 0.0;
        self.motion.knobs.clear();
    }

    /// Enter or A.
    fn pick(&mut self, row: Row) {
        match row {
            Row::Markers | Row::Notifications | Row::Motion => self.change(row, false),
            Row::MenuSpot => self.start_moving(row, self.settings.menu_spot),
            Row::ToastSpot => self.start_moving(row, self.settings.toast_spot),
            Row::Example => self.example(),
            Row::Site => open_site(),
            Row::Reset if !std::mem::replace(&mut self.sure, true) => {}
            Row::Reset => {
                self.sure = false;
                self.settings = Settings { key: self.settings.key, french: self.settings.french, ..Settings::default() };
                self.keep();
            }
            Row::Kind(k) if self.column_on(row) == 2 => self.turn_to(Page { tab: 0, kind: Some(k) }, 1),
            Row::All | Row::Kind(_) | Row::Item(_) if self.markers.is_some() => {
                let s = &mut self.settings;
                let on = if self.column == 0 { &mut s.on_menu } else { &mut s.on_minimap };
                if *on & row.items() == row.items() {
                    *on &= !row.items();
                } else {
                    *on |= row.items();
                    s.markers = true;
                }
                self.keep();
            }
            _ => self.change(row, false),
        }
    }

    /// Left and right, on a row with a value.
    fn change(&mut self, row: Row, back: bool) {
        let s = &mut self.settings;
        match row {
            Row::Markers | Row::Around | Row::Within if self.markers.is_none() => return,
            Row::Markers => {
                s.markers = !s.markers || s.on_menu | s.on_minimap == 0;
                if s.on_menu | s.on_minimap == 0 {
                    (s.on_menu, s.on_minimap) = (ALL_ITEMS, ALL_ITEMS); // nothing chosen yet: everything
                }
            }
            Row::Around => s.around = next(&AROUND, s.around, back),
            Row::Within => s.within = next(&WITHIN, s.within, back),
            Row::Notifications => s.notifications = !s.notifications,
            Row::ToastTime => s.toast_time = next(&[0, 1, 2], s.toast_time, back),
            Row::ToastSize => s.toast_size = step(&SIZES, s.toast_size, back),
            Row::MenuSize => s.menu_size = step(&SIZES, s.menu_size, back),
            Row::Opacity => s.menu_opacity = step(&OPACITIES, s.menu_opacity, back),
            Row::Motion => s.motion = !s.motion,
            Row::ToastSpot | Row::MenuSpot => {
                let spot = if row == Row::MenuSpot { &mut s.menu_spot } else { &mut s.toast_spot };
                *spot = match *spot {
                    Spot::Corner(at) => Spot::Corner((at + if back { CORNERS.len() - 1 } else { 1 }) % CORNERS.len()),
                    Spot::Free(..) => Spot::Corner(0),
                };
            }
            Row::Language => {
                s.french = match (s.french, back) {
                    (None, false) | (Some(false), true) => Some(true),
                    (Some(true), false) | (None, true) => Some(false),
                    _ => None,
                }
            }
            Row::All | Row::Kind(_) | Row::Item(_) | Row::Example | Row::Site | Row::Reset => return,
        }
        if matches!(row, Row::ToastTime | Row::ToastSpot | Row::ToastSize) {
            self.example();
        }
        self.keep();
    }

    /// Shows the player what a notification is like. A real one stays as it is.
    fn example(&mut self) {
        if self.toast.is_none_or(|t| t.1 == 0) {
            self.toast = Some((if self.toast.is_some() { faded_in() } else { Instant::now() }, 0));
        }
    }

    /// Keeps what the player chose.
    fn keep(&self) {
        self.hook.chose(&self.settings);
        if self.settings.write(&self.folder).is_err() {
            log(c"Leonida Link: leonida-link.ini could not be written. The choice lasts until the game closes.");
        }
    }

    fn start_moving(&mut self, row: Row, before: Spot) {
        self.moves = Some((row, before));
        MOVES.store(true, Ordering::Relaxed);
    }

    /// `stay`: where it is now. Else it goes back to where it was.
    fn stop_moving(&mut self, stay: bool) {
        MOVES.store(false, Ordering::Relaxed);
        let Some((row, before)) = self.moves.take() else { return };
        if stay {
            self.keep();
        } else if row == Row::MenuSpot {
            self.settings.menu_spot = before;
        } else {
            self.settings.toast_spot = before;
        }
        self.toast = self.toast.filter(|t| t.1 > 0);
    }

    fn move_with(&mut self, key: u32) {
        let by = match key {
            LEFT | PAD_LEFT => (-STEP, 0.0),
            RIGHT | PAD_RIGHT => (STEP, 0.0),
            UP | PAD_UP => (0.0, -STEP),
            DOWN | PAD_DOWN => (0.0, STEP),
            ENTER | PAD_A => return self.stop_moving(true),
            ESCAPE | BACK | PAD_B => return self.stop_moving(false),
            _ => return,
        };
        let (wide, menu) = (self.wide(), self.menu_size(self.page_height()));
        let toast = self.toast_size();
        let s = &mut self.settings;
        match self.moves {
            Some((Row::MenuSpot, _)) => s.menu_spot = s.menu_spot.moved(by, menu, wide),
            _ => s.toast_spot = s.toast_spot.moved(by, toast, wide),
        }
    }

    /// The width of the screen, in units.
    fn wide(&self) -> f32 {
        1080.0 * self.size.0 as f32 / self.size.1 as f32
    }

    fn menu_size(&self, height: f32) -> (f32, f32) {
        let scale = self.settings.menu_size as f32 / 100.0;
        (WIDTH * scale, height * scale)
    }

    fn toast_size(&self) -> (f32, f32) {
        let scale = self.settings.toast_size as f32 / 100.0;
        (TOAST.0 * scale, TOAST.1 * scale)
    }

    fn page_height(&self) -> f32 {
        let rows = self.rows();
        ROWS + rows.len() as f32 * ROW + if rows.iter().any(|r| r.in_table()) { TABLE_HEAD } else { 0.0 } + HELP
    }

    /// Makes the pictures at the size of the screen, once, and again when a size changes.
    fn prepare(&mut self) {
        let of = (self.size.1, self.settings.menu_size, self.settings.toast_size);
        if self.pictures.is_some_and(|p| p.of == of) {
            return;
        }
        let old = self.pictures;
        let unit = of.0 as f32 / 1080.0;
        let (s, toast) = (unit * of.1 as f32 / 100.0, unit * of.2 as f32 / 100.0);
        let put = |before: Option<i32>, picture: Picture| self.hook.put(before, &picture);
        let word = || {
            let pixels: Vec<u32> = WORDMARK.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
            Picture { width: WORDMARK_WIDTH, height: pixels.len() / WORDMARK_WIDTH, pixels }
        };
        self.pictures = Some(Pictures {
            of,
            head: put(old.map(|p| p.head), raster::head(WIDTH * s, HEADER * s, s)),
            body: put(old.map(|p| p.body), raster::body(WIDTH * s)),
            foot: put(old.map(|p| p.foot), raster::foot(WIDTH * s, FOOT * s, s)),
            tab: put(old.map(|p| p.tab), raster::bar(TAB_WIDTH * s, TAB_HEIGHT * s, s)),
            row: put(old.map(|p| p.row), raster::bar((WIDTH - 2.0 * SIDE) * s, ROW * s, s)),
            cell: put(old.map(|p| p.cell), raster::bar(COLUMN * s, ROW * s, s)),
            band: put(old.map(|p| p.band), raster::band((WIDTH - 2.0 * SIDE) * s, ROW * s, s)),
            track_on: put(old.map(|p| p.track_on), raster::track(TRACK.0 * s, TRACK.1 * s, GULF)),
            track_off: put(old.map(|p| p.track_off), raster::track(TRACK.0 * s, TRACK.1 * s, OFF)),
            track_deep: put(old.map(|p| p.track_deep), raster::track(TRACK.0 * s, TRACK.1 * s, DEEP)),
            knob: put(old.map(|p| p.knob), raster::dot(KNOB * s, [255.0, 247.0, 239.0])),
            on: put(old.map(|p| p.on), raster::dot(12.0 * s, GULF)),
            off: put(old.map(|p| p.off), raster::dot(12.0 * s, SUNSET)),
            toast: put(old.map(|p| p.toast), raster::toast(TOAST.0 * toast, TOAST.1 * toast, toast)),
            wordmark: match old { Some(p) => p.wordmark, None => put(None, word()) },
        });
    }

    /// On whole pixels, so the parts of the menu meet without a line between them.
    fn image(&self, pen: Pen, id: i32, [x, y, w, h]: [f32; 4], opacity: f32) {
        let (width, height) = (self.size.0 as f32, self.size.1 as f32);
        let unit = height / 1080.0;
        let pixel = |from: f32, at: f32| (from * unit).round() + (at * pen.scale * unit).round();
        let (left, right, top, foot) = (pixel(pen.x, x), pixel(pen.x, x + w), pixel(pen.y, y), pixel(pen.y, y + h));
        let opacity = (opacity * pen.opacity).clamp(0.0, 1.0);
        if id >= 0 && right > left && foot > top && opacity > 0.0 {
            self.hook.image(id, left / width, top / height, (right - left) / width, (foot - top) / height, opacity);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn text(&self, pen: Pen, text: &str, (x, y): (f32, f32), size: f32, rgba: u32, align: i32, font: i32) {
        let alpha = ((rgba & 0xFF) as f32 * pen.opacity.clamp(0.0, 1.0)) as u32;
        if alpha > 0 && !text.is_empty() {
            let (x, y) = (pen.x + x * pen.scale, pen.y + y * pen.scale);
            self.hook.text(text, x / self.wide(), y / 1080.0, size * pen.scale / 1080.0, rgba & !0xFF | alpha, align, font);
        }
    }

    fn draw(&mut self) {
        self.prepare();
        let Some(p) = self.pictures else { return };
        // After a while without a frame, what moved is where it should be
        let passed = std::mem::replace(&mut self.motion.last, Instant::now()).elapsed().as_secs_f32();
        let time = if self.settings.motion && passed < 0.5 { passed } else { f32::INFINITY };
        let menu = self.open.then(|| self.draw_menu(p, time));
        self.draw_toast(p, time, menu);
    }

    /// `menu`: where it is, for the notification not to cover it.
    fn draw_toast(&mut self, p: Pictures, time: f32, menu: Option<[f32; 4]>) {
        let moves = self.moves.is_some_and(|m| m.0 == Row::ToastSpot);
        if moves && self.toast.is_none() {
            self.toast = Some((Instant::now(), 0));
        }
        let Some((since, found)) = self.toast else { return };
        if moves {
            self.toast = Some((faded_in(), found)); // it stays while it moves
        }
        let (wide, (w, h)) = (self.wide(), self.toast_size());
        let place = self.settings.toast_spot.place((w, h), wide);
        let free = |at: &(f32, f32)| {
            menu.is_none_or(|[x, y, mw, mh]| at.0 + w <= x || at.0 >= x + mw || at.1 + h <= y || at.1 >= y + mh)
                && at.0 >= 0.0 && at.1 >= 0.0 && at.0 + w <= wide && at.1 + h <= 1080.0
        };
        let to = match menu {
            Some([x, y, mw, mh]) if !moves => {
                [place, (place.0, y + mh + 16.0), (place.0, y - h - 16.0), (x - w - 16.0, place.1), (x + mw + 16.0, place.1)].into_iter().find(free).unwrap_or(place)
            }
            _ => place,
        };
        let (x, y) = self.motion.toast.go((self.settings.toast_spot, self.settings.toast_size), to, (wide - w, 1080.0 - h), time);
        let (age, left) = (since.elapsed().as_secs_f32(), self.settings.toast_shown().saturating_sub(since.elapsed()).as_secs_f32());
        let seen = if self.settings.motion && !moves { (age / FADE).min(left / FADE).clamp(0.0, 1.0) } else { 1.0 };
        // It comes from the nearest side of the screen
        let side = x + w / 2.0 - wide / 2.0;
        let slide = if side.abs() < 40.0 { 0.0 } else { (1.0 - seen).powi(3) * 60.0 * side.signum() };
        let pen = Pen { x: (x + slide).clamp(0.0, (wide - w).max(0.0)), y, scale: self.settings.toast_size as f32 / 100.0, opacity: seen };
        let (title, line) = updated_words(found, self.french());
        self.image(pen, p.toast, [0.0, 0.0, TOAST.0, TOAST.1], 1.0);
        self.text(pen, title, (88.0, 15.0), 23.0, SAND, 0, TITLE);
        self.text(pen, &line, (88.0, 43.0), 18.0, DIM, 0, PLAIN);
    }

    /// Where the menu is.
    fn draw_menu(&mut self, p: Pictures, time: f32) -> [f32; 4] {
        let full = self.page_height();
        let motion = &mut self.motion;
        motion.open = near(motion.open, 1.0, time * 16.0);
        motion.page = near(motion.page, 1.0, time * 14.0);
        motion.height = if motion.height == 0.0 { full } else { near(motion.height, full, time * 22.0) };
        let (height, open, fade) = (motion.height, motion.open, motion.page);
        let (w, h) = self.menu_size(height);
        let (spot, size) = (self.settings.menu_spot, self.settings.menu_size);
        let wide = self.wide();
        let (x, y) = self.motion.menu.go((spot, size), spot.place((w, h), wide), (wide - w, 1080.0 - h), time);
        let pen = Pen { x, y: (y - (1.0 - open) * 14.0).max(0.0), scale: size as f32 / 100.0, opacity: open };

        let back = self.settings.menu_opacity as f32 / 100.0;
        self.image(pen, p.head, [0.0, 0.0, WIDTH, HEADER], back);
        self.image(pen, p.body, [0.0, HEADER, WIDTH, height - FOOT - HEADER], back);
        self.image(pen, p.foot, [0.0, height - FOOT, WIDTH, FOOT], back);
        let word_height = 240.0 * (WORDMARK.len() / 4 / WORDMARK_WIDTH) as f32 / WORDMARK_WIDTH as f32;
        self.image(pen, p.wordmark, [PAD - 4.0, 14.0, 240.0, word_height], 1.0);

        let connected = connected();
        let state = if connected { self.t("Connecté à Leonida Tracker", "Connected to Leonida Tracker") } else { self.t("En attente de Leonida Tracker", "Waiting for Leonida Tracker") };
        self.image(pen, if connected { p.on } else { p.off }, [PAD, HEADER + 17.0, 12.0, 12.0], 1.0);
        self.text(pen, state, (PAD + 22.0, HEADER + 9.0), 20.0, SAND, 0, PLAIN);
        self.text(pen, &self.detail(connected), (PAD + 22.0, HEADER + 34.0), 15.5, DIM, 0, PLAIN);

        // What the player is on goes under the words
        let rows = self.rows();
        let table = rows.iter().position(|r| r.in_table());
        let top = |i: usize| ROWS + i as f32 * ROW + if table.is_some_and(|t| i >= t) { TABLE_HEAD } else { 0.0 };
        let (picture, to, size) = match self.row() {
            None => (p.tab, (SIDE + self.page.tab as f32 * TAB_WIDTH, TAB_TOP), (TAB_WIDTH, TAB_HEIGHT)),
            Some(row) if row.in_table() => {
                let at = top(self.line - 1);
                self.image(pen, p.band, [SIDE, at, WIDTH - 2.0 * SIDE, ROW], fade);
                (p.cell, (column(self.column_on(row)), at), (COLUMN, ROW))
            }
            Some(_) => (p.row, (SIDE, top(self.line - 1)), (WIDTH - 2.0 * SIDE, ROW)),
        };
        let from = self.motion.focus.filter(|f| f.0 == picture).map_or(to, |f| (f.1, f.2));
        let at = (near(from.0, to.0, time * 30.0), near(from.1, to.1, time * 30.0));
        self.motion.focus = Some((picture, at.0, at.1));
        if self.line > 0 {
            self.image(pen, p.tab, [SIDE + self.page.tab as f32 * TAB_WIDTH, TAB_TOP, TAB_WIDTH, TAB_HEIGHT], 0.28);
        }
        self.image(pen, picture, [at.0, at.1, size.0, size.1], 1.0);
        for (i, (fr, en, _)) in TABS.iter().enumerate() {
            let colour = match (i == self.page.tab, self.line) { (true, 0) => NIGHT, (true, _) => SAND, _ => DIM };
            self.text(pen, self.t(fr, en), (SIDE + (i as f32 + 0.5) * TAB_WIDTH, TAB_TOP + 5.5), 17.0, colour, 1, PLAIN);
        }

        let page = Pen { opacity: open * fade, ..pen };
        if let Some(first) = table {
            self.draw_table_head(page, top(first) - 25.0);
        }
        self.motion.knobs.resize(rows.len(), [f32::NAN; 2]);
        for (i, row) in rows.iter().enumerate() {
            // The menu grows to the height of its page: a row waits for its place
            if top(i) + ROW <= height {
                self.draw_row(page, p, i, *row, top(i), time);
            }
        }
        self.text(pen, &self.help(), (PAD, height - 32.0), 14.0, DIM, 0, PLAIN);
        [x, y, w, h]
    }

    /// Under the state of the link: what there is to know now.
    fn detail(&self, connected: bool) -> String {
        let left: usize = self.left.iter().sum();
        let fits = self.markers.as_ref().filter(|_| self.page.tab == 0).map(Markers::fits);
        let last = lock(&NEW).1.map(|t| t.elapsed().as_secs() / 60);
        match fits {
            Some(Fits::Grouped) => return self.t("Loin de toi, un repère peut en regrouper plusieurs.", "Far from you, one marker can stand for several.").to_owned(),
            Some(Fits::Nothing) => return self.t("Le jeu n’a plus de place pour des repères en ce moment.", "The game has no room for markers right now.").to_owned(),
            _ if !connected => return self.t("Sur le site, clique sur « Connecter le jeu ».", "On the site, click “Connect the game”.").to_owned(),
            Some(_) if left == 0 && last.is_none() => return self.t("Ouvre Leonida Tracker pour recevoir la liste.", "Open Leonida Tracker to get the list.").to_owned(),
            _ => {}
        }
        let left = match left {
            0 => String::new(),
            _ if self.french() => format!("{left} restant{}", if left > 1 { "s" } else { "" }),
            _ => format!("{left} left"),
        };
        let last = match last {
            None => return left,
            Some(0) => self.t("Dernier objet à l’instant", "Last item just now").to_owned(),
            Some(n) if self.french() => format!("Dernier objet il y a {n} min"),
            Some(n) => format!("Last item {n} min ago"),
        };
        if left.is_empty() { last } else { format!("{last} · {left}") }
    }

    /// What the keys do where the player is.
    fn help(&self) -> String {
        if self.moves.is_some() {
            return self.t("Flèches : déplacer    Entrée : garder    Retour : annuler", "Arrows: move    Enter: keep    Backspace: cancel").to_owned();
        }
        let first = match self.row() {
            None => self.t("Gauche, droite : onglet    Bas : réglages", "Left, right: tab    Down: settings"),
            Some(row @ Row::Kind(_)) if self.column_on(row) == 2 => self.t("Entrée : choisir en détail", "Enter: choose one by one"),
            Some(row) if row.in_table() => self.t("Entrée : afficher ou cacher", "Enter: show or hide"),
            Some(Row::MenuSpot | Row::ToastSpot) => self.t("Gauche, droite : changer    Entrée : déplacer", "Left, right: change    Enter: move"),
            Some(Row::Markers | Row::Notifications | Row::Motion) => self.t("Entrée : activer ou couper", "Enter: turn on or off"),
            Some(Row::Example | Row::Site | Row::Reset) => self.t("Entrée : valider", "Enter: select"),
            Some(_) => self.t("Gauche, droite : changer", "Left, right: change"),
        };
        if self.page.kind.is_some() {
            return format!("{first}    {}", self.t("Retour : toutes les catégories", "Backspace: all categories"));
        }
        format!("{first}    {}{}", self.hook.key_name(&self.settings), self.t(" : fermer", ": close"))
    }

    fn draw_table_head(&self, pen: Pen, y: f32) {
        if let Some(k) = self.page.kind {
            self.text(pen, self.t(KINDS[k].fr, KINDS[k].en), (PAD, y - 3.0), 17.0, SAND, 0, PLAIN);
        }
        let on = self.row().filter(|r| r.in_table()).map(|r| self.column_on(r));
        self.text(pen, self.t("Restants", "Left"), (column(0) - 10.0, y), 13.5, DIM, 2, PLAIN);
        let names = [self.t("Carte du menu", "Pause map"), self.t("Mini-carte", "Minimap"), self.t("Détail", "Details")];
        for (c, name) in names.into_iter().enumerate().take(if self.page.kind.is_some() { 2 } else { 3 }) {
            self.text(pen, name, (column(c) + COLUMN / 2.0, y), 13.5, if on == Some(c) { SAND } else { DIM }, 1, PLAIN);
        }
    }

    fn draw_row(&mut self, pen: Pen, p: Pictures, i: usize, row: Row, y: f32, time: f32) {
        let chosen = self.line == i + 1;
        let words = y + 4.5;
        let s = &self.settings;
        if row.in_table() {
            let (all, on) = (row.items(), [s.on_menu, s.on_minimap]);
            let name = match row {
                Row::Kind(k) if self.page.kind.is_none() => self.t(KINDS[k].fr, KINDS[k].en),
                Row::Item(k) => self.t(ITEMS[k].fr, ITEMS[k].en),
                _ => self.t("Tout", "Everything"),
            };
            let left: usize = self.left.iter().enumerate().filter(|(k, _)| all >> k & 1 == 1).map(|(_, n)| n).sum();
            let seen = if s.markers { 1.0 } else { 0.45 };
            self.text(pen, name, (PAD, words), 17.0, SAND, 0, PLAIN);
            self.text(pen, &left.to_string(), (column(0) - 10.0, words), 17.0, DIM, 2, PLAIN);
            for (c, on) in on.into_iter().enumerate() {
                let to = match on & all { 0 => 0.0, some if some == all => 1.0, _ => 0.5 };
                let here = chosen && self.column_on(row) == c;
                let at = (column(c) + (COLUMN - TRACK.0) / 2.0, y + (ROW - TRACK.1) / 2.0);
                self.draw_switch(Pen { opacity: pen.opacity * if here { 1.0 } else { seen }, ..pen }, p, (i, c), at, to, here, time);
            }
            if self.columns(row) == 3 {
                let here = chosen && self.column_on(row) == 2;
                self.text(pen, "›", (column(2) + COLUMN / 2.0, words), 17.0, if here { NIGHT } else { DIM }, 1, PLAIN);
            }
            return;
        }

        let percent = |n: u32| format!("‹  {n} %  ›");
        let choice = |text: &str| format!("‹  {text}  ›");
        let spot = |spot: Spot| match spot {
            Spot::Corner(at) => choice(self.t(CORNERS[at].1, CORNERS[at].2)),
            Spot::Free(..) => choice(self.t("Libre", "Free")),
        };
        let (name, value, on) = match row {
            Row::Markers if self.markers.is_none() => (self.t("Repères", "Markers"), self.t(NO_MARKERS.0, NO_MARKERS.1).to_owned(), None),
            Row::Markers => (self.t("Afficher les repères", "Show the markers"), String::new(), Some(s.markers && s.on_menu | s.on_minimap != 0)),
            Row::Around => (self.t("Mini-carte : nombre", "Minimap: number"), if s.around == 0 { choice(self.t("Aucun", "None")) } else { choice(&s.around.to_string()) }, None),
            Row::Within => {
                let far = match s.within { 0 => self.t("Sans limite", "No limit").to_owned(), n if n < 1000 => format!("{n} m"), n => format!("{} km", n / 1000) };
                (self.t("Mini-carte : distance", "Minimap: distance"), choice(&far), None)
            }
            Row::Notifications => (self.t("Afficher les notifications", "Show notifications"), String::new(), Some(s.notifications)),
            Row::ToastTime => (self.t("Durée", "Duration"), choice(self.t(TIMES[s.toast_time].1, TIMES[s.toast_time].2)), None),
            Row::ToastSpot => (self.t("Position", "Position"), spot(s.toast_spot), None),
            Row::ToastSize => (self.t("Taille", "Size"), percent(s.toast_size), None),
            Row::Example => (self.t("Voir un exemple", "Show an example"), String::new(), None),
            Row::MenuSpot => (self.t("Position du menu", "Menu position"), spot(s.menu_spot), None),
            Row::MenuSize => (self.t("Taille du menu", "Menu size"), percent(s.menu_size), None),
            Row::Opacity => (self.t("Opacité du fond", "Background opacity"), percent(s.menu_opacity), None),
            Row::Motion => (self.t("Animations", "Animations"), String::new(), Some(s.motion)),
            Row::Language => (self.t("Langue", "Language"), choice(match s.french { None => self.t("Automatique", "Automatic"), Some(true) => "Français", Some(false) => "English" }), None),
            Row::Site => (self.t("Ouvrir Leonida Tracker", "Open Leonida Tracker"), String::new(), None),
            Row::Reset => (self.t("Tout réinitialiser", "Reset everything"), if self.sure { self.t("Entrée pour confirmer", "Enter to confirm").to_owned() } else { String::new() }, None),
            Row::All | Row::Kind(_) | Row::Item(_) => return,
        };
        self.text(pen, name, (PAD, words), 17.0, if chosen { NIGHT } else { SAND }, 0, PLAIN);
        self.text(pen, &value, (WIDTH - PAD, words), 17.0, if chosen { NIGHT } else { DIM }, 2, PLAIN);
        if let Some(on) = on {
            self.draw_switch(pen, p, (i, 0), (WIDTH - PAD - TRACK.0, y + (ROW - TRACK.1) / 2.0), on as u32 as f32, chosen, time);
        }
    }

    /// `to`: 0 off, 1 on, half for some of its items. `chosen`: on the colours of the sunset.
    #[allow(clippy::too_many_arguments)]
    fn draw_switch(&mut self, pen: Pen, p: Pictures, (row, c): (usize, usize), (x, y): (f32, f32), to: f32, chosen: bool, time: f32) {
        let before = self.motion.knobs[row][c];
        let at = if before.is_nan() { to } else { near(before, to, time * 24.0) };
        self.motion.knobs[row][c] = at;
        let track = [x, y, TRACK.0, TRACK.1];
        self.image(pen, if chosen { p.track_deep } else { p.track_off }, track, 1.0);
        if !chosen {
            self.image(pen, p.track_on, track, at);
        }
        let gap = (TRACK.1 - KNOB) / 2.0;
        self.image(pen, p.knob, [x + gap + at * (TRACK.0 - KNOB - 2.0 * gap), y + gap, KNOB, KNOB], 0.55 + 0.45 * at);
    }
}
