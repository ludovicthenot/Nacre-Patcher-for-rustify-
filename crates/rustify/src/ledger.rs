//! What was played on this computer and for how long. It is a plain file next to the settings that nothing
//! is ever sent from: one line for each song the first time it is played, and a short one for each time after.
use crate::account;
use crate::model::{civil_from_days, days_from_civil};
use rustify_core::catalog::{ArtistRef, ImageSet, Track};
use rustify_core::user_data::data_dir;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

pub const DAY: i64 = 86_400;
/// A song counts from here on. Its time always does.
const COUNTS: u32 = 30_000;
/// A day belongs to a streak from here on.
pub const LISTENED: u64 = 60_000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Song {
    pub uri: String,
    pub title: String,
    pub artists: Vec<ArtistRef>,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub art: ImageSet,
    #[serde(default)]
    pub ms: u64,
    #[serde(default)]
    pub color: Option<u32>,
    /// What the plays call it, where that is not its address.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub of: String,
}
impl From<&Track> for Song {
    fn from(t: &Track) -> Self {
        Self {
            uri: t.uri.clone(),
            title: t.title.clone(),
            artists: t.artists.clone(),
            album: t.album.as_ref().map(|a| a.name.clone()).unwrap_or_default(),
            art: t.art.clone(),
            ms: t.duration_ms,
            color: t.color,
            of: String::new(),
        }
    }
}
impl Song {
    pub fn key(&self) -> &str {
        if self.of.is_empty() { short(&self.uri) } else { &self.of }
    }
    pub fn names(&self) -> String {
        self.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")
    }
    pub fn track(&self) -> Track {
        Track {
            uri: self.uri.clone(),
            title: self.title.clone(),
            artists: self.artists.clone(),
            artist_names: self.names(),
            duration_ms: self.ms,
            art: self.art.clone(),
            color: self.color,
            playable: true,
            ..Default::default()
        }
    }
}
/// One time a song was played: when it began by the clock on the wall, in seconds, and for how long.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Play {
    pub at: i64,
    pub ms: u32,
    pub song: u32,
}
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub enum Line {
    Song { s: Song },
    Play { p: String, at: i64, ms: u32 },
}
#[derive(Clone, Debug, Default)]
pub struct Ledger {
    pub songs: Vec<Song>,
    pub plays: Vec<Play>,
    /// What of it came from the account.
    pub account: Option<account::Extent>,
}

pub fn path() -> PathBuf {
    data_dir().join("listening.jsonl")
}
/// Songs are told apart by the end of their address. Files of one's own have a long one.
pub fn short(uri: &str) -> &str {
    uri.strip_prefix("spotify:track:").unwrap_or(uri)
}

impl Ledger {
    pub fn read(path: &Path) -> Self {
        let text = std::fs::read(path).unwrap_or_default();
        let mut all = Self::default();
        let mut known: HashMap<String, u32> = HashMap::new();
        // A line that was cut off, as the computer lost its power, is left out.
        for line in text.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
            match serde_json::from_slice(line) {
                Ok(Line::Song { s }) => {
                    let key = s.key().to_owned();
                    match known.get(&key) {
                        Some(&n) => all.songs[n as usize] = s,
                        None => {
                            known.insert(key, all.songs.len() as u32);
                            all.songs.push(s)
                        }
                    }
                }
                Ok(Line::Play { p, at, ms }) => {
                    if let Some(&song) = known.get(&p) {
                        all.plays.push(Play { at, ms, song })
                    }
                }
                Err(_) => {}
            }
        }
        all.plays.sort_by_key(|p| p.at);
        all
    }
}

/// The songs the file has a line for, once it was looked at.
static WRITTEN: Mutex<Option<(PathBuf, HashSet<String>)>> = Mutex::new(None);

pub fn write(path: &Path, song: &Song, at: i64, ms: u32) -> std::io::Result<()> {
    let mut written = WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
    let known = match &mut *written {
        Some((of, known)) if of == path => known,
        other => {
            let known = Ledger::read(path).songs.iter().map(|s| short(&s.uri).to_owned()).collect();
            &mut other.insert((path.to_owned(), known)).1
        }
    };
    let mut lines = Vec::new();
    let key = short(&song.uri).to_owned();
    // A new line first: the last one may have been cut off.
    let mut add = |line: &Line| {
        lines.push(b'\n');
        serde_json::to_writer(&mut lines, line).map_err(std::io::Error::other)
    };
    if !known.contains(&key) {
        add(&Line::Song { s: song.clone() })?
    }
    add(&Line::Play { p: key.clone(), at, ms })?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?
    }
    std::fs::OpenOptions::new().create(true).append(true).open(path)?.write_all(&lines)?;
    known.insert(key);
    Ok(())
}
pub fn erase(path: &Path) -> bool {
    *WRITTEN.lock().unwrap_or_else(|e| e.into_inner()) = None;
    !path.exists() || std::fs::remove_file(path).is_ok()
}

// ----- listening -----

/// Counts the time of the song that plays.
#[derive(Default)]
pub struct Recorder {
    song: Option<Song>,
    began: i64,
    ms: f64,
    last: Option<(Instant, u64)>,
}
/// Something for the file.
pub struct Done(pub Song, pub i64, pub u32);
impl Recorder {
    /// `song` is what plays right now, with its position. Returns the one before it once that is over.
    pub fn hear(&mut self, song: Option<&Track>, position: u64, clock: impl Fn() -> i64) -> Option<Done> {
        self.hear_at(song, position, Instant::now(), clock)
    }
    fn hear_at(&mut self, song: Option<&Track>, position: u64, now: Instant, clock: impl Fn() -> i64) -> Option<Done> {
        let Some(t) = song else {
            // It rests. What comes after that may still be the same song.
            self.last = None;
            return None;
        };
        let mut done = None;
        if self.song.as_ref().is_none_or(|s| s.uri != t.uri) {
            done = self.finish();
            self.song = Some(t.into());
            self.began = clock();
        }
        if let Some((at, was)) = self.last {
            let (time, way) = (now.saturating_duration_since(at).as_secs_f64() * 1000., position.saturating_sub(was) as f64);
            // Played faster or slower the way is another one than the time, after a jump it is none at all.
            if way > 0. && way < time * 4. + 1500. {
                self.ms += time.min(way * 4. + 100.)
            }
        }
        self.last = Some((now, position));
        // A song that is repeated is played once more.
        let whole = t.duration_ms as f64;
        if whole > 1000. && self.ms >= whole {
            let next = Song::clone(self.song.as_ref()?);
            done = done.or_else(|| self.finish());
            (self.song, self.began, self.last) = (Some(next), clock(), Some((now, position)));
        }
        done
    }
    /// Ends the song that was heard.
    pub fn finish(&mut self) -> Option<Done> {
        let ms = std::mem::take(&mut self.ms);
        self.last = None;
        let song = self.song.take()?;
        // Songs that were skipped at once are nothing one has listened to.
        (ms >= 5_000.).then(|| Done(song, self.began, ms as u32))
    }
}

/// Seconds on the clock on the wall, counted like those of UTC.
#[cfg(windows)]
pub fn clock() -> i64 {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    days_from_civil(t.wYear as i64, t.wMonth as i64, t.wDay as i64) * DAY + t.wHour as i64 * 3600 + t.wMinute as i64 * 60 + t.wSecond as i64
}
#[cfg(not(windows))]
pub fn clock() -> i64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let mut t = unsafe { std::mem::zeroed::<libc::tm>() };
    let at = now as libc::time_t;
    if unsafe { libc::localtime_r(&at, &mut t) }.is_null() { now } else { now + t.tm_gmtoff as i64 }
}

// ----- looking back -----

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Span {
    #[default]
    Week,
    Month,
    Year,
    Always,
}
impl Span {
    pub const ALL: [Self; 4] = [Self::Week, Self::Month, Self::Year, Self::Always];
}
/// Days since 1970, the last one is not a part of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Period {
    pub span: Span,
    pub from: i64,
    pub until: i64,
}
impl Period {
    /// The one that is `back` before that of `today`.
    pub fn of(span: Span, today: i64, back: i64) -> Self {
        let (from, until) = match span {
            Span::Week => {
                // The first day of 1970 was a Thursday, and weeks begin on Monday.
                let monday = today - (today + 3).rem_euclid(7) - 7 * back;
                (monday, monday + 7)
            }
            Span::Month => {
                let (y, m, _) = civil_from_days(today);
                let n = y * 12 + m - 1 - back;
                let first = |n: i64| days_from_civil(n.div_euclid(12), n.rem_euclid(12) + 1, 1);
                (first(n), first(n + 1))
            }
            Span::Year => {
                let y = civil_from_days(today).0 - back;
                (days_from_civil(y, 1, 1), days_from_civil(y + 1, 1, 1))
            }
            Span::Always => (0, today + 1),
        };
        Self { span, from, until }
    }
    pub fn has(&self, day: i64) -> bool {
        (self.from..self.until).contains(&day)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rank {
    pub name: String,
    pub uri: String,
    pub plays: u32,
    pub ms: u64,
    /// The song itself, or the one of an artist that was heard the most.
    pub song: u32,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Digest {
    pub ms: u64,
    /// The time in the period before this one, as far as that had come by now.
    pub before: u64,
    pub plays: u32,
    pub songs: Vec<Rank>,
    pub artists: Vec<Rank>,
    /// How many different ones there were.
    pub count: (usize, usize),
    /// Time by days, or by months of a year. For all time it is by year, or by month in the first one.
    pub bars: Vec<(i64, u64)>,
    pub hours: [u64; 24],
    /// Days in a row up to today, and the most there ever were.
    pub streak: (u32, u32),
    /// The last two weeks up to today, the newest one last.
    pub lately: [u64; 14],
    /// Every day of the period up to today, of all time only the last year, and the first of them.
    pub days: Vec<u64>,
    pub first_day: i64,
    /// The day with the most time.
    pub best: Option<(i64, u64)>,
    /// Artists that were never heard before.
    pub new_artists: usize,
}

fn ranked(mut all: Vec<Rank>, most: usize) -> Vec<Rank> {
    all.sort_by(|a, b| b.plays.cmp(&a.plays).then(b.ms.cmp(&a.ms)).then(a.name.cmp(&b.name)));
    all.truncate(most);
    all
}
/// How many days in a row have music. One that has only begun does not end them.
fn streaks(days: &BTreeMap<i64, u64>, today: i64) -> (u32, u32) {
    let heard = |d: i64| days.get(&d).is_some_and(|ms| *ms >= LISTENED);
    let end = if heard(today) { today } else { today - 1 };
    let now = (0..).take_while(|n| heard(end - n)).count() as u32;
    let (mut most, mut run, mut last) = (0, 0, i64::MIN);
    for d in days.iter().filter(|(_, ms)| **ms >= LISTENED).map(|(d, _)| *d) {
        run = if last + 1 == d { run + 1 } else { 1 };
        last = d;
        most = most.max(run)
    }
    (now, most)
}

impl Ledger {
    pub fn digest(&self, period: Period, now: i64) -> Digest {
        let today = now.div_euclid(DAY);
        let mut d = Digest::default();
        let mut days = BTreeMap::<i64, u64>::new();
        let mut songs = HashMap::<u32, Rank>::new();
        let mut artists = HashMap::<&str, (Rank, HashMap<u32, u64>)>::new();
        let mut earlier = HashSet::<&str>::new();
        let length = period.until - period.from;
        let last = match period.span {
            Span::Always => None,
            Span::Week => Some((period.from - 7, 7)),
            span => {
                let p = Period::of(span, period.from - 1, 0);
                Some((p.from, p.until - p.from))
            }
        };
        // Of the one before only what had come by the same time is counted while this one still goes on.
        let come = if period.has(today) { now - period.from * DAY } else { length * DAY };
        for play in &self.plays {
            let day = play.at.div_euclid(DAY);
            let ms = play.ms as u64;
            *days.entry(day).or_default() += ms;
            let Some(song) = self.songs.get(play.song as usize) else { continue };
            if let Some((from, long)) = last {
                let into = play.at - from * DAY;
                if (0..long * DAY).contains(&into) && into <= come {
                    d.before += ms
                }
            }
            if day < period.from {
                earlier.extend(song.artists.iter().map(|a| a.name.as_str()));
            }
            if !period.has(day) {
                continue;
            }
            d.ms += ms;
            d.hours[play.at.rem_euclid(DAY) as usize / 3600] += ms;
            let counts = (play.ms >= COUNTS || song.ms > 0 && ms * 2 >= song.ms) as u32;
            d.plays += counts;
            let s = songs.entry(play.song).or_insert_with(|| Rank { name: song.title.clone(), uri: song.uri.clone(), song: play.song, ..Default::default() });
            (s.plays, s.ms) = (s.plays + counts, s.ms + ms);
            for a in &song.artists {
                let (rank, by) = artists.entry(&a.name).or_insert_with(|| (Rank { name: a.name.clone(), uri: a.uri.clone(), ..Default::default() }, HashMap::new()));
                if rank.uri.is_empty() {
                    rank.uri = a.uri.clone()
                }
                (rank.plays, rank.ms) = (rank.plays + counts, rank.ms + ms);
                *by.entry(play.song).or_default() += ms
            }
        }
        d.count = (songs.len(), artists.len());
        d.new_artists = artists.keys().filter(|a| !earlier.contains(**a)).count();
        d.songs = ranked(songs.into_values().filter(|r| r.plays > 0).collect(), 20);
        let known = |(mut rank, by): (Rank, HashMap<u32, u64>)| {
            rank.song = by.into_iter().max_by_key(|(song, ms)| (*ms, u32::MAX - song)).map_or(0, |s| s.0);
            rank
        };
        d.artists = ranked(artists.into_values().map(known).filter(|r| r.plays > 0).collect(), 20);
        let inside = |(day, ms): (&i64, &u64)| period.has(*day).then_some((*day, *ms));
        d.best = days.iter().filter_map(inside).max_by_key(|(day, ms)| (*ms, -*day));
        d.bars = bars(&days, period, today);
        d.streak = streaks(&days, today);
        let heard = days.keys().next().copied().unwrap_or(today);
        d.first_day = if period.span == Span::Always { heard.max(today - 370) } else { period.from };
        d.days = (d.first_day..period.until.min(today + 1)).map(|day| days.get(&day).copied().unwrap_or(0)).collect();
        for (n, day) in d.lately.iter_mut().enumerate() {
            *day = days.get(&(today - 13 + n as i64)).copied().unwrap_or(0)
        }
        d
    }
}
/// How many days in a row have music at the end, and at most.
pub fn rows(days: &[u64]) -> (u32, u32) {
    streaks(&days.iter().enumerate().map(|(n, ms)| (n as i64, *ms)).collect(), days.len() as i64 - 1)
}
fn bars(days: &BTreeMap<i64, u64>, period: Period, today: i64) -> Vec<(i64, u64)> {
    let sum = |from: i64, until: i64| days.range(from..until).map(|d| d.1).sum();
    let month = |n: i64| days_from_civil(n.div_euclid(12), n.rem_euclid(12) + 1, 1);
    let of = |d: i64| {
        let (y, m, _) = civil_from_days(d);
        y * 12 + m - 1
    };
    let months = |a: i64, b: i64| (a..=b).map(|n| (month(n), sum(month(n), month(n + 1)))).collect::<Vec<_>>();
    match period.span {
        Span::Week | Span::Month => (period.from..period.until).map(|d| (d, sum(d, d + 1))).collect(),
        Span::Year => months(of(period.from), of(period.until - 1)),
        Span::Always => {
            let first = days.keys().next().copied().unwrap_or(today);
            let (a, b) = (of(first), of(today));
            if b - a < 24 {
                // A single month alone says little.
                return months(a.min(b - 5), b);
            }
            let year = |y: i64| days_from_civil(y, 1, 1);
            (civil_from_days(first).0..=civil_from_days(today).0).map(|y| (year(y), sum(year(y), year(y + 1)))).collect()
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::time::Duration;

    fn track(n: u32, artist: &str) -> Track {
        let artists = vec![ArtistRef { uri: format!("spotify:artist:{artist}"), name: artist.into() }];
        Track { uri: format!("spotify:track:{n}"), title: format!("Song {n}"), artists, duration_ms: 200_000, ..Default::default() }
    }
    /// 30 December 2026 was a Wednesday.
    fn day(y: i64, m: i64, d: i64) -> i64 {
        days_from_civil(y, m, d)
    }
    #[test]
    fn periods_begin_where_people_expect_them() {
        let today = day(2026, 12, 30);
        let p = |span, back| {
            let p = Period::of(span, today, back);
            (civil_from_days(p.from), p.until - p.from)
        };
        assert_eq!(p(Span::Week, 0), ((2026, 12, 28), 7));
        assert_eq!(p(Span::Week, 1), ((2026, 12, 21), 7));
        assert_eq!(p(Span::Month, 0), ((2026, 12, 1), 31));
        assert_eq!(p(Span::Month, 12), ((2025, 12, 1), 31));
        assert_eq!(p(Span::Month, 10), ((2026, 2, 1), 28));
        assert_eq!(p(Span::Year, 2), ((2024, 1, 1), 366));
    }
    #[test]
    fn only_time_that_was_heard_counts() {
        let start = Instant::now();
        let mut r = Recorder::default();
        let (a, b) = (track(1, "A"), track(2, "B"));
        let mut ms = 0;
        let mut go = |r: &mut Recorder, t: Option<&Track>, pos: u64, by: u64| {
            ms += by;
            r.hear_at(t, pos, start + Duration::from_millis(ms), || 1000)
        };
        assert!(go(&mut r, Some(&a), 0, 0).is_none());
        for n in 1..=40 {
            assert!(go(&mut r, Some(&a), n * 1000, 1000).is_none());
        }
        // A pause of an hour, and a jump to near the end.
        go(&mut r, None, 40_000, 1000);
        go(&mut r, Some(&a), 40_000, 3_600_000);
        go(&mut r, Some(&a), 190_000, 10);
        go(&mut r, Some(&a), 191_000, 1000);
        let done = go(&mut r, Some(&b), 0, 10).expect("the first song is over");
        assert_eq!((done.0.uri.as_str(), done.1, done.2 / 1000), ("spotify:track:1", 1000, 41));
        go(&mut r, Some(&b), 2_000, 2000);
        assert!(go(&mut r, Some(&a), 0, 10).is_none(), "one that was skipped is left out");
    }
    #[test]
    fn a_song_that_is_repeated_counts_every_time() {
        let start = Instant::now();
        let mut r = Recorder::default();
        let a = track(1, "A");
        let done = (0..=1000u64).filter(|n| r.hear_at(Some(&a), n * 500 % 200_000, start + Duration::from_millis(n * 500), || 0).is_some()).count();
        assert_eq!(done, 2);
    }
    #[test]
    fn the_file_is_read_back_even_if_it_was_cut_off() {
        let path = std::env::temp_dir().join(format!("nacre-ledger-{}.jsonl", std::process::id()));
        let _ = std::fs::remove_file(&path);
        write(&path, &(&track(1, "A")).into(), 100, 60_000).unwrap();
        write(&path, &(&track(1, "A")).into(), 400, 70_000).unwrap();
        std::fs::OpenOptions::new().append(true).open(&path).unwrap().write_all(b"\n{\"p\":\"1\",\"at").unwrap();
        write(&path, &(&track(2, "B")).into(), 50, 80_000).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches("\"title\"").count(), 2, "a song is written down once");
        let all = Ledger::read(&path);
        assert_eq!(all.songs.len(), 2);
        assert_eq!(all.plays.iter().map(|p| (p.at, p.song)).collect::<Vec<_>>(), [(50, 1), (100, 0), (400, 0)]);
        assert!(erase(&path) && Ledger::read(&path).plays.is_empty());
    }
    #[test]
    fn a_week_is_summed_up() {
        let today = day(2026, 12, 30);
        let mut l = Ledger { songs: [track(1, "A"), track(2, "B"), track(3, "A")].iter().map(Song::from).collect(), ..Default::default() };
        let mut play = |d: i64, hour: i64, song: u32, ms: u32| l.plays.push(Play { at: d * DAY + hour * 3600, ms, song });
        play(today - 9, 9, 1, 200_000);
        play(today - 7, 23, 1, 200_000);
        play(today - 2, 22, 0, 200_000);
        play(today - 1, 22, 0, 200_000);
        play(today - 1, 23, 2, 100_000);
        play(today, 8, 1, 10_000);
        l.plays.sort_by_key(|p| p.at);
        let d = l.digest(Period::of(Span::Week, today, 0), today * DAY + 9 * 3600);
        assert_eq!((d.ms, d.plays, d.count), (510_000, 3, (3, 2)));
        assert_eq!(d.before, 200_000, "Wednesday evening of last week has not come yet");
        assert_eq!((d.songs[0].uri.as_str(), d.songs[0].plays, d.songs.len()), ("spotify:track:1", 2, 2));
        assert_eq!((d.artists[0].name.as_str(), d.artists[0].plays, d.artists[0].song), ("A", 3, 0));
        assert_eq!((d.new_artists, d.streak, d.best), (1, (2, 2), Some((today - 1, 300_000))));
        assert_eq!((d.hours[22], d.bars.len(), d.bars[1].1, d.lately[12]), (400_000, 7, 300_000, 300_000));
        let old = l.digest(Period::of(Span::Week, today, 1), today * DAY);
        assert_eq!((old.ms, old.before), (400_000, 0));
        assert_eq!(l.digest(Period::of(Span::Year, today, 0), today * DAY).bars.len(), 12);
        assert_eq!(l.digest(Period::of(Span::Always, today, 0), today * DAY).bars.len(), 6);
    }
}
