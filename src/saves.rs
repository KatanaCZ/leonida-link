//! Finds the story saves of the game, whatever the launcher, and packs the newest ones for the page.
//!
//! The launchers keep the console's layout: `<title id>/.../SARC0015~<16 hex>/v<N>/<0|1>`. The page decrypts the save.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const HEADER_TIME: usize = 0x20; // the game opens the story save with the newest time here
const MAX_ENTRIES: usize = 20_000;
const MAX_DEPTH: usize = 8;
const MAX_BLOB: u64 = 64 * 1024 * 1024;
/// A file younger than this may still be half written.
const SETTLE: Duration = Duration::from_secs(2);
const SLOTS: usize = 2;
const VERSIONS: usize = 2;

pub struct Version {
    pub number: u64,
    pub blobs: [PathBuf; 2],
}

pub struct Slot {
    /// `SARC0015~f3ad35e1a05a7da0`
    pub name: String,
    pub dir: PathBuf,
    /// Complete versions only, newest first.
    pub versions: Vec<Version>,
}

/// What the page receives: the files, under the paths it expects.
pub struct Bundle {
    pub key: String,
    pub files: Vec<(String, Vec<u8>)>,
}

pub enum Answer {
    /// No story save on this computer.
    None,
    /// The page already has this one, or the game is writing.
    Same,
    New(Bundle),
}

fn is_hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_slot(name: &str) -> bool {
    let Some((sarc, id)) = name.split_once('~') else { return false };
    let digits = sarc.strip_prefix("SARC").unwrap_or("");
    !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) && is_hex(id, 16)
}

fn children(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    entries.flatten().take(MAX_ENTRIES).filter_map(|e| Some((e.file_name().to_str()?.to_owned(), e.path()))).collect()
}

/// `<title id>` folders directly in a folder, or in its `data` or `saves`.
fn titles(dir: &Path, out: &mut Vec<PathBuf>) {
    for store in [dir.to_path_buf(), dir.join("data"), dir.join("saves")] {
        out.extend(children(&store).into_iter().filter(|(name, _)| is_hex(name, 8)).map(|(_, path)| path));
    }
}

fn walk(dir: &Path, depth: usize, left: &mut usize, out: &mut Vec<PathBuf>) {
    for (name, path) in children(dir) {
        if *left == 0 {
            return;
        }
        *left -= 1;
        // is_dir of the entry itself: links are not followed, so a loop cannot trap the search
        if !fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir()) {
            continue;
        }
        if is_slot(&name) {
            out.push(path);
        } else if depth > 0 && name != "storage" {
            walk(&path, depth - 1, left, out);
        }
    }
}

fn read_slot(dir: PathBuf) -> Option<Slot> {
    let name = dir.file_name()?.to_str()?.to_owned();
    let mut versions: Vec<Version> = children(&dir)
        .into_iter()
        .filter_map(|(v, path)| {
            let number = v.strip_prefix('v')?.parse().ok()?;
            let blobs = [path.join("0"), path.join("1")];
            blobs.iter().all(|b| b.is_file()).then_some(Version { number, blobs })
        })
        .collect();
    versions.sort_by(|a, b| b.number.cmp(&a.number));
    (!versions.is_empty()).then_some(Slot { name, dir, versions })
}

fn modified(path: &Path) -> SystemTime {
    fs::metadata(path).and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH)
}

fn slot_modified(slot: &Slot) -> SystemTime {
    slot.versions[0].blobs.iter().map(|b| modified(b)).max().unwrap_or(UNIX_EPOCH)
}

/// The time the game wrote in the header of a save; None when it is not one.
fn header_time(blob: &Path) -> Option<u32> {
    use io::Read;
    let mut head = [0u8; HEADER_TIME + 4];
    fs::File::open(blob).ok()?.read_exact(&mut head).ok()?;
    head.starts_with(b"ASAV").then(|| u32::from_le_bytes(head[HEADER_TIME..].try_into().unwrap()))
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// `saves = "<folder>"` lines of PengVIn's settings: the player can move the saves there.
fn pengvin_saves(config: &str) -> Vec<PathBuf> {
    config
        .lines()
        .filter_map(|line| line.trim().strip_prefix("saves")?.trim_start().strip_prefix('='))
        .filter_map(|value| {
            let value = value.trim();
            let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            Some(value[1..].split(quote).next()?.to_owned())
        })
        .filter(|path| !path.is_empty())
        .map(|path| match (path.strip_prefix("~/"), env_path("HOME")) {
            (Some(rest), Some(home)) => home.join(rest),
            _ => PathBuf::from(path),
        })
        .collect()
}

/// Where the saves can be. `near`: folders of the game or of the mod; `chosen`: the folder the player wrote down.
pub fn roots(near: &[PathBuf], chosen: Option<&Path>) -> Vec<PathBuf> {
    if let Some(dir) = chosen {
        return vec![dir.to_path_buf()];
    }
    let mut out = Vec::new();
    // Every launcher has its own folder name here: %LOCALAPPDATA%\<launcher>\data\<title id>
    let mut homes: Vec<PathBuf> = ["LOCALAPPDATA", "APPDATA", "XDG_DATA_HOME"].iter().filter_map(|n| env_path(n)).collect();
    if let Some(home) = env_path("HOME") {
        homes.push(home.join(".local/share"));
    }
    for home in homes {
        for (_, launcher) in children(&home) {
            titles(&launcher, &mut out);
        }
    }
    for name in ["VODKA_SAVE_DIR", "LARP_DATA_DIR", "VODKA_DIR", "VICTORY_HOME", "VICTORY_DIR", "DARNER_HOME"] {
        if let Some(dir) = env_path(name) {
            titles(&dir, &mut out);
            if is_hex(dir.file_name().and_then(|n| n.to_str()).unwrap_or(""), 8) {
                out.push(dir);
            }
        }
    }
    // Launchers that keep everything beside the game: <game>\data\<title id>
    for dir in near {
        for parent in dir.ancestors().take(5) {
            titles(parent, &mut out);
        }
    }
    let config = env_path("XDG_CONFIG_HOME").or_else(|| Some(env_path("HOME")?.join(".config")));
    if let Some(text) = config.and_then(|c| fs::read_to_string(c.join("PengVIn/config.toml")).ok()) {
        out.extend(pengvin_saves(&text));
    }
    out.sort();
    out.dedup();
    out
}

/// The slots of the root the game wrote last, the save the game would open first.
pub fn newest_slots(roots: &[PathBuf]) -> Vec<Slot> {
    let mut best: Option<(SystemTime, Vec<Slot>)> = None;
    for root in roots {
        let mut dirs = Vec::new();
        walk(root, MAX_DEPTH, &mut MAX_ENTRIES.clone(), &mut dirs);
        let slots: Vec<Slot> = dirs.into_iter().filter_map(read_slot).collect();
        let Some(time) = slots.iter().map(slot_modified).max() else { continue };
        if best.as_ref().is_none_or(|(t, _)| time > *t) {
            best = Some((time, slots));
        }
    }
    let mut timed: Vec<(u32, Slot)> =
        best.map(|b| b.1).unwrap_or_default().into_iter().filter_map(|s| Some((header_time(&s.versions[0].blobs[0])?, s))).collect();
    timed.sort_by(|a, b| b.0.cmp(&a.0));
    timed.into_iter().take(SLOTS).map(|(_, slot)| slot).collect()
}

/// FNV-1a: a name for a state of the files, not a protection.
fn hash(parts: &BTreeMap<String, (u128, u64)>) -> String {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for (path, (time, size)) in parts {
        for b in format!("{path}:{time}:{size}|").bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

/// The newest story save, unless the page has it already (`since`).
pub fn read(roots: &[PathBuf], since: &str) -> io::Result<Answer> {
    let slots = newest_slots(roots);
    if slots.is_empty() {
        return Ok(Answer::None);
    }
    let mut files = Vec::new();
    let mut state = BTreeMap::new();
    let mut newest = UNIX_EPOCH;
    for slot in &slots {
        for version in slot.versions.iter().take(VERSIONS) {
            for (i, blob) in version.blobs.iter().enumerate() {
                let meta = fs::metadata(blob)?;
                if meta.len() > MAX_BLOB {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "save file too large"));
                }
                let time = meta.modified()?;
                newest = newest.max(time);
                state.insert(blob.to_string_lossy().into_owned(), (time.duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos(), meta.len()));
                files.push((format!("{}/v{}/{i}", slot.name, version.number), blob, meta.len()));
            }
        }
    }
    let key = hash(&state);
    let writing = newest.elapsed().is_ok_and(|age| age < SETTLE);
    if key == since || (writing && !since.is_empty()) {
        return Ok(Answer::Same);
    }
    let files = files
        .into_iter()
        .map(|(name, path, size)| {
            let bytes = fs::read(path)?;
            if bytes.len() as u64 != size {
                return Err(io::Error::new(io::ErrorKind::WouldBlock, "the game is writing"));
            }
            Ok((name, bytes))
        })
        .collect::<io::Result<_>>()?;
    Ok(Answer::New(Bundle { key, files }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(is_slot("SARC0015~f3ad35e1a05a7da0"));
        for name in ["Player~333dc56ddffd8ea0", "SARC~f3ad35e1a05a7da0", "SARC0015~f3ad", "SARC0015", "SARC00x5~f3ad35e1a05a7da0"] {
            assert!(!is_slot(name), "{name}");
        }
    }

    #[test]
    fn pengvin_config() {
        let text = "[paths]\nsaves = \"/games/my saves\" # moved\nsaves_backup = \"/no\"\n[profile.x.paths]\nsaves='/other'\nsaves = \"\"\n";
        assert_eq!(pengvin_saves(text), [PathBuf::from("/games/my saves"), PathBuf::from("/other")]);
    }
}
