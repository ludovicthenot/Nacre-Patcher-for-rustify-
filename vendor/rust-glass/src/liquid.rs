//! Liquid glass without a graphics adapter: one body that hangs from the upper
//! edge of a small window and bends what is behind it. It uses the optics of
//! [`Material::REGULAR`], so it looks like the glass the GPU draws.

use crate::color::Color;
use crate::geometry::{Rect, Vec2};
use crate::material::Material;
use crate::paint::{ImageId, ShapeInst};
use crate::raster::Texture;

/// Number of this shape among the kinds of [`ShapeInst`].
pub(crate) const LIQUID: u32 = 6;
/// Softness of its shadow, in points.
const SHADOW: f32 = 13.;

/// How the body looks. Lengths are in points.
#[derive(Clone, Copy, Debug)]
pub struct Liquid {
    /// The body without its flared ends. Its top is the edge it hangs from.
    pub rect: Rect,
    /// How far the body flows along the edge at each side, and how far below
    /// the edge that begins.
    pub flare: Vec2,
    /// Radius of the lower corners.
    pub corner: f32,
    /// How far the middle of the lower side hangs down, or up if negative.
    pub sag: f32,
    /// Opacity of the shadow.
    pub shadow: f32,
    /// Colors of the left and right end. Their alpha says how much they cover
    /// what is behind.
    pub tint: [Color; 2],
    /// Brightness of the glass where white is behind it, from 0 to 1.
    pub clear: f32,
    /// A picture on the body. It is as wide as the window, in whole pixels.
    pub picture: Option<ImageId>,
    /// How far down in the picture the body begins.
    pub scroll: f32,
    /// Width of a line along the edge, and its color.
    pub outline: (f32, Color),
}

impl Liquid {
    pub(crate) fn write(&self, s: &mut ShapeInst, ppp: f32) {
        s.kind = LIQUID;
        let scroll = if self.picture.is_some() { (self.scroll * ppp).round().max(0.) } else { -1. };
        s.uv = [self.flare.x * ppp, self.flare.y * ppp, self.sag * ppp, scroll];
        // A color of 24 bits fits into this number exactly.
        (s.power, s.turn) = (self.outline.0.max(0.) * ppp, (self.outline.1.to_hex() & 0xff_ffff) as f32);
        s.radius = [self.corner * ppp, self.clear];
        s.stroke = ppp;
        s.soft = self.shadow;
        let tone = |c: Color| [c.r, c.g, c.b, c.a.max(0.002)];
        (s.color, s.color2) = (tone(self.tint[0]), tone(self.tint[1]));
    }
}

/// Room the shape needs around its rectangle: at the sides and below.
pub(crate) fn room(s: &ShapeInst) -> (f32, f32) {
    let shadow = if s.soft > 0. { 2.5 * SHADOW * s.stroke } else { 0. };
    (s.uv[0].max(shadow) + 1., s.uv[2].max(0.) + shadow + 1.)
}

/// What is behind the window, small and blurred.
#[derive(Default)]
pub struct Backdrop {
    size: (usize, usize),
    step: f32,
    /// What was seen last, and what is shown on the way there.
    goal: Vec<[f32; 3]>,
    now: Vec<[f32; 3]>,
    /// What is shown, as it looks through the glass.
    toned: Vec<[f32; 3]>,
    toned_for: Option<([f32; 10], usize)>,
    moving: bool,
    /// The first view has not been drawn yet.
    fresh: bool,
}

impl Backdrop {
    /// Pixels that become one cell, at `ppp` pixels per point.
    pub fn step_for(ppp: f32) -> usize {
        (2. * ppp).round().max(2.) as usize
    }
    /// Whether anything was seen yet.
    pub fn is_empty(&self) -> bool {
        self.now.is_empty()
    }
    /// Forgets everything. The glass is drawn once more, without it.
    pub fn clear(&mut self) {
        *self = Self { fresh: !self.is_empty(), ..Self::default() };
    }

    /// Takes in a new view. `cells` are red, green and blue from 0 to 1 for
    /// `part` (left, top, width and height in cells) of a view of `size`
    /// cells with `step` pixels each. `hole` hides the window itself, in the
    /// same order; the colors around it run into it.
    pub fn see(&mut self, size: (usize, usize), step: usize, part: [usize; 4], cells: &[[f32; 3]], hole: Option<[usize; 4]>) {
        let first = self.size != size || self.step != step as f32;
        if first {
            *self = Self { size, step: step as f32, goal: vec![[0.; 3]; size.0 * size.1], ..Default::default() };
        }
        let [x0, y0, w, h] = part;
        for y in 0..h.min(size.1.saturating_sub(y0)) {
            let n = w.min(size.0.saturating_sub(x0));
            let to = (y0 + y) * size.0 + x0;
            self.goal[to..to + n].copy_from_slice(&cells[y * w..y * w + n]);
        }
        if let Some(hole) = hole {
            fill(&mut self.goal, size, part, hole);
        }
        blur(&mut self.goal, size, part);
        if first {
            // Unseen places start with the color of the seen ones.
            let inside = |i: usize| (x0..x0 + w).contains(&(i % size.0)) && (y0..y0 + h).contains(&(i / size.0));
            for i in 0..self.goal.len() {
                if !inside(i) {
                    let (x, y) = ((i % size.0).clamp(x0, x0 + w - 1), (i / size.0).clamp(y0, y0 + h - 1));
                    self.goal[i] = self.goal[y.min(size.1 - 1) * size.0 + x.min(size.0 - 1)];
                }
            }
            self.now = self.goal.clone();
            self.toned_for = None;
        }
        self.moving = !first;
        self.fresh |= first;
    }

    /// Moves what is shown towards what was seen. Returns `true` when the
    /// glass looks different now.
    pub fn follow(&mut self, dt: f32) -> bool {
        let fresh = std::mem::take(&mut self.fresh);
        if !self.moving {
            return fresh;
        }
        let k = 1. - (-dt / 0.055).exp();
        let mut most = 0f32;
        for (a, b) in self.now.iter_mut().zip(&self.goal) {
            for k3 in 0..3 {
                let d = b[k3] - a[k3];
                most = most.max(d.abs());
                a[k3] += d * k;
            }
        }
        if most < 1.5 / 255. {
            self.now.copy_from_slice(&self.goal);
            self.moving = false;
        }
        self.toned_for = None;
        most > 0. || fresh
    }
    /// Whether [`Self::follow`] still has something to do.
    pub fn moving(&self) -> bool {
        self.moving
    }

    /// Colors the first `rows` rows for the glass `s`.
    fn tone(&mut self, s: &ShapeInst, rows: usize) {
        let rows = rows.min(self.size.1);
        let mut key = [0.; 10];
        key[..4].copy_from_slice(&s.color);
        key[4..8].copy_from_slice(&s.color2);
        key[8] = s.radius[1];
        // A body that grows only needs the rows that are new.
        let done = self.toned_for.filter(|(k, _)| *k == key).map_or(0, |(_, n)| n);
        if done >= rows {
            return;
        }
        self.toned.resize(self.now.len(), [0.; 3]);
        let m = Material::REGULAR;
        let (lo, hi) = (m.dark_range.0, s.radius[1]);
        for y in done..rows {
            for x in 0..self.size.0 {
                let u = x as f32 / self.size.0 as f32;
                let i = y * self.size.0 + x;
                let c = self.now[i];
                let l = luma(c);
                let tint: [f32; 4] = std::array::from_fn(|k| s.color[k] + u * (s.color2[k] - s.color[k]));
                self.toned[i] = std::array::from_fn(|k| {
                    let v = lo + (l + (c[k] - l) * m.saturation).max(0.) * (hi - lo);
                    // Colored glass follows the brightness behind it a little.
                    let t = tint[k] * (0.86 + 0.26 * l) + 0.05 * l;
                    v + (t - v) * tint[3]
                });
            }
        }
        self.toned_for = Some((key, rows));
    }

    #[inline]
    fn at(&self, x: f32, y: f32) -> [f32; 3] {
        let (w, h) = self.size;
        let (x, y) = ((x / self.step - 0.5).clamp(0., (w - 1) as f32), (y / self.step - 0.5).clamp(0., (h - 1) as f32));
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = (x - i as f32, y - j as f32);
        let (i1, j1) = ((i + 1).min(w - 1) - i, if j + 1 < h { w } else { 0 });
        let n = j * w + i;
        let (a, b, c, d) = (self.toned[n], self.toned[n + i1], self.toned[n + j1], self.toned[n + j1 + i1]);
        std::array::from_fn(|k| {
            let (p, q) = (a[k] + (b[k] - a[k]) * fx, c[k] + (d[k] - c[k]) * fx);
            p + (q - p) * fy
        })
    }
}

fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// Rows or columns next to the hole that make up the color of its edge.
const EDGE: usize = 6;

/// The colors along an edge, added up, so any stretch of it is averaged at once.
struct Edge(Vec<[f32; 3]>);
impl Edge {
    /// `at` tells the color at a place along the edge and that far away from it.
    fn new(len: usize, deep: usize, at: impl Fn(usize, usize) -> [f32; 3]) -> Self {
        let deep = deep.min(EDGE);
        let mut sums = Vec::with_capacity(len + 1);
        let mut sum = [0f32; 3];
        sums.push(sum);
        for i in 0..len {
            for j in 0..deep {
                let c = at(i, j);
                for k in 0..3 {
                    sum[k] += c[k] / deep as f32;
                }
            }
            sums.push(sum);
        }
        Self(sums)
    }
    /// What arrives from place `i` that far inside. The farther, the wider the
    /// part of the edge it comes from, the way light spreads.
    fn from(&self, i: usize, far: usize) -> [f32; 3] {
        let wide = far + 1;
        let (a, b) = (i.saturating_sub(wide), (i + wide + 1).min(self.0.len() - 1));
        std::array::from_fn(|k| (self.0[b][k] - self.0[a][k]) / (b - a) as f32)
    }
}

/// Lets the colors around `hole` run into it, nearer sides more.
fn fill(cells: &mut [[f32; 3]], (w, h): (usize, usize), part: [usize; 4], hole: [usize; 4]) {
    let (x0, y0) = (part[0], part[1]);
    let (end_x, end_y) = ((x0 + part[2]).min(w), (y0 + part[3]).min(h));
    let (left, top) = (hole[0].max(x0), hole[1].max(y0));
    let (right, bottom) = ((hole[0] + hole[2]).min(end_x), (hole[1] + hole[3]).min(end_y));
    if left >= right || top >= bottom {
        return;
    }
    // The sides only along the hole: what is below it comes from below.
    let tall = bottom - top;
    let west = (left > x0).then(|| Edge::new(tall, left - x0, |i, j| cells[(top + i) * w + left - 1 - j]));
    let east = (right < end_x).then(|| Edge::new(tall, end_x - right, |i, j| cells[(top + i) * w + right + j]));
    let south = (bottom < end_y).then(|| Edge::new(end_x - x0, end_y - bottom, |i, j| cells[(bottom + j) * w + x0 + i]));
    for y in top..bottom {
        for x in left..right {
            let mut sum = [0.; 3];
            let mut all = 0.;
            let sides = [(&west, y - top, x - left), (&east, y - top, right - 1 - x), (&south, x - x0, bottom - 1 - y)];
            for (edge, i, far) in sides {
                let Some(edge) = edge else { continue };
                let k = 1. / (1. + far as f32).powi(2);
                let c = edge.from(i, far);
                all += k;
                for i in 0..3 {
                    sum[i] += k * c[i];
                }
            }
            if all > 0. {
                cells[y * w + x] = sum.map(|v| v / all);
            }
        }
    }
}

/// Three small averages in a row look like a real blur.
fn blur(cells: &mut [[f32; 3]], (w, h): (usize, usize), part: [usize; 4]) {
    let (x0, y0) = (part[0], part[1]);
    let (n, m) = (part[2].min(w - x0.min(w)), part[3].min(h - y0.min(h)));
    if n < 3 || m < 3 {
        return;
    }
    let mut line = vec![[0f32; 3]; n.max(m)];
    let mut run = |start: usize, stride: usize, len: usize| {
        for _ in 0..3 {
            for (k, l) in line[..len].iter_mut().enumerate() {
                *l = cells[start + k * stride];
            }
            for k in 0..len {
                let (a, b, c) = (line[k.saturating_sub(1)], line[k], line[(k + 1).min(len - 1)]);
                cells[start + k * stride] = std::array::from_fn(|i| (a[i] + b[i] + c[i]) / 3.);
            }
        }
    };
    for y in 0..m {
        run((y0 + y) * w + x0, 1, n);
    }
    for x in 0..n {
        run(y0 * w + x0 + x, w, m);
    }
}

/// Exponent of the round parts. Above 2 the curve starts gently, the way a
/// drop leaves a surface.
const ROUND: f32 = 2.5;

/// The outline: distances are negative inside.
struct Shape {
    mid: f32,
    half: f32,
    low: f32,
    flare: [f32; 2],
    corner: f32,
    sag: f32,
}
impl Shape {
    fn new(s: &ShapeInst) -> Self {
        let half = (s.rect[2] - s.rect[0]) * 0.5;
        let low = s.rect[3];
        let corner = s.radius[0].min(half).min(low.max(1.));
        let flare = [s.uv[0], s.uv[1].min((low - corner).max(1.))];
        Self { mid: (s.rect[0] + s.rect[2]) * 0.5, half, low, flare, corner, sag: s.uv[2] }
    }
    /// Half of the width at height `y`, and how fast it shrinks further down.
    fn side(&self, y: f32) -> (f32, f32) {
        let [wide, tall] = self.flare;
        if y >= tall || wide <= 0. {
            return (self.half, 0.);
        }
        let v = 1. - (y / tall).clamp(0.002, 1.);
        let rest = (1. - v.powf(ROUND)).max(1e-5);
        let out = rest.powf(1. / ROUND);
        let slope = wide / tall * (v.powf(ROUND - 1.) * out / rest);
        (self.half + wide * (1. - out), slope)
    }
    /// Distance and the direction out of the shape, for a pixel right of the
    /// middle.
    #[inline]
    fn field(&self, x: f32, y: f32, (side, slope): (f32, f32)) -> (f32, f32, f32) {
        let q = x / self.half;
        let y = y - self.sag * (1. - q * q).max(0.);
        let (a, b) = (x - side + self.corner, y - self.low + self.corner);
        if a > 0. && b > 0. {
            let (u, v) = (a / self.corner, b / self.corner);
            // These are powers of ROUND - 1, or 1.5.
            let (pu, pv) = (u * u.sqrt(), v * v.sqrt());
            let l = (pu * u + pv * v).powf(1. / ROUND).max(1e-4);
            // The gradient of this length is not 1 everywhere.
            let g = (pu * pu + pv * pv).sqrt().max(1e-4);
            let steep = g / (l * l.sqrt());
            return ((l - 1.) * self.corner / steep, pu / g, pv / g);
        }
        let long = (1. + slope * slope).sqrt();
        let (dx, dy) = ((x - side) / long, y - self.low);
        if dx > dy { (dx, 1. / long, slope / long) } else { (dy, 0., 1.) }
    }
}

/// 1 at the rim, falling steeply to 0 at the end of the curved part.
fn bevel(t: f32) -> f32 {
    let u = 1. - t.clamp(0., 1.);
    1. - (1. - u * u).max(0.).sqrt()
}
fn ramp(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// What depends only on the distance to the outline, for every quarter pixel.
#[derive(Clone, Copy, Default)]
struct Depth {
    shift: f32,
    /// Square of how close the outline is.
    e2: f32,
    profile: f32,
}
struct Tables {
    depth: Vec<Depth>,
    shade: Vec<f32>,
}
impl Tables {
    fn new(ppp: f32, shadow: f32, glow_end: f32) -> Self {
        let m = Material::REGULAR;
        let rw = m.rim_width * ppp;
        let depth = |n: usize| {
            let d = n as f32 * 0.25;
            let e = 1. - ramp(0., glow_end, d);
            let line = (-((d - rw * 0.55) / (rw * 0.68)).powi(2)).exp();
            Depth {
                shift: ppp * (m.outer_refraction * bevel(d / (m.outer_depth * ppp)) - m.refraction * bevel(d / (m.depth * ppp))),
                e2: e * e,
                profile: 0.72 * line + 0.06 * (-d / (rw * 3.2)).exp(),
            }
        };
        let soft = SHADOW * ppp;
        Self {
            depth: (0..(16. * ppp * 4.) as usize + 2).map(depth).collect(),
            shade: (0..(3. * soft * 2.) as usize + 2).map(|n| shadow / (1. + ((n as f32 * 0.5 - 1.) / (soft * 0.42)).exp())).collect(),
        }
    }
    #[inline]
    fn at(&self, d: f32) -> Depth {
        let x = d * 4.;
        let n = (x as usize).min(self.depth.len() - 2);
        let f = (x - n as f32).min(1.);
        let (a, b) = (self.depth[n], self.depth[n + 1]);
        let mix = |a: f32, b: f32| a + (b - a) * f;
        Depth {
            shift: mix(a.shift, b.shift),
            e2: mix(a.e2, b.e2),
            profile: mix(a.profile, b.profile),
        }
    }
    #[inline]
    fn shade(&self, d: f32) -> f32 {
        let x = ((d + 1.) * 2.).max(0.);
        let n = x as usize;
        if n + 1 >= self.shade.len() {
            return 0.;
        }
        self.shade[n] + (self.shade[n + 1] - self.shade[n]) * (x - n as f32)
    }
}

fn is_solid(s: &ShapeInst, behind: &Backdrop) -> bool {
    s.color[3].min(s.color2[3]) > 0.998 || behind.is_empty()
}
/// Colors what is behind the glass `s`.
pub(crate) fn prepare(s: &ShapeInst, behind: &mut Backdrop) {
    if !is_solid(s, behind) {
        behind.tone(s, (s.rect[3].max(0.) / behind.step) as usize + 3);
    }
}

/// The picture on a body, read in whole pixels.
struct Skin<'a> {
    from: &'a Texture,
    /// The row of the picture at the top of the window.
    top: f32,
}
impl Skin<'_> {
    /// Lays the picture over `c`, whose values go up to `full`.
    #[inline(always)]
    fn over(&self, c: &mut [f32; 3], x: f32, y: f32, full: f32) {
        let t = self.from;
        let i = (x.max(0.) as usize).min(t.w - 1);
        let j = ((y + self.top).max(0.) as usize).min(t.h - 1);
        let p = &t.data[(j * t.w + i) * 4..][..4];
        let a = p[3] as f32 / 255.;
        for k in 0..3 {
            c[k] += (p[k] as f32 * full / 255. - c[k]) * a;
        }
    }
}

/// Draws the glass `s` into `part` of a picture that is `w` pixels wide.
/// `dst` starts at the first row of `part`. [`prepare`] comes before.
pub(crate) fn paint(dst: &mut [u8], w: usize, part: [usize; 4], s: &ShapeInst, behind: &Backdrop, picture: Option<&Texture>) {
    let skin = picture.filter(|t| s.uv[3] >= 0. && t.w > 0 && t.h > 0).map(|from| Skin { from, top: s.uv[3] - s.rect[1].round() });
    let line = Color::hex(s.turn as u32);
    let line = (s.power > 0.).then_some((s.power, [line.r, line.g, line.b]));
    let shape = Shape::new(s);
    let (ppp, m) = (s.stroke, Material::REGULAR);
    let solid = is_solid(s, behind);
    let wide = (w as f32).max(1.);
    let plain = |x: f32| -> [f32; 3] {
        let u = x / wide;
        std::array::from_fn(|k| {
            let c = s.color[k] + u * (s.color2[k] - s.color[k]);
            let a = s.color[3] + u * (s.color2[3] - s.color[3]);
            0.055 + (c - 0.055) * a
        })
    };
    let (side_room, low_room) = room(s);
    let bottom = part[3].min((shape.low + low_room).ceil() as usize);
    let left = part[0].max((shape.mid - shape.half - side_room).max(0.) as usize);
    let right = part[2].min((shape.mid + shape.half + side_room).max(0.).ceil() as usize);
    if left >= right {
        return;
    }
    // The light comes from above, a little from the left.
    let light = (-0.38f32, -0.925f32);
    let zone = (m.depth * ppp).ceil() + 1.;
    let glow_end = zone.min(shape.low * 0.6).max(1.);
    let t = Tables::new(ppp, s.soft, glow_end);
    // Where nothing bends, colors change slowly enough for steps of 4 pixels.
    let mut soft_row: Vec<[f32; 3]> = Vec::new();
    for j in part[1]..bottom {
        let y = j as f32 + 0.5;
        let side = shape.side(y);
        let low = shape.low + shape.sag.min(0.);
        // The round corners need more room than the straight sides.
        let round = if y > shape.low + shape.sag.min(0.) - shape.corner - 1. { shape.corner } else { 0. };
        let zone = zone.max(line.map_or(0., |l| l.0 + 1.));
        let calm = if y < low - zone { (side.0 - zone * (1. + side.1 * side.1).sqrt()).min(side.0 - round) } else { -1. };
        let row = &mut dst[((j - part[1]) * w + left) * 4..((j - part[1]) * w + right) * 4];
        if calm > 0. {
            soft_row.clear();
            soft_row.extend((0..(right - left) / 4 + 2).map(|n| {
                let x = left as f32 + 4. * n as f32 + 0.5;
                if solid { plain(x) } else { behind.at(x, y) }
            }));
        }
        for (i, p) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = (left + i) as f32 + 0.5;
            let from = x - shape.mid;
            if from.abs() < calm {
                let (a, b) = (soft_row[i / 4], soft_row[i / 4 + 1]);
                let f = (i % 4) as f32 * 0.25;
                // A little noise keeps slow changes from showing as steps.
                let grain = (((i * 7 + j * 13) & 15) as f32 / 16.) * 0.9 + 0.05;
                let mut c: [f32; 3] = std::array::from_fn(|k| (a[k] + (b[k] - a[k]) * f) * 255. + grain);
                if let Some(skin) = &skin {
                    skin.over(&mut c, x, y, 255.);
                }
                (0..3).for_each(|k| p[2 - k] = c[k] as u8);
                p[3] = 255;
                continue;
            }
            let (d, nx, ny) = shape.field(from.abs(), y, side);
            let nx = if from < 0. { -nx } else { nx };
            let cover = (0.5 - d).clamp(0., 1.);
            let mut shade = 0.;
            if cover < 1. && s.soft > 0. {
                shade = t.shade(d);
            }
            if cover <= 0. {
                p[3] = (shade * 255. + 0.5) as u8;
                continue;
            }
            let depth = (-d).max(0.);
            let at = t.at(depth);
            let facing = nx * light.0 + ny * light.1;
            let (near, far) = (facing.max(0.), (-facing).max(0.));
            // The curved edge bends what is behind it, each color a bit more
            // or less than the others.
            let mut c = if solid {
                plain(x)
            } else {
                let shift = at.shift;
                if shift.abs() < 0.1 {
                    behind.at(x, y)
                } else {
                    let k = m.dispersion * 1.6;
                    let q = |t: f32| behind.at(x + nx * shift * t, y + ny * shift * t);
                    [q(1. + k)[0], q(1.)[1], q(1. - k)[2]]
                }
            };
            if let Some(skin) = &skin {
                // The curved edge bends the picture a little, too.
                skin.over(&mut c, x + nx * at.shift * 0.35, y + ny * at.shift * 0.35, 1.);
            }
            let glow = 0.3 * m.inner_glow * at.e2 * far;
            // Close to the powers 1.6 and 1.2 of the shader.
            let dir = 0.8 * near * near.sqrt() + far * (0.8 + 0.2 * far);
            let key = m.rim_base + (1. - m.rim_base) * dir.min(1.);
            // At the edge of the screen the rim is not lit: there the glass
            // goes on, out of sight.
            let start = ramp(0., 5. * ppp, y);
            let rim = (m.rim * 0.62 * key * at.profile).min(1.) * start;
            for k in 0..3 {
                c[k] += (1. - c[k]) * glow;
                c[k] *= 1. - m.inner_shadow * at.e2 * near;
                let lit = 0.75 + 0.25 * (c[k] * 1.5 + 0.15).min(1.);
                c[k] += (lit - c[k]) * rim;
                if let Some((wide, color)) = &line {
                    c[k] += (color[k] - c[k]) * (wide - depth + 0.5).clamp(0., 1.);
                }
                p[2 - k] = (c[k].clamp(0., 1.) * cover * 255. + 0.5) as u8;
            }
            p[3] = ((cover + shade * (1. - cover)) * 255. + 0.5) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hole_takes_the_colors_around_it() {
        let mut b = Backdrop::default();
        let red = vec![[1., 0., 0.]; 20 * 10];
        let mut cells = red.clone();
        for y in 0..5 {
            for x in 6..14 {
                cells[y * 20 + x] = [0., 1., 0.];
            }
        }
        b.see((20, 10), 3, [0, 0, 20, 10], &cells, Some([6, 0, 8, 5]));
        assert!(b.now.iter().all(|c| c[0] > 0.99 && c[1] < 0.01));
        // The same view again changes nothing for long.
        b.see((20, 10), 3, [0, 0, 20, 10], &red, None);
        while b.moving() {
            b.follow(0.1);
        }
        assert!(!b.follow(0.1));
    }

    #[test]
    fn what_is_below_a_hole_is_not_drawn_out_into_stripes() {
        // Stripes below, and only two rows of them to go by.
        let (w, h, low) = (120, 42, 40);
        let stripe = |x: usize| if x / 10 % 2 == 0 { [1.; 3] } else { [0.; 3] };
        let mut cells: Vec<_> = (0..w * h).map(|i| stripe(i % w)).collect();
        fill(&mut cells, (w, h), [0, 0, w, h], [10, 0, 100, low]);
        // How much the color changes from one place to the next.
        let edge = |y: usize| (40..80).map(|x| (cells[y * w + x][0] - cells[y * w + x + 1][0]).abs()).fold(0., f32::max);
        assert!(edge(low - 1) > 0.3, "they go on at the edge");
        assert!(edge(low / 2) < 0.04 && edge(2) < 0.04, "{} {}", edge(low / 2), edge(2));
        // Nothing around it to go by, or no hole at all.
        let before = cells.clone();
        fill(&mut cells, (w, h), [0, 0, w, h], [0, 0, w, h]);
        fill(&mut cells, (w, h), [0, 0, w, h], [w, 0, 1, 1]);
        assert_eq!(cells, before);
    }

    #[test]
    fn the_outline_flows_into_the_edge_without_a_kink() {
        let s = Shape { mid: 0., half: 100., low: 42., flare: [36., 20.], corner: 20., sag: 0. };
        assert!(s.side(0.).0 > 125. && s.side(20.) == (100., 0.));
        for n in 0..40 {
            let (a, b) = (s.side(n as f32 * 0.5), s.side(n as f32 * 0.5 + 0.5));
            assert!(a.0 >= b.0 && a.1 >= b.1, "{n}");
        }
        let d = |x: f32, y: f32| s.field(x, y, s.side(y)).0;
        assert!((d(100., 21.)).abs() < 0.1 && (d(0., 42.)).abs() < 0.1);
        assert!(d(50., 21.) < -15. && d(130., 30.) > 15.);
    }
}
