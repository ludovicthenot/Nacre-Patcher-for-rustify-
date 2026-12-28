//! The home pages of the themes with an arrangement of their own (see [`plans`]): the shortcuts as
//! discs that a fine line joins to a constellation, and a page like that of a magazine, with a cover
//! story, an index next to it and one large picture in every section.
use super::*;
use pages::fallback;
use rust_glass::geometry::lerp;

/// How far a disc of the constellation stands above or below the middle of its line.
const WAVE: f32 = 15.;
/// From one section of the magazine to the next.
const PAUSE: f32 = 34.;

impl Desk {
    /// The shortcuts of a Home page as discs. A line runs from one to the next as they come in.
    pub fn constellation(&mut self, ui: &mut Ui, cards: &[Card]) {
        if cards.is_empty() {
            return;
        }
        let w = ui.available_width();
        // All lines have the same number, so none is left alone below the others.
        let fits = ((w / 126.) as usize).clamp(2, 8);
        let cols = cards.len().div_ceil(cards.len().div_ceil(fits));
        let step = w / cols as f32;
        let disc = (step * 0.72).clamp(72., 122.);
        let line = disc + 2. * WAVE + 48.;
        let a = row(ui, line * cards.len().div_ceil(cols) as f32);
        let spots: Vec<Vec2> = (0..cards.len()).map(|n| {
            let rise = WAVE * (n as f32 * 2.3 + 0.8).sin();
            a.min + vec2(step * ((n % cols) as f32 + 0.5), (n / cols) as f32 * line + WAVE + disc * 0.5 + rise)
        }).collect();
        for (n, pair) in spots.windows(2).enumerate().filter(|(n, _)| (n + 1) % cols != 0) {
            let (from, to) = (pair[0], pair[1]);
            let there = self.arrived(ui, Rect::from_center_size(to, Vec2::splat(disc)));
            let way = (to - from).normalized() * (disc * 0.5 + 9.);
            let (from, to) = (from + way, to - way);
            // It ends in a small star, which is where the next disc begins.
            let end = from.lerp(to, there);
            let mut p = ui.painter();
            p.line(from, end, 1., Color::white(0.2 * there));
            for at in [from, end] {
                p.fill(Rect::from_center_size(at, Vec2::splat(if n % 3 == 1 { 4. } else { 3. })), Corner::Capsule, accent_color().fade(0.8 * there))
            }
        }
        for (n, (c, at)) in cards.iter().zip(&spots).enumerate() {
            let art = Rect::from_center_size(*at, Vec2::splat(disc));
            let b = Rect { min: vec2(at.x - step * 0.5 + 4., art.top()), max: vec2(at.x + step * 0.5 - 4., art.bottom() + 40.) };
            if !b.expand(30.).intersects(&ui.clip) {
                continue;
            }
            let come = self.arrived(ui, b);
            self.card(ui, ("disc", n, &c.uri), b, c, self.card_target(c), (art, true), |d, ui, r, h| {
                let on = d.audio.is_context_active(&c.uri);
                let light = c.color.or_else(|| d.art.color(&c.art)).map_or(accent_color(), |c| look::from_cover(Color::hex(c)));
                let down = press(ui, r);
                let art = art.shrink(disc * 0.5 * 0.12 * (1. - come) + 2. * down - 3. * h);
                let mut p = ui.painter();
                p.shadow(art.shrink(6.).translate(vec2(0., 6.)), Corner::Capsule, 24., light.fade(0.34 * h));
                // The one that plays has a way around it, like the disc in the player.
                let ring = ui.ctx.animate_bool(r.id.with("ring"), on, Tuning::new(0.4, 1.)).clamp(0., 1.);
                if ring > 0.004 {
                    ui.painter().stroke(art.expand(6. * ring), Corner::Capsule, 1.6, accent_color().fade(ring))
                }
                d.cover(ui, art, &c.art, true, fallback(c));
                let name = Rect { min: vec2(b.left(), b.bottom() - 30.), max: vec2(b.right(), b.bottom() - 8.) };
                center(ui, name, item_title(&c.uri, &c.title), 13.5, Weight::Semibold, if on { accent_color() } else { WHITE.fade(0.92) });
                let shown = h.max(d.plays(c));
                ui.painter().fill(art, Corner::Capsule, Color::black(0.38 * shown));
                d.card_play(ui, r.id, Rect::from_center_size(art.center(), Vec2::splat(42.)), c, shown)
            })
        }
        ui.space(6.)
    }

    /// A Home page as a magazine.
    pub fn magazine(&mut self, ui: &mut Ui, h: &HomeData) {
        let Some(short) = h.sections.first() else { return };
        // The story is the first thing that was made for the listener.
        let story = h.sections.get(1).and_then(|s| s.cards.first()).or(short.cards.first());
        let w = ui.available_width();
        let tall = (w * 0.24).clamp(264., 372.);
        let index = if w >= 900. { (w * 0.29).clamp(280., 430.) } else { 0. };
        let space = self.look.space;
        let a = row(ui, tall);
        if let Some(c) = story {
            let of = h.sections.get(1).map_or("", |s| s.title.as_str());
            self.story(ui, sub(a, 0., 0., a.width() - if index > 0. { index + space } else { 0. }, tall), c, of)
        }
        if index > 0. {
            let count = short.cards.len().min((tall / 42.) as usize);
            let line = tall / count.max(1) as f32;
            for (n, c) in short.cards.iter().take(count).enumerate() {
                self.index_line(ui, n, sub(a, a.width() - index, n as f32 * line, index, line), c)
            }
        } else {
            ui.space(space);
            let half = (w - space) * 0.5;
            for (line, pair) in short.cards.chunks(2).take(4).enumerate() {
                let a = row(ui, 46.);
                for (k, c) in pair.iter().enumerate() {
                    self.index_line(ui, 2 * line + k, sub(a, k as f32 * (half + space), 0., half, 46.), c)
                }
            }
        }
        for (n, s) in h.sections[1..].iter().enumerate() {
            ui.space(PAUSE);
            // The story is not told twice in a row, so another card is the large one there.
            self.spread(ui, &s.title, &s.cards, (n == 0) as usize, n % 2 == 1)
        }
        ui.space(12.)
    }
    /// The cover story: a large cover on a ground of its own color, and its name in large letters.
    fn story(&mut self, ui: &mut Ui, b: Rect, c: &Card, of: &str) {
        let pad = 18.;
        let art = sub(b, pad, pad, b.height() - 2. * pad, b.height() - 2. * pad);
        self.card(ui, "story", b, c, self.card_target(c), (art, c.round), |d, ui, r, h| {
            let cover = c.color.or_else(|| d.art.color(&c.art)).map_or(css::undyed().lerp(WHITE, 0.2), Color::hex);
            let (hue, sat, _) = cover.to_hsv();
            let sat = if sat < look::GREY { sat } else { sat.clamp(0.36, 0.62) };
            // It belongs to the page, which has one tone, and only leans towards its own.
            let page = css::active().bg_top.unwrap_or(Color::BLACK);
            let down = press(ui, r);
            let radius = cover_radius(art.width()) + pad * 0.6;
            let ground = |v: f32, own: f32| page.lerp(Color::WHITE, v).lerp(Color::from_hsv(hue, sat, 0.34), own);
            ui.painter().gradient(b.shrink(2. * down), radius, ground(0.12 + 0.03 * h, 0.55), ground(0.07 + 0.03 * h, 0.), vec2(1., 0.25));
            d.art.lens = (0.05 * h, Vec2::ZERO);
            d.cover(ui, art.shrink(2. * down), &c.art, c.round, fallback(c));
            d.art.lens = Default::default();
            let t = Rect { min: vec2(art.right() + 30., b.top() + pad + 8.), max: vec2(b.right() - 28., b.bottom() - pad - 8.) };
            if t.width() < 90. {
                return d.card_play(ui, r.id, Rect::from_center_size(art.max - Vec2::splat(38.), Vec2::splat(48.)), c, h);
            }
            text(ui, sub(t, 0., 0., t.width(), 20.), tr(of), 13.5, Weight::Semibold, WHITE.fade(0.74));
            // As large as two lines allow.
            let title = item_title(&c.uri, &c.title);
            let (mut l, mut y) = (None, 0.);
            for size in [54f32, 44., 35., 27.] {
                let one = ui.layout_text(title, &TextStyle::new(size).weight(Weight::Bold).wrap(t.width()).leading(0.94));
                y = one.size.y;
                let good = one.size.y <= size * 2.75 && one.size.x <= t.width() + 1.;
                l = Some(one);
                if good {
                    break;
                }
            }
            let top = t.top() + 30.;
            if let Some(l) = l {
                let clip = ui.clip;
                ui.clip = clip.intersect(b);
                ui.painter().text(vec2(t.left(), top), &l, text_color());
                ui.clip = clip
            }
            let button = Rect { min: vec2(t.left(), t.bottom() - 54.), max: vec2(t.left() + 54., t.bottom()) };
            let room = button.top() - 12. - top - y;
            if room > 24. {
                let line = i18n::subtitle(&strip_html(&c.subtitle));
                text(ui, rect(t.left(), top + y + 8., t.width(), 22.), &line, 15., Weight::Regular, WHITE.fade(0.76))
            }
            d.card_play(ui, r.id, button, c, 1.)
        })
    }
    /// One line of the index next to the story: a small cover and a name.
    pub fn index_line(&mut self, ui: &mut Ui, n: usize, b: Rect, c: &Card) {
        let z = (b.height() - 9.).min(40.);
        let art = sub(b, 8., (b.height() - z) * 0.5, z, z);
        self.card(ui, ("index", n, &c.uri), b, c, self.card_target(c), (art, c.round), |d, ui, r, h| {
            let on = d.audio.is_context_active(&c.uri);
            let down = press(ui, r);
            ui.painter().fill(b.shrink2(vec2(0., 1.)).shrink(down), 14., Color::white(0.075 * h));
            d.cover(ui, art, &c.art, c.round, fallback(c));
            let x = 8. + z + 13. + 3. * h;
            text(ui, sub(b, x, 0., b.width() - x - 48., b.height()), item_title(&c.uri, &c.title), 15., Weight::Semibold, if on { accent_color() } else { WHITE });
            let end = sub(b, b.width() - 42., (b.height() - 34.) * 0.5, 34., 34.);
            if on && h < 0.99 {
                let old = ui.opacity;
                ui.opacity *= 1. - h;
                d.v.beat.bars(&mut ui.painter(), end.center(), 14., accent_color());
                ui.opacity = old
            }
            d.card_play(ui, r.id, end, c, h)
        })
    }
    /// A section as a spread: one large picture and two lines of small ones next to it, on the other
    /// side in every second section. Without enough cards or room it is a shelf. The card `first`
    /// is the large one, and those before it come last.
    fn spread(&mut self, ui: &mut Ui, title: &str, cards: &[Card], first: usize, mirrored: bool) {
        let gap = self.look.space;
        let w = ui.available_width();
        // Two small cards with their names are as high as the large one with its own.
        const NAMES: f32 = 46.;
        let between = gap * 0.7;
        let rest = w - NAMES - between;
        let wish = self.look.card * 0.80;
        let cols = (((rest + gap) / (wish + gap)).round() as usize).saturating_sub(2).min(cards.len().saturating_sub(1) / 2);
        let z = (rest - cols as f32 * gap) / (cols + 2) as f32;
        if cols < 2 || z > self.look.card * 1.35 {
            self.shelf_strip(ui, title, cards);
            return;
        }
        let big = 2. * z + NAMES + between;
        let head = row(ui, 46.);
        let a = row(ui, big + NAMES);
        if !head.union(a).expand(40.).intersects(&ui.clip) {
            return;
        }
        // While its covers fly they are drawn by the page with all of them.
        let away = self.v.flight.as_ref().is_some_and(|f| f.title == title);
        let mut shelf = Shelf { title: sub(head, 0., 0., head.width() - 110., 36.), tiles: Vec::new() };
        if !away {
            mark_heading(ui, shelf.title, tr(title));
            text(ui, shelf.title, tr(title), 25., Weight::Bold, WHITE)
        }
        let label = tr("Show all");
        let all_w = ui.ctx.measure(label, 13., Weight::Semibold).x + 12.;
        let b = sub(head, head.width() - all_w, 6., all_w, 28.);
        let (r, h) = hit(ui, ("spread-all", title), b, label);
        text(ui, b, label, 13., Weight::Semibold, MUTED.lerp(WHITE, h));
        let small = cols as f32 * (z + gap);
        for n in 0..1 + 2 * cols {
            let card = (n + first) % cards.len();
            let c = &cards[card];
            let b = if n == 0 {
                sub(a, if mirrored { small } else { 0. }, 0., big, big + NAMES)
            } else {
                let (col, line) = ((n - 1) % cols, (n - 1) / cols);
                let left = if mirrored { 0. } else { big + gap };
                sub(a, left + col as f32 * (z + gap), line as f32 * (z + NAMES + between), z, z + NAMES)
            };
            if b.expand(24.).intersects(&ui.clip) {
                shelf.tiles.push((card, b));
                if !away {
                    self.tile(ui, ("spread", title, n), b, c, self.card_target(c))
                }
            }
        }
        if let Some(f) = self.v.flight.as_mut().filter(|_| away) {
            f.shelf = shelf
        } else if r.clicked() {
            self.open_cards_page(ui.ctx, title, None, cards, None, Some(shelf))
        }
    }
}
/// How large the greeting of a Home page is in an arrangement.
pub fn greeting_size(plan: Option<css::Layout>, width: f32) -> f32 {
    match plan {
        Some(css::Layout::Dial | css::Layout::Eclipse) => 27.,
        Some(css::Layout::Horizon) => 30.,
        Some(css::Layout::Pane) => 32.,
        Some(css::Layout::Letters) => 26.,
        Some(css::Layout::Blade) => lerp(34., 46., ((width - 700.) / 700.).clamp(0., 1.)),
        Some(css::Layout::Island) => lerp(34., 50., ((width - 700.) / 700.).clamp(0., 1.)),
        None => 32.,
    }
}
