//! The native Linux mod for PengVIn. PengVIn cuts the game off from the network, and lets a mod that says so in mod.toml
//! start a program that is not. So this library starts `leonida-link-server`, which is beside it, and tells it to stop by
//! closing its input: that also happens by itself if the game crashes. What the program says of the page goes to the menu.
//!
//! The menu, the notifications and the markers are those of the Windows plugin (`ingame`, `markers`). PengVIn draws them
//! (`draw`), gives the keys, and calls the game (`game`). PengVIn's own settings of the mod have the key and the
//! notifications too.

mod abi;
mod draw;
mod font;
mod game;

use std::ffi::{c_char, CStr, CString};
use std::fs::{File, Permissions};
use std::io::{BufRead, BufReader, PipeWriter, Write};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use abi::{Action, Callbacks, Host, Overlay, Run, Started, Utf8};
pub use game::Calls;

use crate::ingame::{self, lock, Screen, MAP_KEYS, MENU_KEYS, MENU_PAD};
use crate::settings::{self, updated_words, Settings};
use crate::{finds, places, server, FOUND, OPEN_SITE, PLACES, SEEN, UPDATED, WATCH};

/// Why there are no markers, in French and in English.
pub const NO_MARKERS: (&str, &str) = ("Indisponibles", "Not available");

const ABI: u32 = 1;
const NETWORK: u32 = 1;
const ERROR: u8 = 0;
const INFO: u8 = 2;
const PAD_NAV: u32 = 2;
const ALT: u8 = 4;
/// Without a frame of the game for this long, the menu is not on the screen: its keys are the game's.
const STILL: Duration = Duration::from_millis(400);

static HOST: OnceLock<Host> = OnceLock::new();
/// The program runs as long as this stays open.
static ALIVE: Mutex<Option<PipeWriter>> = Mutex::new(None);
static NOTIFY: AtomicBool = AtomicBool::new(true);
/// The numbers PengVIn gave to the switch of the notifications and to the key of the menu. 0: it took none.
static NOTIFY_SETTING: AtomicU32 = AtomicU32::new(0);
static MENU_ACTION: AtomicU32 = AtomicU32::new(0);
/// The key in leonida-link.ini. PengVIn can have another one, that the player chose there.
static MENU_KEY: AtomicU32 = AtomicU32::new(0);
static SCREEN: Mutex<Option<Screen>> = Mutex::new(None);
/// The last frame of the game with the menu open.
static OPEN: Mutex<Option<Instant>> = Mutex::new(None);
/// The menu runs: it shows the notifications.
static RUNS: AtomicBool = AtomicBool::new(false);

fn host() -> Option<&'static Host> {
    HOST.get()
}

fn say(level: u8, text: &str) {
    if let Some((host, log)) = host().and_then(|h| Some((h, h.log?))) {
        log(host.ctx, level, Utf8::of(text));
    }
}

/// Writes in PengVIn's log of the mod.
pub fn log(line: &CStr) -> bool {
    say(INFO, &line.to_string_lossy());
    host().is_some()
}

pub fn system_french() -> bool {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(std::env::var_os).find(|v| !v.is_empty()).is_some_and(|v| v.as_bytes().starts_with(b"fr"))
}

/// In the browser of the player. The program opens it: from the game, the browser would have no network.
pub fn open_site() {
    tell(OPEN_SITE);
}

/// All that was picked up since the game was started, for the page.
pub fn found(list: &[u32]) {
    tell(&list.iter().fold(FOUND.to_owned(), |line, item| format!("{line} {item:08x}")));
}

/// A line for the program.
fn tell(line: &str) {
    if let Some(program) = lock(&ALIVE).as_mut() {
        let _ = program.write_all(format!("{line}\n").as_bytes());
    }
}

/// What `ingame` needs from PengVIn; the drawing is in `draw`.
pub struct Hook;

impl Hook {
    /// The switch in PengVIn's settings. None when PengVIn has none.
    pub fn notifications(&self) -> Option<bool> {
        (NOTIFY_SETTING.load(Ordering::Relaxed) != 0).then(|| NOTIFY.load(Ordering::Relaxed))
    }

    /// The player changed something in the menu.
    pub fn chose(&self, settings: &Settings) {
        let id = NOTIFY_SETTING.load(Ordering::Relaxed);
        if NOTIFY.swap(settings.notifications, Ordering::Relaxed) == settings.notifications || id == 0 {
            return;
        }
        if let Some((host, set)) = host().and_then(|h| Some((h, h.set_bool?))) {
            set(host.config_ctx, id, settings.notifications);
        }
    }

    /// The key that opens the menu, as PengVIn has it.
    pub fn key_name(&self, settings: &Settings) -> String {
        let mut name = [0u8; 64];
        let action = MENU_ACTION.load(Ordering::Relaxed);
        host()
            .filter(|_| action != 0)
            .and_then(|h| Some(h.format_binding?(h.actions_ext_ctx, action, name.as_mut_ptr(), name.len())))
            .and_then(|len| std::str::from_utf8(name.get(..len)?).ok())
            .filter(|n| !n.is_empty())
            .map_or_else(|| settings::key_name(settings.key), str::to_owned)
    }

    /// Keeps these keys, the one of the menu and the buttons of a pad from the game, for this frame.
    pub fn keep(&self, keys: &[u32], menu: u32) {
        let Some(host) = host() else { return };
        if let Some(block) = host.block_key {
            keys.iter().copied().chain([menu]).for_each(|key| block(host.input_ext_ctx, key as u8));
        }
        if let Some(block) = host.block_title {
            block(host.input_ctx, PAD_NAV);
        }
    }
}

extern "C" fn on_notify(_user: usize, _id: u32, on: bool) {
    NOTIFY.store(on, Ordering::Relaxed);
}

/// The key of the menu. PengVIn calls it before the tick.
extern "C" fn on_menu(_user: usize, _id: u32) {
    ingame::pressed(MENU_KEY.load(Ordering::Relaxed));
}

/// On PengVIn's own thread for the keys. True keeps the key from the game until it is up.
extern "C" fn on_key(_user: usize, key: u8, down: bool, repeats: u16, modifiers: u8) -> bool {
    let key = key as u32;
    if key == ingame::TAB && modifiers & ALT != 0 {
        return false; // to another window
    }
    let open = lock(&OPEN).is_some_and(|t| t.elapsed() < STILL);
    let menu = MENU_ACTION.load(Ordering::Relaxed) == 0 && key == MENU_KEY.load(Ordering::Relaxed);
    let ours = menu || open && (MENU_KEYS.contains(&key) || MENU_PAD.contains(&key));
    if down && (ours || MAP_KEYS.contains(&key)) {
        if repeats == 0 { ingame::pressed(key) } else { ingame::held(key) }
    }
    down && ours
}

/// Once a frame, on the script's thread. `playing`: the player is in the world.
extern "C" fn tick(_user: usize, _frame: u32, _dt: f64, playing: bool) {
    let mut screen = lock(&SCREEN);
    let Some(s) = screen.as_mut() else { return };
    // A fault here must not close the game: the menu stops, and the link goes on
    let open = catch_unwind(AssertUnwindSafe(|| {
        s.frame(playing);
        draw::publish();
        s.is_open()
    }));
    RUNS.store(open.is_ok(), Ordering::Relaxed);
    *lock(&OPEN) = matches!(open, Ok(true)).then(Instant::now);
    if open.is_err() {
        *screen = None;
        say(ERROR, "Leonida Link: the menu stopped after an error. The link still works.");
    }
}

extern "C" fn overlay(_user: usize, surface: *const Overlay) {
    // SAFETY: PengVIn lends it for this call.
    let Some(surface) = (unsafe { surface.as_ref() }) else { return };
    if surface.size as usize >= size_of::<Overlay>() && surface.width >= 1.0 && surface.height >= 1.0 {
        let _ = catch_unwind(AssertUnwindSafe(|| draw::overlay(surface)));
    }
}

/// The switch of the notifications and the key of the menu, in PengVIn's settings of the mod.
fn register(host: &Host, key: u32) {
    let french = system_french();
    let t = |fr: &'static str, en: &'static str| Utf8::of(if french { fr } else { en });
    if let Some(register) = host.register_bool {
        let about = t("Affiche un message quand Leonida Tracker montre un nouvel objet.", "Shows a message when Leonida Tracker has a new item.");
        let id = register(host.config_ctx, Utf8::of("notifications"), Utf8::of("Notifications"), about, true, on_notify, 0);
        if let (Some(get), true) = (host.get_bool, id != 0) {
            NOTIFY_SETTING.store(id, Ordering::Relaxed);
            NOTIFY.store(get(host.config_ctx, id), Ordering::Relaxed); // what the player chose last time
        }
    }
    if let Some(register) = host.register_action {
        let action = Action {
            size: size_of::<Action>() as u32,
            id: Utf8::of("menu"),
            label: t("Ouvrir le menu", "Open the menu"),
            about: t("Ouvre et ferme le menu de Leonida Link dans le jeu.", "Opens and closes the menu of Leonida Link in the game."),
            key: [key as u8, 0],
            consume: true,
            pad: 0,
            callback: on_menu,
            user: 0,
        };
        MENU_ACTION.store(register(host.actions_ctx, &action), Ordering::Relaxed);
    }
    if let Some(set) = host.set_pad_keys {
        set(host.input_ext_ctx, true);
    }
}

/// `@updated 3 fr`, from the program: how many, and whether the page is in French.
fn updated(line: &str) -> Option<(u32, bool)> {
    let mut words = line.strip_prefix(UPDATED)?.split_whitespace();
    Some((words.next()?.parse().ok()?, words.next() == Some("fr")))
}

/// A line of the program: something the page did, or a line for the log.
fn heard(line: &str, level: u8, data: &Path) {
    if line == SEEN {
        server::page_asked();
    } else if line == PLACES {
        ingame::places(places::read(data));
    } else if line == WATCH {
        ingame::watch(finds::read(data));
    } else if let Some((found, french)) = updated(line) {
        if RUNS.load(Ordering::Relaxed) && draw::is_seen() {
            ingame::updated(found);
        } else if let (Some((host, toast)), true) = (host().and_then(|h| Some((h, h.toast?))), NOTIFY.load(Ordering::Relaxed)) {
            // The menu does not run on this game: PengVIn's own notification
            let (title, text) = updated_words(found, french);
            toast(host.ctx, Utf8::of(&format!("{title}{} {text}", if french { " :" } else { ":" })), 5000);
        }
    } else {
        say(level, line);
    }
}

fn start(host: &Host, mod_dir: &Path, data_dir: &Path) -> Result<(), String> {
    let run = host.run.ok_or("this PengVIn cannot start programs")?;
    let program = mod_dir.join("leonida-link-server");
    if !program.is_file() {
        return Err(format!("{} is missing", program.display()));
    }
    // A copy through an archive tool may lose it. If this fails, PengVIn's answer tells why.
    let _ = std::fs::set_permissions(&program, Permissions::from_mode(0o755));

    let arg = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(|e| e.to_string());
    let args = [arg(&program)?, c"--until-input-closes".to_owned(), arg(mod_dir)?, arg(data_dir)?];
    let argv: Vec<*const c_char> = args.iter().map(|a| a.as_ptr()).chain([std::ptr::null()]).collect();
    let (input, alive) = std::io::pipe().map_err(|e| e.to_string())?;
    let request = Run { size: 32, argc: args.len() as u32, argv: argv.as_ptr(), input: input.as_raw_fd(), extra: 0, flags: NETWORK };
    let mut started = Started { size: 48, pid: 0, output: -1, errors: -1, extra: [-1; 8] };
    let failed = run(host.programs_ctx, &request, &mut started);
    if failed != 0 {
        return Err(format!("PengVIn refused to start it: {}", std::io::Error::from_raw_os_error(failed)));
    }
    *lock(&ALIVE) = Some(alive);
    for (fd, level) in [(started.output, INFO), (started.errors, ERROR)] {
        if fd < 0 {
            continue;
        }
        // SAFETY: PengVIn hands these over: they are ours to close.
        let lines = BufReader::new(unsafe { File::from_raw_fd(fd) }).lines();
        let data = data_dir.to_owned();
        let _ = std::thread::Builder::new().name("leonida-link".into()).spawn(move || {
            for line in lines.map_while(Result::ok) {
                heard(&line, level, &data);
            }
        });
    }
    Ok(())
}

/// The menu, with what the player chose last time. It keeps its files in the data folder: an update replaces the other one.
fn start_menu(host: &Host, data_dir: PathBuf) {
    let _ = std::fs::create_dir_all(&data_dir);
    let settings = Settings::read(&data_dir);
    if !Settings::names_the_key(&data_dir) {
        let _ = settings.write(&data_dir);
    }
    MENU_KEY.store(settings.key, Ordering::Relaxed);
    register(host, settings.key);
    let maps = settings.maps();
    let markers = maps.menu | maps.mini != 0;
    ingame::places(places::read(&data_dir));
    ingame::watch(finds::read(&data_dir));
    *lock(&SCREEN) = Some(Screen::new(&Hook, data_dir));
    let _ = std::thread::Builder::new().name("leonida-link".into()).spawn(move || game::prepare(markers));
}

extern "C" fn shutdown(_user: usize) {
    lock(&ALIVE).take();
}

/// SAFETY: called by PengVIn, with structures of sdk/pengvin_mod.h.
#[no_mangle]
pub unsafe extern "C" fn pengvin_mod_entry(host: *const Host, callbacks: *mut Callbacks) -> bool {
    // An older PengVIn has a shorter structure: nothing past `size` may be read
    if host.is_null() || callbacks.is_null() || (*host).abi_version != ABI {
        return false;
    }
    if ((*host).size as usize) < std::mem::size_of::<Host>() {
        return false;
    }
    let host = HOST.get_or_init(|| *host);
    let (mod_dir, data_dir) = (host.mod_dir.path(), host.data_dir.path());
    if let Err(e) = start(host, &mod_dir, &data_dir) {
        say(ERROR, &format!("Leonida Link: {e}"));
        return false;
    }
    start_menu(host, data_dir);
    say(INFO, &format!("Leonida Link: {} opens the menu", settings::key_name(MENU_KEY.load(Ordering::Relaxed))));
    callbacks.write(Callbacks { size: 64, user: 0, tick: Some(tick), overlay: Some(overlay), on_key: Some(on_key), unused: [0; 2], shutdown: Some(shutdown) });
    true
}
