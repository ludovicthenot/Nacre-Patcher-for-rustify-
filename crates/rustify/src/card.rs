//! A picture of a song, of some lines of its lyrics or of what one has listened to, to be sent to somebody.
//! What the window shows and what the file holds are drawn by the same lines, see [`face`].
use crate::*;
use look::smooth;
use meter::{MINT, ROSE, SKY};
use nacre::PEARL;
use rust_glass::geometry::lerp;
use rust_glass::text::TextAlign;
use rust_glass::widgets::scroll::ScrollArea;

/// More lines than this are too small to read.
const LINES: usize = 4;
const INK: Color = Color::hex(0x1f1b2a);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Shape {
    #[default]
    Wide,
    Square,
    Tall,
}
impl Shape {
    pub const ALL: [Self; 3] = [Self::Wide, Self::Square, Self::Tall];
    /// In pixels of the file.
    pub fn size(self) -> Vec2 {
        match self {
            Self::Wide => vec2(1200., 675.),
            Self::Square => vec2(1080., 1080.),
            Self::Tall => vec2(1080., 1920.),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Dress {
    /// The blurred cover.
    #[default]
    Cover,
    /// Mother-of-pearl, with dark words.
    Pearl,
    /// Dark, with a light of the color of the cover.
    Night,
    /// The look of a story.
    Story(wrapped::Story),
}
impl Dress {
    pub const ALL: [Self; 3] = [Self::Cover, Self::Pearl, Self::Night];
    /// Those that suit a picture of this kind.
    fn of(kind: &Kind) -> Vec<Self> {
        match kind {
            Kind::Recap(r) => vec![Self::Story(r.story), Self::Cover, Self::Night],
            _ => Self::ALL.to_vec(),
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Cover => tr("Cover"),
            Self::Pearl => tr("Mother-of-pearl"),
            Self::Night => tr("Night"),
            Self::Story(s) => s.name(),
        }
    }
}
/// What one has listened to in some time.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Recap {
    /// The one it was told in.
    pub story: wrapped::Story,
    pub time: String,
    pub note: String,
    pub artists: Vec<String>,
    pub songs: Vec<(String, String)>,
    /// How much of each day was music, from 0 to 1.
    pub days: Vec<f32>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Song,
    Lines(Vec<String>),
    Recap(Box<Recap>),
}
#[derive(Clone, Debug)]
pub struct Card {
    pub kind: Kind,
    pub title: String,
    pub names: String,
    pub color: Color,
}
/// The cover with its aspect, and the blurred one.
#[derive(Clone, Copy, Default)]
pub struct Pictures {
    pub cover: Option<(ImageId, f32)>,
    pub blur: Option<ImageId>,
}
/// The pixels of both.
pub struct Shot {
    pub size: (u32, u32),
    pub cover: Vec<u8>,
    pub blur: Vec<u8>,
    pub color: u32,
}
pub const BLUR: u32 = 96;
impl Shot {
    pub fn of(bytes: &[u8]) -> Option<Self> {
        let img = image::load_from_memory(bytes).ok()?;
        let img = if img.width().max(img.height()) > 1024 { img.resize(1024, 1024, image::imageops::FilterType::Lanczos3) } else { img };
        let [r, g, b] = img.thumbnail_exact(1, 1).to_rgb8().get_pixel(0, 0).0;
        let blur = img.thumbnail_exact(BLUR, BLUR).blur(5.).to_rgba8().into_raw();
        Some(Self { size: (img.width(), img.height()), blur, color: u32::from_be_bytes([0, r, g, b]), cover: img.into_rgba8().into_raw() })
    }
    pub fn load(&self, ctx: &mut Context) -> Pictures {
        let (w, h) = self.size;
        Pictures { cover: Some((ctx.add_image(w, h, self.cover.clone()), w as f32 / h as f32)), blur: Some(ctx.add_image(BLUR, BLUR, self.blur.clone())) }
    }
}

// ----- the picture -----

/// Draws in pixels of the file, however large it is shown.
struct Sheet<'a, 'b> {
    ui: &'a mut Ui<'b>,
    at: Vec2,
    k: f32,
    ink: Color,
    face: u16,
    story: Option<wrapped::Story>,
}
impl Sheet<'_, '_> {
    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { min: self.at + vec2(x, y) * self.k, max: self.at + vec2(x + w, y + h) * self.k }
    }
    fn lay(&mut self, s: &str, size: f32, weight: Weight, wrap: Option<f32>, middle: bool) -> std::rc::Rc<rust_glass::text::TextLayout> {
        let mut style = TextStyle::new(size * self.k).weight(weight).face(self.face);
        style.leading = 0.94;
        if let Some(w) = wrap {
            style = style.wrap(w * self.k).align(if middle { TextAlign::Center } else { TextAlign::Left })
        }
        self.ui.layout_text(s, &style)
    }
    /// Words that become smaller until they fit, and end in dots if even that is not enough. Returns their height.
    #[allow(clippy::too_many_arguments)]
    fn words(&mut self, x: f32, y: f32, w: f32, h: f32, s: &str, sizes: [f32; 2], weight: Weight, faint: f32, middle: bool) -> f32 {
        let mut size = sizes[0];
        let mut s = s.trim().to_owned();
        let layout = loop {
            let l = self.lay(&s, size, weight, Some(w), middle);
            if l.size.y <= h * self.k + 0.5 && l.size.x <= w * self.k + 1. {
                break l;
            }
            if size > sizes[1] {
                size = (size * 0.93).max(sizes[1]);
                continue;
            }
            let cut = s.trim_end_matches('…').chars().count().saturating_sub(3);
            if cut < 2 {
                break l;
            }
            s = s.chars().take(cut).collect::<String>().trim_end().to_owned() + "…"
        };
        let ink = self.ink.fade(faint);
        self.ui.painter().text(self.at + vec2(x, y) * self.k, &layout, ink);
        layout.size.y / self.k
    }
    /// One line that ends in dots where it is too long.
    #[allow(clippy::too_many_arguments)]
    fn line(&mut self, x: f32, y: f32, w: f32, s: &str, size: f32, weight: Weight, faint: f32, middle: bool) {
        self.words(x, y, w, size * 1.5, s, [size, size], weight, faint, middle);
    }
    fn cover(&mut self, x: f32, y: f32, z: f32, pics: Pictures) {
        let a = self.rect(x, y, z, z);
        let r = a.width() * 0.17;
        let mut p = self.ui.painter();
        p.shadow(a.translate(vec2(0., a.width() * 0.045)), r, a.width() * 0.13, Color::black(0.42));
        match pics.cover {
            Some((id, aspect)) => p.image(a, r, id, fill_uv(aspect, a), Color::WHITE),
            None => p.fill(a, r, self.ink.fade(0.12)),
        }
    }
    /// The mark of the app, small and quiet.
    fn mark(&mut self, right: f32, y: f32, middle: bool) {
        let l = self.lay("Rustify · Nacre", 21., Weight::Semibold, None, false);
        let w = l.size.x / self.k + 30.;
        let x = if middle { right - w * 0.5 } else { right - w };
        let c = self.at + vec2(x + 10., y) * self.k;
        let k = self.k;
        let ink = self.ink.fade(0.55);
        let story = self.story.is_some();
        let mut p = self.ui.painter();
        if story {
            return p.text(vec2(c.x + 20. * k, c.y - l.size.y * 0.5), &l, ink);
        }
        for (hue, off) in [(ROSE, vec2(-1.6, -0.8)), (SKY, vec2(1.6, 1.)), (MINT, vec2(0.6, -1.6))] {
            p.fill(Rect::from_center_size(c + off * k, Vec2::splat(18. * k)), Corner::Capsule, hue.fade(0.55))
        }
        p.gradient(Rect::from_center_size(c, Vec2::splat(17. * k)), Corner::Capsule, Color::WHITE, PEARL.lerp(SKY, 0.25), vec2(0.4, 1.));
        p.text(vec2(c.x + 20. * k, c.y - l.size.y * 0.5), &l, ink)
    }
    fn rows(&mut self, x: f32, y: f32, w: f32, label: &str, rows: &[(String, String)], step: f32) {
        self.line(x, y, w, label, 24., Weight::Semibold, 0.62, false);
        for (n, (title, names)) in rows.iter().enumerate() {
            let y = y + 46. + step * n as f32;
            let tall = if names.is_empty() { 34. } else { 28. };
            self.line(x, y, 34., &(n + 1).to_string(), tall, Weight::Bold, 0.5, false);
            self.line(x + 44., y, w - 44., title, tall, Weight::Bold, 1., false);
            if !names.is_empty() {
                self.line(x + 44., y + 33., w - 44., names, 21., Weight::Medium, 0.62, false)
            }
        }
    }
    /// The days as pearls on a thread.
    fn thread(&mut self, x: f32, y: f32, w: f32, days: &[f32]) {
        if days.is_empty() {
            return;
        }
        if let Some(story) = self.story {
            let a = self.rect(x, y - 8., w, 40.);
            let ink = self.ink;
            return story.days(self.ui, a, days, ink);
        }
        let n = days.len() as f32;
        let size = (w / n * 0.72).min(34.) * self.k;
        let (at, k) = (self.at, self.k);
        let place = |i: usize| at + vec2(x + w * (i as f32 + 0.5) / n, y + 16. * ((i as f32 + 0.5) / n * std::f32::consts::PI).sin()) * k;
        let knots: Vec<_> = (0..days.len()).map(|i| rust_glass::paint::Knot::new(place(i), 2. * k, self.ink.fade(0.25))).collect();
        let ink = self.ink;
        let mut p = self.ui.painter();
        p.path(&knots);
        for (i, on) in days.iter().enumerate() {
            let c = place(i);
            if *on <= 0. {
                p.fill(Rect::from_center_size(c, Vec2::splat(size * 0.4)), Corner::Capsule, ink.fade(0.35));
                continue;
            }
            let b = Rect::from_center_size(c, Vec2::splat(size * (0.62 + 0.38 * on.min(1.))));
            let hue = me::hue(i as f32 / n);
            p.shadow(b, Corner::Capsule, size * 0.35, hue.fade(0.5));
            p.gradient(b, Corner::Capsule, Color::WHITE, hue.lerp(PEARL, 0.35), vec2(0.4, 1.))
        }
    }
}

/// Fills `a` with the picture. It has the proportions of `shape`.
pub fn face(ui: &mut Ui, a: Rect, corner: f32, card: &Card, shape: Shape, dress: Dress, pics: Pictures) {
    let size = shape.size();
    let k = a.width() / size.x;
    let (face, dark, story) = match dress {
        Dress::Story(s) => {
            let (face, dark) = s.hand(ui);
            (face, dark, Some(s))
        }
        _ => (0, dress == Dress::Pearl, None),
    };
    let ink = if dark { INK } else { Color::WHITE };
    let clip = ui.clip;
    ui.clip = clip.intersect(a);
    ground(ui, a, corner, dress, card.color, pics);
    let mut s = Sheet { ui, at: a.min, k, ink, face, story };
    let (w, h) = (size.x, size.y);
    match (&card.kind, shape) {
        (Kind::Song, Shape::Wide) => {
            s.cover(84., 112., 451., pics);
            let x = 600.;
            // The two lines stand around the middle of the cover.
            let probe = s.lay(&card.title, 68., Weight::Bold, Some(w - x - 72.), false).size.y / k;
            let tall = probe.min(230.);
            let y = 337. - (tall + 58.) * 0.5;
            let tall = s.words(x, y, w - x - 72., 240., &card.title, [68., 44.], Weight::Bold, 1., false);
            s.words(x, y + tall + 16., w - x - 72., 90., &card.names, [34., 28.], Weight::Medium, 0.72, false);
            s.mark(w - 72., h - 64., false)
        }
        (Kind::Song, _) => {
            let tall = shape == Shape::Tall;
            let (z, y) = if tall { (820., 380.) } else { (610., 110.) };
            s.cover((w - z) * 0.5, y, z, pics);
            let y = y + z + if tall { 96. } else { 54. };
            let used = s.words(90., y, w - 180., if tall { 260. } else { 132. }, &card.title, if tall { [84., 54.] } else { [62., 40.] }, Weight::Bold, 1., true);
            s.words(90., y + used + 14., w - 180., 60., &card.names, if tall { [44., 32.] } else { [36., 27.] }, Weight::Medium, 0.72, true);
            s.mark(w * 0.5, h - if tall { 110. } else { 52. }, true)
        }
        (Kind::Lines(lines), _) => {
            let text = lines.join("\n");
            let (left, foot, z, most) = match shape {
                Shape::Wide => (84., h - 84. - 96., 96., 92.),
                Shape::Square => (92., h - 92. - 112., 112., 104.),
                Shape::Tall => (92., h - 200. - 140., 140., 116.),
            };
            let room = foot - 84. - 50.;
            let high = |s: &mut Sheet, size: f32| s.lay(&text, size, Weight::Bold, Some(w - left * 2.), false).size.y / k;
            // As large as they go, and in the middle of what is above the song.
            let mut big = most;
            while big > 30. && high(&mut s, big) > room {
                big *= 0.95
            }
            let y = 84. + ((room - high(&mut s, big)) * if shape == Shape::Wide { 0.36 } else { 0.5 }).max(0.);
            s.words(left, y, w - left * 2., room + 10., &text, [big, 26.], Weight::Bold, 1., false);
            s.cover(left, foot, z, pics);
            let (x, room) = (left + z + 26., w - left * 2. - z - 26. - if shape == Shape::Tall { 0. } else { 230. });
            s.line(x, foot + z * 0.5 - 38., room, &card.title, 32., Weight::Bold, 1., false);
            s.line(x, foot + z * 0.5 + 4., room, &card.names, 26., Weight::Medium, 0.7, false);
            match shape {
                Shape::Tall => s.mark(w * 0.5, h - 80., true),
                _ => s.mark(w - left, foot + z * 0.5, false),
            }
        }
        (Kind::Recap(r), Shape::Wide) => {
            s.line(76., 70., 480., &card.title, 32., Weight::Semibold, 0.72, false);
            s.words(76., 110., 500., 100., &r.time, [82., 50.], Weight::Bold, 1., false);
            s.line(76., 214., 480., &r.note, 25., Weight::Medium, 0.68, false);
            let artists: Vec<_> = r.artists.iter().take(3).map(|a| (a.clone(), String::new())).collect();
            s.rows(76., 306., 470., tr("Top artists"), &artists, 50.);
            s.thread(76., 566., 470., &r.days);
            s.cover(640., 72., 168., pics);
            let songs = &r.songs[..r.songs.len().min(5)];
            if let Some((title, names)) = songs.first() {
                s.line(840., 74., 290., tr("Top song"), 24., Weight::Semibold, 0.62, false);
                let used = s.words(840., 110., 290., 84., title, [36., 28.], Weight::Bold, 1., false);
                s.line(840., 118. + used, 290., names, 23., Weight::Medium, 0.68, false);
            }
            let rest = &songs[songs.len().min(1)..];
            for (n, (title, names)) in rest.iter().enumerate() {
                let y = 282. + 72. * n as f32;
                s.line(648., y + 8., 36., &(n + 2).to_string(), 28., Weight::Bold, 0.5, false);
                s.line(700., y, 424., title, 28., Weight::Bold, 1., false);
                s.line(700., y + 34., 424., names, 21., Weight::Medium, 0.62, false)
            }
            s.mark(w - 72., h - 56., false)
        }
        (Kind::Recap(r), _) => {
            let tall = shape == Shape::Tall;
            let z = if tall { 560. } else { 250. };
            let mut y = 88.;
            if tall {
                y = 170.;
                s.line(90., y, w - 180., &card.title, 44., Weight::Semibold, 0.72, true);
                s.words(90., y + 58., w - 180., 150., &r.time, [132., 80.], Weight::Bold, 1., true);
                s.line(90., y + 212., w - 180., &r.note, 32., Weight::Medium, 0.68, true);
                s.cover((w - z) * 0.5, y + 310., z, pics);
                y += 310. + z + 90.
            } else {
                s.line(90., y, 560., &card.title, 36., Weight::Semibold, 0.72, false);
                s.words(90., y + 48., 580., 110., &r.time, [92., 56.], Weight::Bold, 1., false);
                s.line(90., y + 166., 560., &r.note, 27., Weight::Medium, 0.68, false);
                s.cover(w - 90. - z, y, z, pics);
                y += z + 70.
            }
            let half = (w - 180. - 50.) * 0.5;
            let step = if tall { 84. } else { 76. };
            let artists: Vec<_> = r.artists.iter().take(5).map(|a| (a.clone(), String::new())).collect();
            s.rows(90., y, half, tr("Top artists"), &artists, step);
            s.rows(90. + half + 50., y, half, tr("Top songs"), &r.songs[..r.songs.len().min(5)], step);
            s.thread(90., y + 46. + step * 5. + if tall { 70. } else { 30. }, w - 180., &r.days);
            s.mark(w * 0.5, h - if tall { 90. } else if s.story == Some(wrapped::Story::Receipt) { 86. } else { 48. }, true)
        }
    }
    ui.clip = clip
}
/// What is behind the words.
fn ground(ui: &mut Ui, a: Rect, corner: f32, dress: Dress, color: Color, pics: Pictures) {
    let mut p = ui.painter();
    let spot = |x: f32, y: f32, z: f32| Rect::from_center_size(a.min + vec2(a.width() * x, a.height() * y), Vec2::splat(a.width().max(a.height()) * z));
    let (hue, sat, _) = color.to_hsv();
    let glow = Color::from_hsv(hue, sat.min(0.72), 0.9);
    // The spots are larger than the picture. A mask keeps them inside of its corners.
    let mask = p.add_mask(a, corner, false, Default::default());
    p.with_mask(mask, |p| match dress {
        Dress::Story(s) => s.ground(p, a, color, pics),
        Dress::Cover => {
            p.fill(a, 0., Color::from_hsv(hue, sat.min(0.7), 0.24));
            if let Some(blur) = pics.blur {
                let part = a.width() / a.height();
                let uv = if part > 1. { rect(0.06, 0.5 - 0.44 / part, 0.88, 0.88 / part) } else { rect(0.5 - 0.44 * part, 0.06, 0.88 * part, 0.88) };
                p.image(a, 0., blur, uv, Color::WHITE)
            }
            // White words need a darker ground, and the more so the brighter the cover is.
            let veil = lerp(0.30, 0.56, smooth(color.luma() * 1.4));
            p.gradient(a, 0., Color::black(veil), Color::black(veil + 0.20), vec2(0.2, 1.))
        }
        Dress::Pearl => {
            p.fill(a, 0., Color::hex(0xf6f2fb));
            for (x, y, z, hue, much) in [(0.05, 0.0, 0.62, ROSE, 0.62), (0.98, 0.16, 0.6, SKY, 0.62), (0.62, 1.05, 0.7, MINT, 0.5), (0.12, 0.95, 0.5, glow, 0.30)] {
                let b = spot(x, y, z);
                p.shadow(b.shrink(b.width() * 0.32), Corner::Capsule, b.width() * 0.4, hue.fade(much))
            }
        }
        Dress::Night => {
            p.fill(a, 0., Color::hex(0x0c0b11));
            for (x, y, z, much) in [(0.12, 1.02, 0.95, 0.62), (0.95, -0.05, 0.6, 0.26)] {
                let b = spot(x, y, z);
                p.shadow(b.shrink(b.width() * 0.36), Corner::Capsule, b.width() * 0.44, glow.fade(much))
            }
        }
    })
}

/// Draws the picture away from the window, in its full size.
pub fn paint(card: &Card, shape: Shape, dress: Dress, shot: Option<&Shot>, language: Language) -> Result<image::RgbaImage, String> {
    struct Easel<'a>(&'a Card, Shape, Dress, Option<&'a Shot>, Option<Pictures>);
    impl App for Easel<'_> {
        fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
            let pics = *self.4.get_or_insert_with(|| self.3.map(|s| s.load(ctx)).unwrap_or_default());
            let (layer, screen) = (ctx.layer(Id::new("card"), Order::Popup), ctx.screen);
            face(&mut Ui::new(ctx, layer, Id::new("card"), screen), screen, 0., self.0, self.1, self.2, pics)
        }
    }
    let size = shape.size();
    let (w, h) = (size.x as u32, size.y as u32);
    let mut host = rust_glass::headless::Headless::new(w, h, 1.)?;
    load_fonts(&mut host.ctx);
    fonts(&mut host.ctx, Skin::Glass);
    host.ctx.text.set_locale(language.glyphs());
    let mut easel = Easel(card, shape, dress, shot, None);
    // The covers get their smaller copies after the first frame.
    for _ in 0..3 {
        host.step(&mut easel, 0.02, &[])
    }
    image::RgbaImage::from_raw(w, h, host.pixels()).ok_or_else(|| "size".into())
}
/// Lays a picture into the clipboard, where chats take it from.
fn lay_out(img: image::RgbaImage) -> bool {
    let (width, height) = (img.width() as usize, img.height() as usize);
    let img = arboard::ImageData { width, height, bytes: img.into_raw().into() };
    arboard::Clipboard::new().and_then(|mut c| c.set_image(img)).is_ok()
}

// ----- the window for it -----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Copy,
    Save,
}
pub struct Share {
    card: Card,
    /// The song, for its lyrics.
    uri: String,
    /// What is shown when it is not a line.
    base: Kind,
    lines: Vec<String>,
    /// The chosen ones: the first, and how many.
    picked: (usize, usize),
    shot: Option<Arc<Shot>>,
    pics: Pictures,
    came: f64,
    /// There is no cover. The picture does without.
    none: bool,
    shape: Shape,
    dress: Dress,
    /// How it looked before, and until when that was.
    was: Option<(Card, Dress, f64)>,
    opened: f64,
    closing: Option<f64>,
    busy: Option<Way>,
    done: Option<(Way, bool, f64)>,
}
impl Share {
    pub fn find(&mut self, ctx: &mut Context) {
        if let Some(shot) = &self.shot {
            self.pics = shot.load(ctx)
        }
    }
    #[cfg(test)]
    pub fn shot(&self) -> Option<Arc<Shot>> {
        self.shot.clone()
    }
    fn change(&mut self, now: f64, f: impl FnOnce(&mut Self)) {
        let old = (self.card.clone(), self.dress);
        f(self);
        self.card.kind = if self.picked.1 > 0 && !self.lines.is_empty() {
            Kind::Lines(self.lines[self.picked.0..self.picked.0 + self.picked.1].to_vec())
        } else {
            self.base.clone()
        };
        if old.0.kind != self.card.kind || old.1 != self.dress {
            self.was = Some((old.0, old.1, now))
        }
    }
}
/// What pressing line `n` makes of the chosen ones: it is added next to them, taken off at an end, and
/// elsewhere it begins anew.
fn pick((from, count): (usize, usize), n: usize) -> (usize, usize) {
    if count == 0 {
        (n, 1)
    } else if n == from && count > 1 {
        (from + 1, count - 1)
    } else if n + 1 == from + count && count > 1 {
        (from, count - 1)
    } else if n + 1 == from && count < LINES {
        (n, count + 1)
    } else if n == from + count && count < LINES {
        (from, count + 1)
    } else {
        (n, 1)
    }
}

impl Desk {
    pub fn share_song(&mut self, ctx: &mut Context, t: &Track, line: Option<usize>) {
        let color = t.color.or_else(|| self.art.color(&t.art)).map_or(accent_color(), Color::hex);
        let card = Card { kind: Kind::Song, title: t.title.clone(), names: t.artist_names.clone(), color };
        self.share_card(ctx, card, &t.art, t.uri.clone());
        if let (Some(line), Some(s)) = (line, &mut self.v.card) {
            // The lines come with the next frame.
            s.picked = (line, 1)
        }
    }
    pub fn share_card(&mut self, ctx: &mut Context, card: Card, art: &ImageSet, uri: String) {
        ctx.close_popups();
        ctx.set_focus(None);
        let old = self.v.card.take();
        self.drop_share(ctx, old);
        if let Some(url) = art.best_url().or_else(|| art.pick(u32::MAX)) {
            self.jobs.shot(url, art.pick(640))
        }
        let (shape, dress) = self.v.card_as;
        // The looks of the stories are for what they tell.
        let dress = if Dress::of(&card.kind).contains(&dress) { dress } else { Dress::Cover };
        self.v.card = Some(Share {
            base: card.kind.clone(),
            card,
            uri,
            lines: Vec::new(),
            picked: (0, 0),
            shot: None,
            pics: Pictures { cover: None, blur: None },
            came: f64::INFINITY,
            none: art.sources.is_empty(),
            shape,
            dress,
            was: None,
            opened: ctx.time,
            closing: None,
            busy: None,
            done: None,
        });
        ctx.request_repaint()
    }
    fn drop_share(&mut self, ctx: &mut Context, old: Option<Share>) {
        if let Some(s) = old {
            for id in [s.pics.cover.map(|c| c.0), s.pics.blur].into_iter().flatten() {
                ctx.remove_image(id)
            }
        }
    }
    pub fn shot_arrived(&mut self, ctx: &mut Context, shot: Option<Arc<Shot>>) {
        let Some(s) = &mut self.v.card else { return };
        s.none |= shot.is_none();
        if let Some(shot) = shot {
            if s.shot.is_none() {
                s.pics = shot.load(ctx);
                s.card.color = Color::hex(shot.color);
                (s.shot, s.came) = (Some(shot), ctx.time);
                ctx.request_repaint()
            }
        }
    }
    pub fn card_done(&mut self, ctx: &mut Context, way: Way, done: Option<bool>) {
        if let Some(s) = &mut self.v.card {
            s.busy = None;
            s.done = done.map(|ok| (way, ok, ctx.time));
        }
        match (way, done) {
            (_, Some(false)) => ctx.toast(Some(Icon::Info), tr("The picture could not be made")),
            (Way::Copy, Some(true)) => ctx.toast(Some(Icon::Check), tr("Picture copied, paste it where you like")),
            _ => {}
        }
        ctx.request_repaint()
    }

    pub fn card_view(&mut self, ctx: &mut Context) {
        let Some(mut s) = self.v.card.take() else { return };
        let (now, still) = (ctx.time, self.extra.reduce || ctx.theme.reduce_motion);
        let t = match s.closing {
            Some(at) => if still { 0. } else { 1. - stage::phase(now, at, 0.22) },
            None => if still { 1. } else { stage::phase(now, s.opened, 0.34) },
        }
        .clamp(0., 1.);
        if s.closing.is_some() && t <= 0.001 {
            self.drop_share(ctx, Some(s));
            return ctx.request_repaint();
        }
        if t < 1. {
            ctx.request_repaint()
        }
        // The lyrics may have been there all the time, or arrive now.
        if s.lines.is_empty() && !s.uri.is_empty() {
            let key = Route::Lyrics(s.uri.clone());
            if verse::sung(&s.uri) {
                self.ensure(&key)
            }
            if let Some(Page::Lyrics(l)) = self.pages.get(&key).map(AsRef::as_ref) {
                let all: Vec<_> = l.lines.iter().map(|l| l.words.trim()).collect();
                let picked = s.picked;
                // Those without words are no lines here.
                let before = all[..picked.0.min(all.len())].iter().filter(|w| !lines_empty(w)).count();
                s.lines = all.into_iter().filter(|w| !lines_empty(w)).map(String::from).collect();
                s.picked = if picked.1 > 0 && !s.lines.is_empty() { (before.min(s.lines.len() - 1), 1) } else { (0, 0) };
                s.change(f64::NEG_INFINITY, |_| {})
            }
        }
        let screen = ctx.screen;
        let layer = ctx.layer(Id::new("share-scrim"), Order::Modal);
        ctx.interact(Id::new("share-block"), screen, screen, layer, Sense::Click);
        let mut p = ctx.painter(layer, screen);
        p.blur(screen, 0., 18. * t);
        p.fill(screen, 0., Color::black(0.5 * t));
        drop(p);

        // Beside each other, or on a narrow window below each other.
        let wide = screen.width() > 860.;
        let area = if wide {
            Rect::from_center_size(screen.center(), vec2((screen.width() - 80.).min(1040.), (screen.height() - 100.).clamp(400., 620.)))
        } else {
            Rect::from_center_size(screen.center() + vec2(0., 10.), vec2(screen.width() - 24., screen.height() - 70.))
        };
        let close = s.closing.is_none() && (ctx.pressed_outside(area) || ctx.input.take_key(Key::Escape));
        ctx.clear_focus_list();
        let mut out = close;
        let grown = area.scale_from_center(0.95 + 0.05 * t, 0.95 + 0.05 * t).translate(vec2(0., 14. * (1. - t)));
        Panel::new("share", grown).corner(30.).padding(0.).presence(t).order(Order::Popup).show(ctx, |ui| {
            ui.opacity *= t;
            ui.enabled &= s.closing.is_none();
            let side = if wide { 316. } else { grown.width() - 40. };
            let low = if wide { 0. } else { 296. };
            let stage = Rect { min: grown.min + vec2(26., 26.), max: vec2(if wide { grown.right() - side - 52. } else { grown.right() - 26. }, grown.bottom() - 26. - low) };
            self.card_stage(ui, stage, &mut s, now, still);
            let tools = if wide { rect(grown.right() - side - 26., grown.top() + 26., side, grown.height() - 52.) } else { rect(grown.left() + 20., stage.bottom() + 14., side, low - 6.) };
            out |= self.card_tools(ui, tools, &mut s, wide)
        });
        if out && s.closing.is_none() {
            s.closing = Some(now);
            self.v.card_as = (s.shape, s.dress);
            ctx.request_repaint()
        }
        self.v.card = Some(s)
    }
    /// The picture as it will be. It takes on another shape like something soft.
    fn card_stage(&mut self, ui: &mut Ui, a: Rect, s: &mut Share, now: f64, still: bool) {
        let size = s.shape.size();
        let k = (a.width() / size.x).min(a.height() / size.y);
        let glide = Tuning::new(0.42, 1.);
        let id = Id::new(("share-stage", s.opened.to_bits()));
        let (w, h) = (ui.ctx.animate(id.with("w"), size.x * k, glide), ui.ctx.animate(id.with("h"), size.y * k, glide));
        let mut b = Rect::from_center_size(a.center(), vec2(w, h));
        // It is taken in the hand for a moment when it was copied.
        let taken = s.done.filter(|d| d.1).map_or(1., |d| ((now - d.2) as f32 / 0.5).min(1.));
        if taken < 1. && !still {
            b = b.scale_from_center(1. - 0.03 * (taken * std::f32::consts::PI).sin(), 1. - 0.03 * (taken * std::f32::consts::PI).sin())
        }
        let corner = 22.;
        on_color(ui, |ui| {
            ui.painter().shadow(b.translate(vec2(0., 14.)), corner, 34., Color::black(0.4));
            let page = ui.opacity;
            // While the shape changes, its proportions are those of neither.
            let whole = |shape: Shape| {
                let z = shape.size();
                let k = (b.width() / z.x).max(b.height() / z.y);
                Rect::from_center_size(b.center(), z * k)
            };
            let new = if still { 1. } else { s.was.as_ref().map_or(1., |w| smooth((now - w.2) as f32 / 0.34)) };
            let clip = ui.clip;
            ui.clip = clip.intersect(b);
            if let Some((card, dress, _)) = s.was.as_ref().filter(|_| new < 1.) {
                face(ui, whole(s.shape), corner, card, s.shape, *dress, s.pics);
                ui.ctx.request_repaint()
            }
            ui.opacity = page * new;
            face(ui, whole(s.shape), corner, &s.card, s.shape, s.dress, s.pics);
            ui.opacity = page;
            if new >= 1. {
                s.was = None
            }
            // The cover comes a moment after the window.
            let here = if s.shot.is_some() { smooth((now - s.came) as f32 / 0.4) } else { s.none as u8 as f32 };
            if here < 1. {
                ui.painter().fill(b, corner, Color::hex(0x15131b).fade(1. - here));
                spinner(ui, b.center(), 1. - here);
                ui.ctx.request_repaint()
            }
            // A light goes over it as it leaves for the clipboard.
            if taken < 1. && !still {
                let x = lerp(b.left() - b.width() * 0.4, b.right() + b.width() * 0.4, smooth(taken));
                let beam = Rect::from_center_size(vec2(x, b.center().y), vec2(b.width() * 0.10, b.height() * 1.6));
                let mut p = ui.painter();
                p.turned(0.32, |p| p.shadow(beam, Corner::Capsule, b.width() * 0.09, Color::white(0.5)));
                drop(p);
                ui.ctx.request_repaint()
            }
            ui.clip = clip;
            ui.painter().stroke(b, corner, 1., Color::white(0.12))
        })
    }
    /// Returns whether the window is to be closed.
    fn card_tools(&mut self, ui: &mut Ui, a: Rect, s: &mut Share, wide: bool) -> bool {
        let now = ui.ctx.time;
        text(ui, sub(a, 0., 0., a.width() - 44., 34.), tr("Share as a picture"), 21., Weight::Bold, text_color());
        let close = icon(ui, "share-close", sub(a, a.width() - 34., 0., 34., 34.), Icon::Close, tr("Close"), false);
        let mut y = 50.;
        let seg = |ui: &mut Ui, key: &str, y: f32, on: &mut usize, names: &[&str]| ui.in_rect(key, sub(a, 0., y, a.width(), 34.), |ui| ui.add(segments(on, names).width(a.width()))).changed();
        let has_lines = !s.lines.is_empty();
        if has_lines {
            let mut on = (s.picked.1 > 0) as usize;
            if seg(ui, "share-kind", y, &mut on, &[tr("Song"), tr("Lyrics")]) {
                s.change(now, |s| s.picked = if on == 1 { (0, 2.min(s.lines.len())) } else { (0, 0) })
            }
            y += 46.
        }
        let mut on = Shape::ALL.iter().position(|x| *x == s.shape).unwrap_or(0);
        if seg(ui, "share-shape", y, &mut on, &[tr("Wide|shape"), tr("Square|shape"), tr("Tall")]) {
            s.shape = Shape::ALL[on]
        }
        y += 48.;
        // Each look is shown as itself.
        let w = (a.width() - 2. * 10.) / 3.;
        let all = Dress::of(&s.base);
        let rows = all.len().div_ceil(3);
        let tall = if wide { 62. } else if rows > 1 { 38. } else { 44. };
        for (n, dress) in all.into_iter().enumerate() {
            let label = dress.name();
            let b = sub(a, (n % 3) as f32 * (w + 10.), y + (n / 3) as f32 * (tall + 10.), w, tall);
            let (r, h) = hit(ui, ("share-dress", n), b, label);
            let on = turned(ui, r.id.with("on"), s.dress == dress);
            let b = b.shrink(2. * press(ui, &r));
            on_color(ui, |ui| {
                ground(ui, b.shrink(3.), 13., dress, s.card.color, s.pics);
                let mut p = ui.painter();
                p.stroke(b, 16., 2., accent_color().fade(on));
                p.stroke(b.shrink(3.), 13., 1., Color::white(0.10 + 0.25 * h * (1. - on)))
            });
            if r.clicked() {
                s.change(now, |s| s.dress = dress)
            }
        }
        y += (tall + 10.) * rows as f32 + 6.;
        let foot = a.height() - 92.;
        if s.picked.1 > 0 && has_lines {
            let b = sub(a, -8., y, a.width() + 16., foot - y - 10.);
            let mut chosen = None;
            ui.in_rect("share-lines", b, |ui| {
                ScrollArea::new().id("share-lines").fade(18., 18.).show(ui, |ui| {
                    ui.spacing = 0.;
                    for (n, line) in s.lines.iter().enumerate() {
                        let l = ui.layout_text(line, &TextStyle::new(14.5).weight(Weight::Semibold).wrap(ui.available_width() - 32.));
                        let r = row(ui, l.size.y + 16.);
                        if !ui.clip.intersects(&r) {
                            continue;
                        }
                        let (hit, h) = hit(ui, ("share-line", n), r, line);
                        let on = turned(ui, hit.id.with("on"), (s.picked.0..s.picked.0 + s.picked.1).contains(&n));
                        let first = n == s.picked.0;
                        let last = n + 1 == s.picked.0 + s.picked.1;
                        let round = Corner::Radius(if first || last { 12. } else { 4. });
                        let mut p = ui.painter();
                        p.fill(r.shrink2(vec2(0., 1.)), round, accent_color().fade(0.22 * on));
                        p.fill(r.shrink2(vec2(0., 1.)), 12., Color::white(0.06 * h * (1. - on)));
                        p.text(r.min + vec2(16., 8.), &l, muted_color().lerp(text_color(), on.max(h * 0.6)));
                        drop(p);
                        if hit.clicked() {
                            chosen = Some(n)
                        }
                    }
                })
            });
            if let Some(n) = chosen {
                s.change(now, |s| s.picked = pick(s.picked, n))
            }
        }
        let ready = s.busy.is_none() && (s.shot.is_some() || s.none);
        let copied = s.done.is_some_and(|d| d.0 == Way::Copy && d.1 && now - d.2 < 2.2);
        if copied {
            ui.ctx.request_repaint_after(Duration::from_millis(200))
        }
        let enabled = ui.enabled;
        ui.enabled &= ready;
        let mut way = None;
        let (label, sign) = if copied { (tr("Copied"), Icon::Check) } else { (tr("Copy picture"), Icon::Copy) };
        if button(ui, "share-copy", sub(a, 0., foot, a.width(), 42.), label, Some(sign), 15., Tone::Main, true) {
            way = Some(Way::Copy)
        }
        if button(ui, "share-save", sub(a, 0., foot + 50., a.width(), 42.), tr("Save picture"), Some(Icon::Download), 15., Tone::Main, false) {
            way = Some(Way::Save)
        }
        ui.enabled = enabled;
        if let Some(way) = way {
            s.busy = Some(way);
            self.jobs.card(s.card.clone(), s.shape, s.dress, s.shot.clone(), way)
        }
        close
    }
}
/// Lyrics have notes where nobody sings.
fn lines_empty(words: &str) -> bool {
    !words.chars().any(char::is_alphanumeric)
}

/// Makes the file. `None` means that nobody wanted it after all.
pub fn deliver(card: &Card, shape: Shape, dress: Dress, shot: Option<&Shot>, way: Way, language: Language) -> Option<bool> {
    let img = paint(card, shape, dress, shot, language);
    match (way, img) {
        (_, Err(_)) => Some(false),
        (Way::Copy, Ok(img)) => Some(lay_out(img)),
        (Way::Save, Ok(img)) => {
            let name: String = format!("{} - {}", card.names, card.title).chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { ' ' } else { c }).take(120).collect();
            let name = name.trim_matches([' ', '-', '.']).to_owned();
            let path = native::save_picture(&format!("{name}.png"))?;
            Some(img.save_with_format(path, image::ImageFormat::Png).is_ok())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_are_chosen_next_to_each_other() {
        assert_eq!(pick((0, 0), 5), (5, 1));
        assert_eq!(pick((5, 1), 6), (5, 2));
        assert_eq!(pick((5, 2), 4), (4, 3));
        assert_eq!(pick((4, 3), 6), (4, 2), "the last one is taken off");
        assert_eq!(pick((4, 3), 4), (5, 2), "and so is the first one");
        assert_eq!(pick((4, 4), 8), (8, 1), "more than four begin anew");
        assert_eq!(pick((4, 1), 4), (4, 1), "one is always chosen");
        assert!(lines_empty("♪ ♪") && !lines_empty("Oh"));
    }
}
