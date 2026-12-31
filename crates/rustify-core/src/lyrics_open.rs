//! Two more places that know lyrics: AMLL TTML DB, a free collection made by
//! hand that is sorted by the addresses of Spotify, and NetEase Cloud Music,
//! which knows the time of each word for many songs. Neither needs a key.

use crate::lyrics::{LyricLine, Lyrics, Syllable};
use crate::lyrics_more::{alike, by_word, json, made, main_artist, ordered, parse_lrc, short_title, timed, Song, LIMIT, SAME_MS};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use serde_json::Value;

const AMLL: &str = "https://raw.githubusercontent.com/amll-dev/amll-ttml-db/main/spotify-lyrics/";
const NETEASE_FIND: &str = "https://music.163.com/api/search/get";
const NETEASE_READ: &str = "https://music.163.com/api/song/lyric/v1";

/// `1:02:03.4`, `02:03.4` or `3.4s` as milliseconds.
fn clock(s: &str) -> Option<u64> {
    let mut seconds = 0.;
    for part in s.trim().trim_end_matches('s').split(':') {
        let part: f64 = part.parse().ok().filter(|p| (0. ..100_000.).contains(p))?;
        seconds = seconds * 60. + part
    }
    Some((seconds * 1000.).round() as u64)
}
fn attribute(e: &BytesStart, name: &str) -> Option<String> {
    let a = e.attributes().flatten().find(|a| a.key.as_ref() == name.as_bytes())?;
    Some(String::from_utf8_lossy(&a.value).into_owned())
}
fn span_of(e: &BytesStart) -> Option<(u64, Option<u64>)> {
    let start = clock(&attribute(e, "begin")?)?;
    Some((start, attribute(e, "end").and_then(|s| clock(&s)).filter(|end| *end > start)))
}
/// Reads the lines and words of a TTML file. Translations, readings and the
/// voices in the background are left out.
pub(crate) fn parse_ttml(text: &str) -> Option<Vec<LyricLine>> {
    let mut reader = Reader::from_str(text);
    let mut lines: Vec<LyricLine> = Vec::new();
    let mut line: Option<LyricLine> = None;
    // How deep the reader is in something that is left out.
    let mut aside = 0usize;
    loop {
        match reader.read_event().ok()? {
            Event::Start(_) if aside > 0 => aside += 1,
            Event::End(_) if aside > 0 => aside -= 1,
            Event::Start(e) if e.local_name().as_ref() == b"p" => {
                let (start_ms, end_ms) = span_of(&e)?;
                line = Some(LyricLine { start_ms, end_ms, ..Default::default() })
            }
            Event::Start(e) if e.local_name().as_ref() == b"span" => {
                let Some(l) = line.as_mut() else { continue };
                if attribute(&e, "ttm:role").is_some() {
                    aside = 1
                } else if let Some((start_ms, end_ms)) = span_of(&e) {
                    l.syllables.push(Syllable { start: l.words.len(), start_ms, end_ms })
                }
            }
            Event::End(e) if e.local_name().as_ref() == b"p" => {
                let Some(mut l) = line.take() else { continue };
                l.words.truncate(l.words.trim_end().len());
                l.syllables.retain(|s| s.start < l.words.len());
                if !ordered(&l.syllables, l.start_ms) {
                    l.syllables.clear()
                }
                if !l.words.is_empty() {
                    lines.push(l)
                }
            }
            Event::Text(t) if aside == 0 => {
                if let Some(l) = line.as_mut() {
                    l.words.push_str(&String::from_utf8_lossy(&t).replace(['\n', '\r'], ""))
                }
            }
            Event::GeneralRef(r) if aside == 0 => {
                if let Some(l) = line.as_mut() {
                    let sign = match r.as_ref() {
                        b"amp" => Some('&'),
                        b"lt" => Some('<'),
                        b"gt" => Some('>'),
                        b"apos" => Some('\''),
                        b"quot" => Some('"'),
                        _ => r.resolve_char_ref().ok().flatten(),
                    };
                    l.words.extend(sign)
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    lines.sort_by_key(|l| l.start_ms);
    timed(&lines).then_some(lines)
}
/// The lyrics somebody wrote for exactly this song, if there are any.
pub(crate) async fn ask_amll(net: &reqwest::Client, uri: &str) -> Option<Lyrics> {
    let id = uri.strip_prefix("spotify:track:").filter(|id| id.len() == 22 && id.bytes().all(|b| b.is_ascii_alphanumeric()))?;
    let answer = net.get(format!("{AMLL}{id}.ttml")).send().await.ok()?.error_for_status().ok()?;
    let bytes = answer.bytes().await.ok().filter(|b| b.len() <= LIMIT)?;
    let lines = parse_ttml(std::str::from_utf8(&bytes).ok()?)?;
    let sync = if by_word(&lines) { "SYLLABLE_SYNCED" } else { "LINE_SYNCED" };
    Some(made(sync, lines, "AMLL TTML DB"))
}

/// `(12,34,0)` at the start, and what follows it.
fn mark(s: &str) -> Option<(u64, u64, &str)> {
    let (inside, rest) = s.strip_prefix('(')?.split_once(')')?;
    let mut n = inside.split(',');
    let (at, long) = (n.next()?.parse().ok()?, n.next()?.parse().ok()?);
    n.next()?.parse::<u64>().ok()?;
    n.next().is_none().then_some((at, long, rest))
}
/// The format of NetEase with a time for each word: `[at,long](at,long,0)word …`.
pub(crate) fn parse_yrc(text: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw in text.lines() {
        let Some((head, mut rest)) = raw.trim().strip_prefix('[').and_then(|r| r.split_once(']')) else { continue };
        let Some((Ok(start_ms), Ok(long))) = head.split_once(',').map(|(a, b)| (a.parse::<u64>(), b.parse::<u64>())) else { continue };
        let mut l = LyricLine { start_ms, end_ms: Some(start_ms + long).filter(|_| long > 0), ..Default::default() };
        while !rest.is_empty() {
            if let Some((at, long, after)) = mark(rest) {
                l.syllables.push(Syllable { start: l.words.len(), start_ms: at, end_ms: Some(at + long).filter(|_| long > 0) });
                rest = after;
                continue;
            }
            // A bracket may also be sung.
            let c = rest.chars().next().unwrap_or(' ');
            l.words.push(c);
            rest = &rest[c.len_utf8()..]
        }
        l.words.truncate(l.words.trim_end().len());
        l.syllables.retain(|s| s.start < l.words.len());
        if !ordered(&l.syllables, l.start_ms) {
            l.syllables.clear()
        }
        lines.push(l)
    }
    lines.sort_by_key(|l| l.start_ms);
    lines
}
/// Who wrote and produced the song stands between the lines there.
fn credit(l: &LyricLine, first: bool, song: &Song) -> bool {
    let w = l.words.as_str();
    let label = |mark: char| w.split_once(mark).is_some_and(|(a, _)| a.chars().count() < 24 && (a.trim_end().to_lowercase().ends_with(" by") || a.chars().any(|c| matches!(c as u32, 0x4e00..=0x9fff))));
    label('：') || label(':') || first && w.contains(" - ") && alike(w, short_title(&song.title))
}
fn sung(lines: Vec<LyricLine>, song: &Song) -> Vec<LyricLine> {
    let mut first = true;
    let mut out: Vec<LyricLine> = lines.into_iter().filter(|l| !credit(l, std::mem::take(&mut first), song)).collect();
    // One line alone only says that nobody sings.
    if out.len() < 3 {
        out.clear()
    }
    out
}
/// The song with the same name, artist and length.
fn same(found: &Value, song: &Song) -> Option<u64> {
    let name = |v: &Value| v["name"].as_str().unwrap_or("").to_owned();
    found
        .pointer("/result/songs")?
        .as_array()?
        .iter()
        .filter(|s| alike(&name(s), short_title(&song.title)))
        .filter(|s| s["artists"].as_array().is_some_and(|a| a.iter().any(|a| alike(&name(a), main_artist(&song.artist)))))
        .filter_map(|s| Some((s["duration"].as_u64()?.abs_diff(song.duration_ms), s["id"].as_u64()?)))
        .filter(|(apart, _)| *apart <= SAME_MS)
        .min()
        .map(|(_, id)| id)
}
pub(crate) async fn ask_netease(net: &reqwest::Client, song: &Song) -> Option<Lyrics> {
    let words = format!("{} {}", short_title(&song.title), main_artist(&song.artist));
    let found = json(net.get(NETEASE_FIND).query(&[("s", words.as_str()), ("type", "1"), ("limit", "10")])).await?;
    let id = same(&found, song)?.to_string();
    let v = json(net.get(NETEASE_READ).query(&[("id", id.as_str()), ("lv", "-1"), ("yv", "-1")])).await?;
    let text = |k: &str| v.pointer(&format!("/{k}/lyric")).and_then(Value::as_str).unwrap_or("");
    let lines = sung(parse_yrc(text("yrc")), song);
    if timed(&lines) && by_word(&lines) {
        return Some(made("SYLLABLE_SYNCED", lines, "NetEase"));
    }
    let lines = sung(parse_lrc(text("lrc")), song);
    timed(&lines).then(|| made("LINE_SYNCED", lines, "NetEase"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_file_by_hand_gives_words_without_what_is_beside_them() {
        let text = r#"<tt><body><div><p begin="00:01.000" end="00:02.500"><span begin="00:01.000" end="00:01.400">Rock</span> <span begin="00:01.400" end="00:01.800">&amp;</span> <span begin="00:01.800" end="00:02.400">roll</span><span ttm:role="x-translation" xml:lang="fr">autre</span><span ttm:role="x-bg"><span begin="00:02.000" end="00:02.300">(ooh)</span></span></p><p begin="1:02:03.4" end="1:02:05"><span begin="1:02:03.4" end="1:02:04">Again</span></p></div></body></tt>"#;
        let l = parse_ttml(text).unwrap();
        assert_eq!((l[0].words.as_str(), l[0].start_ms, l[0].end_ms), ("Rock & roll", 1000, Some(2500)));
        assert_eq!(l[0].syllables.iter().map(|s| (s.start, s.start_ms)).collect::<Vec<_>>(), [(0, 1000), (5, 1400), (7, 1800)]);
        assert_eq!(l[1].start_ms, 3_723_400);
        assert!(parse_ttml("<tt></tt>").is_none() && clock("a:3").is_none() && clock("3.4s") == Some(3400));
    }
    #[test]
    fn names_of_writers_are_no_lyrics() {
        let song = Song { title: "Été".into(), artist: "Nova".into(), duration_ms: 9_000 };
        let text = "{\"t\":0}\n[0,900](0,500,0)Été - (500,400,0)Nova\n[900,100](900,100,0)Produced by：(950,50,0)Nova\n[1000,900](1000,400,0)One (1400,500,0)(two)\n[2000,900](2000,400,0)Three\n[3000,900](3000,400,0)Note: (3400,100,0)four";
        let l = sung(parse_yrc(text), &song);
        assert_eq!(l.iter().map(|l| l.words.as_str()).collect::<Vec<_>>(), ["One (two)", "Three", "Note: four"]);
        assert_eq!(l[0].syllables[1].start, 4);
        assert!(sung(parse_lrc("[00:00.00]作词 : A\n[00:01.00]纯音乐，请欣赏"), &song).is_empty());
    }
    #[test]
    fn only_the_same_recording_is_taken() {
        let song = Song { title: "Été - Remastered".into(), artist: "Nova, Guest".into(), duration_ms: 200_000 };
        let one = |id: u64, name: &str, by: &str, ms: u64| json!({"id": id, "name": name, "duration": ms, "artists": [{"name": by}]});
        let found = json!({"result": {"songs": [one(1, "Été", "Other", 200_000), one(2, "Été", "Nova", 230_000), one(3, "Été", "Nova", 201_000), one(4, "Hiver", "Nova", 200_000)]}});
        assert_eq!(same(&found, &song), Some(3));
        assert_eq!(same(&json!({"result": {}}), &song), None);
    }
    #[tokio::test]
    #[ignore = "asks AMLL TTML DB and NetEase"]
    async fn the_open_places_answer() {
        let net = crate::proxy::client_builder().user_agent("Nacre-Patcher").build().unwrap();
        let l = ask_amll(&net, "spotify:track:1VoTe7qVyqyMNLgZpQeugO").await.unwrap();
        println!("AMLL: {} {} {:?}", l.sync_type, l.lines.len(), l.lines[0].words);
        assert!(by_word(&l.lines));
        assert!(ask_amll(&net, "spotify:track:0000000000000000000000").await.is_none());
        let mut some = 0;
        for (title, artist, ms) in [("Tout oublier (feat. Roméo Elvis)", "Angèle, Roméo Elvis", 202_000), ("Djadja", "Aya Nakamura", 171_000), ("Papaoutai", "Stromae", 232_000), ("Dream It Possible", "Delacey", 204_000), ("Espresso", "Sabrina Carpenter", 175_000)] {
            let song = Song { title: title.into(), artist: artist.into(), duration_ms: ms };
            let l = ask_netease(&net, &song).await;
            some += l.is_some() as u32;
            println!("{title}: {:?}", l.map(|l| (l.sync_type, l.lines.len(), l.lines[0].words.clone(), l.lines[0].start_ms)));
        }
        assert!(some >= 3);
    }
}
