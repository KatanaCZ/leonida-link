//! The program the PengVIn mod starts. It also works alone, for a launcher that loads no mods:
//!   leonida-link-server [folder...]   folders near which the saves may be
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use leonida_link::finds;
use leonida_link::places::{self, Place};
use leonida_link::server::{chosen_folder, run_when_free, Config};
use leonida_link::{FOUND, OPEN_SITE, PLACES, SEEN, SITE, UPDATED, WATCH};

/// The data folder of the mod, when the mod started this program. Alone, nothing is written and nobody reads the lines.
static DATA: OnceLock<PathBuf> = OnceLock::new();

fn say(text: &str) {
    let _ = writeln!(std::io::stdout(), "{text}"); // nobody may be reading
    let _ = std::io::stdout().flush();
}

fn open_site() {
    let _ = std::thread::Builder::new().spawn(|| {
        let _ = Command::new("xdg-open").arg(SITE).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    });
}

fn keep_places(_: Vec<Place>, text: &str) {
    let Some(data) = DATA.get() else { return };
    match places::write(data, text) {
        Ok(()) => say(PLACES),
        Err(e) => say(&format!("Leonida Link: the list of places could not be written: {e}")),
    }
}

fn keep_watch(_: Vec<u32>, text: &str) {
    let Some(data) = DATA.get() else { return };
    match finds::write(data, text) {
        Ok(()) => say(WATCH),
        Err(e) => say(&format!("Leonida Link: the list of items could not be written: {e}")),
    }
}

fn main() {
    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|a| a == "--until-input-closes") {
        args.remove(0);
        if let Some(data) = args.last() {
            let _ = DATA.set(data.into());
        }
        std::thread::spawn(|| {
            // The game holds the other end, and closes it when it stops or crashes
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                if line == OPEN_SITE {
                    open_site();
                } else if let Some(list) = line.strip_prefix(FOUND).and_then(finds::numbers) {
                    finds::set(&list);
                }
            }
            std::process::exit(0);
        });
    }
    let mut near: Vec<PathBuf> = args.into_iter().map(PathBuf::from).collect();
    near.extend(std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_path_buf())));
    let chosen = near.iter().find_map(|dir| chosen_folder(dir));
    // The mod reads these lines: it shows them in the menu and on the maps of the game
    let asked = || {
        if DATA.get().is_some() {
            say(SEEN);
        }
    };
    let updated = |found, french| say(&format!("{UPDATED} {found} {}", if french { "fr" } else { "en" }));
    run_when_free(Config { near, chosen, asked, updated, places: keep_places, watch: keep_watch }, say);
}
