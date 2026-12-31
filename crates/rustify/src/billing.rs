//! Who is behind the song, in the big player: one scene with the artist on the left, whose photo melts into
//! its color, and everybody who worked on the song on the right.
use crate::*;
use look::{ease_out, smooth};
use menus::Menu;
use rust_glass::{geometry::lerp, paint::Feather};

const CORNER: f32 = look::PANEL;
const PERSON: f32 = 56.;
const SONG: f32 = 56.;
/// The scene is never lower than this.
const LEAST: f32 = 430.;

/// How many people and how many songs have room below each other in `h`. People come first.
fn share(h: f32, people: usize, songs: usize) -> (usize, usize) {
    const HEAD: f32 = 46.;
    let people = people.min((((h - HEAD) / PERSON).max(1.)) as usize).min(5);
    let rest = h - HEAD - people as f32 * PERSON - 18. - HEAD;
    (people, songs.min((rest / SONG).max(0.) as usize).min(4))
}

impl Desk {
    /// Draws it into the scrolled view, which has room for `high`. Returns how tall it is.
    pub fn billing(&mut self, ui: &mut Ui, song: &Track, high: f32) -> f32 {
        let lead = song.artists.iter().find(|a| a.uri.starts_with("spotify:artist:")).cloned();
        let route = lead.as_ref().map(|a| Route::item(&a.uri));
        if let Some(r) = &route {
            self.ensure(r)
        }
        if song.uri.starts_with("spotify:track:") && self.v.side_credits.0 != song.uri {
            self.v.side_credits = (song.uri.clone(), None);
            self.jobs.credits(song.uri.clone())
        }
        let page = route.and_then(|r| self.pages.get(&r).cloned());
        let artist = match page.as_deref() {
            Some(Page::Artist(p)) => Some(p),
            _ => None,
        };
        let known = self.v.side_credits.1.as_ref().filter(|_| self.v.side_credits.0 == song.uri);
        let mut people = known.map(|c| sidebar::credit_rows(c, 5)).unwrap_or_default();
        if people.is_empty() {
            let role = |n| if n == 0 { tr("Main artist") } else { tr("Featured artist") };
            people = song.artists.iter().enumerate().map(|(n, a)| CreditPerson { name: a.name.clone(), role: role(n).into(), uri: Some(a.uri.clone()).filter(|u| !u.is_empty()) }).collect()
        }
        let songs: Vec<Track> = artist.map_or(Vec::new(), |p| p.top_tracks.iter().filter(|t| t.uri != song.uri).take(4).cloned().collect());

        let w = ui.available_width();
        let wide = w >= 780.;
        let photo_low = 380.;
        let h = if wide { high.clamp(LEAST, 620.) } else { photo_low + 46. + people.len().min(5) as f32 * PERSON + 18. + if songs.is_empty() { 0. } else { 46. + songs.len() as f32 * SONG } + 20. };
        let a = ui.allocate(vec2(w, h));

        // What is written comes once the scene has arrived, and leaves with it.
        let still = self.extra.reduce || ui.ctx.theme.reduce_motion;
        let here = self.v.stage.folded;
        let k = if still { 1. } else { ui.ctx.animate_bool(ui.make_id("billing-here"), here, Tuning::new(0.42, 1.)).clamp(0., 1.) };
        let id = ui.make_id("billing-came");
        let since = if here { motion::since(ui.ctx, id, &song.uri) } else { f64::NEG_INFINITY };

        let art = match artist {
            Some(p) if !p.header_art.sources.is_empty() => &p.header_art,
            Some(p) if !p.art.sources.is_empty() => &p.art,
            _ => &song.art,
        };
        let hex = self.art.color(art).or(song.color).unwrap_or(0x3a3a3c);
        let goal = Color::hex(hex);
        let mut part = |n: u8, v: f32| if still { v } else { ui.ctx.animate(Id::new(("billing-tint", n)), v, Tuning::new(0.6, 1.)).clamp(0., 1.) };
        let (ground, light) = circle::shades(Color::rgb(part(0, goal.r), part(1, goal.g), part(2, goal.b)));

        let (old_clip, old_mask, was) = (ui.clip, ui.mask, ui.opacity);
        let side = if wide { sub(a, 0., 0., (a.width() * 0.56).round(), a.height()) } else { sub(a, 0., 0., a.width(), photo_low) };
        let (r, over) = hit(ui, ("billing-open", &song.uri), side, tr("Open artist details"));
        ui.painter().gradient(a, CORNER, ground.fade(0.94), ground.lerp(Color::BLACK, 0.5).fade(0.94), vec2(0.4, 1.));
        // The mask of the scrolled view stays: the photo leaves under the same soft edge.
        let soft = if wide { Feather { right: side.width() * 0.5, ..Feather::default() } } else { Feather { bottom: side.height() * 0.5, ..Feather::default() } };
        ui.mask = ui.painter().add_mask(side, CORNER, false, soft);
        ui.clip = old_clip.intersect(side);
        let near = 1.1 - 0.08 * smooth(k) + 0.02 * over;
        self.still_of(ui, side, art, 0., 1., near, side.width().max(side.height()));
        // Behind the words on it.
        let dark = ground.lerp(Color::BLACK, 0.55);
        ui.painter().gradient(rect(side.left(), side.bottom() - 330., side.width(), 330.), 0., dark.fade(0.), dark.fade(1.), vec2(0., 1.));
        (ui.clip, ui.mask) = (old_clip, old_mask);
        ui.painter().stroke(a, CORNER, 1., Color::white(0.1));

        let mut arrived = |ui: &mut Ui, n: usize, b: Rect| {
            let t = if here { motion::arrived(ui.ctx, since, 3 + 2 * n) } else { 1. };
            ui.opacity = was * k * t;
            b.translate(vec2(0., 18. * (1. - t)))
        };
        let mut own = false;
        self.billing_artist(ui, side, artist, lead.as_ref(), light, k, since, &mut arrived, &mut own);
        let body = if wide { Rect { min: vec2(side.right() + 6., a.top() + 24.), max: vec2(a.right() - 22., a.bottom() - 20.) } } else { Rect { min: vec2(a.left() + 14., side.bottom() + 6.), max: vec2(a.right() - 14., a.bottom() - 14.) } };
        let (n, m) = if wide { share(body.height(), people.len(), songs.len()) } else { (people.len().min(5), songs.len()) };
        let mut y = body.top();
        let b = arrived(ui, 1, rect(body.left(), y, body.width(), 30.));
        text(ui, sub(b, 10., 0., b.width() - 110., 30.), tr("Credits"), 18., Weight::Bold, Color::WHITE);
        if song.uri.starts_with("spotify:track:") {
            let label = tr("Show all");
            let long = ui.ctx.measure(label, 13., Weight::Semibold).x;
            if link_text_ex(ui, "billing-all", rect(b.right() - long - 10., b.top() + 5., long + 1., 20.), label, 13., Weight::Semibold, Color::white(0.7)).0 {
                self.open_credits(ui.ctx, song.clone())
            }
        }
        y += 42.;
        for (i, p) in people.iter().take(n).enumerate() {
            let b = arrived(ui, 2 + i, rect(body.left(), y, body.width(), PERSON));
            self.billing_person(ui, b, i, p, song, light);
            y += PERSON
        }
        if m > 0 {
            y += 18.;
            let b = arrived(ui, 3 + n, rect(body.left(), y, body.width(), 30.));
            text(ui, sub(b, 10., 0., b.width() - 20., 30.), tr("Popular"), 18., Weight::Bold, Color::WHITE);
            y += 42.;
            for (i, t) in songs.iter().take(m).enumerate() {
                let b = arrived(ui, 4 + n + i, rect(body.left(), y, body.width(), SONG));
                self.song_line(ui, b, i, t);
                y += SONG
            }
        }
        ui.opacity = was;
        if r.clicked() && !own {
            if let Some(lead) = &lead {
                self.open_artist_modal(&lead.uri, ui.ctx.time)
            }
        }
        h
    }
    /// The name over the lower end of the photo.
    #[allow(clippy::too_many_arguments)]
    fn billing_artist(&mut self, ui: &mut Ui, side: Rect, artist: Option<&ArtistPage>, lead: Option<&ArtistRef>, light: Color, k: f32, since: f64, arrived: &mut dyn FnMut(&mut Ui, usize, Rect) -> Rect, own: &mut bool) {
        let w = side.width() - 56.;
        let name = artist.map(|p| p.name.as_str()).or(lead.map(|a| a.name.as_str())).unwrap_or(tr("Artist"));
        let size = (52. * (w - 40.) / ui.ctx.measure(name, 52., Weight::Bold).x.max(1.)).clamp(30., 52.);
        let title = clamp(ui, name, size, Weight::Bold, w - 40., 2);
        let bio = artist.map(|p| strip_html(&p.bio)).unwrap_or_default();
        let bio = (!bio.is_empty()).then(|| clamp(ui, &bio, 14.5, Weight::Regular, w.min(460.), 3));
        let bio_high = bio.as_ref().map_or(0., |l| l.size.y + 14.);
        let mut y = side.bottom() - 26. - 40. - 16. - bio_high - 50. - 6. - title.size.y;
        let b = arrived(ui, 0, rect(side.left() + 28., y, w, title.size.y));
        ui.painter().text(b.min, &title, Color::WHITE);
        if artist.is_some_and(|p| p.verified) {
            verified_badge(ui, vec2(b.left() + title.size.x + 20., b.top() + title.size.y.min(size * 1.3) * 0.5 + 2.), 22.)
        }
        y += title.size.y + 6.;
        let Some(p) = artist else {
            let b = arrived(ui, 1, rect(side.left() + 28., y, w, 22.));
            return text(ui, b, if lead.is_some() { tr("Loading artist details…") } else { tr("No artist details available") }, 14.5, Weight::Medium, Color::white(0.7));
        };
        let b = arrived(ui, 1, rect(side.left() + 28., y, w, 48.));
        let climb = if since.is_finite() && !ui.ctx.theme.reduce_motion { ease_out(stage::phase(ui.ctx.time, since + 0.1, 1.)) } else { 1. };
        text(ui, sub(b, 0., 0., w, 28.), &format_count((p.monthly_listeners as f64 * climb as f64).round() as u64), 24., Weight::Bold, light);
        text(ui, sub(b, 0., 28., w, 18.), tr("Monthly listeners"), 13.5, Weight::Medium, Color::white(0.7));
        y += 50.;
        if let Some(l) = &bio {
            let b = arrived(ui, 2, rect(side.left() + 28., y + 8., w, l.size.y));
            ui.painter().text(b.min, l, Color::white(0.84));
            y += bio_high
        }
        let b = arrived(ui, 3, rect(side.left() + 28., y + 16., w, 40.));
        if k < 0.3 {
            return;
        }
        let on = self.saved(&p.uri);
        let label = if on { tr("Following|done") } else { tr("Follow") };
        let wide = button_width(ui, label, 14., 58., 118.);
        if button(ui, ("billing-follow", &p.uri), rect(b.left(), b.top(), wide, 40.), label, Some(if on { Icon::Check } else { Icon::Plus }), 14., Tone::Main, !on) {
            *own = true;
            self.follow(ui.ctx, p, !on)
        }
        let label = tr("Read more");
        let long = button_width(ui, label, 14., 40., 104.);
        let c = rect(b.left() + wide + 10., b.top(), long, 40.);
        let (r, h) = hit(ui, ("billing-more", &p.uri), c, label);
        let c = c.shrink(1.5 * press(ui, &r));
        ui.painter().fill(c, Corner::Capsule, Color::white(0.12 + 0.1 * h));
        center(ui, c, label, 14., Weight::Semibold, Color::WHITE);
        if r.clicked() {
            *own = true;
            self.open_artist_modal(&p.uri, ui.ctx.time)
        }
    }
    /// A face or a letter, the name, and what they did.
    fn billing_person(&mut self, ui: &mut Ui, a: Rect, n: usize, p: &CreditPerson, song: &Track, light: Color) {
        let uri = p.uri.as_deref().filter(|u| credits::performs(song, u));
        let mut h = 0.;
        if let Some(uri) = uri {
            let (r, over) = hit(ui, ("billing-person", n), a, &p.name);
            h = over;
            let b = a.shrink2(vec2(0., 2.)).shrink(press(ui, &r));
            ui.painter().fill(b, 14., Color::white(0.07 * h));
            if r.clicked() {
                self.v.expanded = false;
                self.open(ui.ctx, uri)
            } else if r.secondary_clicked {
                self.popup(ui.ctx, Menu::artist(ArtistRef { name: p.name.clone(), uri: uri.into() }))
            }
        }
        let face = Rect::from_center_size(vec2(a.left() + 31., a.center().y), Vec2::splat(40. + 2. * h));
        let page = uri.and_then(|u| self.pages.get(&Route::item(u)).cloned());
        match page.as_deref() {
            Some(Page::Artist(page)) if !page.art.sources.is_empty() => self.cover(ui, face, &page.art, true, Icon::User),
            _ => {
                let first: String = p.name.trim().chars().take(1).flat_map(char::to_uppercase).collect();
                ui.painter().fill(face, Corner::Capsule, light.fade(0.2));
                center(ui, face, &first, 16., Weight::Bold, light)
            }
        }
        let words = a.width() - 64. - 30.;
        text(ui, rect(a.left() + 64., a.center().y - 20., words, 21.), &p.name, 15., Weight::Semibold, Color::WHITE);
        text(ui, rect(a.left() + 64., a.center().y + 1., words, 18.), &p.role, 13., Weight::Medium, Color::white(0.64));
        if h > 0.01 {
            let at = vec2(lerp(a.right() - 26., a.right() - 20., h), a.center().y);
            ui.painter().icon(at, 15., Icon::ChevronRight, Color::white(0.8 * h))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scene_is_filled_and_nothing_sticks_out() {
        for h in 380..620 {
            for people in 1..9 {
                let (n, m) = share(h as f32, people, 4);
                assert!(n >= 1 && n <= people.min(5));
                let high = 42. + n as f32 * PERSON + if m > 0 { 18. + 42. + m as f32 * SONG } else { 0. };
                assert!(high <= h as f32 + 1., "{people} people and {m} songs in {h}")
            }
        }
        assert_eq!(share(560., 1, 4), (1, 4));
    }
}
