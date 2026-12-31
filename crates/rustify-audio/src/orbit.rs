//! The song in 8D: both of its sides move around the head like two speakers on a carousel.
//!
//! What tells the ear where a sound is, is when it arrives, how loud, and how much of its treble the head
//! takes away. Each speaker reaches each ear with its own delay, level and shade. The bass stays in the
//! middle, where it is felt, and a little room around it all moves the sound out of the head.
use crate::eq::DelayLine;
use std::f32::consts::{PI, TAU};

/// The way from one ear around to the other, in seconds.
const HEAD: f32 = 0.00066;
/// How far the two sides of the song stand from the middle of it.
const APART: f32 = 0.55;
/// Below this the sound stays where it is, in Hz.
const BASS: f32 = 130.;
/// How often in a second the way to the ears is worked out anew.
const STEPS: f32 = 1500.;
/// Two echoes of the room, in seconds.
const ROOM: [f32; 2] = [0.0231, 0.0317];

/// The way from one speaker to one ear.
#[derive(Clone, Copy, Default)]
struct Way {
    delay: f32,
    level: f32,
    /// How much of a change the shade of the head lets through at once. 1 is no shade.
    open: f32,
}
impl Way {
    /// From a speaker at `angle`, 0 being in front and going to the right, to the left or right ear.
    fn new(angle: f32, right: bool, fs: f32) -> Self {
        let (side, front) = angle.sin_cos();
        let near = if right { side } else { -side };
        // Behind the head the ears themselves are in the way.
        let behind = (-front).max(0.);
        let cutoff = 2100. * (8.5f32).powf(near * 0.5 + 0.5) * (1. - 0.42 * behind);
        Self {
            delay: 1. + HEAD * fs * 0.5 * (1. - near),
            level: (0.5 + 0.41 * near).sqrt() * (1. - 0.1 * behind),
            open: 1. - (-TAU * cutoff.min(fs * 0.45) / fs).exp(),
        }
    }
    fn toward(self, to: Self, t: f32) -> Self {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Self { delay: l(self.delay, to.delay), level: l(self.level, to.level), open: l(self.open, to.open) }
    }
}

pub(crate) struct Orbit {
    fs: f32,
    /// Turns per second, and what they are on their way to.
    speed: f32,
    pub(crate) wanted: f32,
    pub(crate) angle: f32,
    /// How much of the song goes through it.
    pub(crate) mix: f32,
    ramp: f32,
    every: u32,
    n: u32,
    from: [[Way; 2]; 2],
    to: [[Way; 2]; 2],
    shade: [[f32; 2]; 2],
    bass: [f32; 2],
    low: f32,
    lines: [DelayLine; 2],
    room: [DelayLine; 2],
    damp: [f32; 2],
}
impl Orbit {
    pub(crate) fn new(fs: f32, wanted: f32, angle: f32) -> Self {
        let mut o = Self {
            fs,
            speed: wanted,
            wanted,
            angle,
            mix: if wanted > 0. { 1. } else { 0. },
            ramp: 1. - (-1. / (0.16 * fs)).exp(),
            every: (fs / STEPS).round().max(1.) as u32,
            n: 0,
            from: Default::default(),
            to: Default::default(),
            shade: Default::default(),
            bass: [0.; 2],
            low: 1. - (-TAU * BASS / fs).exp(),
            // Nothing is kept for it until it is wanted.
            lines: Default::default(),
            room: Default::default(),
            damp: [0.; 2],
        };
        o.ready();
        o.to = o.ways();
        o.from = o.to;
        o
    }
    fn ways(&self) -> [[Way; 2]; 2] {
        [-APART, APART].map(|at| [false, true].map(|right| Way::new(self.angle + at, right, self.fs)))
    }
    fn ready(&mut self) {
        if self.wanted > 0. && self.lines[0].is_empty() {
            self.lines = std::array::from_fn(|_| DelayLine::new((self.fs * HEAD).ceil() as usize + 4));
            self.room = std::array::from_fn(|n| DelayLine::new((self.fs * ROOM[n]).ceil() as usize + 4))
        }
    }
    pub(crate) fn want(&mut self, speed: f32) {
        self.wanted = speed;
        if speed > 0. && self.mix <= 0. {
            self.speed = speed
        }
        self.ready()
    }
    pub(crate) fn idle(&self) -> bool {
        self.mix <= 0. && self.wanted <= 0.
    }
    #[inline]
    pub(crate) fn run(&mut self, l: &mut f32, r: &mut f32) {
        if self.idle() {
            return;
        }
        let on = if self.wanted > 0. { 1. } else { 0. };
        self.mix += (on - self.mix) * self.ramp;
        if (on - self.mix).abs() < 0.0004 {
            self.mix = on
        }
        if self.n == 0 {
            self.from = self.to;
            if self.wanted > 0. {
                self.speed += (self.wanted - self.speed) * 0.002
            }
            self.angle = (self.angle + TAU * self.speed * self.every as f32 / self.fs) % TAU;
            self.to = self.ways()
        }
        self.n += 1;
        let t = self.n as f32 / self.every as f32;
        if self.n == self.every {
            self.n = 0
        }
        let dry = [*l, *r];
        let mut out = [0.; 2];
        let mut air = 0.;
        for side in 0..2 {
            self.bass[side] += (dry[side] - self.bass[side]) * self.low;
            let high = dry[side] - self.bass[side];
            air += high * 0.5;
            self.lines[side].write(high);
            for ear in 0..2 {
                let way = self.from[side][ear].toward(self.to[side][ear], t);
                let heard = self.lines[side].read(way.delay);
                let shade = &mut self.shade[side][ear];
                *shade += (heard - *shade) * way.open;
                out[ear] += *shade * way.level
            }
        }
        let bass = (self.bass[0] + self.bass[1]) * 0.5;
        for ear in 0..2 {
            let back = self.room[ear].read(self.fs * ROOM[ear]);
            self.damp[ear] += (back - self.damp[ear]) * 0.35;
            self.room[ear].write(air + self.damp[ear] * 0.42);
            out[ear] += bass + self.damp[ear] * 0.17
        }
        *l = dry[0] + (out[0] - dry[0]) * self.mix;
        *r = dry[1] + (out[1] - dry[1]) * self.mix;
        // A number too small to hear costs the processor much more than others.
        for v in self.bass.iter_mut().chain(&mut self.damp).chain(self.shade.iter_mut().flatten()) {
            if v.abs() < 1e-20 {
                *v = 0.
            }
        }
        if self.idle() {
            self.lines = Default::default();
            self.room = Default::default();
            self.shade = Default::default();
            self.bass = [0.; 2];
            self.damp = [0.; 2]
        }
    }
}

/// The angle as it is kept for the picture and for the next song.
pub(crate) fn pack(angle: f32) -> u32 {
    angle.to_bits()
}
pub(crate) fn unpack(bits: u32) -> f32 {
    let a = f32::from_bits(bits);
    if a.is_finite() { a.rem_euclid(2. * PI) } else { 0. }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f32 = 48_000.;

    /// Loudness of both ears over `seconds` of a tone, from what `o` makes of it.
    fn heard(o: &mut Orbit, hz: f32, seconds: f32) -> [f32; 2] {
        let n = (FS * seconds) as usize;
        let mut sum = [0f32; 2];
        for i in 0..n {
            let x = (TAU * hz * i as f32 / FS).sin() * 0.3;
            let (mut l, mut r) = (x, x);
            o.run(&mut l, &mut r);
            assert!(l.is_finite() && r.is_finite() && l.abs() < 1. && r.abs() < 1.);
            sum[0] += l * l;
            sum[1] += r * r
        }
        sum.map(|s| (s / n as f32).sqrt())
    }

    #[test]
    fn it_goes_from_one_ear_to_the_other() {
        for (angle, near) in [(PI * 0.5, 1), (PI * 1.5, 0)] {
            let mut o = Orbit::new(FS, 0.0001, angle);
            let e = heard(&mut o, 2500., 0.5);
            assert!(e[near] > 2.5 * e[1 - near], "{angle}: {e:?}")
        }
        // The echoes of the room raise one tone here and another there, so it takes some of them.
        let mut all = [0.; 2];
        for hz in [400., 730., 1100., 1650., 2500., 3300., 4700., 6100.] {
            let e = heard(&mut Orbit::new(FS, 0.0001, 0.), hz, 0.5);
            all = [all[0] + e[0], all[1] + e[1]]
        }
        assert!((all[0] / all[1] - 1.).abs() < 0.06, "in front both hear the same: {all:?}");
    }

    #[test]
    fn the_bass_stays_in_the_middle_and_the_song_as_loud() {
        let plain = 0.3 / 2f32.sqrt();
        let mut o = Orbit::new(FS, 0.0001, PI * 0.5);
        let e = heard(&mut o, 45., 0.5);
        assert!((e[0] / e[1] - 1.).abs() < 0.35, "{e:?}");
        let mut o = Orbit::new(FS, 0.5, 0.);
        let e = heard(&mut o, 900., 4.);
        let both = ((e[0] * e[0] + e[1] * e[1]) * 0.5).sqrt();
        assert!((0.7..1.3).contains(&(both / plain)), "{both} {plain}");
    }

    #[test]
    fn a_turn_takes_as_long_as_it_says() {
        let mut o = Orbit::new(FS, 0.125, 0.);
        heard(&mut o, 500., 4.);
        assert!((o.angle - PI).abs() < 0.02, "{}", o.angle);
    }

    #[test]
    fn it_leaves_the_song_alone_when_off_and_makes_no_clicks() {
        let mut o = Orbit::new(FS, 0., 1.);
        assert!(o.idle() && o.lines[0].is_empty());
        o.want(0.125);
        let mut last = 0f32;
        let mut most = 0f32;
        for i in 0..144_000 {
            if i == 48_000 {
                o.want(0.)
            }
            let x = (TAU * 300. * i as f32 / FS).sin() * 0.3;
            let (mut l, mut r) = (x, x);
            o.run(&mut l, &mut r);
            most = most.max((l - last).abs());
            last = l
        }
        // The tone itself moves by 0.012 from one sample to the next.
        assert!(most < 0.022, "{most}");
        assert!(o.idle(), "{}", o.mix);
        let (mut l, mut r) = (0.2, -0.1);
        o.run(&mut l, &mut r);
        assert_eq!((l, r), (0.2, -0.1));
    }

    #[test]
    #[ignore = "says what it costs"]
    fn orbit_cost() {
        let mut o = Orbit::new(FS, 0.125, 0.);
        let from = std::time::Instant::now();
        let mut sum = 0.;
        for i in 0..(FS as usize * 60) {
            let (mut l, mut r) = ((i % 97) as f32 * 0.005, (i % 53) as f32 * 0.006);
            o.run(&mut l, &mut r);
            sum += l + r
        }
        println!("a minute of sound takes {:?} ({sum})", from.elapsed());
    }
}
