//! A drive at dusk. A low sun with stripes stands at the end of a road of light that comes closer all
//! the time (see `weather` and `views.wgsl`), and the mountains beside it are lifted by the music. The
//! player is the deck in the dashboard: the cover is the label of a cassette, whose tape goes from one
//! reel to the other while the song plays, and the places are its preset keys. On the Home page the
//! shortcuts are billboards along the road.
use super::*;
use pages::fallback;
use rust_glass::{geometry::{lerp, smoothstep}, paint::{Painter, View}};
use weather::Kind;

/// What the page leaves for the deck.
pub const SEA: f32 = 178.;
const DECK: f32 = 148.;
const FOOT: f32 = 14.;
const PAD: f32 = 14.;
/// The widest it gets.
const WIDE: f32 = 1220.;

const PINK: Color = Color { r: 1., g: 0.31, b: 0.62, a: 1. };
const ICE: Color = Color { r: 0.42, g: 0.87, b: 1., a: 1. };
const NIGHT: Color = Color { r: 0.043, g: 0.024, b: 0.082, a: 1. };

/// How high the horizon is in a window `h` high.
fn sea(h: f32) -> f32 {
    (h * 0.5).round()
}
/// A line that gets lost at both of its ends.
fn shore(p: &mut Painter, from: f32, to: f32, y: f32, color: Color) {
    let end = ((to - from) * 0.16).min(180.);
    p.gradient(rect(from, y, end, 1.5), 0., color.fade(0.), color, vec2(1., 0.));
    p.fill(rect(from + end, y, to - from - 2. * end, 1.5), 0., color);
    p.gradient(rect(to - end, y, end, 1.5), 0., color, color.fade(0.), vec2(1., 0.))
}
/// A reel with `tape` around it, from 0 to 1, turned by `angle`.
fn reel(p: &mut Painter, at: Vec2, r: f32, tape: f32, angle: f32) {
    let circle = |r: f32| Rect::from_center_size(at, Vec2::splat(2. * r));
    p.fill(circle(r * lerp(1.12, 1.95, tape)), Corner::Capsule, Color::hex(0x2a1712));
    p.stroke(circle(r * lerp(1.12, 1.95, tape)), Corner::Capsule, 0.8, Color::hex(0x5b3a2c));
    p.fill(circle(r), Corner::Capsule, Color::hex(0xe9e2f2));
    p.fill(circle(r * 0.64), Corner::Capsule, Color::hex(0x120a20));
    for n in 0..6 {
        let a = angle + n as f32 * std::f32::consts::TAU / 6.;
        let way = vec2(a.cos(), a.sin());
        p.line(at + way * r * 0.42, at + way * r * 0.72, r * 0.19, Color::hex(0xe9e2f2))
    }
}

impl Desk {
    /// What is outside: the sun, the mountains and the road.
    pub fn dusk(&mut self, ctx: &mut Context) {
        let there = self.weather(ctx, Kind::Dusk);
        let s = ctx.screen;
        let sea = sea(s.height());
        // It steps back as soon as something else than the start of Home has to be read before it.
        let first = self.v.sunny && matches!(self.route, Route::Home(_));
        let bright = lerp(0.30, 1., ctx.animate_bool(Id::new("dusk"), first, Tuning::new(0.5, 1.)).clamp(0., 1.));
        let bright = (bright * 50.).round() / 50.;
        let x = ctx.animate(Id::new("dusk-x"), self.v.pole.x.max(1.), Tuning::new(0.5, 1.)).round();
        let meter = &self.v.beat.meter;
        let kick = (meter.kick() * 16.).round() / 16.;
        // They rise and sink in small steps, or the whole sky would be drawn with every frame.
        let bands: [f32; 12] = std::array::from_fn(|n| (meter.part(n, 12) * 14.).round() / 14.);
        let Some(w) = &mut self.v.weather else { return };
        let Some(&image) = w.pictures.first() else { return };
        // Sixty steps a second are smooth for the road, and the stripes are as slow as a cloud.
        let gone = (((w.clock * 60.).floor() / 60. * 0.62) % 1.) as f32;
        let stripes = (((w.clock * 12.).floor() / 12. * 0.11) % 1.) as f32;
        // The sky and the road take turns. Both in one frame are too much for a fast screen.
        let time = if w.alive { w.clock } else { ctx.time } * 60.;
        let turn = (time + 0.5).floor();
        if w.sky.0 != turn {
            w.sky = (turn, kick, stripes, bands)
        }
        if w.road.0 != time.floor() {
            w.road = (time.floor(), kick)
        }
        if (w.sky.1, w.road.1, w.sky.3) != (kick, kick, bands) {
            ctx.request_repaint()
        }
        let ((_, high, stripes, bands), (_, kick)) = (w.sky, w.road);
        let r = (s.height() * 0.19).min(s.width() * 0.16).round();
        let up = (r * 0.40).round();
        let mut p = ctx.background();
        let mut sky = |b: Rect, stripes: f32, kick: f32, bands: [f32; 12]| p.view(b, image, View::Dusk { sea, x, radius: r, up, stripes, kick, bright, bands }, there);
        // In pieces, so that only those are drawn again in which something moves.
        let low = (sea * 0.62).round();
        let (from, to) = ((x - r - 2.).max(s.left()), (x + r + 2.).min(s.right()));
        let top = (sea - up - r - 2.).min(low).max(s.top());
        sky(rect(s.left(), s.top(), s.width(), top - s.top()), 0., high, [0.; 12]);
        sky(rect(s.left(), top, from - s.left(), low - top), 0., high, [0.; 12]);
        sky(rect(from, top, to - from, low - top), stripes, high, [0.; 12]);
        sky(rect(to, top, s.right() - to, low - top), 0., high, [0.; 12]);
        sky(rect(s.left(), low, from - s.left(), sea - low), 0., high, bands);
        sky(rect(from, low, to - from, sea - low), stripes, high, bands);
        sky(rect(to, low, s.right() - to, sea - low), 0., high, bands);
        p.view(rect(s.left(), sea, s.width(), s.bottom() - sea), image, View::Road { sea, x, gone, kick, bright }, there)
    }
    /// The deck at the bottom.
    pub fn horizon(&mut self, ctx: &mut Context, page: Rect, shown: f32) {
        self.v.pole = vec2(page.center().x, 0.);
        if shown < 0.001 {
            return;
        }
        let s = ctx.screen;
        let wide = (s.width() - 40.).min(WIDE);
        let k = ((wide - 700.) / 420.).clamp(0., 1.);
        let a = rect(s.center().x - wide * 0.5, s.bottom() - FOOT - DECK + (SEA + 20.) * (1. - shown), wide, DECK);
        let speaking = self.audio.now_playing.as_ref().is_some_and(|t| t.narration.is_some());
        if speaking {
            self.v.seek = None
        }
        let tempo = self.current_tempo();
        region(ctx, "deck", a.expand(30.), |ui| {
            ui.opacity = shown;
            let kick = (self.v.beat.meter.kick() * 24.).round() / 24.;
            let mut p = ui.painter();
            p.shadow(a.translate(vec2(0., 6.)), 28., 14., Color::black(0.55));
            p.gradient(a, 28., Color::hex(0x2a1b46), Color::hex(0x160d29), vec2(0., 1.));
            p.stroke(a, 28., 1.2, PINK.fade(0.42 + 0.34 * kick));
            drop(p);
            let inner = a.shrink(PAD);
            // ----- the cassette -----
            let tape = rect(inner.left(), inner.top(), lerp(148., 190., k), inner.height());
            self.cassette(ui, tape);
            // ----- the buttons -----
            let half = lerp(104., 124., k);
            let right = rect(inner.right() - 2. * half, inner.top(), 2. * half, inner.height());
            let mid = vec2(right.center().x, right.top() + 32.);
            self.transport(ui, mid, half / 128.);
            self.tools(ui, vec2(right.right() + 4., right.bottom() - 18.), 2. * half + 4.);
            // ----- the display -----
            let gap = lerp(12., 18., k);
            let glass = Rect { min: vec2(tape.right() + gap, inner.top()), max: vec2(right.left() - gap, inner.bottom() - 40.) };
            let mut p = ui.painter();
            p.fill(glass, 16., NIGHT);
            p.gradient(glass, 16., Color::white(0.05), Color::white(0.), vec2(0., 1.));
            p.stroke(glass, 16., 1., Color::black(0.5));
            drop(p);
            // The volume has its place in the display, unless the window is too narrow for it.
            let loud = if glass.width() > 400. { 128. } else { 0. };
            if loud > 0. {
                let b = rect(glass.right() - 10. - loud, glass.top() + 8., loud, 34.);
                self.volume(ui, b)
            }
            self.track_line_tempo(ui, rect(glass.left() + 14., glass.top() + 5., glass.width() - 24. - loud, 42.), 14.5, tempo.as_ref());
            let line = rect(glass.left() + 8., glass.bottom() - 35., glass.width() - 16., 32.);
            if !speaking {
                self.progress(ui, line)
            }
            self.v.marks.bar = Some(line);
            self.presets(ui, rect(glass.left(), inner.bottom() - 32., glass.width(), 32.))
        })
    }
    /// The song as a cassette. The cover is on its label.
    fn cassette(&mut self, ui: &mut Ui, a: Rect) {
        let shell = Color::hex(0x3a2a5c);
        let mut p = ui.painter();
        p.gradient(a, 14., shell.lerp(Color::WHITE, 0.10), shell.lerp(Color::BLACK, 0.18), vec2(0., 1.));
        // Where the head of the player gets to the tape.
        let foot = rect(a.center().x - a.width() * 0.27, a.bottom() - 15., a.width() * 0.54, 15.);
        p.gradient(foot, Corner::Radius(5.), shell.lerp(Color::BLACK, 0.12), shell.lerp(Color::BLACK, 0.42), vec2(0., 1.));
        for x in [-0.36, -0.14, 0.14, 0.36] {
            p.fill(Rect::from_center_size(vec2(foot.center().x + foot.width() * x, foot.center().y + 1.), Vec2::splat(4.)), Corner::Capsule, Color::black(0.5))
        }
        drop(p);
        let label = Rect { min: a.min + vec2(9., 8.), max: vec2(a.right() - 9., foot.top() - 4.) };
        let clip = ui.clip;
        ui.clip = clip.intersect(label);
        self.bar_art(ui, Rect::from_center_size(label.center(), Vec2::splat(label.width())));
        ui.clip = clip;
        // ----- the window with the reels -----
        let some = self.audio.now_playing.is_some();
        let duration = self.audio.duration_ms.max(1);
        let pos = if some { playback::displayed_progress(self.audio.position_ms, duration, self.v.seek, self.v.beat.meter.live > 0.) } else { 0. };
        // The reels stand where the song is, so they also turn when it is wound.
        let turn = pos * duration as f32 / 1000. * 1.9;
        let turn = (turn * 40.).round() / 40. % std::f32::consts::TAU;
        let pane = Rect::from_center_size(label.center() + vec2(0., 5.), vec2(label.width() * 0.60, 38.));
        let (r, h) = hit(ui, "expand", a, tr("Expand player"));
        let mut p = ui.painter();
        // The picture ends with round corners, below the frame of the shell.
        p.stroke(label.expand(5.), Corner::Radius(13.), 5.5, shell.lerp(Color::WHITE, 0.02));
        p.stroke(label, Corner::Radius(8.), 1., Color::black(0.35));
        p.fill(pane, Corner::Capsule, Color::hex(0x120a20).fade(0.94));
        let inside = p.add_mask(pane.shrink(2.), Corner::Capsule, false, Default::default());
        p.with_mask(inside, |p| {
            let (r, far) = (9.5, pane.width() * 0.29);
            let part = (pos * 60.).round() / 60.;
            reel(p, pane.center() - vec2(far, 0.), r, 1. - part, turn);
            reel(p, pane.center() + vec2(far, 0.), r, part, turn + 0.4)
        });
        p.stroke(pane, Corner::Capsule, 1., Color::white(0.22));
        p.stroke(a, 14., 1., Color::white(0.14));
        p.fill(a, 14., Color::black(0.5 * h));
        p.icon(a.center() - vec2(0., 2.), 28., Icon::ArrowsOut, Color::WHITE.fade(h));
        drop(p);
        if r.clicked() {
            self.expand_player()
        } else if r.secondary_clicked {
            self.song_menu(ui.ctx)
        }
    }
    /// The places as the keys for the stations. A lamp slides below the one that is chosen.
    fn presets(&mut self, ui: &mut Ui, a: Rect) {
        let come = self.themes_place(ui.ctx);
        let all = self.bodies();
        let here = self.body_here(&all);
        let share = |p: &plans::Place| if p.2 == Route::Themes { come } else { 1. };
        let count: f32 = all.iter().map(share).sum();
        const APART: f32 = 5.;
        let step = (a.width() + APART) / count.max(1.);
        let mut x = a.left();
        let keys: Vec<Rect> = all.iter().map(|p| {
            let w = step * share(p);
            let b = rect(x, a.top(), (w - APART).max(0.), a.height());
            x += w;
            b
        }).collect();
        let (at, seen) = self.light_at(ui, here, Tuning::new(0.36, 1.));
        let mut chosen = None;
        for (n, (place, b)) in all.iter().zip(&keys).enumerate() {
            let there = smoothstep(0.4, 1., share(place));
            if there <= 0. {
                continue;
            }
            let opacity = ui.opacity;
            ui.opacity *= there;
            let label = tr(place.1);
            let (r, h) = hit(ui, place.1, *b, label);
            self.v.marks.place(&place.2, *b, share(place));
            let near = seen * (1. - (n as f32 - at).abs()).clamp(0., 1.);
            let down = press(ui, &r);
            let key = b.translate(vec2(0., down));
            let mut p = ui.painter();
            p.gradient(key, 9., Color::white(0.085 + 0.06 * h), Color::white(0.035 + 0.05 * h), vec2(0., 1.));
            p.fill(key, 9., PINK.fade(0.20 * near));
            p.stroke(key, 9., 1., Color::white(0.05 + 0.05 * h));
            drop(p);
            self.body(ui, &r, h, key.center() - vec2(0., 1.5), place, near, Color::WHITE);
            if r.hovered {
                tooltip(ui.ctx, r.id, *b, label)
            }
            ui.opacity = opacity;
            if r.clicked() && share(place) > 0.5 {
                chosen = Some(place.2.clone())
            }
        }
        let i = (at.max(0.) as usize).min(keys.len() - 1);
        let (one, two) = (keys[i], keys[(i + 1).min(keys.len() - 1)]);
        let lamp = lerp(one.center().x, two.center().x, (at - i as f32).clamp(0., 1.));
        let lamp = Rect::from_center_size(vec2(lamp, a.bottom() - 3.5), vec2(18., 2.5));
        let mut p = ui.painter();
        p.shadow(lamp, Corner::Capsule, 6., PINK.fade(0.9 * seen));
        p.fill(lamp, Corner::Capsule, PINK.lerp(Color::WHITE, 0.45).fade(seen));
        drop(p);
        if let Some(route) = chosen {
            self.visit(route)
        }
    }

    // ----- the Home page -----

    /// The shortcuts as billboards on both sides of the road, and every other section on a line of
    /// light.
    pub fn shores(&mut self, ui: &mut Ui, h: &HomeData) {
        let Some(first) = h.sections.first() else { return };
        let w = ui.available_width();
        let tall = ui.ctx.screen.height();
        let sea = sea(tall);
        let a = row(ui, (sea - 74.).clamp(270., 470.));
        if !self.v.rendering_old {
            self.v.sunny = a.bottom() > ui.clip.top() + a.height() * 0.62
        }
        // The nearest are the largest, and all of them stand on lines that meet where the sun is.
        let count = (first.cards.len() / 2).min(if w < 900. { 3 } else { 4 });
        if count > 0 {
            const LESS: f32 = 0.80;
            const NARROW: f32 = 0.86;
            let road = (tall * 0.19).min(w * 0.17) + 6.;
            let gap = (w * 0.017).clamp(12., 28.);
            let sum: f32 = (0..count).map(|n| LESS.powi(n as i32)).sum();
            let large = ((w * 0.5 - road - gap * (count as f32 - 1.)) / (sum * NARROW)).min(a.height() * 0.60).max(70.);
            for side in [-1., 1.] {
                let mut x = 0.;
                for n in 0..count {
                    let z = large * LESS.powi(n as i32);
                    let slot = z * NARROW;
                    // Every row has two of them, the first one on the left.
                    let c = &first.cards[2 * n + usize::from(side > 0.)];
                    let mid = if side < 0. { a.left() + x + slot * 0.5 } else { a.right() - x - slot * 0.5 };
                    let ground = lerp(a.bottom() - 46., a.bottom() - 118., (1. - LESS.powi(n as i32)) / 0.49);
                    self.billboard(ui, (n, side > 0.), Rect::from_center_size(vec2(mid, ground - z * 0.5), Vec2::splat(z)), slot, c, side);
                    x += slot + gap
                }
            }
        }
        for s in &h.sections[1..] {
            if s.cards.is_empty() {
                continue;
            }
            ui.space(22.);
            let gap = 26.;
            let count = ((w + gap) / (168. + gap)).floor().max(3.);
            let z = (w - gap * (count - 1.)) / count;
            let head = row(ui, 46.);
            let a = row(ui, z + 92.);
            if !head.union(a).expand(40.).intersects(&ui.clip) {
                continue;
            }
            let title = tr(&s.title);
            let words = ui.ctx.measure(title, 21., Weight::Bold).x;
            let t = rect(head.left(), head.top(), words + 12., 34.);
            let (r, over) = hit(ui, ("shore", &s.title), t, title);
            mark_heading(ui, t, title);
            text(ui, t, title, 21., Weight::Bold, WHITE);
            ui.painter().icon(vec2(t.right() + 6. + 3. * over, t.center().y + 1.), 13., Icon::ChevronRight, MUTED.fade(over));
            self.coast(ui, a, a.top() + z);
            for (n, c) in s.cards.iter().take(count as usize).enumerate() {
                let b = rect(a.left() + n as f32 * (z + gap), a.top(), z, z);
                self.standing(ui, ("shore-card", &s.title, n), b, z, c, true)
            }
            if r.clicked() {
                self.open_cards_page(ui.ctx, &s.title, None, &s.cards, None, None)
            }
        }
        ui.space(12.)
    }
    /// The line below the covers, which comes in from the left with its section.
    fn coast(&mut self, ui: &mut Ui, a: Rect, y: f32) {
        let there = self.arrived(ui, a);
        shore(&mut ui.painter(), a.left() - 40., lerp(a.left() + a.width() * 0.3, a.right() + 40., there), y, PINK.fade(0.75))
    }
    /// A cover beside the road, turned towards it. It faces the listener under the pointer.
    fn billboard(&mut self, ui: &mut Ui, key: (usize, bool), art: Rect, slot: f32, c: &Card, side: f32) {
        let there = self.arrived(ui, art);
        let b = Rect { min: vec2(art.center().x - slot * 0.5, art.top()), max: vec2(art.center().x + slot * 0.5, art.bottom() + 44.) };
        self.card(ui, ("billboard", key, &c.uri), b, c, self.card_target(c), (art, c.round), |d, ui, r, h| {
            let down = press(ui, r);
            let on = d.audio.is_context_active(&c.uri);
            let light = if key.1 { ICE } else { PINK };
            let shown = h.max(if on { 0.8 } else { 0. });
            // Its light on the ground.
            let mut p = ui.painter();
            let pool = Rect::from_center_size(vec2(art.center().x, art.bottom() + 7.), vec2(slot * 0.78, 3.));
            p.shadow(pool, Corner::Capsule, 11., light.fade(0.55 + 0.4 * shown));
            p.fill(pool, Corner::Capsule, light.lerp(Color::WHITE, 0.35 + 0.3 * shown).fade(0.8));
            drop(p);
            // They come up from the road one after the other.
            let lift = if d.extra.reduce { 0. } else { 5. * h * (1. - down) - 26. * (1. - there) };
            let turn = lerp(0.62, 0.10, look::smooth(h.clamp(0., 1.)));
            let at = art.scale_from_center(0.90, 0.90).translate(vec2(-side * 0.035 * art.width(), -lift)).shrink(down * 2.);
            let turn = vec2(0., -side * turn);
            let bare = d.v.weather.as_ref().and_then(|w| w.pictures.get(1).copied()).filter(|_| c.art.sources.is_empty());
            if let Some(ground) = bare {
                let mut p = ui.painter();
                p.image_tilted(at, cover_radius(at.width()), ground, rect(0., 0., 1., 1.), Color::WHITE, turn);
                p.icon(at.center(), at.width() * 0.40, fallback(c), Color::WHITE)
            } else {
                d.art.tilt = Some(turn);
                d.cover(ui, at, &c.art, c.round, fallback(c));
                d.art.tilt = None
            }
            let t = rect(b.left(), art.bottom() + 16., b.width(), 21.);
            let title = item_title(&c.uri, &c.title);
            let size = if art.width() < 110. { 13. } else { 14.5 };
            let words = ui.ctx.measure(title, size, Weight::Semibold).x;
            let ink = if on { accent_color() } else { WHITE };
            if words <= t.width() {
                center(ui, t, title, size, Weight::Semibold, ink)
            } else {
                text(ui, t, title, size, Weight::Semibold, ink)
            }
            let z = (art.width() * 0.26).clamp(30., 48.);
            let play = h.max(d.plays(c));
            d.card_play(ui, r.id, Rect::from_center_size(at.center() + vec2(0., 8. * (1. - play)), Vec2::splat(z)), c, play)
        })
    }
    /// A cover on its line, and below it in the light of the ground. The name takes `room`.
    fn standing(&mut self, ui: &mut Ui, key: impl std::hash::Hash, art: Rect, room: f32, c: &Card, more: bool) {
        let there = self.arrived(ui, art);
        let deep = 34.;
        let b = Rect { min: art.min, max: vec2(art.left() + art.width().max(room), art.bottom() + deep + if more { 48. } else { 30. }) };
        self.card(ui, key, b, c, self.card_target(c), (art, c.round), |d, ui, r, h| {
            let down = press(ui, r);
            // It rises out of the ground, and leaves the line a little under the pointer.
            let lift = if d.extra.reduce { 0. } else { 5. * h * (1. - down) - 12. * (1. - there) };
            let on = d.audio.is_context_active(&c.uri);
            let at = art.translate(vec2(0., -lift));
            let light = c.color.or_else(|| d.art.color(&c.art)).map_or(Color::white(0.4), |c| look::wearable(Color::hex(c)));
            let shown = h.max(if on { 0.8 } else { 0. });
            if shown > 0.001 {
                // Its own light on the line.
                let glow = light.lerp(Color::WHITE, 0.35).fade(shown);
                let mut p = ui.painter();
                p.shadow(rect(art.left() + 6., art.bottom() - 1., art.width() - 12., 3.), Corner::Capsule, 14., light.fade(0.7 * shown));
                p.gradient(rect(art.left() - 10., art.bottom() - 0.5, art.width() * 0.5 + 10., 2.), 0., glow.fade(0.), glow, vec2(1., 0.));
                p.gradient(rect(art.center().x, art.bottom() - 0.5, art.width() * 0.5 + 10., 2.), 0., glow, glow.fade(0.), vec2(1., 0.));
            }
            let opacity = ui.opacity;
            ui.opacity *= there;
            d.mirrored(ui, at.translate(vec2(0., 2. * lift.max(0.))), &c.art, c.round, 0.30 + 0.12 * h, deep + 6.);
            d.cover(ui, at.shrink(down * 2.), &c.art, c.round, fallback(c));
            let t = rect(art.left() + 1., art.bottom() + deep + 2., room - 2., 21.);
            text(ui, t, item_title(&c.uri, &c.title), 14.5, Weight::Semibold, if on { accent_color() } else { WHITE });
            if more {
                text(ui, t.translate(vec2(0., 20.)), &i18n::subtitle(&strip_html(&c.subtitle)), 13., Weight::Regular, MUTED)
            }
            let z = (art.width() * 0.26).clamp(34., 48.);
            let play = h.max(d.plays(c));
            let edge = (art.width() * 0.055).min(10.);
            let played = d.card_play(ui, r.id, sub(at, art.width() - z - edge, art.width() - z - edge + 8. * (1. - play), z, z), c, play);
            ui.opacity = opacity;
            played
        })
    }
}
