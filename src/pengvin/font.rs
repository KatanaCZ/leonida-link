//! The letters of the menu under PengVIn: its own font has no accents, and shows them as question marks. They are those of
//! the site (Archivo, SIL Open Font License 1.1), as polygons made by tools/link_font.py of the tracker.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::raster::Picture;

const FILE: &[u8] = include_bytes!("../../assets/text.bin");
/// The file counts in thousandths of the size of the text.
const UNITS: f32 = 1000.0;
/// From the top of a line, where the menu counts from, to the line the letters stand on: a part of the size. As Segoe UI has it.
const BASE: f32 = 1.079;
/// From there down to the lowest letters.
const DEPTH: f32 = 0.3;

/// Clear pixels on each side of the text: a letter can go a little past its own width.
pub const MARGIN: f32 = 1.0;

type Point = (f32, f32);
struct Letter {
    advance: f32,
    outlines: Vec<Vec<Point>>,
}
type Font = HashMap<char, Letter>;

fn read() -> Option<Vec<Font>> {
    let mut at = 0;
    let mut bytes = |n: usize| {
        let part = FILE.get(at..at + n);
        at += n;
        part
    };
    let mut fonts = Vec::new();
    while let Some(count) = bytes(2) {
        let mut font = Font::new();
        for _ in 0..u16::from_le_bytes([count[0], count[1]]) {
            let head = bytes(5)?;
            let mut outlines = Vec::new();
            for _ in 0..head[4] {
                let points = bytes(2)?;
                let points = bytes(4 * u16::from_le_bytes([points[0], points[1]]) as usize)?;
                outlines.push(points.chunks(4).map(|p| (i16::from_le_bytes([p[0], p[1]]) as f32 / UNITS, i16::from_le_bytes([p[2], p[3]]) as f32 / UNITS)).collect());
            }
            let letter = Letter { advance: u16::from_le_bytes([head[2], head[3]]) as f32 / UNITS, outlines };
            font.insert(char::from_u32(u16::from_le_bytes([head[0], head[1]]) as u32)?, letter);
        }
        fonts.push(font);
    }
    Some(fonts)
}

/// `font`: 0 for the text, any other for the titles.
fn font(font: i32) -> Option<&'static Font> {
    static FONTS: OnceLock<Vec<Font>> = OnceLock::new();
    FONTS.get_or_init(|| read().unwrap_or_default()).get((font != 0) as usize)
}

/// The text in white, `size` pixels high, from the top of its line. None when there is nothing to see in it.
pub fn write(text: &str, size: f32, of: i32) -> Option<Picture> {
    let font = font(of)?;
    let letters: Vec<&Letter> = text.chars().filter_map(|c| font.get(&c).or_else(|| font.get(&'?'))).collect();
    let width = (letters.iter().map(|l| l.advance).sum::<f32>() * size).ceil() as usize + 2 * MARGIN as usize;
    let height = ((BASE + DEPTH) * size).ceil() as usize + 1;
    if letters.iter().all(|l| l.outlines.is_empty()) || width > 8192 || height > 1024 {
        return None;
    }
    let base = (BASE * size).round();
    let mut ink = Ink { width, height, change: vec![0.0; width * height + 1] };
    let mut x = MARGIN;
    for letter in letters {
        for outline in &letter.outlines {
            let place = |p: &Point| (x + p.0 * size, base - p.1 * size);
            for (i, from) in outline.iter().enumerate() {
                ink.line(place(from), place(&outline[(i + 1) % outline.len()]));
            }
        }
        x += letter.advance * size;
    }
    Some(Picture { width, height, pixels: ink.pixels() })
}

/// What each pixel has more, or less, than the one on its left of the inside of the outlines.
struct Ink {
    width: usize,
    height: usize,
    change: Vec<f32>,
}

impl Ink {
    /// One side of an outline. On each row it crosses, what is on its right is inside, by the part of the row it covers.
    fn line(&mut self, a: Point, b: Point) {
        if a.1 == b.1 {
            return;
        }
        let (way, top, foot) = if a.1 < b.1 { (1.0, a, b) } else { (-1.0, b, a) };
        let slope = (foot.0 - top.0) / (foot.1 - top.1);
        let edge = (self.width - 1) as f32;
        for row in top.1.max(0.0) as usize..(foot.1.ceil().max(0.0) as usize).min(self.height) {
            let (from, to) = (top.1.max(row as f32), foot.1.min(row as f32 + 1.0));
            let part = (to - from) * way;
            let at = |y: f32| (top.0 + (y - top.1) * slope).clamp(0.0, edge);
            let (x0, x1) = (at(from).min(at(to)), at(from).max(at(to)));
            // The share of `part` that is on the right of the side, up to the end of each pixel it goes through
            let covered = |end: f32| {
                let inside = (end - x0).max(0.0);
                if end >= x1 { end - (x0 + x1) / 2.0 } else { inside * inside / (2.0 * (x1 - x0)) }
            };
            let first = x0 as usize;
            let (mut total, mut had) = (0.0, 0.0);
            for column in first..=(x1 as usize + 1).min(self.width - 1) {
                let here = covered((column + 1) as f32) - total;
                total += here;
                self.change[row * self.width + column] += (here - had) * part;
                had = here;
            }
        }
    }

    fn pixels(&self) -> Vec<u32> {
        let mut out = Vec::with_capacity(self.width * self.height);
        for row in self.change.chunks(self.width).take(self.height) {
            let mut inside = 0.0f32;
            for change in row {
                inside += change;
                out.push((inside.abs().min(1.0) * 255.0 + 0.5) as u32 * 0x0101_0101);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_covers_what_it_covers() {
        let mut ink = Ink { width: 5, height: 3, change: vec![0.0; 16] };
        let square = [(1.5, 0.5), (3.0, 0.5), (3.0, 2.0), (1.5, 2.0)];
        (0..4).for_each(|i| ink.line(square[i], square[(i + 1) % 4]));
        let alpha: Vec<u32> = ink.pixels().iter().map(|p| p >> 24).collect();
        assert_eq!(alpha, [0, 64, 128, 0, 0, 0, 128, 255, 0, 0, 0, 0, 0, 0, 0]);
        // Half of a pixel, cut by its diagonal
        let mut ink = Ink { width: 3, height: 1, change: vec![0.0; 4] };
        let half = [(0.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        (0..3).for_each(|i| ink.line(half[i], half[(i + 1) % 3]));
        assert_eq!(ink.pixels()[0] >> 24, 128);
        assert_eq!(ink.pixels()[1], 0);
    }

    #[test]
    fn the_words_of_the_menu() {
        for of in [0, 3] {
            let font = font(of).unwrap();
            for source in [include_str!("../ingame.rs"), include_str!("../places.rs"), include_str!("../settings.rs"), include_str!("../pengvin.rs")] {
                for c in source.chars().filter(|c| !c.is_control()) {
                    assert!(font.contains_key(&c), "no {c:?}");
                }
            }
            let ink = |text: &str| write(text, 40.0, of).unwrap().pixels.iter().map(|p| (p >> 24) as f32 / 255.0).sum::<f32>();
            assert!(ink("é") > ink("e") + 10.0);
            assert!(ink("I") > 80.0 && ink("M") < 1200.0);
            assert!(write("  ", 40.0, of).is_none());
        }
    }
}
