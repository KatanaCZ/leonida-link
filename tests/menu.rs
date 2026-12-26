// The menu and the notification, in a stand-in for ViceHook. With LEONIDA_LINK_SHOTS=<folder>, what each step drew is
// written there: tools/readme_art/ingame.py of the tracker makes pictures of it.
#![cfg(windows)]
mod common;
use common::*;
use std::ffi::{c_char, c_void, CString};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::{Duration, Instant};

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
}

fn load(path: &Path) -> *mut c_void {
    let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a zero-terminated path.
    let module = unsafe { LoadLibraryW(name.as_ptr()) };
    assert!(!module.is_null(), "{}", std::io::Error::last_os_error());
    module
}

struct Game(*mut c_void);
impl Game {
    fn function(&self, name: &str) -> *mut c_void {
        let name = CString::new(name).unwrap();
        // SAFETY: a module loaded above and a zero-terminated name.
        let f = unsafe { GetProcAddress(self.0, name.as_ptr()) };
        assert!(!f.is_null());
        f
    }
    fn press(&self, key: u32) {
        // SAFETY: the signature in tests/stand-in/vicehook.rs, as below.
        unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(u32)>(self.function("testPress"))(key) };
    }
    fn frame(&self) -> String {
        let mut out = vec![0u8; 1 << 16];
        let n = unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(*mut u8, usize) -> usize>(self.function("testFrame"))(out.as_mut_ptr(), out.len()) };
        String::from_utf8(out[..n].to_vec()).unwrap()
    }
    /// Waits for a frame that says all of `yes` and none of `no`.
    fn until(&self, yes: &[&str], no: &[&str]) -> String {
        let start = Instant::now();
        loop {
            let frame = self.frame();
            if yes.iter().all(|t| frame.contains(t)) && !no.iter().any(|t| frame.contains(t)) {
                return frame;
            }
            assert!(start.elapsed() < Duration::from_secs(9), "wanted {yes:?} without {no:?}, last frame:\n{frame}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn shot(&self, name: &str) {
        let Some(folder) = std::env::var_os("LEONIDA_LINK_SHOTS").map(std::path::PathBuf::from) else { return };
        std::thread::sleep(Duration::from_millis(500)); // the notification has slid in
        std::fs::write(folder.join(format!("{name}.txt")), self.frame()).unwrap();
        let folder = CString::new(folder.to_str().unwrap()).unwrap();
        unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(*const c_char)>(self.function("testPictures"))(folder.as_ptr()) };
    }
}

const ENTER: u32 = 0x0D;
const BACK: u32 = 0x08;
const UP: u32 = 0x26;
const DOWN: u32 = 0x28;
const F11: u32 = 0x7A;
const PAD_A: u32 = 0xC3;
const TITLE: &str = "Leonida Tracker mis à jour";

#[test]
fn menu_and_notification() {
    let dir = temp("menu");
    let hook = dir.join("ViceHook.dll");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stand-in/vicehook.rs");
    let built = std::process::Command::new(std::env::var_os("RUSTC").unwrap_or("rustc".into())).args(["--edition", "2021", "-o"]).arg(&hook).arg(source).status().unwrap();
    assert!(built.success());
    write_save(&dir.join("saves here"), SLOT, 5, 100, 30);
    std::fs::write(dir.join("leonida-link.txt"), dir.join("saves here").to_str().unwrap()).unwrap();
    std::fs::write(dir.join("leonida-link.ini"), "language = fr\r\n").unwrap();
    let game = Game(load(&hook));
    let plugin = dir.join("LeonidaLink.asi");
    // The published build: run `cargo build --release` first
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("target/release/leonida_link.dll"), &plugin).unwrap();
    load(&plugin);
    wait_until_ready();
    assert_eq!(game.frame(), "", "nothing on screen, and no key kept from the game, before the player asks");

    game.press(F11);
    game.until(&["En attente de Leonida Tracker", "Activées", "Français", "keep 40", "keep input 2"], &[]);
    game.shot("menu-waiting");
    let save = get("/v1/save?since=");
    assert!(unpack(&save.body).0.contains(r#""version":"1."#));
    game.until(&["Connecté à Leonida Tracker"], &["En attente"]);
    game.shot("menu");

    // The page shows two new items: said once, even when two tabs tell it
    let told = |key: &str, found: u32| get(&format!("/v1/updated?key={key}&found={found}&lang=fr")).status;
    assert_eq!((told("00000000000000a1", 2), told("00000000000000a1", 2)), (204, 204));
    game.until(&[TITLE, "2 nouveaux objets trouvés", "Dernier objet ajouté à l’instant."], &["4 nouveaux"]);
    game.shot("menu-toast");
    for bad in ["/v1/updated", "/v1/updated?key=00000000000000a2&found=0", "/v1/updated?key=00000000000000a2&found=x", "/v1/updated?key=a&found=1"] {
        assert_eq!(get(bad).status, 400, "{bad}");
    }
    assert_eq!(ask("GET", "/v1/updated?key=00000000000000a2&found=1", "https://evil.example", "127.0.0.1:47621").unwrap().status, 403);

    // Closed: only the notification stays, then nothing, and the game has its keys back
    game.press(BACK);
    game.until(&[TITLE], &["Langue", "keep"]);
    game.shot("toast");
    game.until(&[], &["image", "text", "keep"]);

    // Switched off with the pad: the file remembers it, and nothing comes up any more
    game.press(F11);
    game.until(&["Activées"], &[]);
    game.press(PAD_A);
    game.until(&["Désactivées"], &[]);
    assert_eq!(told("00000000000000a3", 1), 204);
    game.press(DOWN);
    game.press(ENTER);
    game.until(&["Language", "English", "Connected to Leonida Tracker", "Off"], &[]);
    game.press(UP);
    game.press(ENTER);
    game.until(&["On"], &["Off"]);
    assert_eq!(told("00000000000000a4", 1), 204);
    game.until(&["Leonida Tracker updated", "1 new item found"], &[]);
    game.shot("menu-en");
    game.press(ENTER);
    game.press(F11);
    game.until(&[], &["image", "text", "keep"]);
    let file = std::fs::read_to_string(dir.join("leonida-link.ini")).unwrap();
    assert!(file.contains("key = F11\r\nnotifications = off\r\nlanguage = en\r\n"), "{file}");

    // ViceHook loads the plugins again: this copy lets go of the port
    unsafe { std::mem::transmute::<*mut c_void, extern "C" fn()>(game.function("testReload"))() };
    let start = Instant::now();
    while leonida_link::server::listen().is_err() {
        assert!(start.elapsed() < Duration::from_secs(5), "the port is still taken");
        std::thread::sleep(Duration::from_millis(50));
    }
}
