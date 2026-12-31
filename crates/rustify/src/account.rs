//! What the whole account has listened to, and not only this PC. Spotify tells at once which artists and songs
//! are played the most. The time, the days and the years are in a file it gives out on request, which is read
//! here and joined with what was counted on this PC. Nothing of it leaves the computer.
use crate::ledger::{self, Ledger, Line, Play, Song, DAY};
use crate::model::days_from_civil;
use crate::*;
use look::{ease_out, smooth};
use rust_glass::geometry::lerp;
use rustify_core::catalog::{ArtistRef, Card};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::io::{BufReader, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

/// Where Spotify gives out the file.
const ASK: &str = "https://www.spotify.com/account/privacy/";
/// Less than that is a song that was skipped, just as on this PC.
const LEAST: u64 = 5_000;
/// Two plays of one song this close to each other are the same one, seen by both.
const SAME: i64 = 180;
/// One part of the file is about 12 MB.
const MOST: u64 = 400 << 20;
const GAP: f32 = 12.;

/// From which day on the account tells something, and how many plays of it are left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extent {
    pub from: i64,
    pub plays: usize,
}
/// How far back the lists of Spotify look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Reach {
    Weeks,
    Months,
    #[default]
    Year,
}
impl Desk {
    /// What the account plays the most, asked for once. `None` as long as there is no answer, and `None`
    /// inside if there is nothing.
    pub fn most_played(&mut self, reach: Reach) -> Option<Option<Arc<Tops>>> {
        let a = &mut self.v.stats.account;
        if let Some(found) = a.tops.get(&reach) {
            return Some(found.clone());
        }
        if a.asked.insert(reach) {
            self.jobs.tops(reach)
        }
        None
    }
}
impl Reach {
    pub const ALL: [Self; 3] = [Self::Weeks, Self::Months, Self::Year];
    pub fn name(self) -> &'static str {
        match self {
            Self::Weeks => "SHORT_TERM",
            Self::Months => "MEDIUM_TERM",
            Self::Year => "LONG_TERM",
        }
    }
}
/// What is played the most, the first one first.
#[derive(Clone, Debug, Default)]
pub struct Tops {
    pub artists: Vec<Card>,
    pub songs: Vec<Track>,
}
/// The part of the page that belongs to the account.
#[derive(Default)]
pub struct Account {
    /// The other side is what was counted on this PC.
    pub off: bool,
    pub reach: Reach,
    /// `None` inside if Spotify gave no answer.
    pub tops: HashMap<Reach, Option<Arc<Tops>>>,
    asked: HashSet<Reach>,
    /// How many plays were read, while a file is read.
    reading: Option<Arc<AtomicU32>>,
    /// The songs whose covers were asked for.
    dressed: HashSet<String>,
    /// Asked for the first time, the button that takes the history out asks back.
    out_at: f64,
}

pub fn path() -> PathBuf {
    rustify_core::user_data::data_dir().join("listening-account.jsonl")
}

// ----- the file of Spotify -----

/// The files of the large package say more than those of the small one, which has no addresses.
#[derive(Deserialize)]
struct Row {
    ts: Option<String>,
    ms_played: Option<u64>,
    master_metadata_track_name: Option<String>,
    master_metadata_album_artist_name: Option<String>,
    master_metadata_album_album_name: Option<String>,
    spotify_track_uri: Option<String>,
    incognito_mode: Option<bool>,
    #[serde(rename = "endTime")]
    end: Option<String>,
    #[serde(rename = "msPlayed")]
    ms: Option<u64>,
    #[serde(rename = "trackName")]
    title: Option<String>,
    #[serde(rename = "artistName")]
    artist: Option<String>,
}
/// Seconds since 1970 of `2019-03-02T12:33:01Z` or `2019-03-02 12:33`, both in UTC.
fn moment(s: &str) -> Option<i64> {
    let n: Vec<i64> = s.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map_while(|p| p.parse().ok()).collect();
    let [y, m, d, h, min, ..] = n[..] else { return None };
    if !(1990..2200).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) || h > 23 || min > 59 {
        return None;
    }
    Some(days_from_civil(y, m, d) * DAY + h * 3600 + min * 60 + n.get(5).copied().unwrap_or(0).min(59))
}
/// What the clock on the wall showed then, summer time included.
#[cfg(windows)]
fn on_the_wall(utc: i64) -> i64 {
    use windows::Win32::{Foundation::SYSTEMTIME, System::Time::SystemTimeToTzSpecificLocalTime};
    let (y, m, d) = model::civil_from_days(utc.div_euclid(DAY));
    let s = utc.rem_euclid(DAY);
    let from = SYSTEMTIME { wYear: y as u16, wMonth: m as u16, wDay: d as u16, wHour: (s / 3600) as u16, wMinute: (s / 60 % 60) as u16, wSecond: (s % 60) as u16, ..Default::default() };
    let mut t = SYSTEMTIME::default();
    if unsafe { SystemTimeToTzSpecificLocalTime(None, &from, &mut t) }.is_err() {
        return utc;
    }
    days_from_civil(t.wYear as i64, t.wMonth as i64, t.wDay as i64) * DAY + t.wHour as i64 * 3600 + t.wMinute as i64 * 60 + t.wSecond as i64
}
#[cfg(not(windows))]
fn on_the_wall(utc: i64) -> i64 {
    let mut t = unsafe { std::mem::zeroed::<libc::tm>() };
    let at = utc as libc::time_t;
    if unsafe { libc::localtime_r(&at, &mut t) }.is_null() { utc } else { utc + t.tm_gmtoff as i64 }
}
/// The same song has several addresses. Its name and artist tell it apart.
fn known_as(song: &Song) -> String {
    let artist = song.artists.first().map_or("", |a| a.name.as_str());
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    format!("{}\u{1f}{}", plain(&song.title), plain(artist))
}
/// Whether the song has an address one can go to.
fn has_place(song: &Song) -> bool {
    !song.uri.starts_with("nacre:")
}
/// Puts two of them together. What both have seen counts once, as `a` tells it.
pub fn join(a: Ledger, b: Ledger) -> Ledger {
    let mut a = a;
    let mut place: HashMap<String, u32> = HashMap::new();
    let mut name: HashMap<String, u32> = HashMap::new();
    for (n, song) in a.songs.iter().enumerate() {
        place.insert(song.uri.clone(), n as u32);
        name.entry(known_as(song)).or_insert(n as u32);
    }
    let names: Vec<String> = a.songs.iter().map(known_as).collect();
    let mut seen: HashMap<&str, Vec<i64>> = HashMap::new();
    for p in &a.plays {
        seen.entry(&names[p.song as usize]).or_default().push(p.at)
    }
    seen.values_mut().for_each(|v| v.sort_unstable());
    let new_names: Vec<String> = b.songs.iter().map(known_as).collect();
    let fresh: Vec<Play> = b
        .plays
        .iter()
        .filter(|p| {
            !seen.get(new_names[p.song as usize].as_str()).is_some_and(|v| {
                let n = v.partition_point(|at| *at < p.at - SAME);
                v.get(n).is_some_and(|at| *at <= p.at + SAME)
            })
        })
        .copied()
        .collect();
    let mut now: Vec<u32> = Vec::with_capacity(b.songs.len());
    for (song, known) in b.songs.into_iter().zip(new_names) {
        let same = place.get(&song.uri).copied().or_else(|| name.get(&known).copied().filter(|n| !has_place(&song) || !has_place(&a.songs[*n as usize])));
        let n = same.unwrap_or_else(|| {
            let n = a.songs.len() as u32;
            place.insert(song.uri.clone(), n);
            name.entry(known).or_insert(n);
            a.songs.push(song.clone());
            n
        });
        // The one that knows its cover and all of its artists tells more.
        let old = &mut a.songs[n as usize];
        if old.art.sources.is_empty() && !song.art.sources.is_empty() || !has_place(old) && has_place(&song) {
            let of = old.key().to_owned();
            *old = song;
            old.of = if of == ledger::short(&old.uri) { String::new() } else { of }
        }
        now.push(n)
    }
    a.plays.extend(fresh.into_iter().map(|p| Play { song: now[p.song as usize], ..p }));
    a.plays.sort_by_key(|p| p.at);
    a.account = a.account.or(b.account);
    a
}
/// Adds the rows of one file.
fn add(all: &mut Ledger, known: &mut HashMap<String, u32>, from: impl Read, count: &AtomicU32) -> bool {
    let Ok(rows) = serde_json::from_reader::<_, Vec<Row>>(BufReader::new(from)) else { return false };
    for r in rows {
        let (Some(title), Some(artist)) = (r.master_metadata_track_name.or(r.title), r.master_metadata_album_artist_name.or(r.artist)) else { continue };
        let ms = r.ms_played.or(r.ms).unwrap_or(0);
        let Some(end) = r.ts.or(r.end).and_then(|s| moment(&s)) else { continue };
        // A private session stays private.
        if ms < LEAST || ms > DAY as u64 * 1000 || r.incognito_mode == Some(true) {
            continue;
        }
        let uri = r.spotify_track_uri.filter(|u| u.starts_with("spotify:track:")).unwrap_or_else(|| format!("nacre:{artist}\u{1f}{title}"));
        let song = *known.entry(uri.clone()).or_insert_with(|| {
            let artists = vec![ArtistRef { uri: String::new(), name: artist }];
            all.songs.push(Song { uri, title, artists, album: r.master_metadata_album_album_name.unwrap_or_default(), ..Default::default() });
            all.songs.len() as u32 - 1
        });
        all.plays.push(Play { at: on_the_wall(end - ms as i64 / 1000), ms: ms as u32, song });
        count.fetch_add(1, Ordering::Relaxed);
    }
    true
}
/// Whether a file of this name tells what was played. Videos and podcasts have files of their own.
fn tells(name: &str) -> bool {
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name).to_ascii_lowercase();
    let start = ["streaming_history_audio", "streaminghistory_music", "streaminghistory", "endsong"].iter().any(|s| name.starts_with(s));
    start && name.ends_with(".json") && !name.contains("podcast") && !name.contains("audiobook")
}
/// Whether something that is dropped on the page may be it.
pub fn is_history(p: &Path) -> bool {
    p.is_dir() || p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip") || e.eq_ignore_ascii_case("json"))
}
/// Reads the package, a folder it was unpacked to, or one of its files.
fn read(path: &Path, count: &AtomicU32) -> Result<Ledger, &'static str> {
    let (mut all, mut known, mut files) = (Ledger::default(), HashMap::new(), 0);
    let unread = || tr("This file can’t be read. Download it again from Spotify.");
    let mut one = |from: &mut dyn Read| files += add(&mut all, &mut known, from, count) as u32;
    if path.is_dir() {
        let inside = |dir: &Path| std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
        for p in inside(path).into_iter().flat_map(|p| if p.is_dir() { inside(&p) } else { vec![p] }) {
            if tells(&p.to_string_lossy()) {
                if let Ok(mut f) = std::fs::File::open(p) {
                    one(&mut f)
                }
            }
        }
    } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
        let mut file = BufReader::new(std::fs::File::open(path).map_err(|_| unread())?);
        for e in renew::entries(&mut file).map_err(|_| unread())? {
            if tells(&e.name) && e.size <= MOST {
                one(&mut *renew::plain(&mut file, &e).map_err(|_| unread())?)
            }
        }
    } else {
        one(&mut std::fs::File::open(path).map_err(|_| unread())?)
    }
    if all.plays.is_empty() {
        return Err(if files > 0 { tr("There is no music in this file.") } else { tr("This isn’t the listening history of Spotify.") });
    }
    all.plays.sort_by_key(|p| p.at);
    Ok(all)
}
fn save(path: &Path, all: &Ledger) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?
    }
    let new = path.with_extension("new");
    let mut out = std::io::BufWriter::new(std::fs::File::create(&new)?);
    let mut line = |l: &Line| -> std::io::Result<()> {
        serde_json::to_writer(&mut out, l)?;
        out.write_all(b"\n")
    };
    for s in &all.songs {
        line(&Line::Song { s: s.clone() })?
    }
    for p in &all.plays {
        line(&Line::Play { p: all.songs[p.song as usize].key().to_owned(), at: p.at, ms: p.ms })?
    }
    out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
    std::fs::rename(new, path)
}
fn of_account(path: &Path) -> Ledger {
    let mut all = Ledger::read(path);
    all.account = all.plays.first().map(|p| Extent { from: p.at.div_euclid(DAY), plays: all.plays.len() });
    all
}
/// What was counted on this PC, and what the account brought with it.
pub fn everything() -> Ledger {
    let here = Ledger::read(&ledger::path());
    if path().exists() { join(of_account(&path()), here) } else { here }
}
/// Takes a file in, next to what was taken in before.
pub fn take(file: &Path, count: &AtomicU32) -> Result<Ledger, &'static str> {
    let new = read(file, count)?;
    let all = join(new, Ledger::read(&path()));
    save(&path(), &all).map_err(|_| tr("Can’t save it. Check the free space of the disk."))?;
    Ok(everything())
}
/// Finds the covers and artists of songs that have only a name, and keeps them.
pub async fn dress(api: &rustify_core::ApiClient, songs: Vec<Song>) -> Vec<Song> {
    let work = async {
        let mut found: HashMap<String, Track> = HashMap::new();
        let (placed, named): (Vec<_>, Vec<_>) = songs.iter().partition(|s| has_place(s));
        let uris: Vec<String> = placed.iter().map(|s| s.uri.clone()).collect();
        for (song, t) in rustify_core::catalog::load_tracks(api, &uris).await.into_iter().filter_map(|t| Some((songs.iter().find(|s| s.uri == t.uri).or_else(|| songs.iter().find(|s| known_as(s) == known_as(&Song::from(&t))))?, t))) {
            found.insert(song.key().to_owned(), t);
        }
        let pf = rustify_core::Pathfinder::new(api.clone());
        for s in named {
            let Ok(answer) = rustify_core::catalog::load_search(&pf, &format!("{} {}", s.title, s.names())).await else { continue };
            if let Some(t) = answer.tracks.into_iter().find(|t| known_as(&Song::from(t)) == known_as(s)) {
                found.insert(s.key().to_owned(), t);
            }
        }
        found
    };
    let found = tokio::time::timeout(Duration::from_secs(40), work).await.unwrap_or_default();
    let new: Vec<Song> = found
        .into_iter()
        .filter(|(_, t)| !t.uri.is_empty() && !t.title.is_empty())
        .map(|(key, t)| {
            let mut s = Song::from(&t);
            if ledger::short(&s.uri) != key {
                s.of = key
            }
            s
        })
        .collect();
    if !new.is_empty() && !cfg!(test) {
        let lines: Vec<u8> = new.iter().filter_map(|s| serde_json::to_vec(&Line::Song { s: s.clone() }).ok()).flat_map(|l| [b"\n".to_vec(), l].concat()).collect();
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(path()) {
            let _ = f.write_all(&lines);
        }
    }
    new
}

// ----- the page -----

#[cfg(all(test, feature = "lab"))]
impl Account {
    pub fn read_for_film(&mut self, n: u32) {
        self.reading = Some(Arc::new(AtomicU32::new(n)))
    }
}
impl Desk {
    pub fn take_history(&mut self, path: Option<PathBuf>) {
        let a = &mut self.v.stats.account;
        if a.reading.is_none() {
            let count = Arc::new(AtomicU32::new(0));
            a.reading = Some(count.clone());
            self.jobs.take_history(path, count)
        }
    }
    pub fn history_arrived(&mut self, ctx: &mut Context, found: Option<Result<Arc<Ledger>, &'static str>>) {
        let s = &mut self.v.stats;
        s.account.reading = None;
        match found {
            Some(Ok(all)) => {
                // All of the years show themselves first.
                (s.span, s.back, s.digest, s.loading) = (ledger::Span::Always, 0, None, false);
                s.account.dressed.clear();
                s.ledger = Some(all);
                ctx.toast(Some(Icon::Check), tr("Your whole account is in"))
            }
            Some(Err(why)) => ctx.toast(Some(Icon::Warning), why),
            None => {}
        }
        ctx.request_repaint()
    }
    pub fn dressed(&mut self, ctx: &mut Context, songs: Vec<Song>) {
        let s = &mut self.v.stats;
        let Some(all) = s.ledger.as_mut().filter(|_| !songs.is_empty()) else { return };
        let mut new: HashMap<String, Song> = songs.into_iter().map(|s| (s.key().to_owned(), s)).collect();
        for song in &mut Arc::make_mut(all).songs {
            if let Some(s) = new.remove(song.key()) {
                *song = s
            }
        }
        s.digest = None;
        ctx.request_repaint()
    }
    /// Asks for the covers of what the page shows, each of them once.
    pub fn dress_stats(&mut self, all: &Ledger, d: &ledger::Digest) {
        if all.account.is_none() {
            return;
        }
        let known = &mut self.v.stats.account.dressed;
        let shown = d.songs.iter().take(10).chain(d.artists.iter().take(5)).map(|r| &all.songs[r.song as usize]);
        let bare: Vec<Song> = shown.filter(|s| s.art.sources.is_empty() && known.insert(s.key().to_owned())).cloned().collect();
        if !bare.is_empty() {
            self.jobs.dress(bare)
        }
    }
    /// The side of the page with what Spotify knows.
    pub fn stats_account(&mut self, ui: &mut Ui) {
        ui.space(20.);
        self.history_card(ui);
        let reach = self.v.stats.account.reach;
        let a = &mut self.v.stats.account;
        let Some(found) = a.tops.get(&reach).cloned() else {
            if a.asked.insert(reach) {
                self.jobs.tops(reach)
            }
            ui.space(30.);
            return skeleton(ui, 190., 58.);
        };
        let Some(tops) = found.filter(|t| !t.artists.is_empty() || !t.songs.is_empty()) else {
            ui.space(34.);
            let b = row(ui, 26.);
            center(ui, b, tr("Spotify didn’t say what you play the most."), 15., Weight::Medium, muted_color());
            ui.space(10.);
            let b = row(ui, 36.);
            let w = button_width(ui, tr("Try again"), 14., 51., 110.);
            if pill(ui, "tops-again", rect(b.center().x - w * 0.5, b.top(), w, 36.), tr("Try again"), Some(Icon::Refresh), false) {
                let a = &mut self.v.stats.account;
                a.tops.remove(&reach);
                a.asked.remove(&reach);
            }
            return;
        };
        let came = motion::since(ui.ctx, ui.make_id("tops-came"), reach);
        let still = ui.ctx.theme.reduce_motion || self.extra.reduce;
        let age = if still { 10. } else { (ui.ctx.time - came) as f32 };
        if age < 1.6 {
            ui.ctx.request_repaint()
        }
        let artists: Vec<_> = tops.artists.iter().map(|c| stats::Star { name: &c.title, uri: &c.uri, art: &c.art, note: String::new() }).collect();
        self.stats_stars(ui, &artists, age);
        ui.space(26.);
        section_title(ui, tr("Top songs"));
        ui.space(8.);
        for (i, t) in tops.songs.iter().take(20).enumerate() {
            let a = row(ui, 58.);
            if ui.clip.intersects(&a) {
                self.stats_song(ui, a, i, t, "", 0., age)
            }
        }
    }
    /// How the minutes of all the years come here: three steps on a thread, the way the days are.
    fn history_card(&mut self, ui: &mut Ui) {
        let narrow = ui.available_width() < 620.;
        let say = tr("Spotify only tells what you play the most. The minutes, the days and the years are in a file it gives you on request. Nacre reads it on this PC and sends nothing.");
        let w = ui.available_width() - 48.;
        let words = ui.layout_text(say, &TextStyle::new(14.).weight(Weight::Medium).wrap(w.min(620.)));
        let steps = [
            (tr("Ask for it"), tr("On the page of Spotify, tick “Extended streaming history”.")),
            (tr("Wait for the mail"), tr("Spotify takes a few days, 30 at most.")),
            (tr("Drop it here"), tr("The ZIP as it is, or choose it.")),
        ];
        let each = if narrow { w } else { (w - 2. * 24.) / 3. };
        let texts = steps.map(|s| ui.layout_text(s.1, &TextStyle::new(13.).weight(Weight::Medium).wrap(each - if narrow { 40. } else { 6. })));
        let most = texts.iter().map(|l| l.size.y).fold(0., f32::max);
        let high = if narrow { texts.iter().map(|l| l.size.y + 40.).sum::<f32>() } else { 50. + most };
        let top = 54. + words.size.y + 20.;
        let a = row(ui, top + high + 18. + 36. + 22.);
        let id = ui.make_id("history-card");
        let still = ui.ctx.theme.reduce_motion || self.extra.reduce;
        let came = motion::since(ui.ctx, id, 0u8);
        let age = if still { 10. } else { (ui.ctx.time - came) as f32 };
        if age < 2.2 {
            ui.ctx.request_repaint()
        }
        surface(ui, a, 24., 0.);
        text(ui, sub(a, 24., 20., w, 28.), tr("Bring in your whole history"), 19., Weight::Bold, text_color());
        ui.painter().text(a.min + vec2(24., 52.), &words, muted_color());
        let reading = self.v.stats.account.reading.clone();
        let place = |n: usize| {
            let down: f32 = if narrow { texts[..n].iter().map(|l| l.size.y + 40.).sum() } else { 0. };
            a.min + vec2(24. + if narrow { 0. } else { n as f32 * (each + 24.) }, top + down)
        };
        // The thread is drawn from one step to the next, and each pearl wakes as it is reached.
        let mut p = ui.painter();
        for n in 0..2 {
            let t = ease_out((age - 0.25 - 0.4 * n as f32) / 0.5);
            let (from, to) = (place(n) + Vec2::splat(9.), place(n + 1) + Vec2::splat(9.));
            let way = (to - from) / (to - from).length().max(1.);
            let (from, to) = (from + way * 16., to - way * 16.);
            if t > 0. {
                p.line(from, from.lerp(to, t), 1.4, Color::white(0.16))
            }
        }
        for n in 0..3 {
            let t = ease_out((age - 0.1 - 0.4 * n as f32) / 0.45);
            stats::pearl(&mut p, place(n) + Vec2::splat(9.), 18. * lerp(0.6, 1., t), t, n as f32 / 3.)
        }
        for (n, l) in texts.iter().enumerate() {
            let at = place(n) + if narrow { vec2(32., 21.) } else { vec2(0., 51.) };
            let t = smooth((age - 0.2 - 0.4 * n as f32) / 0.5);
            p.text(at, l, muted_color().fade(t))
        }
        drop(p);
        for (n, s) in steps.iter().enumerate() {
            let at = place(n) + if narrow { vec2(32., -2.) } else { vec2(0., 28.) };
            let t = smooth((age - 0.2 - 0.4 * n as f32) / 0.5);
            text(ui, rect(at.x, at.y, each, 21.), s.0, 15., Weight::Semibold, text_color().fade(t))
        }
        let b = sub(a, 24., a.height() - 58., w, 36.);
        if let Some(count) = reading {
            // The plays count up while the file is read.
            let n = count.load(Ordering::Relaxed);
            let say = if n == 0 { tr("Waiting for your file…").to_owned() } else { tf("Reading… {count} plays", &[("count", &i18n::format_count(n as u64))]) };
            let turn = (ui.ctx.time * 2.2) as f32;
            let c = vec2(b.left() + 10., b.center().y);
            let mut p = ui.painter();
            for k in 0..3 {
                let up = if still { 0.5 } else { 0.5 + 0.5 * (turn * 2. - k as f32 * 0.9).sin() };
                stats::pearl(&mut p, c + vec2(k as f32 * 13., 0.), 9. * (0.7 + 0.3 * up), up, k as f32 / 3.)
            }
            drop(p);
            text(ui, sub(b, 52., 0., w - 52., 36.), &say, 14.5, Weight::Semibold, text_color());
            ui.ctx.request_repaint_after(Duration::from_millis(if n == 0 || still { 60 } else { 16 }));
            return;
        }
        let ask = tr("Open Spotify’s page");
        let pick = tr("Choose the file");
        let (one, two) = (button_width(ui, ask, 14., 51., 0.), button_width(ui, pick, 14., 51., 0.));
        let k = ((w - 10.) / (one + two)).min(1.);
        if pill(ui, "history-ask", sub(b, 0., 0., one * k, 36.), ask, Some(Icon::Open), true) {
            ui.ctx.host_commands.push(HostCommand::OpenUrl(ASK.into()))
        }
        if pill(ui, "history-pick", sub(b, one * k + 10., 0., two * k, 36.), pick, Some(Icon::Folder), false) {
            self.take_history(None)
        }
    }
    /// What of the numbers came from the account, and the ways to renew it and to take it out.
    pub fn history_foot(&mut self, ui: &mut Ui, extent: Extent) {
        let (y, m, d) = model::civil_from_days(extent.from);
        let words = tf("With the history of your account since {date}: {plays}.", &[
            ("date", &i18n::format_date(Some(&y.to_string()), m as usize, d as usize)),
            ("plays", &i18n::tn("{count} play", "{count} plays", extent.plays as u64)),
        ]);
        para(ui, &words);
        ui.space(10.);
        let sure = ui.ctx.time - self.v.stats.account.out_at < 5. && self.v.stats.account.out_at > 0.;
        let (new, out) = (tr("Add a newer file"), if sure { tr("Press again to take it out") } else { tr("Take the history out") });
        let a = row(ui, 36.);
        let w = button_width(ui, new, 14., 51., 0.);
        if pill(ui, "history-new", sub(a, 0., 0., w, 36.), new, Some(Icon::Folder), false) {
            self.take_history(None)
        }
        let b = button_width(ui, out, 14., 51., 0.);
        if pill(ui, "history-out", sub(a, w + 10., 0., b.min(a.width() - w - 10.), 36.), out, Some(Icon::Undo), sure) {
            let s = &mut self.v.stats;
            s.account.out_at = if sure { 0. } else { ui.ctx.time };
            if sure && (cfg!(test) || std::fs::remove_file(path()).is_ok()) {
                (s.ledger, s.digest) = (None, None)
            }
            ui.ctx.request_repaint_after(Duration::from_secs(5))
        }
        ui.space(GAP + 4.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LARGE: &str = r#"[{"ts":"2019-07-02T12:33:20Z","ms_played":200000,"master_metadata_track_name":"Low Sun","master_metadata_album_artist_name":"Vera Lund","master_metadata_album_album_name":"Tides","spotify_track_uri":"spotify:track:aaa","ip_addr":"1.2.3.4","incognito_mode":false},
        {"ts":"2019-07-02T12:40:00Z","ms_played":1200,"master_metadata_track_name":"Low Sun","master_metadata_album_artist_name":"Vera Lund","spotify_track_uri":"spotify:track:aaa"},
        {"ts":"2019-07-03T12:40:00Z","ms_played":90000,"master_metadata_track_name":"Low Sun","master_metadata_album_artist_name":"Vera Lund","spotify_track_uri":"spotify:track:aaa","incognito_mode":true},
        {"ts":"2019-07-04T12:40:00Z","ms_played":90000,"master_metadata_track_name":null,"master_metadata_album_artist_name":null,"spotify_track_uri":null,"episode_name":"Talk"}]"#;
    const SMALL: &str = r#"[{"endTime":"2020-01-05 10:04","artistName":"Vera Lund","trackName":"Low Sun","msPlayed":180000},{"endTime":"2020-01-05 10:09","artistName":"Night Ferry","trackName":"Harbour","msPlayed":240000}]"#;

    #[test]
    fn the_package_of_spotify_is_read_and_joined_with_this_pc() {
        let dir = std::env::temp_dir().join(format!("nacre-history-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("my_spotify_data.zip");
        let inside: &[(&str, &[u8])] = &[
            ("Spotify Extended Streaming History/ReadMe.pdf", b"%PDF"),
            ("Spotify Extended Streaming History/Streaming_History_Audio_2019_0.json", LARGE.as_bytes()),
            ("Spotify Extended Streaming History/Streaming_History_Video_2019.json", b"[]"),
            ("Spotify Account Data/StreamingHistory_music_0.json", SMALL.as_bytes()),
        ];
        std::fs::write(&file, renew::tests::zip(inside, true)).unwrap();
        let count = AtomicU32::new(0);
        let all = read(&file, &count).unwrap();
        assert_eq!((all.plays.len(), count.load(Ordering::Relaxed)), (3, 3), "what was skipped, private or spoken is left out");
        let first = all.plays[0];
        assert_eq!((first.ms, all.songs[first.song as usize].uri.as_str()), (200_000, "spotify:track:aaa"));
        assert_eq!(first.at, on_the_wall(moment("2019-07-02T12:30:00Z").unwrap()));
        // It is kept and read again as it was.
        let kept = dir.join("kept.jsonl");
        save(&kept, &all).unwrap();
        let again = of_account(&kept);
        assert_eq!((again.plays.clone(), again.songs.len()), (all.plays.clone(), all.songs.len()));
        assert_eq!(again.account.map(|e| e.plays), Some(3));
        // This PC has heard one of them too, and one more.
        let mut here = Ledger { songs: vec![Song { uri: "spotify:track:bbb".into(), title: "Harbour".into(), artists: vec![ArtistRef { uri: "spotify:artist:n".into(), name: "Night Ferry".into() }], art: rustify_core::catalog::ImageSet { sources: vec![Default::default()] }, ..Default::default() }], ..Default::default() };
        let heard = all.plays[2].at;
        here.plays = vec![Play { at: heard + 20, ms: 239_000, song: 0 }, Play { at: heard + 9_000, ms: 60_000, song: 0 }];
        let both = join(again, here);
        assert_eq!(both.plays.len(), 4, "a play both have seen counts once");
        let last = &both.songs[both.plays[3].song as usize];
        assert_eq!((last.uri.as_str(), both.plays[2].song), ("spotify:track:bbb", both.plays[3].song), "and the song has its address now");
        assert!(last.key().starts_with("nacre:") && both.account.is_some());
        // Taken in once more, nothing is counted twice.
        assert_eq!(join(all.clone(), all.clone()).plays.len(), 3);
        for (name, text) in [("other.json", "{\"a\":1}"), ("none.json", "[]"), ("bad.zip", "PK")] {
            std::fs::write(dir.join(name), text).unwrap();
            assert!(read(&dir.join(name), &count).is_err(), "{name}")
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn names_and_times_of_the_files() {
        assert!(tells("a/Streaming_History_Audio_2021-2022_3.json") && tells("StreamingHistory0.json") && tells("endsong_2.json"));
        assert!(!tells("StreamingHistory_podcast_0.json") && !tells("Streaming_History_Video_2020.json") && !tells("Playlist1.json"));
        assert_eq!(moment("2000-01-02 00:01"), Some(10_958 * DAY + 60));
        assert!(moment("soon").is_none() && moment("2020-13-01T00:00:00Z").is_none());
    }
}
