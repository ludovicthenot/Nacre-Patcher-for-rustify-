//! The page of a listener. Their photo is in the middle, and what they listen to comes out from behind it.
//! Below are their month and their playlists.
use crate::*;
use look::{ease_out, smooth};
use menus::Menu;
use rust_glass::{geometry::lerp, paint::Feather};
use rustify_core::catalog::UserProfileView;
use std::f32::consts::TAU;

/// The places beside the photo, from the inside out: how far down in the scene, and how large.
const AROUND: [(f32, f32); 4] = [(0.3, 66.), (0.74, 54.), (0.24, 48.), (0.66, 40.)];
const STEP: f32 = 104.;

/// A dark ground and a light of the color of a picture.
pub fn shades(c: Color) -> (Color, Color) {
    let (hue, sat, value) = c.to_hsv();
    (Color::from_hsv(hue, sat.min(0.62), value.clamp(0.1, 0.2)), Color::from_hsv(hue, sat.min(0.55), 0.92))
}
/// How many have room on both sides of a photo of the size `z` in a scene that is `w` wide.
fn places(w: f32, z: f32) -> usize {
    (0..AROUND.len()).take_while(|j| reach(*j, z) + AROUND[*j].1 * 0.5 < w * 0.5 - 8.).count() * 2
}
/// From the middle of the photo to the one in place `j`.
fn reach(j: usize, z: f32) -> f32 {
    z * 0.5 + 72. + j as f32 * STEP
}

impl Desk {
    /// Photo, circle, name, numbers and buttons, one below the other.
    pub fn circle_head(&mut self, ui: &mut Ui, route: &Route, p: &UserProfileView, name: &str) {
        let (w, still) = (ui.available_width(), ui.ctx.theme.reduce_motion);
        let z = if w < 560. { 116. } else { 152. };
        let about = [&p.pronouns, &p.location].into_iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(", ");
        let line = if about.is_empty() { 0. } else { 22. };
        let a = row(ui, 24. + z + 18. + 48. + line + 62. + 52.);
        let photo = rect((a.center().x - z * 0.5).round(), a.top() + 24., z, z);
        let since = motion::since(ui.ctx, ui.make_id("circle-came"), route);
        let time = ui.ctx.time;
        let age = if still { 10. } else { (time - since) as f32 };
        if age < 1.6 {
            ui.ctx.request_repaint()
        }
        let hex = p.color.or_else(|| self.art.color(&p.image)).unwrap_or(0x6a6a78);
        let (_, light) = shades(Color::hex(hex));

        // The light of the photo on the wall behind it.
        let glow = ease_out(age / 0.9);
        ui.painter().shadow(photo.shrink(6.), Corner::Capsule, 52., light.fade(0.36 * glow));

        // What they listen to, or whom they follow, sets out from behind the photo.
        let groups = [&p.recent_artists, &p.top_artists, &p.public_playlists, &p.following_list];
        let around = groups.into_iter().find(|g| !g.is_empty()).map_or(&[][..], |g| g);
        let was = ui.opacity;
        for (n, c) in around.iter().take(places(w, z)).enumerate() {
            let (j, side) = (n / 2, if n % 2 == 0 { -1. } else { 1. });
            let (down, size) = AROUND[j];
            let t = ease_out((age - 0.1 - 0.055 * n as f32) / 0.75);
            // Both sides are not the mirror of each other.
            let down = if side > 0. { 0.98 - down } else { down };
            let to = vec2(photo.center().x + side * reach(j, z), a.top() + 10. + down * (z + 24.));
            let at = photo.center() + (to - photo.center()) * t;
            let b = Rect::from_center_size(at, Vec2::splat(size));
            let (r, h) = hit(ui, ("circle", n), b, &c.title);
            let b = Rect::from_center_size(at, Vec2::splat(size * (0.5 + 0.5 * t) * (1. + 0.14 * h) - 3. * press(ui, &r)));
            ui.opacity = was * smooth(t * 1.6) * lerp([1., 0.86, 0.68, 0.5][j], 1., h);
            let corner = if c.round { Corner::Capsule } else { Corner::Radius(cover_radius(b.width())) };
            ui.painter().shadow(b.translate(vec2(0., 4.)), corner, 16., Color::black(0.3));
            self.cover(ui, b, &c.art, c.round, if c.round { Icon::User } else { Icon::Music });
            if h > 0.01 {
                let words = rect(at.x - 80., b.bottom() + 5. + 4. * (1. - h), 160., 18.);
                ui.opacity = was * h;
                center(ui, words, &c.title, 12.5, Weight::Semibold, text_color())
            }
            if r.clicked() {
                self.open(ui.ctx, &c.uri)
            }
        }
        // The photo grows where it stands, and the ring closes around it.
        let born = ease_out(age / 0.4);
        ui.opacity = was * born;
        self.hero_cover(ui, photo.scale_from_center(0.7 + 0.3 * born, 0.7 + 0.3 * born), &p.image, true, Icon::User);
        ui.opacity = was;
        // One's own has the color of the music, like the bubble in the toolbar. It pours half around the photo.
        let own = p.is_current_user || self.my_uri() == Some(route.uri());
        let hue = if own { self.drop_color(ui.ctx, Some(&p.image)) } else { light };
        let pour = ease_out((age - 0.15) / 1.1);
        me::drop_around(&mut ui.painter(), photo.center(), z * 0.5, 8.5 * pour, 0.8 - 2.6 * (1. - pour), 0., hue.fade(pour));

        // Everything below rises to its place.
        let come = |ui: &mut Ui, n: usize, b: Rect| {
            let t = ease_out((age - 0.08 - 0.06 * n as f32) / 0.5);
            ui.opacity = was * t;
            b.translate(vec2(0., 14. * (1. - t)))
        };
        let mut y = photo.bottom() + 18.;
        let b = come(ui, 0, rect(a.left(), y, a.width(), 48.));
        let size = if w < 560. { 28. } else { 38. };
        let long = ui.ctx.measure(name, size, Weight::Bold).x.min(b.width() - 60.);
        let words = rect(b.center().x - long * 0.5, b.top(), long + 1., 48.);
        mark_heading(ui, words, name);
        if let Some(me) = self.my_page() {
            self.my_name(ui, Rect { max: words.max + vec2(44., 0.), ..words }, name, size, &me)
        }
        text(ui, words, name, size, Weight::Bold, text_color());
        if p.is_verified {
            verified_badge(ui, vec2(words.right() + 18., words.center().y + 2.), 22.)
        }
        y += 48.;
        if line > 0. {
            let b = come(ui, 1, rect(a.left(), y, a.width(), 20.));
            center(ui, b, &about, 14., Weight::Medium, muted_color());
            y += line
        }
        let b = come(ui, 2, rect(a.left(), y + 6., a.width(), 48.));
        self.circle_numbers(ui, b, p, ease_out((age - 0.15) / 1.1));
        y += 62. + 8.;
        let b = come(ui, 3, rect(a.left(), y, a.width(), 38.));
        self.user_buttons(ui, b, route, p);
        ui.opacity = was
    }
    /// Followers and the like. They climb, and a press shows who it is.
    fn circle_numbers(&mut self, ui: &mut Ui, a: Rect, p: &UserProfileView, climb: f32) {
        let lists = p.total_public_playlists.max(p.public_playlists.len() as u64);
        let all = [(tr("Followers"), p.followers, &p.followers_list), (tr("Following"), p.following, &p.following_list), (tr("Public Playlists"), lists, &p.public_playlists)];
        let wide = |ui: &mut Ui, n: &(&str, u64, &Vec<Card>)| ui.ctx.measure(n.0, 13., Weight::Medium).x.max(ui.ctx.measure(&format_count(n.1), 21., Weight::Bold).x);
        const GAP: f32 = 44.;
        let sizes = all.iter().map(|n| wide(ui, n)).collect::<Vec<_>>();
        let mut x = a.center().x - (sizes.iter().sum::<f32>() + GAP * 2.) * 0.5;
        for (n, ((label, count, cards), w)) in all.into_iter().zip(sizes).enumerate() {
            let b = rect(x, a.top(), w, a.height());
            if n > 0 {
                ui.painter().fill(rect(x - GAP * 0.5 - 0.5, a.top() + 11., 1., a.height() - 22.), 0., text_color().fade(0.14))
            }
            x += w + GAP;
            let mut h = 0.;
            if !cards.is_empty() {
                let (r, over) = hit(ui, ("circle-number", n), b.expand2(vec2(12., 2.)), label);
                h = over;
                let c = b.expand2(vec2(12., 2.)).shrink(press(ui, &r));
                ui.painter().fill(c, 13., text_color().fade(0.07 * h));
                if r.clicked() {
                    self.open_cards_page(ui.ctx, label, None, cards, None, None)
                }
            }
            let shown = format_count((count as f64 * climb as f64).round() as u64);
            center(ui, sub(b, 0., 3., w, 25.), &shown, 21., Weight::Bold, text_color());
            center(ui, sub(b, 0., 28., w, 17.), label, 13., Weight::Medium, muted_color().lerp(text_color(), h))
        }
    }
    /// What somebody played most this month. Only they see it.
    pub fn circle_month(&mut self, ui: &mut Ui, p: &UserProfileView) {
        let (artists, songs) = (&p.top_artists, &p.top_tracks);
        if artists.is_empty() && songs.is_empty() {
            return;
        }
        const GAP: f32 = 16.;
        let songs_high = 58. + 58. * songs.len().min(5) as f32 + 14.;
        ui.space(26.);
        let w = ui.available_width();
        let since = motion::since(ui.ctx, ui.make_id("month-came"), &p.uri);
        let t = |ui: &mut Ui, n: f64| {
            let t = if ui.ctx.theme.reduce_motion { 1. } else { stage::phase(ui.ctx.time, since + 0.18 + 0.09 * n, 0.55) };
            if t < 1. {
                ui.ctx.request_repaint()
            }
            ease_out(t)
        };
        let both = !artists.is_empty() && !songs.is_empty();
        if both && w >= 760. {
            let a = row(ui, songs_high.max(362.));
            let left = ((a.width() - GAP) * 0.46).round();
            let (k, l) = (t(ui, 0.), t(ui, 1.));
            self.month_artists(ui, sub(a, 0., 24. * (1. - k), left, a.height()), artists, k);
            self.month_songs(ui, sub(a, left + GAP, 24. * (1. - l), a.width() - left - GAP, a.height()), songs, l);
            return;
        }
        if !artists.is_empty() {
            let a = row(ui, 362.);
            let k = t(ui, 0.);
            self.month_artists(ui, a.translate(vec2(0., 24. * (1. - k))), artists, k);
            ui.space(if songs.is_empty() { 0. } else { GAP })
        }
        if !songs.is_empty() {
            let a = row(ui, songs_high);
            let k = t(ui, 1.);
            self.month_songs(ui, a.translate(vec2(0., 24. * (1. - k))), songs, k)
        }
    }
    /// The first one large, whose photo melts into the panel, and the next four below.
    fn month_artists(&mut self, ui: &mut Ui, a: Rect, artists: &[Card], t: f32) {
        const CORNER: f32 = 26.;
        let first = &artists[0];
        let was = ui.opacity;
        ui.opacity = was * t;
        let hex = first.color.or_else(|| self.art.color(&first.art)).unwrap_or(0x3a3a3c);
        let (ground, light) = shades(Color::hex(hex));
        let (r, h) = hit(ui, "month-first", a, &first.title);
        let mask = ui.mask;
        ui.painter().fill(a, CORNER, ground);
        let rest = &artists[1..artists.len().min(5)];
        let low = if rest.is_empty() { 0. } else { 112. };
        let photo = Rect { min: a.min, max: vec2(a.right(), a.bottom() - low + 34.) };
        ui.mask = ui.painter().add_mask(photo, CORNER, false, Feather { bottom: photo.height() * 0.55, ..Feather::default() });
        self.still_of(ui, photo, &first.art, 0., 1., 1.08 - 0.05 * t + 0.03 * h, photo.width().max(photo.height()));
        ui.painter().gradient(rect(a.left(), a.top(), a.width(), 120.), 0., Color::black(0.62), Color::black(0.), vec2(0., 1.));
        ui.mask = mask;
        ui.painter().stroke(a, CORNER, 1., Color::white(0.09 + 0.08 * h));
        self.month_title(ui, a, tr("Top artists this month"));
        let y = a.bottom() - low - 52.;
        text(ui, rect(a.left() + 22., y, a.width() - 44., 38.), &first.title, 30., Weight::Bold, Color::WHITE.lerp(light, h));
        let mut other = false;
        if !rest.is_empty() {
            let step = (a.width() - 28.) / rest.len() as f32;
            for (n, c) in rest.iter().enumerate() {
                let b = rect(a.left() + 14. + n as f32 * step, a.bottom() - low, step, low - 12.);
                let (r, h) = hit(ui, ("month-artist", n), b, &c.title);
                let z = 56. + 4. * h - 3. * press(ui, &r);
                let k = ease_out((t - 0.12 * n as f32) / 0.6);
                let mid = vec2(b.center().x, b.top() + 32. + 12. * (1. - k));
                ui.opacity = was * t * k;
                self.cover(ui, Rect::from_center_size(mid, Vec2::splat(z)), &c.art, true, Icon::User);
                ui.painter().arc(mid, z * 0.5 + 4., 2., -TAU * 0.25, TAU * h.max(0.001), light.fade(h), light.fade(h));
                center(ui, rect(b.left() + 4., b.top() + 68., b.width() - 8., 18.), &c.title, 12.5, Weight::Semibold, Color::white(0.74 + 0.26 * h));
                if r.clicked() {
                    other = true;
                    self.open(ui.ctx, &c.uri)
                }
            }
        }
        ui.opacity = was;
        if r.clicked() && !other {
            self.open(ui.ctx, &first.uri)
        }
    }
    fn month_songs(&mut self, ui: &mut Ui, a: Rect, songs: &[Track], t: f32) {
        const CORNER: f32 = 26.;
        let was = ui.opacity;
        ui.opacity = was * t;
        ui.painter().fill(a, CORNER, text_color().fade(0.05));
        ui.painter().stroke(a, CORNER, 1., text_color().fade(0.08));
        text(ui, sub(a, 22., 18., a.width() - 44., 24.), tr("Top tracks this month"), 17., Weight::Bold, text_color());
        let step = ((a.height() - 58. - 14.) / songs.len().min(5) as f32).min(64.);
        for (n, song) in songs.iter().take(5).enumerate() {
            let k = ease_out((t - 0.09 * n as f32) / 0.55);
            ui.opacity = was * t * k;
            self.song_line(ui, sub(a, 10., 54. + step * n as f32 + 10. * (1. - k), a.width() - 20., step), n, song)
        }
        ui.opacity = was
    }
    fn month_title(&mut self, ui: &mut Ui, a: Rect, s: &str) {
        text(ui, sub(a, 22., 18., a.width() - 44., 24.), s, 17., Weight::Bold, Color::WHITE);
        text(ui, sub(a, 22., 41., a.width() - 44., 18.), tr("Only visible to you"), 12.5, Weight::Medium, Color::white(0.74))
    }
    /// One song of a short list, with its number. A press plays it.
    pub fn song_line(&mut self, ui: &mut Ui, a: Rect, n: usize, song: &Track) {
        let on = self.current(&song.uri);
        let (r, h) = hit(ui, ("song-line", n), a, &song.title);
        let b = a.shrink2(vec2(0., 2.)).shrink(press(ui, &r));
        ui.painter().fill(b, 14., text_color().fade(0.07 * h));
        center(ui, sub(a, 4., 0., 32., a.height()), &(n + 1).to_string(), 15., Weight::Bold, if on { accent_color() } else { muted_color() });
        let art = Rect::from_center_size(vec2(a.left() + 62., a.center().y), Vec2::splat(42.));
        self.cover(ui, art, &song.art, false, Icon::Music);
        self.cover_play(ui, art, h, on);
        let long = format_ms(song.duration_ms);
        let mut end = ui.ctx.measure(&long, 13., Weight::Medium).x + 14.;
        if let Some(n) = song.playcount.filter(|_| a.width() > 400.) {
            let s = format_count(n);
            ui_kit::right(ui, sub(a, 0., 0., a.width() - end - 22., a.height()), &s, 13., Weight::Medium, muted_color().lerp(text_color(), 0.7 * h));
            end += ui.ctx.measure(&s, 13., Weight::Medium).x + 22.
        }
        let words = a.width() - 94. - end - 12.;
        let mid = a.center().y;
        text(ui, rect(a.left() + 94., mid - 20., words, 21.), &song.title, 15., Weight::Semibold, if on { accent_color() } else { text_color() });
        text(ui, rect(a.left() + 94., mid + 1., words, 18.), &song.artist_names, 13., Weight::Medium, muted_color());
        ui_kit::right(ui, sub(a, 0., 0., a.width() - 14., a.height()), &long, 13., Weight::Medium, muted_color());
        if r.clicked() {
            if on { self.toggle() } else { self.single(song) }
        }
        if r.secondary_clicked {
            self.popup(ui.ctx, Menu::track(song.clone(), None))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_around_the_photo_is_cut_off() {
        assert_eq!(places(200., 116.), 0);
        assert_eq!(places(4000., 152.), 8);
        let mut last = 0;
        for w in (200..2000).step_by(10) {
            let n = places(w as f32, 152.);
            assert!(n >= last && n % 2 == 0);
            if n > 0 {
                let j = n / 2 - 1;
                assert!(reach(j, 152.) + AROUND[j].1 * 0.5 < w as f32 * 0.5)
            }
            last = n
        }
    }
}
