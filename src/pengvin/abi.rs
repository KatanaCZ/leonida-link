//! The structures of sdk/pengvin_mod.h (PengVIn, GPL-3.0-or-later) the mod uses. tests/host.c checks the offsets against it.

use std::ffi::{c_char, OsStr};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Utf8 {
    data: *const u8,
    len: usize,
}

impl Utf8 {
    pub fn of(text: &str) -> Self {
        Utf8 { data: text.as_ptr(), len: text.len() }
    }
    /// SAFETY: a view given by PengVIn, valid during the call.
    pub unsafe fn path(self) -> PathBuf {
        if self.data.is_null() {
            return PathBuf::new();
        }
        PathBuf::from(OsStr::from_bytes(std::slice::from_raw_parts(self.data, self.len)))
    }
}

pub type OnBool = extern "C" fn(usize, u32, bool);
pub type OnAction = extern "C" fn(usize, u32);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Host {
    pub abi_version: u32,
    pub size: u32,
    pub title_base: usize,
    pub title_image_size: u32,
    pub title_timestamp: u32,
    pub mod_id: Utf8,
    pub data_dir: Utf8,
    pub ctx: usize,
    pub log: Option<extern "C" fn(usize, u8, Utf8)>,
    pub toast: Option<extern "C" fn(usize, Utf8, u32)>,
    pub actions_ctx: usize,
    pub register_action: Option<extern "C" fn(usize, *const Action) -> u32>,
    pub config_ctx: usize,
    pub register_bool: Option<extern "C" fn(usize, Utf8, Utf8, Utf8, bool, OnBool, usize) -> u32>,
    unused: [usize; 4], // from `register_int` to `register_button`
    pub get_bool: Option<extern "C" fn(usize, u32) -> bool>,
    pub set_bool: Option<extern "C" fn(usize, u32, bool) -> bool>,
    unused2: [usize; 7], // from `get_int` to `natives.resolve`
    pub native_exists: Option<extern "C" fn(u64) -> bool>,
    pub native_invoke: Option<extern "C" fn(u64, *const u64, usize, *mut u64, usize) -> bool>,
    unused3: [usize; 2],
    pub read: Option<extern "C" fn(usize, *mut u8, usize) -> bool>,
    unused4: [usize; 6], // from `write` to `win32_tid`
    pub hooks_ctx: usize,
    unused5: [usize; 3],
    pub install_detour: Option<extern "C" fn(usize, usize, *const u8, usize, usize, *mut usize) -> bool>,
    unused6: [usize; 3],
    pub input_ctx: usize,
    unused7: usize,
    pub block_title: Option<extern "C" fn(usize, u32)>,
    unused8: [usize; 39], // from `is_key_down` to `world`
    pub mod_dir: Utf8,
    pub actions_ext_ctx: usize,
    unused9: [usize; 2],
    pub format_binding: Option<extern "C" fn(usize, u32, *mut u8, usize) -> usize>,
    pub memory_ext_ctx: usize,
    unused10: [usize; 5],
    pub output_size: Option<extern "C" fn(usize, *mut u32, *mut u32)>,
    unused11: [usize; 30], // from `gpu_ext` to `draw2d`
    pub input_ext_ctx: usize,
    pub block_key: Option<extern "C" fn(usize, u8)>,
    unused12: [usize; 4],
    pub set_pad_keys: Option<extern "C" fn(usize, bool)>,
    pub natives_ext_ctx: usize,
    unused13: [usize; 2],
    pub find_pattern_all: Option<extern "C" fn(usize, usize, usize, Utf8, *mut usize, usize) -> usize>,
    unused14: [usize; 8], // `texture_layers` and `screens`
    pub programs_ctx: usize,
    pub run: Option<extern "C" fn(usize, *const Run, *mut Started) -> i32>,
}
// SAFETY: PengVIn's functions take any thread, except natives, and the views are only read during the entry.
unsafe impl Send for Host {}
unsafe impl Sync for Host {}

#[repr(C)]
pub struct Action {
    pub size: u32,
    pub id: Utf8,
    pub label: Utf8,
    pub about: Utf8,
    /// A virtual-key code, then Ctrl, Shift and Alt.
    pub key: [u8; 2],
    pub consume: bool,
    pub pad: u32,
    pub callback: OnAction,
    pub user: usize,
}

#[repr(C)]
pub struct Run {
    pub size: u32,
    pub argc: u32,
    pub argv: *const *const c_char,
    pub input: i32,
    pub extra: u32,
    pub flags: u32,
}

#[repr(C)]
pub struct Started {
    pub size: u32,
    pub pid: u32,
    pub output: i32,
    pub errors: i32,
    pub extra: [i32; 8],
}

/// Valid during the call of `overlay` only.
#[repr(C)]
pub struct Overlay {
    pub size: u32,
    pub ctx: usize,
    pub width: f32,
    pub height: f32,
    unused: [usize; 3], // rect, outline, line
    pub text: extern "C" fn(usize, f32, f32, Utf8, f32, f32, f32, f32, f32, i32),
    unused2: [usize; 4], // measure, image, push_clip, pop_clip
    pub canvas_create: extern "C" fn(usize, u32, u32) -> u32,
    pub canvas_update: extern "C" fn(usize, u32, *const u8, usize, u32) -> i32,
    pub canvas_draw: extern "C" fn(usize, u32, f32, f32, f32, f32, f32, f32, f32, f32) -> i32,
    pub canvas_destroy: extern "C" fn(usize, u32),
}

#[repr(C)]
pub struct Callbacks {
    pub size: u32,
    pub user: usize,
    pub tick: Option<extern "C" fn(usize, u32, f64, bool)>,
    pub overlay: Option<extern "C" fn(usize, *const Overlay)>,
    pub on_key: Option<extern "C" fn(usize, u8, bool, u16, u8) -> bool>,
    pub unused: [usize; 2], // on_mouse, on_gamepad: null
    pub shutdown: Option<extern "C" fn(usize)>,
}

const _: () = {
    use std::mem::offset_of;
    assert!(offset_of!(Host, register_action) == 88);
    assert!(offset_of!(Host, config_ctx) == 96);
    assert!(offset_of!(Host, get_bool) == 144);
    assert!(offset_of!(Host, native_exists) == 216);
    assert!(offset_of!(Host, read) == 248);
    assert!(offset_of!(Host, hooks_ctx) == 304);
    assert!(offset_of!(Host, install_detour) == 336);
    assert!(offset_of!(Host, input_ctx) == 368);
    assert!(offset_of!(Host, block_title) == 384);
    assert!(offset_of!(Host, mod_dir) == 704);
    assert!(offset_of!(Host, format_binding) == 744);
    assert!(offset_of!(Host, output_size) == 800);
    assert!(offset_of!(Host, input_ext_ctx) == 1048);
    assert!(offset_of!(Host, set_pad_keys) == 1096);
    assert!(offset_of!(Host, find_pattern_all) == 1128);
    assert!(offset_of!(Host, programs_ctx) == 1200);
    assert!(size_of::<Host>() == 1216);
    assert!(size_of::<Action>() == 80);
    assert!(size_of::<Run>() == 32);
    assert!(size_of::<Started>() == 48);
    assert!(offset_of!(Overlay, text) == 48);
    assert!(offset_of!(Overlay, canvas_create) == 88);
    assert!(offset_of!(Overlay, canvas_destroy) == 112);
    assert!(size_of::<Callbacks>() == 64);
};
