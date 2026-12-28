//! How the controls answer a hand: the heart, the transport, the volume and
//! the entries of the side menu. Every motion starts where the control rests
//! and ends there again, so it can be cut short at any moment.
use super::*;
use look::{ease_out, smooth};
use rust_glass::Painter;
use std::{f32::consts::TAU, hash::Hash};

/// A swing that starts at full height and dies out.
fn swing(age: f32, fall: f32, pace: f32) -> f32 {
    if (0. ..1.).contains(&age) { (-fall * age).exp() * (pace * age).cos() } else { 0. }
}

pub fn within(ui: &mut Ui, age: f32, time: f32) -> bool {
    let on = (0. ..time).contains(&age) && !ui.ctx.theme.reduce_motion;
    if on {
        ui.ctx.request_repaint();
    }
    on
}

/// Seconds since the pointer came over `id`, or a long time.
pub fn since_hover(ctx: &mut Context, id: Id, over: bool) -> f32 {
    let id = id.with("over-at");
    let now = ctx.time;
    let (was, mut at) = ctx.try_get::<(bool, f64)>(id).unwrap_or((over, f64::NEG_INFINITY));
    if over && !was {
        at = now;
    }
    ctx.set(id, (over, at));
    (now - at) as f32
}

/// The heart holds its breath, jumps up and beats once more, while its colour
/// grows from a core inside. Taken back, it breaks into two halves.
#[allow(clippy::too_many_arguments)]
pub fn heart(ui: &mut Ui, center: Vec2, size: f32, fill: f32, hover: f32, rest: Color, c: Color, flip: f32, on: bool) {
    const JUMP: f32 = 0.09;
    let fill = fill.clamp(0., 1.);
    let moves = within(ui, flip, 0.95);
    let breaks = moves && !on && flip < 0.45;
    let k = match flip {
        _ if !moves => 1.,
        t if !on => 1. - 0.22 * swing(t, 9., 14.),
        t if t < JUMP => 1. - 0.34 * smooth(t / JUMP),
        t => 1. - 0.34 * swing(t - JUMP, 5., 17.) + 0.13 * (-((t - 0.56) / 0.06).powi(2)).exp(),
    };
    let mut p = ui.painter();
    if moves && on {
        // Its echo, in the shape of the heart itself.
        for (wait, reach, alpha) in [(JUMP, 1.15, 0.34), (0.54, 0.55, 0.20)] {
            let q = (flip - wait) / 0.42;
            if (0. ..1.).contains(&q) {
                p.icon(center, size * (1. + reach * ease_out(q)), Icon::Heart, c.fade(alpha * (1. - q) * (1. - q)));
            }
        }
        // Six drops, thrown out by the jump.
        let q = (flip - JUMP) / 0.44;
        if (0. ..1.).contains(&q) {
            for n in 0..6 {
                let angle = n as f32 * TAU / 6. - TAU / 4. + TAU / 12.;
                let way = vec2(angle.cos(), angle.sin());
                let at = |q: f32| center + way * size * (0.52 + 0.62 * ease_out(q));
                let hue = if n % 2 == 0 { c } else { look::leaf() };
                p.line(at(q - 0.22), at(q), 2.4 * (1. - q) + 0.3, hue.fade(1. - q * q));
            }
        }
    }
    if fill < 0.99 || breaks {
        let grown = if breaks { 0.7 + 0.3 * ease_out(flip / 0.4) } else { 1. };
        p.icon(center, size * k * grown, Icon::Heart, rest);
    }
    if breaks {
        let q = flip / 0.45;
        for side in [-1., 1.] {
            let off = vec2(side * size * 0.34 * ease_out(q), size * (0.75 * q * q - 0.16 * q));
            let half = Rect::from_center_size(center + off + vec2(side * size, 0.), vec2(size * 2., size * 3.));
            let mask = p.add_mask(half, 0., false, Default::default());
            p.with_mask(mask, |p| p.icon(center + off, size * (1. - 0.25 * q), Icon::Heart, c.fade((1. - q).powf(1.3))));
        }
    } else {
        // Under the pointer the core already shows what a click will do.
        let core = fill.max(0.42 * hover);
        if core > 0.02 {
            p.icon(center, size * k * core, Icon::Heart, c.fade((0.75 * hover).max(smooth(fill * 3.))));
        }
    }
}

/// Previous and next as a relay: the front arrow shoots away, the one behind
/// takes its place and a new one comes after it. `dir` is 1 for next.
#[allow(clippy::too_many_arguments)]
pub fn skip(ui: &mut Ui, center: Vec2, size: f32, i: Icon, c: Color, dir: f32, age: f32, hover: f32, down: f32) {
    let moves = within(ui, age, 0.46);
    let mut p = ui.painter();
    if !moves && hover < 0.01 && down.abs() < 0.01 {
        p.icon(center, size, i, c);
        return;
    }
    // Distance from one arrow to the other in the icon.
    let pitch = size * 10. / 24.;
    let mut arrow = |front: bool, x: f32, alpha: f32| {
        if alpha < 0.01 {
            return;
        }
        let side = if front { dir } else { -dir };
        let at = center + vec2(dir * x, 0.);
        let half = Rect::from_center_size(at + vec2(side * size * 0.25, 0.), vec2(size * 0.5, size));
        let mask = p.add_mask(half, 0., false, Default::default());
        p.with_mask(mask, |p| p.icon(at, size, i, c.fade(alpha)));
    };
    // The hand opens the pair a little, pressing squeezes it like a spring.
    let open = 1.3 * hover - 1.6 * down;
    if !moves {
        arrow(false, -0.35 * open, 1.);
        arrow(true, open, 1.);
        return;
    }
    let step = |wait: f32, time: f32| ease_out((age - wait) / time);
    let (lead, relay, next) = (step(0., 0.30), step(0.035, 0.36), step(0.08, 0.38));
    arrow(true, open + pitch * 1.7 * lead, 1. - 1.5 * lead);
    arrow(false, pitch * relay + open * relay, 1.);
    arrow(false, pitch * 1.5 * (next - 1.) - 0.35 * open * next, next);
}

/// How far the play button is pushed when a song hands over to the next.
pub fn nudge(ui: &mut Ui, age: f32) -> f32 {
    if within(ui, age, 0.6) { 4.2 * (-8. * age).exp() * (15. * age).sin() } else { 0. }
}

/// Play and pause as one shape. The halves of the triangle straighten up into
/// the two bars one after the other, and each bar lands with a small bounce.
/// `t` runs from play (0) to pause (1), `flip` is the time since the click.
pub fn play_pause(ui: &mut Ui, center: Vec2, size: f32, t: f32, flip: f32, c: Color) {
    let t = t.clamp(0., 1.);
    let bounces = t > 0.5 && within(ui, flip, 0.62);
    if !bounces && !(0.01..=0.99).contains(&t) || ui.ctx.theme.reduce_motion {
        let i = if t > 0.5 { Icon::Pause } else { Icon::Play };
        ui.painter().icon(center, size, i, c);
        return;
    }
    let ppp = ui.ctx.pixels_per_point;
    let mut p = ui.painter();
    for half in 0..2 {
        let own = (t * 1.4 - 0.4 * half as f32).clamp(0., 1.);
        let since = flip - 0.10 - 0.09 * half as f32;
        let tall = if bounces && since > 0. { 1. + 0.30 * (-7. * since).exp() * (19. * since).sin() } else { 1. };
        let (from, to) = halves(half, own);
        let (x0, x1) = (center.x + from.x * size, center.x + to.x * size);
        let (first, last) = ((x0 * ppp).floor() as i32, (x1 * ppp).ceil() as i32);
        // One column per pixel, so the slanted edges stay smooth.
        for px in first..last {
            let (l, r) = ((px as f32 / ppp).max(x0), ((px + 1) as f32 / ppp).min(x1));
            if r <= l {
                continue;
            }
            let x = (l + r) * 0.5;
            let h = from.y + (to.y - from.y) * (x - x0) / (x1 - x0).max(1e-3);
            // Round the corners: always outside, inside once the halves part.
            let round = |d: f32, corner: f32| {
                let d = (corner - d).max(0.);
                corner - (corner * corner - d * d).max(0.).sqrt()
            };
            let big = size * 0.075;
            let (a, b) = if half == 0 { (big, big * own) } else { (big * own, big) };
            let h = h * size * tall - round(x - x0, a).max(round(x1 - x, b));
            if h > 0. {
                let column = rect(px as f32 / ppp, center.y - h, 1. / ppp, h * 2.);
                p.fill(column, 0., c.fade((r - l) * ppp));
            }
        }
    }
}

/// Left and right end of one half of the play and pause shape, as distance
/// from the centre and half of the height there, for an icon of size 1.
fn halves(half: usize, t: f32) -> (Vec2, Vec2) {
    let at = |x: f32, y: f32| vec2((x - 12.) / 24., y / 24.);
    let (play, pause) = if half == 0 {
        ((at(7., 8.6), at(13.9, 4.6)), (at(5.8, 8.), at(10.2, 8.)))
    } else {
        ((at(13.9, 4.6), at(20.8, 0.9)), (at(13.8, 8.), at(18.2, 8.)))
    };
    (play.0.lerp(pause.0, t), play.1.lerp(pause.1, t))
}

/// Sound leaves the button when music starts, and is drawn back in when it
/// stops.
pub fn play_ring(ui: &mut Ui, b: Rect, flip: f32, on: bool, c: Color) {
    if !within(ui, flip, 0.55) {
        return;
    }
    let mut p = ui.painter();
    for wait in [0., 0.10] {
        let q = (flip - wait) / 0.45;
        if !(0. ..1.).contains(&q) {
            continue;
        }
        let (out, alpha) = if on {
            (ease_out(q), (1. - q) * 0.55)
        } else {
            (1. - smooth(q), smooth(q * 2.) * (1. - q) * 0.6)
        };
        let reach = b.width() * 0.34 * out;
        p.stroke(b.expand(reach), Corner::Capsule, 0.6 + 1.8 * (1. - out), c.fade(alpha));
    }
}

/// The two lanes of shuffle run through one after the other and change places.
pub fn shuffle(ui: &mut Ui, center: Vec2, size: f32, c: Color, age: f32) {
    if !within(ui, age, 0.52) {
        ui.painter().icon(center, size, Icon::Shuffle, c);
        return;
    }
    let mut p = ui.painter();
    let way = size * 1.05;
    for (n, side) in [-1., 1.].into_iter().enumerate() {
        let e = ease_out((age - 0.07 * n as f32) / 0.42);
        let lane = Rect::from_center_size(center + vec2(0., side * size * 0.25), vec2(size * 1.1, size * 0.5));
        let feather = rust_glass::paint::Feather { left: 5., right: 5., ..Default::default() };
        let mask = p.add_mask(lane, 0., false, feather);
        p.with_mask(mask, |p| {
            for x in [e, e - 1.] {
                // Lanes bend towards the middle while they cross.
                let y = -side * size * 0.10 * (e * std::f32::consts::PI).sin();
                p.icon(center + vec2(way * x, y), size, Icon::Shuffle, c);
            }
        });
    }
}

/// A light runs once around the loop.
pub fn repeat(ui: &mut Ui, center: Vec2, size: f32, i: Icon, c: Color, light: Color, id: Id, age: f32) {
    const LAP: f32 = 0.62;
    let k = look::pop(ui.ctx, age, 0.14);
    look::swap_icon(ui, id, center, size * k, i, c);
    if !within(ui, age, LAP) {
        return;
    }
    let q = smooth(age / LAP);
    let u = size / 24.;
    let mut p = ui.painter();
    for n in (0..9).rev() {
        let back = n as f32 / 9.;
        let angle = -TAU / 4. + TAU * (q - 0.16 * back).max(0.);
        // A little squarer than an ellipse, like the icon.
        let square = |v: f32| v.signum() * v.abs().powf(0.72);
        let at = center + vec2(square(angle.cos()) * 9., square(angle.sin()) * 6.5) * u;
        let s = 3.6 * (1. - 0.75 * back);
        p.fill(Rect::from_center_size(at, vec2(s, s)), Corner::Capsule, light.fade((1. - back) * (4. * (1. - q)).min(1.)));
    }
}

/// An icon of the side menu with a small gesture of its own when the pointer
/// arrives.
pub fn nav_icon(ui: &mut Ui, id: Id, over: bool, center: Vec2, size: f32, i: Icon, c: Color) {
    if gesture::length(i) > 0. {
        return gesture::alive(ui, id, over, f32::INFINITY, center, size, i, c);
    }
    let age = since_hover(ui.ctx, id, over);
    let (mut at, mut k) = (center, 1.);
    if within(ui, age, 0.6) {
        let q = age / 0.6;
        let fade = 1. - smooth(q);
        match i {
            // Looks around.
            Icon::Search => {
                let angle = TAU * ease_out(q);
                at += vec2(2.6 * angle.sin(), 1.6 * (angle.cos() - 1.)) * (0.3 + fade);
            }
            // Two beats.
            Icon::Heart => {
                let beat = |at: f32| (-((age - at) / 0.055).powi(2)).exp();
                k += 0.20 * beat(0.09) + 0.13 * beat(0.27);
            }
            Icon::Gear => k -= 0.16 * (-6. * age).exp() * (20. * age).sin(),
            // Hops and lands.
            _ => at.y -= 5.2 * (-6. * age).exp() * (13. * age).sin(),
        }
    }
    ui.painter().icon(at, size * k, i, c);
}

/// The speaker. Its waves grow with the volume and fold into a cross when it
/// is muted. `beat` lets them tremble with the music.
pub fn speaker(ui: &mut Ui, key: impl Hash, a: Rect, volume: f32, beat: f32, label: &str) -> bool {
    let (r, h) = hit(ui, key, a, label);
    let d = press(ui, &r);
    let loud = ui.ctx.animate(r.id.with("loud"), volume, Tuning::new(0.26, 0.82));
    let click = look::since_click(ui.ctx, &r);
    let shake = if within(ui, click, 0.5) { -1.8 * (-8. * click).exp() * (26. * click).sin() } else { 0. };
    let c = muted_color().lerp(text_color(), h);
    let size = 22. * (1. - 0.07 * d);
    let u = size / 24.;
    let center = a.center() + vec2(if volume == 0. { shake } else { 0. }, 0.);
    let zero = center - vec2(12., 12.) * u;
    let mut p = ui.painter();
    p.fill(a.shrink(2. * d), Corner::Capsule, pale(0.115 * h));
    // The body alone, without the waves of the icon.
    let body = rect(zero.x, zero.y, 14.2 * u, size);
    let mask = p.add_mask(body, 0., false, Default::default());
    p.with_mask(mask, |p| p.icon(center, size, Icon::Volume, c));
    let source = zero + vec2(12.9, 12.) * u;
    for (radius, from, to) in [(4.35, 0.0, 0.16), (8.1, 0.34, 0.62)] {
        let part = smooth((loud - from) / (to - from));
        if part > 0.01 {
            let half = 0.763 * (0.35 + 0.65 * part);
            let reach = (radius * (0.7 + 0.3 * part) + 0.9 * beat * part) * u;
            p.arc(source, reach, 2. * u, -half, 2. * half, c.fade(part), c.fade(part));
        }
    }
    let cross = 1. - smooth(loud / 0.05);
    if cross > 0.01 {
        // One stroke after the other.
        for (n, (from, to)) in [((16.5, 9.2), (21., 14.8)), ((21., 9.2), (16.5, 14.8))].into_iter().enumerate() {
            let t = (cross * 1.6 - 0.6 * n as f32).clamp(0., 1.);
            let at = |v: (f32, f32)| zero + vec2(v.0, v.1) * u;
            if t > 0.02 {
                p.line(at(from), at(from).lerp(at(to), t), 2. * u, c);
            }
        }
    }
    if r.hovered && !label.is_empty() {
        tooltip(ui.ctx, r.id, r.rect, label)
    }
    r.clicked()
}

/// The track of the volume: thin where it is quiet, thick where it is loud.
pub struct Swell {
    /// 0 to 1 while the hand is near.
    pub near: f32,
    /// 0 to 1 while the value changes.
    pub stir: f32,
    pub beat: f32,
}
impl Swell {
    /// Distance from the end of the slider to the end of the drawn track.
    const INSET: f32 = 9.;

    fn width(&self, u: f32) -> f32 {
        (2.6 + 5.4 * u.powf(1.3)) * (0.66 + 0.34 * self.near.max(self.stir))
    }
    pub fn draw(&self, p: &mut Painter, track: Rect, px: f32, lift: f32, ppp: f32) {
        let a = rect(track.left() + Self::INSET, track.top(), track.width() - 2. * Self::INSET, track.height());
        // Pulled past an end the track gives a little.
        let left = a.left().min(px);
        let right = a.right().max(px).max(left + 1.);
        let hand = lift.max(self.stir);
        let cy = a.center().y;
        let size = |x: f32| {
            let crest = (-((x - px) / 13.).powi(2)).exp();
            self.width(((x - left) / (right - left)).clamp(0., 1.)) + 4.6 * hand * crest
        };
        let mut run = |from: f32, to: f32, beat: f32, c: Color| {
            let width = |x: f32| size(x) + beat * (x - left) / (right - left);
            look::taper(p, from, to, cy, 1, ppp, width, |_| c);
        };
        run(px.min(right), right, 0., groove(0.30));
        run(left, px.max(left), 1.6 * self.beat, text_color());
        // The pearl comes out of the end of the line.
        let s = 5. + 6.5 * self.near.max(hand) + 2. * lift;
        let b = Rect::from_center_size(vec2(px, cy), vec2(s, s));
        p.shadow(b, Corner::Capsule, 5., Color::black(0.45 * self.near.max(hand)));
        p.fill(b, Corner::Capsule, text_color());
    }
    /// The value in a drop that rises out of the pearl.
    pub fn value(&self, ui: &mut Ui, at: Vec2, show: f32, volume: f32) {
        if show < 0.02 {
            return;
        }
        let e = show.clamp(0., 1.);
        let b = Rect::from_center_size(at - vec2(0., 23. * show), vec2(10. + 30. * show, 10. + 11. * show));
        let page = ui.opacity;
        ui.opacity = page * smooth(e * 1.6);
        ui.painter().shadow(b, Corner::Capsule, 8., Color::black(0.35));
        ui.painter().fill(b, Corner::Capsule, WHITE);
        ui.opacity = page * smooth(e * 2.2 - 1.1);
        center(ui, b, &format!("{}%", (volume * 100.).round()), 12., Weight::Bold, ink_color());
        ui.opacity = page;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_and_pause_share_one_shape() {
        // The halves of the triangle touch, the bars of the pause do not.
        assert_eq!(halves(0, 0.).1, halves(1, 0.).0);
        assert!(halves(1, 1.).0.x - halves(0, 1.).1.x > 0.1);
        let (a, b) = halves(0, 1.);
        assert_eq!(a.y, b.y);
    }

    #[test]
    fn only_arriving_starts_a_gesture() {
        let mut ctx = Context::new();
        let mut run = |n: u32, over: bool| {
            ctx.begin_frame(vec2(100., 100.), 1., n as f64 * 0.1, &[]);
            let age = since_hover(&mut ctx, Id::new("nav"), over);
            ctx.end_frame();
            age
        };
        assert!(run(0, true).is_infinite(), "a pointer that was there already is no news");
        assert!(run(1, false).is_infinite());
        assert_eq!(run(2, true), 0.);
        assert!((run(3, true) - 0.1).abs() < 1e-3);
    }

    #[test]
    fn the_volume_gets_thicker_with_the_sound() {
        let s = Swell { near: 0., stir: 0., beat: 0. };
        assert!(s.width(0.) < 2. && s.width(1.) > 2. * s.width(0.));
        assert!(Swell { near: 1., ..s }.width(1.) < 9.);
    }
}
