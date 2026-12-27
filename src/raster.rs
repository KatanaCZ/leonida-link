//! The pictures of the in-game menu, drawn in memory in the colours of Leonida Tracker: premultiplied BGRA, as ViceHook
//! wants them (0xAARRGGBB). `rgba` gives them as PengVIn wants them.

use crate::places::far;

pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u32>,
}

impl Picture {
    /// Red, green, blue, then alpha, a byte each, not premultiplied.
    #[cfg(any(test, target_os = "linux"))]
    pub fn rgba(&self) -> Vec<u8> {
        self.pixels
            .iter()
            .flat_map(|p| {
                let a = p >> 24;
                let plain = |c: u32| ((c & 255) * 255 + a / 2).checked_div(a).unwrap_or(0).min(255) as u8;
                [plain(p >> 16), plain(p >> 8), plain(*p), a as u8]
            })
            .collect()
    }
}

type Colour = [f32; 3];
const DUSK: Colour = [29.0, 19.0, 56.0];
const NIGHT: Colour = [18.0, 10.0, 38.0];
const SKY: [(f32, Colour); 3] = [(0.0, [58.0, 26.0, 107.0]), (0.55, [177.0, 63.0, 143.0]), (1.0, [255.0, 127.0, 107.0])];
const LIGHT: [(f32, Colour); 3] = [(0.0, [255.0, 90.0, 159.0]), (0.55, [255.0, 127.0, 107.0]), (1.0, [255.0, 179.0, 124.0])];
const SUN: [(f32, Colour); 2] = [(0.0, [255.0, 231.0, 166.0]), (1.0, [255.0, 179.0, 124.0])];

fn along(stops: &[(f32, Colour)], at: f32) -> Colour {
    let at = at.clamp(0.0, 1.0);
    let next = stops.iter().position(|s| s.0 >= at).unwrap_or(stops.len() - 1).max(1);
    let ((a, from), (b, to)) = (stops[next - 1], stops[next]);
    mix(from, to, (at - a) / (b - a))
}

fn mix(a: Colour, b: Colour, part: f32) -> Colour {
    let part = part.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * part)
}

fn pack(colour: Colour, alpha: f32) -> u32 {
    let alpha = alpha.clamp(0.0, 1.0);
    let [r, g, b] = colour.map(|c| (c * alpha + 0.5) as u32);
    ((alpha * 255.0 + 0.5) as u32) << 24 | r << 16 | g << 8 | b
}

/// How much of a pixel is inside a box with round corners: 0 to 1.
fn inside(x: f32, y: f32, w: f32, h: f32, radius: f32) -> f32 {
    let dx = (x - w / 2.0).abs() - (w / 2.0 - radius);
    let dy = (y - h / 2.0).abs() - (h / 2.0 - radius);
    let edge = far(dx.max(0.0), dy.max(0.0)) + dx.max(dy).min(0.0) - radius;
    (0.5 - edge).clamp(0.0, 1.0)
}

fn disc(x: f32, y: f32, cx: f32, cy: f32, radius: f32) -> f32 {
    (0.5 + radius - far(x - cx, y - cy)).clamp(0.0, 1.0)
}

fn paint(width: f32, height: f32, pixel: impl Fn(f32, f32) -> u32) -> Picture {
    let (width, height) = (width.round().max(1.0) as usize, height.round().max(1.0) as usize);
    let pixels = (0..width * height).map(|i| pixel((i % width) as f32 + 0.5, (i / width) as f32 + 0.5)).collect();
    Picture { width, height, pixels }
}

/// The menu: the sun half set over the water in the header, then the night. `s` is the size of one unit in pixels.
pub fn menu(w: f32, h: f32, header: f32, s: f32) -> Picture {
    let sea = header - 26.0 * s;
    paint(w, h, |x, y| {
        let colour = if y < sea {
            let sky = along(&SKY, y / sea);
            mix(sky, along(&SUN, (y - sea + 62.0 * s) / (62.0 * s)), disc(x, y, w - 92.0 * s, sea, 62.0 * s))
        } else if y < header {
            let down = (y - sea) / (header - sea);
            let line = ((y - sea) / (6.5 * s)).fract() < 0.28;
            mix(mix(SKY[2].1, DUSK, 0.45 + down * 0.5), SKY[1].1, if line { 0.6 } else { 0.0 })
        } else {
            DUSK
        };
        pack(colour, inside(x, y, w, h, 18.0 * s) * 0.97)
    })
}

/// The line the player is on: the sunset, from left to right.
pub fn bar(w: f32, h: f32, s: f32) -> Picture {
    paint(w, h, |x, y| pack(along(&LIGHT, x / w), inside(x, y, w, h, 11.0 * s)))
}

/// The notification: the night, the striped sun on its left, and the light of the sunset along its foot.
pub fn toast(w: f32, h: f32, s: f32) -> Picture {
    let (cx, cy, r) = (h * 0.5 + 2.0 * s, h * 0.5 - 1.0 * s, 25.0 * s);
    paint(w, h, |x, y| {
        let mut colour = if y > h - 4.0 * s { along(&LIGHT, x / w) } else { DUSK };
        let low = (y - cy) / r;
        let cut = low > 0.1 && ((low - 0.1) / 0.3).fract() < 0.32;
        if !cut {
            colour = mix(colour, along(&LIGHT, 1.0 - (low + 1.0) / 2.0), disc(x, y, cx, cy, r));
        }
        pack(colour, inside(x, y, w, h, 14.0 * s) * 0.97)
    })
}

/// A round light, for the state of the link.
pub fn dot(size: f32, colour: Colour) -> Picture {
    paint(size, size, |x, y| pack(colour, disc(x, y, size / 2.0, size / 2.0, size / 2.0 - 0.5)))
}

/// A thin line between two parts of the menu.
pub fn rule(w: f32, h: f32) -> Picture {
    paint(w, h, |_, _| pack(mix(DUSK, NIGHT, 0.75), 0.97))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_colours() {
        let p = Picture { width: 4, height: 1, pixels: vec![0, 0xFF11_2233, 0x8040_2000, 0x0101_0100] };
        assert_eq!(p.rgba(), [0, 0, 0, 0, 0x11, 0x22, 0x33, 255, 128, 64, 0, 128, 255, 255, 0, 1]);
    }

    #[test]
    fn corners_are_clear_and_colours_stay_premultiplied() {
        for p in [menu(460.0, 380.0, 130.0, 1.0), toast(420.0, 84.0, 1.0), bar(400.0, 46.0, 1.0), dot(12.0, [102.0, 240.0, 220.0])] {
            assert_eq!(p.pixels.len(), p.width * p.height);
            assert_eq!(p.pixels[0], 0, "a round corner");
            assert!(p.pixels[p.width * (p.height / 2) + p.width / 2] >> 24 > 200);
            for c in &p.pixels {
                let a = c >> 24;
                assert!([c >> 16 & 255, c >> 8 & 255, c & 255].iter().all(|v| *v <= a + 1), "{c:08x}");
            }
        }
    }
}
