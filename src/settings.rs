//! What the player chose in the menu, in leonida-link.ini beside the mod.

use std::path::Path;
use std::time::Duration;

use crate::places::{Maps, ITEMS, KINDS};

pub const FILE: &str = "leonida-link.ini";
const F1: u32 = 0x70;
/// How many markers the minimap can have around the player.
pub const AROUND: [usize; 6] = [0, 10, 25, 50, 100, 250];
/// How far from the player they can be, in metres. 0: anywhere.
pub const WITHIN: [u32; 5] = [0, 250, 500, 1000, 2000];
pub const ALL_ITEMS: u32 = (1 << ITEMS.len()) - 1;
/// How big the menu and the notification can be, and how dark the menu is, in hundredths.
pub const SIZES: [u32; 7] = [70, 80, 90, 100, 110, 120, 130];
pub const OPACITIES: [u32; 5] = [60, 70, 80, 90, 100];
/// How long a notification stays: the name in the file, French, English, milliseconds.
pub const TIMES: [(&str, &str, &str, u64); 3] = [("short", "Courte", "Short", 3500), ("normal", "Normale", "Normal", 5500), ("long", "Longue", "Long", 9000)];
/// The places ready to choose on the screen: the name in the file, French, English.
pub const CORNERS: [(&str, &str, &str); 6] = [
    ("top-right", "En haut à droite", "Top right"),
    ("top", "En haut au centre", "Top centre"),
    ("top-left", "En haut à gauche", "Top left"),
    ("bottom-left", "En bas à gauche", "Bottom left"),
    ("bottom", "En bas au centre", "Bottom centre"),
    ("bottom-right", "En bas à droite", "Bottom right"),
];
const EDGE: f32 = 40.0; // from the sides of the screen to what stands in a corner
const NEAREST: f32 = 8.0; // the player can move it this near

/// Where something is on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    /// Its rank in CORNERS.
    Corner(usize),
    /// Where the player moved it, in thousandths of the free room: 0 is the left or the top, 1000 the right or the foot.
    Free(u32, u32),
}

impl Spot {
    /// The top left of a box of this size, on a screen 1080 units high. All of it is on the screen when it can be.
    pub fn place(self, (w, h): (f32, f32), wide: f32) -> (f32, f32) {
        let (x, y) = match self {
            Spot::Corner(at) => (
                match at { 2 | 3 => EDGE, 1 | 4 => (wide - w) / 2.0, _ => wide - w - EDGE },
                if at < 3 { EDGE } else { 1080.0 - h - EDGE },
            ),
            Spot::Free(x, y) => {
                let along = |part: u32, room: f32| NEAREST + part as f32 / 1000.0 * (room - 2.0 * NEAREST).max(0.0);
                (along(x, wide - w), along(y, 1080.0 - h))
            }
        };
        (x.min(wide - w - NEAREST).max(0.0), y.min(1080.0 - h - NEAREST).max(0.0))
    }

    /// The same box, moved by that much.
    pub fn moved(self, by: (f32, f32), size: (f32, f32), wide: f32) -> Self {
        let at = self.place(size, wide);
        let part = |at: f32, room: f32| ((at - NEAREST) / (room - 2.0 * NEAREST).max(1.0) * 1000.0).round().clamp(0.0, 1000.0) as u32;
        Spot::Free(part(at.0 + by.0, wide - size.0), part(at.1 + by.1, 1080.0 - size.1))
    }

    fn parse(text: &str) -> Option<Self> {
        if let Some(at) = CORNERS.iter().position(|c| c.0 == text) {
            return Some(Spot::Corner(at));
        }
        let (x, y) = text.split_once(',')?;
        let part = |v: &str| v.trim().parse().ok().filter(|v| *v <= 1000);
        Some(Spot::Free(part(x)?, part(y)?))
    }

    fn text(self) -> String {
        match self {
            Spot::Corner(at) => CORNERS[at].0.into(),
            Spot::Free(x, y) => format!("{x},{y}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub notifications: bool,
    /// None: the language of the computer.
    pub french: Option<bool>,
    /// The key of the menu, a virtual-key code: F1 to F24, a letter or a digit.
    pub key: u32,
    /// Off, the maps have no marker, and what follows is kept for later.
    pub markers: bool,
    /// The items with markers on the map of the pause menu, one bit each, in the order of ITEMS.
    pub on_menu: u32,
    /// The items with markers on the minimap.
    pub on_minimap: u32,
    pub around: usize,
    pub within: u32,
    /// Its rank in TIMES.
    pub toast_time: usize,
    pub toast_spot: Spot,
    pub toast_size: u32,
    pub menu_spot: Spot,
    pub menu_size: u32,
    pub menu_opacity: u32,
    pub motion: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            notifications: true,
            french: None,
            key: F1 + 7,
            markers: false,
            on_menu: 0,
            on_minimap: 0,
            around: 50,
            within: 0,
            toast_time: 1,
            toast_spot: Spot::Corner(0),
            toast_size: 100,
            menu_spot: Spot::Corner(0),
            menu_size: 100,
            menu_opacity: 100,
            motion: true,
        }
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

/// The items of a kind, one bit each.
pub fn items_of(kind: usize) -> u32 {
    ITEMS.iter().enumerate().filter(|(_, t)| t.kind == kind).fold(0, |bits, (i, _)| bits | 1 << i)
}

/// `all`, `none`, or names with commas: of a kind, for all its items, or of an item.
fn items(names: &str) -> u32 {
    if names == "all" {
        return ALL_ITEMS;
    }
    names.split(',').map(str::trim).fold(0, |bits, name| {
        let kind = KINDS.iter().position(|k| k.id == name).map_or(0, items_of);
        let item = ITEMS.iter().position(|t| t.id == name).map_or(0, |i| 1 << i);
        bits | kind | item
    })
}

fn names(items: u32) -> String {
    if items & ALL_ITEMS == 0 {
        return "none".into();
    }
    if items & ALL_ITEMS == ALL_ITEMS {
        return "all".into();
    }
    let mut out = Vec::new();
    for (k, kind) in KINDS.iter().enumerate() {
        let all = items_of(k);
        if items & all == all {
            out.push(kind.id);
        } else {
            out.extend(ITEMS.iter().enumerate().filter(|(i, t)| t.kind == k && items >> i & 1 == 1).map(|(_, t)| t.id));
        }
    }
    out.join(",")
}

fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

fn is_on(value: &str) -> bool {
    !matches!(value, "off" | "0" | "false")
}

/// The number written there, when it is one of those the menu has.
fn one_of<T: Copy + PartialEq + std::str::FromStr>(value: &str, all: &[T], or: T) -> T {
    value.parse().ok().filter(|v| all.contains(v)).unwrap_or(or)
}

impl Settings {
    pub fn parse(text: &str) -> Self {
        let mut out = Settings::default();
        let mut markers = None;
        for (name, value) in text.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('=')) {
            let value = value.trim();
            match name.trim() {
                "notifications" => out.notifications = is_on(value),
                "language" => out.french = match value { "fr" => Some(true), "en" => Some(false), _ => None },
                "menu_key" => out.key = key_code(value).unwrap_or(out.key),
                // Before 1.2.0. F11 was what the mod wrote by itself, not a choice
                "key" if value != "F11" => out.key = key_code(value).unwrap_or(out.key),
                "markers" => markers = Some(is_on(value)),
                "menu_map" => out.on_menu = items(value),
                "minimap" => out.on_minimap = items(value),
                "minimap_around" => out.around = one_of(value, &AROUND, out.around),
                "minimap_within" => out.within = one_of(value, &WITHIN, out.within),
                "notification_time" => out.toast_time = TIMES.iter().position(|t| t.0 == value).unwrap_or(out.toast_time),
                "notification_position" => out.toast_spot = Spot::parse(value).unwrap_or(out.toast_spot),
                "notification_size" => out.toast_size = one_of(value, &SIZES, out.toast_size),
                "menu_position" => out.menu_spot = Spot::parse(value).unwrap_or(out.menu_spot),
                "menu_size" => out.menu_size = one_of(value, &SIZES, out.menu_size),
                "menu_opacity" => out.menu_opacity = one_of(value, &OPACITIES, out.menu_opacity),
                "animations" => out.motion = is_on(value),
                _ => {}
            }
        }
        // Before 1.4.0 there was no switch for all of them: the player who had markers still has them
        out.markers = markers.unwrap_or(out.on_menu | out.on_minimap != 0);
        out
    }

    pub fn text(&self) -> String {
        let lines = [
            "# Leonida Link".to_owned(),
            "# menu_key: F1 to F24, a letter or a digit. It opens the menu in the game.".to_owned(),
            format!("menu_key = {}", key_name(self.key)),
            format!("notifications = {}", on_off(self.notifications)),
            format!("language = {}", match self.french { Some(true) => "fr", Some(false) => "en", None => "auto" }),
            "# The menu of the game has all that follows".to_owned(),
            format!("markers = {}", on_off(self.markers)),
            format!("menu_map = {}", names(self.on_menu)),
            format!("minimap = {}", names(self.on_minimap)),
            format!("minimap_around = {}", self.around),
            format!("minimap_within = {}", self.within),
            format!("notification_time = {}", TIMES[self.toast_time].0),
            format!("notification_position = {}", self.toast_spot.text()),
            format!("notification_size = {}", self.toast_size),
            format!("menu_position = {}", self.menu_spot.text()),
            format!("menu_size = {}", self.menu_size),
            format!("menu_opacity = {}", self.menu_opacity),
            format!("animations = {}", on_off(self.motion)),
        ];
        lines.iter().fold(String::new(), |text, line| text + line + "\r\n")
    }

    /// What the maps of the game show.
    pub fn maps(&self) -> Maps {
        let on = |items| if self.markers { items } else { 0 };
        Maps { menu: on(self.on_menu), mini: on(self.on_minimap), around: self.around, within: self.within as f32 }
    }

    pub fn toast_shown(&self) -> Duration {
        Duration::from_millis(TIMES[self.toast_time].3)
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

/// The words of the notification, in the game. 0: the one the menu shows as an example.
pub fn updated_words(found: u32, french: bool) -> (&'static str, String) {
    match (french, found) {
        (true, 0) => ("Leonida Tracker mis à jour", "Exemple de notification".into()),
        (true, 1) => ("Leonida Tracker mis à jour", "1 nouvel objet trouvé".into()),
        (true, n) => ("Leonida Tracker mis à jour", format!("{n} nouveaux objets trouvés")),
        (false, 0) => ("Leonida Tracker updated", "Example of a notification".into()),
        (false, 1) => ("Leonida Tracker updated", "1 new item found".into()),
        (false, n) => ("Leonida Tracker updated", format!("{n} new items found")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_comes_back_as_it_was_written() {
        let all = Settings {
            french: Some(false), markers: true, on_menu: ALL_ITEMS, on_minimap: 0b101, around: 250, within: 500, toast_time: 2, toast_spot: Spot::Corner(4),
            toast_size: 70, menu_spot: Spot::Free(0, 1000), menu_size: 130, menu_opacity: 60, motion: false, ..Default::default()
        };
        for s in [Settings::default(), Settings { notifications: false, french: Some(true), key: 'L' as u32, on_menu: 1, ..Default::default() }, all] {
            assert_eq!(Settings::parse(&s.text()), s);
        }
        let bad = "key = \nnotifications\nlanguage = es\nkey = F99\nmenu_map = maybe\nminimap = none\nminimap_around = 7\nminimap_within = -1\nnotification_time = 9\n\
            menu_position = 5\nnotification_position = 1,1001\nmenu_size = 1000\nmenu_opacity = 0\nnotification_size = big";
        assert_eq!(Settings::parse(bad), Settings::default());
        assert_eq!(key_name(Settings::default().key), "F8");
        assert_eq!(key_name(Settings::parse("key = F11\r\nnotifications = on").key), "F8", "the key 1.1.0 wrote by itself");
        assert_eq!(key_name(Settings::parse("key = F6").key), "F6");
        assert_eq!(key_name(Settings::parse("menu_key = F11").key), "F11");
    }

    #[test]
    fn the_file_of_1_3_0() {
        let file = "# Leonida Link\r\n# menu_key: F1 to F24, a letter or a digit. It opens the menu in the game.\r\nmenu_key = F6\r\nnotifications = off\r\nlanguage = fr\r\n# markers on the maps of the game: all, none, or kinds with commas. minimap_around is 0, 25, 50, 100 or 250\r\n";
        let s = Settings::parse(&format!("{file}menu_map = all\r\nminimap = books,labs\r\nminimap_around = 100\r\n"));
        let expected = Settings { key: F1 + 5, notifications: false, french: Some(true), markers: true, on_menu: ALL_ITEMS, on_minimap: items_of(1) | items_of(9), around: 100, ..Default::default() };
        assert_eq!(s, expected);
        assert_eq!(names(s.on_minimap), "books,labs");
        assert!(!Settings::parse(&format!("{file}menu_map = none\r\nminimap = none\r\nminimap_around = 50\r\n")).markers);
    }

    #[test]
    fn items_and_kinds_have_their_names() {
        for i in 0..ITEMS.len() {
            assert_eq!(items(&names(1 << i)), 1 << i, "{}", ITEMS[i].id);
        }
        assert_eq!(names(items("cards, bridges,watches")), "cards,watches,bridges");
        assert_eq!((0..KINDS.len()).fold(0, |bits, k| bits | items_of(k)), ALL_ITEMS);
    }

    #[test]
    fn all_of_it_stays_on_the_screen() {
        for wide in [1350.0, 1440.0, 1920.0, 3840.0] {
            for size in [(280.0, 60.0), (660.0, 400.0), (860.0, 1030.0)] {
                let spots = (0..CORNERS.len()).map(Spot::Corner).chain([Spot::Free(0, 0), Spot::Free(1000, 1000), Spot::Free(500, 3)]);
                for spot in spots {
                    for by in [(0.0, 0.0), (20.0, 0.0), (-9000.0, 9000.0)] {
                        let (x, y) = spot.moved(by, size, wide).place(size, wide);
                        assert!(x >= 0.0 && y >= 0.0 && x + size.0 <= wide && y + size.1 <= 1080.0, "{spot:?} {size:?} {wide}");
                    }
                    let (a, b) = (spot.place(size, wide), spot.moved((0.0, 0.0), size, wide).place(size, wide));
                    assert!((a.0 - b.0).abs() < 2.0 && (a.1 - b.1).abs() < 2.0, "it starts from where it is: {spot:?}");
                }
            }
        }
        assert_eq!(Spot::Corner(0).place((400.0, 84.0), 1920.0), (1480.0, 40.0));
    }
}
