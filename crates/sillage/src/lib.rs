#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

use std::{
    borrow::Borrow,
    collections::HashMap,
    hash::Hash,
    time::{Duration, Instant},
};

pub mod process;

/// How long traces stay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    /// While the app takes little memory.
    pub calm: Duration,
    /// While it takes more than `above`.
    pub hurry: Duration,
    /// Bytes of memory from which on traces fade in a hurry.
    pub above: u64,
}

/// Knows when each thing was last used.
#[derive(Clone, Debug)]
pub struct Sillage<K> {
    pace: Pace,
    steps: HashMap<K, Instant>,
}

impl<K: Eq + Hash + Clone> Sillage<K> {
    /// A wake without any traces.
    pub fn new(pace: Pace) -> Self {
        Self { pace, steps: HashMap::new() }
    }

    /// `key` is used right now.
    pub fn step<Q>(&mut self, key: &Q, now: Instant)
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        match self.steps.get_mut(key) {
            Some(at) => *at = now,
            None => {
                self.steps.insert(key.to_owned(), now);
            }
        }
    }

    /// Takes note of `key` unless it is known, without calling it used.
    pub fn meet<Q>(&mut self, key: &Q, now: Instant)
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = K> + ?Sized,
    {
        if !self.steps.contains_key(key) {
            self.steps.insert(key.to_owned(), now);
        }
    }

    /// `key` is gone already.
    pub fn forget<Q>(&mut self, key: &Q)
    where
        K: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        self.steps.remove(key);
    }

    /// Forgets every trace.
    pub fn clear(&mut self) {
        self.steps.clear();
    }

    /// The number of traces.
    pub fn len(&self) -> usize {
        self.steps.len()
    }

    /// Whether there are no traces.
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// Everything that has faded by now, the oldest first. `used` is what the
    /// app takes, for example from [`process::used`]. Without it the pace is calm.
    ///
    /// The traces are forgotten here. Let go of what they stand for, or
    /// [`step`](Self::step) on what has to stay.
    pub fn fade(&mut self, now: Instant, used: Option<u64>) -> Vec<K> {
        let hurry = used.is_some_and(|b| b > self.pace.above);
        let stay = if hurry { self.pace.hurry } else { self.pace.calm };
        let old = |at: &Instant| now.saturating_duration_since(*at) >= stay;
        let mut gone: Vec<(Instant, K)> =
            self.steps.iter().filter(|(_, at)| old(at)).map(|(k, at)| (*at, k.clone())).collect();
        gone.sort_by_key(|(at, _)| *at);
        for (_, key) in &gone {
            self.steps.remove(key);
        }
        gone.into_iter().map(|(_, key)| key).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const S: fn(u64) -> Duration = Duration::from_secs;

    fn wake() -> Sillage<String> {
        Sillage::new(Pace { calm: S(300), hurry: S(60), above: 100 })
    }

    #[test]
    fn what_is_used_stays_and_the_rest_fades_oldest_first() {
        let (mut w, t) = (wake(), Instant::now());
        w.step("second", t + S(5));
        w.step("first", t);
        w.step("used", t);
        w.step("used", t + S(200));
        assert!(w.fade(t + S(299), Some(50)).is_empty());
        assert_eq!(w.fade(t + S(310), Some(50)), ["first", "second"]);
        assert_eq!(w.len(), 1);
        assert!(w.fade(t + S(310), Some(50)).is_empty(), "told once");
    }

    #[test]
    fn it_hurries_above_the_limit() {
        let (mut w, t) = (wake(), Instant::now());
        w.step("page", t);
        assert!(w.fade(t + S(61), None).is_empty());
        assert!(w.fade(t + S(61), Some(100)).is_empty());
        assert_eq!(w.fade(t + S(61), Some(101)), ["page"]);
    }

    #[test]
    fn coming_back_starts_again() {
        let (mut w, t) = (wake(), Instant::now());
        w.step("page", t);
        w.fade(t + S(300), None);
        w.step("page", t + S(400));
        w.meet("page", t + S(600));
        assert!(w.fade(t + S(699), None).is_empty());
        assert_eq!(w.fade(t + S(700), None), ["page"], "meeting it is no use of it");
        w.step("page", t);
        w.forget("page");
        assert!(w.is_empty());
    }

    #[test]
    fn a_clock_that_lags_is_no_trouble() {
        let (mut w, t) = (wake(), Instant::now());
        w.step("later", t + S(50));
        assert!(w.fade(t, Some(1000)).is_empty());
    }

    #[test]
    #[cfg(any(windows, target_os = "linux"))]
    fn the_process_takes_something() {
        let used = process::used().unwrap();
        assert!(used > 100 * 1024 && used < 64 << 30, "{used}");
    }
}
