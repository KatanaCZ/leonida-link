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
    fn keys(&self, keys: &[u32]) {
        for key in keys {
            self.press(*key);
            std::thread::sleep(Duration::from_millis(12)); // the mod keeps a few keys a frame
        }
    }
    fn press(&self, key: u32) {
        // SAFETY: the signature in tests/stand-in/vicehook.rs, as below.
        unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(u32)>(self.function("testPress"))(key) };
    }
    fn frame(&self) -> String {
        let mut out = vec![0u8; 1 << 16];
        let n = unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(*mut u8, usize) -> usize>(self.function("testFrame"))(out.as_mut_ptr(), out.len()) };
        let frame = String::from_utf8(out[..n].to_vec()).unwrap();
        check(&frame);
        frame
    }
    fn player(&self, x: f32, y: f32, keep: bool) {
        unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(f32, f32, i32)>(self.function("testPlayer"))(x, y, keep as i32) };
    }
    fn pool(&self, size: u32, others: u32, entry: u32) {
        unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(u32, u32, u32)>(self.function("testPool"))(size, others, entry) };
    }
    fn resources(&self, size: u32, held: u32, entry: u32) {
        unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(u32, u32, u32)>(self.function("testResources"))(size, held, entry) };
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

/// What is true of any frame: all of it is on the screen, and PengVIn has room for its pictures. PengVIn keeps 64 for the
/// mod, and a text is one, whatever its colour.
fn check(frame: &str) {
    let mut texts = std::collections::HashSet::new();
    for line in frame.lines() {
        let v: Vec<&str> = line.split('\t').collect();
        let n = |i: usize| v[i].parse::<f32>().unwrap();
        match v[0] {
            "image" => {
                assert!((0..PICTURES).contains(&v[1].parse().unwrap()), "{line}");
                assert!(n(2) >= 0.0 && n(3) >= 0.0 && n(2) + n(4) <= 1.0001 && n(3) + n(5) <= 1.0001, "out of the screen: {line}");
                assert!(n(4) > 0.0 && n(5) > 0.0 && n(6) > 0.0 && n(6) <= 1.0, "{line}");
            }
            "text" => {
                assert!((0.0..=1.0).contains(&n(1)) && (0.0..=1.0).contains(&n(2)) && n(3) > 0.0, "out of the screen: {line}");
                texts.insert((v[3], v[6], v[7]));
            }
            _ => {}
        }
    }
    assert!(texts.len() + PICTURES as usize <= 62, "{} texts:\n{frame}", texts.len());
}
/// The pictures the mod makes, once each: a new size changes them.
const PICTURES: i32 = 16;

const ENTER: u32 = 0x0D;
const TAB: u32 = 0x09;
const ESCAPE: u32 = 0x1B;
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
    let clear = |frame: &str| frame.lines().any(|l| l.starts_with("image\t0\t") && l.split('\t').nth(6).unwrap().parse::<f32>().unwrap() < 0.9);
    let start = Instant::now();
    while !clear(&game.frame()) {
        assert!(start.elapsed() < Duration::from_secs(2), "the menu does not fade in");
    }
    game.until(&["En attente de Leonida Tracker", "Repères", "Notifications", "Affichage", "Général", "F8 : fermer", "keep 9\n", "keep 40", "keep 119", "keep input 2"], &[]);
    game.shot("menu-waiting");
    let save = get("/v1/save?since=");
    assert!(unpack(&save.body).0.contains(r#""version":"1."#));
    game.until(&["Connecté à Leonida Tracker"], &["En attente"]);
    game.shot("menu");

    // The page shows two new items: said once, even when two tabs tell it
    let told = |key: &str, found: u32| get(&format!("/v1/updated?key={key}&found={found}&lang=fr")).status;
    assert_eq!((told("00000000000000a1", 2), told("00000000000000a1", 2)), (204, 204));
    game.until(&[TITLE, "2 nouveaux objets trouvés", "Dernier objet à l’instant"], &["4 nouveaux"]);
    game.shot("menu-toast");
    for bad in ["/v1/updated", "/v1/updated?key=00000000000000a2&found=0", "/v1/updated?key=00000000000000a2&found=x", "/v1/updated?key=a&found=1"] {
        assert_eq!(get(bad).status, 400, "{bad}");
    }
    assert_eq!(ask("GET", "/v1/updated?key=00000000000000a2&found=1", "https://evil.example", "127.0.0.1:47621").unwrap().status, 403);

    // Closed: only the notification stays, then nothing, and the game has its keys back
    game.press(BACK);
    game.until(&[TITLE], &["Affichage", "keep"]);
    game.shot("toast");
    game.until(&[], &["image", "text", "keep"]);

    // Switched off with the pad: the file remembers it, and nothing comes up any more
    let file = || std::fs::read_to_string(dir.join("leonida-link.ini")).unwrap();
    let says = |line: &str| {
        let start = Instant::now();
        while !file().contains(&format!("\r\n{line}\r\n")) {
            assert!(start.elapsed() < Duration::from_secs(5), "no {line} in\n{}", file());
            std::thread::sleep(Duration::from_millis(10));
        }
    };
    game.press(F8);
    game.until(&["Afficher les repères"], &[]);
    game.keys(&[TAB, DOWN]);
    game.until(&["Afficher les notifications", "Durée", "‹  Normale  ›", "‹  En haut à droite  ›", "‹  100 %  ›", "Voir un exemple"], &["Afficher les repères"]);
    game.press(PAD_A);
    says("notifications = off");
    assert_eq!(told("00000000000000a3", 1), 204);
    std::thread::sleep(Duration::from_millis(100));
    game.until(&[], &[TITLE]);
    game.press(PAD_A);
    says("notifications = on");

    // How long, where and how big: each change shows an example there
    let toast = |frame: &str| {
        let line = frame.lines().find(|l| l.contains(TITLE)).unwrap_or_else(|| panic!("no notification\n{frame}")).to_owned();
        let v: Vec<f32> = line.split('\t').skip(1).take(3).map(|n| n.parse().unwrap()).collect();
        (v[0], v[1], v[2])
    };
    game.keys(&[DOWN, RIGHT]);
    says("notification_time = long");
    game.until(&[TITLE, "Exemple de notification", "‹  Longue  ›"], &[]);
    game.keys(&[DOWN, RIGHT, RIGHT]);
    says("notification_position = top-left");
    std::thread::sleep(Duration::from_millis(700));
    assert!(toast(&game.frame()).0 < 0.1);
    game.keys(&[DOWN, RIGHT, RIGHT, RIGHT, RIGHT, RIGHT]);
    says("notification_size = 130"); // the last one: it does not start again
    std::thread::sleep(Duration::from_millis(400));
    assert!((toast(&game.frame()).2 - 1.3 * 23.0 / 1080.0).abs() < 1e-4);
    game.shot("menu-notifications");
    // Moved by hand, then not kept, then kept
    game.keys(&[UP, ENTER]);
    game.until(&["Flèches : déplacer", "Exemple de notification"], &[]);
    game.keys(&[RIGHT, DOWN, DOWN, ESCAPE]);
    game.until(&["Voir un exemple"], &["Flèches : déplacer", TITLE]);
    says("notification_position = top-left");
    game.keys(&[ENTER, RIGHT, DOWN, DOWN, PAD_A]);
    game.until(&["‹  Libre  ›"], &["Flèches : déplacer"]);
    assert!(file().contains("\r\nnotification_position = 3") || file().contains("\r\nnotification_position = 4"), "{}", file());
    // An example, then a real one: only what is new counts
    game.keys(&[DOWN, DOWN, ENTER]);
    game.until(&["Exemple de notification"], &[]);
    assert_eq!(told("00000000000000a4", 1), 204);
    game.until(&["1 nouvel objet trouvé"], &["Exemple"]);

    // The menu: its corner, its size, how dark it is, and moved by hand up to every edge
    game.keys(&[TAB, DOWN]);
    game.until(&["Position du menu", "Taille du menu", "Opacité du fond", "Animations"], &["Voir un exemple"]);
    let title = |frame: &str| {
        let line = frame.lines().find(|l| l.contains("Leonida Tracker") && l.contains("Connecté")).unwrap().to_owned();
        let v: Vec<f32> = line.split('\t').skip(1).take(3).map(|n| n.parse().unwrap()).collect();
        (v[0], v[1], v[2])
    };
    game.keys(&[RIGHT, RIGHT]);
    says("menu_position = top-left");
    std::thread::sleep(Duration::from_millis(700));
    assert!(title(&game.frame()).0 < 0.1);
    game.shot("menu-display");
    game.keys(&[DOWN, LEFT, LEFT]);
    says("menu_size = 80");
    game.keys(&[DOWN, LEFT]);
    says("menu_opacity = 90");
    game.keys(&[DOWN, ENTER]);
    says("animations = off");
    game.keys(&[UP, UP, UP, ENTER]);
    game.until(&["Flèches : déplacer"], &[]);
    for (way, times) in [(RIGHT, 90), (DOWN, 60), (LEFT, 90), (UP, 60), (RIGHT, 20)] {
        game.keys(&vec![way; times]);
        game.frame();
    }
    game.press(F8); // closed while it moves: it stays there
    game.until(&[], &["Affichage", "keep"]);
    assert!(!file().contains("menu_position = top") && file().contains(",0\r\nmenu_size"), "{}", file());
    game.press(F8);
    game.until(&["‹  Libre  ›", "Entrée : déplacer"], &["Flèches : déplacer"]); // it opens where the player was

    // The language, then everything as it was at first, but for the language
    game.keys(&[TAB, DOWN]);
    game.until(&["‹  Français  ›"], &[]);
    game.press(RIGHT);
    game.until(&["Language", "‹  English  ›", "Connected to Leonida Tracker", "Enter", "F8: close"][..3], &[]);
    game.keys(&[DOWN, DOWN, ENTER]);
    game.until(&["Reset everything", "Enter to confirm"], &[]);
    game.press(UP);
    game.until(&[], &["Enter to confirm"]);
    assert!(file().contains("menu_size = 80"));
    game.keys(&[DOWN, ENTER, ENTER]);
    says("menu_size = 100");
    game.until(&["Reset everything"], &["Enter to confirm"]);
    game.shot("menu-en");
    for line in ["menu_key = F8", "notifications = on", "language = en", "markers = off", "menu_map = none", "menu_position = top-right", "notification_position = top-right", "animations = on"] {
        says(line);
    }
    assert_eq!(told("00000000000000a5", 1), 204);
    game.until(&["Leonida Tracker updated", "1 new item found"], &[]);
    game.press(TAB); // back to the first tab
    game.until(&["Show the markers"], &[]);
    game.press(F8);
    game.until(&[], &["image", "text", "keep"]);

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
    game.until(&["Show the markers", "Pause map", "Minimap", "\t764\n", "Collectible cards", "\t61\n", "‹  50  ›", "‹  No limit  ›"], &["Show notifications"]);

    // The minimap alone: the 50 nearest. They follow the player, and what is found goes away
    game.keys(&[DOWN, DOWN, DOWN, DOWN, RIGHT, ENTER]);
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
    game.keys(&[LEFT, DOWN, ENTER]);
    game.map("every card", |m| cards(m) == 59 && mini(m) == 51);
    game.shot("menu-map");
    // No card on the minimap: its 50 are the 3 labs and 47 stunts
    game.keys(&[RIGHT, ENTER]);
    game.map("cards on the menu only", |m| m.len() == 1 + 59 + 50 && mini(m) == 51 && m.iter().filter(|l| l.starts_with("Collectible cards")).all(|l| l.ends_with(" menu only")));

    // One item of a kind alone: the stunts without the jumps, then with them again
    game.keys(&[DOWN; 7]);
    game.keys(&[RIGHT]);
    game.until(&["Enter: choose one by one"], &[]);
    game.press(ENTER);
    game.until(&["Stunts", "Stunt jumps", "Under the bridge", "Time trials", "Backspace: all categories"], &["Collectible cards", "Show the markers"]);
    game.shot("menu-items");
    game.keys(&[DOWN, ENTER]);
    game.map("no jump on the minimap", |m| m.len() == 1 + 59 + 3 && mini(m) == 4);
    game.press(ENTER);
    game.map("the jumps again", |m| m.len() == 1 + 59 + 50);
    game.press(BACK);
    game.until(&["Collectible cards", "Show the markers"], &["Stunt jumps"]);

    // All of them off, and on again as they were
    game.keys(&[UP; 11]);
    game.until(&["Enter: turn on or off"], &[]);
    game.press(ENTER);
    game.map("none", |m| m.len() == 1);
    game.press(ENTER);
    game.map("as before", |m| m.len() == 1 + 59 + 50);

    // The number, and how far
    game.keys(&[DOWN, RIGHT]);
    game.until(&["‹  100  ›", "Left, right: change"], &[]);
    game.map("100 on the minimap", |m| mini(m) == 101);
    game.keys(&[DOWN, RIGHT]);
    game.until(&["‹  250 m  ›"], &[]);
    game.map("nothing that near", |m| mini(m) == 1);
    game.press(LEFT);
    game.map("anywhere", |m| mini(m) == 101);
    game.keys(&[UP, LEFT, LEFT]);
    game.until(&["‹  25  ›"], &[]);
    game.map("25 on the minimap", |m| mini(m) == 26);
    game.keys(&[LEFT, LEFT]);
    game.until(&["‹  None  ›"], &[]);
    game.map("none on the minimap", |m| mini(m) == 1);
    game.keys(&[RIGHT, RIGHT]);
    game.map("25 again", |m| mini(m) == 26);

    // Everything on the map of the menu: the game has 400 places, and 96 stay free. The stunts far away are grouped
    game.keys(&[DOWN, DOWN, LEFT, ENTER]);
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
    // A mission takes all that was left for the scripts, though the game could have more markers: the mod gives way too
    game.resources(1000, 237, 0x50);
    game.map("a mission full of scripts", |m| m.len() <= 763 - 192 && mini(m) == 26 && grouped(m) > 0);
    std::thread::sleep(Duration::from_millis(1500));
    game.map("no more than that", |m| m.len() <= 763 - 192);
    game.resources(5000, 0, 0x50);
    game.map("room for all again", |m| m.len() == 763 && mini(m) == 26 && grouped(m) == 0);
    assert_eq!(game.refused(), 0, "the game never runs out of room");
    let file = std::fs::read_to_string(dir.join("leonida-link.ini")).unwrap();
    assert!(file.contains("markers = on\r\nmenu_map = all\r\nminimap = books,treasures,meteorites,flamingos,scans,vehicles,stunts,flights,labs,activities\r\nminimap_around = 25\r\n"), "{file}");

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
    game.until(&["Pause map"], &[]);
    game.keys(&[RIGHT, ENTER, ENTER]);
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
    // Turned on with nothing chosen: everything, on both maps
    game.keys(&[UP, UP, UP, ENTER]);
    game.map("everything", |m| m.len() > 50);
    game.press(ENTER);
    game.map("nothing", |m| m == ["the game's own 0 0 00000000"]);
    // What the scripts hold cannot be read: the game refuses one marker, and gets places back at once
    game.pool(1000, 0, 0x150);
    game.resources(500, 0, 0x60);
    game.press(ENTER);
    let start = Instant::now();
    while game.refused() == 0 {
        assert!(start.elapsed() < Duration::from_secs(9), "the game refused none");
        std::thread::sleep(Duration::from_millis(1));
    }
    game.map("places given back", |m| m.len() <= 500 - 256 + 1);
    std::thread::sleep(Duration::from_millis(1500));
    game.map("no more than that", |m| (50..=500 - 256 + 1).contains(&m.len()));
    assert_eq!(game.refused(), 1, "the mod does not insist");
    game.press(ENTER);
    game.map("nothing again", |m| m == ["the game's own 0 0 00000000"]);
    game.press(BACK);
    game.until(&[], &["image", "text", "keep"]);
}
