use super::*;
use rust_glass::{context::HostCommand, paint::Feather, widgets::press::PressEffect};

/// Width and corners of the window about an artist in the Apple Music version, the part of the height
/// of the window that it takes at most, and the space on the left and right of what it says. These are
/// the sizes that the web version of Apple Music has.
pub const SHEET: f32 = 480.;
pub const SHEET_CORNER: f32 = 26.;
pub const SHEET_PART: f32 = 0.8;
pub const SHEET_PAD: f32 = 30.;

/// What a site is called that an artist links to.
pub fn site_name(name: &str) -> String {
    match name.to_ascii_uppercase().as_str() {
        "FACEBOOK" => tr("Facebook").to_string(),
        "INSTAGRAM" => tr("Instagram").to_string(),
        "TWITTER" | "X" => "X".to_string(),
        other => {
            let lower = other.to_lowercase();
            let mut c = lower.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => other.to_string(),
            }
        }
    }
}

impl Desk {
    pub fn open_artist_modal(&mut self, uri: &str, now: f64) {
        if !uri.starts_with("spotify:artist:") {
            return;
        }
        if self.v.artist_modal.as_ref().is_some_and(|m| m.uri == uri) {
            return;
        }
        self.ensure(&Route::item(uri));
        self.v.artist_modal = Some(ArtistModal {
            uri: uri.to_string(),
            gallery: 0,
            before: 0,
            from: None,
            dir: 1.,
            at: 0.,
            opened: now,
            closing_at: None,
        });
    }

    pub fn close_artist_modal(&mut self, now: f64) {
        if let Some(m) = self.v.artist_modal.as_mut() {
            if m.closing_at.is_none() {
                m.closing_at = Some(now);
            }
        }
    }

    pub fn modal_social_glyph(&self, ui: &mut Ui, a: Rect, name: &str, c: Color, r: &Response) {
        let upper = name.to_ascii_uppercase();
        let size = a.width().min(a.height());
        if upper == "FACEBOOK" {
            let mut p = ui.painter();
            p.fill(a.shrink(1.), Corner::Capsule, c);
            p.icon(a.center(), size, Icon::Facebook, Color::hex(0x08070c));
            return;
        }
        let icon = match upper.as_str() {
            "INSTAGRAM" => Icon::Instagram,
            "TWITTER" | "X" => Icon::BrandX,
            _ => Icon::Link,
        };
        touch::nav_icon(ui, r.id, r.hovered, a.center(), size, icon, c)
    }

    pub fn modal_beta_lines(p: &ArtistPage, year: Option<u32>) -> Vec<(u8, String)> {
        let mut items: Vec<(u8, String)> = Vec::new();
        if p.verified || p.is_registered {
            items.push((
                0,
                tr("Spotify verified this artist's profile after confirming enough active fans and authentic activity. Learn more…").into(),
            ));
        }
        if p.release_count > 0 {
            let count = if p.release_count > 100 {
                tr("over 100").to_string()
            } else {
                p.release_count.to_string()
            };
            let text = match year {
                Some(y) => tf(
                    "Releasing music since {year}, with {count} albums, EPs, singles or remixes on Spotify worldwide.",
                    &[("year", &y.to_string()), ("count", &count)],
                ),
                None => tf(
                    "With {count} albums, EPs, singles or remixes available on Spotify worldwide.",
                    &[("count", &count)],
                ),
            };
            items.push((1, text));
        }
        if !p.editorial_playlists.is_empty() {
            let names = p.editorial_playlists.join(", ");
            items.push((
                2,
                tf(
                    "Spotify editors feature this artist on editorial playlists: {names}.",
                    &[("names", &names)],
                ),
            ));
        }
        if p.verified || p.is_registered {
            items.push((3, tr("Profile verified by Spotify for Artists.").into()));
        }
        items
    }

    /// A picture that fills `a`, also upside down.
    fn sheet_photo(&mut self, ui: &mut Ui, a: Rect, art: &ImageSet, alpha: f32, flipped: bool) {
        let Some((id, born, aspect, _)) = self.art.picture(ui.ctx, &self.jobs, art, a.width(), self.extra.artwork) else {
            return;
        };
        let seen = if ui.ctx.theme.reduce_motion { 1. } else { ((ui.ctx.time - born) * 5.5 * motion::rate(Move::Covers)).clamp(0., 1.) as f32 };
        if seen < 1. {
            ui.ctx.request_repaint()
        }
        let aspect = aspect.max(0.01);
        let uv = if aspect > 1. { rect((1. - 1. / aspect) * 0.5, 0., 1. / aspect, 1.) } else { rect(0., (1. - aspect) * 0.5, 1., aspect) };
        let uv = if flipped { Rect { min: vec2(uv.left(), uv.bottom()), max: vec2(uv.right(), uv.top()) } } else { uv };
        ui.painter().image(a, 0., id, uv, Color::WHITE.fade(alpha * seen))
    }
    /// The window about an artist in the Apple Music version: their picture melts into its color, with
    /// the name on it, facts in two columns, and what is known about them.
    fn artist_sheet(&mut self, ctx: &mut Context, mut m: ArtistModal) {
        let (now, closing) = (ctx.time, m.closing_at.is_some());
        let t = match m.closing_at {
            _ if self.extra.reduce => if closing { 0. } else { 1. },
            Some(closed) => 1. - stage::phase(now, closed, 0.3),
            None => stage::phase(now, m.opened, 0.3),
        }
        .clamp(0., 1.);
        if closing && t <= 0.001 {
            self.v.artist_modal = None;
            return;
        }
        if t < 1. {
            ctx.request_repaint()
        }
        let light = ctx.set_negative(false);
        let screen = ctx.screen;
        let w = SHEET.min(screen.width() - 32.);
        // As tall as what is in it, once that is known.
        let tall = Id::new(("artist-sheet-tall", &m.uri));
        let most = screen.height() * SHEET_PART;
        let h = ctx.try_get::<f32>(tall).map_or(most, |h| h.min(most));
        let area = Rect::from_center_size(screen.center() - vec2(0., 20. * (1. - t)), vec2(w, h));
        let block = ctx.layer(Id::new("artist-modal-scrim"), Order::Modal);
        ctx.interact(Id::new("artist-modal-block"), screen, screen, block, Sense::Click);
        ctx.painter(block, screen).fill(screen, 0., Color::black(0.45 * t));
        let mut close = !closing && ctx.pressed_outside(area);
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
        let (hue, sat, value) = Color::hex(hex).to_hsv();
        let ground = Color::from_hsv(hue, sat.min(0.7), value.clamp(0.16, 0.4));
        ctx.clear_focus_list();
        Panel::new(("artist-sheet", m.opened.to_bits()), area).presence(t).order(Order::Popup).padding(0.).corner(SHEET_CORNER).show(ctx, |ui| {
            const SCROLL: &str = "artist-sheet-scroll";
            ui.opacity = t;
            let full = ui.available();
            ui.mask = ui.painter().add_mask(full, SHEET_CORNER, false, Feather::default());
            ui.clip = full;
            ui.painter().fill(full, 0., ground);
            let zone = rect(full.left(), full.top(), w, w);
            // The picture stays while the text goes over it, and is gone after half its height.
            let gone = (rust_glass::widgets::scroll::scroll_position(ui, SCROLL).y / (w * 0.5)).clamp(0., 1.);
            if let Some(art) = photos.get(m.gallery).copied() {
                let soft = ui.ctx.quality != Quality::Low;
                let haze = |ui: &mut Ui, a: Rect, radius: f32| {
                    if radius > 0.5 {
                        ui.painter().glass(&Glass::new(a, 0., Material::blur(radius)))
                    }
                };
                if soft {
                    // Below it goes on upside down, too soft to make anything out.
                    self.sheet_photo(ui, zone, art, 1., false);
                    self.sheet_photo(ui, rect(zone.left(), zone.bottom(), w, w), art, 1., true);
                    haze(ui, full, apple::PHOTO_BLUR * 0.74);
                    ui.painter().fill(full, 0., ground.alpha(0.5));
                    ui.painter().fill(full, 0., Color::black(0.14 + 0.3 * gone))
                }
                let ease = if self.extra.reduce { 1. } else { stage::phase(now, m.at, 0.26) };
                if ease < 1. {
                    ui.ctx.request_repaint()
                }
                let whole = ui.mask;
                ui.mask = ui.painter().add_mask(zone, 0., false, Feather { bottom: w * 0.5, ..Feather::default() });
                if ease < 1. && count > 1 {
                    let old = if m.dir > 0. { m.gallery + count - 1 } else { m.gallery + 1 } % count;
                    self.sheet_photo(ui, zone, photos[old], 1. - gone, false)
                }
                self.sheet_photo(ui, zone, art, ease * (1. - gone), false);
                if soft && gone > 0. && gone < 1. {
                    haze(ui, zone, apple::PHOTO_BLUR * 0.41 * gone)
                }
                ui.mask = whole
            }
            ScrollArea::new().id(SCROLL).fade(56., 56.).show(ui, |ui| {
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
                        spinner(ui, full.center(), t)
                    }
                    return;
                };
                let top = ui.next_pos().y;
                ui.space(if count > 0 { w * 0.68 } else { 54. });
                nav = self.sheet_text(ui, p);
                ui.space(42.);
                let whole = ui.next_pos().y - top;
                ui.ctx.set(tall, whole)
            });
            if count > 1 && gone < 0.3 {
                let near = ui.ctx.input.pointer.is_some_and(|p| zone.contains(p));
                let shown = ui.ctx.animate_bool(Id::new("artist-sheet-arrows"), near, Tuning::SNAP).clamp(0., 1.);
                let opacity = std::mem::replace(&mut ui.opacity, t * shown);
                for (key, i, x, label, step) in [("photo-prev", Icon::ChevronLeft, 32., tr("Previous photo"), -1isize), ("photo-next", Icon::ChevronRight, w - 32., tr("Next photo"), 1)] {
                    let Some(to) = m.gallery.checked_add_signed(step).filter(|n| *n < count) else { continue };
                    let at = vec2(full.left() + x, full.top() + w * 0.36);
                    ui.painter().fill(Rect::from_center_size(at, Vec2::splat(34.)), Corner::Capsule, Color::black(0.35));
                    if apple::glyph(ui, key, at, 18., i, label, 0.85, false).clicked() && !closing {
                        (m.gallery, m.dir, m.at) = (to, step as f32, now)
                    }
                }
                ui.opacity = opacity
            }
            close |= apple::glyph(ui, "close", vec2(full.left() + 29., full.top() + 25.), 16., Icon::Close, tr("Close"), 0.9, false).clicked()
        });
        ctx.set_negative(light);
        if let Some(uri) = nav.filter(|_| !closing) {
            self.v.artist_modal = None;
            self.v.pane = Pane::None;
            self.v.expanded = false;
            self.open(ctx, &uri);
            return;
        }
        if close && m.closing_at.is_none() {
            m.closing_at = Some(now)
        }
        self.v.artist_modal = Some(m)
    }
    /// The name of an artist and all that is known, below each other. Returns what was clicked in it.
    fn sheet_text(&mut self, ui: &mut Ui, p: &ArtistPage) -> Option<String> {
        let wide = ui.available_width() - 2. * SHEET_PAD;
        let quiet = Color::white(0.62);
        let title = clamp(ui, &p.name, 26., Weight::Bold, wide - if p.verified { 30. } else { 0. }, 2);
        let b = row(ui, title.size.y + 10.);
        ui.painter().text(vec2(b.left() + SHEET_PAD, b.top()), &title, Color::WHITE);
        if p.verified && title.size.y < 50. {
            verified_badge(ui, vec2(b.left() + SHEET_PAD + title.size.x + 16., b.top() + title.size.y * 0.5), 18.)
        }
        let mut facts = Vec::new();
        if p.monthly_listeners > 0 {
            facts.push((tr("Monthly listeners").to_owned(), format_count(p.monthly_listeners)))
        }
        if p.followers > 0 {
            facts.push((tr("Followers").to_owned(), format_count(p.followers)))
        }
        for c in &p.top_cities {
            let place = if c.country.is_empty() { c.city.clone() } else { format!("{}, {}", c.city, c.country) };
            facts.push((place, tf("{count} listeners", &[("count", &format_count(c.listeners))])))
        }
        for pair in facts.chunks(2) {
            let b = row(ui, 46.);
            let half = (wide - 20.) * 0.5;
            for (n, (label, value)) in pair.iter().enumerate() {
                let x = SHEET_PAD + n as f32 * (half + 20.);
                text(ui, sub(b, x, 0., half, 18.), label, 13., Weight::Regular, quiet);
                text(ui, sub(b, x, 18., half, 18.), value, 13., Weight::Regular, Color::WHITE)
            }
        }
        if !p.external_links.is_empty() {
            // As many next to each other as fit.
            let (mut x, mut b) = (0., row(ui, 30.));
            for link in &p.external_links {
                let name = site_name(&link.name);
                let w = (ui.ctx.measure(&name, 13., Weight::Regular).x + 22.).min(wide);
                if x > 0. && x + w > wide {
                    (x, b) = (0., row(ui, 30.))
                }
                let a = sub(b, SHEET_PAD + x, 0., w, 24.);
                let (r, h) = hit(ui, ("site", &link.url), a, &name);
                ui.painter().fill(a, 12., Color::white(0.16 + 0.1 * h));
                center(ui, a, &name, 13., Weight::Regular, Color::WHITE);
                if r.clicked() {
                    ui.ctx.host_commands.push(HostCommand::OpenUrl(link.url.clone()))
                }
                x += w + 6.
            }
        }
        ui.space(22.);
        let heading = |ui: &mut Ui, s: &str| {
            let b = row(ui, 32.);
            text(ui, sub(b, SHEET_PAD, 0., wide, 22.), s, 17., Weight::Bold, Color::WHITE)
        };
        let mut clicked = None;
        if !p.bio_html.is_empty() || !p.bio.is_empty() {
            heading(ui, tr("About"));
            if p.bio_html.is_empty() {
                let l = ui.layout_text(&p.bio, &TextStyle::new(15.).wrap(wide));
                let b = row(ui, l.size.y);
                ui.painter().text(b.min + vec2(SHEET_PAD, 0.), &l, Color::WHITE)
            } else {
                let l = bio_layout(ui, &p.bio_html, wide, 15.);
                let b = row(ui, l.height);
                let id = ui.make_id(("artist-bio", &p.uri));
                clicked = draw_bio(ui, id, b.min + vec2(SHEET_PAD, 0.), &l, 15., Color::WHITE)
            }
            if p.bio_type.eq_ignore_ascii_case("AUTOBIOGRAPHY") {
                let b = row(ui, 34.);
                self.cover(ui, sub(b, SHEET_PAD, 8., 24., 24.), &p.art, true, Icon::User);
                text(ui, sub(b, SHEET_PAD + 32., 8., wide - 32., 24.), &tf("Published by {name}", &[("name", &p.name)]), 13., Weight::Regular, quiet)
            }
            ui.space(26.)
        }
        let year = self.v.artist_years.get(&p.uri).and_then(|y| *y).or(p.early_year);
        let known = Self::modal_beta_lines(p, year);
        if !known.is_empty() {
            heading(ui, tr("Artist information"));
            for (_, line) in &known {
                let l = ui.layout_text(line, &TextStyle::new(13.).wrap(wide));
                let b = row(ui, l.size.y + 8.);
                ui.painter().text(b.min + vec2(SHEET_PAD, 0.), &l, quiet)
            }
            ui.space(8.)
        }
        let b = row(ui, 20.);
        if link_text_ex(ui, "report", sub(b, SHEET_PAD, 0., wide, 20.), tr("Report"), 13., Weight::Medium, quiet).0 {
            ui.ctx.host_commands.push(HostCommand::OpenUrl("https://support.spotify.com/content-policy-reporting/".into()))
        }
        clicked
    }

    pub fn artist_modal(&mut self, ctx: &mut Context) {
        let Some(m) = self.v.artist_modal.clone() else {
            return;
        };
        if css::apple() {
            return self.artist_sheet(ctx, m);
        }
        self.likeness(ctx, m)
    }
}
