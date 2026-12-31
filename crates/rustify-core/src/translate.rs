//! The lyrics in another language. Spotify has some songs translated; DeepL does the others with
//! one's own account or key, and MyMemory without any. Only the words of the song are sent, nothing about the account
//! or who listens. What was found is kept, so a song is asked for once.
use crate::login::{read_private, write_private};
use crate::lyrics::Lyrics;
use crate::user_data::data_dir;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Languages both services know, with their own names.
pub const LANGUAGES: [(&str, &str); 14] = [
    ("de", "Deutsch"),
    ("en", "English"),
    ("es", "Español"),
    ("fr", "Français"),
    ("id", "Bahasa Indonesia"),
    ("it", "Italiano"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("nl", "Nederlands"),
    ("pl", "Polski"),
    ("pt", "Português"),
    ("ru", "Русский"),
    ("tr", "Türkçe"),
    ("zh", "中文"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum By {
    Spotify,
    DeepL,
    MyMemory,
}
impl By {
    pub fn name(self) -> &'static str {
        match self {
            By::Spotify => "Spotify",
            By::DeepL => "DeepL",
            By::MyMemory => "MyMemory",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// DeepL does not know the account or the key any more.
    Key,
    /// Nothing is left of what one may ask for.
    Spent,
    /// The words are in this language already.
    Same,
    Failed,
}
/// One text for each line of the lyrics. It is empty where there is nothing to say.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Translated {
    pub by: By,
    pub lines: Vec<String>,
}

/// `fr-FR` and `FR` are both `fr`.
pub fn short(code: &str) -> String {
    code.split(['-', '_']).next().unwrap_or(code).to_ascii_lowercase()
}

// ----- the key -----

#[derive(Default, Serialize, Deserialize)]
struct Kept {
    deepl: String,
}
fn key_path() -> PathBuf {
    data_dir().join("translator.json")
}
/// The key for DeepL, as it was typed. The file is encrypted for this user of the computer.
pub fn key() -> Option<String> {
    let (kept, _) = read_private::<Kept>(&key_path()).ok()?;
    Some(kept.deepl).filter(|k| !k.is_empty())
}
pub fn keep_key(key: &str) -> bool {
    let key = key.trim();
    if key.is_empty() {
        return !key_path().exists() || std::fs::remove_file(key_path()).is_ok();
    }
    write_private(&key_path(), &Kept { deepl: key.to_owned() }).is_ok()
}

// ----- what was found before -----

const KEEP: usize = 400;
fn mark(lines: &[String], to: &str) -> u64 {
    let bytes = lines.iter().flat_map(|l| l.bytes().chain([10])).chain(to.bytes());
    bytes.fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}
fn shelf() -> PathBuf {
    data_dir().join("translations")
}
fn recall(folder: &Path, mark: u64, count: usize) -> Option<Translated> {
    let bytes = std::fs::read(folder.join(format!("{mark:016x}.json"))).ok()?;
    serde_json::from_slice::<Translated>(&bytes).ok().filter(|t| t.lines.len() == count)
}
fn remember(folder: &Path, mark: u64, found: &Translated) {
    let Ok(bytes) = serde_json::to_vec(found) else { return };
    let _ = std::fs::create_dir_all(folder);
    let _ = std::fs::write(folder.join(format!("{mark:016x}.json")), bytes);
    let Ok(files) = std::fs::read_dir(folder) else { return };
    let mut files: Vec<_> = files.flatten().filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path()))).collect();
    if files.len() > KEEP {
        files.sort();
        for (_, path) in &files[..files.len() - KEEP] {
            let _ = std::fs::remove_file(path);
        }
    }
}

// ----- the lines -----

fn silent(s: &str) -> bool {
    !s.chars().any(char::is_alphanumeric)
}
/// Every line that has to be translated, once. Choruses come back, and are paid for once.
fn distinct(lines: &[String]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    lines.iter().map(|l| l.trim()).filter(|l| !silent(l) && seen.insert(*l)).map(String::from).collect()
}
/// Puts what came back below the lines it belongs to.
fn spread(lines: &[String], known: &HashMap<String, String>, by: By) -> Result<Translated, Trouble> {
    let same = |a: &str, b: &str| {
        let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
        plain(a) == plain(b)
    };
    let one = |l: &String| known.get(l.trim()).filter(|t| !same(t, l)).map_or(String::new(), |t| t.trim().to_owned());
    let lines: Vec<String> = lines.iter().map(one).collect();
    if lines.iter().all(String::is_empty) {
        return Err(Trouble::Same);
    }
    Ok(Translated { by, lines })
}

/// Translates the lyrics into `to`, a code of two letters.
pub async fn load(l: &Lyrics, to: &str) -> Result<Translated, Trouble> {
    let to = &short(to);
    let words: Vec<String> = l.lines.iter().map(|l| l.words.clone()).collect();
    let from = l.language.as_deref().map(short).filter(|c| c.len() == 2);
    if from.as_ref() == Some(to) {
        return Err(Trouble::Same);
    }
    if let Some((_, own)) = l.translations.iter().find(|(code, own)| short(code) == *to && own.len() == words.len()) {
        let known = words.iter().map(|w| w.trim().to_owned()).zip(own.iter().cloned()).collect();
        return spread(&words, &known, By::Spotify);
    }
    let account = crate::deepl::signed_in();
    let key = key();
    let mark = mark(&words, to);
    let kept = recall(&shelf(), mark, words.len());
    // One by the other service gives way to DeepL as soon as there is an account or a key.
    if let Some(kept) = kept.clone().filter(|k| !account && key.is_none() || k.by == By::DeepL) {
        return Ok(kept);
    }
    let http = crate::proxy::client_builder().timeout(Duration::from_secs(20)).build().map_err(|_| Trouble::Failed)?;
    let lines = distinct(&words);
    if lines.is_empty() {
        return Err(Trouble::Same);
    }
    let mut trouble = None;
    for account in [true, false] {
        let known = match &key {
            _ if account && crate::deepl::signed_in() => crate::deepl::translate(&lines, to).await,
            Some(key) if !account => deepl(&http, key, &lines, from.as_deref(), to).await,
            _ => continue,
        };
        match known.and_then(|known| spread(&words, &known, By::DeepL)) {
            Ok(found) => {
                remember(&shelf(), mark, &found);
                return Ok(found);
            }
            Err(Trouble::Same) => return Err(Trouble::Same),
            Err(e) => trouble = trouble.or(Some(e)),
        }
    }
    if let Some(kept) = kept {
        return Ok(kept);
    }
    match mymemory(&http, &lines, from.as_deref(), to).await.and_then(|known| spread(&words, &known, By::MyMemory)) {
        Ok(found) => {
            remember(&shelf(), mark, &found);
            Ok(found)
        }
        // What is wrong with the account says more than what the other service could not do.
        Err(e) => Err(trouble.filter(|_| e != Trouble::Same).unwrap_or(e)),
    }
}

// ----- DeepL -----

/// How many texts one request may have.
const TEXTS: usize = 50;
fn deepl_target(to: &str) -> String {
    match to {
        "en" => "EN-US".into(),
        "pt" => "PT-BR".into(),
        "zh" => "ZH-HANS".into(),
        to => to.to_ascii_uppercase(),
    }
}
fn deepl_body(lines: &[String], song: &str, from: Option<&str>, to: &str) -> Value {
    let mut body = json!({
        "text": lines,
        "target_lang": deepl_target(to),
        // The whole song tells what a single line means. It is not counted.
        "context": song,
        "split_sentences": "0",
    });
    if let Some(from) = from {
        body["source_lang"] = from.to_ascii_uppercase().into();
    }
    body
}
fn deepl_hosts(key: &str) -> [&'static str; 2] {
    const HOSTS: [&str; 2] = ["https://api-free.deepl.com", "https://api.deepl.com"];
    if key.ends_with(":fx") { HOSTS } else { [HOSTS[1], HOSTS[0]] }
}
async fn deepl(http: &reqwest::Client, key: &str, lines: &[String], from: Option<&str>, to: &str) -> Result<HashMap<String, String>, Trouble> {
    let mut song = String::new();
    for line in lines {
        if song.len() + line.len() > 6_000 {
            break;
        }
        song.push_str(line);
        song.push('\n');
    }
    let mut known = HashMap::new();
    let hosts = deepl_hosts(key);
    let mut host = 0;
    for part in lines.chunks(TEXTS) {
        let (mut from, mut again) = (from, true);
        let v: Value = loop {
            let ask = http
                .post(format!("{}/v2/translate", hosts[host]))
                .header("Authorization", format!("DeepL-Auth-Key {key}"))
                .json(&deepl_body(part, &song, from, to));
            let answer = ask.send().await.map_err(|_| Trouble::Failed)?;
            match answer.status().as_u16() {
                200 => break answer.json().await.map_err(|_| Trouble::Failed)?,
                // A key of the other plan belongs to the other address.
                403 if host == 0 && known.is_empty() => host = 1,
                401 | 403 => return Err(Trouble::Key),
                456 => return Err(Trouble::Spent),
                // It does not translate from every language there is a code for.
                400 if from.is_some() => from = None,
                429 | 500.. if again => {
                    again = false;
                    tokio::time::sleep(Duration::from_millis(1200)).await
                }
                _ => return Err(Trouble::Failed),
            }
        };
        let texts = v["translations"].as_array().filter(|t| t.len() == part.len()).ok_or(Trouble::Failed)?;
        known.extend(part.iter().cloned().zip(texts.iter().map(|t| t["text"].as_str().unwrap_or_default().to_owned())));
    }
    Ok(known)
}

// ----- MyMemory -----

/// Bytes of one question.
const QUESTION: usize = 480;
fn questions(lines: &[String]) -> Vec<Vec<String>> {
    let mut all: Vec<Vec<String>> = Vec::new();
    let mut size = QUESTION;
    for line in lines.iter().filter(|l| l.len() <= QUESTION) {
        if size + line.len() + 1 > QUESTION {
            all.push(Vec::new());
            size = 0;
        }
        size += line.len() + 1;
        all.last_mut().unwrap().push(line.clone());
    }
    all
}
fn unescape(s: &str) -> String {
    s.replace("&#39;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}
/// The lines of one answer.
fn mymemory_lines(v: &Value, count: usize) -> Result<Vec<String>, Trouble> {
    let status = v["responseStatus"].as_u64().or_else(|| v["responseStatus"].as_str()?.parse().ok());
    if v["quotaFinished"].as_bool() == Some(true) || status == Some(429) {
        return Err(Trouble::Spent);
    }
    let text = v["responseData"]["translatedText"].as_str().unwrap_or_default();
    if status != Some(200) {
        return Err(if text.contains("DISTINCT") { Trouble::Same } else { Trouble::Failed });
    }
    let lines: Vec<String> = text.split('\n').map(|l| unescape(l.trim())).collect();
    if lines.len() == count { Ok(lines) } else { Err(Trouble::Failed) }
}
async fn mymemory_ask(http: &reqwest::Client, lines: &[String], pair: &str) -> Result<Vec<String>, Trouble> {
    let ask = http.get("https://api.mymemory.translated.net/get").query(&[("q", lines.join("\n").as_str()), ("langpair", pair)]);
    let answer = ask.send().await.map_err(|_| Trouble::Failed)?;
    if answer.status().as_u16() == 429 {
        return Err(Trouble::Spent);
    }
    let v: Value = answer.json().await.map_err(|_| Trouble::Failed)?;
    mymemory_lines(&v, lines.len())
}
async fn mymemory(http: &reqwest::Client, lines: &[String], from: Option<&str>, to: &str) -> Result<HashMap<String, String>, Trouble> {
    let to = if to == "zh" { "zh-CN" } else { to };
    let pair = format!("{}|{to}", from.unwrap_or("Autodetect"));
    let parts = questions(lines);
    let mut known = HashMap::new();
    // Three at a time: a song is there at once, and the service is not overrun.
    for some in parts.chunks(3) {
        let ask = |n: usize| {
            let part = some.get(n);
            let pair = &pair;
            async move {
                let Some(part) = part else { return Ok(Vec::new()) };
                match mymemory_ask(http, part, pair).await {
                    // Lines were run together, so each half is asked for on its own.
                    Err(Trouble::Failed) if part.len() > 1 => {
                        let (a, b) = part.split_at(part.len() / 2);
                        let (a, b) = tokio::join!(mymemory_ask(http, a, pair), mymemory_ask(http, b, pair));
                        let or = |r: Result<Vec<String>, Trouble>, n: usize| r.unwrap_or_else(|_| vec![String::new(); n]);
                        Ok([or(a, part.len() / 2), or(b, part.len() - part.len() / 2)].concat())
                    }
                    other => other,
                }
            }
        };
        let (a, b, c) = tokio::join!(ask(0), ask(1), ask(2));
        for (part, found) in some.iter().zip([a, b, c]) {
            known.extend(part.iter().cloned().zip(found?).filter(|(_, t)| !t.is_empty()));
        }
    }
    if known.is_empty() { Err(Trouble::Failed) } else { Ok(known) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::LyricLine;

    fn words(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|l| l.to_string()).collect()
    }
    #[test]
    fn a_chorus_is_asked_for_once_and_shown_every_time() {
        let song = words(&["Paper boats", "♪", " Paper boats ", "Oh oh", "Home"]);
        assert_eq!(distinct(&song), ["Paper boats", "Oh oh", "Home"]);
        let known = [("Paper boats", "Bateaux de papier"), ("Oh oh", "Oh, oh"), ("Home", "Maison")];
        let known = known.map(|(a, b)| (a.to_string(), b.to_string())).into();
        let found = spread(&song, &known, By::DeepL).unwrap();
        assert_eq!(found.lines, ["Bateaux de papier", "", "Bateaux de papier", "", "Maison"], "what is the same is not said twice");
        let same = [("Home".to_string(), "HOME!".to_string())].into();
        assert_eq!(spread(&song, &same, By::DeepL), Err(Trouble::Same));
    }
    #[test]
    fn questions_are_as_long_as_the_service_takes() {
        let lines: Vec<String> = (0..60).map(|n| format!("line {n} of a song that nobody wrote")).collect();
        let parts = questions(&lines);
        assert!(parts.iter().all(|p| p.join("\n").len() <= QUESTION) && parts.len() < 8);
        assert_eq!(parts.concat(), lines);
        assert!(questions(&["é".repeat(300)]).is_empty());
    }
    #[test]
    fn answers_of_mymemory() {
        let v = |status: Value, text: &str, spent: bool| json!({"responseData": {"translatedText": text}, "quotaFinished": spent, "responseStatus": status});
        assert_eq!(mymemory_lines(&v(json!(200), "L&#39;eau\n Le feu ", false), 2).unwrap(), ["L'eau", "Le feu"]);
        assert_eq!(mymemory_lines(&v(json!("200"), "one", false), 2), Err(Trouble::Failed));
        assert_eq!(mymemory_lines(&v(json!(200), "a", true), 1), Err(Trouble::Spent));
        assert_eq!(mymemory_lines(&v(json!("403"), "PLEASE SELECT TWO DISTINCT LANGUAGES", false), 1), Err(Trouble::Same));
    }
    #[test]
    fn deepl_gets_the_song_as_context_and_the_right_address() {
        let body = deepl_body(&words(&["Home"]), "Home\nAway\n", Some("en"), "pt");
        assert_eq!((body["target_lang"].as_str(), body["source_lang"].as_str()), (Some("PT-BR"), Some("EN")));
        assert_eq!(body["context"], "Home\nAway\n");
        assert!(deepl_hosts("abc:fx")[0].contains("free") && !deepl_hosts("abc")[0].contains("free"));
    }
    #[test]
    fn found_ones_are_kept_and_the_oldest_go() {
        let folder = std::env::temp_dir().join(format!("nacre-translations-{}", std::process::id()));
        let found = Translated { by: By::MyMemory, lines: words(&["a", ""]) };
        for n in 0..KEEP as u64 + 5 {
            remember(&folder, n, &found)
        }
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), KEEP);
        assert_eq!(recall(&folder, KEEP as u64 + 4, 2), Some(found));
        assert_eq!(recall(&folder, KEEP as u64 + 4, 3), None, "of other lyrics");
        std::fs::remove_dir_all(folder).unwrap();
        assert_ne!(mark(&words(&["a", "b"]), "fr"), mark(&words(&["ab"]), "fr"));
    }
    #[tokio::test]
    async fn what_spotify_translated_comes_first() {
        let line = |w: &str| LyricLine { words: w.into(), ..Default::default() };
        let mut l = Lyrics { lines: vec![line("Home"), line("Away")], language: Some("en".into()), ..Default::default() };
        l.translations = vec![("fr-FR".into(), words(&["Maison", "Loin"]))];
        let found = load(&l, "fr").await.unwrap();
        assert_eq!((found.by, found.lines), (By::Spotify, words(&["Maison", "Loin"])));
        assert_eq!(load(&l, "en-US").await, Err(Trouble::Same));
    }
    /// Asks the real service about an invented verse.
    #[tokio::test]
    #[ignore = "needs the network"]
    async fn mymemory_translates_a_verse() {
        let http = crate::proxy::client_builder().build().unwrap();
        let lines = words(&["Paper boats are leaving the quiet harbour", "Every window keeps a little light", "I will wait until the morning"]);
        let known = mymemory(&http, &lines, None, "fr").await.unwrap();
        println!("{known:#?}");
        assert_eq!(known.len(), 3);
    }
}
