//! One cut goes through the window, a little aslant: the song is on its left, and the pages are on its
//! right. A thin line of light runs along it. When another page opens, the cut goes over the page once
//! and the next one is behind it. On the Home page everything begins at the cut, so what scrolls slides
//! along it. Only the cut is aslant: words, covers and lists stand upright.
use super::*;
use rust_glass::{geometry::{lerp, smoothstep}, paint::{Knot, Painter}};

/// How wide the ground is that the cut draws behind it over a page.
pub const BAND: f32 = 240.;
/// How far the cut goes to the side on the height of the window.
const SLOPE: f32 = 0.118;
const LEFT: f32 = 34.;
/// The room for the icons of the places beside the cut.
const PLACES: f32 = 62.;

/// The line from the upper edge of the window to the lower one.
#[derive(Clone, Copy)]
pub struct Cut {
    pub top: f32,
    pub bottom: f32,
    from: f32,
    to: f32,
}
/// The cut on its way over a page: the next page is left of `x`.
#[derive(Clone, Copy)]
pub struct Wipe {
    pub x: f32,
    body: Rect,
    seen: f32,
}
impl Cut {
    pub fn of(s: Rect) -> Self {
        let mid = s.left() + (s.width() * 0.30).clamp(396., 500.);
        let half = SLOPE * s.height() * 0.5;
        Self { top: mid + half, bottom: mid - half, from: s.top(), to: s.bottom() }
    }
    pub fn x(&self, y: f32) -> f32 {
        lerp(self.top, self.bottom, (y - self.from) / (self.to - self.from))
    }
    /// Where a page may begin that knows nothing of the cut.
    pub fn beside(&self) -> f32 {
        self.top + PLACES
    }
    fn moved(self, by: f32) -> Self {
        Self { top: self.top + by, bottom: self.bottom + by, ..self }
    }
    pub fn over(&self, body: Rect, t: f32) -> Wipe {
        let gone = look::smooth(t);
        Wipe { x: lerp(body.left() - BAND * 0.5, body.right() + BAND, gone), body, seen: smoothstep(0., 0.12, t) }
    }
    /// The line itself, with a light at `lit` and brighter by `strong`. It gets lost at its ends.
    fn draw(&self, p: &mut Painter, light: Color, lit: f32, strong: f32) {
        let white = light.lerp(Color::WHITE, 0.62);
        let knots = |wide: f32, color: Color, all: f32| -> Vec<Knot> {
            (0..=16).map(|n| {
                let y = lerp(self.from, self.to, n as f32 / 16.);
                let part = (y - self.from) / (self.to - self.from);
                let ends = smoothstep(0., 0.16, part) * (1. - smoothstep(0.84, 1., part));
                let near = (-((y - lit) / 120.).powi(2)).exp();
                Knot { at: vec2(self.x(y), y), width: wide * lerp(0.7, 1.15, ends) * (1. + 0.5 * near), color: color.fade(all * lerp(0.12, 1., ends) * lerp(0.55, 1., near)) }
            }).collect()
        };
        // Many faint ones on top of each other are a glow without steps.
        for n in 0..12 {
            let u = n as f32 / 11.;
            p.path(&knots(lerp(3., 54., u * u) * (1. + 0.3 * strong), light, lerp(0.055, 0.011, u) * (1. + strong)))
        }
        p.path(&knots(1.5, white, 0.92))
    }
}
/// The ground of the pages.
fn ground(light: Color) -> Color {
    css::active().bg_top.unwrap_or(Color::hex(0x0b0b0e)).lerp(weather::deep(light), 0.028)
}
impl Wipe {
    pub fn draw(&self, p: &mut Painter, light: Color) {
        let (a, half) = (self.body.expand(60.), SLOPE * (self.body.height() + 120.) * 0.5);
        let at = |x: f32| (vec2(x + half, a.top()), vec2(x - half, a.bottom()));
        // It covers the place where one page gives way to the other.
        let (from, to) = at(self.x);
        p.line(from, to, (2. * half + 26.).min(BAND), ground(light).fade(self.seen));
        let (from, to) = at(self.x + half + 13.);
        let white = light.lerp(Color::WHITE, 0.62);
        for (wide, much) in [(30., 0.05), (14., 0.09), (5., 0.2), (1.6, 0.95)] {
            let color = if wide < 2. { white } else { light }.fade(much * self.seen);
            p.path(&[0., 0.2, 0.8, 1.].map(|u| Knot { at: from.lerp(to, u), width: wide, color: color.fade(if u > 0. && u < 1. { 1. } else { 0. }) }))
        }
    }
}

impl Desk {
    /// The light of the wipe has the color of the song too.
    pub fn draw_wipe(&mut self, ui: &mut Ui, w: Wipe) {
        let light = self.song_light(ui.ctx);
        w.draw(&mut ui.painter(), light)
    }
    /// The cover and the ground, which are under the page.
    pub fn blade(&mut self, ctx: &mut Context, cut: Cut, shown: f32) {
        if shown < 0.001 {
            return;
        }
        let s = ctx.screen;
        let light = self.song_light(ctx);
        let cut = cut.moved(-(cut.top + 60.) * (1. - shown));
        let dark = Color::hex(0x08080a).lerp(weather::deep(light), 0.045);
        // ----- the cover, up to the cut -----
        // It is a little larger than what is seen of it. More of it goes away on the left, since the cut
        // takes from the right.
        let w = cut.top - s.left() + 2.;
        let side = w.max(s.height() * 0.70);
        let art = rect(s.left() - (side - w) * 0.62, s.top(), side, side);
        let left = Rect { min: s.min, max: vec2(cut.top + 2., s.bottom()) };
        ctx.background().fill(left, 0., dark);
        // On the lowest layer: one of its own would lie over the page that was there before it.
        let under = ctx.layer(Id::new("background"), Order::Background);
        {
            let ui = &mut Ui::new(ctx, under, Id::new("blade-cover"), left);
            ui.clip = left;
            ui.opacity = shown;
            self.blade_cover(ui, art, light);
            let mut p = ui.painter();
            let fade = Rect { min: vec2(left.left(), art.bottom() - side * 0.62), max: vec2(left.right(), art.bottom() + 1.) };
            p.gradient(fade, 0., dark.fade(0.), dark, vec2(0., 1.));
            let end = Rect { min: vec2(left.left(), art.bottom() - side * 0.30), max: fade.max };
            p.gradient(end, 0., dark.fade(0.), dark, vec2(0., 1.));
            p.gradient(rect(left.left(), s.top(), left.width(), 90.), 0., Color::black(0.42), Color::black(0.), vec2(0., 1.));
            // The pages lie over it with a straight edge, for which a very wide line does.
            let wide = 2. * s.height();
            let along = vec2(cut.top - cut.bottom, -(cut.to - cut.from)).normalized();
            let out = vec2(-along.y, along.x) * wide * 0.5;
            let mid = vec2(cut.x(s.center().y), s.center().y) + if out.x > 0. { out } else { -out };
            p.line(mid - along * wide, mid + along * wide, wide, ground(light))
        }
        // The ground behind the pages is the same.
        ctx.background().fill(Rect { min: vec2(cut.top, s.top()), max: s.max }, 0., ground(light).fade(shown));

    }
    /// What is on the cut and left of it, over the page.
    pub fn blade_song(&mut self, ctx: &mut Context, cut: Cut, shown: f32) {
        if shown < 0.001 {
            return;
        }
        let s = ctx.screen;
        let light = self.song_light(ctx);
        let cut = cut.moved(-(cut.top + 60.) * (1. - shown));
        let w = (cut.bottom - LEFT - 44.).clamp(230., 340.);
        let deck = s.bottom() - 280.;
        let a = Rect { min: vec2(s.left(), deck - 60.), max: vec2(cut.x(deck), s.bottom()) };
        region(ctx, "blade-song", a, |ui| {
            ui.opacity = shown;
            self.song_controls(ui, s.left() + LEFT, w, deck, 0.)
        });
        self.blade_places(ctx, cut, light, shown)
    }
    /// The cover, which gives way to the next one along the cut too.
    fn blade_cover(&mut self, ui: &mut Ui, art: Rect, light: Color) {
        self.v.bar_cover = art;
        self.bar_stays();
        let now = self.audio.now_playing.as_ref().map(|t| t.art.clone()).unwrap_or_default();
        let old = self.v.bar_cover_old.clone().filter(|_| !self.extra.reduce);
        let x = if old.is_some() { ((ui.ctx.time - self.v.bar_cover_since) / 0.62).clamp(0., 1.) as f32 } else { 1. };
        let image = |d: &mut Self, ui: &mut Ui, set: &ImageSet| d.picture_in(ui, art, set);
        let whole = |ui: &mut Ui, (id, uv, t): (ImageId, Rect, f32)| ui.painter().image(art, 0., id, uv, WHITE.fade(t));
        let new = image(self, ui, &now);
        if x >= 1. {
            if let Some(n) = new {
                whole(ui, n)
            }
        } else {
            ui.ctx.request_repaint();
            if let Some(o) = old.and_then(|o| image(self, ui, &o)) {
                whole(ui, o)
            }
            let go = look::smooth(x);
            let half = SLOPE * art.height() * 0.5;
            let back = self.v.bar_sign < 0.;
            let mid = lerp(art.left() - half, art.right() + half, if back { 1. - go } else { go });
            let edge = |y: f32| mid - (y - art.center().y) * SLOPE;
            if let Some((id, uv, t)) = new {
                // In strips, whose steps the line of light covers.
                const STRIPS: usize = 48;
                let tall = art.height() / STRIPS as f32;
                let mut p = ui.painter();
                for n in 0..STRIPS {
                    let top = art.top() + n as f32 * tall;
                    let e = edge(top + tall * 0.5).clamp(art.left(), art.right());
                    let (from, to) = if back { (e, art.right()) } else { (art.left(), e) };
                    if to - from > 0.5 {
                        let part = |v: f32| uv.left() + uv.width() * (v - art.left()) / art.width();
                        let v = |y: f32| uv.top() + uv.height() * (y - art.top()) / art.height();
                        p.image(Rect { min: vec2(from, top), max: vec2(to, top + tall) }, 0., id, Rect { min: vec2(part(from), v(top)), max: vec2(part(to), v(top + tall)) }, WHITE.fade(t))
                    }
                }
            }
            let mut p = ui.painter();
            let (a, b) = (vec2(edge(art.top()), art.top()), vec2(edge(art.bottom()), art.bottom()));
            for (wide, much) in [(26., 0.08), (9., 0.25), (3.2, 1.)] {
                p.line(a, b, wide, if wide < 4. { light.lerp(Color::WHITE, 0.7) } else { light }.fade(much))
            }
        }
        // It opens the big player.
        let b = Rect { min: vec2(art.left().max(0.), 46.), max: vec2(art.right() - SLOPE * art.height(), art.bottom() - art.height() * 0.2) };
        let (r, h) = hit(ui, "expand", b, tr("Expand player"));
        let at = vec2((b.left() + b.right()) * 0.5, art.center().y - 10.);
        let mut p = ui.painter();
        p.fill(Rect::from_center_size(at, Vec2::splat(58.)), Corner::Capsule, Color::black(0.5 * h));
        p.icon(at, 24., Icon::ArrowsOut, Color::WHITE.fade(h));
        drop(p);
        if r.clicked() {
            self.expand_player()
        } else if r.secondary_clicked {
            self.song_menu(ui.ctx)
        }
    }
    /// The line of light, and the places beside it. The light goes along it to the chosen one.
    fn blade_places(&mut self, ctx: &mut Context, cut: Cut, light: Color, shown: f32) {
        const STEP: f32 = 52.;
        let come = self.themes_place(ctx);
        let all = self.bodies();
        let here = self.body_here(&all);
        let share = |p: &plans::Place| if p.2 == Route::Themes { come } else { 1. };
        let count: f32 = all.iter().map(share).sum();
        let first = ctx.screen.center().y - count * STEP * 0.5;
        let mut gone = 0.;
        let spots: Vec<f32> = all.iter().map(|p| {
            gone += share(p);
            first + (gone - 0.5 * share(p)) * STEP
        }).collect();
        let kick = self.v.beat.meter.kick();
        let a = Rect { min: vec2(cut.bottom - 30., ctx.screen.top()), max: vec2(cut.top + PLACES + 10., ctx.screen.bottom()) };
        region(ctx, "blade-places", a, |ui| {
            ui.opacity = shown;
            let (at, seen) = self.light_at(ui, here, Tuning::new(0.46, 1.));
            let i = (at.max(0.) as usize).min(spots.len() - 1);
            let lit = lerp(spots[i], spots[(i + 1).min(spots.len() - 1)], (at - i as f32).clamp(0., 1.));
            let mid = ui.ctx.screen.center().y;
            let mut p = ui.painter();
            cut.draw(&mut p, light, lerp(mid, lit, seen), 0.9 * kick);
            // A short bright piece where the chosen place is.
            let white = light.lerp(Color::WHITE, 0.8);
            let piece = |u: f32| vec2(cut.x(lit + u), lit + u);
            for (wide, much) in [(11., 0.22), (3.2, 1.)] {
                let c = if wide > 4. { light } else { white }.fade(much * seen);
                p.path(&[-26., -9., 9., 26.].map(|u: f32| Knot { at: piece(u), width: if u.abs() > 10. { wide * 0.4 } else { wide }, color: c.fade(if u.abs() > 10. { 0. } else { 1. }) }))
            }
            drop(p);
            let mut chosen = None;
            for (place, y) in all.iter().zip(&spots) {
                let c = vec2(cut.x(*y) + 32., *y);
                let b = Rect::from_center_size(c, vec2(46., 46.));
                let opacity = ui.opacity;
                ui.opacity *= smoothstep(0.4, 1., share(place));
                let label = tr(place.1);
                let (r, h) = hit(ui, place.1, b, label);
                self.v.marks.place(&place.2, b, share(place));
                let near = seen * (1. - smoothstep(4., 44., (y - lit).abs()));
                self.body(ui, &r, h, c, place, near, text_color());
                if r.hovered {
                    tooltip(ui.ctx, r.id, b, label)
                }
                ui.opacity = opacity;
                if r.clicked() && share(place) > 0.5 {
                    chosen = Some(place.2.clone())
                }
            }
            if let Some(route) = chosen {
                self.visit(route)
            }
        })
    }

    // ----- the Home page -----

    /// How far a line at `y` may begin to the left of the page, since the cut leaves room there.
    fn aside(&self, y: f32) -> f32 {
        self.v.cut.map_or(0., |c| (c.x(y) - c.top).clamp(c.bottom - c.top, 0.))
    }
    /// The shortcuts as large names one below the other, with the cover of one of them beside them.
    pub fn ranks(&mut self, ui: &mut Ui, h: &HomeData) {
        let Some(first) = h.sections.first() else { return };
        let w = ui.available_width();
        let cards = &first.cards[..first.cards.len().min(7)];
        let line = lerp(48., 58., ((w - 700.) / 600.).clamp(0., 1.));
        let a = row(ui, cards.len() as f32 * line + 12.);
        let id = ui.make_id("ranks");
        let playing = cards.iter().position(|c| self.audio.is_context_active(&c.uri));
        let mut looked: usize = ui.ctx.try_get(id).unwrap_or(playing.unwrap_or(0)).min(cards.len().saturating_sub(1));
        let z = (a.height() - 26.).min(w * 0.34);
        let size = lerp(25., 33., ((w - 700.) / 600.).clamp(0., 1.));
        for (n, c) in cards.iter().enumerate() {
            let y = a.top() + 6. + n as f32 * line;
            let left = a.left() + self.aside(y + line * 0.5);
            let b = Rect { min: vec2(left, y), max: vec2(a.right() - z - 40., y + line) };
            let there = self.arrived(ui, b);
            // The cover beside the names flies to the page, wherever it is.
            let art = rect(a.right() - z, a.center().y - z * 0.5, z, z);
            self.card(ui, ("rank", n, &c.uri), b, c, self.card_target(c), (art, c.round), |d, ui, r, over| {
                if r.hovered {
                    looked = n
                }
                let on = d.audio.is_context_active(&c.uri);
                let seen = ui.ctx.animate_bool(r.id.with("seen"), looked == n, Tuning::new(0.3, 1.)).clamp(0., 1.);
                let opacity = ui.opacity;
                ui.opacity *= there;
                let x = b.left() - 26. * (1. - there) + 16. * seen;
                let light = c.color.or_else(|| d.art.color(&c.art)).map_or(accent_color(), |c| meter::bright(Color::hex(c)));
                // The mark has the angle of the cut.
                let (mid, half) = (vec2(x - 13., b.center().y), size * 0.42 * seen);
                if seen > 0.01 {
                    p_line(ui, mid, half, light.lerp(Color::WHITE, 0.3).fade(seen))
                }
                let title = item_title(&c.uri, &c.title);
                let room = b.right() - x - 60.;
                let words = ui.ctx.measure(title, size, Weight::Bold).x.min(room);
                let color = muted_color().lerp(if on { accent_color() } else { WHITE }, seen.max(0.6 * over).max(if on { 0.85 } else { 0. }));
                text(ui, rect(x, b.top(), room, b.height()), title, size, Weight::Bold, color);
                let shown = over.max(d.plays(c));
                let played = d.card_play(ui, r.id, Rect::from_center_size(vec2(x + words + 30., b.center().y + 1.), Vec2::splat(36.)), c, shown);
                ui.opacity = opacity;
                played
            })
        }
        ui.ctx.set(id, looked);
        if let Some(c) = cards.get(looked) {
            self.beside(ui, rect(a.right() - z, a.center().y - z * 0.5, z, z), c)
        }
        for s in &h.sections[1..] {
            self.stairs(ui, &s.title, &s.cards)
        }
        ui.space(12.)
    }
    /// The cover of the name that is looked at. The next one fades in over it.
    fn beside(&mut self, ui: &mut Ui, b: Rect, c: &Card) {
        let there = self.arrived(ui, b);
        let id = ui.make_id("beside");
        let (now, before, since): (String, Option<Card>, f64) = ui.ctx.try_get(id).unwrap_or((String::new(), None, 0.));
        let mut state = (now, before, since);
        let cards: Option<Card> = ui.ctx.try_get(id.with("card"));
        if state.0 != c.uri {
            state = (c.uri.clone(), cards.filter(|_| !self.extra.reduce), ui.ctx.time);
            ui.ctx.set(id.with("card"), c.clone())
        }
        let t = stage::phase(ui.ctx.time, state.2, 0.32);
        let opacity = ui.opacity;
        ui.opacity *= there;
        if t < 1. {
            ui.ctx.request_repaint();
            if let Some(o) = &state.1 {
                self.cover(ui, b, &o.art, o.round, pages::fallback(o))
            }
        }
        ui.opacity = opacity * there * t;
        self.cover(ui, b.shrink(b.width() * 0.02 * (1. - t)), &c.art, c.round, pages::fallback(c));
        ui.opacity = opacity;
        ui.ctx.set(id, state)
    }
    /// A section whose covers go down in steps from the cut.
    fn stairs(&mut self, ui: &mut Ui, title: &str, cards: &[Card]) {
        if cards.is_empty() {
            return;
        }
        const DOWN: f32 = 11.;
        ui.space(30.);
        let head = row(ui, 44.);
        let w = ui.available_width();
        let gap = 26.;
        let count = ((w + gap) / (166. + gap)).floor().max(3.);
        let z = (w - gap * (count - 1.)) / count;
        // The cut gives room for more on the left the further down they are.
        let a = row(ui, z + 48. + DOWN * (count - 1.));
        if !head.union(a).expand2(vec2(160., 40.)).intersects(&ui.clip) {
            return;
        }
        let name = tr(title);
        let words = ui.ctx.measure(name, 22., Weight::Bold).x;
        let t = rect(head.left() + self.aside(head.center().y), head.top(), words + 12., 34.);
        let (r, over) = hit(ui, ("steps", title), t, name);
        mark_heading(ui, t, name);
        text(ui, t, name, 22., Weight::Bold, WHITE);
        ui.painter().icon(vec2(t.right() + 6. + 3. * over, t.center().y + 1.), 13., Icon::ChevronRight, MUTED.fade(over));
        let shift = self.aside(a.top() + z * 0.5);
        // They spread over what the cut leaves, and the last one ends with the page.
        let step = (a.width() - shift - z) / (count - 1.).max(1.);
        for (n, c) in cards.iter().take(count as usize).enumerate() {
            let b = rect(a.left() + shift + n as f32 * step, a.top() + n as f32 * DOWN, z, z + 46.);
            self.tile(ui, ("step-card", title, n), b, c, self.card_target(c))
        }
        if r.clicked() {
            self.open_cards_page(ui.ctx, title, None, cards, None, None)
        }
    }
}
/// A short mark with the angle of the cut.
fn p_line(ui: &mut Ui, mid: Vec2, half: f32, color: Color) {
    let by = vec2(SLOPE * half, -half);
    ui.painter().path(&[mid - by, mid + by].map(|at| Knot { at, width: 3., color }))
}
