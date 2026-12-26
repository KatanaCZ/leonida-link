//! What the player chose in the menu, in leonida-link.ini beside the mod.

use std::path::Path;

pub const FILE: &str = "leonida-link.ini";
const F1: u32 = 0x70;

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub notifications: bool,
    /// None: the language of the computer.
    pub french: Option<bool>,
    /// The key of the menu, a virtual-key code: F1 to F24, a letter or a digit.
    pub key: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { notifications: true, french: None, key: F1 + 10 }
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

impl Settings {
    pub fn parse(text: &str) -> Self {
        let mut out = Settings::default();
        for (name, value) in text.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')) {
            let value = value.trim();
            match name.trim() {
                "notifications" => out.notifications = !matches!(value, "off" | "0" | "false"),
                "language" => out.french = match value { "fr" => Some(true), "en" => Some(false), _ => None },
                "key" => out.key = key_code(value).unwrap_or(out.key),
                _ => {}
            }
        }
        out
    }

    pub fn text(&self) -> String {
        format!(
            "# Leonida Link\r\n# key: F1 to F24, a letter or a digit. It opens the menu in the game.\r\nkey = {}\r\nnotifications = {}\r\nlanguage = {}\r\n",
            key_name(self.key),
            if self.notifications { "on" } else { "off" },
            match self.french { Some(true) => "fr", Some(false) => "en", None => "auto" },
        )
    }

    pub fn read(folder: &Path) -> Self {
        std::fs::read_to_string(folder.join(FILE)).map_or_else(|_| Settings::default(), |t| Settings::parse(&t))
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
        for s in [Settings::default(), Settings { notifications: false, french: Some(true), key: 'L' as u32 }, Settings { french: Some(false), ..Default::default() }] {
            assert_eq!(Settings::parse(&s.text()), s);
        }
        assert_eq!(Settings::parse("key = \nnotifications\nlanguage = es\nkey = F99"), Settings::default());
        assert_eq!(key_name(Settings::default().key), "F11");
    }
}
