//! What the dock looks like and how it moves. One shape hangs from the edge of
//! the screen. Opening pulls it larger: the little bars grow into the cover,
//! the name of the song into its title, and the controls follow.
use super::*;
use look::{cover_corner, smooth, Beat};
use rust_glass::{animation::Spring, liquid::Liquid, paint::Feather, ui::Ui, Painter};

/// Room for the open dock and its shadow, in points.
pub const ROOM: Vec2 = Vec2 { x: 546., y: 184. };
pub const OPEN: Vec2 = Vec2 { x: 430., y: 142. };
pub const REST: f32 = 28.;
/// Width of the dock while it is only a pearl.
const BORN: f32 = 40.;
pub const COVER: f32 = 84.;
/// Longest name of a song, and of name and artist together, at rest.
const NAME_WIDE: f32 = 190.;
const TEXT_WIDE: f32 = 290.;
/// Seconds between two pictures of the sound.
const CALM: f64 = 1. / 30.;
const LIVELY: f64 = 1. / 60.;
/// Seconds the pointer has to stay before the dock opens away from the edge.
const DWELL: f64 = 0.09;
/// Seconds it stays open after the pointer left.
const LINGER: f64 = 0.35;
const BODY: Color = Color::hex(0x0c0c0e);

/// A value that was just set here and may still be on its way to the player.
#[derive(Clone, Copy)]
struct Guess<T>(Option<(T, f64)>);
impl<T> Default for Guess<T> {
    fn default() -> Self {
        Self(None)
    }
}
impl<T: Copy + PartialEq> Guess<T> {
    fn set(&mut self, v: T, now: f64) {
        self.0 = Some((v, now + 1.5));
    }
    fn or(&mut self, real: T, now: f64) -> T {
        match self.0 {
            Some((v, until)) if v != real && now < until => v,
            _ => {
                self.0 = None;
                real
            }
        }
    }
}

/// What a key does while the dock was opened with keys.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Toggle,
    Next,
    Previous,
    Volume(f32),
    Like,
    Close,
}

pub struct Face {
    link: Arc<Link>,
    pub state: State,
    beat: Beat,
    pub open: bool,
    /// Something else needs the top of the screen.
    pub tucked: bool,
    /// A game is played, so at rest the bars hold their pose.
    pub frozen: bool,
    pub(super) acts: acts::Acts,
    pose: f32,
    /// The pointer touched the edge while the dock was away.
    pub touched: bool,
    /// The keys opened it. It stays until the pointer has come and gone.
    pub called: bool,
    over_since: Option<f64>,
    out_since: Option<f64>,
    cover: Option<ImageId>,
    old_cover: Option<ImageId>,
    pub(super) cover_at: f64,
    spread: bool,
    /// The song whose letters are ready for the open dock.
    warm: String,
    hues: [Color; 2],
    /// The colors of the body, on their way to new ones.
    tone: Option<[Color; 2]>,
    /// It is on its way between two forms.
    pub turning: bool,
    /// What hides the desktop behind it now.
    pub hole: Rect,
    seen: u32,
    /// The picture on the body.
    skin: Option<Skin>,
    skin_seen: u32,
    /// The file it came from.
    photo_seen: String,
    source: Option<skin::Source>,
    source_at: f64,
    loading: Arc<Loading>,
    /// Nothing of what is behind the dock can be seen.
    pub covered: bool,
    fonts: HashSet<PathBuf>,
    /// The letters are dark, and their color on its way to a new one.
    dark: bool,
    ink: Option<Color>,
    accent: Option<Color>,
    accent_seen: Option<()>,
    old: Option<(String, String)>,
    song_at: f64,
    sign: f32,
    cursor: Option<(ImageId, f32)>,
    cursor_seen: u32,
    playing: Guess<bool>,
    liked: Guess<bool>,
    sings: Guess<bool>,
    volume: Guess<f32>,
    volume_at: f64,
    volume_sent: f64,
    seek: Option<f32>,
    /// The part of the room that is in use, in points. `None` while nothing
    /// is on the screen.
    pub used: Option<Rect>,
    /// Plays a made up song.
    #[cfg(test)]
    sung: bool,
}

/// The picture as it is drawn now.
struct Skin {
    image: ImageId,
    cut: skin::Cut,
    dark: bool,
    solid: bool,
    slack: Vec2,
}
/// Reads the picture while the dock goes on.
#[derive(Default)]
struct Loading {
    busy: AtomicBool,
    done: Mutex<Option<Option<skin::Source>>>,
}
/// How long the whole picture stays in memory after it was last needed.
const KEEP: f64 = 6.;
const DARK_INK: Color = Color::hex(0x15151a);

impl Face {
    pub fn new(link: Arc<Link>, ctx: &mut Context) -> Self {
        // It comes out of the edge the first time, too.
        ctx.set(Id::new("dock-away"), Spring::new(1.));
        ctx.set(Id::new("dock-spread"), Spring::new(0.));
        acts::ready(ctx);
        Self {
            link,
            state: State::default(),
            beat: Beat::default(),
            open: false,
            tucked: false,
            frozen: false,
            acts: Default::default(),
            pose: 0.,
            touched: false,
            called: false,
            over_since: None,
            out_since: None,
            cover: None,
            old_cover: None,
            cover_at: f64::NEG_INFINITY,
            spread: false,
            hues: [Color::gray(0.45); 2],
            warm: String::new(),
            tone: None,
            turning: false,
            hole: Rect { min: Vec2::ZERO, max: Vec2::ZERO },
            seen: 0,
            skin: None,
            skin_seen: 0,
            photo_seen: String::new(),
            source: None,
            source_at: 0.,
            loading: Default::default(),
            covered: false,
            fonts: Default::default(),
            dark: false,
            ink: None,
            accent: None,
            accent_seen: None,
            old: None,
            song_at: f64::NEG_INFINITY,
            sign: 1.,
            cursor: None,
            cursor_seen: 0,
            playing: Default::default(),
            liked: Default::default(),
            sings: Default::default(),
            volume: Default::default(),
            volume_at: f64::NEG_INFINITY,
            volume_sent: f64::NEG_INFINITY,
            seek: None,
            used: None,
            #[cfg(test)]
            sung: std::env::var_os("RUSTIFY_DOCK_SONG").is_some(),
        }
    }

    /// Takes over what the rest of the app has sent.
    fn load(&mut self, ctx: &mut Context) {
        let new = self.link.state.lock().unwrap().clone();
        if new.uri != self.state.uri {
            let shown = self.state.song() && self.used.is_some();
            self.old = shown.then(|| (self.state.title.clone(), self.state.artist.clone()));
            self.song_at = ctx.time;
            self.seek = None;
            if shown && new.song() {
                self.present(ctx.time);
            }
        }
        // An empty dock keeps the last song while it leaves.
        if new.song() {
            self.state = new;
        } else {
            self.state = State { uri: String::new(), playing: false, title: self.state.title.clone(), artist: self.state.artist.clone(), ..new };
        }
        self.state.options = self.state.options.sound();
        self.state.options.verses = self.sings.or(self.state.options.verses, ctx.time);
        self.dress(ctx);
        css::apply_to_context(ctx, ACCENT);
        ctx.theme.dark = true;
        ctx.theme.focus_ring = false;
        ctx.theme.reduce_motion = self.state.still;
        if self.state.style.cursor == meter::PICTURE && self.cursor_seen != self.state.cursor.max(1) {
            self.cursor_seen = self.state.cursor.max(1);
            if let Some((old, _)) = self.cursor.take() {
                ctx.remove_image(old);
            }
            self.cursor = cursor::saved().and_then(|p| {
                let aspect = p.width as f32 / p.height as f32;
                // The size it is drawn at, so its edges stay clean.
                let side = (28. * ctx.pixels_per_point) as u32;
                let img = image::DynamicImage::from(image::RgbaImage::from_raw(p.width, p.height, p.rgba)?);
                let img = img.resize(side, side, image::imageops::FilterType::Triangle).into_rgba8();
                Some((ctx.add_image(img.width(), img.height(), img.into_raw()), aspect))
            });
        }
        let mut slot = self.link.cover.lock().unwrap();
        if slot.0 != self.seen {
            self.seen = slot.0;
            let cover = slot.1.take();
            drop(slot);
            if let Some(old) = self.old_cover.take() {
                ctx.remove_image(old);
            }
            self.old_cover = self.cover.take();
            self.cover_at = ctx.time;
            self.hues = cover.as_ref().map_or([Color::gray(0.45); 2], |c| c.hues);
            self.cover = cover.map(|c| ctx.add_image(c.side, c.side, c.rgba));
        }
    }

    /// Font, picture and colors.
    fn dress(&mut self, ctx: &mut Context) {
        let o = &self.state.options;
        if !o.font.is_empty() && !ctx.text.has(&o.font) {
            skin::load_fonts(&mut ctx.text, &mut self.fonts);
        }
        ctx.text.use_font(&o.font);
        let dark = o.text.map(|c| Color::hex(c).luma() < 0.4);
        if o.picture {
            let cut = skin::Cut {
                ppp: ctx.pixels_per_point,
                zoom: o.zoom,
                pan: o.pan,
                blur: o.blur,
                veil: o.veil,
                fade: o.strength,
                dark,
            };
            self.paper(ctx, cut);
        } else if let Some(s) = self.skin.take() {
            ctx.remove_image(s.image);
            self.source = None;
        }
        self.covered = self.skin.as_ref().is_some_and(|s| s.solid);
        let o = &self.state.options;
        let bright = |c: u32| Color::hex(c).luma() > 0.55;
        self.dark = dark.unwrap_or(match &self.skin {
            Some(s) => s.dark,
            None => o.material == PLAIN && o.color.is_some_and(bright),
        });
        // Themes of the app count while nothing here says otherwise.
        let mut theme = self.state.theme;
        let usual = theme.text.unwrap_or(WHITE);
        let goal = match o.text {
            Some(c) => Color::hex(c),
            None if self.dark => DARK_INK,
            None if self.skin.is_some() && usual.luma() < 0.4 => WHITE,
            None => usual,
        };
        let now = self.ink.unwrap_or(goal);
        let far = (now.r - goal.r).abs().max((now.g - goal.g).abs()).max((now.b - goal.b).abs());
        let next = if far < 0.01 || self.state.still { goal } else { now.lerp(goal, 1. - (-ctx.dt / 0.10).exp()) };
        if next != goal {
            ctx.request_repaint();
        }
        self.ink = Some(next);
        if next != usual {
            theme.text = Some(next);
            theme.muted = Some(next.fade(0.74));
            theme.faint = Some(next.fade(0.5));
            theme.icon_color = None;
            theme.icon_hover_bg = None;
        } else {
            // Glass can be bright, so this is lighter than elsewhere.
            theme.muted = Some(theme.muted.unwrap_or(MUTED).lerp(WHITE, 0.35));
        }
        if let Some(c) = o.accent {
            theme.accent = Some(Color::hex(c));
        }
        if theme.accent != self.accent {
            let from = self.accent.unwrap_or(ACCENT);
            let to = theme.accent.unwrap_or(ACCENT);
            let far = (from.r - to.r).abs().max((from.g - to.g).abs()).max((from.b - to.b).abs());
            if far < 0.01 || self.state.still || self.accent_seen.is_none() {
                self.accent = theme.accent;
            } else {
                self.accent = Some(from.lerp(to, 1. - (-ctx.dt / 0.22).exp()));
                theme.accent = self.accent;
                ctx.request_repaint();
            }
        }
        self.accent_seen = Some(());
        css::set_active(theme);
    }

    /// Lays the picture out anew when something about it changed.
    fn paper(&mut self, ctx: &mut Context, cut: skin::Cut) {
        if let Some(new) = self.loading.done.lock().unwrap().take() {
            self.loading.busy.store(false, Ordering::Release);
            self.source = new;
            self.source_at = ctx.time;
            if let Some(s) = &mut self.skin {
                s.cut.ppp = 0.;
            }
        }
        let fresh = self.skin_seen != self.state.skin + 1 || self.photo_seen != self.state.options.photo;
        if !fresh && self.skin.as_ref().is_some_and(|s| s.cut == cut) {
            if self.source.is_some() {
                let left = self.source_at + KEEP - ctx.time;
                if left <= 0. {
                    self.source = None;
                } else {
                    ctx.request_repaint_after(Duration::from_secs_f64(left + 0.01));
                }
            }
            return;
        }
        if fresh || self.source.is_none() {
            // A picture that cannot be read is not asked for again.
            if fresh || self.skin.is_some() {
                self.skin_seen = self.state.skin + 1;
                self.photo_seen.clone_from(&self.state.options.photo);
                self.fetch();
            }
            if self.source.is_none() || fresh {
                return;
            }
        }
        let Some(source) = &self.source else { return };
        self.source_at = ctx.time;
        let layer = skin::Layer::new(source, &cut);
        let image = ctx.add_image(layer.size.0 as u32, layer.size.1 as u32, layer.rgba);
        let new = Skin { image, cut, dark: layer.dark, solid: layer.solid, slack: layer.slack };
        if let Some(old) = self.skin.replace(new) {
            ctx.remove_image(old.image);
        }
        ctx.request_repaint();
    }

    fn fetch(&self) {
        #[cfg(test)]
        let named = || skin::open(&std::fs::read(std::env::var_os("RUSTIFY_DOCK_PICTURE")?).ok()?);
        #[cfg(test)]
        if let Some(p) = self.link.skin.lock().unwrap().clone().or_else(named) {
            *self.loading.done.lock().unwrap() = Some(Some(skin::Source::new(p)));
            return;
        }
        if self.loading.busy.swap(true, Ordering::AcqRel) {
            return;
        }
        let (loading, link) = (self.loading.clone(), self.link.clone());
        let photo = self.state.options.photo.clone();
        std::thread::spawn(move || {
            let source = skin::Source::load(&photo);
            *loading.done.lock().unwrap() = Some(source);
            link.nudge();
        });
    }

    /// Something came from another thread.
    pub fn stale(&self) -> bool {
        self.loading.done.lock().unwrap().is_some() || self.link.cover.lock().unwrap().0 != self.seen
    }
    /// How far the picture can be moved, in points.
    pub fn slack(&self) -> Option<Vec2> {
        self.skin.as_ref().map(|s| s.slack)
    }

    /// Opens it for the keys, or closes it again.
    pub fn call(&mut self) {
        self.called = !self.called && self.state.song();
        self.open = self.called;
        (self.over_since, self.out_since) = (None, None);
    }

    /// The keyboard works the dock while the keys hold it open.
    pub fn key(&mut self, key: Press, now: f64) {
        match key {
            Press::Toggle => {
                let playing = self.playing.or(self.state.playing, now);
                self.playing.set(!playing, now);
                self.link.send(Command::Toggle);
            }
            Press::Next => {
                self.sign = 1.;
                self.link.send(Command::Next);
            }
            Press::Previous => {
                self.sign = -1.;
                self.link.send(Command::Previous);
            }
            Press::Volume(step) if !self.state.locked => {
                let v = (self.volume.or(self.state.volume, now) + step).clamp(0., 1.);
                self.volume.set(v, now);
                self.volume_at = now;
                self.link.send(Command::Volume(v));
            }
            Press::Volume(_) => (),
            Press::Like if self.state.can_like => {
                let on = self.liked.or(self.state.liked, now);
                self.liked.set(!on, now);
                self.link.send(Command::Like);
            }
            Press::Like => (),
            Press::Close => {
                self.called = false;
                self.open = false;
            }
        }
    }

    /// Opens under the pointer and closes a moment after it left.
    fn attend(&mut self, ctx: &mut Context, body: Rect) {
        let now = ctx.time;
        let near = if self.open { body.expand(8.) } else { body };
        let at = ctx.input.pointer.filter(|p| near.contains(*p));
        let edge = std::mem::take(&mut self.touched) || at.is_some_and(|p| p.y < 2.);
        if self.called && self.over_since.is_none() && self.out_since.is_none() && at.is_none() && self.state.song() {
            self.open = true;
            return;
        }
        if at.is_some() || edge {
            self.out_since = None;
            let since = *self.over_since.get_or_insert(now);
            if !self.open && self.state.song() {
                if edge || now - since >= DWELL {
                    self.open = true;
                } else {
                    ctx.request_repaint_after(Duration::from_secs_f64(DWELL - (now - since) + 0.001));
                }
            }
        } else if !ctx.input.down {
            self.over_since = None;
            if self.open {
                let since = *self.out_since.get_or_insert(now);
                if now - since >= LINGER || !self.state.song() {
                    self.open = false;
                    self.called = false;
                } else {
                    ctx.request_repaint_after(Duration::from_secs_f64(LINGER - (now - since) + 0.001));
                }
            }
        }
    }

    fn listen(&mut self, ctx: &mut Context, playing: bool, seen: bool) {
        let posed = playing && seen && self.frozen && !self.open;
        self.pose = ctx.animate_bool(Id::new("dock-pose"), posed, Tuning::new(0.4, 1.)).clamp(0., 1.);
        let alive = playing && seen && !self.state.still && !posed;
        let id = Id::new("dock-life");
        let life = ctx.animate_bool(id, alive, Tuning::new(0.4, 1.)).clamp(0., 1.);
        let b = &mut self.beat;
        b.life = life;
        if life < 0.002 {
            b.rest();
            return;
        }
        let every = match (self.open, self.state.slow) {
            (true, false) => LIVELY,
            (true, true) | (false, false) => CALM,
            (false, true) => CALM * 1.5,
        };
        if self.state.elsewhere {
            b.pretend(ctx.time);
            b.meter.live = 0.;
        } else {
            b.hear(&self.link.sound, ctx.time, every * 0.8);
            #[cfg(test)]
            if self.sung {
                let t = ctx.time as f32;
                b.meter.raw = std::array::from_fn(|i| {
                    let i = i as f32;
                    (0.72 - 0.006 * i + 0.16 * (t * (3. + 0.4 * i) + i).sin()).clamp(0., 1.)
                });
                b.bands = [0.9, 0.7, 0.75, 0.6].map(|v: f32| v * (0.86 + 0.14 * (t * 9. * v).sin()));
                if (t * 2.2).fract() < 2.2 * ctx.dt {
                    b.meter.strike(0.9, 0.45);
                }
            }
            b.meter.live = life;
            b.meter.follow(ctx.dt, self.state.style.speed);
        }
        ctx.request_repaint_after(Duration::from_secs_f64(every));
    }

    /// Gets the letters ready before the dock opens for the first time, while
    /// nothing moves.
    fn prepare(&mut self, ctx: &mut Context) {
        if self.warm == self.state.uri || self.turning || self.open || !self.state.song() {
            return;
        }
        if ctx.time - self.song_at < 1.2 {
            return ctx.request_repaint_after(Duration::from_millis(300));
        }
        self.warm = self.state.uri.clone();
        let k = self.state.options.letters;
        ctx.warm_text("0123456789:", 11.5 * k, Weight::Medium, 1.);
        ctx.warm_text(&self.state.title, 16. * k, Weight::Semibold, 1.);
        ctx.warm_text(&self.state.artist, 13. * k, Weight::Regular, 1.);
        let grown = 3. / (12.5 * ctx.pixels_per_point);
        for step in [6., 7., 8.] {
            ctx.warm_text(&self.state.title, 12.5 * k, Weight::Semibold, step * grown);
        }
    }

    fn liked_now(&mut self, now: f64) -> bool {
        self.liked.or(self.state.liked, now)
    }

    fn look(&self, ppp: f32) -> meter::Look {
        let style = self.state.style;
        let tint = match style.color {
            _ if self.state.options.accent.is_some() => meter::Tint::Plain(accent_color()),
            // Light colors would get lost on a bright ground.
            _ if self.dark => meter::Tint::Plain(text_color()),
            1 => meter::Tint::Plain(self.state.color.map_or(accent_color(), |c| meter::bright(Color::hex(c)))),
            2 => meter::Tint::Pearl,
            _ => meter::Tint::Plain(accent_color()),
        };
        let picture = if style.cursor == meter::PICTURE { self.cursor } else { None };
        meter::Look { style, tint, reach: 12., ppp, picture, pull: 0., near: 0., button: None, room: 21., before: None }
    }

    /// The colors of the body for the chosen material. They take a moment to
    /// change, like everything else.
    fn tint(&mut self, ctx: &mut Context, t: f32) -> [Color; 2] {
        let o = &self.state.options;
        let dark = self.dark;
        // White text has to stay readable on every color.
        let calm = |c: Color| if dark { c } else { c.lerp(Color::BLACK, 1. - (0.26 / c.luma().max(0.26)).min(1.)) };
        let own = o.color.map(|c| calm(Color::hex(c)));
        let goal = match o.material {
            ARTWORK => self.hues.map(|h| BODY.lerp(calm(h), 0.50)),
            PLAIN => [own.unwrap_or(BODY).lerp(WHITE, 0.035), own.unwrap_or(BODY)],
            _ => match own {
                Some(c) => [c.fade(0.82 - 0.42 * o.clear); 2],
                None => self.hues.map(|h| calm(h).fade(0.10)),
            },
        };
        let k = if self.state.still { 1. } else { 1. - (-ctx.dt / 0.10).exp() };
        let now = self.tone.unwrap_or(goal);
        let far = |a: Color, b: Color| (a.r - b.r).abs().max((a.g - b.g).abs()).max((a.b - b.b).abs()).max((a.a - b.a).abs());
        let next: [Color; 2] = std::array::from_fn(|n| if far(now[n], goal[n]) < 0.004 { goal[n] } else { now[n].lerp(goal[n], k) });
        if next != goal {
            ctx.request_repaint();
        }
        self.tone = Some(next);
        if o.material == GLASS || dark {
            return next;
        }
        // Without glass a little more light comes with the size.
        next.map(|c| c.lerp(Color::BLACK, 0.18 * (1. - t)))
    }

    /// How far the body flows along the edge of the screen.
    fn flare(&self, t: f32) -> Vec2 {
        let k = self.state.options.flow;
        let mix = |a: f32, b: f32| a + (b - a) * t;
        vec2(mix(7. + 25. * k, 12. + 42. * k), mix(4. + 11. * k, 10. + 30. * k))
    }

    /// The shape itself: a drop that hangs from the edge and flows into it.
    /// `pull` is how fast it grows, which stretches it.
    fn body(&self, p: &mut Painter, b: Rect, t: f32, pull: f32, tint: [Color; 2]) {
        let o = &self.state.options;
        let flare = self.flare(t);
        let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
        // The usual corners are in the middle of the range.
        let round = |sharp: f32, usual: f32, most: f32| match o.round * 2. {
            k if k < 1. => mix(sharp, usual, k),
            k => mix(usual, most, k - 1.),
        };
        p.liquid(&Liquid {
            rect: b,
            flare: vec2((flare.x * (1. + 0.05 * pull.abs())).min((ROOM.x - b.width()) * 0.5 - 1.), flare.y),
            corner: mix(round(3., 13., 14.), round(4., 30., 50.), t),
            sag: (1.1 * pull).clamp(-4., 8.),
            shadow: 0.68 * o.shadow * t,
            tint,
            clear: 0.14 + 0.48 * o.clear,
            picture: self.skin.as_ref().map(|s| s.image),
            // The strip at rest shows its own part and slides to the top.
            scroll: o.strip * (OPEN.y - REST) * (1. - t),
            outline: (o.outline * (0.6 + 0.4 * t), o.line.map_or_else(text_color, Color::hex)),
        });
    }

    /// Four bars that move with the music. In a pause they lie down as dots.
    fn bars(&self, p: &mut Painter, c: Vec2, size: f32, alpha: f32, look: &meter::Look) {
        for (i, band) in [1usize, 0, 2, 3].into_iter().enumerate() {
            let w = size * 0.19;
            let level = (self.beat.level(band) * self.beat.life).max([0.42, 0.78, 0.56, 0.30][i] * self.pose);
            let h = w + (size - w) * level;
            let x = c.x + (i as f32 - 1.5) * size * 0.31;
            let tone = look.tint.at(i as f32 / 3.);
            p.fill(Rect::from_center_size(vec2(x, c.y), vec2(w, h)), Corner::Capsule, tone.fade(alpha));
        }
    }

    fn picture(&self, ui: &mut Ui, a: Rect, alpha: f32) {
        let whole = Rect { min: Vec2::ZERO, max: Vec2::splat(1.) };
        let corner = match self.state.options.cover {
            SQUARE => Corner::Radius(2.),
            ROUND => Corner::Capsule,
            _ => cover_corner(a.width()),
        };
        let age = (ui.ctx.time - self.cover_at) as f32 / 0.34;
        let turning = age < 1. && !ui.ctx.theme.reduce_motion;
        if turning {
            ui.ctx.request_repaint();
        }
        let (image, angle, side) = match age {
            _ if !turning => (self.cover, 0., 0.),
            t if t < 0.5 => (self.old_cover, t * 2., -1.),
            t => (self.cover, 2. - 2. * t, 1.),
        };
        let angle = angle * std::f32::consts::FRAC_PI_2;
        // Like a card that turns around and shows its other side.
        let size = vec2(a.width() * angle.cos().max(0.03), a.height() * (1. - 0.05 * angle.sin()));
        let at = a.center() + vec2(self.sign * side * a.width() * 0.10 * angle.sin(), 0.);
        let b = Rect::from_center_size(at, size);
        let mut p = ui.painter();
        match image {
            Some(image) => p.image(b, corner, image, whole, Color::gray(1. - 0.4 * angle.sin()).fade(alpha)),
            None => {
                p.gradient(b, corner, Color::hex(0x3a3a3a).fade(alpha), Color::hex(0x181818).fade(alpha), vec2(0.65, 1.));
                p.icon(b.center(), a.width() * 0.44 * angle.cos(), Icon::Music, WHITE.fade(alpha));
            }
        }
    }

    /// Name and artist, on their way between one line and two.
    fn words(&self, ui: &mut Ui, body: Rect, t: f32) {
        let (title, artist) = (&self.state.title, &self.state.artist);
        let o = &self.state;
        let off = vec2(acts::HAIL_WIDE, acts::HAIL_TALL * 0.5) * self.acts.hail;
        let seen = 1. - smooth(self.acts.sung * 1.5);
        let rows = rows(ui.ctx, title, artist, body, t, o, off, seen);
        let age = (ui.ctx.time - self.song_at) as f32;
        let long = acts::arrival(title).max(acts::arrival(artist)) + 0.15;
        if let Some((name, by)) = self.old.as_ref().filter(|_| age < long && !ui.ctx.theme.reduce_motion) {
            let before = self::rows(ui.ctx, name, by, body, t, o, off, seen);
            for (n, s) in [name, by].into_iter().enumerate() {
                acts::arrive(ui, s, &before[n], age - 0.05 * n as f32, true, self.sign, self.hues[0], 0.);
            }
            for (n, s) in [title, artist].into_iter().enumerate() {
                acts::arrive(ui, s, &rows[n], age - 0.07 * n as f32 - 0.12, false, self.sign, meter::bright(self.hues[n]), 0.);
            }
            ui.ctx.request_repaint();
            return;
        }
        for (n, s) in [title, artist].into_iter().enumerate() {
            let r = rows[n];
            if t > 0.999 && self.open {
                look::marquee(ui, r.area, s, r.size, r.weight, r.color);
            } else {
                line(ui, s, &r, t);
            }
        }
    }

    fn controls(&mut self, ui: &mut Ui, body: Rect, t: f32) {
        let now = ui.ctx.time;
        let page = ui.opacity;
        let step = |n: f32| smooth((t - 0.38 - 0.09 * n) / 0.45);
        ui.enabled = self.open && t > 0.5;

        if hearted(&self.state) {
            ui.opacity = page * step(0.);
            let on = self.liked.or(self.state.liked, now);
            if icon(ui, "dock-like", sub(body, body.width() - 53., 18., 36., 36.), Icon::Heart, "", on) {
                self.liked.set(!on, now);
                self.link.send(Command::Like);
            }
        }
        if self.state.can_sing && self.state.options.lyrics {
            ui.opacity = page * step(0.25);
            let on = self.state.options.verses;
            // It pales while this song has nothing to show.
            let pale = ui.ctx.animate_bool(Id::new("dock-speechless"), self.speechless(), Tuning::new(0.35, 1.)).clamp(0., 1.);
            ui.opacity *= 1. - 0.5 * pale;
            let x = body.width() - 53. - if hearted(&self.state) { 37. } else { 0. };
            if icon(ui, "dock-lyrics", sub(body, x, 18., 36., 36.), Icon::Lyrics, "", on) {
                self.sings.set(!on, now);
                self.state.options.verses = !on;
                self.sing(!on, now);
                self.link.send(Command::Lyrics(!on));
                ui.ctx.request_repaint();
            }
        }

        let o = self.state.options.clone();
        let y = 84.;
        let left = match o.volume {
            true => beside(&o),
            // Alone they stand in the middle of their room.
            false => (beside(&o) + body.width() - 20.) * 0.5 - 54.,
        };
        ui.opacity = page * step(0.5);
        if icon(ui, "dock-back", sub(body, left - 9., y - 18., 36., 36.), Icon::Backward, "", false) {
            self.sign = -1.;
            self.link.send(Command::Previous);
        }
        let playing = self.playing.or(self.state.playing, now);
        let push = self.sign * touch::nudge(ui, (now - self.song_at) as f32);
        let button = sub(body, left + 36. + push, y - 18., 36., 36.);
        if play_in(ui, "dock-play", button, playing, self.state.loading, text_color()) {
            self.playing.set(!playing, now);
            self.link.send(Command::Toggle);
        }
        if icon(ui, "dock-next", sub(body, left + 81., y - 18., 36., 36.), Icon::Forward, "", false) {
            self.sign = 1.;
            self.link.send(Command::Next);
        }

        ui.opacity = page * step(1.);
        let x = left + 138.;
        if o.volume {
            self.loudness(ui, body, sub(body, x, y - 17., body.width() - 20. - x, 34.));
        }
        ui.opacity = page * step(1.4);
        self.progress(ui, sub(body, 16., 107., body.width() - 32., 30.));
        ui.opacity = page;
        ui.enabled = true;
    }

    fn loudness(&mut self, ui: &mut Ui, body: Rect, a: Rect) {
        let now = ui.ctx.time;
        let kick = self.beat.meter.kick();
        let real = self.volume.or(self.state.volume, now);
        let mut v = real;
        let open = ui.enabled;
        ui.enabled &= !self.state.locked;
        if touch::speaker(ui, "dock-mute", sub(a, 0., 0., 34., 34.), v, kick, "") {
            self.link.send(Command::Mute);
            self.volume_at = now;
        }
        let b = sub(a, 34., 1., a.width() - 34., 32.);
        let stirred = now - self.volume_at < 0.7;
        if stirred {
            ui.ctx.request_repaint_after(Duration::from_millis(80));
        }
        let over = ui.enabled && ui.ctx.input.pointer.is_some_and(|p| b.contains(p));
        let near = ui.ctx.animate_bool(Id::new("dock-volume-near"), over, Tuning::new(0.22, 1.)).clamp(0., 1.);
        let stir = ui.ctx.animate_bool(Id::new("dock-volume-stir"), stirred, Tuning::new(0.24, 1.)).clamp(0., 1.);
        let swell = touch::Swell { near, stir, beat: kick };
        let ppp = ui.ctx.pixels_per_point;
        let r = ui.in_rect("dock-volume", b, |ui| {
            ui.add(Slider::new(&mut v, 0.0..=1.0).scale(0.56).width(b.width()).track_with(&|p, track, px, lift| {
                swell.draw(p, track, px, lift, ppp);
                true
            }))
        });
        if ui.enabled {
            // The wheel works anywhere over the dock.
            let wheel = ui.scroll_wheel(Id::new("dock-wheel"), body, false, true);
            if wheel.y != 0. {
                v = (v + wheel.y / 56. * 0.05).clamp(0., 1.);
            }
        }
        ui.enabled = open;
        if v != real {
            self.volume.set(v, now);
            self.volume_at = now;
        }
        // Another device hears about it over the network, so not every step.
        let pause = if self.state.elsewhere { 0.15 } else { 0. };
        let waiting = self.volume.0.is_some_and(|(v, _)| v != self.state.volume);
        if (v != real || waiting && r.released) && (now - self.volume_sent >= pause || r.released) {
            self.volume_sent = now;
            self.link.send(Command::Volume(v));
        }
    }

    fn progress(&mut self, ui: &mut Ui, a: Rect) {
        let duration = self.state.duration.max(1);
        let real = self.state.position_now() as f32 / duration as f32;
        let mut pos = self.seek.unwrap_or(real).clamp(0., 1.);
        let k = self.state.options.letters;
        let pad = match (self.state.options.times, duration >= 3_600_000) {
            (false, _) => 4.,
            (_, true) => 54. * k.max(1.),
            _ => 40. * k.max(1.),
        };
        let b = sub(a, pad, 0., a.width() - 2. * pad, a.height());
        let shape = self.beat.meter.shape();
        let mut look = self.look(ui.ctx.pixels_per_point);
        look.before = meter::turning(ui.ctx, Id::new("dock-design"), look.style.shape);
        let x = pos * b.width();
        // In whole points, or it would never come to rest while a song plays.
        let goal = x.round();
        let behind = ui.ctx.animate(Id::new("dock-lean"), goal, Tuning::new(0.34, 0.6));
        look.pull = (goal - behind).clamp(-46., 46.);
        let over = ui.enabled && ui.ctx.input.pointer.is_some_and(|p| b.contains(p));
        look.near = ui.ctx.animate_bool(Id::new("dock-near"), over, Tuning::new(0.2, 1.)).clamp(0., 1.);
        let r = ui.in_rect("dock-seek", b, |ui| {
            ui.add(Slider::new(&mut pos, 0.0..=1.0).tracking().scale(0.52).width(b.width()).track_with(
                &|p, track, px, lift| {
                    look.draw(p, track, px, lift, &shape);
                    true
                },
            ))
        });
        if r.pressed || r.released {
            self.beat.meter.ripple(0.9, 0.5);
        }
        if r.held {
            self.seek = Some(pos);
        }
        if r.released || r.changed && !r.held {
            let ms = (duration as f32 * pos) as u64;
            self.seek = None;
            self.state.position = ms;
            self.state.at = Some(Instant::now());
            self.link.send(Command::Seek(ms));
        }
        let time = |ms: u64| format_ms(ms);
        let shown = (duration as f32 * pos) as u64;
        if self.state.options.times {
            center(ui, sub(a, 0., 0., pad, a.height()), &time(shown), 11.5 * k, Weight::Medium, MUTED);
            center(ui, sub(a, a.width() - pad, 0., pad, a.height()), &time(duration), 11.5 * k, Weight::Medium, MUTED);
        }
        if self.state.playing && self.beat.life == 0. {
            ui.ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}

/// Where a line of text stands and how it looks.
#[derive(Clone, Copy)]
pub(super) struct Row {
    pub area: Rect,
    /// Its size now, and at rest.
    pub size: f32,
    pub rest: f32,
    pub weight: Weight,
    pub color: Color,
}

/// Where everything beside the cover begins.
fn beside(o: &Options) -> f32 {
    if o.cover == NO_COVER { 24. } else { COVER + 34. }
}

/// The heart is there.
fn hearted(s: &State) -> bool {
    s.can_like && s.options.heart
}
/// What the icons beside the name take away from its width.
fn icons(s: &State) -> f32 {
    [22., 62., 98.][hearted(s) as usize + (s.can_sing && s.options.lyrics) as usize]
}
/// The line below the name in the open dock.
pub(super) fn below(s: &State, body: Rect) -> Rect {
    let left = beside(&s.options);
    rect(body.left() + left, body.top() + 41., OPEN.x - left - icons(s), 26.)
}

/// Name and artist: side by side at rest, one below the other when open.
/// `off` moves what stands there at rest, and `seen` is how much of it is shown.
fn rows(ctx: &mut Context, title: &str, artist: &str, body: Rect, t: f32, s: &State, off: Vec2, seen_at_rest: f32) -> [Row; 2] {
    let o = &s.options;
    let middle = REST * 0.5 + off.y;
    let first = 35. + off.x;
    let rest = o.rest;
    let (name, by) = widths(ctx, title, artist, o);
    let mix = |a: f32, b: f32| a + (b - a) * t;
    let k = o.letters;
    let left = beside(o);
    let wide = OPEN.x - left - icons(s);
    let row = |x: f32, y: f32, w: f32, rest: f32, open: [f32; 3], weight, color| Row {
        area: {
            let w = mix(w, wide);
            let y = mix(y, open[1]);
            rect(body.left() + mix(x, open[0]), body.top() + y - 13., w, 26.)
        },
        size: mix(rest, open[2]),
        rest,
        weight,
        color,
    };
    let seen = if rest == WAVES { 0. } else { seen_at_rest }.max(smooth((t - 0.25) / 0.5));
    let title = row(first, middle, name, 12.5 * k, [left, 33., 16. * k], Weight::Semibold, text_color().fade(seen));
    // The artist would run through the name on the straight way, so this line
    // leaves its place and comes back below.
    let (below, shown) = if t < 0.32 { (0., 1. - smooth(t / 0.26)) } else { (1., smooth((t - 0.40) / 0.45)) };
    let shown = if by == 0. && below == 0. { 0. } else { shown };
    let shown = shown * seen_at_rest;
    let away = 8. * (1. - shown) * if below > 0. { 1. } else { -1. };
    let place = |x: f32, y: f32, w: f32| rect(body.left() + x, body.top() + y - 13., w, 26.);
    let artist = Row {
        area: if below > 0. { place(left, 54. - away, wide) } else { place(first + name + 7. - away, middle, by) },
        size: k * if below > 0. { 13. } else { 12.5 },
        rest: 12.5 * k,
        weight: Weight::Regular,
        color: muted_color().fade(shown),
    };
    [title, artist]
}

/// Width of name and artist at rest.
fn widths(ctx: &mut Context, title: &str, artist: &str, o: &Options) -> (f32, f32) {
    let (rest, size) = (o.rest, 12.5 * o.letters);
    if rest == WAVES {
        return (0., 0.);
    }
    let name = (ctx.measure(title, size, Weight::Semibold).x + 1.).min(NAME_WIDE);
    let by = ctx.measure(artist, size, Weight::Regular).x + 1.;
    if rest == NAME_ONLY {
        return (name.ceil(), 0.);
    }
    (name.ceil(), by.min(TEXT_WIDE - name).max(0.).ceil())
}

/// A line that fades out at its end where it does not fit.
fn line(ui: &mut Ui, s: &str, r: &Row, t: f32) {
    let l = ui.layout_text(s.lines().next().unwrap_or(""), &TextStyle::new(r.rest).weight(r.weight));
    let k = r.size / r.rest;
    let ppp = ui.ctx.pixels_per_point;
    let mut at = vec2(r.area.left(), r.area.center().y - l.size.y * k * 0.5);
    if !(0.001..0.999).contains(&t) {
        // Letters are sharp on whole pixels.
        at = vec2((at.x * ppp).round() / ppp, (at.y * ppp).round() / ppp);
    }
    let over = l.size.x * k - r.area.width();
    let mut p = ui.painter();
    if over > 0.5 {
        let feather = Feather { right: 20., ..Default::default() };
        let mask = p.add_mask(r.area, 0., false, feather);
        p.with_mask(mask, |p| p.text_scaled(at, &l, r.color, k, at));
    } else {
        p.text_scaled(at, &l, r.color, k, at);
    }
}

impl App for Face {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        self.load(ctx);
        let now = ctx.time;
        let gone = !self.state.song();
        // It is born as a pearl at the edge, which stretches into the dock, and
        // leaves the same way: together first, then up.
        let wanted = !gone && (self.open || !self.tucked);
        let spread_now = ctx.get::<Spring>(Id::new("dock-spread")).value;
        let away = ctx.animate_bool(Id::new("dock-away"), !wanted && spread_now < 0.12, Tuning::new(0.30, 1.));
        let stretch = if wanted { Tuning::new(0.46, 0.86) } else { Tuning::new(0.24, 1.) };
        let spread = ctx.animate_bool(Id::new("dock-spread"), wanted && away < 0.12, stretch);
        if spread > 0.02 && !self.spread {
            // The words rise while there is more and more room for them.
            self.spread = true;
            if !self.open {
                self.old = Some(Default::default());
                self.song_at = now + 0.10;
            }
        } else if spread < 0.01 {
            self.spread = false;
        }
        let speed = match (self.state.options.motion, self.open) {
            (SOFT, true) => Tuning::new(0.54, 1.),
            (SOFT, false) => Tuning::new(0.44, 1.),
            (QUICK, _) => Tuning::new(0.22, 1.),
            (_, true) => Tuning::new(0.36, 0.84),
            (_, false) => Tuning::new(0.32, 1.),
        };
        let grown = ctx.animate_bool(Id::new("dock-wide"), self.open, speed);
        // The height follows the width, which makes it look soft.
        let tall = ctx.animate_bool(Id::new("dock-tall"), self.open, Tuning::new(speed.response + 0.05, speed.damping));
        let (name, by) = widths(ctx, &self.state.title, &self.state.artist, &self.state.options);
        let liked = self.liked_now(now);
        self.act(ctx, liked, now);
        let verse = self.verse_width(ctx);
        let rest = match (name, by) {
            _ if verse.is_some() => 50. + verse.unwrap_or(0.),
            (0., _) => BORN,
            (name, 0.) => 35. + name + 15.,
            _ => 35. + name + 7. + by + 15.,
        };
        let rest = ctx.animate(Id::new("dock-rest"), rest, Tuning::new(0.38, 0.9));
        let hail = self.acts.hail;
        let rest = BORN + (rest - BORN) * spread + acts::HAIL_WIDE * hail;
        let w = rest + (OPEN.x - rest) * grown;
        let low = REST + acts::HAIL_TALL * hail;
        let h = (low + (OPEN.y - low) * tall).max(REST * 0.7);
        // The part that is out of the screen.
        let y = -(h + 14.) * away;
        let body = rect((ROOM.x - w) * 0.5, y, w, h);
        let was = self.open;
        self.attend(ctx, body);
        if was != self.open {
            ctx.request_repaint();
        }
        self.turning = (spread - f32::from(wanted)).abs() > 0.004 || (tall - f32::from(self.open)).abs() > 0.004 || away > 0.004;
        let still = rect((ROOM.x - rest) * 0.5, 0., rest, low.max(REST)).expand2(vec2(self.flare(0.).x, 0.));
        self.hole = if self.open || grown.abs() > 0.004 {
            rect((ROOM.x - OPEN.x) * 0.5, 0., OPEN.x, OPEN.y).expand2(vec2(self.flare(1.).x, 0.))
        } else {
            still
        };
        let hidden = away > 0.995;
        self.used = if hidden {
            None
        } else if self.open || grown.abs() > 0.004 || tall.abs() > 0.004 || (w - rest).abs() > 0.1 || away > 0.004 || (spread - 1.).abs() > 0.004 || self.acting() {
            Some(Rect { min: Vec2::ZERO, max: ROOM })
        } else {
            let more = self.flare(0.).x + 1.;
            Some(Rect { min: vec2(body.left() - more, 0.), max: vec2(body.right() + more, REST + 1.) })
        };
        self.prepare(ctx);
        let playing = self.playing.or(self.state.playing, now);
        self.listen(ctx, playing && !gone, !hidden);
        if hidden {
            return;
        }
        let t = tall.clamp(0., 1.);
        let pull = ctx.get::<Spring>(Id::new("dock-tall")).velocity.clamp(-7., 7.);
        let pull = if self.state.still { 0. } else { pull };
        let tint = self.tint(ctx, t);
        region(ctx, "dock", Rect { min: Vec2::ZERO, max: ROOM }, |ui| {
            let ppp = ui.ctx.pixels_per_point;
            self.body(&mut ui.painter(), body, t, pull, tint);
            ui.clip = Rect { min: body.min, max: body.max - vec2(0., 1.) };
            let look = self.look(ppp);
            let alone = self.state.options.rest == WAVES;
            let small = vec2(if alone { body.center().x - (body.width() * 0.5 - 20.) * t } else { body.left() + 20. }, body.top() + REST * 0.5);
            let small = small + vec2(if alone { 0. } else { 6. }, acts::HAIL_TALL * 0.5) * hail;
            let mini = smooth((hail - 0.12) / 0.6) * (1. - smooth(t / 0.2));
            let love = self.love_room(now) * (1. - smooth(t / 0.2));
            let heart = vec2(body.right() - 35., body.top() + 36.);
            self.glow(ui, body, small.lerp(heart, smooth(t * 2.)), now);
            // The pearl rolls to where the bars are and comes apart into them.
            let ready = smooth((spread - 0.72) / 0.26);
            let bars = (1. - smooth(t / 0.30)) * ready * (1. - mini) * (1. - love);
            if bars > 0.01 {
                self.bars(&mut ui.painter(), small, 13. * (1. - 0.4 * love), bars, &look);
            }
            if mini > 0.01 {
                // A small copy of the cover presents the song.
                let side = 13. + 17. * mini.min(1.) + 2. * (hail - 1.).max(0.);
                self.picture(ui, Rect::from_center_size(small, Vec2::splat(side)), mini * (1. - love));
            }
            if love > 0.01 {
                self.heart_at_rest(ui, small, now);
            }
            if ready < 0.99 && t < 0.3 {
                let size = 11. * (1. - away).clamp(0., 1.) * (1. - 0.35 * ready);
                let at = vec2(body.center().x, small.y).lerp(small, smooth(spread));
                let mut p = ui.painter();
                p.shadow(Rect::from_center_size(at, Vec2::splat(size)), Corner::Capsule, 6., PEARL.fade(0.55 * (1. - ready)));
                meter::pearl(&mut p, at, vec2(size * (1. + 0.5 * (spread * 3.).min(1.) * (1. - ready)), size), 0.9, 1. - ready);
            }
            let come = smooth((t - 0.06) / 0.34);
            if come > 0.01 && self.state.options.cover == NO_COVER {
                // The words lead to the app then.
                ui.enabled = self.open && t > 0.5;
                let r = hit(ui, "dock-words", sub(body, 16., 16., body.width() - 16. - icons(&self.state).max(60.), 48.), "").0;
                ui.enabled = true;
                if r.clicked() {
                    self.link.send(Command::Show);
                    (self.open, self.called) = (false, false);
                }
            } else if come > 0.01 {
                let big = body.min + vec2(17. + COVER * 0.5, 17. + COVER * 0.5);
                let side = 13. + (COVER - 13.) * tall.max(0.);
                let a = Rect::from_center_size(small.lerp(big, t), Vec2::splat(side));
                ui.enabled = self.open;
                let (r, hover) = hit(ui, "dock-cover", a, "");
                let d = press(ui, &r);
                ui.enabled = true;
                let jump = if t > 0.5 && self.state.options.heart { self.pearls(ui, heart, a.center(), now) } else { 0. };
                let k = 1. + 0.025 * hover - 0.04 * d + jump;
                self.picture(ui, a.scale_from_center(k, k), come);
                if r.clicked() {
                    self.link.send(Command::Show);
                    self.open = false;
                    self.called = false;
                }
            }
            if self.spread {
                self.words(ui, body, t);
                self.verse(ui, body, t, now);
            }
            if t > 0.38 {
                self.controls(ui, body, t);
            }
        });
    }
}
const PEARL: Color = meter::PEARL;

#[cfg(test)]
mod tests {
    use super::*;
    use rust_glass::{input::Event as E, overlay::Overlay};

    fn state(n: usize) -> State {
        let songs = [("Night Drive", "Mira Vale"), ("Everything we left behind in the long summer rain", "The Paper Lanterns, Anouk")];
        State {
            uri: format!("spotify:track:{n}"),
            title: songs[n].0.into(),
            artist: songs[n].1.into(),
            playing: true,
            can_like: true,
            can_sing: true,
            duration: 214_000,
            position: 71_000,
            at: Some(Instant::now()),
            volume: 0.62,
            ..Default::default()
        }
    }
    fn cover(n: u32) -> Cover {
        let art = image::RgbImage::from_fn(300, 300, |x, y| {
            let (u, v) = (x as f32 / 300., y as f32 / 300.);
            let d = ((u - 0.6).powi(2) + (v - 0.4).powi(2)).sqrt();
            let c = Color::from_hsv((0.94 - 0.35 * v + 0.5 * n as f32) % 1., 0.7, (1.1 - d).clamp(0.2, 1.));
            image::Rgb([c.r, c.g, c.b].map(|v| (v * 255.) as u8))
        });
        Cover::new(art.into(), 126)
    }
    fn set() -> (Arc<Link>, Overlay, Face) {
        let link = Arc::new(Link::new(Arc::new(EqShared::new()), None));
        let mut host = Overlay::new();
        let face = Face::new(link.clone(), &mut host.ctx);
        *link.state.lock().unwrap() = state(0);
        (link, host, face)
    }
    const PPP: f32 = 1.5;
    const SIZE: (usize, usize) = ((ROOM.x * PPP) as usize, (ROOM.y * PPP) as usize);

    struct Clock(f64);
    impl Clock {
        fn run(&mut self, host: &mut Overlay, face: &mut Face, seconds: f64, first: &[E]) {
            for n in 0..(seconds * 120.).ceil() as usize {
                self.0 += 1. / 120.;
                host.step(face, SIZE, PPP, self.0, if n == 0 { first } else { &[] });
            }
        }
    }

    #[test]
    fn it_opens_at_the_edge_and_closes_after_the_pointer_left() {
        let (_, mut host, mut face) = set();
        let mut clock = Clock(0.);
        clock.run(&mut host, &mut face, 1., &[E::Focus(true)]);
        assert!(!face.open && face.used.is_some_and(|r| r.height() < 30.));
        // Passing by is not enough.
        clock.run(&mut host, &mut face, 0.03, &[E::PointerMoved(vec2(ROOM.x * 0.5, 20.))]);
        clock.run(&mut host, &mut face, 0.2, &[E::PointerLeft]);
        assert!(!face.open);
        clock.run(&mut host, &mut face, 0.02, &[E::PointerMoved(vec2(ROOM.x * 0.5, 0.))]);
        assert!(face.open);
        clock.run(&mut host, &mut face, 0.2, &[E::PointerLeft]);
        assert!(face.open);
        clock.run(&mut host, &mut face, 1., &[]);
        assert!(!face.open);
    }

    #[test]
    fn controls_send_what_they_say() {
        let (link, mut host, mut face) = set();
        let mut clock = Clock(0.);
        clock.run(&mut host, &mut face, 0.5, &[E::Focus(true), E::PointerMoved(vec2(ROOM.x * 0.5, 0.))]);
        clock.run(&mut host, &mut face, 0.8, &[]);
        let left = (ROOM.x - OPEN.x) * 0.5 + COVER + 34.;
        let mut click = |x: f32, y: f32| {
            clock.run(&mut host, &mut face, 0.03, &[E::PointerMoved(vec2(x, y))]);
            clock.run(&mut host, &mut face, 0.03, &[E::PointerDown]);
            clock.run(&mut host, &mut face, 0.03, &[E::PointerUp]);
            link.queue.lock().unwrap().drain(..).collect::<Vec<_>>()
        };
        assert_eq!(click(left + 9., 84.), [Command::Previous]);
        assert_eq!(click(left + 54., 84.), [Command::Toggle]);
        assert_eq!(click(left + 99., 84.), [Command::Next]);
        assert_eq!(click(left + 155., 84.), [Command::Mute]);
        assert_eq!(click(ROOM.x * 0.5 + OPEN.x * 0.5 - 35., 36.), [Command::Like]);
        assert!(matches!(click(ROOM.x * 0.5, 122.)[..], [Command::Seek(ms)] if ms.abs_diff(107_000) < 6_000));
        assert_eq!(click((ROOM.x - OPEN.x) * 0.5 + 50., 60.), [Command::Show]);
    }

    #[test]
    fn the_button_for_the_lyrics_switches_the_line_that_is_sung() {
        let (link, mut host, mut face) = set();
        let mut clock = Clock(0.);
        clock.run(&mut host, &mut face, 1.3, &[E::Focus(true), E::PointerMoved(vec2(ROOM.x * 0.5, 0.))]);
        let at = vec2((ROOM.x + OPEN.x) * 0.5 - 72., 36.);
        let mut click = |clock: &mut Clock, face: &mut Face| {
            clock.run(&mut host, face, 0.03, &[E::PointerMoved(at)]);
            clock.run(&mut host, face, 0.03, &[E::PointerDown]);
            clock.run(&mut host, face, 0.03, &[E::PointerUp]);
            let sent = link.queue.lock().unwrap().drain(..).collect::<Vec<_>>();
            for c in &sent {
                if let Command::Lyrics(on) = c {
                    link.state.lock().unwrap().options.verses = *on;
                }
            }
            clock.run(&mut host, face, 0.6, &[]);
            sent
        };
        assert_eq!(click(&mut clock, &mut face), [Command::Lyrics(true)]);
        assert!(face.acts.sung < 0.01, "the lines are not there yet");
        link.state.lock().unwrap().lines = Some(Arc::new(vec![(0, "All night long".into())]));
        assert_eq!(click(&mut clock, &mut face), [Command::Lyrics(false)]);
        assert!(face.acts.sung < 0.01);
        assert_eq!(click(&mut clock, &mut face), [Command::Lyrics(true)]);
        assert!(face.acts.sung > 0.9);
        click(&mut clock, &mut face);
        // A song without lines says so, and then the artist is back.
        link.state.lock().unwrap().lines = Some(Default::default());
        click(&mut clock, &mut face);
        assert!(face.acts.sung > 0.9 && face.speechless());
        click(&mut clock, &mut face);
        click(&mut clock, &mut face);
        click(&mut clock, &mut face);
        assert!(face.acts.sung < 0.05);
    }

    #[test]
    fn hidden_parts_leave_no_trace_and_the_others_still_work() {
        let (link, mut host, mut face) = set();
        {
            let o = &mut link.state.lock().unwrap().options;
            (o.cover, o.heart, o.volume, o.times, o.lyrics) = (NO_COVER, false, false, false, false);
        }
        let mut clock = Clock(0.);
        clock.run(&mut host, &mut face, 1.3, &[E::Focus(true), E::PointerMoved(vec2(ROOM.x * 0.5, 0.))]);
        let left = (ROOM.x - OPEN.x) * 0.5;
        let mut click = |x: f32, y: f32| {
            clock.run(&mut host, &mut face, 0.03, &[E::PointerMoved(vec2(x, y))]);
            clock.run(&mut host, &mut face, 0.03, &[E::PointerDown]);
            clock.run(&mut host, &mut face, 0.03, &[E::PointerUp]);
            link.queue.lock().unwrap().drain(..).collect::<Vec<_>>()
        };
        // Without the volume the buttons stand in the middle.
        let mid = left + (24. + OPEN.x - 20.) * 0.5;
        assert_eq!(click(mid - 45., 84.), [Command::Previous]);
        assert_eq!(click(mid, 84.), [Command::Toggle]);
        assert_eq!(click(mid + 45., 84.), [Command::Next]);
        assert_eq!(click(left + OPEN.x - 35., 36.), []);
        assert_eq!(click(left + OPEN.x - 90., 84.), []);
        assert_eq!(click(left + 60., 36.), [Command::Show]);
    }

    #[test]
    fn a_picture_colors_the_letters_and_goes_again() {
        let (link, mut host, mut face) = set();
        link.state.lock().unwrap().playing = false;
        link.state.lock().unwrap().options.picture = true;
        let sand = image::RgbaImage::from_pixel(900, 300, image::Rgba([244, 214, 130, 255]));
        *link.skin.lock().unwrap() = Some(sand);
        let mut clock = Clock(0.);
        clock.run(&mut host, &mut face, 1.5, &[]);
        assert!(face.covered && face.dark && face.ink == Some(DARK_INK));
        // Between the letters, whichever stand there.
        let row = &host.pixels()[(20 * SIZE.0 + SIZE.0 / 2 - 60) * 4..][..40 * 4];
        assert!(row.chunks_exact(4).any(|p| p[2] > 200), "the sand is seen");
        // The large copy is let go, and then nothing happens any more.
        clock.run(&mut host, &mut face, KEEP + 0.5, &[]);
        assert!(face.source.is_none());
        assert!(!host.ctx.wants_repaint() && host.ctx.repaint_deadline().is_none());
        // It is read again when it lies in another way.
        link.state.lock().unwrap().options.zoom = 2.;
        clock.run(&mut host, &mut face, 0.2, &[]);
        assert_eq!(face.skin.as_ref().unwrap().cut.zoom, 2.);
        link.state.lock().unwrap().options.picture = false;
        clock.run(&mut host, &mut face, 1., &[]);
        assert!(!face.covered && !face.dark && face.skin.is_none() && face.ink == Some(WHITE));
    }

    #[test]
    fn without_a_cover_a_note_stands_in_its_place() {
        let (link, mut host, mut face) = set();
        link.state.lock().unwrap().playing = false;
        let mut clock = Clock(0.);
        clock.run(&mut host, &mut face, 1.5, &[E::Focus(true), E::PointerMoved(vec2(ROOM.x * 0.5, 0.))]);
        let at = |x: f32, y: f32| {
            let i = ((y * PPP) as usize * SIZE.0 + (x * PPP) as usize) * 4;
            host.pixels()[i + 1]
        };
        let left = (ROOM.x - OPEN.x) * 0.5;
        assert!(at(left + 24., 40.) > at(left + 8., 40.) + 12, "the place of the cover is lighter than the body");
        assert_eq!(at(left + OPEN.x - 110., 60.), at(left + OPEN.x - 100., 60.));
    }

    #[test]
    fn old_settings_keep_the_usual_look() {
        let old: Options = serde_json::from_str(r#"{"on":true,"material":2,"size":1.1}"#).unwrap();
        assert_eq!(old, Options { on: true, material: PLAIN, size: 1.1, ..Default::default() });
        let wild = Options { zoom: f32::NAN, letters: 40., pan: [-1., f32::INFINITY], outline: 99., ..old.clone() }.sound();
        assert_eq!((wild.zoom, wild.letters, wild.pan, wild.outline), (1., 1.2, [0., 0.5], 5.));
        assert_eq!(wild.plain(), Options { on: true, ..Default::default() });
    }

    #[test]
    fn keys_open_it_until_the_pointer_has_come_and_gone() {
        let (link, mut host, mut face) = set();
        let mut clock = Clock(0.);
        clock.run(&mut host, &mut face, 1., &[E::Focus(true)]);
        face.tucked = true;
        clock.run(&mut host, &mut face, 1., &[]);
        assert!(face.used.is_none());
        face.call();
        clock.run(&mut host, &mut face, 3., &[]);
        assert!(face.open && face.used.is_some());
        face.key(Press::Volume(0.05), clock.0);
        face.key(Press::Next, clock.0);
        assert_eq!(link.queue.lock().unwrap().drain(..).collect::<Vec<_>>(), [Command::Volume(0.67), Command::Next]);
        clock.run(&mut host, &mut face, 0.5, &[E::PointerMoved(vec2(ROOM.x * 0.5, 60.))]);
        clock.run(&mut host, &mut face, 1., &[E::PointerLeft]);
        assert!(!face.open && !face.called);
        face.call();
        clock.run(&mut host, &mut face, 0.5, &[]);
        face.call();
        clock.run(&mut host, &mut face, 1., &[]);
        assert!(face.used.is_none());
    }

    #[test]
    fn an_empty_dock_leaves_the_screen() {
        let (link, mut host, mut face) = set();
        let mut clock = Clock(0.);
        clock.run(&mut host, &mut face, 1., &[]);
        *link.state.lock().unwrap() = State::default();
        clock.run(&mut host, &mut face, 1.2, &[]);
        assert!(face.used.is_none());
        assert!(host.pixels().iter().all(|v| *v == 0));
        assert!(!host.ctx.wants_repaint());
    }

    #[test]
    fn a_paused_dock_draws_nothing_new() {
        let (link, mut host, mut face) = set();
        link.state.lock().unwrap().playing = false;
        let mut clock = Clock(0.);
        clock.run(&mut host, &mut face, 2., &[]);
        assert!(!host.ctx.wants_repaint() && host.ctx.repaint_deadline().is_none());
        assert_eq!(host.step(&mut face, SIZE, PPP, 2.1, &[]), None);
    }

    /// A made up desktop with a browser and a picture on it.
    fn desktop(x: u32, y: u32) -> [u8; 3] {
        let (u, v) = (x as f32 / SIZE.0 as f32, y as f32 / SIZE.1 as f32);
        if x > SIZE.0 as u32 / 2 {
            let c = Color::from_hsv((0.55 + 0.35 * u + 0.2 * (v * 5.).sin()) % 1., 0.65, 0.35 + 0.6 * (1. - v));
            let c = if (x / 34 + y / 34) % 5 == 0 { c.lerp(Color::WHITE, 0.6) } else { c };
            return [c.r, c.g, c.b].map(|v| (v * 255.) as u8);
        }
        match (y, x / 6 % 7) {
            (0..=54, _) => [222, 224, 230],
            (y, w) if y % 24 < 9 && w != 3 && x > 60 => [52, 54, 62],
            _ => [250, 250, 252],
        }
    }
    /// Shows the desktop to the glass.
    fn look_around(host: &mut Overlay, desktop: fn(u32, u32) -> [u8; 3]) {
        let step = rust_glass::liquid::Backdrop::step_for(PPP);
        let size = (SIZE.0.div_ceil(step), SIZE.1.div_ceil(step));
        let cells: Vec<_> = (0..size.0 * size.1)
            .map(|i| {
                let mut sum = [0.; 3];
                for k in 0..step * step {
                    let c = desktop((i % size.0 * step + k % step) as u32, (i / size.0 * step + k / step) as u32);
                    (0..3).for_each(|n| sum[n] += c[n] as f32 / 255. / (step * step) as f32);
                }
                sum
            })
            .collect();
        host.backdrop.see(size, step, [0, 0, size.0, size.1], &cells, None);
    }

    /// Puts the picture over the desktop.
    fn save(host: &Overlay, name: &str) {
        let Some(dir) = std::env::var_os("RUSTIFY_DEMO_DIR") else { return };
        let (w, h) = SIZE;
        let mut out = image::RgbaImage::from_fn(w as u32, h as u32, |x, y| {
            let [r, g, b] = desktop(x, y);
            image::Rgba([r, g, b, 255])
        });
        for (p, q) in out.pixels_mut().zip(host.pixels().chunks_exact(4)) {
            let left = 255 - q[3] as u32;
            for k in 0..3 {
                p.0[k] = (q[2 - k] as u32 + p.0[k] as u32 * left / 255).min(255) as u8;
            }
        }
        out.save(PathBuf::from(dir).join(name)).unwrap();
    }

    #[test]
    #[ignore = "films the dock into RUSTIFY_DEMO_DIR"]
    fn dock_film() {
        let (link, mut host, mut face) = set();
        link.show_cover(Some(cover(0)));
        face.sung = true;
        look_around(&mut host, desktop);
        let mut clock = Clock(0.);
        let mut film = |host: &mut Overlay, face: &mut Face, seconds: f64, first: &[E], name: &str, every: usize| {
            for n in 0..(seconds * 120.) as usize {
                clock.0 += 1. / 120.;
                host.step(face, SIZE, PPP, clock.0, if n == 0 { first } else { &[] });
                if every > 0 && n % every == 0 {
                    save(host, &format!("dock-{name}-{:02}.png", n / every));
                }
            }
            if every == 0 {
                save(host, &format!("dock-{name}.png"));
            }
        };
        film(&mut host, &mut face, 0.9, &[E::Focus(true)], "in", 6);
        film(&mut host, &mut face, 1., &[], "rest", 0);
        film(&mut host, &mut face, 0.6, &[E::PointerMoved(vec2(234., 0.))], "open", 6);
        film(&mut host, &mut face, 1., &[E::PointerMoved(vec2(334., 122.))], "opened", 0);
        *link.state.lock().unwrap() = state(1);
        link.show_cover(Some(cover(1)));
        film(&mut host, &mut face, 0.6, &[], "turn", 8);
        film(&mut host, &mut face, 1., &[E::PointerMoved(vec2(434., 84.))], "turned", 0);
        film(&mut host, &mut face, 0.35, &[E::PointerLeft], "wait", 0);
        film(&mut host, &mut face, 0.5, &[], "close", 6);
        film(&mut host, &mut face, 1., &[], "long", 0);
        link.state.lock().unwrap().playing = false;
        film(&mut host, &mut face, 1., &[], "paused", 0);
        let looks: [(&str, fn(&mut Options)); 11] = [
            ("tinted", |o| o.color = Some(0x3b1d5c)),
            ("clear", |o| o.clear = 1.),
            ("artwork", |o| o.material = ARTWORK),
            ("plain", |o| (o.material, o.color, o.flow) = (PLAIN, Some(0x12355b), 1.)),
            ("waves", |o| (o.rest, o.flow) = (WAVES, 0.2)),
            // These need a file in RUSTIFY_DOCK_PICTURE.
            ("picture", |o| o.picture = true),
            ("picture-font", |o| (o.picture, o.font, o.cover, o.round, o.outline) = (true, "Segoe Print".into(), SQUARE, 0.8, 2.5)),
            ("picture-blur", |o| (o.picture, o.blur, o.strength, o.text) = (true, 0.6, 0.6, Some(0xffffff))),
            ("picture-zoom", |o| (o.picture, o.zoom, o.pan, o.volume, o.times) = (true, 1.8, [0.5, 0.3], false, false)),
            ("bright", |o| (o.material, o.color, o.cover, o.round) = (PLAIN, Some(0xffd76a), ROUND, 0.)),
            ("bare", |o| (o.cover, o.heart, o.letters, o.accent, o.shadow) = (NO_COVER, false, 1.2, Some(0xff6b9a), 1.)),
        ];
        for (name, choose) in looks {
            *link.state.lock().unwrap() = state(0);
            choose(&mut link.state.lock().unwrap().options);
            film(&mut host, &mut face, 1.4, &[E::PointerLeft], &format!("{name}-rest"), 0);
            film(&mut host, &mut face, 1., &[E::PointerMoved(vec2(234., 0.))], name, 0);
        }
    }

    #[test]
    #[ignore = "films a new song, a heart and lyrics into RUSTIFY_DEMO_DIR"]
    fn dock_acts_film() {
        let (link, mut host, mut face) = set();
        link.show_cover(Some(cover(0)));
        face.sung = true;
        look_around(&mut host, desktop);
        let mut clock = Clock(0.);
        clock.run(&mut host, &mut face, 2., &[E::Focus(true)]);
        let mut film = |host: &mut Overlay, face: &mut Face, seconds: f64, first: &[E], name: &str| {
            for n in 0..(seconds * 30.) as usize {
                clock.run(host, face, 4. / 120. - 1e-6, if n == 0 { first } else { &[] });
                save(host, &format!("act-{name}-{n:03}.png"));
            }
        };
        *link.state.lock().unwrap() = state(1);
        link.show_cover(Some(cover(1)));
        film(&mut host, &mut face, 3.6, &[], "1song");
        link.state.lock().unwrap().liked = true;
        film(&mut host, &mut face, 2., &[], "2heart");
        *link.state.lock().unwrap() = State { liked: false, ..state(1) };
        film(&mut host, &mut face, 1., &[E::PointerMoved(vec2(234., 0.))], "3open");
        link.state.lock().unwrap().liked = true;
        film(&mut host, &mut face, 1.7, &[], "4love");
        *link.state.lock().unwrap() = state(0);
        link.show_cover(Some(cover(0)));
        film(&mut host, &mut face, 1.4, &[], "5turn");
        {
            let mut s = link.state.lock().unwrap();
            let lines = ["We were driving through the night", "Every light a little word", "And all of the things that I never could say were waiting outside in the rain for you", "♪"];
            s.lines = Some(Arc::new(lines.into_iter().enumerate().map(|(n, l)| (n as u64 * 2_000, l.to_string())).collect()));
            s.options.verses = true;
            (s.position, s.at) = (0, Some(Instant::now()));
        }
        // The song runs with the real clock. The dock is open for the first half.
        let begun = Instant::now();
        for n in 0..14 * 30 {
            if n == 6 * 30 {
                (link.state.lock().unwrap().position, link.state.lock().unwrap().at) = (0, Some(Instant::now()));
                clock.run(&mut host, &mut face, 0.001, &[E::PointerLeft]);
            }
            clock.run(&mut host, &mut face, 4. / 120. - 1e-6, &[]);
            save(&host, &format!("act-6verse-{n:03}.png"));
            std::thread::sleep(Duration::from_secs_f64((n + 1) as f64 / 30.).saturating_sub(begun.elapsed()));
        }
    }

    #[test]
    fn a_new_song_presents_itself_and_makes_room_again() {
        let (link, mut host, mut face) = set();
        let mut clock = Clock(0.);
        clock.run(&mut host, &mut face, 2., &[]);
        let low = face.used.unwrap().height();
        *link.state.lock().unwrap() = State { playing: false, ..state(1) };
        clock.run(&mut host, &mut face, 1., &[]);
        assert!(face.acts.hail > 0.9);
        clock.run(&mut host, &mut face, 3., &[]);
        assert_eq!(face.used.unwrap().height(), low);
        assert!(!host.ctx.wants_repaint() && host.ctx.repaint_deadline().is_none());
        // A heart is celebrated once, and then nothing moves any more.
        link.state.lock().unwrap().liked = true;
        clock.run(&mut host, &mut face, 0.5, &[]);
        assert!(face.love(clock.0).is_some());
        clock.run(&mut host, &mut face, 2., &[]);
        assert!(!host.ctx.wants_repaint() && face.love(clock.0).is_none());
        // Songs that were liked before are not.
        *link.state.lock().unwrap() = State { liked: true, ..state(0) };
        clock.run(&mut host, &mut face, 0.2, &[]);
        assert!(face.love(clock.0).is_none());
    }

    /// A calm picture in the colours of mother-of-pearl. The dock is in the
    /// middle of its upper edge.
    const WALL: (u32, u32) = (1240, 420);
    fn wall(x: u32, y: u32) -> [u8; 3] {
        let c = studio::wall(x as f32 / WALL.0 as f32, y as f32 / WALL.1 as f32);
        [c.r, c.g, c.b].map(|v| (v * 255.) as u8)
    }

    /// The covers of songs that do not exist, as in the other pictures.
    fn sleeve(n: usize) -> Cover {
        let hue = [0.58, 0.95][n];
        let art = image::RgbImage::from_fn(300, 300, |x, y| {
            let (u, v) = (x as f32 / 300., y as f32 / 300.);
            let d = ((u - 0.4).powi(2) + (v - 0.52).powi(2)).sqrt();
            let ring = ((d * 12.).sin() * 0.5 + 0.5).powi(3);
            let c = Color::from_hsv((hue + 0.12 * v) % 1., 0.75 - 0.3 * ring, 0.25 + 0.65 * ring);
            image::Rgb([c.r, c.g, c.b].map(|v| (v * 255.) as u8))
        });
        Cover::new(art.into(), 126)
    }

    #[test]
    #[ignore = "draws the dock of the README into RUSTIFY_DEMO_DIR"]
    fn dock_showcase() {
        let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR")).join("dock");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        const LEFT: u32 = (WALL.0 - SIZE.0 as u32) / 2;
        let (link, mut host, mut face) = set();
        link.show_cover(Some(sleeve(0)));
        face.sung = true;
        look_around(&mut host, |x, y| wall(x + LEFT, y));
        let (mut clock, mut count) = (Clock(0.), 0);
        clock.run(&mut host, &mut face, 2., &[E::Focus(true)]);
        let mut film = |host: &mut Overlay, face: &mut Face, seconds: f64, first: &[E]| {
            for n in 0..(seconds * 30.) as usize {
                clock.run(host, face, 4. / 120. - 1e-6, if n == 0 { first } else { &[] });
                let mut out = image::RgbImage::from_fn(WALL.0, WALL.1, |x, y| image::Rgb(wall(x, y)));
                for (i, q) in host.pixels().chunks_exact(4).enumerate() {
                    let p = out.get_pixel_mut(LEFT + (i % SIZE.0) as u32, (i / SIZE.0) as u32);
                    for k in 0..3 {
                        p.0[k] = (q[2 - k] as u32 + p.0[k] as u32 * (255 - q[3] as u32) / 255).min(255) as u8;
                    }
                }
                out.save(dir.join(format!("{count:03}.png"))).unwrap();
                count += 1;
            }
        };
        film(&mut host, &mut face, 0.8, &[]);
        film(&mut host, &mut face, 1.6, &[E::PointerMoved(vec2(234., 0.))]);
        *link.state.lock().unwrap() = state(1);
        link.show_cover(Some(sleeve(1)));
        film(&mut host, &mut face, 1.6, &[E::PointerMoved(vec2(334., 122.))]);
        *link.state.lock().unwrap() = state(0);
        link.show_cover(Some(sleeve(0)));
        film(&mut host, &mut face, 1.2, &[E::PointerMoved(vec2(280., 84.))]);
        film(&mut host, &mut face, 1.6, &[E::PointerLeft]);
    }

    #[test]
    #[ignore = "measures the time of a frame in a release build"]
    fn dock_cost() {
        let (link, mut host, mut face) = set();
        link.show_cover(Some(cover(0)));
        look_around(&mut host, desktop);
        let mut now = 0.;
        let mut time = |host: &mut Overlay, face: &mut Face, n: usize, step: f64, first: &[E], name: &str| {
            let start = Instant::now();
            let mut area = 0;
            let mut worst = 0;
            for k in 0..n {
                now += step;
                let t = Instant::now();
                if let Some(p) = host.step(face, SIZE, PPP, now, if k == 0 { first } else { &[] }) {
                    area += (p[2] - p[0]) * (p[3] - p[1]);
                }
                worst = worst.max(t.elapsed().as_micros());
            }
            eprintln!("{name}: {:.0} us a frame, {worst} us at most, {} pixels", start.elapsed().as_micros() as f64 / n as f64, area / n);
        };
        time(&mut host, &mut face, 240, 1. / 240., &[E::Focus(true)], "coming in");
        time(&mut host, &mut face, 300, 1. / 30., &[], "at rest");
        time(&mut host, &mut face, 100, 1. / 240., &[E::PointerMoved(vec2(234., 0.))], "opening");
        time(&mut host, &mut face, 300, 1. / 60., &[], "open");
        let start = Instant::now();
        (0..100).for_each(|_| look_around(&mut host, desktop));
        eprintln!("a view with its blur: {:.0} us", start.elapsed().as_micros() as f64 / 100.);
        time(&mut host, &mut face, 4, 1. / 60., &[], "open over something that moves");
        link.state.lock().unwrap().playing = false;
        time(&mut host, &mut face, 300, 1. / 60., &[], "paused");
        let photo = image::RgbaImage::from_fn(2048, 1365, |x, y| image::Rgba([(x / 9) as u8, (y / 7) as u8, (x ^ y) as u8, 255]));
        *link.skin.lock().unwrap() = Some(photo);
        link.state.lock().unwrap().options.picture = true;
        time(&mut host, &mut face, 100, 1. / 240., &[E::PointerLeft], "a picture comes");
        time(&mut host, &mut face, 100, 1. / 240., &[E::PointerMoved(vec2(234., 0.))], "opening with a picture");
        for (blur, name) in [(0., "moving the picture"), (0.7, "moving a blurred picture")] {
            link.state.lock().unwrap().options.blur = blur;
            let start = Instant::now();
            for n in 0..60 {
                link.state.lock().unwrap().options.pan[1] = n as f32 / 60.;
                time(&mut host, &mut face, 1, 1. / 60., &[], "");
            }
            eprintln!("{name}: {:.0} us", start.elapsed().as_micros() as f64 / 60.);
        }
    }

    /// `NACRE_GAME` is a script that fills the screen with a window and saves
    /// what it sees at the top as the picture it is given.
    #[cfg(windows)]
    #[test]
    #[ignore = "fills this screen for a few seconds"]
    fn dock_over_a_game() {
        use windows::Win32::{Foundation::{HWND, POINT}, UI::WindowsAndMessaging::*};
        let script = std::env::var("NACRE_GAME").expect("NACRE_GAME");
        for (full, there) in [(0, true), (super::super::HIDE, false)] {
            let link = Arc::new(Link::new(Arc::new(EqShared::new()), None));
            *link.state.lock().unwrap() = state(0);
            {
                let o = &mut link.state.lock().unwrap().options;
                (o.captured, o.full) = (true, full);
            }
            super::super::window::spawn(link.clone(), false);
            std::thread::sleep(Duration::from_millis(900));
            let mut game = std::process::Command::new("powershell")
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", &script, &format!("{script}.{full}.png")])
                .spawn()
                .unwrap();
            let (begun, mut seen, mut through) = (Instant::now(), 0, 0);
            while game.try_wait().unwrap().is_none() && begun.elapsed().as_secs() < 20 {
                std::thread::sleep(Duration::from_millis(100));
                let w = HWND(link.window.load(Ordering::Acquire) as *mut _);
                let mut r = Default::default();
                unsafe {
                    let _ = GetWindowRect(w, &mut r);
                    let class = |w| {
                        let mut name = [0u16; 64];
                        GetClassNameW(w, &mut name);
                        String::from_utf16_lossy(&name)
                    };
                    if class(GetForegroundWindow()).contains("WindowsForms") {
                        seen += IsWindowVisible(w).as_bool() as usize;
                        through += (WindowFromPoint(POINT { x: (r.left + r.right) / 2, y: 12 }) != w) as usize;
                    }
                }
            }
            eprintln!("setting {full}: seen {seen} times over the game, {through} times the mouse went through");
            link.quit.store(true, Ordering::Release);
            link.nudge();
            std::thread::sleep(Duration::from_millis(300));
            assert!(if there { seen > 20 && through > 20 } else { seen < 12 });
        }
    }

    /// Opens the real window and says what it needs.
    #[cfg(windows)]
    #[test]
    #[ignore = "shows the dock on this screen for a quarter of a minute"]
    fn dock_window() {
        use windows::Win32::{
            Foundation::{HANDLE, HWND, LPARAM, WPARAM},
            System::Threading::GetCurrentProcess,
            UI::WindowsAndMessaging::{GetForegroundWindow, PostMessageW, WM_HOTKEY, WM_KEYDOWN, WM_MOUSEMOVE},
        };
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn QueryProcessCycleTime(process: HANDLE, cycles: *mut u64) -> i32;
        }
        // Process times come in steps that are longer than what is measured.
        let used = || unsafe {
            let mut n = 0;
            QueryProcessCycleTime(GetCurrentProcess(), &mut n);
            n as f64
        };
        let (start, first) = (Instant::now(), used());
        while start.elapsed().as_millis() < 300 {}
        let second = (used() - first) / start.elapsed().as_secs_f64();
        std::env::set_var("RUSTIFY_DOCK_SONG", "1");
        let link = Arc::new(Link::new(Arc::new(EqShared::new()), None));
        *link.state.lock().unwrap() = state(0);
        link.show_cover(Some(cover(0)));
        let begun = Instant::now();
        super::window::spawn(link.clone(), true);
        let phase = |name: &str, seconds: f64, hand: bool| {
            let (start, cpu) = (Instant::now(), used());
            while start.elapsed().as_secs_f64() < seconds {
                std::thread::sleep(Duration::from_millis(100));
                if hand {
                    // Windows scales this for the window by itself.
                    let w = HWND(link.window.load(Ordering::Acquire) as *mut _);
                    unsafe { PostMessageW(Some(w), WM_MOUSEMOVE, WPARAM(0), LPARAM((ROOM.x * 0.5) as isize)).unwrap() };
                }
            }
            let frames = super::window::FRAMES.lock().unwrap().iter().filter(|f| f.0[0] / 1e3 > (start - begun).as_secs_f64()).count();
            eprintln!("{name}: {:.0} frames a second, {:.2} % of one core", frames as f64 / start.elapsed().as_secs_f64(), 100. * (used() - cpu) / second / start.elapsed().as_secs_f64());
        };
        let change = |f: &dyn Fn(&mut State)| {
            f(&mut link.state.lock().unwrap());
            link.nudge();
        };
        phase("coming in", 1.5, false);
        phase("at rest, hidden from captures", 4., false);
        change(&|s| s.options.captured = true);
        phase("at rest, seen by captures", 3., false);
        let before = super::window::FRAMES.lock().unwrap().len();
        phase("opening", 0.8, true);
        let frames = super::window::FRAMES.lock().unwrap()[before..].to_vec();
        let mut gaps: Vec<f64> = frames.windows(2).filter(|w| w[0].1 && w[1].1).map(|w| w[1].0[0] - w[0].0[0]).collect();
        for w in frames.windows(2).filter(|w| w[0].1 && w[1].0[0] - w[0].0[0] > 6.) {
            let l = w[0].0;
            eprintln!("late: at {:.0} ms, drawing {:.1}, window {:.1}, waiting {:.1}", l[0] - frames[0].0[0], l[1] - l[0], l[2] - l[1], w[1].0[0] - l[2]);
        }
        gaps.sort_by(f64::total_cmp);
        let at = |k: f64| gaps[((gaps.len() - 1) as f64 * k) as usize];
        eprintln!("{} frames while it opens, {:.1} ms apart, 95 % within {:.1} ms, at most {:.1} ms", gaps.len(), at(0.5), at(0.95), at(1.));
        phase("open, touched", 1.5, true);
        phase("open", 3., false);
        change(&|s| s.playing = false);
        let w = HWND(link.window.load(Ordering::Acquire) as *mut _);
        // The pointer leaves.
        unsafe { PostMessageW(Some(w), 0x02A3, WPARAM(0), LPARAM(0)).unwrap() };
        phase("closing", 1.5, false);
        phase("paused", 3., false);
        // The keys bring it to the front, and Escape gives the front back.
        let front = || unsafe { GetForegroundWindow() };
        let before = front();
        unsafe { PostMessageW(Some(w), WM_HOTKEY, WPARAM(1), LPARAM(0)).unwrap() };
        phase("called", 0.7, false);
        eprintln!("the dock is in front: {}", front() == w);
        unsafe { PostMessageW(Some(w), WM_KEYDOWN, WPARAM(0x1B), LPARAM(0)).unwrap() };
        phase("sent away", 0.7, false);
        eprintln!("the front is as before: {}", front() == before);
        change(&|s| *s = State::default());
        phase("leaving", 1., false);
        phase("gone", 2., false);
        link.quit.store(true, Ordering::Release);
        link.nudge();
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(link.window.load(Ordering::Acquire), 0);
    }
}
