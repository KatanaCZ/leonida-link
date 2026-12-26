//! The native Linux mod for PengVIn. PengVIn cuts the game off from the network, and lets a mod that says so in mod.toml
//! start a program that is not. So this library only starts `leonida-link-server`, which is beside it, and tells it to stop by
//! closing its input: that also happens by itself if the game crashes. When the program says the page shows new items, PengVIn
//! shows a notification. The switch for it is in PengVIn's own settings of the mod.
//!
//! The structures follow sdk/pengvin_mod.h (PengVIn, GPL-3.0-or-later); tests/host.c checks the offsets against it.

use std::ffi::{c_char, CString, OsStr};
use std::fs::{File, Permissions};
use std::io::{BufRead, BufReader, PipeWriter};
use std::os::fd::{AsRawFd, FromRawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use crate::settings::updated_words;
use crate::UPDATED;

const ABI: u32 = 1;
const NETWORK: u32 = 1;
const ERROR: u8 = 0;
const INFO: u8 = 2;

#[repr(C)]
#[derive(Clone, Copy)]
struct Utf8 {
    data: *const u8,
    len: usize,
}

impl Utf8 {
    fn of(text: &str) -> Self {
        Utf8 { data: text.as_ptr(), len: text.len() }
    }
    /// SAFETY: a view given by PengVIn, valid during the call.
    unsafe fn path(self) -> PathBuf {
        if self.data.is_null() {
            return PathBuf::new();
        }
        PathBuf::from(OsStr::from_bytes(std::slice::from_raw_parts(self.data, self.len)))
    }
}

#[repr(C)]
pub struct Host {
    abi_version: u32,
    size: u32,
    title_base: usize,
    title_image_size: u32,
    title_timestamp: u32,
    mod_id: Utf8,
    data_dir: Utf8,
    ctx: usize,
    log: Option<extern "C" fn(usize, u8, Utf8)>,
    toast: Option<extern "C" fn(usize, Utf8, u32)>,
    actions: [usize; 5],
    config_ctx: usize,
    register_bool: Option<extern "C" fn(usize, Utf8, Utf8, Utf8, bool, extern "C" fn(usize, u32, bool), usize) -> u32>,
    config: [usize; 4], // from `register_int` to `register_button`
    get_bool: Option<extern "C" fn(usize, u32) -> bool>,
    unused: [usize; 66], // from `set_bool` to `world`
    mod_dir: Utf8,
    unused2: [usize; 60], // from `actions_ext` to `screens`
    programs_ctx: usize,
    run: Option<extern "C" fn(usize, *const Run, *mut Started) -> i32>,
}

#[repr(C)]
struct Run {
    size: u32,
    argc: u32,
    argv: *const *const c_char,
    input: i32,
    extra: u32,
    flags: u32,
}

#[repr(C)]
struct Started {
    size: u32,
    pid: u32,
    output: i32,
    errors: i32,
    extra: [i32; 8],
}

#[repr(C)]
pub struct Callbacks {
    size: u32,
    user: usize,
    unused: [usize; 5], // tick, overlay, on_key, on_mouse, on_gamepad: null
    shutdown: Option<extern "C" fn(usize)>,
}

const _: () = {
    assert!(std::mem::offset_of!(Host, config_ctx) == 120);
    assert!(std::mem::offset_of!(Host, get_bool) == 168);
    assert!(std::mem::offset_of!(Host, mod_dir) == 704);
    assert!(std::mem::offset_of!(Host, programs_ctx) == 1200);
    assert!(std::mem::size_of::<Host>() == 1216);
    assert!(std::mem::size_of::<Run>() == 32);
    assert!(std::mem::size_of::<Started>() == 48);
    assert!(std::mem::size_of::<Callbacks>() == 64);
};

/// The program runs as long as this stays open.
static ALIVE: Mutex<Option<PipeWriter>> = Mutex::new(None);
static NOTIFY: AtomicBool = AtomicBool::new(true);

extern "C" fn on_notify(_user: usize, _id: u32, on: bool) {
    NOTIFY.store(on, Ordering::Relaxed);
}

fn settings(host: &Host) {
    let Some(register) = host.register_bool else { return };
    let french = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(std::env::var_os).find(|v| !v.is_empty()).is_some_and(|v| v.as_bytes().starts_with(b"fr"));
    let (label, about) = if french {
        ("Notifications", "Affiche un message quand Leonida Tracker montre un nouvel objet.")
    } else {
        ("Notifications", "Shows a message when Leonida Tracker has a new item.")
    };
    let id = register(host.config_ctx, Utf8::of("notifications"), Utf8::of(label), Utf8::of(about), true, on_notify, 0);
    if let (Some(get), true) = (host.get_bool, id != 0) {
        NOTIFY.store(get(host.config_ctx, id), Ordering::Relaxed); // what the player chose last time
    }
}

/// `@updated 3 fr`, from the program.
fn updated(line: &str) -> Option<String> {
    let mut words = line.strip_prefix(UPDATED)?.split_whitespace();
    let found = words.next()?.parse().ok()?;
    let (title, text) = updated_words(found, words.next() == Some("fr"));
    Some(format!("{title} : {text}").replace(" : ", if title.ends_with("updated") { ": " } else { " : " }))
}

#[derive(Clone, Copy)]
struct Log(usize, Option<extern "C" fn(usize, u8, Utf8)>);
impl Log {
    fn say(self, level: u8, text: &str) {
        if let Some(log) = self.1 {
            log(self.0, level, Utf8::of(text));
        }
    }
}

fn start(host: &Host, log: Log) -> Result<(), String> {
    let run = host.run.ok_or("this PengVIn cannot start programs")?;
    // SAFETY: given by PengVIn for this call.
    let (mod_dir, data_dir) = unsafe { (host.mod_dir.path(), host.data_dir.path()) };
    let program = mod_dir.join("leonida-link-server");
    if !program.is_file() {
        return Err(format!("{} is missing", program.display()));
    }
    // A copy through an archive tool may lose it. If this fails, PengVIn's answer tells why.
    let _ = std::fs::set_permissions(&program, Permissions::from_mode(0o755));

    let arg = |p: &Path| CString::new(p.as_os_str().as_bytes()).map_err(|e| e.to_string());
    let args = [arg(&program)?, c"--until-input-closes".to_owned(), arg(&mod_dir)?, arg(&data_dir)?];
    let argv: Vec<*const c_char> = args.iter().map(|a| a.as_ptr()).chain([std::ptr::null()]).collect();
    let (input, alive) = std::io::pipe().map_err(|e| e.to_string())?;
    let request = Run { size: 32, argc: args.len() as u32, argv: argv.as_ptr(), input: input.as_raw_fd(), extra: 0, flags: NETWORK };
    let mut started = Started { size: 48, pid: 0, output: -1, errors: -1, extra: [-1; 8] };
    let failed = run(host.programs_ctx, &request, &mut started);
    if failed != 0 {
        return Err(format!("PengVIn refused to start it: {}", std::io::Error::from_raw_os_error(failed)));
    }
    *ALIVE.lock().unwrap_or_else(|e| e.into_inner()) = Some(alive);
    let toast = host.toast;
    for (fd, level) in [(started.output, INFO), (started.errors, ERROR)] {
        if fd < 0 {
            continue;
        }
        // SAFETY: PengVIn hands these over: they are ours to close.
        let lines = BufReader::new(unsafe { File::from_raw_fd(fd) }).lines();
        let _ = std::thread::Builder::new().name("leonida-link".into()).spawn(move || {
            for line in lines.map_while(Result::ok) {
                match (updated(&line), toast) {
                    (Some(text), Some(toast)) if NOTIFY.load(Ordering::Relaxed) => toast(log.0, Utf8::of(&text), 5000),
                    (Some(_), _) => {}
                    (None, _) => log.say(level, &line),
                }
            }
        });
    }
    Ok(())
}

extern "C" fn shutdown(_user: usize) {
    ALIVE.lock().unwrap_or_else(|e| e.into_inner()).take();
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
    let host = &*host;
    let log = Log(host.ctx, host.log);
    settings(host);
    if let Err(e) = start(host, log) {
        log.say(ERROR, &format!("Leonida Link: {e}"));
        return false;
    }
    callbacks.write(Callbacks { size: 64, user: 0, unused: [0; 5], shutdown: Some(shutdown) });
    true
}
