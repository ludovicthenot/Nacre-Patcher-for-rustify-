//! Nacre Dock: a small player at the top edge of the screen, over every other
//! program. At rest it shows the song. Under the pointer it opens and offers
//! the controls. It runs on a thread and in a window of its own, is drawn
//! without the graphics card, and draws only what changed.
use super::*;
use rustify_player::EqShared;
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering},
        Mutex,
    },
};

mod acts;
mod face;
pub mod keys;
pub mod looks;
pub mod skin;
mod studio;
pub use studio::Studio;
#[cfg(windows)]
mod scene;
#[cfg(windows)]
mod window;
#[cfg(windows)]
pub use window::game_ahead;

/// The choices of the person.
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Options {
    pub on: bool,
    /// Screenshots and recordings show the dock too.
    pub captured: bool,
    /// What it does over a full-screen app. It stays over games, and over a
    /// film it comes out when the pointer touches the edge, unless this is
    /// [`STAY`] or [`HIDE`].
    pub full: usize,
    /// [`GLASS`], [`ARTWORK`] or [`PLAIN`].
    pub material: usize,
    /// The color of the body. Without one it has its own dark tone.
    pub color: Option<u32>,
    /// How much the glass lets through, from 0 to 1.
    pub clear: f32,
    /// How far the body flows along the edge of the screen, from 0 to 1.
    pub flow: f32,
    /// Size of everything. 1 is the usual one.
    pub size: f32,
    /// What it shows at rest: [`BOTH`], [`NAME_ONLY`] or [`WAVES`].
    pub rest: usize,
    /// It shows the line that is sung. The button in the dock switches this.
    pub verses: bool,
    /// That button is there. Without it no lines are shown.
    pub lyrics: bool,
    /// The keys that open it from anywhere, as [`Shortcut`](shortcuts::Shortcut) writes them. Empty for
    /// none, and nothing for what older versions kept in `keys`.
    pub combo: Option<String>,
    pub keys: usize,
    /// The kept picture lies on the body.
    pub picture: bool,
    /// Name of its file next to the settings. Empty for the one older versions kept.
    pub photo: String,
    /// How close it is, from 1 to 3, and which part of it is seen.
    pub zoom: f32,
    pub pan: [f32; 2],
    /// How far down in the picture the strip at rest is, from 0 to 1.
    pub strip: f32,
    pub blur: f32,
    /// How much a veil sets the letters off from the picture.
    pub veil: f32,
    /// How much of the picture covers the material.
    pub strength: f32,
    /// Name of the font. Empty for the one of the app.
    pub font: String,
    /// Size of the letters. 1 is the usual one.
    pub letters: f32,
    /// Color of letters and buttons. Without one it fits what is behind them.
    pub text: Option<u32>,
    /// Color of the progress bar.
    pub accent: Option<u32>,
    /// [`ROUNDED`], [`SQUARE`], [`ROUND`] or [`NO_COVER`].
    pub cover: usize,
    pub heart: bool,
    pub volume: bool,
    pub times: bool,
    /// How round the corners are, from 0 to 1.
    pub round: f32,
    /// Width of a line around the body in points, and its color.
    pub outline: f32,
    pub line: Option<u32>,
    pub shadow: f32,
    /// How it opens: [`LIVELY`], [`SOFT`] or [`QUICK`].
    pub motion: usize,
    /// Where it hangs: [`LEFT`], [`MIDDLE`] or [`RIGHT`].
    pub place: usize,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            on: false,
            captured: false,
            full: 0,
            material: GLASS,
            color: None,
            clear: 0.5,
            flow: 0.6,
            size: 1.,
            rest: BOTH,
            verses: false,
            lyrics: true,
            combo: None,
            keys: 0,
            picture: false,
            zoom: 1.,
            photo: String::new(),
            pan: [0.5; 2],
            strip: 0.5,
            blur: 0.,
            veil: 0.15,
            strength: 1.,
            font: String::new(),
            letters: 1.,
            text: None,
            accent: None,
            cover: ROUNDED,
            heart: true,
            volume: true,
            times: true,
            round: 0.5,
            outline: 0.,
            line: None,
            shadow: 0.5,
            motion: LIVELY,
            place: MIDDLE,
        }
    }
}
impl Options {
    /// The same choices with every number in its range.
    pub fn sound(&self) -> Self {
        let mut o = self.clone();
        let usual = Self::default();
        let within = |v: &mut f32, usual: f32, (low, high): (f32, f32)| {
            *v = if v.is_finite() { v.clamp(low, high) } else { usual };
        };
        within(&mut o.size, usual.size, SIZES);
        within(&mut o.zoom, usual.zoom, skin::ZOOM);
        within(&mut o.letters, usual.letters, LETTERS);
        within(&mut o.outline, usual.outline, OUTLINES);
        for (v, usual) in [
            (&mut o.clear, usual.clear),
            (&mut o.flow, usual.flow),
            (&mut o.strip, usual.strip),
            (&mut o.blur, usual.blur),
            (&mut o.veil, usual.veil),
            (&mut o.strength, usual.strength),
            (&mut o.round, usual.round),
            (&mut o.shadow, usual.shadow),
        ] {
            within(v, usual, (0., 1.));
        }
        o.pan.iter_mut().for_each(|v| within(v, 0.5, (0., 1.)));
        o
    }

    /// Whether lines are shown.
    pub fn sings(&self) -> bool {
        self.verses && self.lyrics
    }

    /// The usual look again. What the dock does and when stays as it is.
    pub fn plain(&self) -> Self {
        Self { place: MIDDLE, ..self.wearing(&Self::default()) }
    }
}
pub const STAY: usize = 1;
pub const HIDE: usize = 2;
/// Bends and blurs what is behind it.
pub const GLASS: usize = 0;
/// Takes the colors of the cover.
pub const ARTWORK: usize = 1;
/// One color that nothing shines through.
pub const PLAIN: usize = 2;
pub const BOTH: usize = 0;
pub const NAME_ONLY: usize = 1;
pub const WAVES: usize = 2;
pub const ROUNDED: usize = 0;
pub const SQUARE: usize = 1;
pub const ROUND: usize = 2;
pub const NO_COVER: usize = 3;
pub const LIVELY: usize = 0;
pub const SOFT: usize = 1;
pub const QUICK: usize = 2;
pub const LEFT: usize = 0;
pub const MIDDLE: usize = 1;
pub const RIGHT: usize = 2;
const SIZES: (f32, f32) = (0.85, 1.3);
const LETTERS: (f32, f32) = (0.8, 1.2);
const OUTLINES: (f32, f32) = (0., 5.);
/// Colors to choose from without the picker.
const COLORS: [u32; 6] = [0x0c0c0e, 0x3b1d5c, 0x12355b, 0x0f4a3c, 0x5c1d33, 0x5a3512];

/// Whether this system can show the dock.
pub const POSSIBLE: bool = cfg!(windows);

/// What a hand did in the dock.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Command {
    Toggle,
    Next,
    Previous,
    /// In milliseconds.
    Seek(u64),
    Volume(f32),
    Mute,
    Like,
    /// Shows the line that is sung, or stops that.
    Lyrics(bool),
    /// Brings the window of Rustify to the front.
    Show,
}

/// Everything the dock shows, except the sound and the cover.
#[derive(Clone, Default)]
pub struct State {
    pub uri: String,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub loading: bool,
    pub liked: bool,
    pub can_like: bool,
    /// Songs have lyrics, podcasts do not.
    pub can_sing: bool,
    /// Another device plays, so there is no sound to look at.
    pub elsewhere: bool,
    pub duration: u64,
    /// Where the song was at the moment `at`.
    pub position: u64,
    pub at: Option<Instant>,
    pub volume: f32,
    /// The device does not let its volume be changed.
    pub locked: bool,
    pub style: meter::Style,
    pub color: Option<u32>,
    /// Counts the pictures of the cursor.
    pub cursor: u32,
    /// Counts the pictures of the body.
    pub skin: u32,
    pub still: bool,
    /// Fewer pictures, for a battery.
    pub slow: bool,
    /// It stands still over a game.
    pub games: bool,
    pub theme: css::CustomTheme,
    /// Nothing until they are known, and empty when no line has a time.
    pub lines: Option<acts::Lines>,
    pub options: Options,
}
impl State {
    pub fn song(&self) -> bool {
        !self.uri.is_empty()
    }
    pub fn position_now(&self) -> u64 {
        let gone = match self.at {
            Some(at) if self.playing => at.elapsed().as_millis() as u64,
            _ => 0,
        };
        (self.position + gone).min(self.duration)
    }
    fn alike(&self, o: &State) -> bool {
        self.uri == o.uri
            && self.title == o.title
            && self.artist == o.artist
            && self.playing == o.playing
            && self.loading == o.loading
            && self.liked == o.liked
            && self.can_like == o.can_like
            && self.can_sing == o.can_sing
            && self.elsewhere == o.elsewhere
            && self.duration == o.duration
            && self.position_now().abs_diff(o.position_now()) < 350
            && self.volume == o.volume
            && self.locked == o.locked
            && self.style == o.style
            && self.color == o.color
            && self.cursor == o.cursor
            && self.skin == o.skin
            && self.still == o.still
            && self.slow == o.slow
            && self.games == o.games
            && self.theme == o.theme
            && self.lines.as_ref().map(Arc::as_ptr) == o.lines.as_ref().map(Arc::as_ptr)
            && self.options == o.options
    }
}

/// A cover in the size it is shown, with the light of its two halves.
pub struct Cover {
    side: u32,
    rgba: Vec<u8>,
    hues: [Color; 2],
}
impl Cover {
    pub fn new(picture: image::DynamicImage, side: u32) -> Self {
        let small = picture.resize_to_fill(side, side, image::imageops::FilterType::Triangle);
        let halves = small.thumbnail_exact(2, 1).to_rgb8();
        let hue = |x: u32| {
            let [r, g, b] = halves.get_pixel(x, 0).0.map(|v| v as f32 / 255.);
            let (hue, sat, v) = Color::rgb(r, g, b).to_hsv();
            Color::from_hsv(hue, (sat * 1.5).min(0.78), v.clamp(0.45, 0.85))
        };
        Self { side, hues: [hue(0), hue(1)], rgba: small.into_rgba8().into_raw() }
    }
}

/// What both sides share.
pub struct Link {
    state: Mutex<State>,
    /// Counts up with every new cover.
    cover: Mutex<(u32, Option<Cover>)>,
    queue: Mutex<VecDeque<Command>>,
    /// Side of the cover in pixels.
    side: AtomicU32,
    window: AtomicIsize,
    quit: AtomicBool,
    /// Another program has the keys that open it.
    taken: AtomicBool,
    sound: Arc<EqShared>,
    waker: Option<rust_glass::context::Waker>,
    /// Stands for the kept picture.
    #[cfg(test)]
    skin: Mutex<Option<image::RgbaImage>>,
}
impl Link {
    fn new(sound: Arc<EqShared>, waker: Option<rust_glass::context::Waker>) -> Self {
        Self {
            state: Default::default(),
            cover: Default::default(),
            queue: Default::default(),
            side: AtomicU32::new(126),
            window: AtomicIsize::new(0),
            quit: AtomicBool::new(false),
            taken: AtomicBool::new(false),
            sound,
            waker,
            #[cfg(test)]
            skin: Default::default(),
        }
    }
    fn send(&self, c: Command) {
        let mut queue = self.queue.lock().unwrap();
        // Of a value that is still moving only the newest counts.
        if matches!((queue.back(), c), (Some(Command::Volume(_)), Command::Volume(_))) {
            queue.pop_back();
        }
        if queue.len() < 32 {
            queue.push_back(c);
        }
        drop(queue);
        if let Some(w) = &self.waker {
            w.wake()
        }
    }
    pub fn side(&self) -> u32 {
        self.side.load(Ordering::Relaxed)
    }
    pub fn show_cover(&self, cover: Option<Cover>) {
        let mut slot = self.cover.lock().unwrap();
        *slot = (slot.0 + 1, cover);
        drop(slot);
        self.nudge();
    }
    /// Tells the window that something is new.
    fn nudge(&self) {
        #[cfg(windows)]
        window::nudge(self.window.load(Ordering::Acquire));
        // The dock on the settings page is drawn by the app.
        if self.window.load(Ordering::Acquire) == 0 {
            if let Some(w) = &self.waker {
                w.wake()
            }
        }
    }
}

/// The dock as the rest of the app sees it. Dropping it closes the window.
pub struct Dock {
    link: Arc<Link>,
    sent: Option<State>,
    cover: Option<String>,
    /// Its side in pixels when it was asked for.
    side: u32,
    task: Option<tokio::task::JoinHandle<()>>,
    /// When a hand last used it.
    used: Option<Instant>,
}
impl Drop for Dock {
    fn drop(&mut self) {
        if let Some(t) = self.task.take() {
            t.abort()
        }
        self.link.quit.store(true, Ordering::Release);
        self.link.nudge();
    }
}
impl Dock {
    /// `greet` shows it for a moment even where it would stay hidden.
    #[cfg_attr(not(windows), allow(unused_variables))]
    fn open(sound: Arc<EqShared>, waker: Option<rust_glass::context::Waker>, greet: bool) -> Self {
        let link = Arc::new(Link::new(sound, waker));
        #[cfg(windows)]
        window::spawn(link.clone(), greet);
        Self { link, sent: None, cover: None, side: 0, task: None, used: None }
    }
    /// Answers should come quickly for a moment after a click.
    pub fn busy(&self) -> bool {
        self.used.is_some_and(|t| t.elapsed().as_secs_f32() < 5.)
    }
}

impl Desk {
    /// Turns the dock on or off from a menu.
    pub fn switch_dock(&mut self, ctx: &mut Context) {
        self.extra.dock.on ^= true;
        self.v.dock_greets = true;
        self.sync_dock(ctx);
        self.save();
    }

    /// Brings the dock up to date. Cheap when nothing changed.
    pub fn sync_dock(&mut self, ctx: &mut Context) {
        if !POSSIBLE || cfg!(test) {
            return;
        }
        if !self.extra.dock.on {
            self.dock = None;
            return;
        }
        if self.dock.is_none() {
            let greet = std::mem::take(&mut self.v.dock_greets);
            self.dock = Some(Dock::open(self.player.sound(), ctx.waker(), greet));
        }
        self.dock_lines();
        let state = self.dock_state();
        let art = self.audio.now_playing.as_ref().and_then(|t| t.art.pick(300));
        let Some(dock) = &mut self.dock else { return };
        if dock.sent.as_ref().is_none_or(|s| !s.alike(&state)) {
            *dock.link.state.lock().unwrap() = state.clone();
            dock.sent = Some(state);
            dock.link.nudge();
        }
        let side = dock.link.side();
        if dock.cover != art || dock.side.abs_diff(side) > 6 {
            dock.cover = art.clone();
            dock.side = side;
            if let Some(t) = dock.task.take() {
                t.abort()
            }
            match art.filter(|u| u.starts_with("https://")) {
                Some(url) => dock.task = Some(self.jobs.dock_cover(url, dock.link.clone())),
                None => dock.link.show_cover(None),
            }
        }
    }

    /// Gets the lines of the song for the dock, also while the window rests.
    fn dock_lines(&mut self) {
        let uri = match &self.audio.now_playing {
            Some(t) if self.extra.dock.sings() && verse::sung(&t.uri) => t.uri.clone(),
            _ => return self.v.dock_lines = None,
        };
        if self.v.dock_lines.as_ref().is_some_and(|l| l.0 == uri) {
            return;
        }
        self.v.dock_lines = None;
        let key = Route::Lyrics(uri.clone());
        self.ensure(&key);
        let kept = self.waiting.iter().rev().find_map(|e| match e {
            Event::Page(r, _, Ok(p)) if *r == key => Some(p),
            _ => None,
        });
        let page: Option<&Page> = self.pages.get(&key).map(|p| p.as_ref()).or(kept.map(|p| p.as_ref()));
        if let Some(Page::Lyrics(l)) = page {
            let timed = l.sync_type != "UNSYNCED";
            let lines = l.lines.iter().filter(|_| timed).map(|l| (l.start_ms, l.words.trim().to_string())).collect();
            self.v.dock_lines = Some((uri, Arc::new(lines)));
        } else if self.errors.contains_key(&key) || self.waiting.iter().any(|e| matches!(e, Event::Page(r, _, Err(_)) if *r == key)) {
            // None of the sources has them.
            self.v.dock_lines = Some((uri, Default::default()));
        }
    }

    fn dock_state(&self) -> State {
        let a = &self.audio;
        let mut state = State {
            playing: a.is_playing(),
            loading: a.audio_loading || self.v.pending_play.is_some(),
            elsewhere: self.remote_target().is_some(),
            duration: a.duration_ms,
            position: a.position_ms,
            at: Some(Instant::now()),
            volume: a.volume,
            locked: self.remote_volume_locked(),
            style: self.extra.bar,
            cursor: self.v.cursor.count,
            still: self.extra.reduce || self.extra.eco,
            slow: self.v.on_battery && !self.extra.no_battery_saver,
            games: !self.extra.no_game_mode && !self.extra.games.lively_dock,
            theme: {
                let mut theme = css::active();
                // As in the window, the color you chose goes before the one of a theme.
                theme.accent = self.accent_goal().or(theme.accent);
                theme
            },
            options: {
                let mut o = self.extra.dock.clone();
                if self.v.dock_keys.open {
                    // They are free while the listener chooses others.
                    o.combo = Some(String::new())
                }
                o
            },
            skin: self.v.dock_skins,
            lines: self.v.dock_lines.as_ref().map(|l| l.1.clone()),
            ..Default::default()
        };
        if let Some(t) = &a.now_playing {
            state.uri = t.uri.clone();
            state.title = t.title.clone();
            state.artist = t.artist_names.clone();
            state.liked = self.saved(&t.uri);
            state.can_sing = verse::sung(&t.uri);
            state.can_like = t.narration.is_none() && !local_files::is_local_uri(&t.uri);
            state.color = t.color.or_else(|| self.art.color(&t.art));
        }
        state
    }

    /// Does what was asked for in the dock. Returns `true` when the window of
    /// the app should come to the front.
    pub fn pump_dock(&mut self, ctx: &mut Context) -> bool {
        let Some(link) = self.dock.as_ref().map(|d| d.link.clone()) else { return false };
        let mut show = false;
        loop {
            let Some(command) = link.queue.lock().unwrap().pop_front() else { break };
            if let Some(d) = &mut self.dock {
                d.used = Some(Instant::now());
            }
            match command {
                Command::Toggle => self.toggle(),
                Command::Next => self.skip(1),
                Command::Previous => self.skip(-1),
                Command::Seek(ms) => self.seek_active(ms),
                Command::Volume(v) => self.set_volume_active(v),
                Command::Mute => self.mute(),
                Command::Like => {
                    if let Some(t) = self.audio.now_playing.clone() {
                        self.like(ctx, &t)
                    }
                }
                Command::Lyrics(on) => {
                    self.extra.dock.verses = on;
                    if let Some(t) = self.audio.now_playing.as_ref().filter(|_| on) {
                        // The button asks the sources once more.
                        self.errors.remove(&Route::Lyrics(t.uri.clone()));
                    }
                    self.save();
                }
                Command::Show => show = true,
            }
        }
        show
    }

    /// Takes the answers that cannot wait until the window is seen again. The
    /// others are kept in their order.
    pub fn hidden_events(&mut self, ctx: &mut Context) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Changed(result) => self.finish_change(ctx, result),
                Event::Page(route, id, result) => {
                    // Only the newest version of a page is of use.
                    self.waiting.retain(|e| !matches!(e, Event::Page(r, ..) if *r == route));
                    self.waiting.push_back(Event::Page(route, id, result))
                }
                event => self.waiting.push_back(event),
            }
        }
    }

    /// The part of the Nacre Patcher page that sets the dock up.
    pub fn dock_settings(&mut self, ui: &mut Ui) {
        if !POSSIBLE {
            return;
        }
        heading(ui, NAME);
        para(
            ui,
            tr("A small player at the top of the screen, over every other app. Move the pointer to the top edge to open it."),
        );
        if nacre::effect(ui, tr("Show the dock"), tr("Also in the player bar, under More options."), self.extra.dock.on) {
            self.switch_dock(ui.ctx);
        }
        if nacre::middle(ui, tr("Customize the dock"), Icon::Sparkles, true) {
            self.go(Route::Studio);
        }
    }

    fn dock_choice(&self, ui: &mut Ui, key: &str, label: &str, value: &mut usize, names: &[&str]) {
        *value = (*value).min(names.len() - 1);
        let b = nacre::line(ui, label);
        ui.in_rect(key, b, |ui| ui.add(segments(value, names).width(b.width())));
    }
}

/// A row of colors: the one that fits by itself, a few others and a picker.
/// Returns whether one was picked, also when it is the one there was.
pub fn colors(ui: &mut Ui, key: &str, b: Rect, color: &mut Option<u32>, swatches: &[u32], usual: Option<Color>) -> bool {
    let mut picked = false;
    let count = swatches.len();
    let step = ((b.width() - 50.) / (count + 1) as f32).min(31.);
    let left = b.width() - 50. - step * (count + 1) as f32;
    let shown = ui.opacity;
    ui.opacity = shown * if ui.enabled { 1. } else { 0.4 };
    for n in 0..=count {
        let own = n.checked_sub(1).map(|n| swatches[n]);
        let at = b.min + vec2(left + step * (n as f32 + 0.5), b.height() * 0.5);
        let label = own.map_or_else(|| tr("Automatic").to_string(), |c| format!("#{c:06X}"));
        let (r, hover) = hit(ui, (key, n), Rect::from_center_size(at, Vec2::splat(step.min(30.))), &label);
        let d = press(ui, &r);
        let on = ui.ctx.animate_bool(Id::new((key, "on", n)), *color == own, Tuning::new(0.26, 1.)).clamp(0., 1.);
        let side = 19. * (1. + 0.08 * hover - 0.10 * d - 0.12 * on);
        let dot = Rect::from_center_size(at, Vec2::splat(side));
        let mut p = ui.painter();
        match own {
            Some(c) => p.fill(dot, Corner::Capsule, Color::hex(c)),
            // Glass has no color of its own.
            None if usual.is_some() => p.fill(dot, Corner::Capsule, usual.unwrap_or(ACCENT)),
            None => p.gradient(dot, Corner::Capsule, meter::ROSE.lerp(meter::SKY, 0.3), meter::MINT, vec2(0.7, 0.9)),
        }
        p.stroke(dot, Corner::Capsule, 1., Color::white(0.20));
        p.stroke(Rect::from_center_size(at, Vec2::splat(24.)), Corner::Capsule, 1.6, WHITE.fade(on));
        if r.clicked() {
            *color = own;
            picked = true
        }
    }
    let mut own = Color::hex(color.unwrap_or(swatches[0]));
    let area = sub(b, b.width() - 46., 2., 46., 30.);
    if ui.in_rect((key, "own"), area, |ui| ui.color_picker(&mut own)).changed() {
        *color = Some(own.to_hex() & 0xff_ffff);
        picked = true
    }
    ui.opacity = shown;
    picked
}
pub const NAME: &str = "Nacre Dock";
