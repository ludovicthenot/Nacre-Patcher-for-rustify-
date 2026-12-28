//! The equalizer in the progress bar: the sound that plays right now, from
//! bass on the left to treble on the right, in the style picked on the page of
//! Nacre Patcher.
use rust_glass::paint::{Feather, Knot};
use rustify_player::EQ_BANDS;
use super::*;
use look::smooth;
use rust_glass::Painter;

mod designs;

pub const BANDS: usize = 40;
/// How far below the loudest band a sound still shows, as a part of the 78 dB
/// the analyser covers.
const RANGE: f32 = 0.40;
/// Music gets quieter towards the treble. This lifts it to an even picture.
const TILT: f32 = 0.27;
/// Seconds a cap stays up before it falls.
const HOLD: f32 = 0.16;

pub const ROSE: Color = Color::hex(0xff9ec4);
pub const MINT: Color = Color::hex(0x8dffd0);
pub const SKY: Color = Color::hex(0x8fb8ff);
pub const PEARL: Color = Color::hex(0xf1ebfa);

/// The choices of the person, as positions in their lists.
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Style {
    pub shape: usize,
    pub color: usize,
    pub bars: usize,
    pub height: usize,
    pub speed: usize,
    pub cursor: usize,
    pub size: usize,
}
impl Default for Style {
    fn default() -> Self {
        Self { shape: MIRROR, color: 0, bars: 1, height: 1, speed: 1, cursor: WAVE, size: 1 }
    }
}
pub const MIRROR: usize = 0;
pub const COLUMNS: usize = 1;
pub const CURVE: usize = 2;
pub const LINE: usize = 3;

pub const BEADS: usize = 4;
pub const DOTS: usize = 5;
pub const RIBBON: usize = 6;
pub const COMET: usize = 7;
pub const BLOCKS: usize = 8;
pub const STRINGS: usize = 9;
pub const RINGS: usize = 10;
pub const HELIX: usize = 11;
pub const LIQUID: usize = 12;
pub const AURORA: usize = 13;
pub const CASSETTE: usize = 14;
pub const GRASS: usize = 15;
pub const STARS: usize = 16;
pub const STEPS: usize = 17;
pub const MAGNET: usize = 18;
pub const ZIPPER: usize = 19;
pub const DOMINOES: usize = 20;
pub const SPRING: usize = 21;
pub const SILK: usize = 22;
pub const PIANO: usize = 23;
pub const PAPER: usize = 24;
pub const RAIN: usize = 25;
pub const BLOSSOM: usize = 26;
pub const CANDLES: usize = 27;
pub const SKYLINE: usize = 28;
pub const SHOAL: usize = 29;
pub const TUNER: usize = 30;
pub const DUNES: usize = 31;
pub const ASCII: usize = 32;

/// All designs in their order.
pub fn names() -> [&'static str; 33] {
    [
        tr("Mirror"),
        tr("Columns"),
        tr("Curve"),
        tr("Line"),
        tr("Beads"),
        tr("Dots"),
        tr("Ribbon"),
        tr("Comet"),
        tr("Blocks"),
        tr("Strings"),
        tr("Rings"),
        tr("Helix"),
        tr("Liquid"),
        tr("Aurora"),
        tr("Cassette"),
        tr("Grass"),
        tr("Stars"),
        tr("Steps"),
        tr("Magnet"),
        tr("Zipper"),
        tr("Dominoes"),
        tr("Spring"),
        tr("Silk"),
        tr("Piano"),
        tr("Folded paper"),
        tr("Rain"),
        tr("Blossom"),
        tr("Candles"),
        tr("Town"),
        tr("Shoal"),
        tr("Tuner"),
        tr("Dunes"),
        "ASCII",
    ]
}

const WAVE: usize = 0;
const DROP: usize = 1;
pub const PICTURE: usize = 2;

/// What a beat sends along the track. It ends when the next one starts.
#[derive(Clone, Copy)]
struct Ripple {
    age: f32,
    strength: f32,
    life: f32,
    /// How many beats came before it, and the seconds since then. The age hurries in quiet music,
    /// which nothing that falls may do.
    nth: u32,
    since: f32,
}
impl Default for Ripple {
    fn default() -> Self {
        Self { age: 0., strength: 0., life: 0.5, nth: 0, since: 0. }
    }
}
impl Ripple {
    /// Distance from the cursor in points, and what is left of its height.
    fn now(&self) -> (f32, f32) {
        let left = 1. - (self.age / self.life).min(1.);
        (8. + 140. * (1. - left * left), self.strength * left.powf(1.2))
    }
}

/// Where the bar passes from one slider of the equalizer to the next, in Hz.
/// Each slider moves its own sixth of the bar.
const SLIDERS: [f32; EQ_BANDS + 1] = [32., 115., 245., 630., 1550., 6000., 16000.];
/// Bands of the bar below about 150 Hz.
const BASS: usize = 9;

/// Edges of the bands in Hz. Even steps in the bass, where the analyser cannot
/// see finer, and ever wider ones above, the way ears hear.
pub fn edges() -> [f32; BANDS + 1] {
    std::array::from_fn(|i| {
        let at = (i * EQ_BANDS) as f32 / BANDS as f32;
        let n = (at as usize).min(EQ_BANDS - 1);
        let (low, high, part) = (SLIDERS[n], SLIDERS[n + 1], at - n as f32);
        if n == 0 {
            low + (high - low) * part
        } else {
            low * (high / low).powf(part)
        }
    })
}
/// What TILT adds to each band, by its pitch.
fn lift() -> [f32; BANDS] {
    let e = edges();
    std::array::from_fn(|i| TILT * (1. + (e[i] - 40.).max(0.) / 143.).ln() / 4.6)
}

pub struct Meter {
    /// What the analyser says, 0 to 1 for each band.
    pub raw: [f32; BANDS],
    levels: [f32; BANDS],
    caps: [f32; BANDS],
    held: [f32; BANDS],
    top: f32,
    /// Jumps up on every beat and falls until the next.
    kick: f32,
    /// Grows with time, faster in loud music. Threads and strings swing on it.
    turn: f32,
    ripples: [Ripple; 4],
    /// 1 while there is sound of this device to show.
    pub live: f32,
}
impl Default for Meter {
    fn default() -> Self {
        Self {
            raw: [0.; BANDS],
            levels: [0.; BANDS],
            caps: [0.; BANDS],
            held: [0.; BANDS],
            top: 0.7,
            kick: 0.,
            turn: 0.,
            ripples: Default::default(),
            live: 0.,
        }
    }
}
impl Meter {
    /// Moves the picture towards the sound. Quiet songs fill it like loud ones.
    pub fn follow(&mut self, dt: f32, speed: usize) {
        let lift = lift();
        let tilted = |i: usize| {
            let v = self.raw[i];
            (v + lift[i]) * smooth((v - 0.02) / 0.10)
        };
        let now: [f32; BANDS] = std::array::from_fn(tilted);
        let loudest = now.iter().fold(0.42, |a: f32, &b| a.max(b));
        let ease = |seconds: f32| 1. - (-dt / seconds).exp();
        self.top += (loudest - self.top) * ease(if loudest > self.top { 0.12 } else { 2.5 });
        let (rise, fall) = [(0.030, 0.17), (0.012, 0.055), (0.005, 0.045)][speed.min(2)];
        for (i, v) in now.into_iter().enumerate() {
            let target = ((v - self.top) / RANGE + 1.).clamp(0., 1.).powf(1.5);
            let level = &mut self.levels[i];
            *level += (target - *level) * ease(if target > *level { rise } else { fall });
            if *level >= self.caps[i] {
                self.caps[i] = *level;
                self.held[i] = 0.;
            } else {
                self.held[i] += dt;
                let falling = (self.held[i] - HOLD).max(0.);
                self.caps[i] = (self.caps[i] - falling * 2.4 * dt).max(*level);
            }
        }
        // Waves do not outlive the bass that sent them.
        let bass = self.levels[..BASS].iter().sum::<f32>() / BASS as f32;
        let hurry = 1. + 2. * (1. - smooth(bass / 0.3));
        for r in &mut self.ripples {
            r.age += dt * hurry;
            r.since += dt;
        }
        self.turn = (self.turn + dt * (1.2 + 2.6 * bass)) % (200. * std::f32::consts::PI);
        // Down to a tenth shortly before the next beat.
        self.kick *= (-dt * hurry * 2.4 / self.ripples[0].life).exp();
    }
    /// A beat: the cursor jumps and sends a ripple. `period` is the time to
    /// the next beat in seconds.
    pub fn strike(&mut self, strength: f32, period: f32) {
        self.kick = self.kick.max(strength);
        self.ripple(strength, (period * 0.85).clamp(0.3, 0.6));
    }
    /// Sends a ripple from the cursor, in place of the oldest one.
    pub fn ripple(&mut self, strength: f32, life: f32) {
        let nth = self.ripples[0].nth.wrapping_add(1);
        self.ripples.rotate_right(1);
        self.ripples[0] = Ripple { age: 0., strength, life, nth, since: 0. };
    }
    pub fn rest(&mut self) {
        *self = Self { raw: self.raw, ..Default::default() };
    }
    /// The last kick, 1 the moment it is heard.
    pub fn kick(&self) -> f32 {
        self.kick * self.live
    }
    /// Loudness of one of `of` equal parts of the bar, from the bass up.
    pub fn part(&self, n: usize, of: usize) -> f32 {
        let part = &self.levels[n * BANDS / of..(n + 1) * BANDS / of];
        part.iter().sum::<f32>() / part.len().max(1) as f32 * self.live
    }
    /// The picture for the bar in the player.
    pub fn shape(&self) -> Shape {
        Shape {
            beat: self.kick * self.live,
            awake: self.live,
            turn: self.turn,
            ripples: self.ripples.map(|r| Ripple { strength: r.strength * self.live, ..r }),
            levels: self.levels.map(|v| v * self.live),
            caps: self.caps.map(|v| v * self.live),
        }
        .with_beat()
    }
    /// The picture for a preview, which also shows something in silence.
    pub fn sample(&self) -> Shape {
        let still = |i: usize| {
            let u = i as f32 / BANDS as f32;
            let hills = 0.52 + 0.30 * (u * 17. + 1.).sin() + 0.18 * (u * 41.).sin();
            (hills * (1. - 0.35 * u)).clamp(0.08, 1.)
        };
        let part = |v: &[f32; BANDS], up: f32| {
            std::array::from_fn(|i| (still(i) + up) * (1. - self.live) + v[i] * self.live)
        };
        let mut ripples = self.ripples;
        if self.live < 0.5 {
            ripples = [Ripple { age: 0.12, strength: 0.7, since: 0.2, ..Default::default() }, Ripple::default(), Ripple::default(), Ripple::default()];
        }
        Shape { beat: 0.5 + (self.kick - 0.5) * self.live, awake: 1., turn: self.turn, ripples, levels: part(&self.levels, 0.), caps: part(&self.caps, 0.10) }
            .with_beat()
    }
}

/// Loudness and caps of all bands at one moment.
#[derive(Clone, Copy)]
pub struct Shape {
    levels: [f32; BANDS],
    caps: [f32; BANDS],
    /// Loudness of the bass, which moves the cursor.
    beat: f32,
    /// 1 while there is sound to show.
    awake: f32,
    turn: f32,
    ripples: [Ripple; 4],
}
impl Shape {
    fn with_beat(mut self) -> Self {
        self.beat = 0.3 * self.levels[..BASS].iter().sum::<f32>() / BASS as f32 + 0.7 * self.beat;
        self
    }
}

/// A smooth line through all bands. `u` runs from 0 to 1.
fn along(v: &[f32; BANDS], u: f32) -> f32 {
    let x = (u * BANDS as f32 - 0.5).clamp(0., (BANDS - 1) as f32);
    let i = (x as usize).min(BANDS - 2);
    let t = x - i as f32;
    let at = |n: isize| v[(i as isize + n).clamp(0, BANDS as isize - 1) as usize];
    let (a, b, c, d) = (at(-1), at(0), at(1), at(2));
    let bend = 2. * b + (c - a) * t + (2. * a - 5. * b + 4. * c - d) * t * t
        + (3. * (b - c) + d - a) * t * t * t;
    (bend * 0.5).clamp(0., 1.)
}

/// Lets a height grow ever slower above 0.7, so no top is cut off flat.
fn soft(v: f32) -> f32 {
    if v < 0.7 { v } else { 0.7 + 0.5 * ((v - 0.7) / 0.5).tanh() }
}

/// The picture lies down a little at both ends of the track.
fn ends(a: Rect, x: f32) -> f32 {
    0.4 + 0.6 * smooth((x - a.left()) / 16.) * smooth((a.right() - x) / 16.)
}

/// The colour of the part that was played.
#[derive(Clone, Copy)]
pub enum Tint {
    Plain(Color),
    Pearl,
}
impl Tint {
    pub fn at(self, u: f32) -> Color {
        match self {
            Self::Plain(c) => c,
            Self::Pearl if u < 0.5 => ROSE.lerp(SKY, u * 2.),
            Self::Pearl => SKY.lerp(MINT, u * 2. - 1.),
        }
    }
}

/// A colour of a cover, made bright enough for a thin bar on dark glass.
pub fn bright(c: Color) -> Color {
    let (hue, sat, _) = c.to_hsv();
    // Greys stay grey, every other colour is told apart from white.
    let sat = if sat < 0.08 { sat } else { sat.clamp(0.42, 0.64) };
    Color::from_hsv(hue, sat, 0.97)
}

pub struct Look {
    pub style: Style,
    pub tint: Tint,
    /// Highest reach above the middle of the track, in points.
    pub reach: f32,
    pub ppp: f32,
    pub picture: Option<(ImageId, f32)>,
    /// How far the cursor has left its crest behind while it is moved.
    pub pull: f32,
    /// 0 to 1 while the pointer is over the bar.
    pub near: f32,
    /// Middle of the play button above the bar, which the cursor must not hit.
    pub button: Option<f32>,
    /// How far the cursor may reach above the track.
    pub room: f32,
    /// The design that was there before, and how far this one has replaced it.
    pub before: Option<(usize, f32)>,
}
/// Seconds one design needs to turn into another.
const TURN: f64 = 0.85;
/// Remembers the design under `id` and says what it turns from.
pub fn turning(ctx: &mut Context, id: Id, shape: usize) -> Option<(usize, f32)> {
    let (mut old, mut new, mut since) = ctx.try_get::<(usize, usize, f64)>(id).unwrap_or((shape, shape, f64::NEG_INFINITY));
    if new != shape {
        (old, new, since) = (new, shape, ctx.time);
    }
    ctx.set(id, (old, new, since));
    let q = ((ctx.time - since) / TURN) as f32;
    if q >= 1. || ctx.theme.reduce_motion {
        return None;
    }
    ctx.request_repaint();
    Some((old, q.max(0.)))
}
/// The part of the track a design is drawn in while it turns into another. It
/// lies down at the seam.
#[derive(Clone, Copy)]
struct Part {
    left: f32,
    right: f32,
    /// Whether the left and the right edge are seams.
    seams: [bool; 2],
}
impl Part {
    fn gate(&self, x: f32) -> f32 {
        let far = |on: bool, d: f32| if on { smooth(d / 34.) } else { 1. };
        far(self.seams[0], x - self.left) * far(self.seams[1], self.right - x)
    }
}
impl Look {
    fn cursor_kind(&self) -> usize {
        match self.style.cursor {
            PICTURE.. if self.picture.is_none() => DROP,
            n => n.min(PICTURE),
        }
    }

    /// Draws the track in `a`, played up to `px`, and the cursor. `lift` runs
    /// to 1 while the cursor is held.
    ///
    /// The cursor is a crest in the sound itself. Every kick sends a ripple
    /// from it along the track, and a drop comes out of it for the hand.
    pub fn draw(&self, p: &mut Painter, a: Rect, px: f32, lift: f32, shape: &Shape) {
        // The reels of the cassette stand beside the track.
        let (first, last) = (a.left() - 30., a.right() + 30.);
        let whole = Part { left: first, right: last, seams: [false; 2] };
        let Some((old, q)) = self.before else { return self.paint(p, a, px, lift, shape, whole, true) };
        // A wave runs from the cursor to both ends. Behind it is the new one.
        let q = smooth(q);
        let reach = (px - first).max(last - px) * q;
        let (l, r) = (px - reach, px + reach);
        let before = Look { style: Style { shape: old, ..self.style }, before: None, ..*self };
        if l > first {
            before.paint(p, a, px, lift, shape, Part { left: first, right: l, seams: [false, true] }, false);
        }
        if r < last {
            before.paint(p, a, px, lift, shape, Part { left: r, right: last, seams: [true, false] }, false);
        }
        let new = Part { left: l.max(first), right: r.min(last), seams: [l > first, r < last] };
        self.paint(p, a, px, lift, shape, new, true);
        // Two sparks of the drop ride on the wave.
        for x in [l, r] {
            let end = smooth((x - a.left()) / 26.) * smooth((a.right() - x) / 26.);
            let alpha = end * smooth(reach / 24.);
            if alpha > 0.01 {
                let c = vec2(x, a.center().y);
                p.shadow(Rect::from_center_size(c, vec2(9., 15.)), Corner::Capsule, 11., self.tint.at(((x - a.left()) / a.width()).clamp(0., 1.)).fade(0.65 * alpha));
                pearl(p, c, vec2(8.5, 5.), 0.8, alpha);
            }
        }
    }

    /// One design in one part of the track, and the cursor if `hand` is set.
    #[allow(clippy::too_many_arguments)]
    fn paint(&self, p: &mut Painter, a: Rect, px: f32, lift: f32, shape: &Shape, part: Part, cursor: bool) {
        let reach = self.reach * [0.60, 0.84, 1.08][self.style.height.min(2)];
        let kind = self.cursor_kind();
        let hand = self.near.max(lift);
        // The wave is a cursor without a drop, also in silence. It only comes for the hand.
        let out = if kind == WAVE { hand } else { 1. };

        let ripple = |x: f32| {
            // The koi leap instead.
            if self.style.shape == SHOAL {
                return 0.;
            }
            let d = (x - px).abs();
            let part = |r: &Ripple| {
                let (front, height) = r.now();
                height * (-((d - front) / 10.).powi(2)).exp()
            };
            shape.ripples.iter().map(part).sum::<f32>().min(1.)
        };
        // The crest arrives after a drop that is pulled away.
        let height = shape.awake * (0.30 + 0.45 * shape.beat) + 0.22 * hand;
        let crest = |x: f32| (-((x - px + self.pull) / 13.).powi(2)).exp();
        let rides = !matches!(self.style.shape, MIRROR | DOTS | RINGS);
        let level = |v: &[f32; BANDS], x: f32| {
            // The mirror parts around the drop. On everything else it rides.
            let open = if rides { 1. } else { 1. - 0.85 * out * (1. - smooth(((x - px).abs() - 8.) / 9.)) };
            let u = (x - a.left()) / a.width();
            let sound = along(v, u) * ends(a, x);
            soft(sound + height * crest(x) + 0.5 * ripple(x)) * open * part.gate(x)
        };
        let cy = a.center().y;
        let top = |x: f32| match self.style.shape {
            COLUMNS => {
                let near = level(&shape.levels, x - 3.) + level(&shape.levels, x) + level(&shape.levels, x + 3.);
                cy + 2.6 - (reach + 2.6) * near / 3. + 3. * (1. - shape.awake)
            }
            BEADS => cy + 5. * shape.awake - (reach + 4.) * level(&shape.levels, x),
            CURVE => cy + 5. - (reach + 5.) * level(&shape.levels, x),
            LINE => cy - reach * (height * crest(x) + 0.5 * ripple(x)) * ends(a, x) * part.gate(x),
            AURORA => cy + 5. - 4.5 * shape.beat * out,
            RAIN => cy + 5. - 4.5 * shape.beat * out,
            STEPS => cy + 5. - (reach + 5.) * level(&shape.levels, x),
            GRASS => cy + 5. * (1. - shape.awake) - 4.5 * shape.beat * out,
            _ => cy - 4.5 * shape.beat * out,
        };
        let color = |x: f32| {
            let u = ((x - a.left()) / a.width()).clamp(0., 1.);
            let c = self.tint.at(u);
            // The ripple carries light, and the crest is nearly white.
            let rest = match self.style.shape {
                MIRROR | COLUMNS | BEADS | DOTS | BLOCKS => pale(0.30),
                RINGS | STARS | AURORA | MAGNET | DOMINOES | RAIN | BLOSSOM | CANDLES | SKYLINE | TUNER | SILK | PAPER => pale(0.42),
                SHOAL => pale(0.62),
                ASCII => pale(0.46),
                PIANO => pale(0.24),
                _ => groove(0.48),
            };
            let ahead = rest.lerp(c, 0.9 * ripple(x));
            let played = ((px - x) / 3. + 0.5).clamp(0., 1.);
            let white = 0.85 * crest(x) * shape.awake.max(hand) + 0.5 * ripple(x) * played;
            ahead.lerp(c, played).lerp(text_color(), white.min(0.9))
        };

        let glow = self.tint.at(((px - a.left()) / a.width()).clamp(0., 1.));
        let halo = vec2(20., 2. * reach * (0.35 + 0.65 * height.min(1.)));
        // The track comes out of nothing and goes back into it. Only the reels
        // of the cassette are real ends.
        let far = (a.width() * 0.16).min(52.);
        let feather = match self.style.shape {
            CASSETTE => Feather::default(),
            _ => Feather { left: far, right: far, ..Default::default() },
        };
        let around = Rect::from_center_size(a.center(), vec2(a.width() + if self.style.shape == CASSETTE { 60. } else { 6. }, 120.));
        let mut around = around;
        let mut feather = feather;
        // At a seam the design ends softly there instead.
        // Near the end of the track it takes over the fade of the track.
        if part.seams[0] && part.left > around.min.x {
            feather.left = (feather.left - (part.left - around.min.x)).max(10.);
            around.min.x = part.left;
        }
        if part.seams[1] && part.right < around.max.x {
            feather.right = (feather.right - (around.max.x - part.right)).max(10.);
            around.max.x = part.right;
        }
        if around.width() < 1. {
            return;
        }
        let mask = p.add_mask(around, 0., false, feather);
        p.with_mask(mask, |p| {
            if cursor {
                p.shadow(
                    Rect::from_center_size(vec2(px - self.pull, cy), halo),
                    Corner::Capsule,
                    12.,
                    glow.fade((0.42 * height).min(0.4)),
                );
            }
            match self.style.shape {
                MIRROR | COLUMNS => {
                    let bar = |x: f32| (level(&shape.levels, x), color(x));
                    self.bars(p, a, reach, bar, |x| level(&shape.caps, x));
                }
                CURVE => self.curve(p, a, top, color),
                BEADS => self.beads(p, a, px, if kind == PICTURE { 0. } else { out }, |x| level(&shape.levels, x), top, color),
                DOTS => self.dots(p, a, reach, |x| level(&shape.levels, x), color),
                RIBBON => self.ribbon(p, a, reach, shape.turn, |x| level(&shape.levels, x), color),
                COMET => self.comet(p, a, px, reach, shape, |x| level(&shape.levels, x), color),
                BLOCKS => self.blocks(p, a, px, reach, |x| level(&shape.levels, x), color),
                STRINGS => self.strings(p, a, reach, shape, |x| height * crest(x) + 0.7 * ripple(x), color),
                RINGS => self.rings(p, a, reach, |x| level(&shape.levels, x), color),
                HELIX => self.helix(p, a, reach, shape.turn, |x| level(&shape.levels, x), color),
                LIQUID => self.liquid(p, a, px, reach, shape, |x| level(&shape.levels, x)),
                AURORA => self.aurora(p, a, reach, shape.turn, |x| level(&shape.levels, x), color),
                CASSETTE => self.cassette(p, a, px, reach, shape, |x| level(&shape.levels, x), color),
                GRASS => self.grass(p, a, reach, shape.turn, |x| level(&shape.levels, x), color),
                STARS => self.stars(p, a, reach, shape, |x| level(&shape.levels, x), color),
                STEPS => self.steps(p, a, reach, |x| level(&shape.levels, x), color),
                MAGNET => self.magnet(p, a, px, reach, shape.turn, |x| level(&shape.levels, x), ripple, color),
                ZIPPER => self.zipper(p, a, px, reach, shape, |x| level(&shape.levels, x), color),
                DOMINOES => self.dominoes(p, a, px, reach, shape.turn, |x| level(&shape.levels, x), color),
                SPRING => self.spring(p, a, px, reach, shape.turn, |x| level(&shape.levels, x), ripple, color),
                SILK => self.silk(p, a, reach, shape, |x| level(&shape.levels, x), color),
                PIANO => self.piano(p, a, reach, |x| level(&shape.levels, x), color),
                PAPER => self.paper(p, a, reach, |x| level(&shape.levels, x), color),
                RAIN => self.rain(p, a, reach, shape, |x| level(&shape.levels, x), ripple, color),
                BLOSSOM => self.blossom(p, a, px, reach, shape, |x| level(&shape.levels, x), color),
                CANDLES => self.candles(p, a, px, reach, shape, |x| level(&shape.levels, x), color),
                SKYLINE => self.skyline(p, a, reach, |x| level(&shape.levels, x), color),
                SHOAL => self.shoal(p, a, px, reach, shape, |x| level(&shape.levels, x), color),
                TUNER => self.tuner(p, a, px, reach, shape, |x| level(&shape.levels, x), color),
                DUNES => self.dunes(p, a, reach, shape, |x| level(&shape.levels, x), color),
                ASCII => self.ascii(p, a, px, reach, shape, |x| level(&shape.levels, x), ripple, color),
                // A string that the kick plucks.
                _ if shape.awake > 0.01 || hand > 0.01 => stroke(p, a, 3.4, top, color),
                _ => self.line(p, a, px),
            }
        });
        if cursor && out > 0.02 {
            self.drop(p, kind, vec2(px, top(px)), cy, out, lift, shape.beat, [top(px - 5.), top(px + 5.)]);
        }
    }

    /// The part of the cursor for the hand: a drop of nacre or a picture.
    #[allow(clippy::too_many_arguments)]
    fn drop(&self, p: &mut Painter, kind: usize, at: Vec2, cy: f32, out: f32, lift: f32, beat: f32, sides: [f32; 2]) {
        let grown = [0.8, 1., 1.3][self.style.size.min(2)] * (1. + 0.14 * lift);
        // Speed pulls it long and thin, a kick swells it.
        let speed = (self.pull.abs() / 40.).min(1.);
        let pulled = vec2(1. + 0.45 * speed, 1. - 0.22 * speed);
        let size = match self.picture {
            Some((_, aspect)) if kind == PICTURE => {
                vec2(aspect.min(1.), (1. / aspect).min(1.)) * (24. * grown * (0.94 + 0.22 * beat))
            }
            _ => pulled * (12.5 * grown * out * (0.94 + 0.30 * beat)),
        };
        let y = match self.style.shape {
            CURVE if kind != PICTURE => at.y,
            COLUMNS | CURVE | BEADS => at.y - size.y * 0.5 + 1.,
            _ => at.y,
        };
        let above = self.button.map_or(self.room, |x| {
            18. + (self.room - 18.) * smooth(((at.x - x).abs() - 20. - size.x * 0.5) / 14.)
        });
        let c = vec2(at.x, y.max(cy - above + size.y * 0.5));
        if let (PICTURE, Some((image, _))) = (kind, self.picture) {
            let slope = if self.style.shape == MIRROR { 0. } else { ((sides[1] - sides[0]) / 10.).atan() * 0.5 };
            let lean = (self.pull / 70.).clamp(-0.5, 0.5);
            p.image_rolled(Rect::from_center_size(c, size), image, Color::WHITE, lean + slope);
            return;
        }
        // What stays behind when it is pulled away: a neck that gets thinner.
        let tail = c - vec2(self.pull * 0.8, 0.);
        if speed > 0.04 {
            const PARTS: usize = 14;
            let neck: [Knot; PARTS + 1] = std::array::from_fn(|k| {
                let t = k as f32 / PARTS as f32;
                Knot::new(c.lerp(tail, t), size.y * 0.86 * (1. - t).powf(1.7), PEARL.fade(1. - t * t))
            });
            p.path(&neck);
        }
        pearl(p, c, size, 0.9 * grown * out, out);
    }

    fn line(&self, p: &mut Painter, a: Rect, px: f32) {
        p.fill(a, Corner::Capsule, pale(0.24));
        let played = rect(a.left(), a.top(), (px - a.left()).max(a.height()), a.height());
        let end = (played.width() / a.width()).min(1.);
        p.gradient(played, Corner::Capsule, self.tint.at(0.), self.tint.at(end), vec2(1., 0.));
    }

    /// `bar` gives height and colour at a place, `cap` the height of its cap.
    fn bars(&self, p: &mut Painter, a: Rect, reach: f32, bar: impl Fn(f32) -> (f32, Color), cap: impl Fn(f32) -> f32) {
        let (pitch, w) = [(4.6, 2.4), (6.6, 3.4), (9.6, 5.4)][self.style.bars.min(2)];
        let n = ((a.width() + pitch - w) / pitch).floor().max(1.);
        // Stretch the gaps, so the last bar ends where the track ends.
        let step = if n > 1. { (a.width() - w) / (n - 1.) } else { 0. };
        let base = a.center().y + 6.;
        for i in 0..n as usize {
            let x = a.left() + i as f32 * step;
            let mid = x + w * 0.5;
            let (v, c) = bar(mid);
            let columns = self.style.shape == COLUMNS;
            let b = if columns {
                let h = w + (reach + 6. - w) * v;
                rect(x, base - h, w, h)
            } else {
                Rect::from_center_size(vec2(mid, a.center().y), vec2(w, w + (2. * reach - w).max(0.) * v))
            };
            p.gradient(b, Corner::Capsule, c.lerp(Color::WHITE, 0.24 * v.min(1.)), c, vec2(0., 1.));
            if columns {
                let cap = cap(mid);
                let y = base - w - (reach + 6. - w) * cap - 3.4;
                let shown = smooth((cap - 0.04) / 0.10);
                p.fill(rect(x, y, w, 1.6), Corner::Capsule, c.lerp(Color::WHITE, 0.45).fade(shown));
            }
        }
    }

    fn curve(&self, p: &mut Painter, a: Rect, top: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let foot = a.center().y + 9.;
        // Whole pixels, so the slices meet without a seam.
        let wide = 2. / self.ppp;
        let start = (a.left() * self.ppp).round() / self.ppp;
        for i in 0..(a.width() / wide) as usize {
            let x = start + i as f32 * wide;
            let mid = x + wide * 0.5;
            let c = color(mid);
            let b = Rect { min: vec2(x, top(mid)), max: vec2(x + wide, foot) };
            p.gradient(b, 0., c.fade(0.46), c.fade(0.), vec2(0., 1.));
        }
        stroke(p, a, 2.2, top, color);
    }
}

/// A pearl of nacre: three colours look out from under the white, by `off`.
pub fn pearl(p: &mut Painter, c: Vec2, size: Vec2, off: f32, alpha: f32) {
    p.shadow(Rect::from_center_size(c + vec2(0., 1.), size), Corner::Capsule, 5., Color::black(0.45 * alpha));
    for (hue, d) in [(ROSE, vec2(-off, -off * 0.6)), (SKY, vec2(off, off * 0.7)), (MINT, vec2(off * 0.4, -off))] {
        p.fill(Rect::from_center_size(c + d, size), Corner::Capsule, hue.fade(0.9 * alpha.min(1.)));
    }
    p.gradient(Rect::from_center_size(c, size), Corner::Capsule, Color::WHITE.fade(alpha.min(1.)), PEARL.fade(alpha.min(1.)), vec2(0.4, 1.));
}

/// A line along the track, `width` wide.
fn stroke(p: &mut Painter, a: Rect, width: f32, y: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
    wire(p, a.left(), a.right(), 2.5, |_| width, y, color)
}

/// One line between two places of the track, with a knot every `step` points.
fn wire(p: &mut Painter, from: f32, to: f32, step: f32, width: impl Fn(f32) -> f32, y: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
    if to <= from {
        return;
    }
    let steps = ((to - from) / step).ceil().max(1.) as usize;
    let knot = |i: usize| {
        let x = from + (to - from) * i as f32 / steps as f32;
        Knot::new(vec2(x, y(x)), width(x), color(x))
    };
    // Where nothing bends one long piece is enough.
    let alike = |a: &Knot, b: &Knot| {
        let (c, d) = (a.color, b.color);
        (a.at.y - b.at.y).abs() < 0.02
            && (a.width - b.width).abs() < 0.02
            && (c.r - d.r).abs() + (c.g - d.g).abs() + (c.b - d.b).abs() + (c.a - d.a).abs() < 0.02
    };
    let mut knots = Vec::with_capacity(steps + 1);
    knots.push(knot(0));
    let (mut now, mut kept) = (knot(1.min(steps)), 0);
    for i in 1..=steps {
        let next = knot((i + 1).min(steps));
        let last = &knots[knots.len() - 1];
        if i == steps || i - kept >= 60 || !alike(last, &now) || !alike(last, &next) {
            knots.push(now);
            kept = i;
        }
        now = next;
    }
    p.path(&knots);
}

impl Desk {
    /// How the bar looks now. A new cover fades to its colour.
    pub fn bar_look(&mut self, ctx: &mut Context, reach: f32) -> Look {
        let style = self.extra.bar;
        let tint = match style.color {
            1 => {
                let song = self.audio.now_playing.as_ref();
                let c = song.and_then(|t| t.color.or_else(|| self.art.color(&t.art)));
                let c = c.map_or(accent_color(), |c| bright(Color::hex(c)));
                let mut part = |key: &str, v: f32| {
                    ctx.animate(Id::new(("bar-tint", key)), v, Tuning::new(0.7, 1.))
                };
                Tint::Plain(Color::rgb(part("r", c.r), part("g", c.g), part("b", c.b)))
            }
            2 => Tint::Pearl,
            _ => Tint::Plain(accent_color()),
        };
        let picture = if style.cursor == PICTURE { self.cursor_picture(ctx) } else { None };
        let ppp = ctx.pixels_per_point;
        Look { style, tint, reach, ppp, picture, pull: 0., near: 0., button: None, room: 30., before: None }
    }

    /// The part of the Nacre Patcher page that sets the bar up.
    pub fn bar_settings(&mut self, ui: &mut Ui) {
        heading(ui, tr("Progress bar"));
        para(
            ui,
            tr("The bar in the player shows the sound of this device, from bass on the left to treble on the right."),
        );
        self.bar_card(ui);
        let chosen = self.extra.bar.shape;
        ui.space(2.);

        let mut bar = self.extra.bar;
        let enabled = ui.enabled;
        let lists: [(&str, &str, &mut usize, [&str; 3], bool); 4] = [
            ("bar-color", tr("Color"), &mut bar.color, [tr("Green"), tr("Artwork"), tr("Pearl")], true),
            ("bar-height", tr("Height"), &mut bar.height, [tr("Low"), tr("Medium"), tr("High")], true),
            ("bar-width", tr("Bars"), &mut bar.bars, [tr("Fine"), tr("Normal"), tr("Wide")], matches!(chosen, MIRROR | COLUMNS | BEADS | DOTS | BLOCKS | RINGS | GRASS | STARS | STEPS | MAGNET | DOMINOES | PIANO | PAPER | RAIN | BLOSSOM | CANDLES | SKYLINE | SHOAL | TUNER | ASCII)),
            ("bar-speed", tr("Movement"), &mut bar.speed, [tr("Calm"), tr("Normal"), tr("Lively")], chosen != LINE),
        ];
        for (key, label, value, names, useful) in lists {
            ui.enabled = enabled && useful;
            *value = (*value).min(names.len() - 1);
            let b = nacre::line(ui, label);
            ui.in_rect(key, b, |ui| ui.add(segments(value, &names).width(b.width())));
        }
        ui.enabled = enabled;
        self.extra.bar = bar;
        self.cursor_settings(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(raw: [f32; BANDS], seconds: f32) -> Meter {
        let mut m = Meter { raw, live: 1., ..Default::default() };
        for _ in 0..(seconds * 120.) as usize {
            m.follow(1. / 120., 1);
        }
        m
    }

    #[test]
    fn every_band_has_sound_of_its_own() {
        // One line of the analyser, at the highest usual sample rate.
        let line = 48000. / 4096.;
        for pair in edges().windows(2) {
            assert!(pair[1] - pair[0] >= line, "{pair:?}");
        }
        assert!(edges()[BANDS] > 13000.);
        for (n, hz) in rustify_player::EQ_FREQUENCIES.into_iter().enumerate() {
            let band = edges().windows(2).position(|e| (e[0]..e[1]).contains(&hz)).unwrap();
            assert_eq!(band * EQ_BANDS / BANDS, n, "{hz} Hz is in the part of its slider");
        }
    }

    #[test]
    fn quiet_and_loud_songs_fill_the_bar_alike() {
        let song = |loud: f32| std::array::from_fn(|i| loud - 0.27 * i as f32 / 40. - 0.1 * (i % 3) as f32);
        let (quiet, loud) = (heard(song(0.62), 8.), heard(song(0.92), 8.));
        for (a, b) in quiet.levels.iter().zip(&loud.levels) {
            assert!((a - b).abs() < 0.08, "{a} {b}");
        }
        assert!(loud.levels[3] > 0.9 && loud.levels[5] < 0.7);
        assert!(heard([0.; BANDS], 8.).levels.iter().all(|&v| v < 0.01), "silence lies flat");
    }

    #[test]
    fn a_ripple_is_gone_when_the_next_one_starts() {
        let mut m = heard([0.7; BANDS], 1.);
        for _ in 0..3 {
            m.strike(1., 0.5);
            assert_eq!(m.kick, 1.);
            let (mut before, _) = m.ripples[0].now();
            for _ in 0..60 {
                m.follow(1. / 120., 1);
                let (front, _) = m.ripples[0].now();
                assert!(front >= before, "it only runs outwards");
                before = front;
            }
            assert!(m.ripples.iter().all(|r| r.now().1 < 0.02) && m.kick < 0.15);
        }
    }

    #[test]
    fn everything_rests_soon_after_the_bass_stops() {
        let mut m = heard([0.8; BANDS], 2.);
        m.strike(1., 0.4);
        for _ in 0..12 {
            m.follow(1. / 240., 1);
        }
        assert!(m.ripples[0].now().1 > 0.4);
        m.raw = [0.; BANDS];
        // Just under 0.2 seconds.
        for _ in 0..46 {
            m.follow(1. / 240., 1);
        }
        assert!(m.levels.iter().all(|v| *v < 0.1), "{:?}", m.levels);
        assert!(m.ripples.iter().all(|r| r.now().1 < 0.15) && m.kick < 0.35);
    }

    #[test]
    fn a_cap_waits_and_then_falls() {
        let mut m = heard([0.8; BANDS], 8.);
        let up = m.caps[0];
        m.raw = [0.; BANDS];
        m.follow(0.1, 1);
        assert_eq!(m.caps[0], up);
        for _ in 0..240 {
            m.follow(1. / 120., 1);
        }
        assert!(m.caps[0] < 0.05);
    }

    #[test]
    fn the_line_through_the_bands_hits_them() {
        let v: [f32; BANDS] = std::array::from_fn(|i| (i % 5) as f32 / 5.);
        for i in 0..BANDS {
            assert!((along(&v, (i as f32 + 0.5) / BANDS as f32) - v[i]).abs() < 1e-3);
        }
    }
}
