//! The more playful designs of the progress bar.
use super::*;

impl Look {
    /// Beads on a string that hop as high as their band is loud. The one below
    /// the pearl makes room for it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn beads(&self, p: &mut Painter, a: Rect, px: f32, out: f32, level: impl Fn(f32) -> f32, top: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let pitch: f32 = [8., 11., 15.][self.style.bars.min(2)];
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

    /// A veil of fine threads between two slow waves. Where the waves cross it turns over.
    pub(super) fn silk(&self, p: &mut Painter, a: Rect, reach: f32, shape: &Shape, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        const THREADS: usize = 10;
        let cy = a.center().y;
        // Steps of a hundredth keep the picture whole when `turn` wraps.
        let (one, two) = (shape.turn * 0.46, shape.turn * 0.31);
        for k in 0..THREADS {
            let t = k as f32 / (THREADS - 1) as f32;
            let y = |x: f32| {
                let d = x - a.left();
                let wide = (reach + 2.) * (0.10 + 0.90 * level(x)) * shape.awake;
                let top = (d * 0.031 - one).sin() + 0.35 * (d * 0.077 + two).sin();
                let low = (d * 0.024 + two + 2.2).sin() - 0.35 * (d * 0.063 - one).sin();
                cy + wide * (top + (low - top) * t)
            };
            // The hems catch the light.
            let hem = (t * 2. - 1.).abs().powi(3);
            wire(p, a.left(), a.right(), 3.5, |_| 0.8 + 0.7 * hem, y, |x| color(x).fade(0.34 + 0.62 * hem));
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

    /// A strip of paper in folds. The sound pushes them together, and one side of every fold lies
    /// in the shade.
    pub(super) fn paper(&self, p: &mut Painter, a: Rect, reach: f32, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        const THICK: f32 = 8.;
        let want: f32 = [13., 18., 25.][self.style.bars.min(2)];
        let n = (a.width() / want).round().max(2.) as usize;
        let step = a.width() / n as f32;
        let cy = a.center().y;
        let corner = |i: usize| {
            let v = level(a.left() + i as f32 * step);
            let side = if i % 2 == 0 { -1. } else { 1. };
            (cy + side * (reach * 0.86) * v, v)
        };
        let wide = 2. / self.ppp;
        let mut edges = [Vec::with_capacity(n + 1), Vec::with_capacity(n + 1)];
        for i in 0..=n {
            let (x, (y, _)) = (a.left() + i as f32 * step, corner(i));
            let c = color(x);
            for (edge, up) in edges.iter_mut().zip([-0.5, 0.5]) {
                edge.push(Knot::new(vec2(x, y + up * THICK), 0.9, c.lerp(Color::WHITE.fade(c.a), 0.35)))
            }
            if i == n {
                break;
            }
            let (next, v) = corner(i + 1);
            let deep = smooth((v + corner(i).1) * 0.9);
            let (from, to) = ((x * self.ppp).round() / self.ppp, ((x + step) * self.ppp).round() / self.ppp);
            for k in 0..((to - from) / wide).ceil() as usize {
                let left = from + k as f32 * wide;
                let right = (left + wide).min(to);
                let t = (((left + right) * 0.5 - x) / step).clamp(0., 1.);
                let y = y + (next - y) * t;
                let c = color(x + step * t);
                let dark = Color { r: c.r * 0.34, g: c.g * 0.34, b: c.b * 0.34, a: c.a };
                // Paper is a little brighter towards the fold that is up.
                let c = if i % 2 == 0 { c.lerp(dark, 0.10 + 0.62 * deep) } else { c.lerp(Color::WHITE.fade(c.a), 0.22 * deep) };
                p.fill(Rect { min: vec2(left, y - THICK * 0.5), max: vec2(right, y + THICK * 0.5) }, 0., c)
            }
        }
        for edge in &edges {
            p.path(edge)
        }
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

impl Look {
    /// A branch of a cherry tree. The buds open where the song has been, the sound opens them wider,
    /// and every kick shakes a few petals loose.
    pub(super) fn blossom(&self, p: &mut Painter, a: Rect, px: f32, reach: f32, shape: &Shape, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        use std::f32::consts::{FRAC_PI_2, TAU};
        /// Seconds that a petal needs to the ground.
        const FALLS: f32 = 0.85;
        let pitch: f32 = [17., 23., 31.][self.style.bars.min(2)];
        let cy = a.center().y + 3.5;
        let branch = |x: f32| {
            let d = x - a.left();
            cy + 1.9 * (d * 0.021).sin() + 1.0 * (d * 0.057 + 1.7).sin()
        };
        let bark = |x: f32| {
            let c = color(x);
            c.lerp(Color::gray(0.16).fade(c.a), 0.42)
        };
        wire(p, a.left(), a.right(), 2., |x| 1.7 + 0.7 * ((x - a.left()) * 0.11).sin(), branch, &bark);
        let petal = |p: &mut Painter, from: Vec2, angle: f32, long: f32, wide: f32, c: Color| {
            let way = vec2(angle.cos(), angle.sin()) * long;
            p.path(&[Knot::new(from + way * 0.10, wide * 0.25, c), Knot::new(from + way * 0.58, wide, c), Knot::new(from + way * 0.92, wide * 0.55, c.lerp(Color::WHITE.fade(c.a), 0.3))])
        };
        for (i, x) in places(a, pitch, pitch).enumerate() {
            let (own, v, c) = (chance(i), level(x), color(x));
            let opens = smooth((px - x) / 16. + 0.5);
            // Most of them stand on the branch, and some hang from it.
            let side = if chance(i + 5) > 0.28 { -1. } else { 1. };
            let sway = (shape.turn * 1.1 + own * TAU).sin() * shape.awake;
            let foot = vec2(x - pitch * 0.12, branch(x - pitch * 0.12));
            let stem = 2.6 + 2.4 * own + (reach * 0.62) * v * (0.35 + 0.65 * opens);
            let at = foot + vec2(pitch * 0.12 + (own - 0.5) * 3. + sway * (0.5 + v), side * stem);
            p.path(&[Knot::new(foot, 1.4, bark(x)), Knot::new(foot.lerp(at, 0.55) + vec2(0.9, 0.), 1.1, bark(x)), Knot::new(at, 0.9, bark(x))]);
            let r = pitch * (0.20 + 0.05 * chance(i + 11)) * (0.62 + 0.38 * opens) * (1. + 0.35 * v * opens);
            let pink = c.lerp(Color::WHITE.fade(c.a), 0.30 + 0.25 * v);
            // Closed, all petals point to where the bud does.
            let spin = own * TAU + 0.12 * sway;
            for k in 0..5 {
                let out = (k as f32 - 2.) / 2.;
                let angle = side * FRAC_PI_2 + out * (0.30 + (TAU * 0.4 - 0.30) * opens) + spin * opens;
                petal(p, at, angle, r * (1. + 0.12 * (1. - opens)), r * 0.72, if k % 2 == 0 { pink } else { pink.lerp(c, 0.35) })
            }
            if opens > 0.02 {
                p.fill(Rect::from_center_size(at, Vec2::splat(r * 0.42)), Corner::Capsule, c.lerp(Color::hex(0xffe9a8), 0.75).fade(opens))
            }
            // ----- the petals that let go -----
            for kick in shape.ripples.iter().filter(|k| k.strength > 0.05 && (k.nth as usize + i) % 4 == 0) {
                let t = (kick.since - 0.12 * chance(i + 40)) / FALLS;
                if !(0. ..1.).contains(&t) || opens < 0.5 {
                    continue;
                }
                let turn = chance(i + 7 * (kick.nth as usize % 50)) * TAU;
                // Air carries it from one side to the other while it sinks.
                let to = at + vec2(5. * t + 4.5 * (t * 7. + turn).sin(), -3.5 * (t * 9.).min(1.) * (1. - t) + 15. * t * t);
                let shown = smooth(t * 8.) * smooth((1. - t) * 3.);
                petal(p, to, turn + 3.4 * (t * 5. + turn).sin(), r * 0.95, r * 0.66, pink.fade(shown))
            }
        }
    }

    /// Candles. What was played burns, and the sound makes the flames tall. The others wait with
    /// a glow at the wick.
    pub(super) fn candles(&self, p: &mut Painter, a: Rect, px: f32, reach: f32, shape: &Shape, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let pitch: f32 = [9., 12., 16.][self.style.bars.min(2)];
        let wide = pitch * 0.38;
        let foot = a.center().y + 10.;
        for (i, x) in places(a, pitch, wide).enumerate() {
            let (v, c) = (level(x), color(x));
            let top = foot - 6. - 5. * chance(i);
            p.gradient(rect(x - wide * 0.5, top, wide, foot - top), Corner::Radius(1.6), c.fade(0.62), c.fade(0.12), vec2(0., 1.));
            let burns = smooth((px - x) / 10. + 0.5);
            let tall = (4. + 3. * burns + (reach + 1.) * v) * (0.35 + 0.65 * burns);
            let time = shape.turn * (2.3 + chance(i + 9)) + 6. * chance(i + 3);
            let sway = (0.5 + 1.1 * v) * time.sin() * shape.awake;
            let body = (1.4 + 2. * burns + 1.6 * v).min(pitch * 0.5);
            let hot = c.lerp(Color::WHITE, 0.35 * burns);
            if burns > 0.02 {
                p.shadow(Rect::from_center_size(vec2(x, top - tall * 0.45), vec2(body, tall * 0.7)), Corner::Capsule, 6., c.fade(0.45 * burns))
            }
            p.path(&[
                Knot::new(vec2(x, top - 0.6), body * 0.55, hot.fade(0.85)),
                Knot::new(vec2(x + 0.15 * sway, top - tall * 0.30), body, hot),
                Knot::new(vec2(x + 0.55 * sway, top - tall * 0.68), body * 0.52, hot.fade(0.9)),
                Knot::new(vec2(x + sway, top - tall), 0., hot.fade(0.2)),
            ]);
            if burns > 0.02 {
                p.fill(Rect::from_center_size(vec2(x, top - tall * 0.26), vec2(body * 0.42, tall * 0.34)), Corner::Capsule, Color::WHITE.fade(0.85 * burns))
            }
        }
    }

    /// A town at night. Houses grow with the sound, and behind their windows the light goes on.
    pub(super) fn skyline(&self, p: &mut Painter, a: Rect, reach: f32, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let unit: f32 = [7., 9.5, 13.][self.style.bars.min(2)];
        let foot = a.center().y + 10.;
        let mut x = a.left();
        let mut i = 0;
        while x < a.right() - 3. {
            let wide = (unit * (0.75 + 0.75 * chance(i + 2))).min(a.right() - x);
            let mid = x + wide * 0.5;
            let (v, c) = (level(mid), color(mid));
            let tall = 5. + 5. * chance(i) + (reach + 1.) * v;
            let b = rect(x + 0.5, foot - tall, wide - 1., tall);
            p.gradient(b, Corner::Radius(1.6), c.fade(0.34 + 0.30 * v), c.fade(0.08), vec2(0., 1.));
            // Every fourth one has a mast.
            if chance(i + 17) > 0.75 {
                p.fill(rect(mid - 0.5, b.top() - 4., 1., 4.), 0., c.fade(0.5))
            }
            let (cols, rows) = (((wide - 2.) / 3.4).floor().max(1.) as usize, ((tall - 2.) / 3.8).floor().clamp(0., 6.) as usize);
            let left = mid - (cols as f32 * 3.4 - 1.7) * 0.5;
            for n in 0..cols * rows {
                let lit = smooth((v * 1.5 + 0.22 - chance(i * 31 + n * 7)) * 4.);
                if lit > 0.02 {
                    let at = vec2(left + (n % cols) as f32 * 3.4, b.top() + 2. + (n / cols) as f32 * 3.8);
                    p.fill(Rect::from_min_size(at, vec2(1.7, 2.)), 0.4, c.lerp(Color::WHITE, 0.45).fade(lit))
                }
            }
            x += wide;
            i += 1
        }
    }

    /// Koi in their pond. They swim along with the song at their own depth, the loud ones with wide
    /// strokes, and with every kick some of them leap out of the water.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn shoal(&self, p: &mut Painter, a: Rect, px: f32, reach: f32, shape: &Shape, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        const JOINTS: usize = 9;
        /// Seconds in the air, and until the farthest one leaps too.
        const AIR: f32 = 0.46;
        const LATE: f32 = 0.10;
        let pitch: f32 = [19., 26., 35.][self.style.bars.min(2)];
        let cy = a.center().y;
        // Quarters of a hundredth would tear the picture where `turn` wraps.
        let pace = |low: f32, wide: f32, i: usize| ((low + wide * chance(i)) * 100.).round() / 100.;
        // Every third one leaps, always others, and those near the cursor first. Gives how far the
        // leap is, which goes on to 1.5 while the drops fall, and how strong the kick was.
        let leap = |i: usize, home: f32| {
            // One of any three next to each other, in another order each time.
            let k = i / 3;
            let turn = ((i % 3 * (1 + k % 2)) as u32 + (chance(k * 3 + 7) * 3.) as u32) % 3;
            let late = LATE * ((home - px).abs() / 160.).min(1.) + 0.04 * chance(i + 60);
            let of = |r: &Ripple| ((r.since - late) / AIR, r.strength);
            shape.ripples.iter().filter(|r| r.nth % 3 == turn && r.strength > 0.05).map(of).find(|(t, _)| (0. ..1.5).contains(t))
        };
        let homes: Vec<(f32, Option<(f32, f32)>)> = places(a, pitch, pitch).enumerate().map(|(i, x)| (x, leap(i, x))).collect();
        // Those in the air are above all others.
        for above in [false, true] {
            for (i, &(home, leap)) in homes.iter().enumerate() {
                let (t, strong) = leap.unwrap_or((1., 0.));
                if (t < 1.) != above {
                    if above && strong > 0. {
                        self.splash(p, i, home, cy, t - 1., strong, color(home));
                    }
                    continue;
                }
                let high = if above { 4. * t * (1. - t) * (0.55 + 0.45 * strong.min(1.)) } else { 0. };
                let v = level(home);
                // Those far down are smaller and pale. In the air they come towards the eye.
                let near = (0.45 + 0.55 * chance(i * 5 + 2)).max(high);
                let slow = shape.turn * pace(0.22, 0.30, i + 40) + 6.3 * chance(i + 4);
                let side = if i % 2 == 0 { -1. } else { 1. };
                let x = home + pitch * 0.40 * slow.sin() * shape.awake;
                let swims = cy + side * (2. + 0.62 * reach * (0.25 + 0.75 * v)) * (0.55 + 0.45 * (slow * 2.).cos());
                // Not as high as the buttons.
                let y = (swims - high * (reach * 0.6 + 4.)).max((cy - reach.min(10.) - 3.).min(swims));
                let long = pitch * (0.62 + 0.38 * near) * (1. + 0.12 * v + 0.16 * high);
                let beat = shape.turn * pace(2.6, 1.4, i + 12) + 6.3 * chance(i + 21);
                // Up with the nose first, over, and down with the nose first.
                let (sin, cos) = if above { (-0.62 * (t * std::f32::consts::TAU).sin()).sin_cos() } else { (0., 1.) };
                // The stroke starts behind the head and grows towards the tail. In the air the back is round.
                let bend = |k: f32| {
                    (0.35 + v) * long * 0.13 * (1.15 - k).powf(1.5) * (beat - 3.4 * (1. - k)).sin() * shape.awake + high * long * 0.75 * (k - 0.5).powi(2)
                };
                let at = |k: f32, out: f32| {
                    let (dx, dy) = (long * (k - 0.5), bend(k) + out);
                    vec2(x + dx * cos - dy * sin, y + dx * sin + dy * cos)
                };
                // Fins and body lie over each other, so none of them may let the other through.
                let c = color(home).lerp(self.tint.at(((home - a.left()) / a.width()).clamp(0., 1.)), 0.55 * high);
                let part = c.a * (0.55 + 0.45 * near);
                let c = Color::rgb(0.09 + (c.r - 0.09) * part, 0.09 + (c.g - 0.09) * part, 0.09 + (c.b - 0.09) * part);
                let light = c.lerp(Color::WHITE.fade(c.a), 0.55);
                let fat = long * 0.24;
                // Two veils behind, two fins beside, and the body over them.
                let sway = (beat - 4.2).sin() * long * 0.05 * shape.awake;
                for s in [-1., 1.] {
                    p.path(&[
                        Knot::new(at(0.18, 0.), fat * 0.30, c),
                        Knot::new(at(0.04, s * long * 0.05 + sway), fat * 0.42, c.fade(0.7)),
                        Knot::new(at(-0.14, s * long * 0.12 + sway * 1.6), 0.5, c.fade(0.15)),
                    ]);
                    let fin = 0.5 + 0.5 * (beat * 0.5 + s).sin() * shape.awake;
                    p.path(&[
                        Knot::new(at(0.70, s * fat * 0.30), fat * 0.34, c.fade(0.8)),
                        Knot::new(at(0.60 - 0.05 * fin, s * fat * (0.78 + 0.25 * fin)), 0.5, c.fade(0.25)),
                    ])
                }
                let body: [Knot; JOINTS] = std::array::from_fn(|j| {
                    let k = 0.14 + 0.86 * j as f32 / (JOINTS - 1) as f32;
                    // Widest behind the head, round at the mouth.
                    let wide = (1. - ((k - 0.70) / 0.62).powi(2)).max(0.) * if k > 0.70 { 1. - 1.9 * (k - 0.70) } else { 1. };
                    Knot::new(at(k, 0.), (fat * wide).max(0.7), c.lerp(light, smooth((k - 0.35) / 0.5)))
                });
                p.path(&body);
                if above {
                    self.splash(p, i, x, swims, t, strong, c)
                }
            }
        }
    }
    /// The few drops a koi takes along out of the water, and those where it falls back.
    #[allow(clippy::too_many_arguments)]
    fn splash(&self, p: &mut Painter, i: usize, x: f32, y: f32, t: f32, strong: f32, c: Color) {
        let t = t * 2.;
        if !(0. ..1.).contains(&t) {
            return;
        }
        for n in 0..3 {
            let out = (n as f32 - 1.) * (3.5 + 3. * chance(i * 7 + n)) * t;
            let up = 4. * t * (1. - t) * (4. + 4. * chance(i * 11 + n)) * strong.min(1.);
            let size = 1.5 * (1. - 0.5 * t);
            p.fill(Rect::from_center_size(vec2(x + out, y - up), Vec2::splat(size)), Corner::Capsule, c.lerp(Color::WHITE, 0.4).fade(0.7 * (1. - t)))
        }
    }

    /// The scale of a radio. A lens lies over the place of the song, and the marks stretch with
    /// the sound.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn tuner(&self, p: &mut Painter, a: Rect, px: f32, reach: f32, shape: &Shape, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let want: f32 = [4.2, 5.6, 7.6][self.style.bars.min(2)];
        let n = (a.width() / want).round().max(1.) as usize;
        let step = a.width() / n as f32;
        let foot = a.center().y + 8.;
        let tall = reach + 8.;
        let lens = |d: f32| (-(d / 30.).powi(2)).exp();
        for i in 0..=n {
            let home = a.left() + i as f32 * step;
            let d = home - px;
            // Under the glass the marks stand further apart.
            let x = home + d * 0.75 * lens(d);
            let v = level(home);
            let part = if i % 10 == 0 { 1. } else if i % 5 == 0 { 0.72 } else { 0.42 };
            let h = (4. + 7. * part + tall * 0.72 * part * v + 5. * lens(d) * part).min(tall + 3.);
            let c = color(home);
            let w = 1. + 0.5 * lens(d) + if i % 10 == 0 { 0.4 } else { 0. };
            let b = Rect { min: vec2(x - w * 0.5, foot - h), max: vec2(x + w * 0.5, foot) };
            p.fill(b, Corner::Capsule, c.fade(0.45 + 0.55 * part));
        }
        let glow = self.tint.at(((px - a.left()) / a.width().max(1.)).clamp(0., 1.));
        let hand = Rect { min: vec2(px - 1., foot - tall - 2.), max: vec2(px + 1., foot + 3.) };
        p.shadow(hand.expand(1.), Corner::Capsule, 8., glow.fade(0.35 + 0.45 * shape.beat));
        p.fill(hand, Corner::Capsule, glow.lerp(Color::WHITE, 0.7));
    }

    /// Three rows of dunes behind each other. The near ones are taller and move faster.
    pub(super) fn dunes(&self, p: &mut Painter, a: Rect, reach: f32, shape: &Shape, level: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        let foot = a.center().y + 10.;
        let wide = 2. / self.ppp;
        let start = (a.left() * self.ppp).round() / self.ppp;
        for (k, (long, pace, up, high)) in [(0.052, 0.17, 0.50, 0.50), (0.037, 0.29, 0.24, 0.62), (0.026, 0.43, 0., 0.74)].into_iter().enumerate() {
            let ridge = |x: f32| {
                let d = (x - a.left()) * long - shape.turn * pace + 2.1 * k as f32;
                // Steep on the side away from the wind.
                let hill = 0.5 + 0.5 * (d + 0.55 * d.sin()).sin();
                let v = level(x);
                foot - 2. - (reach + 9.) * (up * (0.25 + 0.75 * v.sqrt()) + high * v * (0.30 + 0.70 * hill)) * shape.awake.max(0.04) * 0.82
            };
            let near = [0.34, 0.58, 1.][k];
            for i in 0..(a.width() / wide) as usize {
                let x = start + i as f32 * wide;
                let c = color(x + wide * 0.5);
                let b = Rect { min: vec2(x, ridge(x + wide * 0.5)), max: vec2(x + wide, foot) };
                p.gradient(b, 0., c.fade(0.50 * near), c.fade(0.04), vec2(0., 1.));
            }
            wire(p, a.left(), a.right(), 2.5, |_| 1. + 0.7 * near, ridge, |x| color(x).fade(0.35 + 0.65 * near));
        }
    }

    /// Letters of a keyboard. In silence they are a line of `=` with an arrow, like in a terminal.
    /// The sound piles them up to both sides, heavy ones in the middle and light ones outside, and
    /// a kick mixes them up on its way.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn ascii(&self, p: &mut Painter, a: Rect, px: f32, reach: f32, shape: &Shape, level: impl Fn(f32) -> f32, ripple: impl Fn(f32) -> f32, color: impl Fn(f32) -> Color) {
        const HEAVY: &[u8] = b"@#W%M8&$QB";
        const MIDDLE: &[u8] = b"XZkxo0C7Yv=+*";
        const LIGHT: &[u8] = b":;~-^\"!,'.";
        let size: f32 = [8., 9.6, 12.][self.style.bars.min(2)];
        let style = rust_glass::text::TextStyle::new(size).weight(Weight::Bold).mono();
        let (pitch, high) = (size * 0.56, size * 0.80);
        let cy = a.center().y;
        let pick = |set: &[u8], i: usize, turn: usize| set[(chance(i * 13 + turn * 7) * (set.len() - 1) as f32).round() as usize] as char;
        for (i, x) in places(a, pitch, pitch).enumerate() {
            let hit = ripple(x);
            let v = level(x).max(0.) * shape.awake;
            // Every one changes at its own time, and the loud ones more often.
            let pace = if hit > 0.25 { 9. } else { 1.6 };
            let tall = v * (reach + high * 0.5) / high;
            let c = color(x);
            let ahead = x > px;
            let arrow = (x - px).abs() < pitch * 0.5;
            for k in -3i32..=3 {
                let far = k.unsigned_abs() as f32;
                // How much of this letter is there.
                let there = (tall - far + 0.75).clamp(0., 1.);
                let turn = (shape.turn * pace + 5. * chance(i * 3 + k.unsigned_abs() as usize)) as usize;
                let letter = match (k, there) {
                    (0, _) if arrow => '>',
                    (0, _) if tall < 0.45 => if ahead { '-' } else { '=' },
                    (_, t) if t < 0.08 => continue,
                    _ => {
                        let set = match far / tall.max(0.6) {
                            q if q < 0.36 => HEAVY,
                            q if q < 0.72 => MIDDLE,
                            _ => LIGHT,
                        };
                        pick(set, i * 7 + (k + 3) as usize, turn)
                    }
                };
                let there = if k == 0 { 1. } else { there * (1. - 0.16 * far) };
                p.letter(vec2(x, cy + k as f32 * high), letter, &style, c.fade(there))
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
