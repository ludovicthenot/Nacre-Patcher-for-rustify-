//! The eyes of the theme that is made of letters. Every kind has a shape, letters and a character of
//! its own: how it looks around, how it blinks, and what it does when the pointer comes near or
//! presses. Nothing here is a picture: a frame says how bright each cell is, and the letter that
//! covers as much of its cell takes the place. That happens on a thread of its own.
use rust_glass::geometry::{lerp, smoothstep, vec2, Vec2};
use serde::{Deserialize, Serialize};
use std::{f32::consts::{PI, TAU}, sync::Arc};

/// Every letter that a keyboard has.
pub const FIRST: u8 = 33;
pub const COUNT: usize = 94;
/// Bands of the music in the line below the player.
pub const BANDS: usize = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Eye {
    #[default]
    Human,
    Cat,
    Vampire,
    Dragon,
    Owl,
    Machine,
}
impl Eye {
    pub const ALL: [(Eye, &'static str); 6] = [
        (Eye::Human, "Human"),
        (Eye::Cat, "Cat"),
        (Eye::Vampire, "Vampire"),
        (Eye::Dragon, "Dragon"),
        (Eye::Owl, "Owl"),
        (Eye::Machine, "Machine"),
    ];
    /// How large it is next to the first one. The round ones are as high as they are wide.
    pub fn size(self) -> f32 {
        match self {
            Eye::Human => 0.94,
            Eye::Cat => 0.86,
            Eye::Vampire => 0.92,
            Eye::Dragon => 0.88,
            Eye::Owl | Eye::Machine => 0.76,
        }
    }
    /// The letters it is made of.
    fn letters(self) -> &'static str {
        match self {
            Eye::Human => "",
            Eye::Cat => ".'`,-~^\"!/\\|()<>?vVyYxXwWmMA8&#",
            Eye::Vampire => ".',:;-!|/\\tTiIlLvVyYrRfFeEsSdDoO0QXW$%M@",
            Eye::Dragon => ".',^~-_<>/\\{}[]()vVxXzZsS%&8A#NMW@",
            Eye::Owl => ".',:-~()cCoO0eEuUnaSqQ69dbG8B&@",
            Eye::Machine => ".:-_=+|![]{}/\\10xX7LTHFEZ%#NM",
        }
    }
}

/// How an eye is at one moment.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub kind: Eye,
    /// Where it looks, from -1 to 1.
    pub gaze: Vec2,
    /// How far the lids are open. More than 1 is surprise.
    pub open: f32,
    /// How wide the pupil is, from 0 to 1.
    pub wide: f32,
    /// The second lid of the dragon, and the shutter of the machine.
    pub veil: f32,
    /// How far the head leans, in radians.
    pub roll: f32,
    /// How near the pointer is.
    pub near: f32,
    /// What a press leaves behind, from 1 to 0.
    pub jolt: f32,
}

/// A character: turns what happens into poses.
pub struct Soul {
    pub pose: Pose,
    want: Vec2,
    look_at: f64,
    looked: f64,
    blink_at: f64,
    blink: Option<f64>,
    veil_at: f64,
    /// How far the lids are open without the blinking.
    lid: f32,
    speed: f32,
    kick: f32,
    turn: usize,
}
/// What the eye notices.
pub struct Sense {
    /// Where the pointer is from the eye, from -1 to 1, and whether it has moved lately.
    pub pointer: Option<Vec2>,
    pub moved: bool,
    pub speed: f32,
    pub pressed: bool,
    pub kick: f32,
    /// How awake the music keeps it.
    pub life: f32,
}
impl Soul {
    pub fn new(kind: Eye, now: f64) -> Self {
        let pose = Pose { kind, gaze: Vec2::ZERO, open: 0., wide: 0.4, veil: 0., roll: 0., near: 0., jolt: 0. };
        Self { pose, want: Vec2::ZERO, look_at: now + 1.4, looked: now, blink_at: now + 3., blink: None, veil_at: now + 4., lid: 0., speed: 0., kick: 0., turn: (now * 71.) as usize }
    }
    fn chance(&mut self) -> f32 {
        self.turn += 1;
        super::scenery::noise(self.turn, 311)
    }
    /// Lets it live for `dt` seconds.
    pub fn live(&mut self, now: f64, dt: f32, s: &Sense) {
        let kind = self.pose.kind;
        let toward = |rate: f32| 1. - (-rate * dt).exp();
        self.speed += (s.speed - self.speed) * toward(if s.speed > self.speed { 14. } else { 1.6 });
        self.kick += (s.kick - self.kick) * toward(if s.kick > self.kick { 40. } else { 7. });
        self.pose.jolt *= (-dt * if kind == Eye::Cat { 0.9 } else { 1.7 }).exp();
        if s.pressed {
            self.pose.jolt = 1.;
            // Only some are startled by it.
            if matches!(kind, Eye::Human | Eye::Machine) && self.blink.is_none() {
                self.blink = Some(now)
            }
        }
        let near = s.pointer.map_or(0., |p| 1. - smoothstep(0.12, 0.75, p.length()));
        self.pose.near += (near - self.pose.near) * toward(5.);

        // ----- where it looks -----
        let watched = s.pointer.filter(|_| s.moved);
        let (wait, reach) = match kind {
            Eye::Human => ((1.3, 3.8), 0.75),
            Eye::Cat => ((2.2, 5.5), 0.9),
            Eye::Vampire => ((6., 11.), 0.4),
            Eye::Dragon => ((4.5, 9.), 0.8),
            Eye::Owl => ((1.8, 4.2), 1.),
            Eye::Machine => ((1.6, 3.6), 0.95),
        };
        match (kind, watched) {
            // A cat fixes one place and pounces on the next, and the head of an owl moves in jerks.
            (Eye::Cat, Some(p)) => {
                if (p - self.want).length() > 0.30 || now - self.looked > 0.75 {
                    (self.want, self.looked) = (p, now)
                }
            }
            (Eye::Owl, Some(p)) => {
                if (p - self.want).length() > 0.12 && now - self.looked > 0.42 {
                    (self.want, self.looked) = (p, now)
                }
            }
            (_, Some(p)) => self.want = p,
            // It does not look away from where it saw something last.
            (Eye::Vampire, None) if s.pointer.is_some() => (),
            _ => {
                if now > self.look_at {
                    let (a, far, t) = (self.chance() * TAU, self.chance().sqrt() * reach, self.chance());
                    // Often it comes back to the one in front of it.
                    self.want = if t < 0.34 { Vec2::ZERO } else { vec2(a.cos(), a.sin() * 0.7) * far };
                    self.look_at = now + f64::from(lerp(wait.0, wait.1, self.chance()));
                    self.looked = now
                }
            }
        }
        if watched.is_some() {
            self.look_at = now + 1.6
        }
        let g = &mut self.pose.gaze;
        match kind {
            Eye::Human => *g += (self.want - *g) * toward(13.),
            Eye::Cat => *g += (self.want - *g) * toward(24.),
            Eye::Vampire => *g += (self.want - *g) * toward(6.),
            Eye::Dragon => *g += (self.want - *g) * toward(2.3),
            Eye::Owl => *g += (self.want - *g) * toward(30.),
            Eye::Machine => {
                // A motor for each direction, and only one runs at a time.
                let step = 2.6 * dt;
                let d = self.want - *g;
                if d.x.abs() > 0.004 {
                    g.x += d.x.clamp(-step, step)
                } else {
                    g.y += d.y.clamp(-step, step)
                }
            }
        }
        let lean = match kind {
            Eye::Owl => 0.34 * self.want.x + 0.9 * self.pose.jolt * self.pose.jolt,
            Eye::Machine => self.want.x * 1.2 + self.want.y * 0.7,
            _ => 0.,
        };
        self.pose.roll += (lean - self.pose.roll) * toward(if kind == Eye::Owl { 11. } else { 5. });

        // ----- the lids -----
        let (long, pause) = match kind {
            Eye::Human => (0.27, (2.4, 6.4)),
            Eye::Cat => (1.25, (6., 12.)),
            Eye::Vampire => (0.95, (15., 28.)),
            Eye::Dragon => (1.5, (14., 24.)),
            Eye::Owl => (0.62, (3., 7.5)),
            Eye::Machine => (0.24, (4.5, 9.)),
        };
        if self.blink.is_none() && now > self.blink_at {
            self.blink = Some(now)
        }
        let mut shut = 0.;
        if let Some(from) = self.blink {
            let t = ((now - from) / long) as f32;
            // It closes faster than it opens.
            shut = smoothstep(0., 0.34, t) * (1. - smoothstep(0.46, 1., t));
            if t >= 1. {
                self.blink = None;
                let twice = kind == Eye::Human && self.chance() < 0.2;
                self.blink_at = now + if twice { 0.12 } else { f64::from(lerp(pause.0, pause.1, self.chance())) }
            }
        }
        // The other lid of the dragon comes from the side, much more often.
        let veil = if kind == Eye::Dragon {
            let t = ((now - self.veil_at) / 0.46) as f32;
            if t > 1. {
                self.veil_at = now + f64::from(lerp(3., 7., self.chance()))
            }
            smoothstep(0., 0.4, t) * (1. - smoothstep(0.5, 1., t))
        } else if kind == Eye::Machine {
            std::mem::take(&mut shut)
        } else {
            0.
        };
        self.pose.veil = veil;
        let (near, jolt, kick) = (self.pose.near, self.pose.jolt, self.kick);
        let calm = match kind {
            Eye::Human => 1. + 0.14 * jolt - 0.10 * near,
            Eye::Cat => 0.80 + 0.26 * self.speed.min(1.) + 0.22 * jolt,
            // It narrows when one comes near.
            Eye::Vampire => 0.96 - 0.42 * near + 0.30 * jolt,
            Eye::Dragon => 0.94 + 0.12 * jolt - 0.14 * near,
            Eye::Owl => 1.,
            Eye::Machine => 1.,
        };
        // While it rests it gets sleepy.
        let calm = calm * lerp(if kind == Eye::Machine { 0.8 } else { 0.5 }, 1., s.life);
        self.lid += (calm - self.lid) * toward(6.);
        self.pose.open = self.lid * (1. - shut);
        let wide = match kind {
            Eye::Human => 0.38 + 0.50 * kick + 0.2 * jolt + 0.12 * near,
            // Hunting it is nearly round, and in peace a slit.
            Eye::Cat => 0.10 + 0.75 * self.speed.min(1.) + 0.30 * kick + 0.9 * jolt,
            Eye::Vampire => 0.40 - 0.28 * near + 0.42 * kick,
            Eye::Dragon => 0.32 - 0.22 * near + 0.50 * kick + 0.3 * jolt,
            Eye::Owl => 0.40 + 0.48 * kick - 0.24 * self.speed.min(1.) + 0.3 * jolt,
            Eye::Machine => 0.38 + 0.54 * kick - 0.18 * near,
        };
        // On a kick it opens within one frame, and it closes slowly enough to be seen.
        self.pose.wide += (wide.clamp(0.02, 1.) - self.pose.wide) * toward(if wide > self.pose.wide { 48. } else { 5. })
    }
}

// ----- the picture -----

/// A cover in few pixels.
pub struct Tiny(pub Vec<[u8; 3]>);
impl Tiny {
    pub const SIDE: usize = 72;
    pub fn of(w: usize, h: usize, rgba: &[u8]) -> Self {
        let mut out = Vec::with_capacity(Self::SIDE * Self::SIDE);
        for y in 0..Self::SIDE {
            for x in 0..Self::SIDE {
                let (from, to) = ((x * w / Self::SIDE, y * h / Self::SIDE), (((x + 1) * w).div_ceil(Self::SIDE).min(w), ((y + 1) * h).div_ceil(Self::SIDE).min(h)));
                let mut sum = [0u32; 3];
                let mut n = 0;
                for row in from.1..to.1.max(from.1 + 1).min(h) {
                    for col in (from.0..to.0.max(from.0 + 1).min(w)).step_by(2) {
                        let at = 4 * (row * w + col);
                        (0..3).for_each(|k| sum[k] += u32::from(rgba[at + k]));
                        n += 1
                    }
                }
                out.push(sum.map(|v| (v / n.max(1)) as u8))
            }
        }
        Self(out)
    }
}

/// The letters as the renderer gets them, and how much of its cell each one covers.
pub struct Type {
    pub size: (u32, u32),
    pub cells: Vec<u8>,
    /// By kind, and everything at the end: how much is covered with which letter, from the least.
    palettes: Vec<Vec<(f32, u8)>>,
}
impl Type {
    pub fn new(size: (u32, u32), cells: Vec<u8>) -> Self {
        let one = (size.0 * size.1) as usize;
        let ink: Vec<f32> = cells.chunks(one).map(|c| c.iter().map(|v| f32::from(*v)).sum::<f32>() / (255. * one as f32)).collect();
        let palette = |set: &str| {
            let mut all: Vec<(f32, u8)> = if set.is_empty() {
                ink.iter().enumerate().map(|(n, v)| (*v, n as u8 + 1)).collect()
            } else {
                set.bytes().map(|b| (ink[(b - FIRST) as usize], b - FIRST + 1)).collect()
            };
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            let most = all.last().map_or(1., |l| l.0).max(0.01);
            all.iter_mut().for_each(|l| l.0 /= most);
            all
        };
        let palettes = Eye::ALL.iter().map(|e| palette(e.0.letters())).chain([palette("")]).collect();
        Self { size, cells, palettes }
    }
}

/// All that one frame needs.
pub struct Scene {
    pub letters: Arc<Type>,
    pub grid: (u32, u32),
    /// The middle of the eye and half its width, in cells and in pixels.
    pub at: (f32, f32),
    pub half: f32,
    pub pose: Pose,
    pub clock: f32,
    pub light: [f32; 3],
    /// How bright the eye is.
    pub much: f32,
    /// How many of its letters have come.
    pub there: f32,
    /// What falls from the eye of a vampire: column, length and age.
    pub tears: Vec<(f32, f32, f32)>,
    /// A cover takes the place of the eye.
    pub cover: Option<(Arc<Tiny>, f32)>,
    /// From this row on something else is there, and the letters end before it.
    pub floor: f32,
    /// Above this row are the places, and the letters begin below it.
    pub roof: f32,
    /// The lowest row of the line that dances, and its bands. The eye ends above it.
    pub line: u32,
    pub bands: [f32; BANDS],
}

fn hash(x: i32, y: i32, of: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e37_79b9) ^ (y as u32).wrapping_mul(0x85eb_ca6b) ^ of.wrapping_mul(0xc2b2_ae35);
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
    (n ^ (n >> 15)) as f32 / u32::MAX as f32
}
/// Smooth noise. With `around` it repeats after so many steps in `x`.
fn soft(x: f32, y: f32, of: u32, around: i32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3. - 2. * t);
    let (fx, fy) = (ease(x - ix), ease(y - iy));
    let (ix, iy) = (ix as i32, iy as i32);
    let at = |x: i32, y: i32| hash(if around > 0 { x.rem_euclid(around) } else { x }, y, of);
    lerp(lerp(at(ix, iy), at(ix + 1, iy), fx), lerp(at(ix, iy + 1), at(ix + 1, iy + 1), fx), fy)
}
/// Smooth noise in four sizes.
fn cloud(x: f32, y: f32, of: u32, around: i32) -> f32 {
    (0..4).map(|k| soft(x * (1 << k) as f32, y * (1 << k) as f32, of + k, around << k) * 0.5f32.powi(k as i32 + 1)).sum::<f32>() / 0.9375
}
fn bump(x: f32, wide: f32) -> f32 {
    let q = x / wide;
    (-q * q).exp()
}

/// The lids above one column.
#[derive(Clone, Copy, Default)]
struct Lids {
    up: f32,
    low: f32,
    /// Where the corners are, from 1 in the middle to 0.
    room: f32,
}
fn lids(p: &Pose, x: f32) -> Lids {
    let open = p.open;
    let s = (1. - x * x).max(0.);
    let bent = |high: f32, power: f32| high * s.powf(power);
    // The part of the way to the other lid that the lower one goes.
    let (up, low, tilt, share) = match p.kind {
        // The highest place is a little to one side.
        Eye::Human => (-bent(0.46, 0.72) - 0.03 * (x + 0.2).clamp(0., 1.) * s, bent(0.31, 0.85) + 0.02, 0., 0.16),
        Eye::Cat => (-bent(0.50, 0.60) * (1. + 0.12 * x), bent(0.40, 0.66), -0.13 * x, 0.42),
        Eye::Vampire => (-bent(0.285, 1.05) * (1. + 0.30 * x), bent(0.225, 0.80) * (1. - 0.12 * x), -0.17 * x, 0.36),
        Eye::Dragon => (-bent(0.44, 0.74), bent(0.36, 0.72), -0.06 * x, 0.40),
        Eye::Owl | Eye::Machine => {
            let r = (0.40f32 - x * x).max(0.).sqrt();
            (-r, r, 0., 0.)
        }
    };
    let meet = lerp(low, up, share);
    let shut = open.min(1.);
    // Beyond that they are torn open.
    let more = 1. + 0.5 * (open - 1.).max(0.);
    Lids { up: lerp(meet, up * more, shut) + tilt, low: lerp(meet, low * more, shut) + tilt, room: if matches!(p.kind, Eye::Owl | Eye::Machine) { (1. - x.abs() / 0.632).max(0.) } else { s } }
}

/// How bright the eye is at `x`, `y`, and how much of the color of the song that place has.
fn eye(p: &Pose, l: &Lids, x: f32, y: f32, clock: f32, px: f32) -> (f32, f32) {
    let (above, below) = (l.up - y, y - l.low);
    let inside = above < 0. && below < 0. && l.room > 0.;
    match p.kind {
        Eye::Human => {
            let lash = 0.95 * bump(above, 0.028 + px * 0.4);
            if inside {
                let (dx, dy) = (x - p.gaze.x * 0.28, y + 0.03 - p.gaze.y * 0.10);
                let r = (dx * dx + dy * dy).sqrt() / 0.335;
                let mut v = if r < 1. {
                    let pupil = lerp(0.26, 0.66, p.wide);
                    let a = dy.atan2(dx);
                    let threads = cloud(a * 44. / TAU, r * 2.2 - clock * 0.06, 5, 44);
                    let fine = soft(a * 150. / TAU, r * 3., 9, 150);
                    let v = (0.40 + 0.55 * threads + 0.30 * (fine - 0.5)) * smoothstep(pupil * 0.96, pupil * 1.16, r) * (1. - 0.72 * smoothstep(0.86, 1., r));
                    v * lerp(0.72, 1.25, smoothstep(0.5, -0.8, dy / 0.335)) + 0.35 * bump(r - pupil * 1.22, 0.09)
                } else {
                    // The white is a field of dots that does not touch the iris.
                    (0.062 + 0.10 * smoothstep(0.55, 1., x.abs()) * soft(x * 14., y * 20., 3, 0)) * smoothstep(1., 1.25, r)
                };
                v += 1.2 * bump(dx + 0.095, 0.050) * bump(dy + 0.115, 0.050) + 0.7 * bump(dx - 0.075, 0.024) * bump(dy - 0.075, 0.024);
                // The lid throws a shadow on the ball.
                v *= lerp(0.45, 1., smoothstep(0., 0.10, -above));
                return (v.max(lash * f32::from(above > -0.03)), if r < 1. { 1. } else { 0.35 });
            }
            let n = cloud(x * 5. + 3., y * 9. + 7., 17, 0);
            let v = if y < (l.up + l.low) * 0.5 {
                let hairs = soft((x + above * 1.15 * (x + 0.12)) * 30. + 200., 0., 23, 0);
                lash + 0.52 * bump(above - 0.13 - 0.05 * l.room, 0.035)
                    + 0.40 * (-above.max(0.) / 0.17).exp() * (0.55 + 0.9 * n)
                    + 0.65 * smoothstep(0.58, 0.86, hairs) * smoothstep(0.20, 0.02, above) * f32::from(above > 0.)
            } else {
                let hairs = soft((x + below * x) * 26. + 300., 0., 29, 0);
                0.62 * bump(below, 0.026 + px * 0.4) + 0.34 * (-below.max(0.) / 0.13).exp() * (0.5 + 0.9 * n) + 0.22 * bump(below - 0.15, 0.03) + 0.35 * smoothstep(0.62, 0.9, hairs) * smoothstep(0.10, 0.01, below)
            };
            let far = vec2((x.abs() - 0.9).max(0.) * 1.4, (y.abs() - 0.25).max(0.)).length();
            (v * smoothstep(1.32, 0.80, x.abs()) * smoothstep(0.62, 0.15, far), 0.25)
        }
        Eye::Cat => {
            if inside {
                let c = vec2(p.gaze.x * 0.17, -0.03 + p.gaze.y * 0.05);
                let (dx, dy) = (x - c.x, y - c.y);
                let r = (dx * dx + dy * dy).sqrt() / 0.60;
                // Two arcs that meet at the top and at the bottom.
                let tall = 0.40;
                let across = lerp(0.022, 0.36, p.wide);
                let slit = dx.abs() / (across * (1. - (dy / tall).powi(2)).max(0.02).powf(lerp(1., 0.5, p.wide)));
                let a = dy.atan2(dx);
                let threads = soft(a * 52. / TAU, r * 3.2 - clock * 0.04, 41, 52);
                let mut v = (0.34 + 0.50 * threads) * smoothstep(1.0, 1.25, slit.max(dy.abs() / tall)) * (1. - 0.8 * smoothstep(0.88, 1.03, r));
                // A bright ring around the pupil, and the light that comes back from inside.
                v += 0.55 * bump(slit - 1.5, 0.30) * smoothstep(1.02, 0.9, r) + 0.20 * p.jolt * smoothstep(1., 0., r);
                v += 1.2 * bump(dx + 0.17, 0.036) * bump(dy + 0.15, 0.055);
                v *= lerp(0.35, 1., smoothstep(0., 0.08, -above));
                return (v, 1.);
            }
            let away = above.max(below);
            // A black rim, then fur that grows away from the eye.
            let a = (y * 1.35).atan2(x);
            let hair = soft(a * 74. / TAU, away * 6. - soft(a * 20. / TAU, 0., 47, 20) * 2., 43, 74);
            let rim = bump(away - 0.012, 0.022 + px * 0.6);
            let fur = smoothstep(0.045, 0.12, away) * smoothstep(0.50, 0.06, away) * smoothstep(0.42, 0.80, hair) * 0.85;
            // The dark line that goes down from the inner corner, and the light one below it.
            let stripe = smoothstep(0.07, 0.02, (y - 0.10 - 1.05 * (-x - 0.92)).abs()) * smoothstep(-0.86, -0.98, x) * smoothstep(-1.38, -1.1, x);
            ((0.95 * rim + fur + 0.5 * stripe) * edge(x, y, 0.95, 0.42, 0.42), 0.30)
        }
        Eye::Vampire => {
            if inside {
                let c = vec2(p.gaze.x * 0.40, -0.01 + p.gaze.y * 0.08);
                let (dx, dy) = (x - c.x, y - c.y);
                let r = (dx * dx + dy * dy).sqrt() / 0.265;
                let mut v;
                let mut t = 1.;
                if r < 1. {
                    let pupil = lerp(0.12, 0.46, p.wide);
                    let a = dy.atan2(dx);
                    let threads = soft(a * 30. / TAU, r * 5. - clock * 0.5, 61, 30);
                    v = (0.46 + 0.62 * threads) * smoothstep(pupil, pupil + 0.12, r) * (1. - 0.45 * smoothstep(0.7, 1., r)) + 0.5 * bump(r - pupil - 0.12, 0.07);
                    v *= 1. + 0.5 * p.near;
                    v = v.max(0.95 * bump(r - 0.94, 0.05))
                } else {
                    // Veins come from both corners. They swell with the bass.
                    let far = (x.abs() - 0.30) / 0.7;
                    let bend = 0.10 * (soft(x * 6., y * 3., 67, 0) - 0.5);
                    let vein = |k: f32, of: u32| bump(y + bend * (1. + k) - k * 0.20 * (1. - far).max(0.) - 0.06 * (soft(x * 11., 0., of, 0) - 0.5), 0.012 + 0.010 * p.wide);
                    v = 0.55 * smoothstep(0.02, 0.8, far) * (vein(-0.8, 71) + vein(-0.2, 73) + vein(0.35, 79) + vein(0.95, 83)).min(1.);
                    t = 2.
                }
                v += 1.1 * bump(dx + 0.075, 0.026) * bump(dy + 0.075, 0.034);
                v *= lerp(0.25, 1., smoothstep(0., 0.07, -above));
                return (v, t);
            }
            let ends = smoothstep(1.55, 0.7, x.abs());
            let v = if y < (l.up + l.low) * 0.5 {
                // A heavy brow that comes down towards the nose.
                let brow = -y - (0.34 + 0.24 * x);
                let hairs = soft((x - y * 1.5) * 34., 0., 89, 0);
                bump(above, 0.030 + px * 0.6)
                    + 0.30 * (-above.max(0.) / 0.11).exp()
                    + 0.95 * smoothstep(0.09, 0.02, brow.abs()) * (0.35 + 0.65 * hairs) * smoothstep(1.15, 0.75, x.abs())
                    + 0.55 * bump(y - l.up + 0.0, 0.02) * smoothstep(0.98, 1.06, x) * smoothstep(1.4, 1.1, x)
            } else {
                // Dark hollows below, as long as nights without sleep.
                let n = soft(x * 4. + 9., y * 12., 97, 0);
                0.75 * bump(below, 0.020 + px * 0.5) + 0.42 * bump(below - 0.12 - 0.04 * l.room, 0.026) + 0.30 * bump(below - 0.23 - 0.06 * l.room, 0.035) + 0.22 * (-below.max(0.) / 0.16).exp() * (0.4 + n)
            };
            (v * ends * edge(x, y, 1., 0.52, 0.30), 0.14)
        }
        Eye::Dragon => {
            if inside {
                let c = vec2(p.gaze.x * 0.30, p.gaze.y * 0.05);
                let (dx, dy) = (x - c.x, y - c.y);
                let r = (dx * dx + (dy * 1.15).powi(2)).sqrt();
                let teeth = 0.018 * (soft(dy * 26., 0., 103, 0) - 0.5) + 0.008 * (hash((dy * 60.) as i32, 1, 107) - 0.5);
                let across = lerp(0.012, 0.14, p.wide) * (1. - (dy / 0.42).powi(2)).max(0.);
                let slit = dx.abs() + teeth - across;
                let a = dy.atan2(dx);
                // Embers run outward from the slit, faster with every kick.
                let fire = soft(a * 26. / TAU + 2. * soft(r * 5., a, 109, 0), r * 7. - clock * 0.9, 113, 26);
                let cracks = 1. - (soft(a * 60. / TAU, r * 16., 127, 60) - 0.5).abs() * 2.;
                let mut v = smoothstep(0.0, 0.035, slit) * (0.24 + 0.72 * fire * smoothstep(0.75, 0.05, r) + 0.24 * cracks.powi(4)) * lerp(1., 0.42, smoothstep(0.35, 0.95, r));
                v += 0.7 * bump(slit - 0.03, 0.022) + 0.35 * p.jolt * smoothstep(0.8, 0., r);
                v += 1.1 * bump(dx + 0.20, 0.045) * bump(dy + 0.16, 0.035);
                v *= lerp(0.3, 1., smoothstep(0., 0.09, -above));
                // The second lid comes from the inner corner.
                let film = smoothstep(0.02, -0.02, x - lerp(-1.1, 1.1, p.veil));
                let front = bump(x - lerp(-1.1, 1.1, p.veil), 0.03) * f32::from(p.veil > 0.01);
                return (lerp(v, 0.16 + 0.25 * v, film) + 0.8 * front, lerp(1., 0.4, film));
            }
            let away = above.max(below);
            // Scales in rows, each one behind the next. They are larger further out.
            let a = (y * 1.2).atan2(x) / TAU;
            let out = (away + 0.02).max(0.).powf(0.72) * 7.4;
            let line = out.floor();
            let many = 30.;
            let along = (a + 0.5) * many + 0.5 * (line as i32 & 1) as f32;
            let (u, w) = (along - along.floor() - 0.5, out - line);
            let shape = w - (1. - (u * 1.9).powi(2)).max(0.).sqrt() * 0.92;
            let own = hash((along.floor() as i32).rem_euclid(30), line as i32, 131);
            let v = (0.85 * bump(shape, 0.11) + (0.10 + 0.28 * own) * smoothstep(0.1, -0.5, shape)) * smoothstep(0.62, 0.03, away) + 0.9 * bump(away, 0.024 + px * 0.6);
            (v * edge(x, y, 1.02, 0.52, 0.42), 0.36)
        }
        Eye::Owl => {
            let (s, c) = p.roll.sin_cos();
            // The whole head turns.
            let (x, y) = (x - p.gaze.x * 0.10, y - p.gaze.y * 0.06);
            let (x, y) = (x * c + y * s, y * c - x * s);
            let r = (x * x + y * y).sqrt();
            let a = y.atan2(x);
            if r < 0.47 {
                let lid = lerp(0.50, -0.50, p.open.min(1.)) - 0.10 * (1. - (x / 0.47).powi(2));
                if y < lid {
                    let n = soft(x * 22., (y - lid) * 9., 139, 0);
                    return (0.95 * bump(y - lid, 0.022 + px * 0.6) + 0.16 + 0.30 * n, 0.25);
                }
                let (dx, dy) = (x - p.gaze.x * 0.05, y - p.gaze.y * 0.05);
                let q = (dx * dx + dy * dy).sqrt();
                let pupil = lerp(0.14, 0.38, p.wide);
                let threads = soft(a * 64. / TAU, q * 9., 149, 64);
                let mut v = smoothstep(pupil, pupil + 0.02, q) * (0.66 + 0.40 * threads) * (1. - 0.5 * smoothstep(0.40, 0.47, r));
                v += 1.2 * bump(dx + 0.13, 0.05) * bump(dy + 0.14, 0.05) + 0.6 * bump(dx - 0.12, 0.025) * bump(dy - 0.13, 0.025);
                return (v, 1.);
            }
            // A bare ring, then feathers in rows that stand around it.
            let ring = bump(r - 0.50, 0.018 + px * 0.6);
            let away = r - 0.55;
            let rows = away * 5.2;
            let line = rows.floor();
            let many = 34.;
            let along = (a / TAU + 0.5) * many + 0.5 * (line as i32 & 1) as f32;
            let (u, w) = (along - along.floor() - 0.5, rows - line);
            let quill = bump(u, 0.05) * 0.5;
            let barbs = (0.5 + 0.5 * ((w * 5. - u.abs() * 7.) * PI).cos()) * smoothstep(0.52, 0.30, u.abs() + 0.28 * w);
            let feathers = if away > 0. { (quill + 0.55 * barbs) * smoothstep(0.50, 0.02, away) * smoothstep(0., 0.12, w) } else { 0. };
            // Tufts above both sides.
            let tuft = bump(x.abs() - 0.62 - 0.55 * (-y - 0.40), 0.05) * smoothstep(0.42, 0.54, -y) * smoothstep(0.80, 0.62, -y) * 0.8;
            ((0.85 * ring + feathers + tuft) * edge(x, y, 0.9, 0.48, 0.30), 0.28)
        }
        Eye::Machine => {
            let r = (x * x + y * y).sqrt();
            let a = y.atan2(x);
            let ring = |at: f32, wide: f32| bump(r - at, wide + px * 0.5);
            // The housing stands still, and its rings turn with what it looks at.
            let ticks = |many: f32, turn: f32, part: f32| f32::from(((a / TAU + turn) * many).rem_euclid(1.) < part);
            let mut v = 0.55 * ring(0.66, 0.012) + 0.38 * smoothstep(0.585, 0.60, r) * smoothstep(0.645, 0.63, r) * ticks(72., p.roll * 0.12, 0.5);
            v += 0.85 * ring(0.55, 0.012) + 0.55 * smoothstep(0.47, 0.485, r) * smoothstep(0.53, 0.515, r) * ticks(24., -p.roll * 0.3, 0.62);
            let mut t = 0.3;
            let (dx, dy) = (x - p.gaze.x * 0.12, y - p.gaze.y * 0.12);
            let q = (dx * dx + dy * dy).sqrt();
            let around = dy.atan2(dx);
            if r < 0.46 && q < 0.33 {
                t = 1.;
                // Seven blades leave a hole, whose size is the pupil. They turn as they close.
                let hole = lerp(0.03, 0.27, p.wide) * (1. - p.veil) * p.open.clamp(0., 1.);
                let turn = around + p.roll * 0.4 + 2.2 * hole;
                let part = TAU / 7.;
                let m = (turn.rem_euclid(part)) - part * 0.5;
                let side = q * m.cos() - hole;
                let seam = q * m.sin();
                v = if side > 0. {
                    (0.10 + 0.40 * (0.5 + m / part).powi(2) + 0.85 * bump(side, 0.012 + px * 0.5) + 0.60 * bump(seam - 0.36 * side - 0.05, 0.010 + px * 0.4)) * smoothstep(0.33, 0.315, q)
                } else {
                    // Deep inside is a small light that looks for something.
                    0.75 * bump(q, 0.018 + 0.05 * p.wide) + 0.25 * bump(q - hole * 0.62, 0.012) * ticks(12., clock * 0.05, 0.5)
                };
                v += 0.9 * p.jolt * p.jolt * smoothstep(0.34, 0., q)
            } else if r < 0.46 {
                v += 0.7 * bump(q - 0.345, 0.010 + px * 0.5) + 0.03;
                t = 0.8
            }
            // Glass in front of it all.
            v += 0.55 * bump(q - 0.27, 0.020) * smoothstep(0.5, 0.1, (around + 2.25).abs()) + 0.30 * bump(q - 0.24, 0.014) * smoothstep(0.35, 0.05, (around - 0.9).abs());
            // Lines that lead to it, with a mark at their ends.
            let cross = if x.abs() > 0.74 { bump(y, 0.008 + px * 0.5) * smoothstep(1.35, 0.80, x.abs()) * 0.55 * f32::from((x.abs() * 34.) as i32 % 4 != 0) } else { 0. };
            let corner = {
                let (cx, cy) = (x.abs() - lerp(0.86, 0.76, p.near), y.abs() - lerp(0.60, 0.54, p.near));
                let on = |d: f32, along: f32| bump(d, 0.008 + px * 0.5) * f32::from((-0.10..0.012).contains(&along));
                0.85 * on(cx, cy).max(on(cy, cx))
            };
            let scan = 0.22 * bump(y - (((clock * 0.23).fract()) * 1.6 - 0.8), 0.02) * smoothstep(0.66, 0.60, r);
            ((v + cross + corner + scan).min(1.2), t)
        }
    }
}
/// Fades what is around an eye that takes `wide` and `high` over `far`.
fn edge(x: f32, y: f32, wide: f32, high: f32, far: f32) -> f32 {
    let (dx, dy) = ((x.abs() - wide).max(0.) * 1.3, (y.abs() - high).max(0.));
    smoothstep(far, far * 0.12, (dx * dx + dy * dy).sqrt())
}

/// The frame as the renderer wants it: letters, three planes of color, and the letters' own pictures.
pub fn frame(s: &Scene) -> (u32, u32, Vec<u8>) {
    let (cols, rows) = (s.grid.0 as usize, s.grid.1 as usize);
    let (cw, ch) = s.letters.size;
    let row = (s.grid.0 / cw).max(1);
    let one = (cw * ch) as usize;
    let high = 4 * s.grid.1 + (COUNT as u32).div_ceil(row) * ch;
    let mut out = vec![0u8; cols * high as usize];
    for (n, cell) in s.letters.cells.chunks(one).enumerate() {
        let (x, y) = ((n as u32 % row * cw) as usize, (4 * s.grid.1 + n as u32 / row * ch) as usize);
        for (k, line) in cell.chunks(cw as usize).enumerate() {
            let at = (y + k) * cols + x;
            out[at..at + line.len()].copy_from_slice(line)
        }
    }
    let kind = Eye::ALL.iter().position(|e| e.0 == s.pose.kind).unwrap_or(0);
    let (own, every) = (&s.letters.palettes[kind], &s.letters.palettes[Eye::ALL.len()]);
    let mut put = |x: usize, y: usize, v: f32, color: [f32; 3], set: &[(f32, u8)], restless: f32| {
        if v < 0.045 {
            return;
        }
        // A few of them change at any time. What is bright changes the most.
        let turn = (s.clock * restless + 7. * hash(x as i32, y as i32, 151)).floor() as i32;
        let want = v.min(1.).powf(0.9);
        let n = set.partition_point(|l| l.0 < want) as f32 + (hash(x as i32 + 977 * turn, y as i32, 157) - 0.5) * match s.pose.kind { Eye::Machine => 1.6, Eye::Human => 7., _ => 5. } * smoothstep(0.03, 0.3, want);
        let letter = set[(n.round().max(0.) as usize).min(set.len() - 1)].1;
        let at = y * cols + x;
        out[at] = letter;
        let hot = (v - 0.62).clamp(0., 1.) * 1.3;
        for (k, c) in color.iter().enumerate() {
            let c = lerp(*c, 1., hot.min(1.)) * lerp(0.36, 1., v.min(1.)) * lerp(0.35, 1., s.much.min(1.)) * if s.much < 0.35 { s.much / 0.35 } else { 1. };
            out[at + (k + 1) * cols * rows] = (c.clamp(0., 1.) * 255.) as u8
        }
    };
    let bone = [0.80, 0.82, 0.86];
    let blood = [lerp(s.light[0], 0.95, 0.75), s.light[1] * 0.25, s.light[2] * 0.28];
    let mix = |t: f32| -> [f32; 3] {
        if t > 1.5 { blood } else { std::array::from_fn(|k| lerp(bone[k], s.light[k], t)) }
    };
    let (sx, sy) = (cw as f32 / s.half, ch as f32 / s.half);
    // ----- the eye, or the cover of the song -----
    if s.much > 0.02 {
        let reach = (1.62 / sx, 1.02 / sy);
        let span = |at: f32, far: f32, end: usize| ((at - far).floor().max(0.) as usize, ((at + far).ceil().max(0.) as usize).min(end));
        let ((x0, x1), (y0, y1)) = (span(s.at.0, reach.0, cols), span(s.at.1, reach.1, rows));
        let above: Vec<Lids> = (x0..x1).map(|x| lids(&s.pose, (x as f32 + 0.5 - s.at.0) * sx)).collect();
        let (cover, shown) = s.cover.as_ref().map_or((None, 0.), |c| (Some(&c.0), c.1));
        let side = 0.62;
        let low = (s.line as usize).saturating_sub(2);
        for y in y0.max(s.roof.max(0.) as usize)..y1.min(low) {
            let v = (y as f32 + 0.5 - s.at.1) * sy;
            for x in x0..x1 {
                let u = (x as f32 + 0.5 - s.at.0) * sx;
                let dice = hash(x as i32, y as i32, 163);
                if dice > s.there {
                    continue;
                }
                // Every letter turns into the other picture at a moment of its own.
                let late = shown * 1.2 - dice;
                if late > 0. && cover.is_some() {
                    if u.abs() < side && v.abs() < side {
                        let to = |v: f32| (((v / side + 1.) * 0.5 * Tiny::SIDE as f32) as usize).min(Tiny::SIDE - 1);
                        let c = cover.expect("asked above").0[to(v) * Tiny::SIDE + to(u)].map(|c| f32::from(c) / 255.);
                        let light = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
                        let most = c[0].max(c[1]).max(c[2]).max(0.08);
                        put(x, y, 0.10 + 0.80 * light.powf(0.8) + if late < 0.12 { 0.4 } else { 0. }, c.map(|c| c / most), every, 1.6)
                    }
                    continue;
                }
                let (value, tint) = eye(&s.pose, &above[x - x0], u, v, s.clock, sy * 0.5);
                put(x, y, value * smoothstep(0., 3., (s.floor - y as f32).min(y as f32 + 1. - s.roof)), mix(tint), own, 1.1)
            }
        }
        for (x, long, age) in &s.tears {
            // It runs down in letters, brightest at its end, and dries from above.
            let u = (*x + 0.5 - s.at.0) * sx;
            let from = s.at.1 + lids(&s.pose, u).low / sy;
            let head = from + long * smoothstep(0., 0.75, *age);
            let tail = from + long * smoothstep(0.35, 1., *age);
            for y in tail.max(0.) as usize..(head.max(0.) as usize + 1).min(low) {
                let near = 1. - ((head - y as f32) / long).clamp(0., 1.);
                put((*x).max(0.) as usize % cols, y, 0.25 + 0.75 * near * near, blood, own, 9.)
            }
        }
    }
    // ----- the line that dances -----
    for x in 0..cols {
        let u = ((x as f32 + 0.5) / cols as f32 * 2. - 1.).abs();
        let at = u * (BANDS - 1) as f32;
        let n = at as usize;
        let level = lerp(s.bands[n], s.bands[(n + 1).min(BANDS - 1)], at - n as f32);
        let ends = smoothstep(1., 0.86, u);
        for k in 0..3 {
            let v = ((level * 3.1 - k as f32).clamp(0., 1.) * 0.95 + if k == 0 { 0.14 } else { 0. }) * ends;
            let y = (s.line as usize).wrapping_sub(k);
            if y < rows && v > 0.045 {
                let set = every;
                let want = v.powf(0.9);
                let n = set.partition_point(|l| l.0 < want) as f32 + (hash(x as i32 + 977 * (s.clock * 5.) as i32, y as i32, 167) - 0.5) * 4. * smoothstep(0.15, 0.4, want);
                let cell = y * cols + x;
                out[cell] = set[(n.round().max(0.) as usize).min(set.len() - 1)].1;
                for (c, own) in s.light.iter().enumerate() {
                    out[cell + (c + 1) * cols * rows] = ((lerp(*own, 1., 0.25 + 0.4 * v) * lerp(0.30, 1., v)).clamp(0., 1.) * 255.) as u8
                }
            }
        }
    }
    (s.grid.0, high, out)
}

/// How many letters a row of `sketch` has.
pub const SKETCH: usize = 62;
/// The human eye for the small picture of the theme, looking to one of six sides. Every row comes in
/// three parts that lie on each other: the skin, the iris and what is bright.
pub fn sketch(look: usize) -> &'static [[String; 3]] {
    const LINES: usize = 14;
    const INK: &[u8] = b".',:;~+=xvYkZ8W@";
    static DRAWN: [std::sync::OnceLock<Vec<[String; 3]>>; 6] = [const { std::sync::OnceLock::new() }; 6];
    let look = look.min(5);
    DRAWN[look].get_or_init(|| {
        let pose = Pose { kind: Eye::Human, gaze: vec2(-0.5 + 0.2 * look as f32, 0.), open: 1., wide: 0.42, veil: 0., roll: 0., near: 0., jolt: 0. };
        (0..LINES)
            .map(|y| {
                let mut row = [String::new(), String::new(), String::new()];
                for x in 0..SKETCH {
                    let u = ((x as f32 + 0.5) / SKETCH as f32 - 0.5) * 2.5;
                    let v = ((y as f32 + 0.5) / LINES as f32 - 0.55) * 1.06;
                    let (value, share) = eye(&pose, &lids(&pose, u), u, v, 3., 0.035);
                    if value < 0.05 {
                        continue;
                    }
                    let part = if value > 0.78 { 2 } else { usize::from(share > 0.9) };
                    let n = value.min(1.) * (INK.len() - 1) as f32 + 2.4 * (hash(x as i32, y as i32, 191) - 0.5) * f32::from(value > 0.2);
                    // Nothing but spaces stands before a letter.
                    row[part].extend(std::iter::repeat_n(' ', x - row[part].len()));
                    row[part].push(INK[(n.round().max(0.) as usize).min(INK.len() - 1)] as char)
                }
                row
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    /// How long one frame takes on the thread of the eye: `cargo test --release -- --ignored --nocapture eyes::`
    #[test]
    #[ignore = "measures"]
    fn cost() {
        let size = (9, 18);
        let cells = (0..COUNT * 162).map(|n| ((n / 162) * 255 / COUNT) as u8).collect();
        let letters = Arc::new(Type::new(size, cells));
        for (kind, name) in Eye::ALL {
            let pose = Pose { kind, gaze: vec2(0.2, 0.1), open: 1., wide: 0.4, veil: 0., roll: 0.1, near: 0., jolt: 0. };
            let mut s = Scene { letters: letters.clone(), grid: (285, 89), at: (142., 38.), half: 600., pose, clock: 3., light: [0.9, 0.4, 0.3], much: 1., there: 1., tears: Vec::new(), cover: None, floor: 89., roof: 0., line: 80, bands: [0.5; BANDS] };
            let from = std::time::Instant::now();
            for n in 0..50 {
                s.clock = n as f32 * 0.04;
                std::hint::black_box(frame(&s));
            }
            println!("{name}: {:.2} ms", from.elapsed().as_secs_f32() * 20.)
        }
    }
}
