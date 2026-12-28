//! What the menu and the markers need from ViceHook, on Windows: it draws, gives the keys, and calls the game. Without ViceHook
//! (another ASI loader), the link works the same, with nothing on screen. On Linux, `pengvin` has the same names.

use std::ffi::{c_char, c_void, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::OnceLock;

use crate::ingame::{self, Screen};
use crate::markers::{Info, POOLS};
use crate::places::{self, Place};
use crate::raster::Picture;
use crate::settings::{key_name, Settings};
use crate::{finds, server, SITE};

/// Why there are no markers, in French and in English.
pub const NO_MARKERS: (&str, &str) = ("ViceHook trop ancien", "ViceHook is too old");
const PAD_NAV: u32 = 2;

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

static HOOK: OnceLock<Hook> = OnceLock::new();
static FOLDER: OnceLock<PathBuf> = OnceLock::new();

type Script = extern "C" fn();
type KeyHandler = extern "C" fn(u32, u16, u8, i32, i32, i32, i32);

/// The functions of ViceHook used here (sdk/inc/main.h of ViceHook 0.16.0).
pub struct Hook {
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

fn vicehook(name: &CStr) -> Option<*mut c_void> {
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

    /// None: ViceHook has no switch of its own for them.
    pub fn notifications(&self) -> Option<bool> {
        None
    }

    pub fn chose(&self, _settings: &Settings) {}

    pub fn key_name(&self, settings: &Settings) -> String {
        key_name(settings.key)
    }

    /// Keeps these keys, the one of the menu and the buttons of a pad from the game, for this frame.
    pub fn keep(&self, keys: &[u32], menu: u32) {
        for key in keys.iter().copied().chain([menu]) {
            (self.keep_key)(key as i32);
        }
        (self.keep_input)(PAD_NAV);
    }

    /// The size of the game's picture. None when the game is not in front.
    pub fn size(&self) -> Option<(i32, i32)> {
        let (mut rect, mut process) = ([0i32; 4], 0u32);
        // SAFETY: Windows fills both, and refuses a window that is gone.
        let ours = unsafe {
            let window = GetForegroundWindow();
            GetWindowThreadProcessId(window, &mut process);
            process == GetCurrentProcessId() && GetClientRect(window, &mut rect) != 0
        };
        (ours && rect[2] >= 320 && rect[3] >= 240).then_some((rect[2], rect[3]))
    }

    /// Makes a picture, or changes the one from before.
    pub fn put(&self, before: Option<i32>, p: &Picture) -> i32 {
        let (w, h) = (p.width as i32, p.height as i32);
        match before.filter(|id| *id >= 0) {
            Some(id) => {
                (self.set_picture)(id, p.pixels.as_ptr(), w, h);
                id
            }
            None => (self.new_picture)(p.pixels.as_ptr(), w, h),
        }
    }

    /// `x`, `w`: parts of the width of the screen; `y`, `h`: of its height.
    pub fn image(&self, id: i32, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
        (self.image)(id, x, y, w, h, opacity);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text(&self, text: &str, x: f32, y: f32, size: f32, rgba: u32, align: i32, font: i32) {
        let Ok(text) = CString::new(text) else { return };
        (self.text)(text.as_ptr(), x, y, size, rgba, align, font);
    }
}

/// Writes in ViceHook's log. False when it is not there.
pub fn log(line: &CStr) -> bool {
    let Some(f) = vicehook(c"logLine") else { return false };
    // SAFETY: `void logLine(const char*)`.
    unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(*const c_char)>(f)(line.as_ptr()) };
    true
}

/// The language of Windows. 0x0C is French, whatever the country.
pub fn system_french() -> bool {
    // SAFETY: no argument.
    unsafe { GetUserDefaultUILanguage() & 0x3FF == 0x0C }
}

/// In the browser of the player.
pub fn open_site() {
    let _ = std::thread::Builder::new().name("leonida-link".into()).spawn(|| {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (verb, site) = (wide("open"), wide(SITE));
        // SAFETY: both end with a zero. 1 shows the window as usual.
        unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), site.as_ptr(), std::ptr::null(), std::ptr::null(), 1) };
    });
}

/// The page has sent what is left to find or do.
pub fn places(list: Vec<Place>, text: &str) {
    if let Some(folder) = FOLDER.get() {
        let _ = places::write(folder, text); // without the file, the page sends it again next time
    }
    ingame::places(list);
}

/// The page has sent the items it follows.
pub fn watch(list: Vec<u32>, text: &str) {
    if let Some(folder) = FOLDER.get() {
        let _ = finds::write(folder, text);
    }
    ingame::watch(list);
}

/// All that was picked up since the game was started, for the page.
pub fn found(list: &[u32]) {
    finds::set(list);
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
    ingame::places(places::read(&folder));
    ingame::watch(finds::read(&folder));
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

extern "C" fn on_key(key: u32, _repeats: u16, _scan: u8, _extended: i32, alt: i32, was_down: i32, is_up: i32) {
    if is_up == 0 && !(key == ingame::TAB && alt != 0) {
        if was_down == 0 { ingame::pressed(key) } else { ingame::held(key) }
    }
}

extern "C" fn script() {
    let (Some(hook), Some(folder)) = (HOOK.get(), FOLDER.get()) else { return };
    let mut screen = Some(Screen::new(hook, folder.clone()));
    loop {
        // A fault here must not close the game: the menu stops, and the link goes on
        if let Some(s) = &mut screen {
            if catch_unwind(AssertUnwindSafe(|| s.frame(true))).is_err() {
                log(c"Leonida Link: the menu stopped after an error. The link still works.");
                screen = None;
            }
        }
        (hook.wait)(0);
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Vector3 {
    x: f32,
    y: f32,
    z: f32,
    w: f32,
}

/// The functions of ViceHook used here (sdk/inc/main.h of ViceHook 0.16.0).
pub struct Calls {
    begin: extern "C" fn(u64),
    push: extern "C" fn(u64),
    call: extern "C" fn() -> *mut u64,
    exists: extern "C" fn(u64) -> i32,
    marker_add: extern "C" fn(Vector3, u32) -> i32,
    marker_remove: extern "C" fn(i32) -> i32,
    marker_name: extern "C" fn(i32, u32) -> i32,
    marker_sprite: extern "C" fn(i32, u32) -> i32,
    marker_colour: extern "C" fn(i32, u32) -> i32,
    marker_info: extern "C" fn(i32, *mut Info) -> i32,
    marker_label: extern "C" fn(u32, *const c_char) -> i32,
    read: extern "C" fn(*const c_void, *mut c_void, usize) -> i32,
    /// Where the game keeps the address of each of `POOLS`. None: not found.
    pools_at: [Option<usize>; POOLS.len()],
}

impl Calls {
    pub fn find() -> Option<Self> {
        // SAFETY: each type is the one ViceHook's header gives for that name; on x64 there is one calling convention.
        macro_rules! get {
            ($name:literal) => { unsafe { std::mem::transmute(vicehook($name)?) } };
        }
        let find: extern "C" fn(*const c_char, *mut i32) -> *const u8 = get!(c"patternFind");
        let mut calls = Calls {
            begin: get!(c"nativeInit"),
            push: get!(c"nativePush64"),
            call: get!(c"nativeCall"),
            exists: get!(c"nativeExists"),
            marker_add: get!(c"mapMarkerAdd"),
            marker_remove: get!(c"mapMarkerRemove"),
            marker_name: get!(c"mapMarkerName"),
            marker_sprite: get!(c"mapMarkerSprite"),
            marker_colour: get!(c"mapMarkerColour"),
            marker_info: get!(c"mapMarkerInfo"),
            marker_label: get!(c"textLabelSet"),
            read: get!(c"memRead"),
            pools_at: [None; POOLS.len()],
        };
        calls.pools_at = POOLS.map(|pool| {
            let mut found = 0;
            let at = find(pool.code.as_ptr(), &mut found) as usize;
            // The address is relative to the end of the instruction, 7 bytes long
            let far = calls.value::<i32>((at != 0 && found == 1).then_some(at + 3)?)?;
            Some((at + 7).wrapping_add_signed(far as isize))
        });
        Some(calls)
    }

    /// A number in the memory of the game. ViceHook checks the address.
    pub fn value<T: Copy + Default>(&self, at: usize) -> Option<T> {
        let mut out = T::default();
        ((self.read)(at as *const c_void, (&raw mut out).cast(), size_of::<T>()) != 0).then_some(out)
    }

    /// Where the game keeps the address of `POOLS[i]`.
    pub fn pool(&self, i: usize) -> Option<usize> {
        self.pools_at[i]
    }

    /// The first two cells of the answer. Only on the script's own thread.
    pub fn native(&self, id: u64, cells: &[u64]) -> Option<[u64; 2]> {
        if (self.exists)(id) == 0 {
            return None;
        }
        (self.begin)(id);
        cells.iter().for_each(|c| (self.push)(*c));
        let out = (self.call)();
        // SAFETY: ViceHook gives 16 cells, which stay until the next call.
        (!out.is_null()).then(|| unsafe { [*out, *out.add(1)] })
    }

    pub fn info(&self, id: i32) -> Option<Info> {
        let mut info = Info::default();
        ((self.marker_info)(id, &mut info) != 0).then_some(info)
    }

    /// The number of the new marker, 0 when the game made none.
    pub fn add(&self, (x, y): (f32, f32), style: u32) -> i32 {
        (self.marker_add)(Vector3 { x, y, z: 0.0, w: 0.0 }, style)
    }

    /// False when the game kept it.
    pub fn remove(&self, id: i32) -> bool {
        (self.marker_remove)(id) != 0
    }

    pub fn sprite(&self, id: i32, sprite: u32) {
        (self.marker_sprite)(id, sprite);
    }

    pub fn colour(&self, id: i32, colour: u32) {
        (self.marker_colour)(id, colour);
    }

    pub fn name(&self, id: i32, label: u32) {
        (self.marker_name)(id, label);
    }

    /// The text the game shows for this label.
    pub fn label(&self, label: u32, text: &CStr) {
        (self.marker_label)(label, text.as_ptr());
    }
}
