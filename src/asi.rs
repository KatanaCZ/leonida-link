//! The .asi plugin: Windows, and Linux through Proton or Wine. Any ASI loader can load it. It calls no function of the
//! game. ViceHook is only used to write in its log, when it is there.

use std::ffi::{c_char, c_void, CString, OsString};
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;

use crate::server;

const PROCESS_ATTACH: u32 = 1;
const PIN: u32 = 0x1;
const FROM_ADDRESS: u32 = 0x4;

#[link(name = "kernel32")]
extern "system" {
    fn DisableThreadLibraryCalls(module: *mut c_void) -> i32;
    fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut *mut c_void) -> i32;
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, size: u32) -> u32;
    fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    fn OutputDebugStringA(text: *const c_char);
}

fn say(text: &str) {
    let Ok(line) = CString::new(text) else { return };
    let name: Vec<u16> = "ViceHook.dll\0".encode_utf16().collect();
    // SAFETY: both strings end with a zero. ViceHook exports `void logLine(const char*)`.
    unsafe {
        let hook = GetModuleHandleW(name.as_ptr());
        let log = if hook.is_null() { hook } else { GetProcAddress(hook, c"logLine".as_ptr()) };
        if log.is_null() {
            OutputDebugStringA(line.as_ptr());
        } else {
            std::mem::transmute::<*mut c_void, extern "C" fn(*const c_char)>(log)(line.as_ptr());
        }
    }
}

/// The folder of the plugin. ViceHook runs a copy of the file, but still gives its place in the mods folder here.
fn folder(module: usize) -> Option<PathBuf> {
    let mut name = vec![0u16; 32_768];
    // SAFETY: the size given is the size of the buffer.
    let len = unsafe { GetModuleFileNameW(module as *mut c_void, name.as_mut_ptr(), name.len() as u32) } as usize;
    Some(PathBuf::from(OsString::from_wide(name.get(..len)?)).parent()?.to_path_buf())
}

#[no_mangle]
extern "system" fn DllMain(module: *mut c_void, reason: u32, _reserved: *mut c_void) -> i32 {
    if reason == PROCESS_ATTACH {
        let mut pinned = std::ptr::null_mut();
        // SAFETY: called by Windows with this module. Pinned, because a thread runs in it until the game ends: a reload
        // of the plugins must not take its code away.
        unsafe {
            DisableThreadLibraryCalls(module);
            if GetModuleHandleExW(PIN | FROM_ADDRESS, DllMain as *const c_void, &mut pinned) == 0 {
                return 1;
            }
        }
        let module = module as usize;
        // The thread starts once Windows has finished loading the plugin
        let _ = std::thread::Builder::new().name("leonida-link".into()).spawn(move || {
            let own = folder(module);
            let chosen = own.as_deref().and_then(server::chosen_folder);
            let game = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_path_buf()));
            let near = [own, game, std::env::current_dir().ok()].into_iter().flatten().collect();
            server::run_when_free(server::Config { near, chosen }, say);
        });
    }
    1
}
