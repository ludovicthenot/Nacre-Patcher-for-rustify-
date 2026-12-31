//! The window about an artist. Their picture takes one side of it from top to bottom and melts into the
//! rest, which has its color. Next to it: the name, how many listen and where, and what is told of them.
use crate::*;
use look::{ease_out, smooth};
use rust_glass::{context::HostCommand, geometry::lerp, paint::Feather, widgets::scroll::scroll_position};

/// How long the numbers climb and the cities fill up.
const CLIMBS: f64 = 1.1;
/// One picture gives way to the next.
const TURNS: f64 = 0.52;
const THUMB: f32 = 40.;
const SCROLL: &str = "likeness-scroll";

/// How large a name is set, so that it needs one line when that is possible.
fn name_size(natural: f32, room: f32) -> f32 {
    // `natural` is its width at the largest size.
    (46. * (room / natural.max(1.))).clamp(30., 46.)
}
/// How far the row of small pictures has moved, so that the chosen one of `count` is in sight.
fn strip_shift(at: usize, count: usize, step: f32, room: f32) -> f32 {
    let whole = count as f32 * step;
    if whole <= room { 0. } else { ((at as f32 + 0.5) * step - room * 0.5).clamp(0., whole - room) }
}

impl Desk {
    pub fn likeness(&mut self, ctx: &mut Context, mut m: ArtistModal) {
        let (now, still, closing) = (ctx.time, self.extra.reduce, m.closing_at.is_some());
        let t = match m.closing_at {
            _ if still => !closing as u8 as f32,
            Some(at) => 1. - stage::phase(now, at, 0.22),
            None => stage::phase(now, m.opened, 0.36),
        }
        .clamp(0., 1.);
        if closing && t <= 0.001 {
            self.v.artist_modal = None;
            return ctx.request_repaint();
        }
        if t < 1. {
            ctx.request_repaint()
        }
        let screen = ctx.screen;
        let size = vec2((screen.width() - 96.).clamp(520., 1060.), (screen.height() - 76.).clamp(440., 790.)).min(screen.size() - Vec2::splat(16.));
        let full = Rect::from_center_size(screen.center(), size);
        let block = ctx.layer(Id::new("artist-modal-scrim"), Order::Modal);
        ctx.interact(Id::new("artist-modal-block"), screen, screen, block, Sense::Click);
        let mut p = ctx.painter(block, screen);
        if !still && t > 0.01 {
            p.blur(screen, 0., 18. * t)
        }
        p.fill(screen, 0., Color::black(0.5 * t));
        drop(p);
        let mut close = !closing && ctx.pressed_outside(full);
        let mut nav = None;

        let route = Route::item(&m.uri);
        let page = self.pages.get(&route).cloned();
        let artist = match page.as_deref() {
            Some(Page::Artist(p)) => Some(p),
            _ => None,
        };
        let mut photos: Vec<&ImageSet> = Vec::new();
        if let Some(p) = artist {
            photos.extend(&p.gallery);
            if photos.is_empty() {
                photos.extend([&p.header_art, &p.art].into_iter().find(|a| !a.sources.is_empty()))
            }
            if p.release_count > 8 && !self.v.artist_years.contains_key(&p.uri) {
                self.v.artist_years.insert(p.uri.clone(), None);
                self.jobs.artist_year(p.uri.clone(), p.release_count)
            }
        }
        let count = photos.len();
        m.gallery = m.gallery.min(count.saturating_sub(1));
        let hex = photos.get(m.gallery).and_then(|a| self.art.color(a)).or(artist.and_then(|p| p.color)).unwrap_or(0x3a3a3c);
        let goal = Color::hex(hex);
        // The room takes the color of the next picture while that comes in.
        let mut part = |n: u8, v: f32| if still { v } else { ctx.animate(Id::new(("likeness-tint", n, m.opened.to_bits())), v, Tuning::new(0.6, 1.)).clamp(0., 1.) };
        let (ground, light) = circle::shades(Color::rgb(part(0, goal.r), part(1, goal.g), part(2, goal.b)));

        // It comes from where it was asked for.
        let from = m.from.get_or_insert_with(|| ctx.input.pointer.unwrap_or(screen.center()));
        let small = lerp(0.93, 1., t);
        let area = full.scale_from_center(small, small).translate((*from - full.center()) * 0.09 * (1. - t));
        let wide = size.x >= 780.;
        ctx.clear_focus_list();
        // A flat panel has corners of its own, which would stick out behind the round ones here.
        let flat = css::spotify();
        let surface = if flat { Material { tint: None, glass_tint_response: 0., ..ctx.theme.thick } } else { ctx.theme.thick };
        Panel::new(("likeness", m.opened.to_bits()), area).material(surface).presence(t).order(Order::Popup).padding(0.).corner(look::PANEL).show(ctx, |ui| {
            ui.opacity = t;
            let a = ui.available();
            ui.clip = a;
            if flat {
                ui.painter().shadow(a.translate(vec2(0., 10.)), look::PANEL, 44., Color::black(0.5))
            }
            ui.mask = ui.painter().add_mask(a, look::PANEL, false, Feather::default());
            ui.painter().gradient(a, 0., ground.fade(0.97), ground.lerp(Color::BLACK, 0.55).fade(0.97), vec2(0.35, 1.));
            let photo = if wide { sub(a, 0., 0., (a.width() * 0.47).round(), a.height()) } else { sub(a, 0., 0., a.width(), a.height() * 0.56) };
            // Without room at its side the text goes over it.
            let gone = if wide { 0. } else { (ui.ctx.try_get::<f32>(Id::new(SCROLL)).unwrap_or(0.) / (photo.height() * 0.6)).clamp(0., 1.) };
            self.likeness_photo(ui, &mut m, photo, wide, &photos, 1. - 0.8 * gone, now);

            let left = if wide { photo.right() - 6. } else { a.left() + 28. };
            let body = Rect { min: vec2(left, a.top()), max: vec2(a.right() - 12., a.bottom()) };
            let w = body.width() - 26.;
            ui.in_rect("likeness-body", body, |ui| {
                let y = scroll_position(ui, SCROLL).y;
                ui.ctx.set(Id::new(SCROLL), y);
                ScrollArea::new().id(SCROLL).content_width(w).fade(30., 46.).show(ui, |ui| {
                    ui.spacing = 0.;
                    let Some(p) = artist else {
                        lower(ui);
                        if let Some(why) = self.errors.get(&route).copied() {
                            if state(ui, Icon::WifiOff, tr("Couldn’t open this page"), why, Some((tr("Try again"), Icon::Refresh))) {
                                self.errors.remove(&route);
                                self.reload(route.clone())
                            }
                        } else {
                            self.ensure(&route);
                            spinner(ui, body.center(), t)
                        }
                        return;
                    };
                    ui.space(if wide { 54. } else { photo.height() * 0.74 });
                    nav = self.likeness_words(ui, p, w, light);
                    ui.space(38.)
                })
            });
            close |= chrome::close_button(ui, "artist-modal-close", rect(a.right() - 48., a.top() + 14., 34., 34.), tr("Close"));
            ui.painter().stroke(a, look::PANEL, 1., Color::white(0.12));
        });
        if let Some(uri) = nav.filter(|_| !closing) {
            self.v.artist_modal = None;
            self.v.pane = Pane::None;
            self.v.expanded = false;
            return self.open(ctx, &uri);
        }
        if close && m.closing_at.is_none() {
            m.closing_at = Some(now)
        }
        self.v.artist_modal = Some(m)
    }
    /// The picture, and the way to the others.
    #[allow(clippy::too_many_arguments)]
    fn likeness_photo(&mut self, ui: &mut Ui, m: &mut ArtistModal, a: Rect, wide: bool, photos: &[&ImageSet], seen: f32, now: f64) {
        let count = photos.len();
        let Some(art) = photos.get(m.gallery).copied() else { return };
        let still = self.extra.reduce;
        let opens = if still { 1. } else { ease_out(stage::phase(now, m.opened, 1.1)) };
        let turn = if still { 1. } else { stage::phase(now, m.at, TURNS) };
        if opens < 1. || turn < 1. {
            ui.ctx.request_repaint()
        }
        let whole = ui.mask;
        let soft = if wide { Feather { right: a.width() * 0.42, ..Feather::default() } } else { Feather { bottom: a.height() * 0.5, ..Feather::default() } };
        ui.mask = ui.painter().add_mask(a, 0., false, soft);
        let go = smooth(turn);
        let near = 1.09 - 0.09 * opens;
        let size = a.width().max(a.height());
        if turn < 1. && m.before != m.gallery {
            if let Some(old) = photos.get(m.before) {
                self.still_of(ui, a.translate(vec2(-m.dir * 46. * go, 0.)).expand(1.), old, 0., seen, near + 0.05 * go, size)
            }
        }
        let b = a.translate(vec2(m.dir * 70. * (1. - go), 0.));
        self.still_of(ui, if turn < 1. { b.expand2(vec2(70., 0.)) } else { a }, art, 0., seen * go, near + 0.07 * (1. - go), size);
        // For the small pictures on it.
        if count > 1 {
            ui.painter().gradient(sub(a, 0., a.height() - 130., a.width(), 130.), 0., Color::black(0.), Color::black(0.5), vec2(0., 1.))
        }
        ui.mask = whole;
        if count < 2 || seen < 0.6 {
            return;
        }
        let mut to = None;
        let (r, _) = hit(ui, "likeness-photo", Rect { min: a.min, max: vec2(a.right() - if wide { 60. } else { 0. }, a.bottom() - if wide { 74. } else { a.height() * 0.4 }) }, tr("Next photo"));
        if r.clicked() {
            to = Some(((m.gallery + 1) % count, 1.))
        }
        for (key, step) in [(Key::Left, -1isize), (Key::Right, 1)] {
            if m.closing_at.is_none() && ui.ctx.input.take_key(key) {
                to = m.gallery.checked_add_signed(step).filter(|n| *n < count).map(|n| (n, step as f32))
            }
        }
        // The small ones. The chosen one stands up a little.
        let row = if wide { sub(a, 22., a.height() - 66., a.width() * 0.72, 52.) } else { sub(a, a.width() - 22. - (count as f32 * (THUMB + 7.)).min(a.width() * 0.5), 60., (count as f32 * (THUMB + 7.)).min(a.width() * 0.5), 52.) };
        let step = THUMB + 7.;
        let shift = strip_shift(m.gallery, count, step, row.width());
        let shift = if still { shift } else { ui.ctx.animate(Id::new(("likeness-strip", m.opened.to_bits())), shift, Tuning::new(0.4, 1.)) };
        let clip = ui.clip;
        ui.clip = clip.intersect(row.expand2(vec2(3., 8.)));
        let since = motion::since(ui.ctx, Id::new("likeness-thumbs"), m.opened.to_bits());
        for (n, art) in photos.iter().enumerate() {
            let b = rect(row.left() + n as f32 * step - shift, row.center().y - THUMB * 0.5, THUMB, THUMB);
            if !b.intersects(&ui.clip) {
                continue;
            }
            let come = motion::arrived(ui.ctx, since, 8 + n);
            let (r, h) = hit(ui, ("likeness-thumb", n), b, &format!("{} / {count}", n + 1));
            let on = turned(ui, r.id.with("on"), n == m.gallery);
            let b = b.translate(vec2(0., 14. * (1. - come) - 5. * on)).expand(1.5 * h.max(on) - press(ui, &r));
            let round = cover_radius(b.width());
            self.still(ui, b, art, round, come * lerp(0.62, 1., h.max(on)), 1.);
            ui.painter().stroke(b.expand(2. * on), round + 2. * on, 1. + 0.6 * on, Color::white((0.18 + 0.75 * on) * come));
            if r.clicked() && n != m.gallery {
                to = Some((n, if n > m.gallery { 1. } else { -1. }))
            }
        }
        ui.clip = clip;
        if let Some((n, dir)) = to.filter(|_| m.closing_at.is_none()) {
            (m.before, m.gallery, m.dir, m.at) = (m.gallery, n, dir, now);
            ui.ctx.request_repaint()
        }
    }
    /// All that is said, below each other. Returns what was clicked in it.
    fn likeness_words(&mut self, ui: &mut Ui, p: &ArtistPage, w: f32, light: Color) -> Option<String> {
        let mut clicked = None;
        let quiet = Color::white(0.66);
        let since = motion::since(ui.ctx, Id::new("likeness-words"), &p.uri);
        let was = ui.opacity;
        // Each part rises to its place after the one above it.
        let come = |ui: &mut Ui, n: usize, a: Rect| {
            let t = motion::arrived(ui.ctx, since, n);
            ui.opacity = was * t;
            a.translate(vec2(0., 16. * (1. - t)))
        };
        let climb = if ui.ctx.theme.reduce_motion { 1. } else { stage::phase(ui.ctx.time, since + 0.12, CLIMBS) };
        if climb < 1. {
            ui.ctx.request_repaint()
        }
        let climb = ease_out(climb);

        // ----- the name, which leads to their page -----
        let badge = if p.verified { 38. } else { 0. };
        let room = w - badge - 46.;
        let size = name_size(ui.ctx.measure(&p.name, 46., Weight::Bold).x, room);
        let name = clamp(ui, &p.name, size, Weight::Bold, room, 2);
        let a = row(ui, name.size.y + 4.);
        let a = come(ui, 2, a);
        let (r, h) = hit(ui, "likeness-name", rect(a.left(), a.top(), name.size.x, name.size.y), &p.name);
        ui.painter().text(a.min, &name, Color::WHITE.lerp(light, h));
        if p.verified {
            verified_badge(ui, vec2(a.left() + name.size.x + 20., a.top() + name.size.y.min(size * 1.3) * 0.5 + 2.), 22.)
        }
        if r.clicked() {
            clicked = Some(p.uri.clone())
        }

        // ----- how many -----
        ui.space(14.);
        let numbers: Vec<_> = [(p.monthly_listeners, tr("Monthly listeners")), (p.followers, tr("Followers"))].into_iter().filter(|n| n.0 > 0).collect();
        if !numbers.is_empty() {
            let a = row(ui, 62.);
            let mut x = 0.;
            for (n, (value, label)) in numbers.iter().enumerate() {
                let a = come(ui, 4 + 2 * n, a);
                let size = 30.;
                let shown = format_count((*value as f64 * climb as f64).round() as u64);
                // Its place is that of the whole number, so nothing moves while it climbs.
                let wide = ui.ctx.measure(&format_count(*value), size, Weight::Bold).x.max(ui.ctx.measure(label, 13.5, Weight::Medium).x);
                text(ui, sub(a, x, 0., wide + 8., 38.), &shown, size, Weight::Bold, if n == 0 { light } else { Color::WHITE });
                text(ui, sub(a, x, 38., wide + 8., 20.), label, 13.5, Weight::Medium, quiet);
                x += wide + 40.
            }
        }

        // ----- following and other places -----
        ui.space(14.);
        let a = row(ui, 40.);
        let a = come(ui, 7, a);
        let on = self.saved(&p.uri);
        let label = if on { tr("Following|done") } else { tr("Follow") };
        let icon = if on { Icon::Check } else { Icon::Plus };
        let wide = ui.ctx.measure(label, 14., Weight::Semibold).x + 58.;
        if button(ui, "likeness-follow", rect(a.left(), a.top(), wide, 40.), label, Some(icon), 14., Tone::Main, !on) {
            self.follow(ui.ctx, p, !on)
        }
        let mut x = a.left() + wide + 12.;
        for link in &p.external_links {
            let b = rect(x, a.top(), 40., 40.);
            if b.right() > a.right() + 1. {
                break;
            }
            let label = artist_modal::site_name(&link.name);
            let (r, h) = hit(ui, ("likeness-site", &link.url), b, &label);
            let b = b.shrink(1.6 * press(ui, &r));
            ui.painter().fill(b, Corner::Capsule, Color::white(0.09 + 0.1 * h));
            self.modal_social_glyph(ui, Rect::from_center_size(b.center(), Vec2::splat(20.)), &link.name, Color::WHITE.lerp(light, h), &r);
            if r.hovered {
                tooltip(ui.ctx, r.id, b, &label)
            }
            if r.clicked() {
                ui.ctx.host_commands.push(HostCommand::OpenUrl(link.url.clone()))
            }
            x += 48.
        }
        let heading = |ui: &mut Ui, n: usize, s: &str| {
            ui.space(30.);
            let a = row(ui, 34.);
            let a = come(ui, n, a);
            text(ui, sub(a, 0., 0., a.width(), 24.), s, 17., Weight::Bold, Color::WHITE)
        };

        // ----- where -----
        if let Some(most) = p.top_cities.iter().map(|c| c.listeners).max().filter(|m| *m > 0) {
            heading(ui, 9, tr("Where people listen"));
            for (n, c) in p.top_cities.iter().enumerate() {
                let a = row(ui, 44.);
                let a = come(ui, 10 + n, a);
                let a = sub(a, 0., 0., a.width(), 38.);
                let t = if ui.ctx.theme.reduce_motion { 1. } else { ease_out(stage::phase(ui.ctx.time, since + 0.26 + n as f64 * 0.07, 0.9)) };
                if t < 1. {
                    ui.ctx.request_repaint()
                }
                let part = c.listeners as f32 / most as f32;
                let long = (a.width() * part * t).max(20.);
                ui.painter().fill(a, 11., Color::white(0.05));
                ui.painter().gradient(rect(a.left(), a.top(), long, a.height()), 11., light.fade(0.12), light.fade(0.36), vec2(1., 0.));
                let place = if c.country.is_empty() { c.city.clone() } else { format!("{}, {}", c.city, c.country) };
                let many = format_count((c.listeners as f64 * t as f64).round() as u64);
                let end = ui.ctx.measure(&format_count(c.listeners), 13.5, Weight::Semibold).x + 14.;
                text(ui, sub(a, 14., 0., a.width() - end - 28., a.height()), &place, 14., Weight::Semibold, Color::WHITE);
                ui_kit::right(ui, sub(a, 0., 0., a.width() - 14., a.height()), &many, 13.5, Weight::Semibold, Color::white(0.82))
            }
        }

        // ----- who -----
        if !p.bio_html.is_empty() || !p.bio.is_empty() {
            heading(ui, 12, tr("About"));
            if p.bio_html.is_empty() {
                let l = ui.layout_text(&p.bio, &TextStyle::new(14.5).wrap(w));
                let a = row(ui, l.size.y);
                let a = come(ui, 13, a);
                ui.painter().text(a.min, &l, Color::white(0.8))
            } else {
                let l = bio_layout(ui, &p.bio_html, w, 14.5);
                let a = row(ui, l.height);
                let a = come(ui, 13, a);
                let id = ui.make_id(("artist-bio", &p.uri));
                clicked = draw_bio(ui, id, a.min, &l, 14.5, Color::white(0.8)).or(clicked)
            }
            if p.bio_type.eq_ignore_ascii_case("AUTOBIOGRAPHY") {
                ui.space(12.);
                let a = row(ui, 28.);
                let a = come(ui, 14, a);
                self.cover(ui, sub(a, 0., 0., 28., 28.), &p.art, true, Icon::User);
                text(ui, sub(a, 38., 0., w - 38., 28.), &tf("Published by {name}", &[("name", &p.name)]), 13.5, Weight::Medium, quiet)
            }
        }
        let year = self.v.artist_years.get(&p.uri).and_then(|y| *y).or(p.early_year);
        let known = Self::modal_beta_lines(p, year);
        if !known.is_empty() {
            heading(ui, 14, tr("Artist information"));
            for (kind, line) in &known {
                let l = ui.layout_text(line, &TextStyle::new(13.5).wrap(w - 32.));
                let a = row(ui, l.size.y.max(22.) + 10.);
                let a = come(ui, 14, a);
                let mid = vec2(a.left() + 10., a.top() + 10.);
                match kind {
                    0 | 3 => verified_badge(ui, mid, 18.),
                    1 => ui.painter().icon(mid, 17., Icon::Music, light),
                    _ => ui.painter().icon(mid, 17., Icon::Library, light),
                }
                ui.painter().text(a.min + vec2(32., 0.), &l, quiet)
            }
        }
        ui.space(18.);
        let a = row(ui, 22.);
        let a = come(ui, 14, a);
        if link_text_ex(ui, "report", a, tr("Report"), 13., Weight::Medium, Color::white(0.5)).0 {
            ui.ctx.host_commands.push(HostCommand::OpenUrl("https://support.spotify.com/content-policy-reporting/".into()))
        }
        ui.opacity = was;
        clicked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_gets_smaller_and_the_chosen_picture_is_in_sight() {
        assert_eq!(name_size(200., 400.), 46.);
        assert!(name_size(600., 400.) < 46. && name_size(9000., 400.) == 30.);
        assert_eq!(strip_shift(3, 4, 50., 300.), 0.);
        // Of twenty in a room for six.
        for at in 0..20 {
            let x = at as f32 * 50. - strip_shift(at, 20, 50., 300.);
            assert!((0. ..=250.).contains(&x), "{at} is at {x}")
        }
    }
}
