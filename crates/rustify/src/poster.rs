//! What is at the top of the panel on the right: the cover of the song, with its light on the wall behind
//! it. It is in one place at a time, so it flies there from the bar, and back when the panel closes.
use crate::*;
use look::{ease_out, smooth};
use menus::Menu;
use rust_glass::paint::Feather;

/// The cover takes this long from the bar to the panel.
const FLIES: f64 = 0.5;

/// The cover between the bar and the panel.
#[derive(Clone, Copy)]
struct Trip {
    from: Rect,
    at: f64,
    /// Where it is now, for when it has to turn around.
    now: Rect,
}
#[derive(Default)]
pub struct Poster {
    flight: Option<Trip>,
    /// The cover is in the panel, and not in the bar.
    there: bool,
    /// The bar closes the gap that the cover leaves. In some themes the cover is a part of the scenery and stays.
    folds: bool,
    /// The panel has painted its picture in this frame, and when it last did.
    drawn: bool,
    drawn_at: f64,
    /// The panel that was open, and since when another one is.
    pane: Option<Pane>,
    turned: f64,
    /// Where the cover is in the panel, and where that begins below its title.
    place: Rect,
    head: f32,
    tint: Option<Color>,
}
impl Poster {
    /// Nothing is on its way.
    pub fn lies(&self) -> bool {
        self.flight.is_none()
    }
}
/// Where the cover is, and the line of the title from the upper edge of the panel.
pub struct Plan {
    title: f32,
    place: Rect,
}
/// The room the panel has for all that.
#[derive(Clone, Copy)]
pub struct Room {
    pub panel: Rect,
    pub corner: f32,
    pub pad: f32,
    /// The line with the buttons.
    pub head: f32,
}
fn between(a: Rect, b: Rect, t: f32) -> Rect {
    Rect { min: a.min + (b.min - a.min) * t, max: a.max + (b.max - a.max) * t }
}

impl Desk {
    /// A press on the name of the song: the panel with everything about it.
    pub fn song_panel(&mut self, ctx: &mut Context) {
        if self.v.expanded {
            return self.expand_player();
        }
        self.flip(Pane::Details);
        ctx.request_repaint()
    }
    /// The cover in a bar that closes up while the cover is in the panel. Returns how much of its place is
    /// there, from 0 to 1.
    pub fn bar_slot(&mut self, ui: &mut Ui, a: Rect) -> f32 {
        let here = !self.v.poster.there;
        let k = if self.extra.reduce { here as u8 as f32 } else { ui.ctx.animate_bool(Id::new("bar-slot"), here, Tuning::new(0.42, 1.)).clamp(0., 1.) };
        let was = ui.opacity;
        ui.opacity *= if self.v.poster.flight.is_some() { 0. } else { smooth(k) };
        self.bar_art(ui, a);
        ui.opacity = was;
        self.v.poster.folds = true;
        k
    }
    /// A bar whose cover always stays.
    pub fn bar_stays(&mut self) {
        self.v.poster.folds = false
    }
    /// The place of the cover in the panel, as long as that is in sight.
    fn poster_square(&self) -> Option<Rect> {
        let p = &self.v.poster;
        (p.place.width() > 8. && p.place.bottom() > p.head + p.place.height() * 0.3).then_some(p.place)
    }
    /// Where the cover of the song is: in the bar, or in the panel next to the page.
    pub fn cover_home(&self) -> Rect {
        let p = &self.v.poster;
        self.poster_square().filter(|_| p.there && p.folds).unwrap_or(self.v.bar_cover)
    }
    /// Paints the cover behind what scrolls. `scroll` is how far that has gone.
    pub fn song_poster(&mut self, ui: &mut Ui, room: Room, scroll: f32) -> Plan {
        let still = self.extra.reduce || ui.ctx.theme.reduce_motion;
        let song = self.audio.now_playing.clone();
        let a = room.panel;
        let side = a.width() - 2. * room.pad;
        let place = rect(a.left() + room.pad, a.top() + room.head - scroll, side, side);
        let deep = (scroll.max(0.) / (side * 0.8)).clamp(0., 1.);
        let p = &mut self.v.poster;
        (p.place, p.drawn, p.head) = (place, true, a.top() + room.head);

        let goal = self.cover_color(song.as_ref().map(|t| (&t.art, t.color)));
        let tint = self.v.poster.tint.unwrap_or(goal);
        let tint = tint.lerp(goal, if still { 1. } else { 1. - (-ui.ctx.dt * 4.).exp() });
        self.v.poster.tint = Some(tint);

        let (old_clip, old_mask) = (ui.clip, ui.mask);
        ui.mask = ui.painter().add_mask(a, room.corner, false, Feather::default());
        // The light: it is gone a hand below the title.
        let (hue, sat, value) = tint.to_hsv();
        let bright = css::apple() && self.v.apple.bright;
        let light = Color::from_hsv(hue, (sat * 1.1).min(1.), (value * 1.15).clamp(0.12, 0.8)).fade(if bright { 0.34 } else { 0.42 } * (1. - 0.6 * deep));
        ui.painter().gradient(rect(a.left(), a.top(), a.width(), room.head + side + 44.), 0., light, light.fade(0.), vec2(0., 1.));
        // The cover ends at the line of the buttons.
        ui.clip = old_clip.intersect(Rect { min: vec2(a.left(), a.top() + room.head - 3.), max: a.max });
        // The big player has it, or it is on its way.
        let waits = self.v.poster.flight.is_some() || self.v.poster.there && self.v.poster.folds && self.v.stage.open > 0. && !still;
        if song.is_some() && !waits {
            self.now_cover(ui, place)
        }
        (ui.clip, ui.mask) = (old_clip, old_mask);
        Plan { title: room.head + side + 4., place }
    }
    /// The room of the cover among what scrolls. A press on it opens the big player.
    pub fn poster_top(&mut self, ui: &mut Ui, plan: &Plan, room: Room) {
        let a = row(ui, (plan.title - room.head).max(1.));
        let Some(song) = self.audio.now_playing.clone() else { return };
        let b = Rect { min: plan.place.min, max: vec2(plan.place.right(), a.bottom()) }.intersect(ui.clip);
        if b.height() < 1. {
            return;
        }
        let (r, h) = hit(ui, "show", b, tr("Expand player"));
        let menu = || if css::apple() { Menu::Short(Box::new(song.clone()), None) } else { Menu::track(song.clone(), None) };
        self.v.right_targets.push((b, menu()));
        if r.clicked() {
            self.expand_player()
        } else if r.secondary_clicked {
            self.popup(ui.ctx, menu())
        }
        if h > 0.01 && self.v.poster.flight.is_none() {
            let c = vec2(plan.place.right() - 28., a.bottom() - 32. + 5. * (1. - h));
            on_color(ui, |ui| {
                let round = Rect::from_center_size(c, Vec2::splat(32.));
                ui.painter().blur(round, Corner::Capsule, 12. * h);
                ui.painter().fill(round, Corner::Capsule, Color::black(0.42 * h));
                ui.painter().stroke(round, Corner::Capsule, 1., Color::white(0.2 * h));
                ui.painter().icon(c, 15., Icon::ArrowsOut, Color::white(h))
            })
        }
    }
    /// Notes whether the cover belongs to the bar or to the panel, and paints it on its way between them.
    pub fn poster_flight(&mut self, ctx: &mut Context) {
        let now = ctx.time;
        let bar = self.v.bar_cover;
        let square = self.poster_square();
        let big = self.v.expanded || self.v.stage.open > 0.;
        let song = self.audio.now_playing.clone();
        let quiet = self.extra.reduce || big || bar.width() < 8. || song.is_none();
        let pane = self.v.pane;
        let p = &mut self.v.poster;
        if std::mem::take(&mut p.drawn) {
            p.drawn_at = now
        }
        if p.pane != Some(pane) {
            p.turned = if p.pane.is_some() { now } else { f64::MIN };
            p.pane = Some(pane)
        }
        let there = pane == Pane::Details && song.is_some() && (now - p.drawn_at < 0.2 || self.v.expanded);
        if there != p.there {
            p.there = there;
            let from = p.flight.map(|f| f.now).or(if there { Some(bar) } else { square });
            p.flight = from.filter(|_| !quiet && now - p.turned < 0.4).map(|from| Trip { from, at: now, now: from });
            ctx.request_repaint()
        }
        let Some(trip) = p.flight else { return };
        let t = stage::phase(now, trip.at, FLIES).clamp(0., 1.);
        let there = p.there;
        let to = if there { square } else { Some(bar) };
        ctx.request_repaint();
        let (Some(song), Some(to), false) = (song, to, big) else {
            self.v.poster.flight = None;
            return;
        };
        // Up first and then aside, so that it goes in a curve.
        let from = trip.from;
        let bend = (std::f32::consts::PI * t).sin() * (from.center().x - to.center().x).abs().min(260.) * 0.12;
        let b = between(from, to, ease_out(t)).translate(vec2(0., -bend));
        self.v.poster.flight = (t < 1.).then_some(Trip { now: b, ..trip });
        let layer = ctx.layer(Id::new("poster-flight"), Order::Popup);
        let screen = ctx.screen;
        let mut ui = Ui::new(ctx, layer, Id::new("poster-flight-ui"), screen);
        let round = cover_radius(b.width());
        ui.painter().shadow(b.translate(vec2(0., 10.)), round, 34., Color::black(0.4 * (std::f32::consts::PI * t).sin()));
        self.still(&mut ui, b, &song.art, round, 1., 1.)
    }
}
