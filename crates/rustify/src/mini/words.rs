//! The lyrics of the small player. They stand on the colours of the cover, without a box around them.
use super::*;
use crate::{motion::{arrived, since}, sung::{look_of, looks, rest, rows as sung_rows}};
use look::smooth;
use rust_glass::{accessibility::Role, widgets::scroll::{scroll_to, set_scroll_offset}};
use std::rc::Rc;

const SIZE: f32 = 20.;
const DIM: f32 = 0.40;
const SAID_GAP: f32 = 2.;

fn said_style(style: &TextStyle) -> TextStyle {
    TextStyle { size: 12.5, weight: Weight::Semibold, ..*style }
}

/// Lines of light while the words are on their way.
fn waits(ui: &mut Ui, b: Rect) {
    let t = ui.ctx.time as f32;
    let still = ui.ctx.theme.reduce_motion;
    let mut p = ui.painter();
    for (n, wide) in [0.82, 0.58, 0.9, 0.44, 0.7].into_iter().enumerate() {
        let y = b.top() + 26. + 40. * n as f32;
        if y + 14. > b.bottom() {
            break;
        }
        let glow = if still { 0.5 } else { 0.5 + 0.5 * (t * 3.2 - n as f32 * 0.6).sin() };
        p.fill(rect(b.left(), y, b.width() * wide, 13.), Corner::Capsule, Color::white(0.08 + 0.10 * glow))
    }
    if !still {
        ui.ctx.request_repaint_after(Duration::from_millis(33))
    }
}

fn nothing(ui: &mut Ui, b: Rect, s: &Snapshot) -> bool {
    let born = since(ui.ctx, ui.make_id("mini-no-words"), &s.track_key);
    let t = arrived(ui.ctx, born, 3);
    let page = ui.opacity;
    ui.opacity = page * t;
    let mid = b.center() + vec2(0., 10. * (1. - t));
    let title = tr("Lyrics unavailable");
    ui.painter().icon(mid - vec2(0., 48.), 34., Icon::Lyrics, Color::white(0.5));
    let line = Rect::from_center_size(mid - vec2(0., 12.), vec2(b.width(), 24.));
    center(ui, line, title, 16., Weight::Bold, WHITE);
    label_node(ui, "mini-lyrics-empty-label", line, title);
    let why = if s.lyrics.can_load && !s.lyrics.local { tr("Check your connection and try again.") } else { tr("No lyrics found for this track.") };
    center(ui, line.translate(vec2(0., 22.)), why, 12.5, Weight::Medium, Color::white(0.66));
    let mut again = false;
    if s.lyrics.can_load {
        let a = Rect::from_center_size(mid + vec2(0., 48.), vec2(118., 34.));
        again = pill(ui, "mini-retry-lyrics", a, tr("Retry"), Some(Icon::Refresh), false)
    }
    ui.opacity = page;
    again
}

pub fn panel(ui: &mut Ui, b: Rect, snapshot: &Snapshot) -> Option<MiniAction> {
    let page = snapshot.lyrics.page.as_ref();
    let Some(Page::Lyrics(l)) = page.map(Arc::as_ref).filter(|p| matches!(p, Page::Lyrics(x) if !x.lines.is_empty())) else {
        if snapshot.lyrics.loading {
            waits(ui, b);
            return None;
        }
        return nothing(ui, b, snapshot).then_some(MiniAction::LoadLyrics);
    };
    let page_id = Arc::as_ptr(page.unwrap()) as usize;
    let synced = l.sync_type != "UNSYNCED";
    let reduce = ui.ctx.theme.reduce_motion;
    let mode = if reduce { LyricMode::Line } else { snapshot.lyric_mode };
    let now = snapshot.position_ms.saturating_add_signed(snapshot.lyric_offset);
    let rows = sung_rows(l, snapshot.duration_ms.max(1));
    if rows.is_empty() {
        return None;
    }
    let born = since(ui.ctx, ui.make_id("mini-words-in"), page_id);
    let mut seek = None;
    ui.in_rect(("mini-lyrics", snapshot.track_key.as_str(), page_id), b, |ui| {
        let style = TextStyle::new(SIZE).weight(Weight::Bold).wrap((b.width() - 8.).max(8.));
        let small = TextStyle { size: SIZE * 0.72, weight: Weight::Semibold, ..style };
        let (pad, gap) = (15., SIZE * 0.24);
        let id = ui.make_id(("lyrics-metrics", b.width().to_bits(), rows.len()));
        let heights: Rc<Vec<f32>> = ui.ctx.try_get(id).unwrap_or_else(|| {
            let v: Rc<Vec<f32>> = Rc::new(
                rows.iter()
                    .map(|row| match row.line {
                        None => SIZE * 1.28 + pad,
                        Some(i) => {
                            let mut h = ui.layout_text(&l.lines[i].words, &style).size.y.max(SIZE);
                            for (j, _) in &row.also {
                                h += gap + ui.layout_text(&l.lines[*j].words, &small).size.y.max(12.);
                            }
                            h + pad
                        }
                    })
                    .collect(),
            );
            ui.ctx.set(id, v.clone());
            v
        });
        // The translation opens from the line that is sung.
        let said = snapshot.lyrics.said.as_ref();
        let open = ui.ctx.animate_bool(id.with("said"), snapshot.lyrics.say && said.is_some(), Tuning::new(0.62, 1.)).clamp(0., 1.);
        let said = said.filter(|_| open > 0.002);
        let folds: Rc<Vec<f32>> = match said {
            None => Rc::new(Vec::new()),
            Some(said) => {
                let key = id.with(("folds", Arc::as_ptr(said) as usize));
                ui.ctx.try_get(key).unwrap_or_else(|| {
                    let of = |row: &crate::sung::Row| {
                        let words = row.line.and_then(|i| said.lines.get(i)).filter(|w| !w.is_empty());
                        words.map_or(0., |w| ui.layout_text(w, &said_style(&style)).size.y + SAID_GAP)
                    };
                    let v: Rc<Vec<f32>> = Rc::new(rows.iter().map(of).collect());
                    ui.ctx.set(key, v.clone());
                    v
                })
            }
        };
        let active = if synced { rows.partition_point(|r| r.from <= now).checked_sub(1) } else { None };
        let sung = active.unwrap_or(0).min(rows.len() - 1);
        let unfold = |i: usize| said::unfolded(open, i.abs_diff(sung));
        let heights: Vec<f32> = heights.iter().enumerate().map(|(i, h)| h + folds.get(i).map_or(0., |f| f * unfold(i))).collect();
        let manual = ui.make_id("manual");
        if ui.ctx.input.scroll.y != 0. && ui.ctx.input.pointer.is_some_and(|p| b.contains(p)) {
            let until = ui.ctx.time + 3.;
            ui.ctx.set(manual, until);
        }
        let resume = ui.ctx.get::<f64>(manual);
        // The line that is sung stands a little above the middle.
        let mid = b.height() * 0.42;
        let lead = if synced { (mid - heights[0] * 0.5).max(0.) } else { 8. };
        let tail = if synced { (b.height() - mid - heights.last().copied().unwrap_or(0.) * 0.5).max(0.) } else { 24. };
        let n = active.unwrap_or(0).min(rows.len() - 1);
        let next = if active.is_none() { rows.first() } else { rows.get(n + 1) };
        let mut wake = next.map(|r| r.from.saturating_sub(now).max(1));
        let last = ui.ctx.try_get::<usize>(id.with("last"));
        // The line stays where it is while the translation opens around it.
        let unfolds = ui.ctx.try_get::<f32>(id.with("unfolded")).unwrap_or(0.) != open && last == Some(n);
        ui.ctx.set(id.with("unfolded"), open);
        let last = last.filter(|_| !unfolds);
        ScrollArea::new().id("mini-lyric-lines").speed(motion::speed(Move::Lyrics)).height(b.height()).bars(false).fade(26., 42.).show(ui, |ui| {
            ui.spacing = 0.;
            ui.space(lead);
            for (ri, entry) in rows.iter().enumerate() {
                let on = synced && active == Some(ri);
                let lit = ui.ctx.animate_bool(id.with(("focus", ri)), on, motion::tune(Move::Lyrics, Tuning::new(0.42, 0.86))).clamp(0., 1.);
                let r = row(ui, heights[ri]);
                if !ui.clip.intersects(&r) {
                    continue;
                }
                // They come in one after the other, from the one that is sung.
                let come = arrived(ui.ctx, born, 2 + 2 * ri.abs_diff(n));
                let r = r.translate(vec2(0., 18. * (1. - come)));
                let page = ui.opacity;
                ui.opacity = page * come;
                let origin_x = if l.is_rtl { r.right() - 2. } else { r.left() + 2. };
                let scale = 1. + if reduce { 0. } else { lit * 0.05 };
                let dim = Color::white(DIM);
                let Some(i) = entry.line else {
                    // Three drops that breathe until the singing goes on.
                    let t = ui.ctx.time as f32;
                    for d in 0..3 {
                        let beat = if on && !reduce { 0.5 + 0.5 * (t * 3. - d as f32 * 0.7).sin() } else { 0. };
                        let x = r.left() + 8. + 15. * d as f32;
                        let x = if l.is_rtl { r.left() + r.right() - x } else { x };
                        let z = 7. + 2.4 * beat;
                        ui.painter().fill(Rect::from_center_size(vec2(x, r.center().y), vec2(z, z)), Corner::Capsule, Color::white(DIM + 0.6 * lit * (0.4 + 0.6 * beat)));
                    }
                    if on {
                        wake = Some(0);
                    }
                    ui.opacity = page;
                    continue;
                };
                let voices = std::iter::once((i, &entry.words, &style)).chain(entry.also.iter().map(|(j, w)| (*j, w, &small)));
                let mut y = r.top() + pad * 0.5;
                for (j, vwords, vstyle) in voices {
                    let words = &l.lines[j].words;
                    let layout = ui.layout_text(words, vstyle);
                    let vh = layout.size.y.max(if vstyle.size > 15. { SIZE } else { 12. });
                    let vr = rect(r.left(), y, r.width(), vh);
                    y += vh + gap;
                    let (clicked, over) = hit(ui, ("mini-lyric-click", snapshot.track_key.as_str(), ri, j), vr, words);
                    let x = if l.is_rtl { vr.right() - layout.size.x - 2. } else { vr.left() + 2. };
                    let origin = vec2(origin_x, vr.center().y);
                    let pos = vec2(x, vr.center().y - layout.size.y * 0.5);
                    let rest_color = dim.lerp(Color::white(0.72), over);
                    if synced && mode != LyricMode::Line && (on || lit > 0.01) {
                        let mut looks = looks(vwords, words, &layout, now, l.is_rtl, mode == LyricMode::Word);
                        if !on {
                            for look in &mut looks {
                                (look.1.lift, look.1.grow) = (look.1.lift * lit, look.1.grow * lit);
                            }
                        }
                        let bright = rest_color.lerp(WHITE, smooth(lit));
                        ui.painter().text_sung(pos, &layout, [rest_color, bright], scale, origin, |byte| look_of(&looks, byte));
                        if let Some(ms) = rest(vwords, now).filter(|_| on) {
                            wake = Some(wake.map_or(ms, |w| w.min(ms)));
                        }
                    } else {
                        let c = if synced { rest_color.lerp(WHITE, smooth(lit)) } else { Color::white(0.9) };
                        ui.painter().text_scaled(pos, &layout, c, scale, origin);
                    }
                    if j == i {
                        let aid = ui.make_id(("mini-lyric-line", i));
                        if let Some(node) = ui.access(aid, Role::Label, vr) {
                            node.label(words).selected(on);
                        }
                    }
                    if let Some(words) = said.filter(|_| j == i).and_then(|s| s.lines.get(i)).filter(|w| !w.is_empty()) {
                        let open = unfold(ri);
                        let layout = ui.layout_text(words, &said_style(&style));
                        let x = if l.is_rtl { vr.right() - layout.size.x - 2. } else { vr.left() + 2. };
                        let at = vec2(x, vr.bottom() + SAID_GAP - (1. - open) * 10.);
                        ui.painter().text_scaled(at, &layout, rest_color.lerp(WHITE, smooth(lit) * 0.9).fade(0.8 * open), scale, origin);
                        y += (layout.size.y + SAID_GAP) * open;
                    }
                    if clicked.clicked() && synced && snapshot.can_seek {
                        let target = l.lines[j].start_ms.saturating_add_signed(-snapshot.lyric_offset).min(snapshot.duration_ms.saturating_sub(1));
                        seek = Some(MiniAction::Seek(target));
                        ui.ctx.set(manual, 0.01f64);
                    }
                }
                ui.opacity = page;
            }
            ui.space(tail);
        });
        if synced && snapshot.playing {
            if let Some(ms) = wake {
                verse::next_light(ui.ctx, ms.min(250), snapshot.light_gap);
            }
        }
        if synced && ui.ctx.time >= resume && (last != Some(n) || resume > 0.) {
            let y = (lead + heights[..n].iter().sum::<f32>() + heights[n] * 0.5 - mid).max(0.);
            if last.is_none() {
                set_scroll_offset(ui, "mini-lyric-lines", vec2(0., y));
                ui.ctx.request_repaint();
            } else {
                scroll_to(ui, "mini-lyric-lines", vec2(0., y));
            }
            ui.ctx.set(id.with("last"), n);
            ui.ctx.set(manual, 0f64);
        }
    });
    seek
}
