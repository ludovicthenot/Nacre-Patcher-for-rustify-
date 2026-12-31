//! A film: wide pictures, a serif, and a lid that shuts between two scenes.
use super::kit::*;
use super::Chapter;
use crate::*;
use look::{ease_out, smooth};
use rust_glass::geometry::lerp;
use rust_glass::text::{TextAlign, TextLayout};
use std::f32::consts::{PI, TAU};
use std::rc::Rc;

const LIGHT: Color = Color::hex(0xf3ede2);

/// The wide picture between the black bars.
fn frame(screen: Rect, b: Rect) -> Rect {
    let h = if wide(b) { (screen.width() / 2.05).min(b.height() * 0.80) } else { b.height() * 0.76 };
    Rect::from_center_size(vec2(screen.center().x, b.center().y + 8.), vec2(screen.width(), h))
}
/// Dark, light at the horizon, and the color of the light at an hour.
fn sky(hour: usize) -> [Color; 3] {
    match hour {
        5..=8 => [0x2e4a78, 0xf0b98a, 0xffe3bd],
        9..=16 => [0x2f74b5, 0xb9dbea, 0xfff8e6],
        17..=20 => [0x3a2f57, 0xee8d4e, 0xffd9a0],
        _ => [0x070d22, 0x2b3c69, 0xe9ecf4],
    }
    .map(Color::hex)
}

pub fn draw(ui: &mut Ui, screen: Rect, b: Rect, s: &Scene) {
    ui.painter().fill(screen, 0., Color::hex(0x050506));
    let f = frame(screen, b);
    let (chapter, age, open) = match s.was {
        Some((old, gone, age)) => (old, age, 1. - smooth(gone)),
        None => (s.chapter, s.age, smooth(s.age / 0.55)),
    };
    if open <= 0.002 {
        return;
    }
    let seen = f.scale_from_center(1., open);
    let clip = ui.clip;
    ui.clip = clip.intersect(seen);
    scene(ui, f, s, chapter, age);
    ui.clip = clip
}
/// The cover as a scene: out of focus, darker below, and coming nearer the whole time.
fn shot(ui: &mut Ui, f: Rect, pic: Pic, age: f32, soft: f32, dark: f32) {
    let Some((id, aspect)) = pic else {
        return ui.painter().gradient(f, 0., Color::hex(0x2a2723), Color::hex(0x0e0d0c), vec2(0., 1.));
    };
    let k = lerp(0.96, 0.84, (age / 9.).min(1.));
    let uv = fill_uv(aspect, f).scale_from_center(k, k);
    let mut p = ui.painter();
    p.soft_image(f, id, uv, Color::BLACK, soft, soft * 1.8, 0.35, 0.50, dark, f.height() * 0.5, 0.45);
}
fn title(ui: &mut Ui, c: Vec2, l: &Rc<TextLayout>, ink: Color, age: f32) {
    // It comes towards one by a hair, like a title on a screen.
    let t = smooth(age / 0.9);
    if t > 0. {
        let k = 0.965 + 0.035 * ease_out(age / 5.);
        ui.painter().text_scaled(c - l.size * 0.5, l, ink.fade(t), k, c)
    }
}
fn scene(ui: &mut Ui, f: Rect, s: &Scene, chapter: Chapter, age: f32) {
    let (u, wide, d) = (unit(f).max(0.62), wide(f), s.tale);
    let (w, h) = (f.width(), f.height());
    let serif = hand(ui, &["Georgia", "Times New Roman"], Weight::Regular);
    let plain = hand(ui, &[], Weight::Medium);
    let at = |x: f32, y: f32| f.min + vec2(w * x, h * y);
    let song = |n: usize| s.pics.songs.get(n).or(s.pics.songs.first()).copied().flatten();
    let faint = LIGHT.fade(0.78);
    match chapter {
        Chapter::Opening => {
            // The leader counts down before the title.
            const BEAT: f32 = 0.55;
            let lead = if s.still { 9. } else { age / BEAT };
            if lead < 3. {
                let c = f.center();
                let r = h * 0.34;
                let mut p = ui.painter();
                p.gradient(f, 0., Color::hex(0x4a4742), Color::hex(0x2f2d2a), vec2(0., 1.));
                // The hand fills the ring once for every number.
                let part = lead.fract();
                let turn = -PI * 0.5 + TAU * part;
                bow(&mut p, c, r * 0.93, -PI * 0.5, TAU * part, r * 0.13, LIGHT.fade(0.34), LIGHT.fade(0.34));
                for x in [(vec2(f.left(), c.y), vec2(f.right(), c.y)), (vec2(c.x, f.top()), vec2(c.x, f.bottom()))] {
                    p.line(x.0, x.1, 1.5, LIGHT.fade(0.30))
                }
                p.stroke(Rect::from_center_size(c, Vec2::splat(r * 2.)), Corner::Capsule, 3. * u, LIGHT.fade(0.75));
                p.stroke(Rect::from_center_size(c, Vec2::splat(r * 1.72)), Corner::Capsule, 3. * u, LIGHT.fade(0.75));
                p.line(c, c + vec2(turn.cos(), turn.sin()) * w.max(h), 2.5 * u, LIGHT.fade(0.8));
                drop(p);
                let l = serif.lay(ui, &(3 - lead as usize).to_string(), r * 1.25);
                ui.painter().text_centered(Rect::from_center_size(c, l.size), &l, LIGHT, 1.);
                return;
            }
            let age = if s.still { age } else { age - 3. * BEAT };
            shot(ui, f, song(0), age, 26., 0.42);
            let l = serif.fit(ui, &d.title, 118. * u, 34., w * 0.86);
            title(ui, at(0.5, 0.47), &l, LIGHT, age - 0.25);
            let about = plain.fit(ui, tr("What you listened to, told in a minute."), 23. * u, 13., w * 0.86);
            title(ui, at(0.5, 0.47) + vec2(0., l.size.y * 0.5 + 26. * u), &about, faint, age - 1.0)
        }
        Chapter::Time => {
            shot(ui, f, song(0), age, 9., 0.30);
            let small = plain.fit(ui, &d.title, 23. * u, 12., w * 0.8);
            title(ui, at(0.5, 0.24), &small, faint, age - 0.2);
            let whole = serif.fit(ui, &i18n::format_count(d.minutes), h * 0.36, 44., w * 0.84);
            let l = serif.lay(ui, &counted(d.minutes, (age - 0.3) / 1.8), whole.font_size);
            title(ui, at(0.5, 0.45), &l, LIGHT, age - 0.3);
            let unit = serif.fit(ui, &d.unit, 42. * u, 16., w * 0.8);
            let y = at(0., 0.45).y + whole.size.y * 0.46 + unit.size.y * 0.5;
            title(ui, vec2(f.center().x, y), &unit, LIGHT, age - 0.7);
            let about = plain.fit(ui, &d.about, 22. * u, 13., w * 0.86);
            title(ui, vec2(f.center().x, y + unit.size.y * 0.5 + 18. * u), &about, faint, age - 1.);
            // The sound of the film runs along its lower edge.
            let n = d.bars.len().max(1);
            let step = w / n as f32;
            let mut p = ui.painter();
            for (i, v) in d.bars.iter().enumerate() {
                let t = ease_out((age - 0.4 - 0.9 * i as f32 / n as f32) / 1.2);
                let tall = h * 0.16 * v * t;
                p.fill(rect(f.left() + step * i as f32 + step * 0.06, f.bottom() - tall, step * 0.88, tall + 20.), (step * 0.12).min(8.), LIGHT.fade(0.30))
            }
        }
        Chapter::Artist => {
            let pic = s.pics.artists.first().copied().flatten();
            shot(ui, f, pic, age, 5., 0.18);
            // Words at the left need a dark side.
            ui.painter().gradient(f, 0., Color::black(0.72), Color::black(0.), if wide { vec2(1., 0.) } else { vec2(0., -1.) });
            let x = f.left() + w * 0.07;
            let room = if wide { w * 0.52 } else { w * 0.86 };
            let l = serif.fit(ui, &d.artists[0].0, 104. * u, 34., room);
            let star = plain.lay(ui, tr("Starring"), 23. * u);
            let y = f.top() + h * if wide { 0.24 } else { 0.38 };
            fade(ui, vec2(x + 2., y), &star, faint, age - 0.3, 0.);
            fade(ui, vec2(x, y + star.size.y), &l, LIGHT, age - 0.45, 0.);
            let y = y + star.size.y + l.size.y + 12. * u;
            let about = plain.wrap(ui, &d.together, 22. * u, room.min(500. * u), TextAlign::Left);
            fade(ui, vec2(x + 2., y), &about, faint, age - 0.8, 0.);
            // The rest of the cast.
            let y = y + about.size.y + 28. * u;
            let with = plain.lay(ui, tr("With|cast"), 21. * u);
            fade(ui, vec2(x + 2., y), &with, faint, age - 1.2, 0.);
            for (n, (name, _)) in d.artists.iter().skip(1).take(4).enumerate() {
                let l = serif.fit(ui, name, 31. * u, 14., if wide { room * 0.48 } else { room });
                let place = if wide { vec2(x + room * 0.5 * (n % 2) as f32, y + with.size.y + 4. + (n / 2) as f32 * 44. * u) } else { vec2(x, y + with.size.y + 4. + n as f32 * 42. * u) };
                fade(ui, place, &l, LIGHT, age - 1.3 - 0.14 * n as f32, 0.)
            }
        }
        Chapter::Songs => {
            // The credits roll. They slow down where all of them can be read, but never stand still.
            shot(ui, f, song(0), age, 30., 0.66);
            let come = if s.still { 1. } else { ease_out(age / 3.0) };
            let songs = &d.songs[..d.songs.len().min(5)];
            let step = if wide { h * 0.145 } else { h * 0.135 };
            let tall = step * songs.len() as f32 + h * 0.13;
            let creep = if s.still { 0. } else { age * 3.5 };
            let top = lerp(f.bottom() + 20., f.center().y - tall * 0.5 + 24., come) - creep;
            let mid = if wide { f.left() + w * 0.40 } else { f.left() + w * 0.24 };
            let head = serif.fit(ui, tr("The songs you kept playing"), 36. * u, 16., w * 0.9);
            let edge = ui.painter().add_mask(f, 0., false, rust_glass::paint::Feather { top: h * 0.16, bottom: h * 0.16, ..Default::default() });
            let mask = std::mem::replace(&mut ui.mask, edge);
            ui.painter().text(vec2(f.center().x - head.size.x * 0.5, top), &head, LIGHT);
            let top = top + h * 0.13;
            for (n, (title, names, _, say)) in songs.iter().enumerate() {
                let y = top + step * n as f32;
                let role = plain.fit(ui, say, 21. * u, 11., mid - f.left() - 30.);
                let gap = 23. * u;
                let l = serif.fit(ui, title, if n == 0 { 38. } else { 31. } * u, 15., f.right() - mid - gap - 24.);
                let who = plain.fit(ui, names, 20. * u, 11., f.right() - mid - gap - 24.);
                let mut p = ui.painter();
                p.text(vec2(mid + gap, y), &l, LIGHT);
                p.text(vec2(mid + gap, y + l.size.y), &who, faint);
                p.text(vec2(mid - gap - role.size.x, y + (l.size.y - role.size.y) * 0.62), &role, faint)
            }
            ui.mask = mask
        }
        Chapter::Hour => {
            let [high, low, light] = sky(d.hour);
            let sea = f.top() + h * 0.70;
            let rise = if s.still { 1. } else { ease_out(age / 3.4) };
            let day = (5..=20).contains(&d.hour);
            // How high the light stands at that hour, at night the moon.
            let top = if day { (PI * (d.hour as f32 - 4.) / 17.).sin() } else { 0.86 };
            let r = h * if day { 0.105 } else { 0.075 };
            let c = vec2(f.left() + w * if wide { 0.70 } else { 0.62 }, lerp(sea + r * 1.4, sea - r * 1.1 - (h * 0.44) * top, rise));
            let mut p = ui.painter();
            p.gradient(Rect { min: f.min, max: vec2(f.right(), sea) }, 0., high, high.lerp(low, 0.35 + 0.65 * rise), vec2(0., 1.));
            p.shadow(Rect::from_center_size(c, Vec2::splat(r * 2.6)), Corner::Capsule, r * 2.4, light.fade(0.30));
            p.fill(Rect::from_center_size(c, Vec2::splat(r * 2.)), Corner::Capsule, light);
            // The sea hides what has not risen yet, and carries its light.
            let water = Rect { min: vec2(f.left(), sea), max: f.max };
            p.gradient(water, 0., high.lerp(low, 0.45).lerp(Color::BLACK, 0.30), high.lerp(Color::BLACK, 0.55), vec2(0., 1.));
            for n in 0..9 {
                let part = n as f32 / 9.;
                let drift = if s.still { 0. } else { (age * 0.8 + n as f32 * 1.7).sin() };
                let long = r * lerp(1.7, 0.5, (part - 0.25).abs() * 1.3) * (1. + 0.16 * drift);
                let y = sea + h * 0.018 + (f.bottom() - sea) * part * 0.92;
                p.fill(Rect::from_center_size(vec2(c.x + drift * r * 0.10, y), vec2(long, 3.2 * u + 3. * u * part)), Corner::Capsule, light.fade(0.55 * (1. - part) * rise))
            }
            drop(p);
            let x = f.left() + w * 0.07;
            let l = serif.fit(ui, &format!("{}:00", d.hour), 168. * u, 50., w * 0.6);
            let y = f.top() + h * 0.20;
            let small = plain.lay(ui, tr("Your hour"), 24. * u);
            fade(ui, vec2(x + 4., y), &small, LIGHT, age - 0.4, 0.);
            fade(ui, vec2(x, y + small.size.y), &l, LIGHT, age - 0.6, 0.);
            let about = plain.wrap(ui, d.part, 24. * u, w * 0.4, TextAlign::Left);
            fade(ui, vec2(x + 4., y + small.size.y + l.size.y), &about, LIGHT, age - 1.1, 0.)
        }
        Chapter::Days => {
            // Two strips of film. A picture on them is as bright as its days were full of music.
            ui.painter().gradient(f, 0., Color::hex(0x1b1815), Color::hex(0x0b0a09), vec2(0., 1.));
            let tall = h * if wide { 0.27 } else { 0.20 };
            let cell = tall * 0.98;
            let strips = if d.days.len() > 14 { 2 } else { 1 };
            let across = (w / cell).ceil() as usize + 2;
            let slots = (across - 2).max(1);
            let used = (slots * strips).min(d.days.len()).max(1);
            for row in 0..strips {
                let y = f.top() + h * if strips == 1 { 0.18 } else { 0.07 } + row as f32 * (tall + h * 0.03);
                let side = if row == 0 { 1. } else { -1. };
                let slide = if s.still { 0. } else { side * (w * 0.6 * (1. - ease_out(age / 1.9)) - age * 5.) };
                let mut p = ui.painter();
                p.fill(rect(f.left() - 4., y, w + 8., tall), 0., Color::hex(0x060606));
                for n in 0..across + 1 {
                    let i = n as i32 - 1;
                    let x = f.left() + cell * i as f32 + slide.rem_euclid(cell);
                    // Which slot of the film passes here now.
                    let slot = i - (slide / cell).floor() as i32 + (row * slots) as i32;
                    for hole in 0..4 {
                        let z = vec2(cell * 0.13, tall * 0.075);
                        let hx = x + cell * (0.06 + 0.25 * hole as f32);
                        p.fill(rect(hx, y + tall * 0.045, z.x, z.y), z.y * 0.35, LIGHT.fade(0.82));
                        p.fill(rect(hx, y + tall * 0.88, z.x, z.y), z.y * 0.35, LIGHT.fade(0.82))
                    }
                    let mine = slot >= (row * slots) as i32 && (slot as usize) < used && (slot as usize) < (row + 1) * slots;
                    let v = if mine {
                        let (a, b) = (slot as usize * d.days.len() / used, (slot as usize + 1) * d.days.len() / used);
                        let part = &d.days[a..b.max(a + 1)];
                        part.iter().sum::<f32>() / part.len() as f32
                    } else {
                        0.
                    };
                    let a = rect(x + cell * 0.03, y + tall * 0.17, cell * 0.94, tall * 0.66);
                    let (dark, warm) = (Color::hex(0x231a14), Color::hex(0xf2c68b));
                    p.gradient(a, tall * 0.05, dark.lerp(warm, v), dark.lerp(warm, v * 0.55), vec2(0.4, 1.))
                }
            }
            let y = f.top() + h * if strips == 1 { 0.58 } else { 0.69 };
            let l = serif.fit(ui, &d.on, 78. * u, 30., w * 0.8);
            title(ui, vec2(f.center().x, y + l.size.y * 0.5), &l, LIGHT, age - 0.6);
            let about = plain.wrap(ui, &d.row, 22. * u, w * 0.8, TextAlign::Center);
            fade(ui, vec2(f.center().x - w * 0.4, y + l.size.y + 4. * u), &about, faint, age - 1., 0.)
        }
        Chapter::End => shot(ui, f, song(0), age, 30., 0.5),
    }
}
pub fn tile(ui: &mut Ui, a: Rect, s: &Scene, on: f32) {
    let song = s.pics.songs.first().copied().flatten();
    ui.painter().fill(a, 0., Color::hex(0x050506));
    let f = Rect::from_center_size(a.center() - vec2(0., a.height() * 0.10), vec2(a.width(), a.height() * lerp(0.50, 0.58, on)));
    let clip = ui.clip;
    ui.clip = clip.intersect(f);
    shot(ui, f, song, (s.clock * 0.6).min(9.), 7., 0.2);
    let c = f.center();
    let r = a.width().min(f.height()) * 0.28;
    let part = (s.clock / 1.2).fract();
    let turn = -PI * 0.5 + TAU * part;
    let mut p = ui.painter();
    p.stroke(Rect::from_center_size(c, Vec2::splat(r * 2.)), Corner::Capsule, 2., LIGHT.fade(0.85));
    p.line(c, c + vec2(turn.cos(), turn.sin()) * r, 2., LIGHT.fade(0.85));
    drop(p);
    let serif = hand(ui, &["Georgia", "Times New Roman"], Weight::Regular);
    let l = serif.lay(ui, &(3 - (s.clock / 1.2) as usize % 3).to_string(), r * 1.1);
    ui.painter().text_centered(Rect::from_center_size(c, l.size), &l, LIGHT, 1.);
    ui.clip = clip
}
pub fn ground(p: &mut rust_glass::Painter, a: Rect, pics: card::Pictures) {
    p.fill(a, 0., Color::hex(0x1b1815));
    if let Some(blur) = pics.blur {
        p.image(a, 0., blur, fill_uv(1., a).scale_from_center(0.86, 0.86), Color::WHITE)
    }
    p.gradient(a, 0., Color::black(0.52), Color::black(0.74), vec2(0., 1.));
    let bar = a.height() * 0.045;
    p.fill(rect(a.left(), a.top(), a.width(), bar), 0., Color::hex(0x050506));
    p.fill(rect(a.left(), a.bottom() - bar, a.width(), bar), 0., Color::hex(0x050506))
}
