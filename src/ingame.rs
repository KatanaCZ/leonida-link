//! What the player sees in the game: a small menu, and a notification each time the page has shown something new. ViceHook
//! draws it and gives the keys. Without ViceHook (another ASI loader), the link works the same, with nothing on screen.

use std::ffi::{c_char, c_void, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use crate::markers::{Choice, Fits, Markers};
use crate::places::{self, Maps, Place, KINDS};
use crate::raster::{self, Picture};
use crate::server;
use crate::settings::{key_name, updated_words, Settings, ALL_KINDS, AROUND};

const SITE: &str = "https://trackleonida.pages.dev";
const WORDMARK: &[u8] = include_bytes!("../assets/wordmark.bgra"); // drawn by tools/readme_art of the tracker
const WORDMARK_WIDTH: usize = 480;

const SAND: u32 = 0xFFF7_EFFF;
const DIM: u32 = 0xC8BD_DBFF;
const FAINT: u32 = 0xC8BD_DB80;
const NIGHT: u32 = 0x120A_26FF;
const GULF: [f32; 3] = [102.0, 240.0, 220.0];
const SUNSET: [f32; 3] = [255.0, 179.0, 124.0];
const PLAIN: i32 = 0; // Segoe UI SemiBold
const TITLE: i32 = 3; // Bahnschrift SemiBold SemiCondensed

const ENTER: u32 = 0x0D;
const ESCAPE: u32 = 0x1B;
const BACK: u32 = 0x08;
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
const MAP_KEYS: [u32; 4] = [ESCAPE, 'M' as u32, 0xCF, 0xD0];
const PAD_NAV: u32 = 2;

const SHOWN: Duration = Duration::from_millis(5500);
const FADE: f32 = 0.28;
/// A page asks every 5 seconds; browsers slow down a page that stays hidden, to once a minute at most.
const CONNECTED: Duration = Duration::from_secs(75);

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    fn GetUserDefaultUILanguage() -> u16;
    fn GetCurrentProcessId() -> u32;
}
#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> *mut c_void;
    fn GetWindowThreadProcessId(window: *mut c_void, process: *mut u32) -> u32;
    fn GetClientRect(window: *mut c_void, rect: *mut [i32; 4]) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(window: *mut c_void, verb: *const u16, file: *const u16, args: *const u16, dir: *const u16, show: i32) -> *mut c_void;
}

type Script = extern "C" fn();
type KeyHandler = extern "C" fn(u32, u16, u8, i32, i32, i32, i32);

/// The functions of ViceHook used here (sdk/inc/main.h of ViceHook 0.16.0).
struct Hook {
    script_register: extern "C" fn(*mut c_void, Script),
    wait: extern "C" fn(u32),
    keys: extern "C" fn(KeyHandler),
    keys_off: extern "C" fn(KeyHandler),
    keep_key: extern "C" fn(i32),
    keep_input: extern "C" fn(u32),
    image: extern "C" fn(i32, f32, f32, f32, f32, f32),
    text: extern "C" fn(*const c_char, f32, f32, f32, u32, i32, i32),
    new_picture: extern "C" fn(*const u32, i32, i32) -> i32,
    set_picture: extern "C" fn(i32, *const u32, i32, i32) -> i32,
    on_unload: extern "C" fn(*mut c_void, Script),
}

pub fn vicehook(name: &CStr) -> Option<*mut c_void> {
    let dll: Vec<u16> = "ViceHook.dll\0".encode_utf16().collect();
    // SAFETY: both names end with a zero.
    let found = unsafe {
        let hook = GetModuleHandleW(dll.as_ptr());
        if hook.is_null() { hook } else { GetProcAddress(hook, name.as_ptr()) }
    };
    (!found.is_null()).then_some(found)
}

impl Hook {
    fn find() -> Option<Self> {
        // SAFETY: each type is the one ViceHook's header gives for that name; on x64 there is one calling convention.
        macro_rules! get {
            ($name:literal) => { unsafe { std::mem::transmute(vicehook($name)?) } };
        }
        Some(Hook {
            script_register: get!(c"scriptRegister"),
            wait: get!(c"scriptWait"),
            keys: get!(c"keyboardHandlerRegister"),
            keys_off: get!(c"keyboardHandlerUnregister"),
            keep_key: get!(c"blockGameKey"),
            keep_input: get!(c"blockGameInput"),
            image: get!(c"drawImage"),
            text: get!(c"drawTextFont"),
            new_picture: get!(c"createTextureFromPixels"),
            set_picture: get!(c"setTexturePixels"),
            on_unload: get!(c"unloadHandlerRegister"),
        })
    }
}

/// Writes in ViceHook's log. False when it is not there.
pub fn log(line: &CStr) -> bool {
    let Some(f) = vicehook(c"logLine") else { return false };
    // SAFETY: `void logLine(const char*)`.
    unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(*const c_char)>(f)(line.as_ptr()) };
    true
}

static HOOK: OnceLock<Hook> = OnceLock::new();
static FOLDER: OnceLock<PathBuf> = OnceLock::new();
static PRESSED: Mutex<Vec<u32>> = Mutex::new(Vec::new());
/// Items the page has shown since the last notification, and when the last ones came.
static NEW: Mutex<(u32, Option<Instant>)> = Mutex::new((0, None));

/// The places the page sent, until the script takes them.
static PLACES: Mutex<Option<Vec<Place>>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The page has shown this many new items.
pub fn updated(found: u32) {
    let mut new = lock(&NEW);
    *new = (new.0.saturating_add(found), Some(Instant::now()));
}

/// The page has sent what is left to find or do.
pub fn places(list: Vec<Place>, text: &str) {
    if let Some(folder) = FOLDER.get() {
        let _ = places::write(folder, text); // without the file, the page sends it again next time
    }
    *lock(&PLACES) = Some(list);
}

pub enum Shown {
    /// The name of the key that opens the menu.
    Menu(String),
    /// ViceHook is missing or too old: the link works, with nothing on screen.
    Nothing,
}

/// Puts the menu in the game. `module`: this plugin.
pub fn start(module: *mut c_void, folder: PathBuf) -> Shown {
    let Some(hook) = Hook::find() else { return Shown::Nothing };
    let settings = Settings::read(&folder);
    let key = settings.key;
    if !Settings::names_the_key(&folder) {
        let _ = settings.write(&folder);
    }
    *lock(&PLACES) = Some(places::read(&folder));
    let _ = FOLDER.set(folder);
    let hook = HOOK.get_or_init(|| hook);
    (hook.on_unload)(module, on_unload);
    (hook.keys)(on_key);
    (hook.script_register)(module, script);
    Shown::Menu(key_name(key))
}

/// ViceHook is about to load the plugins again: the new copy needs the port and the keys.
extern "C" fn on_unload() {
    if let Some(hook) = HOOK.get() {
        (hook.keys_off)(on_key);
    }
    server::stop();
}

extern "C" fn on_key(key: u32, _repeats: u16, _scan: u8, _extended: i32, _alt: i32, was_down: i32, is_up: i32) {
    if was_down == 0 && is_up == 0 {
        let mut pressed = lock(&PRESSED);
        if pressed.len() < 16 {
            pressed.push(key);
        }
    }
}

extern "C" fn script() {
    let (Some(hook), Some(folder)) = (HOOK.get(), FOLDER.get()) else { return };
    let mut screen = Some(Screen::new(hook, folder.clone()));
    loop {
        // A fault here must not close the game: the menu stops, and the link goes on
        if let Some(s) = &mut screen {
            if catch_unwind(AssertUnwindSafe(|| s.frame())).is_err() {
                log(c"Leonida Link: the menu stopped after an error. The link still works.");
                screen = None;
            }
        }
        (hook.wait)(0);
    }
}

struct Pictures {
    height: i32,
    menu: i32,
    map_menu: i32,
    bar: i32,
    map_bar: i32,
    cell: i32,
    map_rule: i32,
    rule: i32,
    toast: i32,
    on: i32,
    off: i32,
    wordmark: i32,
}

struct Screen {
    hook: &'static Hook,
    folder: PathBuf,
    settings: Settings,
    system_french: bool,
    size: (i32, i32),
    pictures: Option<Pictures>,
    open: bool,
    /// The keys of the menu stay kept from the game a moment after it closes, until they are up again.
    keep_until: Option<Instant>,
    line: usize,
    /// The page of the markers, inside the menu.
    map: bool,
    /// There, the column: 0 the map of the menu, 1 the minimap.
    column: usize,
    markers: Option<Markers>,
    /// The places left, of each kind.
    left: [usize; KINDS.len()],
    toast: Option<(Instant, u32)>,
}

const MENU: (f32, f32) = (460.0, 450.0);
// The page of the markers: a table with a column for each map of the game, then the number around the player
const MAP_LINE: f32 = 36.0;
const AROUND_LINE: usize = 1 + KINDS.len();
const MAP_LINES: usize = AROUND_LINE + 1;
const MAP_TOP: f32 = HEADER + 118.0;
const MAP_GAP: f32 = 14.0;
const COLUMN: f32 = 122.0;
const MAP_MENU: (f32, f32) = (570.0, MAP_TOP + MAP_LINES as f32 * MAP_LINE + 2.0 * MAP_GAP + 76.0);
const HEADER: f32 = 132.0;
const TOAST: (f32, f32) = (400.0, 84.0);
const LINE: f32 = 46.0;
const EDGE: f32 = 40.0; // from the top and the right of the screen
const PAD: f32 = 26.0;

impl Screen {
    fn new(hook: &'static Hook, folder: PathBuf) -> Self {
        // SAFETY: no argument. 0x0C is French, whatever the country.
        let system_french = unsafe { GetUserDefaultUILanguage() } & 0x3FF == 0x0C;
        let settings = Settings::read(&folder);
        Screen { hook, folder, settings, system_french, size: (1920, 1080), pictures: None, open: false, keep_until: None, line: 0, map: false, column: 0, markers: Markers::new(), left: [0; KINDS.len()], toast: None }
    }

    fn french(&self) -> bool {
        self.settings.french.unwrap_or(self.system_french)
    }

    fn t<'a>(&self, fr: &'a str, en: &'a str) -> &'a str {
        if self.french() { fr } else { en }
    }

    fn frame(&mut self) {
        if let Some(list) = lock(&PLACES).take() {
            self.left = [0; KINDS.len()];
            list.iter().for_each(|p| self.left[p.kind()] += 1);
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
        let maps = Maps { menu: self.settings.on_menu, mini: self.settings.on_minimap, around: self.settings.around };
        let choice = Choice { maps, french: self.french() };
        if let Some(m) = &mut self.markers {
            m.frame(choice, map_key);
        }
        let new = std::mem::take(&mut lock(&NEW).0);
        if new > 0 && self.settings.notifications {
            let before = self.toast.filter(|t| t.0.elapsed() < SHOWN).map_or(0, |t| t.1);
            self.toast = Some((Instant::now(), before + new));
        }
        if self.open || self.keep_until.is_some_and(|t| Instant::now() < t) {
            for key in [ENTER, ESCAPE, BACK, LEFT, UP, RIGHT, DOWN, self.settings.key] {
                (self.hook.keep_key)(key as i32);
            }
            (self.hook.keep_input)(PAD_NAV);
        }
        if self.toast.is_some_and(|t| t.0.elapsed() >= SHOWN) {
            self.toast = None;
        }
        if self.open || self.toast.is_some() {
            self.measure();
            self.draw();
        }
    }

    fn press(&mut self, key: u32) {
        if key == self.settings.key {
            return self.show(!self.open);
        }
        if !self.open {
            return;
        }
        let lines = if self.map { MAP_LINES } else { 4 };
        match key {
            ESCAPE | BACK | PAD_B if self.map => (self.map, self.line) = (false, 1),
            ESCAPE | BACK | PAD_B => self.show(false),
            UP | PAD_UP => self.line = (self.line + lines - 1) % lines,
            DOWN | PAD_DOWN => self.line = (self.line + 1) % lines,
            ENTER | PAD_A => self.pick(true, false),
            LEFT | RIGHT | PAD_LEFT | PAD_RIGHT if self.map && self.line != AROUND_LINE => self.column = matches!(key, RIGHT | PAD_RIGHT) as usize,
            LEFT | RIGHT | PAD_LEFT | PAD_RIGHT => self.pick(false, matches!(key, LEFT | PAD_LEFT)),
            _ => {}
        }
    }

    fn show(&mut self, open: bool) {
        self.open = open;
        self.map = false;
        self.line = 0;
        self.keep_until = Some(Instant::now() + Duration::from_millis(350));
    }

    /// `press`: Enter or A. Left and right change a value, but open nothing.
    fn pick(&mut self, press: bool, back: bool) {
        match self.line {
            AROUND_LINE if self.map => {
                let at = AROUND.iter().position(|n| *n == self.settings.around).unwrap_or(0);
                self.settings.around = AROUND[(at + if back { AROUND.len() - 1 } else { 1 }) % AROUND.len()];
            }
            n if self.map => {
                let on = if self.column == 0 { &mut self.settings.on_menu } else { &mut self.settings.on_minimap };
                *on = match n {
                    0 if *on == ALL_KINDS => 0,
                    0 => ALL_KINDS,
                    _ => *on ^ 1 << (n - 1),
                };
            }
            0 => self.settings.notifications = !self.settings.notifications,
            1 => {
                if self.markers.is_some() && !back {
                    (self.map, self.line, self.column) = (true, 0, 0);
                }
                return;
            }
            2 => self.settings.french = Some(!self.french()),
            _ => {
                if press {
                    open_site();
                }
                return;
            }
        }
        if self.settings.write(&self.folder).is_err() {
            log(c"Leonida Link: leonida-link.ini could not be written. The choice lasts until the game closes.");
        }
    }

    /// The size of the game's picture, while the game is in front.
    fn measure(&mut self) {
        let (mut rect, mut process) = ([0i32; 4], 0u32);
        // SAFETY: Windows fills both, and refuses a window that is gone.
        let ours = unsafe {
            let window = GetForegroundWindow();
            GetWindowThreadProcessId(window, &mut process);
            process == GetCurrentProcessId() && GetClientRect(window, &mut rect) != 0
        };
        if ours && rect[2] >= 320 && rect[3] >= 240 {
            self.size = (rect[2], rect[3]);
        }
    }

    fn put(&self, before: Option<i32>, p: &Picture) -> i32 {
        let (w, h) = (p.width as i32, p.height as i32);
        match before.filter(|id| *id >= 0) {
            Some(id) => {
                (self.hook.set_picture)(id, p.pixels.as_ptr(), w, h);
                id
            }
            None => (self.hook.new_picture)(p.pixels.as_ptr(), w, h),
        }
    }

    /// Makes the pictures at the size of the screen, once, and again when it changes.
    fn prepare(&mut self) {
        let height = self.size.1;
        if self.pictures.as_ref().is_some_and(|p| p.height == height) {
            return;
        }
        let s = height as f32 / 1080.0;
        let old = self.pictures.take();
        let old = old.as_ref();
        let word: Vec<u32> = WORDMARK.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        let word = Picture { width: WORDMARK_WIDTH, height: word.len() / WORDMARK_WIDTH, pixels: word };
        self.pictures = Some(Pictures {
            height,
            menu: self.put(old.map(|p| p.menu), &raster::menu(MENU.0 * s, MENU.1 * s, HEADER * s, s)),
            map_menu: self.put(old.map(|p| p.map_menu), &raster::menu(MAP_MENU.0 * s, MAP_MENU.1 * s, HEADER * s, s)),
            bar: self.put(old.map(|p| p.bar), &raster::bar((MENU.0 - PAD) * s, LINE * s, s)),
            map_bar: self.put(old.map(|p| p.map_bar), &raster::bar((MAP_MENU.0 - PAD) * s, MAP_LINE * s, s)),
            cell: self.put(old.map(|p| p.cell), &raster::bar(COLUMN * s, MAP_LINE * s, s)),
            map_rule: self.put(old.map(|p| p.map_rule), &raster::rule((MAP_MENU.0 - 2.0 * PAD) * s, 2.0 * s)),
            rule: self.put(old.map(|p| p.rule), &raster::rule((MENU.0 - 2.0 * PAD) * s, 2.0 * s)),
            toast: self.put(old.map(|p| p.toast), &raster::toast(TOAST.0 * s, TOAST.1 * s, s)),
            on: self.put(old.map(|p| p.on), &raster::dot(13.0 * s, GULF)),
            off: self.put(old.map(|p| p.off), &raster::dot(13.0 * s, SUNSET)),
            wordmark: match old { Some(p) => p.wordmark, None => self.put(None, &word) },
        });
    }

    /// `x`, `y`, `w`: in units, 1080 to the height of the screen.
    fn image(&self, id: i32, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
        if id >= 0 {
            let wide = 1080.0 * self.size.0 as f32 / self.size.1 as f32;
            (self.hook.image)(id, x / wide, y / 1080.0, w / wide, h / 1080.0, opacity);
        }
    }

    fn text(&self, text: &str, at: (f32, f32), size: f32, rgba: u32, align: i32, font: i32, opacity: f32) {
        let Ok(text) = CString::new(text) else { return };
        let wide = 1080.0 * self.size.0 as f32 / self.size.1 as f32;
        let alpha = ((rgba & 0xFF) as f32 * opacity) as u32;
        (self.hook.text)(text.as_ptr(), at.0 / wide, at.1 / 1080.0, size / 1080.0, rgba & !0xFF | alpha, align, font);
    }

    fn draw(&mut self) {
        self.prepare();
        let Some(p) = &self.pictures else { return };
        let wide = 1080.0 * self.size.0 as f32 / self.size.1 as f32;
        let mut top = EDGE;
        if self.open {
            self.draw_menu(p, wide - EDGE - if self.map { MAP_MENU.0 } else { MENU.0 }, top);
            top += if self.map { MAP_MENU.1 } else { MENU.1 } + 16.0;
        }
        let Some((since, found)) = self.toast else { return };
        let (age, left) = (since.elapsed().as_secs_f32(), SHOWN.saturating_sub(since.elapsed()).as_secs_f32());
        let seen = (age / FADE).min(left / FADE).clamp(0.0, 1.0);
        let x = wide - EDGE - TOAST.0 + (1.0 - seen).powi(3) * 60.0;
        let (title, line) = updated_words(found, self.french());
        self.image(p.toast, x, top, TOAST.0, TOAST.1, seen);
        self.text(title, (x + 88.0, top + 15.0), 23.0, SAND, 0, TITLE, seen);
        self.text(&line, (x + 88.0, top + 43.0), 18.0, DIM, 0, PLAIN, seen);
    }

    fn draw_menu(&self, p: &Pictures, x: f32, y: f32) {
        let word_height = 480.0 / WORDMARK_WIDTH as f32 * (WORDMARK.len() / 4 / WORDMARK_WIDTH) as f32;
        let size = if self.map { MAP_MENU } else { MENU };
        self.image(if self.map { p.map_menu } else { p.menu }, x, y, size.0, size.1, 1.0);
        self.image(p.wordmark, x + PAD - 4.0, y + 20.0, 240.0, word_height / 2.0, 1.0);

        if self.map {
            return self.draw_map_page(p, x, y);
        }
        let connected = server::page_seen().is_some_and(|t| t.elapsed() < CONNECTED);
        let state = if connected { self.t("Connecté à Leonida Tracker", "Connected to Leonida Tracker") } else { self.t("En attente de Leonida Tracker", "Waiting for Leonida Tracker") };
        let since = lock(&NEW).1.map(|t| t.elapsed().as_secs() / 60);
        let detail = match since {
            _ if !connected => self.t("Sur le site, clique sur « Connecter le jeu ».", "On the site, click “Connect the game”.").to_owned(),
            None => self.t("Tes objets s’ajoutent quand le jeu sauvegarde.", "Your items are added when the game saves.").to_owned(),
            Some(0) => self.t("Dernier objet ajouté à l’instant.", "Last item added just now.").to_owned(),
            Some(n) => format!("{} {n} min{}", self.t("Dernier objet ajouté il y a", "Last item added"), self.t(".", " ago.")),
        };
        self.image(if connected { p.on } else { p.off }, x + PAD, y + HEADER + 23.0, 13.0, 13.0, 1.0);
        self.text(state, (x + PAD + 24.0, y + HEADER + 16.0), 21.0, SAND, 0, PLAIN, 1.0);
        self.text(&detail, (x + PAD + 24.0, y + HEADER + 43.0), 16.5, DIM, 0, PLAIN, 1.0);
        self.image(p.rule, x + PAD, y + HEADER + 76.0, MENU.0 - 2.0 * PAD, 2.0, 1.0);

        let lines = [
            (self.t("Notifications", "Notifications"), if self.settings.notifications { self.t("Activées", "On") } else { self.t("Désactivées", "Off") }),
            (self.t("Repères sur les cartes", "Markers on the maps"), if self.markers.is_none() { self.t("ViceHook trop ancien", "ViceHook is too old") } else if self.settings.on_menu | self.settings.on_minimap != 0 { self.t("Activés  ›", "On  ›") } else { self.t("Désactivés  ›", "Off  ›") }),
            (self.t("Langue", "Language"), self.t("Français", "English")),
            (self.t("Ouvrir Leonida Tracker", "Open Leonida Tracker"), ""),
        ];
        for (i, (name, value)) in lines.into_iter().enumerate() {
            self.line(p.bar, i, (x, y), name, value);
        }
        let key = key_name(self.settings.key);
        let help = if self.french() { format!("Flèches : choisir    Entrée : valider    {key} : fermer") } else { format!("Arrows: choose    Enter: select    {key}: close") };
        self.text(&help, (x + PAD, y + MENU.1 - 32.0), 15.0, DIM, 0, PLAIN, 1.0);
    }
}

impl Screen {
    fn line(&self, bar: i32, i: usize, (x, y): (f32, f32), name: &str, value: &str) {
        let at = y + HEADER + 88.0 + i as f32 * LINE;
        let chosen = i == self.line;
        if chosen {
            self.image(bar, x + PAD / 2.0, at, MENU.0 - PAD, LINE, 1.0);
        }
        self.text(name, (x + PAD, at + 10.0), 20.0, if chosen { NIGHT } else { SAND }, 0, PLAIN, 1.0);
        self.text(value, (x + MENU.0 - PAD, at + 10.0), 20.0, if chosen { NIGHT } else { DIM }, 2, PLAIN, 1.0);
    }

    fn draw_map_page(&self, p: &Pictures, x: f32, y: f32) {
        let left: usize = self.left.iter().sum();
        let detail = match self.markers.as_ref().map(Markers::fits) {
            _ if left == 0 => self.t("Ouvre Leonida Tracker pour recevoir la liste.", "Open Leonida Tracker to get the list.").to_owned(),
            Some(Fits::Grouped) => self.t("Loin de toi, un repère peut en regrouper plusieurs.", "Far from you, one marker can stand for several.").to_owned(),
            Some(Fits::Nothing) => self.t("Le jeu n’a plus de place pour des repères en ce moment.", "The game has no room for markers right now.").to_owned(),
            _ => self.t("Choisis ce que chaque carte du jeu montre.", "Choose what each map of the game shows.").to_owned(),
        };
        let (right, size) = (x + MAP_MENU.0 - PAD, 18.0);
        self.text(self.t("Repères sur les cartes", "Markers on the maps"), (x + PAD, y + HEADER + 16.0), 21.0, SAND, 0, PLAIN, 1.0);
        self.text(&detail, (x + PAD, y + HEADER + 43.0), 16.5, DIM, 0, PLAIN, 1.0);
        self.image(p.map_rule, x + PAD, y + HEADER + 76.0, MAP_MENU.0 - 2.0 * PAD, 2.0, 1.0);

        let column = |c: usize| x + MAP_MENU.0 - PAD / 2.0 - (2 - c) as f32 * COLUMN;
        let count = column(0) - 14.0;
        self.text(self.t("Restants", "Left"), (count, y + HEADER + 90.0), 15.0, DIM, 2, PLAIN, 1.0);
        for (c, name) in [self.t("Carte du menu", "Pause menu map"), self.t("Mini-carte", "Minimap")].into_iter().enumerate() {
            self.text(name, (column(c) + COLUMN / 2.0, y + HEADER + 90.0), 15.0, if self.line != AROUND_LINE && self.column == c { SAND } else { DIM }, 1, PLAIN, 1.0);
        }

        let maps = [self.settings.on_menu, self.settings.on_minimap];
        for i in 0..AROUND_LINE {
            let at = y + MAP_TOP + i as f32 * MAP_LINE + if i > 0 { MAP_GAP } else { 0.0 };
            let (name, number, bits) = match i {
                0 => (self.t("Tout", "Everything"), left, ALL_KINDS),
                _ => (self.t(KINDS[i - 1].fr, KINDS[i - 1].en), self.left[i - 1], 1 << (i - 1)),
            };
            self.text(name, (x + PAD, at + 6.0), size, SAND, 0, PLAIN, 1.0);
            self.text(&number.to_string(), (count, at + 6.0), size, DIM, 2, PLAIN, 1.0);
            for (c, on) in maps.iter().enumerate() {
                let chosen = (i, c) == (self.line, self.column);
                if chosen {
                    self.image(p.cell, column(c), at, COLUMN, MAP_LINE, 1.0);
                }
                let (value, colour) = match on & bits {
                    0 => (self.t("Non", "No"), FAINT),
                    all if all == bits => (self.t("Oui", "Yes"), SAND),
                    _ => (self.t("En partie", "Some"), SAND),
                };
                self.text(value, (column(c) + COLUMN / 2.0, at + 6.0), size, if chosen { NIGHT } else { colour }, 1, PLAIN, 1.0);
            }
        }
        let at = y + MAP_TOP + AROUND_LINE as f32 * MAP_LINE + 2.0 * MAP_GAP;
        self.image(p.map_rule, x + PAD, y + MAP_TOP + MAP_LINE + MAP_GAP / 2.0, MAP_MENU.0 - 2.0 * PAD, 2.0, 1.0);
        self.image(p.map_rule, x + PAD, at - MAP_GAP / 2.0, MAP_MENU.0 - 2.0 * PAD, 2.0, 1.0);
        let chosen = self.line == AROUND_LINE;
        if chosen {
            self.image(p.map_bar, x + PAD / 2.0, at, MAP_MENU.0 - PAD, MAP_LINE, 1.0);
        }
        let around = self.settings.around;
        self.text(self.t("Mini-carte : autour de moi", "Minimap: around me"), (x + PAD, at + 6.0), size, if chosen { NIGHT } else { SAND }, 0, PLAIN, 1.0);
        let number = if around == 0 { self.t("Aucun", "None").to_owned() } else { format!("{around} {}", self.t("repères", "markers")) };
        self.text(&format!("‹  {number}  ›"), (right, at + 6.0), size, if chosen { NIGHT } else { SAND }, 2, PLAIN, 1.0);

        // What the chosen cell does
        let help = if chosen || self.column == 1 {
            if around == 0 {
                self.t("Mini-carte : aucun repère.", "Minimap: no marker.").to_owned()
            } else if self.french() {
                format!("Mini-carte : les {around} repères les plus proches de toi.")
            } else {
                format!("Minimap: the {around} markers nearest to you.")
            }
        } else {
            self.t("Carte du menu : tous les lieux restants, partout en Leonida.", "Pause menu map: every place left, all over Leonida.").to_owned()
        };
        self.text(&help, (x + PAD, y + MAP_MENU.1 - 60.0), 16.5, SAND, 0, PLAIN, 1.0);
        let keys = if chosen { self.t("Gauche et droite : changer le nombre    Retour : menu", "Left and right: change the number    Backspace: menu") } else { self.t("Flèches : choisir    Entrée : oui ou non    Retour : menu", "Arrows: choose    Enter: yes or no    Backspace: menu") };
        self.text(keys, (x + PAD, y + MAP_MENU.1 - 32.0), 15.0, DIM, 0, PLAIN, 1.0);
    }
}

/// In the browser of the player. On a thread of its own: Windows can take a moment.
fn open_site() {
    let _ = std::thread::Builder::new().name("leonida-link".into()).spawn(|| {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (verb, site) = (wide("open"), wide(SITE));
        // SAFETY: both end with a zero. 1 shows the window as usual.
        unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), site.as_ptr(), std::ptr::null(), std::ptr::null(), 1) };
    });
}
