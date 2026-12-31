//! Playlists that several people fill: who they are, and the links that invite somebody.
use crate::catalog::{image_set_from_sources, ImageSet};
use crate::client::ApiClient;
use crate::error::SpotifyError;
use rustify_proto::endpoints::SPCLIENT_BASE;
use serde_json::{json, Value};

/// How long an invitation works. Spotify's own ones do as well.
const WEEK_MS: u64 = 7 * 24 * 3_600_000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Member {
    pub username: String,
    pub name: String,
    pub art: ImageUrl,
    pub owner: bool,
}
/// The picture of a member. One address, as Spotify has no other sizes that matter here.
pub type ImageUrl = String;
impl Member {
    pub fn picture(&self) -> ImageSet {
        if self.art.is_empty() { ImageSet::default() } else { image_set_from_sources(&json!([{ "url": self.art }])) }
    }
}

/// Everybody who may add songs to this playlist, the owner first.
pub fn parse_members(pl: &Value) -> Vec<Member> {
    let items = pl.pointer("/members/items").and_then(Value::as_array);
    let mut all: Vec<Member> = items
        .into_iter()
        .flatten()
        .filter(|m| m["isOwner"].as_bool() == Some(true) || m["permissionLevel"].as_str().is_some_and(|l| l.eq_ignore_ascii_case("CONTRIBUTOR")))
        .filter_map(|m| {
            let user = m.pointer("/user/data")?;
            let username = user["username"].as_str().filter(|u| !u.is_empty())?.to_owned();
            let sources = user.pointer("/avatar/sources").and_then(Value::as_array);
            // The largest one, or the first where no sizes are told.
            let art = sources.into_iter().flatten().rev().max_by_key(|s| s["width"].as_u64().unwrap_or(0)).and_then(|s| s["url"].as_str());
            Some(Member {
                name: user["name"].as_str().map(str::trim).filter(|n| !n.is_empty()).unwrap_or(&username).to_owned(),
                art: art.unwrap_or_default().to_owned(),
                owner: m["isOwner"].as_bool() == Some(true),
                username,
            })
        })
        .collect();
    all.sort_by_key(|m| !m.owner);
    all
}
/// Whether the listener may do this with the playlist.
pub fn may(pl: &Value, what: &str) -> bool {
    pl["currentUserCapabilities"][what].as_bool() == Some(true)
}

fn plain(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}
fn percent(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
fn address(playlist: &str) -> Result<String, SpotifyError> {
    let id = playlist.strip_prefix("spotify:playlist:").filter(|id| plain(id));
    let id = id.ok_or_else(|| SpotifyError::Status { status: 0, body: "not a playlist".into() })?;
    Ok(format!("{SPCLIENT_BASE}/playlist-permission/v1/playlist/{id}"))
}
/// The playlist and the secret of an invitation: `https://open.spotify.com/playlist/…?pt=…`
pub fn invitation(link: &str) -> Option<(String, String)> {
    let rest = link.trim().strip_prefix("https://open.spotify.com/")?;
    let (path, query) = rest.split_once('?')?;
    let mut parts = path.trim_matches('/').split('/').skip_while(|p| *p != "playlist");
    let id = parts.nth(1).filter(|id| plain(id))?;
    let token = query.split('#').next()?.split('&').find_map(|p| p.strip_prefix("pt="))?;
    let ok = !token.is_empty() && token.len() < 256 && token.chars().all(|c| c.is_ascii_alphanumeric() || "-_.~%".contains(c));
    ok.then(|| (format!("spotify:playlist:{id}"), token.to_owned()))
}
/// Makes a link with which somebody may add songs, for a week.
pub async fn invite(api: &ApiClient, playlist: &str) -> Result<String, SpotifyError> {
    let body = json!({ "permission": { "permissionLevel": "CONTRIBUTOR" }, "ttlMs": WEEK_MS });
    let v = api.post_json(&format!("{}/permission-grant", address(playlist)?), &body).await?;
    let token = v["token"].as_str().filter(|t| !t.is_empty());
    let token = token.ok_or_else(|| SpotifyError::Status { status: 200, body: "no invitation in the answer".into() })?;
    let id = playlist.trim_start_matches("spotify:playlist:");
    Ok(format!("https://open.spotify.com/playlist/{id}?pt={}", percent(token)))
}
/// Accepts an invitation. The token is as it stands in the link.
pub async fn join(api: &ApiClient, playlist: &str, token: &str) -> Result<(), SpotifyError> {
    let url = format!("{}/permission-grant/token/{token}/claim", address(playlist)?);
    api.send_json(reqwest::Method::POST, &url, Some(&json!({}))).await.map(|_| ())
}
/// Takes somebody out, or the listener themself.
pub async fn part(api: &ApiClient, playlist: &str, username: &str) -> Result<(), SpotifyError> {
    api.delete(&format!("{}/permission/member/user/{}", address(playlist)?, percent(username))).await
}

#[test]
fn members_and_invitations_are_read() {
    let pl = json!({
        "currentUserCapabilities": { "canEditItems": true, "canAdministratePermissions": false },
        "members": { "totalCount": 3, "items": [
            { "isOwner": false, "permissionLevel": "CONTRIBUTOR", "user": { "data": { "name": " Teo ", "username": "teo", "avatar": { "sources": [{ "url": "small", "width": 64 }, { "url": "large", "width": 300 }] } } } },
            { "isOwner": false, "permissionLevel": "VIEWER", "user": { "data": { "name": "Only looks", "username": "eye" } } },
            { "isOwner": true, "permissionLevel": "CONTRIBUTOR", "user": { "data": { "name": "", "username": "mira", "avatar": null } } }
        ] }
    });
    let all = parse_members(&pl);
    assert_eq!(all.iter().map(|m| (m.name.as_str(), m.art.as_str(), m.owner)).collect::<Vec<_>>(), [("mira", "", true), ("Teo", "large", false)]);
    assert!(may(&pl, "canEditItems") && !may(&pl, "canAdministratePermissions") && !may(&pl, "canCancelMembership"));
    assert!(parse_members(&json!({})).is_empty());

    let found = invitation("https://open.spotify.com/intl-fr/playlist/abc123?si=1&pt=9f_e");
    assert_eq!(found, Some(("spotify:playlist:abc123".into(), "9f_e".into())));
    for no in ["https://open.spotify.com/playlist/abc123?si=1", "https://open.spotify.com/playlist/abc123?pt=", "https://open.spotify.com/album/abc?pt=1", "https://example.com/playlist/a?pt=1", "https://open.spotify.com/playlist/abc?pt=a/../b"] {
        assert_eq!(invitation(no), None, "{no}")
    }
    assert!(address("spotify:playlist:a/b").is_err() && address("spotify:album:a").is_err());
    assert_eq!(percent("a b/ü"), "a%20b%2F%C3%BC");
}
