//! The window of the launcher. Three drops of light circle together, and each
//! lights up when its check has passed. Then they draw closer, faster and
//! faster like a skater, and become one pearl. While the launcher works, the
//! pearl rolls along a string of light, and where it is shows how far it is.
use super::{
    patch::{self, Case, Found, Place, Progress},
    *,
};
use intro::swing;
use look::smooth;
use meter::{pearl, Tint, MINT, ROSE, SKY};
use std::sync::atomic::Ordering;

const SIZE: (f32, f32) = (560., 606.);
/// Shortest time between two checks, so each one can be read.
const PACE: f64 = 0.5;
/// How long the drops take to become the pearl.
const GATHER: f64 = 0.85;
const ORBIT: f32 = 56.;

enum News {
    Whole(Result<(), String>),
    Found(Option<Found>),
    Done(Result<PathBuf, String>),
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Phase {
    #[default]
    Checking,
    Ready,
    Working,
    Done,
    Failed,
}

#[derive(Default)]
struct Launcher {
    window: Option<Arc<Window>>,
    glow: Option<ImageId>,
    place: Option<Place>,
    rx: Option<mpsc::Receiver<News>>,
    progress: Arc<Progress>,
    phase: Phase,
    whole: Option<Result<(), String>>,
    found: Option<Option<Found>>,
    /// How many checks have been shown, and when the last one was.
    seen: usize,
    seen_at: f64,
    since: Option<f64>,
    now: f64,
    /// When the drops came out, when each one lit up and when they began to
    /// draw together.
    spread: f64,
    lit_at: [f64; 3],
    gather: Option<f64>,
    /// When the string was last struck.
    hit: f64,
    ended: f64,
    desktop: bool,
    error: String,
    /// Only shows what it would look like: nothing is read or changed.
    demo: Option<usize>,
}

/// The cases the demonstration goes through, one after the other.
const CASES: [Option<&str>; 4] = [None, Some("0.1.7"), Some(patch::BASE), Some("0.2.0")];

pub fn run_window(demo: bool) -> Result<(), String> {
    let place = if demo { None } else { Some(Place::here().map_err(|e| e.to_string())?) };
    run(
        Options {
            title: nacre::NAME.into(),
            icon: Some(chrome::app_icon()),
            size: SIZE,
            min_size: (SIZE.0 - 40., SIZE.1 - 20.),
            ..Default::default()
        },
        Launcher { place, desktop: true, demo: demo.then_some(0), ..Default::default() },
    )
}

/// Text in lines around the middle of `a`.
fn lines(ui: &mut Ui, a: Rect, s: &str, size: f32, c: Color) {
    let style = TextStyle::new(size).weight(Weight::Medium).wrap(a.width()).align(rust_glass::text::TextAlign::Center);
    let l = ui.layout_text(s, &style);
    ui.painter().text(vec2(a.left(), a.top().round()), &l, c);
}

/// Moves the progress like a real run does, without doing anything.
fn pretend(progress: &Progress, load: bool) {
    let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
    if load {
        progress.stage.store(1, Ordering::Relaxed);
        for n in 1..=90 {
            wait(40);
            let part = smooth(n as f32 / 90.);
            progress.load.bytes.store((part * patch::BASE_SIZE as f32) as _, Ordering::Relaxed);
        }
    }
    progress.stage.store(2, Ordering::Relaxed);
    wait(1300);
}

impl Launcher {
    fn case(&self) -> Case {
        patch::case(self.found.as_ref().and_then(|f| f.as_ref()))
    }

    /// Where a drop is at a time, and how near: 1 in front, -1 behind. The path
    /// is a function of time alone, so a trail is just where the drop was.
    fn orbit(&self, n: usize, t: f64) -> (Vec2, f32) {
        let part = |since: f64, long: f64| ((t - since) / long).clamp(0., 1.) as f32;
        let out = 1. - (1. - part(self.spread, 0.9)).powi(3);
        let g = self.gather.map_or(0., |at| part(at, GATHER));
        // They swing out a little first, then fall in faster and faster.
        let swell = (std::f32::consts::PI * (g / 0.5).min(1.)).sin().powi(2);
        let r = ORBIT * out * (1. + 0.12 * swell) * (1. - g.powf(2.8));
        let turn = 1.9 * (t - self.spread) as f32 + 6.4 * g.powf(2.5) + 2.2 * out;
        let (sin, cos) = (turn + n as f32 * std::f32::consts::TAU / 3.).sin_cos();
        let (x, y) = (cos * r, sin * r * 0.46);
        // The ring leans to one side.
        (vec2(x + 0.24 * y, y - 0.2 * x), sin)
    }

    /// Whether the drops are one.
    fn whole(&self) -> bool {
        self.gather.is_some_and(|at| self.now >= at + GATHER)
    }

    fn check(&mut self, now: f64) {
        (self.spread, self.gather, self.lit_at) = (now, None, [f64::MAX; 3]);
        self.seen_at = now + 0.35;
        (self.whole, self.found, self.seen) = (None, None, 0);
        self.phase = Phase::Checking;
        if let Some(n) = self.demo {
            let found = CASES[n % CASES.len()].map(|version| Found {
                exe: "Rustify.exe".into(),
                version: version.into(),
                nacre: None,
            });
            (self.whole, self.found) = (Some(Ok(())), Some(found));
        }
        let Some(place) = self.place.clone() else { return };
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(News::Whole(place.check()));
            let _ = tx.send(News::Found(place.find()));
        });
    }

    fn start(&mut self, ctx: &mut Context) {
        assert!(!cfg!(test), "UI tests must not patch anything");
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.progress = Default::default();
        self.phase = Phase::Working;
        self.hit = ctx.time;
        self.error.clear();
        let (progress, desktop) = (self.progress.clone(), self.desktop);
        let load = self.case() != Case::Same;
        ctx.set_focus(None);
        let Some(place) = self.place.clone() else {
            std::thread::spawn(move || {
                pretend(&progress, load);
                let _ = tx.send(News::Done(Ok(PathBuf::new())));
            });
            return;
        };
        std::thread::spawn(move || {
            let _ = tx.send(News::Done(place.apply(desktop, &progress)));
        });
    }

    fn fail(&mut self, error: String) {
        self.phase = Phase::Failed;
        self.error = error;
        if self.gather.is_none() {
            self.gather = Some(self.now);
            self.hit = self.now + GATHER;
        }
    }

    fn poll(&mut self, ctx: &mut Context) {
        let now = ctx.time;
        self.now = now;
        let news = self.rx.as_ref().map(|rx| rx.try_recv());
        match news {
            Some(Ok(News::Whole(result))) => self.whole = Some(result),
            Some(Ok(News::Found(found))) => {
                self.found = Some(found);
                self.rx = None;
            }
            Some(Ok(News::Done(result))) => {
                self.rx = None;
                let opened = result.and_then(|exe| match &self.place {
                    Some(place) => place.open(&exe, self.case() == Case::Patched).map_err(|_| tr("Installed. Couldn’t start Rustify. Try the Start menu.").into()),
                    None => Ok(()),
                });
                match opened {
                    Ok(()) => {
                        (self.phase, self.ended, self.hit) = (Phase::Done, now, now);
                    }
                    Err(e) => self.fail(e),
                }
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                self.rx = None;
                self.fail(tr("Setup stopped unexpectedly. Please try again.").into());
            }
            _ => (),
        }
        if self.phase == Phase::Checking && now - self.seen_at >= PACE {
            let there = match self.seen {
                0 => self.whole.is_some(),
                1 | 2 => self.found.is_some(),
                _ => true,
            };
            if self.seen == 0 && matches!(self.whole, Some(Err(_))) {
                let Some(Err(e)) = self.whole.clone() else { return };
                self.fail(e);
            } else if self.seen == 3 {
                if self.whole() {
                    self.phase = Phase::Ready;
                    self.hit = now;
                }
            } else if there {
                self.lit_at[self.seen] = now;
                self.seen += 1;
                self.seen_at = now;
                if self.seen == 3 {
                    self.gather = Some(now + 0.3);
                }
            }
        }
        if self.phase == Phase::Done && now - self.ended > 1.5 && !cfg!(test) {
            if let Some(n) = self.demo {
                if now - self.ended > 3. {
                    self.demo = Some(n + 1);
                    self.check(now);
                }
            } else {
                ctx.host_commands.push(HostCommand::Close);
            }
        }
    }

    /// The drops, the pearl and its string around `c`.
    fn scene(&mut self, ui: &mut Ui, c: Vec2) {
        let still = ui.ctx.theme.reduce_motion;
        let now = ui.ctx.time;
        let working = matches!(self.phase, Phase::Working | Phase::Done);
        let whole = self.whole();
        let loaded = self.progress.loaded().min(1.);
        let goal = match (self.phase, self.progress.stage.load(Ordering::Relaxed)) {
            (Phase::Done, _) => 1.,
            (Phase::Working, 1) => 0.04 + 0.72 * loaded,
            (Phase::Working, 2) => 0.84,
            (Phase::Working, _) => 0.,
            _ => 0.5,
        };
        let at = ui.ctx.animate(Id::new("roll"), goal, Tuning::new(0.55, 1.)).clamp(0., 1.);
        let taut = ui.ctx.animate_bool(Id::new("taut"), whole, Tuning::new(0.6, 1.)).clamp(0., 1.);
        let met = self.gather.is_some_and(|at| now >= at + 0.86 * GATHER);
        // It has momentum, so it may swell past its size for a moment.
        let born = ui.ctx.animate_bool(Id::new("born"), met, Tuning::new(0.34, if still { 1. } else { 0.68 })).max(0.);
        let lit: [f32; 3] = std::array::from_fn(|n| {
            ui.ctx.animate_bool(Id::new(("lit", n)), self.seen > n, Tuning::new(0.4, 1.)).clamp(0., 1.)
        });
        let half = 196.;
        let t = (now - self.hit) as f32;
        let wave = |x: f32| if still || taut < 1e-3 { 0. } else { 0.55 * taut * swing(x, t, half) };
        let x = half * 0.88 * (2. * at - 1.);
        let mut p = ui.painter();
        if taut > 0.01 {
            // Pieces this short cover each other evenly, so no beads show.
            let n = 320;
            let dot = |i: usize| half * taut * (2. * i as f32 / n as f32 - 1.);
            for i in 0..n {
                let (a, b) = (dot(i), dot(i + 1));
                let u = (i as f32 + 0.5) / n as f32;
                let passed = if working { smooth((x - a) / 14. + 0.5) } else { 1. };
                let hue = Color::gray(0.24).lerp(Tint::Pearl.at(u), passed);
                // It gets thinner towards its ends, like a string that is held.
                let width = 0.4 + 2.1 * smooth((0.5 - (u - 0.5).abs()) / 0.2);
                p.line(c + vec2(a, wave(a)), c + vec2(b, wave(b)), width, hue);
            }
        }
        if !whole || born < 0.98 {
            let gone = 1. - smooth((born - 0.2) / 0.6);
            let mut order: Vec<usize> = (0..3).collect();
            let shown = if still { self.spread + 1.2 } else { now };
            let near: Vec<f32> = (0..3).map(|n| self.orbit(n, shown).1).collect();
            order.sort_by(|a, b| near[*a].total_cmp(&near[*b]));
            for n in order {
                let hue = [ROSE, SKY, MINT][n];
                let lit = lit[n];
                let size = (9. + 1.8 * near[n]) * (0.8 + 0.2 * lit);
                let shine = (0.3 + 0.7 * lit) * gone;
                let place = |back: f64| c + self.orbit(n, shown - back).0;
                if !still {
                    let steps = 56;
                    let beat = 0.36 / steps as f64;
                    for k in (0..steps).rev() {
                        let left = 1. - k as f32 / steps as f32;
                        let (a, b) = (place(beat * (k + 1) as f64), place(beat * k as f64));
                        let width = 0.6 + (size - 3.) * left * left;
                        // Round ends lie over each other. Each piece is as
                        // clear as it takes for all to look like one stroke.
                        let long = (b - a).length();
                        let clear = 1. - 0.5 * left * left * shine;
                        p.line(a, b, width, hue.fade(1. - clear.powf(long / (long + width))));
                    }
                }
                let at = place(0.);
                let b = Rect::from_center_size(at, vec2(size, size));
                p.shadow(b.expand(2.), Corner::Capsule, 13., hue.fade(0.55 * lit * gone));
                p.fill(b, Corner::Capsule, hue.lerp(Color::WHITE, 0.4 * lit).fade(shine));
                // A ring runs off when its check has passed.
                let age = ((now - self.lit_at[n]) / 0.7) as f32;
                if (0. ..1.).contains(&age) && !still {
                    let wide = size + 26. * (1. - (1. - age).powi(3));
                    let ring = Rect::from_center_size(at, vec2(wide, wide));
                    p.stroke(ring, Corner::Capsule, 1.4, hue.fade(0.7 * (1. - age).powi(2) * gone));
                }
            }
        }
        if born > 0.01 {
            let at = c + vec2(x * taut, wave(x) * taut);
            let size = 20. * born;
            let flash = if whole && t >= 0. { (-3.4 * t).exp() } else { 0. };
            let glow = flash.max(born.min(1.) * (1. - taut) * 0.6);
            p.shadow(
                Rect::from_center_size(at, vec2(size, size) + vec2(46., 10.) * flash),
                Corner::Capsule,
                18. + 24. * glow,
                Tint::Pearl.at(at.x / (2. * c.x)).fade((0.25 + 0.4 * glow) * born.min(1.)),
            );
            pearl(&mut p, at, vec2(size, size), 1.4, born.min(1.));
        }
        drop(p);
        // Only what moves asks for the next picture.
        if !still && (!whole || t < 2.5 || working) {
            ui.ctx.request_repaint();
        } else if !still && ui.ctx.input.focused {
            ui.ctx.request_repaint_after(Duration::from_millis(33));
        }
    }

    fn words(&self) -> (String, String) {
        let base = [("version", patch::BASE)];
        let found = self.found.as_ref().and_then(|f| f.as_ref());
        let version = found.map_or("", |f| f.version.as_str());
        let two = [("version", version), ("base", patch::BASE)];
        let (a, b) = match (self.phase, self.case()) {
            (Phase::Checking, _) => (tr("A look at your Rustify").into(), tr("Nothing is changed before you say so.").into()),
            (Phase::Failed, _) => (tr("That didn’t work").into(), self.error.clone()),
            (Phase::Done, _) => (tr("Rustify opens now").into(), tr("A short tour waits for you inside.").into()),
            (Phase::Working, _) => (
                tr("Nacre Patcher moves in").into(),
                tr("Your music, account and settings stay as they are.").into(),
            ),
            (_, Case::Missing) => (
                tr("Rustify isn’t here yet").into(),
                tf("Rustify {version} is downloaded from its author’s page first, then Nacre Patcher is added.", &base),
            ),
            (_, Case::Older) => (
                tr("Rustify needs an update first").into(),
                tf("You have {version}. It becomes {base}, then Nacre Patcher is added.", &two),
            ),
            (_, Case::Same) => (
                tr("Rustify is ready for Nacre").into(),
                tr("It closes for a moment and opens again. The original is kept.").into(),
            ),
            (_, Case::Newer) => (
                tr("Your Rustify is newer").into(),
                tf("Nacre Patcher is made for {base}. Your {version} is kept, so you can go back to it.", &two),
            ),
            (_, Case::Patched) => (
                tr("Nacre Patcher is already here").into(),
                tr("You can put it in again. Your settings stay as they are.").into(),
            ),
        };
        (a, b)
    }

    fn rows(&mut self, ui: &mut Ui, a: Rect) {
        surface(ui, a, 22., 0.);
        let case = self.case();
        let found = self.found.as_ref().and_then(|f| f.as_ref());
        let stage = self.progress.stage.load(Ordering::Relaxed);
        let working = self.phase == Phase::Working;
        let done = self.phase == Phase::Done;
        let version = match (case, found) {
            (Case::Older | Case::Newer, Some(f)) if !done => format!("{} → {}", f.version, patch::BASE),
            _ => patch::BASE.into(),
        };
        let here = found.is_some() || done || working && stage >= 2;
        let rustify = if working && stage == 1 {
            tf("Downloading {pct} %", &[("pct", &format!("{:.0}", 100. * self.progress.loaded().min(1.)))])
        } else if here {
            tr("In place").into()
        } else {
            tr("Not installed").into()
        };
        let patch = match self.phase {
            Phase::Done => tr("In place"),
            Phase::Working if stage == 2 => tr("Moving in…"),
            Phase::Ready if case == Case::Patched => tr("In place"),
            _ => tr("Ready"),
        };
        // Label, what is known, whether that is known, and whether it is busy.
        let rows = [
            (tr("This launcher"), tr("Complete").to_owned(), self.seen > 0, false),
            ("Rustify", rustify, self.seen > 1, working && stage == 1),
            (tr("Version"), version, self.seen > 2, false),
            (nacre::NAME, patch.to_owned(), self.seen > 2 && self.phase != Phase::Checking, working && stage == 2),
        ];
        let step = a.height() / rows.len() as f32;
        for (i, (label, state, known, busy)) in rows.into_iter().enumerate() {
            let b = sub(a, 0., i as f32 * step, a.width(), step);
            let t = ui.ctx.animate_bool(Id::new(("row", i)), known, Tuning::new(0.4, 1.)).clamp(0., 1.);
            if i > 0 {
                ui.painter().fill(sub(b, 50., 0., b.width() - 68., 1.), 0., Color::white(0.06));
            }
            let c = vec2(b.left() + 27., b.center().y);
            // A ring stays open where something is still to be done.
            let ok = known
                && match i {
                    1 => here,
                    3 => done || case == Case::Patched && !working,
                    _ => true,
                };
            let ok = ui.ctx.animate_bool(Id::new(("ok", i)), ok && !busy, Tuning::new(0.35, 0.8)).max(0.);
            let time = (ui.ctx.time % 3600.) as f32;
            let mut p = ui.painter();
            if busy {
                p.arc(c, 7., 2.2, time * 5., 1.7, Color::white(0.1), Color::WHITE);
            } else if ok < 0.99 {
                p.stroke(Rect::from_center_size(c, vec2(13., 13.)), Corner::Capsule, 1.6, Color::white(0.22 * (1. - ok.min(1.))));
            }
            if ok > 0.01 {
                pearl(&mut p, c, vec2(12., 12.) * ok, 1., ok.min(1.));
            }
            drop(p);
            text(ui, sub(b, 50., 0., 200., step), label, 15., Weight::Semibold, WHITE.fade(0.5 + 0.5 * t));
            if t > 0.01 {
                let w = ui.ctx.measure(&state, 14., Weight::Medium).x + 2.;
                let off = 8. * (1. - t);
                text(ui, sub(b, b.width() - 20. - w + off, 0., w, step), &state, 14., Weight::Medium, MUTED.fade(t));
            }
        }
    }

    fn panel(&mut self, ui: &mut Ui, screen: Rect, t: f32) {
        let w = screen.width();
        let left = 30.;
        let wide = w - 2. * left;
        self.scene(ui, vec2((w * 0.5).round(), 112.));
        let (title, about) = self.words();
        let line = rect(left, 166., wide, 42.);
        let size = ui.ctx.measure(&title, 29., Weight::Bold).x.min(wide);
        let title_at = rect(line.center().x - size * 0.5, line.top(), size + 4., 42.);
        look::rising_title(ui, title_at, &title, 29., Weight::Bold, WHITE);
        let c = if self.phase == Phase::Failed { DANGER } else { MUTED };
        let age = look::entrance(ui.ctx, ("about", title.as_str()));
        lines(ui, rect(left + 26., 212., wide - 52., 44.), &about, 14.5, c.fade(smooth(age / 0.35)));
        self.rows(ui, rect(left, 274., wide, 184.));

        let ready = matches!(self.phase, Phase::Ready | Phase::Failed);
        let shown = ui.ctx.animate_bool(Id::new("buttons"), ready, Tuning::new(0.4, 1.)).clamp(0., 1.);
        if shown < 0.01 {
            return;
        }
        let base = ui.opacity;
        ui.opacity = base * shown * t;
        let enabled = ui.enabled;
        ui.enabled &= ready;
        let up = 10. * (1. - shown);
        if self.phase == Phase::Ready && self.case() == Case::Missing {
            ui.in_rect("desktop", rect(left + 4., 470. + up, wide, 30.), |ui| {
                ui.checkbox(&mut self.desktop, tr("Create a desktop shortcut"));
            });
        }
        let label = match (self.phase, self.case()) {
            (Phase::Failed, _) => tr("Try again"),
            (_, Case::Missing) => tr("Install both"),
            (_, Case::Older) => tr("Update and add Nacre"),
            (_, Case::Same) => tr("Add Nacre Patcher"),
            (_, Case::Newer) => tr("Continue"),
            (_, Case::Patched) => tr("Put it in again"),
        };
        let y = 516. + up;
        if nacre::button(ui, "cancel", rect(left, y, 140., 54.), tr("Cancel"), false) {
            ui.ctx.host_commands.push(HostCommand::Close);
        }
        if nacre::button(ui, "go", rect(left + 152., y, wide - 152., 54.), label, true) {
            // A damaged launcher or a changed computer: look again first.
            if self.phase == Phase::Failed {
                self.error.clear();
                let now = ui.ctx.time;
                self.check(now);
            } else {
                self.start(ui.ctx);
            }
        }
        ui.enabled = enabled;
        ui.opacity = base;
    }
}

impl App for Launcher {
    fn decorations(&self) -> bool {
        false
    }
    fn host_window(&mut self, window: Arc<Window>) {
        chrome::native_frame(&window, true);
        self.window = Some(window);
    }
    fn close_requested(&mut self, _: &mut Context) -> bool {
        self.phase != Phase::Working
    }
    fn setup(&mut self, ctx: &mut Context) {
        ctx.theme.dark = true;
        ctx.clear_color = look::BASE_BOTTOM;
        ctx.theme.body_size = 14.5;
        ctx.theme.accent = ACCENT;
        ctx.theme.focus_ring = true;
        ctx.quality = Quality::Reduced;
        self.glow = Some(glow(ctx));
        self.check(ctx.time);
    }
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        let now = ctx.time;
        let since = *self.since.get_or_insert_with(|| {
            (self.spread, self.seen_at) = (now, now + 0.6);
            now
        });
        self.poll(ctx);
        if self.rx.is_some() || self.phase == Phase::Checking || self.phase == Phase::Done {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        if self.phase != Phase::Working && ctx.input.take_key(Key::Escape) {
            ctx.host_commands.push(HostCommand::Close);
        }
        if let Some(g) = self.glow {
            background(ctx, g, look::GLOW);
        }
        let t = if ctx.theme.reduce_motion { 1. } else { stage::phase(now, since, 0.4) };
        let id = Id::new("launcher");
        let layer = ctx.layer(id, Order::Bar);
        let screen = ctx.screen;
        let mut ui = Ui::new(ctx, layer, id, screen);
        ui.opacity = t;
        self.panel(&mut ui, screen, t);
        drop(ui);
        if let Some(window) = &self.window {
            chrome::controls(ctx, window);
        }
    }
}

#[cfg(test)]
#[test]
#[ignore = "draws the launcher into RUSTIFY_SETUP_SHOTS"]
fn launcher_screens() {
    use rust_glass::{headless::Headless, input::Event as E};
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_SETUP_SHOTS").expect("RUSTIFY_SETUP_SHOTS"));
    let found = |v: &str, nacre: Option<&str>| Found { exe: "Rustify.exe".into(), version: v.into(), nacre: nacre.map(Into::into) };
    let (w, h) = (SIZE.0 as u32, SIZE.1 as u32);
    crate::i18n::set(crate::i18n::Language::from_locale(&std::env::var("RUSTIFY_SHOTS_LANG").unwrap_or_default()));
    for (name, found) in [
        ("film", None),
        ("missing", None),
        ("older", Some(found("0.1.7", None))),
        ("same", Some(found("0.1.8", None))),
        ("newer", Some(found("0.2.0", None))),
        ("patched", Some(found("0.1.8", Some("0.1.0")))),
    ] {
        let mut host = Headless::new(w, h, 1.).unwrap();
        let mut app = Launcher { desktop: true, ..Default::default() };
        let save = |h: &Headless, step: &str| {
            image::RgbaImage::from_raw(w, h.pixels().len() as u32 / 4 / w, h.pixels()).unwrap().save(dir.join(format!("launcher-{name}-{step}.png"))).unwrap();
        };
        let run = |host: &mut Headless, app: &mut Launcher, seconds: f32| {
            for _ in 0..(seconds * 60.) as usize {
                host.step(app, 1. / 60., &[]);
            }
        };
        app.setup(&mut host.ctx);
        host.step(&mut app, 0.016, &[E::Focus(true)]);
        (app.whole, app.found) = (Some(Ok(())), Some(found));
        if name == "film" {
            // For the README: from the checks to the end, 24 frames a second.
            for n in 0..264 {
                match n {
                    120 => (app.phase, app.hit) = (Phase::Working, host.ctx.time),
                    121..=180 => {
                        app.progress.stage.store(1, Ordering::Relaxed);
                        app.progress.load.bytes.store((n - 120) * patch::BASE_SIZE / 60, Ordering::Relaxed);
                    }
                    181..=203 => app.progress.stage.store(2, Ordering::Relaxed),
                    204 => (app.phase, app.ended, app.hit) = (Phase::Done, host.ctx.time, host.ctx.time),
                    _ => {}
                }
                run(&mut host, &mut app, 1. / 24. + 1e-4);
                save(&host, &format!("{n:03}"));
            }
            continue;
        }
        run(&mut host, &mut app, 1.3);
        save(&host, "check");
        run(&mut host, &mut app, 1.15);
        for n in 0..if name == "missing" { 24 } else { 0 } {
            run(&mut host, &mut app, 0.05);
            save(&host, &format!("orbit-{n:02}"));
        }
        run(&mut host, &mut app, 3.);
        assert!(app.phase == Phase::Ready && app.seen == 3);
        save(&host, "ready");
        if name != "missing" {
            continue;
        }
        app.phase = Phase::Working;
        app.hit = host.ctx.time;
        app.progress.stage.store(1, Ordering::Relaxed);
        app.progress.load.bytes.store(15_000_000, Ordering::Relaxed);
        run(&mut host, &mut app, 1.2);
        save(&host, "download");
        app.progress.stage.store(2, Ordering::Relaxed);
        run(&mut host, &mut app, 0.6);
        save(&host, "patch");
        (app.phase, app.ended, app.hit) = (Phase::Done, host.ctx.time, host.ctx.time);
        run(&mut host, &mut app, 0.5);
        save(&host, "done");
        app.fail(tr("This launcher is damaged. Download it again.").into());
        run(&mut host, &mut app, 1.);
        save(&host, "failed");
    }
}
