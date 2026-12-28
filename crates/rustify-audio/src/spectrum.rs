//! Short-lived tap after equalizer and effect, before the volume. No FFT, locks or allocation in the callback.
use crate::eq::EqShared;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use symphonia::core::dsp::{complex::Complex, fft::Fft};

const N: usize = 4096;
pub(crate) const CAP: usize = N * 2;
#[derive(Debug)]
pub(crate) struct Tap {
    pub(crate) ring: Box<[AtomicU64]>,
    pub(crate) head: AtomicUsize,
    pub(crate) lease: AtomicU32,
}
impl Default for Tap {
    fn default() -> Self {
        Self {
            ring: (0..CAP).map(|_| AtomicU64::new(0)).collect(),
            head: AtomicUsize::new(0),
            lease: AtomicU32::new(0),
        }
    }
}
impl Tap {
    pub fn requested(&self) -> bool {
        self.lease
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1))
            .is_ok()
    }
    pub fn push(&self, frame: &[f32]) {
        let l = frame[0].to_bits() as u64;
        let r = frame.get(1).copied().unwrap_or(frame[0]).to_bits() as u64;
        let h = self.head.load(Ordering::Relaxed);
        self.ring[h % CAP].store(l | (r << 32), Ordering::Relaxed);
        self.head.store(h.wrapping_add(1), Ordering::Release);
    }
}
pub struct Spectrum {
    fft: Fft,
    bins: Vec<Complex>,
    window: Vec<f32>,
    /// Part of the way towards a louder and a quieter sound in one reading.
    ease: (f32, f32),
    last: usize,
}
impl Default for Spectrum {
    fn default() -> Self {
        Self {
            fft: Fft::new(N),
            bins: vec![Complex::new(0., 0.); N],
            window: (0..N)
                .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos())
                .collect(),
            ease: (0.72, 0.21),
            last: 0,
        }
    }
}
impl Spectrum {
    /// For pictures that move with the music. Looks mostly at the last few
    /// milliseconds and leaves smoothing to the caller. It tells low tones
    /// apart less well than the default.
    pub fn quick() -> Self {
        const LONG: usize = 2000;
        const NEW: usize = 420;
        let window = (0..N)
            .map(|i| {
                let age = (N - 1 - i) as f32;
                let part = if i >= N - NEW {
                    (age + 0.5) / NEW as f32
                } else {
                    (1. - (age - NEW as f32) / (LONG - NEW) as f32).max(0.)
                };
                let v = 0.5 - 0.5 * (part * std::f32::consts::PI).cos();
                // As loud as the longer window would show it.
                v * N as f32 / LONG as f32
            })
            .collect();
        Self { window, ease: (1., 1.), ..Self::default() }
    }

    /// Hann window. Pack L and R into a single complex transform and sum
    /// power in conjugate bins, so out-of-phase stereo stays visible.
    pub fn read(&mut self, eq: &EqShared, edges: &[f32], levels: &mut [f32]) {
        assert_eq!(edges.len(), levels.len() + 1);
        let tap = &eq.tap;
        tap.lease.store(24, Ordering::Relaxed);
        let h = tap.head.load(Ordering::Acquire);
        if h == self.last {
            return;
        }
        self.last = h;
        for i in 0..N {
            let bits = tap.ring[h.wrapping_sub(N).wrapping_add(i) % CAP].load(Ordering::Relaxed);
            self.bins[i] = Complex::new(
                f32::from_bits(bits as u32),
                f32::from_bits((bits >> 32) as u32),
            )
            .scale(self.window[i]);
        }
        self.fft.fft_inplace(&mut self.bins);
        let per = eq.sample_rate() as f32 / N as f32;
        let power = |k: usize| {
            let a = self.bins[k];
            a.re * a.re + a.im * a.im
        };
        for (pair, v) in edges.windows(2).zip(levels) {
            let start = ((pair[0] / per).round() as usize).max(1);
            let end = ((pair[1] / per).round() as usize).max(start + 1).min(N / 2);
            let p = (start..end)
                .map(|k| power(k) + power(N - k))
                .fold(0., f32::max);
            let db = 10. * (p * 4. / (N * N) as f32).max(1e-10).log10();
            let t = ((db + 78.) / 78.).clamp(0., 1.);
            *v += (t - *v) * if t > *v { self.ease.0 } else { self.ease.1 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_quick_one_keeps_up_with_a_bass() {
        let eq = EqShared::new();
        let per_ms = eq.sample_rate() as usize / 1000;
        let mut fft = Spectrum::quick();
        let mut level = [0.; 1];
        let mut at = |on: bool, ms: usize, n: &mut usize| {
            for _ in 0..ms * per_ms {
                let x = (*n as f32 * std::f32::consts::TAU * 60. / eq.sample_rate() as f32).sin() * 0.5;
                eq.tap.push(&[if on { x } else { 0. }; 2]);
                *n += 1;
            }
            fft.read(&eq, &[40., 100.], &mut level);
            level[0]
        };
        let mut n = 0;
        at(false, 100, &mut n);
        let soon = at(true, 25, &mut n);
        let full = at(true, 200, &mut n);
        assert!(full > 0.75 && soon > full - 0.17, "{soon} of {full}");
        // 31 dB down is the whole height of the bar.
        let after = at(false, 50, &mut n);
        assert!(after < full - 0.4, "{after} of {full}");
    }

    #[test]
    fn locates_antiphase_tone_and_sleeps_when_hidden() {
        let eq = EqShared::new();
        let mut fft = Spectrum::default();
        let mut levels = [0.; 3];
        let edges = [20., 800., 1200., 20000.];
        assert!(!eq.tap.requested());
        fft.read(&eq, &edges, &mut levels);
        assert!(eq.tap.requested());
        for i in 0..N {
            let x = (i as f32 * std::f32::consts::TAU * 1000. / 48000.).sin() * 0.5;
            eq.tap.push(&[x, -x]);
        }
        fft.read(&eq, &edges, &mut levels);
        assert!(
            levels[1] > 0.6 && levels[0] < 0.15 && levels[2] < 0.15,
            "{levels:?}"
        );
        for _ in 0..24 {
            eq.tap.requested();
        }
        assert!(!eq.tap.requested());
    }
    #[test]
    fn level_does_not_depend_on_the_volume() {
        let level = |volume| {
            let eq = std::sync::Arc::new(EqShared::new());
            let (mut fft, mut levels) = (Spectrum::default(), [0.]);
            fft.read(&eq, &[800., 1200.], &mut levels);
            let mut fx = crate::eq::EqRuntime::new(eq.clone(), 48000., 2);
            fx.begin_buffer();
            for i in 0..N {
                let x = (i as f32 * std::f32::consts::TAU * 1000. / 48000.).sin() * 0.5;
                fx.frame(&mut [x, x], volume);
            }
            fft.read(&eq, &[800., 1200.], &mut levels);
            levels[0]
        };
        assert!(level(1.) > 0.6);
        assert_eq!(level(1.), level(0.));
    }
}
