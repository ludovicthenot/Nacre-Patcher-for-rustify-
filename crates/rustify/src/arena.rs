//! The page of an artist. Their round photo appears in the middle and opens like an iris into a wide scene,
//! which melts into the page on all sides. Below are their songs, the newest record and who they are.
use crate::*;
use look::{ease_out, smooth};
use pages::Head;
use rust_glass::{geometry::lerp, paint::Feather};

const CORNER: f32 = 26.;
const GAP: f32 = 20.;
/// The newest record stands beside the songs from this width on.
const BESIDE: f32 = 820.;

/// How large the name is written: as large as fits on one line, and on two when that is small.
fn name_size(long: f32, room: f32) -> (f32, usize) {
    let one = 92. * room / long.max(1.);
    if one >= 44. { (one.min(92.), 1) } else { ((one * 1.7).clamp(28., 48.), 2) }
}
/// Radius of the iris on its way from a photo of the size `z` to the corners of `a`, seen from `eye`.
pub(crate) fn iris(z: f32, a: Rect, eye: Vec2, t: f32) -> f32 {
    let far = vec2((eye.x - a.left()).max(a.right() - eye.x), (eye.y - a.top()).max(a.bottom() - eye.y));
    lerp(z * 0.5, far.length() + 60., t)
}

impl Desk {
    /// The scene at the top: photo, name, listeners and buttons, all in the middle.
    pub(crate) fn arena(&mut self, ui: &mut Ui, p: &ArtistPage, h: &Head) {
        let (w, still) = (ui.available_width(), ui.ctx.theme.reduce_motion);
        let small = w < 620.;
        let high = if small { 290. } else { (w * 0.4).clamp(340., 440.) };
        let button = if css::spotify() { 56. } else { 48. };
        let room = w - if p.verified { 88. } else { 20. };
        let (size, lines) = name_size(ui.ctx.measure(h.title, 92., Weight::Bold).x, room);
        let name = clamp(ui, h.title, size, Weight::Bold, room, lines);
        let a = row(ui, high + 24. + button + 18.);
        let (clip, mask, was) = (ui.clip, ui.mask, ui.opacity);
        // Out to both sides of the page as far as it may draw.
        // Upwards it goes on behind the line with the search field.
        let above = (a.top() - clip.top()).clamp(0., 84.);
        let scene = Rect { min: vec2(clip.left().max(a.left() - 42.), a.top() - above), max: vec2(clip.right().min(a.right() + 42.), a.top() + high) };

        let art = [&p.header_art].into_iter().chain(&p.gallery).chain([&p.art]).find(|a| !a.sources.is_empty()).unwrap_or(&p.art);
        let side = scene.width().max(scene.height());
        let there = self.photo_ready(ui.ctx, art, side).is_some();
        let since = motion::since(ui.ctx, ui.make_id("arena-came"), &p.uri);
        // The round photo grows where it stands, and is seen for a moment before it opens.
        let born = if still { 1. } else { stage::phase(ui.ctx.time, since, 0.4) };
        let landed = born >= 1.;
        if !landed {
            ui.ctx.request_repaint()
        }
        let born = ease_out(born);
        let open_at = motion::since(ui.ctx, ui.make_id("arena-opens"), (&p.uri, landed && there));
        let open = if !(landed && there) { 0. } else if still { 1. } else { stage::phase(ui.ctx.time, open_at, 1.15) };
        if open > 0. && open < 1. {
            ui.ctx.request_repaint()
        }
        let wide = smooth(open);

        let (_, light) = circle::shades(Color::hex(p.color.or_else(|| self.art.color(art)).unwrap_or(0x6a6a78)));
        let z = if small { 116. } else { 148. };
        let photo = rect((a.center().x - z * 0.5).round(), a.top() + (high * 0.36 - z * 0.5).max(14.).round(), z, z);
        let round = photo.scale_from_center(0.7 + 0.3 * born, 0.7 + 0.3 * born);
        let mut over = 0.;
        if open > 0. {
            let (r, hover) = hit(ui, "arena-photo", Rect { min: a.min, max: vec2(a.right(), scene.bottom() - 130.) }, tr("Open artist details"));
            over = hover;
            if r.clicked() {
                self.open_artist_modal(&p.uri, ui.ctx.time)
            }
        }
        if open < 1. {
            ui.painter().shadow(round.shrink(6.), Corner::Capsule, 54., light.fade(0.4 * born * (1. - wide)))
        }
        if open > 0. {
            let soft = if small { 60. } else { 190. };
            ui.mask = ui.painter().add_mask(scene, 0., false, Feather { left: soft, right: soft, top: 80. + above, bottom: high * 0.62 });
            if open < 1. {
                let circle = iris(z, scene, photo.center(), wide);
                ui.mask = ui.painter().add_soft_mask(Rect::from_center_size(photo.center(), Vec2::splat(circle * 2.)), Corner::Capsule, 1.5 + 46. * wide);
            }
            // It stays behind a little while the page scrolls.
            let behind = if still { 0. } else { (self.v.page_scroll * 0.28).clamp(0., high * 0.4) };
            let near = 1.16 - 0.12 * ease_out(open) + 0.025 * over;
            self.still_of(ui, scene.translate(vec2(0., behind)), art, 0., smooth(open * 5.), near, side);
            ui.mask = mask
        }
        // The round photo is there until the iris has opened, or for good without a picture for the scene.
        ui.opacity = was * born * (1. - smooth(open * 3.));
        self.hero_cover(ui, round, h.art, true, Icon::User);
        ui.opacity = was;

        let come = |ui: &mut Ui, n: usize, b: Rect| {
            let t = if still { 1. } else { ease_out(stage::phase(ui.ctx.time, since + 0.12 + 0.07 * n as f64, 0.55)) };
            if t < 1. {
                ui.ctx.request_repaint()
            }
            ui.opacity = was * t;
            b.translate(vec2(0., 18. * (1. - t)))
        };
        let ink = text_color();
        let numbers = 24.;
        let top = scene.bottom() - numbers - 4. - name.size.y;
        let b = come(ui, 0, rect(a.center().x - name.size.x * 0.5 - if p.verified { 17. } else { 0. }, top, name.size.x, name.size.y));
        // Bright photos leave the words their contrast.
        let ground = if ink.to_hsv().2 > 0.5 { Color::BLACK } else { Color::WHITE };
        ui.painter().shadow(b.shrink2(vec2(0., name.size.y * 0.28)), Corner::Capsule, 58., ground.fade(0.46));
        mark_heading(ui, b, h.title);
        ui.painter().text(b.min, &name, ink);
        if p.verified {
            verified_badge(ui, vec2(b.right() + 24., b.top() + name.size.y.min(size * 1.25) * 0.5 + 3.), 26.)
        }
        let b = come(ui, 1, rect(a.left(), scene.bottom() - numbers, a.width(), numbers));
        let climb = if still { 1. } else { ease_out(stage::phase(ui.ctx.time, since + 0.2, 1.2)) };
        if climb < 1. {
            ui.ctx.request_repaint()
        }
        let count = |n: u64| format_count((n as f64 * climb as f64).round() as u64);
        let mut facts = vec![tf("{count} monthly listeners", &[("count", &count(p.monthly_listeners))])];
        if !small && p.followers > 0 {
            facts.push(i18n::tn("{count} follower", "{count} followers", (p.followers as f64 * climb as f64).round() as u64))
        }
        center(ui, b, &facts.join("  ·  "), 15., Weight::Semibold, ink.fade(0.86));

        // The buttons are drawn from the left, so their width is that of the frame before.
        let id = ui.make_id("arena-buttons");
        let known: Option<f32> = ui.ctx.try_get(id);
        let used = known.unwrap_or(270.);
        let mid = if still || known.is_none() { used } else { ui.ctx.animate(id.with("soft"), used, Tuning::new(0.3, 1.)) };
        let b = come(ui, 2, rect(a.left(), scene.bottom() + 24., a.width(), button));
        let x = (b.center().x - mid * 0.5).max(b.left());
        let end = self.actions(ui, Rect { min: vec2(x, b.top()), max: b.max }, h, None);
        if known.is_none_or(|w| (w - end).abs() > 0.5) {
            ui.ctx.set(id, end);
            ui.ctx.request_repaint()
        }
        (ui.opacity, ui.clip) = (was, clip)
    }

    /// Everything below the scene.
    pub(crate) fn arena_body(&mut self, ui: &mut Ui, p: &ArtistPage, h: Head) {
        let w = ui.available_width();
        let newest = p.latest.as_ref().or_else(|| p.albums.first()).or_else(|| p.singles.first());
        ui.space(14.);
        if h.rows.tracks.is_empty() {
            if let Some(c) = newest {
                let b = row(ui, 168.);
                self.arena_newest(ui, b, p, c)
            }
        } else if let Some(c) = newest.filter(|_| w >= BESIDE) {
            let start = ui.next_pos();
            let left = (w * 0.62).round();
            ui.vertical(left - GAP, |ui| {
                ui.spacing = 0.;
                section_title(ui, tr("Popular"));
                self.some_rows(ui, h.rows, 5)
            });
            let tall = (ui.next_pos().y - start.y).clamp(300., 420.);
            self.arena_newest(ui, rect(start.x + left, start.y, w - left, tall), p, c)
        } else {
            section_title(ui, tr("Popular"));
            self.some_rows(ui, h.rows, 5);
            if let Some(c) = newest {
                ui.space(22.);
                let b = row(ui, 168.);
                self.arena_newest(ui, b, p, c)
            }
        }
        ui.space(10.);
        self.concert_shelf(ui, p);
        self.shelf_strip(ui, "Albums", &p.albums);
        self.shelf_strip(ui, "Singles & EPs", &p.singles);
        self.shelf_strip(ui, "Compilations", &p.compilations);
        self.arena_about(ui, p);
        self.shelf_strip(ui, "Appears on", &p.appears_on);
        self.shelf_strip(ui, &pages::shelf_title(ArtistShelf::Featuring, &p.name), &p.featuring);
        self.shelf_strip(ui, "Similar artists", &p.related);
    }
    /// The newest record. Its cover melts into a panel of its color, downwards, or to the right in a low one.
    fn arena_newest(&mut self, ui: &mut Ui, a: Rect, p: &ArtistPage, c: &Card) {
        let low = a.height() < 240.;
        let cover = if low { a.height() } else { a.width().min(a.height() - 74.) };
        // What flies to the page of the record sets out from the middle of its picture.
        let from = if low { sub(a, 0., 0., cover, cover) } else { sub(a, (a.width() - cover) * 0.5, 0., cover, cover) };
        let menu = self.card_target(c);
        self.card(ui, "arena-newest", a, c, menu, (from, false), |desk, ui, r, over| {
            let still = ui.ctx.theme.reduce_motion;
            let since = motion::since(ui.ctx, r.id.with("came"), &c.uri);
            let t = if still { 1. } else { ease_out(stage::phase(ui.ctx.time, since + 0.25, 0.7)) };
            if t < 1. {
                ui.ctx.request_repaint()
            }
            let mask = ui.mask;
            let (ground, light) = circle::shades(Color::hex(c.color.or_else(|| desk.art.color(&c.art)).unwrap_or(0x3a3a3c)));
            ui.painter().fill(a, CORNER, ground);
            let (art, soft) = if low {
                let art = sub(a, 0., 0., a.height() * 1.15, a.height());
                (art, Feather { right: art.width() * 0.5, ..Feather::default() })
            } else {
                let art = sub(a, 0., 0., a.width(), a.height() - 74.);
                (art, Feather { bottom: art.height() * 0.5, ..Feather::default() })
            };
            // The outline first, then the soft edge within it.
            ui.mask = ui.painter().add_mask(a, CORNER, false, Feather::default());
            ui.mask = ui.painter().add_mask(art, 0., false, soft);
            desk.still_of(ui, art, &c.art, 0., 1., 1.12 - 0.08 * t + 0.03 * over, art.width().max(art.height()));
            ui.mask = mask;
            ui.painter().stroke(a, CORNER, 1., Color::white(0.09 + 0.09 * over));
            let facts = p.releases.get(&c.uri);
            let when = facts.map(|f| pages::day(&f.date, true)).filter(|s| !s.is_empty()).or_else(|| facts?.year.map(|y| y.to_string()));
            let songs = facts.and_then(|f| f.songs).map(|n| i18n::tn("{count} song", "{count} songs", n));
            let line = [when, songs].into_iter().flatten().collect::<Vec<_>>().join("  ·  ");
            let x = if low { a.left() + a.height() * 1.15 } else { a.left() + 22. };
            let play = Rect::from_center_size(vec2(a.right() - 42., if low { a.center().y } else { a.bottom() - 48. }), Vec2::splat(46.));
            let words = play.left() - x - 14.;
            let y = if low { a.center().y - 34. } else { a.bottom() - 82. } + 12. * (1. - t);
            text(ui, rect(x, y, words, 18.), tr("Latest release"), 12.5, Weight::Semibold, light);
            text(ui, rect(x, y + 18., words, 28.), &c.title, 20., Weight::Bold, Color::WHITE);
            text(ui, rect(x, y + 46., words, 19.), &line, 13., Weight::Medium, Color::white(0.7));
            desk.card_play(ui, r.id, play.expand(1.5 * over), c, 1.)
        })
    }
    /// Who they are: words and cities on the left, another photo on the right.
    fn arena_about(&mut self, ui: &mut Ui, p: &ArtistPage) {
        let bio = strip_html(&p.bio);
        if bio.is_empty() && p.top_cities.is_empty() {
            return;
        }
        let w = ui.available_width();
        let side = w >= 720.;
        // One that is not already at the top.
        let used = if p.header_art.sources.is_empty() { 1 } else { 0 };
        let art = p.gallery.get(used).or(p.gallery.first()).filter(|a| !a.sources.is_empty()).unwrap_or(&p.art);
        const PAD: f32 = 28.;
        let long = if side { w * 0.56 - PAD } else { w - 2. * PAD };
        let words = (!bio.is_empty()).then(|| clamp(ui, &bio, 15., Weight::Regular, long, if side { 5 } else { 7 }));
        let cities = &p.top_cities[..p.top_cities.len().min(4)];
        let tall = words.as_ref().map_or(0., |l| l.size.y + 18.);
        let own = if cities.is_empty() { 0. } else { 34. + 38. * cities.len() as f32 + 12. };
        let above = if side { 0. } else { 210. };
        ui.space(28.);
        let a = row(ui, (above + 66. + tall + own + 40. + PAD).max(if side { 320. } else { 0. }));
        ui.space(12.);
        let still = ui.ctx.theme.reduce_motion;
        let seen = a.top() + 120. < ui.clip.bottom();
        let since = motion::since(ui.ctx, ui.make_id("about-came"), (&p.uri, seen));
        if !a.intersects(&ui.clip) {
            return;
        }
        let phase = |ui: &mut Ui, wait: f64, secs: f64| {
            let t = if still { 1. } else if seen { stage::phase(ui.ctx.time, since + wait, secs) } else { 0. };
            if seen && t < 1. {
                ui.ctx.request_repaint()
            }
            ease_out(t)
        };
        let (was, mask) = (ui.opacity, ui.mask);
        // Seen from below while only its edge shows, it waits there with its ground alone.
        let t = phase(ui, 0., 0.7);
        let (ground, light) = circle::shades(Color::hex(self.art.color(art).or(p.color).unwrap_or(0x3a3a3c)));
        let (r, over) = hit(ui, "arena-about", a, tr("Open artist details"));
        ui.painter().gradient(a, CORNER, ground.lerp(Color::BLACK, 0.3), ground, vec2(1., 0.3));
        let photo = if side { sub(a, a.width() * 0.46, 0., a.width() * 0.54, a.height()) } else { sub(a, 0., 0., a.width(), above + 60.) };
        let soft = if side { Feather { left: photo.width() * 0.62, ..Feather::default() } } else { Feather { bottom: photo.height() * 0.6, ..Feather::default() } };
        ui.mask = ui.painter().add_mask(a, CORNER, false, Feather::default());
        ui.mask = ui.painter().add_mask(photo, 0., false, soft);
        self.still_of(ui, photo, art, 0., t, 1.14 - 0.1 * t + 0.02 * over, photo.width().max(photo.height()));
        ui.mask = mask;
        ui.painter().stroke(a, CORNER, 1., Color::white(0.08 + 0.07 * over));
        let mut y = a.top() + above + 24.;
        let mut come = |ui: &mut Ui, n: usize, high: f32| {
            let t = phase(ui, 0.08 + 0.06 * n as f64, 0.5);
            ui.opacity = was * t;
            let b = rect(a.left() + PAD, y + 16. * (1. - t), long, high);
            y += high;
            b
        };
        let b = come(ui, 0, 42.);
        mark_heading(ui, b, tr("About"));
        text(ui, sub(b, 0., 0., b.width(), 30.), tr("About"), 22., Weight::Bold, Color::WHITE);
        if let Some(l) = &words {
            let b = come(ui, 1, tall);
            ui.painter().text(b.min, l, Color::white(0.84))
        }
        if let Some(most) = cities.iter().map(|c| c.listeners).max().filter(|n| *n > 0) {
            let b = come(ui, 2, 34.);
            text(ui, sub(b, 0., 0., b.width(), 24.), tr("Where people listen"), 14., Weight::Semibold, light);
            for (n, c) in cities.iter().enumerate() {
                let b = come(ui, 3 + n, 38.);
                let b = sub(b, 0., 0., b.width(), 32.);
                let grow = phase(ui, 0.3 + 0.07 * n as f64, 0.9);
                ui.painter().fill(b, 10., Color::white(0.05));
                ui.painter().gradient(sub(b, 0., 0., (b.width() * grow * c.listeners as f32 / most as f32).max(20.), b.height()), 10., light.fade(0.1), light.fade(0.34), vec2(1., 0.));
                text(ui, sub(b, 13., 0., b.width() - 120., b.height()), &c.city, 13.5, Weight::Semibold, Color::WHITE);
                ui_kit::right(ui, sub(b, 0., 0., b.width() - 13., b.height()), &format_count((c.listeners as f64 * grow as f64).round() as u64), 13., Weight::Semibold, Color::white(0.8))
            }
            come(ui, 8, 12.);
        }
        let b = come(ui, 8, 36.);
        let label = tr("Read more");
        let c = sub(b, 0., 0., button_width(ui, label, 13.5, 36., 104.), 36.);
        let (more, h) = hit(ui, "arena-more", c, label);
        let c = c.shrink(1.5 * press(ui, &more));
        ui.painter().fill(c, Corner::Capsule, Color::white(0.12 + 0.1 * h.max(over * 0.5)));
        center(ui, c, label, 13.5, Weight::Semibold, Color::WHITE);
        ui.opacity = was;
        if r.clicked() || more.clicked() {
            self.open_artist_modal(&p.uri, ui.ctx.time)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_large_and_never_wider_than_its_place() {
        assert_eq!(name_size(200., 900.), (92., 1));
        let (size, lines) = name_size(1200., 900.);
        assert!(lines == 1 && size < 92. && 1200. * size / 92. <= 900.5);
        let (size, lines) = name_size(3000., 700.);
        assert!(lines == 2 && (28. ..=48.).contains(&size))
    }
    #[test]
    fn the_iris_begins_at_the_photo_and_ends_behind_the_corners() {
        let a = rect(0., 0., 1000., 400.);
        let eye = vec2(500., 150.);
        assert_eq!(iris(148., a, eye, 0.), 74.);
        let end = iris(148., a, eye, 1.);
        assert!((a.min - eye).length() < end && (a.max - eye).length() < end)
    }
}
