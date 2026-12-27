//! Draws the menu with PengVIn. The menu is made on the script's thread, PengVIn draws on another: what each frame of the
//! game shows is kept as a list, and `overlay` draws the last one.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::abi::{Overlay, Utf8};
use super::{font, host, Hook};
use crate::ingame::lock;
use crate::raster::Picture;

/// The game no longer moves (its own menu, a loading screen): what the mod showed goes away.
const STALE: Duration = Duration::from_millis(400);

enum Shape {
    Image { id: usize, at: [f32; 4], opacity: f32 },
    Text { text: String, x: f32, y: f32, size: f32, rgba: u32, align: i32, font: i32 },
}

struct Pixels {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

/// The frame being made, then the last one made.
static MAKING: Mutex<Vec<Shape>> = Mutex::new(Vec::new());
static MADE: Mutex<Option<(Instant, Arc<Vec<Shape>>)>> = Mutex::new(None);
static PICTURES: Mutex<Vec<Arc<Pixels>>> = Mutex::new(Vec::new());
/// Of the picture on the screen, as `overlay` last had it. 0: never yet.
static WIDTH: AtomicU32 = AtomicU32::new(0);
static HEIGHT: AtomicU32 = AtomicU32::new(0);

/// PengVIn has asked what to draw: what the menu shows can be seen.
pub fn is_seen() -> bool {
    HEIGHT.load(Ordering::Relaxed) != 0
}

/// The frame is made: `overlay` can draw it.
pub fn publish() {
    let shapes = std::mem::take(&mut *lock(&MAKING));
    *lock(&MADE) = (!shapes.is_empty()).then(|| (Instant::now(), Arc::new(shapes)));
}

impl Hook {
    pub fn size(&self) -> Option<(i32, i32)> {
        let (mut w, mut h) = (WIDTH.load(Ordering::Relaxed), HEIGHT.load(Ordering::Relaxed));
        if h == 0 {
            let host = host()?;
            host.output_size?(host.memory_ext_ctx, &mut w, &mut h);
        }
        (w >= 320 && h >= 240).then_some((w as i32, h as i32))
    }

    /// Makes a picture, or changes the one from before.
    pub fn put(&self, before: Option<i32>, p: &Picture) -> i32 {
        let pixels = Arc::new(Pixels { width: p.width as u32, height: p.height as u32, rgba: p.rgba() });
        let mut pictures = lock(&PICTURES);
        match before.and_then(|id| usize::try_from(id).ok()).filter(|id| *id < pictures.len()) {
            Some(id) => {
                pictures[id] = pixels;
                id as i32
            }
            None => {
                pictures.push(pixels);
                pictures.len() as i32 - 1
            }
        }
    }

    /// `x`, `w`: parts of the width of the screen; `y`, `h`: of its height.
    pub fn image(&self, id: i32, x: f32, y: f32, w: f32, h: f32, opacity: f32) {
        if let Ok(id) = usize::try_from(id) {
            lock(&MAKING).push(Shape::Image { id, at: [x, y, w, h], opacity });
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn text(&self, text: &str, x: f32, y: f32, size: f32, rgba: u32, align: i32, font: i32) {
        lock(&MAKING).push(Shape::Text { text: text.to_owned(), x, y, size, rgba, align, font });
    }
}

/// A copy of a picture that PengVIn has.
struct Canvas {
    id: u32,
    width: f32,
    height: f32,
}

impl Canvas {
    fn new(o: &Overlay, p: &Pixels) -> Option<Self> {
        let id = (o.canvas_create)(o.ctx, p.width, p.height);
        if id == 0 {
            return None;
        }
        if (o.canvas_update)(o.ctx, id, p.rgba.as_ptr(), p.rgba.len(), p.width * 4) == 0 {
            (o.canvas_destroy)(o.ctx, id);
            return None;
        }
        Some(Canvas { id, width: p.width as f32, height: p.height as f32 })
    }

    /// False when PengVIn no longer has it.
    fn draw(&self, o: &Overlay, [x, y, w, h]: [f32; 4], [r, g, b, a]: [f32; 4]) -> bool {
        (o.canvas_draw)(o.ctx, self.id, x, y, w, h, r, g, b, a) != 0
    }
}

/// A text on the screen. The same words in another colour are the same picture.
struct Words {
    text: String,
    size: f32,
    font: i32,
    canvas: Canvas,
    /// In the frame being drawn: PengVIn has room for 64 pictures, so the others go.
    shown: bool,
}

/// What `overlay` keeps from a frame to the next.
struct Kept {
    pictures: Vec<Option<(Canvas, Arc<Pixels>)>>,
    words: Vec<Words>,
}
static KEPT: Mutex<Kept> = Mutex::new(Kept { pictures: Vec::new(), words: Vec::new() });

pub fn overlay(o: &Overlay) {
    WIDTH.store(o.width as u32, Ordering::Relaxed);
    HEIGHT.store(o.height as u32, Ordering::Relaxed);
    let Some((_, shapes)) = lock(&MADE).clone().filter(|(at, _)| at.elapsed() < STALE) else { return };
    let mut kept = lock(&KEPT);
    kept.words.iter_mut().for_each(|w| w.shown = false);
    // Those that stay are marked, and the others leave their room, before any new one is made
    for shape in shapes.iter() {
        if let Shape::Text { text, size, font, .. } = shape {
            if let Some(i) = kept.find(text, size * o.height, *font) {
                kept.words[i].shown = true;
            }
        }
    }
    kept.words.retain(|w| {
        if !w.shown {
            (o.canvas_destroy)(o.ctx, w.canvas.id);
        }
        w.shown
    });
    for shape in shapes.iter() {
        match shape {
            Shape::Image { id, at: [x, y, w, h], opacity } => kept.picture(o, *id, [x * o.width, y * o.height, w * o.width, h * o.height], *opacity),
            Shape::Text { text, x, y, size, rgba, align, font } => {
                let colour = rgba.to_be_bytes().map(|c| c as f32 / 255.0);
                kept.text(o, text, (x * o.width, y * o.height), (size * o.height, *font), colour, *align);
            }
        }
    }
}

impl Kept {
    fn picture(&mut self, o: &Overlay, id: usize, at: [f32; 4], opacity: f32) {
        let Some(pixels) = lock(&PICTURES).get(id).cloned() else { return };
        if self.pictures.len() <= id {
            self.pictures.resize_with(id + 1, || None);
        }
        let kept = &mut self.pictures[id];
        if kept.as_ref().is_none_or(|(_, has)| !Arc::ptr_eq(has, &pixels)) {
            if let Some((old, _)) = kept.take() {
                (o.canvas_destroy)(o.ctx, old.id);
            }
            *kept = Canvas::new(o, &pixels).map(|c| (c, pixels));
        }
        if kept.as_ref().is_some_and(|(c, _)| !c.draw(o, at, [1.0, 1.0, 1.0, opacity])) {
            *kept = None; // made again at the next frame
        }
    }

    fn find(&self, text: &str, size: f32, font: i32) -> Option<usize> {
        self.words.iter().position(|w| w.size == size && w.font == font && w.text == text)
    }

    fn text(&mut self, o: &Overlay, text: &str, (x, y): (f32, f32), (size, font): (f32, i32), colour: [f32; 4], align: i32) {
        let i = self.find(text, size, font).or_else(|| {
            let p = font::write(text, size, font)?;
            let canvas = Canvas::new(o, &Pixels { width: p.width as u32, height: p.height as u32, rgba: p.rgba() })?;
            self.words.push(Words { text: text.to_owned(), size, font, canvas, shown: true });
            Some(self.words.len() - 1)
        });
        let Some(i) = i else {
            // PengVIn has no room for its picture: in its own letters, without the accents
            if !text.is_empty() {
                (o.text)(o.ctx, x, y + size * 0.36, Utf8::of(text), size / 16.0, colour[0], colour[1], colour[2], colour[3], align);
            }
            return;
        };
        let Canvas { width, height, .. } = self.words[i].canvas;
        // On whole pixels: PengVIn would blur it in between
        let left = match align {
            0 => x - font::MARGIN,
            1 => x - width / 2.0,
            _ => x - width + font::MARGIN,
        };
        if !self.words[i].canvas.draw(o, [left.round(), y.round(), width, height], colour) {
            self.words.swap_remove(i);
        }
    }
}
