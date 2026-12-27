//! Leonida Link: while the game runs, Leonida Tracker (https://trackleonida.pages.dev) can read the newest story save
//! of this computer. The save is only read, never written, and only answered to pages of the tracker, on 127.0.0.1. When
//! the page has shown new items, it says so, and the player sees a notification in the game. The page also sends the places
//! left to find: the player can have them on the maps of the game. Between two saves, the game itself is asked what the player
//! has just picked up (`finds`).
//!
//! - Windows, and Linux through Proton or Wine: an .asi plugin (`asi`), loaded by ViceHook or another ASI loader.
//! - Linux, PengVIn: a native mod (`pengvin`), which starts the `leonida-link-server` program, because PengVIn cuts the game
//!   off from the network.
//!
//! Both have the same menu (`ingame`) and the same markers (`markers`). `host` is what they need from the loader: `vicehook`
//! on Windows, `pengvin` on Linux.

pub mod finds;
pub mod places;
pub mod saves;
pub mod server;
pub mod settings;

#[cfg(windows)]
mod asi;
#[cfg(any(windows, target_os = "linux"))]
mod ingame;
#[cfg(any(windows, target_os = "linux"))]
mod markers;
#[cfg(target_os = "linux")]
mod pengvin;
#[cfg(any(windows, target_os = "linux"))]
mod raster;
#[cfg(windows)]
mod vicehook;

#[cfg(target_os = "linux")]
use pengvin as host;
#[cfg(windows)]
use vicehook as host;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The page knows this port: changing it breaks the link with the published site.
pub const PORT: u16 = 47621;
pub const SITE: &str = "https://trackleonida.pages.dev";

// What the program and the PengVIn mod tell each other
/// On the program's output, `@updated <items> <fr|en>`: the page shows new items.
pub const UPDATED: &str = "@updated";
/// The page asked for the save.
pub const SEEN: &str = "@seen";
/// The page sent the places left, now in the file of `places`, in the data folder of the mod.
pub const PLACES: &str = "@places";
/// The page sent the items it follows, now in the file of `finds`, in the same folder.
pub const WATCH: &str = "@watch";
/// On the program's input: open the site in the browser of the player. PengVIn cuts what the game starts off from the network.
pub const OPEN_SITE: &str = "open";
/// On the program's input, `found <numbers>`: all that was picked up since the game was started.
pub const FOUND: &str = "found";
