use super::*;
use menus::Menu;
use rust_glass::geometry::smoothstep;
use rustify_player::{UpcomingItem, UpcomingSource};
use std::hash::{Hash, Hasher};
use worker::{FPS, VH, VW};
const CANVAS_RETRY_DELAYS: [f64; 3] = [1.5, 4., 10.];
struct QueueEntry {
    snapshot: usize,
    key: String,
    item: UpcomingItem,
}
impl Hash for QueueEntry {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key.hash(state);
    }
}
fn canvas_retry_delay(failures: u32) -> f64 {
    CANVAS_RETRY_DELAYS[(failures.saturating_sub(1) as usize).min(CANVAS_RETRY_DELAYS.len() - 1)]
}
pub fn stream_badge(format_label: &str) -> Option<&'static str> {
    if format_label.starts_with("FLAC ") {
        Some(tr("Lossless"))
    } else if format_label.starts_with("Ogg Vorbis 320") {
        Some(tr("320 kbps"))
    } else if format_label.starts_with("Ogg Vorbis 160") {
        Some(tr("160 kbps"))
    } else if format_label.starts_with("Ogg Vorbis 96") {
        Some(tr("96 kbps"))
    } else {
        None
    }
}
#[derive(Default)]
pub struct Movie {
    pub uri: String,
    pub available: Option<bool>,
    pub info: Option<canvas::CanvasInfo>,
    pub meta_task: Option<tokio::task::JoinHandle<()>>,
    pub task: Option<tokio::task::JoinHandle<()>>,
    pub frames: Vec<Arc<Vec<u8>>>,
    pub start: f64,
    pub last_visible: f64,
    pub token: u64,
    pub meta_retry_at: f64,
    pub meta_failures: u32,
    pub video_retry_at: f64,
    pub video_failures: u32,
    tex: Option<ImageId>,
    last: usize,
    /// Moment of the clip on screen, in seconds.
    shown: f64,
}
impl Movie {
    pub fn busy(&self) -> bool {
        self.meta_task.is_some() || self.task.is_some()
    }
    pub fn clear(&mut self, ctx: &mut Context) {
        if let Some(t) = self.meta_task.take() {
            t.abort()
        }
        self.release_video(ctx);
        let token = self.token;
        *self = Self::default();
        self.token = token;
    }
    pub fn release_video(&mut self, ctx: &mut Context) {
        if let Some(t) = self.task.take() {
            t.abort()
        }
        if let Some(id) = self.tex.take() {
            ctx.remove_image(id)
        }
        self.frames.clear();
        self.last = 0;
        self.video_retry_at = 0.;
        self.video_failures = 0;
    }
    pub fn next_token(&mut self) -> u64 {
        self.token = self.token.wrapping_add(1).max(1);
        self.token
    }
    pub fn meta_due(&self, now: f64) -> bool {
        now >= self.meta_retry_at
    }
    pub fn video_due(&self, now: f64) -> bool {
        now >= self.video_retry_at
    }
    pub fn meta_loaded(&mut self, info: canvas::CanvasInfo) {
        self.info = Some(info);
        self.available = Some(true);
        self.meta_failures = 0;
        self.meta_retry_at = 0.;
    }
    pub fn meta_missing(&mut self) {
        self.info = None;
        self.available = Some(false);
        self.meta_failures = 0;
        self.meta_retry_at = 0.;
    }
    pub fn meta_failed(&mut self, now: f64) {
        self.info = None;
        self.available = None;
        self.meta_failures = self.meta_failures.saturating_add(1);
        self.meta_retry_at = now + canvas_retry_delay(self.meta_failures);
    }
    pub fn video_loaded(&mut self, now: f64, frames: Vec<Arc<Vec<u8>>>) {
        self.frames = frames;
        self.available = Some(true);
        self.video_failures = 0;
        self.video_retry_at = 0.;
        self.start = now;
        self.last = 0;
        self.shown = 0.;
    }
    pub fn video_failed(&mut self, now: f64) {
        self.frames.clear();
        self.last = 0;
        self.video_failures = self.video_failures.saturating_add(1);
        if self.video_failures >= 3 {
            self.available = Some(false);
            self.video_retry_at = f64::INFINITY;
        } else {
            self.video_retry_at = now + canvas_retry_delay(self.video_failures);
        }
    }
    pub fn light(&self) -> Option<(Color, Color)> {
        let data = self.frames.get(self.last)?;
        let w = VW as usize;
        let h = VH as usize;
        let sample = |ox: usize| {
            let (mut y, mut u, mut v) = (0., 0., 0.);
            for j in 0..8 {
                for i in 0..8 {
                    let row = (j * 2 + 1) * h / 16;
                    let col = ox + (i * 2 + 1) * w / 32;
                    let uv = w * h + row / 2 * w + (col & !1);
                    y += data[row * w + col] as f32;
                    u += data[uv] as f32;
                    v += data[uv + 1] as f32
                }
            }
            let (y, u, v) = (y / 64., (u / 64. - 128.) * 1.72, (v / 64. - 128.) * 1.72);
            let channel = |x: f32| x.clamp(0., 255.) as u32;
            Color::hex(
                (channel(y + 1.57 * v) << 16)
                    | (channel(y - 0.18 * u - 0.47 * v) << 8)
                    | channel(y + 1.85 * u),
            )
        };
        Some((sample(0), sample(w / 2)))
    }
    pub fn draw(&mut self, ui: &mut Ui, a: Rect, playing: bool) {
        if self.frames.is_empty() {
            return;
        }
        // Between two pictures the display shows a mix of both, and the last
        // ones dissolve into the first, so the clip runs smooth and endless.
        let smooth = !ui.ctx.theme.reduce_motion && ui.ctx.quality != Quality::Low;
        if playing {
            self.shown = ui.ctx.time - self.start;
            if smooth {
                ui.ctx.request_repaint()
            } else {
                let next = 1. - (self.shown * FPS).fract();
                ui.ctx
                    .request_repaint_after(Duration::from_secs_f64((next / FPS).max(0.005)))
            }
        } else {
            self.start = ui.ctx.time - self.shown
        }
        if playing || self.tex.is_none() {
            let mix = clip_mix(self.shown * FPS, self.frames.len(), smooth);
            let first = mix[0].0;
            if smooth || first != self.last || self.tex.is_none() {
                let frame = blend(&self.frames, &mix);
                self.tex = ui.ctx.upload_nv12(self.tex, VW, VH, frame);
            }
            self.last = first
        }
        if let Some(id) = self.tex {
            let mut p = ui.painter();
            let mask = p.add_mask(a, look::PANEL, false, Default::default());
            p.with_mask(mask, |p| p.video_nv12(a, id, VW, VH))
        }
    }
}
/// Pictures to mix at `at`, counted in pictures since the start, with weights
/// that add up to 256.
fn clip_mix(at: f64, len: usize, smooth: bool) -> [(usize, u32); 4] {
    /// Pictures of the end that dissolve into the beginning.
    const SEAM: usize = 8;
    let at = at.max(0.);
    if !smooth || len < 2 {
        return [(at as usize % len.max(1), 256), (0, 0), (0, 0), (0, 0)];
    }
    let seam = if len >= SEAM * 4 { SEAM } else { 0 };
    let turn = len - seam;
    let step = at as usize % turn;
    // Dwell a little on real pictures: less ghosting in fast scenes.
    let f = smoothstep(0.12, 0.88, at.fract() as f32);
    let index = |n: usize| if n < len { n } else { n - turn };
    let (a, b) = (step + seam, index(step + seam + 1));
    let over = if step + seam >= turn {
        (((step + seam - turn) as f32 + at.fract() as f32) / seam as f32).min(1.)
    } else {
        0.
    };
    let part = |v: f32| (v * 256.).round() as u32;
    let mut mix = [
        (a, 0),
        (b, part((1. - over) * f)),
        ((step + seam).saturating_sub(turn), part(over * (1. - f))),
        ((step + seam + 1).saturating_sub(turn), part(over * f)),
    ];
    mix[0].1 = 256 - mix[1].1 - mix[2].1 - mix[3].1;
    mix
}
fn blend(frames: &[Arc<Vec<u8>>], mix: &[(usize, u32); 4]) -> Arc<Vec<u8>> {
    let mut used = mix.iter().filter(|m| m.1 > 0);
    let (Some(&a), Some(&b)) = (used.next(), used.next()) else {
        let whole = mix.iter().max_by_key(|m| m.1).map_or(0, |m| m.0);
        return frames[whole].clone();
    };
    let mut out = vec![0u8; frames[a.0].len()];
    let (fa, fb) = (&frames[a.0], &frames[b.0]);
    for ((o, x), y) in out.iter_mut().zip(fa.iter()).zip(fb.iter()) {
        *o = ((*x as u32 * a.1 + *y as u32 * b.1 + 128) >> 8).min(255) as u8
    }
    for m in used {
        for (o, x) in out.iter_mut().zip(frames[m.0].iter()) {
            *o = (*o as u32 + ((*x as u32 * m.1) >> 8)).min(255) as u8
        }
    }
    Arc::new(out)
}
fn displayed_progress(position_ms: u64, duration_ms: u64, seek: Option<f32>, fine: bool) -> f32 {
    if let Some(seek) = seek {
        return seek.clamp(0., 1.);
    }
    // Match the normal 8 Hz playback tick so a 60 fps lyric sweep does not
    // redraw the distant progress bar and its glass every frame. A line that
    // moves with the music is drawn each frame anyway and follows exactly.
    let ms = if fine {
        position_ms
    } else {
        position_ms / 125 * 125
    };
    (ms as f32 / duration_ms.max(1) as f32).clamp(0., 1.)
}
pub fn active_line(l: &lyrics::Lyrics, ms: u64) -> Option<usize> {
    if l.sync_type == "UNSYNCED" {
        return None;
    }
    l.lines.partition_point(|x| x.start_ms <= ms).checked_sub(1)
}
impl Desk {
    pub fn progress(&mut self, ui: &mut Ui, a: Rect) {
        let duration = self.audio.duration_ms.max(1);
        let shape = self.v.beat.meter.shape();
        let mut look = self.bar_look(ui.ctx, 13.);
        let moving = self.v.beat.meter.live > 0.;
        // Another design grows out of the flat track.
        let id = ui.make_id("bar-design");
        let (was, mut since) = ui.ctx.try_get::<(usize, f64)>(id).unwrap_or((look.style.shape, f64::NEG_INFINITY));
        if was != look.style.shape {
            since = ui.ctx.time;
        }
        ui.ctx.set(id, (look.style.shape, since));
        let grown = (ui.ctx.time - since) as f32 / 0.55;
        if grown < 1. && !ui.ctx.theme.reduce_motion {
            look.reach *= look::ease_out(grown);
            ui.ctx.request_repaint();
        }
        let mut pos = displayed_progress(
            self.audio.position_ms,
            duration,
            self.v.seek,
            moving,
        );
        let pad = if duration >= 3600000 { 62. } else { 46. };
        let b = sub(a, pad, 0., a.width() - 2. * pad, 32.);
        #[cfg(test)]
        {
            self.v.bar_line = rect(b.left(), b.center().y - 1.5, b.width(), 3.);
        }
        // The crest hangs back while the cursor is moved, and swings out.
        let x = pos * b.width();
        let behind = ui.ctx.animate(ui.make_id("bar-lean"), x, Tuning::new(0.34, 0.6));
        look.pull = (x - behind).clamp(-46., 46.);
        let over = ui.ctx.input.pointer.is_some_and(|p| b.contains(p));
        look.near = ui.ctx.animate_bool(ui.make_id("bar-near"), over, Tuning::new(0.2, 1.));
        look.button = Some(b.center().x);
        let r = ui.in_rect("seek", b, |ui| {
            ui.add(
                Slider::new(&mut pos, 0.0..=1.0)
                    .tracking()
                    .scale(0.52)
                    .width(b.width())
                    .track_with(&|p, track, px, lift| {
                        look.draw(p, track, px, lift, &shape);
                        true
                    }),
            )
        });
        if r.pressed || r.released {
            self.v.beat.meter.ripple(0.9, 0.5);
        }
        if r.held {
            self.v.seek = Some(pos)
        }
        if r.released || r.changed && !r.held {
            self.v.seek = None;
            if duration > 0 {
                self.seek_active((duration as f32 * pos) as u64)
            }
        }
        center(
            ui,
            sub(a, 0., 0., pad, 32.),
            &format_ms((duration as f32 * pos) as u64),
            12.,
            Weight::Medium,
            MUTED,
        );
        center(
            ui,
            sub(a, a.width() - pad, 0., pad, 32.),
            &format_ms(duration),
            12.,
            Weight::Medium,
            MUTED,
        )
    }
    pub fn remote_volume_locked(&self) -> bool {
        self.remote_target().is_some_and(|id| {
            self.v
                .connect
                .cluster
                .as_ref()
                .and_then(|c| c.active())
                .is_some_and(|d| d.id == id && d.disable_volume)
        })
    }
    pub fn mute(&mut self) {
        if self.remote_volume_locked() {
            return;
        }
        let volume = self.extra.toggle_mute(self.audio.volume);
        self.set_volume_active(volume);
    }
    pub fn volume(&mut self, ui: &mut Ui, a: Rect) {
        let remote = self.remote_target().map(str::to_owned);
        let locked = self.remote_volume_locked();
        let mut v = remote
            .as_deref()
            .and_then(|id| {
                self.v
                    .connect_volume
                    .as_ref()
                    .filter(|rv| rv.target == id)
                    .map(|rv| rv.value)
            })
            .unwrap_or(self.audio.volume);
        let label = if v == 0. { tr("Unmute  ·  M") } else { tr("Mute  ·  M") };
        let kick = self.v.beat.meter.kick();
        let mute = ui.add_enabled(!locked, |ui| {
            touch::speaker(ui, "mute", sub(a, 0., 0., 34., 34.), v, kick, label)
        });
        if mute {
            self.mute()
        }
        if a.width() <= 60. {
            return;
        }
        let b = sub(a, 36., 1., a.width() - 36., 32.);
        // The track wakes up for the hand, and for the wheel and the keys.
        let at = ui.make_id("volume-at");
        let (was, mut since) = ui.ctx.try_get::<(f32, f64)>(at).unwrap_or((v, f64::NEG_INFINITY));
        if (was - v).abs() > 1e-4 {
            since = ui.ctx.time;
        }
        ui.ctx.set(at, (v, since));
        let stirred = ui.ctx.time - since < 0.7;
        if stirred {
            ui.ctx.request_repaint();
        }
        let over = !locked && ui.ctx.input.pointer.is_some_and(|p| b.contains(p));
        let mut part = |key: &str, on: bool, tuning: Tuning| {
            let id = ui.make_id(("volume", key));
            ui.ctx.animate_bool(id, on, tuning)
        };
        let swell = touch::Swell {
            near: part("near", over, Tuning::new(0.22, 1.)).clamp(0., 1.),
            stir: part("stir", stirred, Tuning::new(0.24, 1.)).clamp(0., 1.),
            beat: kick,
        };
        let show = part("value", stirred, Tuning::new(0.30, 0.72));
        let thumb = std::cell::Cell::new(b.center());
        let ppp = ui.ctx.pixels_per_point;
        let changed = ui.in_rect("volume", b, |ui| {
            let mut changed = ui
                .add_enabled(!locked, |ui| {
                    ui.add(
                        Slider::new(&mut v, 0.0..=1.0)
                            .scale(0.59)
                            .width(b.width())
                            .track_with(&|p, track, px, lift| {
                                thumb.set(vec2(px, track.center().y));
                                swell.draw(p, track, px, lift, ppp);
                                true
                            }),
                    )
                })
                .changed();
            if !locked {
                let wheel = ui.scroll_wheel(ui.make_id("volume-wheel"), b, false, true);
                if wheel.y != 0.0 {
                    let next = (v + wheel.y / 56.0 * 0.05).clamp(0.0, 1.0);
                    if next != v {
                        v = next;
                        changed = true;
                    }
                }
            }
            changed
        });
        swell.value(ui, thumb.get(), show, v);
        if changed {
            if let Some(target) = remote {
                let now = ui.ctx.time;
                if let Some(rv) = self.v.connect_volume.as_mut() {
                    rv.target = target.clone();
                    rv.value = v;
                    rv.changed_at = now;
                } else {
                    self.v.connect_volume = Some(RemoteVolume {
                        target,
                        value: v,
                        changed_at: now,
                        sent_at: f64::NEG_INFINITY,
                    });
                }
            } else {
                self.player.set_volume(v)
            }
        }
    }
    fn expand_player(&mut self) {
        self.v.expanded ^= true;
        if self.v.expanded {
            self.v.stage.reset = true;
            self.v.stage.jump = false;
            if self.v.pane == Pane::Lyrics {
                self.show_mode(1)
            }
            self.v.pane = Pane::None;
        } else {
            self.v.fullscreen = false
        }
    }
    pub fn bar(&mut self, ui: &mut Ui, a: Rect) {
        let audio = self.audio.clone();
        let w = a.width();
        let small = w < 1120.;
        let x = a.center().x - if small { 13. } else { 0. };
        let width = (w * 0.37).clamp(267., 600.);
        let edge = x - width * 0.5;
        let cover = sub(a, 15., 15., 64., 64.);
        self.v.bar_cover = cover;
        let open = self.v.stage.open;
        let page = ui.opacity;
        if let Some(t) = &audio.now_playing {
            // The cover leaves for the full screen. Its place fills up again
            // once it has arrived.
            let shown = if open > 0. && !self.extra.reduce {
                look::smooth((open - 0.75) / 0.25)
            } else {
                1.
            };
            ui.opacity = page * shown;
            let old = self.v.bar_old.clone();
            let sign = self.v.bar_sign;
            let turned = self.v.bar_cover_old.clone();
            let waiting = self.waiting_cover();
            let ease = if turned.is_some() && !self.extra.reduce {
                stage::phase(ui.ctx.time, self.v.bar_cover_since, 0.34)
            } else {
                1.
            };
            let sliding = ease < 1. && turned.is_some() && waiting.is_none();
            if sliding {
                ui.ctx.request_repaint();
            }
            if let Some(before) = waiting {
                // Makes room for the cover that is on its way.
                let away = ui
                    .ctx
                    .animate_bool(ui.make_id("make-room"), true, Tuning::new(0.4, 1.));
                let art = before.map(|t| t.art).unwrap_or_default();
                let k = 1. - 0.12 * away;
                self.cover_squashed(ui, cover.scale_from_center(k, k), &art, false, Icon::Music, 1., 0.35 * away);
            } else if sliding {
                if ease < 0.5 {
                    if let Some(old) = &turned {
                        let p = (ease / 0.5).clamp(0., 1.);
                        let ang = p * std::f32::consts::FRAC_PI_2;
                        let c = vec2(
                            cover.center().x - sign * cover.width() * 0.10 * ang.sin(),
                            cover.center().y,
                        );
                        let cb = Rect::from_center_size(
                            c,
                            vec2(
                                cover.width() * ang.cos().max(0.03),
                                cover.height() * (1. - 0.05 * ang.sin()),
                            ),
                        );
                        self.cover_squashed(
                            ui,
                            cb,
                            old,
                            false,
                            Icon::Music,
                            1.,
                            ang.sin() * 0.4,
                        );
                    }
                } else {
                    let q = ((ease - 0.5) / 0.5).clamp(0., 1.);
                    let ang = (1. - q) * std::f32::consts::FRAC_PI_2;
                    let c = vec2(
                        cover.center().x + sign * cover.width() * 0.10 * ang.sin(),
                        cover.center().y,
                    );
                    let cb = Rect::from_center_size(
                        c,
                        vec2(
                            cover.width() * ang.cos().max(0.03),
                            cover.height() * (1. - 0.05 * ang.sin()),
                        ),
                    );
                    self.cover_squashed(ui, cb, &t.art, false, Icon::Music, 1., ang.sin() * 0.32);
                }
            } else if t.narration.is_some() {
                dj::artwork(ui, cover, &audio);
            } else {
                self.cover(ui, cover, &t.art, false, Icon::Music);
            }
            ui.opacity = page;
            if self.v.flight.is_none() {
                let id = ui.make_id("make-room");
                ui.ctx.set(id, rust_glass::animation::Spring::new(0.));
            }
            if hit(ui, "full", cover, tr("Now Playing")).0.clicked() {
                self.expand_player()
            }
            let tw = edge - a.left() - if small { 95. } else { 141. };
            let title = sub(a, 92., 17., tw, 28.);
            let ar = sub(a, 92., 45., tw, 26.);
            let mut secondary = false;
            let age = (ui.ctx.time - self.v.bar_since) as f32;
            let turning = old.is_some()
                && !self.extra.reduce
                && age < look::rise_length(&t.title).max(look::rise_length(&t.artist_names)) + 0.13;
            if turning {
                let lines = [
                    (title, 16., Weight::Semibold, WHITE, 0.),
                    (ar, 14., Weight::Regular, MUTED, 0.06),
                ];
                for (n, (area, size, weight, color, wait)) in lines.into_iter().enumerate() {
                    if let Some(old) = &old {
                        let s = if n == 0 { &old.title } else { &old.artist_names };
                        look::rise(ui, area, s, size, weight, color, age - wait, true, sign);
                    }
                    let s = if n == 0 { &t.title } else { &t.artist_names };
                    look::rise(ui, area, s, size, weight, color, age - wait - 0.07, false, sign);
                }
            } else {
                let (r, h) = hit(ui, "title", title, &t.title);
                look::marquee(
                    ui,
                    title,
                    &t.title,
                    16.,
                    Weight::Semibold,
                    WHITE.lerp(ACCENT, h),
                );
                if r.clicked() {
                    self.expand_player()
                }
                self.v
                    .right_targets
                    .push((cover.union(title).union(ar), Menu::track(t.clone(), None)));
                let mut artist_targets = Vec::new();
                let bar_artists = if t.explicit {
                    let x = ar.left() + explicit_badge(ui, sub(ar, 0., 0., 17., ar.height()));
                    rect(x, ar.top(), (ar.width() - 22.).max(0.), ar.height())
                } else {
                    ar
                };
                let artist_hit = artist_links(
                    ui,
                    ui.make_id("bar-artists"),
                    bar_artists,
                    &t.artists,
                    &t.artist_names,
                    14.,
                    Weight::Regular,
                    MUTED,
                    &mut artist_targets,
                );
                for (rect, artist) in artist_targets {
                    self.v.right_targets.push((rect, Menu::artist(artist)));
                }
                let mut artist_menu = false;
                if let Some(hit) = artist_hit {
                    if hit.secondary {
                        self.popup(ui.ctx, Menu::artist(hit.artist));
                        artist_menu = true;
                    } else {
                        self.open(ui.ctx, &hit.artist.uri);
                    }
                }
                secondary = self.v.menu.is_none()
                    && !artist_menu
                    && (r.secondary_clicked
                        || ui.ctx.input.secondary_clicked
                            && ui.ctx.input.pointer.is_some_and(|p| {
                                cover.contains(p) || title.contains(p) || ar.contains(p)
                            }));
            }
            if !small
                && t.narration.is_none()
                && !local_files::is_local_uri(&t.uri)
                && icon(
                    ui,
                    "fav",
                    rect(edge - 44., a.top() + 28., 38., 38.),
                    Icon::Heart,
                    tr("Like"),
                    self.saved(&t.uri),
                )
            {
                self.like(ui.ctx, t)
            }
            if secondary && t.narration.is_none() {
                self.popup(ui.ctx, Menu::track(t.clone(), None))
            }
        } else {
            self.cover(ui, cover, &ImageSet::default(), false, Icon::Heart);
            let tw = edge - a.left() - 94.;
            text(
                ui,
                sub(a, 92., 17., tw, 28.),
                tr("Liked Songs"),
                16.,
                Weight::Semibold,
                WHITE,
            );
            text(
                ui,
                sub(a, 92., 45., tw, 26.),
                tr("Ready to play"),
                14.,
                Weight::Regular,
                MUTED,
            );
            if hit(ui, "liked", cover, tr("Liked Songs")).0.clicked() {
                self.go(Route::item(LIKED))
            }
        }
        let y = a.top() + 8.;
        // A new song pushes the button in its direction, a kick lights it up.
        let pushed = (ui.ctx.time - self.v.bar_since) as f32;
        let push = self.v.bar_sign * touch::nudge(ui, pushed);
        let button = rect(x - 22. + push, y, 44., 44.);
        let kick = self.v.beat.meter.kick();
        if kick > 0.01 {
            let halo = button.expand(1. + 3. * kick);
            ui.painter().shadow(halo, Corner::Capsule, 11., Color::white(0.26 * kick));
        }
        if play_in(
            ui,
            "play",
            button,
            audio.is_playing(),
            audio.audio_loading || self.v.pending_play.is_some(),
            text_color(),
        ) {
            self.toggle()
        }
        for (dx, i, s, on) in [
            (-110., Icon::Shuffle, tr("Shuffle"), audio.shuffle),
            (-57., Icon::Backward, tr("Previous"), false),
            (57., Icon::Forward, tr("Next"), false),
            (
                110.,
                if audio.repeat == RepeatMode::Track {
                    Icon::RepeatOne
                } else {
                    Icon::Repeat
                },
                tr("Repeat"),
                audio.repeat != RepeatMode::Off,
            ),
        ] {
            if audio.context_uri == rustify_core::dj::URI
                && matches!(i, Icon::Shuffle | Icon::Repeat | Icon::RepeatOne)
            {
                if dx > 0.
                    && audio
                        .now_playing
                        .as_ref()
                        .is_some_and(|t| t.narration.is_some())
                    && icon(
                        ui,
                        "skip-dj",
                        rect(x + dx - 19., y + 3., 38., 38.),
                        Icon::Music,
                        tr("Skip speech"),
                        false,
                    )
                {
                    self.dj_skip_speech(ui.ctx);
                }
                continue;
            }
            if icon(ui, s, rect(x + dx - 19., y + 3., 38., 38.), i, s, on) {
                match i {
                    Icon::Shuffle => self.toggle_shuffle_active(),
                    Icon::Backward => self.skip(-1),
                    Icon::Forward => self.skip(1),
                    _ => self.cycle_repeat_active(),
                }
            }
        }
        self.progress(ui, rect(edge, a.top() + 56., width, 32.));
        let m = &mut self.v.marks;
        m.bar = Some(rect(edge, a.top() + 58., width, 28.));
        m.buttons = Some(rect(x - 121., a.top() + 6., 242., 48.));
        let right = a.right() - 14.;
        let start = x + width * 0.5 + 5.;
        let step = if small { 32. } else { 37. };
        let n = 3.;
        let mut xx = right - step * n;
        let vol = (xx - start - 50.).clamp(34., 193.);
        let start = xx - 6. - vol;
        self.dj_button(rect(start - 43., a.center().y - 19., 38., 38.));
        self.volume(ui, rect(start, a.top() + 30., vol, 34.));
        self.v.marks.volume = Some(rect(start, a.top() + 30., vol, 34.));
        self.v.marks.panes = Some(rect(xx, a.center().y - step * 0.5, step * 2., step));
        let items = [
            (
                Icon::Lyrics,
                tr("Lyrics"),
                self.v.pane == Pane::Lyrics || self.v.expanded && self.v.stage.mode == 1,
            ),
            (Icon::MusicQueue, tr("Queue"), self.v.pane == Pane::Queue),
        ];
        for (s, label, on) in items {
            let b = rect(xx, a.center().y - step * 0.5, step, step);
            if icon(ui, label, b, s, label, on) {
                match s {
                    Icon::Lyrics if self.v.expanded => {
                        self.show_mode(if self.v.stage.mode == 1 { 0 } else { 1 })
                    }
                    Icon::Lyrics => self.v.pane = if on { Pane::None } else { Pane::Lyrics },
                    _ => self.v.pane = if on { Pane::None } else { Pane::Queue },
                }
            }
            xx += step;
        }
        let b = rect(xx, a.center().y - step * 0.5, step, step);
        self.v.player_more = Some(b);
        let more = Id::new("player-more");
        let progress = rust_glass::widgets::popup::popup_progress(ui.ctx, more);
        let opacity = ui.opacity;
        ui.opacity = opacity * (1. - smoothstep(0., 0.4, progress));
        let clicked = icon(
            ui,
            "player-more",
            b,
            Icon::Ellipsis,
            tr("More options"),
            ui.ctx.popup_open(more),
        );
        ui.opacity = opacity;
        if clicked {
            self.v.search_history_open = false;
            self.v.menu = None;
            if self.dj.open {
                self.dj_escape(ui.ctx);
            }
            ui.ctx.set_popup(more, true);
        }
    }
    pub fn player_more(&mut self, ctx: &mut Context) {
        let Some(home) = self.v.player_more else {
            return;
        };
        let id = Id::new("player-more");
        let details_on = self.v.pane == Pane::Details;
        let connect_on = self.v.pane == Pane::Connect;
        let expanded_on = self.v.expanded;
        let dock_on = self.extra.dock.on;
        let mut action = None;
        popup(ctx, id, home, 236., |ui| {
            let row_h = 42.;
            ui.spacing = 0.;
            for (i, icon_kind, label, on) in [
                (0u8, Icon::TrackDetails, tr("Track details"), details_on),
                (1, Icon::Connect, tr("Connect"), connect_on),
                (
                    2,
                    if expanded_on {
                        Icon::ArrowsIn
                    } else {
                        Icon::ArrowsOut
                    },
                    tr("Now Playing"),
                    expanded_on,
                ),
                (3, Icon::Dock, dock::NAME, dock_on),
            ] {
                if i == 3 && !dock::POSSIBLE {
                    continue;
                }
                let b = row(ui, row_h);
                let (r, hover) = hit(ui, ("player-more-item", i), b, label);
                ui.painter()
                    .fill(b, 13., Color::white(if on { 0.13 } else { 0.08 * hover }));
                let color = if on { ACCENT } else { text_color() };
                if i == 3 {
                    // This one stays open, so the switch can be seen moving.
                    let mut shown = on;
                    let at = sub(b, b.width() - 58., (row_h - 32.) * 0.5, 50., 32.);
                    if ui.in_rect("dock-switch", at, |ui| ui.add(switch(&mut shown).scale(0.72))).changed() {
                        action = Some(i);
                    }
                }
                ui.painter().icon(
                    rect(b.left() + 14., b.center().y - 10., 20., 20.).center(),
                    20.,
                    icon_kind,
                    color,
                );
                text(
                    ui,
                    sub(b, 46., 0., b.width() - 56., row_h),
                    label,
                    14.,
                    Weight::Medium,
                    color,
                );
                if r.clicked() {
                    action = Some(i);
                }
            }
        });
        if action == Some(3) {
            self.switch_dock(ctx);
        } else if let Some(a) = action {
            ctx.set_popup(id, false);
            match a {
                0 => {
                    self.v.pane = if details_on {
                        Pane::None
                    } else {
                        Pane::Details
                    }
                }
                1 => {
                    if connect_on {
                        self.v.pane = Pane::None;
                    } else {
                        self.connect.refresh();
                        self.v.pane = Pane::Connect;
                    }
                }
                _ => self.expand_player(),
            }
            ctx.request_repaint();
        }
    }
    fn queue_group(
        &mut self,
        ui: &mut Ui,
        id: &'static str,
        label: &str,
        entries: &mut Vec<QueueEntry>,
        clear: bool,
    ) {
        let b = row(ui, 26.);
        if b.intersects(&ui.clip) {
            text(
                ui,
                sub(b, 0., 0., b.width() - 82., 26.),
                label,
                13.5,
                Weight::Semibold,
                ACCENT,
            );
            if clear
                && self.remote_target().is_none()
                && pill(
                    ui,
                    "clear",
                    sub(b, b.width() - 75., 0., 75., 26.),
                    tr("Clear"),
                    None,
                    false,
                )
            {
                self.player.send(PlayerCommand::ClearQueue)
            }
        }
        if entries.is_empty() {
            return;
        }
        let before: Vec<usize> = entries.iter().map(|e| e.snapshot).collect();
        let old_keys: Vec<String> = entries.iter().map(|e| e.key.clone()).collect();
        let (changed, responses) = ui.reorder_with_responses(id, entries, |ui, entry| {
            let b = row(ui, 44.);
            if !b.intersects(&ui.clip) {
                return;
            }
            let t = &entry.item.track;
            let hovered = ui
                .ctx
                .input
                .pointer
                .is_some_and(|p| b.contains(p) && ui.clip.contains(p));
            let h = ui
                .ctx
                .animate_bool(ui.make_id((id, &entry.key, "hover")), hovered, Tuning::SNAP);
            ui.painter().fill(b, 12., Color::white(0.085 * h));
            self.cover(ui, sub(b, 5., 6., 32., 32.), &t.art, false, Icon::Music);
            text(
                ui,
                sub(b, 47., 1., b.width() - 52., 21.),
                &t.title,
                14.,
                Weight::Semibold,
                WHITE,
            );
            let artist_x = if t.explicit {
                47. + explicit_badge(ui, sub(b, 47., 21., 17., 19.))
            } else {
                47.
            };
            text(
                ui,
                sub(b, artist_x, 21., (b.width() - artist_x - 5.).max(10.), 19.),
                &t.artist_names,
                12.,
                Weight::Regular,
                MUTED,
            );
        });
        if changed {
            let mut from_local = 0usize;
            let mut to_local = 0usize;
            let mut best = 0usize;
            for (old_i, key) in old_keys.iter().enumerate() {
                if let Some(new_i) = entries.iter().position(|e| &e.key == key) {
                    let d = new_i.abs_diff(old_i);
                    if d > best {
                        best = d;
                        from_local = old_i;
                        to_local = new_i;
                    }
                }
            }
            if best > 0 {
                if let (Some(from), Some(to)) = (
                    before.get(from_local).copied(),
                    before.get(to_local).copied(),
                ) {
                    if from != to {
                        self.player.move_upcoming(from, to);
                    }
                }
            }
            return;
        }
        for (entry, r) in entries.iter().zip(responses.iter()) {
            let t = &entry.item.track;
            if r.rect.intersects(&ui.clip) {
                self.v.right_targets.push((r.rect, Menu::track(t.clone(), None)));
            }
            if r.clicked() {
                if self.remote_target().is_some() {
                    ui.ctx.toast(
                        Some(Icon::Info),
                        tr("Queue is controlled on the active device."),
                    );
                } else {
                    self.player.play_upcoming(entry.snapshot)
                }
            }
            if r.secondary_clicked {
                self.popup(ui.ctx, Menu::track(t.clone(), None))
            }
        }
    }
    pub fn drawer(&mut self, ctx: &mut Context, a: Rect, pane_t: f32) {
        if self.v.pane != Pane::None {
            self.v.last_pane = self.v.pane
        }
        let pane = self.v.last_pane;
        Panel::new("drawer", a)
            .presence(pane_t)
            .order(Order::Window)
            .padding(17.)
            .corner(28.)
            .show(ctx, |ui| {
                ui.clip = a.scale_from_center(0.86 + 0.14 * pane_t, 0.64 + 0.36 * pane_t);
                let b = row(ui, 40.);
                if pane == Pane::Queue {
                    let tabs = sub(b, 0., 1., b.width() - 45., 36.);
                    ui.in_rect("queue-tabs", tabs, |ui| {
                        ui.add(
                            choice(&mut self.v.history_tab, &[tr("Queue"), tr("Recents")])
                                .width(tabs.width()),
                        )
                    });
                } else if matches!(pane, Pane::Connect | Pane::AudioOutput | Pane::Details) {
                    let title = match pane {
                        Pane::Connect => tr("Connect"),
                        Pane::AudioOutput => tr("Audio output"),
                        _ => tr("Now Playing"),
                    };
                    text(
                        ui,
                        sub(b, 0., 0., b.width() - 45., 40.),
                        title,
                        21.,
                        Weight::Bold,
                        WHITE,
                    );
                } else {
                    text(ui, b, tr("Lyrics"), 23., Weight::Bold, WHITE);
                    if icon(
                        ui,
                        "expand",
                        sub(b, b.width() - 80., 2., 36., 36.),
                        Icon::Expand,
                        tr("Expand lyrics"),
                        false,
                    ) {
                        self.v.pane = Pane::None;
                        self.v.expanded = true;
                        self.show_mode(1)
                    }
                }
                if icon(
                    ui,
                    "close",
                    sub(b, b.width() - 36., 2., 36., 36.),
                    Icon::Close,
                    tr("Close"),
                    false,
                ) {
                    self.v.pane = Pane::None
                }
                let audio = self.audio.clone();
                if pane == Pane::Connect {
                    self.connect_pane(ui);
                    return;
                }
                if pane == Pane::AudioOutput {
                    self.devices(ui);
                    return;
                }
                if pane == Pane::Details {
                    self.companion(ui);
                    return;
                }
                if pane == Pane::Queue {
                    if self.v.history_tab == 1 {
                        self.recent_drawer(ui);
                        return;
                    }
                    if let Some(t) = &audio.now_playing {
                        let b = row(ui, 58.);
                        self.v.right_targets.push((b, Menu::track(t.clone(), None)));
                        surface(ui, b, 16., 0.3);
                        self.cover(ui, sub(b, 6., 6., 44., 44.), &t.art, false, Icon::Music);
                        text(
                            ui,
                            sub(b, 60., 6., b.width() - 66., 20.),
                            tr("NOW PLAYING"),
                            10.5,
                            Weight::Bold,
                            ACCENT,
                        );
                        text(
                            ui,
                            sub(b, 60., 25., b.width() - 66., 23.),
                            &t.title,
                            15.,
                            Weight::Semibold,
                            WHITE,
                        );
                        let current = hit(ui, "current", b, &t.title).0;
                        if current.clicked() {
                            self.v.expanded = true;
                            self.v.pane = Pane::None
                        } else if current.secondary_clicked {
                            self.popup(ui.ctx, Menu::track(t.clone(), None))
                        }
                    }
                    if audio.upcoming.is_empty() {
                        let a = row(ui, 144.);
                        center(ui, a, tr("Queue is empty"), 19., Weight::Semibold, WHITE);
                        center(
                            ui,
                            a.translate(vec2(0., 30.)),
                            tr("Add a track from its menu."),
                            14.,
                            Weight::Regular,
                            MUTED,
                        );
                        return;
                    }
                    let mut counts: HashMap<String, usize> = HashMap::new();
                    let mut entries = Vec::with_capacity(audio.upcoming.len());
                    for (n, item) in audio.upcoming.iter().enumerate() {
                        let count = counts.entry(item.track.uri.clone()).or_default();
                        let key = format!("{}#{}", item.track.uri, *count);
                        *count += 1;
                        entries.push(QueueEntry {
                            snapshot: n,
                            key,
                            item: item.clone(),
                        });
                    }
                    let mut user = Vec::new();
                    let mut context = Vec::new();
                    let mut autoplay = Vec::new();
                    for entry in entries {
                        match entry.item.source {
                            UpcomingSource::UserQueue(_) => user.push(entry),
                            UpcomingSource::Context(_) => context.push(entry),
                            UpcomingSource::Autoplay(_) => autoplay.push(entry),
                        }
                    }
                    ScrollArea::new().id("songs").fade(6., 24.).show(ui, |ui| {
                        ui.spacing = 2.;
                        if !user.is_empty() {
                            self.queue_group(
                                ui,
                                "queue-user",
                                tr("Next in queue"),
                                &mut user,
                                true,
                            );
                        }
                        if !context.is_empty() {
                            self.queue_group(
                                ui,
                                "queue-context",
                                if audio.context_label.is_empty() {
                                    tr("Next up")
                                } else {
                                    audio.context_label.as_str()
                                },
                                &mut context,
                                false,
                            );
                        }
                        if !autoplay.is_empty() {
                            self.queue_group(
                                ui,
                                "queue-autoplay",
                                tr("Autoplay"),
                                &mut autoplay,
                                false,
                            );
                        }
                    })
                } else {
                    if let Some(song) = &audio.now_playing {
                        self.verse(ui, ui.available(), song, audio.position_ms, false, false, false)
                    } else {
                        empty(
                            ui,
                            Icon::Mic,
                            tr("Lyrics"),
                            tr("Select a song from Spotify."),
                        )
                    }
                }
            });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lyric_boundaries() {
        let mut l = lyrics::Lyrics::default();
        l.lines = vec![
            lyrics::LyricLine {
                start_ms: 600,
                ..Default::default()
            },
            lyrics::LyricLine {
                start_ms: 1400,
                ..Default::default()
            },
        ];
        assert_eq!(active_line(&l, 501), None);
        assert_eq!(active_line(&l, 600), Some(0));
        assert_eq!(active_line(&l, 1400), Some(1));
        l.sync_type = "UNSYNCED".into();
        assert_eq!(active_line(&l, 1400), None)
    }
    #[test]
    fn a_clip_loops_without_a_jump() {
        let len = 160;
        let weight = |at: f64| {
            let mut w = vec![0i32; len];
            for (n, part) in clip_mix(at, len, true) {
                w[n] += part as i32
            }
            assert_eq!(w.iter().sum::<i32>(), 256, "{at}");
            w
        };
        // No step of a hundredth of a picture may change the mix abruptly,
        // over two full rounds and across both seams.
        let mut before = weight(0.);
        for i in 1..32_000 {
            let now = weight(i as f64 * 0.01);
            let change: i32 = now.iter().zip(&before).map(|(a, b)| (a - b).abs()).sum();
            assert!(change <= 24, "{i}: {change}");
            before = now
        }
        assert_eq!(clip_mix(5.7, len, false)[0], (5, 256));
        assert_eq!(clip_mix(3.2, 1, true)[0], (0, 256));
    }
    #[test]
    fn progress_updates_once_per_playback_tick() {
        assert_eq!(displayed_progress(124, 1000, None, false), 0.);
        assert_eq!(displayed_progress(124, 1000, None, true), 0.124);
        assert_eq!(displayed_progress(125, 1000, None, false), 0.125);
        assert_eq!(displayed_progress(999, 1000, None, false), 0.875);
        assert_eq!(displayed_progress(999, 1000, Some(0.42), false), 0.42);
    }
    #[test]
    fn canvas_metadata_errors_are_retried_not_cached_missing() {
        let mut m = Movie::default();
        m.meta_failed(10.);
        assert_eq!(m.available, None);
        assert!(!m.meta_due(11.4));
        assert!(m.meta_due(12.));
        m.meta_failed(12.);
        assert!(!m.meta_due(15.9));
        assert!(m.meta_due(16.));
        m.meta_loaded(canvas::CanvasInfo::default());
        assert_eq!(m.available, Some(true));
        assert!(m.info.is_some());
        assert!(m.meta_due(0.));
        m.meta_missing();
        assert_eq!(m.available, Some(false));
        assert!(m.info.is_none());
    }
    #[test]
    fn canvas_tokens_and_video_failures_keep_canvas_known() {
        let mut m = Movie::default();
        let first = m.next_token();
        let second = m.next_token();
        assert!(second > first);
        m.meta_loaded(canvas::CanvasInfo::default());
        m.video_failed(5.);
        assert_eq!(m.available, Some(true));
        assert!(!m.video_due(6.4));
        assert!(m.video_due(6.5));
        m.video_failed(7.);
        assert_eq!(m.available, Some(true));
        m.video_failed(12.);
        assert_eq!(m.available, Some(false));
        assert!(!m.video_due(100.));
        m.video_loaded(20., vec![Arc::new(vec![0; 16])]);
        assert_eq!(m.available, Some(true));
        assert_eq!(m.frames.len(), 1);
        assert!(m.video_due(20.));
    }
}
