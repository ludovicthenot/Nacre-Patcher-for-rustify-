//! The look of the small player. At rest there is only the cover, the song and the bar of Nacre. The
//! controls rise out of frosted glass when the pointer comes, and the cover shrinks and flies to its
//! corner when the lyrics open or the window becomes flat.
use super::*;
use crate::motion;
use look::smooth;
use meter::{Look, Shape};
use rust_glass::{geometry::lerp, paint::Feather};
use std::f32::consts::TAU;

/// What the look needs beside the song itself.
pub struct Dress {
    pub bar: Look,
    pub shape: Shape,
    pub kick: f32,
    /// Nothing while the song cannot be liked.
    pub liked: Option<bool>,
    /// 1 for the next song and -1 for the one before.
    pub way: i32,
    /// Names the cover, so that the same one does not fly in again.
    pub sleeve: String,
    /// The cover out of focus, and the one of the song before.
    pub wall: Option<ImageId>,
    pub last: Option<ImageId>,
    pub tint: u32,
}

/// From this height on a flat window has room for the words and the controls.
const ROOMY: f32 = 136.;
/// Height of the player above the lyrics.
pub const HEAD: f32 = 104.;

/// Where everything is, for one shape of the window.
#[derive(Clone, Copy, Debug)]
pub struct Places {
    pub art: Rect,
    pub corner: f32,
    pub title: Rect,
    pub artist: Rect,
    /// Size of the title, and of the artist below.
    pub size: [f32; 2],
    /// How much of the words is seen. They make room for the controls in the flattest window.
    pub words: f32,
    pub bar: Rect,
    pub play: Vec2,
    pub disc: f32,
    /// From the play button to the ones beside it.
    pub step: f32,
    pub heart: Vec2,
    pub lyrics: Vec2,
    pub restore: Vec2,
    /// The speaker has no place in the flattest window. The wheel is there everywhere.
    pub speaker: Option<Vec2>,
}
impl Places {
    /// The window is the cover. `w` runs to 1 while the pointer is there.
    pub fn cover(a: Rect, w: f32) -> Self {
        const M: f32 = 18.;
        let (wide, tall) = (a.width(), a.height());
        let line = |up: f32, down: f32, h: f32, right: f32| sub(a, M, tall - lerp(up, down, w) - h * 0.5, wide - 2. * M - right * w, h);
        let y = a.bottom() - 40.;
        Self {
            art: a,
            corner: 0.,
            title: line(66., 136., 28., 40.),
            artist: line(43., 112., 20., 40.),
            size: [20., 13.5],
            words: 1.,
            bar: Rect::from_center_size(
                vec2(a.center().x, a.bottom() - lerp(19., 85., w)),
                vec2(wide - 2. * lerp(M, M + 38., w), 28.),
            ),
            play: vec2(a.center().x, y),
            disc: 46.,
            step: 50.,
            heart: vec2(a.right() - M - 12., a.bottom() - 125.),
            lyrics: vec2(a.right() - M - 12., y),
            restore: vec2(a.right() - 26., a.top() + 26.),
            speaker: Some(vec2(a.left() + M + 12., y)),
        }
    }
    /// The cover stands on the left and everything else beside it.
    pub fn side(a: Rect, w: f32) -> Self {
        let (wide, tall) = (a.width(), a.height());
        let roomy = tall >= ROOMY && wide - (tall - 28.).min(wide * 0.42) >= 298.;
        let inset = if roomy { 14. } else { 10. };
        let z = (tall - 2. * inset).min(wide * 0.42);
        // Six buttons need their room beside it.
        let z = if roomy { z } else { z.min((wide - 236.).max(48.)) };
        let art = sub(a, inset, (tall - z) * 0.5, z, z);
        let (x, r) = (art.right() + if roomy { 18. } else { 14. }, a.right() - 16.);
        let mid = a.center().y;
        let line = |cy: f32, h: f32, right: f32| rect(x, cy - h * 0.5, (r - x - right).max(1.), h);
        let bar = |cy: f32| {
            let pad = if r - x > 250. { 40. * w } else { 36. * w };
            Rect::from_center_size(vec2((x + r) * 0.5, cy), vec2((r - x - 2. * pad).max(1.), 28.))
        };
        let corner = 0.17 * z;
        if roomy {
            let up = |rest: f32, awake: f32| mid + lerp(rest, awake, w);
            let y = mid + 9.;
            return Self {
                art,
                corner,
                title: line(up(-26., -46.), 24., 36. * w),
                artist: line(up(-4., -24.), 18., 36. * w),
                size: [17., 13.],
                words: 1.,
                bar: bar(up(28., 48.)),
                play: vec2((x + r) * 0.5, y),
                disc: 40.,
                step: 44.,
                heart: vec2(r - 46., y),
                lyrics: vec2(r - 10., y),
                restore: vec2(r - 10., mid - 44.),
                speaker: Some(vec2(x + 10., y)),
            };
        }
        // Six places side by side: like, back, play, on, lyrics and the big window.
        let slot = |n: f32| vec2(x + (n + 0.5) * (r - x) / 6., mid - 13.);
        Self {
            art,
            corner,
            title: line(mid - 23. - 9. * w, 22., 0.),
            artist: line(mid - 3. - 9. * w, 18., 0.),
            size: [15., 12.5],
            words: 1. - smooth(w * 1.6),
            bar: bar(mid + 27.),
            play: slot(2.),
            disc: 36.,
            step: (r - x) / 6.,
            heart: slot(0.),
            lyrics: slot(4.),
            restore: slot(5.),
            speaker: None,
        }
    }
    /// Between the two, `k` of the way to the cover.
    fn mix(s: Self, c: Self, k: f32) -> Self {
        if k <= 0. {
            return s;
        }
        if k >= 1. {
            return c;
        }
        Self {
            art: s.art.lerp(&c.art, k),
            corner: lerp(s.corner, c.corner, k),
            title: s.title.lerp(&c.title, k),
            artist: s.artist.lerp(&c.artist, k),
            size: [0, 1].map(|n| lerp(s.size[n], c.size[n], k)),
            words: lerp(s.words, c.words, k),
            bar: s.bar.lerp(&c.bar, k),
            play: s.play.lerp(c.play, k),
            disc: lerp(s.disc, c.disc, k),
            step: lerp(s.step, c.step, k),
            heart: s.heart.lerp(c.heart, k),
            lyrics: s.lyrics.lerp(c.lyrics, k),
            restore: s.restore.lerp(c.restore, k),
            speaker: if k > 0.5 { c.speaker } else { s.speaker },
        }
    }
}
/// Whether a window of this size is a cover.
pub fn is_cover(a: Rect) -> bool {
    a.height() >= 220. && a.width() / a.height() <= 1.45
}

/// A sign without a button around it. A pale disc comes up under the pointer.
#[allow(clippy::too_many_arguments)]
fn sign(ui: &mut Ui, key: &str, at: Vec2, size: f32, i: Icon, label: &str, on: bool, enabled: bool, seen: f32) -> bool {
    ui.add_enabled(enabled, |ui| {
        let a = Rect::from_center_size(at, Vec2::splat(32.));
        let (r, h) = hit(ui, key, a, label);
        let d = press(ui, &r);
        let t = ui.ctx.animate_bool(r.id.with("on"), on, Tuning::SMOOTH).clamp(0., 1.);
        let click = look::since_click(ui.ctx, &r);
        let flip = look::since_flip(ui.ctx, r.id, on, click);
        if seen < 0.01 {
            return r.clicked();
        }
        let page = ui.opacity;
        ui.opacity = page * seen * if enabled { 1. } else { 0.35 };
        ui.painter().fill(a.shrink(2. * d), Corner::Capsule, Color::white(0.15 * h));
        let c = Color::white(lerp(0.86, 1., h));
        let lit = c.lerp(meter::bright(accent_color()), t);
        let size = size * (1. - 0.08 * d);
        match i {
            Icon::Heart if t < 0.01 && flip > 1. => gesture::alive(ui, r.id, r.hovered, f32::INFINITY, at, size, Icon::HeartOutline, c),
            Icon::Heart => touch::heart(ui, at, size, t, h, c, meter::bright(accent_color()), flip, on),
            Icon::Forward => touch::skip(ui, at, size, i, c, 1., click, h, d),
            Icon::Backward => touch::skip(ui, at, size, i, c, -1., click, h, d),
            _ if gesture::length(i) > 0. => gesture::alive(ui, r.id, r.hovered, flip.min(click), at, size, i, lit),
            _ => {
                let k = look::pop(ui.ctx, flip.min(click), 0.2);
                look::swap_icon(ui, r.id, at, size * k, i, lit)
            }
        }
        ui.opacity = page;
        if r.hovered {
            tooltip(ui.ctx, r.id, a, label)
        }
        r.clicked()
    })
}

/// One drop for the loop: a click sets its start, the next one its end, and the third lets go.
fn loop_drop(ui: &mut Ui, at: Vec2, s: &Snapshot, w: f32) -> Option<MiniAction> {
    use rustify_player::{AbRepeatAction as Act, MIN_AB_GAP_MS};
    let start = marker_start(s.ab);
    let end = s.ab.bounds().map(|(_, b)| b);
    let (label, act, can) = match (start, end) {
        (None, _) => (tr("Set loop start A").to_owned(), Act::SetStart, s.position_ms <= s.duration_ms.saturating_sub(MIN_AB_GAP_MS)),
        (Some(a), None) => (
            tr("Set loop end B (at least 0.5 s after A)").to_owned(),
            Act::SetEnd,
            s.position_ms >= a.saturating_add(MIN_AB_GAP_MS),
        ),
        (_, Some(b)) => (tf("Clear A–B repeat (B: {time})", &[("time", &format_ms(b))]), Act::Clear, true),
    };
    let set = [start.is_some(), end.is_some()];
    let seen = if set[0] { 1. } else { w };
    ui.add_enabled(can && s.ab_available, |ui| {
        let a = rect(at.x, at.y - 13., 46., 26.);
        let (r, h) = hit(ui, "mini-loop", a, &label);
        let d = press(ui, &r);
        let page = ui.opacity;
        ui.opacity = page * seen;
        let accent = meter::bright(accent_color());
        let mut p = ui.painter();
        p.fill(a.shrink(d), Corner::Capsule, Color::black(0.42 + 0.14 * h));
        let far = [a.left() + 14., a.right() - 14.];
        for (n, letter) in ["A", "B"].into_iter().enumerate() {
            let lit = ui.ctx.animate_bool(r.id.with(("lit", n)), set[n], Tuning::new(0.32, 0.7)).clamp(0., 1.2);
            let c = Rect::from_center_size(vec2(far[n], a.center().y), Vec2::splat(18. * lit));
            ui.painter().fill(c, Corner::Capsule, accent);
            let ink = Color::white(0.8).lerp(Color::black(0.86), lit.min(1.));
            center(ui, Rect::from_center_size(vec2(far[n], a.center().y), Vec2::splat(20.)), letter, 11., Weight::Bold, ink);
        }
        ui.opacity = page;
        if r.hovered {
            tooltip(ui.ctx, r.id, a, &label)
        }
        r.clicked().then_some(MiniAction::Ab(act))
    })
}

/// A line that rolls to its new words and glides to its end when it is too long.
fn line(ui: &mut Ui, key: &str, a: Rect, s: &str, order: i32, size: f32, weight: Weight, c: Color) {
    let id = ui.make_id(key);
    motion::roll_or(ui, id, a, s, order, size, weight, c, |ui| look::marquee(ui, a, s, size, weight, c));
    label_node(ui, key, a, s);
}

/// Draws the cover in `a`. The last one leaves to the side the new one does not come from.
fn sleeve(ui: &mut Ui, a: Rect, corner: f32, zoom: f32, d: &Dress, q: f32, artwork: &mut dyn FnMut(&mut Ui, Rect, bool) -> bool) {
    // One pixel over the edge of the window, so that nothing shines through there.
    let a = if corner < 0.5 { a.expand(1. / ui.ctx.pixels_per_point) } else { a };
    let old = ui.mask;
    ui.mask = ui.painter().add_mask(a, corner, false, Feather::default());
    let whole = a.expand(a.width() * 0.5 * (zoom - 1.));
    let way = d.way as f32;
    if q < 1. {
        let last = whole.translate(vec2(-way * 0.34 * a.width() * q, 0.));
        if artwork(ui, last, true) {
            ui.painter().fill(a, 0., Color::black(0.55 * q));
        } else {
            ui.painter().fill(a, 0., Color::hex(0x101014));
        }
        let x = way * a.width() * (1. - q);
        let new = whole.translate(vec2(x, 0.));
        // Its shadow falls on the one that leaves.
        let edge = if way > 0. { rect(a.left() + x - 26., a.top(), 26., a.height()) } else { rect(a.right() + x, a.top(), 26., a.height()) };
        let dark = [Color::black(0.), Color::black(0.4 * (1. - q))];
        let dark = if way > 0. { dark } else { [dark[1], dark[0]] };
        ui.painter().gradient(edge, 0., dark[0], dark[1], vec2(1., 0.));
        artwork(ui, new, false);
    } else {
        artwork(ui, whole, false);
    }
    ui.mask = old;
}

/// The part of a picture with the proportions of `a`.
fn filled(a: Rect) -> Rect {
    let k = a.width() / a.height().max(1.);
    if k > 1. { rect(0., (1. - 1. / k) * 0.5, 1., 1. / k) } else { rect((1. - k) * 0.5, 0., k, 1.) }
}

/// Everything behind the cover: its colours out of focus, dark enough for white words.
fn ground(ctx: &mut Context, glow: ImageId, d: &Dress, q: f32) {
    background_bleed(ctx, glow, glow_color(d.tint), 64.);
    let s = ctx.screen;
    let id = Id::new("mini-ground");
    let c = Color::hex(d.tint);
    let mut part = |n: &str, v: f32| ctx.animate(id.with(n), v, Tuning::new(0.6, 1.));
    let c = Color::rgb(part("r", c.r), part("g", c.g), part("b", c.b));
    let mut p = ctx.background();
    if let Some(wall) = d.wall {
        if let Some(last) = d.last.filter(|_| q < 1.) {
            p.image(s, 0., last, filled(s), WHITE);
        }
        p.image(s, 0., wall, filled(s), Color::white(q));
        p.fill(s, 0., Color::black(0.38));
    }
    p.gradient(s, 0., c.lerp(Color::BLACK, 0.5).fade(0.42), c.lerp(Color::BLACK, 0.86).fade(0.72), vec2(0.2, 1.));
}

pub fn draw(
    ctx: &mut Context, glow: ImageId, snapshot: &Snapshot, dress: &Dress,
    artwork: &mut dyn FnMut(&mut Ui, Rect, bool) -> bool,
) -> Option<MiniAction> {
    let escape = ctx.input.take_key(Key::Escape);
    let a = ctx.screen;
    let open = snapshot.lyrics.open;
    let mut action = None;
    // How far the cover of a new song has come in.
    let q = motion::changed(ctx, Id::new("mini-sleeve"), &dress.sleeve, 0.62);
    ground(ctx, glow, dress, q);

    // It wakes up for the pointer and for the keyboard, and stays awake while nothing plays.
    let woke = Id::new("mini-woke");
    if !ctx.input.keys.is_empty() {
        let now = ctx.time;
        ctx.set(woke, now)
    }
    let typed = ctx.time - ctx.try_get(woke).unwrap_or(f64::NEG_INFINITY);
    if typed < 4. {
        ctx.request_repaint_after(Duration::from_secs_f64(4.02 - typed))
    }
    let there = ctx.input.pointer.is_some_and(|p| a.contains(p));
    let awake = there || typed < 4. || !snapshot.playing && !snapshot.loading;
    let w = ctx.animate_bool(Id::new("mini-awake"), awake, Tuning::new(0.34, 1.)).clamp(0., 1.);
    // The cover flies to its corner when the lyrics open, and back when they close.
    let k = ctx.animate_bool(Id::new("mini-cover"), is_cover(a) && !open, Tuning::new(0.42, 1.)).clamp(0., 1.);
    let head = if open { sub(a, 0., 0., a.width(), HEAD.min(a.height())) } else { a };
    let full = if open { sub(a, 0., 0., a.width(), a.width().min(a.height())) } else { a };
    let l = Places::mix(Places::side(head, w), Places::cover(full, w), k);

    let id = Id::new("mini-player");
    let layer = ctx.layer(id, rust_glass::context::Order::Content);
    let mut ui = Ui::new(ctx, layer, id, a);
    let ui = &mut ui;
    // The window is moved by everything that is not a control.
    let hold = ui.interact(ui.make_id("mini-move"), a, Sense::Drag);
    let origin = ui.ctx.input.press_origin;
    if !chrome::OWN_FRAME && hold.held && hold.pointer.is_some_and(|p| (p - origin).length() > 3.) {
        action = Some(MiniAction::Move);
    }

    if k < 0.98 {
        ui.painter().shadow(l.art.translate(vec2(0., 5.)), l.corner, 18., Color::black(0.42 * (1. - k)));
    }
    let breath = if ui.ctx.theme.reduce_motion { 0. } else { 0.012 * dress.kick * k };
    sleeve(ui, l.art, l.corner, 1. + k * (0.045 * (1. - w) + breath), dress, q, artwork);
    if k > 0.01 {
        frost(ui, l.art, k, w, dress, q);
    }

    // ----- the song -----
    let order = ui.ctx.try_get::<i32>(id.with("order")).unwrap_or(0);
    let order = if ui.ctx.try_get::<String>(id.with("song")).is_some_and(|s| s != snapshot.track_key) { order + dress.way } else { order };
    ui.ctx.set(id.with("order"), order);
    ui.ctx.set(id.with("song"), snapshot.track_key.clone());
    let artist = if snapshot.loading { tr("Loading track…") } else { &snapshot.artist };
    let page = ui.opacity;
    // On its way the cover passes under the words. They are gone for that moment.
    let clear = smooth((2. * k - 1.).abs() * 1.5 - 0.5);
    ui.opacity = page * l.words * clear;
    if l.words > 0.01 {
        line(ui, "mini-title", l.title, &snapshot.title, order, l.size[0], Weight::Bold, WHITE);
        line(ui, "mini-artist", l.artist, artist, order, l.size[1], Weight::Medium, Color::white(0.74));
    }
    ui.opacity = page;

    // ----- the bar -----
    // It goes below the controls: at rest it is where they come, and a quick press is meant for them.
    ui.opacity = page * clear;
    action = seek(ui, &l, snapshot, dress, w).or(action);
    ui.opacity = page;

    // ----- the controls -----
    // They come one after the other from the middle, and all of them a little from below.
    let come = |n: f32| {
        let t = smooth(((w - 0.10 * n) / (1. - 0.10 * n).max(0.1)).clamp(0., 1.));
        (t, vec2(0., 13. * (1. - t)))
    };
    let volume = snapshot.volume.clamp(0., 1.);
    let mut give = 0.;
    if let Some(at) = l.speaker {
        let (seen, off) = come(2.);
        let (next, shift) = speaker(ui, at + off, l.play.x - l.step, volume, snapshot.can_volume, dress.kick, seen);
        give = shift;
        action = next.or(action);
    }
    let mid = l.play + vec2(give, 0.);
    let (seen, off) = come(1.);
    if sign(ui, "mini-previous", mid - vec2(l.step, 0.) + off, 21., Icon::Backward, tr("Previous"), false, snapshot.can_previous, seen) {
        action = Some(MiniAction::Previous)
    }
    if sign(ui, "mini-next", mid + vec2(l.step, 0.) + off, 21., Icon::Forward, tr("Next"), false, snapshot.can_next, seen) {
        action = Some(MiniAction::Next)
    }
    let (seen, off) = come(0.);
    ui.opacity = page * seen;
    let disc = Rect::from_center_size(mid + off, Vec2::splat(l.disc * (0.86 + 0.14 * seen)));
    if ui.add_enabled(snapshot.can_toggle, |ui| play_in(ui, "mini-play", disc, snapshot.playing || snapshot.loading, snapshot.loading, WHITE)) {
        action = Some(MiniAction::Toggle)
    }
    ui.opacity = page;
    let (seen, off) = come(2.);
    if let Some(on) = dress.liked {
        let label = if on { tr("Remove from Liked Songs") } else { tr("Add to Liked Songs") };
        if sign(ui, "mini-like", l.heart + off, 19., Icon::Heart, label, on, true, seen) {
            action = Some(MiniAction::Like)
        }
    }
    if sign(ui, "mini-lyrics-toggle", l.lyrics + off, 19., Icon::Lyrics, tr("Lyrics"), open, snapshot.has_track || open, seen) {
        action = Some(MiniAction::Lyrics)
    }
    let off = if k > 0.5 { -off } else { off };
    if k > 0.5 {
        let b = Rect::from_center_size(l.restore + off, Vec2::splat(32.));
        ui.painter().fill(b, Corner::Capsule, Color::black(0.34 * seen));
    }
    if sign(ui, "mini-restore", l.restore + off, 18., Icon::ArrowsOut, tr("Restore window"), false, true, seen) {
        action = Some(MiniAction::Restore)
    }
    if snapshot.ab_available && !open && is_cover(a) {
        action = loop_drop(ui, a.min + vec2(14., 26.) + off, snapshot, seen).or(action);
    }

    // The wheel turns the volume wherever nothing else scrolls.
    if snapshot.can_volume {
        let wheel = ui.scroll_wheel(ui.make_id("mini-wheel"), head, false, true);
        if wheel.y != 0. {
            action = Some(MiniAction::Volume((volume + wheel.y / 56. * 0.05).clamp(0., 1.)))
        }
        if l.speaker.is_none() {
            loudness(ui, l.art, l.corner, volume)
        }
    }

    if open && a.height() > HEAD + 60. {
        let page = Rect { min: vec2(a.left() + 20., a.top() + HEAD), max: vec2(a.right() - 20., a.bottom()) };
        action = words::panel(ui, page, snapshot).or(action);
    }
    action = corners(ui, a).or(action);
    if escape {
        return Some(if open { MiniAction::Lyrics } else { MiniAction::Restore });
    }
    action.or_else(|| keys(ctx, snapshot))
}

/// Glass over the lower part of the cover. It grows with the controls.
fn frost(ui: &mut Ui, art: Rect, k: f32, w: f32, d: &Dress, q: f32) {
    let bleed = 1. / ui.ctx.pixels_per_point;
    let b = art.expand(bleed);
    let tall = lerp(120., 212., w).min(art.height());
    let low = Rect { min: vec2(b.left(), b.bottom() - tall), max: b.max };
    let old = ui.mask;
    let page = ui.opacity;
    ui.opacity = page * k;
    if let Some(wall) = d.wall.filter(|_| w > 0.01) {
        ui.mask = ui.painter().add_mask(low, 0., false, Feather { top: tall * 0.55, ..Default::default() });
        if let Some(last) = d.last.filter(|_| q < 1.) {
            ui.painter().image(b, 0., last, filled(b), Color::white(w));
        }
        ui.painter().image(b, 0., wall, filled(b), Color::white(w * q));
        ui.mask = old;
    }
    ui.mask = ui.painter().add_mask(low, 0., false, Feather { top: tall * 0.62, ..Default::default() });
    ui.painter().gradient(low, 0., Color::black(lerp(0.20, 0.26, w)), Color::black(lerp(0.80, 0.66, w)), vec2(0., 1.));
    ui.mask = old;
    ui.opacity = page;
}

/// The speaker. Its line grows out of it while the hand is there, and the controls step aside: the
/// second value is by how much.
fn speaker(ui: &mut Ui, at: Vec2, until: f32, volume: f32, can: bool, kick: f32, seen: f32) -> (Option<MiniAction>, f32) {
    let mut action = None;
    let id = ui.make_id("mini-volume-open");
    let was: f32 = ui.ctx.try_get(id.with("t")).unwrap_or(0.);
    // What the controls give, and what was free already.
    let room = (until - 24. - at.x - 18.).max(24.);
    let give = 24f32;
    let track = rect(at.x + 17., at.y - 16., (room + give).min(150.), 32.);
    let (last, mut stirred) = ui.ctx.try_get::<(f32, f64)>(id.with("v")).unwrap_or((volume, f64::NEG_INFINITY));
    if (last - volume).abs() > 1e-4 {
        stirred = ui.ctx.time
    }
    ui.ctx.set(id.with("v"), (volume, stirred));
    let stir = ui.ctx.time - stirred < 0.9;
    if stir {
        ui.ctx.request_repaint_after(Duration::from_millis(60))
    }
    let held: bool = ui.ctx.try_get(id.with("held")).unwrap_or(false);
    let near = Rect { min: at - Vec2::splat(17.), max: vec2(if was > 0.3 { track.right() + 6. } else { at.x + 17. }, at.y + 17.) };
    let open = can && (held || stir || seen > 0.5 && ui.ctx.input.pointer.is_some_and(|p| near.contains(p)));
    let t = ui.ctx.animate_bool(id, open, Tuning::new(0.34, 1.)).clamp(0., 1.);
    ui.ctx.set(id.with("t"), t);
    let page = ui.opacity;
    ui.opacity = page * seen.max(t);
    let label = if volume == 0. { tr("Unmute  ·  M") } else { tr("Mute  ·  M") };
    if ui.add_enabled(can, |ui| touch::speaker(ui, "mini-mute", Rect::from_center_size(at, Vec2::splat(32.)), volume, kick, label)) {
        action = Some(MiniAction::Mute)
    }
    let mut v = volume;
    let b = Rect { min: track.min, max: vec2(track.left() + track.width().max(30.) * lerp(0.4, 1., t), track.bottom()) };
    let show = ui.ctx.animate_bool(id.with("value"), stir && t > 0.4, Tuning::new(0.30, 0.72));
    let ppp = ui.ctx.pixels_per_point;
    ui.opacity = page * smooth(t * 1.5 - 0.5);
    let thumb = std::cell::Cell::new(b.center());
    let swell = touch::Swell { near: t, stir: if stir { 1. } else { 0. }, beat: kick };
    ui.in_rect("mini-volume", b, |ui| {
        let r = ui.add_enabled(can, |ui| {
            ui.add(Slider::new(&mut v, 0.0..=1.0).scale(0.5).width(b.width()).track_with(&|p, line, px, lift| {
                thumb.set(vec2(px, line.center().y));
                swell.draw(p, line, px, lift, ppp);
                true
            }))
        });
        ui.ctx.access_label(r.id, tr("Volume"));
        ui.ctx.set(id.with("held"), r.held);
        if can && r.changed() {
            action = Some(MiniAction::Volume(v))
        }
    });
    swell.value(ui, thumb.get(), show, v);
    ui.opacity = page;
    (action, give * t)
}

/// In the flattest window the volume is told on the cover, as a ring.
fn loudness(ui: &mut Ui, art: Rect, corner: f32, volume: f32) {
    let id = ui.make_id("mini-loudness");
    let (last, mut at) = ui.ctx.try_get::<(f32, f64)>(id).unwrap_or((volume, f64::NEG_INFINITY));
    if (last - volume).abs() > 1e-4 {
        at = ui.ctx.time
    }
    ui.ctx.set(id, (volume, at));
    let on = ui.ctx.time - at < 1.1;
    if on {
        ui.ctx.request_repaint_after(Duration::from_millis(60))
    }
    let t = ui.ctx.animate_bool(id.with("t"), on, Tuning::new(0.26, 1.)).clamp(0., 1.);
    if t < 0.01 {
        return;
    }
    let turn = ui.ctx.animate(id.with("turn"), volume, Tuning::new(0.2, 1.));
    let page = ui.opacity;
    ui.opacity = page * t;
    let mut p = ui.painter();
    p.fill(art, corner, Color::black(0.55));
    let r = art.width() * lerp(0.24, 0.31, t);
    p.arc(art.center(), r, 4., 0., TAU, Color::white(0.2), Color::white(0.2));
    if turn > 0.004 {
        p.arc(art.center(), r, 4., -TAU * 0.25, TAU * turn.min(1.), WHITE, WHITE);
    }
    center(ui, art, &format!("{}", (volume * 100.).round()), 15., Weight::Bold, WHITE);
    ui.opacity = page;
}

/// The bar of Nacre with the design that was chosen, and the times that come with the pointer.
fn seek(ui: &mut Ui, l: &Places, s: &Snapshot, d: &Dress, w: f32) -> Option<MiniAction> {
    let duration = s.duration_ms;
    let can = s.can_seek && duration > 0;
    let mut action = None;
    // An old drag cannot move another song.
    let mem = ui.make_id(("mini-seek-preview", s.track_key.as_str(), duration));
    let dragged: Option<f32> = ui.ctx.get(mem);
    let moving = s.playing && d.kick >= 0.;
    let mut pos = playback::displayed_progress(s.position_ms, duration, dragged, moving);
    let b = l.bar;
    let lean = ui.make_id("mini-lean");
    let x = (pos * b.width()).round();
    let behind = ui.ctx.animate(lean, x, Tuning::new(0.34, 0.6));
    let over = ui.ctx.input.pointer.is_some_and(|p| b.contains(p));
    let near = ui.ctx.animate_bool(ui.make_id("mini-near"), over, Tuning::new(0.2, 1.));
    let look = Look { pull: (x - behind).clamp(-36., 36.), near, ..d.bar };
    ui.in_rect(("mini-seek", s.track_key.as_str()), b, |ui| {
        let r = ui.add_enabled(can, |ui| {
            ui.add(Slider::new(&mut pos, 0.0..=1.0).tracking().scale(0.5).width(b.width()).track_with(&|p, track, px, lift| {
                look.draw(p, track, px, lift, &d.shape);
                true
            }))
        });
        ui.ctx.access_label(r.id, tr("Playback position"));
        ui.ctx.set(mem, (can && r.held).then_some(pos));
        if can && (r.released || r.changed() && !r.held) {
            let target = (f64::from(pos.clamp(0., 1.)) * duration as f64).round() as u64;
            action = Some(MiniAction::Seek(target.min(duration)))
        }
    });
    if s.ab_available && duration > 0 {
        let x = |ms: u64| b.left() + b.width() * (ms.min(duration) as f64 / duration as f64) as f32;
        let c = meter::bright(accent_color());
        let start = marker_start(s.ab);
        let end = s.ab.bounds().map(|(_, b)| b);
        if let (Some(from), Some(to)) = (start, end) {
            ui.painter().fill(rect(x(from), b.top() + 1., (x(to) - x(from)).max(0.), 2.), 1., c.fade(0.7))
        }
        for at in [start, end].into_iter().flatten() {
            ui.painter().fill(rect(x(at) - 1.5, b.top() - 1., 3., 6.), 1.5, c)
        }
    }
    let shown = if can { (f64::from(pos) * duration as f64).round() as u64 } else { s.position_ms.min(duration) };
    let page = ui.opacity;
    ui.opacity = page * smooth(w * 1.5 - 0.5);
    if ui.opacity > 0.01 {
        let left = rect(b.left() - 42., b.top(), 40., b.height());
        let right = rect(b.right() + 2., b.top(), 40., b.height());
        center(ui, left, &format_ms(shown), 11., Weight::Medium, Color::white(0.7));
        center(ui, right, &format_ms(duration), 11., Weight::Medium, Color::white(0.7));
    }
    ui.opacity = page;
    action
}

/// On a Mac the corners change the size.
fn corners(ui: &mut Ui, a: Rect) -> Option<MiniAction> {
    let mut action = None;
    if CORNERS {
        for (left, top) in [(true, true), (false, true), (true, false), (false, false)] {
            let r = ui.interact(ui.make_id(("mini-corner", left, top)), corner_rect(a, left, top), Sense::Drag);
            if r.hovered || r.held {
                use rust_glass::context::Cursor;
                ui.ctx.cursor = if left == top { Cursor::ResizeNwSe } else { Cursor::ResizeNeSw }
            }
            if r.held {
                action = Some(MiniAction::Pull(Pull { left, top, begins: r.pressed }))
            }
        }
    }
    action
}

fn keys(ctx: &mut Context, s: &Snapshot) -> Option<MiniAction> {
    use shortcuts::Action;
    match s.shortcuts.take(&mut ctx.input, false, |_| true)? {
        Action::Play if s.can_toggle => Some(MiniAction::Toggle),
        Action::Previous if s.can_previous => Some(MiniAction::Previous),
        Action::Next if s.can_next => Some(MiniAction::Next),
        Action::Mute if s.can_volume => Some(MiniAction::Mute),
        Action::Louder if s.can_volume => Some(MiniAction::Volume((s.volume + 0.05).min(1.))),
        Action::Quieter if s.can_volume => Some(MiniAction::Volume((s.volume - 0.05).max(0.))),
        Action::MiniPlayer => Some(MiniAction::Restore),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything that can be pressed, for a window of this size.
    fn buttons(l: &Places) -> Vec<Rect> {
        let round = |c: Vec2, z: f32| Rect::from_center_size(c, Vec2::splat(z));
        let side = vec2(l.step, 0.);
        let mut out = vec![round(l.play, l.disc), round(l.play - side, 28.), round(l.play + side, 28.)];
        out.extend([l.heart, l.lyrics, l.restore].map(|c| round(c, 28.)));
        out.extend(l.speaker.map(|c| round(c, 28.)));
        out.push(l.bar);
        out
    }
    #[test]
    fn nothing_overlaps_or_leaves_the_window() {
        for (w, h) in [(320., 104.), (400., 110.), (320., 140.), (472., 148.), (510., 200.), (320., 320.), (420., 420.), (700., 520.)] {
            let a = rect(0., 0., w, h);
            let places = if is_cover(a) { Places::cover(a, 1.) } else { Places::side(a, 1.) };
            let all = buttons(&places);
            for (n, r) in all.iter().enumerate() {
                assert!(r.left() >= 0. && r.top() >= 0. && r.right() <= w && r.bottom() <= h, "{w}x{h}: {n} {r:?}");
                for (m, other) in all.iter().enumerate().skip(n + 1) {
                    assert!(!r.shrink(0.5).intersects(other), "{w}x{h}: {n} and {m}");
                }
                assert!(is_cover(a) || !r.intersects(&places.art), "{w}x{h}: {n} on the cover");
            }
            assert!(places.bar.width() > 100., "{w}x{h}: {}", places.bar.width());
            // The words are either there or have made room.
            for b in &all {
                assert!(places.words < 0.01 || !b.shrink(4.).intersects(&places.title), "{w}x{h}: {b:?} on the title");
            }
        }
    }
    #[test]
    fn at_rest_the_words_and_the_bar_have_room() {
        for (w, h) in [(320., 104.), (472., 148.), (320., 320.)] {
            let a = rect(0., 0., w, h);
            let l = if is_cover(a) { Places::cover(a, 0.) } else { Places::side(a, 0.) };
            assert_eq!(l.words, 1.);
            assert!(l.title.bottom() <= l.artist.top() + 4. && l.artist.bottom() <= l.bar.center().y);
            assert!(l.bar.bottom() <= h + 0.1 && l.title.top() >= 0.);
        }
    }
}
