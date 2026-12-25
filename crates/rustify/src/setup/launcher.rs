//! The window of the launcher. Rustify stands in the middle, and mother-of-pearl
//! grows around it in thin layers, the way a shell makes a pearl. Every check
//! that has passed closes one layer. While the launcher works, the layers grow
//! again, and how far they are is how far the work is.
use super::{
    patch::{self, Case, Found, Mine, Place, Progress},
    *,
};
use look::smooth;
use me::hue;
use meter::{pearl, Tint};
use rust_glass::paint::{Feather, Knot, Painter};
use std::{f32::consts::TAU, sync::atomic::Ordering};

const SIZE: (f32, f32) = (560., 616.);
/// Shortest time between two checks, so each one can be read.
const PACE: f64 = 0.55;
/// How long the look at the newest release may keep somebody waiting.
const PATIENCE: f64 = 5.;
/// Width of the logo in the middle, and how far the layers are from there.
const TILE: f32 = 62.;
const LAYERS: [f32; 3] = [45., 57.5, 69.];
/// The light behind it is that of the logo.
const GLOW: u32 = 0x4a2f9c;
/// The newest version when it is newer than this launcher.
type Newest = Result<Option<String>, String>;

enum News {
    Whole(Result<(), String>),
    Found(Option<Found>),
    Newest(Newest),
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
    newest: Option<Newest>,
    /// How many checks have been shown, and when the last one was.
    seen: usize,
    seen_at: f64,
    since: Option<f64>,
    now: f64,
    /// When the checks began.
    began: f64,
    /// When the layers were last struck, and where that wave starts.
    hit: f64,
    ended: f64,
    desktop: bool,
    error: String,
    /// Only shows what it would look like: nothing is read or changed.
    demo: Option<usize>,
}

/// The cases the demonstration goes through, one after the other: the version
/// of Rustify, the one of Nacre in it, and a newer release.
const CASES: [Option<(&str, Option<&str>)>; 6] = [
    Some((patch::BASE, Some("1.8.0"))),
    Some((patch::BASE, Some(nacre::VERSION))),
    None,
    Some(("0.1.7", None)),
    Some((patch::BASE, None)),
    Some(("0.2.0", None)),
];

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

/// One layer of mother-of-pearl.
struct Layer {
    c: Vec2,
    radius: f32,
    n: usize,
    time: f32,
    alpha: f32,
    bad: f32,
}
impl Layer {
    /// Draws the first `share` of it, clockwise from its own beginning.
    fn draw(&self, p: &mut Painter, share: f32, light: f32) {
        let n = self.n as f32;
        // The inner one follows the logo, the outer ones get rounder.
        let square = 3.1 - 0.42 * n;
        let steps = (share * 132.).ceil().max(3.) as usize;
        let closed = smooth((share - 0.86) / 0.14);
        // Round ends that lie over each other would show as a dot.
        let share = share.min(0.9975);
        // It begins where it is thin and dim, so the seam is never seen.
        let dim = 0.25 + 0.045 * self.time + 0.13 * n;
        let start = dim + 0.5 * (n % 2.);
        let knots: Vec<Knot> = (0..=steps)
            .map(|i| {
                let along = i as f32 / steps as f32;
                let turn = start + share * along;
                let (sin, cos) = (turn * TAU).sin_cos();
                let form = (cos.abs().powf(square) + sin.abs().powf(square)).powf(-1. / square);
                // Nothing that grew is quite even, and it never stands still.
                let grain = 0.9 * (turn * TAU * 3. + 1.7 * n + 0.42 * self.time).sin() + 0.6 * (turn * TAU * 5. - 2.3 * n - 0.31 * self.time).sin();
                let at = self.c + vec2(cos, sin) * (self.radius * (0.9 + 0.1 * form) * form.powf(0.55) + grain);
                // Light lies on two sides and wanders around slowly.
                let shine = 0.5 + 0.5 * ((turn - 0.045 * self.time - 0.13 * n) * TAU * 2.).cos();
                // The end that grows is the brightest until the layer is closed.
                let tip = (1. - closed) * smooth((along - 0.62) / 0.38);
                let root = closed + (1. - closed) * smooth(along / 0.35);
                let bright = (0.42 + 0.58 * shine).max(tip) * root;
                let hue = hue(turn + 0.03 * self.time + 0.16 * n).lerp(Color::WHITE, 0.25 * shine + 0.5 * tip);
                let hue = hue.lerp(Color::gray(0.5), 0.75 * self.bad);
                Knot::new(at, 1.1 + (1.7 - 0.25 * n) * shine.max(tip) * light, hue.fade(bright * light * self.alpha))
            })
            .collect();
        p.path(&knots);
    }
}

/// A version that rolls into place like a counter, ending at `right`. Returns
/// its width.
#[allow(clippy::too_many_arguments)]
fn roll(ui: &mut Ui, key: &str, a: Rect, right: f32, version: &str, size: f32, c: Color, shown: f32) -> f32 {
    let style = TextStyle::new(size).weight(Weight::Bold);
    let digits: Vec<_> = (0..10).map(|n| ui.layout_text(&n.to_string(), &style)).collect();
    let dot = ui.layout_text(".", &style);
    let wide = digits.iter().map(|l| l.size.x).fold(0., f32::max);
    let high = (dot.size.y * 0.98).round();
    let part = |ch: char| if ch.is_ascii_digit() { wide } else { dot.size.x };
    let total: f32 = version.chars().map(part).sum();
    let mut x = right - total;
    let top = (a.center().y - dot.size.y * 0.5).round();
    for (i, ch) in version.chars().enumerate() {
        let w = part(ch);
        if let Some(goal) = ch.to_digit(10) {
            // The later ones have a longer way.
            let goal = if shown > 0. { goal as f32 } else { 0. };
            let at = ui.ctx.animate(Id::new((key, i)), goal, Tuning::new(0.75 + 0.12 * i as f32, 1.)).clamp(0., 9.);
            let mut p = ui.painter();
            let feather = Feather { top: 7., bottom: 7., ..Default::default() };
            let mask = p.add_mask(rect(x - 2., top - 3., w + 4., high + 6.), 0., false, feather);
            p.with_mask(mask, |p| {
                for n in [at.floor(), at.floor() + 1.] {
                    let off = (n - at) * high;
                    if n <= 9. && off.abs() < high {
                        let l = &digits[n as usize];
                        let pos = vec2((x + (w - l.size.x) * 0.5).round(), top + off);
                        p.text_scaled_fill(pos, l, [c, c], 1., pos, |_| (0., 0.));
                    }
                }
            });
        } else {
            ui.painter().text(vec2(x.round(), top), &dot, c);
        }
        x += w;
    }
    total
}

impl Launcher {
    fn case(&self) -> Case {
        patch::case(self.found.as_ref().and_then(|f| f.as_ref()))
    }

    fn mine(&self) -> Mine {
        patch::mine(self.found.as_ref().and_then(|f| f.as_ref()))
    }

    fn check(&mut self, now: f64) {
        (self.began, self.seen_at) = (now, now + 0.35);
        (self.whole, self.found, self.newest, self.seen) = (None, None, None, 0);
        self.phase = Phase::Checking;
        if let Some(n) = self.demo {
            let found = CASES[n % CASES.len()].map(|(version, nacre)| Found {
                exe: "Rustify.exe".into(),
                version: version.into(),
                nacre: nacre.map(Into::into),
            });
            (self.whole, self.found, self.newest) = (Some(Ok(())), Some(found), Some(Ok(None)));
        }
        let Some(place) = self.place.clone() else { return };
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(News::Whole(place.check()));
            let _ = tx.send(News::Found(place.find()));
            let _ = tx.send(News::Newest(renew::newest()));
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

    /// Opens the Rustify that is there and leaves it as it is.
    fn open(&mut self) {
        let exe = self.found.clone().flatten().map(|f| f.exe);
        let opened = match (&self.place, exe) {
            (Some(place), Some(exe)) => place.open(&exe, true).map_err(|e| e.to_string()),
            _ => Ok(()),
        };
        match opened {
            Ok(()) => (self.phase, self.ended, self.hit) = (Phase::Done, self.now, self.now),
            Err(e) => self.fail(e),
        }
    }

    fn fail(&mut self, error: String) {
        self.phase = Phase::Failed;
        self.error = error;
    }

    fn poll(&mut self, ctx: &mut Context) {
        let now = ctx.time;
        self.now = now;
        let news = self.rx.as_ref().map(|rx| rx.try_recv());
        match news {
            Some(Ok(News::Whole(result))) => self.whole = Some(result),
            Some(Ok(News::Found(found))) => {
                self.found = Some(found);
            }
            Some(Ok(News::Newest(newest))) => {
                self.newest = Some(newest);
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
            if let Some(Err(e)) = self.whole.clone() {
                self.fail(e);
            } else if self.seen == 3 {
                self.phase = Phase::Ready;
            } else {
                // Without a connection it goes on. The rest is on this computer.
                let there = match self.seen {
                    0 => self.whole.is_some() && self.found.is_some(),
                    1 => true,
                    _ => self.newest.is_some() || now - self.began > PATIENCE,
                };
                if there {
                    self.seen += 1;
                    (self.seen_at, self.hit) = (now, now);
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

    /// How much of all layers is closed, from 0 to 1.
    fn goal(&self) -> f32 {
        let loaded = self.progress.loaded().min(1.);
        match (self.phase, self.progress.stage.load(Ordering::Relaxed)) {
            (Phase::Checking | Phase::Failed, _) => self.seen as f32 / 3.,
            (Phase::Working, 1) => 0.03 + 0.64 * loaded,
            (Phase::Working, 2) => 0.9,
            (Phase::Working, 3) => 1.,
            (Phase::Working, _) => 0.,
            _ => 1.,
        }
    }

    /// Rustify and its layers around `c`.
    fn scene(&mut self, ui: &mut Ui, c: Vec2) {
        let still = ui.ctx.theme.reduce_motion;
        let now = ui.ctx.time;
        let (checking, working, done) = (self.phase == Phase::Checking, self.phase == Phase::Working, self.phase == Phase::Done);
        // One value for all layers. It also runs back when the work begins.
        let grown = ui.ctx.animate(Id::new("grown"), self.goal(), Tuning::new(if working { 0.7 } else { 0.95 }, 1.)).clamp(0., 1.);
        let busy = ui.ctx.animate_bool(Id::new("busy"), checking || working, Tuning::new(0.6, 1.)).clamp(0., 1.);
        let bad = ui.ctx.animate_bool(Id::new("bad"), self.phase == Phase::Failed, Tuning::new(0.5, 1.)).clamp(0., 1.);
        let age = (now - self.since.unwrap_or(now)) as f32;
        let t = if still { 0. } else { (now % 3600.) as f32 };
        let hit = if still { 9. } else { (now - self.hit) as f32 };
        let out = if done && !still { ((now - self.ended) / 1.1) as f32 } else { 0. };

        let mut p = ui.painter();
        for (n, radius) in LAYERS.into_iter().enumerate() {
            let own = (grown * LAYERS.len() as f32 - n as f32).clamp(0., 1.);
            let come = look::ease_out((age - 0.12 - 0.08 * n as f32) / 0.8);
            // At the end they open one after the other, the outer one first.
            let open = look::ease_out((out - 0.09 * (2 - n) as f32) / 0.8);
            let push = {
                let t = hit - 0.05 * n as f32;
                if t > 0. { (3.4 - 0.5 * n as f32) * (-4.2 * t).exp() * (t * 13.).sin() } else { 0. }
            };
            let layer = Layer {
                c,
                radius: radius * (0.86 + 0.14 * come) + push + 34. * open,
                n,
                time: t,
                alpha: come * (1. - open),
                bad,
            };
            layer.draw(&mut p, 1., 0.11);
            if own > 0.002 {
                layer.draw(&mut p, own, 1.);
            }
        }

        // The logo keeps its own colours. Its bars play while there is work.
        let beat = if hit > 0. { (-6. * hit).exp() * (hit * 20.).cos() } else { 0. };
        let come = look::ease_out(age / 0.6);
        let size = TILE * (0.8 + 0.2 * come) * (1. + 0.035 * beat + 0.05 * smooth(out * 2.5));
        let b = Rect::from_center_size(c, vec2(size, size));
        p.shadow(b.expand(2.), size * 0.28, 26., Tint::Pearl.at(0.3).fade((0.16 + 0.22 * beat.max(0.)) * come * (1. - 0.6 * bad)));
        p.shadow(b.translate(vec2(0., 5.)), size * 0.28, 16., Color::black(0.45 * come));
        p.gradient(b, size * 0.28, Color::hex(0x6f47e0).fade(come), Color::hex(0x4a2398).fade(come), vec2(0., -1.));
        for (i, high) in [0.287, 0.475, 0.663, 0.444, 0.256].into_iter().enumerate() {
            let own = i as f32;
            let play = 0.62 + 0.38 * (t * (5.2 + 0.7 * own) + own * 1.9).sin() * (t * 2.3 + own * 0.8).cos();
            let tall = high * (1. + busy * (play - 1.)) * (1. + 0.10 * beat);
            let at = c + vec2((own - 2.) * 0.156 * size, 0.);
            p.fill(Rect::from_center_size(at, vec2(0.1, tall.max(0.1)) * size), Corner::Capsule, Color::hex(0xf8f1ff).fade(come));
        }
        drop(p);
        // Only what moves asks for the next picture.
        if !still && (checking || working || done || hit < 2.5) {
            ui.ctx.request_repaint();
        } else if !still && ui.ctx.input.focused {
            ui.ctx.request_repaint_after(Duration::from_millis(33));
        }
    }

    fn words(&self) -> (String, String) {
        let found = self.found.as_ref().and_then(|f| f.as_ref());
        let mine = found.and_then(|f| f.nacre.as_deref()).unwrap_or("");
        let version = found.map_or("", |f| f.version.as_str());
        let all = [("version", version), ("base", patch::BASE), ("mine", mine), ("new", nacre::VERSION)];
        let (a, b) = match (self.phase, self.case()) {
            (Phase::Checking, _) => (tr("Checking your version").into(), tr("Nothing is changed before you say so.").into()),
            (Phase::Failed, _) => (tr("That didn’t work").into(), self.error.clone()),
            (Phase::Done, _) => (tr("Rustify opens now").into(), tr("Your music, account and settings stay as they are.").into()),
            (Phase::Working, _) => (
                tf("Nacre Patcher {new} moves in", &all),
                tr("Your music, account and settings stay as they are.").into(),
            ),
            (_, Case::Missing) => (
                tf("Install Nacre Patcher {new}", &all),
                tf("Rustify {base} is downloaded from its author’s page first, then Nacre Patcher is added.", &all),
            ),
            (_, Case::Older) => (
                tf("Install Nacre Patcher {new}", &all),
                tf("You have Rustify {version}. It becomes {base}, then Nacre Patcher is added.", &all),
            ),
            (_, Case::Same) => (
                tf("Install Nacre Patcher {new}", &all),
                tr("Rustify closes for a moment and opens again. The original is kept.").into(),
            ),
            (_, Case::Newer) => (
                tr("Your Rustify is newer").into(),
                tf("Nacre Patcher is made for {base}. Your {version} is kept, so you can go back to it.", &all),
            ),
            (_, Case::Patched) => match self.mine() {
                Mine::Older => (
                    tr("An update is ready").into(),
                    tr("Your music, account and settings stay as they are.").into(),
                ),
                Mine::Newer => (
                    tr("You have a newer version").into(),
                    tf("Nacre Patcher {mine} is installed. This launcher only brings {new}.", &all),
                ),
                _ => (
                    tr("You are up to date").into(),
                    tf("Nacre Patcher {new} is installed. There is nothing to do.", &all),
                ),
            },
        };
        (a, b)
    }

    /// What was found out: the version of the patcher first and largest, then
    /// the Rustify below it and the newest release.
    fn rows(&mut self, ui: &mut Ui, a: Rect) {
        surface(ui, a, 22., 0.);
        let case = self.case();
        let mine = self.mine();
        let found = self.found.as_ref().and_then(|f| f.as_ref());
        let stage = self.progress.stage.load(Ordering::Relaxed);
        let working = self.phase == Phase::Working;
        let done = self.phase == Phase::Done;
        // Opened as it was, nothing was put in.
        let put = done && stage >= 2;

        let old = found.and_then(|f| f.nacre.clone()).filter(|_| !put);
        let state = match (self.seen, mine) {
            (0, _) => tr("Looking for your version…"),
            _ if put => tr("Installed"),
            _ if working && stage == 2 => tr("Moving in…"),
            (_, Mine::None) => tr("Not installed yet"),
            (_, Mine::Older) => tr("Update available"),
            (_, Mine::Same) => tr("Up to date"),
            (_, Mine::Newer) => tr("Newer than this launcher"),
        };
        let high = 82.;
        let known = ui.ctx.animate_bool(Id::new("mine"), self.seen > 0, Tuning::new(0.5, 1.)).clamp(0., 1.);
        let b = sub(a, 0., 0., a.width(), high);
        text(ui, sub(b, 24., 19., 230., 24.), nacre::NAME, 17., Weight::Bold, WHITE);
        text(ui, sub(b, 24., 42., 230., 22.), state, 13.5, Weight::Medium, MUTED);
        let right = b.right() - 24.;
        let line = rect(b.left(), b.top(), b.width(), high);
        let (from, to) = match (&old, mine) {
            (Some(v), Mine::Older) => (Some(v.clone()), nacre::VERSION.to_owned()),
            (Some(v), Mine::Newer) if !working => (None, v.clone()),
            _ => (None, nacre::VERSION.to_owned()),
        };
        let wide = roll(ui, "new", line, right, &to, 29., WHITE.fade(0.22 + 0.78 * known), known);
        let two = ui.ctx.animate_bool(Id::new("two"), from.is_some() && self.seen > 0, Tuning::new(0.5, 1.)).clamp(0., 1.);
        let kept = Id::new("kept version");
        if let Some(from) = &from {
            ui.ctx.set(kept, from.clone());
        }
        if two > 0.01 {
            let from: String = ui.ctx.get(kept);
            let x = right - wide - 16. - 8. * (1. - two);
            let y = line.center().y + 1.5;
            let c = Color::white(0.38 * two);
            let mut p = ui.painter();
            p.line(vec2(x - 15., y), vec2(x, y), 1.6, c);
            p.line(vec2(x - 5., y - 5.), vec2(x, y), 1.6, c);
            p.line(vec2(x - 5., y + 5.), vec2(x, y), 1.6, c);
            drop(p);
            let w = ui.ctx.measure(&from, 19., Weight::Medium).x + 2.;
            text(ui, rect(x - 31. - w, line.top(), w, high), &from, 19., Weight::Medium, MUTED.fade(two));
        }

        let rustify = if working && stage == 1 {
            tf("Downloading {pct} %", &[("pct", &format!("{:.0}", 100. * self.progress.loaded().min(1.)))])
        } else {
            match (case, found) {
                _ if put => patch::BASE.into(),
                (Case::Older | Case::Newer, Some(f)) => format!("{} → {}", f.version, patch::BASE),
                (Case::Missing, _) => tf("{version}, will be installed", &[("version", patch::BASE)]),
                (_, Some(f)) => f.version.clone(),
                _ => patch::BASE.into(),
            }
        };
        let newest = match &self.newest {
            Some(Ok(None)) => tf("{version}, this launcher", &[("version", nacre::VERSION)]),
            Some(Ok(Some(v))) => tf("{version} is out", &[("version", v)]),
            _ => tr("No connection").into(),
        };
        // Label, what is known, whether that is known, and whether it is busy.
        let rows = [
            ("Rustify", rustify, self.seen > 1, working && stage == 1, put || matches!(case, Case::Same | Case::Patched)),
            (tr("Newest release"), newest, self.seen > 2, false, matches!(self.newest, Some(Ok(None)))),
        ];
        let step = (a.height() - high) / rows.len() as f32;
        for (i, (label, state, known, busy, good)) in rows.into_iter().enumerate() {
            let b = sub(a, 0., high + i as f32 * step, a.width(), step);
            let t = ui.ctx.animate_bool(Id::new(("row", i)), known, Tuning::new(0.4, 1.)).clamp(0., 1.);
            ui.painter().fill(sub(b, 24., 0., b.width() - 48., 1.), 0., Color::white(0.06));
            text(ui, sub(b, 24., 0., 200., step), label, 14.5, Weight::Semibold, WHITE.fade(0.5 + 0.5 * t));
            // A ring stays open where something is still to be done.
            let ok = ui.ctx.animate_bool(Id::new(("ok", i)), known && good && !busy, Tuning::new(0.35, 0.8)).max(0.);
            let c = vec2(b.right() - 30., b.center().y);
            let time = (ui.ctx.time % 3600.) as f32;
            let mut p = ui.painter();
            if busy {
                p.arc(c, 6., 2., time * 5., 1.7, Color::white(0.1), Color::WHITE);
            } else if ok < 0.99 {
                p.stroke(Rect::from_center_size(c, vec2(11., 11.)), Corner::Capsule, 1.5, Color::white(0.22 * (1. - ok.min(1.))));
            }
            if ok > 0.01 {
                pearl(&mut p, c, vec2(10., 10.) * ok, 1., ok.min(1.));
            }
            drop(p);
            if t > 0.01 {
                let w = ui.ctx.measure(&state, 14., Weight::Medium).x + 2.;
                let off = 8. * (1. - t);
                text(ui, sub(b, b.width() - 46. - w + off, 0., w, step), &state, 14., Weight::Medium, MUTED.fade(t));
            }
        }
    }

    fn panel(&mut self, ui: &mut Ui, screen: Rect, t: f32) {
        let w = screen.width();
        let left = 30.;
        let wide = w - 2. * left;
        self.scene(ui, vec2((w * 0.5).round(), 120.));
        let (title, about) = self.words();
        let line = rect(left, 208., wide, 40.);
        let size = ui.ctx.measure(&title, 29., Weight::Bold).x.min(wide);
        let title_at = rect(line.center().x - size * 0.5, line.top(), size + 4., 40.);
        look::rising_title(ui, title_at, &title, 29., Weight::Bold, WHITE);
        let c = if self.phase == Phase::Failed { DANGER } else { MUTED };
        let age = look::entrance(ui.ctx, ("about", title.as_str()));
        lines(ui, rect(left + 26., 251., wide - 52., 42.), &about, 14.5, c.fade(smooth(age / 0.35)));
        self.rows(ui, rect(left, 308., wide, 176.));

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
            ui.in_rect("desktop", rect(left + 4., 491. + up, wide, 30.), |ui| {
                ui.checkbox(&mut self.desktop, tr("Create a desktop shortcut"));
            });
        }
        let there = self.phase == Phase::Ready && matches!(self.mine(), Mine::Same | Mine::Newer);
        let label = match (self.phase, self.case()) {
            (Phase::Failed, _) => tr("Try again"),
            (_, Case::Missing) => tr("Install both"),
            (_, Case::Older) => tr("Update and add Nacre"),
            (_, Case::Same) => tr("Add Nacre Patcher"),
            (_, Case::Newer) => tr("Continue"),
            (_, Case::Patched) if there => tr("Open Rustify"),
            (_, Case::Patched) => tr("Update Nacre Patcher"),
        };
        // With the right version in place, putting it in again is the lesser wish.
        let other = match self.mine() {
            Mine::Same if there => tr("Repair").to_owned(),
            Mine::Newer if there => tf("Go back to {version}", &[("version", nacre::VERSION)]),
            _ => tr("Cancel").into(),
        };
        let y = 530. + up;
        let small = (ui.ctx.measure(&other, 16.5, Weight::Semibold).x + 48.).clamp(140., 220.);
        if nacre::button(ui, "other", rect(left, y, small, 54.), &other, false) {
            if there {
                self.start(ui.ctx);
            } else {
                ui.ctx.host_commands.push(HostCommand::Close);
            }
        }
        if nacre::button(ui, "go", rect(left + small + 12., y, wide - small - 12., 54.), label, true) {
            // A damaged launcher or a changed computer: look again first.
            if self.phase == Phase::Failed {
                self.error.clear();
                let now = ui.ctx.time;
                self.check(now);
            } else if there {
                self.open();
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
            (self.began, self.seen_at) = (now, now + 0.6);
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
            background(ctx, g, GLOW);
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
    let base = patch::BASE;
    for (name, found) in [
        ("film", Some(found(base, Some("1.8.0")))),
        ("missing", None),
        ("older", Some(found("0.1.7", None))),
        ("same", Some(found(base, None))),
        ("newer", Some(found("0.2.0", None))),
        ("update", Some(found(base, Some("1.8.0")))),
        ("current", Some(found(base, Some(nacre::VERSION)))),
        ("ahead", Some(found(base, Some("99.0.0")))),
    ] {
        // The film for the page is drawn sharper than it is shown.
        let ppp = if name == "film" { 2 } else { 1 };
        let mut host = Headless::new(w * ppp, h * ppp, ppp as f32).unwrap();
        let mut app = Launcher { desktop: true, ..Default::default() };
        let save = |h: &Headless, step: &str| {
            let w = w * ppp;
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
        app.newest = Some(match name {
            "ahead" => Ok(Some("99.0.0".into())),
            "older" => Err("offline".into()),
            _ => Ok(None),
        });
        if name == "film" {
            // For the page: from the checks to the end, 30 frames a second.
            for n in 0..285 {
                match n {
                    150 => (app.phase, app.hit) = (Phase::Working, host.ctx.time),
                    168 => app.progress.stage.store(2, Ordering::Relaxed),
                    215 => (app.phase, app.ended, app.hit) = (Phase::Done, host.ctx.time, host.ctx.time),
                    _ => {}
                }
                run(&mut host, &mut app, 1. / 30. + 1e-4);
                save(&host, &format!("{n:03}"));
            }
            continue;
        }
        for n in 0..if name == "update" { 16 } else { 0 } {
            run(&mut host, &mut app, 0.17);
            save(&host, &format!("grow-{n:02}"));
        }
        run(&mut host, &mut app, 4.);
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
        run(&mut host, &mut app, 0.35);
        save(&host, "done");
        app.fail(tr("This launcher is damaged. Download it again.").into());
        run(&mut host, &mut app, 1.);
        save(&host, "failed");
    }
}

#[cfg(test)]
#[test]
#[ignore = "reads the versions on this computer and asks GitHub for the newest one"]
fn the_versions_are_found() {
    let found = Place::here().unwrap().find();
    println!("{:?}, {:?}, newer on GitHub: {:?}", patch::case(found.as_ref()), patch::mine(found.as_ref()), renew::newest());
    println!("{:?}", found.map(|f| (f.version, f.nacre)));
}
