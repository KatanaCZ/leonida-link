//! Leonida Link: while the game runs, Leonida Tracker (https://trackleonida.pages.dev) can read the newest story save
//! of this computer. The save is only read, never written, and only answered to pages of the tracker, on 127.0.0.1.
//!
//! - Windows, and Linux through Proton or Wine: an .asi plugin (`asi`), loaded by ViceHook or another ASI loader.
//! - Linux, PengVIn: a native mod (`pengvin`), which starts the `leonida-link-server` program, because PengVIn cuts the game
//!   off from the network.

pub mod saves;
pub mod server;

#[cfg(windows)]
mod asi;
#[cfg(target_os = "linux")]
mod pengvin;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The page knows this port: changing it breaks the link with the published site.
pub const PORT: u16 = 47621;
