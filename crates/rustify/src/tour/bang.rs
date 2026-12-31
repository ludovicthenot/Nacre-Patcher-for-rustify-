//! How the pearls of the card sound when they burst: made here from noise, no recording. It has a stream
//! of its own, so the song plays on below it.
use rustify_player::{EqShared, Stream};
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const RATE: u32 = 44_100;
/// It accompanies the song and never frightens anybody.
const LOUD: f32 = 0.5;

/// Noise that is the same on every run.
struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2. - 1.
    }
    fn part(&mut self) -> f32 {
        self.next() * 0.5 + 0.5
    }
}

/// One that bursts: when, in seconds, how far to the right from -1 to 1, and how large it is.
#[derive(Clone, Copy, Debug)]
pub struct Bang {
    pub at: f32,
    pub side: f32,
    pub size: f32,
    /// How long it rose before.
    pub rise: f32,
}

/// Both sides in turn, `long` seconds of them.
fn render(bangs: &[Bang], long: f32) -> Vec<f32> {
    let frames = (long * RATE as f32) as usize;
    let mut out = vec![0f32; frames * 2];
    for (n, b) in bangs.iter().enumerate() {
        let mut noise = Noise(0x9e37_79b9 ^ (n as u32 + 1).wrapping_mul(0x0100_0193));
        let (left, right) = ((0.5 - 0.35 * b.side).sqrt(), (0.5 + 0.35 * b.side).sqrt());
        let mut put = |at: f32, long: f32, f: &mut dyn FnMut(f32) -> f32| {
            let from = (at.max(0.) * RATE as f32) as usize;
            for k in 0..(long * RATE as f32) as usize {
                let Some(frame) = out.get_mut((from + k) * 2..(from + k) * 2 + 2) else { break };
                let v = f(k as f32 / RATE as f32);
                frame[0] += v * left;
                frame[1] += v * right;
            }
        };
        // The air it flies through, a breath that gets higher.
        let (mut turn, mut low) = (0f32, 0f32);
        let rise = b.rise.max(0.05);
        put(b.at - rise, rise, &mut |t| {
            let t = t / rise;
            turn = (turn + (620. + 900. * t) / RATE as f32).fract();
            low += (noise.next() - low) * 0.25;
            ((turn * TAU).sin() * 0.018 + low * 0.05) * (t * std::f32::consts::PI).sin()
        });
        // The burst: a soft thump with a crack on it.
        let (mut turn, mut low, mut mid) = (0f32, 0f32, 0f32);
        put(b.at, 0.7, &mut |t| {
            turn = (turn + (46. + 95. * (-t * 26.).exp()) / RATE as f32).fract();
            let raw = noise.next();
            low += (raw - low) * 0.09;
            mid += (raw - mid) * 0.45;
            let attack = (t / 0.0015).min(1.);
            attack * b.size * ((turn * TAU).sin() * 0.62 * (-t * 13.).exp() + mid * 0.42 * (-t * 42.).exp() + low * 0.75 * (-t * 9.).exp())
        });
        // Its sparks crackle, first many and then fewer.
        for _ in 0..(34. * b.size) as usize {
            let at = 0.10 + 1.05 * noise.part().powf(1.6);
            let strong = (0.05 + 0.13 * noise.part()) * (1.25 - at).max(0.1);
            let mut last = 0.;
            let mut own = Noise((noise.part() * 4e9) as u32 | 1);
            put(b.at + at, 0.012, &mut |t| {
                let raw = own.next();
                let high = raw - last;
                last = raw;
                high * strong * (-t * 520.).exp()
            });
        }
    }
    // It comes back from the houses around, twice and softer.
    for (after, much) in [(0.115, 0.24), (0.247, 0.13)] {
        let step = (after * RATE as f32) as usize * 2;
        for k in (step..out.len()).rev() {
            // From the other side.
            out[k] += out[(k ^ 1) - step] * much
        }
    }
    // The end fades, and nothing is louder than it may be.
    let fade = (0.25 * RATE as f32) as usize;
    for (k, frame) in out.chunks_exact_mut(2).enumerate() {
        let end = ((frames - k) as f32 / fade as f32).min(1.);
        for v in frame {
            *v = (*v * 1.15).tanh() * end
        }
    }
    out
}

/// What is heard now. Dropped, it fades away.
pub struct Sound(Arc<AtomicBool>);
impl Drop for Sound {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed)
    }
}

/// Plays them from now on. `volume` is where the slider of the app stands.
pub fn play(bangs: Vec<Bang>, long: f32, volume: f32, output: Option<String>) -> Option<Sound> {
    // Nobody wants to hear the tests.
    if volume <= 0.005 || cfg!(any(test, feature = "lab")) {
        return None;
    }
    let over = Arc::new(AtomicBool::new(false));
    let stop = over.clone();
    let began = Instant::now();
    // To open the output takes a moment, for which the window does not wait.
    let _ = std::thread::Builder::new().name("nacre-bang".into()).spawn(move || {
        let mut sound = render(&bangs, long);
        sound.iter_mut().for_each(|v| *v *= LOUD);
        // Late by what it took to get here.
        let late = (began.elapsed().as_secs_f32() * RATE as f32) as usize * 2;
        sound.drain(..late.min(sound.len()));
        let player = match Stream::play_owned(sound, RATE, 2, output.as_deref(), Arc::new(EqShared::new()), volume, "Rustify") {
            Ok(player) => player,
            Err(e) => return eprintln!("the sound of the card: {e}"),
        };
        while !player.is_finished() && !player.is_lost() && began.elapsed().as_secs_f32() < long + 1. {
            if stop.load(Ordering::Relaxed) {
                player.fade_out(Duration::from_millis(250));
                break;
            }
            std::thread::sleep(Duration::from_millis(25))
        }
    });
    Some(Sound(over))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_is_heard_when_it_is_seen() {
        let bangs = [Bang { at: 0.8, side: -0.7, size: 1., rise: 0.5 }, Bang { at: 2.4, side: 0.7, size: 0.8, rise: 0.5 }];
        let sound = render(&bangs, 4.5);
        let loud = |from: f32, to: f32, side: usize| {
            let at = |t: f32| (t * RATE as f32) as usize;
            let part: Vec<f32> = sound.chunks_exact(2).skip(at(from)).take(at(to) - at(from)).map(|f| f[side]).collect();
            (part.iter().map(|v| v * v).sum::<f32>() / part.len() as f32).sqrt()
        };
        let both = |from, to| loud(from, to, 0) + loud(from, to, 1);
        assert!(both(0., 0.25) < 1e-6, "silent before");
        assert!(both(0.8, 0.9) > 8. * both(0.6, 0.79) && both(2.4, 2.5) > 8. * both(2.2, 2.39));
        assert!(loud(0.8, 0.9, 0) > loud(0.8, 0.9, 1) && loud(2.4, 2.5, 1) > loud(2.4, 2.5, 0), "from the side where it is");
        assert!(sound.iter().all(|v| v.is_finite() && v.abs() < 1.));
        assert!(sound[sound.len() - 40..].iter().all(|v| v.abs() < 0.01), "it ends without a click");
        assert_eq!(sound, render(&bangs, 4.5));
    }

    /// `RUSTIFY_BANG=file.wav` to listen to it.
    #[test]
    #[ignore = "writes the sound of the card into the file RUSTIFY_BANG"]
    fn the_sound_of_the_card() {
        let sound = render(&super::super::letter::bangs(0.), super::super::letter::LONG);
        let data: Vec<u8> = sound.iter().flat_map(|v| ((v * LOUD * 32_767.) as i16).to_le_bytes()).collect();
        let mut wav = b"RIFF".to_vec();
        wav.extend((data.len() as u32 + 36).to_le_bytes());
        wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
        wav.extend([RATE, RATE * 4].map(u32::to_le_bytes).concat());
        wav.extend(b"\x04\0\x10\0data");
        wav.extend((data.len() as u32).to_le_bytes());
        wav.extend(data);
        std::fs::write(std::env::var_os("RUSTIFY_BANG").expect("RUSTIFY_BANG"), wav).unwrap()
    }
}
