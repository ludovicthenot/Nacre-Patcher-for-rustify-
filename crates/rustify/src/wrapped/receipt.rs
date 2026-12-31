//! A long receipt. Every chapter is printed on the same paper, which goes up line by line.
use super::kit::*;
use super::Chapter;
use crate::*;
use look::{ease_out, smooth};
use rust_glass::geometry::lerp;
use rust_glass::text::TextAlign;

pub const INK: Color = Color::hex(0x24242a);
const PAPER: Color = Color::hex(0xfcfcfa);
const MARKER: Color = Color::hex(0xffe14a);
/// How long a chapter prints.
const PRINTS: f32 = 1.5;

/// The table it lies on: the color of the song, by day.
pub fn table((h, s): (f32, f32)) -> Color {
    Color::from_hsv(calm(h), if s < 0.06 { s } else { s.clamp(0.22, 0.36) }, 0.80)
}
/// Paper goes in small steps, as many as there are lines.
fn feed(t: f32) -> f32 {
    let steps = 22.;
    let k = t.clamp(0., 1.) * steps;
    ((k.floor() + smooth(k.fract() * 1.9)) / steps).min(1.)
}
/// The upper edge, as it was torn off.
fn torn(p: &mut rust_glass::Painter, left: f32, right: f32, y: f32, up: bool) {
    let n = ((right - left) / 11.).round().max(4.);
    let step = (right - left) / n;
    let z = step * 0.5 * std::f32::consts::SQRT_2;
    p.turned(std::f32::consts::FRAC_PI_4, |p| {
        for i in 0..n as usize {
            p.fill(Rect::from_center_size(vec2(left + step * (i as f32 + 0.5), y + if up { 0.5 } else { -0.5 }), Vec2::splat(z)), 0., PAPER)
        }
    })
}

pub fn draw(ui: &mut Ui, screen: Rect, b: Rect, s: &Scene) {
    let (u, wide) = (unit(b).max(0.62), wide(b));
    let desk = table(s.hue);
    ui.painter().gradient(screen, 0., desk.lerp(Color::WHITE, 0.16), desk.lerp(Color::BLACK, 0.06), vec2(0.35, 1.));
    let last = s.chapter == Chapter::End;
    // At the end the printer has done its work and goes.
    let away = if s.still { last as u8 as f32 } else { ui.ctx.animate(s.id("away"), last as u8 as f32, Tuning::new(0.7, 1.)) };
    let w = if wide { 520. * u } else { (b.width() * 0.80).min(560. * u) };
    let c = b.center().x;
    let slot = b.bottom() - 58. * u + away * 200. * u;
    let page = slot - b.top() - 52.;
    let rises = if s.still { 1. } else { ease_out(s.clock / 0.7) };
    let slot = slot + (1. - rises) * 150. * u;

    // ----- the paper -----
    let t = if s.still { 1. } else { feed((s.age - if s.from.is_none() { 0.5 } else { 0. }) / PRINTS) };
    let from = s.from.map_or(0., |f| (f + 1) as f32);
    // It is torn off then, and taken away.
    let whole = s.chapters.len() as f32 - 1.;
    let out = page * lerp(from.min(whole), ((s.n + 1) as f32).min(whole), t);
    let up = away * (slot - screen.top() + 60.);
    let paper = Rect { min: vec2(c - w * 0.5, slot - out - up), max: vec2(c + w * 0.5, slot + 8. - up) };
    let clip = ui.clip;
    ui.clip = clip.intersect(Rect { min: screen.min, max: vec2(screen.right(), slot + 2.) });
    let mut p = ui.painter();
    let seen = Rect { min: vec2(paper.left(), paper.top().max(screen.top() - 60.)), max: paper.max };
    p.shadow(seen.translate(vec2(0., 10. * u)), 2., 34. * u, Color::hex(0x1c1a26).fade(0.26));
    p.fill(seen, 0., PAPER);
    if paper.top() > screen.top() - 20. {
        torn(&mut p, paper.left(), paper.right(), paper.top(), true)
    }
    if up > 1. {
        torn(&mut p, paper.left(), paper.right(), paper.bottom(), false)
    }
    // Paper that has just come out still bends.
    p.gradient(Rect { min: vec2(paper.left(), slot - 90. * u), max: vec2(paper.right(), slot + 2.) }, 0., Color::hex(0x2a2833).fade(0.), Color::hex(0x2a2833).fade(0.20 * (1. - away)), vec2(0., 1.));
    // What goes up leaves the row of buttons free.
    let edge = p.add_mask(Rect { min: vec2(screen.left(), b.top() + 36.), max: screen.max }, 0., false, rust_glass::paint::Feather { top: 26., ..Default::default() });
    drop(p);
    let mask = std::mem::replace(&mut ui.mask, edge);
    for n in 0..s.chapters.len() {
        let a = rect(paper.left(), paper.top() + page * n as f32, w, page);
        if a.top() > slot || a.bottom() < screen.top() {
            continue;
        }
        let chapter = s.chapters[n];
        // What was printed before is as it was left.
        let age = if n == s.n { s.age } else { 60. };
        section(ui, a, s, chapter, age, u, n)
    }
    ui.mask = mask;
    ui.clip = clip;

    // ----- the printer -----
    let body = Rect { min: vec2(c - w * 0.5 - 46. * u, slot - 6. * u), max: vec2(c + w * 0.5 + 46. * u, slot + 120. * u) };
    let mut p = ui.painter();
    p.shadow(body.translate(vec2(0., -2.)), 22. * u, 26. * u, Color::hex(0x1c1a26).fade(0.34));
    p.gradient(body, 22. * u, Color::hex(0x35363e), Color::hex(0x202127), vec2(0., 1.));
    p.fill(Rect::from_center_size(vec2(c, slot + 1.), vec2(w + 26. * u, 7. * u)), Corner::Capsule, Color::hex(0x0d0d10));
    p.stroke(body, 22. * u, 1., Color::white(0.10));
    // Its light flickers while it works.
    let busy = !s.still && t < 1. && (s.age * 14.).sin() > 0.;
    p.fill(Rect::from_center_size(vec2(body.right() - 32. * u, slot + 27. * u), Vec2::splat(8. * u)), Corner::Capsule, if busy { Color::hex(0xffb13d) } else { Color::hex(0x7ee08e) });
    drop(p);
    let plain = hand(ui, &[], Weight::Semibold);
    let l = plain.lay(ui, "Nacre", 14. * u.max(0.8));
    ui.painter().text(vec2(body.left() + 28. * u, slot + 27. * u - l.size.y * 0.5), &l, Color::white(0.55))
}
struct Print {
    thin: Hand,
    fat: Hand,
    a: Rect,
    y: f32,
    u: f32,
}
impl Print {
    fn line(&mut self, ui: &mut Ui, s: &str, size: f32, fat: bool, middle: bool) -> Rect {
        let hand = if fat { self.fat } else { self.thin };
        let l = hand.fit(ui, s, size * self.u, (size * self.u * 0.42).max(11.), self.a.width());
        let x = if middle { self.a.center().x - l.size.x * 0.5 } else { self.a.left() };
        let at = vec2(x, self.y);
        ui.painter().text(at, &l, INK);
        self.y += l.size.y;
        Rect::from_min_size(at, l.size)
    }
    /// Words on the left, a number on the right, and dots between them.
    fn item(&mut self, ui: &mut Ui, left: &str, right: &str, size: f32, fat: bool) {
        let hand = if fat { self.fat } else { self.thin };
        let size = size * self.u;
        let r = hand.lay(ui, right, size);
        let l = hand.fit(ui, left, size, size, self.a.width() - r.size.x - size * 2.);
        let mut p = ui.painter();
        p.text(vec2(self.a.left(), self.y), &l, INK);
        p.text(vec2(self.a.right() - r.size.x, self.y), &r, INK);
        let step = size * 0.52;
        let y = self.y + l.size.y * 0.70;
        let mut x = self.a.right() - r.size.x - step * 1.2;
        while x > self.a.left() + l.size.x + step * 0.7 {
            p.fill(Rect::from_center_size(vec2(x, y), Vec2::splat(1.8)), Corner::Capsule, INK.fade(0.55));
            x -= step
        }
        drop(p);
        self.y += l.size.y
    }
    fn words(&mut self, ui: &mut Ui, s: &str, size: f32) {
        let l = self.thin.wrap(ui, s, size * self.u, self.a.width(), TextAlign::Center);
        ui.painter().text(vec2(self.a.left(), self.y), &l, INK);
        self.y += l.size.y
    }
    fn rule(&mut self, ui: &mut Ui) {
        self.y += 13. * self.u;
        let mut p = ui.painter();
        let step = 10. * self.u;
        let mut x = self.a.left();
        while x < self.a.right() - 2. {
            p.fill(rect(x, self.y, (step * 0.56).min(self.a.right() - x), 1.5), 0., INK.fade(0.7));
            x += step
        }
        self.y += 15. * self.u
    }
    fn space(&mut self, y: f32) {
        self.y += y * self.u
    }
}
/// A marker goes over what counts.
fn marked(ui: &mut Ui, a: Rect, age: f32) {
    let t = smooth(age / 0.55);
    if t > 0. {
        let b = Rect { min: vec2(a.left() - 8., a.top() + a.height() * 0.24), max: vec2(a.left() - 8. + (a.width() + 16.) * t, a.bottom() - a.height() * 0.12) };
        ui.painter().fill(b, a.height() * 0.12, MARKER.fade(0.92))
    }
}
/// The cover as a sticker, put on by hand.
fn sticker(ui: &mut Ui, c: Vec2, z: f32, pic: Pic, angle: f32, age: f32) {
    let t = ease_out(age / 0.45);
    if t <= 0. {
        return;
    }
    let z = z * lerp(1.35, 1., t);
    let a = Rect::from_center_size(c, Vec2::splat(z));
    let mut p = ui.painter();
    p.turned(angle, |p| {
        p.shadow(a.translate(vec2(0., z * 0.03)), z * 0.17, z * 0.12, Color::black(0.30 * t));
        p.fill(a.expand(z * 0.045), z * 0.21, Color::white(t));
        match pic {
            Some((id, aspect)) => p.image(a, z * 0.17, id, fill_uv(aspect, a), Color::white(t)),
            None => p.fill(a, z * 0.17, INK.fade(0.2 * t)),
        }
    })
}
fn section(ui: &mut Ui, a: Rect, s: &Scene, chapter: Chapter, age: f32, u: f32, n: usize) {
    let d = s.tale;
    let fat = hand(ui, &["Consolas", "Courier New"], Weight::Bold);
    let thin = hand(ui, &["Consolas", "Courier New"], Weight::Regular);
    // The size of what is printed follows the paper, so that a low window shows all of it.
    let k = (a.height() / 660.).min(a.width() / 520.).clamp(0.5, 1.6).min(u * 1.1);
    let inner = Rect { min: vec2(a.left() + a.width() * 0.085, a.top()), max: vec2(a.right() - a.width() * 0.085, a.bottom()) };
    let mut p = Print { thin, fat, a: inner, y: a.top() + a.height() * 0.07, u: k };
    let done = age - PRINTS - if n == 0 { 0.5 } else { 0. };
    match chapter {
        Chapter::Opening => {
            p.space(70.);
            p.line(ui, "RUSTIFY", 26., true, true);
            p.space(8.);
            p.rule(ui);
            p.space(24.);
            let size = fat.fit(ui, &d.title, 84. * k, 26., inner.width());
            let place = Rect::from_min_size(vec2(inner.center().x - size.size.x * 0.5, p.y), size.size);
            marked(ui, place, done);
            p.line(ui, &d.title, 84., true, true);
            p.space(24.);
            p.words(ui, tr("What you listened to, told in a minute."), 20.);
            p.space(16.);
            p.rule(ui);
            p.line(ui, &d.range, 19., false, true);
        }
        Chapter::Time => {
            p.item(ui, &d.title, "", 20., false);
            p.rule(ui);
            // Lines of a chart, printed one below the other.
            let most = 14;
            let bars: Vec<f32> = if d.bars.len() > most { d.bars.chunks(d.bars.len().div_ceil(most)).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect() } else { d.bars.clone() };
            let top = bars.iter().copied().fold(0.01, f32::max);
            let step = (270. * k / bars.len().max(1) as f32).min(34. * k);
            for v in &bars {
                ui.painter().fill(rect(inner.left(), p.y + step * 0.14, (inner.width() * v / top).max(2.), step * 0.72), 1.5, INK);
                p.y += step
            }
            p.rule(ui);
            p.space(4.);
            let text = i18n::format_count(d.minutes);
            let l = fat.fit(ui, &text, 104. * k, 30., inner.width());
            marked(ui, Rect::from_min_size(vec2(inner.right() - l.size.x, p.y), l.size), done);
            ui.painter().text(vec2(inner.right() - l.size.x, p.y), &l, INK);
            p.y += l.size.y;
            let l = fat.fit(ui, &d.unit, 26. * k, 12., inner.width());
            ui.painter().text(vec2(inner.right() - l.size.x, p.y), &l, INK);
            p.y += l.size.y + 12. * k;
            p.words(ui, &d.about, 18.);
            return;
        }
        Chapter::Artist => {
            p.words(ui, tr("The voice you came back to"), 20.);
            p.rule(ui);
            let z = 178. * k;
            let c = vec2(inner.center().x, p.y + z * 0.5 + 14. * k);
            p.y += z + 34. * k;
            let l = fat.fit(ui, &d.artists[0].0, 58. * k, 20., inner.width());
            marked(ui, Rect::from_min_size(vec2(inner.center().x - l.size.x * 0.5, p.y), l.size), done);
            p.line(ui, &d.artists[0].0, 58., true, true);
            p.space(4.);
            p.words(ui, &d.together, 18.);
            p.rule(ui);
            for (name, time) in d.artists.iter().take(5) {
                p.item(ui, name, time, 21., false);
                p.space(5.)
            }
            sticker(ui, c, z, s.pics.artists.first().copied().flatten(), -0.07, done + 0.35);
            return;
        }
        Chapter::Songs => {
            p.words(ui, tr("The songs you kept playing"), 22.);
            p.rule(ui);
            let z = 200. * k;
            let c = vec2(inner.center().x, p.y + z * 0.5 + 14. * k);
            p.y += z + 34. * k;
            for (n, (title, names, plays, _)) in d.songs.iter().take(5).enumerate() {
                if n == 0 {
                    let l = fat.fit(ui, title, 25. * k, 25. * k, inner.width() * 0.8);
                    marked(ui, Rect::from_min_size(vec2(inner.left(), p.y), l.size), done)
                }
                p.item(ui, title, &format!("×{plays}"), if n == 0 { 25. } else { 22. }, true);
                let l = thin.fit(ui, names, 16. * k, 11., inner.width() * 0.8);
                ui.painter().text(vec2(inner.left(), p.y), &l, INK.fade(0.75));
                p.y += l.size.y + 9. * k
            }
            sticker(ui, c, z, s.pics.songs.first().copied().flatten(), 0.06, done + 0.35);
            return;
        }
        Chapter::Hour => {
            p.words(ui, tr("Your hour"), 22.);
            p.rule(ui);
            p.space(10.);
            let text = format!("{}:00", d.hour);
            let l = fat.fit(ui, &text, 130. * k, 40., inner.width());
            marked(ui, Rect::from_min_size(vec2(inner.center().x - l.size.x * 0.5, p.y), l.size), done);
            p.line(ui, &text, 130., true, true);
            p.words(ui, d.part, 20.);
            p.space(22.);
            let (tall, step) = (170. * k, inner.width() / 24.);
            let foot = p.y + tall;
            for (h, v) in d.hours.iter().enumerate() {
                let x = inner.left() + step * h as f32;
                ui.painter().fill(rect(x + step * 0.14, foot - tall * v.max(0.012), step * 0.72, tall * v.max(0.012)), 1.5, INK.fade(if h == d.hour { 1. } else { 0.55 }))
            }
            p.y = foot + 8. * k;
            for h in [0, 6, 12, 18] {
                let l = thin.lay(ui, &h.to_string(), 16. * k);
                ui.painter().text(vec2(inner.left() + step * (h as f32 + 0.5) - l.size.x * 0.5, p.y), &l, INK)
            }
            p.space(22.)
        }
        Chapter::Days => {
            p.words(ui, tr("Paid in days"), 22.);
            p.rule(ui);
            p.space(16.);
            let l = fat.fit(ui, &d.on, 84. * k, 26., inner.width());
            marked(ui, Rect::from_min_size(vec2(inner.center().x - l.size.x * 0.5, p.y), l.size), done);
            p.line(ui, &d.on, 84., true, true);
            p.space(6.);
            p.words(ui, &d.row, 19.);
            p.space(26.);
            // The days are the bar code.
            code(ui, rect(inner.left(), p.y, inner.width(), 190. * k), &d.days);
            p.y += 200. * k;
            p.line(ui, &d.range, 18., false, true);
            p.space(14.)
        }
        Chapter::End => {
            p.space(120.);
            p.rule(ui)
        }
    }
    let _ = p.y;
}
/// The days as a bar code: the more music, the thicker the line.
pub fn code(ui: &mut Ui, a: Rect, days: &[f32]) {
    let most = (a.width() / 4.6) as usize;
    let days: Vec<f32> = if days.len() > most { days.chunks(days.len().div_ceil(most)).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect() } else { days.to_vec() };
    let step = a.width() / days.len().max(1) as f32;
    let mut p = ui.painter();
    for (n, v) in days.iter().enumerate() {
        let w = if *v <= 0. { 0. } else { step * lerp(0.16, 0.86, *v) };
        if w > 0. {
            p.fill(rect(a.left() + step * n as f32, a.top(), w.max(1.), a.height()), 0., INK)
        }
    }
}
pub fn tile(ui: &mut Ui, a: Rect, s: &Scene, on: f32) {
    let desk = table(s.hue);
    let mut p = ui.painter();
    p.gradient(a, 0., desk.lerp(Color::WHITE, 0.16), desk.lerp(Color::BLACK, 0.06), vec2(0.35, 1.));
    let w = a.width() * 0.62;
    let slot = a.top() + a.height() * 0.76;
    // It prints a little, and more when it is looked at.
    let out = a.height() * lerp(0.48, 0.60, on);
    let paper = Rect { min: vec2(a.center().x - w * 0.5, slot - out), max: vec2(a.center().x + w * 0.5, slot) };
    p.shadow(paper.translate(vec2(0., 5.)), 2., 16., Color::black(0.20));
    p.fill(paper, 0., PAPER);
    torn(&mut p, paper.left(), paper.right(), paper.top(), true);
    let line = out / 9.;
    for n in 0..8 {
        let y = paper.top() + line * (n as f32 + 0.7);
        let long = [0.5, 0.78, 0.62, 0.78, 0.4, 0.70, 0.78, 0.55][n];
        let thick = if n == 0 { line * 0.42 } else { line * 0.20 };
        if n == 4 {
            p.fill(rect(paper.left() + w * 0.09, y - line * 0.14, w * 0.60 * lerp(0.4, 1., on), line * 0.52), 3., MARKER)
        }
        p.fill(rect(paper.left() + w * 0.11, y, w * long, thick), 1.5, INK.fade(0.86))
    }
    let body = Rect::from_center_size(vec2(a.center().x, slot + a.height() * 0.03), vec2(w * 1.24, a.height() * 0.075));
    p.gradient(body, 10., Color::hex(0x35363e), Color::hex(0x202127), vec2(0., 1.))
}
pub fn ground(p: &mut rust_glass::Painter, a: Rect, color: Color) {
    let (h, s, _) = color.to_hsv();
    let desk = table((h, s));
    p.gradient(a, 0., desk.lerp(Color::WHITE, 0.16), desk.lerp(Color::BLACK, 0.06), vec2(0.35, 1.));
    let k = a.width().min(a.height());
    let paper = Rect { min: vec2(a.left() + k * 0.045, a.top() + k * 0.055), max: vec2(a.right() - k * 0.045, a.bottom() - k * 0.055) };
    p.shadow(paper.translate(vec2(0., k * 0.012)), 2., k * 0.04, Color::hex(0x1c1a26).fade(0.26));
    p.fill(paper, 0., PAPER);
    torn(p, paper.left(), paper.right(), paper.top(), true);
    torn(p, paper.left(), paper.right(), paper.bottom(), false)
}
