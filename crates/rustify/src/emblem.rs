//! The shell of Nacre Patcher: one drawing in eleven parts, and how they move.
use super::*;
use look::smooth;

pub const DRAWING: &[u8] = include_bytes!("../assets/nacre.svg");
/// What the ribs turn around: the eye of the spiral, as a part of the drawing.
const HINGE: Vec2 = vec2(0.500, 0.672);
const RIBS: usize = 8;
/// The order they are painted in. While the shell is closed the ribs lie on
/// top of each other, with the middle ones in front.
const PARTS: [&str; 11] = [
    "foot-1", "foot-2", "rib-1", "rib-8", "rib-2", "rib-7", "rib-3", "rib-6", "rib-4", "rib-5", "spiral",
];
/// Seconds until the last part has arrived.
const OPENING: f32 = 1.5;

/// A part of the drawing cut out, and where it belongs in the whole.
struct Cut {
    place: Rect,
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

/// Below this width in pixels the gaps between the ribs would be too thin.
const SMALL: u32 = 90;

/// Makes a picture `k` times smaller, with an edge that moved in by `inset` of
/// the large pixels.
fn slimmed(map: &resvg::tiny_skia::Pixmap, k: u32, inset: f32) -> Option<resvg::tiny_skia::Pixmap> {
    let (large, small) = (map.width() as i32, map.width() / k);
    let reach = inset.ceil() as i32;
    let near: Vec<(i32, i32)> = (-reach..=reach)
        .flat_map(|y| (-reach..=reach).map(move |x| (x, y)))
        .filter(|(x, y)| ((x * x + y * y) as f32).sqrt() <= inset)
        .collect();
    let alpha = |x: i32, y: i32| {
        let inside = (0..large).contains(&x) && (0..large).contains(&y);
        if inside { map.pixels()[(y * large + x) as usize].alpha() } else { 0 }
    };
    let mut out = resvg::tiny_skia::Pixmap::new(small, small)?;
    for (i, pixel) in out.data_mut().chunks_exact_mut(4).enumerate() {
        let (left, top) = ((i as u32 % small * k) as i32, (i as u32 / small * k) as i32);
        let mut sum = [0u32; 4];
        for (x, y) in (top..top + k as i32).flat_map(|y| (left..left + k as i32).map(move |x| (x, y))) {
            if alpha(x, y) > 0 && near.iter().all(|n| alpha(x + n.0, y + n.1) > 127) {
                let c = map.pixels()[(y * large + x) as usize];
                for (s, v) in sum.iter_mut().zip([c.red(), c.green(), c.blue(), c.alpha()]) {
                    *s += v as u32;
                }
            }
        }
        for (v, s) in pixel.iter_mut().zip(sum) {
            *v = (s / (k * k)) as u8;
        }
    }
    Some(out)
}

/// Draws all parts for a shell that is `size` pixels wide.
fn cut(size: u32) -> Option<Vec<Cut>> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data(DRAWING, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let fine = if size < SMALL { 8 } else { 1 };
    let scale = (size * fine) as f32 / tree.size().width();
    let part = |name: &str| {
        let node = tree.node_by_id(name)?;
        let b = node.abs_layer_bounding_box()?;
        let mut map = tiny_skia::Pixmap::new(size * fine, size * fine)?;
        // It would start in the corner otherwise.
        let at = tiny_skia::Transform::from_scale(scale, scale).pre_translate(b.x(), b.y());
        resvg::render_node(node, at, &mut map.as_mut())?;
        if fine > 1 {
            map = slimmed(&map, fine, 0.26 * fine as f32)?;
        }
        let seen = map.pixels().iter().enumerate().filter(|p| p.1.alpha() > 0);
        let [x0, y0, x1, y1] = seen.fold([size, size, 0, 0], |b, (i, _)| {
            let (x, y) = (i as u32 % size, i as u32 / size);
            [b[0].min(x), b[1].min(y), b[2].max(x + 1), b[3].max(y + 1)]
        });
        // Clear pixels all around keep the edge soft when it turns.
        let (x0, y0) = (x0.saturating_sub(2), y0.saturating_sub(2));
        let (x1, y1) = ((x1 + 2).min(size), (y1 + 2).min(size));
        if x0 >= x1 || y0 >= y1 {
            return None;
        }
        let mut rgba = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
        for y in y0..y1 {
            for x in x0..x1 {
                let c = map.pixels()[(y * size + x) as usize].demultiply();
                rgba.extend([c.red(), c.green(), c.blue(), c.alpha()]);
            }
        }
        let (width, height) = (x1 - x0, y1 - y0);
        cursor::bleed(&mut rgba, width as usize, height as usize);
        let whole = size as f32;
        let place = Rect { min: vec2(x0 as f32, y0 as f32) / whole, max: vec2(x1 as f32, y1 as f32) / whole };
        Some(Cut { place, width, height, rgba })
    };
    PARTS.iter().map(|name| part(name)).collect()
}

/// The parts as pictures, sharp for one size.
#[derive(Default)]
pub struct Emblem {
    size: u32,
    parts: Vec<(ImageId, Rect)>,
    task: Option<std::sync::mpsc::Receiver<Option<Vec<Cut>>>>,
    /// Since when it can be shown.
    since: f64,
    #[cfg(test)]
    pub middle: Vec2,
}
impl Emblem {
    /// Gets the pictures ready in the background. True once they are there.
    fn ready(&mut self, ctx: &mut Context, size: u32) -> bool {
        if self.size != size {
            self.size = size;
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(cut(size));
            });
            self.task = Some(rx);
        }
        if let Some(task) = &self.task {
            // A film must not depend on how fast the thread is.
            let answer = if cfg!(test) { task.recv().ok() } else { task.try_recv().ok() };
            match answer {
                Some(cuts) => {
                    for (image, _) in self.parts.drain(..) {
                        ctx.remove_image(image);
                    }
                    for c in cuts.into_iter().flatten() {
                        self.parts.push((ctx.add_image(c.width, c.height, c.rgba), c.place));
                    }
                    self.task = None;
                    self.since = ctx.time;
                }
                None => ctx.request_repaint(),
            }
        }
        self.parts.len() == PARTS.len()
    }

    /// Paints the shell around `c`. `pose` tells how each part stands.
    fn draw(&self, p: &mut rust_glass::Painter, c: Vec2, size: f32, tint: Color, pose: impl Fn(usize, Vec2) -> Pose) {
        let hinge = c + (HINGE - vec2(0.5, 0.5)) * size;
        for (n, (image, place)) in self.parts.iter().enumerate() {
            let away = (place.center() - HINGE) * size;
            let Pose { angle, scale, push, light, alpha } = pose(n, away.normalized());
            if alpha < 0.004 {
                continue;
            }
            let (sin, cos) = angle.sin_cos();
            let at = hinge + vec2(away.x * cos - away.y * sin, away.x * sin + away.y * cos) * scale + push;
            let b = Rect::from_center_size(at, place.size() * size * scale);
            p.image_rolled(b, *image, Color::rgb(tint.r * light, tint.g * light, tint.b * light).fade(tint.a * alpha), angle);
        }
    }

    /// The small one in the side menu. A wave goes through its ribs on the way
    /// of `sweep` from 0 to 1, and `tint` dims it.
    pub fn mark(&mut self, ui: &mut Ui, c: Vec2, size: f32, sweep: f32, tint: Color) {
        let sharp = (24. * ui.ctx.pixels_per_point).round().clamp(16., 256.) as u32;
        if !self.ready(ui.ctx, sharp) {
            return;
        }
        let mut p = ui.painter();
        self.draw(&mut p, c, size, tint, |n, way| {
            let Some(rib) = rib(n) else {
                return Pose { angle: if n + 1 == PARTS.len() { -0.10 * wave(sweep, 0.5) } else { 0. }, ..Pose::default() };
            };
            let lift = wave(sweep, 0.2 + 0.6 * rib as f32 / (RIBS as f32 - 1.));
            Pose { push: way * size * 0.085 * lift, ..Pose::default() }
        });
    }

    /// The one on the card after an update, which opens once and then moves with the music.
    pub fn wish(&mut self, ui: &mut Ui, c: Vec2, size: f32, age: f32, music: Option<&meter::Meter>) {
        // For one size, though it grows a little below the pointer.
        let sharp = (68. * ui.ctx.pixels_per_point).round().clamp(16., 512.) as u32;
        if self.ready(ui.ctx, sharp) {
            let age = age.min(OPENING);
            let settled = smooth((age - 1.) / 0.5);
            self.draw(&mut ui.painter(), c, size, Color::white(1.), |n, way| {
                let mut pose = opening(n, way, size, age);
                if let Some(m) = music {
                    let loud = rib(n).map_or(0., |k| m.part(k, RIBS)) * settled;
                    pose.push = pose.push + way * size * 0.075 * loud;
                    if n + 1 == PARTS.len() {
                        pose.scale *= 1. + 0.045 * m.kick() * settled
                    }
                }
                pose
            })
        }
    }
    /// Gives its pictures back.
    pub fn clear(&mut self, ctx: &mut Context) {
        for (image, _) in std::mem::take(self).parts {
            ctx.remove_image(image)
        }
    }

    /// Lies still, for a small one.
    pub fn still(&self, p: &mut rust_glass::Painter, c: Vec2, size: f32) {
        self.draw(p, c, size, Color::white(1.), |_, _| Pose::default());
    }
}

/// How a part stands: turned around the hinge, pushed away, lit.
#[derive(Clone, Copy)]
struct Pose {
    angle: f32,
    scale: f32,
    push: Vec2,
    light: f32,
    alpha: f32,
}
impl Default for Pose {
    fn default() -> Self {
        Self { angle: 0., scale: 1., push: Vec2::ZERO, light: 1., alpha: 1. }
    }
}

/// A bump that passes `at` while `sweep` goes from 0 to 1.
fn wave(sweep: f32, at: f32) -> f32 {
    (-((sweep - at) / 0.16).powi(2)).exp() * smooth(sweep * 8.) * smooth((1. - sweep) * 8.)
}

/// The number of a rib from left to right.
fn rib(part: usize) -> Option<usize> {
    PARTS[part].strip_prefix("rib-")?.parse::<usize>().ok().map(|n| n - 1)
}

/// The way from the closed shell to the open one, `age` seconds after its
/// start. `way` points from the hinge to the part.
fn opening(part: usize, way: Vec2, size: f32, age: f32) -> Pose {
    let come = |from: f32, long: f32| look::ease_out((age - from) / long);
    match rib(part) {
        Some(n) => {
            // They start upright behind each other and fan out from the
            // middle, the outer ones last.
            let outer = (n as f32 - (RIBS as f32 - 1.) * 0.5).abs();
            let t = come(0.16 + 0.045 * outer, 0.95);
            let upright = -way.x.atan2(-way.y);
            // A light runs along with them.
            let shine = (-((age - 0.55 - 0.09 * n as f32) / 0.16).powi(2)).exp();
            Pose {
                angle: upright * (1. - t),
                scale: 0.45 + 0.55 * t,
                light: 0.90 + 0.10 * t + 0.07 * shine,
                alpha: smooth((age - 0.16 - 0.045 * outer) / 0.22),
                ..Pose::default()
            }
        }
        None if part == PARTS.len() - 1 => {
            let t = come(0., 1.05);
            Pose { angle: -1.9 * (1. - t), scale: 0.30 + 0.70 * t, alpha: smooth(age / 0.18), ..Pose::default() }
        }
        None => {
            let t = come(0.72, 0.6);
            Pose { push: vec2(-way.x * 0.10, -0.13) * size * (1. - t), alpha: smooth((age - 0.72) / 0.25), ..Pose::default() }
        }
    }
}

impl Desk {
    /// The living shell. It opens when the page comes up, plays with the music
    /// and lifts its ribs to the pointer. A click opens it once more.
    pub fn emblem(&mut self, ui: &mut Ui, c: Vec2, size: f32) {
        let sharp = (size * 1.08 * ui.ctx.pixels_per_point).round().clamp(16., 1024.) as u32;
        let entered = look::entrance(ui.ctx, "emblem");
        if !self.v.emblem.ready(ui.ctx, sharp) {
            return;
        }
        #[cfg(test)]
        {
            self.v.emblem.middle = c;
        }
        let still = self.extra.reduce || ui.ctx.theme.reduce_motion;
        let area = Rect::from_center_size(c, vec2(size, size));
        let (r, over) = hit(ui, "emblem", area, tr("Play the shell again"));
        let down = press(ui, &r);
        let again = look::since_click(ui.ctx, &r);
        let age = if still { OPENING } else { entered.min(again).min((ui.ctx.time - self.v.emblem.since) as f32) };
        if age < OPENING {
            ui.ctx.request_repaint();
        }
        let pointer = ui.ctx.input.pointer.filter(|p| !still && area.contains(*p));
        let hinge = c + (HINGE - vec2(0.5, 0.5)) * size;
        let meter = &self.v.beat.meter;
        let kick = if still { 0. } else { meter.kick() };
        let sound: [f32; RIBS] = std::array::from_fn(|n| if still { 0. } else { meter.part(n, RIBS) });
        let mut lifts = [0.; PARTS.len()];
        for (n, lift) in lifts.iter_mut().enumerate() {
            let Some((_, place)) = self.v.emblem.parts.get(n) else { continue };
            let way = (place.center() - HINGE).normalized();
            // The closer the pointer is to the line of a rib, the further out.
            let near = pointer.map_or(0., |p| {
                let to = p - hinge;
                let apart = to.normalized().dot(way).clamp(-1., 1.).acos();
                (-(apart / 0.36).powi(2)).exp() * smooth(to.length() / (size * 0.16))
            });
            let near = if rib(n).is_some() { near } else { 0. };
            *lift = ui.ctx.animate(r.id.with(("lift", n)), near, Tuning::new(0.32, 0.82));
        }
        let settled = smooth((age - 1.) / 0.5);
        let mut p = ui.painter();
        // A breath of colour behind it, which swells with the kick.
        let glow = |p: &mut rust_glass::Painter, hue: Color, off: Vec2, alpha: f32| {
            let b = Rect::from_center_size(c + off * size, vec2(size, size) * (0.52 + 0.06 * kick));
            p.shadow(b, Corner::Capsule, size * 0.20, hue.fade(alpha * smooth(age / 0.8)));
        };
        let strong = 0.16 + 0.10 * kick + 0.06 * over;
        glow(&mut p, meter::ROSE, vec2(-0.15, 0.03), strong);
        glow(&mut p, meter::SKY, vec2(0.15, 0.03), strong);
        glow(&mut p, meter::MINT, vec2(0., -0.12), strong * 0.8);
        self.v.emblem.draw(&mut p, c, size * (1. - 0.035 * down), Color::white(1.), |n, way| {
            let mut pose = opening(n, way, size, age);
            let loud = rib(n).map_or(0., |k| sound[k]) * settled;
            pose.push = pose.push + way * size * (0.045 * lifts[n] + 0.040 * loud);
            pose.light += 0.05 * lifts[n] + 0.07 * loud - 0.06 * settled * f32::from(self.v.beat.life > 0.5);
            if n == PARTS.len() - 1 {
                pose.scale *= 1. + 0.030 * kick * settled;
            }
            pose
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drawing_has_all_its_parts_in_place() {
        let cuts = cut(200).expect("all parts are there");
        assert_eq!(cuts.len(), PARTS.len());
        let middle = |name: &str| cuts[PARTS.iter().position(|p| *p == name).unwrap()].place.center();
        for n in 1..RIBS {
            let (a, b) = (middle(&format!("rib-{n}")) - HINGE, middle(&format!("rib-{}", n + 1)) - HINGE);
            assert!(a.x.atan2(-a.y) < b.x.atan2(-b.y), "rib {n} is left of the next one");
        }
        for c in &cuts {
            assert_eq!(c.rgba.len(), (c.width * c.height * 4) as usize);
            let solid = c.rgba.chunks_exact(4).filter(|p| p[3] == 255).count();
            assert!(solid > 100 && c.place.min.x >= 0. && c.place.max.y <= 1.);
        }
    }

    #[test]
    fn it_ends_as_it_was_drawn() {
        for n in 0..PARTS.len() {
            let pose = opening(n, vec2(0.6, -0.8), 100., OPENING);
            assert!(pose.angle.abs() < 1e-3 && (pose.scale - 1.).abs() < 1e-3);
            assert!(pose.push.length() < 0.01 && pose.alpha == 1., "{}", PARTS[n]);
            assert!(opening(n, vec2(0.6, -0.8), 100., 0.).alpha == 0.);
        }
    }
}
