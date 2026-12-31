//! What one has listened to: the time, the days in a row, the hours, the artists and the songs. All of it
//! is worked out here from the file of [`ledger`].
use crate::*;
use ledger::{Digest, Ledger, Period, Span, DAY};
use look::{ease_out, smooth};
use menus::Menu;
use meter::{MINT, ROSE, SKY};
use nacre::PEARL;
use rust_glass::geometry::lerp;
use std::f32::consts::TAU;

const GAP: f32 = 12.;
const ROUND: f32 = 24.;
/// Height of the chart.
const CHART: f32 = 168.;
/// Below this width the two cards stand below each other.
const NARROW: f32 = 620.;
pub const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May|month", "June", "July", "August", "September", "October", "November", "December"];
pub const MONTH: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May|short", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
pub const WEEKDAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const WEEKDAY: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// What the page has at hand. It is let go when nobody looks at it.
#[derive(Default)]
pub struct Stats {
    pub ledger: Option<Arc<Ledger>>,
    pub loading: bool,
    pub span: Span,
    /// How many weeks, months or years ago.
    pub back: i64,
    pub digest: Option<(Period, Arc<Digest>)>,
    /// The bar under the pointer.
    over: Option<usize>,
    pub account: account::Account,
    /// Asked for the first time, the button that erases everything asks back.
    erase_at: f64,
}

pub fn weekday(day: i64) -> usize {
    (day + 3).rem_euclid(7) as usize
}
/// `12 h 34`, with nothing that is zero.
pub fn time(ms: u64) -> String {
    i18n::format_duration_long(ms)
}
pub fn date(day: i64) -> String {
    let (_, m, d) = model::civil_from_days(day);
    i18n::format_date(None, m as usize, d as usize)
}
/// What a period is called.
pub fn title(p: Period, today: i64) -> String {
    let (y, m, _) = model::civil_from_days(p.from);
    match p.span {
        Span::Week if p.has(today) => tr("This week").into(),
        Span::Week if p.has(today - 7) => tr("Last week").into(),
        Span::Week => format!("{} – {}", date(p.from), date(p.until - 1)),
        Span::Month => format!("{} {y}", tr(MONTHS[m as usize - 1])),
        Span::Year => y.to_string(),
        Span::Always => tr("All time").into(),
    }
}
/// The name of a bar, short and in full.
fn bar_name(p: Period, day: i64, years: bool) -> (String, String) {
    let (y, m, d) = model::civil_from_days(day);
    match p.span {
        Span::Week => (tr(WEEKDAY[weekday(day)]).into(), tr(WEEKDAYS[weekday(day)]).into()),
        Span::Month => (if d % 5 == 1 && d < 31 { d.to_string() } else { String::new() }, date(day)),
        Span::Always if years => (y.to_string(), y.to_string()),
        _ => (tr(MONTH[m as usize - 1]).into(), format!("{} {y}", tr(MONTHS[m as usize - 1]))),
    }
}
/// Whether each bar is a year.
fn by_year(d: &Digest) -> bool {
    d.bars.get(1).is_some_and(|b| b.0 - d.bars[0].0 > 31)
}
/// The name of a part of the day.
pub fn part_of_day(hour: usize) -> &'static str {
    match hour {
        5..=11 => tr("You are a morning listener."),
        12..=17 => tr("Your afternoons have a soundtrack."),
        18..=22 => tr("The evening is your time."),
        _ => tr("You listen while others sleep."),
    }
}
/// Where a strip of choices goes, as wide as its words need it.
fn span_strip(ui: &mut Ui, a: Rect, labels: &[&str], most: f32) -> Rect {
    let wide = labels.iter().map(|l| ui.ctx.measure(l, 14., Weight::Semibold).x + 30.).fold(0., f32::max) * labels.len() as f32;
    sub(a, 0., 0., wide.min(most).max(180.), 36.)
}
/// The hour around which most is played, with its neighbours, as one alone may be chance.
pub fn peak(hours: &[u64; 24]) -> Option<usize> {
    let around = |h: usize| hours[h] * 2 + hours[(h + 1) % 24] + hours[(h + 23) % 24];
    (0..24).max_by_key(|h| (around(*h), 24 - h)).filter(|h| around(*h) > 0)
}

/// Somebody whose picture stands on the page.
pub struct Star<'a> {
    pub name: &'a str,
    pub uri: &'a str,
    pub art: &'a ImageSet,
    pub note: String,
}

/// A pearl, as far as it is lit.
pub fn pearl(p: &mut rust_glass::Painter, c: Vec2, size: f32, on: f32, turn: f32) {
    let b = Rect::from_center_size(c, Vec2::splat(size));
    p.fill(b, Corner::Capsule, Color::white(0.09));
    if on < 0.01 {
        return;
    }
    let hue = me::hue(turn);
    p.shadow(b.shrink(size * 0.1), Corner::Capsule, size * 0.5, hue.fade(0.45 * on));
    p.gradient(b, Corner::Capsule, Color::WHITE.lerp(PEARL, 0.2).fade(on), hue.lerp(PEARL, 0.35).fade(on), vec2(0.4, 1.));
    let shine = Rect::from_center_size(c - Vec2::splat(size * 0.17), Vec2::splat(size * 0.26));
    p.fill(shine, Corner::Capsule, Color::white(0.8 * on));
}
/// The hours of a day around a circle, midnight at the top. `t` is how far they have grown.
pub fn day_ring(p: &mut rust_glass::Painter, c: Vec2, inner: f32, outer: f32, hours: &[u64; 24], t: f32, c1: Color) {
    let most = hours.iter().max().copied().unwrap_or(0).max(1) as f32;
    let width = (inner * TAU / 24. * 0.52).clamp(2., 11.);
    for (h, ms) in hours.iter().enumerate() {
        let a = (h as f32 + 0.5) / 24. * TAU - TAU * 0.25;
        let way = vec2(a.cos(), a.sin());
        let grown = ease_out((t * 1.7 - h as f32 / 24. * 0.7).clamp(0., 1.));
        let part = (*ms as f32 / most).sqrt() * grown;
        p.line(c + way * inner, c + way * (inner + 0.01), width, Color::white(0.10));
        if part > 0.01 {
            let hue = me::hue(h as f32 / 24.);
            let ink = c1.lerp(hue, 0.55);
            p.line(c + way * inner, c + way * lerp(inner, outer, part), width, ink.fade(0.45 + 0.55 * part));
        }
    }
}

impl Desk {
    /// Writes down what plays here, unless one does not want that.
    pub fn listen(&mut self) {
        let l = &self.local;
        let on = !self.extra.no_ledger && !self.extra.private_session();
        let song = l.now_playing.as_ref().filter(|t| on && l.is_playing() && !l.audio_loading && !rustify_player::is_speech(t) && t.narration.is_none());
        if !on {
            self.v.recorder = Default::default()
        }
        if let Some(done) = self.v.recorder.hear(song, l.position_ms, ledger::clock) {
            self.keep(done, false)
        }
        // The lists are only in the memory while they are looked at.
        if self.v.stats.ledger.is_some() && self.route != Route::Stats && self.v.wrapped.is_none() {
            let s = &mut self.v.stats;
            (s.ledger, s.digest) = (None, None)
        }
    }
    /// Counts the song that is on when the app closes.
    pub fn last_song(&mut self) {
        if let Some(done) = self.v.recorder.finish() {
            self.keep(done, true)
        }
    }
    /// `now` is for when the app closes.
    pub fn keep(&mut self, done: ledger::Done, now: bool) {
        if cfg!(test) {
            return;
        }
        let write = move || ledger::write(&ledger::path(), &done.0, done.1, done.2).is_ok();
        if now {
            write();
        } else {
            self.jobs.keep(write)
        }
    }
    /// The numbers of the period that is chosen, as soon as the file was read.
    pub fn digest(&mut self) -> Option<(Period, Arc<Ledger>, Arc<Digest>)> {
        let s = &mut self.v.stats;
        let Some(all) = s.ledger.clone() else {
            if !std::mem::replace(&mut s.loading, true) {
                self.jobs.ledger()
            }
            return None;
        };
        let now = ledger::clock();
        let p = Period::of(s.span, now.div_euclid(DAY), s.back);
        let digest = match &s.digest {
            Some((of, digest)) if *of == p => digest.clone(),
            _ => {
                let digest = Arc::new(all.digest(p, now));
                s.digest = Some((p, digest.clone()));
                digest
            }
        };
        Some((p, all, digest))
    }

    pub fn stats(&mut self, ui: &mut Ui) {
        ui.spacing = 0.;
        let today = ledger::clock().div_euclid(DAY);
        let found = self.digest();
        let some = found.as_ref().is_some_and(|f| f.2.plays > 0);
        // With its history taken in, there is only one page for both.
        let joined = found.as_ref().is_some_and(|f| f.1.account.is_some());
        self.stats_head(ui, today, some, joined);
        if !joined && !self.v.stats.account.off {
            return self.stats_account(ui);
        }
        let Some((p, all, d)) = found else {
            ui.space(30.);
            skeleton(ui, 190., 58.);
            return;
        };
        if all.plays.is_empty() {
            return self.no_stats(ui);
        }
        self.dress_stats(&all, &d);
        let came = motion::since(ui.ctx, ui.make_id("stats-came"), (p, joined));
        let still = ui.ctx.theme.reduce_motion || self.extra.reduce;
        let age = if still { 10. } else { (ui.ctx.time - came) as f32 };
        if age < 1.6 {
            ui.ctx.request_repaint()
        }
        ui.space(20.);
        self.stats_time(ui, p, &d, today, age);
        ui.space(GAP);
        let w = ui.available_width();
        if w < NARROW {
            let a = row(ui, 196.);
            self.stats_streak(ui, a, &d, today, age);
            ui.space(GAP);
            let a = row(ui, 196.);
            self.stats_hours(ui, a, &d, age)
        } else {
            let a = row(ui, 212.);
            let half = (w - GAP) * 0.5;
            self.stats_streak(ui, sub(a, 0., 0., half, a.height()), &d, today, age);
            self.stats_hours(ui, sub(a, half + GAP, 0., half, a.height()), &d, age)
        }
        if d.songs.is_empty() {
            ui.space(34.);
            let a = row(ui, 60.);
            center(ui, a, tr("Nothing was played in this time."), 15., Weight::Medium, muted_color());
        } else {
            self.stats_artists(ui, &all, &d, age);
            self.stats_songs(ui, &all, &d, age);
        }
        self.stats_foot(ui, &all)
    }
    fn stats_head(&mut self, ui: &mut Ui, today: i64, some: bool, joined: bool) {
        page_title(ui, tr("Your listening"));
        ui.space(14.);
        let a = row(ui, 36.);
        let say = tr("Play my Wrapped");
        let play = ui.ctx.measure(say, 14., Weight::Semibold).x + 51.;
        let mut b = a;
        if !joined {
            // The account on one side, this PC on the other.
            let sides = [tr("My account"), tr("This PC")];
            let wide = span_strip(ui, a, &sides, a.width() - play - GAP);
            let mut on = self.v.stats.account.off as usize;
            if ui.in_rect("stats-side", wide, |ui| ui.add(segments(&mut on, &sides).width(wide.width()))).changed() {
                self.v.stats.account.off = on == 1;
                self.v.stats.over = None
            }
            ui.space(12.);
            b = row(ui, 36.)
        }
        if !joined && !self.v.stats.account.off {
            let labels = [tr("4 weeks"), tr("6 months"), tr("1 year")];
            let wide = span_strip(ui, b, &labels, b.width());
            let mut on = account::Reach::ALL.iter().position(|r| *r == self.v.stats.account.reach).unwrap_or(0);
            if ui.in_rect("stats-reach", wide, |ui| ui.add(segments(&mut on, &labels).width(wide.width()))).changed() {
                self.v.stats.account.reach = account::Reach::ALL[on]
            }
            return self.stats_story(ui, a, play, say, some);
        }
        let labels = [tr("Week"), tr("Month"), tr("Year"), tr("All time")];
        let wide = span_strip(ui, b, &labels, if joined { b.width() - play - GAP } else { b.width() }).width();
        let mut on = Span::ALL.iter().position(|s| *s == self.v.stats.span).unwrap_or(0);
        if ui.in_rect("stats-span", sub(b, 0., 0., wide, 36.), |ui| ui.add(segments(&mut on, &labels).width(wide))).changed() {
            let s = &mut self.v.stats;
            (s.span, s.back, s.over) = (Span::ALL[on], 0, None)
        }
        self.stats_story(ui, a, play, say, some);
        let enabled = ui.enabled;
        if self.v.stats.span == Span::Always {
            return;
        }
        // The arrows lead to the weeks, months and years before.
        ui.space(14.);
        let a = row(ui, 32.);
        let name = title(Period::of(self.v.stats.span, today, self.v.stats.back), today);
        let back = self.v.stats.back;
        if icon(ui, "stats-back", sub(a, 0., 0., 32., 32.), Icon::ChevronLeft, tr("Earlier"), false) {
            self.v.stats.back += 1
        }
        let w = ui.ctx.measure(&name, 17., Weight::Bold).x + 2.;
        let id = ui.make_id("stats-name");
        motion::roll(ui, id, sub(a, 42., 0., w.min(a.width() - 90.), 32.), &name, -back as i32, 17., Weight::Bold, text_color(), false);
        let x = ui.ctx.animate(id.with("x"), w, Tuning::new(0.32, 1.));
        ui.enabled &= back > 0;
        if icon(ui, "stats-on", sub(a, 52. + x, 0., 32., 32.), Icon::ChevronRight, tr("Later"), false) {
            self.v.stats.back -= 1
        }
        ui.enabled = enabled
    }

    fn stats_story(&mut self, ui: &mut Ui, a: Rect, w: f32, say: &str, some: bool) {
        let enabled = ui.enabled;
        ui.enabled &= some;
        if pill(ui, "stats-wrapped", sub(a, a.width() - w, 0., w, 36.), say, Some(Icon::Sparkles), some) {
            self.open_wrapped(ui.ctx)
        }
        ui.enabled = enabled
    }

    /// The time as one large number, and below it the days it is made of.
    fn stats_time(&mut self, ui: &mut Ui, p: Period, d: &Digest, today: i64, age: f32) {
        let a = row(ui, 142. + CHART);
        let accent = accent_color();
        surface(ui, a, ROUND, 0.);
        let mut paint = ui.painter();
        paint.gradient(a, ROUND, ROSE.fade(0.09), SKY.fade(0.07), vec2(1., 0.6));
        paint.gradient(a, ROUND, MINT.fade(0.), MINT.fade(0.06), vec2(-0.5, 1.));
        drop(paint);
        let over = self.v.stats.over.and_then(|n| Some((n, *d.bars.get(n)?)));
        let id = ui.make_id("stats-time");
        // The number counts up as the page opens.
        let shown = (d.ms as f64 * ease_out(age / 1.1) as f64) as u64;
        let ms = over.map_or(shown, |(_, b)| b.1);
        let words = over.map_or_else(|| tr("Time listened").to_owned(), |(_, b)| bar_name(p, b.0, by_year(&d)).1);
        let head = sub(a, 24., 20., a.width() - 48., 22.);
        motion::roll(ui, id.with("name"), head, &words, over.map_or(-1, |o| o.0 as i32), 14., Weight::Semibold, muted_color(), false);
        let big = sub(a, 24., 42., a.width() - 48., 58.);
        let size = if a.width() < 460. { 38. } else { 48. };
        if over.is_some() || age > 1.2 {
            motion::roll(ui, id, big, &time(ms), over.map_or(-1, |o| o.0 as i32), size, Weight::Bold, text_color(), false)
        } else {
            text(ui, big, &time(ms), size, Weight::Bold, text_color())
        }
        let than = match p.span {
            Span::Week => [tr("{time} more than the week before"), tr("{time} less than the week before")],
            Span::Month => [tr("{time} more than the month before"), tr("{time} less than the month before")],
            Span::Year => [tr("{time} more than the year before"), tr("{time} less than the year before")],
            Span::Always => ["", ""],
        };
        let by = d.ms.abs_diff(d.before);
        let note = if d.before == 0 || by < 60_000 || p.span == Span::Always {
            i18n::tn("{count} song", "{count} songs", d.count.0 as u64)
        } else {
            tf(than[(d.ms < d.before) as usize], &[("time", &time(by))])
        };
        text(ui, sub(a, 24., 100., a.width() - 48., 20.), &note, 13.5, Weight::Medium, muted_color());

        // ----- the bars -----
        let n = d.bars.len().max(1);
        let b = sub(a, 24., 132., a.width() - 48., CHART - 30.);
        let most = d.bars.iter().map(|b| b.1).max().unwrap_or(0).max(1) as f32;
        let step = b.width() / n as f32;
        let wide = (step * 0.62).clamp(3., 34.);
        let floor = b.bottom() - 24.;
        let tall = floor - b.top();
        let at = ui.ctx.input.pointer.filter(|q| b.expand2(vec2(0., 8.)).contains(*q) && self.over(ui, b));
        let on = at.map(|q| (((q.x - b.left()) / step) as usize).min(n - 1));
        if on != self.v.stats.over {
            self.v.stats.over = on;
            ui.ctx.request_repaint()
        }
        for (i, (day, ms)) in d.bars.iter().enumerate() {
            let x = b.left() + step * (i as f32 + 0.5);
            let way = ease_out((age - 0.10 - 0.42 * i as f32 / n as f32) / 0.62);
            let goal = (*ms as f32 / most) * tall * way;
            // From one week to the next they change their height instead of starting over.
            let h = goal.max(0.);
            let t = ui.ctx.animate_bool(id.with(("bar", i)), on == Some(i), Tuning::SNAP).clamp(0., 1.);
            let come = *day > today;
            let now = !come && d.bars.get(i + 1).is_none_or(|b| b.0 > today);
            let z = wide * (1. + 0.08 * t);
            let mut paint = ui.painter();
            if h < z * 0.5 {
                // A day without music is a grain of sand.
                let z = z.min(6.);
                paint.fill(Rect::from_center_size(vec2(x, floor - z * 0.5), Vec2::splat(z)), Corner::Capsule, Color::white(if come { 0.06 } else { 0.16 }))
            } else {
                let r = Rect { min: vec2(x - z * 0.5, floor - h.max(z)), max: vec2(x + z * 0.5, floor) };
                let strong = (if now { 1. } else { 0.62 }) + (if now { 0. } else { 0.38 * t }) - if on.is_some() { 0.22 * (1. - t) } else { 0. };
                let round = (z * 0.5).min(9.);
                paint.gradient(r, round, accent.lerp(WHITE, 0.18 + 0.2 * t).fade(strong), accent.fade(strong * 0.72), vec2(0., 1.));
            }
            drop(paint);
            let (short, _) = bar_name(p, *day, by_year(&d));
            if !short.is_empty() {
                let c = muted_color().lerp(text_color(), t.max(now as u8 as f32));
                let w = ui.ctx.measure(&short, 12., Weight::Medium).x;
                if w < step + 26. {
                    center(ui, Rect::from_center_size(vec2(x, b.bottom() - 8.), vec2(w + 4., 16.)), &short, 12., Weight::Medium, c)
                }
            }
        }
        if let Some(node) = ui.access(id, rust_glass::accessibility::Role::Label, a) {
            node.label(&format!("{words}: {}", time(d.ms)));
        }
    }
    /// The last two weeks as pearls on a thread.
    fn stats_streak(&mut self, ui: &mut Ui, a: Rect, d: &Digest, today: i64, age: f32) {
        surface(ui, a, ROUND, 0.);
        let now = d.streak.0;
        text(ui, sub(a, 24., 20., a.width() - 48., 22.), tr("Days in a row"), 14., Weight::Semibold, muted_color());
        let shown = (now as f32 * ease_out(age / 0.9)).round() as u32;
        text(ui, sub(a, 24., 42., a.width() - 48., 48.), &shown.to_string(), 38., Weight::Bold, text_color());
        let most = if now == 0 { tr("Play something today to begin a new row.").to_owned() } else { tf("Your longest row: {count}", &[("count", &d.streak.1.to_string())]) };
        text(ui, sub(a, 24., 90., a.width() - 48., 20.), &most, 13.5, Weight::Medium, muted_color());
        let b = sub(a, 24., a.height() - 74., a.width() - 48., 54.);
        let step = b.width() / 14.;
        let size = (step * 0.74).min(24.);
        let at = |n: usize| {
            // The thread hangs a little.
            let x = (n as f32 + 0.5) / 14.;
            vec2(b.left() + b.width() * x, b.top() + 6. + size * 0.5 + 10. * (x * std::f32::consts::PI).sin())
        };
        let mut p = ui.painter();
        let knots: Vec<_> = (0..14).map(|n| rust_glass::paint::Knot::new(at(n), 1.4, Color::white(0.16))).collect();
        p.path(&knots);
        for (n, ms) in d.lately.iter().enumerate() {
            let on = *ms >= 60_000;
            let t = ease_out((age - 0.15 - 0.045 * n as f32) / 0.5);
            let grow = if on { 0.6 + 0.4 * t } else { 0.42 };
            pearl(&mut p, at(n), size * grow, if on { t } else { 0. }, n as f32 / 14.);
        }
        drop(p);
        let c = at(13);
        center(ui, Rect::from_center_size(vec2(c.x, b.bottom() - 2.), vec2(60., 14.)), tr(WEEKDAY[weekday(today)]), 11.5, Weight::Medium, muted_color())
    }
    /// The hours of the day around a circle.
    fn stats_hours(&mut self, ui: &mut Ui, a: Rect, d: &Digest, age: f32) {
        surface(ui, a, ROUND, 0.);
        let r = (a.height() * 0.5 - 22.).min(a.width() * 0.24);
        let c = vec2(a.right() - r - 26., a.center().y);
        day_ring(&mut ui.painter(), c, r * 0.42, r, &d.hours, age / 1.3, accent_color());
        let w = c.x - r - a.left() - 40.;
        text(ui, sub(a, 24., 20., w, 22.), tr("Your hour"), 14., Weight::Semibold, muted_color());
        let Some(h) = peak(&d.hours) else { return };
        text(ui, sub(a, 24., 42., w, 48.), &format!("{h}:00"), 38., Weight::Bold, text_color());
        let l = ui.layout_text(part_of_day(h), &TextStyle::new(13.5).weight(Weight::Medium).wrap(w));
        ui.painter().text(vec2(a.left() + 24., a.top() + 92.), &l, muted_color())
    }
    fn stats_artists(&mut self, ui: &mut Ui, all: &Ledger, d: &Digest, age: f32) {
        let stars: Vec<_> = d.artists.iter().take(5).map(|r| Star { name: &r.name, uri: &r.uri, art: &all.songs[r.song as usize].art, note: time(r.ms) }).collect();
        self.stats_stars(ui, &stars, age)
    }
    /// The ones that are played the most, side by side.
    pub fn stats_stars(&mut self, ui: &mut Ui, stars: &[Star], age: f32) {
        if stars.is_empty() {
            return;
        }
        ui.space(30.);
        section_title(ui, tr("Top artists"));
        ui.space(12.);
        let w = ui.available_width();
        let n = if w < 520. { 3 } else { 5 }.min(stars.len());
        // The first one is the largest.
        let shares = [1., 0.84, 0.74, 0.66, 0.6];
        let sum: f32 = shares[..if w < 520. { 3 } else { 5 }].iter().sum();
        let unit = ((w - 18. * 4.) / sum).min(190.);
        let a = row(ui, unit + if stars.iter().all(|s| s.note.is_empty()) { 42. } else { 62. });
        let mut x = a.left();
        for (i, rank) in stars.iter().take(n).enumerate() {
            let z = unit * shares[i];
            let t = ease_out((age - 0.12 - 0.07 * i as f32) / 0.6);
            let b = rect(x, a.top() + unit - z, z, z);
            x += z + 18.;
            let (r, h) = hit(ui, ("stats-artist", i), Rect { min: b.min, max: b.max + vec2(0., 60.) }, rank.name);
            let page = ui.opacity;
            ui.opacity = page * t;
            let lift = b.translate(vec2(0., 22. * (1. - t) - 3. * h)).shrink(z * 0.03 * (1. - h) + 2. * press(ui, &r));
            self.cover(ui, lift, rank.art, true, Icon::User);
            // The ring of nacre closes under the pointer.
            let turn = -TAU * 0.25;
            let share = (0.22 + 0.78 * h) * t;
            ui.painter().arc(lift.center(), lift.width() * 0.5 + 4., 2.4, turn, TAU * share, me::hue(i as f32 / 5.).fade(0.35 + 0.65 * h), me::hue(i as f32 / 5. + 0.4));
            let words = rect(b.left() - 6., a.top() + unit + 12., z + 12., 22.);
            center(ui, words, rank.name, 14.5, Weight::Semibold, text_color());
            center(ui, words.translate(vec2(0., 20.)), &rank.note, 12.5, Weight::Medium, muted_color());
            ui.opacity = page;
            if r.clicked() && rank.uri.starts_with("spotify:artist:") {
                self.visit(Route::item(rank.uri))
            }
            if r.secondary_clicked {
                self.popup(ui.ctx, Menu::Artist { uri: rank.uri.to_owned(), name: rank.name.to_owned() })
            }
        }
    }
    fn stats_songs(&mut self, ui: &mut Ui, all: &Ledger, d: &Digest, age: f32) {
        ui.space(26.);
        section_title(ui, tr("Top songs"));
        ui.space(8.);
        let most = d.songs.iter().map(|s| s.ms).max().unwrap_or(1).max(1) as f32;
        for (i, rank) in d.songs.iter().take(10).enumerate() {
            let a = row(ui, 58.);
            if !ui.clip.intersects(&a) {
                continue;
            }
            let plays = i18n::tn("{count} play", "{count} plays", rank.plays as u64);
            self.stats_song(ui, a, i, &all.songs[rank.song as usize].track(), &plays, rank.ms as f32 / most, age)
        }
    }
    /// One of the songs. `share` is how much it was played next to the first one, if that is known.
    #[allow(clippy::too_many_arguments)]
    pub fn stats_song(&mut self, ui: &mut Ui, a: Rect, i: usize, song: &Track, plays: &str, share: f32, age: f32) {
        let t = ease_out((age - 0.2 - 0.045 * i as f32) / 0.55);
        let (r, h) = hit(ui, ("stats-song", i), a, &song.title);
        let page = ui.opacity;
        ui.opacity = page * t;
        let on = self.current(&song.uri);
        let color = song.color.or_else(|| self.art.color(&song.art)).map_or(accent_color(), |c| meter::bright(Color::hex(c)));
        // Its share of the time lies behind it, in the colour of the cover.
        let bar = Rect { min: a.min + vec2(0., 3.), max: vec2(a.left() + a.width() * share * ease_out((age - 0.3 - 0.045 * i as f32) / 0.9), a.bottom() - 3.) };
        let mut p = ui.painter();
        p.fill(a.shrink2(vec2(0., 3.)), 14., Color::white(0.05 * h));
        if share > 0. {
            p.gradient(bar, 14., color.fade(0.05), color.fade(0.17 + 0.07 * h), vec2(1., 0.))
        }
        drop(p);
        center(ui, sub(a, 6., 0., 34., a.height()), &(i + 1).to_string(), 15., Weight::Bold, if i == 0 { text_color() } else { muted_color() });
        let art = sub(a, 46., 8., 42., 42.);
        self.cover(ui, art, &song.art, false, Icon::Music);
        self.cover_play(ui, art, h, on);
        let w = ui.ctx.measure(plays, 13., Weight::Medium).x + 2.;
        let words = a.width() - 102. - w - 30.;
        text(ui, sub(a, 102., 9., words, 21.), &song.title, 15., Weight::Semibold, if on { accent_color() } else { text_color() });
        text(ui, sub(a, 102., 30., words, 18.), &song.artist_names, 13., Weight::Medium, muted_color());
        right(ui, sub(a, a.width() - w - 16., 0., w, a.height()), plays, 13., Weight::Medium, muted_color());
        ui.opacity = page;
        if r.clicked() {
            if on {
                self.toggle()
            } else if !song.uri.starts_with("nacre:") {
                self.single(song)
            }
        }
        if r.secondary_clicked && !song.uri.starts_with("nacre:") {
            self.popup(ui.ctx, Menu::Song(Box::new(song.clone()), None))
        }
    }
    /// Nothing is there on the first day.
    fn no_stats(&mut self, ui: &mut Ui) {
        lower(ui);
        let a = row(ui, 210.);
        let t = ui.ctx.time as f32;
        let still = ui.ctx.theme.reduce_motion || self.extra.reduce;
        let c = vec2(a.center().x, a.top() + 40.);
        let mut p = ui.painter();
        for n in 0..7 {
            let x = (n as f32 - 3.) * 38.;
            let y = 14. * (1. - (x / 114.).powi(2));
            // A light walks along the thread and wakes the pearls.
            let on = if still { (n == 0) as u8 as f32 } else { smooth(1. - ((t * 1.1).rem_euclid(9.) - n as f32 - 0.5).abs() * 0.9) };
            pearl(&mut p, c + vec2(x, y), 20. + 5. * on, on, n as f32 / 7.);
        }
        drop(p);
        if !still {
            ui.ctx.request_repaint_after(Duration::from_millis(16))
        }
        center(ui, sub(a, 0., 100., a.width(), 30.), tr("Your row begins today"), 21., Weight::Bold, text_color());
        center(ui, sub(a, 0., 134., a.width(), 22.), tr("Play a song, and what you listen to is counted from now on."), 14.5, Weight::Medium, muted_color());
        center(ui, sub(a, 0., 158., a.width(), 20.), tr("It stays on this PC."), 13., Weight::Medium, faint_color());
    }
    fn stats_foot(&mut self, ui: &mut Ui, all: &Ledger) {
        ui.space(34.);
        let since = all.plays.first().map_or(0, |p| p.at.div_euclid(DAY));
        let (y, m, d) = model::civil_from_days(since);
        if let Some(extent) = all.account {
            self.history_foot(ui, extent)
        } else {
            let words = tf("Counted on this PC since {date}. Nothing of it is sent anywhere.", &[("date", &i18n::format_date(Some(&y.to_string()), m as usize, d as usize))]);
            para(ui, &words);
            ui.space(8.)
        }
        if nacre::effect(ui, tr("Count what I listen to"), tr("Nothing is counted in a private session."), !self.extra.no_ledger) {
            self.extra.no_ledger ^= true;
            self.save()
        }
        ui.space(12.);
        let sure = ui.ctx.time - self.v.stats.erase_at < 5. && self.v.stats.erase_at > 0.;
        let label = if sure { tr("Press again to erase everything") } else { tr("Erase my stats") };
        let w = ui.ctx.measure(label, 14., Weight::Semibold).x + 51.;
        let a = row(ui, 40.);
        if pill(ui, "stats-erase", sub(a, 0., 0., w, 36.), label, Some(Icon::Trash), sure) {
            if sure {
                self.v.stats.erase_at = 0.;
                self.v.recorder = Default::default();
                let taken = cfg!(test) || !account::path().exists() || std::fs::remove_file(account::path()).is_ok();
                if ledger::erase(&ledger::path()) && taken {
                    self.v.stats.ledger = Some(Arc::default());
                    self.v.stats.digest = None
                }
            } else {
                self.v.stats.erase_at = ui.ctx.time;
                ui.ctx.request_repaint_after(Duration::from_secs(5))
            }
        }
    }
}

#[test]
fn the_hour_with_the_most_music() {
    let mut hours = [0; 24];
    assert_eq!(peak(&hours), None);
    (hours[9], hours[22], hours[23], hours[0]) = (50, 40, 45, 40);
    assert_eq!(peak(&hours), Some(23), "one hour alone may be chance");
    assert_eq!(weekday(model::days_from_civil(2026, 12, 30)), 2);
}
