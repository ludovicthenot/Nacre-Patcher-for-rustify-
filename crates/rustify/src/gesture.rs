//! Icons that act out what they stand for: the hand of the clock goes round, the queue moves up,
//! the phone comes out from behind the computer. Each one starts and ends as the plain icon, so it
//! can be cut short at any moment and costs nothing at rest.
use super::*;
use look::{ease_out, smooth};
use rust_glass::Painter;
use std::{cell::RefCell, collections::HashMap, f32::consts::TAU, rc::Rc};

/// How wide the lines of the icons are, on their grid of 24.
const PEN: f32 = 1.9;

/// Seconds the gesture of an icon takes. Icons without one take none.
pub fn length(i: Icon) -> f32 {
    match i {
        Icon::Clock => 0.8,
        Icon::Palette | Icon::Connect => 0.75,
        Icon::Lyrics => 0.7,
        Icon::MusicQueue | Icon::Books | Icon::Folder => 0.6,
        Icon::TrackDetails | Icon::Sort | Icon::Widen => 0.5,
        Icon::PanelClose | Icon::PanelOpen | Icon::Plus => 0.45,
        Icon::Metronome => 1.3,
        Icon::Moon => 0.7,
        Icon::Globe | Icon::Flag | Icon::Infinity | Icon::Disc => 1.,
        Icon::Gauge | Icon::Sleep | Icon::Bell | Icon::Car | Icon::Video | Icon::Broadcast | Icon::GridOutline => 0.85,
        Icon::Refresh | Icon::Crossfade | Icon::ListCheck | Icon::WifiOff | Icon::EyeOff | Icon::Ban | Icon::Sliders | Icon::Mic | Icon::Piano => 0.75,
        Icon::StarOutline | Icon::Star | Icon::Sun => 0.9,
        Icon::HeartOutline | Icon::Gear | Icon::SmartShuffle | Icon::Sparkles | Icon::Note | Icon::Music => 0.7,
        Icon::Paper | Icon::NoteList | Icon::Quote | Icon::ListBullet | Icon::Queue | Icon::PlayNext | Icon::Gamepad | Icon::Warning | Icon::Pencil | Icon::Pin => 0.65,
        Icon::PinOff | Icon::Speaker | Icon::Lock | Icon::Library | Icon::AlbumStack | Icon::Trash | Icon::Ellipsis | Icon::People => 0.65,
        Icon::BackBy | Icon::ForwardBy | Icon::HomeOutline | Icon::MiniPlayer | Icon::Person | Icon::User | Icon::PersonPlus | Icon::PersonMinus => 0.55,
        Icon::Decrease | Icon::Download | Icon::DownloadCircle | Icon::FolderPlus | Icon::FolderDown | Icon::FolderInto | Icon::ListPlus => 0.55,
        Icon::Open | Icon::ToTop | Icon::ToBottom | Icon::Share | Icon::Copy | Icon::Link | Icon::Undo | Icon::Repeat | Icon::Shuffle => 0.55,
        Icon::InfoMark | Icon::Info | Icon::MinusCircle | Icon::PlusCircle | Icon::CheckCircle | Icon::Check | Icon::Eye | Icon::Close => 0.45,
        Icon::CaretUp | Icon::CaretDown => 0.4,
        _ => 0.,
    }
}

/// The lines of an icon, which are taken apart only once.
type Lines = Rc<[(Vec<Vec2>, f32)]>;
fn lines(i: Icon) -> Lines {
    thread_local!(static KEPT: RefCell<HashMap<Icon, Lines>> = Default::default());
    KEPT.with(|k| k.borrow_mut().entry(i).or_insert_with(|| i.lines().into()).clone())
}

/// An icon on its grid of 24, from which parts can be moved.
struct Sheet<'a, 'b> {
    p: &'a mut Painter<'b>,
    icon: Icon,
    center: Vec2,
    size: f32,
    color: Color,
}

impl Sheet<'_, '_> {
    fn unit(&self) -> f32 {
        self.size / 24.
    }
    fn at(&self, x: f32, y: f32) -> Vec2 {
        self.center + vec2(x - 12., y - 12.) * self.unit()
    }
    /// The part of the icon in `area` (left, top, right, bottom), moved by `by` and `k` times as
    /// large around the middle of the part.
    fn part(&mut self, area: [f32; 4], by: Vec2, k: f32, alpha: f32) {
        if alpha <= 0.003 {
            return;
        }
        let u = self.unit();
        let [l, t, r, b] = area;
        let mid = vec2((l + r) * 0.5, (t + b) * 0.5);
        let to = self.at(mid.x, mid.y) + by * u;
        let mask = self.p.add_mask(Rect::from_center_size(to, vec2(r - l, b - t) * (u * k)), 0., false, Default::default());
        let center = to + (self.center - self.at(mid.x, mid.y)) * k;
        let (size, icon, color) = (self.size * k, self.icon, self.color.fade(alpha));
        self.p.with_mask(mask, |p| p.icon(center, size, icon, color));
    }
    /// The whole icon, moved and scaled.
    fn whole(&mut self, by: Vec2, k: f32, alpha: f32) {
        let (at, size) = (self.center + by * self.unit(), self.size * k);
        self.p.icon(at, size, self.icon, self.color.fade(alpha))
    }
    /// The whole icon, turned to the right around a place on the grid.
    fn turned(&mut self, pivot: Vec2, angle: f32) {
        let mid = pivot + spin(vec2(12., 12.) - pivot, angle);
        let (at, size, icon, color) = (self.at(mid.x, mid.y), self.size, self.icon, self.color);
        self.p.icon_turned(at, size, icon, color, angle)
    }
    /// What lies in the circle of `r` around `mid`, turned and scaled in its place.
    fn round(&mut self, mid: Vec2, r: f32, angle: f32, k: f32, alpha: f32) {
        let u = self.unit();
        let to = self.at(mid.x, mid.y);
        let mask = self.p.add_mask(Rect::from_center_size(to, Vec2::splat(2. * r * u * k)), Corner::Capsule, false, Default::default());
        let center = to + spin(vec2(12., 12.) - mid, angle) * (u * k);
        let (size, icon, color) = (self.size * k, self.icon, self.color.fade(alpha));
        self.p.with_mask(mask, |p| p.icon_turned(center, size, icon, color, angle));
    }
    /// Everything outside that circle.
    fn around(&mut self, mid: Vec2, r: f32, alpha: f32) {
        let hole = Rect::from_center_size(self.at(mid.x, mid.y), Vec2::splat(2. * r * self.unit()));
        let mask = self.p.add_mask(hole, Corner::Capsule, true, Default::default());
        let (center, size, icon, color) = (self.center, self.size, self.icon, self.color.fade(alpha));
        self.p.with_mask(mask, |p| p.icon(center, size, icon, color));
    }
    /// The line `n` of the icon with every point of it sent through `f`.
    fn bent(&mut self, n: usize, alpha: f32, f: impl Fn(Vec2) -> Vec2) {
        self.piece(n, 0., 1., alpha, f)
    }
    /// The line `n` from one place along it to another, both between 0 and 1.
    fn piece(&mut self, n: usize, from: f32, to: f32, alpha: f32, f: impl Fn(Vec2) -> Vec2) {
        let all = lines(self.icon);
        let Some((line, pen)) = all.get(n) else { return };
        if to - from < 0.002 || alpha <= 0.003 {
            return;
        }
        let (width, color) = (pen * self.unit(), self.color.fade(alpha));
        let long: f32 = line.windows(2).map(|w| (w[1] - w[0]).length()).sum();
        let (from, to) = (from * long, to * long);
        let mut knots = Vec::with_capacity(line.len() + 1);
        let mut put = |v: Vec2| {
            let v = f(v);
            knots.push(rust_glass::paint::Knot { at: self.at(v.x, v.y), width, color })
        };
        let mut far = 0.;
        for w in line.windows(2) {
            let step = (w[1] - w[0]).length();
            let on = |x: f32| w[0] + (w[1] - w[0]) * ((x - far) / step.max(1e-4)).clamp(0., 1.);
            if far + step > from && far < to {
                if far <= from {
                    put(on(from))
                }
                put(on(to.min(far + step)))
            }
            far += step;
        }
        self.p.path(&knots)
    }
    /// The line `n` runs off at its end and is written anew.
    fn rewritten(&mut self, n: usize, q: f32) {
        let (from, to) = anew(q);
        self.piece(n, from, to, 1., |v| v)
    }
    fn dot(&mut self, x: f32, y: f32, r: f32, alpha: f32) {
        let d = Rect::from_center_size(self.at(x, y), Vec2::splat(2. * r * self.unit()));
        self.p.fill(d, Corner::Capsule, self.color.fade(alpha))
    }
    /// Everything but the part in `area`.
    fn without(&mut self, area: [f32; 4], corner: f32) {
        let [l, t, r, b] = area;
        let hole = Rect { min: self.at(l, t), max: self.at(r, b) };
        let mask = self.p.add_mask(hole, corner * self.unit(), true, Default::default());
        let (center, size, icon, color) = (self.center, self.size, self.icon, self.color);
        self.p.with_mask(mask, |p| p.icon(center, size, icon, color));
    }
    /// The metronome with its needle at a place of its way: at 0 to the right, as in the icon, and half a
    /// turn later to the left.
    fn metronome(&mut self, turn: f32) {
        self.bent(0, 1., |v| v);
        self.bent(1, 1., |v| v);
        let hub = vec2(11.5, 15.6);
        let angle = -0.72 * (1. - turn.cos());
        self.bent(2, 1., |v| hub + spin(v - hub, angle));
    }
    fn stroke(&mut self, from: Vec2, to: Vec2, alpha: f32) {
        let (w, c) = (PEN * self.unit(), self.color.fade(alpha));
        self.p.line(self.at(from.x, from.y), self.at(to.x, to.y), w, c)
    }
}

/// Out and back again, 0 to 1 to 0.
fn there_and_back(q: f32) -> f32 {
    let q = q.clamp(0., 1.);
    ease_out(q * 2.6) * (1. - smooth((q - 0.28) / 0.72))
}

fn spin(v: Vec2, a: f32) -> Vec2 {
    vec2(v.x * a.cos() - v.y * a.sin(), v.x * a.sin() + v.y * a.cos())
}

/// Swings to both sides `times` times and comes to rest.
fn rock(q: f32, times: f32) -> f32 {
    let q = q.clamp(0., 1.);
    (q * TAU * times).sin() * (1. - q) * (1. - q)
}

/// Rises and falls once, without a corner at either end.
fn swell(q: f32) -> f32 {
    0.5 - 0.5 * (q.clamp(0., 1.) * TAU).cos()
}

/// From where to where a line is seen that runs off and is written anew.
fn anew(q: f32) -> (f32, f32) {
    const GONE: f32 = 0.34;
    if q < GONE { (smooth(q / GONE), 1.) } else { (0., ease_out((q - GONE) / (1. - GONE))) }
}

/// A part of the whole time that begins at `from` and takes `long`.
fn after(q: f32, from: f32, long: f32) -> f32 {
    ((q - from) / long).clamp(0., 1.)
}

/// Draws `i` as it is `age` seconds after something woke it.
pub fn draw(p: &mut Painter, center: Vec2, size: f32, i: Icon, color: Color, age: f32) {
    let q = age / length(i).max(0.001);
    if !(0. ..1.).contains(&q) {
        return p.icon(center, size, i, color);
    }
    let mut s = Sheet { p, icon: i, center, size, color };
    match i {
        // The long hand goes round once and takes the short one along a little.
        Icon::Clock => {
            s.without([5.6, 5.6, 18.4, 18.4], 6.4);
            let turn = |v: Vec2, a: f32| vec2(v.x * a.cos() - v.y * a.sin(), v.x * a.sin() + v.y * a.cos());
            let hub = vec2(12., 12.5);
            s.stroke(hub, hub + turn(vec2(0., -5.5), TAU * ease_out(q)), 1.);
            s.stroke(hub, hub + turn(vec2(3.5, 2.), 0.7 * there_and_back(q)), 1.);
        }
        // Three drops of paint, one after the other.
        Icon::Palette => {
            s.p.icon(center, size, i, color);
            for (n, (x, y, paint)) in [(7.2, 11.5, 0xff6f91), (9.9, 7.4, 0xffc24a), (14.7, 7.8, 0x4fc3ff)].into_iter().enumerate() {
                let drop = there_and_back(after(q, 0.16 * n as f32, 0.68));
                let r = (1.4 + 1.25 * drop) * s.unit();
                let at = s.at(x, y);
                s.p.fill(Rect::from_center_size(at, Vec2::splat(r * 2.)), Corner::Capsule, Color::hex(paint).fade(color.a * (drop * 1.8).min(1.)));
            }
        }
        // A sheet looks out of the folder.
        Icon::Folder => {
            let out = there_and_back(q);
            let u = s.unit();
            let paper = Rect { min: s.at(12.6, 7.6 - 4.6 * out), max: s.at(18.6, 16.) };
            let above = Rect { min: s.at(0., -4.), max: s.at(24., 6.) };
            let mask = s.p.add_mask(above, 0., false, Default::default());
            let c = color.fade((out * 3.).min(1.));
            s.p.with_mask(mask, |p| p.stroke(paper, 1.4 * u, PEN * 0.84 * u, c));
            let sink = vec2(0., 0.7 * out * u);
            s.p.icon(center + sink, size, i, color);
        }
        // The lines come up one by one, and the note keeps the beat.
        Icon::MusicQueue => {
            for (n, row) in [[0., 2., 24., 8.], [0., 8., 14.4, 14.], [0., 14., 10.4, 24.]].into_iter().enumerate() {
                let t = ease_out(after(q, 0.10 * n as f32, 0.6));
                s.part(row, vec2(0., 3.2 * (1. - t)), 1., t);
            }
            let hop = (after(q, 0.2, 0.8) * TAU).sin() * (1. - q) * 1.7;
            s.part([14.4, 8., 24., 14.], vec2(0., -hop), 1., 1.);
            s.part([10.4, 14., 24., 24.], vec2(0., -hop), 1., 1.);
        }
        // The phone comes out from behind the computer.
        Icon::Connect => {
            s.part([0., 0., 24., 8.4], Vec2::ZERO, 1., 1.);
            s.part([0., 8.4, 12.8, 24.], Vec2::ZERO, 1., 1.);
            let t = after(q, 0., 0.62);
            let over = 1. - (-6.5 * t).exp() * (8.5 * t).cos();
            s.part([12.8, 8.4, 24., 24.], vec2(-5. * (1. - over), 0.), 1., smooth(t * 3.));
            // The song goes over to it.
            let way = after(q, 0.30, 0.55);
            if way > 0. && way < 1. {
                let k = smooth(way);
                let at = s.at(6. + 12. * k, 10.5 + 4.5 * k - 3. * (way * TAU * 0.5).sin());
                let r = 1.5 * s.unit() * (way * TAU * 0.5).sin();
                s.p.fill(Rect::from_center_size(at, Vec2::splat(r * 2.)), Corner::Capsule, color);
            }
        }
        // The microphone leans in and is heard.
        Icon::Lyrics => {
            let sway = (q * TAU * 1.5).sin() * (1. - q) * (1. - q);
            let u = s.unit();
            s.p.icon(center + vec2(-0.9, 0.9) * (sway * u), size, i, color);
            for n in 0..2 {
                let t = after(q, 0.08 + 0.24 * n as f32, 0.62);
                if t > 0. && t < 1. {
                    let c = color.fade((1. - t) * 0.8 * smooth(t * 5.));
                    let at = s.at(15.5, 8.5);
                    s.p.arc(at, (7.4 + 4.2 * ease_out(t)) * u, 1.3 * u, -TAU * 0.215, TAU * 0.18, c, c);
                }
            }
        }
        // The play mark gives a nudge.
        Icon::TrackDetails => {
            s.without([7.6, 6.2, 18., 17.8], 0.);
            let out = there_and_back(q);
            s.part([7.6, 6.2, 18., 17.8], vec2(1.3 * out, 0.), 1. + 0.14 * out, 1.);
        }
        // The arrows pull apart.
        Icon::Widen => {
            let out = 2. * there_and_back(q);
            s.part([0., 12., 12., 24.], vec2(-out, out), 1., 1.);
            s.part([12., 0., 24., 12.], vec2(out, -out), 1., 1.);
        }
        // The arrow shows where the panel goes.
        Icon::PanelClose => {
            s.without([10.4, 6., 20., 18.], 0.);
            s.part([10.4, 6., 20., 18.], vec2(-2. * there_and_back(q), 0.), 1., 1.);
        }
        Icon::PanelOpen => {
            s.without([11., 7., 19., 17.], 0.);
            s.part([11., 7., 19., 17.], vec2(2. * there_and_back(q), 0.), 1., 1.);
        }
        // The books are pulled a little out of the shelf, one after the other.
        Icon::Books => {
            for (n, book) in [[0., 0., 6., 24.], [6., 0., 12., 24.], [12., 0., 24., 24.]].into_iter().enumerate() {
                let up = there_and_back(after(q, 0.14 * n as f32, 0.7));
                s.part([book[0], book[1] - 3., book[2], book[3]], vec2(0., -2.4 * up), 1., 1.);
            }
        }
        Icon::Sort => {
            for (n, (y, end)) in [(6.5, 20.), (12., 15.), (17.5, 10.)].into_iter().enumerate() {
                let t = ease_out(after(q, 0.12 * n as f32, 0.7));
                s.stroke(vec2(4., y), vec2(4. + (end - 4.) * (0.25 + 0.75 * t), y), 1.);
            }
        }
        // A quarter turn, after which it looks the same again.
        Icon::Plus => {
            let a = TAU * 0.25 * ease_out(q);
            let arm = vec2(a.cos(), a.sin()) * 7.;
            let side = vec2(-arm.y, arm.x);
            let mid = vec2(12., 12.);
            s.stroke(mid - arm, mid + arm, 1.);
            s.stroke(mid - side, mid + side, 1.);
        }
        // Two beats.
        Icon::HeartOutline => {
            let beat = |at: f32| (-((age - at) / 0.06).powi(2)).exp();
            s.whole(Vec2::ZERO, 1. + 0.2 * beat(0.17) + 0.13 * beat(0.36), 1.)
        }
        Icon::CaretUp => s.whole(vec2(0., -2.2 * there_and_back(q)), 1., 1.),
        Icon::CaretDown => s.whole(vec2(0., 2.2 * there_and_back(q)), 1., 1.),
        // The lines draw together, the longest first.
        Icon::Decrease => {
            for (n, (y, half)) in [(6.5, 9.5), (12., 6.), (17.5, 3.)].into_iter().enumerate() {
                let k = half * (1. - 0.6 * there_and_back(after(q, 0.12 * n as f32, 0.76)));
                s.stroke(vec2(12. - k, y), vec2(12. + k, y), 1.);
            }
        }
        // A blink.
        Icon::Eye => {
            let k = 1. - 0.88 * swell(q);
            for n in 0..2 {
                s.bent(n, 1., |v| vec2(v.x, 12. + (v.y - 12.) * k));
            }
        }
        // It shuts, and the line goes through it once more.
        Icon::EyeOff => {
            let k = 1. - 0.8 * swell(after(q, 0., 0.7));
            s.bent(0, 1., |v| vec2(v.x, 12. + (v.y - 12.) * k));
            s.rewritten(1, q);
        }
        Icon::Download => {
            let area = [6.3, -1., 17.7, 17.6];
            s.without(area, 0.);
            s.part(area, vec2(0., 2.3 * there_and_back(q)), 1., 1.);
        }
        Icon::DownloadCircle => {
            let area = [6.4, 6.4, 17.6, 17.6];
            s.without(area, 0.);
            s.part(area, vec2(0., 0.9 * rock(q, 1.5)), 1., 1.);
        }
        // The star turns to its next point and shines.
        Icon::SmartShuffle => {
            let star = vec2(6., 6.4);
            s.around(star, 5.6, 1.);
            s.round(star, 5.6, TAU * 0.25 * smooth(q), 1. + 0.2 * swell(q), 1.);
        }
        Icon::Sparkles => {
            let (large, small) = (vec2(11., 9.), vec2(18.5, 17.));
            s.round(large, 7.2, 0.5 * swell(after(q, 0., 0.8)), 1. - 0.3 * swell(after(q, 0., 0.8)), 1.);
            s.round(small, 3.6, -0.5 * swell(after(q, 0.2, 0.8)), 1. + 0.4 * swell(after(q, 0.2, 0.8)), 1.);
        }
        // The lines move up one after the other, and the one that plays steps in.
        Icon::Queue => {
            for (n, row) in [[0., 0., 24., 7.2], [0., 7.2, 24., 12.2], [12.6, 12.2, 24., 24.]].into_iter().enumerate() {
                s.part(row, vec2(0., -1.5 * there_and_back(after(q, 0.12 * n as f32, 0.76))), 1., 1.);
            }
            s.part([0., 12.2, 12.6, 24.], vec2(1.7 * there_and_back(after(q, 0.2, 0.8)), 0.), 1., 1.);
        }
        Icon::PlayNext => {
            s.part([0., 12.4, 24., 24.], Vec2::ZERO, 1., 1.);
            s.part([0., 0., 12.6, 12.4], vec2(1.6 * there_and_back(after(q, 0., 0.8)), 0.), 1., 1.);
            s.part([12.6, 0., 24., 12.4], vec2(1.9 * there_and_back(after(q, 0.16, 0.84)), 0.), 1., 1.);
        }
        // Both cones push the air.
        Icon::Speaker => {
            let mask = s.p.add_mask(Rect { min: s.at(12.8, 10.7), max: s.at(19.7, 17.7) }, 0., true, Default::default());
            s.p.with_mask(mask, |p| {
                let mut s = Sheet { p, icon: i, center, size, color };
                s.without([14.6, 5.5, 17.9, 8.9], 0.)
            });
            let beat = |at: f32| (-((q - at) / 0.13).powi(2)).exp();
            s.dot(16.25, 7.2, 1.25 + 0.4 * (beat(0.3) + beat(0.68)), 1.);
            s.dot(16.25, 14.2, 3.1 + 0.7 * beat(0.25) + 0.5 * beat(0.62), 1.);
        }
        // Wound back, wound on.
        Icon::BackBy => s.turned(vec2(12., 12.3), -0.95 * there_and_back(q)),
        Icon::ForwardBy => s.turned(vec2(12., 12.3), 0.95 * there_and_back(q)),
        Icon::Undo => s.turned(vec2(13., 14.), -0.5 * there_and_back(q)),
        Icon::Refresh => s.turned(vec2(12., 12.), TAU * smooth(q)),
        // Half a turn, after which it looks the same again. So it is with the ones below.
        Icon::Repeat => s.turned(vec2(12., 12.), TAU * 0.5 * smooth(q)),
        Icon::Close | Icon::PlusCircle | Icon::Gear => s.turned(vec2(12., 12.), TAU * 0.25 * smooth(q)),
        Icon::Sun => s.turned(vec2(12., 12.), TAU * 0.25 * smooth(q)),
        Icon::Star | Icon::StarOutline => s.turned(vec2(12., 12.4), TAU * smooth(q)),
        Icon::Shuffle => s.p.shuffle(center, size, smooth(q), color),
        // Someone lifts the roof and looks in.
        Icon::HomeOutline => {
            s.bent(0, 1., |v| v - vec2(0., 2.4 * there_and_back(q)));
            s.bent(1, 1., |v| v);
            s.part([8.9, 13.2, 15.1, 20.6], Vec2::ZERO, 1., 1.);
        }
        // The waves go out from the middle.
        Icon::Broadcast => {
            let mid = vec2(12., 12.);
            s.round(mid, 3.2, 0., 1. + 0.3 * there_and_back(after(q, 0., 0.6)), 1.);
            let ring = Rect::from_center_size(center, Vec2::splat(6.4 * s.unit()));
            let mask = s.p.add_mask(ring, Corner::Capsule, true, Default::default());
            s.p.with_mask(mask, |p| {
                let mut s = Sheet { p, icon: i, center, size, color };
                s.round(mid, 7.25, 0., 1., 1. - 0.8 * swell(after(q, 0.05, 0.65)))
            });
            s.around(mid, 7.25, 1. - 0.8 * swell(after(q, 0.3, 0.7)));
        }
        // The light runs over the grooves.
        Icon::Disc => {
            s.p.icon(center, size, i, color);
            let (c, u) = (color.fade(0.75 * swell(q)), s.unit());
            for half in [0., 0.5] {
                s.p.arc(center, 6. * u, 1.1 * u, TAU * (1.25 * ease_out(q) + half), 0.95, c, c);
            }
        }
        // The covers behind come up like cards.
        Icon::AlbumStack => {
            s.part([0., 7.15, 24., 24.], Vec2::ZERO, 1., 1.);
            s.part([0., 4.3, 24., 7.15], vec2(0., -1. * there_and_back(after(q, 0., 0.8))), 1., 1.);
            s.part([0., 0., 24., 4.3], vec2(0., -2. * there_and_back(after(q, 0.12, 0.88))), 1., 1.);
        }
        Icon::Note | Icon::Music => s.turned(vec2(9., 19.), 0.38 * rock(q, 1.5)),
        Icon::Quote => {
            s.without([7., 7., 17., 14.], 0.);
            for (n, area) in [[7., 7., 11.9, 14.], [11.9, 7., 17., 14.]].into_iter().enumerate() {
                let up = there_and_back(after(q, 0.2 * n as f32, 0.8));
                s.part(area, vec2(0., -0.9 * up), 1. + 0.16 * up, 1.);
            }
        }
        Icon::ListBullet => {
            for (n, row) in [[0., 2., 24., 8.9], [0., 8.9, 24., 15.1], [0., 15.1, 24., 22.]].into_iter().enumerate() {
                s.part(row, vec2(1.8 * there_and_back(after(q, 0.14 * n as f32, 0.72)), 0.), 1., 1.);
            }
        }
        Icon::ListCheck => {
            s.part([11., 0., 24., 24.], Vec2::ZERO, 1., 1.);
            s.rewritten(0, after(q, 0., 0.7));
            s.rewritten(1, after(q, 0.3, 0.7));
        }
        Icon::Check => s.rewritten(0, q),
        Icon::CheckCircle => s.whole(Vec2::ZERO, 1. + 0.2 * rock(q, 1.), 1.),
        Icon::ListPlus => {
            let plus = vec2(17., 16.5);
            s.around(plus, 5.2, 1.);
            s.round(plus, 5.2, TAU * 0.25 * smooth(q), 1., 1.);
        }
        Icon::FolderPlus => {
            let plus = vec2(12., 13.);
            s.around(plus, 4.2, 1.);
            s.round(plus, 4.2, TAU * 0.25 * smooth(q), 1., 1.);
        }
        Icon::PersonPlus => {
            let plus = vec2(19., 10.8);
            s.around(plus, 4., 1.);
            s.round(plus, 4., TAU * 0.25 * smooth(q), 1., 1.);
        }
        Icon::PersonMinus => {
            s.without([14.6, 9.4, 24., 12.2], 0.);
            let k = 3. * (1. - 0.6 * there_and_back(q));
            s.stroke(vec2(19. - k, 10.8), vec2(19. + k, 10.8), 1.);
        }
        Icon::MinusCircle => {
            s.without([6.4, 9.6, 17.6, 14.4], 0.);
            let k = 4. * (1. - 0.6 * there_and_back(q));
            s.stroke(vec2(12. - k, 12.), vec2(12. + k, 12.), 1.);
        }
        Icon::FolderDown => {
            let area = [8.4, 8.6, 15.6, 17.4];
            s.without(area, 0.);
            s.part(area, vec2(0., 0.9 * rock(q, 1.5)), 1., 1.);
        }
        Icon::FolderInto => {
            let area = [7.3, 9.2, 16.4, 16.9];
            s.without(area, 0.);
            s.part(area, vec2(1.9 * there_and_back(q), 0.), 1., 1.);
        }
        // Every tile in its turn, from corner to corner.
        Icon::GridOutline => {
            let edges = [0., 8.7, 15.3, 24.];
            for n in 0..9 {
                let (x, y) = (n % 3, n / 3);
                let k = 1. - 0.34 * there_and_back(after(q, 0.11 * (x + y) as f32, 0.56));
                let mid = vec2(5.4 + 6.6 * x as f32, 5.4 + 6.6 * y as f32);
                let area = [edges[x], edges[y], edges[x + 1], edges[y + 1]];
                // The part grows around its own middle, and not around that of its area.
                let off = mid - vec2((area[0] + area[2]) * 0.5, (area[1] + area[3]) * 0.5);
                s.part(area, off * (1. - k), k, 1.);
            }
        }
        // Its two lines are written, one after the other.
        Icon::Paper => {
            s.without([7., 12., 17., 17.6], 0.);
            let (one, two) = (after(q, 0.08, 0.42), after(q, 0.42, 0.42));
            s.stroke(vec2(8., 13.), vec2(8. + 8. * one, 13.), 1.);
            if two > 0. {
                s.stroke(vec2(8., 16.4), vec2(8. + 4.6 * two, 16.4), 1.)
            }
        }
        Icon::NoteList => {
            s.part([0., 0., 14.8, 14.4], Vec2::ZERO, 1., 1.);
            s.part([0., 14.4, 10., 24.], Vec2::ZERO, 1., 1.);
            let hop = vec2(0., -1.9 * rock(q, 1.));
            s.part([14.8, 0., 24., 14.4], hop, 1., 1.);
            s.part([10., 14.4, 24., 24.], hop, 1., 1.);
        }
        // The dot jumps.
        Icon::InfoMark => {
            s.part([0., 8.6, 24., 24.], Vec2::ZERO, 1., 1.);
            s.part([0., 0., 24., 8.6], vec2(0., -2.4 * there_and_back(q)), 1., 1.);
        }
        Icon::Info => {
            let dot = [10., 5.9, 14., 9.5];
            s.without(dot, 0.);
            s.part(dot, vec2(0., -1.3 * there_and_back(q)), 1., 1.);
        }
        // A light goes round it without end.
        Icon::Infinity => {
            let on = swell(q).sqrt();
            s.whole(Vec2::ZERO, 1., 1. - 0.66 * on);
            let head = 1.4 * smooth(q);
            for n in 0..3 {
                let (from, to) = (head - 0.34, head);
                let (from, to) = ((from - n as f32).clamp(0., 1.), (to - n as f32).clamp(0., 1.));
                s.piece(0, from, to, on, |v| v);
            }
        }
        // One song goes, the other comes.
        Icon::Crossfade => {
            s.rewritten(0, after(q, 0., 0.8));
            s.rewritten(1, after(q, 0.2, 0.8));
        }
        Icon::MiniPlayer => {
            let area = [10.3, 10.5, 20.1, 17.9];
            s.without(area, 0.);
            let out = there_and_back(q);
            s.part(area, vec2(-2.4, -1.9) * out, 1. + 0.12 * out, 1.);
        }
        Icon::Open => {
            let area = [10.97, 1., 23., 13.04];
            s.without(area, 0.);
            s.part(area, vec2(1.7, -1.7) * there_and_back(q), 1., 1.);
        }
        // The arrow gives the edge a push.
        Icon::ToTop => {
            s.part([0., 6., 24., 24.], vec2(0., -1.7 * there_and_back(after(q, 0., 0.8))), 1., 1.);
            s.part([0., 0., 24., 6.], vec2(0., -1.3 * there_and_back(after(q, 0.14, 0.86))), 1., 1.);
        }
        Icon::ToBottom => {
            s.part([0., 0., 24., 18.], vec2(0., 1.7 * there_and_back(after(q, 0., 0.8))), 1., 1.);
            s.part([0., 18., 24., 24.], vec2(0., 1.3 * there_and_back(after(q, 0.14, 0.86))), 1., 1.);
        }
        // Lifted, and stuck in again.
        Icon::Pin => s.whole(vec2(0., -3. * (smooth(q / 0.5) * (1. - smooth((q - 0.5) / 0.18))) + 0.7 * rock(after(q, 0.68, 0.32), 0.5)), 1., 1.),
        Icon::PinOff => s.turned(vec2(12., 20.), 0.34 * rock(q, 2.)),
        // The letters rise and the moon stays.
        Icon::Sleep => {
            let z = [14.2, 1., 23., 10.];
            s.without(z, 0.);
            let up = swell(q);
            s.part(z, vec2(1.1, -1.6) * up, 1. + 0.22 * up, 1.);
        }
        Icon::Moon => s.turned(vec2(12., 12.), 0.3 * rock(q, 1.)),
        // To one side and back, twice, and it is in time.
        Icon::Metronome => s.metronome(q * TAU * 2.),
        Icon::Gauge => {
            let hub = vec2(12., 13.);
            s.around(hub, 6.6, 1.);
            let angle = -1.7 * smooth(q / 0.34) * (1. - ease_out((q - 0.34) / 0.5).max(0.)) + 0.25 * rock(after(q, 0.5, 0.5), 1.);
            let tip = |v: Vec2| hub + spin(v - hub, angle);
            s.stroke(tip(vec2(12.6, 12.4)), tip(vec2(16., 8.8)), 1.);
            s.dot(12., 13., 2., 1.);
        }
        // Two keys, one after the other.
        Icon::Piano => {
            let keys = [[6.6, 4.97, 11.4, 13.85], [12.6, 4.97, 17.4, 13.85]];
            let mask = s.p.add_mask(Rect { min: s.at(6.6, 4.97), max: s.at(11.4, 13.85) }, 0., true, Default::default());
            s.p.with_mask(mask, |p| Sheet { p, icon: i, center, size, color }.without(keys[1], 0.));
            for (n, key) in keys.into_iter().enumerate() {
                s.part(key, vec2(0., 1.8 * there_and_back(after(q, 0.3 * n as f32, 0.7))), 1., 1.);
            }
        }
        // The waves go out from the top, and the line cuts them.
        Icon::WifiOff => {
            for (n, late) in [(0, 0.), (1, 0.), (2, 0.12), (3, 0.12), (4, 0.24)] {
                s.bent(n, 1. - 0.7 * swell(after(q, late, 0.76)), |v| v);
            }
            s.rewritten(5, q);
            s.part([9.8, 17.3, 14.2, 21.5], Vec2::ZERO, 1., 1.);
        }
        // Wind.
        Icon::Flag => {
            let wind = swell(q).sqrt();
            s.bent(0, 1., |v| {
                let far = ((v.x - 5.) / 14.5).max(0.);
                vec2(v.x - 0.8 * wind * far, v.y + 1.5 * wind * far * (far * 5. - q * TAU * 2.).sin())
            });
        }
        Icon::Ban => {
            s.around(vec2(12., 12.), 8., 1.);
            let (from, to) = anew(q);
            let way = |t: f32| vec2(6.7 + 10.6 * t, 6.7 + 10.6 * t);
            if to - from > 0.01 {
                s.stroke(way(from), way(to), 1.);
            }
        }
        // It springs open and shuts.
        Icon::Lock => {
            s.part([0., 9.5, 24., 24.], Vec2::ZERO, 1., 1.);
            let up = 2.6 * there_and_back(q);
            s.bent(1, 1., |v| if v.x < 8. && v.y > 10. { v } else { v - vec2(0., up) });
        }
        // Once round itself.
        Icon::Globe => {
            s.around(vec2(12., 12.), 8.05, 1.);
            s.stroke(vec2(4.6, 12.), vec2(19.4, 12.), 1.);
            let k = (TAU * smooth(q)).cos();
            s.bent(2, 1., |v| vec2(12. + (v.x - 12.) * k, v.y));
        }
        // A nod.
        Icon::Person | Icon::User => {
            let neck = if i == Icon::Person { 13.2 } else { 12.3 };
            s.part([0., neck, 24., 24.], Vec2::ZERO, 1., 1.);
            s.part([0., 0., 24., neck], vec2(0., -1.7 * rock(q, 1.)), 1., 1.);
        }
        // One nods, the other comes closer.
        Icon::People => {
            s.part([0., 13.2, 16.95, 24.], Vec2::ZERO, 1., 1.);
            s.part([0., 0., 14.2, 13.2], vec2(0., -1.5 * rock(q, 1.)), 1., 1.);
            let step = vec2(1.5 * there_and_back(after(q, 0.12, 0.88)), 0.);
            s.part([14.2, 0., 24., 13.2], step, 1., 1.);
            s.part([16.95, 13.2, 24., 24.], step, 1., 1.);
        }
        // It is rolling: a light goes on and off.
        Icon::Video => {
            s.p.icon(center, size, i, color);
            s.dot(9.2, 12., 1.9 * swell(q * 2.), swell(q * 2.));
        }
        Icon::Car => {
            let bump = (q * TAU * 3.).sin().abs() * (1. - q);
            s.whole(vec2(2.4 * there_and_back(q), -0.8 * bump), 1., 1.)
        }
        Icon::Gamepad => s.turned(vec2(12., 12.), 0.3 * rock(q, 2.)),
        Icon::Warning => s.turned(vec2(12., 13.), 0.3 * rock(q, 2.)),
        Icon::Bell => s.turned(vec2(12., 3.), 0.5 * rock(q, 2.5)),
        Icon::Pencil => s.whole(vec2(1.9, -0.7) * rock(q, 2.), 1., 1.),
        Icon::Share => {
            let up = vec2(0., -1.9 * there_and_back(q));
            for n in 0..2 {
                s.bent(n, 1., |v| v + up)
            }
            s.bent(2, 1., |v| v);
        }
        // The copy comes off the sheet.
        Icon::Copy => {
            let out = 1.4 * there_and_back(q);
            s.bent(1, 1., |v| v - vec2(out, out));
            s.bent(0, 1., |v| v + vec2(out, out) * 0.7);
        }
        // The lid opens on its hinge.
        Icon::Trash => {
            for n in 2..5 {
                s.bent(n, 1., |v| v)
            }
            let hinge = vec2(20., 6.5);
            let angle = 0.42 * there_and_back(q);
            for n in 0..2 {
                s.bent(n, 1., |v| hinge + spin(v - hinge, angle));
            }
        }
        // The two links let go and take hold again.
        Icon::Link => {
            let out = 1.5 * there_and_back(q);
            s.bent(0, 1., |v| v + vec2(out, -out));
            s.bent(1, 1., |v| v + vec2(-out, out));
        }
        // Both knobs slide past each other.
        Icon::Sliders => {
            let far = 5. * there_and_back(q);
            for (n, y, x, by) in [(4, 8., 14.5, -far), (5, 16., 9.5, far)] {
                s.stroke(vec2(4., y), vec2(x + by - 3., y), 1.);
                s.stroke(vec2(x + by + 3., y), vec2(20., y), 1.);
                s.bent(n, 1., |v| v + vec2(by, 0.));
            }
        }
        // The voice rises inside.
        Icon::Mic => {
            s.p.icon(center, size, i, color);
            let loud = swell(q * 2.) * (1. - 0.35 * q);
            let level = Rect { min: s.at(9.7, 14.2 - 8.6 * loud), max: s.at(14.3, 14.3) };
            let shape = Rect { min: s.at(9.7, 4.7), max: s.at(14.3, 14.3) };
            let mask = s.p.add_mask(shape, Corner::Capsule, false, Default::default());
            s.p.with_mask(mask, |p| p.fill(level, 0., color.fade((loud * 3.).min(1.))));
        }
        Icon::Ellipsis => {
            for (n, area) in [[0., 0., 8.6, 24.], [8.6, 0., 15.4, 24.], [15.4, 0., 24., 24.]].into_iter().enumerate() {
                s.part(area, vec2(0., -3. * there_and_back(after(q, 0.15 * n as f32, 0.7))), 1., 1.);
            }
        }
        Icon::Library => {
            for (n, book) in [[0., 0., 6.5, 24.], [6.5, 0., 10.9, 24.], [10.9, 0., 24., 24.]].into_iter().enumerate() {
                let up = there_and_back(after(q, 0.14 * n as f32, 0.7));
                s.part([book[0], book[1] - 3., book[2], book[3]], vec2(0., -2.2 * up), 1., 1.);
            }
        }
        _ => s.p.icon(center, size, i, color),
    }
}

/// A metronome that keeps the time of a song with `bpm`. Without one it swings to its end and waits there.
pub fn metronome(ui: &mut Ui, id: Id, center: Vec2, size: f32, color: Color, bpm: Option<f32>) {
    let mut turn: f32 = ui.ctx.try_get(id).unwrap_or(0.);
    let still = ui.ctx.theme.reduce_motion || bpm.is_none() && turn == 0.;
    if still {
        turn = 0.
    } else {
        // Each end of its way is a beat.
        let next = turn + ui.ctx.dt * bpm.unwrap_or(90.) / 60. * TAU * 0.5;
        turn = if next < TAU { next } else if bpm.is_some() { next % TAU } else { 0. };
        ui.ctx.request_repaint()
    }
    ui.ctx.set(id, turn);
    Sheet { p: &mut ui.painter(), icon: Icon::Metronome, center, size, color }.metronome(turn)
}

/// Draws `i` and lets it act when the pointer comes over it and when it is pressed. `click` is how
/// many seconds ago that was.
pub fn alive(ui: &mut Ui, id: Id, over: bool, click: f32, center: Vec2, size: f32, i: Icon, c: Color) {
    // Another icon in the same place comes in as they all do, before it can act.
    if look::swaps(ui.ctx, id, i) {
        return look::swap_icon(ui, id, center, size, i, c);
    }
    let long = length(i);
    let age = touch::since_hover(ui.ctx, id, over).min(click);
    let on = touch::within(ui, age, long);
    draw(&mut ui.painter(), center, size, i, c, if on { age } else { f32::INFINITY })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_glass::{context::Order, headless::Headless};

    /// Every icon that acts, in rows of two.
    fn all() -> Vec<Icon> {
        Icon::ALL.iter().copied().filter(|i| length(*i) > 0.).collect()
    }

    struct Film;
    impl App for Film {
        fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
            let (area, id) = (ctx.screen, Id::new("gestures"));
            let layer = ctx.layer(id, Order::Popover);
            let mut ui = Ui::new(ctx, layer, id, area);
            let mut p = ui.painter();
            p.fill(area, 0., Color::hex(0x16161f));
            for (n, i) in all().into_iter().enumerate() {
                let corner = vec2(24. + 590. * (n % 2) as f32, 26. + 46. * (n / 2) as f32);
                for x in 0..12 {
                    let age = if x == 0 { -1. } else { length(i) * x as f32 / 11.5 };
                    draw(&mut p, corner + vec2(48. * x as f32, 0.), 30., i, WHITE, age);
                }
            }
        }
    }

    /// The first and the last picture of a gesture are the icon itself.
    #[test]
    fn a_gesture_ends_where_it_began() {
        assert!(there_and_back(0.) == 0. && there_and_back(1.) < 1e-4);
        assert!(there_and_back(0.35) > 0.8);
        assert!(anew(0.) == (0., 1.) && (anew(1.).1 - 1.).abs() < 1e-4);
        assert!(rock(0., 2.).abs() + rock(1., 2.).abs() + swell(0.) + swell(1.) < 1e-4);
    }

    /// Draws one icon at rest beside itself just after the start and just before the end.
    struct Ends(Icon);
    impl App for Ends {
        fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
            let (area, id) = (ctx.screen, Id::new("ends"));
            let layer = ctx.layer(id, Order::Popover);
            let mut ui = Ui::new(ctx, layer, id, area);
            let mut p = ui.painter();
            p.fill(area, 0., Color::hex(0));
            for (n, age) in [-1., 0.0005, 0.9995].into_iter().enumerate() {
                draw(&mut p, vec2(24. + 48. * n as f32, 24.), 40., self.0, WHITE, age * length(self.0));
            }
        }
    }

    #[test]
    #[ignore = "needs a graphics card"]
    fn no_icon_jumps_when_its_gesture_starts_or_ends() {
        let mut host = Headless::new(144, 48, 1.).unwrap();
        let mut jumps = Vec::new();
        for i in all() {
            host.step(&mut Ends(i), 0.016, &[]);
            host.step(&mut Ends(i), 0.016, &[]);
            let px = host.pixels();
            let at = |x: usize, y: usize| px[(y * 144 + x) * 4] as i32;
            for (n, end) in [(1, "start"), (2, "end")] {
                let off: i32 = (0..48 * 48).map(|k| (at(k % 48, k / 48) - at(k % 48 + 48 * n, k / 48)).abs()).sum();
                let ink: i32 = (0..48 * 48).map(|k| at(k % 48, k / 48)).sum();
                if off as f32 > 0.09 * ink as f32 {
                    jumps.push(format!("{i:?} {end} {:.0} %", 100. * off as f32 / ink as f32));
                }
            }
        }
        // These come in from nothing on purpose.
        jumps.retain(|j| !["MusicQueue start", "Connect start", "Sort start"].iter().any(|k| j.starts_with(k)));
        assert!(jumps.is_empty(), "{jumps:#?}");
    }

    #[test]
    #[ignore = "draws the gestures of the icons into RUSTIFY_DEMO_DIR"]
    fn gesture_film() {
        let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
        let (w, h) = (2400, 92 * all().len().div_ceil(2) as u32 + 20);
        let mut host = Headless::new(w, h, 2.).unwrap();
        host.step(&mut Film, 0.016, &[]);
        host.step(&mut Film, 0.016, &[]);
        image::RgbaImage::from_raw(w, h, host.pixels()).unwrap().save(dir.join("gestures.png")).unwrap();
    }
}
