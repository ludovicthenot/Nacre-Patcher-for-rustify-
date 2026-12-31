//! The drawer and the stage share the playback timeline and highlight settings.
use super::*;
use rust_glass::{
    animation::Spring,
    text::TextLayout,
    widgets::scroll::{restore_scroll_offset, scroll_position, set_scroll_offset},
};
use rustify_core::readings::{self, LineReading};
use std::rc::Rc;

/// Kana above the words, in em of the line.
const RUBY: f32 = 0.42;
/// Lines are this much further apart where kana stand between them.
const RUBY_LEADING: f32 = 1.5;
/// How large a second voice is next to the first.
const SECOND: f32 = 0.72;

/// The player tells its position 40 times a second, which light that moves over a letter shows.
/// This goes on evenly in between.
fn clock(ui: &mut Ui, pos: u64, playing: bool) -> u64 {
    let (id, time) = (ui.make_id("clock"), ui.ctx.time);
    let ms = match ui.ctx.try_get::<(f64, f64)>(id) {
        Some((ms, at)) if playing => steady(ms, (time - at) * 1000., pos as f64),
        _ => pos as f64,
    };
    ui.ctx.set(id, (ms, time));
    ms as u64
}
fn steady(shown: f64, passed: f64, told: f64) -> f64 {
    let off = told - shown - passed;
    // After a seek the player waits at one place until that is heard, and so does this.
    if off.abs() > 250. { told } else { (shown + passed + off * 0.12).min(told + 60.).max(shown) }
}

/// A covered surface can miss all frames, so a frame number alone does not
/// tell whether the lyrics have just come into view.
fn lyrics_reappeared(last: Option<(u64, f64)>, frame: u64, time: f64, playing: bool) -> bool {
    last.is_none_or(|(f, at)| f.saturating_add(1) < frame || playing && time - at > 0.75)
}

/// Asks for the next frame of words that light up, in `ms` and not before `least`.
pub fn next_light(ctx: &mut Context, ms: u64, least: Duration) {
    match Duration::from_millis(ms).max(least) {
        Duration::ZERO => ctx.request_repaint(),
        wait => ctx.request_repaint_after(wait),
    }
}
impl Desk {
    /// The least time between two frames of them.
    pub fn light_gap(&self) -> Duration {
        if self.extra.eco { Duration::from_millis(33) } else { self.pace.calm() }
    }
}

/// Between the words and their translation, as a share of their size.
const SAID_GAP: f32 = 0.08;

/// A line with what stands above and below it.
struct Stack {
    main: Rc<TextLayout>,
    /// Where what stands below begins.
    base: f32,
    /// First and last byte, where it goes, and the kana.
    ruby: Vec<(usize, usize, Vec2, Rc<TextLayout>)>,
    latin: Option<Rc<TextLayout>>,
    /// The line in another language, and how far it has unfolded.
    said: Option<(Rc<TextLayout>, f32)>,
    height: f32,
}
impl Stack {
    fn new(ui: &mut Ui, words: &str, reading: Option<&LineReading>, show: [bool; 2], style: &TextStyle) -> Self {
        let size = style.size;
        let kana = reading.map_or(&[][..], |r| if show[0] { &r.ruby } else { &[] });
        let main = ui.layout_text(words, &if kana.is_empty() { *style } else { style.leading(RUBY_LEADING) });
        let small = TextStyle::new(size * RUBY).weight(Weight::Bold);
        let mut ruby = Vec::with_capacity(kana.len());
        for r in kana {
            let Some((a, b)) = main.span(r.start, r.end) else { continue };
            let l = ui.layout_text(&r.text, &small);
            let (_, top, height) = main.caret(r.start);
            ruby.push((r.start, r.end, vec2((a + b - l.size.x) * 0.5, top + height * 0.5 - size * 0.46 - l.size.y), l))
        }
        let below = TextStyle { size: (size * 0.52).max(12.), weight: Weight::Semibold, ..*style };
        let latin = reading.filter(|r| show[1] && !r.roman.is_empty()).map(|r| ui.layout_text(&r.roman, &below));
        // The last line has no kana below it that need room.
        let base = main.size.y.max(size) - if ruby.is_empty() { 0. } else { size * 0.24 };
        let height = base + latin.as_ref().map_or(0., |l| l.size.y);
        Self { main, base, ruby, latin, said: None, height }
    }
    /// Unfolds the translation below everything else.
    fn say(mut self, ui: &mut Ui, words: Option<&str>, style: &TextStyle, wrap: f32, open: f32) -> Self {
        if let Some(words) = words.filter(|w| !w.is_empty() && open > 0.) {
            let l = ui.layout_text(words, &said::style(style, wrap));
            self.height += (l.size.y + style.size * SAID_GAP) * open;
            self.said = Some((l, open))
        }
        self
    }
    /// The room [`Stack::say`] takes in the end.
    fn said_room(ui: &mut Ui, words: Option<&String>, style: &TextStyle, wrap: f32) -> f32 {
        words.filter(|w| !w.is_empty()).map_or(0., |w| ui.layout_text(w, &said::style(style, wrap)).size.y + style.size * SAID_GAP)
    }
}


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
/// The time of every word of a translation: it is reached when the voice is as far in its own line.
fn beside(line: &lyrics::LyricLine, until: u64, said: &str) -> lyrics::LyricLine {
    let whole = line.words.len().max(1) as f32;
    let s = &line.syllables;
    // How far in the line the voice is at which time. It waits where nobody sings.
    let mut way: Vec<(f32, f32)> = Vec::with_capacity(2 * s.len() + 2);
    for (i, c) in s.iter().enumerate() {
        let next = s.get(i + 1);
        let limit = next.map_or(until, |n| n.start_ms);
        way.push((c.start as f32 / whole, c.start_ms as f32));
        way.push((next.map_or(1., |n| n.start as f32 / whole), c.end_ms.unwrap_or(limit).min(limit).min(c.start_ms + 6_000).max(c.start_ms) as f32))
    }
    if way.is_empty() {
        way.extend([(0., line.start_ms as f32), (1., until.max(line.start_ms) as f32)])
    }
    // `late` takes the last moment it is there, for where a word begins after a break.
    let when = |x: f32, late: bool| {
        let n = way.partition_point(|p| if late { p.0 <= x } else { p.0 < x });
        match (n.checked_sub(1).map(|n| way[n]), way.get(n)) {
            (Some(a), Some(b)) => a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0).max(1e-6)).clamp(0., 1.),
            (Some(a), None) => a.1,
            (None, Some(b)) => b.1,
            (None, None) => line.start_ms as f32,
        }
    };
    let long = said.len().max(1) as f32;
    let ranges = words(said);
    let last = ranges.len().saturating_sub(1);
    let syllables = ranges
        .iter()
        .enumerate()
        .map(|(n, r)| {
            let from = when(r.start as f32 / long, n > 0);
            let to = when(if n == last { 1. } else { r.end as f32 / long }, false);
            lyrics::Syllable { start: r.start, start_ms: from as u64, end_ms: Some(to.max(from + 90.) as u64) }
        })
        .collect();
    lyrics::LyricLine { words: said.into(), start_ms: line.start_ms, syllables, ..Default::default() }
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
            let room = (2. / line.words[r.clone()].chars().count().max(1) as f32).min(1.);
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
    /// Which line of the lyrics it is.
    index: usize,
    /// Lines sung at the same time: a second voice, or the choir.
    also: Vec<(usize, lyrics::LyricLine)>,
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
    out.push(Part { line, until, rest: true, index: usize::MAX, also: Vec::new() });
}
/// How many lines after each one are sung over it.
fn voices(l: &lyrics::Lyrics, duration: u64) -> HashMap<usize, usize> {
    let rows = sung::rows(l, duration).into_iter();
    rows.filter(|r| !r.also.is_empty()).filter_map(|r| Some((r.line?, r.also.len()))).collect()
}
/// The lyrics with a time for every word and with the rests between them.
fn parts(l: &lyrics::Lyrics, duration: u64) -> Vec<Part> {
    if l.sync_type == "UNSYNCED" {
        let part = |(index, line): (usize, &lyrics::LyricLine)| Part { line: line.clone(), until: 0, rest: false, index, also: Vec::new() };
        return l.lines.iter().enumerate().map(part).collect();
    }
    let mut out: Vec<Part> = Vec::with_capacity(l.lines.len() + 4);
    let voices = voices(l, duration);
    let mut skip = 0;
    for (i, x) in l.lines.iter().enumerate() {
        if i < skip {
            continue;
        }
        let along = voices.get(&i).copied().unwrap_or(0);
        skip = i + 1 + along;
        let next = l.lines.get(skip).map_or(duration.max(x.start_ms + 1), |n| n.start_ms);
        if out.is_empty() && !silent(&x.words) {
            take_rest(&mut out, 0, x.start_ms);
        }
        if silent(&x.words) {
            take_rest(&mut out, x.start_ms, next);
            continue;
        }
        // Together they have until the next line that is sung alone.
        let timed = |n: usize| {
            let own = if along == 0 { interval(l, n, duration) } else { sung::interval(l, n, duration).min(next.saturating_sub(l.lines[n].start_ms).max(1)) };
            timed_words(&l.lines[n], own)
        };
        let line = timed(i);
        let also: Vec<_> = (i + 1..skip).map(|n| (n, timed(n))).collect();
        // Where it is not known when a line ends, singers get some time.
        let over = |line: &lyrics::LyricLine| {
            line.end_ms.filter(|&e| e > line.start_ms).unwrap_or_else(|| {
                line.syllables.last().map_or(line.start_ms, |s| s.end_ms.unwrap_or(s.start_ms)) + 2_500
            })
        };
        let done = also.iter().map(|(_, line)| over(line)).fold(over(&line), u64::max);
        out.push(Part { line, until: next, rest: false, index: i, also });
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
fn cues(line: &lyrics::LyricLine, until: u64, l: &TextLayout) -> Vec<Cue> {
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
fn unsharp(ui: &mut Ui, at: Vec2, l: &Rc<TextLayout>, c: Color, scale: f32, about: Vec2, r: f32) {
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

/// A quiet switch below the lyrics.
fn chip(ui: &mut Ui, key: &str, a: Rect, label: &str, on: bool, busy: bool) -> bool {
    let (r, h) = hit(ui, key, a, label);
    let t = ui.ctx.animate_bool(r.id.with("on"), on, Tuning::SNAP).clamp(0., 1.);
    let gel = PressEffect::update(ui.ctx, &r, 1.);
    let corner = button_corner(gel.rect.height());
    let mut p = ui.painter();
    p.fill(gel.rect, corner, Color::white(0.08 + 0.07 * h + 0.17 * t));
    touch_light(&mut p, &gel, corner, 0.2);
    drop(p);
    if busy {
        // Light runs through it until the words are there.
        let still = ui.ctx.theme.reduce_motion;
        let way = if still { 0.5 } else { (ui.ctx.time as f32 * 0.85).fract() };
        let (b, wide) = (gel.rect, gel.rect.width() * 0.55);
        let x = b.left() - wide + (b.width() + wide) * way;
        let clip = ui.clip;
        ui.clip = clip.intersect(b);
        let half = |n: f32| rect(x + wide * 0.5 * n, b.top(), wide * 0.5, b.height());
        let (none, light) = (Color::white(0.), Color::white(0.26));
        let mut p = ui.painter();
        p.gradient(half(0.), 0., none, light, vec2(1., 0.));
        p.gradient(half(1.), 0., light, none, vec2(1., 0.));
        drop(p);
        ui.clip = clip;
        if !still {
            ui.ctx.request_repaint()
        }
    }
    button_words(ui, a.expand2(vec2(4., 0.)), &gel, label, None, 12., Weight::Semibold, Color::white(0.62 + 0.38 * h.max(t)));
    r.clicked()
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
    /// How the lines of a song are read, once that is worked out.
    fn readings(&mut self, uri: &str, l: &lyrics::Lyrics) -> Option<Arc<Vec<LineReading>>> {
        let (furigana, latin) = readings::wanted(l.lines.iter().map(|l| l.words.as_str()));
        if !(furigana && !self.extra.no_furigana || latin && self.extra.lyric_latin) {
            return None;
        }
        if let Some(found) = self.v.readings.get(uri) {
            return found.clone();
        }
        if self.v.readings.len() >= 60 {
            self.v.readings.clear()
        }
        self.v.readings.insert(uri.to_owned(), None);
        self.jobs.readings(uri.to_owned(), l.lines.iter().map(|l| l.words.clone()).collect());
        None
    }
    /// Who wrote the lyrics down, and how they can be read.
    fn verse_foot(&mut self, ui: &mut Ui, a: Rect, uri: &str, l: &lyrics::Lyrics, middle: bool, flat: bool) {
        let provider = l.provider_display_name.as_deref().or(l.provider.as_deref());
        let provider = &provider.map_or_else(|| tr("Lyrics").to_owned(), |name| tf("Lyrics from {name}", &[("name", name)]));
        let (furigana, latin) = readings::wanted(l.lines.iter().map(|l| l.words.as_str()));
        let said = said::wanted(l, &said::target(&self.extra));
        let waits = self.extra.translate && self.said_state(uri).0;
        let chips = [
            (furigana, tr("Furigana"), !self.extra.no_furigana, false),
            (latin, tr("Romanization"), self.extra.lyric_latin, false),
            (said, tr("Translation"), self.extra.translate, waits),
            (!flat && l.lines.iter().any(|l| l.words.chars().any(char::is_alphanumeric)), tr("Share"), false, false),
        ];
        let chips: Vec<_> = chips.into_iter().enumerate().filter(|(_, c)| c.0).map(|(n, c)| (n, c.1, ui.ctx.measure(c.1, 12., Weight::Semibold).x + 20., c.2, c.3)).collect();
        let taken = chips.iter().map(|c| c.2 + 6.).sum::<f32>();
        let (size, color) = if flat { (13., Color::white(0.7)) } else { (12., MUTED.fade(0.7)) };
        let room = (a.width() - taken - 12.).max(0.);
        // Who translated it is told where there is room for that.
        let both = self.said_by(uri).map(|by| format!("{provider}  ·  {by}")).filter(|s| ui.ctx.measure(s, size, Weight::Medium).x + 2. <= room);
        let provider = &both.unwrap_or_else(|| provider.clone());
        let wide = (ui.ctx.measure(provider, size, Weight::Medium).x + 2.).min(room);
        let mut x = if !middle { 6. } else { (a.width() - wide - taken) * 0.5 };
        text(ui, sub(a, x, 0., wide, a.height()), provider, size, Weight::Medium, color);
        x = if !middle { a.width() - taken } else { x + wide };
        for (n, label, w, on, waits) in chips {
            if chip(ui, label, sub(a, x + 6., a.height() * 0.5 - 12., w, 24.), label, on, waits) {
                match n {
                    0 => self.extra.no_furigana ^= true,
                    1 => self.extra.lyric_latin ^= true,
                    2 => self.translate(),
                    _ => {
                        // The line that is sung is the one that is meant.
                        let pos = self.audio.position_ms;
                        let line = l.lines.iter().rposition(|l| l.start_ms > 0 && l.start_ms <= pos).unwrap_or(0);
                        if let Some(t) = self.audio.now_playing.clone().filter(|t| t.uri == uri) {
                            self.share_song(ui.ctx, &t, Some(line))
                        }
                    }
                }
                self.save()
            }
            x += w + 6.
        }
    }
    /// Forgets the lyrics that came with other settings.
    pub fn forget_lyrics(&mut self) {
        self.pages.retain(|r, _| !matches!(r, Route::Lyrics(_)));
        self.errors.retain(|r, _| !matches!(r, Route::Lyrics(_)));
    }
    pub fn verse(&mut self, ui: &mut Ui, a: Rect, song: &Track, pos: u64, big: bool, middle: bool, old: bool) {
        self.verse_in(ui, a, song, pos, [big, middle, old], None)
    }
    /// The lines on a card of the color of the cover. They only follow the song, as the wheel is for the
    /// page with the card, and can be pressed while the card is `open`.
    pub fn verse_card(&mut self, ui: &mut Ui, a: Rect, song: &Track, pos: u64, open: bool) {
        self.verse_in(ui, a, song, pos, [false; 3], Some(open))
    }
    fn verse_in(&mut self, ui: &mut Ui, a: Rect, song: &Track, pos: u64, [big, middle, old]: [bool; 3], card: Option<bool>) {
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
            if css::apple() {
                return Self::no_lyrics_apple(ui, a);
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
                if pill(ui, "retry", b, tr("Retry"), Some(Icon::Refresh), false) {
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
        let playing = self.audio.is_playing();
        let now = clock(ui, pos, playing).saturating_add_signed(self.extra.offset as i64);
        let found = self.readings(&song.uri, l);
        let show = [!self.extra.no_furigana, self.extra.lyric_latin];
        let said = self.said(&song.uri, l, !old && card.is_none());
        let open = ui.ctx.animate_bool(ui.make_id(("said", &song.uri, big, card.is_some())), self.extra.translate && said.is_some(), Tuning::new(0.62, 1.)).clamp(0., 1.);
        let said = said.filter(|_| open > 0.002 && card.is_none());
        // Left aligned on the color of the cover. Black text needs a cover that is bright enough,
        // and the big player is dark at the bottom.
        let flat = big && !middle && css::spotify();
        let bright = flat && !self.v.expanded && !css::see_through() && self.cover_color(Some((&song.art, song.color))).luma() >= 0.36;
        let still = self.extra.reduce || ui.ctx.theme.reduce_motion;
        let plain = ui.ctx.software_renderer();
        let width = a.width().min(1380.);
        // Something that slides in is a fraction of a point wider in one frame than in the next. The
        // lines must not be laid out anew for that.
        let wide_id = ui.make_id(("verse-width", big, card.is_some()));
        let laid = ui.ctx.try_get::<f32>(wide_id).filter(|w| (w - width).abs() < 1.).unwrap_or(width);
        ui.ctx.set(wide_id, laid);
        let size = if card.is_some() {
            18.
        } else if middle {
            (laid * 0.048).clamp(28., 60.)
        } else if big {
            (laid * 0.062).clamp(28., 64.)
        } else {
            23.
        } * [0.85, 1., 1.16][self.extra.lyric_size.min(2)]
            * if timed { 1. } else { 0.66 };
        let wrap = laid * if big { 0.88 } else { 0.94 };
        let align = if middle {
            TextAlign::Center
        } else if l.is_rtl {
            TextAlign::Right
        } else {
            TextAlign::Left
        };
        let style = TextStyle::new(size).weight(Weight::Bold).wrap(wrap).align(align);
        let b = rect(a.center().x - width * 0.5, a.top(), width, a.height() - if card.is_some() { 0. } else { 30. });
        if !old && card.is_none() {
            self.verse_foot(ui, rect(b.left(), b.bottom() + 3., width, 26.), &song.uri, l, middle, flat);
        }
        let second = TextStyle { size: size * SECOND, weight: Weight::Semibold, ..style };
        let paper = card.map(|_| self.cover_color(Some((&song.art, song.color))).lerp(WHITE, 0.72));
        let least = self.light_gap();
        ui.in_rect(("verse", &song.uri, big, card.is_some()), b, |ui| {
            let which = (l as *const lyrics::Lyrics as usize, found.as_ref().map_or(0, |r| Arc::as_ptr(r) as usize), show);
            let reading = |i: usize| found.as_ref().and_then(|r| r.get(i));
            let voice_gap = size * 0.24;
            let id = ui.make_id(("score", which, wrap.to_bits(), size.to_bits(), song.duration_ms));
            let score: Rc<Score> = ui.ctx.try_get(id).unwrap_or_else(|| {
                let parts = parts(l, song.duration_ms);
                let pad = size * if timed { 0.74 } else { 0.42 };
                let tall = |p: &Part| {
                    if p.rest || silent(&p.line.words) {
                        size * 0.9
                    } else {
                        let mut h = Stack::new(ui, &p.line.words, reading(p.index), show, &style).height.max(size);
                        for (i, line) in &p.also {
                            h += voice_gap + Stack::new(ui, &line.words, reading(*i), show, &second).height;
                        }
                        h + pad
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
            // The translation of every entry has a room of its own. It opens from the line that is sung.
            let folds: Rc<Vec<f32>> = match &said {
                None => Rc::new(Vec::new()),
                Some(said) => {
                    let key = id.with(("folds", Arc::as_ptr(said) as usize));
                    ui.ctx.try_get(key).unwrap_or_else(|| {
                        let of = |p: &Part| {
                            let main = (!p.rest).then_some((p.index, style));
                            let all = main.into_iter().chain(p.also.iter().map(|(i, _)| (*i, second)));
                            all.map(|(i, s)| Stack::said_room(ui, said.lines.get(i), &s, wrap)).sum()
                        };
                        let folds: Rc<Vec<f32>> = Rc::new(score.parts.iter().map(of).collect());
                        ui.ctx.set(key, folds.clone());
                        folds
                    })
                }
            };
            let unfold = |i: usize| said::unfolded(open, i.abs_diff(n));
            let heights: Vec<f32> = score.heights.iter().enumerate().map(|(i, h)| h + folds.get(i).map_or(0., |f| f * unfold(i))).collect();
            let middle_of = |n: usize| heights[..n].iter().sum::<f32>() + heights[n] * 0.5;
            // The line that is sung sits above the middle: what comes next
            // matters more than what is over.
            let focus = b.height() * if card.is_some() { 0.5 } else if big { 0.40 } else { 0.33 };
            let count = score.parts.len();
            let (lead, tail) = if timed {
                (focus - heights[0] * 0.5, b.height() - focus - heights[count - 1] * 0.5)
            } else {
                (size, size * 2.)
            };
            // On a card the button is over the last lines, and it begins with the first one.
            let (lead, tail) = if card.is_some() { (0., 46.) } else { (lead.max(0.), tail.max(0.)) };

            let manual = ui.make_id("manual");
            if card.is_none() && ui.ctx.input.scroll.y != 0. && ui.ctx.input.pointer.is_some_and(|p| b.contains(p)) {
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
            // At another width its rows are elsewhere, so where it stood there says nothing.
            let shown = ui.make_id("shown");
            let same = ui.ctx.try_get::<Id>(shown) == Some(id);
            ui.ctx.set(shown, id);
            // The song went on while the lines were not shown. They come at their place, instead of going
            // there while the panel or the player around them still moves.
            let drawn = id.with("drawn");
            let fresh = lyrics_reappeared(ui.ctx.try_get(drawn), ui.ctx.frame, time, playing);
            ui.ctx.set(drawn, (ui.ctx.frame, time));
            // While a card grows the line goes along with its middle.
            let tall = id.with("tall");
            let grown = card.is_some() && ui.ctx.try_get::<f32>(tall).is_some_and(|h| h != b.height());
            ui.ctx.set(tall, b.height());
            let last = ui.ctx.try_get::<usize>(id.with("last"));
            // The line stays where it is while the translation opens around it.
            let unfolds = ui.ctx.try_get::<f32>(id.with("unfolded")).unwrap_or(0.) != open && last == Some(n);
            ui.ctx.set(id.with("unfolded"), open);
            let grown = grown || unfolds;
            let last = last.filter(|_| same && !fresh && !grown);
            if fresh && !old {
                moves.clear();
                ui.ctx.set(id.with("place"), Spring::new(n as f32));
                for i in 0..count {
                    ui.ctx.set(id.with(("focus", i)), Spring::new((active == Some(i)) as u8 as f32))
                }
            }
            if !old && timed && !free && (last != Some(n) || resume > 0. || grown) {
                let y = (lead + middle_of(n) - focus).max(0.);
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
            let tint = if let Some(paper) = paper { paper } else if bright { Color::BLACK } else { song.color.map(Color::hex).unwrap_or(accent_color()).lerp(WHITE, 0.82) };

            ScrollArea::new()
                .id("lines")
                .height(b.height())
                // Two bars next to each other, that of the page and one here, are one too many.
                .bars(card.is_none() && !css::apple())
                .fade(if card.is_some() { 6. } else { (b.height() * 0.16).min(size * 2.) }, (b.height() * 0.3).min(size * 4.))
                .show(ui, |ui| {
                    ui.spacing = 0.;
                    ui.space(lead);
                    let opacity = ui.opacity;
                    for (i, part) in score.parts.iter().enumerate() {
                        let spot = row(ui, heights[i]);
                        let r = spot.translate(vec2(0., behind(i)));
                        if !ui.clip.intersects(&r.expand(size * 0.3)) {
                            continue;
                        }
                        // One of several rows leaves as a whole, and not row by row at the lower edge.
                        ui.opacity = opacity * if spot.height() < size * 2. { 1. } else { look::smooth((b.bottom() + size * 0.3 - r.bottom()) / (size * 1.8)) };
                        let empty = part.rest || silent(&part.line.words);
                        let (pressed, h) = if old || !timed || empty || card == Some(false) {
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
                        // Black on a color is harder to read than white.
                        let dim = if bright || card.is_some() { (dim * 1.35).min(0.92) } else { dim };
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
                                if on && !old && playing {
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
                        let voices = std::iter::once((part.index, &part.line, style.wrap(wide)))
                            .chain(part.also.iter().map(|(n, line)| (*n, line, second)));
                        let voices: Vec<_> = voices
                            .map(|(n, line, style)| {
                                let words = said.as_ref().and_then(|s| s.lines.get(n)).map(String::as_str);
                                (line, Stack::new(ui, &line.words, reading(n), show, &style).say(ui, words, &style, wrap, unfold(i)), words)
                            })
                            .collect();
                        let tall = voices.iter().map(|v| v.1.height + voice_gap).sum::<f32>() - voice_gap;
                        let across = voices.iter().map(|v| v.1.main.size.x).fold(0., f32::max);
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
                        let left = |wide: f32| {
                            if middle {
                                origin.x - wide * 0.5
                            } else if l.is_rtl {
                                origin.x - wide
                            } else {
                                origin.x
                            }
                        };
                        let at = vec2(left(across), r.center().y - tall * 0.5);
                        let scale = if still || !timed { 1. } else { 0.94 + 0.06 * lit };
                        if h > 0.004 {
                            let mut back = Rect { min: at, max: at + vec2(across, tall) };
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
                        let sweep = on && self.extra.lyric_mode != LyricMode::Line && !still;
                        let blur = if sweep || still || plain {
                            0.
                        } else {
                            let far = (away.abs() - 0.7).max(0.) * 0.013;
                            size * far.min(0.045) * (1. - loose) * (1. - lit) * (1. - h)
                        };
                        let color = shade.lerp(WHITE, lit.max(h * 0.50));
                        let mut top = at.y;
                        for (line, stack, words) in &voices {
                            let at = vec2(left(stack.main.size.x), top);
                            top += stack.height + voice_gap;
                            if sweep {
                                self.sing(ui, line, part.until, now, stack, at, scale, origin, shade, l.is_rtl, true);
                            } else {
                                unsharp(ui, at, &stack.main, color, scale, origin, blur);
                                for (_, _, to, kana) in &stack.ruby {
                                    unsharp(ui, at + *to, kana, color, scale, origin, blur);
                                }
                            }
                            if let Some(latin) = &stack.latin {
                                let at = vec2(left(latin.size.x), at.y + stack.base);
                                unsharp(ui, at, latin, shade.lerp(WHITE, lit).fade(0.72), scale, origin, blur);
                            }
                            if let Some((said, open)) = &stack.said {
                                // It comes out from behind the words, out of focus at first.
                                let y = at.y + stack.base + stack.latin.as_ref().map_or(0., |l| l.size.y) + size * SAID_GAP;
                                let at = vec2(left(said.size.x), y - (1. - open) * said.font_size * 0.8);
                                match words.filter(|_| sweep && *open > 0.98) {
                                    // The light goes over it together with the voice.
                                    Some(words) => {
                                        let was = ui.opacity;
                                        ui.opacity *= 0.86;
                                        let own = beside(line, part.until, words);
                                        let stack = Stack { main: said.clone(), base: said.size.y, ruby: Vec::new(), latin: None, said: None, height: said.size.y };
                                        self.sing(ui, &own, part.until, now, &stack, at, scale, origin, shade, false, false);
                                        ui.opacity = was
                                    }
                                    None => unsharp(ui, at, said, shade.lerp(WHITE, lit * 0.9).fade(0.78 * open), scale, origin, blur + (1. - open) * size * 0.06),
                                }
                            }
                        }
                        if !sweep {
                            continue;
                        }
                        if !old && playing {
                            // Follows the display. The frame rate limit and
                            // the energy saver still apply.
                            next_light(ui.ctx, 0, least)
                        }
                    }
                    ui.opacity = opacity;
                    ui.space(tail);
                });
        });
    }
    /// The line that is sung: light crosses each word with the voice, first
    /// in the colors of nacre, then white.
    #[allow(clippy::too_many_arguments)]
    fn sing(&self, ui: &mut Ui, line: &lyrics::LyricLine, until: u64, now: u64, stack: &Stack, at: Vec2, scale: f32, origin: Vec2, shade: Color, rtl: bool, shines: bool) {
        use rust_glass::paint::Ink;
        let layout = &stack.main;
        // Whole words light up at once in the mode of that name.
        let whole = self.extra.lyric_mode == LyricMode::Word;
        let living = !self.extra.no_swell;
        let sizes = if living { swells(line, now, until) } else { Vec::new() };
        let grow = |byte: usize| {
            let word = sizes.partition_point(|(r, _)| r.end <= byte);
            let own = sizes.get(word).filter(|(r, _)| r.contains(&byte));
            (word, own.map_or(0., |(_, k)| *k))
        };
        if rtl {
            // Rows are read from the right, so the light comes from above.
            let fill = fill_at(line, now, until.saturating_sub(line.start_ms).max(1));
            let ink = |byte: usize| {
                let ((fill, lift), (word, grow)) = (fill(byte), grow(byte));
                Ink { fill, lift: lift * 0.6, grow, word, ..Ink::default() }
            };
            ui.painter().text_kinetic(at, layout, [shade, WHITE], scale, origin, ink);
            stack.kana(ui, line, at, shade, scale, origin, ink);
            return;
        }
        let cues = cues(line, until, layout);
        let now = now as f32;
        let soft = layout.font_size * 0.34;
        let wide = layout.size.x.max(1.);
        let ink = |byte: usize| -> (Ink, f32) {
            let n = cues.partition_point(|c| c.start <= byte).saturating_sub(1);
            let (word, grow) = grow(byte);
            let Some(c) = cues.get(n).filter(|c| now >= c.from) else {
                return (Ink { word, grow, ..Ink::default() }, 0.);
            };
            let way = (now - c.from) / if whole { 140. } else { c.until - c.from };
            let part = (byte.saturating_sub(c.start) as f32 / (c.end - c.start) as f32).min(1.);
            // Seconds since the light reached this letter.
            let age = (now - c.from - if whole { 0. } else { part * (c.until - c.from) }) / 1000.;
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
        if shines && living && shine > 0.02 && !ui.ctx.software_renderer() {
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
        stack.kana(ui, line, at, shade, scale, origin, |byte| ink(byte).0);
    }
}
impl Stack {
    /// Kana go with the kanji they stand over.
    #[allow(clippy::too_many_arguments)]
    fn kana(&self, ui: &mut Ui, line: &lyrics::LyricLine, at: Vec2, shade: Color, scale: f32, origin: Vec2, ink: impl Fn(usize) -> rust_glass::paint::Ink) {
        for (start, end, to, kana) in &self.ruby {
            let word = &line.words[*start..*end];
            let count = word.chars().count().max(1);
            let below = |byte: usize| {
                let x = kana.span(byte, byte + 1).map_or(0., |s| (s.0 + s.1) * 0.5 / kana.size.x.max(1.));
                let n = ((x * count as f32) as usize).min(count - 1);
                start + word.char_indices().nth(n).map_or(0, |c| c.0)
            };
            ui.painter().text_kinetic(at + *to, kana, [shade, WHITE], scale, origin, |byte| {
                let ink = ink(below(byte));
                rust_glass::paint::Ink { lift: ink.lift / RUBY, grow: 0., front: ink.front.map(|(x, soft)| (x - to.x, soft)), ..ink }
            });
        }
    }
}
#[test]
fn lyrics_catch_up_after_a_compositor_stops_drawing() {
    assert!(lyrics_reappeared(None, 1, 0., true));
    assert!(!lyrics_reappeared(Some((2, 1.)), 3, 1.13, true));
    assert!(lyrics_reappeared(Some((2, 1.)), 3, 6., true));
    assert!(lyrics_reappeared(Some((2, 1.)), 4, 1.13, true));
    assert!(!lyrics_reappeared(Some((2, 1.)), 3, 6., false));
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
    assert!(s[1].1 > s[0].1 && s[2].1 == 0. && s[1].1 > 0.04);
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
fn a_translation_is_lit_as_far_as_the_voice_has_come() {
    let cue = |start, start_ms, end_ms| lyrics::Syllable { start, start_ms, end_ms: Some(end_ms) };
    // Two words, a pause of a second, and two more.
    let line = lyrics::LyricLine { words: "aaaa bbbb cccc dddd".into(), start_ms: 1000, syllables: vec![cue(0, 1000, 1400), cue(5, 1400, 1800), cue(10, 2800, 3200), cue(15, 3200, 3600)], ..Default::default() };
    let own = beside(&line, 4000, "eins zwei drei vier");
    let from: Vec<u64> = own.syllables.iter().map(|s| s.start_ms).collect();
    assert_eq!(own.syllables.len(), 4);
    assert_eq!(from[0], 1000);
    assert!(from.windows(2).all(|w| w[0] < w[1]), "one after the other: {from:?}");
    assert!((1300..1500).contains(&from[1]) && from[2] >= 2600, "it waits together with the voice: {from:?}");
    assert!((3500..=3700).contains(&own.syllables[3].end_ms.unwrap()));
    // Without times of its own the line shares out what it has.
    let plain = lyrics::LyricLine { words: "la la".into(), start_ms: 500, ..Default::default() };
    let own = beside(&plain, 2500, "one two three");
    assert!(own.syllables[0].start_ms == 500 && own.syllables[2].end_ms == Some(2500));
    assert!(beside(&plain, 2500, "").syllables.is_empty())
}
#[test]
fn the_clock_runs_evenly_and_jumps_with_a_seek() {
    // Told every 25 ms, shown every 7.
    let (mut shown, mut steps) = (1000f64, Vec::new());
    for n in 1..200 {
        let told = 1000. + ((n * 7) / 25 * 25) as f64;
        let next = steady(shown, 7., told);
        steps.push(next - shown);
        shown = next
    }
    assert!((shown - 2393.).abs() < 25., "{shown}");
    assert!(steps[20..].iter().all(|s| (4. ..10.).contains(s)), "{steps:?}");
    assert_eq!(steady(5000., 7., 90_000.), 90_000.);
    assert_eq!(steady(5000., 7., 4900.), 5000., "never backwards for a little");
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

#[test]
fn visible_unfocused_lyrics_still_request_the_next_frame() {
    use rust_glass::input::Event;
    let mut ctx = Context::new();
    for (time, focused) in [(1., true), (2., false)] {
        ctx.begin_frame(vec2(100., 100.), 1., time, &[Event::Focus(focused)]);
        next_light(&mut ctx, 35, Duration::from_millis(16));
        let at = ctx.repaint_deadline().expect("lyrics ask for a frame");
        assert!(((at - time) * 1000. - 35.).abs() < 0.1);
        ctx.end_frame();
    }
}
