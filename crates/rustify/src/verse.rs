//! The drawer and the stage share the playback timeline and highlight settings.
use super::*;
use playback::active_line;
use rust_glass::widgets::scroll::{scroll_to, set_scroll_offset};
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

impl Desk {
    pub fn verse(&mut self, ui: &mut Ui, a: Rect, song: &Track, pos: u64, big: bool, middle: bool, old: bool) {
        let key = Route::Lyrics(song.uri.clone());
        if !old && song.uri.starts_with("spotify:track:") {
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
            center(ui, a, tr("Lyrics unavailable"), 21., Weight::Bold, WHITE);
            if song.uri.starts_with("spotify:track:")
                && pill(
                    ui,
                    "retry",
                    Rect::from_center_size(a.center() + vec2(0., 54.), vec2(112., 36.)),
                    tr("Retry"),
                    Some(Icon::Repeat),
                    false,
                )
            {
                self.reload(key)
            }
            return;
        };
        if l.lines.is_empty() {
            center(ui, a, tr("Instrumental"), 22., Weight::Bold, MUTED);
            return;
        }
        let now = pos.saturating_add_signed(self.extra.offset as i64);
        let active = active_line(l, now);
        let width = a.width().min(1380.);
        let size = if middle {
            (width * 0.045).clamp(29., 64.)
        } else if big {
            (width * 0.058).clamp(27., 60.)
        } else {
            20.
        } * [0.85, 1., 1.16][self.extra.lyric_size.min(2)];
        let wrap = width * if big { 0.83 } else { 0.90 };
        let style = TextStyle::new(size)
            .weight(Weight::Bold)
            .wrap(wrap)
            .align(if middle {
                TextAlign::Center
            } else if l.is_rtl {
                TextAlign::Right
            } else {
                TextAlign::Left
            });
        let b = rect(a.center().x - width * 0.5, a.top(), width, a.height() - 30.);
        let provider = l
            .provider_display_name
            .as_deref()
            .or(l.provider.as_deref())
            .unwrap_or(tr("Lyrics"));
        center(
            ui,
            rect(b.left(), b.bottom() + 4., width, 24.),
            provider,
            12.,
            Weight::Medium,
            MUTED,
        );
        ui.in_rect(("verse", &song.uri, big), b, |ui| {
            let id = ui.make_id(("metric", wrap.to_bits(), size.to_bits(), l.lines.len()));
            let pad = size * 0.78;
            let heights: Rc<Vec<f32>> = ui.ctx.try_get(id).unwrap_or_else(|| {
                let v = Rc::new(
                    l.lines
                        .iter()
                        .map(|line| ui.layout_text(&line.words, &style).size.y.max(size) + pad)
                        .collect::<Vec<_>>(),
                );
                ui.ctx.set(id, v.clone());
                v
            });
            let lead = if l.sync_type == "UNSYNCED" {
                0.
            } else {
                (b.height() - heights[0]).max(0.) * 0.5
            };
            let tail = if l.sync_type == "UNSYNCED" {
                0.
            } else {
                (b.height() - heights.last().unwrap()).max(0.) * 0.5
            };
            let manual = ui.make_id("manual");
            if ui.ctx.input.scroll.y != 0. && ui.ctx.input.pointer.is_some_and(|p| b.contains(p)) {
                ui.ctx.set(manual, ui.ctx.time + 3.)
            }
            let resume = ui.ctx.try_get::<f64>(manual).unwrap_or(0.);
            let n = active.unwrap_or(0);
            let last = ui.ctx.try_get::<usize>(id.with("last"));
            let follow = !old
                && l.sync_type != "UNSYNCED"
                && ui.ctx.time >= resume
                && (last != Some(n) || resume > 0.);
            let fade = (b.height() * 0.22).min(size * 2.7);
            ScrollArea::new()
                .id("lines")
                .height(b.height())
                .fade(fade, fade)
                .show(ui, |ui| {
                    ui.spacing = 0.;
                    ui.space(lead);
                    for (i, line) in l.lines.iter().enumerate() {
                        let r = row(ui, heights[i]);
                        if !ui.clip.intersects(&r) {
                            continue;
                        }
                        let (pressed, h) = if old {
                            (false, 0.)
                        } else {
                            let (response, h) = hit(ui, i, r, &line.words);
                            (response.clicked(), h)
                        };
                        if pressed && l.sync_type != "UNSYNCED" {
                            self.seek_active(
                                line.start_ms
                                    .saturating_add_signed(-(self.extra.offset as i64)),
                            );
                            ui.ctx.set(manual, 0.01f64)
                        }
                        let on = active == Some(i);
                        let lit = ui
                            .ctx
                            .animate_bool(id.with(("focus", i)), on, Tuning::new(0.42, 0.86))
                            .clamp(0., 1.);
                        let distance = ((r.center().y - b.center().y) / b.height()).abs();
                        let text = if line.words.trim().is_empty() {
                            "•  •  •"
                        } else {
                            &line.words
                        };
                        let layout = ui.layout_text(text, &style);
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
                        let scale = if self.extra.reduce {
                            1.
                        } else {
                            1. + lit * if big { 0.12 } else { 0.065 }
                        };
                        let sweep = on && !self.extra.no_sweep && !self.extra.reduce;
                        let shade = if l.sync_type == "UNSYNCED" {
                            WHITE
                        } else {
                            let dim = (0.43 - distance * 0.78).clamp(0.16, 0.43);
                            let tint = song
                                .color
                                .map(Color::hex)
                                .unwrap_or(ACCENT)
                                .lerp(WHITE, 0.80);
                            tint.fade(dim).lerp(WHITE, h * 0.24)
                        };
                        if sweep {
                            let length = interval(l, i, song.duration_ms);
                            let dots = line.words.trim().is_empty();
                            let mut line = line.clone();
                            if dots {
                                line.words = text.to_owned();
                            }
                            let line = timed_words(&line, length);
                            let sizes = if self.extra.no_swell {
                                Vec::new()
                            } else {
                                swells(&line, now, line.start_ms + length)
                            };
                            let fill = fill_at(&line, now, length);
                            ui.painter().text_kinetic(
                                at,
                                &layout,
                                [shade, Color::WHITE],
                                scale,
                                origin,
                                |byte| {
                                    let (fill, lift) = fill(byte);
                                    let word = sizes.partition_point(|(r, _)| r.end <= byte);
                                    let grow = sizes
                                        .get(word)
                                        .filter(|(r, _)| r.contains(&byte))
                                        .map_or(0., |(_, k)| *k);
                                    rust_glass::paint::Ink {
                                        fill,
                                        lift: lift * 0.6,
                                        grow,
                                        word,
                                    }
                                },
                            );
                            if !old
                                && self.audio.is_playing()
                                && now.saturating_sub(line.start_ms) < length
                            {
                                // Follows the display. The frame rate limit and
                                // the energy saver still apply.
                                ui.ctx.request_repaint()
                            }
                        } else {
                            let color = shade.lerp(WHITE, lit.max(h * 0.50));
                            ui.painter().text_scaled(at, &layout, color, scale, origin);
                        }
                    }
                    ui.space(tail);
                });
            if follow {
                let y = (lead + heights[..n].iter().sum::<f32>() + (heights[n] - b.height()) * 0.5)
                    .max(0.);
                if last.is_none() {
                    set_scroll_offset(ui, "lines", vec2(0., y));
                    ui.ctx.request_repaint()
                } else {
                    scroll_to(ui, "lines", vec2(0., y))
                }
                ui.ctx.set(id.with("last"), n);
                ui.ctx.set(manual, 0f64)
            }
        });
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
