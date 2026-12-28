//! Center aperture and independent horizontal transitions for the listening view.
use super::*;
use changes::Change;
use menus::Menu;
use rust_glass::widgets::scroll::{scroll_offset, scroll_to, set_scroll_offset};
use std::sync::atomic::Ordering;
#[derive(Default)]
pub struct Stage {
    pub mode: usize,
    pub reset: bool,
    /// Down to the cards about the song, and back up to its cover.
    pub jump: bool,
    pub rise: bool,
    /// The cards are what is in view.
    pub folded: bool,
    /// The side panel is a sheet above the player, and whether the view was open last frame.
    pub sheet: bool,
    pub was_open: bool,
    old: Option<(Track, u64)>,
    since: f64,
    sign: f32,
    requested: i8,
    carousel: Carousel,
    /// How far the full screen is open, and since when.
    pub open: f32,
    pub opened_at: f64,
}
/// The covers side by side. The current one sits at `at`, its neighbours one
/// `pitch` away. A swipe moves the row and a new song only renumbers it, so
/// both are the same continuous movement.
#[derive(Default)]
struct Carousel {
    at: rust_glass::animation::Spring,
    pitch: f32,
    /// Covers that are known better than from the queue: before and after.
    sides: [Option<ImageSet>; 2],
    /// Direction of a swipe that waits for its song, and since when.
    heading: i8,
    since: f64,
    grabbed: f32,
    moved: bool,
    speed: f32,
}
/// Height over which the cards disappear below the folded title.
const CARDS_FADE: f32 = 15.;
/// Seconds a finished swipe waits for the next song before it comes back.
const SWIPE_PATIENCE: f64 = 1.6;

/// What a swipe that ends at `at` with `speed` means: 1 for the next song, -1
/// for the previous one, 0 for neither.
fn swipe(at: f32, speed: f32, pitch: f32) -> i8 {
    // Where it would roll to, as with any thrown list.
    let end = at + speed * 0.099;
    if end.abs() < pitch * 0.32 || end * at < 0. {
        0
    } else if end < 0. {
        1
    } else {
        -1
    }
}
/// Where the next song waits and how much of it shows.
#[derive(Clone, Copy)]
struct Waiting {
    at: Rect,
    alpha: f32,
    /// 0 while it waits, 1 when its turn has come.
    turn: f32,
    left_ms: u64,
}
/// Distance from the middle of a cover that is `x` places to the right. Near
/// the middle it follows the pointer exactly; at 1 it is where it waits.
fn away(x: f32, pitch: f32, rest: f32) -> f32 {
    if x <= 0. {
        pitch * x
    } else if x <= 1. {
        pitch * x + (rest - pitch) * x * x * x
    } else {
        rest + (x - 1.) * pitch * 0.5
    }
}
impl Carousel {
    /// Another song is current. `sign` tells on which side it came from.
    fn renumber(&mut self, sign: f32, old: Option<ImageSet>) {
        let at = (self.at.value + sign * self.pitch).clamp(-1.4 * self.pitch, 1.4 * self.pitch);
        let speed = self.at.velocity;
        self.at = rust_glass::animation::Spring::new(at);
        self.at.velocity = speed;
        self.sides = if sign > 0. { [old, None] } else { [None, old] };
        self.heading = 0;
        self.grabbed += sign * self.pitch;
    }
}
pub(crate) fn phase(time: f64, start: f64, duration: f64) -> f32 {
    let x = ((time - start) / duration).clamp(0., 1.) as f32;
    1. - (1. - x).powi(3) * (1. + 3. * x)
}
#[cfg(test)]
impl Stage {
    pub fn side(&self) -> f32 {
        self.carousel.at.value / self.carousel.pitch.max(1.)
    }
}
/// 0 for a cover of the size in the player, 1 for a large one.
fn smoothed(width: f32) -> f32 {
    look::smooth((width - 64.) / 130.)
}
fn card_bg(ui: &mut Ui, r: Rect) {
    ui.painter().fill(r, look::SHEET, Color::black(0.28));
    surface(ui, r, look::SHEET, 0.2);
}
#[derive(Clone, Copy)]
struct ArtFx {
    /// Distance from the middle, the same in steps of the carousel, and size.
    shift_x: f32,
    side: f32,
    size: f32,
}
impl Default for ArtFx {
    fn default() -> Self {
        Self {
            shift_x: 0.,
            side: 0.,
            size: 1.,
        }
    }
}
impl Desk {
    pub fn skip(&mut self, step: i8) {
        self.v.stage.requested = step;
        if let Some(id) = self.remote_target().map(str::to_owned) {
            self.connect.skip(&id, step);
        } else if step < 0 {
            self.player.previous()
        } else {
            self.player.next()
        }
    }
    pub fn show_mode(&mut self, mode: usize) {
        if mode != self.v.stage.mode {
            self.v.stage.mode = mode
        }
        if self.v.pane == Pane::Lyrics {
            self.v.pane = Pane::None
        }
    }
    pub fn track_transition(&mut self, ctx: &Context, next: &PlayerState) {
        if let Some(media) = &self.media {
            let step = media.direction.swap(0, Ordering::Relaxed);
            if step != 0 {
                self.v.stage.requested = step
            }
        }
        if self.audio.now_playing.as_ref().map(|t| &t.uri)
            != next.now_playing.as_ref().map(|t| &t.uri)
        {
            let sign = if self.v.stage.requested < 0 { -1. } else { 1. };
            self.v.stage.sign = sign;
            self.v.stage.requested = 0;
            self.v.stage.old = if self.v.expanded && !self.extra.reduce {
                self.audio
                    .now_playing
                    .clone()
                    .map(|t| (t, self.audio.position_ms))
            } else {
                None
            };
            self.v.stage.since = ctx.time;
            let gone = self.audio.now_playing.as_ref().map(|t| t.art.clone());
            if self.v.expanded && !self.extra.reduce {
                self.v.stage.carousel.renumber(sign, gone.clone());
            } else {
                self.v.stage.carousel = Default::default();
            }
            if self.v.toss.is_none() {
                self.v.bar_cover_old = gone;
                self.v.bar_cover_since = ctx.time;
            }
            self.v.bar_old = self.audio.now_playing.clone();
            self.v.bar_old_format = self.audio.format_label.clone();
            self.v.bar_sign = sign;
            self.v.bar_since = ctx.time;
            self.v.seek = None
        } else if self.audio.position_ms > 2000 && next.position_ms < 500 {
            self.v.stage.requested = 0;
            self.v.stage.carousel.heading = 0;
        }
        if ctx.time - self.v.stage.since > 0.5 {
            self.v.stage.old = None
        }
    }
    pub fn full(&mut self, ctx: &mut Context, area: Rect, t: f32) {
        let audio = self.audio.clone();
        let id = Id::new("stage");
        let layer = ctx.layer(id, Order::Window);
        let mut ui = Ui::new(ctx, layer, id, area);
        let ui = &mut ui;
        // The view rises out of the player, like a curtain.
        let edge = 26. * (1. - t);
        let aperture = Rect {
            min: vec2(area.left() + edge, area.bottom() - area.height() * t),
            max: vec2(area.right() - edge, area.bottom()),
        };
        // As round as the other panels of the skin.
        let round = if css::spotify() { css::active().radius.map_or(8., |r| r.min(24.)) } else { 32. };
        ui.clip = aperture;
        ui.opacity = t;
        ui.interact(id.with("shield"), area, Sense::Hover);
        let glow = if self.extra.canvas
            && !self.extra.reduce
            && !self.extra.plain
            && self.v.stage.mode == 0
        {
            self.movie.light()
        } else {
            None
        };
        let (left, right) = glow
            .map(|(l, r)| (l.fade(0.32), r.fade(0.28)))
            .unwrap_or((Color::black(0.03), Color::black(0.15)));
        // Opened for the lyrics it comes up with them, instead of moving everything aside on the way.
        if t < 0.05 {
            let mode = (self.v.stage.mode == 1) as u8 as f32;
            ui.ctx.set(id.with("lyrics-dim"), rust_glass::animation::Spring::new(mode))
        }
        let q = ui
            .ctx
            .animate_bool(
                id.with("lyrics-dim"),
                self.v.stage.mode == 1,
                Tuning::new(0.5, 1.),
            )
            .clamp(0., 1.);
        {
            let mut p = ui.painter();
            p.gradient(
                aperture,
                round,
                left.lerp(Color::black(0.30), q),
                right.lerp(Color::black(0.36), q),
                vec2(1., 0.26),
            );
            p.stroke(aperture, round, 1., Color::white(0.10));
        }
        let top = area.shrink(12.);
        if icon(
            ui,
            "down",
            sub(top, 0., 0., 40., 40.),
            Icon::ChevronDown,
            tr("Back to library"),
            false,
        ) {
            self.v.expanded = false;
            self.v.fullscreen = false
        }
        let r = top.right() - 40.;
        let Some(song) = &audio.now_playing else {
            state(ui, Icon::Music, tr("Choose a song"), tr("Press Space for Liked Songs."), None);
            return;
        };
        let last_scroll = scroll_offset(ui, "now").y;
        let scrolled = last_scroll > 24.;
        let canvas_ready = self.movie.available == Some(true) && self.movie.uri == song.uri;
        let label = sub(top, 52., 0., (top.width() - 330.).max(40.), 40.);
        text(
            ui,
            label,
            &self.source_line(),
            16.,
            Weight::Semibold,
            WHITE,
        );
        if hit(ui, "ctx", label, tr("Open context")).0.clicked() && !audio.context_uri.is_empty() {
            self.open(ui.ctx, &audio.context_uri)
        }
        for (n, (i, s, on, enabled)) in [
            (
                Icon::Music,
                tr("Artwork"),
                self.v.stage.mode == 0 && (!self.extra.canvas || !canvas_ready) && !scrolled,
                true,
            ),
            (
                Icon::Photo,
                tr("Canvas"),
                self.extra.canvas && self.v.stage.mode == 0 && canvas_ready && !scrolled,
                canvas_ready,
            ),
            (
                Icon::User,
                tr("Artist & credits"),
                self.v.stage.mode == 0 && scrolled,
                true,
            ),
            (Icon::Mic, tr("Lyrics"), self.v.stage.mode == 1, true),
            (Icon::Ellipsis, tr("Track options"), false, true),
            (
                Icon::Expand,
                tr("Full screen  ·  F11"),
                self.v.fullscreen,
                true,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let b = rect(r - (5 - n) as f32 * 43., top.top(), 40., 40.);
            let clicked = ui.add_enabled(enabled, |ui| icon(ui, n, b, i, s, on));
            if clicked {
                match n {
                    0 => {
                        self.extra.canvas = false;
                        self.show_mode(0);
                        scroll_to(ui, "now", vec2(0., 0.));
                    }
                    1 => {
                        self.extra.canvas = true;
                        self.show_mode(0);
                        scroll_to(ui, "now", vec2(0., 0.));
                    }
                    2 => {
                        self.show_mode(0);
                        self.v.stage.jump = true;
                    }
                    3 => self.show_mode(if self.v.stage.mode == 1 { 0 } else { 1 }),
                    4 => self.popup(ui.ctx, Menu::track(song.clone(), None)),
                    _ => self.v.fullscreen ^= true,
                }
            }
        }
        let a = sub(area, 18., 60., area.width() - 36., area.height() - 76.);
        let mode = self.v.stage.mode;
        let f = if self.v.stage.old.is_none() || self.extra.reduce {
            1.
        } else {
            phase(ui.ctx.time, self.v.stage.since, 0.48)
        };
        if f < 1. {
            ui.ctx.request_repaint()
        }
        if std::mem::take(&mut self.v.stage.reset) {
            set_scroll_offset(ui, "now", vec2(0., 0.));
        }
        let scene = scene::Scene::new(a);
        let travel = scene::Scene::travel(a);
        // The cards have no height while the lyrics are in their place.
        if q < 0.9 && std::mem::take(&mut self.v.stage.jump) {
            scroll_to(ui, "now", vec2(0., travel));
        }
        if std::mem::take(&mut self.v.stage.rise) {
            scroll_to(ui, "now", vec2(0., 0.));
        }
        let target = scroll_offset(ui, "now").y;
        let scroll = ui
            .ctx
            .animate(ui.make_id("now-scroll"), target, Tuning::new(0.17, 1.0));
        // The lyrics have their own scrolling, so nothing is folded there.
        let folded = (scroll / travel).clamp(0., 1.) * (1. - q);
        self.v.stage.folded = target > travel * 0.5;
        let still = self.extra.reduce;
        let since = self.v.stage.since.max(self.v.stage.opened_at);
        let age = if still { 10. } else { (ui.ctx.time - since) as f32 };
        let c = &self.v.stage.carousel;
        let side = if still || c.pitch < 1. { 0. } else { c.at.value / c.pitch };
        let open = look::smooth((t - 0.35) / 0.6);
        let place = scene.cover(q, folded);

        // Words next to the cover. They make way first, the folded title comes
        // last, so the two are never read at once.
        let entry = |alpha: f32| scene::Entry { age, side, alpha };
        let words = (1. - look::smooth(q * 2.2)) * (1. - look::smooth(folded * 3.2));
        let ride = place.center().y - scene.cover(0., 0.).center().y;
        let b = scene.words.translate(vec2(-34. * q, ride));
        ui.opacity = open;
        self.headline(ui, b, song, true, entry(words), words > 0.6);
        if scene.wide {
            let alpha = look::smooth(q * 2. - 1.);
            let b = scene.caption.translate(vec2(0., 18. * (1. - alpha)));
            self.headline(ui, b, song, false, entry(alpha), alpha > 0.6);
        }
        let title = look::smooth(folded * 2.6 - 1.5) * (1. - side.abs()).max(0.);
        if title > 0.004 {
            ui.opacity = open * title;
            // Never under the cover while that is still on its way.
            let push = (place.right() + 18. - scene.title.left()).max(0.);
            let b = scene.title.translate(vec2(push, 12. * (1. - title)));
            text(ui, sub(b, 0., 6., b.width(), 28.), &song.title, 20., Weight::Bold, WHITE);
            text(ui, sub(b, 0., 33., b.width(), 22.), &song.artist_names, 14., Weight::Regular, MUTED);
        }

        // Lyrics take the place of the words.
        if q > 0.01 {
            let alpha = look::smooth(q * 1.8 - 0.8);
            let b = scene.verse.translate(vec2(40. * (1. - alpha), 0.));
            let way = self.v.stage.sign * 70.;
            if f < 1. {
                if let Some((old, pos)) = self.v.stage.old.clone() {
                    ui.opacity = open * alpha * (1. - f * 2.).max(0.);
                    let b = b.translate(vec2(-way * f, 0.));
                    self.verse(ui, b, &old, pos, true, !scene.wide, true);
                }
            }
            ui.opacity = open * alpha * (f * 2. - 1.).max(0.);
            let b = b.translate(vec2(way * (1. - f), 0.));
            if mode == 1 || alpha > 0.02 {
                self.verse(ui, b, song, audio.position_ms, true, !scene.wide, false);
            }
        }

        // The cards slide in under the folded title.
        if q < 0.99 {
            let (clip, mask) = (ui.clip, ui.mask);
            // They fade in the space above their resting place, never on it.
            let top = (scene::DOCK - CARDS_FADE) * folded;
            let line = rect(a.left(), a.top() + top, a.width(), a.height() - top);
            ui.clip = clip.intersect(line);
            let feather = rust_glass::paint::Feather {
                top: CARDS_FADE * folded,
                ..Default::default()
            };
            ui.mask = ui.painter().add_mask(line, 0., false, feather);
            ui.opacity = open * (1. - q) * (0.35 + 0.65 * f);
            ui.enabled = mode == 0;
            self.cards(ui, a, song, a.height() + scene::BELOW);
            ui.enabled = true;
            ui.clip = clip;
            ui.mask = mask;
        }

        // The cover comes out of the player and goes back into it. On the way
        // it is above everything, afterwards it belongs to the view.
        let resting = scroll < 12. && t >= 0.98 && (q < 0.02 || q > 0.98);
        let alpha = if scene.wide { 1. } else { 1. - q };
        let left_ms = audio.duration_ms.saturating_sub(audio.position_ms);
        let turn = if audio.is_playing() && audio.duration_ms > 40_000 {
            look::smooth((15_600. - left_ms as f32) / 1_600.)
        } else {
            0.
        };
        let waiting = scene.next.map(|at| Waiting {
            at,
            alpha: look::smooth((t - 0.6) / 0.4) * words,
            turn,
            left_ms,
        });
        if t < 0.999 && !still {
            let from = self.v.bar_cover;
            let screen = ui.ctx.screen;
            let id = Id::new("stage-cover");
            let layer = ui.ctx.layer(id, Order::Popover);
            let mut over = Ui::new(ui.ctx, layer, id, screen);
            let b = scene::takeoff(from, place, t);
            let turn = -0.5 * (std::f32::consts::PI * t).sin();
            self.art.disc = css::orbit() * (1. - look::smooth(t));
            self.carousel(&mut over, b, song, alpha, false, turn, waiting);
            self.art.disc = 0.;
        } else {
            ui.opacity = t;
            self.carousel(ui, place, song, alpha, resting, 0., waiting);
        }
    }
    /// The row of covers: the current one and, while it moves, its neighbours.
    fn carousel(
        &mut self,
        ui: &mut Ui,
        a: Rect,
        song: &Track,
        alpha: f32,
        interactive: bool,
        turn: f32,
        waiting: Option<Waiting>,
    ) {
        let z = a.width();
        let pitch = z * 1.14;
        let now = ui.ctx.time;
        let dt = ui.ctx.dt;
        let calm = ui.ctx.tuning(Tuning::new(0.46, 0.92));
        let c = &mut self.v.stage.carousel;
        if c.pitch > 1. && c.pitch != pitch {
            // The cover changes size: keep the row where it is, in covers.
            let k = pitch / c.pitch;
            c.at.value *= k;
            c.at.velocity *= k;
            c.grabbed *= k;
        }
        c.pitch = pitch;
        if c.heading != 0 && now - c.since > SWIPE_PATIENCE {
            c.heading = 0;
        }
        if !c.moved {
            let target = -(c.heading as f32) * pitch;
            if c.at.step_within(target, calm, dt, 0.05) {
                ui.ctx.request_repaint();
            } else if c.heading == 0 {
                c.sides = Default::default();
            }
        }
        let side = c.at.value / pitch;
        let rest = waiting.map_or(pitch, |w| w.at.center().x - a.center().x);
        let small = waiting.map_or(0.84, |w| w.at.width() / z);
        let page = ui.opacity;
        // The one that just left goes out on the left.
        if let Some(art) = self.v.stage.carousel.sides[0].clone().filter(|_| side > 0.) {
            let near = side.min(1.);
            let size = z * (1. - 0.16 * (1. - near));
            let mid = a.center() + vec2(away(side - 1., pitch, rest), 0.);
            ui.opacity = page * alpha * look::ease_out(near * 1.6);
            self.art.tilt = Some(vec2(0., -0.62 * (side - 1.)));
            self.cover(ui, Rect::from_center_size(mid, vec2(size, size)), &art, false, Icon::Music);
            self.art.tilt = None;
        }
        self.next_cover(ui, a, side, pitch, alpha, interactive, waiting);
        ui.opacity = page;
        let fx = ArtFx {
            shift_x: away(side, pitch, rest),
            side,
            size: 1. + (small - 1.) * look::smooth(side),
        };
        self.artwork(ui, a, song, alpha, interactive, turn, fx);
    }
    /// The next song. It waits at the edge, small, dark and turned away, so
    /// nobody takes it for the current one. When its turn comes it faces the
    /// room, and then it is the cover that moves to the middle.
    fn next_cover(
        &mut self,
        ui: &mut Ui,
        a: Rect,
        side: f32,
        pitch: f32,
        alpha: f32,
        interactive: bool,
        waiting: Option<Waiting>,
    ) {
        let Some(next) = self.audio.upcoming.first().map(|u| u.track.clone()) else {
            return;
        };
        let x = side + 1.;
        // How much it still waits: 1 at the edge, 0 on its way to the middle.
        let still = look::smooth(x * 1.6 - 0.6);
        // Behind the one that goes in now, the following one takes its place.
        let fresh = 1. - look::smooth((x - 1.) * 1.5);
        let shown = waiting.map_or(0., |w| w.alpha);
        let page = ui.opacity * fresh;
        let show = (shown * still + alpha * (1. - still)) * page;
        if show < 0.004 {
            return;
        }
        let spot = waiting.map(|w| w.at.expand2(vec2(14., 10.)));
        let mut lit = 0.;
        if let Some(spot) = spot.filter(|_| interactive && shown > 0.6 && side.abs() < 0.05) {
            let spot = Rect {
                max: spot.max + vec2(0., 48.),
                ..spot
            };
            let (r, h) = hit(ui, "stage-next", spot, tr("Next track"));
            lit = h;
            if r.clicked() {
                self.v.stage.carousel.heading = 1;
                self.v.stage.carousel.since = ui.ctx.time;
                self.skip(1);
            }
            if r.secondary_clicked {
                self.popup(ui.ctx, Menu::track(next.clone(), None))
            }
        }
        let due = waiting.map_or(0., |w| w.turn);
        let awake = lit.max(due);
        let z = a.width();
        let (rest, small) = waiting.map_or((pitch, 0.84), |w| {
            let grown = 1. + 0.10 * awake;
            (w.at.center().x - a.center().x, w.at.width() / z * grown)
        });
        let k = look::smooth(x);
        let size = z * (1. + (small - 1.) * k);
        let y = waiting.map_or(0., |w| w.at.center().y - a.center().y) * k;
        let mid = a.center() + vec2(away(x, pitch, rest), y);
        let b = Rect::from_center_size(mid, vec2(size, size));
        ui.opacity = show;
        self.art.tilt = Some(vec2(0., -0.62 * x.min(1.) * (1. - 0.85 * awake * still)));
        self.cover_shaded(ui, b, &next.art, 0.5 * still * (1. - awake));
        self.art.tilt = None;
        let Some(w) = waiting else { return };
        let words = shown * look::smooth(x * 4. - 3.) * page;
        if words < 0.004 {
            return;
        }
        // The caption follows its cover and leaves first.
        // A cover that turns away gets narrower, and its caption stays with it.
        let left = w.at.left() + w.at.width() * (0.13 - 0.16 * awake);
        let line = |y: f32, h: f32| rect(left, w.at.bottom() + y + 4. * awake, w.at.right() + 18. - left, h);
        ui.opacity = words * (0.72 + 0.28 * awake);
        let label = if due > 0.5 {
            format!("{}  ·  {}", tr("Up next"), format_ms(w.left_ms))
        } else {
            tr("Up next").to_owned()
        };
        let calm = MUTED.lerp(accent_color(), due);
        text(ui, line(16., 18.), &label, 12., Weight::Semibold, calm);
        let age = look::entrance(ui.ctx, ("stage-next", &next.uri));
        let title = Color::white(0.86).lerp(WHITE, awake);
        look::rise(ui, line(34., 22.), &next.title, 14., Weight::Semibold, title, age, false, 1.);
    }
    /// Moves the row with the pointer and lets it go with its speed.
    fn swipe(&mut self, ui: &mut Ui, r: &Response) {
        let now = ui.ctx.time;
        let dt = ui.ctx.dt.max(1e-3);
        let still = self.extra.reduce;
        let pressed = ui.ctx.input.press_origin.x;
        let c = &mut self.v.stage.carousel;
        if r.pressed {
            c.grabbed = c.at.value;
            c.moved = false;
            c.speed = 0.;
        }
        let Some(p) = r.pointer else { return };
        let way = p.x - pressed;
        if r.held && !still {
            if !c.moved && way.abs() > 6. {
                c.moved = true;
                // Start from here, so nothing jumps by the threshold.
                c.grabbed -= way;
            }
            if c.moved {
                let to = c.grabbed + way;
                c.speed += ((to - c.at.value) / dt - c.speed) * (dt * 22.).min(1.);
                c.at = rust_glass::animation::Spring::new(to);
                ui.ctx.cursor = rust_glass::context::Cursor::Grab;
            }
        }
        if r.released && c.moved {
            c.moved = false;
            c.at.velocity = c.speed.clamp(-6000., 6000.);
            let step = swipe(c.at.value, c.speed, c.pitch);
            c.heading = step;
            c.since = now;
            ui.ctx.request_repaint();
            if step != 0 {
                self.skip(step);
            }
        } else if r.clicked() {
            self.toggle()
        }
    }
    fn artwork(
        &mut self,
        ui: &mut Ui,
        a: Rect,
        song: &Track,
        alpha: f32,
        interactive: bool,
        turn: f32,
        fx: ArtFx,
    ) {
        let playing = self.audio.is_playing();
        let canvas = self.extra.canvas
            && self.movie.available == Some(true)
            && self.movie.uri == song.uri
            && song.uri.starts_with("spotify:track:")
            && !ui.ctx.software_renderer();
        let video = canvas && !self.movie.frames.is_empty();
        let lift = ui
            .ctx
            .animate_bool(ui.make_id("lift"), playing, Tuning::new(0.46, 0.76));
        let show = ui
            .ctx
            .animate_bool(ui.make_id("film"), video, Tuning::new(0.44, 0.94))
            .clamp(0., 1.);
        let small = 1. - smoothed(a.width());
        let z = a.width()
            * (0.94 + lift * 0.06 + 0.06 * (1. - lift) * small)
            * (1. - 0.16 * (-fx.side).clamp(0., 1.))
            * fx.size;
        // It breathes with the bass and leans towards the pointer.
        let bass = self.v.beat.level(0) * self.v.beat.life;
        let breath = ui
            .ctx
            .animate(ui.make_id("breath"), bass, Tuning::new(0.20, 0.9))
            .clamp(0., 1.);
        let z = z * (1. + 0.014 * breath);
        let mid = a.center() + vec2(fx.shift_x, 0.);
        let b = Rect::from_center_size(mid, vec2(z, z));
        let page_alpha = ui.opacity;
        ui.opacity = page_alpha * alpha * look::ease_out((1. - fx.side.abs()) * 1.6);
        let lean = match ui.ctx.input.pointer {
            Some(p) if interactive && b.contains(p) && !self.extra.reduce => {
                let v = (p - b.center()) / (z * 0.5);
                vec2(0.13 * v.y, 0.13 * v.x)
            }
            _ => vec2(0., 0.),
        };
        let soft = Tuning::new(0.38, 0.86);
        let lean = ui.ctx.animate_vec2(ui.make_id("lean"), lean, soft).value();
        if !video || show < 1. {
            let opacity = ui.opacity;
            if video {
                ui.opacity *= 1. - show
            }
            let cb = b.scale_from_center(1. - 0.24 * show, 1. - 0.24 * show);
            if song.narration.is_some() {
                dj::artwork(ui, cb, &self.audio);
            } else {
                let glow = song.color.or_else(|| self.art.color(&song.art));
                if let Some(c) = glow.filter(|_| breath > 0.01 && show < 0.5) {
                    // The light behind it answers the bass.
                    let c = Color::hex(c).lerp(WHITE, 0.15).fade(0.34 * breath);
                    ui.painter().shadow_around(cb.expand(6.), look::cover_corner(cb.width()), 46., c, cb.shrink(cb.width() * 0.16));
                }
                self.art.tilt = Some(lean + vec2(0., turn - 0.62 * fx.side));
                self.cover(ui, cb, &song.art, false, Icon::Music);
                self.art.tilt = None;
            }
            ui.opacity = opacity
        }
        let active = if video {
            // A portrait film: a little taller than the cover it replaces.
            let tall = 1.24;
            let v = b.scale_from_center(tall * worker::VW as f32 / worker::VH as f32, tall);
            let opacity = ui.opacity;
            ui.opacity *= show;
            let mut p = ui.painter();
            p.shadow(v, look::PANEL, 25., Color::black(0.48));
            self.movie.draw(ui, v, look::PANEL, playing);
            ui.painter().stroke(v, look::PANEL, 1., Color::white(0.12));
            ui.opacity = opacity;
            v
        } else {
            b
        };
        ui.opacity = page_alpha;
        if interactive {
            self.v
                .right_targets
                .push((active, Menu::track(song.clone(), None)));
            let id = ui.make_id("toggle");
            let r = ui.interact(id, active, Sense::Drag);
            if r.hovered && !r.held {
                ui.ctx.cursor = rust_glass::context::Cursor::Pointer
            }
            ui.ctx.focusable(id);
            if let Some(n) = ui.access(id, rust_glass::accessibility::Role::Button, active) {
                n.label(tr("Play or pause"));
            }
            self.swipe(ui, &r);
            if r.secondary_clicked {
                self.popup(ui.ctx, Menu::track(song.clone(), None))
            }
        }
    }
    fn cards(&mut self, ui: &mut Ui, a: Rect, song: &Track, spacer: f32) {
        let col = a.width().min(1120.);
        let (layer, id, clip, mask, opacity, surface) =
            (ui.layer, ui.id, ui.clip, ui.mask, ui.opacity, ui.surface);
        let mut dui = Ui::new(ui.ctx, layer, id, a);
        dui.clip = clip;
        dui.mask = mask;
        dui.opacity = opacity;
        dui.surface = surface;
        ScrollArea::new()
            .id("now")
            .height(a.height())
            .content_width(col)
            .fade(10., 32.)
            .show(&mut dui, |ui| {
                ui.spacing = 0.;
                ui.space(spacer);
                let cards = self.details_cards(ui, song);
                // Always enough to fold the cover away completely.
                ui.space((a.height() - scene::DOCK - cards).max(34.));
            });
    }
    fn details_cards(&mut self, ui: &mut Ui, song: &Track) -> f32 {
        let col = ui.available_width();
        let about_key = song
            .artists
            .iter()
            .map(|a| a.uri.as_str())
            .find(|u| u.starts_with("spotify:artist:"))
            .map(Route::item);
        if let Some(key) = &about_key {
            self.ensure(key);
        }
        let about = about_key.as_ref().and_then(|k| self.pages.get(k).cloned());
        let artist = song
            .artists
            .iter()
            .find(|a| a.uri.starts_with("spotify:artist:"))
            .or_else(|| song.artists.first());
        let gap: f32 = 16.;
        let credits_h: f32 = 36. + 34. + song.artists.len().max(1) as f32 * 54.;
        let about_w = if col >= 860. { (col - gap) * 0.49 } else { col };
        let bio = match about.as_deref() {
            Some(Page::Artist(p)) => strip_html(&p.bio),
            _ => String::new(),
        };
        let preview = if bio.chars().count() > 240 {
            ellipsize(&bio, 240)
        } else {
            bio
        };
        let bio_h = if preview.is_empty() {
            0.
        } else {
            ui.layout_text(
                &preview,
                &TextStyle::new(14.).wrap((about_w - 36.).max(10.)),
            )
            .size
            .y
        };
        let about_h: f32 = if bio_h > 0. { 334. + bio_h } else { 334. };
        ui.spacing = 0.;
        if col >= 860. {
            let left_w = about_w;
            let right_w = col - gap - left_w;
            let row_h = about_h.max(credits_h);
            let grid = ui.allocate(vec2(col, row_h));
            let left = rect(grid.left(), grid.top(), left_w, row_h);
            let top = rect(grid.left() + left_w + gap, grid.top(), right_w, credits_h);
            self.about_card(ui, left, song, artist, about.as_deref());
            self.stage_credits(ui, top, song);
            row_h
        } else {
            let a = ui.allocate(vec2(col, about_h));
            self.about_card(ui, a, song, artist, about.as_deref());
            ui.space(gap);
            let c = ui.allocate(vec2(col, credits_h));
            self.stage_credits(ui, c, song);
            about_h + credits_h + gap
        }
    }
    fn about_card(
        &mut self,
        ui: &mut Ui,
        card: Rect,
        song: &Track,
        artist: Option<&ArtistRef>,
        page: Option<&Page>,
    ) {
        card_bg(ui, card);
        let detail = match page {
            Some(Page::Artist(p)) => Some(p),
            _ => None,
        };
        let (open_r, hover) = hit(
            ui,
            ("about-open", &song.uri),
            card,
            tr("Open artist details"),
        );
        if hover > 0.01 {
            ui.painter().fill(card, look::SHEET, Color::white(0.035 * hover));
        }
        let mut open_uri: Option<String> = None;
        ui.in_rect(("about", &song.uri), card.shrink(18.), |ui| {
            ui.spacing = 4.;
            let w = ui.available_width();
            if let Some(p) = detail {
                open_uri = Some(p.uri.clone());
                let img = ui.allocate(vec2(w, 190.));
                let art = if p.header_art.sources.is_empty() {
                    &p.art
                } else {
                    &p.header_art
                };
                self.cover(ui, img, art, false, Icon::User);
                ui.space(8.);
                let b = row(ui, 40.);
                let name_a = sub(b, 0., 0., (b.width() - 112.).max(80.), 40.);
                let name_w = ui
                    .ctx
                    .measure(&p.name, 22., Weight::Bold)
                    .x
                    .min(name_a.width());
                text(ui, name_a, &p.name, 22., Weight::Bold, WHITE);
                if p.verified && name_w + 26. <= name_a.width() {
                    verified_badge(
                        ui,
                        vec2(name_a.left() + name_w + 13., name_a.center().y),
                        20.,
                    );
                }
                let on = self.saved(&p.uri);
                if pill(
                    ui,
                    ("about-follow", &p.uri),
                    sub(b, b.width() - 104., 2., 104., 36.),
                    if on { tr("Following") } else { tr("Follow") },
                    None,
                    on,
                ) {
                    self.change(
                        ui.ctx,
                        Change::Save(
                            LibraryItem {
                                name: p.name.clone(),
                                uri: p.uri.clone(),
                                kind: LibraryKind::Artist,
                                art: p.art.clone(),
                                ..Default::default()
                            },
                            !on,
                        ),
                    );
                }
                let l = row(ui, 20.);
                text(
                    ui,
                    l,
                    &tf(
                        "{count} monthly listeners",
                        &[("count", &format_count(p.monthly_listeners))],
                    ),
                    13.5,
                    Weight::Medium,
                    MUTED,
                );
                let bio = strip_html(&p.bio);
                let preview = if bio.chars().count() > 240 {
                    ellipsize(&bio, 240)
                } else {
                    bio
                };
                if !preview.is_empty() {
                    ui.styled_text(&preview, TextStyle::new(14.).wrap(w), MUTED);
                    let rb = row(ui, 20.);
                    text(ui, rb, tr("Read more"), 13.5, Weight::Semibold, accent_color());
                }
            } else {
                open_uri = artist
                    .filter(|a| a.uri.starts_with("spotify:artist:"))
                    .map(|a| a.uri.clone());
                let img = ui.allocate(vec2(w, 190.));
                self.cover(ui, img, &song.art, false, Icon::User);
                ui.space(8.);
                let b = row(ui, 40.);
                text(
                    ui,
                    b,
                    artist.map(|a| a.name.as_str()).unwrap_or(tr("Artist")),
                    22.,
                    Weight::Bold,
                    WHITE,
                );
                let l = row(ui, 24.);
                text(
                    ui,
                    l,
                    if artist.is_some() {
                        tr("Loading artist details…")
                    } else {
                        tr("No artist details available")
                    },
                    13.5,
                    Weight::Medium,
                    MUTED,
                );
            }
        });
        if open_r.clicked() {
            if let Some(uri) = open_uri {
                self.open_artist_modal(&uri, ui.ctx.time);
            }
        }
    }
    fn stage_credits(&mut self, ui: &mut Ui, card: Rect, song: &Track) {
        card_bg(ui, card);
        ui.in_rect(("credits", &song.uri), card.shrink(18.), |ui| {
            ui.spacing = 4.;
            let h = row(ui, 34.);
            text(ui, h, tr("Credits"), 20., Weight::Bold, WHITE);
            if song.artists.is_empty() {
                let b = row(ui, 54.);
                text(
                    ui,
                    sub(b, 0., 10., b.width(), 24.),
                    tr("No credits available"),
                    14.,
                    Weight::Regular,
                    MUTED,
                );
                return;
            }
            for (n, ar) in song.artists.iter().enumerate() {
                let b = row(ui, 50.);
                let tw = (b.width() - 106.).max(80.);
                let name_a = sub(b, 0., 4., tw, 22.);
                let role = if n == 0 {
                    tr("Main artist")
                } else {
                    tr("Featured artist")
                };
                if !ar.uri.is_empty() {
                    let link_w = ui
                        .ctx
                        .measure(&ar.name, 15.5, Weight::Semibold)
                        .x
                        .min(name_a.width());
                    self.v.right_targets.push((
                        rect(name_a.left(), name_a.top(), link_w, name_a.height()),
                        Menu::artist(ar.clone()),
                    ));
                    let (clicked, secondary) = link_text_ex(
                        ui,
                        ("credit-artist", n),
                        name_a,
                        &ar.name,
                        15.5,
                        Weight::Semibold,
                        WHITE,
                    );
                    if secondary {
                        self.popup(ui.ctx, Menu::artist(ar.clone()));
                    } else if clicked {
                        self.v.expanded = false;
                        self.open(ui.ctx, &ar.uri);
                    }
                } else {
                    text(ui, name_a, &ar.name, 15.5, Weight::Semibold, WHITE);
                }
                text(
                    ui,
                    sub(b, 0., 28., tw, 18.),
                    role,
                    12.5,
                    Weight::Regular,
                    MUTED,
                );
                if !ar.uri.is_empty() {
                    let on = self.saved(&ar.uri);
                    if pill(
                        ui,
                        ("credit-follow", n),
                        sub(b, b.width() - 100., 7., 100., 34.),
                        if on { tr("Following") } else { tr("Follow") },
                        None,
                        on,
                    ) {
                        self.change(
                            ui.ctx,
                            Change::Save(
                                LibraryItem {
                                    name: ar.name.clone(),
                                    uri: ar.uri.clone(),
                                    kind: LibraryKind::Artist,
                                    ..Default::default()
                                },
                                !on,
                            ),
                        );
                    }
                }
            }
        });
    }
}

impl Desk {
    /// The Canvas of the current track when it has one and it is wanted, otherwise its cover.
    pub fn now_art(&mut self, ui: &mut Ui, a: Rect) {
        let video = self.extra.canvas && !self.movie.frames.is_empty() && self.audio.now_playing.as_ref().is_some_and(|t| t.uri == self.movie.uri);
        if video {
            let clip = Rect::from_center_size(a.center(), vec2(a.height() * worker::VW as f32 / worker::VH as f32, a.height()));
            ui.painter().shadow(clip, 30., 25., Color::black(0.48));
            self.movie.draw(ui, clip, 30., self.audio.is_playing())
        } else {
            self.now_cover(ui, a)
        }
    }
    /// Everything about the current song: its cover, the people behind it, what comes next.
    pub fn details(&mut self, ui: &mut Ui) {
        let Some(song) = self.audio.now_playing.clone() else {
            state(ui, Icon::Music, tr("Nothing playing"), tr("Details appear when a song plays"), None);
            return;
        };
        let lead = song.artists.iter().find(|a| a.uri.starts_with("spotify:artist:")).map(|a| Route::item(&a.uri));
        if let Some(r) = &lead {
            self.ensure(r)
        }
        ScrollArea::new().id("about").fade(8., 22.).show(ui, |ui| {
            ui.spacing = 0.;
            let w = ui.available_width();
            let a = row(ui, w);
            self.now_art(ui, a);
            if hit(ui, "show", a, tr("Expand player")).0.clicked() {
                self.expand_player()
            }
            ui.space(16.);
            let l = clamp(ui, if song.title.is_empty() { tr("Untitled") } else { &song.title }, 20., Weight::Bold, w - 40., 2);
            let a = row(ui, l.size.y);
            ui.painter().text(a.min, &l, WHITE);
            self.heart(ui, "like", sub(a, w - 34., a.height() * 0.5 - 17., 34., 34.), &song, 1.);
            let a = row(ui, 24.);
            let a = if song.explicit {
                explicit_badge(ui, sub(a, 0., 0., 17., a.height()));
                sub(a, 24., 0., (a.width() - 24.).max(0.), a.height())
            } else {
                a
            };
            self.artist_line(ui, ui.make_id("by"), a, &song, 14.);
            if let Some(Page::Artist(p)) = lead.and_then(|r| self.pages.get(&r).cloned()).as_deref() {
                self.about(ui, p)
            }
            if song.artists.len() > 1 || song.uri.starts_with("spotify:track:") {
                ui.space(24.);
                self.people(ui, &song)
            }
            // The queue of the Apple Music version tells that.
            if let Some(item) = self.audio.upcoming.first().filter(|_| !css::apple()).cloned() {
                ui.space(24.);
                section_title(ui, tr("Next"));
                ui.space(4.);
                let b = row(ui, 56.);
                let (r, h) = hit(ui, "next", b, &item.track.title);
                ui.painter().fill(b, 12., Color::white(0.08 * h));
                self.cover(ui, sub(b, 4., 4., 48., 48.), &item.track.art, false, Icon::Music);
                text(ui, sub(b, 64., 7., w - 72., 22.), &item.track.title, 14., Weight::Semibold, WHITE);
                let artist_x = if item.track.explicit {
                    64. + explicit_badge(ui, sub(b, 64., 29., 17., 18.))
                } else {
                    64.
                };
                text(ui, sub(b, artist_x, 29., (w - artist_x - 8.).max(10.), 18.), i18n::label(&item.track.artist_names), 13.5, Weight::Regular, MUTED);
                if r.clicked() {
                    self.play_next_up(ui.ctx, 0)
                }
            }
            ui.space(12.)
        })
    }
    fn about(&mut self, ui: &mut Ui, p: &ArtistPage) {
        ui.space(24.);
        section_title(ui, tr("About the artist"));
        ui.space(8.);
        let w = ui.available_width();
        let on = self.saved(&p.uri);
        let label = if on { tr("Following|done") } else { tr("Follow") };
        let follow = ui.ctx.measure(label, 13., Weight::Semibold).x + 26.;
        // The button goes below when the name needs its place.
        let below = ui.ctx.measure(&p.name, 16., Weight::Semibold).x + 1. > w - 76. - follow;
        let b = row(ui, if below { 92. } else { 56. });
        let pic = sub(b, 0., 0., 56., 56.);
        self.cover(ui, pic, &p.art, true, Icon::User);
        let name = sub(b, 68., 5., if below { w - 68. } else { w - 76. - follow }, 22.);
        let (open, menu) = link_text_ex(ui, "artist", name, &p.name, 16., Weight::Semibold, WHITE);
        if open {
            self.v.expanded = false;
            self.open(ui.ctx, &p.uri)
        } else if menu {
            self.popup(ui.ctx, Menu::artist(ArtistRef { uri: p.uri.clone(), name: p.name.clone() }))
        }
        let listeners = tf("{count} monthly listeners", &[("count", &format_count(p.monthly_listeners))]);
        text_snug(ui, sub(b, 68., 33., w - 68., 18.), &listeners, 12.5, Weight::Regular, MUTED);
        let follow = if below { sub(b, 68., 60., follow, 30.) } else { sub(b, w - follow, 1., follow, 30.) };
        if chip(ui, "follow", follow, label, 13., false) {
            let item = LibraryItem { name: p.name.clone(), uri: p.uri.clone(), kind: LibraryKind::Artist, art: p.art.clone(), ..Default::default() };
            self.change(ui.ctx, Change::Save(item, !on))
        }
        let bio = strip_html(&p.bio);
        if !bio.is_empty() {
            ui.space(10.);
            let l = clamp(ui, &bio, 13.5, Weight::Regular, w, 4);
            let a = row(ui, l.size.y);
            ui.painter().text(a.min, &l, MUTED)
        }
        let a = row(ui, 26.);
        if link_text_ex(ui, "read", a, tr("Read more"), 13., Weight::Semibold, WHITE).0 {
            self.open_artist_modal(&p.uri, ui.ctx.time)
        }
    }
    pub fn people(&mut self, ui: &mut Ui, song: &Track) {
        let a = row(ui, 32.);
        text(ui, a, tr("Credits"), if css::spotify() { 16. } else { section_size() }, Weight::Bold, WHITE);
        for (n, a) in song.artists.iter().enumerate() {
            let b = row(ui, 44.);
            let name = sub(b, 0., 4., b.width(), 20.);
            if a.uri.is_empty() {
                text(ui, name, &a.name, 14., Weight::Semibold, WHITE)
            } else {
                let (open, menu) = link_text_ex(ui, ("credit", n), name, &a.name, 14., Weight::Semibold, WHITE);
                if open {
                    self.v.expanded = false;
                    self.open(ui.ctx, &a.uri)
                } else if menu {
                    self.popup(ui.ctx, Menu::artist(a.clone()))
                }
            }
            text(ui, sub(b, 0., 24., b.width(), 18.), if n == 0 { tr("Main artist") } else { tr("Featured artist") }, 12.5, Weight::Regular, MUTED)
        }
        if song.uri.starts_with("spotify:track:") {
            let a = row(ui, 26.);
            if link_text_ex(ui, "all-credits", a, tr("All credits"), 13., Weight::Semibold, WHITE).0 {
                self.open_credits(ui.ctx, song.clone())
            }
        }
    }
}

#[test]
fn a_swipe_needs_distance_or_speed() {
    assert_eq!(swipe(-20., 0., 500.), 0);
    assert_eq!(swipe(-200., 0., 500.), 1);
    assert_eq!(swipe(200., 0., 500.), -1);
    // A short flick is enough, a throw back cancels.
    assert_eq!(swipe(-40., -1800., 500.), 1);
    assert_eq!(swipe(-200., 1500., 500.), 0);
}

#[test]
fn covers_follow_the_pointer_and_end_where_the_next_one_waits() {
    let (pitch, rest) = (480., 900.);
    assert_eq!(away(-0.5, pitch, rest), -240.);
    assert!((away(0.1, pitch, rest) - 48.).abs() < 1.);
    assert_eq!(away(1., pitch, rest), rest);
    let steps: Vec<f32> = (0..60).map(|i| away(i as f32 / 30., pitch, rest)).collect();
    assert!(steps.windows(2).all(|w| w[1] > w[0]));
}

#[test]
fn a_new_song_does_not_move_the_covers() {
    let mut c = Carousel {
        pitch: 500.,
        ..Default::default()
    };
    c.at = rust_glass::animation::Spring::new(-430.);
    c.at.velocity = -900.;
    c.renumber(1., Some(ImageSet::default()));
    // The old cover is one step to the left of the new one: where it was.
    assert_eq!(c.at.value - c.pitch, -430.);
    assert_eq!(c.at.velocity, -900.);
    assert!(c.sides[0].is_some());
}
