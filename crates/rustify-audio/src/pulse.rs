//! Finds the beat in the sound that plays, so that pictures can move on it.
//!
//! Sudden rises of the bass, and a little of the treble, make a curve of
//! strokes. The distance at which that curve repeats is the tempo, which says
//! when a beat may come. It is shown the moment its stroke is heard, so nothing
//! moves once the bass has stopped and the first stroke counts right away.
use crate::eq::EqShared;
use crate::spectrum::CAP;
use std::sync::atomic::Ordering;

/// Steps of the curve per second.
const RATE: usize = 100;
/// Seven seconds of it.
const LONG: usize = 7 * RATE;
/// 60 to 180 beats a minute, as steps between two beats.
const FAST: f32 = 33.3;
const SLOW: f32 = 100.;
/// Steps of the quick ear per second, for the moment a stroke starts.
const QUICK: usize = 400;
/// A stroke may come this much earlier or later than expected, in steps.
const EARLY: f64 = 7.;
const LATER: f64 = 5.;
/// A stroke shows in the curve this many steps after it began.
const LATE: f64 = 2.;

/// One beat, to be shown now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    /// 0 to 1.
    pub strength: f32,
    /// Seconds until the next one is expected.
    pub period: f32,
}

pub struct Pulse {
    last: usize,
    started: bool,
    low: [f32; 2],
    /// Up to where the body of a kick reaches, for the quick ear.
    body: [f32; 2],
    high: f32,
    energy: [f32; 2],
    filled: usize,
    recent: [[f32; 3]; 2],
    peak: [f32; 2],
    level: [[f32; 3]; 2],
    /// Strokes, the newest one last.
    curve: Vec<f32>,
    step: u64,
    period: f32,
    next: f64,
    steady: bool,
    doubts: u8,
    /// Step of the last beat that was shown.
    shown: u64,
    /// Beats shown without knowing the tempo.
    guesses: u8,
    ear: [Ear; 3],
    strokes: Strokes,
    /// The start of a kick clicks a few milliseconds before its bass is up.
    click: f32,
    heard: usize,
}

impl Default for Pulse {
    fn default() -> Self {
        Self {
            last: 0,
            started: false,
            low: [0.; 2],
            body: [0.; 2],
            high: 0.,
            energy: [0.; 2],
            filled: 0,
            recent: [[0.; 3]; 2],
            peak: [1e-6; 2],
            level: [[0.; 3]; 2],
            curve: vec![0.; LONG],
            step: 0,
            period: 50.,
            next: 0.,
            steady: false,
            doubts: 0,
            shown: 0,
            guesses: 0,
            ear: Default::default(),
            strokes: Default::default(),
            click: 0.,
            heard: 0,
        }
    }
}

/// Every stroke of the song, not only the kicks: snares, claps, notes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Strokes {
    /// Counts them.
    pub count: u32,
    /// How strong the newest one is, 0 to 1. It still grows while the stroke
    /// rises.
    pub strength: f32,
    /// Steps of the quick ear since it began.
    age: u32,
}
impl Strokes {
    /// `rise` is how much louder it just became.
    fn hear(&mut self, rise: f32) {
        self.age = self.age.saturating_add(1);
        let seconds = self.age as f32 / QUICK as f32;
        if self.count > 0 && seconds < 0.04 {
            self.strength = self.strength.max(rise.min(1.));
            return;
        }
        // Right after a stroke only a stronger one counts, so that neither its
        // tail nor a roll of the drums fills the paper.
        if seconds > 0.10 && rise > 0.17 + 1.1 * self.strength * (-seconds / 0.07).exp() {
            *self = Self { count: self.count.wrapping_add(1), strength: rise.min(1.), age: 0 };
        }
    }
}

/// Follows the loudness of one part of the sound without delay.
#[derive(Default)]
struct Ear {
    now: f32,
    most: f32,
    past: [f32; 24],
}
impl Ear {
    fn hear(&mut self, x: f32, fall: f32) {
        self.now = (self.now * fall).max(x.abs());
    }
    /// How far it is above what was there 30 to 60 ms ago, and where it
    /// stands, both as parts of the loudest lately. A bass takes a while to
    /// rise, and a deep tone swings by itself, which is no stroke.
    fn rise(&mut self) -> (f32, f32) {
        self.most = (self.most * 0.9996).max(self.now).max(6e-3);
        let before = self.past[12..].iter().copied().fold(0., f32::max);
        self.past.rotate_right(1);
        self.past[0] = self.now;
        ((self.now - before).max(0.) / self.most, self.now / self.most)
    }
}

impl Pulse {
    /// The newest stroke of any kind.
    pub fn strokes(&self) -> Strokes {
        self.strokes
    }

    /// Listens to what was played since the last call.
    pub fn read(&mut self, eq: &EqShared) -> Option<Beat> {
        let tap = &eq.tap;
        tap.lease.store(24, Ordering::Relaxed);
        let head = tap.head.load(Ordering::Acquire);
        if !self.started {
            self.started = true;
            self.last = head;
        }
        // After a gap start with what is still there.
        let new = head.wrapping_sub(self.last).min(CAP - 512);
        self.last = head;
        let rate = eq.sample_rate() as f32;
        let falls = [0.022, 0.006, 0.012].map(|s: f32| (-1. / (s * rate)).exp());
        let mut beat = None;
        for i in 0..new {
            let bits = tap.ring[head.wrapping_sub(new).wrapping_add(i) % CAP].load(Ordering::Relaxed);
            let x = (f32::from_bits(bits as u32) + f32::from_bits((bits >> 32) as u32)) * 0.5;
            beat = self.hear(if x.is_finite() { x } else { 0. }, rate, falls).or(beat);
        }
        beat
    }

    fn hear(&mut self, x: f32, rate: f32, falls: [f32; 3]) -> Option<Beat> {
        let slope = |hz: f32| 1. - (-std::f32::consts::TAU * hz / rate).exp();
        self.low[0] += (x - self.low[0]) * slope(140.);
        self.low[1] += (self.low[0] - self.low[1]) * slope(140.);
        self.body[0] += (x - self.body[0]) * slope(220.);
        self.body[1] += (self.body[0] - self.body[1]) * slope(220.);
        self.high += (x - self.high) * slope(2500.);
        self.energy[0] += self.low[1] * self.low[1];
        self.energy[1] += (x - self.high) * (x - self.high);
        self.ear[0].hear(self.body[1], falls[0]);
        self.ear[1].hear(x - self.high, falls[1]);
        self.ear[2].hear(self.high - self.body[1], falls[2]);
        self.heard += 1;
        let mut beat = None;
        if self.heard >= rate as usize / QUICK {
            self.heard = 0;
            beat = self.stroke();
        }
        self.filled += 1;
        if self.filled < rate as usize / RATE {
            return beat;
        }
        let n = std::mem::take(&mut self.filled) as f32;
        let energy = std::mem::take(&mut self.energy).map(|e| e / n);
        self.stride(energy);
        beat
    }

    /// One step of the curve.
    fn stride(&mut self, energy: [f32; 2]) {
        let mut stroke = 0.;
        for (b, weight) in [(0, 1.), (1, 0.3)] {
            self.recent[b].rotate_right(1);
            self.recent[b][0] = energy[b];
            let mean = self.recent[b].iter().sum::<f32>() / 3.;
            self.peak[b] = (self.peak[b] * 0.9975).max(mean).max(1e-6);
            let level = (mean / self.peak[b]).sqrt();
            stroke += weight * (level - self.level[b][1]).max(0.);
            self.level[b].rotate_right(1);
            self.level[b][0] = level;
        }
        self.curve.rotate_left(1);
        self.curve[LONG - 1] = stroke;
        self.step += 1;
        if self.step.is_multiple_of(25) && self.step > 2 * RATE as u64 {
            self.find_tempo();
        }
        // The count goes on through a part without beats.
        while self.steady && self.step as f64 > self.next + LATER {
            self.next += self.period as f64;
        }
    }

    /// Looks for a stroke that has just started.
    fn stroke(&mut self) -> Option<Beat> {
        let (bass, level) = self.ear[0].rise();
        let (click, high) = self.ear[1].rise();
        let middle = self.ear[2].rise();
        // Held chords swell a little by themselves. Hats are quick and many,
        // and only count when they stand out.
        let clear = |(rise, level): (f32, f32)| if rise > 0.24 * level { rise } else { 0. };
        self.strokes.hear(clear((bass, level)).max(clear(middle)).max(clear((click, high)) * 0.6));
        // Hiss has a little of every tone. A kick is mostly bass.
        let heavy = self.ear[0].now > 0.25 * self.ear[1].now;
        self.click = click.max(self.click * 0.95);
        let now = self.step as f64;
        let quiet = (self.step - self.shown) as f64;
        let gap = self.period as f64;
        let expected = self.steady && now > self.next - EARLY && quiet > gap * 0.6;
        // A kick is a click and then a bass that rises. Hats have no bass, a
        // bass line has no click. Only a very deep one out of the quiet may
        // come without.
        let kick = |click: f32, rise: f32, alone: f32| {
            bass > alone || bass > rise && self.click > click
        };
        let show = heavy && if expected {
            level > 0.3 && kick(0.25, 0.08, 0.35)
        } else {
            // After many strokes that make no tempo, it takes more.
            if self.steady || quiet > 3. * RATE as f64 {
                self.guesses = 0;
            }
            let since = if self.steady { gap * 1.4 } else { 26. };
            quiet > since && if self.guesses > 9 { kick(0.5, 0.25, 0.7) } else { kick(0.35, 0.08, 0.6) }
        };
        if !show {
            return None;
        }
        self.shown = self.step;
        self.guesses = self.guesses.saturating_add(1);
        if self.steady {
            // The stroke was the expected one, or the count starts over here.
            let base = if expected { self.next } else { now };
            self.next = base + gap;
        }
        Some(Beat {
            strength: (0.45 + 0.55 * level).min(1.),
            period: if self.steady { self.period / RATE as f32 } else { 0.45 },
        })
    }

    fn around(&self, at: f32, reach: isize) -> f32 {
        let at = at.round() as isize;
        (at - reach..=at + reach)
            .filter(|&i| i >= 0 && i < LONG as isize)
            .map(|i| self.curve[i as usize])
            .fold(0., f32::max)
    }

    fn find_tempo(&mut self) {
        // Newer strokes count more, so a new song is understood soon.
        let mean = self.curve.iter().sum::<f32>() / LONG as f32;
        let x: Vec<f32> = self
            .curve
            .iter()
            .enumerate()
            .map(|(i, v)| (v - mean) * 0.9975f32.powi((LONG - i) as i32))
            .collect();
        let alike: Vec<f32> = (0..=(4. * SLOW) as usize + 1)
            .map(|d| x[d..].iter().zip(&x).map(|(a, b)| a * b).sum::<f32>())
            .collect();
        if alike[0] < 1e-4 {
            self.steady = false;
            return;
        }
        let at = |d: f32| {
            let i = d as usize;
            alike[i] + (alike[i + 1] - alike[i]) * d.fract()
        };
        let score = |p: f32| {
            let same = (at(p) + at(2. * p) + at(3. * p) + 0.7 * at(4. * p)) / 3.7;
            // Beats lie on the repeats, not half way between them.
            (same - 0.35 * at(1.5 * p).max(0.)) / alike[0]
        };
        let (mut best, mut most) = (self.period, f32::MIN);
        let mut p = FAST;
        while p <= SLOW {
            // People clap along at about two beats a second.
            let taste = (-0.5 * ((p / 50.).log2() / 0.8).powi(2)).exp();
            let habit = if self.steady && (p / self.period - 1.).abs() < 0.04 { 1.25 } else { 1. };
            let v = score(p) * taste * habit;
            if v > most {
                (best, most) = (p, v);
            }
            p += 0.2;
        }
        let sure = score(best);
        let was = self.steady;
        self.steady = sure > if was { 0.07 } else { 0.13 };
        if !self.steady {
            self.doubts = 0;
            return;
        }
        // Where in time the beats lie.
        let (mut phase, mut most) = (0., -1.);
        for q in 0..best as usize {
            let on: f32 = (0..9)
                .map(|k| {
                    let i = LONG as f32 - 1. - q as f32 - k as f32 * best;
                    if i < 1. { 0. } else { 0.86f32.powi(k) * self.around(i, 1) }
                })
                .sum();
            if on > most {
                (phase, most) = (q as f64, on);
            }
        }
        let p = best as f64;
        let now = self.step as f64;
        let mut next = now - phase - LATE + p;
        while next <= now {
            next += p;
        }
        let new_song = (best / self.period - 1.).abs() > 0.08;
        self.period = if was && !new_song { self.period + (best - self.period) * 0.4 } else { best };
        let mut off = (next - self.next) % p;
        if off > p * 0.5 {
            off -= p;
        } else if off < -p * 0.5 {
            off += p;
        }
        // Small errors are pulled straight. A large one has to last.
        if !was || new_song || self.doubts >= 3 {
            self.next = next;
            self.doubts = 0;
        } else if off.abs() < p * 0.16 {
            self.next += off * 0.5;
            self.doubts = 0;
        } else {
            self.doubts += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HZ: usize = 48000;

    struct Noise(u32);
    impl Noise {
        fn next(&mut self) -> f32 {
            self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
            self.0 as f32 / u32::MAX as f32 * 2. - 1.
        }
    }

    /// Plays `song`, a function of the time in seconds, and returns the times
    /// at which beats are shown. Sound arrives in blocks of 10 ms.
    fn shown(seconds: f32, mut song: impl FnMut(f64) -> f32) -> Vec<f64> {
        let eq = EqShared::new();
        let hz = eq.sample_rate() as usize;
        assert!(hz == HZ || hz == 44100);
        let mut pulse = Pulse::default();
        pulse.read(&eq);
        let mut out = Vec::new();
        let block = hz / 100;
        for b in 0..(seconds * 100.) as usize {
            for i in 0..block {
                let x = song((b * block + i) as f64 / hz as f64);
                eq.tap.push(&[x, x]);
            }
            if pulse.read(&eq).is_some() {
                out.push((b + 1) as f64 / 100.);
            }
        }
        out
    }
    fn hit(t: f64, hz: f64, fall: f64) -> f32 {
        if t < 0. { 0. } else { ((-t * fall).exp() * (t * hz * std::f64::consts::TAU).sin()) as f32 }
    }

    /// Kicks on the beat, snares on every second one, hats between them and a
    /// bass that plays off the beat.
    fn band(bpm: f64, quiet: f32) -> impl FnMut(f64) -> f32 {
        let mut noise = Noise(7);
        let beat = 60. / bpm;
        move |t| {
            let n = noise.next();
            let on = t % beat;
            let snare = ((t + beat) % (2. * beat)) - 0.;
            let hat = t % (beat * 0.5);
            let bass_at = (t + beat * 0.25) % (beat * 1.5);
            quiet
                * (0.6 * hit(on, 55., 14.)
                    + 0.25 * n * (-snare * 18.).exp() as f32
                    + 0.08 * n * (-hat * 60.).exp() as f32
                    + 0.18 * hit(bass_at, 82., 5.)
                    + 0.03 * n)
        }
    }

    #[test]
    fn beats_lie_on_the_kicks() {
        for (bpm, quiet) in [(84., 1.), (100., 0.05), (120., 0.5), (128., 1.), (140., 0.3)] {
            let beat = 60. / bpm;
            let late: Vec<f64> = shown(16., band(bpm, quiet)).into_iter().filter(|t| *t > 6.).collect();
            let expected = 10. / beat;
            assert!((late.len() as f64 - expected).abs() < 2.1, "{bpm}: {} beats, not {expected}", late.len());
            for t in &late {
                let off = (t / beat - (t / beat).round()) * beat;
                assert!(off.abs() < 0.04, "{bpm}: a beat is {off:.3} s off at {t}");
            }
        }
    }

    #[test]
    fn the_count_survives_missing_kicks_and_follows_a_new_song() {
        // Every fourth kick is missing.
        let song = |t: f64| if (t / 0.5) as usize % 4 == 3 { 0. } else { 0.6 * hit(t % 0.5, 55., 14.) };
        let times = shown(12., song);
        let late: Vec<f64> = times.into_iter().filter(|t| *t > 6.).collect();
        assert!((8..=10).contains(&late.len()), "{late:?}");
        for t in late {
            let n = (t / 0.5).round();
            assert!((t - n * 0.5).abs() < 0.04 && n as usize % 4 != 3, "nothing is shown without a kick: {t}");
        }

        let (mut first, mut second) = (band(120., 1.), band(96., 1.));
        let times = shown(24., |t| if t < 10. { first(t) } else { second(t - 10.) });
        let beat = 60. / 96.;
        let late: Vec<f64> = times.into_iter().filter(|t| *t > 18.).map(|t| t - 10.).collect();
        assert!(late.len() >= 8, "{late:?}");
        for t in late {
            let off = (t / beat - (t / beat).round()) * beat;
            assert!(off.abs() < 0.05, "{off:.3} s off at {t}");
        }
    }

    #[test]
    fn noise_and_silence_have_no_beat() {
        assert!(shown(10., |_| 0.).is_empty());
        let mut noise = Noise(3);
        let times = shown(20., |_| noise.next() * 0.2);
        assert!(times.is_empty(), "{times:?}");
        // A deep rumble without any rhythm may be mistaken now and then.
        let (mut noise, mut deep) = (Noise(9), 0.);
        let times = shown(20., |_| {
            deep += (noise.next() - deep) * 0.02;
            deep * 2.
        });
        let later = times.iter().filter(|t| **t > 5.5).count();
        assert!(later <= 8, "{later} {times:?}");
    }

    /// Distorted kicks with a long tail, 150 a minute.
    fn hard(t: f64) -> f32 {
        let b = t % 0.4;
        let turns = 50. * b + 6. * (1. - (-b * 40.).exp());
        (((turns * std::f64::consts::TAU).sin() * 2.5).tanh() * (-b * 2.2).exp() * 0.7) as f32
    }

    #[test]
    fn only_kicks_count_not_hats_or_a_held_bass() {
        // Kicks from 0 to 8 s. Hats, snares and a held bass go on without them.
        let mut noise = Noise(11);
        let times = shown(14., |t| {
            let n = noise.next();
            let kick = if t < 8. { 0.6 * hit(t % 0.4, 55., 14.) } else { 0. };
            let held = 0.2 * (t * 65. * std::f64::consts::TAU).sin() as f32;
            let hat = 0.1 * n * (-(t % 0.2) * 60.).exp() as f32;
            let snare = 0.2 * n * (-((t + 0.4) % 0.8) * 18.).exp() as f32;
            kick + held + hat + snare
        });
        let with = times.iter().filter(|t| (4.0..7.95).contains(*t)).count();
        assert!((9..=10).contains(&with), "{with}: {times:?}");
        assert!(!times.iter().any(|t| *t > 8.05), "{times:?}");
    }

    #[test]
    fn a_bass_preset_changes_nothing_about_the_timing() {
        // Bass Booster, then every bass slider at its end, into the limiter.
        for gains in [[5., 4., 3., 1., 0., 0.], [6., 6., 6., 0., 0., 0.]] {
            for volume in [1., 0.15] {
                let eq = std::sync::Arc::new(EqShared::new());
                eq.configure(crate::eq::EqConfig::basic(true, gains));
                let hz = eq.sample_rate() as usize;
                let mut fx = crate::eq::EqRuntime::new(eq.clone(), hz as f32, 2);
                let mut pulse = Pulse::default();
                let mut noise = Noise(5);
                let mut times = Vec::new();
                for b in 0..1200 {
                    pulse.read(&eq).inspect(|_| times.push(b as f64 / 100.));
                    fx.begin_buffer();
                    for i in 0..hz / 100 {
                        let t = (b * (hz / 100) + i) as f64 / hz as f64;
                        let on = (3.0..7.0).contains(&t) || t >= 9.0;
                        let x = if on { hard((t - 3.) % 6.) } else { 0. } + 0.02 * noise.next();
                        fx.frame(&mut [x, x], volume);
                    }
                }
                let real = (0..10).map(|n| 3. + n as f64 * 0.4).chain((0..7).map(|n| 9. + n as f64 * 0.4));
                assert!(times.len() <= 18, "{gains:?} {volume}: {times:?}");
                for t in real {
                    assert!(times.iter().any(|s| (0. ..0.04).contains(&(s - t))), "{gains:?} {volume}: {t} in {times:?}");
                }
                assert!(!times.iter().any(|t| (6.9..8.99).contains(t)), "{gains:?} {volume}: {times:?}");
            }
        }
    }

    /// How many strokes of any kind are heard in ten seconds.
    fn strokes(song: impl Fn(f32) -> f32) -> u32 {
        let mut p = Pulse::default();
        let falls = [0.022, 0.006, 0.012].map(|s: f32| (-1. / (s * 48_000.)).exp());
        let mut before = 0;
        for i in 0..12 * 48_000 {
            if i == 2 * 48_000 {
                before = p.strokes().count;
            }
            p.hear(song(i as f32 / 48_000.), 48_000., falls);
        }
        p.strokes().count - before
    }

    #[test]
    fn strokes_are_more_than_kicks() {
        let tone = |t: f32, hz: f32| (t * hz * std::f32::consts::TAU).sin();
        let hit = |t: f32, hz: f32, fall: f32| tone(t, hz) * (-t * fall).exp();
        // 120 a minute: the kick on 1 and 3, a snare on 2 and 4.
        let drums = strokes(|t| 0.7 * hit(t % 1., 55., 14.) + 0.4 * hit((t + 0.5) % 1., 900., 22.));
        assert!((19..=22).contains(&drums), "{drums}");
        // A piano alone, three notes a second.
        let piano = strokes(|t| {
            let n = (t * 3.) as usize;
            0.3 * hit(t % (1. / 3.), [262., 330., 392., 523.][n % 4], 5.)
        });
        assert!((27..=32).contains(&piano), "{piano}");
        // Nothing starts in a held chord or in silence.
        let held = strokes(|t| 0.2 * (tone(t, 220.) + tone(t, 277.) + tone(t, 330.)));
        assert!(held < 2, "{held}");
        assert_eq!(strokes(|_| 0.), 0);
        // A fast roll does not fill the paper.
        let roll = strokes(|t| 0.4 * hit(t % 0.06, 900., 60.));
        assert!(roll < 95, "{roll}");
    }

    #[test]
    #[ignore = "counts the strokes in the songs of the folder NACRE_PCM, 48 kHz mono as f32"]
    fn strokes_of_real_songs() {
        for path in std::fs::read_dir(std::env::var("NACRE_PCM").unwrap()).unwrap().flatten().map(|e| e.path()) {
            let mut p = Pulse::default();
            let falls = [0.022, 0.006, 0.012].map(|s: f32| (-1. / (s * 48_000.)).exp());
            let bytes = std::fs::read(&path).unwrap();
            let (mut kicks, mut tens, mut last) = (0, Vec::new(), 0);
            for (i, x) in bytes.chunks_exact(4).enumerate() {
                kicks += p.hear(f32::from_le_bytes(x.try_into().unwrap()), 48_000., falls).is_some() as u32;
                if (i + 1) % 480_000 == 0 {
                    tens.push(p.strokes().count - last);
                    last = p.strokes().count;
                }
            }
            let minutes = bytes.len() as f32 / 4. / 48_000. / 60.;
            eprintln!("{}: {:.0} kicks and {:.0} strokes a minute, in ten seconds each: {tens:?}", path.file_name().unwrap().to_string_lossy(), kicks as f32 / minutes, last as f32 / minutes);
        }
    }

    #[test]
    fn hard_kicks_start_and_stop_at_once() {
        for lead in [0., 0.02] {
            // Kicks from 3 to 8 s and again from 10.13 s, off the old count.
            let mut noise = Noise(5);
            let times = shown(14., |t| {
                let kick = if (3.0..8.0).contains(&t) {
                    hard(t - 3.)
                } else if t >= 10.13 {
                    hard(t - 10.13)
                } else {
                    0.
                };
                kick + lead * noise.next()
            });
            let real: Vec<f64> = (0..13)
                .map(|n| 3. + n as f64 * 0.4)
                .chain((0..9).map(|n| 10.13 + n as f64 * 0.4))
                .collect();
            let loud: Vec<f64> = times.iter().copied().filter(|t| (3.0..13.6).contains(t)).collect();
            for t in &real {
                let late = loud.iter().map(|s| s - t).filter(|d| *d >= 0.).fold(9., f64::min);
                assert!(late < 0.035, "the kick at {t:.2} is shown {late:.3} s late: {loud:?}");
            }
            assert!(loud.len() <= real.len() + 1, "{} beats for {} kicks: {loud:?}", loud.len(), real.len());
            assert!(!loud.iter().any(|t| (7.9..10.1).contains(t)), "it goes on without a kick: {loud:?}");
        }
    }
}
