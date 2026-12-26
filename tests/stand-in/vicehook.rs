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

// For the test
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
