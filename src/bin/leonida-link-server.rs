//! The program the PengVIn mod starts. It also works alone, for a launcher that loads no mods:
//!   leonida-link-server [folder...]   folders near which the saves may be
use std::io::{Read, Write};
use std::path::PathBuf;

use leonida_link::server::{chosen_folder, run_when_free, Config};
use leonida_link::UPDATED;

fn say(text: &str) {
    let _ = writeln!(std::io::stdout(), "{text}"); // nobody may be reading
    let _ = std::io::stdout().flush();
}

fn main() {
    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|a| a == "--until-input-closes") {
        args.remove(0);
        std::thread::spawn(|| {
            // The game holds the other end, and closes it when it stops or crashes
            let mut byte = [0u8; 1];
            while std::io::stdin().read(&mut byte).is_ok_and(|n| n > 0) {}
            std::process::exit(0);
        });
    }
    let mut near: Vec<PathBuf> = args.into_iter().map(PathBuf::from).collect();
    near.extend(std::env::current_exe().ok().and_then(|p| Some(p.parent()?.to_path_buf())));
    let chosen = near.iter().find_map(|dir| chosen_folder(dir));
    // The mod reads this line: it shows the notification in the game
    let updated = |found, french| say(&format!("{UPDATED} {found} {}", if french { "fr" } else { "en" }));
    // No markers under PengVIn yet: the list is not used
    run_when_free(Config { near, chosen, updated, places: |_, _| {} }, say);
}
