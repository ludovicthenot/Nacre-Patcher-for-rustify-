//! Lyrics from other places, for songs Spotify has none for: a file next to a
//! local song, LRCLIB (timed, often word by word), the two of `lyrics_open` and
//! lyrics.ovh (plain text).
//! Only the names of the song and its length are sent, never anything about
//! the account.

use crate::client::ApiClient;
use crate::error::SpotifyError;
use crate::local_files;
use crate::lyrics_open::{ask_amll, ask_netease};
use crate::lyrics::{load_lyrics, LyricLine, Lyrics, Syllable};
use serde_json::Value;
use std::time::Duration;

/// What the other places need to know to find a song.
#[derive(Clone, Debug, Default)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub duration_ms: u64,
}

const LRCLIB: &str = "https://lrclib.net/api/search";
const OVH: &str = "https://api.lyrics.ovh/v1/";
/// Timed lyrics belong to one recording. Another length means another one.
pub(crate) const SAME_MS: u64 = 3_000;
pub(crate) const LIMIT: usize = 2 << 20;

/// Letters and digits only, so that spelling and signs do not matter.
fn plain(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}
/// The title without "- Remastered 2011", "(feat. …)" and the like.
pub(crate) fn short_title(title: &str) -> &str {
    let mut end = title.len();
    for mark in [" - ", " (", " [", " feat. ", " ft. "] {
        if let Some(i) = title.find(mark).filter(|&i| i > 0) {
            end = end.min(i);
        }
    }
    title[..end].trim()
}
/// The first of several artists.
pub(crate) fn main_artist(names: &str) -> &str {
    names.split([',', ';']).next().unwrap_or(names).trim()
}
pub(crate) fn alike(a: &str, b: &str) -> bool {
    let (a, b) = (plain(a), plain(b));
    !a.is_empty() && !b.is_empty() && (a.contains(&b) || b.contains(&a))
}

/// `12:34.56` as milliseconds.
fn stamp(s: &str) -> Option<u64> {
    let (minutes, seconds) = s.trim().split_once(':')?;
    let minutes: u64 = minutes.parse().ok()?;
    // Some files write 12:34:56.
    let seconds: f64 = seconds.replace(':', ".").parse().ok()?;
    (0. ..60.).contains(&seconds).then(|| minutes * 60_000 + (seconds * 1000.).round() as u64)
}

/// Reads an LRC file: `[mm:ss.xx] words`, where words may carry `<mm:ss.xx>`
/// marks of their own.
pub fn parse_lrc(text: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim_start_matches('\u{feff}').trim();
        let mut starts = Vec::new();
        while let Some((mark, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let Some(ms) = stamp(mark) else { break };
            starts.push(ms);
            rest = after.trim_start();
        }
        if starts.is_empty() {
            continue;
        }
        let mut words = String::new();
        let mut syllables: Vec<Syllable> = Vec::new();
        let mut parts = rest.split('<');
        words.push_str(parts.next().unwrap_or(""));
        for part in parts {
            match part.split_once('>').and_then(|(m, after)| Some((stamp(m)?, after))) {
                Some((start_ms, after)) => {
                    if let Some(last) = syllables.last_mut() {
                        last.end_ms = Some(start_ms).filter(|&t| t > last.start_ms);
                    }
                    if !after.trim().is_empty() {
                        syllables.push(Syllable { start: words.len(), start_ms, end_ms: None });
                    }
                    words.push_str(after);
                }
                None => {
                    words.push('<');
                    words.push_str(part)
                }
            }
        }
        words.truncate(words.trim_end().len());
        let once = starts.len() == 1;
        for start_ms in starts {
            // The marks fit the first time the line is sung only.
            let good = once && ordered(&syllables, start_ms);
            lines.push(LyricLine {
                start_ms,
                end_ms: None,
                words: words.clone(),
                syllables: if good { syllables.clone() } else { Vec::new() },
            });
        }
    }
    lines.sort_by_key(|l| l.start_ms);
    lines
}
pub(crate) fn ordered(s: &[Syllable], from: u64) -> bool {
    s.first().is_some_and(|c| c.start_ms + 50 >= from)
        && s.windows(2).all(|w| w[0].start_ms < w[1].start_ms && w[0].start < w[1].start)
}

/// One YAML value as LRCLIB writes them. Blocks over several lines never hold
/// a line of a song, so they are refused.
fn scalar(v: &str) -> Option<String> {
    let v = v.trim();
    if let Some(v) = v.strip_prefix('\'') {
        return Some(v.strip_suffix('\'')?.replace("''", "'"));
    }
    if v.starts_with('"') {
        if let Ok(s) = serde_json::from_str(v) {
            return Some(s);
        }
        // YAML knows a few marks more than JSON.
        let v = v.replace("\\x", "\\u00").replace("\\e", "").replace("\\'", "'");
        return serde_json::from_str(&v).ok();
    }
    (!v.starts_with(['|', '>', '&', '*', '{', '['])).then(|| v.to_owned())
}
/// Reads the format in which LRCLIB keeps the time of every word.
fn parse_words(text: &str) -> Option<Vec<LyricLine>> {
    let mut lines: Vec<LyricLine> = Vec::new();
    let mut inside = false;
    // Whether the line that is being read is one of its words.
    let mut word = false;
    let mut spoken = String::new();
    let close = |line: Option<&mut LyricLine>, spoken: &mut String| {
        if let Some(l) = line {
            // The words must spell the line, or the light would run ahead.
            if spoken.trim_end() != l.words.trim_end() || !ordered(&l.syllables, l.start_ms) {
                l.syllables.clear();
            }
        }
        spoken.clear();
    };
    for raw in text.lines() {
        if !raw.starts_with([' ', '-']) {
            inside = raw.trim_end() == "lines:";
            continue;
        }
        if !inside {
            continue;
        }
        let field = raw.trim_start();
        if let Some(v) = raw.strip_prefix("- text:") {
            close(lines.last_mut(), &mut spoken);
            lines.push(LyricLine { words: scalar(v)?, ..Default::default() });
            word = false;
        } else if let Some(v) = field.strip_prefix("- text:") {
            let line = lines.last_mut()?;
            line.syllables.push(Syllable { start: spoken.len(), start_ms: 0, end_ms: None });
            spoken.push_str(&scalar(v)?);
            word = true;
        } else if let Some((key, v)) = field.split_once(':') {
            let line = lines.last_mut()?;
            let at = v.trim().parse::<u64>().ok();
            match (key, at) {
                ("start_ms", Some(ms)) if word => line.syllables.last_mut()?.start_ms = ms,
                ("end_ms", Some(ms)) if word => line.syllables.last_mut()?.end_ms = Some(ms),
                ("start_ms", Some(ms)) => line.start_ms = ms,
                ("end_ms", Some(ms)) => line.end_ms = Some(ms).filter(|&e| e > line.start_ms),
                _ => {}
            }
        }
    }
    close(lines.last_mut(), &mut spoken);
    let sorted = lines.windows(2).all(|w| w[0].start_ms <= w[1].start_ms);
    (sorted && lines.last()?.start_ms > 0).then_some(lines)
}

pub(crate) fn timed(lines: &[LyricLine]) -> bool {
    lines.iter().filter(|l| !l.words.trim().is_empty()).count() > 1
}
pub fn by_word(lines: &[LyricLine]) -> bool {
    let sung = lines.iter().filter(|l| !l.words.trim().is_empty()).count();
    sung > 0 && lines.iter().filter(|l| !l.syllables.is_empty()).count() * 2 >= sung
}
pub(crate) fn made(sync: &str, lines: Vec<LyricLine>, from: &str) -> Lyrics {
    let is_rtl = lines
        .iter()
        .flat_map(|l| l.words.chars())
        .find(|c| c.is_alphabetic())
        .is_some_and(|c| matches!(c as u32, 0x0590..=0x08ff | 0xfb1d..=0xfdff | 0xfe70..=0xfeff));
    Lyrics {
        sync_type: sync.into(),
        lines,
        provider: Some(from.to_lowercase()),
        provider_display_name: Some(from.into()),
        language: None,
        is_rtl,
        translations: Vec::new(),
    }
}
fn untimed(text: &str, from: &str) -> Option<Lyrics> {
    let mut lines: Vec<LyricLine> = Vec::new();
    for words in text.lines().map(str::trim) {
        if words.is_empty() && lines.last().is_none_or(|l| l.words.is_empty()) {
            continue;
        }
        lines.push(LyricLine { words: words.into(), ..Default::default() });
    }
    while lines.last().is_some_and(|l| l.words.is_empty()) {
        lines.pop();
    }
    (!lines.is_empty()).then(|| made("UNSYNCED", lines, from))
}

/// Whether both were timed to the same recording: most lines start together.
fn together(ours: &[LyricLine], theirs: &[LyricLine]) -> bool {
    let sung = |l: &&LyricLine| l.words.chars().any(char::is_alphabetic);
    let mut apart: Vec<u64> = ours
        .iter()
        .filter(sung)
        .filter_map(|l| theirs.iter().filter(sung).map(|t| t.start_ms.abs_diff(l.start_ms)).min())
        .collect();
    apart.sort_unstable();
    !apart.is_empty() && apart[apart.len() / 2] <= 350 && apart[apart.len() * 3 / 4] <= 900
}

/// Picks the best of the answers of LRCLIB. With `ours`, the lines Spotify
/// has, only one that knows the time of each word and agrees with them.
fn choose(found: &Value, song: &Song, ours: Option<&Lyrics>) -> Option<Lyrics> {
    let field = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    let mut near: Vec<(u64, &Value)> = found
        .as_array()?
        .iter()
        .filter(|v| {
            alike(&field(v, "trackName"), short_title(&song.title))
                && alike(&field(v, "artistName"), main_artist(&song.artist))
        })
        .map(|v| {
            let ms = v.get("duration").and_then(Value::as_f64).unwrap_or(0.) * 1000.;
            ((ms as u64).abs_diff(song.duration_ms), v)
        })
        .collect();
    near.sort_by_key(|(apart, _)| *apart);
    let same = || near.iter().filter(|(apart, _)| *apart <= SAME_MS).map(|(_, v)| *v);
    let known = ours.filter(|l| l.sync_type != "UNSYNCED" && timed(&l.lines));
    for v in same() {
        let words = parse_words(&field(v, "lyricsfile")).filter(|l| by_word(l));
        if let Some(lines) = words {
            if known.is_none_or(|k| together(&k.lines, &lines)) {
                return Some(made("SYLLABLE_SYNCED", lines, "LRCLIB"));
            }
        }
    }
    if known.is_some() {
        return None;
    }
    for v in same() {
        let lines = parse_lrc(&field(v, "syncedLyrics"));
        if timed(&lines) {
            return Some(made("LINE_SYNCED", lines, "LRCLIB"));
        }
    }
    if ours.is_some() {
        return None;
    }
    if same().any(|v| v.get("instrumental").and_then(Value::as_bool) == Some(true)) {
        return Some(made("UNSYNCED", Vec::new(), "LRCLIB"));
    }
    near.iter()
        .filter(|(apart, _)| *apart <= 15_000)
        .find_map(|(_, v)| untimed(&field(v, "plainLyrics"), "LRCLIB"))
}

pub(crate) async fn json(request: reqwest::RequestBuilder) -> Option<Value> {
    let answer = request.send().await.ok()?.error_for_status().ok()?;
    let bytes = answer.bytes().await.ok().filter(|b| b.len() <= LIMIT * 4)?;
    serde_json::from_slice(&bytes).ok()
}
/// Asks LRCLIB. The answers are kept as they are, because the best one also
/// depends on what Spotify has.
async fn ask(net: &reqwest::Client, song: &Song) -> Option<Value> {
    let query = [
        ("track_name", short_title(&song.title)),
        ("artist_name", main_artist(&song.artist)),
    ];
    json(net.get(LRCLIB).query(&query)).await
}
async fn ask_ovh(net: &reqwest::Client, song: &Song) -> Option<Lyrics> {
    let mut url = reqwest::Url::parse(OVH).ok()?;
    url.path_segments_mut()
        .ok()?
        .pop_if_empty()
        .extend([main_artist(&song.artist), short_title(&song.title)]);
    let v = json(net.get(url)).await?;
    let text = v.get("lyrics")?.as_str()?;
    // Some answers begin with a headline.
    let text = match text.split_once('\n') {
        Some((first, rest)) if first.starts_with("Paroles de la chanson") => rest,
        _ => text,
    };
    untimed(text, "lyrics.ovh")
}
/// A file with the same name as a local song, ending in `.lrc`.
fn beside(uri: &str) -> Option<Lyrics> {
    let path = local_files::path_for_uri(uri)?.with_extension("lrc");
    let size = std::fs::metadata(&path).ok()?.len();
    if size > LIMIT as u64 {
        return None;
    }
    let text = String::from_utf8_lossy(&std::fs::read(&path).ok()?).into_owned();
    let lines = parse_lrc(&text);
    if timed(&lines) {
        let sync = if by_word(&lines) { "SYLLABLE_SYNCED" } else { "LINE_SYNCED" };
        return Some(made(sync, lines, "LRC"));
    }
    untimed(&text, "LRC")
}

/// Lyrics for a song from the first place that has good ones. `others` allows
/// to ask places outside of Spotify.
pub async fn load(
    api: &ApiClient,
    uri: &str,
    song: Option<Song>,
    others: bool,
) -> Result<Lyrics, SpotifyError> {
    let local = local_files::is_local_uri(uri);
    if local {
        let uri = uri.to_owned();
        if let Ok(Some(l)) = tokio::task::spawn_blocking(move || beside(&uri)).await {
            return Ok(l);
        }
    }
    let song = song.filter(|s| {
        others
            && s.duration_ms > 0
            && !plain(short_title(&s.title)).is_empty()
            && !plain(main_artist(&s.artist)).is_empty()
            && !(local && s.artist == "Local Files")
    });
    let net = crate::proxy::client_builder()
        .user_agent(concat!("Nacre-Patcher/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(9))
        .build()
        .ok();
    let (song, net) = match (song, net) {
        (Some(s), Some(n)) => (s, n),
        _ if local => return Err(nothing()),
        _ => return load_lyrics(api, uri).await,
    };
    // All are asked at once, so nobody waits for one after the other.
    let asked = tokio::spawn({
        let (net, song, uri) = (net.clone(), song.clone(), uri.to_owned());
        async move { tokio::join!(ask(&net, &song), ask_amll(&net, &uri)) }
    });
    let stop = asked.abort_handle();
    let ours = if local { Err(nothing()) } else { load_lyrics(api, uri).await };
    let ours = ours.and_then(|l| if l.lines.is_empty() { Err(nothing()) } else { Ok(l) });
    if ours.as_ref().is_ok_and(|l| by_word(&l.lines)) {
        stop.abort();
        return ours;
    }
    // With lines at hand the exact words are a bonus that may not take long.
    let patience = Duration::from_millis(if ours.is_ok() { 2_500 } else { 10_000 });
    let until = tokio::time::Instant::now() + patience;
    let found = tokio::time::timeout_at(until, asked).await.ok().and_then(|r| r.ok());
    stop.abort();
    let (lrclib, amll) = found.unwrap_or_default();
    let known = ours.as_ref().ok();
    let better = amll.filter(|l| fits(l, known)).or_else(|| lrclib.and_then(|v| choose(&v, &song, known)));
    if let Some(l) = better.as_ref().filter(|l| by_word(&l.lines)) {
        return Ok(l.clone());
    }
    // Only a song whose words have no time yet is worth another question. What it answers has to agree with
    // the lines that are there.
    let words = tokio::time::timeout_at(until, ask_netease(&net, &song)).await.ok().flatten();
    if let Some(l) = words.filter(|l| fits(l, better.as_ref().or(known))) {
        return Ok(l);
    }
    match (ours, better) {
        (_, Some(l)) => Ok(l),
        (Ok(l), None) => Ok(l),
        (Err(e), None) => ask_ovh(&net, &song).await.ok_or(e),
    }
}
/// Whether timed lyrics are better than the ones at hand and belong to the same recording.
fn fits(new: &Lyrics, known: Option<&Lyrics>) -> bool {
    match known.filter(|l| l.sync_type != "UNSYNCED" && timed(&l.lines)) {
        Some(k) => by_word(&new.lines) && together(&k.lines, &new.lines),
        None => timed(&new.lines),
    }
}
fn nothing() -> SpotifyError {
    SpotifyError::Status { status: 404, body: "no lyrics".into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const WORDS: &str = "version: '1.0'\nmetadata:\n  title: \"a\\x1FA\"\n  duration_ms: 9000\nlines:\n- text: C'est l'été\n  start_ms: 1000\n  end_ms: 2400\n  words:\n  - text: 'C''est '\n    start_ms: 1000\n  - text: \"l'\"\n    start_ms: 1500\n  - text: été\n    start_ms: 1700\n    end_ms: 2300\n- text: ''\n  start_ms: 3000\n- text: Reste encore\n  start_ms: 5000\n  words:\n  - text: 'Reste '\n    start_ms: 5000\n  - text: demain\n    start_ms: 5400\nplain: |-\n  C'est l'été\n";

    #[test]
    fn words_get_their_own_time_and_a_wrong_spelling_is_dropped() {
        let l = parse_words(WORDS).unwrap();
        assert_eq!(l.len(), 3);
        assert_eq!((l[0].words.as_str(), l[0].end_ms), ("C'est l'été", Some(2400)));
        let starts: Vec<_> = l[0].syllables.iter().map(|s| (s.start, s.start_ms)).collect();
        assert_eq!(starts, [(0, 1000), (6, 1500), (8, 1700)]);
        assert_eq!(l[0].syllables[2].end_ms, Some(2300));
        assert!(l[1].words.is_empty() && l[2].syllables.is_empty());
        assert!(parse_words("version: '1.0'\nlines: []\n").is_none());
    }

    #[test]
    fn lrc_files_with_marks_repeats_and_headers() {
        let l = parse_lrc("[ar:Someone]\r\n[00:12.50][01:00.00] Again\r\n[00:01.2]<00:01.20>One <00:01.80>two<00:02.10>\n[00:20:30] <3 you\nno time\n");
        let all: Vec<_> = l.iter().map(|l| (l.start_ms, l.words.as_str())).collect();
        assert_eq!(all, [(1200, "One two"), (12_500, "Again"), (20_300, "<3 you"), (60_000, "Again")]);
        assert_eq!(l[0].syllables.len(), 2);
        assert_eq!((l[0].syllables[1].start, l[0].syllables[1].end_ms), (4, Some(2100)));
        assert!(l[2].syllables.is_empty());
    }

    #[test]
    fn the_right_recording_is_chosen() {
        let song = Song {
            title: "Été - Remastered 2011".into(),
            artist: "Nova, Guest".into(),
            duration_ms: 9_000,
        };
        let answer = |artist: &str, seconds: f64, words: &str, lrc: &str| json!({
            "trackName": "Été (feat. Guest)", "artistName": artist, "duration": seconds,
            "lyricsfile": words, "syncedLyrics": lrc, "plainLyrics": "one\n\n\ntwo"
        });
        let lrc = "[00:01.00] C'est l'été\n[00:05.00] Reste demain";
        // Somebody else's song, and a longer version of ours.
        let found = json!([answer("Other", 9., WORDS, lrc), answer("Nova", 30., WORDS, lrc)]);
        assert!(choose(&found, &song, None).is_none());
        let found = json!([answer("Nova", 9.4, "", lrc), answer("Nova feat. Guest", 11., WORDS, lrc)]);
        let best = choose(&found, &song, None).unwrap();
        assert_eq!(best.sync_type, "SYLLABLE_SYNCED");
        assert_eq!(best.provider_display_name.as_deref(), Some("LRCLIB"));
        // Lines from Spotify are only replaced by words that agree with them.
        let ours = made("LINE_SYNCED", parse_lrc(lrc), "Musixmatch");
        assert!(choose(&found, &song, Some(&ours)).is_some());
        let late = made("LINE_SYNCED", parse_lrc("[00:03.00] a\n[00:07.00] b"), "Musixmatch");
        assert!(choose(&found, &song, Some(&late)).is_none());
        // Text without any time still gains from lines.
        let bare = untimed("a\nb", "Musixmatch").unwrap();
        let found = json!([answer("Nova", 9.4, "", lrc)]);
        assert_eq!(choose(&found, &song, Some(&bare)).unwrap().sync_type, "LINE_SYNCED");
        let found = json!([answer("Nova", 18., "", "")]);
        let plain = choose(&found, &song, None).unwrap();
        assert_eq!((plain.sync_type.as_str(), plain.lines.len()), ("UNSYNCED", 3));
    }

    #[tokio::test]
    #[ignore = "asks LRCLIB and lyrics.ovh"]
    async fn the_other_places_answer() {
        let net = crate::proxy::client_builder().user_agent("Nacre-Patcher").build().unwrap();
        for (title, artist, ms) in [
            ("Papaoutai", "Stromae", 232_000),
            ("Blinding Lights", "The Weeknd", 200_000),
            ("アイドル", "YOASOBI", 213_000),
            ("Bohemian Rhapsody - Remastered 2011", "Queen", 354_000),
            ("Tout oublier (feat. Roméo Elvis)", "Angèle, Roméo Elvis", 202_000),
            ("Espresso", "Sabrina Carpenter", 175_000),
            ("Around the World", "Daft Punk", 429_000),
        ] {
            let song = Song { title: title.into(), artist: artist.into(), duration_ms: ms };
            let found = ask(&net, &song).await;
            let n = found.as_ref().and_then(|v| v.as_array()).map_or(0, |a| a.len());
            let l = found.and_then(|v| choose(&v, &song, None));
            println!("{title}: {n} answers, {:?}", l.map(|l| (l.sync_type, l.lines.len())));
        }
        let song = Song { title: "Papaoutai".into(), artist: "Stromae".into(), duration_ms: 232_000 };
        let l = ask_ovh(&net, &song).await;
        println!("lyrics.ovh: {:?}", l.as_ref().map(|l| l.lines.len()));
        assert!(l.is_some());
    }
}
