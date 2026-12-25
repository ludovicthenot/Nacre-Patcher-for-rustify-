//! The drawer and the stage share the playback timeline and highlight settings.
use super::*;
use rust_glass::widgets::scroll::{restore_scroll_offset, scroll_position, set_scroll_offset};
use std::rc::Rc;

fn interval(l: &lyrics::Lyrics, n: usize, duration: u64) -> u64 {
    let x = &l.lines[n];
    let next = l.lines.get(n + 1).map(|p| p.start_ms).unwrap_or(duration);
    x.end_ms
        .filter(|ms| *ms > x.start_ms)
        .unwrap_or(next)
        .min(next)
        .saturating_sub(x.start_ms)
        .max(1)
}
/// The transfer between colors always runs downwards. Without granular
/// timestamps every glyph of the phrase shares the same advancing edge.
fn fill_at(line: &lyrics::LyricLine, now: u64, length: u64) -> impl Fn(usize) -> (f32, f32) {
    let end = line.start_ms.saturating_add(length);
    let cues = &line.syllables;
    let n = cues.partition_point(|cue| cue.start_ms <= now);
    let timed = cues.last().is_some_and(|c| c.start_ms < end);
    let (start, stop, from, until) = if !timed {
        (0, usize::MAX, line.start_ms, end)
    } else if n == 0 {
        (0, usize::MAX, line.start_ms, line.start_ms)
    } else {
        let cue = &cues[n - 1];
        let next = cues.get(n);
        let limit = next.map_or(end, |s| s.start_ms);
        (
            cue.start,
            next.map_or(usize::MAX, |s| s.start),
            cue.start_ms,
            cue.end_ms.unwrap_or(limit).min(limit),
        )
    };
    let duration = until.saturating_sub(from);
    // Finish just before the next cue. Long instrumental gaps shouldn't
    // stretch a single short phrase out for many seconds.
    let fraction = if duration == 0 {
        0.
    } else {
        (now.saturating_sub(from) as f32 / (duration.min(6000) as f32 * 0.9)).min(1.)
    };
    let amount = fraction * (1. + 0.34 * fraction * (1. - fraction));
    // Both endpoints are at rest, including short syllables and seek jumps.
    let envelope = (4. * fraction * (1. - fraction)).powi(2);
    let lift = if timed { 0.095 } else { 0.048 } * envelope;
    move |byte| {
        if byte < start {
            (1., 0.)
        } else if byte >= stop {
            (0., 0.)
        } else {
            (amount, lift)
        }
    }
}

/// The words of a line as byte ranges. Scripts without spaces go letter by
/// letter.
fn words(text: &str) -> Vec<std::ops::Range<usize>> {
    let dense = |c: char| matches!(c as u32, 0x3040..=0x30ff | 0x3400..=0x9fff);
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    let mut open = false;
    for (i, c) in text.char_indices() {
        let end = i + c.len_utf8();
        if c.is_whitespace() {
            open = false;
        } else if open && !dense(c) {
            out.last_mut().unwrap().end = end;
        } else {
            out.push(i..end);
            open = !dense(c);
        }
    }
    out
}
/// Gives every word of a line its own time. Spotify times most songs by the
/// line only, so there the words share it by their length, no slower than
/// somebody sings.
fn timed_words(line: &lyrics::LyricLine, length: u64) -> lyrics::LyricLine {
    if !line.syllables.is_empty() {
        return line.clone();
    }
    let ranges = words(&line.words);
    let weight = |r: &std::ops::Range<usize>| line.words[r.clone()].chars().count() as f32 + 1.8;
    let total: f32 = ranges.iter().map(weight).sum();
    let span = (length as f32 * 0.92).min(500. + total * 175.);
    let mut at = 0.;
    let syllables = ranges
        .iter()
        .map(|r| {
            let start_ms = line.start_ms + (span * at / total) as u64;
            at += weight(r);
            lyrics::Syllable {
                start: r.start,
                start_ms,
                end_ms: Some(line.start_ms + (span * at / total) as u64),
            }
        })
        .collect();
    lyrics::LyricLine {
        syllables,
        ..line.clone()
    }
}
/// How large each word is right now. It swells as it is sung and settles again
/// while the next one takes over.
fn swells(line: &lyrics::LyricLine, now: u64, end: u64) -> Vec<(std::ops::Range<usize>, f32)> {
    let cues = &line.syllables;
    words(&line.words)
        .into_iter()
        .map(|r| {
            let own = |c: &&lyrics::Syllable| r.contains(&c.start);
            let Some(first) = cues.iter().find(own) else {
                return (r, 0.);
            };
            let last = cues.iter().filter(own).last().unwrap_or(first);
            let next = cues.iter().find(|c| c.start >= r.end).map_or(end, |c| c.start_ms);
            let until = last.end_ms.unwrap_or(next).min(next);
            if now < first.start_ms {
                return (r, 0.);
            }
            let up = look::ease_out((now - first.start_ms) as f32 / 260.);
            let down = 1. - look::ease_out(now.saturating_sub(until) as f32 / 620.);
            // A word grows by its share of the space around it, never into
            // its neighbours, so a long one grows less.
            let room = (4. / line.words[r.clone()].chars().count().max(1) as f32).min(1.);
            (r, 0.10 * room * up * down)
        })
        .collect()
}

/// No words here, only a pause between them.
fn silent(words: &str) -> bool {
    !words.chars().any(char::is_alphanumeric)
}

/// One entry on screen: a line, or a rest while nobody sings.
#[derive(Clone, Debug)]
struct Part {
    line: lyrics::LyricLine,
    until: u64,
    rest: bool,
}
/// A rest shorter than this is a breath.
const REST: u64 = 3_000;

fn take_rest(out: &mut Vec<Part>, from: u64, until: u64) {
    if let Some(last) = out.last_mut() {
        if last.rest || until.saturating_sub(from) < REST {
            last.until = until;
            return;
        }
        last.until = from;
    } else if until.saturating_sub(from) < REST {
        return;
    }
    let line = lyrics::LyricLine { start_ms: from, ..Default::default() };
    out.push(Part { line, until, rest: true });
}
/// The lyrics with a time for every word and with the rests between them.
fn parts(l: &lyrics::Lyrics, duration: u64) -> Vec<Part> {
    if l.sync_type == "UNSYNCED" {
        let part = |line: &lyrics::LyricLine| Part { line: line.clone(), until: 0, rest: false };
        return l.lines.iter().map(part).collect();
    }
    let mut out: Vec<Part> = Vec::with_capacity(l.lines.len() + 4);
    for (i, x) in l.lines.iter().enumerate() {
        let next = l.lines.get(i + 1).map_or(duration.max(x.start_ms + 1), |n| n.start_ms);
        if out.is_empty() && !silent(&x.words) {
            take_rest(&mut out, 0, x.start_ms);
        }
        if silent(&x.words) {
            take_rest(&mut out, x.start_ms, next);
            continue;
        }
        let line = timed_words(x, interval(l, i, duration));
        // Where it is not known when a line ends, singers get some time.
        let done = x.end_ms.filter(|&e| e > x.start_ms).unwrap_or_else(|| {
            line.syllables.last().map_or(x.start_ms, |s| s.end_ms.unwrap_or(s.start_ms)) + 2_500
        });
        out.push(Part { line, until: next, rest: false });
        if next.saturating_sub(done) >= 5_000 {
            take_rest(&mut out, done, next);
        }
    }
    while out.last().is_some_and(|p| p.rest) {
        out.pop();
    }
    if let Some(last) = out.last_mut() {
        last.until = last.until.max(duration);
    }
    out
}

/// Everything about the lyrics that only changes with the song or the space.
struct Score {
    parts: Vec<Part>,
    heights: Vec<f32>,
    /// Width at which the rows of a line are about equally long.
    widths: std::cell::RefCell<Vec<Option<f32>>>,
}
impl Score {
    /// Middle of an entry below the top of the first one.
    fn middle(&self, n: usize) -> f32 {
        self.heights[..n].iter().sum::<f32>() + self.heights[n] * 0.5
    }
}
/// Breaks a line so that no single word is left alone in its last row.
fn balanced(ui: &mut Ui, words: &str, style: &TextStyle, wrap: f32) -> f32 {
    let tall = ui.layout_text(words, style).size.y;
    if tall < style.size * 2. {
        return wrap;
    }
    let (mut low, mut high) = (wrap * 0.45, wrap);
    for _ in 0..6 {
        let middle = (low + high) * 0.5;
        if ui.layout_text(words, &style.clone().wrap(middle)).size.y > tall + 1. {
            low = middle
        } else {
            high = middle
        }
    }
    high.ceil()
}

/// Mother-of-pearl from left to right.
fn pearl(x: f32) -> Color {
    use meter::{MINT, ROSE, SKY};
    let x = x.clamp(0., 1.) * 2.;
    if x < 1. {
        ROSE.lerp(MINT, x)
    } else {
        MINT.lerp(SKY, x - 1.)
    }
}
/// The rest of the way of something that comes to a stop, 1 to 0.
fn settle(age: f32) -> f32 {
    let w = age.max(0.) * std::f32::consts::TAU / 0.56;
    (1. + w) * (-w).exp()
}
/// Up and down again while `t` goes from 0 to 1.
fn bump(t: f32) -> f32 {
    (std::f32::consts::PI * t.clamp(0., 1.)).sin().powi(2)
}

/// A word, or a part of one, while the light crosses it.
#[derive(Clone, Copy)]
struct Cue {
    /// Bytes in the line.
    start: usize,
    end: usize,
    from: f32,
    until: f32,
    /// Left and right edge in the layout.
    x: (f32, f32),
}
impl Cue {
    /// How much a word shines. Only one that is held does.
    fn glow(&self, now: f32) -> f32 {
        let held = look::smooth((self.until - self.from - 420.) / 900.);
        held * bump((now - self.from) / (self.until - self.from + 420.))
    }
}
fn cues(line: &lyrics::LyricLine, until: u64, l: &rust_glass::text::TextLayout) -> Vec<Cue> {
    let s = &line.syllables;
    (0..s.len())
        .map(|i| {
            let next = s.get(i + 1);
            let stop = next.map_or(line.words.len(), |n| n.start);
            let end = s[i].start + line.words[s[i].start..stop].trim_end().len();
            let limit = next.map_or(until, |n| n.start_ms);
            let done = s[i].end_ms.unwrap_or(limit).min(limit).min(s[i].start_ms + 6_000);
            let (left, right) = (l.caret(s[i].start), l.caret(end));
            // The caret after the last letter of a row may be in the next one.
            let edge = if right.1 == left.1 { right.0 } else { left.0 + l.font_size };
            Cue {
                start: s[i].start,
                end: end.max(s[i].start + 1),
                from: s[i].start_ms as f32,
                until: done.max(s[i].start_ms + 1) as f32,
                x: (left.0, edge),
            }
        })
        .collect()
}

/// Text out of focus: the same letters a few times around their place.
fn unsharp(ui: &mut Ui, at: Vec2, l: &Rc<rust_glass::text::TextLayout>, c: Color, scale: f32, about: Vec2, r: f32) {
    let mut p = ui.painter();
    if r < 0.35 {
        return p.text_scaled(at, l, c, scale, about);
    }
    const RING: usize = 8;
    // Together they cover as much as the sharp letters did.
    let each = 1. - (1. - c.a.min(0.99)).powf(1. / (RING + 1) as f32);
    let c = Color { a: each, ..c };
    p.text_scaled(at, l, c, scale, about);
    for i in 0..RING {
        let (sin, cos) = (i as f32 * std::f32::consts::TAU / RING as f32 + 0.39).sin_cos();
        let by = vec2(cos, sin) * r * if i % 2 == 0 { 1. } else { 0.62 };
        p.text_scaled(at + by, l, c, scale, about + by);
    }
}

/// Three pearls that fill while nobody sings and leave as the words return.
fn pearls(ui: &mut Ui, left: Vec2, size: f32, part: &Part, now: u64, lit: f32, dim: f32, still: bool) {
    let (from, until) = (part.line.start_ms as f32, part.until as f32);
    let now = now as f32;
    let way = ((now - from) / (until - from - 500.).max(1.)).clamp(0., 1.);
    let leaving = if still { 0. } else { look::smooth((now - until + 420.) / 400.) * lit };
    // Slow enough to be a breath, not a blink.
    let breath = if still { 0. } else { ((now - from) / 1000. * 2.1).sin() * 0.05 * lit };
    let k = (0.62 + 0.38 * lit + breath) * (1. + 0.5 * bump(leaving)) * (1. - leaving);
    let gap = size * 0.56;
    // The first one stands where the words of a line begin.
    let middle = left + vec2(gap * k.min(1.) + size * 0.16 * k, 0.);
    let mut p = ui.painter();
    for i in 0..3 {
        let full = look::smooth(way * 3. - i as f32) * lit;
        let r = size * (0.115 + 0.045 * full) * k;
        let c = middle + vec2((i as f32 - 1.) * gap * k.min(1.), 0.);
        let hue = pearl(i as f32 * 0.5);
        if full > 0.01 {
            p.shadow(Rect::from_center_size(c, Vec2::splat(r * 2.)), r, r * 2.4, hue.fade(0.45 * full));
        }
        let base = WHITE.fade(dim * (1. - leaving));
        p.fill(Rect::from_center_size(c, Vec2::splat(r * 2.)), r, base.lerp(hue.lerp(WHITE, 0.55), full));
    }
}

/// Songs that may have lyrics somewhere.
pub fn sung(uri: &str) -> bool {
    uri.starts_with("spotify:track:") || local_files::is_local_uri(uri)
}

impl Desk {
    /// Forgets the lyrics that came with other settings.
    pub fn forget_lyrics(&mut self) {
        self.pages.retain(|r, _| !matches!(r, Route::Lyrics(_)));
        self.errors.retain(|r, _| !matches!(r, Route::Lyrics(_)));
    }
    pub fn verse(&mut self, ui: &mut Ui, a: Rect, song: &Track, pos: u64, big: bool, middle: bool, old: bool) {
        let key = Route::Lyrics(song.uri.clone());
        if !old && sung(&song.uri) {
            self.ensure(&key)
        }
        let page = self.pages.get(&key).cloned();
        let Some(Page::Lyrics(l)) = page.as_deref() else {
            if old {
                return;
            }
            if self.loading.contains_key(&key) {
                spinner(ui, a.center(), 1.);
                return;
            }
            let c = a.center() - vec2(0., 34.);
            ui.painter().icon(c - vec2(0., 44.), 34., Icon::Lyrics, WHITE.fade(0.34));
            center(ui, Rect::from_center_size(c, vec2(a.width(), 30.)), tr("Lyrics unavailable"), 21., Weight::Bold, WHITE);
            if sung(&song.uri) {
                let b = Rect::from_center_size(c + vec2(0., 30.), vec2(a.width(), 24.));
                let why = if self.extra.only_spotify_lyrics {
                    tr("Spotify has none for this song.")
                } else {
                    tr("None of the sources has them yet.")
                };
                center(ui, b, why, 14., Weight::Regular, MUTED);
                let b = Rect::from_center_size(c + vec2(0., 78.), vec2(112., 36.));
                if pill(ui, "retry", b, tr("Retry"), Some(Icon::Repeat), false) {
                    self.reload(key)
                }
            }
            return;
        };
        if l.lines.iter().all(|x| silent(&x.words)) {
            center(ui, a, tr("Instrumental"), 22., Weight::Bold, MUTED);
            return;
        }
        let timed = l.sync_type != "UNSYNCED";
        let now = pos.saturating_add_signed(self.extra.offset as i64);
        let still = self.extra.reduce || ui.ctx.theme.reduce_motion;
        let plain = ui.ctx.software_renderer();
        let width = a.width().min(1380.);
        let size = if middle {
            (width * 0.048).clamp(28., 60.)
        } else if big {
            (width * 0.062).clamp(28., 64.)
        } else {
            23.
        } * [0.85, 1., 1.16][self.extra.lyric_size.min(2)]
            * if timed { 1. } else { 0.66 };
        let wrap = width * if big { 0.88 } else { 0.94 };
        let align = if middle {
            TextAlign::Center
        } else if l.is_rtl {
            TextAlign::Right
        } else {
            TextAlign::Left
        };
        let style = TextStyle::new(size).weight(Weight::Bold).wrap(wrap).align(align);
        let b = rect(a.center().x - width * 0.5, a.top(), width, a.height() - 30.);
        if let Some(name) = l.provider_display_name.as_deref().or(l.provider.as_deref()) {
            let line = tf("Lyrics from {name}", &[("name", name)]);
            let foot = rect(b.left() + 6., b.bottom() + 4., width - 12., 24.);
            if middle {
                center(ui, foot, &line, 12., Weight::Medium, MUTED.fade(0.7));
            } else {
                text(ui, foot, &line, 12., Weight::Medium, MUTED.fade(0.7));
            }
        }
        ui.in_rect(("verse", &song.uri, big), b, |ui| {
            let which = l as *const lyrics::Lyrics as usize;
            let id = ui.make_id(("score", which, wrap.to_bits(), size.to_bits(), song.duration_ms));
            let score: Rc<Score> = ui.ctx.try_get(id).unwrap_or_else(|| {
                let parts = parts(l, song.duration_ms);
                let pad = size * if timed { 0.74 } else { 0.42 };
                let tall = |p: &Part| {
                    if p.rest || silent(&p.line.words) {
                        size * 0.9
                    } else {
                        ui.layout_text(&p.line.words, &style).size.y.max(size) + pad
                    }
                };
                let heights: Vec<f32> = parts.iter().map(tall).collect();
                let widths = vec![None; parts.len()].into();
                let score = Rc::new(Score { parts, heights, widths });
                ui.ctx.set(id, score.clone());
                score
            });
            let active = timed
                .then(|| score.parts.partition_point(|p| p.line.start_ms <= now).checked_sub(1))
                .flatten();
            let n = active.unwrap_or(0);
            // The line that is sung sits above the middle: what comes next
            // matters more than what is over.
            let focus = b.height() * if big { 0.40 } else { 0.33 };
            let count = score.parts.len();
            let (lead, tail) = if timed {
                (focus - score.heights[0] * 0.5, b.height() - focus - score.heights[count - 1] * 0.5)
            } else {
                (size, size * 2.)
            };
            let (lead, tail) = (lead.max(0.), tail.max(0.));

            let manual = ui.make_id("manual");
            if ui.ctx.input.scroll.y != 0. && ui.ctx.input.pointer.is_some_and(|p| b.contains(p)) {
                ui.ctx.set(manual, ui.ctx.time + 3.)
            }
            let resume = ui.ctx.try_get::<f64>(manual).unwrap_or(0.);
            let time = ui.ctx.time;
            let free = resume > time;
            if free {
                ui.ctx.request_repaint_after(Duration::from_secs_f64(resume - time + 0.02));
            }
            // The list jumps to the new line at once, and every line comes
            // after it on its own, a little later the further down it is.
            let moves_id = id.with("moves");
            let mut moves: Vec<(f32, f64, usize)> = ui.ctx.try_get(moves_id).unwrap_or_default();
            let last = ui.ctx.try_get::<usize>(id.with("last"));
            if !old && timed && !free && (last != Some(n) || resume > 0.) {
                let y = (lead + score.middle(n) - focus).max(0.);
                if last.is_none() {
                    restore_scroll_offset(ui, "lines", vec2(0., y));
                } else {
                    let by = y - scroll_position(ui, "lines").y;
                    set_scroll_offset(ui, "lines", vec2(0., y));
                    if !still && by.abs() > 0.5 {
                        let far = b.height() * 1.2;
                        moves.push((by.clamp(-far, far), time, n));
                    }
                }
                ui.ctx.set(id.with("last"), n);
                ui.ctx.set(manual, 0f64);
                ui.ctx.request_repaint();
            }
            const LAG: f64 = 0.042;
            moves.retain(|m| time - m.1 < 1.25 + 8. * LAG);
            if !moves.is_empty() {
                ui.ctx.request_repaint();
            }
            ui.ctx.set(moves_id, moves.clone());
            let behind = |i: usize| -> f32 {
                let one = |&(by, at, n): &(f32, f64, usize)| {
                    let late = (i + 1).saturating_sub(n).min(8) as f64 * LAG;
                    by * settle((time - at - late) as f32)
                };
                moves.iter().map(one).sum()
            };
            let place = ui.ctx.animate(id.with("place"), n as f32, Tuning::new(0.5, 1.));
            let loose = ui
                .ctx
                .animate_bool(id.with("free"), free || !timed, Tuning::new(0.35, 1.))
                .clamp(0., 1.);
            let tint = song.color.map(Color::hex).unwrap_or(accent_color()).lerp(WHITE, 0.82);

            ScrollArea::new()
                .id("lines")
                .height(b.height())
                .fade((b.height() * 0.16).min(size * 2.), (b.height() * 0.3).min(size * 4.))
                .show(ui, |ui| {
                    ui.spacing = 0.;
                    ui.space(lead);
                    for (i, part) in score.parts.iter().enumerate() {
                        let spot = row(ui, score.heights[i]);
                        let r = spot.translate(vec2(0., behind(i)));
                        if !ui.clip.intersects(&r.expand(size * 0.3)) {
                            continue;
                        }
                        let empty = part.rest || silent(&part.line.words);
                        let (pressed, h) = if old || !timed || empty {
                            (false, 0.)
                        } else {
                            let (response, h) = hit(ui, i, spot, &part.line.words);
                            (response.clicked(), h)
                        };
                        if pressed {
                            self.seek_active(
                                part.line
                                    .start_ms
                                    .saturating_add_signed(-(self.extra.offset as i64)),
                            );
                            ui.ctx.set(manual, 0.01f64)
                        }
                        let on = active == Some(i);
                        let lit = ui
                            .ctx
                            .animate_bool(id.with(("focus", i)), on, Tuning::new(0.38, 1.))
                            .clamp(0., 1.);
                        let away = i as f32 - place;
                        let dim = if away >= 0. {
                            (0.47 - away * 0.065).max(0.16)
                        } else {
                            (0.34 + away * 0.07).max(0.12)
                        };
                        let dim = dim + (if timed { 0.58 } else { 0.92 } - dim) * loose;
                        if empty {
                            if part.rest {
                                let x = if middle {
                                    r.center().x - size * 0.72
                                } else if l.is_rtl {
                                    b.right() - size * 1.6
                                } else {
                                    b.left() + 6.
                                };
                                // Once it is over nothing is left of it.
                                let dim = dim * 0.8 * (1. + away * 2.).clamp(0., 1.);
                                pearls(ui, vec2(x, r.center().y), size, part, now, lit, dim, still);
                                if on && !old && self.audio.is_playing() {
                                    ui.ctx.request_repaint()
                                }
                            }
                            continue;
                        }
                        let words = &part.line.words;
                        let known = score.widths.borrow()[i];
                        let wide = known.unwrap_or_else(|| {
                            let w = balanced(ui, words, &style, wrap);
                            score.widths.borrow_mut()[i] = Some(w);
                            w
                        });
                        let layout = ui.layout_text(words, &style.clone().wrap(wide));
                        // Lines grow from the side they are read from.
                        let origin = vec2(
                            if middle {
                                b.center().x
                            } else if l.is_rtl {
                                b.right() - 8.
                            } else {
                                b.left() + 6.
                            },
                            r.center().y,
                        );
                        let x = if middle {
                            origin.x - layout.size.x * 0.5
                        } else if l.is_rtl {
                            origin.x - layout.size.x
                        } else {
                            origin.x
                        };
                        let at = vec2(x, r.center().y - layout.size.y * 0.5);
                        let scale = if still || !timed { 1. } else { 0.94 + 0.06 * lit };
                        if h > 0.004 {
                            let mut back = Rect { min: at, max: at + layout.size };
                            back = Rect {
                                min: origin + (back.min - origin) * scale,
                                max: origin + (back.max - origin) * scale,
                            };
                            let back = back.expand2(vec2(14., size * 0.12));
                            ui.painter().fill(back, 16., WHITE.fade(0.07 * h));
                            if big && !middle && !l.is_rtl {
                                let t = rect(back.right() + 12., r.center().y - 11., 60., 22.);
                                let s = part.line.start_ms / 1000;
                                let at = format!("{}:{:02}", s / 60, s % 60);
                                text(ui, t, &at, 13., Weight::Medium, MUTED.fade(h));
                            }
                        }
                        let shade = tint.fade(dim).lerp(WHITE, h * 0.24);
                        let sweep = on && !self.extra.no_sweep && !still;
                        if !sweep {
                            let blur = if still || plain {
                                0.
                            } else {
                                let far = (away.abs() - 0.7).max(0.) * 0.013;
                                size * far.min(0.045) * (1. - loose) * (1. - lit) * (1. - h)
                            };
                            let color = shade.lerp(WHITE, lit.max(h * 0.50));
                            unsharp(ui, at, &layout, color, scale, origin, blur);
                            continue;
                        }
                        self.sing(ui, part, now, &layout, at, scale, origin, shade, l.is_rtl);
                        if !old && self.audio.is_playing() {
                            // Follows the display. The frame rate limit and
                            // the energy saver still apply.
                            ui.ctx.request_repaint()
                        }
                    }
                    ui.space(tail);
                });
        });
    }
    /// The line that is sung: light crosses each word with the voice, first
    /// in the colors of nacre, then white.
    #[allow(clippy::too_many_arguments)]
    fn sing(&self, ui: &mut Ui, part: &Part, now: u64, layout: &Rc<rust_glass::text::TextLayout>, at: Vec2, scale: f32, origin: Vec2, shade: Color, rtl: bool) {
        use rust_glass::paint::Ink;
        let line = &part.line;
        let living = !self.extra.no_swell;
        let sizes = if living { swells(line, now, part.until) } else { Vec::new() };
        let grow = |byte: usize| {
            let word = sizes.partition_point(|(r, _)| r.end <= byte);
            let own = sizes.get(word).filter(|(r, _)| r.contains(&byte));
            (word, own.map_or(0., |(_, k)| *k))
        };
        if rtl {
            // Rows are read from the right, so the light comes from above.
            let fill = fill_at(line, now, part.until.saturating_sub(line.start_ms).max(1));
            ui.painter().text_kinetic(at, layout, [shade, WHITE], scale, origin, |byte| {
                let ((fill, lift), (word, grow)) = (fill(byte), grow(byte));
                Ink { fill, lift: lift * 0.6, grow, word, ..Ink::default() }
            });
            return;
        }
        let cues = cues(line, part.until, layout);
        let now = now as f32;
        let soft = layout.font_size * 0.34;
        let wide = layout.size.x.max(1.);
        let ink = |byte: usize| -> (Ink, f32) {
            let n = cues.partition_point(|c| c.start <= byte).saturating_sub(1);
            let (word, grow) = grow(byte);
            let Some(c) = cues.get(n).filter(|c| now >= c.from) else {
                return (Ink { word, grow, ..Ink::default() }, 0.);
            };
            let way = (now - c.from) / (c.until - c.from);
            let part = (byte.saturating_sub(c.start) as f32 / (c.end - c.start) as f32).min(1.);
            // Seconds since the light reached this letter.
            let age = (now - c.from - part * (c.until - c.from)) / 1000.;
            let x = c.x.0 + (c.x.1 - c.x.0) * part;
            let hue = pearl(x / wide).lerp(WHITE, 0.12 + 0.88 * look::smooth(age / 1.15));
            let reach = c.x.0 - soft + (c.x.1 - c.x.0 + 2. * soft) * way;
            let ink = Ink {
                fill: if way >= 1. { 1. } else { 0. },
                lift: if living { 0.05 * bump(age / 0.72) } else { 0. },
                grow,
                word,
                tint: Some(hue),
                front: (way < 1.).then_some((reach, soft)),
            };
            (ink, if age > 0. { c.glow(now) } else { 0. })
        };
        // A word that is held shines onto what is behind it.
        let shine = cues.iter().map(|c| c.glow(now)).fold(0., f32::max);
        if living && shine > 0.02 && !ui.ctx.software_renderer() {
            for i in 0..10 {
                let (sin, cos) = (i as f32 * std::f32::consts::TAU / 10.).sin_cos();
                let by = vec2(cos, sin) * layout.font_size * if i % 2 == 0 { 0.10 } else { 0.05 };
                let none = WHITE.fade(0.);
                ui.painter().text_kinetic(at + by, layout, [none, WHITE], scale, origin + by, |byte| {
                    let (ink, glow) = ink(byte);
                    let hue = ink.tint.unwrap_or(WHITE).fade(0.085 * glow);
                    Ink { fill: 1., front: None, tint: Some(hue), ..ink }
                });
            }
        }
        ui.painter().text_kinetic(at, layout, [shade, WHITE], scale, origin, |byte| ink(byte).0);
    }
}
#[test]
fn interval_uses_server_end_and_bounds() {
    let mut l = lyrics::Lyrics::default();
    for start_ms in [0, 900, 2300] {
        l.lines.push(lyrics::LyricLine {
            start_ms,
            ..Default::default()
        })
    }
    l.lines[0].end_ms = Some(500);
    assert_eq!(interval(&l, 0, 5000), 500);
    assert_eq!(interval(&l, 1, 5000), 1400);
    assert_eq!(interval(&l, 2, 5000), 2700);
}

#[test]
fn rests_appear_where_nobody_sings() {
    let line = |start_ms: u64, words: &str| lyrics::LyricLine { start_ms, words: words.into(), ..Default::default() };
    let l = lyrics::Lyrics {
        sync_type: "LINE_SYNCED".into(),
        lines: vec![
            line(9_000, "First words"),
            // A breath, a pause that Spotify marks, and one it does not.
            line(12_000, "♪"),
            line(13_000, "Second words"),
            line(17_000, "♪"),
            line(25_000, "Third words"),
            line(60_000, "Last words"),
            line(64_000, ""),
        ],
        ..Default::default()
    };
    let p = parts(&l, 90_000);
    let all: Vec<_> = p.iter().map(|p| (p.rest, p.line.start_ms, p.until)).collect();
    assert_eq!(all[..5], [(true, 0, 9_000), (false, 9_000, 13_000), (false, 13_000, 17_000), (true, 17_000, 25_000), (false, 25_000, all[4].2)]);
    assert!((27_500..32_000).contains(&all[4].2) && all[5] == (true, all[4].2, 60_000));
    assert_eq!(all[6..], [(false, 60_000, 90_000)]);
    assert!(p.windows(2).all(|w| w[0].until == w[1].line.start_ms));
}

#[test]
fn words_take_turns_and_only_one_is_large() {
    let line = lyrics::LyricLine {
        start_ms: 1000,
        words: "slow tide again".into(),
        ..Default::default()
    };
    let timed = timed_words(&line, 3000);
    assert_eq!(timed.syllables.len(), 3);
    assert!(timed.syllables.windows(2).all(|w| w[0].end_ms == Some(w[1].start_ms)));
    let last = timed.syllables[2].end_ms.unwrap();
    assert!(last <= 1000 + 3000);
    let at = timed.syllables[1].start_ms + 250;
    let s = swells(&timed, at, 4000);
    assert!(s[1].1 > s[0].1 && s[2].1 == 0. && s[1].1 > 0.09);
    assert!(swells(&timed, last + 700, 4000).iter().all(|w| w.1 < 0.001));
    // A long pause after a short line must not stretch it.
    assert!(timed_words(&line, 60_000).syllables[2].end_ms.unwrap() < 6000);
    assert_eq!(words("こんにちは you"), [0..3, 3..6, 6..9, 9..12, 12..15, 16..19]);
}

#[test]
fn untimed_letters_share_a_soft_downward_fill() {
    let line = lyrics::LyricLine {
        start_ms: 100,
        words: "Air".into(),
        ..Default::default()
    };
    assert_eq!(fill_at(&line, 100, 1000)(1), (0., 0.));
    let middle = fill_at(&line, 550, 1000);
    assert!((0.4..0.6).contains(&middle(0).0));
    assert!(middle(0).1 > 0.);
    assert_eq!(middle(0), middle(2));
    assert_eq!(fill_at(&line, 1010, 1000)(0), (1., 0.));
}

#[test]
fn timed_clusters_respect_gaps_seeks_and_utf8() {
    let line = lyrics::LyricLine {
        start_ms: 100,
        words: "муза".into(),
        syllables: vec![
            lyrics::Syllable {
                start: 0,
                start_ms: 180,
                end_ms: Some(350),
            },
            lyrics::Syllable {
                start: "му".len(),
                start_ms: 480,
                end_ms: None,
            },
        ],
        ..Default::default()
    };
    let late = fill_at(&line, 680, 900);
    assert_eq!(late(0), (1., 0.));
    assert!(late(4).0 > 0. && late(4).0 < 1.);
    assert!(late(4).1 > 0.07);
    let gap = fill_at(&line, 400, 900);
    assert_eq!(gap(2), (1., 0.));
    assert_eq!(gap(4), (0., 0.));
    assert_eq!(fill_at(&line, 115, 900)(0), (0., 0.));
}

#[test]
#[ignore = "requires a graphics adapter"]
fn render_lyric_progress() {
    struct Demo;
    impl App for Demo {
        fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
            let a = ctx.screen;
            ctx.background().fill(a, 0., Color::hex(0x191927));
            region(ctx, "controls", a, |ui| {
                for (i, glyph) in [Icon::Shuffle, Icon::Repeat, Icon::RepeatOne, Icon::Shuffle]
                    .into_iter()
                    .enumerate()
                {
                    icon(
                        ui,
                        i,
                        rect(133. + i as f32 * 56., 10., 38., 38.),
                        glyph,
                        "",
                        i >= 2,
                    );
                }
                let line = lyrics::LyricLine {
                    words: "Rustify".into(),
                    ..Default::default()
                };
                let layout = ui.layout_text(&line.words, &TextStyle::new(44.).weight(Weight::Bold));
                for (i, ms) in [0, 320, 480, 900].into_iter().enumerate() {
                    let p = vec2(236., 92. + 65. * i as f32);
                    ui.painter().text_scaled_fill(
                        p - layout.size * 0.5,
                        &layout,
                        [WHITE.fade(0.39), Color::WHITE],
                        1.,
                        p,
                        fill_at(&line, ms, 1000),
                    );
                }
            });
        }
    }
    let mut host = rust_glass::headless::Headless::new(472, 340, 1.).unwrap();
    host.settle(&mut Demo, 0.5);
    let frame = host.pixels();
    if let Some(path) = std::env::var_os("RUSTIFY_TEST_PREVIEW") {
        image::save_buffer(path, &frame, 472, 340, image::ColorType::Rgba8).unwrap();
    }
    let light = |y: usize| {
        frame[472 * 4 * y..472 * 4 * (y + 60)]
            .chunks_exact(4)
            .map(|p| p[0] as u64)
            .sum::<u64>()
    };
    assert!(light(62) < light(127) && light(127) < light(192) && light(192) < light(257));
}
