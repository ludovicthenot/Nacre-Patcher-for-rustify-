//! The more playful designs of the progress bar.
use super::*;

impl Look {
    /// Beads on a string that hop as high as their band is loud.
    pub(super) fn beads(&self, p: &mut Painter, a: Rect, level: impl Fn(f32) -> f32, top: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let pitch = [8., 11., 15.][self.style.bars.min(2)];
        for x in places(a, pitch, 4.) {
            let size = 3.6 + (pitch * 0.74 - 3.6) * level(x);
            let c = color(x);
            let b = Rect::from_center_size(vec2(x, top(x)), vec2(size, size));
            p.gradient(b, Corner::Capsule, c.lerp(Color::WHITE, 0.5), c, vec2(0.4, 1.));
        }
    }

    /// A board of small lamps that light up from the middle.
    pub(super) fn dots(&self, p: &mut Painter, a: Rect, reach: f32, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        const ROW: f32 = 4.4;
        let pitch = [4.8, 6., 8.][self.style.bars.min(2)];
        let rows = (reach / ROW).round().max(1.) as i32;
        for x in places(a, pitch, 2.8) {
            let (v, c) = (level(x), color(x));
            for k in -rows..=rows {
                let lit = if k == 0 { 1. } else { smooth(v * (rows as f32 + 0.6) - k.abs() as f32 + 0.7) };
                let size = 1.5 + 1.4 * lit;
                let at = vec2(x, a.center().y + k as f32 * ROW);
                p.fill(Rect::from_center_size(at, vec2(size, size)), Corner::Capsule, c.fade(0.16 + 0.84 * lit));
            }
        }
    }

    /// Three threads of silk that wind around each other.
    pub(super) fn ribbon(&self, p: &mut Painter, a: Rect, reach: f32, turn: f32, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let thread = |k: usize, x: f32| {
            let (bend, pace) = [(0.045, 1.), (0.058, -0.8), (0.034, 0.6)][k];
            a.center().y + reach * level(x) * ((x - a.left()) * bend + turn * pace + k as f32 * 2.1).sin()
        };
        let wide = 3. / self.ppp;
        let start = (a.left() * self.ppp).round() / self.ppp;
        for i in 0..(a.width() / wide) as usize {
            let x = start + i as f32 * wide;
            let mid = x + wide * 0.5;
            let (y0, y1) = (thread(0, mid), thread(1, mid));
            let c = color(mid);
            let b = Rect { min: vec2(x, y0.min(y1)), max: vec2(x + wide, y0.max(y1)) };
            let ends = if y0 < y1 { (0.42, 0.10) } else { (0.10, 0.42) };
            p.gradient(b, 0., c.fade(ends.0), c.fade(ends.1), vec2(0., 1.));
        }
        for (k, dim) in [(2, 0.55), (1, 0.3), (0, 0.)] {
            stroke(p, a, 1.9 - 0.25 * k as f32, |x| thread(k, x), |x| color(x).lerp(Color::gray(0.16), dim));
        }
    }

    /// A head of light with a tail that gets thicker and flickers. Every kick
    /// throws sparks behind it.
    pub(super) fn comet(&self, p: &mut Painter, a: Rect, px: f32, reach: f32, shape: &Shape, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let cy = a.center().y;
        p.fill(Rect::from_center_size(a.center(), vec2(a.width(), 1.8)), Corner::Capsule, Color::white(0.24));
        let long = (px - a.left()).max(0.);
        let part = |x: f32| ((x - a.left()) / long.max(1.)).clamp(0., 1.);
        let wide = |x: f32| {
            let flame = (0.35 * reach * level(x) + 2.5 * shape.beat) * shape.awake;
            1.8 + (2.2 + flame) * part(x).powf(2.4)
        };
        let hue = |x: f32| Color::gray(0.34).lerp(color(x), smooth(part(x) * 1.6));
        look::taper(p, a.left(), px, cy, 2, self.ppp, wide, hue);
        let c = self.tint.at((long / a.width().max(1.)).clamp(0., 1.));
        for r in &shape.ripples {
            let (front, height) = r.now();
            for s in 0..4 {
                let s = s as f32;
                let x = px - front * (0.35 + 0.24 * s);
                let y = cy + (s * 2.4 + 0.7).sin() * reach * 0.85 * (front / 90.).min(1.);
                if x > a.left() && height > 0.02 {
                    let size = 3.4 * height.sqrt();
                    p.fill(Rect::from_center_size(vec2(x, y), vec2(size, size)), Corner::Capsule, c.lerp(Color::WHITE, 0.4).fade(height));
                }
            }
        }
        let head = 7. + 5. * shape.beat * shape.awake;
        let b = Rect::from_center_size(vec2(px, cy), vec2(head, head));
        p.shadow(b.expand(3.), Corner::Capsule, 9., c.fade(0.75));
        p.fill(b, Corner::Capsule, Color::WHITE);
    }

    /// Soft blocks side by side. The one that plays fills up.
    pub(super) fn blocks(&self, p: &mut Painter, a: Rect, px: f32, reach: f32, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        const GAP: f32 = 4.;
        let want = [14., 22., 34.][self.style.bars.min(2)];
        let n = ((a.width() + GAP) / (want + GAP)).round().max(1.);
        let w = (a.width() + GAP) / n - GAP;
        for i in 0..n as usize {
            let x = a.left() + i as f32 * (w + GAP);
            let v = (level(x + w * 0.2) + level(x + w * 0.5) + level(x + w * 0.8)) / 3.;
            let b = Rect::from_center_size(vec2(x + w * 0.5, a.center().y), vec2(w, 5. + (2. * reach - 5.).max(0.) * v));
            let paint = |p: &mut Painter, c: Color| {
                p.gradient(b, Corner::Radius(4.2), c.lerp(Color::WHITE, 0.2 * v.min(1.)), c, vec2(0., 1.));
            };
            if px <= x || px >= x + w {
                paint(p, color(x + w * 0.5));
                continue;
            }
            paint(p, Color::white(0.30));
            let done = Rect { min: vec2(x, b.top()), max: vec2(px, b.bottom()) };
            let mask = p.add_mask(done, 0., false, Default::default());
            p.with_mask(mask, |p| paint(p, self.tint.at((px - a.left()) / a.width()).lerp(Color::WHITE, 0.4)));
        }
    }

    /// Four strings, from the bass on top to the treble, that really swing.
    pub(super) fn strings(&self, p: &mut Painter, a: Rect, reach: f32, shape: &Shape, bulge: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        const STRINGS: usize = 4;
        let part = BANDS / STRINGS;
        for k in 0..STRINGS {
            let loud = shape.levels[k * part..(k + 1) * part].iter().sum::<f32>() / part as f32;
            let away = (k as f32 - 1.5) * reach * 0.42;
            let waves = 5. + 3. * k as f32;
            let swing = reach * 0.40 * loud * (shape.turn * (5. + k as f32)).cos();
            let y = |x: f32| {
                let u = (x - a.left()) / a.width();
                a.center().y + away * (1. + 0.9 * bulge(x)) + swing * (u * waves * std::f32::consts::PI).sin()
            };
            stroke(p, a, 1.9 - 0.2 * k as f32, y, &color);
        }
    }
}

impl Look {
    /// A chain of rings that open with the sound and reach into each other.
    pub(super) fn rings(&self, p: &mut Painter, a: Rect, reach: f32, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let pitch = [7., 10., 14.][self.style.bars.min(2)];
        for x in places(a, pitch, 4.) {
            let v = level(x);
            let size = 3.4 + (2. * reach - 3.4).max(0.) * v;
            let b = Rect::from_center_size(vec2(x, a.center().y), vec2(size, size));
            let c = color(x);
            p.fill(b, Corner::Capsule, c.fade(0.10 * v.min(1.)));
            p.stroke(b, Corner::Capsule, 1.5, c);
        }
    }

    /// Two strands that turn around each other, with rungs between them.
    pub(super) fn helix(&self, p: &mut Painter, a: Rect, reach: f32, turn: f32, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let angle = |x: f32| (x - a.left()) * 0.105 + turn * 1.1;
        let wide = |x: f32| 2.2 + (reach - 2.2).max(0.) * (0.30 + 0.70 * level(x)) * ends(a, x);
        let cy = a.center().y;
        for x in places(a, 7.5, 2.) {
            let y = wide(x) * angle(x).sin();
            if y.abs() > 2. {
                p.line(vec2(x, cy - y), vec2(x, cy + y), 1.2, color(x).fade(0.34));
            }
        }
        // The strand in front is the bright one, and they change places.
        for back in [true, false] {
            for side in [1., -1.] {
                let mut last: Option<Vec2> = None;
                let steps = (a.width() / 2.5).ceil().max(1.) as usize;
                for i in 0..=steps {
                    let x = a.left() + a.width() * i as f32 / steps as f32;
                    let depth = side * angle(x).cos();
                    let at = vec2(x, cy + side * wide(x) * angle(x).sin());
                    if let (true, Some(from)) = ((depth < 0.) == back, last) {
                        let dim = 0.62 * smooth(0.5 - depth * 0.9);
                        p.line(from, at, 2. + 0.6 * depth, color(x).lerp(Color::gray(0.13), dim));
                    }
                    last = Some(at);
                }
            }
        }
    }

    /// A glass tube that fills up. The sound moves the surface.
    pub(super) fn liquid(&self, p: &mut Painter, a: Rect, px: f32, reach: f32, shape: &Shape, level: impl Fn(f32) -> f32) {
        let half = (reach * 0.72).clamp(2.4, 10.);
        let cy = a.center().y;
        let tube = Rect::from_center_size(a.center(), vec2(a.width() + 6., 2. * half));
        p.fill(tube, Corner::Capsule, Color::white(0.09));
        let mask = p.add_mask(tube.shrink(1.6), Corner::Capsule, false, Default::default());
        let glow = self.tint.at(((px - a.left()) / a.width().max(1.)).clamp(0., 1.));
        p.with_mask(mask, |p| {
            let wide = 2. / self.ppp;
            let start = (tube.left() * self.ppp).round() / self.ppp;
            for i in 0..((px - start) / wide).max(0.) as usize {
                let x = start + i as f32 * wide;
                let mid = x + wide * 0.5;
                let swell = 0.10 * ((mid - a.left()) * 0.055 - shape.turn * 1.7).sin() * shape.awake;
                // It climbs the last bit of the way like water at a wall.
                let front = 0.35 * smooth(1. - (px - mid) / 14.);
                let full = (0.50 + 0.42 * level(mid) + swell + front).min(1.);
                let y = cy + half - 2. * half * full;
                let c = self.tint.at(((mid - a.left()) / a.width()).clamp(0., 1.));
                let b = Rect { min: vec2(x, y), max: vec2(x + wide, cy + half) };
                p.gradient(b, 0., c.lerp(Color::WHITE, 0.32), c.lerp(Color::BLACK, 0.16), vec2(0., 1.));
            }
            // Bubbles rise after a kick.
            for r in &shape.ripples {
                let (front, height) = r.now();
                for s in 0..3 {
                    let s = s as f32;
                    let at = vec2(px - 10. - front * (0.5 + 0.5 * s), cy + half * (0.7 - front / 90. + 0.2 * s));
                    if at.x > a.left() && height > 0.02 {
                        let size = 1.4 + 1.5 * height;
                        p.fill(Rect::from_center_size(at, vec2(size, size)), Corner::Capsule, Color::white(0.75 * height.min(1.)));
                    }
                }
            }
        });
        p.stroke(tube, Corner::Capsule, 1., Color::white(0.20));
        let shine = rect(tube.left() + half, tube.top() + 1.8, tube.width() - 2. * half, 1.2);
        p.fill(shine, Corner::Capsule, Color::white(0.16));
        p.shadow(Rect::from_center_size(vec2(px, cy), vec2(6., half)), Corner::Capsule, 10., glow.fade(0.3 * shape.beat));
    }

    /// Curtains of light that stand on the track and fold slowly.
    pub(super) fn aurora(&self, p: &mut Painter, a: Rect, reach: f32, turn: f32, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let foot = a.center().y + 5.;
        let wide = 2. / self.ppp;
        let start = (a.left() * self.ppp).round() / self.ppp;
        for i in 0..(a.width() / wide) as usize {
            let x = start + i as f32 * wide;
            let mid = x + wide * 0.5;
            let c = color(mid);
            for (k, bend, pace) in [(0., 0.071, 0.50), (1., 0.113, -0.36)] {
                let fold = ((mid - a.left()) * bend + turn * pace + 1.6 * ((mid - a.left()) * 0.021 - turn * 0.22).sin() + k * 2.).sin();
                let light = 0.30 + 0.70 * (0.5 + 0.5 * fold).powi(2);
                let tall = (reach + 11.) * (0.14 + 0.86 * level(mid).powf(0.8)) * (0.76 + 0.24 * fold);
                let hue = if k == 0. { c } else { c.lerp(SKY.fade(c.a), 0.45) };
                let b = Rect { min: vec2(x, foot - tall), max: vec2(x + wide, foot) };
                p.gradient(b, 0., hue.fade(0.), hue.fade(0.92 * light), vec2(0., 1.));
            }
        }
        look::taper(p, a.left(), a.right(), foot, 2, self.ppp, |_| 1.8, color);
    }

    /// A tape that winds from one reel to the other as the song goes on.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn cassette(&self, p: &mut Painter, a: Rect, px: f32, reach: f32, shape: &Shape, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        const HUB: f32 = 3.6;
        let cy = a.center().y;
        let full = reach.clamp(HUB, 12.);
        let part = ((px - a.left()) / a.width()).clamp(0., 1.);
        // What leaves one reel arrives on the other: their areas add up.
        let wound = |u: f32| (HUB * HUB + (full * full - HUB * HUB) * u).sqrt();
        let hum = |x: f32| cy + 0.45 * reach * level(x) * ends(a, x) * ((x - a.left()) * 0.16 - shape.turn * 5.).sin();
        stroke(p, a, 1.9, hum, &color);
        for (x, size, c) in [(a.left(), wound(1. - part), color(a.left())), (a.right(), wound(part), color(a.right()))] {
            let at = vec2(x, cy);
            let b = Rect::from_center_size(at, vec2(size, size) * 2.);
            p.shadow(b, Corner::Capsule, 4., Color::black(0.4));
            p.gradient(b, Corner::Capsule, Color::gray(0.24), Color::gray(0.13), vec2(0., 1.));
            p.stroke(b, Corner::Capsule, 1.4, c.lerp(Color::gray(0.13), 0.2));
            p.fill(Rect::from_center_size(at, vec2(HUB, HUB) * 1.7), Corner::Capsule, c);
            // A small reel has to turn faster for the same tape.
            let angle = shape.turn * 9. / size;
            for k in 0..3 {
                let d = angle + k as f32 * std::f32::consts::TAU / 3.;
                let d = vec2(d.cos(), d.sin());
                p.line(at + d * 0.8, at + d * (HUB * 0.85 - 0.8), 1.1, Color::gray(0.10));
            }
        }
    }

    /// Blades of grass. Loud bands grow them, and a slow wind goes through.
    pub(super) fn grass(&self, p: &mut Painter, a: Rect, reach: f32, turn: f32, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let pitch = [3.6, 4.8, 6.8][self.style.bars.min(2)];
        let foot = a.center().y + 6.;
        for (i, x) in places(a, pitch, 2.).enumerate() {
            let own = chance(i);
            let tall = 3. + (reach + 6.) * level(x) * (0.72 + 0.42 * own);
            let wind = (turn * 1.4 - (x - a.left()) * 0.034).sin() + 0.5 * (own - 0.5);
            let lean = wind * tall * 0.30;
            let c = color(x);
            let (low, mid, tip) = (vec2(x, foot), vec2(x + lean * 0.28, foot - tall * 0.55), vec2(x + lean, foot - tall));
            p.line(low, mid, 2., c.lerp(Color::gray(0.10), 0.34));
            p.line(mid, tip, 1.5, c);
        }
    }

    /// Stars along the way. Loud ones shine, and a thin line joins them.
    pub(super) fn stars(&self, p: &mut Painter, a: Rect, reach: f32, shape: &Shape, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let pitch = [8., 11., 16.][self.style.bars.min(2)];
        let mut last: Option<Vec2> = None;
        for (i, x) in places(a, pitch, 3.).enumerate() {
            let (up, own) = (chance(i) - 0.5, chance(i + 97));
            let v = level(x);
            let at = vec2(x, a.center().y + up * 2. * reach * (0.25 + 0.75 * v) + (shape.turn + own * 6.).sin() * 0.8);
            let c = color(x);
            if let Some(from) = last {
                p.line(from, at, 0.9, c.fade(0.30));
            }
            last = Some(at);
            let size = 1.8 + 3.4 * v * (0.45 + 0.55 * own);
            p.fill(Rect::from_center_size(at, vec2(size, size)), Corner::Capsule, c);
            let shine = smooth((v * (0.6 + 0.6 * own) - 0.42) / 0.4);
            if shine > 0.02 {
                let long = (2.5 + 5. * own) * shine;
                let white = c.lerp(Color::WHITE, 0.5).fade(0.8 * shine);
                p.line(at - vec2(long, 0.), at + vec2(long, 0.), 0.9, white);
                p.line(at - vec2(0., long), at + vec2(0., long), 0.9, white);
            }
        }
    }

    /// One line that climbs from step to step like a skyline.
    pub(super) fn steps(&self, p: &mut Painter, a: Rect, reach: f32, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let want = [8., 12., 18.][self.style.bars.min(2)];
        let n = (a.width() / want).round().max(1.) as usize;
        let wide = a.width() / n as f32;
        let foot = a.center().y + 6.;
        let top = |i: usize| foot - 1. - (reach + 5.) * level(a.left() + (i as f32 + 0.5) * wide);
        for i in 0..n {
            let (x, y) = (a.left() + i as f32 * wide, top(i));
            let c = color(x + wide * 0.5);
            p.gradient(Rect { min: vec2(x, y), max: vec2(x + wide, foot + 1.) }, 0., c.fade(0.34), c.fade(0.03), vec2(0., 1.));
        }
        for i in 0..n {
            let (x, y) = (a.left() + i as f32 * wide, top(i));
            let c = color(x + wide * 0.5);
            if i > 0 {
                p.line(vec2(x, top(i - 1)), vec2(x, y), 2., color(x));
            }
            p.line(vec2(x, y), vec2(x + wide, y), 2., c);
        }
    }
}

/// A number from 0 to 1 that belongs to `i` and stays the same.
fn chance(i: usize) -> f32 {
    ((i as f32 * 12.9898).sin() * 43758.547).rem_euclid(1.)
}

/// Middles of things `size` wide that fill the track from end to end.
fn places(a: Rect, pitch: f32, size: f32) -> impl Iterator<Item = f32> {
    let n = ((a.width() - size) / pitch).floor().max(1.);
    let step = (a.width() - size) / n;
    (0..=n as usize).map(move |i| a.left() + size * 0.5 + i as f32 * step)
}
