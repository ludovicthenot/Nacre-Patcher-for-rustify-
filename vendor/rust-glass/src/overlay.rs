//! Draws an app into a see-through picture without a graphics adapter, for
//! small windows that float above other programs. A window that shows only this
//! picture takes nothing from the GPU, and a frame in which nothing changed
//! costs no drawing at all.

use crate::app::{App, FrameInfo, run_ui};
use crate::context::Context;
use crate::geometry::Vec2;
use crate::input::Event;
use crate::liquid::{self, Backdrop, LIQUID};
use crate::paint::{Cmd, ImageId, MaskInst, ShapeInst};
use crate::raster::{Raster, Texture, along, distance, edge, mask_alpha};
use bytemuck::bytes_of;

/// A part of the picture in pixels: left, top, right and bottom.
pub type Part = [usize; 4];

/// Side of the glyph atlas a floating window starts with. It grows on demand.
const SMALL_ATLAS: u32 = 512;

/// Pixels that are worth more than one thread, how many threads share them, and
/// in how many pieces.
const MANY: usize = 60_000;
const THREADS: usize = 4;
const PIECES: usize = 16;

/// Host of an app whose picture has transparent places.
pub struct Overlay {
    /// The state of the window, for reading what widgets did.
    pub ctx: Context,
    raster: Raster,
    /// What the picture shows now.
    shown: Vec<(ShapeInst, ImageId)>,
    masks: Vec<MaskInst>,
    next: Vec<(ShapeInst, ImageId)>,
    size: (usize, usize),
    /// Blue, green, red and coverage. The colors are multiplied by it.
    pixels: Vec<u8>,
    /// What liquid glass shows behind itself.
    pub backdrop: Backdrop,
    before: f64,
}

impl Default for Overlay {
    fn default() -> Self {
        Self::new()
    }
}

impl Overlay {
    /// Creates a host with an empty picture.
    pub fn new() -> Self {
        Self::with(Context::new())
    }

    /// Creates a host that has the fonts of another window.
    pub fn beside(other: &Context) -> Self {
        Self::with(Context::with_text(other.text.beside()))
    }

    fn with(mut ctx: Context) -> Self {
        ctx.paint.software = true;
        ctx.text.start_small(SMALL_ATLAS);
        Self {
            ctx,
            raster: Raster::default(),
            shown: Vec::new(),
            masks: Vec::new(),
            next: Vec::new(),
            size: (0, 0),
            pixels: Vec::new(),
            backdrop: Backdrop::default(),
            before: 0.,
        }
    }

    /// Runs one frame of `app` in a window of `width` by `height` pixels and
    /// draws what is different from the last one. Returns that part, or `None`
    /// when the picture stays as it is.
    pub fn step(
        &mut self,
        app: &mut dyn App,
        (width, height): (usize, usize),
        ppp: f32,
        time: f64,
        events: &[Event],
    ) -> Option<Part> {
        let size = Vec2 { x: width as f32, y: height as f32 } / ppp;
        run_ui(&mut self.ctx, app, &FrameInfo::default(), size, ppp, time, events);
        let whole = self.size != (width, height) || self.ctx.text.atlas_reset;
        if self.size != (width, height) {
            self.size = (width, height);
            self.pixels.clear();
            self.pixels.resize(width * height * 4, 0);
        }
        self.raster.upload(&mut self.ctx);
        let d = &self.ctx.paint.data;
        self.next.clear();
        for cmd in &d.cmds {
            if let Cmd::Shapes { start, end, image } = *cmd {
                self.next.extend(d.shapes[start as usize..end as usize].iter().map(|s| (*s, image)));
            }
        }
        let moved = self.backdrop.follow((time - self.before).clamp(0., 0.1) as f32);
        self.before = time;
        let part = if whole { Some([0, 0, width, height]) } else { self.changed(&d.masks, moved) };
        std::mem::swap(&mut self.shown, &mut self.next);
        self.masks.clone_from(&d.masks);
        let part = part?;
        for y in part[1]..part[3] {
            self.pixels[(y * width + part[0]) * 4..(y * width + part[2]) * 4].fill(0);
        }
        for (s, _) in self.shown.iter().filter(|(s, _)| s.kind == LIQUID) {
            liquid::prepare(s, &mut self.backdrop);
        }
        let draw = |rows: &mut [u8], part: Part| {
            for (s, image) in &self.shown {
                if s.kind == LIQUID {
                    liquid::paint(rows, width, part, s, &self.backdrop, self.raster.texture(s.kind, *image));
                } else {
                    paint(rows, width, part, s, &self.masks, self.raster.texture(s.kind, *image));
                }
            }
        };
        let mut rows = &mut self.pixels[part[1] * width * 4..part[3] * width * 4];
        let tall = part[3] - part[1];
        if (part[2] - part[0]) * tall < MANY {
            draw(rows, part);
            return Some(part);
        }
        // A picture that changes everywhere is ready sooner in pieces. There are
        // more pieces than threads, and each thread takes the next one that is
        // left: a thread that starts late does not hold up the others.
        let mut pieces = Vec::with_capacity(PIECES);
        let mut top = part[1];
        for n in 1..=PIECES {
            let end = part[1] + tall * n / PIECES;
            let (own, rest) = std::mem::take(&mut rows).split_at_mut((end - top) * width * 4);
            rows = rest;
            pieces.push((own, [part[0], top, part[2], end]));
            top = end;
        }
        let left = std::sync::Mutex::new(pieces);
        let work = || loop {
            let next = left.lock().unwrap().pop();
            let Some((own, piece)) = next else { break };
            draw(own, piece);
        };
        std::thread::scope(|scope| {
            for _ in 1..THREADS {
                scope.spawn(work);
            }
            work();
        });
        Some(part)
    }

    /// The picture, row by row from the top, in blue, green, red and coverage.
    /// The colors are already multiplied by the coverage.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// The part in which the next picture differs from the one that is shown.
    /// `moved` says that the glass has something else behind it.
    fn changed(&self, masks: &[MaskInst], moved: bool) -> Option<Part> {
        // Shapes behind a mask that moved are different too.
        let steady = self.masks.iter().zip(masks).take_while(|(a, b)| bytes_of(*a) == bytes_of(*b)).count() as u32;
        let same = |a: &(ShapeInst, ImageId), b: &(ShapeInst, ImageId)| {
            !(moved && a.0.kind == LIQUID && a.0.color[3].min(a.0.color2[3]) < 0.998) && a.0.mask <= steady && b.0.mask <= steady && (!matches!(a.0.kind, 3 | LIQUID) || a.1 == b.1) && bytes_of(&a.0) == bytes_of(&b.0)
        };
        let (old, new) = (&self.shown[..], &self.next[..]);
        let start = old.iter().zip(new).take_while(|(a, b)| same(a, b)).count();
        let (old, new) = (&old[start..], &new[start..]);
        let end = old.iter().rev().zip(new.iter().rev()).take_while(|(a, b)| same(a, b)).count();
        let (old, new) = (&old[..old.len() - end], &new[..new.len() - end]);
        let mut all: Option<Part> = None;
        let mut add = |s: &ShapeInst| {
            if let Some(e) = extent(s, self.size) {
                all = Some(all.map_or(e, |a| [a[0].min(e[0]), a[1].min(e[1]), a[2].max(e[2]), a[3].max(e[3])]));
            }
        };
        // In between, pairs that stayed equal do not count.
        if old.len() == new.len() {
            for (a, b) in old.iter().zip(new).filter(|(a, b)| !same(a, b)) {
                add(&a.0);
                add(&b.0);
            }
        } else {
            old.iter().chain(new).for_each(|s| add(&s.0));
        }
        all
    }
}

/// The pixels a shape can touch.
fn extent(s: &ShapeInst, (w, h): (usize, usize)) -> Option<Part> {
    let [l, t, r, b] = s.rect;
    let pad = 1. + 2.5 * s.soft + if s.kind == 5 { s.stroke } else { s.stroke * 0.5 };
    let at = |v: f32, max: usize| (v.max(0.) as usize).min(max);
    if s.kind == LIQUID {
        let (side, low) = liquid::room(s);
        return Some([at((l - side).floor(), w), 0, at((r + side).ceil(), w), at((b + low).ceil(), h)]);
    }
    let e = [
        at((l.min(r) - pad).max(s.clip[0]).floor(), w),
        at((t.min(b) - pad).max(s.clip[1]).floor(), h),
        at((l.max(r) + pad).min(s.clip[2]).ceil(), w),
        at((t.max(b) + pad).min(s.clip[3]).ceil(), h),
    ];
    (e[0] < e[2] && e[1] < e[3]).then_some(e)
}

/// Lays a color with coverage `a` over a pixel.
fn over(p: &mut [u8], c: [f32; 3], a: f32) {
    let left = 256 - (a * 256. + 0.5) as u32;
    let own = a * 255.;
    for (k, v) in [c[2] * own, c[1] * own, c[0] * own, own].into_iter().enumerate() {
        p[k] = ((v + 0.5) as u32 + ((p[k] as u32 * left + 128) >> 8)).min(255) as u8;
    }
}

/// A texture read between its pixels, as red, green, blue and coverage.
fn read(t: &Texture, channels: usize, x: f32, y: f32) -> [f32; 4] {
    let (x, y) = ((x - 0.5).clamp(0., (t.w - 1) as f32), (y - 0.5).clamp(0., (t.h - 1) as f32));
    let (x0, y0) = (x as usize, y as usize);
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let (x1, y1) = ((x0 + 1).min(t.w - 1), (y0 + 1).min(t.h - 1));
    let mut out = [0.; 4];
    for (px, py, part) in [
        (x0, y0, (1. - fx) * (1. - fy)),
        (x1, y0, fx * (1. - fy)),
        (x0, y1, (1. - fx) * fy),
        (x1, y1, fx * fy),
    ] {
        if part < 1. / 512. {
            continue;
        }
        let k = (py * t.w + px) * channels;
        if channels == 1 {
            out[3] += part * t.data[k] as f32;
        } else {
            let a = part * t.data[k + 3] as f32;
            for (o, v) in out.iter_mut().zip(&t.data[k..k + 3]) {
                *o += a * *v as f32;
            }
            out[3] += a;
        }
    }
    if channels > 1 && out[3] > 0. {
        for k in 0..3 {
            out[k] /= out[3] * 255.;
        }
    }
    out[3] /= 255.;
    out
}

/// Premultiplied color of a pixel, and how much of the one below it stays.
type Ink = ([u32; 4], u32);
fn ink(c: [f32; 4]) -> Ink {
    let own = c[3] * 255.;
    ([c[2] * own, c[1] * own, c[0] * own, own].map(|v| (v + 0.5) as u32), 256 - (c[3] * 256. + 0.5) as u32)
}
#[inline(always)]
fn lay(p: &mut [u8; 4], (add, left): &Ink) {
    for k in 0..4 {
        p[k] = (add[k] + ((p[k] as u32 * left + 128) >> 8)).min(255) as u8;
    }
}
/// Steps of a table that stands in for a color or a shadow at every pixel.
const STEPS: usize = 512;

/// A shadow is all distance: far out there is nothing of it, and in between a
/// table is as good as the exact curve.
fn shade(dst: &mut [u8], w: usize, top: usize, [x0, y0, x1, y1]: Part, s: &ShapeInst) {
    let width = s.soft * 0.42;
    let (near, far) = (-6. * width, 6. * width);
    let scale = (STEPS - 1) as f32 / (far - near);
    let table: Vec<Ink> = (0..STEPS)
        .map(|i| {
            let d = near + i as f32 / scale;
            ink([s.color[0], s.color[1], s.color[2], s.color[3] / (1. + (d / width).exp())])
        })
        .collect();
    for j in y0..y1 {
        let y = j as f32 + 0.5;
        for (i, p) in dst[((j - top) * w + x0) * 4..((j - top) * w + x1) * 4].as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let d = distance(s.rect, s.radius, (x0 + i) as f32 + 0.5, y);
            if d < far {
                lay(p, &table[((d.max(near) - near) * scale) as usize]);
            }
        }
    }
}

/// A filled shape whose color changes along a line.
fn blend(dst: &mut [u8], w: usize, top: usize, [x0, y0, x1, y1]: Part, s: &ShapeInst) {
    let [l, t, r, b] = s.rect;
    let table: Vec<Ink> = (0..STEPS)
        .map(|i| {
            let mix = i as f32 / (STEPS - 1) as f32;
            ink(std::array::from_fn(|k| s.color[k] + mix * (s.color2[k] - s.color[k])))
        })
        .collect();
    let scale = (STEPS - 1) as f32;
    let step = s.uv[0] / (r - l).max(0.001) * scale;
    for j in y0..y1 {
        let y = j as f32 + 0.5;
        let row = (y - t) / (b - t).max(0.001) * s.uv[1] * scale + 0.5;
        let (from, to) = inside(s, y);
        for (i, p) in dst[((j - top) * w + x0) * 4..((j - top) * w + x1) * 4].as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = (x0 + i) as f32 + 0.5;
            let c = &table[(row + (x - l) * step).clamp(0., scale) as usize];
            if x >= from && x <= to {
                lay(p, c);
                continue;
            }
            let a = edge(distance(s.rect, s.radius, x, y));
            if a > 0. {
                let part = (a * 256.) as u32;
                let add = c.0.map(|v| (v * part + 128) >> 8);
                lay(p, &(add, 256 - (((256 - c.1) * part + 128) >> 8)));
            }
        }
    }
}

/// Whether a mask leaves everything in `part` as it is.
fn untouched(mut id: u32, masks: &[MaskInst], part: Part) -> bool {
    while id != 0 {
        let m = &masks[id as usize - 1];
        let inset = |n: usize| m.feather[n].max(m.radius[n % 2]).max(0.5);
        let within = part[0] as f32 >= m.rect[0] + inset(0)
            && part[1] as f32 >= m.rect[1] + inset(1)
            && part[2] as f32 <= m.rect[2] - inset(2)
            && part[3] as f32 <= m.rect[3] - inset(3);
        if m.invert > 0.5 || !within {
            return false;
        }
        id = m.parent;
    }
    true
}

/// The columns of a row that lie wholly inside a filled shape.
fn inside(s: &ShapeInst, y: f32) -> (f32, f32) {
    let [l, t, r, b] = s.rect;
    if y <= t + 0.5 || y >= b - 0.5 {
        return (1., 0.);
    }
    let corner = y < t + s.radius[1] || y > b - s.radius[1];
    let side = if corner { s.radius[0].max(0.5) } else { 0.5 };
    (l + side, r - side)
}

/// Draws a shape into `part`, whose first row is the start of `dst`.
fn paint(dst: &mut [u8], w: usize, part: Part, s: &ShapeInst, masks: &[MaskInst], texture: Option<&Texture>) {
    let Some(e) = extent(s, (part[2], part[3])) else { return };
    let (x0, y0, x1, y1) = (e[0].max(part[0]), e[1].max(part[1]), e[2], e[3]);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let top = part[1];
    let free = ShapeInst { mask: 0, ..*s };
    let s = if untouched(s.mask, masks, [x0, y0, x1, y1]) { &free } else { s };
    let [l, t, r, b] = s.rect;
    let (dx, dy) = (r - l, b - t);
    let (iw, ih) = (1. / dx.max(0.001), 1. / dy.max(0.001));
    let blended = s.color != s.color2;
    let solid = [s.color[0], s.color[1], s.color[2]];
    let plain = s.kind == 0 && s.stroke <= 0. && s.soft <= 0.;
    let large = (x1 - x0) * (y1 - y0) > 2 * STEPS;
    if large && s.kind == 0 && s.mask == 0 && s.stroke <= 0. {
        if s.soft > 0. && !blended {
            return shade(dst, w, part[1], [x0, y0, x1, y1], s);
        }
        if s.soft <= 0. && blended && s.uv[0] != 0. {
            return blend(dst, w, part[1], [x0, y0, x1, y1], s);
        }
    }
    for j in y0..y1 {
        let y = j as f32 + 0.5;
        let v = (y - t) * ih;
        let row = &mut dst[((j - top) * w + x0) * 4..((j - top) * w + x1) * 4];
        let inside = if plain { inside(s, y) } else { (1., 0.) };
        if plain && s.mask == 0 && (!blended || s.uv[0] == 0.) {
            // One color for the whole row.
            let mix = if blended { (v * s.uv[1]).clamp(0., 1.) } else { 0. };
            let c: [f32; 4] = std::array::from_fn(|k| s.color[k] + mix * (s.color2[k] - s.color[k]));
            if c[3] <= 0. {
                continue;
            }
            let whole = ink(c);
            for (i, p) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let x = (x0 + i) as f32 + 0.5;
                if x >= inside.0 && x <= inside.1 {
                    lay(p, &whole);
                } else {
                    let a = edge(distance(s.rect, s.radius, x, y));
                    if a > 0. {
                        over(p, [c[0], c[1], c[2]], c[3] * a);
                    }
                }
            }
            continue;
        }
        let glyph_mix = if s.kind == 1 && s.radius[1] > 0. {
            let f = (0.5 + (s.radius[0] - y) / (2. * s.radius[1])).clamp(0., 1.);
            f * f * (3. - 2. * f)
        } else {
            0.
        };
        // An outline is empty in the middle.
        let hollow = if s.kind == 0 && s.stroke > 0. {
            let (far, rim) = (s.stroke * 0.5 + 1., s.radius[1].max(1.) + s.stroke);
            if y > t + rim && y < b - rim { (l + far, r - far) } else { (l + s.radius[0], r - s.radius[0]) }
        } else {
            (1., 0.)
        };
        let level = hollow.0 < hollow.1 && y > t + s.stroke * 0.5 + 1. && y < b - s.stroke * 0.5 - 1.;
        for (i, p) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = (x0 + i) as f32 + 0.5;
            if level && x > hollow.0 && x < hollow.1 {
                continue;
            }
            let u = (x - l) * iw;
            let mut a = 1.;
            let mut c = solid;
            let mut mix = glyph_mix;
            match s.kind {
                1..=3 => {
                    let Some(tex) = texture.filter(|t| t.w > 0 && t.h > 0) else { continue };
                    // The edge of a picture between two pixels is soft.
                    a = edge((l - x).max(x - r).max(t - y).max(y - b));
                    if a <= 0. {
                        continue;
                    }
                    let tx = (s.uv[0] + u * (s.uv[2] - s.uv[0])) * tex.w as f32;
                    let ty = (s.uv[1] + v * (s.uv[3] - s.uv[1])) * tex.h as f32;
                    let q = read(tex, if s.kind == 1 { 1 } else { 4 }, tx, ty);
                    if s.kind == 1 {
                        // The empty rim of a glyph already fades it out.
                        a = q[3];
                    } else {
                        a *= q[3];
                        c = std::array::from_fn(|k| q[k] * s.color[k]);
                        if s.kind == 3 && s.radius != [0.; 2] {
                            a *= edge(distance(s.rect, s.radius, x, y));
                        }
                    }
                }
                4 => {
                    let (q, z) = (x - l - dx * 0.5, y - t - dy * 0.5);
                    let rr = dx.min(dy) * 0.5 - s.stroke;
                    let far = (q * q + z * z).sqrt();
                    if far > rr + s.stroke + 1. {
                        continue;
                    }
                    let angle = (z.atan2(q) - s.radius[0]).rem_euclid(std::f32::consts::TAU);
                    let end = s.radius[1];
                    let d = if angle <= end {
                        mix = angle / end.max(0.0001);
                        (far - rr).abs()
                    } else {
                        mix = if angle - end < std::f32::consts::TAU - angle { 1. } else { 0. };
                        let (sin, cos) = (s.radius[0] + mix * end).sin_cos();
                        ((q - cos * rr).powi(2) + (z - sin * rr).powi(2)).sqrt()
                    };
                    a = edge(d - s.stroke);
                }
                5 => {
                    (a, mix) = along(s, x, y);
                }
                0 => {
                    if !(plain && x >= inside.0 && x <= inside.1) {
                        let d = distance(s.rect, s.radius, x, y);
                        a = if s.stroke > 0. {
                            edge((d.abs()) - s.stroke * 0.5)
                        } else if s.soft > 0. {
                            1. / (1. + (d / (s.soft * 0.42)).exp())
                        } else {
                            edge(d)
                        };
                    }
                    mix = (u * s.uv[0] + v * s.uv[1]).clamp(0., 1.);
                }
                _ => continue,
            }
            if a <= 0. {
                continue;
            }
            if mix > 0. && blended {
                let m: [f32; 4] = std::array::from_fn(|k| s.color[k] + mix * (s.color2[k] - s.color[k]));
                c = [m[0], m[1], m[2]];
                a *= m[3];
            } else {
                a *= s.color[3];
            }
            if s.mask != 0 && a > 0. {
                a *= mask_alpha(s.mask, masks, x, y);
            }
            if a > 0.0015 {
                over(p, c, a.min(1.));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::*;

    struct Dots(Vec<(f32, f32)>);
    impl App for Dots {
        fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
            for (x, a) in &self.0 {
                ctx.background().fill(rect(*x, 10., 10., 10.), 0., Color::WHITE.fade(*a));
            }
        }
    }

    #[test]
    fn empty_places_stay_see_through() {
        let mut host = Overlay::new();
        let mut app = Dots(vec![(10., 1.), (40., 0.5)]);
        assert_eq!(host.step(&mut app, (80, 30), 1., 0., &[]), Some([0, 0, 80, 30]));
        let at = |h: &Overlay, x: usize| h.pixels()[(15 * 80 + x) * 4 + 3];
        assert_eq!((at(&host, 5), at(&host, 15), at(&host, 30)), (0, 255, 0));
        assert!((at(&host, 45) as i32 - 128).abs() <= 1);
        // The colors are multiplied by the coverage.
        assert!((host.pixels()[(15 * 80 + 45) * 4] as i32 - 128).abs() <= 1);
    }

    /// A path of many pieces is as even as a single line.
    #[test]
    fn a_translucent_path_has_no_darker_joints() {
        struct Path;
        impl App for Path {
            fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
                let knot = |i: usize| crate::Knot::new(vec2(5. + 2.5 * i as f32, 10.), 6., Color::WHITE.fade(0.5));
                let knots: Vec<_> = (0..28).map(knot).collect();
                ctx.background().path(&knots);
            }
        }
        let mut host = Overlay::new();
        host.step(&mut Path, (80, 20), 1., 0., &[]);
        let row: Vec<u8> = (8..70).map(|x| host.pixels()[(9 * 80 + x) * 4 + 3]).collect();
        assert!(row.iter().all(|a| a.abs_diff(128) <= 1), "{row:?}");
    }

    #[test]
    fn only_what_changed_is_drawn() {
        let mut host = Overlay::new();
        let mut app = Dots(vec![(10., 1.), (40., 1.)]);
        host.step(&mut app, (80, 30), 1., 0., &[]);
        assert_eq!(host.step(&mut app, (80, 30), 1., 0.1, &[]), None);
        app.0[1].0 = 45.;
        let part = host.step(&mut app, (80, 30), 1., 0.2, &[]).unwrap();
        assert!(part[0] >= 38 && part[2] <= 57, "{part:?}");
        // The same picture as if it had been drawn at once.
        let mut fresh = Overlay::new();
        fresh.step(&mut app, (80, 30), 1., 0., &[]);
        assert_eq!(host.pixels(), fresh.pixels());
    }
}
