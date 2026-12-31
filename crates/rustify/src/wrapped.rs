//! What one has listened to, told as a story that fills the window. There are five of them, each with its own
//! look, and everybody gets one of them each year. It goes on by itself, rests while it is held, and ends with
//! a picture to share.
use crate::*;
use card::{Card, Dress, Kind, Pictures, Recap, Shape};
use kit::{Pics, Scene, Tale};
use ledger::{Digest, Ledger, Period, Span, DAY};
use look::{ease_out, smooth};
use rust_glass::geometry::lerp;
use std::hash::Hash;

mod film;
pub mod kit;
mod poster;
mod receipt;
mod record;
mod sky;

/// How long a chapter stays.
const STAYS: f64 = 8.;
/// How long the tile takes to fill the window.
const GROWS: f64 = 0.62;
/// When the light begins to walk over the tiles, how long its first and its last step take, and how long it
/// rests on the one it was looking for.
const WALK: (f32, f32, f32, f32) = (0.75, 0.11, 0.42, 1.25);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Chapter {
    Opening,
    Time,
    Artist,
    Songs,
    Hour,
    Days,
    End,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Story {
    #[default]
    Record,
    Poster,
    Film,
    Sky,
    Receipt,
}
impl Story {
    pub const ALL: [Self; 5] = [Self::Record, Self::Poster, Self::Film, Self::Sky, Self::Receipt];
    /// The one of this account in this year. It is the same every time, another one the year after, and people
    /// next to each other rarely have the same.
    pub fn of(user: &str, year: i64) -> Self {
        Self::ALL[(whose(user, 0) % 5 + year.rem_euclid(5) as u64) as usize % 5]
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Record => tr("Record"),
            Self::Poster => tr("Poster"),
            Self::Film => tr("Film"),
            Self::Sky => tr("Night sky"),
            Self::Receipt => tr("Receipt"),
        }
    }
    fn about(self) -> &'static str {
        match self {
            Self::Record => tr("The needle tells it"),
            Self::Poster => tr("Big words, flat colors"),
            Self::Film => tr("On the wide screen"),
            Self::Sky => tr("Every day is a star"),
            Self::Receipt => tr("Printed line by line"),
        }
    }
    /// How long a chapter takes to leave, and when the next one begins.
    fn change(self) -> (f64, f64) {
        match self {
            Self::Record => (0.42, 0.22),
            Self::Poster => (0.66, 0.60),
            Self::Film => (0.34, 0.34),
            Self::Sky => (0.95, 0.42),
            Self::Receipt => (0., 0.),
        }
    }
    /// What is drawn over it, at this chapter.
    fn ink(self, c: Chapter) -> Color {
        match self {
            Self::Poster => poster::ink(c),
            Self::Receipt => receipt::INK,
            _ => Color::WHITE,
        }
    }
    fn tile(self, ui: &mut Ui, a: Rect, s: &Scene, on: f32) {
        match self {
            Self::Record => record::tile(ui, a, s, on),
            Self::Poster => poster::tile(ui, a, s, on),
            Self::Film => film::tile(ui, a, s, on),
            Self::Sky => sky::tile(ui, a, s, on),
            Self::Receipt => receipt::tile(ui, a, s, on),
        }
    }
    fn draw(self, ui: &mut Ui, screen: Rect, b: Rect, s: &Scene) {
        match self {
            Self::Record => record::draw(ui, screen, b, s),
            Self::Poster => poster::draw(ui, screen, b, s),
            Self::Film => film::draw(ui, screen, b, s),
            Self::Sky => sky::draw(ui, screen, b, s),
            Self::Receipt => receipt::draw(ui, screen, b, s),
        }
    }
    // ----- the picture to share -----
    pub fn ground(self, p: &mut rust_glass::Painter, a: Rect, color: Color, pics: Pictures) {
        match self {
            Self::Record => record::ground(p, a, color),
            Self::Poster => poster::ground(p, a),
            Self::Film => film::ground(p, a, pics),
            Self::Sky => sky::ground(p, a),
            Self::Receipt => receipt::ground(p, a, color),
        }
    }
    /// Its font, or 0 for the one of the app, and whether its words are dark.
    pub fn hand(self, ui: &mut Ui) -> (u16, bool) {
        let names: &[&str] = match self {
            Self::Record => &["Franklin Gothic Medium"],
            Self::Film => &["Georgia", "Times New Roman"],
            Self::Receipt => &["Consolas", "Courier New"],
            _ => &[],
        };
        (kit::hand(ui, names, Weight::Bold).face, matches!(self, Self::Poster | Self::Receipt))
    }
    /// The last days, in its own way.
    pub fn days(self, ui: &mut Ui, a: Rect, days: &[f32], ink: Color) {
        if self == Self::Receipt {
            return receipt::code(ui, a, days);
        }
        let step = a.width() / days.len().max(1) as f32;
        let mut p = ui.painter();
        for (n, v) in days.iter().enumerate() {
            let c = vec2(a.left() + step * (n as f32 + 0.5), a.center().y);
            let z = (step * 0.80).min(a.height()) * if *v <= 0. { 0.16 } else { lerp(0.35, 1., *v) };
            match self {
                Self::Film => p.fill(Rect::from_center_size(c, vec2(step * 0.86, a.height())), step * 0.10, ink.fade(lerp(0.12, 0.92, *v))),
                Self::Sky => {
                    p.shadow(Rect::from_center_size(c, Vec2::splat(z * 0.4)), Corner::Capsule, z * 0.4, ink.fade(0.4 * v));
                    p.fill(Rect::from_center_size(c, Vec2::splat(z * 0.5)), Corner::Capsule, ink.fade(lerp(0.35, 1., *v)))
                }
                _ => p.fill(Rect::from_center_size(c, Vec2::splat(z)), Corner::Capsule, ink.fade(lerp(0.4, 1., *v))),
            }
        }
    }
}
/// Tells accounts and years apart without keeping a name.
pub fn whose(user: &str, year: i64) -> u64 {
    user.bytes().chain(year.to_le_bytes()).fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)) >> 7
}
pub struct Wrapped {
    /// The one this account has.
    mine: Story,
    /// `None` while it is being unveiled.
    story: Option<Story>,
    /// Where its tile was, and when it began to grow.
    grew: Option<(Rect, f64)>,
    chapters: Vec<Chapter>,
    at: usize,
    since: f64,
    /// How much of its time the chapter had, without what it was held.
    spent: f64,
    /// The one before, when it left, and how old it was then.
    was: Option<(Chapter, f64, f32)>,
    from: Option<usize>,
    opened: f64,
    /// When the story began.
    began: f64,
    closing: Option<f64>,
    period: Period,
    today: i64,
    all: Arc<Ledger>,
    digest: Arc<Digest>,
    tale: Arc<Tale>,
    /// The color of the song that was played the most.
    tint: Option<Color>,
    disc: ImageId,
}
impl Wrapped {
    pub fn find(&mut self, ctx: &mut Context) {
        self.disc = record::disc(ctx)
    }
}

fn chapters(d: &Digest) -> Vec<Chapter> {
    use Chapter::*;
    let all = [
        (Opening, true),
        (Time, true),
        (Artist, !d.artists.is_empty()),
        (Songs, !d.songs.is_empty()),
        (Hour, stats::peak(&d.hours).is_some()),
        (Days, d.days.iter().filter(|ms| **ms > 0).count() > 1),
        (End, true),
    ];
    all.into_iter().filter(|c| c.1).map(|c| c.0).collect()
}
/// `My 2026`, or how else the time is called.
fn my(p: Period, today: i64) -> String {
    match p.span {
        Span::Week if p.has(today) => tr("My week").into(),
        Span::Always => tr("My music so far").into(),
        _ => tf("My {time}", &[("time", &stats::title(p, today))]),
    }
}
/// The picture at the end.
pub fn recap(all: &Ledger, d: &Digest, story: Story) -> Recap {
    let days = &d.lately;
    let most = days.iter().max().copied().unwrap_or(0).max(1) as f32;
    let songs = i18n::tn("{count} song", "{count} songs", d.count.0 as u64);
    let artists = i18n::tn("{count} artist", "{count} artists", d.count.1 as u64);
    Recap {
        story,
        time: stats::time(d.ms),
        note: format!("{songs} · {artists}"),
        artists: d.artists.iter().take(5).map(|a| a.name.clone()).collect(),
        songs: d.songs.iter().take(5).map(|s| (s.name.clone(), all.songs[s.song as usize].names())).collect(),
        days: days.iter().map(|ms| if *ms == 0 { 0. } else { (*ms as f32 / most).sqrt().max(0.2) }).collect(),
    }
}
/// All that is said, as it is said in every story.
fn tale(p: Period, today: i64, all: &Ledger, d: &Digest) -> Tale {
    let most = |v: &[u64]| v.iter().max().copied().unwrap_or(0).max(1) as f32;
    let (days, hours, bars) = (most(&d.days), most(&d.hours), d.bars.iter().map(|b| b.1).max().unwrap_or(0).max(1) as f32);
    let minutes = d.ms / 60_000;
    let whole = d.ms as f64 / 86_400_000.;
    let about = if whole >= 1. {
        tf("Without a break that would be {time}.", &[("time", &i18n::tn("{count} day and night", "{count} days and nights", whole.round() as u64))])
    } else {
        tf("In {plays} and {songs}.", &[("plays", &i18n::tn("{count} play", "{count} plays", d.plays as u64)), ("songs", &i18n::tn("{count} song", "{count} songs", d.count.0 as u64))])
    };
    let together = d.artists.first().map_or(String::new(), |first| {
        let time = stats::time(first.ms);
        if d.new_artists > 1 && p.span != Span::Always {
            tf("{time} together. You also found {count} artists you had never played here.", &[("time", &time), ("count", &i18n::format_count(d.new_artists as u64))])
        } else {
            tf("{time} together, more than with anyone else.", &[("time", &time)])
        }
    });
    let hour = stats::peak(&d.hours).unwrap_or(0);
    let heard = |ms: &u64| *ms >= ledger::LISTENED;
    // The longest row, and where it begins.
    let (mut run, mut now) = ((0, 0), 0);
    for (n, ms) in d.days.iter().enumerate() {
        now = if heard(ms) { now + 1 } else { 0 };
        if now > run.1 {
            run = (n + 1 - now, now)
        }
    }
    let last = (d.first_day + d.days.len().max(1) as i64 - 1).min(today);
    Tale {
        title: my(p, today),
        minutes,
        unit: i18n::tn("minute of music", "minutes of music", minutes),
        about,
        bars: d.bars.iter().map(|b| b.1 as f32 / bars).collect(),
        artists: d.artists.iter().map(|a| (a.name.clone(), stats::time(a.ms))).collect(),
        together,
        songs: d.songs.iter().map(|s| (s.name.clone(), all.songs[s.song as usize].names(), s.plays, i18n::tn("{count} play", "{count} plays", s.plays as u64))).collect(),
        hours: d.hours.map(|ms| ms as f32 / hours),
        hour,
        part: stats::part_of_day(hour),
        // Short days are still to be seen beside long ones.
        days: d.days.iter().map(|ms| if heard(ms) { (*ms as f32 / days).sqrt() } else { 0. }).collect(),
        first: stats::weekday(d.first_day),
        on: i18n::tn("{count} day", "{count} days", d.days.iter().filter(|ms| heard(ms)).count() as u64),
        row: tf("That is how many had music in them. Your longest row was {count}.", &[("count", &i18n::tn("{count} day", "{count} days", run.1 as u64))]),
        run,
        range: if p.span == Span::Always { stats::date(today) } else { format!("{} – {}", stats::date(d.first_day), stats::date(last)) },
    }
}

impl Desk {
    pub fn open_wrapped(&mut self, ctx: &mut Context) {
        let Some((period, all, digest)) = self.digest() else { return };
        if digest.plays == 0 {
            return;
        }
        ctx.close_popups();
        ctx.set_focus(None);
        self.v.expanded = false;
        let today = ledger::clock().div_euclid(DAY);
        let year = model::civil_from_days(period.until.min(today + 1) - 1).0;
        let mine = Story::of(&self.jobs.user, year);
        // It is unveiled once. After that it begins at once.
        let seen = whose(&self.jobs.user, year);
        let known = std::mem::replace(&mut self.extra.story, seen) == seen || self.extra.reduce || ctx.theme.reduce_motion;
        if !known {
            self.save()
        }
        let old = self.v.wrapped.replace(Wrapped {
            mine,
            story: known.then_some(mine),
            grew: None,
            chapters: chapters(&digest),
            at: 0,
            since: ctx.time,
            spent: 0.,
            was: None,
            from: None,
            opened: ctx.time,
            began: ctx.time,
            closing: None,
            period,
            today,
            tale: Arc::new(tale(period, today, &all, &digest)),
            all,
            digest,
            tint: None,
            disc: record::disc(ctx),
        });
        if let Some(old) = old {
            ctx.remove_image(old.disc)
        }
        ctx.request_repaint()
    }
    #[cfg(all(test, feature = "lab"))]
    pub fn tell(&mut self, now: f64, story: Story) {
        if let Some(w) = &mut self.v.wrapped {
            w.begin(story, None, now)
        }
    }
    pub fn wrapped(&mut self, ctx: &mut Context) {
        let Some(mut w) = self.v.wrapped.take() else { return };
        let (now, still) = (ctx.time, self.extra.reduce || ctx.theme.reduce_motion);
        let t = match w.closing {
            Some(at) => if still { 0. } else { 1. - stage::phase(now, at, 0.32) },
            None => if still { 1. } else { stage::phase(now, w.opened, 0.4) },
        }
        .clamp(0., 1.);
        if w.closing.is_some() && t <= 0.001 {
            ctx.remove_image(w.disc);
            return ctx.request_repaint();
        }
        let shared = self.v.card.is_some();
        let screen = ctx.screen;
        let top = if cfg!(windows) { 36. } else { 0. };
        let layer = ctx.layer(Id::new("wrapped"), Order::Modal);
        let open = w.closing.is_none() && !shared;
        // The buttons of the window stay in reach.
        let body = sub(screen, 0., top, screen.width(), screen.height() - top);
        let whole = ctx.interact(Id::new("wrapped-body"), body, screen, layer, Sense::Click);
        ctx.clear_focus_list();
        let light = ctx.set_negative(false);

        // ----- the pictures -----
        let front = w.front_art();
        let goal = self.art.color(&front).map(Color::hex);
        w.tint = match (w.tint, goal) {
            (Some(a), Some(b)) if !still => Some(a.lerp(b, 1. - (-4. * ctx.dt).exp())),
            (a, b) => b.or(a),
        };
        let (h, s, _) = w.tint.unwrap_or(Color::hex(0x4a5568)).to_hsv();
        let quality = self.extra.artwork;
        let mut pick = |n: u32, side: f32| {
            let art = &w.all.songs[n as usize].art;
            self.art.picture(ctx, &self.jobs, art, side, quality).map(|i| (i.0, i.2))
        };
        let mut pics = Pics::default();
        for (n, song) in w.digest.songs.iter().take(5).enumerate() {
            pics.songs.push(pick(song.song, if n == 0 { 420. } else { 200. }))
        }
        for (n, artist) in w.digest.artists.iter().take(5).enumerate() {
            pics.artists.push(pick(artist.song, if n == 0 { 420. } else { 160. }))
        }
        let (tale, chapters) = (w.tale.clone(), w.chapters.clone());
        let scene = |w: &Wrapped, age: f32, was: Option<(Chapter, f32, f32)>, clock: f32| Scene {
            key: w.began.to_bits(),
            tale: &tale,
            pics: &pics,
            chapters: &chapters,
            chapter: w.chapters[w.at],
            age,
            was,
            n: w.at,
            from: w.from,
            clock,
            still,
            hue: (h, s),
            disc: Some(w.disc),
        };
        let mut ui = Ui::new(ctx, layer, Id::new("wrapped-ui"), screen);
        ui.opacity = t;
        let mut close = open && ui.ctx.input.take_key(Key::Escape);

        // ----- whose -----
        let mut grown = w.grew.map_or(1., |g| if still { 1. } else { ((now - g.1) / GROWS) as f32 });
        if w.story.is_none() || grown < 0.7 {
            let mut p = ui.painter();
            p.blur(screen, 0., 22. * t);
            p.fill(screen, 0., Color::hex(0x08080b).fade(0.74 * t));
            drop(p);
            let s = scene(&w, 0., None, (now - w.opened) as f32);
            ui.enabled = open && w.story.is_none();
            let gone = if w.story.is_some() { smooth(grown / 0.5) } else { 0. };
            if let Some(from) = unveil(&mut ui, body, w.mine, &s, gone, whole.clicked()) {
                w.begin(w.mine, Some(from), now);
                grown = 0.
            }
            if round(&mut ui, "wrapped-close", vec2(body.right() - 38., body.top() + 26.), Icon::Close, tr("Close"), Color::WHITE) {
                close = true
            }
            ui.enabled = true
        }

        // ----- the story -----
        let mut to = None;
        let mut share = false;
        if let Some(story) = w.story.filter(|_| w.grew.is_none() || grown >= 0.55) {
            let count = w.chapters.len();
            let last = w.at + 1 == count;
            let free = open && grown >= 1.;
            let held = whole.held || !free || !ui.ctx.input.focused;
            if !held && !last {
                w.spent += ui.ctx.dt as f64
            }
            to = (w.spent >= STAYS && !last).then_some(w.at + 1);
            if free {
                if whole.clicked() {
                    let back = whole.pointer.or(ui.ctx.input.pointer).is_some_and(|p| p.x < screen.left() + screen.width() * 0.3);
                    to = if back { Some(w.at.saturating_sub(1)) } else { Some((w.at + 1).min(count - 1)) };
                }
                if ui.ctx.input.take_key(Key::Right) || ui.ctx.input.take_key(Key::Space) {
                    to = Some((w.at + 1).min(count - 1))
                }
                if ui.ctx.input.take_key(Key::Left) {
                    to = Some(w.at.saturating_sub(1))
                }
            }
            let (leaves, waits) = story.change();
            let was = w.was.filter(|_| !still).map(|(c, at, age)| (c, ((now - at) / leaves.max(0.001)) as f32, age + (now - at) as f32)).filter(|x| x.1 < 1.);
            if was.is_none() {
                w.was = None
            }
            let age = if still { 60. } else { (now - w.since - if w.at > 0 || w.from.is_some() { waits } else { 0. }).max(0.) as f32 };
            let s = scene(&w, age, was, if still { 60. } else { (now - w.began).max(0.) as f32 });
            story.draw(&mut ui, screen, body, &s);
            let chapter = w.chapters[w.at];
            let ink = match was {
                Some((old, gone, _)) => story.ink(old).lerp(story.ink(chapter), smooth(gone * 1.4 - 0.2)),
                None => story.ink(chapter),
            };
            ui.enabled = free;
            if chapter == Chapter::End && age > 0. {
                share = self.finish(&mut ui, body, &w, story, ink, age, &mut to)
            }
            // ----- the way through it -----
            let page = ui.opacity;
            ui.opacity = page * if still { 1. } else { smooth((now - w.began) as f32 / 0.6) };
            let wide = (body.width() - 240.).clamp(120., 420.);
            let part = wide / count as f32;
            for n in 0..count {
                let a = rect(body.center().x - wide * 0.5 + part * n as f32 + 3., body.top() + 24., part - 6., 4.);
                let (r, h) = hit(&mut ui, ("wrapped-to", n), a.expand2(vec2(3., 11.)), &(n + 1).to_string());
                let full = if n < w.at || (n == w.at && last) { 1. } else if n == w.at { (w.spent / STAYS).clamp(0., 1.) as f32 } else { 0. };
                let a = a.expand2(vec2(0., h));
                let mut p = ui.painter();
                p.fill(a, Corner::Capsule, ink.fade(0.22 + 0.14 * h));
                if full > 0. {
                    p.fill(Rect { min: a.min, max: vec2(a.left() + (a.width() * full).max(a.height()), a.bottom()) }, Corner::Capsule, ink)
                }
                drop(p);
                if r.clicked() && free {
                    to = Some(n)
                }
            }
            close |= round(&mut ui, "wrapped-close", vec2(body.right() - 38., body.top() + 26.), Icon::Close, tr("Close"), ink) && open;
            ui.opacity = page;
            ui.enabled = true
        }
        // The tile grows until it is the story.
        if let (Some(story), Some((from, at))) = (w.story, w.grew) {
            if grown >= 1. {
                w.grew = None
            } else {
                let go = smooth((grown / 0.72).min(1.));
                let a = from.lerp(&screen, go);
                let page = ui.opacity;
                ui.opacity = page * (1. - smooth((grown - 0.62) / 0.38));
                let s = scene(&w, 0., None, (at - w.opened + (now - at)) as f32);
                framed(&mut ui, a, lerp(26., 0., go), |ui| story.tile(ui, a, &s, 1.));
                ui.opacity = page
            }
        }
        drop(ui);
        ctx.set_negative(light);

        if share {
            let card = w.card(self.art.color(&front));
            self.v.card_as.1 = Dress::Story(w.story.unwrap_or_default());
            self.share_card(ctx, card, &front, String::new())
        }
        if let Some(n) = to.filter(|n| *n != w.at) {
            let age = (now - w.since) as f32;
            w.was = Some((w.chapters[w.at], now, age));
            w.from = Some(w.at);
            (w.at, w.since, w.spent) = (n, now, 0.)
        }
        if close && w.closing.is_none() {
            w.closing = Some(now)
        }
        if ctx.input.focused || t < 1. {
            ctx.request_repaint()
        }
        self.v.wrapped = Some(w)
    }
    /// The picture to share, in the look of the story. Returns whether it is wanted.
    #[allow(clippy::too_many_arguments)]
    fn finish(&mut self, ui: &mut Ui, body: Rect, w: &Wrapped, story: Story, ink: Color, age: f32, to: &mut Option<usize>) -> bool {
        let a = Rect { min: body.min + vec2((body.width() * 0.07).max(24.), 62.), max: body.max - vec2((body.width() * 0.07).max(24.), 30.) };
        let shape = if body.width() > body.height() * 1.1 { Shape::Wide } else { Shape::Square };
        let z = shape.size();
        let k = ((a.width() - 20.) / z.x).min((a.height() - 80.) / z.y).min(0.94);
        let t = ease_out(age / 0.9);
        let b = Rect::from_center_size(vec2(a.center().x, a.top() + (a.height() - 66.) * 0.5 + 56. * (1. - t)), z * k * lerp(0.94, 1., t));
        let page = ui.opacity;
        ui.opacity = page * smooth(age / 0.4);
        let art = w.front_art();
        let cover = self.art.picture(ui.ctx, &self.jobs, &art, 420., self.extra.artwork).map(|i| (i.0, i.2));
        let pics = Pictures { cover, blur: self.art.blurred(&art) };
        let card = w.card(self.art.color(&art));
        ui.painter().shadow(b.translate(vec2(0., 18.)), 24., 46., Color::black(0.42));
        card::face(ui, b, 24., &card, shape, Dress::Story(story), pics);
        ui.painter().stroke(b, 24., 1., Color::white(0.14));
        ui.opacity = page * smooth((age - 0.5) / 0.4);
        let labels = [(tr("Share as a picture"), Icon::Share), (tr("Watch again"), Icon::Repeat)];
        // Where there is no room for the words of both, the second is an icon only.
        let mut sizes = labels.map(|l| ui.ctx.measure(l.0, 14.5, Weight::Semibold).x + 58.);
        if sizes.iter().sum::<f32>() + 12. > body.width() - 30. {
            sizes[1] = 44.
        }
        let mut x = a.center().x - (sizes.iter().sum::<f32>() + 12.) * 0.5;
        let mut hits = [false; 2];
        for (n, (label, sign)) in labels.into_iter().enumerate() {
            hits[n] = chip(ui, ("wrapped-end", n), rect(x, a.bottom() - 44., sizes[n], 44.), label, sign, ink, n == 0);
            x += sizes[n] + 12.
        }
        ui.opacity = page;
        if hits[1] {
            *to = Some(0)
        }
        hits[0]
    }
}
/// Paints inside of round corners.
fn framed(ui: &mut Ui, a: Rect, corner: f32, f: impl FnOnce(&mut Ui)) {
    let mask = ui.painter().add_mask(a, corner, false, Default::default());
    let (mask, clip) = (std::mem::replace(&mut ui.mask, mask), ui.clip);
    ui.clip = clip.intersect(a);
    f(ui);
    (ui.mask, ui.clip) = (mask, clip)
}
/// A round button in the ink of the story.
fn round(ui: &mut Ui, key: &str, c: Vec2, sign: Icon, label: &str, ink: Color) -> bool {
    let a = Rect::from_center_size(c, Vec2::splat(36.));
    let (r, h) = hit(ui, key, a, label);
    let a = a.shrink(2. * press(ui, &r));
    let mut p = ui.painter();
    p.fill(a, Corner::Capsule, ink.fade(0.10 + 0.12 * h));
    p.icon(c, 17., sign, ink);
    r.clicked()
}
fn chip(ui: &mut Ui, key: impl Hash, a: Rect, label: &str, sign: Icon, ink: Color, full: bool) -> bool {
    let (r, h) = hit(ui, key, a, label);
    let a = a.shrink(1.5 * press(ui, &r));
    let on = if !full { ink } else if ink.luma() > 0.5 { Color::hex(0x121216) } else { Color::WHITE };
    let l = ui.layout_text(label, &TextStyle::new(14.5).weight(Weight::Semibold));
    let mut p = ui.painter();
    p.fill(a, Corner::Capsule, if full { ink.fade(1. - 0.12 * h) } else { ink.fade(0.13 + 0.10 * h) });
    if a.width() < 60. {
        p.icon(a.center(), 18., sign, on)
    } else {
        p.icon(vec2(a.left() + 25., a.center().y), 17., sign, on);
        p.text(vec2(a.left() + 39., a.center().y - l.size.y * 0.5), &l, on)
    }
    r.clicked()
}
/// How many steps the light takes, and which tile it stands on at this time. It slows down on its way, and the
/// last one is `mine`.
fn walk(t: f32, mine: usize) -> (usize, bool) {
    let steps = Story::ALL.len() * 2 + mine;
    let (mut at, mut n) = (WALK.0, 0);
    while n < steps {
        let part = n as f32 / steps as f32;
        at += lerp(WALK.1, WALK.2, part * part * part);
        if t < at {
            break;
        }
        n += 1
    }
    (n % Story::ALL.len(), n == steps && t >= at)
}
/// The five of them next to each other. A light walks over them and stops at the one of this account. Returns
/// where that one is as soon as it may begin.
fn unveil(ui: &mut Ui, body: Rect, mine: Story, s: &Scene, gone: f32, hurry: bool) -> Option<Rect> {
    let age = s.clock;
    let page = ui.opacity;
    let count = Story::ALL.len();
    let side = (body.width() * 0.05).clamp(18., 80.);
    let gap = if body.width() > 900. { 16. } else { 9. };
    let tall = (body.height() * 0.60).min(560.).min(body.height() - 190.);
    let wide = (body.width() - side * 2.).min(tall * 2.55);
    let top = body.center().y - (tall + 128.) * 0.5 + 82.;
    let own = Story::ALL.iter().position(|x| *x == mine).unwrap_or(0);
    let (look, found) = walk(age, own);
    // When it was found, to let everything after that begin there.
    let id = ui.id.with("wrapped-found");
    let since = if found { ui.ctx.animate_bool(id, true, Tuning::new(0.55, 1.)).clamp(0., 1.) } else { ui.ctx.animate_bool(id, false, Tuning::SNAP).clamp(0., 1.) };
    ui.opacity = page * (1. - gone);
    let size = (body.width() * 0.034).clamp(24., 40.);
    let head = |ui: &mut Ui, say: &str, t: f32, up: f32| {
        let l = kit::Hand { face: 0, weight: Weight::Bold }.fit(ui, say, size, 16., body.width() - 40.);
        let at = vec2(body.center().x - l.size.x * 0.5, top - 30. - l.size.y - up);
        ui.painter().text(at, &l, Color::white(t))
    };
    let first = smooth((age - 0.05) / 0.5);
    if since < 1. {
        head(ui, tr("Which story is yours?"), first * (1. - smooth(since * 2.)), 16. * since - 14. * (1. - first))
    }
    if since > 0. {
        head(ui, tr("This one is yours"), smooth(since * 2. - 1.), -16. * (1. - since))
    }
    // The widths go over into each other. In the end the one that was found takes the most room.
    let share: Vec<f32> = (0..count)
        .map(|n| {
            let on = ui.ctx.animate_bool(ui.id.with(("wrapped-look", n)), n == look, Tuning::new(if found { 0.5 } else { 0.24 }, 1.));
            1. + 0.5 * on + if n == own { 0.75 * since } else { -0.18 * since }
        })
        .collect();
    let room = wide - gap * (count - 1) as f32;
    let sum: f32 = share.iter().sum();
    let mut x = body.center().x - wide * 0.5;
    let mut place = None;
    for (n, story) in Story::ALL.into_iter().enumerate() {
        let w = room * share[n] / sum;
        let on = ui.ctx.animate_bool(ui.id.with(("wrapped-lit", n)), n == look, Tuning::new(0.18, 1.)).clamp(0., 1.);
        let t = ease_out((age - 0.08 - 0.07 * n as f32) / 0.7);
        let a = rect(x, top + 60. * (1. - t), w, tall);
        x += w + gap;
        if n == own {
            place = Some(a)
        }
        if t <= 0. {
            continue;
        }
        // The others step back.
        let back = if n == own { 0. } else { since };
        let a = a.shrink(tall * 0.03 * back);
        ui.opacity = page * t.min(1.) * (1. - gone) * lerp(0.55, 1., on.max(1. - first)) * (1. - 0.55 * back);
        ui.painter().shadow(a.translate(vec2(0., 12.)), 26., 30., Color::black(0.35));
        framed(ui, a, 26., |ui| story.tile(ui, a, s, on));
        ui.painter().stroke(a, 26., 1.5, Color::white(0.08 + 0.55 * on));
        if n == own && since > 0. {
            let page = ui.opacity;
            ui.opacity = page * smooth(since * 2. - 1.);
            let l = kit::Hand { face: 0, weight: Weight::Semibold }.fit(ui, story.name(), 20., 12., w + gap);
            ui.painter().text(vec2(a.center().x - l.size.x * 0.5, a.bottom() + 13.), &l, Color::WHITE);
            let about = kit::Hand { face: 0, weight: Weight::Medium }.fit(ui, story.about(), 14.5, 11., w * 1.5);
            ui.painter().text(vec2(a.center().x - about.size.x * 0.5, a.bottom() + 15. + l.size.y), &about, Color::white(0.65));
            ui.opacity = page
        }
    }
    ui.opacity = page;
    let hurry = hurry || ui.ctx.input.take_key(Key::Enter) || ui.ctx.input.take_key(Key::Space) || ui.ctx.input.take_key(Key::Right);
    let rested = found && walk(age - WALK.3, own).1;
    place.filter(|_| ui.enabled && (hurry || rested))
}
#[test]
fn everybody_has_a_story_of_their_own() {
    let of = |name: &str| Story::of(name, 2026);
    assert_eq!(of("timothee"), of("timothee"), "it stays the same");
    assert_ne!(of("timothee"), Story::of("timothee", 2027), "and changes with the year");
    let mut found = [0; 5];
    for n in 0..500 {
        found[of(&format!("listener{n}")) as usize] += 1
    }
    assert!(found.iter().all(|n| *n > 60), "{found:?}");
    for mine in 0..5 {
        assert_eq!(walk(60., mine), (mine, true));
        assert!(!walk(1., mine).1)
    }
}
impl Wrapped {
    fn begin(&mut self, story: Story, from: Option<Rect>, now: f64) {
        self.story = Some(story);
        self.grew = from.map(|f| (f, now));
        self.began = now + if from.is_some() { GROWS * 0.55 } else { 0. };
        (self.at, self.since, self.spent, self.was, self.from) = (0, self.began, 0., None, None)
    }
    fn front_art(&self) -> ImageSet {
        self.digest.songs.first().map(|s| self.all.songs[s.song as usize].art.clone()).unwrap_or_default()
    }
    fn card(&self, color: Option<u32>) -> Card {
        Card {
            kind: Kind::Recap(Box::new(recap(&self.all, &self.digest, self.mine))),
            title: my(self.period, self.today),
            names: "Nacre".into(),
            color: Color::hex(color.unwrap_or(0x8f7ab8)),
        }
    }
}
