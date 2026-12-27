//! What the player still has to find or do, as the page of Leonida Tracker sends it, for the markers on the map of the
//! game. Missions and random encounters are never in it.
//!
//! The text: `leonida-places 1`, then one line for each of ITEMS, `cards -123.4,567.8 12,-3.5`, in metres of the game's map.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

pub const FILE: &str = "leonida-places.txt";
const FIRST_LINE: &str = "leonida-places 1";
const MAX_PLACES: usize = 6000;
const EDGE: f32 = 30_000.0;

/// A line of the menu.
pub struct Kind {
    /// leonida-link.ini uses this name.
    pub id: &'static str,
    pub fr: &'static str,
    pub en: &'static str,
}

/// What a marker stands for: a kind of the page, with the icon the page shows for it.
pub struct Item {
    /// The page uses this name.
    pub id: &'static str,
    /// Its rank in KINDS.
    pub kind: usize,
    pub fr: &'static str,
    pub en: &'static str,
    /// An icon of the game, as a hash.
    pub icon: u32,
    /// A colour of ViceHook, as a hash: the nearest to the page's. ViceHook shows it since 0.17.0.
    pub colour: u32,
}

const RED: u32 = 0x4A03_AC42;
const GREEN: u32 = 0x0493_C56C;
const LIGHT_BLUE: u32 = 0xBAA4_FFB4;
const YELLOW: u32 = 0x020E_AFA0;
const GOLD: u32 = 0x1AD0_5544;
const ORANGE: u32 = 0x5496_DDC0;
const PURPLE: u32 = 0x3B24_9995;
const PINK: u32 = 0x550E_9B04;
const WHITE: u32 = 0x3E77_2F40;

const fn kind(id: &'static str, fr: &'static str, en: &'static str) -> Kind {
    Kind { id, fr, en }
}

pub const KINDS: [Kind; 11] = [
    kind("cards", "Cartes à collectionner", "Collectible cards"),
    kind("books", "Magazines et livres", "Magazines and books"),
    kind("treasures", "Montres et trésors", "Watches and treasures"),
    kind("meteorites", "Météorites", "Meteorites"),
    kind("flamingos", "Flamants à cocaïne", "Cocaine flamingos"),
    kind("scans", "Street art et WAiNK", "Street art and WAiNK"),
    kind("vehicles", "Véhicules à trouver", "Vehicles to find"),
    kind("stunts", "Cascades", "Stunts"),
    kind("flights", "Vols et base jumps", "Flights and base jumps"),
    kind("labs", "Labos de litière", "Kitty Litter labs"),
    kind("activities", "Activités", "Activities"),
];

const fn item(id: &'static str, of: &str, fr: &'static str, en: &'static str, icon: u32, colour: u32) -> Item {
    let mut kind = 0;
    while !same(KINDS[kind].id, of) {
        kind += 1; // a kind that is not there does not compile
    }
    Item { id, kind, fr, en, icon, colour }
}

const fn same(a: &str, b: &str) -> bool {
    let (a, b, mut i) = (a.as_bytes(), b.as_bytes(), 0);
    while i < a.len() && i < b.len() && a[i] == b[i] {
        i += 1;
    }
    i == a.len() && i == b.len()
}

// Icons of the game whose names are not known, only their hashes. Names and hashes: the list of icons of XEL (xel-framework)
const PISTON: u32 = 0x64AA_5AFB;
const NOTE: u32 = 0xAB9A_3691;
const DIVING: u32 = 0xF0FE_EE5C;
const METEORITE: u32 = 0x4A9B_C367;
const STREET_ART: u32 = 0x8661_7F2C;
const RAMP: u32 = 0xE026_9791;
const BRIDGE: u32 = 0x0EA4_4FED;
const HOOP: u32 = 0xADFD_162A;

/// The game has no flamingo: they are the parcel they hide.
pub const ITEMS: [Item; 31] = [
    item("cards", "cards", "Cartes à collectionner", "Collectible cards", joaat("blip_ambient_collectible_card"), LIGHT_BLUE),
    item("tattoo-magazines", "books", "Magazines style et tatouage", "Style and tattoo magazines", joaat("blip_ambient_store_tattoo"), PINK),
    item("magazines", "books", "Magazines, livres et BD", "Magazines, books and comics", joaat("blip_ambient_collectible_magazine"), PURPLE),
    item("library-books", "books", "Livres de bibliothèque", "Library books", joaat("blip_ambient_collectible_magazine"), GREEN),
    item("playlists", "books", "Flyers et affiches Playlist", "Playlist flyers and posters", NOTE, GREEN),
    item("watches", "treasures", "Montres de luxe", "Luxury watches", joaat("blip_ambient_watch"), YELLOW),
    item("kenton", "treasures", "Trésors de Kenton", "Kenton’s treasures", joaat("blip_ambient_treasure_chest"), GOLD),
    item("doubloons", "treasures", "Doublons d’or", "Gold doubloons", joaat("blip_ambient_treasure_chest"), YELLOW),
    item("sea-treasures", "treasures", "Trésors marins", "Sea treasures", DIVING, LIGHT_BLUE),
    item("shipwrecks", "treasures", "Épaves", "Shipwrecks", joaat("blip_boat"), LIGHT_BLUE),
    item("meteorites", "meteorites", "Météorites", "Meteorites", METEORITE, ORANGE),
    item("flamingos", "flamingos", "Flamants à cocaïne", "Cocaine flamingos", joaat("blip_ambient_drugs_package"), PINK),
    item("street-art", "scans", "Street art d’Ahol", "Ahol street art", STREET_ART, PINK),
    item("waink", "scans", "Cibles WAiNK", "WAiNK targets", joaat("blip_ambient_photo"), PURPLE),
    item("wyman", "vehicles", "Épaves de Wyman", "Wyman’s wrecks", PISTON, WHITE),
    item("requested-vehicles", "vehicles", "Véhicules pour Moses et Randy", "Vehicles for Moses and Randy", joaat("blip_car"), ORANGE),
    item("stunt-jumps", "stunts", "Sauts de cascade", "Stunt jumps", RAMP, YELLOW),
    item("bridges", "stunts", "Passages sous les ponts", "Under the bridge", BRIDGE, LIGHT_BLUE),
    item("audacity", "stunts", "Cascades AudaCity", "AudaCity stunts", RAMP, PINK),
    item("stunt-series", "stunts", "Cascades en série", "Stunt series", RAMP, GOLD),
    item("time-trials", "stunts", "Contre-la-montre", "Time trials", joaat("blip_clock"), LIGHT_BLUE),
    item("base-jumps", "flights", "Base jumps", "Base jumps", joaat("blip_ambient_activity_base_jump"), PINK),
    item("knife-flights", "flights", "Vols en lame de couteau", "Knife flights", joaat("blip_ambient_activity_knife_flight"), LIGHT_BLUE),
    item("drone-races", "flights", "Courses de drones", "Drone races", joaat("blip_ambient_activity_racing_drone"), PURPLE),
    item("labs", "labs", "Labos de litière", "Kitty Litter labs", joaat("blip_location_drugs"), GREEN),
    item("hoops", "activities", "Paniers de basket", "Basketball hoops", HOOP, ORANGE),
    item("races", "activities", "Courses", "Races", joaat("blip_ambient_activity_racing_street"), RED),
    item("shooting", "activities", "Stands de tir", "Shooting stands", joaat("blip_ambient_activity_shooting_range"), WHITE),
    item("pool", "activities", "Tables de billard", "Pool tables", joaat("blip_ambient_activity_pool"), GREEN),
    item("mini-golf", "activities", "Mini-golfs", "Mini golf", joaat("blip_ambient_activity_golf"), GREEN),
    item("meditation", "activities", "Lieux de méditation", "Meditation spots", joaat("blip_ambient_meditation"), PURPLE),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// Its rank in ITEMS.
    pub item: u8,
    pub x: f32,
    pub y: f32,
}

impl Place {
    pub fn key(&self) -> (u8, u32, u32) {
        (self.item, self.x.to_bits(), self.y.to_bits())
    }
}

/// None when the text is not one of the page's. An item this mod does not know is left out: the page may be newer.
pub fn parse(text: &str) -> Option<Vec<Place>> {
    let mut lines = text.lines();
    if lines.next()?.trim_end() != FIRST_LINE {
        return None;
    }
    let mut out = Vec::new();
    for line in lines {
        let mut words = line.split_ascii_whitespace();
        let Some(id) = words.next() else { continue };
        let item = ITEMS.iter().position(|i| i.id == id);
        for word in words {
            let (x, y) = word.split_once(',')?;
            let (x, y): (f32, f32) = (x.parse().ok()?, y.parse().ok()?);
            if !(x.abs() < EDGE && y.abs() < EDGE) || out.len() >= MAX_PLACES {
                return None;
            }
            if let Some(item) = item {
                out.push(Place { item: item as u8, x, y });
            }
        }
    }
    Some(out)
}

/// The list of the last time, so the markers are there before the page is opened.
pub fn read(folder: &Path) -> Vec<Place> {
    std::fs::read_to_string(folder.join(FILE)).ok().and_then(|t| parse(&t)).unwrap_or_default()
}

pub fn write(folder: &Path, text: &str) -> std::io::Result<()> {
    std::fs::write(folder.join(FILE), text)
}

/// The items on each map of the game, one bit each in the order of ITEMS.
#[derive(Clone, Copy, PartialEq)]
pub struct Maps {
    /// The map of the pause menu shows every place left, grouped where the game has no room for all.
    pub menu: u32,
    /// The minimap shows the nearest ones, `around` at most.
    pub mini: u32,
    pub around: usize,
    /// No farther than this from the player, in metres. 0: anywhere.
    pub within: f32,
}

/// A marker to put on the maps of the game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub place: Place,
    /// Not on the minimap. A marker of the minimap is on both maps: the game has no other way.
    pub menu_only: bool,
    /// It stands for several places of its item around it.
    pub several: bool,
}

/// The sides of the squares that group the places far from the player, in metres: the smallest whose groups fit is used.
const SMALLEST: f32 = 30.0;
const LARGEST: f32 = 8000.0;
/// The map of the menu follows the player in steps, so its groups do not change at every street.
const STEP: f32 = 250.0;

/// The markers to put, `room` at most: the nearest places on the minimap, then every place on the map of the menu. When
/// there is no room for one marker each, the places far from the player are grouped, so no part of the map stays empty.
/// Two items of a kind at the same place count once.
pub fn choose(places: &[Place], maps: &Maps, at: (f32, f32), room: usize) -> Vec<Mark> {
    let mark = |menu_only| move |place| Mark { place, menu_only, several: false };
    let mut out: Vec<Mark> = nearest(places, maps.mini, at).into_iter().take_while(|p| maps.within == 0.0 || far(p.x - at.0, p.y - at.1) <= maps.within).take(maps.around.min(room)).map(mark(false)).collect();
    let near: HashSet<_> = out.iter().map(|m| m.place.key()).collect();
    let room = room - out.len();

    let step = |v: f32| (v / STEP).round() * STEP;
    let all = nearest(places, maps.menu, (step(at.0), step(at.1)));
    if all.iter().filter(|p| !near.contains(&p.key())).count() <= room {
        out.extend(all.into_iter().filter(|p| !near.contains(&p.key())).map(mark(true)));
        return out;
    }
    let before = out.len();
    let (close, far) = all.split_at((room / 3).min(all.len()));
    out.extend(close.iter().filter(|p| !near.contains(&p.key())).copied().map(mark(true)));
    let room = room - (out.len() - before);
    let groups = std::iter::successors(Some(SMALLEST), |side| Some(side * 1.2)).take_while(|side| *side < LARGEST).map(|side| group(far, side)).find(|g| g.len() <= room);
    out.extend(groups.unwrap_or_else(|| group(far, LARGEST).into_iter().take(room).collect()));
    out
}

fn nearest(places: &[Place], items: u32, (x, y): (f32, f32)) -> Vec<Place> {
    let far = |p: &Place| (p.x - x).powi(2) + (p.y - y).powi(2);
    let mut out: Vec<Place> = places.iter().filter(|p| items >> p.item & 1 == 1).copied().collect();
    out.sort_by(|a, b| far(a).total_cmp(&far(b)).then(a.item.cmp(&b.item)).then(a.x.total_cmp(&b.x)).then(a.y.total_cmp(&b.y)));
    out.dedup();
    out
}

/// One marker for the places of an item in the same square, on the one nearest to their middle.
fn group(places: &[Place], side: f32) -> Vec<Mark> {
    let mut squares: BTreeMap<(u8, i32, i32), Vec<Place>> = BTreeMap::new();
    for p in places {
        squares.entry((p.item, (p.x / side).floor() as i32, (p.y / side).floor() as i32)).or_default().push(*p);
    }
    let one = |g: Vec<Place>| {
        let n = g.len() as f32;
        let (x, y) = (g.iter().map(|p| p.x).sum::<f32>() / n, g.iter().map(|p| p.y).sum::<f32>() / n);
        let off = |p: &Place| far(p.x - x, p.y - y);
        let place = g.iter().copied().min_by(|a, b| off(a).total_cmp(&off(b)))?;
        Some(Mark { place, menu_only: true, several: g.len() > 1 })
    };
    squares.into_values().filter_map(one).collect()
}

/// How far that is. Not `hypot`: a Linux with a C library older than 2.35 would not load the mod.
pub fn far(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

/// The hash the game gives to a name.
pub const fn joaat(name: &str) -> u32 {
    let (bytes, mut hash, mut i) = (name.as_bytes(), 0u32, 0);
    while i < bytes.len() {
        hash = hash.wrapping_add(bytes[i].to_ascii_lowercase() as u32);
        hash = hash.wrapping_add(hash << 10);
        hash ^= hash >> 6;
        i += 1;
    }
    hash = hash.wrapping_add(hash << 3);
    hash ^= hash >> 11;
    hash.wrapping_add(hash << 15)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_of_the_page() {
        let places = parse("leonida-places 1\ncards 1.5,-2 3,4\nfuture 9,9\n\nlabs -7000.1,8000\n").unwrap();
        assert_eq!(places, [Place { item: 0, x: 1.5, y: -2.0 }, Place { item: 0, x: 3.0, y: 4.0 }, Place { item: 24, x: -7000.1, y: 8000.0 }]);
        assert_eq!(parse("leonida-places 1\n"), Some(vec![]));
        for bad in ["", "cards 1,2", "leonida-places 2\ncards 1,2", "leonida-places 1\ncards 1", "leonida-places 1\ncards NaN,2", "leonida-places 1\ncards 1,inf", "leonida-places 1\ncards 1,99999"] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        assert_eq!(parse(&format!("leonida-places 1\ncards{}", " 1,2".repeat(MAX_PLACES + 1))), None);
    }

    #[test]
    fn every_place_on_the_menu_and_the_nearest_on_the_minimap() {
        let places = parse("leonida-places 1\ncards 100,0 10,0 -10,0 10,0\nmagazines 1,0\nlabs 50,0").unwrap();
        let (cards, books, all) = (0b1, 0b100, (1 << ITEMS.len()) - 1);
        let xs = |menu, mini, around| choose(&places, &Maps { menu, mini, around, within: 0.0 }, (0.0, 0.0), 99).iter().map(|m| (m.place.x, m.menu_only)).collect::<Vec<_>>();
        assert_eq!(xs(all, all, 2), [(1.0, false), (-10.0, false), (10.0, true), (50.0, true), (100.0, true)]);
        assert_eq!(xs(cards, books, 9), [(1.0, false), (-10.0, true), (10.0, true), (100.0, true)]);
        assert_eq!(xs(0, cards, 2), [(-10.0, false), (10.0, false)]);
        assert_eq!(xs(books, 0, 9), [(1.0, true)]);
        assert_eq!(xs(0, 0, 9), []);
        let near = choose(&places, &Maps { menu: cards, mini: all, around: 9, within: 50.0 }, (0.0, 0.0), 99);
        assert_eq!(near.iter().map(|m| (m.place.x, m.menu_only)).collect::<Vec<_>>(), [(1.0, false), (-10.0, false), (10.0, false), (50.0, false), (100.0, true)]);
    }

    #[test]
    fn with_little_room_the_whole_map_still_has_markers() {
        // 2,500 cards and 2,500 books all over a map of 10 km
        let line = |id: &str, d: i32| format!("{id}{}\n", (0..2500).map(|i| format!(" {},{}", i % 50 * 200 - 5000 + d, i / 50 * 200 - 5000)).collect::<String>());
        let places = parse(&format!("leonida-places 1\n{}{}", line("cards", 0), line("magazines", 9))).unwrap();
        let maps = Maps { menu: 0b101, mini: 0b101, around: 25, within: 0.0 };
        for room in [0, 1, 20, 100, 300, 1000, 4999] {
            let marks = choose(&places, &maps, (0.0, 0.0), room);
            assert!(marks.len() <= room, "{} for {room}", marks.len());
            assert_eq!(marks.iter().filter(|m| !m.menu_only).count(), room.min(25));
            let spots: HashSet<_> = marks.iter().map(|m| m.place.key()).collect();
            assert_eq!(spots.len(), marks.len(), "no place has two markers");
            if room >= 100 {
                for (x, y) in [(-1, -1), (-1, 1), (1, -1), (1, 1)] {
                    let far = |m: &&Mark| m.place.x * x as f32 > 1500.0 && m.place.y * y as f32 > 1500.0;
                    assert!(marks.iter().any(|m| far(&m)), "nothing in the corner {x} {y} with room for {room}");
                }
            }
        }
        assert!(choose(&places, &maps, (0.0, 0.0), 5000).iter().all(|m| !m.several));
        // A few steps change the markers of the minimap, not the groups
        let far = |x| choose(&places, &maps, (x, 0.0), 300).into_iter().filter(|m| m.several).collect::<Vec<_>>();
        assert_eq!(far(0.0), far(60.0));
    }

    #[test]
    fn names() {
        assert_eq!(joaat("BLIP_STYLE_FRIENDLY"), 0xFAAB_68A9); // from ViceHook's header
        assert_eq!(joaat("blip_location_bank"), 0x8A71_66BC);
        for (i, k) in KINDS.iter().enumerate() {
            assert!(KINDS[..i].iter().all(|o| o.id != k.id) && ITEMS.iter().any(|t| t.kind == i));
        }
        for (i, t) in ITEMS.iter().enumerate() {
            assert!(ITEMS[..i].iter().all(|o| o.id != t.id && (o.icon, o.colour) != (t.icon, t.colour)), "{}", t.id);
        }
    }
}
