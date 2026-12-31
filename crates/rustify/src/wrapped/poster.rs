//! A printed poster for every chapter: flat colors, few shapes, words as large as they go.
use super::kit::*;
use super::Chapter;
use crate::*;
use look::{ease_out, smooth};
use rust_glass::geometry::lerp;
use rust_glass::text::TextAlign;
use std::f32::consts::{PI, TAU};

const INK: Color = Color::hex(0x15151a);
const PAPER: Color = Color::hex(0xf4f3f0);
const SUN: Color = Color::hex(0xf7b916);
const TOMATO: Color = Color::hex(0xe5452a);
const COBALT: Color = Color::hex(0x2347c5);
const FOREST: Color = Color::hex(0x0e5b45);
const SKY: Color = Color::hex(0xbdd8ea);

/// The paper and what is printed on it.
fn paper(c: Chapter) -> (Color, Color) {
    match c {
        Chapter::Opening | Chapter::End => (SUN, INK),
        Chapter::Time => (COBALT, PAPER),
        Chapter::Artist => (TOMATO, PAPER),
        Chapter::Songs => (PAPER, INK),
        Chapter::Hour => (INK, PAPER),
        Chapter::Days => (SKY, INK),
    }
}
/// What the buttons on top are drawn with.
pub fn ink(c: Chapter) -> Color {
    // The bars hang behind them.
    if c == Chapter::Time { INK } else { paper(c).1 }
}

pub fn draw(ui: &mut Ui, screen: Rect, b: Rect, s: &Scene) {
    let new = paper(s.chapter).0;
    let Some((old, gone, age)) = s.was else {
        ui.painter().fill(screen, 0., new);
        return if s.age > 0. { page(ui, screen, b, s, s.chapter, s.age) };
    };
    ui.painter().fill(screen, 0., paper(old).0);
    page(ui, screen, b, s, old, age);
    // The next poster is pasted over it in strips, from the side it comes from.
    let forth = s.from.is_none_or(|f| f < s.n);
    let count = 6;
    let w = screen.width() / count as f32;
    let mut p = ui.painter();
    for i in 0..count {
        let order = if forth { i } else { count - 1 - i };
        let t = smooth((gone * 1.7 - 0.7 * order as f32 / (count - 1) as f32).clamp(0., 1.));
        let h = screen.height() * t;
        let x = screen.left() + w * i as f32;
        let a = if i % 2 == 0 { Rect { min: vec2(x, screen.bottom() - h), max: vec2(x + w + 0.6, screen.bottom()) } } else { Rect { min: vec2(x, screen.top()), max: vec2(x + w + 0.6, screen.top() + h) } };
        p.fill(a, 0., new)
    }
}
fn page(ui: &mut Ui, screen: Rect, b: Rect, s: &Scene, chapter: Chapter, age: f32) {
    let (u, wide, d) = (unit(b), wide(b), s.tale);
    let (w, h) = (b.width(), b.height());
    let (_, ink) = paper(chapter);
    let huge = hand(ui, &["Arial Black"], Weight::Black);
    let bold = hand(ui, &[], Weight::Bold);
    let at = |x: f32, y: f32| b.min + vec2(w * x, h * y);
    let ball = |c: Vec2, r: f32| Rect::from_center_size(c, Vec2::splat(r * 2.));
    // Things have weight: they come fast and settle without a bounce.
    let go = |from: f32, secs: f32| ease_out((age - from) / secs);
    let small = 21. * u.max(0.75);
    match chapter {
        Chapter::Opening => {
            let mut p = ui.painter();
            let r = if wide { h * 0.35 } else { w * 0.36 };
            let c = if wide { at(0.74, 0.40) } else { at(0.66, 0.30) };
            p.fill(ball(vec2(c.x, lerp(screen.top() - r, c.y, go(0., 1.0))), r), Corner::Capsule, TOMATO);
            // A quarter of a circle grows out of the corner.
            let q = if wide { h * 0.40 } else { w * 0.26 } * go(0.25, 1.0);
            p.fill(ball(screen.max, q), Corner::Capsule, COBALT);
            for n in 0..4 {
                let long = (if wide { w * 0.20 } else { w * 0.26 }) * go(0.35 + 0.09 * n as f32, 0.8);
                let thick = 13. * u;
                p.fill(rect(b.left() + w * 0.06, b.top() + h * 0.13 + thick * 1.9 * n as f32, long.max(0.1), thick), Corner::Capsule, INK)
            }
            drop(p);
            let l = huge.wrap(ui, &d.title, if wide { 176. * u } else { (w * 0.165).min(120.) }, if wide { w * 0.66 } else { w * 0.88 }, TextAlign::Left);
            let y = b.bottom() - h * 0.13 - l.size.y;
            lift(ui, vec2(b.left() + w * 0.055, y), &l, ink, come(age - 0.45, 0.));
            let l = bold.fit(ui, tr("What you listened to, told in a minute."), small, 12., w * if wide { 0.6 } else { 0.72 });
            fade(ui, vec2(b.left() + w * 0.06, b.bottom() - h * 0.105), &l, ink, age - 1.1, 0.)
        }
        Chapter::Time => {
            // The bars hang from the top of the sheet.
            let n = d.bars.len().max(1);
            let step = screen.width() / n as f32;
            let mut p = ui.painter();
            for (i, v) in d.bars.iter().enumerate() {
                let t = go(0.05 + 0.5 * i as f32 / n as f32, 0.9);
                let tall = (h * 0.46 * v.max(0.015) + (b.top() - screen.top())) * t;
                let gap = (step * 0.10).min(7.);
                let a = Rect { min: vec2(screen.left() + step * i as f32 + gap, screen.top() - 40.), max: vec2(screen.left() + step * (i + 1) as f32 - gap, screen.top() + tall) };
                p.fill(a, (step * 0.24).min(18.), if *v >= 0.999 { TOMATO } else { SUN })
            }
            drop(p);
            let whole = huge.fit(ui, &i18n::format_count(d.minutes), h * 0.40, 48., w * 0.88);
            let l = huge.lay(ui, &counted(d.minutes, (age - 0.35) / 1.4), whole.font_size);
            let x = b.left() + w * 0.06;
            let y = b.bottom() - h * 0.15 - whole.size.y * 0.97;
            lift(ui, vec2(x, y), &l, ink, come(age - 0.3, 0.));
            let title = bold.lay(ui, &format!("{} · {}", d.title, d.unit), 30. * u.max(0.66));
            let foot = b.bottom() - h * 0.145;
            fade(ui, vec2(x, foot), &title, ink, age - 0.7, 0.);
            let l = bold.fit(ui, &d.about, small, 12., w * 0.88);
            fade(ui, vec2(x, foot + title.size.y + 2.), &l, ink.fade(0.8), age - 0.85, 0.)
        }
        Chapter::Artist => {
            let r = if wide { h * 0.375 } else { (w * 0.40).min(h * 0.27) };
            let c = if wide { at(0.70, 0.44) } else { at(0.5, 0.34) };
            let t = go(0., 0.9);
            let mut p = ui.painter();
            // Printed a little beside the photo, the way cheap posters are.
            p.fill(ball(c + vec2(-r * 0.10, r * 0.10) * t, r * t), Corner::Capsule, INK);
            let a = ball(c, r * lerp(0.6, 1., t));
            p.fill(a, Corner::Capsule, SUN.fade(smooth(age / 0.2)));
            if let Some((id, aspect)) = s.pics.artists.first().copied().flatten() {
                p.image(a, Corner::Capsule, id, fill_uv(aspect, a), Color::white(smooth((age - 0.1) / 0.35)))
            }
            drop(p);
            let (name, _) = &d.artists[0];
            let l = huge.fit(ui, name, 142. * u.max(0.5), 30., w * 0.80);
            let y = if wide { b.top() + h * 0.50 } else { b.top() + h * 0.60 };
            let x = b.left() + w * 0.055;
            // A plate with the name slides open over the photo.
            let t = go(0.35, 0.75);
            let plate = rect(x, y, l.size.x + 48. * u, l.size.y * 1.02);
            let part = Rect { min: plate.min, max: vec2(plate.left() + plate.width() * t, plate.bottom()) };
            if t > 0. {
                ui.painter().fill(part, 18. * u, INK);
                let clip = ui.clip;
                ui.clip = clip.intersect(part);
                ui.painter().text(plate.min + vec2(24. * u, l.size.y * 0.01), &l, PAPER);
                ui.clip = clip
            }
            let l = bold.fit(ui, tr("The voice you came back to"), 28. * u.max(0.7), 14., w * 0.5);
            let above = if wide { y - l.size.y - 12. * u } else { b.top() + h * 0.60 + plate.height() + 10. };
            lift(ui, vec2(x + 2., above), &l, ink, come(age - 0.2, 0.));
            let below = if wide { plate.bottom() + 16. * u } else { above + l.size.y + 4. };
            let l = bold.wrap(ui, &d.together, small, if wide { w * 0.36 } else { w * 0.88 }, TextAlign::Left);
            fade(ui, vec2(x + 2., below), &l, ink, age - 0.8, 0.);
            // Who comes next, along the lower edge.
            let others = &d.artists[1..d.artists.len().min(if wide { 5 } else { 4 })];
            let step = w * 0.89 / others.len().max(1) as f32;
            for (n, (name, _)) in others.iter().enumerate() {
                let x = x + step * n as f32;
                let y = b.bottom() - h * 0.105;
                let t = go(0.7 + 0.1 * n as f32, 0.7);
                ui.painter().fill(rect(x, y - 10. * u, (step - 18. * u) * t, 4. * u.max(0.7)), Corner::Capsule, ink.fade((t > 0.) as u8 as f32));
                let number = huge.lay(ui, &(n + 2).to_string(), 24. * u.max(0.62));
                let l = bold.fit(ui, name, 24. * u.max(0.62), 12., step - 34. * u - number.size.x);
                lift(ui, vec2(x, y), &number, SUN, come(age - 0.8 - 0.1 * n as f32, 0.));
                lift(ui, vec2(x + number.size.x + 10. * u, y + (number.size.y - l.size.y) * 0.5), &l, ink, come(age - 0.8 - 0.1 * n as f32, 0.))
            }
        }
        Chapter::Songs => {
            // Every song is a bar as long as it was played.
            let songs = &d.songs[..d.songs.len().min(5)];
            let l = huge.fit(ui, tr("The songs you kept playing"), 46. * u.max(0.6), 18., w * 0.88);
            lift(ui, vec2(b.left() + w * 0.055, b.top() + h * 0.085), &l, ink, come(age, 0.));
            let top = b.top() + h * 0.105 + l.size.y;
            let share = [1.75f32, 1.25, 1., 0.9, 0.8];
            let sum: f32 = share[..songs.len()].iter().sum();
            let gap = 8. * u;
            let room = (b.bottom() - h * 0.045 - top - gap * songs.len() as f32).min(h * 0.19 * sum);
            let most = songs[0].2.max(1) as f32;
            let mut y = top + gap;
            for (n, (title, names, plays, say)) in songs.iter().enumerate() {
                let tall = room * share[n] / sum;
                let t = go(0.15 + 0.11 * n as f32, 0.95);
                let part = lerp(if wide { 0.50 } else { 0.72 }, 0.95, (*plays as f32 / most).powf(1.4));
                let a = Rect { min: vec2(screen.left() - 60., y), max: vec2(screen.left() + screen.width() * part * t, y + tall) };
                let (fill, on) = [(TOMATO, PAPER), (COBALT, PAPER), (SUN, INK), (FOREST, PAPER), (INK, PAPER)][n];
                y += tall + gap;
                if t <= 0. {
                    continue;
                }
                let round = (tall * 0.30).min(34. * u);
                ui.painter().fill(a, round, fill);
                let clip = ui.clip;
                ui.clip = clip.intersect(a);
                let z = tall - 16. * u;
                let c = rect(b.left() + w * 0.055, a.top() + 8. * u, z, z);
                picture(&mut ui.painter(), c, z * 0.17, s.pics.songs.get(n).copied().flatten(), on.fade(0.2));
                let end = screen.left() + screen.width() * part;
                let count = bold.lay(ui, say, (tall * 0.20).clamp(12., 26.));
                let x = c.right() + 20. * u;
                let room = end - x - count.size.x - 46. * u;
                let l = huge.fit(ui, title, (tall * 0.36).min(66. * u.max(0.6)), 14., room);
                let who = bold.fit(ui, names, (tall * 0.18).clamp(11.5, 24.), 11., room);
                let mid = a.center().y;
                let from = mid - (l.size.y + who.size.y) * 0.5;
                ui.painter().text(vec2(x, from), &l, on);
                ui.painter().text(vec2(x, from + l.size.y), &who, on.fade(0.85));
                let at = vec2(end - count.size.x - 26. * u, mid - count.size.y * 0.5);
                fade(ui, at, &count, on, age - 0.7 - 0.1 * n as f32, 0.);
                ui.clip = clip
            }
        }
        Chapter::Hour => {
            let r = if wide { h * 0.41 } else { (w * 0.42).min(h * 0.29) };
            let c = if wide { at(0.71, 0.53) } else { at(0.5, 0.36) };
            let inner = r * 0.36;
            let thick = inner * TAU / 24. * 0.70;
            let mut p = ui.painter();
            // The sun in the middle, and the hours around it.
            p.fill(ball(c, r * 0.22 * go(0., 0.8)), Corner::Capsule, SUN);
            for (n, v) in d.hours.iter().enumerate() {
                let t = go(0.2 + 0.55 * n as f32 / 24., 0.8);
                let turn = (n as f32 + 0.5) / 24. * TAU - PI * 0.5;
                let way = vec2(turn.cos(), turn.sin());
                let end = lerp(inner, r, v.max(0.03) * t).max(inner + 0.1);
                p.line(c + way * inner, c + way * end, thick, if n == d.hour { TOMATO } else { PAPER }.fade((t > 0.) as u8 as f32))
            }
            drop(p);
            let x = b.left() + w * 0.055;
            let room = if wide { w * 0.42 } else { w * 0.88 };
            let l = huge.fit(ui, &format!("{}:00", d.hour), 210. * u, 40., room);
            let y = if wide { b.top() + h * 0.50 - l.size.y * 0.5 } else { b.top() + h * 0.69 };
            let say = bold.lay(ui, tr("Your hour"), 30. * u.max(0.7));
            lift(ui, vec2(x + 4., y - say.size.y * if wide { 0.8 } else { 0.7 }), &say, SUN, come(age - 0.2, 0.));
            lift(ui, vec2(x, y), &l, ink, come(age - 0.3, 0.));
            let part = bold.wrap(ui, d.part, 27. * u.max(0.7), room, TextAlign::Left);
            fade(ui, vec2(x + 4., y + l.size.y), &part, ink, age - 0.8, 0.)
        }
        Chapter::Days => {
            // A sheet of dots. The longest row is printed in red.
            let n = d.days.len() + d.first;
            let field = if wide { Rect { min: at(0.45, 0.10), max: at(0.955, 0.94) } } else { Rect { min: at(0.06, 0.09), max: at(0.94, 0.60) } };
            let weeks = n.div_ceil(7);
            // As many columns as let the dots be large.
            let cols = if weeks <= 6 { 7 } else { ((n as f32 * field.width() / field.height()).sqrt().ceil() as usize).max(7) };
            let from = if weeks <= 6 { d.first } else { 0 };
            let rows = (d.days.len() + from).div_ceil(cols);
            let cell = (field.width() / cols as f32).min(field.height() / rows as f32);
            let start = field.center() - vec2(cell * cols as f32, cell * rows as f32) * 0.5;
            let mut p = ui.painter();
            for (i, v) in d.days.iter().enumerate() {
                let place = i + from;
                let (x, y) = (place % cols, place / cols);
                let t = go(0.1 + 0.75 * (x + y) as f32 / (cols + rows) as f32, 0.6);
                if t <= 0. {
                    continue;
                }
                let c = start + vec2(x as f32 + 0.5, y as f32 + 0.5) * cell;
                let red = i >= d.run.0 && i < d.run.0 + d.run.1;
                let z = if *v <= 0. { 0.14 } else { 0.40 + 0.54 * v };
                p.fill(ball(c, cell * 0.5 * z * t), Corner::Capsule, if *v <= 0. { INK.fade(0.35) } else if red { TOMATO } else { COBALT })
            }
            drop(p);
            let room = if wide { w * 0.36 } else { w * 0.88 };
            let words = d.on.split_once(' ').unwrap_or((&d.on, ""));
            let number = huge.fit(ui, words.0, 250. * u, 60., room);
            let l = huge.fit(ui, words.1, 62. * u.max(0.6), 20., room);
            let x = b.left() + w * 0.055;
            let about = bold.wrap(ui, &d.row, small, room, TextAlign::Left);
            let tall = number.size.y * 0.86 + l.size.y + about.size.y + 14. * u;
            let y = if wide { b.top() + h * 0.52 - tall * 0.5 } else { b.top() + h * 0.63 };
            lift(ui, vec2(x, y), &number, ink, come(age - 0.15, 0.));
            lift(ui, vec2(x + 4., y + number.size.y * 0.86), &l, TOMATO, come(age - 0.3, 0.));
            fade(ui, vec2(x + 4., y + number.size.y * 0.86 + l.size.y + 14. * u), &about, ink, age - 0.8, 0.)
        }
        Chapter::End => {
            let mut p = ui.painter();
            let r = b.width().min(b.height()) * 0.42;
            p.fill(ball(vec2(screen.left(), screen.bottom()), r * go(0., 0.9)), Corner::Capsule, TOMATO);
            p.fill(ball(vec2(screen.right(), screen.top()), r * 0.86 * go(0.12, 0.9)), Corner::Capsule, COBALT)
        }
    }
}
pub fn tile(ui: &mut Ui, a: Rect, s: &Scene, on: f32) {
    let mut p = ui.painter();
    p.fill(a, 0., SUN);
    let k = a.width().max(a.height() * 0.5);
    // The shapes go once around, slowly.
    let turn = s.clock * 0.35;
    let c = a.min + vec2(a.width() * 0.60, a.height() * 0.34) + vec2(turn.cos(), turn.sin()) * k * 0.05;
    let r = k * lerp(0.36, 0.42, on);
    p.fill(Rect::from_center_size(c, Vec2::splat(r * 2.)), Corner::Capsule, TOMATO);
    p.fill(Rect::from_center_size(vec2(a.left(), a.top() + a.height() * 0.68), Vec2::splat(k * lerp(0.62, 0.74, on))), Corner::Capsule, COBALT);
    for n in 0..4 {
        let long = a.width() * (0.30 + 0.12 * (s.clock * 0.8 + n as f32 * 0.9).sin());
        let thick = k * 0.032;
        p.fill(rect(a.left() + a.width() * 0.10, a.top() + a.height() * 0.09 + thick * 2. * n as f32, long, thick), Corner::Capsule, INK)
    }
}
pub fn ground(p: &mut rust_glass::Painter, a: Rect) {
    p.fill(a, 0., SUN);
    let k = a.width().min(a.height());
    let ball = |c: Vec2, r: f32| Rect::from_center_size(c, Vec2::splat(r * 2.));
    p.fill(ball(vec2(a.right(), a.bottom()), k * 0.40), Corner::Capsule, TOMATO);
    p.fill(ball(vec2(a.right() - k * 0.02, a.top()), k * 0.13), Corner::Capsule, COBALT)
}
