//! What the player chose in the menu, in leonida-link.ini beside the mod.

use std::path::Path;

use crate::places::KINDS;

pub const FILE: &str = "leonida-link.ini";
const F1: u32 = 0x70;
/// How many markers the minimap can have around the player.
pub const AROUND: [usize; 5] = [0, 25, 50, 100, 250];
pub const ALL_KINDS: u32 = (1 << KINDS.len()) - 1;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub notifications: bool,
    /// None: the language of the computer.
    pub french: Option<bool>,
    /// The key of the menu, a virtual-key code: F1 to F24, a letter or a digit.
    pub key: u32,
    /// The kinds with markers on the map of the pause menu, one bit each, in the order of KINDS.
    pub on_menu: u32,
    /// The kinds with markers on the minimap.
    pub on_minimap: u32,
    pub around: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { notifications: true, french: None, key: F1 + 7, on_menu: 0, on_minimap: 0, around: 50 }
    }
}

pub fn key_name(key: u32) -> String {
    if (F1..F1 + 24).contains(&key) {
        format!("F{}", key - F1 + 1)
    } else {
        char::from_u32(key).unwrap_or('?').to_string()
    }
}

fn key_code(name: &str) -> Option<u32> {
    let name = name.to_ascii_uppercase();
    if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
        return (1..=24).contains(&n).then_some(F1 + n - 1);
    }
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphanumeric() => Some(c as u32),
        _ => None,
    }
}

fn kinds(names: &str) -> u32 {
    if names == "all" {
        return ALL_KINDS;
    }
    KINDS.iter().enumerate().filter(|(_, k)| names.split(',').any(|v| v.trim() == k.id)).fold(0, |bits, (i, _)| bits | 1 << i)
}

fn names(kinds: u32) -> String {
    match kinds {
        0 => "none".into(),
        ALL_KINDS => "all".into(),
        _ => KINDS.iter().enumerate().filter(|(i, _)| kinds >> i & 1 == 1).map(|(_, k)| k.id).collect::<Vec<_>>().join(","),
    }
}

impl Settings {
    pub fn parse(text: &str) -> Self {
        let mut out = Settings::default();
        for (name, value) in text.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')) {
            let value = value.trim();
            match name.trim() {
                "notifications" => out.notifications = !matches!(value, "off" | "0" | "false"),
                "language" => out.french = match value { "fr" => Some(true), "en" => Some(false), _ => None },
                "menu_key" => out.key = key_code(value).unwrap_or(out.key),
                // Before 1.2.0. F11 was what the mod wrote by itself, not a choice
                "key" if value != "F11" => out.key = key_code(value).unwrap_or(out.key),
                "menu_map" => out.on_menu = kinds(value),
                "minimap" => out.on_minimap = kinds(value),
                "minimap_around" => out.around = value.parse().ok().filter(|n| AROUND.contains(n)).unwrap_or(out.around),
                _ => {}
            }
        }
        out
    }

    pub fn text(&self) -> String {
        format!(
            "# Leonida Link\r\n# menu_key: F1 to F24, a letter or a digit. It opens the menu in the game.\r\nmenu_key = {}\r\nnotifications = {}\r\nlanguage = {}\r\n# markers on the maps of the game: all, none, or kinds with commas. minimap_around is 0, 25, 50, 100 or 250\r\nmenu_map = {}\r\nminimap = {}\r\nminimap_around = {}\r\n",
            key_name(self.key),
            if self.notifications { "on" } else { "off" },
            match self.french { Some(true) => "fr", Some(false) => "en", None => "auto" },
            names(self.on_menu),
            names(self.on_minimap),
            self.around,
        )
    }

    pub fn read(folder: &Path) -> Self {
        std::fs::read_to_string(folder.join(FILE)).map_or_else(|_| Settings::default(), |t| Settings::parse(&t))
    }

    /// False for no file, or one from before 1.2.0: the player would not find where to change the key.
    pub fn names_the_key(folder: &Path) -> bool {
        std::fs::read_to_string(folder.join(FILE)).is_ok_and(|t| t.contains("menu_key"))
    }

    pub fn write(&self, folder: &Path) -> std::io::Result<()> {
        std::fs::write(folder.join(FILE), self.text())
    }
}

/// The words of the notification, in the game.
pub fn updated_words(found: u32, french: bool) -> (&'static str, String) {
    match (french, found) {
        (true, 1) => ("Leonida Tracker mis à jour", "1 nouvel objet trouvé".into()),
        (true, n) => ("Leonida Tracker mis à jour", format!("{n} nouveaux objets trouvés")),
        (false, 1) => ("Leonida Tracker updated", "1 new item found".into()),
        (false, n) => ("Leonida Tracker updated", format!("{n} new items found")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_comes_back_as_it_was_written() {
        for s in [Settings::default(), Settings { notifications: false, french: Some(true), key: 'L' as u32, ..Default::default() }, Settings { french: Some(false), on_menu: ALL_KINDS, on_minimap: 0b101, around: 250, ..Default::default() }] {
            assert_eq!(Settings::parse(&s.text()), s);
        }
        assert_eq!(Settings::parse("key = \nnotifications\nlanguage = es\nkey = F99\nmenu_map = maybe\nminimap = none\nminimap_around = 7"), Settings::default());
        assert_eq!(key_name(Settings::default().key), "F8");
        assert_eq!(key_name(Settings::parse("key = F11\r\nnotifications = on").key), "F8", "the key 1.1.0 wrote by itself");
        assert_eq!(key_name(Settings::parse("key = F6").key), "F6");
        assert_eq!(key_name(Settings::parse("menu_key = F11").key), "F11");
    }
}
