//! The tour after the launcher has put Nacre Patcher in: a ring of
//! mother-of-pearl goes from one thing to the next and a card says what it
//! does. At the end the launcher deletes itself.
use super::*;
use look::smooth;
use meter::{pearl, MINT, PEARL, ROSE, SKY};
use std::path::Path;

const CARD: f32 = 392.;
/// The line of small pearls that shows how far the tour is.
const DOT: f32 = 15.;

/// Where the things are the tour points at.
#[derive(Clone, Copy, Default)]
pub struct Marks {
    pub bar: Option<Rect>,
    pub buttons: Option<Rect>,
    pub volume: Option<Rect>,
    pub panes: Option<Rect>,
    pub nacre: Option<Rect>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stop {
    Hello,
    Bar,
    Buttons,
    Cover,
    Panes,
    Dock,
    Nacre,
    End,
}
const STOPS: [Stop; 8] = [Stop::Hello, Stop::Bar, Stop::Buttons, Stop::Cover, Stop::Panes, Stop::Dock, Stop::Nacre, Stop::End];

fn stops() -> impl Iterator<Item = Stop> {
    STOPS.into_iter().filter(|s| *s != Stop::Dock || dock::POSSIBLE)
}

#[derive(Default)]
pub struct Tour {
    at: usize,
    /// When this stop began.
    since: f64,
    began: Option<f64>,
    leaving: Option<f64>,
    skipped: bool,
    /// The launcher that brought the patch, deleted at the end.
    launcher: Option<PathBuf>,
    /// Its answer on the way, and then what became of it.
    rx: Option<mpsc::Receiver<Result<(), String>>>,
    gone: Option<Result<(), String>>,
}

impl Tour {
    /// `launcher` is deleted at the end. Without it this is just a tour.
    pub fn new(launcher: Option<PathBuf>) -> Self {
        Self { launcher, ..Default::default() }
    }
    fn stop(&self) -> Stop {
        stops().nth(self.at).unwrap_or(Stop::End)
    }
    fn go(&mut self, to: usize, now: f64) {
        self.at = to.min(stops().count() - 1);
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
            self.start_tour(welcome.launcher);
            if let Some(tour) = self.v.tour.as_mut().filter(|_| welcome.again) {
                (tour.at, tour.skipped) = (stops().count() - 1, true);
            }
        }
    }

    pub fn start_tour(&mut self, launcher: Option<PathBuf>) {
        self.v.expanded = false;
        self.v.pane = Pane::None;
        self.v.tour = Some(Tour::new(launcher));
    }

    /// What the tour points at, and where the corner of the ring comes from.
    fn mark(&self, stop: Stop) -> Option<Rect> {
        let m = &self.v.marks;
        match stop {
            Stop::Hello | Stop::End => None,
            Stop::Bar => m.bar,
            Stop::Buttons => match (m.buttons, m.volume) {
                (Some(a), _) => Some(a),
                (None, b) => b,
            },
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
        let (title, about) = match stop {
            Stop::Hello => (
                tr("Welcome to Nacre"),
                tr("Rustify has new motion, new designs and a small dock. This tour shows you around in a minute."),
            ),
            Stop::Bar => (
                tr("Your music draws this bar"),
                tr("It moves with the sound, from bass on the left to treble on the right. Drag it to move through the song."),
            ),
            Stop::Buttons => (
                tr("Buttons with a feel"),
                tr("Pause, skip, like and the volume answer your hand, and some of them the beat."),
            ),
            Stop::Cover => (tr("The big view"), tr("Click the cover to fill the window with the song, its lyrics and what comes next.")),
            Stop::Panes => (
                tr("Lyrics and what’s next"),
                tr("Lyrics light up word by word. The queue shows the songs that follow, and you can change their order."),
            ),
            Stop::Dock => (
                "Nacre Dock",
                tr("A small player at the top of the screen, over every other app. Move the pointer up there to open it, or press {keys} in a game."),
            ),
            Stop::Nacre => (
                tr("Make it yours"),
                tr("Designs, colors, cursor, dock and effects: all of it is changed on this page."),
            ),
            Stop::End if tour.launcher.is_none() => (
                tr("You’ve seen everything"),
                tr("You can play this tour again from the page of Nacre Patcher."),
            ),
            Stop::End => (
                if tour.skipped { tr("You’re all set") } else { tr("Great, you’ve seen everything") },
                tr("The launcher now uninstalls itself. There is nothing left for you to do."),
            ),
        };
        let keys = dock::KEYS.get(self.extra.dock.keys).map_or(dock::KEYS[0].0, |k| k.0);
        let about = about.replace("{keys}", keys);
        let w = CARD.min(screen.width() - 32.);
        let pad = 24.;
        let style = TextStyle::new(15.).wrap(w - 2. * pad);
        let layer = ctx.layer(Id::new("tour-scrim"), Order::Modal);
        let layout = Ui::new(ctx, layer, Id::new("tour-size"), screen).layout_text(&about, &style);
        let extra = match stop {
            Stop::Dock => 58.,
            Stop::End if tour.launcher.is_some() => 66.,
            _ => 0.,
        };
        let h = 84. + layout.size.y + extra + 24. + 46. + 20.;
        // Above what it speaks of, or below when there is no room.
        let place = if marked {
            let y = if goal.top() - 20. - h > 44. { goal.top() - 20. - h } else { goal.bottom() + 20. };
            vec2(goal.center().x - w * 0.5, y)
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
        let count = stops().count();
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
            look::rising_title(ui, line, title, 23., Weight::Bold, WHITE);
            ui.opacity = base * shown;
            let text_at = vec2(line.left(), (area.top() + 84.).round());
            ui.painter().text(text_at, &layout, MUTED.lerp(WHITE, 0.25));
            let below = text_at.y + layout.size.y + 14.;
            let slot = rect(line.left(), below, line.width(), extra - 14.);
            match stop {
                Stop::Dock => {
                    ui.painter().fill(slot, look::ROW, Color::white(0.07));
                    text(ui, sub(slot, 15., 0., slot.width() - 90., slot.height()), tr("Show the dock"), 15., Weight::Medium, WHITE);
                    let mut on = self.extra.dock.on;
                    let b = sub(slot, slot.width() - 66., slot.height() * 0.5 - 16., 56., 32.);
                    if ui.in_rect("dock", b, |ui| ui.add(switch(&mut on).scale(0.86))).changed() {
                        self.switch_dock(ui.ctx);
                    }
                }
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
