//! DeepL with one's own account instead of a key. DeepL runs a server for other programs at
//! mcp.deepl.com, and a free account is enough for it. The sign-in happens in the browser, on DeepL's
//! own page: the app gets a pass, and never sees a password.
use crate::login::{read_private, write_private};
use crate::translate::Trouble;
use crate::user_data::data_dir;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const HOST: &str = "https://mcp.deepl.com";
/// How long the browser page may stay open.
const PATIENCE: Duration = Duration::from_secs(300);
/// What one question may hold with a free account: 5000 characters, and 50 texts.
const LETTERS: usize = 4_500;
const TEXTS: usize = 50;

#[derive(Clone, Default, Serialize, Deserialize)]
struct Pass {
    client: String,
    access: String,
    refresh: String,
    /// Second at which `access` ends.
    until: u64,
}
fn path() -> PathBuf {
    data_dir().join("deepl-account.json")
}
fn pass() -> Option<Pass> {
    read_private::<Pass>(&path()).ok().map(|p| p.0).filter(|p| !p.access.is_empty())
}
pub fn signed_in() -> bool {
    pass().is_some()
}
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
fn http() -> Result<reqwest::Client, Trouble> {
    crate::proxy::client_builder().timeout(Duration::from_secs(25)).build().map_err(|_| Trouble::Failed)
}
fn secret() -> Result<String, Trouble> {
    let mut bytes = [0; 32];
    SystemRandom::new().fill(&mut bytes).map_err(|_| Trouble::Failed)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}
fn with(url: &str, fields: &[(&str, &str)]) -> Result<reqwest::Url, Trouble> {
    reqwest::Url::parse_with_params(url, fields).map_err(|_| Trouble::Failed)
}
async fn form(http: &reqwest::Client, url: &str, fields: &[(&str, &str)]) -> Result<reqwest::Response, Trouble> {
    let body = with(HOST, fields)?.query().unwrap_or_default().to_owned();
    let ask = http.post(url).header("Content-Type", "application/x-www-form-urlencoded").header("Accept", "application/json");
    ask.body(body).send().await.map_err(|_| Trouble::Failed)
}

// ----- signing in -----

/// What the browser shows once it is over, in the language of the app.
#[derive(Clone)]
pub struct Farewell {
    pub done: String,
    pub failed: String,
    pub back: String,
}
/// A sign-in that waits for the browser.
pub struct Door {
    /// The page of DeepL to open.
    pub url: String,
    host: String,
    client: String,
    verifier: String,
    state: String,
    back: String,
    listener: TcpListener,
}

pub async fn knock() -> Result<Door, Trouble> {
    knock_at(HOST).await
}
async fn knock_at(host: &str) -> Result<Door, Trouble> {
    // Only this computer can reach it, and only while the sign-in lasts.
    let listener = TcpListener::bind("127.0.0.1:0").await.map_err(|_| Trouble::Failed)?;
    let port = listener.local_addr().map_err(|_| Trouble::Failed)?.port();
    let back = format!("http://127.0.0.1:{port}/deepl");
    let about = json!({
        "client_name": "Rustify",
        "redirect_uris": [back],
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": "none",
    });
    let answer = http()?.post(format!("{host}/.idp/register")).json(&about).send().await.map_err(|_| Trouble::Failed)?;
    if !answer.status().is_success() {
        return Err(Trouble::Failed);
    }
    let v: Value = answer.json().await.map_err(|_| Trouble::Failed)?;
    let client = v["client_id"].as_str().ok_or(Trouble::Failed)?.to_owned();
    let (verifier, state) = (secret()?, secret()?);
    let challenge = URL_SAFE_NO_PAD.encode(ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes()));
    let url = with(&format!("{host}/.idp/auth"), &[
        ("response_type", "code"),
        ("client_id", &client),
        ("redirect_uri", &back),
        ("scope", "offline_access"),
        // Without it some servers give no pass that can be renewed.
        ("prompt", "consent"),
        ("state", &state),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("resource", &format!("{HOST}/v1/mcp")),
    ])?;
    Ok(Door { url: url.into(), host: host.into(), client, verifier, state, back, listener })
}

/// The first line of what a browser asks, and the fields in it.
fn asked(head: &str) -> Option<(String, HashMap<String, String>)> {
    let target = head.lines().next()?.strip_prefix("GET ")?.split(' ').next()?;
    let url = reqwest::Url::parse("http://127.0.0.1").ok()?.join(target).ok()?;
    Some((url.path().to_owned(), url.query_pairs().into_owned().collect()))
}
async fn head(stream: &mut TcpStream) -> Option<String> {
    let (mut all, mut part) = (Vec::new(), [0; 2048]);
    while !all.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut part)).await.ok()?.ok()?;
        if n == 0 || all.len() > 32_768 {
            return None;
        }
        all.extend_from_slice(&part[..n]);
    }
    String::from_utf8(all).ok()
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;")
}
fn page(words: &Farewell, ok: bool) -> String {
    let (title, mark) = if ok { (&words.done, "M15 25.5l7 7 12-15") } else { (&words.failed, "M17 17l16 16M33 17L17 33") };
    include_str!("deepl.html").replace("{title}", &escape(title)).replace("{back}", &escape(&words.back)).replace("{mark}", mark)
}
async fn reply(stream: &mut TcpStream, status: &str, body: &str) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(head.as_bytes()).await;
    let _ = stream.write_all(body.as_bytes()).await;
    let _ = stream.shutdown().await;
}

impl Door {
    /// Waits until the browser is back, and keeps the pass.
    pub async fn open(self, words: Farewell) -> Result<(), Trouble> {
        let pass = tokio::time::timeout(PATIENCE, self.wait(&words)).await.map_err(|_| Trouble::Failed)??;
        write_private(&path(), &pass).map_err(|_| Trouble::Failed)?;
        *LINE.lock().await = None;
        Ok(())
    }
    async fn wait(&self, words: &Farewell) -> Result<Pass, Trouble> {
        loop {
            let Ok((mut stream, _)) = self.listener.accept().await else { return Err(Trouble::Failed) };
            let Some((at, fields)) = head(&mut stream).await.as_deref().and_then(asked) else { continue };
            // Anything else that knocks here, such as a page that guesses, is not the answer.
            if at != "/deepl" || fields.get("state") != Some(&self.state) {
                reply(&mut stream, "404 Not Found", "").await;
                continue;
            }
            let pass = match fields.get("code") {
                Some(code) => self.trade(code).await,
                None => Err(Trouble::Key),
            };
            reply(&mut stream, "200 OK", &page(words, pass.is_ok())).await;
            return pass;
        }
    }
    async fn trade(&self, code: &str) -> Result<Pass, Trouble> {
        let fields = [
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", &self.back),
            ("client_id", &self.client),
            ("code_verifier", &self.verifier),
            ("resource", &format!("{HOST}/v1/mcp")),
        ];
        let answer = form(&http()?, &format!("{}/.idp/token", self.host), &fields).await?;
        if !answer.status().is_success() {
            return Err(Trouble::Failed);
        }
        let v: Value = answer.json().await.map_err(|_| Trouble::Failed)?;
        handed(&v, &Pass { client: self.client.clone(), ..Default::default() }).ok_or(Trouble::Failed)
    }
}
/// The pass in an answer. What it leaves out stays as it was.
fn handed(v: &Value, old: &Pass) -> Option<Pass> {
    Some(Pass {
        client: old.client.clone(),
        access: v["access_token"].as_str()?.to_owned(),
        refresh: v["refresh_token"].as_str().unwrap_or(&old.refresh).to_owned(),
        until: now() + v["expires_in"].as_u64().unwrap_or(3600),
    })
}

/// Forgets the account here, and tells DeepL that the pass is not used any more.
pub async fn sign_out() {
    let old = pass();
    let _ = std::fs::remove_file(path());
    *LINE.lock().await = None;
    if let (Some(old), Ok(http)) = (old, http()) {
        let token = if old.refresh.is_empty() { &old.access } else { &old.refresh };
        let _ = form(&http, &format!("{HOST}/.idp/revoke"), &[("token", token), ("client_id", &old.client)]).await;
    }
}
async fn renew(http: &reqwest::Client, host: &str, old: &Pass) -> Result<Pass, Trouble> {
    if old.refresh.is_empty() {
        return Err(Trouble::Key);
    }
    let fields = [("grant_type", "refresh_token"), ("refresh_token", old.refresh.as_str()), ("client_id", &old.client)];
    let answer = form(http, &format!("{host}/.idp/token"), &fields).await?;
    match answer.status().as_u16() {
        200 => handed(&answer.json().await.map_err(|_| Trouble::Failed)?, old).ok_or(Trouble::Failed),
        400 | 401 => Err(Trouble::Key),
        _ => Err(Trouble::Failed),
    }
}

// ----- translating -----

/// An open conversation with the server.
struct Line {
    http: reqwest::Client,
    host: String,
    pass: Pass,
    session: Option<String>,
    /// What the tool that translates wants to know, by the names it uses.
    wants: Value,
    count: u64,
}
static LINE: tokio::sync::Mutex<Option<Line>> = tokio::sync::Mutex::const_new(None);

/// The message with this number, in an answer that is either plain or a stream of events.
fn message(body: &str, id: u64) -> Option<Value> {
    let ours = |v: &Value| v["id"].as_u64() == Some(id);
    if let Ok(v) = serde_json::from_str::<Value>(body) {
        return Some(v).filter(ours);
    }
    body.replace("\r\n", "\n").split("\n\n").find_map(|event| {
        let data: Vec<&str> = event.lines().filter_map(|l| l.strip_prefix("data:")).map(|l| l.strip_prefix(' ').unwrap_or(l)).collect();
        serde_json::from_str::<Value>(&data.join("\n")).ok().filter(ours)
    })
}
impl Line {
    async fn post(&self, body: &Value) -> Result<reqwest::Response, Trouble> {
        let mut ask = self
            .http
            .post(format!("{}/v1/mcp", self.host))
            .bearer_auth(&self.pass.access)
            .header("Accept", "application/json, text/event-stream")
            .header("MCP-Protocol-Version", "2025-06-18")
            .json(body);
        if let Some(session) = &self.session {
            ask = ask.header("Mcp-Session-Id", session);
        }
        ask.send().await.map_err(|_| Trouble::Failed)
    }
    async fn call(&mut self, method: &str, params: Value) -> Result<Value, Trouble> {
        self.count += 1;
        let id = self.count;
        let answer = self.post(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})).await?;
        match answer.status().as_u16() {
            200..=299 => {}
            401 | 403 => return Err(Trouble::Key),
            429 | 456 => return Err(Trouble::Spent),
            _ => return Err(Trouble::Failed),
        }
        if let Some(session) = answer.headers().get("mcp-session-id").and_then(|s| s.to_str().ok()) {
            self.session = Some(session.to_owned());
        }
        let body = answer.text().await.map_err(|_| Trouble::Failed)?;
        let v = message(&body, id).ok_or(Trouble::Failed)?;
        v.get("result").cloned().ok_or(Trouble::Failed)
    }
    async fn dial(http: reqwest::Client, host: &str, pass: Pass) -> Result<Self, Trouble> {
        let mut line = Self { http, host: host.into(), pass, session: None, wants: Value::Null, count: 0 };
        let about = json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": {"name": "Rustify", "version": env!("CARGO_PKG_VERSION")},
        });
        line.call("initialize", about).await?;
        line.post(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).await?;
        let mut from = json!({});
        for _ in 0..5 {
            let v = line.call("tools/list", from).await?;
            let tool = v["tools"].as_array().and_then(|t| t.iter().find(|t| t["name"] == "translate-text"));
            if let Some(tool) = tool {
                line.wants = tool["inputSchema"]["properties"].clone();
                return Ok(line);
            }
            let Some(next) = v["nextCursor"].as_str() else { break };
            from = json!({"cursor": next});
        }
        Err(Trouble::Failed)
    }
}

/// Whether a field takes a list.
fn takes_list(field: &Value) -> bool {
    let is = |t: &Value| t == "array" || t.as_array().is_some_and(|t| t.iter().any(|t| t == "array"));
    let any = |of: &str| field[of].as_array().is_some_and(|a| a.iter().any(|f| is(&f["type"])));
    is(&field["type"]) || any("anyOf") || any("oneOf")
}
fn code(to: &str) -> &str {
    match to {
        "en" => "en-US",
        "pt" => "pt-BR",
        "zh" => "zh-Hans",
        to => to,
    }
}
/// The question, by the names the server gave. The language it is in is left for DeepL to find out.
fn question(wants: &Value, lines: &[String], to: &str) -> Option<Value> {
    let wants = wants.as_object()?;
    let find = |start: &str| {
        let plain = |k: &str| k.to_ascii_lowercase().starts_with(start);
        wants.iter().find(|(k, _)| plain(k))
    };
    let (text, how) = find("text")?;
    let mut ask = Map::new();
    ask.insert(text.clone(), if takes_list(how) { json!(lines) } else { json!(lines.join("\n")) });
    let (target, how) = find("target")?;
    ask.insert(target.clone(), if takes_list(how) { json!([code(to)]) } else { json!(code(to)) });
    Some(Value::Object(ask))
}
/// A list of so many texts, wherever it is in an answer.
fn listed(v: &Value, count: usize) -> Option<Vec<String>> {
    let said = |v: &Value| {
        let named = ["text", "translatedText", "translated_text", "translation"].iter().find_map(|k| v[*k].as_str());
        v.as_str().or(named).map(String::from)
    };
    match v {
        Value::Array(all) => {
            let texts: Option<Vec<String>> = all.iter().map(said).collect();
            texts.filter(|t| t.len() == count).or_else(|| all.iter().find_map(|v| listed(v, count)))
        }
        Value::Object(all) => all.values().find_map(|v| listed(v, count)),
        _ => None,
    }
}
fn answered(v: &Value, count: usize) -> Result<Vec<String>, Trouble> {
    let texts: Vec<&str> = v["content"].as_array().into_iter().flatten().filter_map(|c| c["text"].as_str()).collect();
    if v["isError"] == true {
        let said = texts.join(" ").to_lowercase();
        let spent = ["quota", "limit", "too many", "456", "429"].iter().any(|w| said.contains(w));
        return Err(if spent { Trouble::Spent } else { Trouble::Failed });
    }
    if let Some(found) = listed(&v["structuredContent"], count) {
        return Ok(found);
    }
    for text in &texts {
        if let Some(found) = serde_json::from_str::<Value>(text).ok().and_then(|v| listed(&v, count)) {
            return Ok(found);
        }
    }
    // One entry for each text, and then what language it was.
    if texts.len() >= count && (count > 1 || !texts[0].trim_start().starts_with('{')) {
        return Ok(texts[..count].iter().map(|t| t.to_string()).collect());
    }
    let lines: Vec<String> = texts.first().map(|t| t.trim_end().split('\n').map(String::from).collect()).unwrap_or_default();
    if lines.len() == count { Ok(lines) } else { Err(Trouble::Failed) }
}
/// Parts that a free account may ask for.
fn parts(lines: &[String]) -> Vec<&[String]> {
    let (mut all, mut from, mut size) = (Vec::new(), 0, 0);
    for (i, line) in lines.iter().enumerate() {
        let n = line.chars().count() + 1;
        if i > from && (size + n > LETTERS || i - from == TEXTS) {
            all.push(&lines[from..i]);
            (from, size) = (i, 0);
        }
        size += n;
    }
    if from < lines.len() {
        all.push(&lines[from..]);
    }
    all
}

/// Translates the lines with the account that is signed in.
pub async fn translate(lines: &[String], to: &str) -> Result<HashMap<String, String>, Trouble> {
    // One at a time, so that a pass is renewed once.
    let mut line = LINE.lock().await;
    let pass = pass().ok_or(Trouble::Key)?;
    let found = ask(&mut line, HOST, pass, lines, to, &|p| drop(write_private(&path(), p))).await;
    if found.is_err() {
        *line = None;
    }
    found
}
async fn ask(line: &mut Option<Line>, host: &str, pass: Pass, lines: &[String], to: &str, keep: &(dyn Fn(&Pass) + Sync)) -> Result<HashMap<String, String>, Trouble> {
    let http = http()?;
    let mut pass = pass;
    let mut renewed = false;
    if pass.until < now() + 30 && !pass.refresh.is_empty() {
        pass = renew(&http, host, &pass).await?;
        keep(&pass);
        (*line, renewed) = (None, true);
    }
    let mut known = HashMap::new();
    let all = parts(lines);
    let mut at = 0;
    let mut again = true;
    while at < all.len() {
        let part = all[at];
        let one = async {
            if line.is_none() {
                *line = Some(Line::dial(http.clone(), host, pass.clone()).await?);
            }
            let line = line.as_mut().unwrap();
            let args = question(&line.wants, part, to).ok_or(Trouble::Failed)?;
            let v = line.call("tools/call", json!({"name": "translate-text", "arguments": args})).await?;
            answered(&v, part.len())
        };
        match one.await {
            Ok(texts) => {
                known.extend(part.iter().cloned().zip(texts));
                at += 1;
            }
            Err(Trouble::Key) if !renewed => {
                pass = renew(&http, host, &pass).await?;
                keep(&pass);
                (*line, renewed) = (None, true);
            }
            // A conversation that was left alone for long is over on their side.
            Err(Trouble::Failed) if again => (*line, again) = (None, false),
            Err(e) => return Err(e),
        }
    }
    Ok(known)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn words(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|l| l.to_string()).collect()
    }
    #[test]
    fn it_asks_by_the_names_the_server_uses() {
        let text = json!({"anyOf": [{"type": "string"}, {"type": "array"}]});
        let one = question(&json!({"text": text, "targetLangCode": {"type": "string"}, "context": {}}), &words(&["Home"]), "en").unwrap();
        assert_eq!(one, json!({"text": ["Home"], "targetLangCode": "en-US"}), "a free account may not send a context");
        let many = question(&json!({"texts": {"type": "array"}, "target_langs": {"type": "array"}}), &words(&["Home"]), "fr").unwrap();
        assert_eq!(many, json!({"texts": ["Home"], "target_langs": ["fr"]}));
        assert!(question(&json!({"query": {}}), &words(&["Home"]), "fr").is_none());
    }
    #[test]
    fn answers_in_every_shape() {
        let is = words(&["Maison", "Loin"]);
        let plain = json!({"content": [{"type": "text", "text": "Maison"}, {"type": "text", "text": "Loin"}, {"type": "text", "text": "Detected source language: en"}]});
        assert_eq!(answered(&plain, 2).unwrap(), is);
        let inside = json!({"translations": [{"detected": "en", "text": "Maison"}, {"detected": "en", "text": "Loin"}]});
        assert_eq!(answered(&json!({"content": [{"type": "text", "text": inside.to_string()}]}), 2).unwrap(), is);
        assert_eq!(answered(&json!({"structuredContent": {"results": [{"lang": "fr", "translations": ["Maison", "Loin"]}]}}), 2).unwrap(), is);
        assert_eq!(answered(&json!({"content": [{"type": "text", "text": "Maison\nLoin"}]}), 2).unwrap(), is);
        assert_eq!(answered(&json!({"isError": true, "content": [{"text": "Quota exceeded"}]}), 2), Err(Trouble::Spent));
        assert_eq!(answered(&json!({"content": []}), 2), Err(Trouble::Failed));
    }
    #[test]
    fn streams_and_plain_answers() {
        let v = json!({"jsonrpc": "2.0", "id": 3, "result": {}});
        assert!(message(&v.to_string(), 3).is_some() && message(&v.to_string(), 4).is_none());
        let stream = format!(": hello\r\n\r\nevent: message\r\ndata: {{\"method\":\"x\"}}\r\n\r\nevent: message\r\ndata: {v}\r\n\r\n");
        assert_eq!(message(&stream, 3), Some(v));
    }
    #[test]
    fn a_long_song_is_asked_for_in_parts() {
        let lines: Vec<String> = (0..120).map(|n| format!("line {n}")).collect();
        assert_eq!(parts(&lines).iter().map(|p| p.len()).collect::<Vec<_>>(), [50, 50, 20]);
        let long = vec!["é".repeat(3000), "a".repeat(3000), "b".into()];
        assert_eq!(parts(&long).iter().map(|p| p.len()).collect::<Vec<_>>(), [1, 2]);
        assert!(parts(&[]).is_empty());
    }

    /// Stands in for DeepL: gives a pass that ends, renews it, and answers in a stream.
    async fn stand_in(seen: Arc<Mutex<Vec<String>>>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let host = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let seen = seen.clone();
                tokio::spawn(async move {
                    let mut all = Vec::new();
                    let (head, body) = loop {
                        let mut part = [0; 4096];
                        let n = stream.read(&mut part).await.unwrap_or(0);
                        if n == 0 {
                            return;
                        }
                        all.extend_from_slice(&part[..n]);
                        let text = String::from_utf8_lossy(&all).into_owned();
                        let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                        let long = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:")?.trim().parse().ok());
                        if body.len() >= long.unwrap_or(0) {
                            break (head.to_owned(), body.to_owned());
                        }
                    };
                    let at = head.split(' ').nth(1).unwrap().to_owned();
                    let mut kind = "application/json";
                    let (status, answer) = match at.as_str() {
                        "/.idp/register" => (201, json!({"client_id": "app"}).to_string()),
                        "/.idp/token" if body.contains("refresh_token=old") => (200, json!({"access_token": "new", "expires_in": 900}).to_string()),
                        "/.idp/token" => (200, json!({"access_token": "first", "refresh_token": "old", "expires_in": 900}).to_string()),
                        _ if !head.contains("Bearer new") => (401, String::new()),
                        _ => {
                            let v: Value = serde_json::from_str(&body).unwrap();
                            let result = match v["method"].as_str().unwrap() {
                                "initialize" => json!({"protocolVersion": "2025-06-18"}),
                                "tools/list" => json!({"tools": [{"name": "translate-text", "inputSchema": {"properties": {"text": {"type": ["string", "array"]}, "targetLang": {"type": "string"}}}}]}),
                                "tools/call" => {
                                    let to = v["params"]["arguments"]["targetLang"].as_str().unwrap().to_owned();
                                    let texts = v["params"]["arguments"]["text"].as_array().unwrap();
                                    json!({"content": texts.iter().map(|t| json!({"type": "text", "text": format!("{to}:{}", t.as_str().unwrap())})).collect::<Vec<_>>()})
                                }
                                _ => Value::Null,
                            };
                            kind = "text/event-stream";
                            (200, format!("event: message\ndata: {}\n\n", json!({"jsonrpc": "2.0", "id": v["id"], "result": result})))
                        }
                    };
                    seen.lock().unwrap().push(format!("{at} {body}"));
                    let head = format!("HTTP/1.1 {status} X\r\nContent-Type: {kind}\r\nMcp-Session-Id: s1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", answer.len());
                    let _ = stream.write_all((head + &answer).as_bytes()).await;
                });
            }
        });
        host
    }
    async fn browser(url: &str) -> String {
        crate::proxy::client_builder().no_proxy().build().unwrap().get(url).send().await.unwrap().text().await.unwrap()
    }
    #[tokio::test]
    async fn from_the_browser_to_a_translated_line() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let host = stand_in(seen.clone()).await;
        let door = knock_at(&host).await.unwrap();
        let url = reqwest::Url::parse(&door.url).unwrap();
        let field = |name: &str| url.query_pairs().find(|(k, _)| k == name).unwrap().1.into_owned();
        assert_eq!((field("code_challenge_method"), field("client_id")), ("S256".into(), "app".into()));
        assert!(field("redirect_uri").starts_with("http://127.0.0.1:"));
        assert!(!door.url.contains(&door.verifier), "the verifier stays here until the end");
        let (back, state) = (field("redirect_uri"), field("state"));
        let words_ = Farewell { done: "Signed in".into(), failed: "Not <signed> in".into(), back: "Back to the music".into() };
        let waiting = tokio::spawn(async move { door.wait(&words_).await });
        assert_eq!(browser(&format!("{back}?code=stolen&state=guess")).await, "", "only an answer to our question counts");
        assert!(browser(&format!("{back}?code=c0de&state={state}")).await.contains("Signed in"));
        let pass = waiting.await.unwrap().unwrap();
        assert_eq!((pass.access.as_str(), pass.refresh.as_str()), ("first", "old"));

        // The first pass is refused, so it is renewed, kept, and the question is asked again.
        let (mut line, kept) = (None, Mutex::new(Vec::new()));
        let song = words(&["Home", "Away"]);
        let keep = |p: &Pass| kept.lock().unwrap().push(p.clone());
        let known = ask(&mut line, &host, pass, &song, "fr", &keep).await.unwrap();
        assert_eq!((known["Home"].as_str(), known["Away"].as_str()), ("fr:Home", "fr:Away"));
        let kept = kept.into_inner().unwrap();
        assert_eq!((kept.len(), kept[0].access.as_str(), kept[0].refresh.as_str()), (1, "new", "old"));
        // The conversation stays open for the next song.
        let before = seen.lock().unwrap().len();
        ask(&mut line, &host, kept[0].clone(), &song, "de", &|_| ()).await.unwrap();
        assert_eq!(seen.lock().unwrap().len(), before + 1);
    }
    #[test]
    fn the_page_shows_words_and_nothing_else() {
        let words = Farewell { done: "Signed in".into(), failed: "<script>".into(), back: "Back".into() };
        assert!(page(&words, true).contains("Signed in") && page(&words, false).contains("&lt;script>"));
        assert!(!page(&words, true).contains("{title}") && !page(&words, true).contains("http"), "it loads nothing from elsewhere");
    }
}
