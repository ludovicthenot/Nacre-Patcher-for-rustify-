//! What lies behind everything in two of the themes: a sky that turns, and ink that runs over the
//! window. Both rest most of the time, and then nothing of them is drawn again.
use super::*;
use rust_glass::{animation::{Spring, Spring2d}, geometry::{lerp, smoothstep}, paint::Knot};
use std::f32::consts::{PI, TAU};

/// How many stars there are with `--stars: 1`.
const STARS: usize = 300;
/// How far the sky turns with the next song, and when another page opens. In radians.
const SONG: f32 = 0.30;
const PAGE: f32 = 0.045;
/// How long a star is seen where it was, in seconds. That makes its trail.
const TRAIL: f32 = 0.16;
/// The unit of the spring that turns the sky: so many points for a radian, or it would rest too soon.
const FAR: f32 = 2000.;

/// In so many seconds one shooting star falls, sometimes with a second one close behind.
const FALLS: f64 = 6.5;
/// A shooting star, all of it said by its number: nothing has to be kept between two of them.
struct Meteor {
    /// When it begins, and how long it is seen.
    at: f64,
    takes: f32,
    /// Where it begins, as a share of the window, and where it goes.
    from: Vec2,
    dir: Vec2,
    far: f32,
    tail: f32,
    width: f32,
}
impl Meteor {
    fn new(n: usize) -> Self {
        // Every third one is followed by another, a little lower.
        let (pair, second) = (n / 2, n % 2 == 1);
        let v = |of: u32| noise(pair, 20 + of);
        let begins = pair as f64 * FALLS + f64::from(v(0)) * (FALLS - 2.6);
        // They come from one side of the sky, as they do in a real night.
        let angle = lerp(2.52, 2.78, v(1)) + if second { 0.03 } else { 0. };
        let shift = if second { vec2(0.09, 0.11) } else { Vec2::ZERO };
        Self {
            at: begins + if second { 0.32 } else { 0. },
            takes: lerp(0.85, 1.25, v(2)),
            from: vec2(lerp(0.42, 1.04, v(3)), lerp(-0.06, 0.34, v(4))) + shift,
            dir: vec2(angle.cos(), angle.sin()),
            far: lerp(0.38, 0.62, v(5)) * if second { 0.7 } else { 1. },
            tail: lerp(200., 340., v(6)) * if second { 0.7 } else { 1. },
            width: lerp(1.9, 2.8, v(7)) * if second { 0.75 } else { 1. },
        }
    }
    fn falls(n: usize) -> bool {
        n % 2 == 0 || noise(n / 2, 31) < 0.34
    }
    /// How far on its way it is, from 0 to 1, none before and after it.
    fn way(&self, time: f64) -> Option<f32> {
        let t = (time - self.at) as f32 / self.takes;
        (0.0..1.0).contains(&t).then_some(t)
    }
}

/// Even noise from 0 to 1 for the `n`th star and one of its properties.
pub fn noise(n: usize, of: u32) -> f32 {
    let mut x = (n as u32).wrapping_mul(0x9e37_79b9) ^ of.wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 15)).wrapping_mul(0x2c1b_3c6d);
    x = (x ^ (x >> 12)).wrapping_mul(0x297a_2d39);
    (x ^ (x >> 15)) as f32 / u32::MAX as f32
}
/// What the sky turns with.
#[derive(Clone, Copy)]
struct Sky {
    song: Id,
    page: Id,
    to: f32,
}
/// The ink on its way over the window.
#[derive(Clone, Copy)]
struct Ink {
    /// The color of the cover it is from.
    cover: Option<u32>,
    from: Color,
    to: Color,
    at: f64,
}
impl Ink {
    /// How much of its way it has gone, from 0 to 1.
    fn way(&self, ctx: &Context) -> f32 {
        if ctx.theme.reduce_motion || self.from == self.to { 1. } else { ((ctx.time - self.at) / RUNS).clamp(0., 1.) as f32 }
    }
}
/// The way from `at` to the farthest corner.
fn farthest(s: Rect, at: Vec2) -> f32 {
    [s.min, s.max, vec2(s.left(), s.bottom()), vec2(s.right(), s.top())].map(|c| (c - at).length()).into_iter().fold(0., f32::max)
}
/// How long the ink needs to the farthest corner.
const RUNS: f64 = 0.95;

/// The tone of a cover for a whole window: its hue, as deep as ink. White words are easy to read on it.
pub fn tone(cover: Color) -> Color {
    let (hue, sat, _) = cover.to_hsv();
    let sat = if sat < look::GREY { sat } else { sat.clamp(0.42, 0.66) };
    Color::from_hsv(hue, sat, 0.185)
}

impl Desk {
    /// A still sky. It turns a little around the song with every new one, and the stars draw their
    /// trails while it does.
    pub fn stars(&mut self, ctx: &mut Context, many: f32) {
        let id = Id::new("sky");
        let (song, page) = (Id::new(self.audio.now_playing.as_ref().map(|t| &t.uri)), Id::new(&self.route));
        let mut sky = ctx.try_get::<Sky>(id).unwrap_or(Sky { song, page, to: 0. });
        if sky.song != song {
            sky.to += SONG * if self.v.bar_sign < 0. { -1. } else { 1. }
        } else if sky.page != page {
            sky.to += PAGE
        }
        (sky.song, sky.page) = (song, page);
        ctx.set(id, sky);
        let at = ctx.animate_vec2(id.with("turn"), vec2(sky.to * FAR, 0.), Tuning::new(1.25, 1.));
        let (turn, speed) = (at.x.value / FAR, at.x.velocity / FAR);
        let trail = if ctx.theme.reduce_motion { 0. } else { (speed * TRAIL).clamp(-0.35, 0.35) };

        let s = ctx.screen;
        // The place of the cover, also while the player is not a column.
        let pole = if self.v.pole == Vec2::ZERO { vec2(s.right() - 196., 236.) } else { self.v.pole };
        let seen = id.with("pole");
        if ctx.try_get::<Spring2d>(seen).is_none() {
            ctx.set(seen, Spring2d::new(pole))
        }
        let pole = ctx.animate_vec2(seen, pole, Tuning::new(0.5, 1.));
        let mid = vec2(pole.x.value, pole.y.value);
        let far = farthest(s, mid);
        let mut p = ctx.background();
        for n in 0..(STARS as f32 * many.clamp(0., 1.)) as usize {
            // Evenly over the disc the sky is, so it is as full after any turn.
            let r = noise(n, 1).sqrt() * far;
            let a = noise(n, 2) * TAU + turn;
            let head = mid + vec2(a.cos(), a.sin()) * r;
            let long = r * trail.abs();
            if !s.expand(long + 4.).contains(head) {
                continue;
            }
            // Many faint ones and a few bright ones, some warmer and some colder.
            let bright = noise(n, 3).powi(4);
            let size = lerp(1.2, 2.9, bright);
            let warm = noise(n, 4);
            // Clear around the song, and faint where the page has its words.
            let clear = lerp(1., 0.62, smoothstep(0.16, 0.5, r / far));
            let color = Color::hex(0xbccbff).lerp(Color::hex(0xffe7c9), warm).fade(clear * lerp(0.34, 1., bright));
            if long < 1.5 {
                p.line(head, head, size, color);
                continue;
            }
            // The light of a star that moves is spread over its way.
            let color = color.fade(lerp(1., 0.75, smoothstep(0., 60., long)));
            let knots = [0., 0.33, 0.66, 1.].map(|k| {
                let a = a - trail * (1. - k);
                Knot { at: mid + vec2(a.cos(), a.sin()) * r, width: size, color: color.fade(k * k) }
            });
            p.path(&knots)
        }
        self.meteors(ctx)
    }
    /// Shooting stars, behind everything else. Between two of them the window rests.
    fn meteors(&self, ctx: &mut Context) {
        let still = self.extra.no_drift || self.extra.reduce || self.extra.eco || ctx.theme.reduce_motion;
        if still || self.v.expanded || self.v.in_game || self.v.on_battery && !self.extra.no_battery_saver || !ctx.input.focused {
            return;
        }
        let (s, now) = (ctx.screen, ctx.time);
        let first = (now / FALLS) as usize * 2;
        for n in (first..first + 4).filter(|n| Meteor::falls(*n)) {
            let m = Meteor::new(n);
            let Some(t) = m.way(now) else {
                if m.at > now {
                    ctx.request_repaint_after(std::time::Duration::from_secs_f64(m.at - now))
                }
                continue;
            };
            ctx.request_repaint();
            // It lights up quickly, and goes out while it still falls.
            let light = smoothstep(0., 0.16, t) * (1. - smoothstep(0.55, 1., t));
            let gone = t * m.far * s.width();
            let head = vec2(s.left() + m.from.x * s.width(), s.top() + m.from.y * s.height()) + m.dir * gone;
            let tail = m.tail.min(gone + 1.) * lerp(1., 0.6, smoothstep(0.6, 1., t));
            let color = Color::hex(0xe6ecff).fade(0.95 * light);
            let mut p = ctx.background();
            let knots = [0., 0.25, 0.5, 0.75, 1.].map(|k: f32| Knot {
                at: head - m.dir * tail * (1. - k),
                width: m.width * lerp(0.25, 1., k),
                color: color.fade(k * k),
            });
            p.path(&knots);
            let glow = Rect::from_center_size(head, Vec2::splat(m.width * 1.4));
            p.shadow(glow, Corner::Capsule, 7., Color::hex(0xa8bdf7).fade(0.5 * light))
        }
    }
    /// The way of the planet: once around the cover from the top in every song. With the next song it
    /// goes the rest of its way and begins again.
    pub fn planet(&mut self, ui: &mut Ui, mid: Vec2, ring: f32, color: Color, shown: f32) {
        #[derive(Clone, Copy)]
        struct Lap {
            song: Id,
            count: f32,
        }
        let id = ui.make_id("planet");
        let song = Id::new(self.audio.now_playing.as_ref().map(|t| &t.uri));
        let mut lap = ui.ctx.try_get::<Lap>(id).unwrap_or(Lap { song, count: 0. });
        if lap.song != song {
            lap = Lap { song, count: lap.count + if self.v.bar_sign < 0. { 0. } else { 1. } }
        }
        ui.ctx.set(id, lap);
        let pos = playback::displayed_progress(self.audio.position_ms, self.audio.duration_ms.max(1), self.v.seek, false);
        // In steps of half a pixel, so that it rests between them and nothing is drawn.
        let step = 0.5 / ui.ctx.pixels_per_point / (ring * TAU).max(1.);
        let to = lap.count + (pos / step).round() * step;
        let at = id.with("at");
        if ui.ctx.try_get::<Spring>(at).is_none() {
            ui.ctx.set(at, Spring::new(to * FAR))
        }
        let gone = ui.ctx.animate(at, to * FAR, Tuning::new(0.7, 1.)) / FAR;
        let part = gone.rem_euclid(1.);
        let kick = self.v.beat.meter.kick();
        let mut p = ui.painter();
        p.stroke(Rect::from_center_size(mid, Vec2::splat(ring * 2.)), Corner::Capsule, 1., Color::white(0.13 * shown));
        // What is behind it shines, and fades towards where it began.
        p.arc(mid, ring, 1.8, -PI * 0.5, part * TAU, color.fade(0.10 * shown), color.fade(0.95 * shown));
        let a = part * TAU - PI * 0.5;
        let c = mid + vec2(a.cos(), a.sin()) * ring;
        let b = Rect::from_center_size(c, Vec2::splat(11. + 2.2 * kick));
        p.shadow(b.expand(2.), Corner::Capsule, 12., color.fade((0.45 + 0.25 * kick) * shown));
        // The dark ring sets it apart from its way.
        p.fill(b.expand(2.), Corner::Capsule, css::active().bg_top.unwrap_or(Color::BLACK).fade(shown));
        p.gradient(b, Corner::Capsule, color.lerp(Color::WHITE, 0.6).fade(shown), color.lerp(Color::BLACK, 0.42).fade(shown), vec2(0.6, 1.))
    }
    /// Gives the window one tone of the cover, for a theme that wants it.
    pub fn dye(&mut self, ctx: &mut Context) {
        let Some(strong) = css::active().dye.filter(|_| !css::spotify()) else {
            return css::set_dye(None);
        };
        let id = Id::new("ink");
        let ground = css::undyed();
        let song = self.audio.now_playing.as_ref().map(|t| t.color.or_else(|| self.art.color(&t.art)));
        let shown = ctx.try_get::<Ink>(id);
        // While the color of a cover is not known yet, the last one stays.
        let cover = song.map_or(Some(None), |c| c.map(Some)).unwrap_or(shown.and_then(|i| i.cover));
        let want = cover.map_or(ground, |c| ground.lerp(tone(Color::hex(c)), strong));
        let mut ink = shown.unwrap_or(Ink { cover, from: want, to: want, at: f64::NEG_INFINITY });
        if ink.cover == cover {
            // Only the theme changes, and that has a fade of its own.
            ink.to = want
        } else if ctx.time - ink.at >= RUNS {
            // The next one waits until this one is everywhere.
            ink = Ink { cover, from: ink.to, to: want, at: ctx.time }
        }
        ctx.set(id, ink);
        css::set_dye(Some(ink.from.lerp(ink.to, look::smooth(ink.way(ctx)))));
    }
    /// The tone of the next song on its way over the window, out of the player.
    pub fn spill(&mut self, ctx: &mut Context) {
        let Some(ink) = ctx.try_get::<Ink>(Id::new("ink")).filter(|_| css::active().dye.is_some()) else { return };
        let t = ink.way(ctx);
        if t >= 1. {
            return;
        }
        ctx.request_repaint();
        let s = ctx.screen;
        let from = if self.v.expanded { s.center() } else { self.cover_home().center() };
        let far = farthest(s, from);
        // Quick out of the player and slower where it is thin.
        let r = far * 1.16 * (1. - (1. - t).powf(2.2));
        let mut p = ctx.background();
        p.fill(s, 0., ink.from);
        // One round drop with others at its rim: its edge is never quite a circle, and changes as it runs.
        let seed = (ink.at * 7.).fract() as f32 * TAU;
        p.fill(Rect::from_center_size(from, Vec2::splat(r * 1.86)), Corner::Capsule, ink.to);
        for n in 0..6 {
            let a = seed + n as f32 * TAU / 6. + 0.5 * (n as f32 * 2.4).sin() + 0.35 * t;
            let size = r * (0.62 + 0.16 * (n as f32 * 1.9 + seed + t * PI).sin());
            let mid = from + vec2(a.cos(), a.sin()) * (r - size * 0.5);
            p.fill(Rect::from_center_size(mid, Vec2::splat(size)), Corner::Capsule, ink.to)
        }
    }
}

#[test]
fn ink_is_dark_and_keeps_the_hue() {
    for hex in [0xffffff, 0xf7e017, 0x00ff66, 0x000000, 0xe52020, 0x7f7f7f, 0x2f6fdd] {
        let c = tone(Color::hex(hex));
        assert!(c.luma() < 0.19, "{hex:06x} becomes {c:?}");
        let (hue, sat, _) = Color::hex(hex).to_hsv();
        assert!(sat < look::GREY || (c.to_hsv().0 - hue).abs() < 0.02)
    }
}
#[test]
fn shooting_stars_come_now_and_then() {
    let all: Vec<_> = (0..400).filter(|n| Meteor::falls(*n)).map(Meteor::new).collect();
    for m in &all {
        // Down and to the left, and over before the next one can begin.
        assert!(m.dir.x < -0.7 && m.dir.y > 0.3);
        let slot = (m.at / FALLS).floor();
        assert!(((m.at + f64::from(m.takes)) / FALLS).floor() == slot, "it is asked for while it falls");
        assert!(m.way(m.at - 0.01).is_none() && m.way(m.at + 0.3).is_some() && m.way(m.at + 2.).is_none())
    }
    // Most of the time the sky is still.
    let seen: f64 = all.iter().map(|m| f64::from(m.takes)).sum();
    assert!(seen < 0.25 * 200. * FALLS, "{seen}");
    assert!(all.len() > 240 && all.len() < 300, "{}", all.len())
}
#[test]
fn the_sky_is_even() {
    // No corner of it may be empty, and no two properties of a star may go together.
    let mut parts = [0; 8];
    for n in 0..STARS {
        parts[(noise(n, 2) * 7.999) as usize] += 1
    }
    assert!(parts.iter().all(|p| *p > STARS / 16), "{parts:?}");
    let together: f32 = (0..STARS).map(|n| (noise(n, 1) - 0.5) * (noise(n, 3) - 0.5)).sum::<f32>() / STARS as f32;
    assert!(together.abs() < 0.02, "{together}")
}
