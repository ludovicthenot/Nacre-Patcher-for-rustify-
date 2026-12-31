//! A clear night. The sky turns on to the next chapter, and what one has listened to stands in it.
use super::kit::*;
use super::Chapter;
use crate::*;
use look::{ease_out, smooth};
use rust_glass::geometry::lerp;
use rust_glass::paint::Knot;
use rust_glass::text::TextAlign;
use std::f32::consts::{PI, TAU};

const HIGH: Color = Color::hex(0x050a1a);
const LOW: Color = Color::hex(0x1d3358);
const HILL: Color = Color::hex(0x04070f);
const STAR: Color = Color::hex(0xf2f4fb);
const WARM: Color = Color::hex(0xffdfae);

fn ball(c: Vec2, r: f32) -> Rect {
    Rect::from_center_size(c, Vec2::splat(r * 2.))
}
/// The sky with its stars. `spin` turns it, `rush` is how fast it does so right now.
fn heaven(p: &mut rust_glass::Painter, a: Rect, spin: f32, rush: f32, clock: f32, count: usize) {
    p.gradient(a, 0., HIGH, LOW, vec2(0., 1.));
    // A little light is left behind the hills.
    p.gradient(Rect { min: vec2(a.left(), a.bottom() - a.height() * 0.34), max: a.max }, 0., Color::hex(0x6b5a6e).fade(0.), Color::hex(0x8a6a62).fade(0.42), vec2(0., 1.));
    let pole = vec2(a.center().x, a.top() + a.height() * 0.70);
    let far = vec2(a.width() * 0.7, a.height() * 0.9).length() * 1.25;
    for n in 0..count {
        let r = far * dice(n * 3).sqrt();
        let turn = dice(n * 3 + 1) * TAU + spin;
        let at = pole + vec2(turn.cos(), turn.sin()) * r;
        if !a.contains(at) || at.y > a.top() + a.height() * 0.84 {
            continue;
        }
        let much = dice(n * 3 + 2);
        let z = lerp(1.1, 3.2, much * much * much);
        let low = 1. - smooth((at.y - a.top()) / a.height() * 1.25 - 0.25);
        let twinkle = 0.82 + 0.18 * (clock * (0.7 + much) + n as f32).sin();
        let ink = STAR.lerp(WARM, dice(n * 7 + 5) * 0.6).fade((0.42 + 0.58 * much) * low * twinkle);
        if rush > 0.01 {
            // They draw lines while the sky moves.
            let back = turn - rush * 0.16;
            let half = turn - rush * 0.08;
            let place = |t: f32| pole + vec2(t.cos(), t.sin()) * r;
            p.path(&[Knot::new(place(back), z * 0.6, ink.fade(0.)), Knot::new(place(half), z * 0.8, ink.fade(0.4)), Knot::new(at, z, ink)])
        } else {
            p.fill(ball(at, z * 0.7), Corner::Capsule, ink)
        }
    }
}
fn hills(p: &mut rust_glass::Painter, a: Rect) {
    let (w, h) = (a.width(), a.height());
    for (x, y, r, much) in [(0.16, 0.875, 0.95, 0.70), (0.88, 0.89, 0.80, 0.84), (0.48, 0.935, 1.5, 1.)] {
        let r = w.max(h) * r;
        p.fill(ball(a.min + vec2(w * x, h * y + r), r), Corner::Capsule, LOW.lerp(HILL, much))
    }
}
/// A round picture lit from the upper left, with some of its light around it.
fn planet(p: &mut rust_glass::Painter, c: Vec2, r: f32, pic: Pic, t: f32) {
    let a = ball(c, r * lerp(0.7, 1., t));
    p.shadow(a.shrink(r * 0.1), Corner::Capsule, r * 0.55, Color::hex(0x9db8e8).fade(0.34 * t));
    let opacity = Color::white(t);
    match pic {
        Some((id, aspect)) => p.image(a, Corner::Capsule, id, fill_uv(aspect, a), opacity),
        None => p.fill(a, Corner::Capsule, Color::hex(0x55648c).fade(t)),
    }
    p.gradient(a, Corner::Capsule, Color::white(0.12 * t), HIGH.fade(0.62 * t), vec2(0.8, 1.))
}

pub fn draw(ui: &mut Ui, screen: Rect, b: Rect, s: &Scene) {
    let (u, wide, d) = (unit(b).max(0.6), wide(b), s.tale);
    let (w, h) = (b.width(), b.height());
    let goal = s.n as f32 * 0.62;
    let spin = if s.still { goal } else { ui.ctx.animate(s.id("spin"), goal, Tuning::new(1.2, 1.)) + s.clock * 0.005 };
    let rush = s.was.map_or(0., |w| (w.1 * PI).sin().max(0.)).max(if s.still { 0. } else { 1. - smooth(s.clock / 1.3) });
    let mut p = ui.painter();
    heaven(&mut p, screen, spin, rush, if s.still { 0. } else { s.clock }, (420. * (w * h / 1_070_000.).sqrt().clamp(0.7, 1.5)) as usize);
    hills(&mut p, screen);
    drop(p);
    let light = hand(ui, &["Segoe UI Light", "Corbel Light"], Weight::Regular);
    let plain = hand(ui, &[], Weight::Medium);
    let at = |x: f32, y: f32| b.min + vec2(w * x, h * y);
    let faint = STAR.fade(0.76);
    let song = |n: usize| s.pics.songs.get(n).copied().flatten();
    let small = 19. * u;
    for (chapter, age, gone) in s.both() {
        let here = 1. - smooth(gone * 1.6);
        let middle = |ui: &mut Ui, y: f32, l: &std::rc::Rc<rust_glass::text::TextLayout>, ink: Color, age: f32| fade(ui, vec2(b.center().x - l.size.x * 0.5, y), l, ink, age, gone);
        match chapter {
            Chapter::Opening => {
                // One of them falls, and the words are there.
                let t = (age - 0.35) / 0.9;
                if (0. ..1.6).contains(&t) {
                    let (from, to) = (at(0.86, 0.06), at(0.30, 0.50));
                    let head = from.lerp(to, ease_out(t.min(1.) * 0.7));
                    let tail = from.lerp(to, ease_out((t.min(1.) - 0.22).max(0.) * 0.7));
                    let seen = (1. - smooth((t - 0.7) / 0.7)) * here;
                    ui.painter().path(&[Knot::new(tail, 0.4, STAR.fade(0.)), Knot::new(head, 3. * u, STAR.fade(seen))])
                }
                let l = light.fit(ui, &d.title, 148. * u, 36., w * 0.88);
                let y = b.top() + h * 0.36;
                middle(ui, y, &l, STAR, age - 0.75);
                let about = plain.fit(ui, tr("What you listened to, told in a minute."), small, 12., w * 0.9);
                middle(ui, y + l.size.y + 6. * u, &about, faint, age - 1.3)
            }
            Chapter::Time => {
                // Left open for the whole time, a camera draws the way of the stars.
                let n = 13;
                let pole = at(0.5, if wide { 0.80 } else { 0.66 });
                let (inner, outer) = if wide { (h * 0.46, (h * 0.84).max(w * 0.60)) } else { (w * 0.52, h * 0.70) };
                let mut p = ui.painter();
                for i in 0..n {
                    let r = lerp(inner, outer, i as f32 / (n - 1) as f32);
                    let long = lerp(1.1, 2.3, dice(i + 40)) * ease_out((age - 0.05 * i as f32) / 3.4);
                    let from = -PI + 0.1 + dice(i + 90) * 0.7 + spin * 0.02;
                    let ink = [STAR, WARM, Color::hex(0xb9cdf5)][i % 3].fade(here * lerp(0.5, 0.95, dice(i + 7)));
                    if long > 0.02 {
                        bow(&mut p, pole, r, from, long, 1.7 * u, ink.fade(0.05), ink);
                        let end = from + long;
                        p.fill(ball(pole + vec2(end.cos(), end.sin()) * r, 2.2 * u), Corner::Capsule, ink)
                    }
                }
                drop(p);
                let whole = light.fit(ui, &i18n::format_count(d.minutes), 190. * u, 48., w * 0.8);
                let l = light.lay(ui, &counted(d.minutes, (age - 0.2) / 2.4), whole.font_size);
                let title = plain.fit(ui, &d.title, small, 12., w * 0.8);
                let y = b.top() + h * if wide { 0.40 } else { 0.46 };
                middle(ui, y, &title, faint, age - 0.1);
                middle(ui, y + title.size.y, &l, STAR, age - 0.2);
                let unit = light.fit(ui, &d.unit, 34. * u, 15., w * 0.8);
                let y = y + title.size.y + whole.size.y - 6. * u;
                middle(ui, y, &unit, STAR, age - 0.8);
                let about = plain.fit(ui, &d.about, small, 12., w * 0.88);
                middle(ui, y + unit.size.y + 4., &about, faint, age - 1.)
            }
            Chapter::Artist => {
                // The brightest one, and those that belong to it.
                let c = if wide { at(0.68, 0.42) } else { at(0.5, 0.30) };
                let k = if wide { h } else { (w * 0.92).min(h * 0.62) };
                let r = k * 0.155;
                let spots = [(-0.30, -0.24), (0.30, -0.20), (0.36, 0.15), (0.07, 0.33)];
                let others = d.artists.len().min(5) - 1;
                let place = |n: usize| c + vec2(spots[n].0, spots[n].1) * k;
                let mut p = ui.painter();
                for n in 0..others {
                    let t = ease_out((age - 0.5 - 0.22 * n as f32) / 0.8) * here;
                    // From one to the next, the way they are found on a map.
                    let from = if n == 0 { c } else { place(n - 1) };
                    let to = place(n);
                    if t > 0. {
                        p.line(from, from.lerp(to, t), 1.3 * u, STAR.fade(0.42 * here))
                    }
                }
                planet(&mut p, c, r, s.pics.artists.first().copied().flatten(), ease_out(age / 0.9) * here);
                for n in 0..others {
                    let t = ease_out((age - 0.8 - 0.22 * n as f32) / 0.7) * here;
                    planet(&mut p, place(n), k * (0.066 - 0.006 * n as f32), s.pics.artists.get(n + 1).copied().flatten(), t)
                }
                drop(p);
                for n in 0..others {
                    let l = plain.fit(ui, &d.artists[n + 1].0, 16. * u, 11., k * 0.32);
                    let low = place(n) + vec2(-l.size.x * 0.5, k * 0.078);
                    fade(ui, low, &l, faint, age - 1.1 - 0.22 * n as f32, gone)
                }
                let a = if wide { sub(b, w * 0.07, h * 0.06, w * 0.36, h * 0.76) } else { sub(b, 26., h * 0.60, w - 52., h * 0.3) };
                block(ui, a, [light, plain], [tr("The voice you came back to"), &d.artists[0].0, &d.together], [small, 96. * u, small], [STAR, faint], wide, age - 0.2, gone)
            }
            Chapter::Songs => {
                let songs = &d.songs[..d.songs.len().min(5)];
                let head = light.fit(ui, tr("The songs you kept playing"), 46. * u, 18., w * 0.88);
                middle(ui, b.top() + h * 0.11, &head, STAR, age - 0.1);
                let n = songs.len() as f32;
                for (i, (title, names, _, say)) in songs.iter().enumerate() {
                    let t = ease_out((age - 0.3 - 0.13 * i as f32) / 0.9) * here;
                    let age = age - 0.6 - 0.13 * i as f32;
                    if wide {
                        // They line up over the hills, the largest one first.
                        let step = (w * 0.92 / n).min(w * 0.22);
                        let r = (h * [0.138, 0.112, 0.098, 0.088, 0.080][i]).min(step * 0.46);
                        let x = b.center().x + step * (i as f32 - (n - 1.) * 0.5);
                        let bend = ((i as f32 + 0.5) / n * PI).sin();
                        let c = vec2(x, b.top() + h * 0.46 - h * 0.055 * bend + 26. * u * (1. - t));
                        planet(&mut ui.painter(), c, r, song(i), t);
                        let y = b.top() + h * 0.615;
                        let l = plain.fit(ui, title, 21. * u, 12., step - 20.);
                        fade(ui, vec2(x - l.size.x * 0.5, y), &l, STAR, age, gone);
                        let who = plain.fit(ui, names, 15.5 * u, 11., step - 20.);
                        fade(ui, vec2(x - who.size.x * 0.5, y + l.size.y + 2.), &who, faint, age, gone);
                        let say = plain.fit(ui, say, 15.5 * u, 11., step - 20.);
                        fade(ui, vec2(x - say.size.x * 0.5, y + l.size.y + who.size.y + 6.), &say, WARM.fade(0.9), age + 0.05, gone)
                    } else {
                        let step = h * 0.125;
                        let r = step * [0.42, 0.37, 0.34, 0.31, 0.29][i];
                        let c = vec2(b.left() + w * 0.18 + w * 0.05 * (i as f32 * 1.4).sin(), b.top() + h * 0.27 + step * i as f32);
                        planet(&mut ui.painter(), c, r, song(i), t);
                        let x = b.left() + w * 0.34;
                        let room = w * 0.60;
                        let l = plain.fit(ui, title, 21. * u.max(0.8), 13., room);
                        let who = plain.fit(ui, &format!("{names} · {say}"), 15. * u.max(0.8), 11., room);
                        let y = c.y - (l.size.y + who.size.y) * 0.5;
                        fade(ui, vec2(x, y), &l, STAR, age, gone);
                        fade(ui, vec2(x, y + l.size.y), &who, faint, age, gone)
                    }
                }
            }
            Chapter::Hour => {
                // The way of the moon, or of the sun, through a day.
                let (c, rx, ry) = (at(0.5, if wide { 0.70 } else { 0.60 }), w * if wide { 0.36 } else { 0.42 }, h * if wide { 0.50 } else { 0.32 });
                let place = |hour: f32| {
                    let turn = PI + PI * hour / 24.;
                    c + vec2(turn.cos() * rx, turn.sin() * ry)
                };
                let mut p = ui.painter();
                let grown = ease_out((age - 0.1) / 1.6);
                let knots: Vec<Knot> = (0..=48).map(|i| Knot::new(place(24. * i as f32 / 48. * grown), 1.2 * u, STAR.fade(0.20 * here))).collect();
                p.path(&knots);
                for (n, v) in d.hours.iter().enumerate() {
                    let t = ease_out((age - 0.3 - 1.1 * n as f32 / 24.) / 0.6) * here;
                    p.fill(ball(place(n as f32 + 0.5), lerp(1.6, 9.5, *v) * u * t), Corner::Capsule, STAR.lerp(WARM, *v).fade(0.45 + 0.5 * v))
                }
                let t = ease_out((age - 0.4) / 1.9);
                let r = h * 0.066 * lerp(0.8, 1., t);
                let m = place((d.hour as f32 + 0.5) * t);
                let day = (7..19).contains(&d.hour);
                let seen = smooth((age - 0.4) / 0.5) * here;
                let light_of = if day { WARM } else { STAR };
                p.shadow(ball(m, r * 1.1), Corner::Capsule, r * 1.4, light_of.fade(0.42 * seen));
                p.gradient(ball(m, r), Corner::Capsule, light_of.fade(seen), light_of.lerp(Color::hex(0x8f97b0), if day { 0.1 } else { 0.5 }).fade(seen), vec2(0.6, 1.));
                if !day {
                    for (x, y, z) in [(-0.30, -0.26, 0.20), (0.26, 0.04, 0.27), (-0.12, 0.42, 0.15), (0.34, -0.46, 0.11)] {
                        p.fill(ball(m + vec2(x, y) * r, r * z), Corner::Capsule, Color::hex(0x8b93ab).fade(0.36 * seen))
                    }
                }
                drop(p);
                for hour in [0, 6, 12, 18, 24] {
                    let l = plain.lay(ui, &hour.to_string(), 14. * u.max(0.85));
                    let way = (place(hour as f32) - c).normalized();
                    fade(ui, place(hour as f32) + way * 20. * u - l.size * 0.5, &l, faint, age - 1.1, gone)
                }
                let l = light.fit(ui, &format!("{}:00", d.hour), 170. * u, 50., rx * 1.5);
                let say = plain.lay(ui, tr("Your hour"), small);
                let y = c.y - ry * if wide { 0.66 } else { 0.60 };
                middle(ui, y, &say, faint, age - 0.3);
                middle(ui, y + say.size.y - 4., &l, STAR, age - 0.5);
                let part = plain.fit(ui, d.part, small, 12., rx * 1.7);
                middle(ui, y + say.size.y + l.size.y - 4., &part, faint, age - 1.)
            }
            Chapter::Days => {
                // A river of stars, one for every day. The longest row is a constellation.
                let n = d.days.len().max(1);
                let wild = if n > 40 { 1. } else { 0.55 };
                let place = |i: usize| {
                    let t = (i as f32 + 0.5) / n as f32;
                    let mid = 0.30 + 0.12 * (t * PI * 1.5 + 0.5).sin();
                    let off = (dice(i * 5 + 1) + dice(i * 5 + 2) - 1.) * 0.17 * wild;
                    b.min + vec2(w * lerp(0.05, 0.95, t), h * (mid + off))
                };
                let most = if n > 120 { 5.0 } else if n > 40 { 7. } else { 11. } * u;
                let mut p = ui.painter();
                let come = |i: usize| ease_out((age - 0.3 - 1.7 * i as f32 / n as f32) / 0.5) * here;
                let row = d.run.0..(d.run.0 + d.run.1).min(n);
                // Among very many they stand too close for lines, and are only larger and warmer.
                for i in row.clone().skip(1).filter(|_| n <= 60) {
                    let t = ease_out((age - 2.1 - 0.9 * (i - row.start) as f32 / row.len().max(1) as f32) / 0.4) * here;
                    if t > 0. {
                        let (a, b) = (place(i - 1), place(i));
                        p.line(a, a.lerp(b, t), 1.3 * u, WARM.fade(0.62 * here))
                    }
                }
                for (i, v) in d.days.iter().enumerate() {
                    let t = come(i);
                    if t <= 0. {
                        continue;
                    }
                    let mine = row.contains(&i);
                    let r = if *v <= 0. { 0.9 * u } else { lerp(0.35, 1., *v) * most * if mine && n > 60 { 0.8 } else { 0.5 } };
                    let c = place(i);
                    let twinkle = if s.still { 1. } else { 0.86 + 0.14 * (age * 1.4 + i as f32 * 2.1).sin() };
                    if *v > 0.6 && n <= 120 {
                        p.shadow(ball(c, r), Corner::Capsule, r * 2.2, STAR.fade(0.4 * t))
                    }
                    p.fill(ball(c, r * lerp(1.8, 1., t)), Corner::Capsule, if mine { WARM } else { STAR }.fade(t * twinkle * if *v <= 0. { 0.3 } else { 0.45 + 0.55 * v }))
                }
                drop(p);
                let y = b.top() + h * if wide { 0.555 } else { 0.58 };
                let l = light.fit(ui, &d.on, 116. * u, 36., w * 0.88);
                middle(ui, y, &l, STAR, age - 0.4);
                let about = plain.wrap(ui, &d.row, small, w * 0.84, TextAlign::Center);
                fade(ui, vec2(b.left() + w * 0.08, y + l.size.y + 2. * u), &about, faint, age - 0.9, gone)
            }
            Chapter::End => {}
        }
    }
}
pub fn tile(ui: &mut Ui, a: Rect, s: &Scene, on: f32) {
    let mut p = ui.painter();
    heaven(&mut p, a, s.clock * 0.05 + on * 0.25, on * (1. - on) * 4., s.clock, 190);
    let r = a.width().min(a.height() * 0.5) * 0.17;
    let turn = -1.05 + 0.25 * on;
    let m = vec2(a.center().x, a.top() + a.height() * 0.62) + vec2(turn.cos() * a.width() * 0.36, turn.sin() * a.height() * 0.36);
    p.shadow(ball(m, r * 1.1), Corner::Capsule, r * 1.4, STAR.fade(0.4));
    p.gradient(ball(m, r), Corner::Capsule, STAR, STAR.lerp(Color::hex(0x8f97b0), 0.5), vec2(0.6, 1.));
    for (x, y, z) in [(-0.30, -0.26, 0.20), (0.26, 0.04, 0.27), (-0.12, 0.42, 0.15)] {
        p.fill(ball(m + vec2(x, y) * r, r * z), Corner::Capsule, Color::hex(0x8b93ab).fade(0.36))
    }
    hills(&mut p, a)
}
pub fn ground(p: &mut rust_glass::Painter, a: Rect) {
    heaven(p, a, 0.7, 0., 0., 420);
    hills(p, a)
}
