//! The more playful designs of the progress bar.
use super::*;

impl Look {
    /// Beads on a string that hop as high as their band is loud. The one below
    /// the pearl makes room for it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn beads(&self, p: &mut Painter, a: Rect, px: f32, out: f32, level: impl Fn(f32) -> f32, top: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let pitch = [8., 11., 15.][self.style.bars.min(2)];
        stroke(p, a, 0.9, &top, |x| color(x).fade(0.28));
        for x in places(a, pitch, 4.) {
            let room = 1. - out * (1. - smooth(((x - px).abs() - 5.) / 7.));
            let size = (3.6 + (pitch * 0.74 - 3.6) * level(x)) * room;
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
        let wide = 2. / self.ppp;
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
        p.fill(Rect::from_center_size(a.center(), vec2(a.width(), 1.8)), Corner::Capsule, pale(0.24));
        let long = (px - a.left()).max(0.);
        let part = |x: f32| ((x - a.left()) / long.max(1.)).clamp(0., 1.);
        let wide = |x: f32| {
            let flame = (0.35 * reach * level(x) + 2.5 * shape.beat) * shape.awake;
            1.8 + (2.2 + flame) * part(x).powf(2.4)
        };
        let hue = |x: f32| groove(0.34).lerp(color(x), smooth(part(x) * 1.6));
        look::taper(p, a.left(), px, cy, 2, self.ppp, wide, hue);
        let c = self.tint.at((long / a.width().max(1.)).clamp(0., 1.));
        for r in &shape.ripples {
            let (front, height) = r.now();
            if height < 0.02 {
                continue;
            }
            for s in 0..7 {
                // Every spark has a way of its own and leaves a streak.
                let (far, side) = (0.22 + 0.17 * s as f32, (s as f32 * 2.4 + 0.7).sin());
                let way = |front: f32| {
                    let t = front / 90.;
                    vec2(px - front * far, cy + side * reach * (1.25 * t - 0.55 * t * t) + 2.5 * t * t)
                };
                let (head, tail) = (way(front), way(front * 0.72));
                if tail.x > a.left() {
                    let hot = c.lerp(Color::WHITE, 0.55).fade(height.sqrt());
                    p.path(&[Knot::new(tail, 0., hot.fade(0.)), Knot::new(head, 2.6 * height.sqrt(), hot)]);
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
            paint(p, pale(0.30));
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
        let steps = (a.width() / 2.5).ceil().max(1.) as usize;
        let strands = [1., -1.].map(|side| {
            (0..=steps).map(|i| {
                let x = a.left() + a.width() * i as f32 / steps as f32;
                let depth: f32 = side * angle(x).cos();
                let dim = 0.62 * smooth(0.5 - depth * 0.9);
                let at = vec2(x, cy + side * wide(x) * angle(x).sin());
                (Knot::new(at, 2. + 0.6 * depth, color(x).lerp(Color::gray(0.13), dim)), depth)
            })
            .collect::<Vec<_>>()
        });
        for back in [true, false] {
            for strand in &strands {
                woven(p, strand, back);
            }
        }
    }

    /// A glass tube that fills up. The sound moves the surface.
    pub(super) fn liquid(&self, p: &mut Painter, a: Rect, px: f32, reach: f32, shape: &Shape, level: impl Fn(f32) -> f32) {
        let half = (reach * 0.72).clamp(2.4, 10.);
        let cy = a.center().y;
        let tube = Rect::from_center_size(a.center(), vec2(a.width() + 6., 2. * half));
        p.fill(tube, Corner::Capsule, pale(0.09));
        let mask = p.add_mask(tube.shrink(0.8), Corner::Capsule, false, Default::default());
        let glow = self.tint.at(((px - a.left()) / a.width().max(1.)).clamp(0., 1.));
        p.with_mask(mask, |p| {
            let tone = |x: f32| self.tint.at(((x - a.left()) / a.width()).clamp(0., 1.));
            let surface = |x: f32, lag: f32| {
                let wave = 0.10 * ((x - a.left()) * 0.055 - shape.turn * (1.7 - lag) + 2.4 * lag).sin() * shape.awake;
                let full = (0.50 + 0.10 * lag + 0.42 * level(x + 9. * lag) + wave).min(1.);
                cy + half - 2. * half * full
            };
            let start = (tube.left() * self.ppp).round() / self.ppp;
            let wide = 2. / self.ppp;
            // The front is round, like that of a drop in a pipe.
            let round = |x: f32| {
                let t = 1. - ((px - x) / half).clamp(0., 1.);
                half * (1. - t * t).sqrt()
            };
            // Behind the bright wave a second one runs at its own pace.
            for (lag, light) in [(1., 0.34), (0., 1.)] {
                for i in 0..((px - start) / wide).max(0.) as usize {
                    let x = start + i as f32 * wide;
                    let mid = x + wide * 0.5;
                    let (top, foot) = (surface(mid, lag).max(cy - round(mid)), cy + round(mid));
                    let c = tone(mid);
                    let b = Rect { min: vec2(x, top), max: vec2(x + wide, foot.max(top)) };
                    p.gradient(b, 0., c.lerp(Color::WHITE, 0.32).fade(light), c.lerp(Color::BLACK, 0.16).fade(light), vec2(0., 1.));
                }
            }
            let shore = |x: f32| surface(x, 0.).max(cy - round(x));
            wire(p, start, px, 2., |_| 1.3, shore, |x| tone(x).lerp(Color::WHITE, 0.62));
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
        p.stroke(tube, Corner::Capsule, 1., pale(0.20));
        let shine = rect(tube.left() + half, tube.top() + 1.8, tube.width() - 2. * half, 1.2);
        p.fill(shine, Corner::Capsule, pale(0.16));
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
            // It bends more and gets thinner towards the tip.
            let blade: [Knot; 5] = std::array::from_fn(|k| {
                let t = k as f32 / 4.;
                let shade = c.lerp(Color::gray(0.10), 0.42 * (1. - t)).lerp(Color::WHITE, 0.16 * t);
                Knot::new(vec2(x + lean * t * t, foot - tall * t), 2.3 * (1. - 0.72 * t * t), shade)
            });
            p.path(&blade);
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
                for d in [vec2(long, 0.), vec2(0., long)] {
                    let end = |v: Vec2| Knot::new(v, 0., white.fade(0.2));
                    p.path(&[end(at - d), Knot::new(at, 1.9, white), end(at + d)]);
                }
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
        let tops: Vec<f32> = (0..n).map(top).collect();
        // Rounded corners, as large as the step allows.
        let bend = |i: usize| ((tops[i] - tops[i - 1]).abs() * 0.5).min(wide * 0.3).min(3.2);
        let arc = |r: f32, d: f32| r - (r * r - (r - d).powi(2)).max(0.).sqrt();
        let slice = 2. / self.ppp;
        let start = (a.left() * self.ppp).round() / self.ppp;
        for k in 0..(a.width() / slice) as usize {
            let x = start + k as f32 * slice;
            let mid = x + slice * 0.5;
            let i = (((mid - a.left()) / wide).max(0.) as usize).min(n - 1);
            let from = mid - a.left() - i as f32 * wide;
            // The higher side of a corner falls off, the lower one climbs.
            let mut y = tops[i];
            for (near, other, d) in [(i, i.wrapping_sub(1), from), (i + 1, i + 1, wide - from)] {
                if near > 0 && other < n && d < bend(near) {
                    y += arc(bend(near), d) * (tops[other] - tops[i]).signum();
                }
            }
            let c = color(mid);
            p.gradient(Rect { min: vec2(x, y), max: vec2(x + slice, foot + 3.) }, 0., c.fade(0.38), c.fade(0.), vec2(0., 1.));
        }
        let mut line = vec![Knot::new(vec2(a.left(), tops[0]), 2., color(a.left()))];
        for i in 1..n {
            let (x, r) = (a.left() + i as f32 * wide, bend(i));
            let down = (tops[i] - tops[i - 1]).signum();
            let mut to = |at: Vec2| line.push(Knot::new(at, 2., color(at.x)));
            for k in 0..=4 {
                let (sin, cos) = (k as f32 / 4. * std::f32::consts::FRAC_PI_2).sin_cos();
                to(vec2(x - r + r * sin, tops[i - 1] + down * r * (1. - cos)));
            }
            for k in 0..=4 {
                let (sin, cos) = (k as f32 / 4. * std::f32::consts::FRAC_PI_2).sin_cos();
                to(vec2(x + r - r * cos, tops[i] - down * r * (1. - sin)));
            }
        }
        line.push(Knot::new(vec2(a.right(), tops[n - 1]), 2., color(a.right())));
        p.path(&line);
    }
}

/// How far above the middle of the track the pendulums hang.
pub(super) const RAIL: f32 = 9.;

/// The trace of the last strokes, `behind` points left of the cursor. On its
/// right the same trace runs ahead and dies away.
pub(super) fn trace(beats: &Beats, behind: f32) -> f32 {
    /// Points the paper moves in a second.
    const PACE: f32 = 48.;
    let ahead = behind < 0.;
    let behind = behind.abs();
    let hill = |u: f32, at: f32, wide: f32| (-((u - at) / wide).powi(2)).exp();
    let mut sum = 0.;
    for (age, strength) in beats {
        // Earlier is further left.
        let u = behind - age * PACE;
        if *strength > 0.01 && u.abs() < 18. {
            // A small stroke is only a tick, without the waves around it.
            let whole = smooth((strength - 0.35) / 0.25);
            let shape = hill(u, 0., 1.5) - 0.30 * hill(u, 3., 1.3) - 0.46 * hill(u, -3., 1.4)
                + whole * (0.17 * hill(u, 8., 2.4) + 0.26 * hill(u, -9., 3.));
            sum += shape * (0.10 + 0.95 * strength) * smooth(strength * 12.);
        }
    }
    let sum = sum.clamp(-0.6, 1.15);
    if ahead { sum * 0.62 * (-behind / 170.).exp() } else { sum }
}

/// The parts of a turning line that are in front, or those at the `back`.
fn woven(p: &mut Painter, line: &[(Knot, f32)], back: bool) {
    let mut run = Vec::new();
    for (i, (knot, depth)) in line.iter().enumerate() {
        let mine = (*depth < 0.) == back;
        if mine || !run.is_empty() {
            // One knot more at both ends, so the parts reach each other.
            if run.is_empty() && i > 0 {
                run.push(line[i - 1].0);
            }
            run.push(*knot);
        }
        if !mine || i + 1 == line.len() {
            p.path(&run);
            run.clear();
        }
    }
}

impl Look {
    /// Compass needles in the field of a magnet, which is the cursor. The sound
    /// makes them tremble and a kick turns them round in a wave.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn magnet(&self, p: &mut Painter, a: Rect, px: f32, reach: f32, turn: f32, level: impl Fn(f32) -> f32, ripple: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let pitch = [7., 9., 12.][self.style.bars.min(2)];
        let cy = a.center().y;
        for row in -1..=1 {
            // The middle row stands in the gaps of the others.
            let inset = if row == 0 { pitch * 0.5 } else { 0. };
            let line = Rect { min: vec2(a.left() + inset, a.top()), max: vec2(a.right() - inset, a.bottom()) };
            let up = row as f32 * reach * 0.66;
            for x in places(line, pitch, 2.) {
                let v = level(x);
                // The field of a dipole, drawn wider than it is high.
                let d = vec2((x - px) / 3.2, up + 0.01);
                let r = d.normalized();
                let field = r * (3. * r.x) - vec2(1., 0.);
                let sway = 0.75 * v * ((x - a.left()) * 0.06 - turn * 1.6 + row as f32 * 1.1).sin();
                let (sin, cos) = (field.y.atan2(field.x) + sway + 1.9 * ripple(x) * (x - px).signum()).sin_cos();
                let half = vec2(cos, sin) * (1.9 + (pitch * 0.62 - 1.9) * v.min(1.));
                let at = vec2(x, cy + up * (0.82 + 0.18 * v));
                let c = color(x).fade(0.62 + 0.38 * smooth(v * 2.));
                // One end is bright, so it can be seen where it points.
                p.path(&[
                    Knot::new(at - half, 0.8, c.fade(0.35)),
                    Knot::new(at, 1.9, c),
                    Knot::new(at + half, 1.3, c.lerp(Color::WHITE, 0.45)),
                ]);
            }
        }
    }

    /// A zipper that the song closes. Ahead of the slider it gapes with the
    /// sound, behind it the closed teeth sway together.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn zipper(&self, p: &mut Painter, a: Rect, px: f32, reach: f32, shape: &Shape, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        const PITCH: f32 = 5.4;
        let cy = a.center().y;
        let gap = |x: f32| {
            let d = (x - px - 3.).max(0.);
            reach * 0.78 * (1. - (-d / 24.).exp()) * (0.52 + 0.48 * level(x))
        };
        let sway = |x: f32| {
            let held = smooth((px - x) / 44.);
            cy + 0.30 * reach * level(x) * held * ends(a, x) * ((x - a.left()) * 0.085 - shape.turn * 2.).sin()
        };
        for side in [-1., 1.] {
            let tape = |x: f32| sway(x) + side * (gap(x) + 3.);
            stroke(p, a, 1.5, tape, |x| color(x).lerp(Color::gray(0.13), 0.34));
            let first = a.left() + if side < 0. { 1. } else { 1. + PITCH * 0.5 };
            for i in 0..((a.right() - first) / PITCH) as usize {
                let x = first + i as f32 * PITCH;
                // A tooth stands upright on its tape.
                let run = vec2(2., tape(x + 1.) - tape(x - 1.)).normalized();
                let inwards = vec2(run.y, -run.x) * side;
                let at = vec2(x, tape(x));
                let c = color(x);
                p.path(&[Knot::new(at, 1.7, c), Knot::new(at + inwards * 4.3, 2.5, c.lerp(Color::WHITE, 0.18))]);
            }
        }
        // The slider with its tab, which swings when it is pulled.
        let swing = (self.pull / 46.) * 1.1 + 0.30 * shape.beat * shape.awake * (shape.turn * 3.).sin();
        let ring = vec2(px, cy + 4.5);
        let c = color(px - 2.).lerp(Color::WHITE, 0.55);
        p.path(&[Knot::new(ring, 2., c), Knot::new(ring + vec2(-swing.sin(), swing.cos()) * 8.5, 3.6, c)]);
        let body = Rect::from_center_size(vec2(px, cy), vec2(7.5, 10.5));
        p.shadow(body, Corner::Radius(3.4), 4., Color::black(0.4));
        p.gradient(body, Corner::Radius(3.4), c.lerp(Color::WHITE, 0.4), c, vec2(0., 1.));
    }

    /// Dominoes that the song knocks over, one after the other.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn dominoes(&self, p: &mut Painter, a: Rect, px: f32, reach: f32, turn: f32, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let pitch = [5.6, 7.4, 10.][self.style.bars.min(2)];
        let foot = a.center().y + 7.5;
        for (i, x) in places(a, pitch, 3.).enumerate() {
            let v = level(x);
            let down = smooth((px - x) / (pitch * 3.4));
            let tall = (reach + 5.) * (0.60 + 0.40 * v);
            // The lying ones jump with the sound, the standing ones tremble.
            let tremble = 0.10 * v * (turn * 5. + i as f32 * 1.7).sin();
            let (sin, cos) = (down * (1.16 - 0.34 * v) + (1. - down) * tremble).sin_cos();
            let c = color(x);
            let wide = pitch * 0.40;
            let low = vec2(x, foot - wide * 0.5);
            let tip = low + vec2(sin, -cos) * (tall - wide);
            p.path(&[Knot::new(low, wide, c.lerp(Color::gray(0.10).fade(c.a), 0.34)), Knot::new(tip, wide, c.lerp(Color::WHITE, 0.14))]);
        }
    }

    /// A coil spring. The part that was played is pushed together, and every
    /// kick runs through it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn spring(&self, p: &mut Painter, a: Rect, px: f32, reach: f32, turn: f32, level: impl Fn(f32) -> f32, ripple: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        /// Points between two windings, played and ahead.
        const TIGHT: f32 = 6.4;
        const WIDE: f32 = 11.;
        const PARTS: usize = 14;
        let tau = std::f32::consts::TAU;
        let cy = a.center().y;
        let long = (px - a.left()).max(0.);
        let windings = long / TIGHT + (a.right() - px).max(0.) / WIDE;
        let count = (windings * PARTS as f32) as usize;
        let mut line = Vec::with_capacity(count + 1);
        for i in 0..=count {
            let w = i as f32 / PARTS as f32;
            let x = if w * TIGHT < long { a.left() + w * TIGHT } else { px + (w - long / TIGHT) * WIDE };
            // The wave pushes the windings along.
            let pushed = x + 3.4 * ripple(x) * (x - px).signum();
            let (sin, cos) = (w * tau + turn * 0.5).sin_cos();
            let tall = 3. + (reach * 0.92 - 3.).max(0.) * level(x) * ends(a, x);
            let c = color(x).lerp(Color::gray(0.13), 0.42 * smooth(0.5 - 0.9 * sin));
            line.push((Knot::new(vec2(pushed + 3.4 * sin, cy - tall * cos), 1.7 + 0.5 * sin, c), sin));
        }
        woven(p, &line, true);
        woven(p, &line, false);
    }

    /// Pendulums side by side, each a little faster than the one before. They
    /// drift apart into waves and find back together after a while.
    pub(super) fn pendulums(&self, p: &mut Painter, a: Rect, shape: &Shape, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        const LONG: f32 = 17.;
        let pitch = [8., 11., 15.][self.style.bars.min(2)];
        let rail = a.center().y - RAIL;
        stroke(p, a, 1.4, |_| rail, |x| color(x).fade(0.7));
        for (i, x) in places(a, pitch, 4.).enumerate() {
            let v = level(x);
            // Steps of a hundredth keep the picture whole when `turn` wraps.
            let swing = (0.12 + 0.50 * v) * shape.awake * (shape.turn * (1.30 + 0.03 * i as f32)).sin();
            let from = vec2(x, rail);
            let at = from + vec2(swing.sin(), swing.cos()) * LONG;
            let c = color(x);
            p.path(&[Knot::new(from, 0.9, c.fade(0.35)), Knot::new(at, 0.9, c.fade(0.7))]);
            let size = 3.8 + (pitch * 0.5 - 2.) * v;
            let b = Rect::from_center_size(at, vec2(size, size));
            p.gradient(b, Corner::Capsule, c.lerp(Color::WHITE, 0.5), c, vec2(0.4, 1.));
        }
    }

    /// A keyboard. Every band plays its own key.
    pub(super) fn piano(&self, p: &mut Painter, a: Rect, reach: f32, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let want = [7., 9., 12.][self.style.bars.min(2)];
        let n = (a.width() / want).round().max(1.) as usize;
        let wide = a.width() / n as f32;
        let tall = (reach + 6.).min(20.);
        let top = a.center().y - tall * 0.5;
        let pressed = |x: f32| smooth((level(x) - 0.34) / 0.36);
        for i in 0..n {
            let x = a.left() + i as f32 * wide;
            let (c, down) = (color(x + wide * 0.5), pressed(x + wide * 0.5));
            let b = rect(x + 0.6, top + 1.6 * down, wide - 1.2, tall);
            p.gradient(b, Corner::Radius(2.4), c.fade(0.45 + 0.35 * down), c.lerp(Color::WHITE, 0.55 * down), vec2(0., 1.));
        }
        for i in 1..n {
            // Two and three black keys, like on the real thing.
            if matches!(i % 7, 0 | 3) {
                continue;
            }
            let x = a.left() + i as f32 * wide;
            let (c, down) = (color(x), pressed(x));
            let b = rect(x - wide * 0.31, top - 0.6 + 1.2 * down, wide * 0.62, tall * 0.60);
            let ink = Color::gray(0.07).lerp(Color::rgb(c.r, c.g, c.b), 0.75 * down);
            p.gradient(b, Corner::Radius(1.7), Color::gray(0.05), ink, vec2(0., 1.));
        }
    }

    /// The trace of a heart monitor: every stroke of the song writes a spike,
    /// a tall one for a kick, which stays on the paper and moves on.
    pub(super) fn heartbeat(&self, p: &mut Painter, a: Rect, px: f32, shape: &Shape, y: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        wire(p, px, a.right(), 1.25, |_| 1.7, &y, |x| color(x).fade(0.6));
        let glow = self.tint.at(((px - a.left()) / a.width().max(1.)).clamp(0., 1.));
        wire(p, a.left(), px, 1.25, |_| 5., &y, |x| color(x).fade(0.13));
        wire(p, a.left(), px, 1.25, |_| 2., &y, &color);
        let size = 5. + 2.5 * shape.beat * shape.awake;
        let b = Rect::from_center_size(vec2(px, y(px)), vec2(size, size));
        p.shadow(b.expand(2.), Corner::Capsule, 7., glow.fade(0.8));
        p.fill(b, Corner::Capsule, Color::WHITE);
    }

    /// Rain on water. Loud bands let the heavy drops fall.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn rain(&self, p: &mut Painter, a: Rect, reach: f32, shape: &Shape, level: impl Fn(f32) -> f32, ripple: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        /// Part of the time a drop is in the air.
        const FALL: f32 = 0.58;
        let pitch = [7., 10., 14.][self.style.bars.min(2)];
        let foot = a.center().y + 7.;
        let sky = foot - reach - 8.;
        let drops: Vec<(f32, f32, f32)> = places(a, pitch, 3.)
            .enumerate()
            .map(|(i, x)| {
                let pace = 1.8 + (chance(i + 31) * 10.).floor() * 0.1;
                let time = (shape.turn * pace / std::f32::consts::TAU + chance(i)).fract();
                (x + (chance(i + 5) - 0.5) * pitch * 0.6, smooth(level(x) * 1.7) * shape.awake, time)
            })
            .collect();
        let near = (18. / pitch).ceil() as usize;
        let water = |x: f32| {
            let slow = 0.7 * ((x - a.left()) * 0.05 + shape.turn).sin() * shape.awake;
            let i = ((x - a.left()) / pitch).max(0.) as usize;
            let rings = drops.iter().skip(i.saturating_sub(near)).take(2 * near + 1).map(|(at, heavy, time)| {
                let t = (time - FALL) / (1. - FALL);
                if t <= 0. {
                    return 0.;
                }
                let away = (x - at).abs();
                heavy * (1. - t) * (3.8 * (-((away - 12. * t) / 3.2).powi(2)).exp() - 2.4 * (1. - t) * (-(away / 3.).powi(2)).exp())
            });
            foot + slow - rings.sum::<f32>() - 4.5 * ripple(x)
        };
        let wide = 2. / self.ppp;
        let start = (a.left() * self.ppp).round() / self.ppp;
        for i in 0..(a.width() / wide) as usize {
            let x = start + i as f32 * wide;
            let c = color(x + wide * 0.5);
            let b = Rect { min: vec2(x, water(x + wide * 0.5)), max: vec2(x + wide, foot + 9.) };
            p.gradient(b, 0., c.fade(0.40), c.fade(0.), vec2(0., 1.));
        }
        wire(p, a.left(), a.right(), 1.25, |_| 1.8, water, &color);
        for (x, heavy, time) in &drops {
            if *heavy < 0.03 {
                continue;
            }
            let c = color(*x).lerp(Color::WHITE, 0.30);
            if *time < FALL {
                let t = time / FALL;
                let y = sky + (foot - sky) * t * t;
                let shown = c.fade(heavy * smooth(t * 3.));
                p.path(&[
                    Knot::new(vec2(*x, y - 2. - 8. * t), 0., shown.fade(0.)),
                    Knot::new(vec2(*x, y - 1.), 1.4 + 1.2 * heavy, shown),
                ]);
            } else {
                // Two small ones jump out where it fell in.
                let t = (time - FALL) / (1. - FALL);
                let size = 2. * heavy * (1. - t);
                for side in [-1., 1.] {
                    let at = vec2(x + side * (1.5 + 7. * t), foot - 26. * heavy * t * (1. - t));
                    p.fill(Rect::from_center_size(at, vec2(size, size)), Corner::Capsule, c.fade(heavy * (1. - t)));
                }
            }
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
