//! What is behind the window in three of the themes: the burning edge of a covered sun with clouds that
//! it lights from below, a street at night behind a pane with rain on it, and a low sun over a road of
//! light. The pictures for it are drawn once, on a thread of their own, and they are gray: the song
//! gives them their color, which turns into that of the next one. They are alive all the time, also
//! while no music plays, and only light up with it.
use super::*;
use rust_glass::{geometry::{lerp, smoothstep}, paint::{Lights, View}};
use scenery::noise;
use std::{f32::consts::TAU, sync::mpsc};

/// Which weather it is. The rain is drawn for the size of a pixel, in hundredths.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Fire,
    Rain(u32),
    Dusk,
}
struct Drawn(u32, u32, Vec<u8>);
/// A bit of fire that left the edge.
#[derive(Clone, Copy)]
struct Spark {
    born: f64,
    lasts: f32,
    from: f32,
    speed: f32,
    bend: f32,
    size: f32,
}
pub struct Weather {
    kind: Kind,
    coming: Option<mpsc::Receiver<Vec<Drawn>>>,
    pub pictures: Vec<ImageId>,
    born: f64,
    /// Goes on as long as anything may move.
    pub clock: f64,
    /// When the clouds last went on, and with which clock.
    wind: (f64, f64),
    /// The same for the sky over the road: its kick, its stripes and its mountains.
    pub sky: (f64, f32, f32, [f32; 12]),
    /// And for the road, which only has the kick.
    pub road: (f64, f32),
    seen: f64,
    pub alive: bool,
    /// The fire stays the same for a sixtieth of a second: that is smooth, and a fast screen has
    /// less to draw. When it last changed, with its clock and the kick.
    burns: (f64, f32, f32),
    sparks: Vec<Spark>,
    /// When the next one leaves.
    next: f64,
}

// ----- noise -----

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(374_761_393).wrapping_add((y as u32).wrapping_mul(668_265_263)).wrapping_add(seed.wrapping_mul(1_274_126_177));
    n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 0xffff) as f32 / 65_535.
}
fn cloudy(x: f32, y: f32, seed: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3. - 2. * t);
    let (fx, fy) = (ease(x - ix), ease(y - iy));
    let (ix, iy) = (ix as i32, iy as i32);
    let at = |a: i32, b: i32| hash(ix + a, iy + b, seed);
    lerp(lerp(at(0, 0), at(1, 0), fx), lerp(at(0, 1), at(1, 1), fx), fy)
}
/// Noise in ever finer steps, from 0 to 1. `fold` makes rounded heaps of it.
fn layers(x: f32, y: f32, seed: u32, count: u32, fold: bool) -> f32 {
    let (mut sum, mut all, mut part, mut size) = (0., 0., 0.5, 1.);
    for k in 0..count {
        let aside = if fold { k as f32 } else { 0. };
        let n = cloudy(x * size + aside * 5.3, y * size + aside * 3.1, seed + k);
        sum += part * if fold { 1. - (2. * n - 1.).abs() } else { n };
        all += part;
        part *= if fold { 0.52 } else { 0.5 };
        size *= 2.
    }
    sum / all
}
fn gray(light: f32, alpha: f32) -> [u8; 4] {
    let g = (light.clamp(0., 1.) * 255.) as u8;
    [g, g, g, (alpha.clamp(0., 1.) * 255.) as u8]
}

/// The light of a song as a flame or a lamp has it: words need a pale one, these a deep one.
pub fn deep(c: Color) -> Color {
    let most = c.r.max(c.g).max(c.b).max(0.01);
    let of = |v: f32| (v / most).powf(2.1) * lerp(most, 1., 0.7);
    Color::rgb(of(c.r), of(c.g), of(c.b))
}

// ----- the fire -----

/// Noise that goes on at its other side, in four sizes, with one more line around it. The flames are
/// made of it while they burn (see `views.wgsl`).
fn unrest() -> Drawn {
    const N: i32 = 256;
    let mut out = Vec::with_capacity(((N + 2) * (N + 2) * 4) as usize);
    // Slopes instead of heights at the corners of each cell: that gives no blocks.
    let slope = |x: i32, y: i32, cells: i32, seed: u32| {
        let a = hash(x.rem_euclid(cells), y.rem_euclid(cells), seed) * TAU;
        vec2(a.cos(), a.sin())
    };
    let one = |x: f32, y: f32, cells: i32, seed: u32| {
        let (x, y) = (x * cells as f32, y * cells as f32);
        let (ix, iy) = (x.floor() as i32, y.floor() as i32);
        let (fx, fy) = (x - ix as f32, y - iy as f32);
        let ease = |t: f32| t * t * t * (t * (t * 6. - 15.) + 10.);
        let at = |a: i32, b: i32| {
            let g = slope(ix + a, iy + b, cells, seed);
            g.x * (fx - a as f32) + g.y * (fy - b as f32)
        };
        lerp(lerp(at(0, 0), at(1, 0), ease(fx)), lerp(at(0, 1), at(1, 1), ease(fx)), ease(fy))
    };
    let many = |x: f32, y: f32, cells: i32, seed: u32, rounds: i32| {
        let mut sum = 0.;
        for k in 0..rounds {
            sum += one(x, y, cells << k, seed + k as u32) * 0.5f32.powi(k)
        }
        ((sum * 1.15 + 0.5).clamp(0., 1.) * 255.) as u8
    };
    for y in -1..=N {
        for x in -1..=N {
            let (x, y) = ((x as f32 + 0.5) / N as f32, (y as f32 + 0.5) / N as f32);
            out.extend([many(x, y, 4, 3, 3), many(x, y, 8, 13, 3), many(x, y, 4, 23, 2), many(x, y, 16, 33, 2)])
        }
    }
    Drawn(N as u32 + 2, N as u32 + 2, out)
}
/// Clouds with their light from below, thick at the bottom and higher on the right.
fn clouds(w: u32, h: u32) -> Drawn {
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    let wide = w as f32 / h as f32;
    for y in 0..h {
        for x in 0..w {
            let (x, y) = ((x as f32 + 0.5) / h as f32, (y as f32 + 0.5) / h as f32);
            let u = x / wide;
            // The banks, and what stands above them.
            let bell = |mid: f32, width: f32| (-((u - mid) / width).powi(2)).exp();
            let top = 0.79 - 0.05 * (u * 7.).sin() - 0.25 * bell(0.72, 0.15) - 0.12 * smoothstep(0.42, 1., u) + 0.04 * bell(0.36, 0.1);
            if y < (top - 0.18).min(0.40) {
                out.extend([255, 255, 255, 0]);
                continue;
            }
            let (wx, wy) = (layers(x * 3., y * 4., 61, 3, false) - 0.5, layers(x * 3. + 7., y * 4. + 3., 71, 3, false) - 0.5);
            let thick = |y: f32| {
                0.62 * layers(x * 1.9 + 0.35 * wx, y * 4.6 + 0.5 * wy, 81, 3, false) + 0.38 * layers(x * 4.6 + 0.5 * wx, y * 9. + 0.8 * wy, 91, 5, true)
            };
            let (n, below) = (thick(y), thick(y + 0.02));
            let deep = smoothstep(top - 0.10, 1.08, y);
            let least = 0.665 - 0.36 * deep;
            let there = (smoothstep(least, least + 0.13, n) * smoothstep(top - 0.16, top + 0.02, y))
                .max(0.5 * smoothstep(0.64, 0.75, n) * smoothstep(0.42, 0.56, y) * smoothstep(0.5, 0.8, u));
            let lit = 0.40 + 4.6 * (n - below) + 0.9 * (n - least - 0.05) + 0.15 * deep;
            // The upper edge of the picture is never seen.
            out.extend(gray(lerp(0.13, 1., lit.clamp(0., 1.)), there))
        }
    }
    Drawn(w, h, out)
}

// ----- the rain -----

const TILE: u32 = 1024;
/// The side of one piece of the pane, in pixels. Only those that a car lights up are drawn again.
const PIECE: f32 = 256.;
/// The street below the tile with the drops.
const STREET: (u32, u32) = (1024, 640);

/// Drops that cling to a pane. The picture does not hold what they look like, but how they bend the
/// light: where on a drop a pixel is in red and green, how much light gets through in blue, and
/// whether there is a drop at all. It goes on at its other side.
fn drops(scale: f32) -> Vec<[u8; 4]> {
    let side = TILE as i32;
    let mut px = vec![[128u8, 128, 128, 0]; (side * side) as usize];
    let at = |x: i32, y: i32| (y.rem_euclid(side) * side + x.rem_euclid(side)) as usize;
    // From the large ones to the finest mist. A drop takes in what it touches, so around every one is
    // some dry glass, and the smaller ones fill what is left.
    let sizes: [(usize, f32, f32, f32); 5] = [(26, 7.4, 11.5, 3.), (120, 4.2, 7., 2.4), (620, 2.3, 4.2, 1.7), (3400, 1.15, 2.2, 0.8), (9000, 0.55, 1.1, 0.4)];
    let mut turn = 0;
    for (count, least, most, dry) in sizes {
        let count = (count as f32 / (scale * scale) * 2.25) as usize;
        for _ in 0..count {
            turn += 1;
            let v = |of: u32| noise(turn, 200 + of);
            let r = lerp(least, most, v(2) * v(2)) * scale;
            let (cx, cy) = (v(0) * TILE as f32, v(1) * TILE as f32);
            // It hangs down a little, and no edge of it is a circle.
            let large = smoothstep(3., 10., r / scale);
            let tall = 1.03 + 0.16 * v(3) + 0.22 * large * v(9);
            let (turn1, turn2, turn3) = (v(4) * TAU, v(5) * TAU, v(6) * TAU);
            let bent = 0.05 + 0.09 * large;
            let reach = ((r * tall * 1.2 + dry * scale) as i32) + 2;
            let shape = |ix: i32, iy: i32| {
                let (x, y) = (ix as f32 + 0.5 - cx.fract(), iy as f32 + 0.5 - cy.fract());
                let a = y.atan2(x);
                let round = 1. + bent * ((2. * a + turn1).sin() + 0.6 * (3. * a + turn2).sin() + 0.35 * (5. * a + turn3).sin());
                // Wider below than above.
                let wide = 1. + 0.16 * large * (y / r).clamp(-1., 1.);
                (x / (r * round * wide), y / (r * tall * round))
            };
            let (ox, oy) = (cx.floor() as i32, cy.floor() as i32);
            let free = (0..24).all(|k| {
                let a = k as f32 / 24. * TAU;
                let far = r * 1.12 + dry * scale;
                px[at(ox + (a.cos() * far) as i32, oy + (a.sin() * far * tall) as i32)][3] == 0
            }) && px[at(ox, oy)][3] == 0;
            if !free {
                continue;
            }
            for iy in -reach..=reach {
                for ix in -reach..=reach {
                    let (u, w) = shape(ix, iy);
                    let q = u.hypot(w);
                    let edge = ((1. - q) * r + 0.5).clamp(0., 1.);
                    if edge <= 0. {
                        continue;
                    }
                    // Flat in the middle and steep at the edge, like water that is held by its skin.
                    let bend = 0.30 + 0.70 * q * q;
                    // Light that comes in flat does not get through: a dark edge, strongest above.
                    let dark = smoothstep(0.58, 1., q) * (0.66 - 0.34 * w);
                    let spot = |x: f32, y: f32, wide: f32| (-((u - x).powi(2) + (w - y).powi(2)) / wide).exp();
                    let shine = large.max(0.35 * smoothstep(1.6, 3., r / scale)) * (0.95 * spot(-0.32, -0.42, 0.022) + 0.22 * spot(0.24, 0.64, 0.05));
                    let light = 0.5 * (1. - dark) + 0.5 * shine;
                    let to = |v: f32| ((v * 0.5 + 0.5).clamp(0., 1.) * 255.) as u8;
                    // The finest are more a haze than drops.
                    let there = edge * lerp(0.42, 1., smoothstep(0.8, 2.2, r / scale));
                    px[at(ox + ix, oy + iy)] = [to(u * bend), to(w * bend), (light.clamp(0., 1.) * 255.) as u8, (there * 255.) as u8]
                }
            }
        }
    }
    px
}
/// The street, as far out of focus as it is behind wet glass. Its four planes are the kinds of light:
/// the one of the song, a colder one, a green one and a nearly white one.
fn night() -> Vec<[u8; 4]> {
    let (w, h) = STREET;
    let wide = w as f32 / h as f32;
    let mut all = vec![[0f32; 4]; (w * h) as usize];
    // A glow by its middle, how far it goes, its kind, and how much it is.
    let glows = [
        (0.40, 0.23, 0.62, 0.25, 0, 0.26), (0.00, 0.20, 0.17, 0.22, 2, 0.44), (0.02, 0.33, 0.21, 0.15, 1, 0.48),
        (0.565, 0.27, 0.12, 0.15, 1, 0.42), (0.83, 0.235, 0.20, 0.21, 0, 0.60), (0.96, 0.29, 0.16, 0.23, 1, 0.38),
        (0.30, 0.00, 0.17, 0.11, 1, 0.18), (0.50, 0.345, 0.46, 0.030, 3, 0.10),
        // Wet asphalt gives everything back below, drawn out towards the one who looks.
        (0.835, 0.47, 0.030, 0.19, 0, 0.34), (0.93, 0.47, 0.020, 0.16, 3, 0.15), (0.565, 0.44, 0.022, 0.15, 1, 0.22),
        (0.375, 0.43, 0.026, 0.16, 2, 0.14), (0.20, 0.45, 0.022, 0.13, 0, 0.13), (0.70, 0.44, 0.018, 0.12, 3, 0.08),
        (0.042, 0.412, 0.075, 0.007, 3, 0.8), (0.060, 0.394, 0.085, 0.005, 2, 0.7),
    ];
    // Lamps that are out of focus are discs with an even light and a clear edge.
    let mut lamps = vec![
        (0.835, 0.225, 0.021, 0, 0.95), (0.897, 0.262, 0.015, 0, 0.8), (0.932, 0.230, 0.013, 3, 0.62), (0.957, 0.185, 0.015, 3, 0.55),
        (0.565, 0.275, 0.018, 3, 0.62), (0.587, 0.247, 0.012, 1, 0.8), (0.455, 0.205, 0.011, 3, 0.42), (0.842, 0.262, 0.011, 3, 0.45),
    ];
    for n in 0..46 {
        let v = |of: u32| noise(n, 260 + of);
        // Most of them where the street goes, in the middle of the height.
        let y = 0.285 + 0.085 * (v(1) + v(2) - 1.) - 0.10 * v(3).powi(3);
        lamps.push((v(0), y, lerp(0.007, 0.019, v(4) * v(4)), [0, 0, 1, 3, 2][(v(5) * 4.99) as usize], lerp(0.10, 0.42, v(6) * v(6))))
    }
    for (x, y, sx, sy, kind, much) in glows {
        for py in 0..h {
            let b = ((py as f32 + 0.5) / h as f32 - y) / sy;
            if b.abs() > 1. {
                continue;
            }
            for px in 0..w {
                let a = ((px as f32 + 0.5) / w as f32 - x) / sx;
                let q = a * a + b * b;
                if q < 1. {
                    all[(py * w + px) as usize][kind] += much * ((-4.5 * q).exp() - 0.0111) / 0.9889
                }
            }
        }
    }
    for (x, y, r, kind, much) in lamps {
        for py in 0..h {
            let b = (py as f32 + 0.5) / h as f32 - y;
            // The lamp, and below it what the wet street makes of it.
            if b < -4. * r || b > 0.24 {
                continue;
            }
            for px in 0..w {
                let a = ((px as f32 + 0.5) / w as f32 - x) * wide;
                if a.abs() > 4. * r {
                    continue;
                }
                let d = a.hypot(b) / r;
                let disc = smoothstep(1.07, 0.90, d) * (0.72 + 0.28 * smoothstep(0.55, 0.95, d));
                let halo = 0.24 * (-0.5 * d * d).exp();
                let lane = 0.16 * (-(a / (0.8 * r)).powi(2) - ((b - 0.135) / 0.055).powi(2)).exp();
                all[(py * w + px) as usize][kind] += much * (disc + halo + lane)
            }
        }
    }
    all.into_iter().map(|c| c.map(|v| (v.clamp(0., 1.) * 255.) as u8)).collect()
}
/// Both of them below each other, as one picture.
fn pane(scale: f32) -> Drawn {
    let mut all = drops(scale);
    all.extend(night());
    Drawn(TILE, TILE + STREET.1, all.into_iter().flatten().collect())
}
/// A light without an edge, which is stretched to any glow.
fn glow() -> Drawn {
    const N: u32 = 96;
    let end = (-4.5f32).exp();
    let dot = |x: u32, y: u32| {
        let at = |n: u32| (n as f32 + 0.5) / N as f32 * 2. - 1.;
        let q = at(x).powi(2) + at(y).powi(2);
        gray(1., ((-4.5 * q).exp() - end) / (1. - end))
    };
    Drawn(N, N, (0..N * N).flat_map(|n| dot(n % N, n / N)).collect())
}
impl Desk {
    /// Gets the pictures of this weather, and lets its clock go on. Returns how much of it is there.
    pub fn weather(&mut self, ctx: &mut Context, kind: Kind) -> f32 {
        if self.v.weather.as_ref().is_none_or(|w| w.kind != kind) {
            self.clear_up(ctx);
            let (to, coming) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = to.send(match kind {
                    Kind::Fire => vec![unrest(), clouds(960, 600), glow()],
                    Kind::Rain(scale) => vec![pane(scale as f32 / 100.), glow()],
                    // All of it is made while it is drawn. It only needs a number of its own, and
                    // a ground for the billboards without a picture.
                    Kind::Dusk => vec![Drawn(1, 1, vec![255; 4]), Drawn(1, 32, (0..32).flat_map(|y| {
                        let c = Color::hex(0xff8fbf).lerp(Color::hex(0x8a2f9e), y as f32 / 31.);
                        [(c.r * 255.) as u8, (c.g * 255.) as u8, (c.b * 255.) as u8, 255]
                    }).collect())],
                });
            });
            self.v.weather = Some(Weather {
                kind, coming: Some(coming), pictures: Vec::new(), born: 0., clock: 40., seen: ctx.time, alive: false, burns: (0., 0., 0.), wind: (0., 0.), sky: Default::default(), road: (0., 0.), sparks: Vec::new(), next: 0.,
            })
        }
        let alive = self.view_moves(ctx);
        let w = self.v.weather.as_mut().expect("just made");
        if let Some(coming) = &w.coming {
            match coming.try_recv() {
                Ok(all) => {
                    w.pictures = all.into_iter().map(|Drawn(x, y, px)| ctx.add_image(x, y, px)).collect();
                    (w.coming, w.born) = (None, ctx.time)
                }
                Err(mpsc::TryRecvError::Empty) => ctx.request_repaint(),
                Err(mpsc::TryRecvError::Disconnected) => w.coming = None,
            }
        }
        let gone = (ctx.time - w.seen).clamp(0., 0.1);
        w.seen = ctx.time;
        w.alive = alive;
        if w.alive {
            w.clock += gone;
            ctx.request_repaint_after(std::time::Duration::from_millis(16))
        }
        if w.pictures.is_empty() {
            return 0.;
        }
        let t = if ctx.theme.reduce_motion { 1. } else { ((ctx.time - w.born) / 0.9).clamp(0., 1.) as f32 };
        if t < 1. {
            ctx.request_repaint()
        }
        look::smooth(t)
    }
    /// Whether what is behind the window may move. It does so with or without music, and beside another
    /// window too, where the app draws fewer frames. It rests where that was asked for, and where
    /// nobody sees it.
    pub fn view_moves(&self, ctx: &Context) -> bool {
        !(self.extra.no_drift || self.extra.reduce || self.extra.eco || ctx.theme.reduce_motion
            || self.v.expanded || self.v.in_game || self.v.on_battery && !self.extra.no_battery_saver)
    }
    /// Gives the pictures back when another theme is chosen.
    pub fn clear_up(&mut self, ctx: &mut Context) {
        for id in self.v.weather.take().into_iter().flat_map(|w| w.pictures) {
            ctx.remove_image(id)
        }
    }
    /// How much of the view is seen: all of it on the Home page, and less behind lists.
    pub fn view(&self, ctx: &mut Context, least: f32) -> f32 {
        let home = matches!(self.route, Route::Home(_));
        lerp(least, 1., ctx.animate_bool(Id::new("weather-home"), home, Tuning::new(0.5, 1.)).clamp(0., 1.))
    }

    // ----- the sky of the eclipse -----

    pub fn sky(&mut self, ctx: &mut Context) {
        let there = self.weather(ctx, Kind::Fire);
        let light = deep(self.song_light(ctx));
        let much = self.view(ctx, 0.42);
        // Every page is a step to the side.
        let id = Id::new("wind");
        let page = Id::new(&self.route);
        let (last, mut to): (Id, f32) = ctx.try_get(id).unwrap_or((page, 0.));
        if last != page {
            to += 34.
        }
        ctx.set(id, (page, to));
        let wind = ctx.animate(id.with("at"), to, Tuning::new(1.3, 1.));
        let s = ctx.screen;
        let Some(w) = &mut self.v.weather else { return };
        // They are large and slow: 15 steps in a second are less than a pixel each.
        // Half a step beside the flames. Both in one frame are too much for a fast screen.
        let step = ((ctx.time + 1. / 120.) * 15.).floor();
        if w.wind.0 != step {
            w.wind = (step, w.clock)
        }
        let clock = w.wind.1;
        let mut p = ctx.background();
        let upper = rect(s.left(), s.top(), s.width(), s.height() * 0.3);
        p.gradient(upper, 0., light.fade(0.075), light.fade(0.), vec2(0., 1.));
        let lower = rect(s.left(), s.top() + s.height() * 0.45, s.width(), s.height() * 0.55);
        p.gradient(lower, 0., light.fade(0.), light.fade(0.15 * much), vec2(0., 1.));
        let Some(&picture) = w.pictures.get(1) else { return };
        // Two of them pass each other, so what is seen is never the same.
        let layer = |grow: f32, around: f64, by: f32, turned: bool| {
            let size = vec2(s.width() * grow, s.width() * grow * 600. / 960.);
            let spare = (size.x - s.width()) * 0.5;
            let x = (clock / around).sin() as f32 * spare * 0.62 + spare * 0.36 * ((wind * by) / spare).sin();
            let uv = if turned { rect(1., 0., -1., 1.) } else { rect(0., 0., 1., 1.) };
            (rect(s.center().x - size.x * 0.5 + x, s.bottom() - size.y, size.x, size.y), uv)
        };
        let (far, uv) = layer(1.5, -41., 0.6, true);
        p.image(far, 0., picture, uv, light.lerp(Color::BLACK, 0.45).fade(0.34 * much * there));
        let (near, uv) = layer(1.24, 23., 1., false);
        p.image(near, 0., picture, uv, light.lerp(Color::WHITE, 0.08).fade(0.78 * much * there));
        // What stands at the very bottom has to be read.
        let foot = rect(s.left(), s.bottom() - 190., s.width(), 190.);
        p.gradient(foot, 0., Color::black(0.), Color::black(0.52), vec2(0., 1.))
    }
    /// The burning edge around the disc at `mid`. The flames burn at their own pace and stay as high as
    /// they are: a kick lights up the halo behind them.
    pub fn fire(&mut self, ui: &mut Ui, mid: Vec2, r: f32, light: Color, kick: f32, live: f32) {
        let light = deep(light);
        let circle = |r: f32| Rect::from_center_size(mid, Vec2::splat(2. * r));
        let Some(w) = &mut self.v.weather else { return };
        let step = (ui.ctx.time * 60.).floor() / 60.;
        if w.burns.0 != step {
            // All of its paths meet again after 100 seconds, so nothing is seen of the start.
            w.burns = (step, (w.clock % 100.) as f32, (kick * 24.).round() / 24.)
        }
        let (now, clock, kick) = w.burns;
        let live = (live * 24.).round() / 24.;
        if w.alive && now > w.next {
            let turn = (now * 731.) as usize;
            let v = |of: u32| noise(turn, 220 + of);
            w.next = now + f64::from(lerp(0.10, 0.55, v(5)));
            // Most of them leave where the hot air goes.
            let a = (v(1) - 0.5) * TAU * lerp(0.45, 1., v(6)) - TAU * 0.25;
            w.sparks.push(Spark { born: now, lasts: lerp(0.9, 2.1, v(0)), from: a, speed: lerp(0.24, 0.60, v(2)), bend: 1.2 * (v(3) - 0.5), size: lerp(0.5, 1.3, v(4) * v(4)) })
        }
        w.sparks.retain(|s| now - s.born < f64::from(s.lasts));
        let awake = lerp(0.88, 1., live);
        let mut p = ui.painter();
        if let [noise, _, glow] = w.pictures[..] {
            let whole = rect(0., 0., 1., 1.);
            let mut shine = |b: Rect, much: f32, c: Color| p.image(b, 0., glow, whole, c.fade(much));
            // A shadow this soft would reach over the whole window, which would then be drawn again
            // with every flame. The wide light rests, and only the halo goes with the kicks.
            shine(circle(r * 3.3), 0.34 * awake, light);
            // The light that stands below it.
            shine(rect(mid.x - r * 0.24, mid.y - r * 0.35, r * 0.48, r * 3.), 0.36 * awake, light);
            shine(circle(r * 1.9), 0.52 * awake, light);
            if kick > 0.02 {
                shine(circle(r * 2.75), 0.86 * kick, light.lerp(Color::WHITE, 0.10));
                shine(circle(r * 1.95), 0.50 * kick, light.lerp(Color::WHITE, 0.42))
            }
            let hot = light.lerp(Color::WHITE, 0.80);
            p.view(circle(r * 1.62), noise, View::Fire { clock, radius: r, strong: awake, color: light.lerp(Color::WHITE, 0.05), hot }, 1.)
        } else {
            p.stroke(circle(r), Corner::Capsule, r * 0.02, light.fade(awake))
        }
        for s in &w.sparks {
            let t = (now - s.born) as f32 / s.lasts;
            let a = s.from + s.bend * t * 0.6;
            // Heat carries them up in the end.
            let at = mid + vec2(a.cos(), a.sin()) * r * (1.04 + s.speed * (1. - (1. - t).powi(2))) + vec2(r * 0.03 * (t * 9. + s.from * 7.).sin(), -r * 0.34 * t * t);
            let size = (s.size * (r / 110.).clamp(0.5, 1.3)) * (1. - 0.6 * t);
            let c = light.lerp(Color::WHITE, 0.7 * (1. - t)).fade((1. - t) * smoothstep(0., 0.1, t));
            p.shadow(Rect::from_center_size(at, Vec2::splat(size * 2.)), Corner::Capsule, size * 2.6, light.fade(0.5 * (1. - t)));
            p.fill(Rect::from_center_size(at, Vec2::splat(size * 2.)), Corner::Capsule, c)
        }
    }

    // ----- the street behind the rain -----

    /// The street with the pane before it. Returns its lights for the drops that run down.
    pub fn street(&mut self, ctx: &mut Context, many: f32) -> Option<(Lights, f32)> {
        let ppp = ctx.pixels_per_point;
        let there = self.weather(ctx, Kind::Rain((ppp * 100.).round() as u32));
        let light = deep(self.song_light(ctx));
        let much = self.view(ctx, 0.62);
        let s = ctx.screen;
        let kick = (self.v.beat.meter.kick() * 16.).round() / 16.;
        let w = self.v.weather.as_ref()?;
        let clock = w.clock;
        let &[pane, dot] = &w.pictures[..] else { return None };
        // The colors of the street are neighbors of the one that the song gives.
        let near = |c: u32, by: f32| light.lerp(Color::hex(c), by);
        let white = light.lerp(Color::hex(0xfff2e0), 0.68);
        let theme = css::active();
        let ground = [theme.bg_top.unwrap_or(Color::hex(0x07090c)), theme.bg_bottom.unwrap_or(Color::hex(0x0b0e13))];
        // In steps, since a change of it draws the whole window again.
        let lights = Lights { colors: [light, near(0x1f5bff, 0.42), near(0x12c2a4, 0.42), white], ground, much: (much * 60.).round() / 60. };
        // A car now and then, to the left with its headlights and to the right with its tail lights.
        const EVERY: f64 = 6.5;
        let turn = (clock / EVERY) as usize;
        let mut cars = [[0f32; 3]; 2];
        for (n, car) in (turn.saturating_sub(1)..=turn).zip(&mut cars) {
            let v = |of: u32| noise(n, 240 + of);
            if v(0) > 0.72 {
                continue;
            }
            // Thirty steps a second are enough for what is that far out of focus.
            let clock = (clock * 30.).floor() / 30.;
            let t = ((clock - n as f64 * EVERY - f64::from(v(1))) / f64::from(lerp(5., 7.6, v(2)))) as f32;
            if (0. ..1.).contains(&t) {
                let left = v(3) < 0.6;
                *car = [if left { lerp(1.12, -0.12, t) } else { lerp(-0.12, 1.12, t) }, lerp(0.30, 0.355, v(4)), if left { 1. } else { -0.8 }]
            }
        }
        // ----- the pane, in pieces -----
        let piece = PIECE / ppp;
        let (across, down) = ((s.width() / piece).ceil() as usize, (s.height() / piece).ceil() as usize);
        let mut p = ctx.background();
        for y in 0..down {
            for x in 0..across {
                let b = rect(s.left() + x as f32 * piece, s.top() + y as f32 * piece, piece, piece).intersect(s);
                // A drop shows what is beside it too, so a car reaches further than its light does.
                let (from, to) = ((b.left() - s.left()) / s.width(), (b.right() - s.left()) / s.width());
                let lit = cars.map(|c| if c[2] != 0. && c[0] > from - 0.17 && c[0] < to + 0.17 { c } else { [0.; 3] });
                p.view(b, pane, View::Street { lights, cars: lit, drops: many.min(1.) }, there)
            }
        }
        // The large lamps go with the kicks.
        if kick > 0.03 {
            for (x, y, r, part) in [(0.835, 0.225, 74., 1.), (0.897, 0.262, 50., 0.6), (0.565, 0.275, 60., 0.8), (0.02, 0.27, 110., 0.5)] {
                let at = s.min + vec2(x * s.width(), y * s.height());
                p.image(Rect::from_center_size(at, Vec2::splat(2. * r)), 0., dot, rect(0., 0., 1., 1.), light.lerp(Color::WHITE, 0.25).fade(0.5 * kick * part * much * there))
            }
        }
        Some((lights, there))
    }
}
