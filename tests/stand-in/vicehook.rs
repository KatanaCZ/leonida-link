// A stand-in for ViceHook.dll, built by tests/menu.rs: it runs the plugin's script, gives it keys, and remembers what the
// last frame drew. The signatures are those of ViceHook 0.16.0's main.h.
#![crate_type = "cdylib"]
#![allow(non_snake_case, clippy::missing_safety_doc)]
use std::ffi::{c_char, c_void, CStr};
use std::fmt::Write;
use std::sync::Mutex;

type Keys = extern "C" fn(u32, u16, u8, i32, i32, i32, i32);
struct State {
    now: String,
    last: String,
    pictures: Vec<(i32, i32, Vec<u32>)>,
    keys: Option<Keys>,
    unload: Option<extern "C" fn()>,
}
static STATE: Mutex<State> = Mutex::new(State { now: String::new(), last: String::new(), pictures: Vec::new(), keys: None, unload: None });
static PRESSES: Mutex<Vec<u32>> = Mutex::new(Vec::new());

#[no_mangle]
pub extern "C" fn logLine(text: *const c_char) {
    println!("{}", unsafe { CStr::from_ptr(text) }.to_str().unwrap());
}
#[no_mangle]
pub extern "C" fn scriptRegister(_module: *mut c_void, main: extern "C" fn()) {
    std::thread::spawn(move || main());
}
#[no_mangle]
pub extern "C" fn scriptWait(_ms: u32) {
    {
        let mut s = STATE.lock().unwrap();
        s.last = std::mem::take(&mut s.now);
    }
    std::thread::sleep(std::time::Duration::from_millis(5));
    while STILL.load(std::sync::atomic::Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let presses = std::mem::take(&mut *PRESSES.lock().unwrap());
    let handler = STATE.lock().unwrap().keys;
    if let Some(handler) = handler {
        for key in presses {
            handler(key, 1, 0, 0, 0, 0, 0);
            handler(key, 1, 0, 0, 0, 1, 1);
        }
    }
}
#[no_mangle]
pub extern "C" fn keyboardHandlerRegister(handler: Keys) {
    STATE.lock().unwrap().keys = Some(handler);
}
#[no_mangle]
pub extern "C" fn keyboardHandlerUnregister(_handler: Keys) {
    STATE.lock().unwrap().keys = None;
}
#[no_mangle]
pub extern "C" fn unloadHandlerRegister(_module: *mut c_void, handler: extern "C" fn()) {
    STATE.lock().unwrap().unload = Some(handler);
}
#[no_mangle]
pub extern "C" fn blockGameKey(key: i32) {
    writeln!(STATE.lock().unwrap().now, "keep {key}").unwrap();
}
#[no_mangle]
pub extern "C" fn blockGameInput(what: u32) {
    writeln!(STATE.lock().unwrap().now, "keep input {what}").unwrap();
}
#[no_mangle]
pub extern "C" fn drawImage(id: i32, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
    writeln!(STATE.lock().unwrap().now, "image\t{id}\t{x}\t{y}\t{w}\t{h}\t{opacity}").unwrap();
}
#[no_mangle]
pub extern "C" fn drawTextFont(text: *const c_char, x: f32, y: f32, size: f32, rgba: u32, align: i32, font: i32) {
    let text = unsafe { CStr::from_ptr(text) }.to_str().unwrap();
    writeln!(STATE.lock().unwrap().now, "text\t{x}\t{y}\t{size}\t{rgba:08x}\t{align}\t{font}\t{text}").unwrap();
}
#[no_mangle]
pub extern "C" fn createTextureFromPixels(pixels: *const u32, w: i32, h: i32) -> i32 {
    let mut s = STATE.lock().unwrap();
    s.pictures.push((w, h, unsafe { std::slice::from_raw_parts(pixels, (w * h) as usize) }.to_vec()));
    s.pictures.len() as i32 - 1
}
#[no_mangle]
pub extern "C" fn setTexturePixels(id: i32, pixels: *const u32, w: i32, h: i32) -> i32 {
    STATE.lock().unwrap().pictures[id as usize] = (w, h, unsafe { std::slice::from_raw_parts(pixels, (w * h) as usize) }.to_vec());
    1
}

// The game: where the player stands, and its map, which has room for POOL.size markers
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vector3(f32, f32, f32, f32);
#[repr(C)]
pub struct Info(u32, u32, u32, f32);
struct Marker {
    id: i32,
    at: (f32, f32),
    style: u32,
    sprite: u32,
    /// The game changes the icon a little after it was asked, as the real one does.
    next: Option<(std::time::Instant, u32)>,
    colour: u32,
    label: u32,
    modifiers: Vec<u32>,
}
/// What the mod reads in the memory of the game: `entry`, `size` and `used` as the real one has them.
#[repr(C)]
struct Pool {
    entries: u64,
    entry: u32,
    size: u32,
    used: u32,
}
static mut POOL: Pool = Pool { entries: 0, entry: 0x150, size: 400, used: 0 };
static mut POOL_AT: u64 = 0;
static mut CODE: [u8; 7] = [0x4C, 0x8B, 0x35, 0, 0, 0, 0];
/// Each marker takes a place in this one too, as in the real game: that of what the scripts hold.
static mut RESOURCES: Pool = Pool { entries: 0, entry: 0x50, size: 5000, used: 0 };
static mut RESOURCES_AT: u64 = 0;
static mut RESOURCES_CODE: [u8; 7] = [0x48, 0x8B, 0x05, 0, 0, 0, 0];
/// What the scripts hold besides markers.
static mut HELD: u32 = 0;
/// The markers of the game itself, but for the one of testPlayer.
static mut OTHERS: u32 = 0;
static REFUSED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// `mov r14, [POOL_AT]` or `mov rax, [RESOURCES_AT]`, as in the game.
#[no_mangle]
pub unsafe extern "C" fn patternFind(pattern: *const c_char, count: *mut i32) -> *const u8 {
    let pattern = CStr::from_ptr(pattern).to_str().unwrap();
    (POOL_AT, RESOURCES_AT) = (&raw const POOL as u64, &raw const RESOURCES as u64);
    let (code, at) = if pattern.starts_with("48 8B 05 ? ? ? ? 8B 48 0C 3B 48 10") {
        (&raw mut RESOURCES_CODE as *mut u8, &raw const RESOURCES_AT as i64)
    } else {
        assert!(pattern.starts_with("4C 8B 35 ? ? ? ? 49 8B 56 28"));
        (&raw mut CODE as *mut u8, &raw const POOL_AT as i64)
    };
    let far = (at - (code as i64 + 7)) as i32;
    std::ptr::copy_nonoverlapping(far.to_le_bytes().as_ptr(), code.add(3), 4);
    *count = 1;
    code
}
#[no_mangle]
pub unsafe extern "C" fn memRead(at: *const c_void, out: *mut c_void, size: usize) -> i32 {
    let map = MAP.lock().unwrap();
    POOL.used = (map.1.len() as u32 + OTHERS).min(POOL.size);
    RESOURCES.used = (map.1.len() as u32 + HELD).min(RESOURCES.size);
    std::ptr::copy_nonoverlapping(at as *const u8, out as *mut u8, size);
    1
}
static MAP: Mutex<(i32, Vec<Marker>)> = Mutex::new((0, Vec::new()));
static LABELS: Mutex<Vec<(u32, String)>> = Mutex::new(Vec::new());
static PLAYER: Mutex<Option<(f32, f32)>> = Mutex::new(None);
/// The items the player has.
static HAS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static NATIVE: Mutex<(u64, Vec<u64>, [u64; 16])> = Mutex::new((0, Vec::new(), [0; 16]));

fn on_marker(id: i32, change: impl FnOnce(&mut Marker)) -> i32 {
    MAP.lock().unwrap().1.iter_mut().find(|m| m.id == id).map(change).is_some() as i32
}
#[no_mangle]
pub extern "C" fn nativeExists(id: u64) -> i32 {
    matches!(id, 0x6471F11FF69D8A77 | 0x6C660BB25792A0F9 | 0x40E921D099D2C9B5 | 0xB2C37E9607C2C225) as i32
}
#[no_mangle]
pub extern "C" fn nativeInit(id: u64) {
    let mut n = NATIVE.lock().unwrap();
    (n.0, n.1) = (id, Vec::new());
}
#[no_mangle]
pub extern "C" fn nativePush64(cell: u64) {
    NATIVE.lock().unwrap().1.push(cell);
}
#[no_mangle]
pub extern "C" fn nativeCall() -> *mut u64 {
    let mut n = NATIVE.lock().unwrap();
    n.2 = [0; 16];
    if n.0 == 0x40E921D099D2C9B5 {
        let (id, modifier) = (n.1[0] as i32, n.1[1] as u32);
        n.2[0] = on_marker(id, |m| m.modifiers.push(modifier)) as u64;
        return n.2.as_mut_ptr();
    }
    if n.0 == 0xB2C37E9607C2C225 {
        assert_eq!(n.1.len(), 1);
        n.2[0] = HAS.lock().unwrap().contains(&(n.1[0] as u32)) as u64;
        return n.2.as_mut_ptr();
    }
    if let Some((x, y)) = *PLAYER.lock().unwrap() {
        if n.0 == 0x6471F11FF69D8A77 {
            (n.2[0], n.2[1]) = (7, 8);
        } else {
            assert_eq!(n.1, [7, 8, 1]);
            n.2[0] = x.to_bits() as u64 | (y.to_bits() as u64) << 32;
        }
    }
    n.2.as_mut_ptr()
}
#[no_mangle]
pub extern "C" fn mapMarkerAdd(at: Vector3, style: u32) -> i32 {
    let mut map = MAP.lock().unwrap();
    if unsafe { map.1.len() as u32 + OTHERS >= POOL.size || map.1.len() as u32 + HELD >= RESOURCES.size } {
        REFUSED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        return 0;
    }
    map.0 += 1;
    let id = map.0;
    map.1.push(Marker { id, at: (at.0, at.1), style, sprite: 0, next: None, colour: 0, label: 0, modifiers: Vec::new() });
    id
}
#[no_mangle]
pub extern "C" fn mapMarkerRemove(id: i32) -> i32 {
    let mut map = MAP.lock().unwrap();
    let had = map.1.len();
    map.1.retain(|m| m.id != id);
    (map.1.len() < had) as i32
}
#[no_mangle]
pub extern "C" fn mapMarkerSprite(id: i32, sprite: u32) -> i32 {
    on_marker(id, |m| m.next = Some((std::time::Instant::now(), sprite)))
}
#[no_mangle]
pub extern "C" fn mapMarkerColour(id: i32, colour: u32) -> i32 {
    on_marker(id, |m| m.colour = colour)
}
#[no_mangle]
pub extern "C" fn mapMarkerName(id: i32, label: u32) -> i32 {
    on_marker(id, |m| m.label = label)
}
#[no_mangle]
pub extern "C" fn mapMarkerInfo(id: i32, out: *mut Info) -> i32 {
    on_marker(id, |m| {
        if let Some((_, sprite)) = m.next.take_if(|n| n.0.elapsed().as_millis() >= 60) {
            m.sprite = sprite;
        }
        unsafe { *out = Info(m.style, m.sprite, 0, 1.0) }
    })
}
#[no_mangle]
pub extern "C" fn textLabelSet(label: u32, text: *const c_char) -> i32 {
    let mut labels = LABELS.lock().unwrap();
    labels.retain(|l| l.0 != label);
    labels.push((label, unsafe { CStr::from_ptr(text) }.to_str().unwrap().into()));
    1
}

// For the test
/// The pool has `size` places, `others` of them taken by the game. `entry` other than 0x150: a build the mod does not know.
#[no_mangle]
pub unsafe extern "C" fn testPool(size: u32, others: u32, entry: u32) {
    let _map = MAP.lock().unwrap();
    (POOL.size, OTHERS, POOL.entry) = (size, others, entry);
}
/// The same for what the scripts hold, `held` places besides the markers. `entry` other than 0x50: the mod cannot read it.
#[no_mangle]
pub unsafe extern "C" fn testResources(size: u32, held: u32, entry: u32) {
    let _map = MAP.lock().unwrap();
    (RESOURCES.size, HELD, RESOURCES.entry) = (size, held, entry);
}
static STILL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The map of the menu is open: no script runs.
#[no_mangle]
pub extern "C" fn testStill(still: i32) {
    STILL.store(still != 0, std::sync::atomic::Ordering::SeqCst);
}
/// The player has this item, or not any more.
#[no_mangle]
pub extern "C" fn testItem(item: u32, has: i32) {
    let mut all = HAS.lock().unwrap();
    all.retain(|i| *i != item);
    if has != 0 {
        all.push(item);
    }
}
/// How many times the game had no room for a marker.
#[no_mangle]
pub extern "C" fn testRefused() -> u32 {
    REFUSED.load(std::sync::atomic::Ordering::SeqCst)
}
/// The player stands there; `keep` 0: another save is loaded, the map is empty but for a marker of the game's own.
#[no_mangle]
pub extern "C" fn testPlayer(x: f32, y: f32, keep: i32) {
    *PLAYER.lock().unwrap() = Some((x, y));
    if keep == 0 {
        let mut map = MAP.lock().unwrap();
        let id = map.1.first().map_or(1, |m| m.id);
        map.1 = vec![Marker { id, at: (0.0, 0.0), style: 1, sprite: 1, next: None, colour: 0, label: 0, modifiers: Vec::new() }];
    }
}
/// `<name> <x> <y> <colour>` for each marker, in order, then ` menu only` for one kept off the minimap.
#[no_mangle]
pub extern "C" fn testMap(out: *mut u8, size: usize) -> usize {
    let labels = LABELS.lock().unwrap();
    let name = |l: u32| labels.iter().find(|n| n.0 == l).map_or("the game's own", |n| &n.1);
    let mut lines: Vec<String> = MAP.lock().unwrap().1.iter().map(|m| format!("{} {} {} {:08x}{}", name(m.label), m.at.0, m.at.1, m.colour, if m.modifiers.contains(&0xB170E8AF) { " menu only" } else { "" })).collect();
    lines.sort();
    let text = lines.join("\n");
    let n = text.len().min(size);
    unsafe { std::ptr::copy_nonoverlapping(text.as_ptr(), out, n) };
    n
}
#[no_mangle]
pub extern "C" fn testPress(key: u32) {
    PRESSES.lock().unwrap().push(key);
}
#[no_mangle]
pub extern "C" fn testReload() {
    let handler = STATE.lock().unwrap().unload;
    handler.unwrap()();
}
#[no_mangle]
pub extern "C" fn testFrame(out: *mut u8, size: usize) -> usize {
    let s = STATE.lock().unwrap();
    let n = s.last.len().min(size);
    unsafe { std::ptr::copy_nonoverlapping(s.last.as_ptr(), out, n) };
    n
}
/// Writes each picture as <id>.<width>.bgra
#[no_mangle]
pub extern "C" fn testPictures(folder: *const c_char) {
    let folder = std::path::PathBuf::from(unsafe { CStr::from_ptr(folder) }.to_str().unwrap());
    for (id, (w, _, pixels)) in STATE.lock().unwrap().pictures.iter().enumerate() {
        std::fs::write(folder.join(format!("{id}.{w}.bgra")), pixels.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
    }
}
