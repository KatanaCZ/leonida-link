//! Leonida Link: while the game runs, Leonida Tracker (https://trackleonida.pages.dev) can read the newest story save
//! of this computer. The save is only read, never written, and only answered to pages of the tracker, on 127.0.0.1. When
//! the page has shown new items, it says so, and the player sees a notification in the game. The page also sends the places
//! left to find: on Windows, the player can have them on the map of the game.
//!
//! - Windows, and Linux through Proton or Wine: an .asi plugin (`asi`), loaded by ViceHook or another ASI loader.
//! - Linux, PengVIn: a native mod (`pengvin`), which starts the `leonida-link-server` program, because PengVIn cuts the game
//!   off from the network.

pub mod places;
pub mod saves;
pub mod server;
pub mod settings;

#[cfg(windows)]
mod asi;
#[cfg(windows)]
mod ingame;
#[cfg(windows)]
mod markers;
#[cfg(windows)]
mod raster;
#[cfg(target_os = "linux")]
mod pengvin;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The page knows this port: changing it breaks the link with the published site.
pub const PORT: u16 = 47621;
/// The program tells the PengVIn mod, on its output: `@updated <items> <fr|en>`.
pub const UPDATED: &str = "@updated";
