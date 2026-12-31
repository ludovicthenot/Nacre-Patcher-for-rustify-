//! A record on the plate. It moves and never stops: every chapter is another look at it.
use super::kit::*;
use super::Chapter;
use crate::*;
use look::{ease_out, smooth};
use rust_glass::geometry::lerp;
use rust_glass::paint::Knot;
use std::f32::consts::{PI, TAU};

/// Pixels of the picture of the record.
const SIDE: usize = 1400;

/// The color of the sleeve, which is that of the song.
pub fn sleeve((h, s): (f32, f32)) -> Color {
    Color::from_hsv(calm(h), if s < 0.06 { s } else { s.clamp(0.40, 0.66) }, 0.36)
}
/// Vinyl with its grooves and the light on them, without the label. Drawn once, by all cores.
pub fn disc(ctx: &mut Context) -> ImageId {
    let mut px = vec![255u8; SIDE * SIDE * 4];
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    let rows = SIDE.div_ceil(cores);
    std::thread::scope(|s| {
        for (part, px) in px.chunks_mut(rows * SIDE * 4).enumerate() {
            s.spawn(move || {
                for (i, px) in px.chunks_exact_mut(4).enumerate() {
                    let half = SIDE as f32 * 0.5;
                    let x = (i % SIDE) as f32 + 0.5 - half;
                    let y = (i / SIDE + part * rows) as f32 + 0.5 - half;
                    let r = (x * x + y * y).sqrt() / half;
                    let turn = y.atan2(x);
                    // Two cones of light, opposite of each other, and a weaker pair across them.
                    let cone = |at: f32, k: i32| (turn - at).cos().abs().powi(k);
                    let light = cone(-0.62, 26) + 0.34 * cone(0.72, 34);
                    // Fine grooves, and the gaps between the songs.
                    let fine = 0.5 + 0.5 * (r * 1400.).sin();
                    let slow = 0.5 + 0.5 * (r * 61. + (r * 23.).sin() * 2.).sin();
                    let gap = [0.47f32, 0.58, 0.70, 0.83].iter().any(|g| (r - g).abs() < 0.0045);
                    let played = r > 0.385 && r < 0.965 && !gap;
                    let v = if played { 13. + 5. * slow + 4. * fine + light * (30. + 34. * slow + 16. * fine) } else { 15. + light * 26. };
                    let rim = if r > 0.985 { 18. } else { 0. };
                    let v = v + rim;
                    px[0] = v as u8;
                    px[1] = v as u8;
                    px[2] = (v * 1.04) as u8
                }
            });
        }
    });
    ctx.add_image(SIDE as u32, SIDE as u32, px)
}

/// Middle, radius, and how much of it is the label.
fn pose(chapter: Chapter, b: Rect, wide: bool) -> [f32; 4] {
    let (w, h) = (b.width(), b.height());
    let [x, y, r, l] = if wide {
        match chapter {
            Chapter::Opening => [0.66 * w, 0.55 * h, 0.44 * h, 0.36],
            Chapter::Time => [0.5 * w, 1.52 * h, 0.80 * h, 0.36],
            Chapter::Artist => [0.72 * w, 0.44 * h, 0.40 * h, 0.66],
            Chapter::Songs => [0.24 * w + 0.17 * h, 0.52 * h, 0.265 * h, 0.36],
            Chapter::Hour => [0.72 * w, 0.52 * h, 0.42 * h, 0.27],
            Chapter::Days => [0.67 * w, 0.54 * h, 0.43 * h, 0.24],
            Chapter::End => [0.5 * w, 1.52 * h, 0.86 * h, 0.36],
        }
    } else {
        let r = (0.40 * w).min(0.25 * h);
        match chapter {
            Chapter::Opening => [0.5 * w, 0.33 * h, (0.52 * w).min(0.30 * h), 0.36],
            Chapter::Time => [0.5 * w, 1.40 * h, 0.80 * h, 0.36],
            Chapter::Artist => [0.5 * w, 0.32 * h, r, 0.66],
            Chapter::Songs => [0.5 * w + 0.10 * h, 0.27 * h, 0.14 * h, 0.36],
            Chapter::Hour => [0.5 * w, 0.34 * h, r, 0.27],
            Chapter::Days => [0.5 * w, 0.34 * h, r * 1.08, 0.24],
            Chapter::End => [0.5 * w, 1.6 * h, 0.8 * h, 0.36],
        }
    };
    [b.left() + x, b.top() + y, r, l]
}

pub fn draw(ui: &mut Ui, screen: Rect, b: Rect, s: &Scene) {
    let (u, wide) = (unit(b), wide(b));
    let paper = sleeve(s.hue);
    ui.painter().gradient(screen, 0., paper.lerp(Color::WHITE, 0.05), paper.lerp(Color::BLACK, 0.22), vec2(0.3, 1.));
    let goal = pose(s.chapter, b, wide);
    let glide = Tuning::new(0.85, 1.);
    let [x, y, r, label] = std::array::from_fn(|i| if s.still { goal[i] } else { ui.ctx.animate(s.id(["x", "y", "r", "l"][i]), goal[i], glide) });
    // It is laid down as the story begins.
    let laid = if s.still { 1. } else { ease_out(s.clock / 1.1) };
    let (c, r) = (vec2(x, y), r * lerp(1.16, 1., laid));
    let spin = if s.still { 0.4 } else { s.clock * 0.9 };
    let page = ui.opacity;

    // The sleeve of the first song lies behind and the record comes out of it.
    let shown = |k: Chapter| s.both().find(|b| b.0 == k);
    if let Some((_, age, gone)) = shown(Chapter::Songs) {
        let t = smooth(age / 0.7) * (1. - smooth(gone * 1.5));
        let z = if wide { 0.56 * b.height() } else { 0.30 * b.height() };
        let at = if wide { vec2(b.left() + 0.24 * b.width() - 0.03 * b.height(), b.top() + 0.52 * b.height()) } else { vec2(b.center().x - 0.06 * b.height(), b.top() + 0.27 * b.height()) };
        // Drawn over the record further down, but its shadow lies on the table.
        ui.painter().shadow(Rect::from_center_size(at + vec2(0., 14. * u), Vec2::splat(z)), z * 0.17, 40. * u, Color::black(0.4 * t));
    }

    // ----- the record -----
    let a = Rect::from_center_size(c, Vec2::splat(r * 2.));
    ui.opacity = page * laid;
    let mut p = ui.painter();
    p.shadow(a.translate(vec2(0., r * 0.05)), Corner::Capsule, r * 0.13, Color::black(0.45));
    match s.disc {
        Some(id) => p.image(a, Corner::Capsule, id, rect(0., 0., 1., 1.), Color::WHITE),
        None => p.fill(a, Corner::Capsule, Color::hex(0x121214)),
    }
    // The label turns with it. It carries the cover, or whoever is spoken about.
    let l = Rect::from_center_size(c, Vec2::splat(r * 2. * label));
    let song = s.pics.songs.first().copied().flatten();
    let artist = s.pics.artists.first().copied().flatten();
    let face = shown(Chapter::Artist).map_or(0., |(_, age, gone)| smooth(age / 0.5) * (1. - smooth(gone * 1.6)));
    p.fill(l.expand(r * 0.012), Corner::Capsule, Color::hex(0x0b0b0c));
    // A face stands upright.
    p.turned(spin * (1. - face), |p| picture(p, l, Corner::Capsule, song, paper.lerp(Color::WHITE, 0.3)));
    if face > 0. {
        if let Some((id, aspect)) = artist {
            p.image(l, Corner::Capsule, id, fill_uv(aspect, l), Color::white(face))
        }
    }
    let hole = Rect::from_center_size(c, Vec2::splat((r * 0.034).max(5.)));
    p.fill(hole.expand(r * 0.006), Corner::Capsule, Color::black(0.35 * (1. - face)));
    p.fill(hole, Corner::Capsule, paper.lerp(Color::BLACK, 0.12).fade(1. - face));
    drop(p);
    ui.opacity = page;

    for (chapter, age, gone) in s.both() {
        let here = 1. - smooth(gone * 1.5);
        let d = s.tale;
        let hands = [hand(ui, &["Franklin Gothic Medium", "Arial Narrow"], Weight::Bold), hand(ui, &[], Weight::Medium)];
        let ink = [Color::WHITE, Color::white(0.78)];
        let words = if wide { sub(b, b.width() * 0.07, 60., b.width() * 0.33, b.height() - 90.) } else { sub(b, 26., b.height() * 0.64, b.width() - 52., b.height() * 0.36) };
        let sizes = [20. * u.max(0.8), 108. * u, 19. * u.max(0.8)];
        match chapter {
            Chapter::Opening => {
                needle(ui, c, r, 0.93, age - 0.7, here, u);
                let l = hands[0].wrap(ui, &d.title, if wide { 128. * u } else { 84. * u.max(0.7) }, words.width().max(300.), rust_glass::text::TextAlign::Left);
                let at = if wide { vec2(words.left(), words.center().y - l.size.y * 0.62) } else { words.min };
                lift(ui, at, &l, ink[0], come(age - 0.35, gone));
                let about = hands[1].wrap(ui, tr("What you listened to, told in a minute."), sizes[2], words.width(), rust_glass::text::TextAlign::Left);
                fade(ui, at + vec2(2., l.size.y + 18. * u), &about, ink[1], age - 1.1, gone)
            }
            Chapter::Time => {
                // The time stands on the edge of the record like light.
                let n = d.bars.len().max(1);
                let span = (b.width() * 0.56 / r).min(0.95).asin();
                let step = span * 2. / n as f32;
                let thick = (step * r * 0.52).clamp(2., 16. * u.max(0.7));
                let mut p = ui.painter();
                for (i, v) in d.bars.iter().enumerate() {
                    let t = ease_out((age - 0.35 - 0.7 * i as f32 / n as f32) / 0.9) * here;
                    let turn = -PI * 0.5 - span + step * (i as f32 + 0.5);
                    let way = vec2(turn.cos(), turn.sin());
                    let long = b.height() * 0.13 * v * t;
                    if long > 1. {
                        let from = c + way * (r + 10. * u + thick * 0.5);
                        p.line(from, from + way * long, thick, Color::WHITE.lerp(paper, 0.10))
                    }
                }
                drop(p);
                let size = 190. * u;
                let whole = hands[0].fit(ui, &i18n::format_count(d.minutes), size, 40., b.width() * 0.86);
                let l = hands[0].lay(ui, &counted(d.minutes, (age - 0.1) / 1.6), whole.font_size);
                let y = b.top() + b.height() * 0.085;
                let title = hands[1].lay(ui, &d.title, sizes[0]);
                lift(ui, vec2(b.center().x - title.size.x * 0.5, y), &title, ink[1], come(age, gone));
                lift(ui, vec2(b.center().x - l.size.x * 0.5, y + title.size.y), &l, ink[0], come(age - 0.05, gone));
                let unit = hands[0].lay(ui, &d.unit, 30. * u.max(0.7));
                let y = y + title.size.y + whole.size.y;
                fade(ui, vec2(b.center().x - unit.size.x * 0.5, y), &unit, ink[0], age - 0.7, gone);
                let about = hands[1].fit(ui, &d.about, sizes[2], 12., b.width() * 0.9);
                fade(ui, vec2(b.center().x - about.size.x * 0.5, y + unit.size.y + 4. * u), &about, ink[1], age - 0.9, gone)
            }
            Chapter::Artist => {
                block(ui, if wide { sub(words, 0., 0., words.width(), words.height() * 0.86) } else { words }, hands, [tr("The voice you came back to"), &d.artists[0].0, &d.together], sizes, ink, wide, age, gone);
                // The others are singles, in a row under the large one.
                let others = d.artists.len().min(5) - 1;
                let z = if wide { b.height() * 0.13 } else { (b.width() * 0.13).min(b.height() * 0.075) };
                let step = z * 1.28;
                let y = if wide { b.top() + b.height() * 0.915 } else { b.top() + b.height() * 0.60 };
                for n in 0..others {
                    let t = ease_out((age - 0.5 - 0.12 * n as f32) / 0.9) * here;
                    if t <= 0. {
                        continue;
                    }
                    let at = vec2(c.x + step * (n as f32 - (others as f32 - 1.) * 0.5), y + 30. * u * (1. - t));
                    let a = Rect::from_center_size(at, Vec2::splat(z));
                    ui.opacity = page * t;
                    let mut p = ui.painter();
                    p.shadow(a.translate(vec2(0., 5. * u)), Corner::Capsule, 14. * u, Color::black(0.4));
                    if let Some(id) = s.disc {
                        p.image(a, Corner::Capsule, id, rect(0., 0., 1., 1.), Color::WHITE)
                    }
                    let l = Rect::from_center_size(at, Vec2::splat(z * 0.62));
                    picture(&mut p, l, Corner::Capsule, s.pics.artists.get(n + 1).copied().flatten(), paper);
                    drop(p);
                    ui.opacity = page
                }
            }
            Chapter::Songs => {
                let t = smooth(age / 0.7) * here;
                let z = (if wide { 0.56 * b.height() } else { 0.30 * b.height() }) * lerp(0.94, 1., ease_out(age / 0.9));
                let at = if wide { vec2(b.left() + 0.24 * b.width() - 0.03 * b.height(), b.top() + 0.52 * b.height()) } else { vec2(b.center().x - 0.06 * b.height(), b.top() + 0.27 * b.height()) };
                let a = Rect::from_center_size(at, Vec2::splat(z));
                ui.opacity = page * t;
                let mut p = ui.painter();
                p.shadow(a.translate(vec2(5. * u, 0.)), z * 0.17, 12. * u, Color::black(0.5));
                picture(&mut p, a, z * 0.17, song, paper);
                drop(p);
                ui.opacity = page;
                // The back of the sleeve.
                let list = if wide { sub(b, b.width() * 0.53, 0., b.width() * 0.40, b.height()) } else { sub(b, 26., b.height() * 0.50, b.width() - 52., b.height() * 0.48) };
                let n = d.songs.len().min(5);
                let tall = if wide { 84. * u } else { ((list.height() - 60.) / n as f32).min(72.) };
                let head = hands[0].fit(ui, tr("The songs you kept playing"), 38. * u.max(0.7), 18., list.width());
                let top = if wide { list.center().y - (tall * n as f32 + head.size.y + 20. * u) * 0.5 + 10. * u } else { list.top() };
                lift(ui, vec2(list.left(), top), &head, ink[0], come(age - 0.1, gone));
                let top = top + head.size.y + 18. * u;
                for (i, (title, names, _, plays)) in d.songs.iter().take(n).enumerate() {
                    let age = age - 0.4 - 0.1 * i as f32;
                    let y = top + tall * i as f32;
                    let grown = ease_out(age / 0.8) * here;
                    ui.painter().fill(rect(list.left(), y, list.width() * grown, 1.5), 0., Color::white(0.34));
                    let side = format!("{}{}", if i < 3 { "A" } else { "B" }, if i < 3 { i + 1 } else { i - 2 });
                    let k = (tall / 84.).clamp(0.6, 1.4);
                    let mark = hands[0].lay(ui, &side, 24. * k);
                    let room = list.width() - 58. * k;
                    let count = hands[1].lay(ui, plays, 16. * k);
                    let title = hands[0].fit(ui, title, 26. * k, 15., room - count.size.x - 18.);
                    let names = hands[1].fit(ui, names, 16. * k, 11., room);
                    let y = y + (tall - title.size.y - names.size.y) * 0.5;
                    lift(ui, vec2(list.left(), y), &mark, ink[1], come(age, gone));
                    lift(ui, vec2(list.left() + 58. * k, y), &title, ink[0], come(age, gone));
                    fade(ui, vec2(list.right() - count.size.x, y + title.size.y - count.size.y - 2.), &count, ink[1], age - 0.2, gone);
                    fade(ui, vec2(list.left() + 58. * k, y + title.size.y), &names, ink[1], age - 0.2, gone)
                }
            }
            Chapter::Hour => {
                block(ui, words, hands, [tr("Your hour"), &format!("{}:00", d.hour), d.part], [sizes[0], 170. * u, sizes[2]], ink, wide, age, gone);
                // The day goes once around the record.
                let (inner, outer) = (r * 0.40, r * 0.93);
                let thick = (inner * TAU / 24. * 0.52).max(3.);
                let mut p = ui.painter();
                for (h, v) in d.hours.iter().enumerate() {
                    let turn = (h as f32 + 0.5) / 24. * TAU - PI * 0.5;
                    let way = vec2(turn.cos(), turn.sin());
                    let t = ease_out((age - 0.45 - 0.8 * h as f32 / 24.) / 0.8) * here;
                    let peak = h == d.hour;
                    let end = lerp(inner, outer, v.max(0.02) * t);
                    let ink = if peak { Color::WHITE } else { paper.lerp(Color::WHITE, 0.42) };
                    p.line(c + way * inner, c + way * end.max(inner + 0.1), thick, ink.fade(t.min(1.)))
                }
                drop(p);
                for (n, h) in ["0", "6", "12", "18"].into_iter().enumerate() {
                    let turn = n as f32 / 4. * TAU - PI * 0.5;
                    let l = hands[0].lay(ui, h, 17. * u.max(0.8));
                    let at = c + vec2(turn.cos(), turn.sin()) * r * 1.075 - l.size * 0.5;
                    fade(ui, at, &l, ink[1], age - 0.9, gone)
                }
            }
            Chapter::Days => {
                block(ui, words, hands, [tr("Every day is a dot in the groove"), &d.on, &d.row], [sizes[0], 112. * u, sizes[2]], ink, wide, age, gone);
                // From the edge to the middle, the way a needle goes.
                let n = d.days.len().max(1);
                let rounds = (n as f32 / 46.).clamp(1., 8.);
                let (outer, inner) = (r * 0.93, r * if rounds < 2. { 0.80 } else { 0.36 });
                let dot = ((outer - inner) / rounds * 0.62).min(TAU * r * 0.65 * rounds / n as f32 * 0.86).clamp(3., 30. * u);
                let played = ((age - 0.6) / 3.2).clamp(0., 1.);
                let mut p = ui.painter();
                for (i, v) in d.days.iter().enumerate() {
                    let part = (i as f32 + 0.5) / n as f32;
                    let t = ease_out((age - 0.6 - 3.2 * part) / 0.4) * here;
                    if t <= 0. {
                        break;
                    }
                    let turn = -PI * 0.5 + part * rounds * TAU + spin * 0.12;
                    let at = c + vec2(turn.cos(), turn.sin()) * lerp(outer, inner, part);
                    let (z, ink) = if *v <= 0. { (dot * 0.22, Color::white(0.28)) } else { (dot * (0.42 + 0.58 * v), paper.lerp(Color::WHITE, 0.45 + 0.55 * v)) };
                    p.fill(Rect::from_center_size(at, Vec2::splat(z * (2. - t))), Corner::Capsule, ink.fade(t))
                }
                drop(p);
                needle(ui, c, r, lerp(0.93, inner / r, played), age - 0.2, here, u)
            }
            Chapter::End => {}
        }
    }
}
/// The arm, with its needle at `at` of the radius.
fn needle(ui: &mut Ui, c: Vec2, r: f32, at: f32, age: f32, here: f32, u: f32) {
    let t = ease_out(age / 1.1);
    let seen = smooth(age / 0.4) * here;
    if seen <= 0. {
        return;
    }
    let pivot = c + vec2(r * 1.08, -r * 0.80);
    // It swings in from beside the record.
    let turn = -0.10 + 0.55 * (1. - at) - 0.5 * (1. - t);
    let tip = c + vec2(turn.cos(), turn.sin()) * r * lerp(1.12, at, t);
    let way = (tip - pivot).normalized();
    let across = vec2(-way.y, way.x);
    let elbow = pivot + (tip - pivot) * 0.80 - across * r * 0.045;
    let back = pivot - way * r * 0.17;
    let (metal, dark) = (Color::hex(0xe4e2de), Color::hex(0x9c9a97));
    let k = (r * 0.022).max(3.);
    let mut p = ui.painter();
    let off = vec2(-6., 14.) * u;
    p.path(&[Knot::new(back + off, k, Color::black(0.26 * seen)), Knot::new(elbow + off, k, Color::black(0.26 * seen)), Knot::new(tip + off * 0.5, k, Color::black(0.26 * seen))]);
    let foot = Rect::from_center_size(pivot, Vec2::splat(r * 0.17));
    p.shadow(foot.translate(vec2(0., 6. * u)), Corner::Capsule, 14. * u, Color::black(0.35 * seen));
    p.gradient(foot, Corner::Capsule, metal.fade(seen), dark.fade(seen), vec2(0.3, 1.));
    p.path(&[Knot::new(back, k * 2.4, dark.fade(seen)), Knot::new(pivot - way * r * 0.08, k * 2.4, dark.fade(seen))]);
    p.path(&[Knot::new(back, k, metal.fade(seen)), Knot::new(elbow, k, metal.fade(seen)), Knot::new(tip, k * 0.9, metal.fade(seen))]);
    let last = (tip - elbow).normalized();
    let head = Rect::from_center_size(tip - last * r * 0.03, vec2(r * 0.055, r * 0.11));
    p.turned(last.y.atan2(last.x) - PI * 0.5, |p| p.gradient(head, r * 0.014, Color::hex(0x2a2a2d).fade(seen), Color::hex(0x141416).fade(seen), vec2(0., 1.)));
    p.gradient(foot.shrink(r * 0.035), Corner::Capsule, dark.fade(seen), metal.fade(seen), vec2(0.3, 1.))
}
/// The tile it is chosen by.
pub fn tile(ui: &mut Ui, a: Rect, s: &Scene, on: f32) {
    let paper = sleeve(s.hue);
    let mut p = ui.painter();
    p.gradient(a, 0., paper.lerp(Color::WHITE, 0.05), paper.lerp(Color::BLACK, 0.22), vec2(0.3, 1.));
    let r = a.height() * 0.33 * lerp(1., 1.10, on);
    let c = vec2(a.center().x + a.width() * 0.22, a.top() + a.height() * 0.40);
    let d = Rect::from_center_size(c, Vec2::splat(r * 2.));
    p.shadow(d.translate(vec2(0., r * 0.06)), Corner::Capsule, r * 0.16, Color::black(0.45));
    if let Some(id) = s.disc {
        p.image(d, Corner::Capsule, id, rect(0., 0., 1., 1.), Color::WHITE)
    }
    let l = Rect::from_center_size(c, Vec2::splat(r * 0.74));
    p.turned(s.clock * 0.9, |p| picture(p, l, Corner::Capsule, s.pics.songs.first().copied().flatten(), paper.lerp(Color::WHITE, 0.3)));
    p.fill(Rect::from_center_size(c, Vec2::splat(r * 0.06)), Corner::Capsule, paper)
}
/// What is behind the picture to share.
pub fn ground(p: &mut rust_glass::Painter, a: Rect, color: Color) {
    let (h, s, _) = color.to_hsv();
    let paper = sleeve((h, s));
    p.gradient(a, 0., paper.lerp(Color::WHITE, 0.05), paper.lerp(Color::BLACK, 0.22), vec2(0.3, 1.));
    let k = a.width().min(a.height());
    let c = vec2(a.right() - k * 0.10, a.bottom() - k * 0.06);
    for (n, r) in [0.74f32, 0.66, 0.655, 0.60, 0.54, 0.535, 0.48, 0.42, 0.36].into_iter().enumerate() {
        let d = Rect::from_center_size(c, Vec2::splat(k * r * 2.));
        if n == 0 {
            p.fill(d, Corner::Capsule, Color::black(0.42))
        } else {
            p.stroke(d, Corner::Capsule, 1., Color::white(0.07))
        }
    }
    p.fill(Rect::from_center_size(c, Vec2::splat(k * 0.5)), Corner::Capsule, paper.lerp(Color::WHITE, 0.14))
}
