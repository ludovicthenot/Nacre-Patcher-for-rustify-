//! An eclipse for the song: the cover is a dark disc in front of the sun, whose edge burns in the color
//! of the song (see `weather`), hottest at a place that goes around once in every song. It lies between the controls at the bottom. On the
//! Home page it rises to the middle, where the shortcuts stand around it, and it sets again when the
//! page scrolls or another one opens. The places are on an arc at the top.
use super::*;
use css::Layout;
use pages::fallback;
use rust_glass::{geometry::{lerp, smoothstep}, paint::Painter};
use std::f32::consts::{PI, TAU};

/// What the page leaves for the controls at the bottom.
pub const BELT: f32 = 112.;
/// Radius of the disc between them.
const SET: f32 = 34.;
/// How far the places stand from each other, and their arc from the top of the window.
const STEP: f32 = 56.;
const TOP: f32 = 33.;
/// The part of the disc that the cover takes. The rest is the dark edge of the moon.
const FACE: f32 = 0.86;
/// How long the shadow needs over the disc when the song changes.
const PASSES: f64 = 0.72;

/// Radius of the disc on a Home page in a window `h` high.
fn risen(h: f32) -> f32 {
    (h * 0.125).clamp(80., 150.)
}
/// Where the song is on the edge, `part` of the way around: it burns hottest there.
pub fn bead(p: &mut Painter, mid: Vec2, r: f32, part: f32, light: Color, strong: f32) {
    let a = part * TAU - PI * 0.5;
    let white = light.lerp(Color::WHITE, 0.8);
    let (reach, wide) = (0.46, (r * 0.026).clamp(1.5, 3.4));
    p.arc(mid, r, wide, a - reach, reach, white.fade(0.), white);
    p.arc(mid, r, wide, a, reach * 0.5, white, white.fade(0.));
    let at = mid + vec2(a.cos(), a.sin()) * r;
    let size = (r * 0.055).clamp(3.4, 7.) * (1. + 0.3 * strong);
    let dot = Rect::from_center_size(at, Vec2::splat(size));
    p.shadow(dot.expand(size * 0.8), Corner::Capsule, size * 3.2, light.lerp(Color::WHITE, 0.4).fade(0.8 + 0.2 * strong));
    p.fill(dot, Corner::Capsule, Color::WHITE)
}

impl Desk {
    /// The room to the left of the arc with the places, how wide half of the arc is, and its middle.
    pub fn arc(&self, page: Rect) -> (f32, f32, f32) {
        // Beside it stand the arrows with a short field, and the listener.
        let (from, to) = (page.left() + 262., page.right() - 106.);
        let half = (STEP * 4.).min((to - from) * 0.5).max(120.);
        let mid = page.center().x.clamp((from + half).min(to - half), (to - half).max(from + half));
        ((mid - half - 22. - page.left()).min(430.), half, mid)
    }
    pub fn eclipse(&mut self, ctx: &mut Context, page: Rect, shown: f32) {
        if shown < 0.001 {
            return;
        }
        let light = self.song_light(ctx);
        let s = ctx.screen;
        let r = risen(s.height());
        // It stays up as long as its place is well in sight.
        let place = self.v.rise.filter(|b| b.center().y - r * 1.25 > page.top() + 78.);
        let id = Id::new("eclipse");
        let up = ctx.animate_bool(id.with("up"), place.is_some(), Tuning::new(0.62, 1.)).clamp(0., 1.);
        let slot = self.v.rise.map(|b| b.center()).or_else(|| ctx.try_get(id.with("slot"))).unwrap_or(vec2(page.center().x, s.height() * 0.3));
        ctx.set(id.with("slot"), slot);
        let low = vec2(s.center().x, s.bottom() - BELT * 0.5 - 2. + 90. * (1. - shown));
        let mid = low.lerp(slot, up);
        let r = lerp(SET, r, up);
        self.arc_of_places(ctx, page, up, slot, light, shown);
        self.belt(ctx, low.y, up, shown);
        region(ctx, "eclipse", Rect::from_center_size(mid, Vec2::splat(5. * r)), |ui| {
            ui.opacity = shown;
            self.moon(ui, mid, r, light)
        })
    }
    /// The disc itself with everything that shines around it.
    fn moon(&mut self, ui: &mut Ui, mid: Vec2, r: f32, light: Color) {
        let circle = |r: f32| Rect::from_center_size(mid, Vec2::splat(2. * r));
        let song = self.audio.now_playing.clone();
        let ground = css::active().bg_top.unwrap_or(Color::BLACK).lerp(Color::BLACK, 0.5);
        let old = self.v.bar_cover_old.clone().filter(|_| !self.extra.reduce);
        let gone = ((ui.ctx.time - self.v.bar_cover_since) / PASSES).clamp(0., 1.) as f32;
        let passes = old.is_some() && gone < 1.;
        // The moment it is dark everywhere is the one with the most light around it.
        let dark = if passes { 1. - (2. * gone - 1.).abs() } else { 0. };
        let meter = &self.v.beat.meter;
        let (live, kick) = (meter.live.max(dark), meter.kick().max(dark * 0.9));
        self.fire(ui, mid, r, light, kick, live);
        ui.painter().fill(circle(r), Corner::Capsule, ground);
        let face = circle(r * FACE);
        if passes {
            ui.ctx.request_repaint();
            self.v.bar_cover = face;
            // The next cover comes out from behind the shadow that took the last one.
            let way = look::smooth(gone);
            let art = if gone < 0.5 { old.unwrap_or_default() } else { song.as_ref().map(|t| t.art.clone()).unwrap_or_default() };
            self.art.disc = 1.;
            self.cover(ui, face, &art, false, Icon::Music);
            self.art.disc = 0.;
            let side = if self.v.bar_sign < 0. { -1. } else { 1. };
            let shade = circle(r * 0.98).translate(vec2(side * lerp(2.05, -2.05, way) * r, 0.));
            let mut p = ui.painter();
            let inside = p.add_mask(face.expand(0.6), Corner::Capsule, false, Default::default());
            p.with_mask(inside, |p| p.fill(shade, Corner::Capsule, ground))
        } else {
            self.bar_art(ui, face)
        }
        if song.as_ref().is_some_and(|t| t.narration.is_none()) {
            let pos = playback::displayed_progress(self.audio.position_ms, self.audio.duration_ms.max(1), self.v.seek, false);
            // In steps of half a pixel, so that it rests between them.
            let step = 0.5 / ui.ctx.pixels_per_point / (r * TAU);
            bead(&mut ui.painter(), mid, r, (pos / step).round() * step, light, 0.)
        }
        // The cover gets lost in the dark of the moon.
        let soft = r * 0.10;
        let mut p = ui.painter();
        for n in 0..6 {
            let u = n as f32 / 6.;
            p.stroke(circle(r * FACE + 0.8 - soft * u), Corner::Capsule, soft / 5., ground.fade(0.9 * (1. - u) * (1. - u)))
        }
        drop(p);
        let (hit, h) = hit(ui, "expand", face, tr("Expand player"));
        let mut p = ui.painter();
        p.fill(face, Corner::Capsule, Color::black(0.46 * h));
        p.icon(mid, (r * 0.3).clamp(18., 32.), Icon::ArrowsOut, Color::WHITE.fade(h));
        drop(p);
        if hit.clicked() {
            self.expand_player()
        } else if hit.secondary_clicked {
            self.song_menu(ui.ctx)
        }
    }
    /// What is to the left and to the right of the disc at the bottom. Both sides close up when it rises.
    fn belt(&mut self, ctx: &mut Context, y: f32, up: f32, shown: f32) {
        let s = ctx.screen;
        let speaking = self.audio.now_playing.as_ref().is_some_and(|t| t.narration.is_some());
        if speaking {
            self.v.seek = None
        }
        let tempo = self.current_tempo();
        let a = Rect { min: vec2(s.left() + 26., y - 42.), max: vec2(s.right() - 26., y + 42.) };
        region(ctx, "belt", a, |ui| {
            ui.opacity = shown;
            let k = (a.width() / 1500.).clamp(0.78, 0.94);
            let apart = lerp(SET + 38., 14., look::smooth(up));
            let half = 126. * k;
            let mid = a.center().x - apart - half;
            self.track_line_tempo(ui, rect(a.left(), y - 24., mid - half - 18. - a.left(), 48.), 15., tempo.as_ref());
            self.transport(ui, vec2(mid, y), k);
            let from = a.center().x + apart;
            let room = a.right() - from;
            // The line of the song gets what the buttons leave, and always more than half.
            let bar = (room * 0.6).max(room - 330.);
            let line = rect(from, y - 16., bar, 32.);
            if !speaking {
                self.progress(ui, line)
            }
            self.v.marks.bar = Some(line);
            self.tools(ui, vec2(a.right() + 6., y), room - bar - 8.)
        })
    }
    /// The places on their arc. A light runs along the line below them to the chosen one. While the
    /// disc is up the arc bends around it.
    fn arc_of_places(&mut self, ctx: &mut Context, page: Rect, up: f32, sun: Vec2, light: Color, shown: f32) {
        let come = self.themes_place(ctx);
        let all = self.bodies();
        let here = self.body_here(&all);
        let (_, half, x) = self.arc(page);
        let share = |p: &plans::Place| if p.2 == Route::Themes { come } else { 1. };
        let count: f32 = all.iter().map(share).sum();
        let step = 2. * half / count.max(1.);
        // In a narrow window it would run into the words of the page.
        let around = if page.width() > 1300. { (sun.y - TOP).clamp(230., 460.) } else { 520. };
        let far = 1. / lerp(1. / 760., 1. / around, up);
        let y = TOP - 24. * (1. - shown);
        let on = |dx: f32, r: f32| vec2(x, y + far) + vec2((dx / far).sin(), -(dx / far).cos()) * r;
        let mut gone = 0.;
        let spots: Vec<f32> = all.iter().map(|p| {
            gone += share(p);
            (gone - 0.5 * share(p) - count * 0.5) * step
        }).collect();
        let a = Rect { min: vec2(x - half - 30., 0.), max: vec2(x + half + 30., y + 170.) };
        region(ctx, "arc", a, |ui| {
            ui.opacity = shown;
            let (at, seen) = self.light_at(ui, here, Tuning::new(0.46, 1.));
            let between = |n: f32| {
                let i = (n.max(0.) as usize).min(spots.len() - 1);
                lerp(spots[i], spots[(i + 1).min(spots.len() - 1)], (n - i as f32).clamp(0., 1.))
            };
            let lit = between(at);
            let (line, mid) = (far - 25., vec2(x, y + far));
            let turn = |dx: f32| dx / far - PI * 0.5;
            let mut p = ui.painter();
            let end = half + 6.;
            p.arc(mid, line, 1., turn(-end), turn(0.) - turn(-end), Color::white(0.02), Color::white(0.17));
            p.arc(mid, line, 1., turn(0.), turn(end) - turn(0.), Color::white(0.17), Color::white(0.02));
            let white = light.lerp(Color::WHITE, 0.6).fade(seen);
            p.arc(mid, line, 2.2, turn(lit - 34.), turn(34.) - turn(0.), white.fade(0.), white);
            p.arc(mid, line, 2.2, turn(lit), turn(34.) - turn(0.), white, white.fade(0.));
            let dot = Rect::from_center_size(on(lit, line), Vec2::splat(6.));
            p.shadow(dot.expand(4.), Corner::Capsule, 14., light.fade(0.8 * seen));
            p.fill(dot, Corner::Capsule, Color::WHITE.fade(seen));
            drop(p);
            let mut chosen = None;
            for (place, dx) in all.iter().zip(&spots) {
                let c = on(*dx, far);
                let b = Rect::from_center_size(c, vec2(step.min(48.), 40.));
                let opacity = ui.opacity;
                ui.opacity *= smoothstep(0.4, 1., share(place));
                let label = tr(place.1);
                let (r, h) = hit(ui, place.1, b, label);
                self.v.marks.place(&place.2, b, share(place));
                let near = seen * (1. - smoothstep(6., 40., (dx - lit).abs()));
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

    /// The shortcuts on both sides of the disc, and below it sections that are even around the middle.
    pub fn wings(&mut self, ui: &mut Ui, h: &HomeData) {
        let Some(first) = h.sections.first() else { return };
        let r = risen(ui.ctx.screen.height());
        let w = ui.available_width();
        let a = row(ui, 2. * r + r * 0.86);
        if !self.v.rendering_old && self.plan(ui.ctx) == Some(Layout::Eclipse) {
            self.v.rise = Some(a)
        }
        let lines = first.cards.len().min(8).div_ceil(2);
        let line = (a.height() / lines.max(1) as f32).min(62.);
        // They keep to a circle around the light.
        let around = r * 1.52 + 26.;
        for (n, c) in first.cards.iter().take(8).enumerate() {
            let y = a.center().y + (((n / 2) as f32 + 0.5) - lines as f32 * 0.5) * line;
            let dy = y - a.center().y;
            let inner = (around * around - dy * dy).max(0.).sqrt();
            let wide = (w * 0.5 - inner).min(360.);
            let left = n % 2 == 0;
            let b = rect(if left { a.center().x - inner - wide } else { a.center().x + inner }, y - line * 0.5, wide, line);
            self.wing(ui, n, b, c, left)
        }
        ui.space(10.);
        for s in &h.sections[1..] {
            self.even(ui, &s.title, &s.cards)
        }
        ui.space(12.)
    }
    /// One shortcut. On the left its cover is at the right end, next to the disc.
    fn wing(&mut self, ui: &mut Ui, n: usize, b: Rect, c: &Card, left: bool) {
        let z = (b.height() - 10.).min(46.);
        let x = if left { b.width() - z - 6. } else { 6. };
        let art = sub(b, x, (b.height() - z) * 0.5, z, z);
        self.card(ui, ("wing", n, &c.uri), b, c, self.card_target(c), (art, c.round), |d, ui, r, h| {
            let on = d.audio.is_context_active(&c.uri);
            let down = press(ui, r);
            let title = item_title(&c.uri, &c.title);
            let room = b.width() - z - 30.;
            let words = ui.ctx.measure(title, 15., Weight::Semibold).x.min(room);
            let out = 3. * h;
            let t = if left { rect(art.left() - 14. - out - words, b.top(), words + 1., b.height()) } else { rect(art.right() + 14. + out, b.top(), words + 1., b.height()) };
            // Its ground is only as long as its words.
            ui.painter().fill(art.expand(5.).union(t.expand2(vec2(12., 0.)).intersect(art.expand(5.).union(b))).shrink(down), 16., Color::white(0.075 * h));
            d.cover(ui, art.shrink(down), &c.art, c.round, fallback(c));
            text(ui, t, title, 15., Weight::Semibold, if on { accent_color() } else { WHITE });
            let shown = h.max(d.plays(c));
            ui.painter().fill(art, if c.round { Corner::Capsule } else { Corner::Radius(cover_radius(z)) }, Color::black(0.45 * shown));
            d.card_play(ui, r.id, art.shrink(z * 0.14), c, shown)
        })
    }
    /// A section around the middle of the page: the first card is the largest, and the next ones
    /// stand to its right and to its left, smaller and smaller.
    fn even(&mut self, ui: &mut Ui, title: &str, cards: &[Card]) {
        if cards.is_empty() {
            return;
        }
        let w = ui.available_width();
        const LESS: f32 = 0.87;
        const APART: f32 = 24.;
        let large = (w * 0.132).clamp(150., 226.);
        // How many there are on each side, and how much room is left then.
        let (mut sides, mut long) = (0, large);
        while 2 * (sides + 1) < cards.len() {
            let more = 2. * (large * LESS.powi(sides as i32 + 1) + APART);
            if long + more > w || large * LESS.powi(sides as i32 + 1) < 92. {
                break;
            }
            (sides, long) = (sides + 1, long + more)
        }
        ui.space(26.);
        let head = row(ui, 50.);
        let a = row(ui, large + 52.);
        if !head.union(a).expand(40.).intersects(&ui.clip) {
            return;
        }
        let there = self.arrived(ui, head);
        let words = ui.ctx.measure(tr(title), 21., Weight::Bold).x;
        let t = Rect::from_center_size(head.center() - vec2(0., 6.), vec2(words + 12., 34.));
        let (r, over) = hit(ui, ("even", title), t, tr(title));
        mark_heading(ui, t, tr(title));
        center(ui, t, tr(title), 21., Weight::Bold, WHITE);
        // A line on both sides, which goes out to where the last cover ends.
        let far = (long * 0.5 * lerp(0.5, 1., there)).max(words);
        let (y, from) = (t.center().y, words * 0.5 + 22. - 4. * over);
        let color = Color::white(0.20 + 0.25 * over);
        let mut p = ui.painter();
        p.gradient(rect(head.center().x + from, y, (far - from).max(0.), 1.), 0., color, color.fade(0.), vec2(1., 0.));
        p.gradient(rect(head.center().x - far, y, (far - from).max(0.), 1.), 0., color.fade(0.), color, vec2(1., 0.));
        drop(p);
        let mut x = [0f32; 2];
        for (n, c) in cards.iter().take(1 + 2 * sides).enumerate() {
            let (step, side) = (n.div_ceil(2), n % 2);
            let z = large * LESS.powi(step as i32);
            let left = if n == 0 {
                x = [large * 0.5 + APART; 2];
                -large * 0.5
            } else {
                let at = x[side];
                x[side] += z + APART;
                if side == 1 { at } else { -at - z }
            };
            let b = rect(a.center().x + left, a.top() + (large - z) * 0.5, z, z + 46.);
            self.tile(ui, ("even-card", title, n), b, c, self.card_target(c))
        }
        if r.clicked() {
            self.open_cards_page(ui.ctx, title, None, cards, None, None)
        }
    }
}
