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
    fn player(&self, x: f32, y: f32, keep: bool) {
        unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(f32, f32, i32)>(self.function("testPlayer"))(x, y, keep as i32) };
    }
    fn pool(&self, size: u32, others: u32, entry: u32) {
        unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(u32, u32, u32)>(self.function("testPool"))(size, others, entry) };
    }
    fn still(&self, still: bool) {
        unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(i32)>(self.function("testStill"))(still as i32) };
    }
    fn item(&self, item: u32, has: bool) {
        unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(u32, i32)>(self.function("testItem"))(item, has as i32) };
    }
    fn refused(&self) -> u32 {
        unsafe { std::mem::transmute::<*mut c_void, extern "C" fn() -> u32>(self.function("testRefused"))() }
    }
    /// Waits until the markers on the map are as wanted.
    fn map(&self, what: &str, good: impl Fn(&[&str]) -> bool) {
        let start = Instant::now();
        loop {
            let mut out = vec![0u8; 1 << 18];
            let n = unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(*mut u8, usize) -> usize>(self.function("testMap"))(out.as_mut_ptr(), out.len()) };
            let text = std::str::from_utf8(&out[..n]).unwrap();
            let lines: Vec<&str> = text.lines().collect();
            if good(&lines) {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(9), "{what}: {} markers\n{}", lines.len(), &text[..n.min(800)]);
            std::thread::sleep(Duration::from_millis(5));
        }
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
const LEFT: u32 = 0x25;
const UP: u32 = 0x26;
const RIGHT: u32 = 0x27;
const DOWN: u32 = 0x28;
const F8: u32 = 0x77;
const PAD_A: u32 = 0xC3;
const TITLE: &str = "Leonida Tracker mis à jour";

#[test]
fn menu_and_notification() {
    drop(std::net::TcpListener::bind(("127.0.0.1", leonida_link::PORT)).expect("the game is running: its mod would get what this test sends"));
    let dir = temp("menu");
    let hook = dir.join("ViceHook.dll");
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stand-in/vicehook.rs");
    let built = std::process::Command::new(std::env::var_os("RUSTC").unwrap_or("rustc".into())).args(["--edition", "2021", "-o"]).arg(&hook).arg(source).status().unwrap();
    assert!(built.success());
    write_save(&dir.join("saves here"), SLOT, 5, 100, 30);
    std::fs::write(dir.join("leonida-link.txt"), dir.join("saves here").to_str().unwrap()).unwrap();
    std::fs::write(dir.join("leonida-link.ini"), "key = F11\r\nlanguage = fr\r\n").unwrap(); // as 1.1.0 wrote it
    let game = Game(load(&hook));
    let plugin = dir.join("LeonidaLink.asi");
    // The published build: run `cargo build --release` first
    std::fs::copy(Path::new(env!("CARGO_MANIFEST_DIR")).join("target/release/leonida_link.dll"), &plugin).unwrap();
    load(&plugin);
    wait_until_ready();
    assert_eq!(game.frame(), "", "nothing on screen, and no key kept from the game, before the player asks");

    game.press(F8);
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
    game.press(F8);
    game.until(&["Activées"], &[]);
    game.press(PAD_A);
    game.until(&["Désactivées"], &[]);
    assert_eq!(told("00000000000000a3", 1), 204);
    game.press(DOWN);
    game.press(DOWN);
    game.press(ENTER);
    game.until(&["Language", "English", "Connected to Leonida Tracker", "\tOff\n"], &[]);
    game.press(UP);
    game.press(UP);
    game.press(ENTER);
    game.until(&["\tOn\n"], &[]);
    assert_eq!(told("00000000000000a4", 1), 204);
    game.until(&["Leonida Tracker updated", "1 new item found"], &[]);
    game.shot("menu-en");
    game.press(ENTER);
    game.press(F8);
    game.until(&[], &["image", "text", "keep"]);
    let file = std::fs::read_to_string(dir.join("leonida-link.ini")).unwrap();
    assert!(file.contains("menu_key = F8\r\nnotifications = off\r\nlanguage = en\r\n"), "{file}");

    markers(&game, &dir);
    finds(&game, &dir);

    // ViceHook loads the plugins again: this copy lets go of the port
    unsafe { std::mem::transmute::<*mut c_void, extern "C" fn()>(game.function("testReload"))() };
    let start = Instant::now();
    while leonida_link::server::listen().is_err() {
        assert!(start.elapsed() < Duration::from_secs(5), "the port is still taken");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// What the player picks up reaches the page before the game saves.
fn finds(game: &Game, dir: &Path) {
    let found = |since: &str| {
        let answer = get(&format!("/v1/found?since={since}"));
        assert_eq!(answer.status, 200, "nothing came after {since}");
        let text = String::from_utf8(answer.body).unwrap();
        (key(&text), text.split_once(r#""found":"#).unwrap().1.trim_end_matches('}').to_owned())
    };
    game.item(10, true);
    let list = format!("leonida-watch 1\n{}\n", (1..=100).map(|i| format!("{i:08x} ")).collect::<String>());
    assert_eq!(post("/v1/watch", &list), 204);
    assert_eq!(std::fs::read_to_string(dir.join("leonida-watch.txt")).unwrap(), list);
    assert_eq!(found(""), ("0000000000000000".to_owned(), "[]".to_owned()));
    std::thread::sleep(Duration::from_millis(3500)); // in the world for a while, and all the items asked once
    game.item(31, true);
    let (first, items) = found("0000000000000000");
    assert_eq!(items, r#"["0000001f"]"#);
    game.item(32, true);
    let (second, items) = found(&first);
    assert_eq!(items, r#"["0000001f","00000020"]"#);
    game.item(32, false);
    assert_eq!(found(&second).1, "[]", "an older save was loaded");
}

fn markers(game: &Game, dir: &Path) {
    // 3 labs, 60 cards in a line, 700 stunts far away; two cards share a place
    let cards: String = (0..60).map(|i| format!(" {},0", 10 * i)).collect();
    let stunts: String = (0..700).map(|i| format!(" {},9000", i)).collect();
    let list = format!("leonida-places 1\ncards{cards} 0,0\nlabs 1,1 2,2 9000,9000\nstunt-jumps{stunts}\nfrom-a-newer-page 1,1\n");
    assert_eq!(post("/v1/places", &list), 204);
    assert_eq!(std::fs::read_to_string(dir.join("leonida-places.txt")).unwrap(), list);
    game.player(1.0, 0.0, true);
    std::thread::sleep(Duration::from_millis(1300));
    game.map("off until the player asks", |m| m.is_empty());

    let mini = |m: &[&str]| m.iter().filter(|l| !l.ends_with(" menu only")).count();
    game.press(F8);
    game.press(DOWN);
    game.press(ENTER);
    game.until(&["Markers on the maps", "Pause menu map", "Minimap", "\t764\n", "Collectible cards", "\t61\n", "50 markers", "\tNo\n"], &["Notifications", "\tYes\n"]);

    // The minimap alone: the 50 nearest. They follow the player, and what is found goes away
    game.press(RIGHT);
    game.press(ENTER);
    game.until(&["\tYes\n", "markers nearest to you"], &[]);
    game.map("the 50 nearest", |m| m.len() == 50 && mini(m) == 50 && m.contains(&"Collectible cards 0 0 baa4ffb4") && m.contains(&"Kitty Litter labs 2 2 0493c56c") && m.contains(&"Collectible cards 470 0 baa4ffb4"));
    game.player(590.0, 0.0, true);
    game.map("moved", |m| m.len() == 50 && m.contains(&"Collectible cards 590 0 baa4ffb4") && !m.contains(&"Collectible cards 0 0 baa4ffb4"));
    assert_eq!(post("/v1/places", &list.replace(" 590,0", "")), 204);
    game.map("found", |m| m.len() == 50 && !m.contains(&"Collectible cards 590 0 baa4ffb4"));

    // Another save is loaded: they come back, and the game's own marker, with a number one of them had, stays
    std::thread::sleep(Duration::from_millis(2300)); // the mod has seen its markers set up
    game.player(590.0, 0.0, false);
    game.map("another save", |m| m.len() == 51 && m.contains(&"the game's own 0 0 00000000"));

    // Labs and cards on the map of the menu too: all of them, and still 50 on the minimap
    let cards = |m: &[&str]| m.iter().filter(|l| l.starts_with("Collectible cards")).count();
    game.press(LEFT);
    game.press(DOWN);
    game.press(ENTER);
    game.until(&["\tSome\n", "every place left"], &["markers nearest to you"]);
    game.map("every card", |m| cards(m) == 59 && mini(m) == 51);
    game.shot("menu-map");
    // No card on the minimap: its 50 are the 3 labs and 47 stunts
    game.press(RIGHT);
    game.press(ENTER);
    game.map("cards on the menu only", |m| m.len() == 1 + 59 + 50 && mini(m) == 51 && m.iter().filter(|l| l.starts_with("Collectible cards")).all(|l| l.ends_with(" menu only")));

    // The number: the last line, with the arrows
    game.press(UP);
    game.press(UP);
    game.press(RIGHT);
    game.until(&["100 markers", "change the number"], &[]);
    game.shot("menu-map-around");
    game.map("100 on the minimap", |m| mini(m) == 101);
    game.press(LEFT);
    game.press(LEFT);
    game.until(&["25 markers"], &[]);
    game.map("25 on the minimap", |m| mini(m) == 26);
    game.press(LEFT);
    game.until(&["‹  None  ›", "Minimap: no marker."], &[]);
    game.map("none on the minimap", |m| mini(m) == 1);
    game.press(RIGHT);
    game.map("25 again", |m| mini(m) == 26);

    // Everything on the map of the menu: the game has 400 places, and 96 stay free. The stunts far away are grouped
    game.press(DOWN);
    game.press(LEFT);
    game.press(ENTER);
    let grouped = |m: &[&str]| m.iter().filter(|l| l.contains("(several here)")).count();
    game.map("all", |m| m.len() <= 304 && mini(m) == 26 && grouped(m) > 0 && m.contains(&"Kitty Litter labs 9000 9000 0493c56c menu only"));
    game.until(&["one marker can stand for several"], &[]);
    game.shot("menu-map-grouped");
    std::thread::sleep(Duration::from_millis(1500));
    game.map("no more than that", |m| m.len() <= 304);
    // A mission needs 200 markers: the mod gives way, then takes the room back
    game.pool(400, 200, 0x150);
    game.map("a mission", |m| m.len() <= 200 - 64 && mini(m) == 26 && grouped(m) > 0);
    game.pool(1000, 0, 0x150);
    game.map("room for all", |m| m.len() == 763 && mini(m) == 26 && grouped(m) == 0);
    assert_eq!(game.refused(), 0, "the game never runs out of room");
    let file = std::fs::read_to_string(dir.join("leonida-link.ini")).unwrap();
    assert!(file.ends_with("menu_map = all\r\nminimap = books,treasures,meteorites,flamingos,scans,vehicles,stunts,flights,labs,activities\r\nminimap_around = 25\r\n"), "{file}");

    // Off: only the game's own stays
    game.press(ENTER);
    game.map("the minimap alone", |m| m.len() == 26);
    // The menu of the mod closed, the map of the game opens: none of them is on it, and they are back after it
    game.press(F8);
    game.until(&[], &["image", "text", "keep"]);
    std::thread::sleep(Duration::from_millis(400));
    let own = |m: &[&str]| m == ["the game's own 0 0 00000000"];
    game.press(0x1B);
    std::thread::sleep(Duration::from_millis(60)); // a few frames, then the game stands still
    game.still(true);
    game.map("the map is open", own);
    std::thread::sleep(Duration::from_millis(700));
    game.map("the map is still open", own);
    game.still(false);
    game.map("the map is closed", |m| m.len() == 26);
    // A key that opened nothing
    game.press('M' as u32);
    game.map("away", own);
    game.map("back", |m| m.len() == 26);
    game.press(F8);
    game.press(DOWN);
    game.press(ENTER);
    game.until(&["Pause menu map"], &[]);
    game.press(RIGHT);
    game.press(ENTER);
    game.press(ENTER);
    game.map("off", |m| m == ["the game's own 0 0 00000000"]);

    // On a build of the game whose pool cannot be read: a hundred at most
    game.pool(1000, 0, 0x160);
    game.press(LEFT);
    game.press(ENTER);
    game.map("a hundred", |m| (50..=101).contains(&m.len()));
    std::thread::sleep(Duration::from_millis(500));
    game.map("still a hundred", |m| (50..=101).contains(&m.len()));
    game.press(ENTER);
    game.map("off again", |m| m == ["the game's own 0 0 00000000"]);
    game.press(BACK);
    game.until(&["Notifications"], &[]);
    game.press(BACK);
    game.until(&[], &["image", "text", "keep"]);
}
