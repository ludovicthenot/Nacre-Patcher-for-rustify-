//! What all the stories are made of: what is told, the pictures for it, and words that move.
use super::Chapter;
use crate::*;
use look::{ease_out, smooth};
use rust_glass::text::{TextAlign, TextLayout};
use rust_glass::paint::Knot;
use std::rc::Rc;

/// What is told, in words and as parts of the largest one.
#[derive(Default)]
pub struct Tale {
    pub title: String,
    pub minutes: u64,
    pub unit: String,
    pub about: String,
    pub bars: Vec<f32>,
    /// Name and time.
    pub artists: Vec<(String, String)>,
    pub together: String,
    /// Title, names, how often, and that in words.
    pub songs: Vec<(String, String, u32, String)>,
    pub hours: [f32; 24],
    pub hour: usize,
    pub part: &'static str,
    pub days: Vec<f32>,
    /// The day of the week of the first one.
    pub first: usize,
    pub on: String,
    pub row: String,
    /// Where the longest row of days is.
    pub run: (usize, usize),
    /// From when until when.
    pub range: String,
}
/// A picture and its aspect.
pub type Pic = Option<(ImageId, f32)>;
#[derive(Default)]
pub struct Pics {
    pub artists: Vec<Pic>,
    pub songs: Vec<Pic>,
    pub blur: Option<ImageId>,
}
/// A moment of the story.
pub struct Scene<'a> {
    /// Tells one evening of it from another.
    pub key: u64,
    pub tale: &'a Tale,
    pub pics: &'a Pics,
    pub chapters: &'a [Chapter],
    pub chapter: Chapter,
    pub age: f32,
    /// The chapter before, how far it is gone, and how old it was.
    pub was: Option<(Chapter, f32, f32)>,
    /// Which one it is, and which one was there before.
    pub n: usize,
    pub from: Option<usize>,
    /// Seconds since the story was opened.
    pub clock: f32,
    pub still: bool,
    /// Hue and saturation of the song that was played the most.
    pub hue: (f32, f32),
    pub disc: Option<ImageId>,
}
impl Scene<'_> {
    /// The chapter that leaves and the one that is there: which, how old, and how far it is gone.
    pub fn both(&self) -> impl Iterator<Item = (Chapter, f32, f32)> {
        self.was.map(|w| (w.0, w.2, w.1)).into_iter().chain((self.age > 0.).then_some((self.chapter, self.age, 0.)))
    }
    pub fn id(&self, part: &str) -> Id {
        Id::new(("tale", self.key, part))
    }
}

/// A look of words.
#[derive(Clone, Copy)]
pub struct Hand {
    pub face: u16,
    pub weight: Weight,
}
/// The first of these fonts that is there, or else the one of the app.
pub fn hand(ui: &mut Ui, names: &[&str], weight: Weight) -> Hand {
    let t = &mut ui.ctx.text;
    let face = names.iter().find(|n| t.has(n)).map_or(0, |n| t.face(n));
    Hand { face, weight }
}
impl Hand {
    pub fn lay(self, ui: &mut Ui, s: &str, size: f32) -> Rc<TextLayout> {
        ui.layout_text(s, &TextStyle::new(size).weight(self.weight).face(self.face))
    }
    pub fn wrap(self, ui: &mut Ui, s: &str, size: f32, w: f32, align: TextAlign) -> Rc<TextLayout> {
        let mut style = TextStyle::new(size).weight(self.weight).face(self.face).wrap(w).align(align);
        style.leading = if size > 40. { 0.86 } else { 1. };
        ui.layout_text(s, &style)
    }
    /// One line that becomes smaller until it has room, and ends in dots if it still has not.
    pub fn fit(self, ui: &mut Ui, s: &str, size: f32, least: f32, w: f32) -> Rc<TextLayout> {
        let mut l = self.lay(ui, s, size);
        if l.size.x <= w {
            return l;
        }
        let size = (size * w / l.size.x * 0.995).max(least.min(size));
        l = self.lay(ui, s, size);
        let mut count = s.chars().count();
        while l.size.x > w && count > 1 {
            count = ((count as f32 * w / l.size.x) as usize).min(count - 1).max(1);
            let cut: String = s.chars().take(count).collect();
            l = self.lay(ui, &format!("{}…", cut.trim_end()), size)
        }
        l
    }
}
/// Words come up from behind the line they stand on. At -1 they are below it, at 0 there, at 1 gone above.
pub fn lift(ui: &mut Ui, at: Vec2, l: &Rc<TextLayout>, c: Color, v: f32) {
    if v.abs() >= 0.999 {
        return;
    }
    let clip = ui.clip;
    if v != 0. {
        ui.clip = clip.intersect(rect(at.x - 8., at.y, l.size.x + 16., l.size.y))
    }
    ui.painter().text(at - vec2(0., l.size.y * v), l, c);
    ui.clip = clip
}
/// Where [`lift`] is for something that came `age` seconds ago and is `gone` so far.
pub fn come(age: f32, gone: f32) -> f32 {
    if gone > 0. { smooth(gone * 1.3) } else { ease_out(age / 0.85) - 1. }
}
/// Words that simply appear, a little from below.
pub fn fade(ui: &mut Ui, at: Vec2, l: &Rc<TextLayout>, c: Color, age: f32, gone: f32) {
    let t = smooth(age / 0.6) * (1. - smooth(gone * 1.4));
    if t > 0.004 {
        ui.painter().text(at + vec2(0., 10. * (1. - smooth(age / 0.6))), l, c.fade(t))
    }
}
/// A small line, a large one and some words below them, around the middle of `a` or from its top.
#[allow(clippy::too_many_arguments)]
pub fn block(ui: &mut Ui, a: Rect, hands: [Hand; 2], words: [&str; 3], sizes: [f32; 3], colors: [Color; 2], middle: bool, age: f32, gone: f32) {
    let small = hands[1].fit(ui, words[0], sizes[0], 12., a.width());
    let large = hands[0].fit(ui, words[1], sizes[1], sizes[1] * 0.42, a.width());
    let about = hands[1].wrap(ui, words[2], sizes[2], a.width().min(sizes[2] * 25.), TextAlign::Left);
    let gap = sizes[2] * 0.9;
    let tall = small.size.y + large.size.y + gap + about.size.y;
    let mut at = vec2(a.left(), if middle { a.center().y - tall * 0.5 } else { a.top() });
    lift(ui, at, &small, colors[1], come(age, gone));
    at.y += small.size.y;
    lift(ui, at, &large, colors[0], come(age - 0.12, gone));
    at.y += large.size.y + gap;
    fade(ui, at, &about, colors[1], age - 0.5, gone)
}
/// `1 284`, as far as it has been counted.
pub fn counted(minutes: u64, t: f32) -> String {
    i18n::format_count((minutes as f64 * ease_out(t) as f64).round() as u64)
}
/// Part of a circle as a line. A large one costs less like this than as an arc.
pub fn bow(p: &mut rust_glass::Painter, c: Vec2, r: f32, from: f32, sweep: f32, width: f32, c1: Color, c2: Color) {
    let n = ((sweep.abs() * r / 26.) as usize).clamp(2, 90);
    let knots: Vec<Knot> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let a = from + sweep * t;
            Knot::new(c + vec2(a.cos(), a.sin()) * r, width, c1.lerp(c2, t))
        })
        .collect();
    p.path(&knots)
}
/// A picture in `a`, or the color where it would be.
pub fn picture(p: &mut rust_glass::Painter, a: Rect, corner: impl Into<Corner>, pic: Pic, wait: Color) {
    match pic {
        Some((id, aspect)) => p.image(a, corner, id, fill_uv(aspect, a), Color::WHITE),
        None => p.fill(a, corner, wait),
    }
}
/// Covers are often mixed to a pink that suits none of them. That one becomes the color of sand.
pub fn calm(h: f32) -> f32 {
    if (0.74..0.985).contains(&h) { 0.085 } else { h }
}
/// The same number for the same `n`, from 0 to 1.
pub fn dice(n: usize) -> f32 {
    let x = (n as u32).wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
    let x = (x ^ (x >> 15)).wrapping_mul(0x85eb_ca6b);
    ((x ^ (x >> 13)) & 0xffff) as f32 / 65535.
}
/// The smaller side of what the story has, compared with a usual window.
pub fn unit(b: Rect) -> f32 {
    (b.width() / 1340.).min(b.height() / 800.).clamp(0.5, 1.7)
}
pub fn wide(b: Rect) -> bool {
    b.width() > b.height() * 1.15 && b.width() > 760.
}
