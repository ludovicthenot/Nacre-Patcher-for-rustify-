//! The theme that is made of letters: an eye watches from behind the pages. It looks at the pointer,
//! blinks and lives with the music, and a new song shows its cover in letters before the eye opens
//! again. The places are a line of words at the top, and the player is at the bottom below a line of
//! letters that dances. What the eyes are like is in [`crate::eyes`].
use super::*;
use eyes::{Eye, Scene, Sense as Notice, Soul, Tiny, Type};
use rust_glass::{geometry::{lerp, smoothstep}, text::TextStyle};
use std::sync::{mpsc, Arc};

/// The line with the places, and the player with the line above it.
const HEAD: f32 = 44.;
const PLAYER: f32 = 84.;
pub const FOOT: f32 = 136.;
/// Between the player and the edge of the window.
const LOW: f32 = 8.;
/// Size of the letters in the picture.
const LETTER: f32 = 12.4;
/// Like a film: more would only cost more.
const FRAME: f64 = 1. / 25.;
/// A song shows its cover for this long.
const REVEAL: f64 = 4.4;

type Made = (u32, u32, Vec<u8>);
/// The eye on the screen, and the thread that draws it.
pub struct Watcher {
    soul: Soul,
    letters: Arc<Type>,
    ppp: f32,
    image: Option<ImageId>,
    grid: (u32, u32),
    ask: mpsc::Sender<Scene>,
    made: mpsc::Receiver<Made>,
    busy: bool,
    drawn: f64,
    seen: f64,
    born: f64,
    clock: f64,
    pointer: Vec2,
    moved: f64,
    /// The left and the right end of the page, which gives way to the queue.
    span: (f32, f32),
    tears: Vec<(f32, f32, f64)>,
    kick: f32,
    song: String,
    cover: Option<(Arc<Tiny>, f64)>,
    /// The next kind of eye, once this one is closed.
    changes: Option<f64>,
    /// What the last frame was drawn with, while nothing moves.
    still: Option<(Eye, i32, i32, String)>,
}

impl Watcher {
    /// The window lost its pictures, so the next one is drawn even if nothing moves.
    pub fn lose(&mut self) {
        (self.image, self.still) = (None, None)
    }
}
#[cfg(all(test, feature = "lab"))]
impl Watcher {
    pub fn lids(&self) -> f32 {
        self.soul.pose.open.min(1. - self.soul.pose.veil)
    }
}
fn mono(size: f32, weight: Weight) -> TextStyle {
    TextStyle::new(size).weight(weight).mono()
}
fn wide(ctx: &mut Context, s: &str, size: f32, weight: Weight) -> f32 {
    ctx.text.layout(s, &mono(size, weight)).size.x
}
/// A line in letters that are all equally wide.
fn write(ui: &mut Ui, a: Rect, s: &str, size: f32, weight: Weight, c: Color) -> f32 {
    let style = mono(size, weight);
    let cut = fitted(ui, s, &style, a.width());
    let l = ui.layout_text(cut.as_ref().map_or(s, |t| t.as_str()), &style);
    let at = vec2(a.left(), a.center().y - l.size.y * 0.5);
    ui.painter().text(at, &l, c);
    l.size.x
}
/// Words that come out of random letters from left to right.
fn decoded(s: &str, t: f32, clock: f64) -> String {
    let count = s.chars().count();
    let done = (t * (count as f32 + 5.)) as usize;
    let turn = (clock * 22.) as usize;
    s.chars().enumerate().map(|(n, c)| match n {
        _ if n + 5 < done || c == ' ' || t >= 1. => c,
        _ if n < done => (eyes::FIRST + (scenery::noise(n * 31 + turn, 171) * (eyes::COUNT - 1) as f32) as u8) as char,
        _ => ' ',
    }).collect()
}

impl Desk {
    /// The eye behind everything, and the line that dances above the player.
    pub fn watch(&mut self, ctx: &mut Context) {
        let now = ctx.time;
        let ppp = ctx.pixels_per_point;
        let kind = self.extra.eye;
        if self.v.watcher.as_ref().is_none_or(|w| w.ppp != ppp) {
            self.look_away(ctx);
            let set: String = (eyes::FIRST..eyes::FIRST + eyes::COUNT as u8).map(char::from).collect();
            let (size, cells) = ctx.text.cells(&set, LETTER, Weight::Semibold);
            let (ask, asked) = mpsc::channel::<Scene>();
            let (give, made) = mpsc::channel();
            // It ends with its watcher.
            std::thread::spawn(move || {
                while let Ok(scene) = asked.recv() {
                    if give.send(eyes::frame(&scene)).is_err() {
                        break;
                    }
                }
            });
            self.v.watcher = Some(Watcher {
                soul: Soul::new(kind, now), letters: Arc::new(Type::new(size, cells)), ppp, image: None, grid: (0, 0), ask, made, busy: false, drawn: 0., seen: now, born: now, clock: 20.,
                pointer: Vec2::ZERO, moved: f64::NEG_INFINITY, span: (ctx.screen.left(), ctx.screen.right()), tears: Vec::new(), kick: 0., song: String::new(), cover: None, changes: None, still: None,
            })
        }
        let s = ctx.screen;
        let light = weather::deep(self.song_light(ctx));
        let home = matches!(self.route, Route::Home(_)) && self.plan(ctx) == Some(css::Layout::Letters);
        let front = ctx.animate_bool(Id::new("eye-front"), home, Tuning::new(0.45, 1.)).clamp(0., 1.);
        let scrolled = if home { smoothstep(40., 330., self.v.page_scroll) } else { 0. };
        let much = lerp(0.13, 1., front * (1. - scrolled));
        let reduce = self.extra.reduce || ctx.theme.reduce_motion;
        // It lives without music too, and only opens wider with it.
        let still = !self.view_moves(ctx);
        let life = if still { 0. } else { self.v.beat.life };
        let kick = self.v.beat.meter.kick();
        let mut bands = [0f32; eyes::BANDS];
        (0..eyes::BANDS).for_each(|n| bands[n] = self.v.beat.meter.part(n, eyes::BANDS));
        let song = self.audio.now_playing.as_ref().map(|t| t.uri.clone()).unwrap_or_default();
        let tiny = self.audio.now_playing.as_ref().and_then(|t| self.art.tiny(&t.art));
        let span = self.v.watcher.as_ref().map_or((s.left(), s.right()), |w| w.span);
        let middle = vec2(lerp(s.center().x, (span.0 + span.1) * 0.5, front), s.top() + 42. + HEAD + Self::hero(s) * 0.52);
        // The margins of the page are the same on both sides.
        let half = Self::eye_half(s, lerp(s.width(), span.0 + span.1 - 2. * s.left(), front));
        // Where the cards begin.
        let hero = s.top() + 42. + HEAD + Self::hero(s) - 6. - self.v.page_scroll;
        let input = (ctx.input.pointer, ctx.input.pressed);
        let w = self.v.watcher.as_mut().expect("just made");
        let dt = (now - w.seen).clamp(0., 0.1);
        w.seen = now;
        // ----- what it notices -----
        if let Some(p) = input.0 {
            if (p - w.pointer).length() > 0.5 {
                w.moved = now
            }
        }
        let speed = input.0.map_or(0., |p| (p - w.pointer).length() / (dt.max(0.004) as f32) / 1600.).min(1.5);
        w.pointer = input.0.unwrap_or(w.pointer);
        let watched = now - w.moved < 3.2;
        let awake = !still;
        // Beside another window half of the frames are enough.
        let frame = if ctx.input.focused { FRAME } else { 2. * FRAME };
        let notice = Notice {
            pointer: input.0.map(|p| {
                let d = p - middle;
                let far = vec2(d.x / (s.width() * 0.42), d.y / (s.height() * 0.42));
                far / far.length().max(1.)
            }),
            moved: watched,
            speed,
            pressed: input.1 && !still,
            kick,
            life: if still { 0. } else { lerp(0.84, 1., life) },
        };
        if awake {
            w.clock += dt * f64::from(lerp(0.7, 1., life));
            w.soul.live(now, dt as f32, &notice);
            // Loud places make the vampire weep.
            if w.soul.pose.kind == Eye::Vampire && (kick > 0.62 && w.kick <= 0.62 || notice.pressed) && w.tears.len() < 7 {
                let v = |of: u32| scenery::noise((now * 733.) as usize, of);
                let x = middle.x + (v(181) - 0.5) * 1.3 * half;
                w.tears.push((x * ppp / w.letters.size.0 as f32, lerp(5., 13., v(182)), now))
            }
        } else if still {
            // Open, and it stays like that.
            w.soul.pose = eyes::Pose { kind: w.soul.pose.kind, gaze: Vec2::ZERO, open: 0.92, wide: 0.4, veil: 0., roll: 0., near: 0., jolt: 0. }
        }
        w.kick = kick;
        w.tears.retain(|t| now - t.2 < 2.2);
        // ----- another song -----
        if w.song != song {
            let first = w.song.is_empty();
            if tiny.is_some() || first {
                w.song = song;
                w.cover = tiny.filter(|_| !first && !still && front > 0.5).map(|t| (t, now))
            }
        }
        if w.cover.as_ref().is_some_and(|c| now - c.1 > REVEAL) {
            w.cover = None
        }
        let since = |at: f64, from: f32, to: f32| smoothstep(from, to, (now - at) as f32);
        let mut pose = w.soul.pose;
        let mut cover = None;
        if let Some((c, at)) = &w.cover {
            pose.open *= (1. - since(*at, 0., 0.26)).max(since(*at, 3.9, 4.35));
            cover = Some((c.clone(), since(*at, 0.24, 0.95) * (1. - since(*at, 3.3, 4.0))))
        }
        // ----- another eye: this one closes, and the next one opens -----
        if w.soul.pose.kind != kind && w.changes.is_none() {
            w.changes = Some(now)
        }
        if let Some(at) = w.changes {
            if now - at > 0.30 || still {
                w.soul = Soul::new(kind, now);
                (pose, w.changes) = (w.soul.pose, None);
                w.tears.clear();
                w.moved = now
            } else {
                pose.open *= 1. - since(at, 0., 0.28);
                pose.veil = pose.veil.max(if pose.kind == Eye::Machine { since(at, 0., 0.28) } else { 0. })
            }
        }
        // ----- the next frame -----
        let (cw, ch) = w.letters.size;
        let grid = ((s.width() * ppp / cw as f32).ceil() as u32, (s.height() * ppp / ch as f32).ceil() as u32);
        while let Ok((x, y, data)) = w.made.try_recv() {
            w.busy = false;
            if let Some(old) = w.image.filter(|_| w.grid != grid) {
                ctx.remove_image(old);
                w.image = None
            }
            w.image = ctx.stream_plane(w.image, x, y, Arc::new(data));
            w.grid = (x, grid.1);
            ctx.request_repaint()
        }
        let state = (w.soul.pose.kind, (much * 60.) as i32, i32::from(light.r > 0.5) + (light.g * 60.) as i32 * 2 + (light.b * 60.) as i32 * 200, format!("{grid:?}"));
        let changed = w.still.as_ref() != Some(&state);
        if !w.busy && (awake || changed) && now - w.drawn > frame - 0.004 {
            let there = if reduce { 1. } else { ((now - w.born) / 0.9).clamp(0.02, 1.) as f32 };
            let scene = Scene {
                letters: w.letters.clone(),
                grid,
                at: (middle.x * ppp / cw as f32, middle.y * ppp / ch as f32),
                half: half * ppp * pose.kind.size(),
                pose,
                clock: w.clock as f32,
                light: [light.r, light.g, light.b],
                much,
                there,
                tears: w.tears.iter().map(|(x, long, at)| (*x, *long, ((now - at) / 2.2) as f32)).collect(),
                cover,
                floor: lerp(s.bottom(), hero, front) * ppp / ch as f32,
                roof: (s.top() + 42. + HEAD - 6.) * ppp / ch as f32,
                line: ((s.bottom() - LOW - PLAYER) * ppp / ch as f32).floor().max(1.) as u32 - 1,
                bands,
            };
            w.busy = w.ask.send(scene).is_ok();
            w.drawn = now;
            // One more once everything rests, or the last one would be from a moment before.
            w.still = (!awake || !changed).then_some(state)
        }
        if awake || changed {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(frame))
        }
        if w.busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(6))
        }
        let (image, had) = (w.image, w.grid);
        if let Some(image) = image {
            ctx.background().letters(s.min, image, had, (cw, ch), 1.)
        }
    }
    /// Gives back what the eye takes when another theme is chosen.
    pub fn look_away(&mut self, ctx: &mut Context) {
        if let Some(image) = self.v.watcher.take().and_then(|w| w.image) {
            ctx.remove_image(image)
        }
    }
    fn eye_half(s: Rect, wide: f32) -> f32 {
        (wide * 0.255).min(Self::hero(s) * 0.90)
    }
    /// The room that the Home page leaves for it.
    fn hero(s: Rect) -> f32 {
        ((s.height() - HEAD - FOOT) * 0.50).clamp(240., 520.)
    }

    // ----- around the page -----

    /// The player, which has no ground of its own.
    pub fn typed_player(&mut self, ctx: &mut Context, shown: f32) {
        if shown < 0.001 {
            return;
        }
        let s = ctx.screen;
        let a = rect(s.left() + 14., s.bottom() - LOW - PLAYER + 20. * (1. - shown), s.width() - 28., PLAYER);
        region(ctx, "typed-player", a, |ui| {
            ui.opacity = shown;
            self.player_bar(ui, a, false)
        })
    }
    /// The places as a line of words, with brackets around the chosen one that go from word to word.
    pub fn prompt(&mut self, ctx: &mut Context, room: Rect, shown: f32) {
        if shown < 0.001 {
            return;
        }
        const APART: f32 = 34.;
        const SIZE: f32 = 14.;
        let come = self.themes_place(ctx);
        let all = self.bodies();
        let here = self.body_here(&all);
        let share = |p: &plans::Place| if p.2 == Route::Themes { come } else { 1. };
        let mut long: Vec<f32> = all.iter().map(|p| wide(ctx, tr(p.1), SIZE, Weight::Semibold)).collect();
        let icons = long.iter().map(|w| w + APART).sum::<f32>() > room.width();
        if icons {
            long.iter_mut().for_each(|w| *w = 22.)
        }
        let mut x = room.left() + 12.;
        let spots: Vec<(f32, f32)> = all.iter().zip(&long).map(|(p, w)| {
            let from = x;
            x += (w + APART) * share(p);
            (from, *w)
        }).collect();
        let light = self.song_light(ctx).lerp(Color::WHITE, 0.3);
        region(ctx, "prompt", room.expand2(vec2(12., 8.)), |ui| {
            ui.opacity = shown;
            let (at, seen) = self.light_at(ui, here, Tuning::new(0.34, 1.));
            let i = (at.max(0.) as usize).min(spots.len() - 1);
            let (a, b) = (spots[i], spots[(i + 1).min(spots.len() - 1)]);
            let part = (at - i as f32).clamp(0., 1.);
            let (from, w) = (lerp(a.0, b.0, part), lerp(a.1, b.1, part));
            let own = wide(ui.ctx, "[", 17., Weight::Bold);
            let kick = 2.5 * self.v.beat.meter.kick();
            write(ui, rect(from - own - 4. - kick, room.top(), 20., room.height()), "[", 17., Weight::Bold, light.fade(seen));
            write(ui, rect(from + w + 4. + kick, room.top(), 20., room.height()), "]", 17., Weight::Bold, light.fade(seen));
            let mut chosen = None;
            for (n, (place, (x, w))) in all.iter().zip(&spots).enumerate() {
                let b = rect(*x, room.top(), *w, room.height());
                let opacity = ui.opacity;
                ui.opacity *= smoothstep(0.4, 1., share(place));
                let label = tr(place.1);
                let (r, h) = hit(ui, place.1, b.expand2(vec2(APART * 0.42, 0.)), label);
                self.v.marks.place(&place.2, b, share(place));
                let near = seen * (1. - (n as f32 - at).abs()).clamp(0., 1.);
                let down = press(ui, &r);
                if icons {
                    self.body(ui, &r, h, b.center(), place, near, text_color());
                    if r.hovered {
                        tooltip(ui.ctx, r.id, b, label)
                    }
                } else {
                    write(ui, Rect { max: vec2(b.right() + 4., b.bottom()), ..b }.translate(vec2(0., down)), label, SIZE, Weight::Semibold, muted_color().lerp(text_color(), near.max(0.75 * h)));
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

    /// The greeting comes out of random letters.
    pub fn typed_greeting(&mut self, ui: &mut Ui, a: Rect, s: &str, size: f32) -> f32 {
        let t = if self.extra.reduce || self.v.rendering_old { 1. } else { (look::entrance(ui.ctx, ("typed", s)) / 0.75).clamp(0., 1.) };
        if t < 1. {
            ui.ctx.request_repaint()
        }
        let now = decoded(s, t, ui.ctx.time);
        write(ui, a, &now, size, Weight::Bold, WHITE);
        wide(ui.ctx, s, size, Weight::Bold)
    }
    pub fn script(&mut self, ui: &mut Ui, h: &HomeData) {
        let Some(first) = h.sections.first() else { return };
        let hero = Self::hero(ui.ctx.screen);
        // The greeting is above the eye, in the room that it leaves.
        let a = row(ui, hero - 86.);
        if let Some(w) = &mut self.v.watcher {
            w.span = (a.left(), a.right())
        }
        self.choose_eye(ui, a);
        let w = ui.available_width();
        // ----- the shortcuts -----
        let cols = ((w / 300.) as usize).clamp(2, 4);
        let count = first.cards.len().min(8);
        const TALL: f32 = 66.;
        let gap = 14.;
        let one = (w - gap * (cols as f32 - 1.)) / cols as f32;
        let a = row(ui, count.div_ceil(cols) as f32 * TALL);
        for (n, c) in first.cards.iter().take(count).enumerate() {
            let b = rect(a.left() + (n % cols) as f32 * (one + gap), a.top() + (n / cols) as f32 * TALL, one, TALL - 8.);
            let there = self.arrived(ui, b);
            let art = rect(b.left() + 5., b.top() + 5., 48., 48.);
            self.card(ui, ("typed", n, &c.uri), b, c, self.card_target(c), (art, c.round), |d, ui, r, over| {
                let on = d.audio.is_context_active(&c.uri);
                let opacity = ui.opacity;
                ui.opacity *= there;
                ui.painter().fill(b, 14., Color::white(0.035 + 0.05 * over));
                d.cover(ui, art, &c.art, c.round, pages::fallback(c));
                let title = item_title(&c.uri, &c.title);
                // A mark comes before the one that is pointed at.
                let mark = over.max(f32::from(on));
                let light = accent_color();
                write(ui, rect(art.right() + 12., b.top(), 14., b.height()), ">", 14.5, Weight::Bold, light.fade(mark));
                let x = art.right() + 14. + 14. * mark;
                let play = over.max(d.plays(c));
                write(ui, rect(x, b.top(), b.right() - x - 12. - 38. * play, b.height()), title, 14., Weight::Semibold, if on { light } else { WHITE });
                let played = d.card_play(ui, r.id, Rect::from_center_size(vec2(b.right() - 26., b.center().y), Vec2::splat(36.)), c, play);
                ui.opacity = opacity;
                played
            })
        }
        // ----- the sections -----
        for s in &h.sections[1..] {
            if s.cards.is_empty() {
                continue;
            }
            ui.space(26.);
            let gap = 22.;
            let count = ((w + gap) / (158. + gap)).floor().max(3.);
            let z = (w - gap * (count - 1.)) / count;
            let head = row(ui, 42.);
            let a = row(ui, z + 48.);
            if !head.union(a).expand(40.).intersects(&ui.clip) {
                continue;
            }
            let title = tr(&s.title);
            let line = rect(head.left(), head.top(), w, 30.);
            let (r, over) = hit(ui, ("typed-section", &s.title), line, title);
            mark_heading(ui, line, title);
            let t = write(ui, line, title, 18., Weight::Bold, WHITE);
            // Dots lead to the end of the line, and an arrow runs along them.
            let dot = wide(ui.ctx, "..........", 14., Weight::Regular) / 10.;
            let many = ((w - t - 24.) / dot).max(3.) as usize;
            let there = self.arrived(ui, line);
            let shown = (many as f32 * there) as usize;
            let run = (over * shown as f32) as usize;
            let lead: String = (0..shown).map(|n| if n + 1 == shown { '>' } else if n < run { '-' } else { '.' }).collect();
            write(ui, rect(line.left() + t + 14., line.top() + 1., w - t - 8., line.height()), &lead, 14., Weight::Regular, look_faint().lerp(accent_color(), 0.8 * over));
            for (n, c) in s.cards.iter().take(count as usize).enumerate() {
                let b = rect(a.left() + n as f32 * (z + gap), a.top(), z, z + 46.);
                self.tile(ui, ("typed-card", &s.title, n), b, c, self.card_target(c))
            }
            if r.clicked() {
                self.open_cards_page(ui.ctx, &s.title, None, &s.cards, None, None)
            }
        }
        ui.space(12.)
    }
    /// The kinds of eyes, in a small column at the right of the eye.
    fn choose_eye(&mut self, ui: &mut Ui, a: Rect) {
        const LINE: f32 = 27.;
        let count = Eye::ALL.len() as f32;
        let top = a.bottom() - count * LINE - 26.;
        let long = Eye::ALL.map(|e| wide(ui.ctx, tr(e.1), 13., Weight::Semibold)).into_iter().fold(0., f32::max);
        let left = a.right() - long - 14.;
        let here = Eye::ALL.iter().position(|e| e.0 == self.extra.eye);
        let (at, _) = self.light_at(ui, here, Tuning::new(0.30, 1.));
        let light = self.song_light(ui.ctx).lerp(Color::WHITE, 0.3);
        write(ui, rect(left - 18., top + at * LINE, 14., LINE), ">", 13., Weight::Bold, light);
        for (n, (eye, name)) in Eye::ALL.into_iter().enumerate() {
            let b = rect(left, top + n as f32 * LINE, long + 10., LINE);
            let name = tr(name);
            let (r, h) = hit(ui, ("eye", name), b, name);
            let near = (1. - (n as f32 - at).abs()).clamp(0., 1.);
            write(ui, b, name, 13., Weight::Semibold, muted_color().lerp(text_color(), near.max(0.75 * h)));
            if r.clicked() && self.extra.eye != eye {
                self.extra.eye = eye;
                self.save();
                ui.ctx.request_repaint()
            }
        }
    }
}
fn look_faint() -> Color {
    muted_color().fade(0.45)
}
