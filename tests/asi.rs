// The plugin as an ASI loader loads it, with the saves beside the game and a leonida-link.txt beside the plugin.
#![cfg(windows)]
mod common;
use common::*;
use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> *mut c_void;
    fn FreeLibrary(module: *mut c_void) -> i32;
}

#[test]
fn loads_answers_and_survives_a_reload() {
    let dir = temp("asi");
    let saves = dir.join("my saves");
    write_save(&saves, SLOT, 5, 100, 30);
    std::fs::write(dir.join("leonida-link.txt"), format!("\u{feff}# my folder\r\n\"{}\"\r\n", saves.display())).unwrap();
    // The published build: run `cargo build --release` first
    let built = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/release/leonida_link.dll");
    let plugin = dir.join("LeonidaLink.asi");
    std::fs::copy(built, &plugin).unwrap();
    let name: Vec<u16> = plugin.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: a zero-terminated path, and the module it gave back.
    unsafe {
        let module = LoadLibraryW(name.as_ptr());
        assert!(!module.is_null(), "{}", std::io::Error::last_os_error());
        wait_until_ready();
        FreeLibrary(module);
    }
    let save = get("/v1/save?since=");
    assert_eq!(save.status, 200, "still answers after the loader let go of it");
    assert!(unpack(&save.body).0.contains(&format!("{SLOT}/v5/1")));
    drop(std::fs::remove_dir_all(dir)); // the plugin itself stays: Windows keeps a loaded file
}
