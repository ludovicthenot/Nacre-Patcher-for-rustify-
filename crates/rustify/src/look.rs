//! The look and the motion of the whole app, in one place: colours, corners,
//! springs and the few moving parts that give it its character. A page asks for
//! "a title that rises" and never spells out curves or durations itself.
use super::*;
use rust_glass::{geometry::smoothstep, paint::Feather, text::TextLayout, Painter};
use rustify_player::{EqShared, Pulse, Spectrum};
use std::{hash::Hash, rc::Rc};

pub const WHITE: Color = Color::hex(0xffffff);
pub const MUTED: Color = Color::hex(0xb3b3b3);
pub const FAINT: Color = Color::hex(0x8c8c8c);
pub const ACCENT: Color = Color::hex(0x1ed760);
pub const INK: Color = Color::hex(0x000000);
/// Light and dark end of brand gradients.
const LEAF: Color = Color::hex(0xb9ffd2);
const PINE: Color = Color::hex(0x0f7a3a);
pub const BASE_TOP: Color = Color::hex(0x1c1c1c);
pub const BASE_BOTTOM: Color = Color::hex(0x080808);
/// Hue of the background light when no cover gives one.
pub const GLOW: u32 = 0x1a7f46;
pub fn ground() -> u32 {
    let c = accent_color();
    if c == ACCENT { GLOW } else { pine().to_hex() & 0xff_ffff }
}

thread_local! {
    /// The color the app wears instead of that of its theme, or is on its way to.
    static TONE: std::cell::Cell<Option<Color>> = const { std::cell::Cell::new(None) };
}
pub fn tone() -> Option<Color> {
    TONE.get()
}
fn plain() -> Color {
    css::active().accent.unwrap_or(ACCENT)
}
/// The light and the dark end that belong to the accent.
pub fn leaf() -> Color {
    let c = accent_color();
    if c == ACCENT { LEAF } else { c.lerp(WHITE, 0.68) }
}
pub fn pine() -> Color {
    let c = accent_color();
    if c == ACCENT { PINE } else { c.lerp(Color::BLACK, 0.45) }
}
/// Black letters stand on the accent and the accent stands on black, so it is
/// never dark.
pub fn wearable(c: Color) -> Color {
    let luma = c.luma();
    if luma >= 0.42 { c } else { c.lerp(WHITE, (0.42 - luma) / (1. - luma)) }
}
/// Covers with less saturation than this count as grey.
pub const GREY: f32 = 0.12;
/// An accent made of the color of a cover.
pub fn from_cover(c: Color) -> Color {
    let (hue, sat, _) = c.to_hsv();
    let sat = if sat < GREY { sat } else { sat.clamp(0.45, 0.80) };
    wearable(Color::from_hsv(hue, sat, 0.92))
}
/// Seconds one accent needs to melt into the next.
const MELT: f64 = 0.9;
/// Lets the accent melt towards `goal`, or back to that of the theme. Returns whether it is still
/// on its way.
pub fn melt(ctx: &mut Context, goal: Option<Color>) -> bool {
    let id = Id::new("accent-melt");
    let first = ctx.try_get::<(Color, Option<Color>, f64)>(id);
    let (mut from, mut to, mut since) = first.unwrap_or((plain(), goal, f64::NEG_INFINITY));
    if to != goal {
        (from, to, since) = (accent_color(), goal, ctx.time);
    }
    ctx.set(id, (from, to, since));
    let t = if ctx.theme.reduce_motion || !ctx.input.focused { 1. } else { smooth(((ctx.time - since) / MELT) as f32) };
    TONE.set(if t >= 1. { to } else { Some(from.lerp(to.unwrap_or_else(plain), t)) });
    if t < 1. {
        ctx.request_repaint();
    }
    t < 1.
}

/// Corners get rounder with the size of what they belong to.
pub const PANEL: f32 = 30.;
pub const SHEET: f32 = 24.;
pub const TILE: f32 = 17.;
pub const ROW: f32 = 13.;

pub fn cover_corner(width: f32) -> Corner {
    Corner::Radius(cover_radius(width))
}

/// Both ends of a moving highlight. The leading end hurries, the trailing end
/// follows, so the shape stretches like a drop on its way.
pub const LEAD: Tuning = Tuning::new(0.22, 1.);
pub const TRAIL: Tuning = Tuning::new(0.40, 0.92);
/// Seconds the colour of a new cover needs to flood the window.
pub const FLOOD: f64 = 1.3;
/// Seconds between two steps of the living background.
const DRIFT_STEP: f64 = 1. / 30.;
/// How far the background bends, as a part of the picture.
pub const DRIFT: f32 = 0.055;
/// Seconds of letters rising into place, without the stagger.
const RISE: f32 = 0.46;
const STAGGER: f32 = 0.24;

/// Starts and ends gently.
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub fn ease_out(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(4)
}

/// Seconds since `key` was drawn again after at least one frame without it.
pub fn entrance(ctx: &mut Context, key: impl Hash) -> f32 {
    let id = Id::new(("entrance", key));
    let now = (ctx.frame, ctx.time);
    let (last, born) = ctx.try_get::<(u64, f64)>(id).unwrap_or((0, f64::NEG_INFINITY));
    let born = if born.is_finite() && last + 1 >= now.0 {
        born
    } else {
        now.1
    };
    ctx.set(id, (now.0, born));
    (now.1 - born) as f32
}

pub fn rise_length(s: &str) -> f32 {
    RISE + STAGGER * (s.chars().count() as f32 / 22.).min(1.)
}

/// How far the letter at `at` (0 to 1 along the line) has come after `age`.
fn letter(age: f32, at: f32, total: f32) -> f32 {
    ease_out((age - at * (total - RISE)) / RISE)
}

/// Text whose letters climb into the line one after the other. With `leave`
/// they carry on upwards and out instead. `sign` flips the direction.
pub fn rise(
    ui: &mut Ui,
    a: Rect,
    s: &str,
    size: f32,
    weight: Weight,
    c: Color,
    age: f32,
    leave: bool,
    sign: f32,
) {
    let total = rise_length(s);
    if ui.ctx.theme.reduce_motion || age >= total {
        if !leave {
            text(ui, a, s, size, weight, c)
        }
        return;
    }
    ui.ctx.request_repaint();
    // What leaves makes room quickly, so two lines never compete.
    let c = themed_text_color(c).fade(if leave { 1. - (age / 0.22).clamp(0., 1.) } else { 1. });
    let Some(l) = fitted_line(ui, a, s, size, weight) else {
        return;
    };
    let len = s.len().max(1) as f32;
    let settled = if leave { 0. } else { (age / total).powi(2) };
    let half = size * (0.70 + 0.4 * settled);
    let window = Rect::from_center_size(a.center(), vec2(a.width() + 4., half * 2.));
    let soft = size * 0.34 * (1. - settled);
    let feather = Feather {
        top: soft,
        bottom: soft,
        ..Default::default()
    };
    let pos = line_position(a, &l, false);
    let mut p = ui.painter();
    let mask = p.add_mask(window, 0., false, feather);
    p.with_mask(mask, |p| {
        p.text_scaled_fill(pos, &l, [c, c], 1., pos, |byte| {
            let t = letter(age, byte as f32 / len, total);
            (0., sign * 1.45 * if leave { t } else { t - 1. })
        })
    });
}

/// A title that rises whenever its page comes up.
pub fn rising_title(ui: &mut Ui, a: Rect, s: &str, size: f32, weight: Weight, c: Color) {
    let age = entrance(ui.ctx, ("title", s, size.to_bits()));
    rise(ui, a, s, size, weight, c, age, false, 1.)
}

/// A single line that glides to its end and back when it does not fit.
pub fn marquee(ui: &mut Ui, a: Rect, s: &str, size: f32, weight: Weight, c: Color) {
    const HOLD: f32 = 2.6;
    let line = s.lines().next().unwrap_or("");
    let l = ui.layout_text(line, &TextStyle::new(size).weight(weight));
    let over = l.size.x - a.width();
    if over <= 1. || ui.ctx.theme.reduce_motion {
        return text(ui, a, s, size, weight, c);
    }
    let travel = over / 24. + 0.8;
    let t = entrance(ui.ctx, ("marquee", s, size.to_bits())) % (2. * (HOLD + travel));
    let glide = |t: f32| smoothstep(0., 1., t / travel);
    let along = if t < HOLD + travel {
        glide(t - HOLD)
    } else {
        1. - glide(t - 2. * HOLD - travel)
    };
    if ui.ctx.input.focused {
        // It rests at both ends, and the window sleeps meanwhile.
        let part = t % (HOLD + travel);
        if part < HOLD {
            ui.ctx.request_repaint_after(std::time::Duration::from_secs_f32(HOLD - part + 0.004))
        } else {
            ui.ctx.request_repaint()
        }
    }
    let x = along * (over + 2.);
    let c = themed_text_color(c);
    let pos = line_position(a, &l, false) - vec2(x, 0.);
    let feather = Feather {
        left: x.min(18.),
        right: (over + 2. - x).clamp(0., 18.),
        ..Default::default()
    };
    let mut p = ui.painter();
    let mask = p.add_mask(a, 0., false, feather);
    p.with_mask(mask, |p| {
        p.text_scaled_fill(pos, &l, [c, c], 1., pos, |_| (0., 0.))
    });
}

fn line_position(a: Rect, l: &Rc<TextLayout>, mid: bool) -> Vec2 {
    let x = if mid {
        a.center().x - l.size.x * 0.5
    } else {
        a.left()
    };
    vec2(x.round(), (a.center().y - l.size.y * 0.5).round())
}

/// Left and right end of a highlight that slides between columns.
pub fn sliding(ui: &mut Ui, key: &str, target: f32, step: f32, left: f32, width: f32) -> (f32, f32) {
    let lead = ui.ctx.animate(ui.make_id((key, "lead")), target, LEAD);
    let trail = ui.ctx.animate(ui.make_id((key, "trail")), target, TRAIL);
    (left + lead.min(trail) * step, left + lead.max(trail) * step + width)
}

/// Draws an image that floods out of `origin` with a soft front.
pub fn flood(p: &mut rust_glass::Painter, screen: Rect, image: ImageId, uv: Rect, origin: Vec2, t: f32, drift: [f32; 2]) {
    const FRONT: f32 = 620.;
    let far = [
        screen.min,
        screen.max,
        vec2(screen.left(), screen.bottom()),
        vec2(screen.right(), screen.top()),
    ]
    .into_iter()
    .map(|c| (c - origin).length())
    .fold(0., f32::max);
    let t = t.clamp(0., 1.);
    let reach = (far + FRONT) * (1. - (1. - t).powf(1.8));
    p.image_flood(screen, image, uv, WHITE, origin, reach, FRONT, drift);
}

/// Seconds since the control `id` was clicked, or a long time.
pub fn since_click(ctx: &mut Context, r: &rust_glass::context::Response) -> f32 {
    let id = r.id.with("clicked-at");
    if r.clicked() {
        ctx.set(id, ctx.time);
        ctx.request_repaint();
    }
    let now = ctx.time;
    ctx.try_get::<f64>(id).map_or(f32::MAX, |at| (now - at) as f32)
}

/// Seconds since `on` last changed right after a click on the same control.
/// A list that reuses the control for another song changes it without a click.
pub fn since_flip(ctx: &mut Context, id: Id, on: bool, click: f32) -> f32 {
    let id = id.with("flip");
    let now = ctx.time;
    let (was, mut at) = ctx.try_get::<(bool, f64)>(id).unwrap_or((on, f64::NEG_INFINITY));
    if was != on {
        at = if click < 3. { now } else { f64::NEG_INFINITY };
    }
    ctx.set(id, (on, at));
    (now - at) as f32
}

/// Scale of something that was just touched: a short swing that dies out.
pub fn pop(ctx: &mut Context, age: f32, strength: f32) -> f32 {
    if ctx.theme.reduce_motion || !(0. ..0.6).contains(&age) {
        return 1.;
    }
    ctx.request_repaint();
    1. + strength * (-6.5 * age).exp() * (15. * age).sin()
}

/// An icon that gives way to another one in the same place.
pub fn swap_icon(ui: &mut Ui, id: Id, center: Vec2, size: f32, i: Icon, c: Color) {
    let (old, age) = swap(ui.ctx, id, i);
    if age >= 1. || ui.ctx.theme.reduce_motion {
        ui.painter().icon(center, size, i, c);
        return;
    }
    ui.ctx.request_repaint();
    let e = ease_out(age);
    let mut p = ui.painter();
    p.icon(center, size * (1. - 0.6 * e), old, c.fade((1. - 1.6 * e).max(0.)));
    p.icon(center, size * (0.4 + 0.6 * e), i, c.fade(e));
}

/// The icon that was there before, and how far the change to `i` has come, from 0 to 1 and on.
fn swap(ctx: &mut Context, id: Id, i: Icon) -> (Icon, f32) {
    const TIME: f32 = 0.26;
    let id = id.with("swap");
    let now = ctx.time;
    let kept = ctx.try_get::<(Icon, Icon, f64)>(id);
    let (mut current, mut old, mut at) = kept.unwrap_or((i, i, f64::NEG_INFINITY));
    if current != i {
        (old, current, at) = (current, i, now);
    }
    if kept != Some((current, old, at)) {
        ctx.set(id, (current, old, at));
    }
    (old, (now - at) as f32 / TIME)
}
/// Whether [`swap_icon`] has something to show.
pub fn swaps(ctx: &mut Context, id: Id, i: Icon) -> bool {
    swap(ctx, id, i).1 < 1.
}

/// What the music does right now, for everything that moves with it.
#[derive(Default)]
pub struct Beat {
    spectrum: Option<Spectrum>,
    pulse: Option<Pulse>,
    /// Bass, low mids, high mids and treble, each 0 to 1.
    pub bands: [f32; 4],
    sampled: f64,
    /// 0 while nothing may move, 1 while music plays in a focused window.
    pub life: f32,
    /// The equalizer in the progress bar.
    pub meter: meter::Meter,
    /// How far the background has drifted, in radians, and what it still owes.
    pub drift: f32,
    owed: f32,
    drifted: f64,
    /// When the pointer, the wheel or a key was last used.
    used: f64,
}

impl Desk {
    /// Samples the music once per frame. Costs nothing while it is silent, the
    /// window is in the background or motion is reduced.
    pub fn beat(&mut self, ctx: &mut Context) {
        let still = self.extra.reduce || self.extra.eco || ctx.theme.reduce_motion;
        // The small player of the Apple look has a plain line, so only its big one listens to the music.
        let seen = !css::apple() || self.v.expanded || self.v.tour.is_some() || self.route == Route::Nacre;
        // The small player is looked at while something else is used, so it goes on in quiet steps.
        let aside = self.v.mini_shown && !ctx.input.focused;
        let seen = seen || self.v.mini_shown;
        let alive = self.audio.is_playing() && !still && (ctx.input.focused || aside) && seen;
        let life = ctx
            .animate_bool(Id::new("beat"), alive, Tuning::new(0.55, 1.))
            .clamp(0., 1.);
        let elsewhere = self.remote_target().is_some();
        // The bar wakes and rests faster than the background, so that the first
        // sound of a song is seen.
        let live = ctx
            .animate_bool(Id::new("beat-here"), alive && !elsewhere, Tuning::new(0.18, 1.))
            .clamp(0., 1.);
        let b = &mut self.v.beat;
        b.life = if still { 0. } else { life };
        if b.life < 0.002 {
            b.rest();
            return;
        }
        if elsewhere {
            b.pretend(ctx.time);
        } else {
            b.hear(self.player.equalizer(), ctx.time, 0.003);
        }
        b.meter.live = live;
        b.meter.follow(ctx.dt.min(0.1), self.extra.bar.speed);
        if !self.extra.no_drift && !self.extra.plain {
            // Slow colours do not need every frame. Moving them redraws the
            // whole window, so it happens in steps too small to see. That still takes longer than a
            // frame of a fast display, so they wait while the app is used and what is done is watched.
            let i = &ctx.input;
            if i.delta != Vec2::ZERO || i.scroll != Vec2::ZERO || i.down || i.released || !i.keys.is_empty() {
                b.used = ctx.time
            }
            let calm = calm((ctx.time - b.used) as f32);
            b.owed += ctx.dt.min(0.1) * b.life * calm * (0.13 + 0.42 * b.level(0));
            if calm > 0. && ctx.time - b.drifted >= DRIFT_STEP {
                b.drift = (b.drift + b.owed) % std::f32::consts::TAU;
                b.owed = 0.;
                b.drifted = ctx.time;
            }
        }
        if aside && ctx.input.pointer.is_none() {
            ctx.request_repaint_after(std::time::Duration::from_millis(33))
        } else {
            ctx.request_repaint()
        }
    }
}

/// How fast the background may move so many seconds after the app was last used, from 0 to 1.
fn calm(since: f32) -> f32 {
    smooth(((since - 0.6) / 1.2).clamp(0., 1.))
}

impl Beat {
    /// Reads the sound of this moment, at most once in `every` seconds.
    pub fn hear(&mut self, sound: &EqShared, now: f64, every: f64) {
        let dt = (now - self.sampled).clamp(0., 0.1);
        if dt >= every {
            // The last of the narrow bands in each of the four wide ones, up
            // to 150, 700, 3000 and 14000 Hz.
            const ENDS: [usize; 5] = [0, 9, 21, 30, meter::BANDS];
            self.spectrum.get_or_insert_with(Spectrum::quick).read(
                sound,
                &meter::edges(),
                &mut self.meter.raw,
            );
            // The background moves slower than the bar.
            for (i, band) in self.bands.iter_mut().enumerate() {
                let now = self.meter.raw[ENDS[i]..ENDS[i + 1]].iter().copied().fold(0., f32::max);
                let tau = if now > *band { 0.012 } else { 0.09 };
                *band += (now - *band) * (1. - (-dt as f32 / tau).exp());
            }
            self.sampled = now;
        }
        let pulse = self.pulse.get_or_insert_with(Pulse::default);
        if let Some(beat) = pulse.read(sound) {
            self.meter.strike(beat.strength, beat.period);
        }
    }
    /// Another device plays, so there is no sound here to look at.
    pub fn pretend(&mut self, now: f64) {
        let t = now as f32;
        self.bands = [0.0, 0.9, 1.7, 2.9].map(|k: f32| 0.62 + 0.16 * (t * (3.1 + k) + k).sin());
        self.sampled = now;
    }
    /// Lets go of everything while nothing plays.
    pub fn rest(&mut self) {
        self.life = 0.;
        self.spectrum = None;
        self.pulse = None;
        self.meter.rest();
    }
    /// Loudness of a band, spread over the range music really uses.
    pub fn level(&self, band: usize) -> f32 {
        ((self.bands[band] - 0.42) / 0.46).clamp(0., 1.)
    }
    /// The bars next to the song that plays.
    pub fn bars(&self, p: &mut rust_glass::Painter, center: Vec2, size: f32, c: Color) {
        for (i, band) in [1usize, 0, 2, 3].into_iter().enumerate() {
            let h = size * (0.2 + 0.8 * self.level(band) * self.life);
            let x = center.x + (i as f32 - 1.5) * size * 0.29;
            p.fill(
                rect(x - size * 0.09, center.y + size * 0.5 - h, size * 0.18, h),
                Corner::Capsule,
                c,
            );
        }
    }
}

/// A flat line between `from` and `to` (both x) with round ends, whose width
/// and colour change on the way. Drawn in columns of `step` pixels, so its
/// edges stay smooth however fast the width changes.
#[allow(clippy::too_many_arguments)]
pub fn taper(p: &mut Painter, from: f32, to: f32, y: f32, step: i32, ppp: f32, width: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
    if to <= from {
        return;
    }
    let (r0, r1) = (width(from) * 0.5, width(to) * 0.5);
    let (first, last) = (((from - r0) * ppp).floor() as i32, ((to + r1) * ppp).ceil() as i32);
    for px in (first..last).step_by(step.max(1) as usize) {
        let (x0, x1) = (px as f32 / ppp, (px + step.max(1)) as f32 / ppp);
        let x = (x0 + x1) * 0.5;
        let half = if x < from {
            (r0 * r0 - (from - x).powi(2)).max(0.).sqrt()
        } else if x > to {
            (r1 * r1 - (x - to).powi(2)).max(0.).sqrt()
        } else {
            width(x) * 0.5
        };
        if half > 0. {
            p.fill(Rect { min: vec2(x0, y - half), max: vec2(x1, y + half) }, 0., color(x.clamp(from, to)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_background_waits_while_the_app_is_used() {
        assert_eq!((calm(0.), calm(0.6), calm(5.)), (0., 0., 1.));
        assert!(calm(1.) < 0.4 && calm(1.) < calm(1.4));
    }

    #[test]
    fn letters_start_in_order_and_all_arrive() {
        let total = rise_length("A fairly long title");
        assert_eq!(letter(0., 0., total), 0.);
        assert!(letter(0.1, 0., total) > letter(0.1, 0.5, total));
        assert!((letter(total, 1., total) - 1.).abs() < 1e-4);
    }

    #[test]
    fn only_a_click_counts_as_a_flip() {
        let mut ctx = Context::new();
        let mut run = |n: u32, on: bool, click: f32| {
            ctx.begin_frame(vec2(100., 100.), 1., n as f64 * 0.1, &[]);
            let age = since_flip(&mut ctx, Id::new("heart"), on, click);
            ctx.end_frame();
            age
        };
        assert!(run(0, false, f32::MAX).is_infinite());
        assert!(run(1, true, f32::MAX).is_infinite());
        assert_eq!(run(2, false, 0.1), 0.);
        assert!((run(3, false, 0.2) - 0.1).abs() < 1e-3);
    }

    #[test]
    fn an_entrance_restarts_only_after_an_absence() {
        let mut ctx = Context::new();
        let mut ages = Vec::new();
        for n in 0..6u32 {
            ctx.begin_frame(vec2(100., 100.), 1., n as f64 * 0.1, &[]);
            if n != 3 {
                ages.push(entrance(&mut ctx, "x"));
            }
            ctx.end_frame();
        }
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(near(ages[2], 0.2) && near(ages[3], 0.) && near(ages[4], 0.1));
    }
}
