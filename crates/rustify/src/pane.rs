//! A window at night with rain on it. Behind the glass is a street, out of focus and in the color of
//! the cover (see `weather`). Small drops cling to the glass and bend its light, and large ones run
//! down between them: they stick, take in others and go on, with or without music. The places and the song are a column on the left, and the covers of the Home page are
//! the panes of the window with their names on them.
use super::*;
use pages::fallback;
use rust_glass::{geometry::{lerp, smoothstep}, paint::{Knot, Painter, View}};
use scenery::noise;
use std::f32::consts::TAU;

/// The room of the column.
pub const SILL: f32 = 304.;
const LEFT: f32 = 30.;
const WIDE: f32 = 254.;
/// How many drops run at the same time.
const RUNNING: usize = 17;

/// One drop on its way down.
#[derive(Clone, Copy, Debug)]
pub struct Drop {
    x: f32,
    y: f32,
    /// Where its trail begins, which dries from there.
    top: f32,
    size: f32,
    /// How fast it is, how fast it is about to be, and until when.
    speed: f32,
    want: f32,
    until: f64,
    bend: f32,
    own: f32,
    born: f64,
    /// How wet its trail is once it has left the window.
    wet: f32,
}
impl Drop {
    fn new(now: f64, turn: usize, s: Rect, anywhere: bool) -> Self {
        let v = |of: u32| noise(turn, 100 + of);
        let y = s.top() + if anywhere { v(1) * 0.75 } else { lerp(-0.02, 0.42, v(1) * v(1)) } * s.height();
        Self {
            x: s.left() + v(0) * s.width(), y, top: y, size: lerp(4.6, 8.6, v(2) * v(2)), speed: 0., want: 0., until: now + f64::from(lerp(0.4, 2.2, v(3))),
            bend: v(4) * TAU, own: v(5), born: now, wet: 1.,
        }
    }
    /// Lets `dt` seconds go by. A drop on glass sticks, until enough water has come together.
    fn run(&mut self, now: f64, dt: f32, s: Rect) {
        if now > self.until {
            let v = |of: u32| noise((now * 577.) as usize + (self.own * 9973.) as usize, 110 + of);
            let was = self.want;
            (self.want, self.until) = match v(0) {
                n if n < 0.34 => (lerp(1., 9., v(1)), now + f64::from(lerp(0.4, 1.7, v(2)))),
                n if n < 0.78 => (lerp(34., 120., v(1)), now + f64::from(lerp(0.5, 1.8, v(2)))),
                _ => (lerp(190., 390., v(1)), now + f64::from(lerp(0.25, 0.9, v(2)))),
            };
            // It took in another one, so it goes on.
            if self.want > was + 40. {
                self.size = (self.size * lerp(1.04, 1.16, v(3))).min(10.)
            }
        }
        // It starts faster than it stops.
        self.speed += (self.want - self.speed) * (1. - (-dt * if self.want > self.speed { 5.5 } else { 3.6 }).exp());
        let way = self.speed * dt;
        self.y += way;
        // What it leaves behind it loses.
        self.size = (self.size - way * 0.0016).max(3.);
        let long = lerp(150., 420., self.own);
        self.top = (self.top + dt * 9.).max(self.y - long).min(self.y);
        if self.y > s.bottom() + 14. {
            (self.want, self.speed) = (0., 0.);
            self.until = f64::INFINITY;
            self.wet -= dt / 1.5
        }
    }
}
/// A drop on glass: it shows what is behind it upside down, so it is dark at the top and bright below.
fn bead(p: &mut Painter, at: Vec2, wide: f32, tall: f32, light: Color, seen: f32) {
    let b = Rect::from_center_size(at, vec2(wide, tall));
    p.gradient(b, Corner::Capsule, Color::black(0.42 * seen), light.lerp(Color::WHITE, 0.5).fade(0.62 * seen), vec2(0.12, 1.));
    if wide > 3.6 {
        let spot = Rect::from_center_size(at + vec2(-wide * 0.17, -tall * 0.22), vec2(wide * 0.26, wide * 0.26));
        p.fill(spot, Corner::Capsule, Color::white(0.62 * seen))
    }
}
impl Desk {
    pub fn rain(&mut self, ctx: &mut Context, many: f32) {
        let Some((lights, there)) = self.street(ctx, many) else { return };
        let s = ctx.screen;
        let kick = self.v.beat.meter.kick();
        let Some((clock, alive, pane)) = self.v.weather.as_ref().map(|w| (w.clock, w.alive, w.pictures[0])) else { return };
        // ----- they run in steps of a sixtieth of a second, which is smooth and spares a fast screen -----
        let count = ((RUNNING as f32 * (s.width() / 1700.).clamp(0.5, 1.5)) as usize).max(4);
        let mut turn = (clock * 977.) as usize;
        let empty = self.v.drops.is_empty();
        while self.v.drops.len() < count {
            turn += 31;
            self.v.drops.push(Drop::new(clock, turn, s, empty))
        }
        if alive {
            let step = (clock * 60.).floor() / 60.;
            let (last, before) = self.v.dripped;
            if step != last {
                let dt = ((step - last) as f32).clamp(0., 0.05);
                // A kick shakes the pane, and one or two that stuck let go.
                let shaken = kick > 0.55 && before <= 0.55;
                let mut free = 2;
                for d in &mut self.v.drops {
                    if shaken && free > 0 && d.want < 20. && d.wet >= 1. && clock - d.born > 0.6 {
                        (d.want, d.until) = (lerp(150., 330., d.own), clock + 0.5);
                        free -= 1
                    }
                    d.run(clock, dt, s)
                }
                self.v.dripped = (step, kick);
                self.v.drops.retain(|d| d.wet > 0.)
            }
        }
        let mut p = ctx.background();
        let gone = clock;
        for d in &self.v.drops {
            let come = smoothstep(0., 1.1, (gone - d.born) as f32);
            let r = d.size * lerp(0.55, 1., come);
            let long = (d.speed / 620.).min(0.6);
            let b = Rect { min: vec2(d.x - 2.6 * r, d.top.min(d.y - 3.4 * r)), max: vec2(d.x + 2.6 * r, d.y + 2.2 * r) };
            p.view(b, pane, View::Slide { lights, x: d.x, head: d.y, radius: r, top: d.top, bend: d.bend, long, wet: d.wet.clamp(0., 1.), own: d.own }, there * come * many.min(1.))
        }
    }

    // ----- the column -----

    pub fn sill(&mut self, ctx: &mut Context, shown: f32) {
        if shown < 0.001 {
            return;
        }
        let s = ctx.screen;
        let light = self.song_light(ctx);
        let come = self.themes_place(ctx);
        let all = self.bodies();
        let here = self.body_here(&all);
        let share = |p: &plans::Place| if p.2 == Route::Themes { come } else { 1. };
        let left = s.left() + LEFT - 40. * (1. - shown);
        let top = s.top() + 40.;
        // The controls keep their place at the bottom, and the cover gets what is left.
        let deck = s.bottom() - 280.;
        let line = 40.;
        let long = deck - top - 8. * line - 34. >= 190.;
        let places = if long { 8. * line } else { 2. * 46. };
        let count: f32 = all.iter().map(share).sum();
        let mut gone = 0.;
        let spots: Vec<Rect> = all.iter().enumerate().map(|(n, p)| {
            gone += share(p);
            if long {
                rect(left, top + (gone - share(p)) * line, WIDE, line * share(p))
            } else {
                let step = WIDE / 4.;
                rect(left + (n % 4) as f32 * step, top + (n / 4) as f32 * 46., step, 44.)
            }
        }).collect();
        let _ = count;
        // Words have to be read before the lamps too.
        let shade = rect(s.left(), s.top(), SILL + 70., s.height());
        ctx.background().gradient(shade, 0., Color::black(0.42 * shown), Color::black(0.), vec2(1., 0.));
        region(ctx, "sill-places", rect(left - 20., top - 12., WIDE + 30., places + 24.), |ui| {
            ui.opacity = shown;
            let (at, seen) = self.light_at(ui, here, Tuning::new(0.44, 1.));
            let (late, _) = ui.in_rect("late", spots[0], |ui| self.light_at(ui, here, Tuning::new(0.78, 1.)));
            let mid = |n: f32| {
                let i = (n.max(0.) as usize).min(spots.len() - 1);
                let (a, b) = (spots[i], spots[(i + 1).min(spots.len() - 1)]);
                let c = |b: Rect| if long { vec2(b.left() + 4., b.center().y) } else { vec2(b.center().x, b.bottom() - 2.) };
                c(a).lerp(c(b), (n - i as f32).clamp(0., 1.))
            };
            // The mark is a drop, which runs to the chosen place and leaves a wet track.
            let (head, tail) = (mid(at), mid(late));
            let mut p = ui.painter();
            let way = (head - tail).length();
            if way > 0.5 && long {
                p.path(&[
                    Knot { at: tail, width: 1.5, color: light.fade(0.) },
                    Knot { at: tail.lerp(head, 0.6), width: 3.4, color: light.lerp(Color::WHITE, 0.4).fade(0.35 * seen) },
                    Knot { at: head, width: 5.6, color: light.lerp(Color::WHITE, 0.4).fade(0.6 * seen) },
                ])
            }
            p.shadow(Rect::from_center_size(head, Vec2::splat(8.)), Corner::Capsule, 12., light.fade(0.6 * seen));
            let long_by = (way / 60.).min(1.);
            bead(&mut p, head, 10. - 2.2 * long_by, 12. + 5. * long_by, light.lerp(Color::WHITE, 0.5), 1.6 * seen);
            drop(p);
            let mut chosen = None;
            for (n, (place, b)) in all.iter().zip(&spots).enumerate() {
                let opacity = ui.opacity;
                ui.opacity *= smoothstep(0.5, 1., share(place));
                let label = tr(place.1);
                let (r, h) = hit(ui, place.1, *b, label);
                self.v.marks.place(&place.2, *b, share(place));
                let near = seen * (1. - (n as f32 - at).abs()).clamp(0., 1.);
                let down = press(ui, &r);
                if long {
                    let c = muted_color().lerp(text_color(), near.max(0.75 * h));
                    let t = Rect { min: b.min + vec2(20. + 5. * near + 2. * h * (1. - near), down), max: b.max };
                    text(ui, t, label, 16., Weight::Semibold, c)
                } else {
                    self.body(ui, &r, h, b.center() - vec2(0., 3.), place, near, text_color());
                    if r.hovered {
                        tooltip(ui.ctx, r.id, *b, label)
                    }
                }
                ui.opacity = opacity;
                if r.clicked() && share(place) > 0.5 {
                    chosen = Some(place.2.clone())
                }
            }
            if let Some(route) = chosen {
                self.visit(route)
            }
        });
        let room = deck - (top + places) - 34.;
        let z = room.min(WIDE);
        let a = rect(left - 6., deck - z - 24., WIDE + 12., s.bottom() - deck + z + 24.);
        region(ctx, "sill-song", a, |ui| {
            ui.opacity = shown;
            // The song's own light falls on the wall below the window.
            let art = rect(left + (WIDE - z) * 0.5, deck - z - 12., z, z);
            ui.painter().shadow(art.shrink(z * 0.08).translate(vec2(0., z * 0.08)), Corner::Radius(cover_radius(z)), 30., light.fade(0.26));
            self.bar_art(ui, art);
            let (r, h) = hit(ui, "expand", art, tr("Expand player"));
            let mut p = ui.painter();
            p.fill(art, Corner::Radius(cover_radius(z)), Color::black(0.42 * h));
            p.icon(art.center(), 30., Icon::ArrowsOut, Color::WHITE.fade(h));
            drop(p);
            if r.clicked() {
                self.expand_player()
            } else if r.secondary_clicked {
                self.song_menu(ui.ctx)
            }
            self.song_controls(ui, left, WIDE, deck + 2., 0.)
        })
    }

    // ----- the Home page -----

    /// Every section is a row of panes, wide and narrow ones, and the first is a whole window.
    pub fn casements(&mut self, ui: &mut Ui, h: &HomeData) {
        let Some(first) = h.sections.first() else { return };
        let w = ui.available_width();
        const BAR: f32 = 10.;
        let count = first.cards.len();
        if count >= 5 {
            // Of a grid of 6 by 2 the first takes a third, and one more is twice as wide.
            let columns = if w > 900. { 6 } else { 5 };
            let one = (w - BAR * (columns as f32 - 1.)) / columns as f32;
            let tall = (one * 0.76).clamp(120., 190.);
            // The street is seen between the greeting and the panes.
            ui.space((ui.ctx.screen.height() * 0.13).clamp(40., 170.));
            let a = row(ui, 2. * tall + BAR);
            let cell = |x: usize, y: usize, wide: usize, high: usize| {
                let part = |n: usize, one: f32| n as f32 * one + (n as f32 - 1.) * BAR;
                sub(a, x as f32 * (one + BAR), y as f32 * (tall + BAR), part(wide, one), part(high, tall))
            };
            let mut panes = vec![cell(0, 0, 2, 2), cell(2, 0, 2, 1), cell(4, 0, 1, 1)];
            if columns == 6 {
                panes.push(cell(5, 0, 1, 1))
            }
            panes.extend([cell(2, 1, 1, 1), cell(3, 1, 1, 1)]);
            // The last ones share the end of the lower row.
            let rest = columns - 4;
            let more = count.saturating_sub(panes.len()).min(rest);
            match more {
                0 => {
                    let last = panes.len() - 1;
                    panes[last] = cell(3, 1, columns - 3, 1)
                }
                1 => panes.push(cell(4, 1, rest, 1)),
                _ => panes.extend((0..rest).map(|n| cell(4 + n, 1, 1, 1))),
            }
            for (n, (b, c)) in panes.iter().zip(&first.cards).enumerate() {
                self.casement(ui, ("window", n, &c.uri), *b, c, if n == 0 { 24. } else { 15. })
            }
        } else {
            self.sash(ui, 0, &first.title, &first.cards)
        }
        for (n, s) in h.sections[1..].iter().enumerate() {
            if s.cards.is_empty() {
                continue;
            }
            ui.space(28.);
            self.sash(ui, n + 1, &s.title, &s.cards)
        }
        ui.space(12.)
    }
    /// A section with its name above a row of panes, which fill the width together.
    fn sash(&mut self, ui: &mut Ui, turn: usize, title: &str, cards: &[Card]) {
        const BAR: f32 = 10.;
        const PARTS: [[f32; 6]; 3] = [[1., 1.65, 1., 1.25, 1., 1.4], [1.65, 1., 1.25, 1., 1.4, 1.], [1.25, 1., 1., 1.65, 1., 1.25]];
        let w = ui.available_width();
        let count = ((w / 220.) as usize).clamp(3, 6).min(cards.len());
        let head = row(ui, 44.);
        let a = row(ui, 176.);
        if !head.union(a).expand(40.).intersects(&ui.clip) {
            return;
        }
        let name = tr(title);
        let words = ui.ctx.measure(name, 21., Weight::Bold).x;
        let t = rect(head.left(), head.top(), words + 12., 32.);
        let (r, over) = hit(ui, ("sash", title), t, name);
        mark_heading(ui, t, name);
        text(ui, t, name, 21., Weight::Bold, WHITE);
        ui.painter().icon(vec2(t.right() + 6. + 3. * over, t.center().y + 1.), 13., Icon::ChevronRight, MUTED.fade(over));
        let parts = &PARTS[turn % 3][..count];
        let one = (w - BAR * (count as f32 - 1.)) / parts.iter().sum::<f32>();
        let mut x = a.left();
        for (n, (c, part)) in cards.iter().zip(parts).enumerate() {
            let b = rect(x, a.top(), one * part, a.height());
            self.casement(ui, ("sash-pane", title, n), b, c, 15.);
            x += b.width() + BAR
        }
        if r.clicked() {
            self.open_cards_page(ui.ctx, title, None, cards, None, None)
        }
    }
    /// One pane: the picture fills it, and its name is on the lower part of the glass.
    fn casement(&mut self, ui: &mut Ui, key: impl std::hash::Hash, b: Rect, c: &Card, size: f32) {
        let there = self.arrived(ui, b);
        let corner = 20.;
        self.card(ui, key, b, c, self.card_target(c), (b, false), |d, ui, r, h| {
            let opacity = ui.opacity;
            ui.opacity *= there;
            let b = b.shrink(1.5 * press(ui, r)).translate(vec2(0., 14. * (1. - there)));
            let on = d.audio.is_context_active(&c.uri);
            let own = c.color.or_else(|| d.art.color(&c.art)).map_or(css::active().solid.unwrap_or(Color::hex(0x161b21)), Color::hex);
            // It comes a little closer when it is looked at.
            let near = if d.extra.reduce { 0. } else { 0.05 * h };
            let picture = (!c.art.sources.is_empty()).then(|| d.picture_in(ui, b, &c.art)).flatten();
            let mut p = ui.painter();
            p.fill(b, corner, own.lerp(Color::BLACK, 0.45));
            if let Some((id, uv, t)) = picture {
                let uv = Rect { min: uv.min.lerp(uv.center(), near), max: uv.max.lerp(uv.center(), near) };
                p.image(b, corner, id, uv, WHITE.fade(t))
            } else if c.art.sources.is_empty() {
                let light = accent_color();
                p.gradient(b, corner, light.lerp(Color::WHITE, 0.25), light.lerp(Color::BLACK, 0.45), vec2(0.5, 1.));
                p.icon(b.center() - vec2(0., b.height() * 0.08), (b.height() * 0.26).min(76.), fallback(c), Color::white(0.95))
            }
            if c.round {
                // An artist stays round, in front of the same picture in the dark.
                p.fill(b, corner, Color::black(0.62))
            }
            let shade = Rect { min: vec2(b.left(), b.bottom() - (b.height() * 0.62).min(150.)), max: b.max };
            let inside = p.add_mask(b, corner, false, Default::default());
            p.with_mask(inside, |p| p.gradient(shade, 0., Color::black(0.), Color::black(0.78), vec2(0., 1.)));
            p.stroke(b, corner, 1., Color::white(0.09 + 0.14 * h));
            drop(p);
            if c.round {
                let z = b.height() * 0.56;
                d.cover(ui, Rect::from_center_size(b.center() - vec2(0., b.height() * 0.09), Vec2::splat(z)), &c.art, true, fallback(c))
            }
            let z = (b.height() * 0.25).clamp(34., 52.);
            let shown = h.max(d.plays(c));
            let pad = if size > 20. { 20. } else { 14. };
            let t = Rect { min: vec2(b.left() + pad, b.bottom() - pad - size * 1.35 + 3.), max: vec2(b.right() - pad - (z + 4.) * shown, b.bottom() - pad + 3.) };
            text(ui, t, item_title(&c.uri, &c.title), size, if size > 20. { Weight::Bold } else { Weight::Semibold }, if on { accent_color() } else { WHITE });
            let played = d.card_play(ui, r.id, rect(b.right() - z - pad + 3., b.bottom() - z - pad + 3. + 8. * (1. - shown), z, z), c, shown);
            ui.opacity = opacity;
            played
        })
    }
}
