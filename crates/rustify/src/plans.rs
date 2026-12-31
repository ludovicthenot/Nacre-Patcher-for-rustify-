//! The arrangements of the window that themes bring with `--layout`. In one the song is a disc on the
//! left with the places on an orbit around it, and the search lies below the page. In the other the
//! page has the whole window, with a line of icons on the right and the player as an island.
use super::*;
use css::Layout;
use rust_glass::{animation::Spring, geometry::{lerp, smoothstep}, paint::Knot, widgets::press::PressEffect};

/// A window below this size has the usual arrangement, which folds what has no room.
const LEAST: Vec2 = Vec2 { x: 1040., y: 600. };
/// The line with the icons on the right.
pub const RAIL: f32 = 72.;
/// How wide the player is as an island.
pub const ISLAND: f32 = 1060.;

/// From the edge of the window to the way of the planet.
const EDGE: f32 = 26.;
/// The way of the planet, as a part of the orbit with the places.
const INNER: f32 = 0.74;
/// The first and the last place stand so far above and below the middle, in radians.
const REACH: f32 = 1.13;
/// Room for the icon of a place.
pub const BODY: f32 = 42.;
/// From the last place to the end of the buttons.
const BELOW: f32 = 296.;
/// Nacre Patcher stands a little farther from the others: a part of a step more.
const FARTHER: f32 = 0.34;
/// How much of its way to the chosen place the orbit turns itself.
const LEANS: f32 = 0.1;
/// The unit of springs that turn something: so many points for a radian, or they would rest too soon.
const FAR: f32 = 400.;

/// The measures of the disc with everything around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dial {
    /// Radius of the orbit with the places.
    pub orbit: f32,
    /// Room for their names. Without it they only have icons.
    names: f32,
    pub width: f32,
}
impl Dial {
    fn of(screen: Rect, names: f32) -> Self {
        let names = if screen.width() >= 1240. { names + 10. } else { 0. };
        let rest = EDGE + BODY * 0.5 + names + 18.;
        let wide = (screen.width() * 0.335 - rest) / (1. + INNER);
        let high = (screen.height() - 42. - BODY - BELOW) / (2. * REACH.sin());
        let orbit = wide.min(high).clamp(104., 250.);
        Self { orbit, names, width: (rest + orbit * (1. + INNER)).round() }
    }
}

/// What a press on one of the icons that stand for a page leads to.
pub type Place = (Icon, &'static str, Route);

impl Desk {
    /// The arrangement of this window, which may be too small for the one of the theme.
    pub fn plan(&self, ctx: &Context) -> Option<Layout> {
        css::layout().filter(|l| {
            let least = match l {
                Layout::Pane => vec2(LEAST.x, 690.),
                Layout::Blade => vec2(1240., 690.),
                Layout::Letters => vec2(1040., 690.),
                _ => LEAST,
            };
            ctx.screen.width() >= least.x && ctx.screen.height() >= least.y
        })
    }
    pub fn dial_size(&self, ctx: &mut Context) -> Dial {
        let names = self.bodies().iter().map(|p| ctx.measure(tr(p.1), 14.5, Weight::Semibold).x).fold(0., f32::max);
        Dial::of(ctx.screen, names)
    }
    /// All places, with the settings and Nacre Patcher as the last ones.
    pub fn bodies(&self) -> Vec<Place> {
        let mut all = self.places();
        all.extend([(Icon::Gear, "Settings", Route::Settings), (Icon::Music, nacre::NAME, Route::Nacre)]);
        all
    }
    /// Which of them is open.
    pub fn body_here(&self, all: &[Place]) -> Option<usize> {
        if matches!(&self.route, Route::Library(u) if !u.is_empty()) {
            return None;
        }
        let here = sidebar_index(&self.route)?;
        all.iter().position(|p| sidebar_index(&p.2) == Some(here))
    }
    /// The icon of a place, `on` as far as it is the chosen one, and `ink` its color then.
    #[allow(clippy::too_many_arguments)]
    pub fn body(&mut self, ui: &mut Ui, r: &Response, h: f32, at: Vec2, place: &Place, on: f32, ink: Color) {
        let gel = PressEffect::update(ui.ctx, r, 1.);
        let color = muted_color().lerp(text_color(), h).lerp(ink, on);
        if place.2 == Route::Nacre {
            let sweep = ui.ctx.animate_bool(r.id.with("sweep"), r.hovered, Tuning::new(0.62, 1.));
            let mut shell = std::mem::take(&mut self.v.mark);
            shell.mark(ui, at, 23. * gel.scale, sweep, color.lerp(Color::WHITE, 0.3 * (1. - on)));
            self.v.mark = shell;
            let news = self.news_pearl(ui);
            if news > 0.01 {
                nacre::pearl(&mut ui.painter(), at + vec2(11., -10.), news)
            }
        } else {
            touch::nav_icon(ui, r.id, r.hovered, at, 20. * gel.scale, place.0, color)
        }
    }

    /// The light that the cover gives, which turns into that of the next one.
    pub fn song_light(&mut self, ctx: &mut Context) -> Color {
        let known = self.audio.now_playing.as_ref().and_then(|t| t.color.or_else(|| self.art.color(&t.art)));
        let goal = known.map_or(accent_color(), |c| meter::bright(Color::hex(c)));
        let mut part = |n: u8, v: f32| ctx.animate(Id::new(("dial-light", n)), v, Tuning::new(0.7, 1.)).clamp(0., 1.);
        Color::rgb(part(0, goal.r), part(1, goal.g), part(2, goal.b))
    }
    /// How far a light has come on its way to the chosen place, in places from the first one, and how
    /// much of it is seen. Without a chosen one it stays where it was.
    pub fn light_at(&mut self, ui: &mut Ui, here: Option<usize>, tuning: Tuning) -> (f32, f32) {
        let id = ui.make_id("light-at");
        let last = here.map(|n| n as f32).or_else(|| ui.ctx.try_get(id)).unwrap_or(0.);
        ui.ctx.set(id, last);
        let at = ui.ctx.animate(id.with("at"), last * 100., tuning) / 100.;
        (at, ui.ctx.animate_bool(id.with("shown"), here.is_some(), Tuning::new(0.3, 1.)).clamp(0., 1.))
    }

    // ----- the disc with its orbit -----

    /// The song and the places around it, in `a` at the left edge of the window.
    pub fn dial(&mut self, ctx: &mut Context, a: Rect, d: Dial, shown: f32) {
        let song = self.audio.now_playing.clone();
        let speaking = song.as_ref().is_some_and(|t| t.narration.is_some());
        if speaking {
            self.v.seek = None
        }
        let light = self.song_light(ctx);
        let come = self.themes_place(ctx);

        let half = d.orbit * REACH.sin() + BODY * 0.5;
        let spare = (a.height() - 42. - 2. * half - (BELOW - 8.)).max(0.);
        // A high window has room for the songs that come next.
        let count = if spare >= 40. + 2. * parts::NEXT { ((spare - 40.) / parts::NEXT) as usize } else { 0 }.min(self.audio.upcoming.len()).min(5);
        let left = spare - if count > 0 { 40. + count as f32 * parts::NEXT } else { 0. };
        let ring = d.orbit * INNER;
        let mid = vec2(a.left() + EDGE + ring, a.top() + 42. + half + left * 0.4);
        self.v.pole = mid;
        region(ctx, "dial", a, |ui| {
            ui.opacity = shown;
            self.around(ui, mid, d, come);

            // The disc, inside the way of its planet.
            let disc = Rect::from_center_size(mid, Vec2::splat(2. * (ring - (ring * 0.13).max(16.))));
            ui.painter().shadow(disc.translate(vec2(0., 8.)), Corner::Capsule, 28., Color::black(0.36));
            if song.is_some() && !speaking {
                self.planet(ui, mid, ring, light, 1.)
            }
            self.bar_art(ui, disc);
            let (r, h) = hit(ui, "expand", disc, tr("Expand player"));
            ui.painter().fill(disc, Corner::Capsule, Color::black(0.42 * h));
            ui.painter().icon(disc.center(), 30., Icon::ArrowsOut, Color::WHITE.fade(h));
            if r.clicked() {
                self.expand_player()
            } else if r.secondary_clicked {
                self.song_menu(ui.ctx)
            }

            let w = (2. * ring).max(300.).min(a.width() - EDGE - 12.);
            let y = mid.y + half + 14.;
            self.song_controls(ui, a.left() + EDGE, w, y, 0.);
            if count > 0 {
                let top = y + BELOW - 28.;
                self.next_songs(ui, Rect { min: vec2(a.left() + EDGE, top), max: vec2(a.left() + EDGE + w, top + 34. + count as f32 * parts::NEXT) }, count, true)
            }
        })
    }
    /// The places on their orbit. A small sun moves along it to the chosen one, draws a trail behind it
    /// and lights up what it passes. The orbit itself leans a little towards it.
    fn around(&mut self, ui: &mut Ui, mid: Vec2, d: Dial, come: f32) {
        let all = self.bodies();
        let here = self.body_here(&all);
        let share = |p: &Place| if p.2 == Route::Themes { come } else { 1. };
        let way = |p: &Place| share(p) + if p.2 == Route::Nacre { FARTHER } else { 0. };
        let steps: f32 = all.iter().skip(1).map(way).sum();
        let mut gone = 0.;
        let angles: Vec<f32> = all.iter().enumerate().map(|(n, p)| {
            gone += if n == 0 { 0. } else { way(p) };
            lerp(-REACH, REACH, gone / steps.max(1.))
        }).collect();

        let id = ui.make_id("sun");
        let last = here.map(|n| angles[n]).or_else(|| ui.ctx.try_get(id)).unwrap_or(angles[0]);
        ui.ctx.set(id, last);
        let at = id.with("at");
        let mut sun = ui.ctx.try_get::<Spring>(at).unwrap_or(Spring::new(last * FAR));
        let tuning = ui.ctx.tuning(Tuning::new(0.52, 1.));
        if sun.step(last * FAR, tuning, ui.ctx.dt) {
            ui.ctx.request_repaint()
        }
        ui.ctx.set(at, sun);
        let (angle, speed) = (sun.value / FAR, sun.velocity / FAR);
        let turn = -angle * LEANS;
        let seen = ui.ctx.animate_bool(id.with("shown"), here.is_some(), Tuning::new(0.3, 1.)).clamp(0., 1.);
        let on_orbit = |angle: f32| mid + vec2((angle + turn).cos(), (angle + turn).sin()) * d.orbit;
        let (light, ground) = (accent_color(), css::active().bg_top.unwrap_or(Color::BLACK));

        let mut p = ui.painter();
        p.stroke(Rect::from_center_size(mid, Vec2::splat(2. * d.orbit)), Corner::Capsule, 1., Color::white(0.10));
        let trail = (speed * 0.13).clamp(-0.8, 0.8);
        if trail.abs() * d.orbit > 1. {
            let (from, colors) = if trail > 0. { (angle - trail, [light.fade(0.), light.fade(0.9 * seen)]) } else { (angle, [light.fade(0.9 * seen), light.fade(0.)]) };
            p.arc(mid, d.orbit, 3., from + turn, trail.abs(), colors[0], colors[1])
        }
        for a in &angles {
            // The line of the orbit ends before a place and goes on behind it.
            p.fill(Rect::from_center_size(on_orbit(*a), Vec2::splat(34.)), Corner::Capsule, ground)
        }
        let sun = Rect::from_center_size(on_orbit(angle), Vec2::splat(BODY - 2.));
        p.shadow(sun, Corner::Capsule, 18., light.fade(0.26 * seen));
        p.gradient(sun, Corner::Capsule, light.lerp(Color::WHITE, 0.45).fade(seen), light.lerp(Color::BLACK, 0.12).fade(seen), vec2(0.5, 1.));
        drop(p);

        let mut chosen = None;
        for (n, place) in all.iter().enumerate() {
            let c = on_orbit(angles[n]);
            let label = tr(place.1);
            let w = if d.names > 0. { ui.ctx.measure(label, 14.5, Weight::Semibold).x + 14. } else { 0. };
            let b = Rect { min: c - Vec2::splat(BODY * 0.5), max: c + vec2(BODY * 0.5 + w, BODY * 0.5) };
            let opacity = ui.opacity;
            ui.opacity *= smoothstep(0.4, 1., share(place));
            let (r, h) = hit(ui, place.1, b, label);
            self.v.marks.place(&place.2, b, share(place));
            // As far as the sun stands behind it.
            let near = seen * (1. - smoothstep(4., 26., (angles[n] - angle).abs() * d.orbit));
            self.body(ui, &r, h, c, place, near, ground);
            if w > 0. {
                let x = c.x + BODY * 0.5 + 7. + 3. * h.max(near);
                text(ui, rect(x, c.y - 14., w, 28.), label, 14.5, Weight::Semibold, muted_color().lerp(text_color(), h.max(near)))
            } else if r.hovered {
                beside(ui, r.id, b, label)
            }
            ui.opacity = opacity;
            if r.clicked() && share(place) > 0.5 {
                chosen = Some(place.2.clone())
            }
        }
        if let Some(route) = chosen {
            self.visit(route)
        }
    }

    // ----- the line of icons -----

    /// The places, the settings and the listener below each other in `a`, at the right edge.
    pub fn icon_line(&mut self, ctx: &mut Context, a: Rect, shown: f32) {
        let come = self.themes_place(ctx);
        let all = self.bodies();
        let here = self.body_here(&all);
        let share = |p: &Place| if p.2 == Route::Themes { come } else { 1. };
        // The settings stand a little apart from the pages with music.
        const APART: f32 = 22.;
        let count: f32 = all.iter().map(share).sum();
        let step = ((a.height() - 2. * APART - 2. * BODY) / count.max(1.)).min(52.);
        let mut y = a.center().y - (count * step + 2. * APART + 2. * BODY) * 0.5 + step * 0.5;
        let spots: Vec<Vec2> = all.iter().map(|p| {
            if p.2 == Route::Settings {
                y += APART
            }
            let at = vec2(a.center().x, y - step * 0.5 * (1. - share(p)));
            y += step * share(p);
            at
        }).collect();
        region(ctx, "rail", a, |ui| {
            ui.opacity = shown;
            let color = self.drop_of_ink(ui, here.map(|n| spots[n].y), a.center().x, spots[0].y);
            let mut chosen = None;
            for (place, c) in all.iter().zip(&spots) {
                let b = Rect::from_center_size(*c, vec2(BODY + 6., BODY.min(step)));
                let opacity = ui.opacity;
                ui.opacity *= smoothstep(0.4, 1., share(place));
                let label = tr(place.1);
                let (r, h) = hit(ui, place.1, b, label);
                self.v.marks.place(&place.2, b, share(place));
                let near = 1. - smoothstep(6., 28., (color - c.y).abs());
                self.body(ui, &r, h, *c, place, near, text_color());
                if r.hovered {
                    let half = (ui.ctx.measure(label, 12., Weight::Medium).x + 22.) * 0.5;
                    let at = vec2(b.left() - 6. - half, b.center().y + 22.);
                    tooltip(ui.ctx, r.id, Rect::from_center_size(at, Vec2::ZERO), label)
                }
                ui.opacity = opacity;
                if r.clicked() && share(place) > 0.5 {
                    chosen = Some(place.2.clone())
                }
            }
            let friends = Rect::from_center_size(vec2(a.center().x, y - step * 0.5 + APART + BODY * 0.5), Vec2::splat(36.));
            self.friends_button(ui, friends);
            self.me(ui, friends.translate(vec2(0., BODY)).expand(1.));
            if let Some(route) = chosen {
                self.visit(route)
            }
        })
    }
    /// What marks the open page in the line of icons: a drop that runs to the next one. Its front goes
    /// ahead, the rest follows on a thin thread and gathers there. Returns where the front is.
    fn drop_of_ink(&mut self, ui: &mut Ui, to: Option<f32>, x: f32, first: f32) -> f32 {
        let id = ui.make_id("drop");
        // Measured from the first place, so that a window that grows does not set it in motion.
        let last = to.map(|y| y - first).or_else(|| ui.ctx.try_get(id)).unwrap_or(0.);
        ui.ctx.set(id, last);
        let front = first + ui.ctx.animate(id.with("front"), last, Tuning::new(0.30, 1.));
        let back = first + ui.ctx.animate(id.with("back"), last, Tuning::new(0.52, 1.));
        let seen = ui.ctx.animate_bool(id.with("shown"), to.is_some(), Tuning::new(0.3, 1.)).clamp(0., 1.);
        if seen < 0.004 {
            return f32::NEG_INFINITY;
        }
        // One color without any light through it, since its parts lie over each other.
        let color = css::active().solid.unwrap_or(Color::hex(0x1b1b1e)).lerp(Color::WHITE, 0.13).fade(seen);
        let apart = (front - back).abs();
        let thin = smoothstep(0., 110., apart);
        let (head, tail) = (BODY * lerp(1., 0.9, thin), BODY * lerp(1., 0.46, thin));
        let mut p = ui.painter();
        if apart > 0.5 {
            let knots = [0., 0.2, 0.5, 0.8, 1.].map(|k: f32| {
                let round = lerp(tail, head, k);
                let neck = 1. - 0.78 * thin * (k * std::f32::consts::PI).sin().powf(0.6);
                Knot { at: vec2(x, lerp(back, front, k)), width: round * neck, color }
            });
            if seen >= 0.999 {
                p.path(&knots)
            }
            p.fill(Rect::from_center_size(vec2(x, back), Vec2::splat(tail)), Corner::Capsule, color)
        }
        p.fill(Rect::from_center_size(vec2(x, front), Vec2::splat(head)), Corner::Capsule, color);
        front
    }
}

#[test]
fn the_dial_fits_into_every_window() {
    for (w, h) in [(1040., 600.), (1100., 760.), (1500., 700.), (1707., 1067.), (2560., 1440.), (3840., 2100.)] {
        let d = Dial::of(rect(0., 0., w, h), 120.);
        assert!(d.width < w * 0.42, "{w}x{h}: {d:?}");
        assert!(42. + 2. * (d.orbit * REACH.sin()) + BODY + BELOW <= h + 1., "{w}x{h}: {d:?}");
        // The places do not touch each other.
        assert!(d.orbit * 2. * REACH / (6. + FARTHER) >= 33., "{w}x{h}: {d:?}")
    }
}
