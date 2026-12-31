//! The concerts of an artist, as Spotify lists them.
use crate::catalog::ImageSet;
use crate::error::SpotifyError;
use crate::pathfinder::Pathfinder;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Concert {
    pub uri: String,
    pub title: String,
    pub city: String,
    /// The hall. The whole list of an artist does not have it.
    pub venue: String,
    /// `2027-01-12T19:30+01:00`, by the clock of the place.
    pub start: String,
    pub festival: bool,
}
impl Concert {
    /// Year, month and day.
    pub fn date(&self) -> Option<(i64, u32, u32)> {
        let mut parts = self.start.get(..10)?.split('-');
        let date = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        ((1..=12).contains(&date.1) && (1..=31).contains(&date.2)).then_some(date)
    }
    /// `19:30`
    pub fn time(&self) -> Option<&str> {
        self.start.get(11..16).filter(|t| t.as_bytes()[2] == b':' && *t != "00:00")
    }
}
#[derive(Clone, Debug, Default)]
pub struct Guest {
    pub uri: String,
    pub name: String,
    pub art: ImageSet,
}
/// A place that sells tickets.
#[derive(Clone, Debug, Default)]
pub struct Offer {
    pub name: String,
    pub url: String,
    /// Lowest and highest price with the currency, where they are told.
    pub price: Option<(String, String)>,
    /// When the sale begins.
    pub from: String,
}
/// What the page of one concert says.
#[derive(Clone, Debug, Default)]
pub struct Evening {
    pub concert: Concert,
    pub country: String,
    pub doors: String,
    pub guests: Vec<Guest>,
    pub offers: Vec<Offer>,
    /// `RESCHEDULED`, `CANCELLED` and so on.
    pub status: String,
}

fn said(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().trim().to_owned()
}
fn parse(v: &Value) -> Option<Concert> {
    let v = v.get("data").unwrap_or(v);
    let c = Concert {
        uri: said(v, "uri"),
        title: said(v, "title"),
        city: said(&v["location"], "city"),
        venue: said(&v["location"], "name"),
        start: said(v, "startDateIsoString"),
        festival: v["festival"] == true,
    };
    (c.uri.starts_with("spotify:concert:") && c.date().is_some()).then_some(c)
}
/// Those of a list, the next one first.
pub fn parse_list(v: &Value) -> Vec<Concert> {
    let mut all: Vec<Concert> = v["items"].as_array().into_iter().flatten().filter_map(parse).collect();
    all.sort_by(|a, b| a.start.cmp(&b.start));
    all.dedup_by(|a, b| a.uri == b.uri);
    all
}
/// Only `https` ones, since they are opened in the browser.
fn link(v: &Value) -> Option<String> {
    v["url"].as_str().filter(|u| u.starts_with("https://")).map(String::from)
}
pub fn parse_evening(v: &Value) -> Option<Evening> {
    let v = v.pointer("/data/concert")?;
    let guest = |g: &Value| {
        let g = g.get("data").unwrap_or(g);
        let name = g.pointer("/profile/name")?.as_str()?.to_owned();
        Some(Guest { uri: said(g, "uri"), name, art: crate::catalog::image_set_any(g.pointer("/visuals/avatarImage").unwrap_or(&Value::Null)) })
    };
    let price = |v: &Value| v.as_f64().map(|n| format!("{n:.2}")).or_else(|| v.as_str().map(String::from)).filter(|s| !s.is_empty());
    let offer = |o: &Value| {
        let currency = said(o, "currency");
        let (low, high) = (price(&o["minPrice"]), price(&o["maxPrice"]));
        let price = low.or_else(|| high.clone()).map(|low| (format!("{low} {currency}").trim().to_owned(), high.map(|h| format!("{h} {currency}").trim().to_owned()).unwrap_or_default()));
        Some(Offer { name: said(o, "providerName"), url: link(o)?, price, from: said(&o["dates"], "startDateIsoString") })
    };
    let mut offers: Vec<Offer> = v.pointer("/offers/items").and_then(Value::as_array).into_iter().flatten().filter_map(offer).collect();
    let mut seen = std::collections::HashSet::new();
    offers.retain(|o| seen.insert(o.name.clone()));
    Some(Evening {
        concert: parse(v)?,
        country: said(&v["location"], "country"),
        doors: v["doorsOpenTimeIsoString"].as_str().and_then(|s| s.get(11..16)).unwrap_or_default().to_owned(),
        guests: v.pointer("/artists/items").and_then(Value::as_array).into_iter().flatten().filter_map(guest).collect(),
        offers,
        status: said(v, "status"),
    })
}

pub async fn load_all(pf: &Pathfinder, artist: &str) -> Result<Vec<Concert>, SpotifyError> {
    let v = pf.artist_concerts(artist).await?;
    Ok(v.pointer("/data/artistUnion/goods/concerts").or_else(|| v.pointer("/data/concerts/concerts")).or_else(|| v.pointer("/data/concerts")).map(parse_list).unwrap_or_default())
}
pub async fn load(pf: &Pathfinder, uri: &str) -> Result<Option<Evening>, SpotifyError> {
    Ok(parse_evening(&pf.concert(uri).await?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn one(id: &str, start: &str) -> Value {
        json!({"data": {"__typename": "ConcertV2", "uri": format!("spotify:concert:{id}"), "title": "Vera Lund", "festival": false,
            "location": {"city": "Ghent", "name": "The Glasshouse"}, "startDateIsoString": start}})
    }
    #[test]
    fn the_next_one_comes_first() {
        let v = json!({"totalCount": 3, "items": [one("b", "2027-03-02T20:00+01:00"), one("a", "2027-01-12T19:30+01:00"), one("a", "2027-01-12T19:30+01:00"), one("c", "soon")]});
        let all = parse_list(&v);
        assert_eq!(all.iter().map(|c| c.uri.as_str()).collect::<Vec<_>>(), ["spotify:concert:a", "spotify:concert:b"]);
        assert_eq!((all[0].date(), all[0].time()), (Some((2027, 1, 12)), Some("19:30")));
        assert!(parse_list(&Value::Null).is_empty());
    }
    #[test]
    fn a_concert_with_guests_and_tickets() {
        let mut v = one("a", "2027-01-12T19:30+01:00")["data"].clone();
        v["location"]["country"] = json!("BE");
        v["doorsOpenTimeIsoString"] = json!("2027-01-12T18:00+01:00");
        v["artists"] = json!({"items": [{"data": {"uri": "spotify:artist:x", "profile": {"name": "Vera Lund"}, "visuals": {"avatarImage": {"sources": [{"url": "https://img/a", "width": 640}]}}}}]});
        let offer = |name: &str, url: &str| json!({"providerName": name, "url": url, "minPrice": 32.5, "maxPrice": null, "currency": "EUR", "dates": {"startDateIsoString": "2026-12-02T19:00:00Z"}});
        v["offers"] = json!({"items": [offer("Tickets", "https://t/1"), offer("Tickets", "https://t/2"), offer("Odd", "file:///c")]});
        let e = parse_evening(&json!({"data": {"concert": v}})).unwrap();
        assert_eq!((e.doors.as_str(), e.country.as_str(), e.guests[0].name.as_str()), ("18:00", "BE", "Vera Lund"));
        assert_eq!(e.offers.len(), 1, "one for each shop, and no address that is not of the web");
        assert_eq!(e.offers[0].price, Some(("32.50 EUR".into(), String::new())));
        assert!(!e.guests[0].art.sources.is_empty());
    }
}
