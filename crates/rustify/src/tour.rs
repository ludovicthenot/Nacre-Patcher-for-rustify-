//! The tour after the launcher has put Nacre Patcher in: a ring of
//! mother-of-pearl goes from one thing to the next and a card says what it
//! does. At the end the launcher deletes itself. Whoever had Nacre Patcher
//! before gets a short one with nothing but the news.
use super::*;
use look::smooth;
use meter::{pearl, MINT, PEARL, ROSE, SKY};
use std::path::Path;

const CARD: f32 = 392.;
/// The line of small pearls that shows how far the tour is.
const DOT: f32 = 15.;
/// How long a theme and a bar stay in their picture, in seconds.
const SHOWN: f32 = 2.6;
/// The bars from here on are new in this version.
const NEW_BARS: usize = meter::BLOSSOM;
/// Megabytes in the RAM without Nacre Patcher and with it, on the same Rustify
/// after the same walk through 150 covers. Measured, so measure again before
/// changing them.
const MEMORY: [(&str, f32, f32); 2] = [("After 5 minutes of rest", 398., 250.), ("Minimized for a while", 235., 3.)];
/// What the Rustify below brought. Goes with the version it is built on. In a small window the last ones
/// are left out.
const RUSTIFY: [(Icon, &str, &str); 5] = [
    (Icon::Palette, "Three looks", "Liquid Glass, Spotify, and now Apple Music"),
    (Icon::People, "Listening activity", "What the people you follow are playing"),
    (Icon::Metronome, "Another tempo, another key", "Any song faster or slower, higher or lower"),
    (Icon::Transition, "Mix", "Songs blend into each other on the beat"),
    (Icon::DownloadCircle, "Offline", "Playlists and albums without a connection"),
];

/// Where the things are the tour points at.
#[derive(Clone, Copy, Default)]
pub struct Marks {
    pub bar: Option<Rect>,
    pub panes: Option<Rect>,
    /// All ways to a page together, and two of them alone.
    pub places: Option<Rect>,
    pub themes: Option<Rect>,
    pub nacre: Option<Rect>,
}
impl Marks {
    /// The way to `route` is in `b`. `come` is how far it is there.
    pub fn place(&mut self, route: &Route, b: Rect, come: f32) {
        if come < 0.5 {
            return;
        }
        match route {
            Route::Themes => self.themes = Some(b),
            Route::Nacre => self.nacre = Some(b),
            _ => (),
        }
        self.places = Some(self.places.map_or(b, |all| all.union(b)));
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stop {
    Hello,
    Rustify,
    Places,
    Search,
    Bar,
    Cover,
    Panes,
    Themes,
    Bars,
    Dock,
    Light,
    Nacre,
    End,
}
/// What is where, for the first time.
const FIRST: [Stop; 12] = {
    use Stop::*;
    [Hello, Rustify, Places, Search, Bar, Cover, Panes, Themes, Dock, Light, Nacre, End]
};
/// Only what is new, for somebody who knows the way.
const NEWS: [Stop; 6] = [Stop::Hello, Stop::Rustify, Stop::Themes, Stop::Bars, Stop::Light, Stop::End];

#[derive(Default)]
pub struct Tour {
    at: usize,
    /// When this stop began.
    since: f64,
    began: Option<f64>,
    leaving: Option<f64>,
    skipped: bool,
    /// Nacre Patcher was there before.
    news: bool,
    /// Whether it speaks of the new Rustify.
    rustify: bool,
    /// The launcher that brought the patch, deleted at the end.
    launcher: Option<PathBuf>,
    /// Its answer on the way, and then what became of it.
    rx: Option<mpsc::Receiver<Result<(), String>>>,
    gone: Option<Result<(), String>>,
}

impl Tour {
    fn stops(&self) -> impl Iterator<Item = Stop> {
        let (all, rustify) = (if self.news { &NEWS[..] } else { &FIRST[..] }, self.rustify);
        all.iter().copied().filter(move |s| match s {
            Stop::Dock => dock::POSSIBLE,
            Stop::Rustify => rustify,
            // The small player of that look has a plain line.
            Stop::Bar => !css::apple(),
            _ => true,
        })
    }
    fn stop(&self) -> Stop {
        self.stops().nth(self.at).unwrap_or(Stop::End)
    }
    fn go(&mut self, to: usize, now: f64) {
        self.at = to.min(self.stops().count() - 1);
        self.since = now;
    }
}

fn delete(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    return setup::patch::remove_launcher(path);
    #[cfg(not(windows))]
    Err(path.display().to_string())
}

impl Desk {
    /// Rustify has a window with its own news. With a tour on its way they are a part of that, so that
    /// there are not two of them in a row.
    pub fn news_in_the_tour(&mut self) {
        if self.v.welcome.is_some() && self.news.as_ref().is_some_and(|n| !n.visible()) {
            self.news = None;
            self.v.rustify_new = true;
        }
    }
    /// Starts the tour a moment after the app is there for the first time.
    fn tour_wanted(&mut self, now: f64) {
        if self.v.tour.is_some() || self.v.welcome.is_none() {
            return;
        }
        let calm = matches!(self.route, Route::Home(_))
            && self.pages.contains_key(&self.route)
            && self.v.loading_done.is_none()
            && self.news.is_none()
            && !self.v.expanded
            && self.v.menu.is_none();
        if !calm {
            self.v.tour_at = None;
        } else if now - *self.v.tour_at.get_or_insert(now) > 1.3 {
            let welcome = self.v.welcome.take().unwrap_or_default();
            self.start_tour(welcome.launcher, welcome.again);
        }
    }

    /// `launcher` is deleted at the end. With `news` it only tells what has changed.
    pub fn start_tour(&mut self, launcher: Option<PathBuf>, news: bool) {
        self.v.expanded = false;
        self.v.pane = Pane::None;
        let rustify = news || self.v.rustify_new;
        self.v.tour = Some(Tour { launcher, news, rustify, ..Default::default() });
    }

    /// What the tour points at, and where the corner of the ring comes from.
    fn mark(&self, stop: Stop) -> Option<Rect> {
        let m = &self.v.marks;
        match stop {
            Stop::Hello | Stop::Rustify | Stop::Light | Stop::End => None,
            Stop::Places => m.places,
            Stop::Search => Some(self.v.search_rect),
            Stop::Bar | Stop::Bars => m.bar,
            // Without a way of their own they are switched on where Nacre is.
            Stop::Themes => m.themes.or(m.nacre),
            Stop::Cover => Some(self.v.bar_cover),
            Stop::Panes => m.panes,
            Stop::Dock => self.v.player_more,
            Stop::Nacre => m.nacre,
        }
        .filter(|r| r.is_positive())
    }

    pub fn tour(&mut self, ctx: &mut Context) {
        let now = ctx.time;
        self.tour_wanted(now);
        let Some(mut tour) = self.v.tour.take() else { return };
        ctx.request_repaint_after(Duration::from_millis(33));
        let still = ctx.theme.reduce_motion || self.extra.reduce;
        let first = tour.began.is_none();
        let began = *tour.began.get_or_insert(now);
        if first {
            tour.since = now;
        }
        let mut t = if still { 1. } else { stage::phase(now, began, 0.42) };
        if let Some(at) = tour.leaving {
            t = if still { 0. } else { 1. - stage::phase(now, at, 0.3) };
            if t <= 0.001 {
                // The next start is an ordinary one.
                nacre::forget_welcome();
                if std::mem::take(&mut self.v.rustify_new) {
                    updater::News::told()
                }
                ctx.request_repaint();
                return;
            }
        }
        let stop = tour.stop();
        let age = (now - tour.since) as f32;
        if t < 1. || age < 1.2 {
            ctx.request_repaint();
        }
        self.launcher_leaves(&mut tour, stop, age);

        let screen = ctx.screen;
        let top = if cfg!(windows) { 36. } else { 0. };
        let mark = self.mark(stop);
        let lit = ctx.animate_bool(Id::new("tour-lit"), mark.is_some(), Tuning::new(0.4, 1.)).clamp(0., 1.);
        let goal = mark.map(|r| r.expand2(vec2(9., 7.)));
        // Without a target the ring closes where it was.
        let kept = Id::new("tour-last");
        let last = |ctx: &mut Context, r: Rect| {
            ctx.set(kept.with("x"), r.center().x);
            ctx.set(kept.with("y"), r.center().y);
        };
        let goal = match goal {
            Some(r) => {
                last(ctx, r);
                r
            }
            None if first => Rect::from_center_size(screen.center(), Vec2::ZERO),
            None => Rect::from_center_size(vec2(ctx.get(kept.with("x")), ctx.get(kept.with("y"))), vec2(8., 8.)),
        };
        // It goes from one thing to the next, but the first time it opens where
        // it is needed.
        let glide = Tuning::new(0.5, 1.);
        let [x, y, w, h] = [goal.center().x, goal.center().y, goal.width(), goal.height()].map({
            let mut n = 0;
            let ctx = &mut *ctx;
            move |v| {
                n += 1;
                let id = Id::new(("tour-ring", n));
                if mark.is_some() && lit < 0.05 {
                    let v = if n > 2 { v * 0.8 } else { v };
                    ctx.set(id, rust_glass::animation::Spring::new(v));
                }
                ctx.animate(id, v, glide)
            }
        });
        let (c, size) = (vec2(x, y), vec2(w, h));
        let hole = Rect::from_center_size(c, vec2(size.x.max(0.), size.y.max(0.)));
        let corner = 24f32.min(hole.height() * 0.5).min(hole.width() * 0.5);

        let layer = ctx.layer(Id::new("tour-scrim"), Order::Modal);
        let body = sub(screen, 0., top, screen.width(), screen.height() - top);
        // Nothing below answers until the tour is over.
        ctx.interact(Id::new("tour-block"), body, screen, layer, Sense::Click);
        let mut p = ctx.painter(layer, screen);
        let mask = p.add_mask(hole, corner, true, Default::default());
        p.with_mask(if lit > 0.01 { mask } else { 0 }, |p| p.fill(screen, 0., Color::black(0.6 * t)));
        if lit > 0.01 {
            let a = lit * t;
            p.shadow(hole.expand(2.), corner + 2., 22., SKY.fade(0.28 * a));
            // The ring opens a little when it arrives, like light on a shell.
            let open = 1. + 5. * (-5. * (age - 0.3).max(0.)).exp() * smooth(age / 0.3);
            for (hue, off) in [(ROSE, vec2(-0.9, -0.6)), (SKY, vec2(0.9, 0.7)), (MINT, vec2(0.4, -0.9))] {
                p.stroke(hole.expand(1.5).translate(off * open), corner + 1.5, 2., hue.fade(0.8 * a));
            }
            p.stroke(hole.expand(1.5), corner + 1.5, 1.6, PEARL.fade(a));
        }
        drop(p);
        self.tour_card(ctx, &mut tour, stop, goal, mark.is_some(), t, age, still);
        self.v.tour = Some(tour);
    }

    /// Deletes the launcher once the last card can be read.
    fn launcher_leaves(&mut self, tour: &mut Tour, stop: Stop, age: f32) {
        if stop == Stop::End && age > 1.1 && tour.rx.is_none() && tour.gone.is_none() {
            if let Some(path) = tour.launcher.clone() {
                let (tx, rx) = mpsc::channel();
                tour.rx = Some(rx);
                std::thread::spawn(move || {
                    let _ = tx.send(delete(&path));
                });
            }
        }
        // It is there long enough to be seen.
        if age > 2.2 {
            if let Some(result) = tour.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
                tour.gone = Some(result);
                tour.rx = None;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn tour_card(&mut self, ctx: &mut Context, tour: &mut Tour, stop: Stop, goal: Rect, marked: bool, t: f32, age: f32, still: bool) {
        let now = ctx.time;
        let screen = ctx.screen;
        let hello = tf("Nacre {version} is here", &[("version", nacre::VERSION)]);
        let rustify = tf("Now on Rustify {version}", &[("version", updater::CURRENT_VERSION)]);
        let search = self.extra.shortcuts.label(shortcuts::Action::Search);
        let (title, about) = match stop {
            Stop::Hello if tour.news => (hello.as_str(), tr("You know your way around, so this is only what’s new.")),
            Stop::Hello => (
                tr("Welcome to Nacre"),
                tr("Rustify plays your Spotify in a small, fast app. Nacre adds motion, designs and a dock of its own. This tour shows you what is where."),
            ),
            Stop::Rustify => (rustify.as_str(), tr("Rustify itself is new as well. It speaks 39 languages now, and it brings this:")),
            Stop::Places => (tr("Where everything is"), tr("Home, your library, recents, local files, the settings: every page opens from here.")),
            Stop::Search if search.is_empty() => (tr("Find anything"), tr("Songs, artists, albums and playlists.")),
            Stop::Search => (tr("Find anything"), tr("Songs, artists, albums and playlists. {keys} brings you here from every page.")),
            Stop::Bar => (
                tr("Your music draws this bar"),
                tr("It moves with the sound, from bass on the left to treble on the right. Drag it to move through the song."),
            ),
            Stop::Cover => (tr("The big view"), tr("Click the cover to fill the window with the song, its lyrics and what comes next.")),
            Stop::Panes => (
                tr("Lyrics and what’s next"),
                tr("Lyrics light up word by word. The queue shows the songs that follow, and you can change their order."),
            ),
            Stop::Themes => (
                if tour.news { tr("Seven new themes") } else { tr("Themes, if you like") },
                tr("Seven come with Nacre, each with a layout of its own. Switch them on or off here, or later on the page of Nacre Patcher."),
            ),
            Stop::Bars => (tr("Seven new bars"), tr("There are 33 now, and all of them move with the music. Pick yours on the page of Nacre Patcher.")),
            Stop::Light => (tr("Light on your PC"), tr("Nacre clears away what you haven’t used for a while and stops drawing when nobody looks.")),
            Stop::Dock => (
                "Nacre Dock",
                tr("A small player at the top of the screen, over every other app. Move the pointer up there to open it, or press {keys} in a game."),
            ),
            Stop::Nacre => (
                tr("Make it yours"),
                tr("Designs, colors, cursor, dock and effects: all of it is changed on this page."),
            ),
            Stop::End => (
                match (tour.skipped, tour.news) {
                    (true, _) => tr("You’re all set"),
                    (_, true) => tr("That’s all that’s new"),
                    _ => tr("You’ve seen everything"),
                },
                if tour.launcher.is_some() {
                    tr("The launcher now uninstalls itself. There is nothing left for you to do.")
                } else {
                    tr("You can play this tour again from the page of Nacre Patcher.")
                },
            ),
        };
        let keys = dock::KEYS.get(self.extra.dock.keys).map_or(dock::KEYS[0].0, |k| k.0);
        let about = about.replace("{keys}", if stop == Stop::Search { &search } else { keys });
        let w = CARD.min(screen.width() - 32.);
        let pad = 24.;
        let style = TextStyle::new(15.).wrap(w - 2. * pad);
        let layer = ctx.layer(Id::new("tour-scrim"), Order::Modal);
        let layout = Ui::new(ctx, layer, Id::new("tour-size"), screen).layout_text(&about, &style);
        // Everything but what is in between, and the most that has room there.
        let bare = 84. + layout.size.y + 24. + 46. + 20.;
        let most = screen.height() - 60. - bare;
        let extra = match stop {
            Stop::Dock => 58.,
            Stop::Rustify => 14. + ((most - 14.) / 48.).floor().clamp(2., RUSTIFY.len() as f32) * 48.,
            Stop::Themes => (14. + (w - 2. * pad) * 0.6 + 58.).min(most),
            Stop::Bars => 14. + 104.,
            Stop::Light => 14. + 212f32.min(most - 14.),
            Stop::End if tour.launcher.is_some() => 66.,
            _ => 0.,
        };
        let h = bare + extra;
        // Above what it speaks of, or wherever else beside it there is room.
        let place = if marked {
            let mid = goal.center() - vec2(w, h) * 0.5;
            let ways = [
                (goal.top() - 20. - h > 44., vec2(mid.x, goal.top() - 20. - h)),
                (goal.bottom() + 20. + h < screen.height() - 16., vec2(mid.x, goal.bottom() + 20.)),
                (goal.right() + 20. + w < screen.width() - 16., vec2(goal.right() + 20., mid.y)),
                (goal.left() - 20. - w > 16., vec2(goal.left() - 20. - w, mid.y)),
            ];
            ways.into_iter().find(|w| w.0).map_or(ways[1].1, |w| w.1)
        } else {
            screen.center() - vec2(w, h) * 0.5
        };
        let place = vec2(
            place.x.clamp(16., (screen.width() - w - 16.).max(16.)),
            place.y.clamp(44., (screen.height() - h - 16.).max(44.)),
        );
        let glide = Tuning::new(0.5, 1.);
        let at = ctx.animate_vec2(Id::new("tour-card"), place, glide).value();
        let height = ctx.animate(Id::new("tour-card-h"), h, glide);
        let area = rect(at.x, at.y + 16. * (1. - t), w, height);
        let count = tour.stops().count();
        let dot = ctx.animate(Id::new("tour-dot"), tour.at as f32, Tuning::new(0.45, 0.82));
        let shown = if still { 1. } else { smooth((age - 0.08) / 0.32) };
        let mut to = None;
        let open = tour.leaving.is_none();
        Panel::new("tour", area).corner(30.).padding(0.).presence(t).order(Order::Popup).show(ctx, |ui| {
            ui.enabled &= open;
            let base = ui.opacity;
            let mut p = ui.painter();
            let y = area.top() + 29.;
            for i in 0..count {
                let c = vec2(area.left() + pad + 4. + i as f32 * DOT, y);
                let passed = smooth(dot - i as f32 + 0.5);
                p.fill(Rect::from_center_size(c, vec2(5., 5.)), Corner::Capsule, Color::white(0.2 + 0.35 * passed));
            }
            let speed = (dot - tour.at as f32).abs().min(1.);
            pearl(&mut p, vec2(area.left() + pad + 4. + dot * DOT, y), vec2(9. + 5. * speed, 9. - 1.5 * speed), 1., 1.);
            drop(p);
            let line = rect(area.left() + pad, area.top() + 44., w - 2. * pad, 34.);
            // The first card has a button for it, and the last one nothing to skip.
            if tour.at > 0 && tour.at + 1 < count {
                let label = tr("Skip");
                let wide = ui.ctx.measure(label, 13., Weight::Medium).x;
                let b = rect(line.right() - wide - 8., y - 14., wide + 16., 28.);
                let (r, h) = hit(ui, "skip", b, label);
                text(ui, sub(b, 8., 0., wide + 4., 28.), label, 13., Weight::Medium, MUTED.lerp(WHITE, h));
                if r.clicked() {
                    to = Some(usize::MAX);
                }
            }
            look::rising_title(ui, line, title, 23., Weight::Bold, WHITE);
            ui.opacity = base * shown;
            let text_at = vec2(line.left(), (area.top() + 84.).round());
            ui.painter().text(text_at, &layout, MUTED.lerp(WHITE, 0.25));
            let below = text_at.y + layout.size.y + 14.;
            let slot = rect(line.left(), below, line.width(), extra - 14.);
            match stop {
                Stop::Dock => {
                    if switch(ui, "dock", slot, tr("Show the dock"), self.extra.dock.on) {
                        self.switch_dock(ui.ctx);
                    }
                }
                Stop::Themes => {
                    let pic = Rect { max: slot.max - vec2(0., 58.), ..slot };
                    self.themes_in_turn(ui, pic, age, still);
                    let on = self.extra.themes;
                    if switch(ui, "themes", Rect { min: vec2(slot.left(), slot.bottom() - 44.), ..slot }, tr("Show the themes"), on) {
                        self.switch_themes(ui.ctx, !on);
                    }
                }
                Stop::Bars => self.new_bars(ui, slot, age),
                Stop::Rustify => {
                    for (n, (icon, name, what)) in RUSTIFY.into_iter().take((slot.height() / 48.).round() as usize).enumerate() {
                        let t = if still { 1. } else { smooth((age - 0.16 - 0.07 * n as f32) / 0.42) };
                        ui.opacity = base * shown * t;
                        let b = sub(slot, 0., n as f32 * 48. + 10. * (1. - t), slot.width(), 48.);
                        let c = vec2(b.left() + 18., b.center().y);
                        ui.painter().fill(Rect::from_center_size(c, Vec2::splat(36.)), 12., Color::white(0.08));
                        // Each acts once when it is there.
                        let there = age - 0.45 - 0.16 * n as f32;
                        let id = ui.make_id(("rustify", n));
                        gesture::alive(ui, id, false, if there < 0. || still { f32::INFINITY } else { there }, c, 18., icon, PEARL);
                        text(ui, sub(b, 50., 5., b.width() - 50., 20.), tr(name), 14.5, Weight::Semibold, WHITE);
                        text(ui, sub(b, 50., 24., b.width() - 50., 18.), tr(what), 13., Weight::Regular, MUTED);
                    }
                }
                Stop::Light => light_figures(ui, slot, age, still),
                Stop::End if tour.launcher.is_some() => launcher_tile(ui, slot, tour, still),
                _ => (),
            }
            ui.opacity = base;
            let y = area.bottom() - 20. - 46.;
            let left = line.left();
            let end = tour.at + 1 == count;
            let (back, next) = match stop {
                Stop::Hello => (Some(tr("Skip")), tr("Show me")),
                Stop::End => (None, tr("Done")),
                _ => (Some(tr("Back")), tr("Next")),
            };
            let small = 112.;
            if let Some(label) = back {
                if nacre::button(ui, "back", rect(left, y, small, 46.), label, false) {
                    to = Some(if stop == Stop::Hello { usize::MAX } else { tour.at - 1 });
                }
            }
            let x = if back.is_some() { left + small + 10. } else { left };
            // While the launcher is still going, the end waits for it.
            let wait = end && tour.launcher.is_some() && tour.gone.is_none();
            let was = ui.enabled;
            ui.enabled &= !wait;
            ui.opacity = base * ui.ctx.animate(Id::new("tour-next"), if wait { 0.45 } else { 1. }, Tuning::new(0.3, 1.));
            let keys = ui.ctx.input.take_key(Key::Enter) || ui.ctx.input.take_key(Key::Right);
            if (nacre::button(ui, "next", rect(x, y, line.right() - x, 46.), next, true) || keys) && !wait && open {
                to = Some(tour.at + 1);
            }
            ui.enabled = was;
            ui.opacity = base;
            if ui.ctx.input.take_key(Key::Left) && open && tour.at > 0 && !end {
                to = Some(tour.at - 1);
            }
            if ui.ctx.input.take_key(Key::Escape) && open && !wait {
                to = Some(usize::MAX);
            }
            if end && to.is_some() {
                to = None;
                tour.leaving = Some(now);
            }
        });
        match to {
            Some(usize::MAX) => {
                tour.skipped = true;
                tour.go(count - 1, now);
            }
            Some(n) => tour.go(n, now),
            None => (),
        }
        if to.is_some() {
            ctx.request_repaint();
        }
    }
}

impl Desk {
    /// The themes of Nacre Patcher in `a`, one after the other.
    fn themes_in_turn(&mut self, ui: &mut Ui, a: Rect, age: f32, still: bool) {
        let (n, part) = ((age / SHOWN) as usize, age % SHOWN);
        let base = ui.opacity;
        let come = if still || n == 0 { 1. } else { smooth(part / 0.5) };
        // The one before lies below until this one is there.
        let below = (come < 1.).then(|| (n - 1, 1.));
        for (n, shown) in below.into_iter().chain([(n, come)]) {
            let Some((name, colors, skin)) = self.our_theme(n) else { continue };
            ui.opacity = base * shown;
            let (song, life) = ((age / SHOWN * 0.4).fract(), if still { 0. } else { 1. });
            ui.scope_id(Id::new(("tour-theme", n)), |ui| miniature::draw(ui, a, colors, skin, song, life));
            let w = ui.ctx.measure(&name, 13., Weight::Semibold).x + 22.;
            let b = rect(a.left() + 10., a.bottom() - 36., w, 26.);
            ui.painter().fill(b, Corner::Capsule, Color::black(0.62));
            center(ui, b, &name, 13., Weight::Semibold, WHITE);
        }
        ui.opacity = base;
        ui.painter().stroke(a, 10., 1., Color::white(0.1));
        if !still {
            ui.ctx.request_repaint();
        }
    }
    /// The bars that came with this version. One turns into the next.
    fn new_bars(&mut self, ui: &mut Ui, a: Rect, age: f32) {
        let names = meter::names();
        let shape = NEW_BARS + (age / SHOWN) as usize % (names.len() - NEW_BARS);
        ui.painter().fill(a, look::TILE, Color::white(0.05));
        center(ui, sub(a, 0., a.height() - 30., a.width(), 20.), names[shape], 13., Weight::Medium, MUTED);
        self.try_bar(ui, "tour-bar", rect(a.left() + 40., a.top() + 46., a.width() - 80., 3.8), a, shape, false);
        ui.ctx.request_repaint();
    }
}

/// A line with a switch at its end. Returns whether it was used.
fn switch(ui: &mut Ui, key: &str, a: Rect, label: &str, mut on: bool) -> bool {
    ui.painter().fill(a, look::ROW, Color::white(0.07));
    text(ui, sub(a, 15., 0., a.width() - 90., a.height()), label, 15., Weight::Medium, WHITE);
    let b = sub(a, a.width() - 66., a.height() * 0.5 - 16., 56., 32.);
    ui.in_rect(key, b, |ui| ui.add(toggle(&mut on).scale(0.86))).changed()
}

/// What Rustify takes without Nacre Patcher and with it.
fn light_figures(ui: &mut Ui, a: Rect, age: f32, still: bool) {
    let sides = [tr("Rustify alone"), tr("With Nacre")];
    let lead = sides.iter().map(|s| ui.ctx.measure(s, 12.5, Weight::Medium).x).fold(0., f32::max).min(a.width() * 0.4) + 12.;
    let room = a.width() - lead - 62.;
    let most = MEMORY.iter().fold(1f32, |m, x| m.max(x.1));
    let mut y = 0.;
    for (n, (when, alone, with)) in MEMORY.into_iter().enumerate() {
        text(ui, sub(a, 0., y, a.width(), 20.), tr(when), 13.5, Weight::Semibold, WHITE);
        for (side, mb) in [alone, with].into_iter().enumerate() {
            let b = sub(a, 0., y + 22. + side as f32 * 19., a.width(), 18.);
            // The bar of Nacre first shows what it was, and then lets go of it.
            let begin = 0.25 + 0.15 * n as f32;
            let t = if still { 1. } else { smooth((age - begin) / 0.6) };
            let less = if still { 1. } else { smooth((age - begin - 0.75) / 0.8) };
            let now = if side == 0 { mb } else { alone + (mb - alone) * less } * t;
            let line = rect(b.left() + lead, b.center().y - 4., (room * now / most).max(8.), 8.);
            text(ui, sub(b, 0., 0., lead - 8., 18.), sides[side], 12.5, Weight::Medium, if side == 0 { MUTED } else { WHITE });
            let mut p = ui.painter();
            if side == 0 {
                p.fill(line, Corner::Capsule, Color::white(0.28));
            } else {
                p.gradient(line, Corner::Capsule, SKY, MINT, vec2(1., 0.));
            }
            drop(p);
            text(ui, rect(line.right() + 8., b.top(), 58., 18.), &tf("{size} MB", &[("size", &format!("{now:.0}"))]), 12.5, Weight::Semibold, if side == 0 { MUTED } else { WHITE });
        }
        y += 70.;
    }
    let tile = sub(a, 0., y + 2., a.width(), 44.);
    ui.painter().fill(tile, look::ROW, Color::white(0.06));
    ui.painter().icon(vec2(tile.left() + 22., tile.center().y), 17., Icon::Moon, PEARL);
    let l = clamp(ui, tr("Behind other windows it needs about 1% of one processor core."), 13., Weight::Medium, tile.width() - 54., 2);
    ui.painter().text(vec2(tile.left() + 42., tile.center().y - l.size.y * 0.5), &l, WHITE);
    text(ui, sub(a, 0., y + 52., a.width(), 18.), tr("Measured on one PC, with 150 covers loaded."), 12., Weight::Regular, look::FAINT);
}

/// The launcher on its way out: its pearl spins, then it is gone.
fn launcher_tile(ui: &mut Ui, a: Rect, tour: &Tour, still: bool) {
    let done = tour.gone.is_some();
    let t = ui.ctx.animate_bool(Id::new("tour-gone"), done, Tuning::new(0.45, 1.)).clamp(0., 1.);
    let time = (ui.ctx.time % 3600.) as f32;
    let c = vec2(a.left() + 26., a.center().y);
    let failed = matches!(tour.gone, Some(Err(_)));
    if !done && !still {
        ui.ctx.request_repaint();
    }
    let mut p = ui.painter();
    p.fill(a, look::ROW, Color::white(0.07));
    if t < 1. {
        let turn = if still { 0. } else { time * 5. };
        p.arc(c, 12. - 5. * t, 2.2, turn, 2.2, Color::TRANSPARENT, PEARL.fade(1. - t));
        pearl(&mut p, c, vec2(10., 10.) * (1. - t), 1., 1. - t);
    }
    if t > 0.01 {
        let (icon, hue) = if failed { (Icon::Warning, DANGER) } else { (Icon::Check, MINT) };
        p.icon(c, 20. * t, icon, hue.fade(t));
    }
    drop(p);
    let name = tour.launcher.as_deref().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let state = match &tour.gone {
        None => tf("Removing {file}…", &[("file", &name)]),
        Some(Ok(())) => tr("The launcher is gone").into(),
        Some(Err(_)) => tf("{file} is still in use. You can delete it yourself.", &[("file", &name)]),
    };
    text(ui, sub(a, 50., 0., a.width() - 62., a.height()), &state, 14.5, Weight::Medium, WHITE);
}
