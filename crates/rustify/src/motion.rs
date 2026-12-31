//! Motion that several places share: what comes in one after the other, words that roll when they
//! change, and the moment between two looks of the window. All of it can be interrupted, and nothing
//! asks for a frame once it has arrived.
use super::*;
use rust_glass::context::Order;
use stage::phase;
use std::{hash::Hash, rc::Rc};

/// When something came on screen. It starts again with another `what`, and after it was away.
pub fn since(ctx: &mut Context, id: Id, what: impl Hash) -> f64 {
    let what = Id::new(what);
    let old: Option<(Id, f64, u64)> = ctx.try_get(id);
    let at = old.filter(|(w, _, frame)| *w == what && frame + 1 >= ctx.frame).map_or(ctx.time, |o| o.1);
    let frame = ctx.frame;
    ctx.set(id, (what, at, frame));
    at
}
/// How far the `n`th of several things has come in, from 0 to 1. Those far down do not wait longer.
pub fn arrived(ctx: &mut Context, since: f64, n: usize) -> f32 {
    if ctx.theme.reduce_motion {
        return 1.
    }
    let t = phase(ctx.time, since + n.min(14) as f64 * 0.02, 0.36);
    if t < 1. {
        ctx.request_repaint()
    }
    t
}
/// Seconds since `what` last changed, or nothing while it is the first one that is shown.
pub fn changed(ctx: &mut Context, id: Id, what: impl Hash, takes: f64) -> f32 {
    let what = Id::new(what);
    let (old, at): (Id, f64) = ctx.try_get(id).unwrap_or((what, f64::NEG_INFINITY));
    let at = if old == what { at } else { ctx.time };
    ctx.set(id, (what, at));
    if ctx.theme.reduce_motion {
        return 1.
    }
    let t = phase(ctx.time, at, takes);
    if t < 1. {
        ctx.request_repaint()
    }
    t
}
/// How far the song on a card has come. It plays while the pointer is on the card.
pub fn plays(ui: &mut Ui, id: Id, h: f32) -> f32 {
    let id = id.with("plays");
    let mut at: f32 = ui.ctx.try_get(id).unwrap_or(0.42);
    if h > 0.01 && !ui.ctx.theme.reduce_motion {
        at = (at + ui.ctx.dt * h / 5.).fract();
        ui.ctx.request_repaint()
    }
    ui.ctx.set(id, at);
    at
}
#[derive(Clone)]
struct Rolled {
    now: Rc<str>,
    order: i32,
    old: Rc<str>,
    up: f32,
    at: f64,
}
/// A line that rolls to its new words: upwards when `order` grows, and downwards when it falls.
pub fn roll(ui: &mut Ui, id: Id, a: Rect, s: &str, order: i32, size: f32, weight: Weight, c: Color, mid: bool) {
    let still = |ui: &mut Ui| if mid { center(ui, a, s, size, weight, c) } else { text(ui, a, s, size, weight, c) };
    rolled(ui, id, a, s, order, size, weight, c, mid, still)
}
/// [`roll`] that leaves the line to `still` while nothing rolls.
#[allow(clippy::too_many_arguments)]
pub fn roll_or(ui: &mut Ui, id: Id, a: Rect, s: &str, order: i32, size: f32, weight: Weight, c: Color, still: impl FnOnce(&mut Ui)) {
    rolled(ui, id, a, s, order, size, weight, c, false, still)
}
#[allow(clippy::too_many_arguments)]
fn rolled(ui: &mut Ui, id: Id, a: Rect, s: &str, order: i32, size: f32, weight: Weight, c: Color, mid: bool, still: impl FnOnce(&mut Ui)) {
    let now = ui.ctx.time;
    let mut r = ui.ctx.try_get::<Rolled>(id).unwrap_or_else(|| Rolled { now: s.into(), order, old: "".into(), up: 1., at: f64::NEG_INFINITY });
    if *r.now != *s {
        r = Rolled { old: r.now, now: s.into(), up: if order < r.order { -1. } else { 1. }, order, at: now };
    }
    let t = if ui.ctx.theme.reduce_motion { 1. } else { phase(now, r.at, 0.3) };
    let (old, up) = (r.old.clone(), r.up);
    ui.ctx.set(id, r);
    let draw = |ui: &mut Ui, a: Rect, s: &str| if mid { center(ui, a, s, size, weight, c) } else { text(ui, a, s, size, weight, c) };
    if t >= 1. {
        return still(ui);
    }
    ui.ctx.request_repaint();
    let (clip, opacity, way) = (ui.clip, ui.opacity, size * 0.9 * up);
    ui.clip = clip.intersect(a);
    ui.opacity = opacity * (1. - t).powi(2);
    draw(ui, a.translate(vec2(0., -way * t)), &old);
    ui.opacity = opacity * t;
    draw(ui, a.translate(vec2(0., way * (1. - t))), s);
    (ui.clip, ui.opacity) = (clip, opacity)
}

/// What covers the window while it changes its look: the next one's ground, and on it the bars of an
/// equalizer that play a moment and gather in a point.
#[derive(Clone)]
struct Curtain {
    name: Rc<str>,
    ground: Color,
    accent: Color,
    at: f64,
}
/// How long the ground needs to come and to go, and how long the bars play in between.
const COMES: f64 = 0.17;
const PLAYS: f64 = 0.86;
const LEAVES: f64 = 0.30;
/// The bars, and the time one of them is behind the one before.
const BARS: usize = 5;
const BEHIND: f32 = 0.085;

fn curtain_id() -> Id {
    Id::new("curtain")
}
fn curtain(ctx: &mut Context) -> Option<Curtain> {
    ctx.try_get::<Option<Curtain>>(curtain_id()).flatten()
}
/// Covers the window for about a second. [`covered`] tells when what is below can change.
pub fn load(ctx: &mut Context, name: &str, ground: Color, accent: Color) {
    if ctx.theme.reduce_motion {
        return;
    }
    let at = ctx.time;
    ctx.set(curtain_id(), Some(Curtain { name: name.into(), ground: Color { a: 1., ..ground }, accent, at }));
    ctx.request_repaint()
}
/// Whether nothing of the window shows any more. It is also true when nothing is on its way.
pub fn covered(ctx: &mut Context) -> bool {
    curtain(ctx).is_none_or(|c| ctx.time - c.at >= COMES)
}
/// Draws it over everything else. Call this last.
pub fn draw_curtain(ctx: &mut Context) {
    let Some(c) = curtain(ctx) else { return };
    let id = curtain_id();
    let age = ctx.time - c.at;
    if age >= COMES + PLAYS + LEAVES {
        return ctx.set(id, None::<Curtain>)
    }
    let s = ctx.screen.expand(2.);
    let layer = ctx.layer(id, Order::Tooltip);
    // A press now would meet something that is about to go.
    ctx.interact(id.with("block"), s, Rect::EVERYTHING, layer, rust_glass::context::Sense::Click);
    let left = phase(ctx.time, c.at + COMES + PLAYS, LEAVES);
    let shown = phase(ctx.time, c.at, COMES) * (1. - left);
    let t = (age - COMES * 0.6).max(0.) as f32 / PLAYS as f32;
    let ink = if c.ground.luma() > 0.5 { Color::BLACK } else { Color::WHITE };
    let mid = s.center() - vec2(0., 10.);
    let mut ui = Ui::new(ctx, layer, id, s);
    ui.painter().fill(s, 0., c.ground.fade(shown));
    ui.opacity = shown;
    let mut p = ui.painter();
    for n in 0..BARS {
        let (x, tall, wide) = bar(n, t);
        let near = 1. - (n as f32 - 2.).abs() / 2.;
        p.fill(Rect::from_center_size(mid + vec2(x, 0.), vec2(wide, tall)), Corner::Capsule, c.accent.lerp(ink, 0.42 - 0.30 * near))
    }
    drop(p);
    let words = look::smooth(t * 4.) * (1. - look::smooth((t - 0.8) * 5.));
    let a = Rect::from_center_size(mid + vec2(0., 58. - 6. * look::smooth(t * 4.)), vec2(s.width() - 40., 24.));
    draw_text(&mut ui, a, &c.name, 14., Weight::Semibold, ink.fade(0.72 * words), true);
    ctx.request_repaint()
}
/// Where a bar stands from the middle, how tall it is and how wide, at `t` from 0 to 1.
fn bar(n: usize, t: f32) -> (f32, f32, f32) {
    const WIDE: f32 = 8.;
    let come = look::smooth((t - 0.05 - BEHIND * 0.6 * n as f32) / 0.16);
    // They gather one after the other from the outside.
    let far = n as f32 - 2.;
    let gather = look::smooth((t - 0.70 - 0.03 * (2. - far.abs())) / 0.24);
    let beat = (std::f32::consts::TAU * (1.55 * t - BEHIND * n as f32)).sin().max(-0.55) * 0.5 + 0.5;
    let tall = WIDE + (40. * beat) * come * (1. - gather);
    let wide = WIDE * come * (1. - 0.2 * gather);
    (far * 16. * (1. - gather), tall * come, wide)
}

#[test]
fn the_bars_come_from_nothing_and_end_in_one_point() {
    for n in 0..BARS {
        assert_eq!(bar(n, 0.).2, 0.);
        let (x, tall, wide) = bar(n, 1.);
        assert!(x.abs() < 0.01 && (tall - 8.).abs() < 0.01 && wide < 8., "{x} {tall} {wide}");
        // No jumps in between.
        let steps: Vec<_> = (0..=240).map(|i| bar(n, i as f32 / 240.)).collect();
        assert!(steps.windows(2).all(|w| (w[0].1 - w[1].1).abs() < 3.2 && (w[0].0 - w[1].0).abs() < 1.5));
    }
}

// ---- The pace of the Music version. The others keep the numbers they always had. ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// One page goes over into the next.
    Page,
    /// The panel on the right, and the page that makes room for it.
    Panel,
    /// The lines of the lyrics.
    Lyrics,
    /// Menus and lists.
    Menus,
    /// A cover appears once it has loaded.
    Covers,
    /// Rows of covers follow the wheel and the arrows.
    Shelves,
}

/// How many times as fast as in the other versions. What is large glides, and menus are there quickly.
pub fn speed(m: Move) -> f32 {
    if !css::apple() {
        return 1.;
    }
    match m {
        Move::Page => 1.5,
        Move::Panel => 0.8,
        Move::Lyrics => 0.75,
        Move::Menus => 1.25,
        Move::Covers => 0.7,
        Move::Shelves => 0.5,
    }
}
/// [`speed`] for what counts in the time of a frame.
pub fn rate(m: Move) -> f64 {
    speed(m).into()
}
/// How long something takes that takes `base` seconds in the other versions.
pub fn secs(m: Move, base: f64) -> f64 {
    base / rate(m)
}
pub fn tune(m: Move, base: Tuning) -> Tuning {
    base.paced(speed(m))
}

#[test]
fn only_music_has_a_pace_of_its_own() {
    for skin in [Skin::Glass, Skin::Spotify] {
        css::set_skin(skin);
        for m in [Move::Page, Move::Panel, Move::Lyrics, Move::Menus, Move::Covers, Move::Shelves] {
            assert_eq!((secs(m, 0.26), tune(m, Tuning::SMOOTH)), (0.26, Tuning::SMOOTH), "{m:?} in {skin:?}")
        }
    }
    css::set_skin(Skin::Apple);
    assert_eq!((secs(Move::Shelves, 0.3), tune(Move::Shelves, Tuning::new(0.17, 1.))), (0.6, Tuning::new(0.34, 1.)));
    css::set_skin(Skin::Glass)
}
