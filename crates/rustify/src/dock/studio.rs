//! The page where the dock gets its look. Its upper part is the dock itself,
//! drawn by the same code as the one on the screen, over a made up desktop.
use super::face::{Face, OPEN, REST, ROOM};
use super::*;
use look::smooth;
use rust_glass::{input::Event as Input, liquid::Backdrop, overlay::Overlay, paint::Feather};

/// Height of the made up desktop, and of the choice below it.
const VIEW: f32 = 236.;
const TABS: f32 = 54.;
/// The desktop in pixels. It is soft enough to be drawn larger.
pub(super) const WALL: (usize, usize) = (320, 100);
/// Fonts of Windows with a character of their own come first.
const FONTS: [&str; 12] = [
    "Segoe Print", "Ink Free", "Comic Sans MS", "Segoe Script", "Bahnschrift", "Georgia", "Impact", "Consolas", "Cooper Black",
    "Gabriola", "Trebuchet MS", "Palatino Linotype",
];
const LETTER_COLORS: [u32; 6] = [0xffffff, 0x15151a, 0xffe9b8, 0x9fd8ff, 0xffb3d1, 0xb6f2c8];
const BAR_COLORS: [u32; 6] = [0xffffff, 0x15151a, 0xff6b9a, 0x4aa8ff, 0xffc23d, 0x6fe0b0];

/// The parts of the page.
const PARTS: [(&str, Icon); 6] = [
    ("Themes", Icon::Palette), ("Background", Icon::Photo), ("Text", Icon::Quote), ("Content", Icon::ListBullet), ("Shape", Icon::Widen),
    ("Behavior", Icon::Gear),
];

/// Black or white, whichever is seen on this color.
pub(super) fn on_top(c: Color) -> Color {
    if 0.3 * c.r + 0.59 * c.g + 0.11 * c.b > 0.6 { Color::BLACK } else { WHITE }
}

pub struct Studio {
    host: Overlay,
    face: Face,
    pub(super) link: Arc<Link>,
    sent: Option<State>,
    art: Option<String>,
    task: Option<tokio::task::JoinHandle<()>>,
    /// The desktop: its colors, and as a picture.
    pub(super) wall: Vec<[f32; 3]>,
    pub(super) wall_image: Option<ImageId>,
    image: Option<ImageId>,
    size: (usize, usize),
    /// Where the glass looked last.
    looked: Option<([i32; 2], usize)>,
    drawn: f64,
    stepped: f64,
    open: bool,
    was_open: bool,
    moved: f32,
    tab: usize,
    /// How far the page has to go back up, because another part of it is shown, or down if it is less than 0.
    pub jump: f32,
    /// It goes back up in sight of the listener, to the words that just appeared there.
    pub glide: bool,
    /// The picture that was looked for last, and whether there is one to switch on.
    kept: (String, bool),
    query: String,
    /// All fonts are shown instead of the picked ones, and the one of the dock that is not among those.
    all: bool,
    pinned: Option<String>,
    names: Vec<String>,
    search: Option<std::sync::mpsc::Receiver<Vec<String>>>,
    /// The look before it was reset.
    pub(super) before: Option<Options>,
    /// The themes, and the one below the pointer.
    pub(super) shelf: looks::Shelf,
    pub(super) trying: Option<Options>,
}
impl Drop for Studio {
    fn drop(&mut self) {
        if let Some(t) = self.task.take() {
            t.abort()
        }
    }
}

/// Mother-of-pearl, for `u` and `v` from 0 to 1.
pub(super) fn wall(u: f32, v: f32) -> Color {
    let mut c = Color::hex(0x101a3a).lerp(Color::hex(0x2a1540), u);
    for (at, wide, color) in [(0.16, 0.30, 0x3f8cff), (0.46, 0.26, 0xff7fb0), (0.74, 0.24, 0x7de8c8), (0.97, 0.2, 0xffc27a)] {
        let line = at + 0.10 * (v * 4.2 + at * 9.).sin() - 0.12 * v;
        let near = (-((u - line) / wide * 2.6).powi(2)).exp();
        let folds = 0.72 + 0.28 * ((u - line) * 46. + v * 5.).sin();
        c = c.lerp(Color::hex(color), 0.85 * near * folds);
    }
    c
}

/// The part of the desktop behind `cells`, each `side` points wide, that begin at `left` in a view of `size`.
pub(super) fn seen(wall: &[[f32; 3]], cells: (usize, usize), side: f32, left: f32, size: Vec2) -> Vec<[f32; 3]> {
    (0..cells.0 * cells.1)
        .map(|i| {
            let (x, y) = ((i % cells.0) as f32 * side + left, (i / cells.0) as f32 * side);
            let u = (x / size.x * WALL.0 as f32).clamp(0., WALL.0 as f32 - 1.) as usize;
            let v = (y / size.y * WALL.1 as f32).clamp(0., WALL.1 as f32 - 1.) as usize;
            wall[v * WALL.0 + u]
        })
        .collect()
}
/// The pixels of a window as a picture. There its colors are multiplied by their coverage.
pub(super) fn straight(pixels: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(pixels.len());
    for p in pixels.as_chunks::<4>().0 {
        let a = p[3] as u32;
        match a {
            0 => out.extend([0; 4]),
            255 => out.extend([p[2], p[1], p[0], 255]),
            _ => out.extend([p[2], p[1], p[0]].map(|v| (v as u32 * 255 / a).min(255) as u8).into_iter().chain([p[3]])),
        }
    }
    out
}

impl Studio {
    fn new(ctx: &mut Context, sound: Arc<EqShared>) -> Self {
        let link = Arc::new(Link::new(sound, ctx.waker()));
        let mut host = Overlay::beside(ctx);
        let face = Face::new(link.clone(), &mut host.ctx);
        let wall: Vec<_> = (0..WALL.0 * WALL.1)
            .map(|i| {
                let c = wall((i % WALL.0) as f32 / WALL.0 as f32, (i / WALL.0) as f32 / WALL.1 as f32);
                [c.r, c.g, c.b]
            })
            .collect();
        let (tell, search) = std::sync::mpsc::channel();
        let find = ctx.text.search();
        let waker = ctx.waker();
        std::thread::spawn(move || {
            let _ = tell.send(find("Aaé0"));
            if let Some(w) = waker {
                w.wake()
            }
        });
        Self {
            host,
            face,
            link,
            sent: None,
            art: None,
            task: None,
            wall,
            wall_image: None,
            image: None,
            size: (0, 0),
            looked: None,
            drawn: ctx.time,
            stepped: f64::NEG_INFINITY,
            open: true,
            was_open: false,
            moved: 0.,
            tab: 0,
            jump: 0.,
            glide: false,
            kept: (String::new(), skin::kept("").is_some()),
            query: String::new(),
            all: false,
            pinned: None,
            names: Vec::new(),
            search: Some(search),
            before: None,
            shelf: Default::default(),
            trying: None,
        }
    }

    #[cfg(test)]
    pub fn show(&mut self, tab: usize, open: bool) {
        (self.tab, self.open) = (tab, open);
    }

    /// The window lost its pictures.
    pub fn lose(&mut self) {
        (self.wall_image, self.image, self.size) = (None, None, (0, 0));
        self.shelf.lose()
    }

    fn hang_wall(&mut self, ctx: &mut Context) {
        if self.wall_image.is_none() {
            let bytes = self.wall.iter().flat_map(|c| [c[0], c[1], c[2], 1.].map(|v| (v * 255.) as u8)).collect();
            self.wall_image = Some(ctx.add_image(WALL.0 as u32, WALL.1 as u32, bytes));
        }
    }

    /// Draws the dock anew if anything about it changed.
    fn step(&mut self, ctx: &mut Context, state: State, ppp: f32, left: f32, area: Rect) {
        let now = ctx.time;
        let mut due = self.open != self.was_open || self.face.stale() || self.host.ctx.wants_repaint();
        due |= self.host.ctx.repaint_deadline().is_some_and(|t| t <= now);
        if self.sent.as_ref().is_none_or(|s| !s.alike(&state)) {
            *self.link.state.lock().unwrap() = state.clone();
            self.sent = Some(state);
            due = true;
        }
        let size = ((ROOM.x * ppp).round() as usize, (ROOM.y * ppp).round() as usize);
        due |= size != self.size;
        self.link.side.store((face::COVER * ppp).round() as u32, Ordering::Relaxed);

        let place = [(left - area.left()).round() as i32, (area.width()).round() as i32];
        if self.looked != Some((place, size.0)) {
            self.looked = Some((place, size.0));
            let step = Backdrop::step_for(ppp);
            let cells = (size.0.div_ceil(step), size.1.div_ceil(step));
            // From cells to the pixels of the desktop.
            let k = step as f32 / size.0 as f32 * self.width(ctx, ppp);
            let behind = seen(&self.wall, cells, k, place[0] as f32, vec2(area.width(), VIEW));
            self.host.backdrop.see(cells, step, [0, 0, cells.0, cells.1], &behind, None);
            due = true;
        }
        due |= self.host.backdrop.moving();
        // Twice as often as this nobody sees.
        if due && now - self.stepped < 1. / 130. {
            return ctx.request_repaint();
        }
        if due {
            self.stepped = now;
            self.was_open = self.open;
            (self.face.open, self.face.called) = (self.open, self.open);
            let mine = css::active();
            let first = std::mem::replace(&mut self.size, size) != size;
            let events = [Input::Focus(true)];
            let part = self.host.step(&mut self.face, size, ppp, now, if first { &events } else { &[] });
            css::set_active(mine);
            if part.is_some() {
                let new = ctx.add_image(size.0 as u32, size.1 as u32, straight(self.host.pixels()));
                if let Some(old) = self.image.replace(new) {
                    ctx.remove_image(old);
                }
            }
        }
        if self.host.ctx.wants_repaint() || self.host.backdrop.moving() {
            ctx.request_repaint();
        } else if let Some(t) = self.host.ctx.repaint_deadline() {
            ctx.request_repaint_after(Duration::from_secs_f64((t - now).max(0.001)));
        }
    }

    /// What it leaves behind in the window.
    fn leave(mut self) -> (looks::Shelf, Vec<ImageId>) {
        (std::mem::take(&mut self.shelf), self.image.take().into_iter().chain(self.wall_image.take()).collect())
    }
    /// Goes to a list of the fonts, with the one of the dock in it.
    fn list_fonts(&mut self, all: bool, font: &str) {
        self.all = all;
        self.pinned = Some(font.to_owned()).filter(|f| !f.is_empty() && !FONTS.contains(&f.as_str()))
    }

    /// Width of the room in points of the page.
    fn width(&self, ctx: &Context, ppp: f32) -> f32 {
        ROOM.x * ppp / ctx.pixels_per_point
    }
}

impl Desk {
    /// Lets go of the page a moment after it was left.
    pub fn tidy_studio(&mut self, ctx: &mut Context) {
        if self.v.studio.as_ref().is_none_or(|s| self.route == Route::Studio || ctx.time - s.drawn < 1.5) {
            return;
        }
        if let Some(s) = self.v.studio.take() {
            let (shelf, images) = s.leave();
            shelf.images().chain(images).for_each(|i| ctx.remove_image(i));
        }
        // Pictures that nothing shows any more go too.
        let worn = std::iter::once(&self.extra.dock);
        let looks = self.extra.dock_looks.iter().map(|l| &l.options).filter(|o| o.picture);
        let used = worn.chain(looks).map(|o| o.photo.clone()).collect();
        std::thread::spawn(move || skin::tidy(&used));
    }

    pub fn take_dock_picture(&mut self, ctx: &mut Context, name: Option<String>) {
        let Some(name) = name else {
            return ctx.toast(Some(Icon::Warning), tr("This image can't be read. Try a PNG, JPG, WebP or SVG."));
        };
        let o = &mut self.extra.dock;
        o.photo = name;
        (o.picture, o.zoom, o.pan, o.strip) = (true, 1., [0.5; 2], 0.5);
        self.v.dock_skins += 1;
        if let Some(s) = &mut self.v.studio {
            s.kept = (o.photo.clone(), true);
        }
        self.save();
        ctx.request_repaint();
    }

    pub fn take_dock_font(&mut self, ctx: &mut Context, name: Option<String>) {
        let Some(name) = name else {
            return ctx.toast(Some(Icon::Warning), tr("This file is not a font. Try a TTF or OTF."));
        };
        skin::load_fonts(&mut ctx.text, &mut self.v.dock_fonts);
        if let Some(s) = &mut self.v.studio {
            if !s.names.contains(&name) {
                s.names.push(name.clone());
                in_order(&mut s.names)
            }
            s.list_fonts(s.all, &name)
        }
        self.extra.dock.font = name;
        self.v.dock_skins += 1;
        self.save();
        ctx.request_repaint();
    }

    /// The dock as the page shows it, with a made up song if there is none.
    pub(super) fn sample_state(&self, position: Option<u64>) -> State {
        let state = self.dock_state();
        if state.song() {
            return state;
        }
        State {
            uri: "sample".into(),
            title: tr("Name of the song").into(),
            artist: tr("Artist").into(),
            playing: true,
            // Without a song there is no sound to look at.
            elsewhere: true,
            can_like: true,
            can_sing: true,
            duration: 214_000,
            position: position.unwrap_or(71_000),
            volume: 0.6,
            locked: false,
            ..state
        }
    }

    pub fn dock_studio(&mut self, ui: &mut Ui) {
        if action(ui, tr("Back"), Icon::ChevronLeft, false) {
            if self.v.past.last() == Some(&Route::Nacre) {
                self.history_back();
            } else {
                self.v.next_transition = Some(Transition::SlideX(-1.));
                self.go(Route::Nacre);
            }
        }
        page_title(ui, tr("Your dock"));
        let mut s = match self.v.studio.take() {
            Some(s) => s,
            None => {
                skin::load_fonts(&mut ui.ctx.text, &mut self.v.dock_fonts);
                Studio::new(ui.ctx, self.player.sound())
            }
        };
        s.drawn = ui.ctx.time;
        if let Some(names) = s.search.as_ref().and_then(|r| r.try_recv().ok()) {
            (s.names, s.search) = (names, None);
            in_order(&mut s.names);
            let font = self.extra.dock.font.clone();
            s.list_fonts(s.all, &font)
        }
        s.hang_wall(ui.ctx);
        if POSSIBLE {
            self.studio_switch(ui)
        }
        let query = std::mem::take(&mut self.v.settings_query);
        let mut o = self.extra.dock.sound();
        if s.kept.0 != o.photo {
            s.kept = (o.photo.clone(), skin::kept(&o.photo).is_some())
        }
        let was = o.clone();

        // The dock stays in sight while the rows go by below it.
        let window = ui.clip;
        let mut head = row(ui, VIEW + 12. + TABS);
        // How far the page is beyond the place where the dock begins to stay.
        let past = (window.top() + 8. - head.top()).max(0.);
        if window.height() > 600. {
            head = head.translate(vec2(0., past));
        }
        let mask = ui.mask;
        ui.clip.min.y = ui.clip.min.y.max(head.bottom() + 4.);
        let list = Rect { min: vec2(window.left(), head.bottom() + 4.), max: window.max };
        ui.mask = ui.painter().add_mask(list, 0., false, Feather { top: 12., ..Default::default() });
        let page = ui.opacity;
        let age = look::entrance(ui.ctx, ("studio", s.tab));
        let t = if ui.ctx.theme.reduce_motion { 1. } else { smooth(age / 0.26) };
        ui.opacity = page * t;
        if age < 0.26 {
            ui.ctx.request_repaint();
        }
        // It comes up from a little below.
        ui.space(8. + 14. * (1. - t));
        let had = s.before.clone();
        match s.tab {
            0 => self.studio_looks(ui, &mut s, &mut o),
            1 => two_columns(ui, "ground", &mut (&mut *self, &mut s, &mut o), |x, ui| x.0.studio_picture(ui, x.1, x.2), |x, ui| x.0.studio_material(ui, x.1, x.2)),
            2 => self.studio_letters(ui, &mut s, &mut o),
            3 => two_columns(ui, "parts", &mut (&mut *self, &mut o), |x, ui| x.0.studio_opened(ui, x.1), |x, ui| x.0.studio_rest(ui, x.1)),
            4 => two_columns(ui, "shape", &mut (&mut *self, &mut o), |x, ui| x.0.studio_body(ui, x.1), |x, ui| x.0.studio_place(ui, x.1)),
            _ => two_columns(ui, "behavior", &mut (&mut *self, &mut o), |x, ui| x.0.studio_keys(ui, x.1), |x, ui| x.0.studio_when(ui, x.1)),
        }
        ui.space(6.);
        if o != was && s.before == had {
            s.before = None;
        }
        // The themes have this in their own words, and what the dock does is no look.
        match s.before.take().filter(|_| (1..5).contains(&s.tab)) {
            Some(old) => {
                if action(ui, tr("Undo"), Icon::ChevronLeft, false) {
                    o = old;
                } else {
                    s.before = Some(old);
                }
            }
            None if (1..5).contains(&s.tab) && o != o.plain() => {
                if action(ui, tr("Reset the look"), Icon::Repeat, false) {
                    s.before = Some(o.clone());
                    o = o.plain();
                }
            }
            None if s.tab == 0 && o == was => s.before = had,
            None => (),
        }
        self.v.settings_query = query;
        ui.opacity = page;
        ui.mask = mask;
        ui.clip = window;

        self.studio_view(ui, &mut s, sub(head, 0., 0., head.width(), VIEW), &mut o);
        let tab = s.tab;
        studio_tabs(ui, sub(head, 0., VIEW + 12., head.width(), TABS), &mut s.tab);
        if s.tab != tab {
            (s.jump, s.trying) = (past, None);
            s.list_fonts(false, &o.font);
        } else if s.glide {
            s.jump = past;
            s.glide = past > 0.;
        }
        self.extra.dock = o;
        self.v.studio = Some(s);
    }

    /// The dock on its desktop. A hand can move the picture there.
    fn studio_view(&mut self, ui: &mut Ui, s: &mut Studio, a: Rect, o: &mut Options) {
        // A window on its way into the taskbar has no room for it.
        if a.width() < 60. {
            return;
        }
        let (r, _) = hit(ui, "studio-view", a, tr("Preview"));
        // A point of the dock in points of the page.
        let k = o.size * (a.width() / (ROOM.x * o.size)).min(1.);
        if r.pressed {
            s.moved = 0.;
        }
        if let Some(slack) = s.face.slack().filter(|_| o.picture) {
            if r.hovered || r.held {
                ui.ctx.cursor = rust_glass::context::Cursor::Grab;
            }
            if r.held {
                let d = r.delta / k;
                if s.open {
                    if slack.x > 1. {
                        o.pan[0] = (o.pan[0] - d.x / slack.x).clamp(0., 1.);
                    }
                    if slack.y > 1. {
                        o.pan[1] = (o.pan[1] - d.y / slack.y).clamp(0., 1.);
                    }
                } else {
                    o.strip = (o.strip - d.y / (OPEN.y - REST)).clamp(0., 1.);
                }
            }
        }
        s.moved += r.delta.x.abs() + r.delta.y.abs();
        if r.clicked() && s.moved < 4. {
            s.open ^= true;
        }

        let mut state = self.sample_state(s.sent.as_ref().filter(|p| p.uri == "sample").map(|p| p.position_now()));
        // Below the pointer a theme is only tried on.
        state.options = s.trying.take().unwrap_or_else(|| o.clone());
        let art = self.audio.now_playing.as_ref().and_then(|t| t.art.pick(300));
        if s.art != art && !cfg!(test) {
            s.art = art.clone();
            if let Some(t) = s.task.take() {
                t.abort()
            }
            s.link.side.store((face::COVER * k * ui.ctx.pixels_per_point) as u32, Ordering::Relaxed);
            match art.filter(|u| u.starts_with("https://")) {
                Some(url) => s.task = Some(self.jobs.dock_cover(url, s.link.clone())),
                None => s.link.show_cover(None),
            }
        }

        let ppp = ui.ctx.pixels_per_point * k;
        let spare = a.width() - ROOM.x * k;
        let goal = a.left()
            + match o.place {
                LEFT => spare.min(12.),
                RIGHT => (spare - 12.).max(0.),
                _ => spare * 0.5,
            };
        s.step(ui.ctx, state, ppp, goal, a);
        let left = a.left() + ui.ctx.animate(Id::new("studio-place"), goal - a.left(), Tuning::new(0.4, 1.));
        let whole = Rect { min: Vec2::ZERO, max: Vec2::splat(1.) };
        let sharp = ui.ctx.pixels_per_point;
        let mut p = ui.painter();
        if let Some(wall) = s.wall_image {
            p.image(a, look::TILE, wall, whole, Color::WHITE);
        }
        if let Some(image) = s.image {
            // On whole pixels, so its letters stay sharp.
            let at = vec2((left * sharp).round() / sharp, (a.top() * sharp).round() / sharp);
            let size = vec2(s.size.0 as f32, s.size.1 as f32) / sharp;
            let mask = p.add_mask(a, look::TILE, false, Default::default());
            p.with_mask(mask, |p| p.image(Rect { min: at, max: at + size }, 0., image, whole, Color::WHITE));
        }
        p.stroke(a, look::TILE, 1., Color::white(0.10));
        let names = [tr("At rest"), tr("Opened")];
        let widest = names.iter().map(|n| ui.ctx.measure(n, 14., Weight::Semibold).x).fold(0., f32::max);
        let wide = (2. * widest + 56.).min(a.width() - 20.);
        let b = Rect::from_center_size(vec2(a.center().x, a.bottom() - 25.), vec2(wide, 32.));
        ui.painter().fill(b, Corner::Capsule, Color::black(0.46));
        let mut on = usize::from(s.open);
        ui.in_rect("studio-open", b, |ui| ui.add(segments(&mut on, &names).width(wide)));
        s.open = on == 1;
    }

    fn studio_slider(&self, ui: &mut Ui, key: &str, label: &str, value: &mut f32, (low, high): (f32, f32)) {
        let b = nacre::line(ui, label);
        ui.in_rect(key, b, |ui| ui.add(Slider::new(value, low..=high).width(b.width())));
    }

    fn studio_picture(&mut self, ui: &mut Ui, s: &mut Studio, o: &mut Options) {
        section_title(ui, tr("Your image"));
        let a = row(ui, 70.);
        let mut p = ui.painter();
        p.fill(a, look::ROW, Color::white(0.044));
        let frame = sub(a, 12., 11., 48., 48.);
        p.fill(frame, look::ROW, Color::white(0.07));
        p.icon(frame.center(), 21., Icon::Photo, if o.picture { accent_color() } else { MUTED });
        drop(p);
        let label = tr("Choose image");
        let wide = ui.ctx.measure(label, 14., Weight::Semibold).x + 34.;
        let more = if s.kept.1 { 62. } else { 0. };
        let w = (a.width() - 72. - wide - 26. - more).max(1.);
        text(ui, sub(a, 74., 11., w, 25.), tr("Background image"), 15., Weight::Medium, text_color());
        let about = if o.picture { tr("Drag it in the preview to move it.") } else { tr("You can also drop the file on this page.") };
        text(ui, sub(a, 74., 36., w, 22.), about, 13., Weight::Regular, muted_color());
        if s.kept.1 {
            ui.in_rect("studio-picture", sub(a, a.width() - wide - 12. - 60., 19., 50., 32.), |ui| {
                ui.add(toggle(&mut o.picture).scale(0.86))
            });
        }
        if pill(ui, "studio-file", sub(a, a.width() - wide - 12., 17., wide, 36.), label, None, !s.kept.1) {
            self.jobs.take_dock_picture(None);
        }
        if o.picture {
            self.studio_slider(ui, "studio-zoom", tr("Zoom"), &mut o.zoom, skin::ZOOM);
            self.studio_slider(ui, "studio-strip", tr("Part seen at rest"), &mut o.strip, (0., 1.));
            self.studio_slider(ui, "studio-blur", tr("Blur"), &mut o.blur, (0., 1.));
            self.studio_slider(ui, "studio-veil", tr("Text contrast"), &mut o.veil, (0., 1.));
            self.studio_slider(ui, "studio-strength", tr("Image opacity"), &mut o.strength, (0., 1.));
        }
    }

    fn studio_material(&mut self, ui: &mut Ui, s: &mut Studio, o: &mut Options) {
        section_title(ui, tr("Material"));
        let enabled = ui.enabled;
        // Below a picture that covers everything none of this is seen.
        ui.enabled &= !(o.picture && s.face.covered);
        let names = [tr("Liquid glass"), tr("Artwork"), tr("Plain")];
        self.dock_choice(ui, "dock-material", tr("Kind"), &mut o.material, &names);
        let active = ui.enabled;
        ui.enabled &= o.material != ARTWORK;
        let b = nacre::line(ui, tr("Color"));
        colors(ui, "dock-color", b, &mut o.color, &COLORS, None);
        ui.enabled = active && o.material == GLASS;
        self.studio_slider(ui, "dock-clear", tr("Transparency"), &mut o.clear, (0., 1.));
        ui.enabled = enabled;
        if o.picture && s.face.covered {
            para(ui, tr("Your image covers all of it. Make the image less opaque to see it."))
        }
    }

    fn studio_letters(&mut self, ui: &mut Ui, s: &mut Studio, o: &mut Options) {
        two_columns(ui, "letters", &mut (&mut *self, &mut *o), |x, ui| {
            let b = nacre::line(ui, tr("Text color"));
            colors(ui, "studio-text", b, &mut x.1.text, &LETTER_COLORS, None);
        }, |x, ui| x.0.studio_slider(ui, "studio-letters", tr("Text size"), &mut x.1.letters, LETTERS));
        ui.space(4.);
        let a = row(ui, 40.);
        let label = tr("Add a font file");
        let wide = ui.ctx.measure(label, 14., Weight::Semibold).x + 34.;
        text(ui, sub(a, 0., 0., (a.width() - wide - 240.).max(60.), 40.), tr("Font"), 19., Weight::Bold, text_color());
        if pill(ui, "studio-font-file", sub(a, a.width() - wide, 2., wide, 36.), label, None, false) {
            self.jobs.take_dock_font(None);
        }
        let find = (a.width() - wide - 110.).min(220.);
        if find > 90. {
            let b = sub(a, a.width() - wide - 10. - find, 2., find, 36.);
            ui.in_rect("studio-find", b, |ui| ui.add(TextEdit::new(&mut s.query).search().hint(tr("Search fonts")).width(find)));
        }
        self.font_in_use(ui, o);
        let query = s.query.trim().to_lowercase();
        // Two lists, and in neither of them a font changes its place when it is chosen.
        let b = row(ui, 32.);
        let every = tf("All {count}|fonts", &[("count", &format_count(s.names.len() as u64 + 1))]);
        let mut x = 0.;
        for (all, label) in [(false, tr("Picked|fonts")), (true, every.as_str())] {
            let wide = button_width(ui, label, 13., 26., 0.);
            let on = query.is_empty() && s.all == all;
            if chip(ui, ("fonts", all), sub(b, x, 2., wide, 28.), label, 13., on) {
                s.query.clear();
                s.list_fonts(all, &o.font)
            }
            x += wide + 8.
        }
        let query = s.query.trim().to_lowercase();
        let has = |n: &str| s.names.iter().any(|x| x == n);
        let names: Vec<&str> = if !query.is_empty() {
            s.names.iter().map(|n| n.as_str()).filter(|n| n.to_lowercase().contains(&query)).collect()
        } else if s.all {
            std::iter::once("").chain(s.names.iter().map(|n| n.as_str())).collect()
        } else {
            std::iter::once("").chain(s.pinned.as_deref()).chain(FONTS.into_iter().filter(|n| has(n))).collect()
        };
        if names.is_empty() {
            para(ui, tr("No font has this name."));
        }
        const TILE: f32 = 62.;
        const GAP: f32 = 8.;
        let columns = (ui.available_width() / 205.).floor().clamp(2., 4.) as usize;
        let lines = names.len().div_ceil(columns);
        let all = row(ui, (lines as f32 * (TILE + GAP) - GAP).max(0.));
        let wide = (all.width() + GAP) / columns as f32;
        let mut picked = None;
        let accent = accent_color();
        for (i, name) in names.iter().enumerate() {
            let a = sub(all, (i % columns) as f32 * wide, (i / columns) as f32 * (TILE + GAP), wide - GAP, TILE);
            if !a.intersects(&ui.clip) {
                continue;
            }
            let label = if name.is_empty() { tr("Default") } else { name };
            let (r, h) = hit(ui, ("studio-font", *name), a, label);
            if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::RadioButton, a) {
                n.label(label).selected(o.font == *name);
            }
            let d = press(ui, &r);
            let on = ui.ctx.animate_bool(r.id.with("on"), o.font == *name, Tuning::new(0.34, 1.)).clamp(0., 1.);
            let b = a.shrink(1.5 * d);
            // The sample is in the font, and its name in one that can always be read.
            let mut style = TextStyle::new(25.).weight(Weight::Medium);
            if !name.is_empty() {
                style = style.face(ui.ctx.text.face(name));
            }
            let sample = ui.layout_text("Aa", &style);
            let words = clamp(ui, label, 13.5, if on > 0.5 { Weight::Semibold } else { Weight::Medium }, b.width() - 66. - 32., 2);
            let mut p = ui.painter();
            p.fill(b, look::ROW, Color::white(0.044 + 0.04 * h));
            p.fill(b, look::ROW, accent.fade(0.26 * on));
            p.stroke(b, look::ROW, 2., accent.fade(on));
            let k = (42. / sample.size.x).min(1.) * (1. + 0.08 * on);
            let at = vec2(b.left() + 34., b.center().y) - sample.size * k * 0.5;
            let ink = muted_color().lerp(text_color(), h.max(on));
            p.text_scaled(at, &sample, ink, k, at);
            p.text(vec2(b.left() + 66., b.center().y - words.size.y * 0.5), &words, ink);
            // A badge that pops up where a font is chosen, and an empty ring that says one can be.
            let c = vec2(b.right() - 20., b.center().y);
            p.stroke(Rect::from_center_size(c, Vec2::splat(17.)), Corner::Capsule, 1.4, Color::white((0.14 + 0.2 * h) * (1. - on)));
            if on > 0.01 {
                p.fill(Rect::from_center_size(c, Vec2::splat(21. * on)), Corner::Capsule, accent);
                p.icon(c, 13. * on, Icon::Check, on_top(accent));
            }
            if r.clicked() {
                picked = Some(name.to_string());
            }
        }
        if let Some(name) = picked {
            o.font = name;
        }
    }

    /// Says which font the dock has, also while the list shows others.
    fn font_in_use(&mut self, ui: &mut Ui, o: &mut Options) {
        let a = row(ui, 84.);
        let accent = accent_color();
        let own = !o.font.is_empty();
        let label = if own { o.font.as_str() } else { tr("Default") };
        let came = motion::since(ui.ctx, Id::new("studio-font-now"), label);
        let t = if ui.ctx.theme.reduce_motion { 1. } else { look::ease_out(((ui.ctx.time - came) as f32 / 0.4).min(1.)) };
        if t < 1. {
            ui.ctx.request_repaint()
        }
        ui.painter().fill(a, look::ROW, accent.fade(0.14 + 0.16 * (1. - t)));
        let back = tr("Back to the default");
        let size = ui.ctx.measure(back, 14., Weight::Semibold).x + 34.;
        let room = a.width() - 74. - if own { size + 26. } else { 16. };
        let badge = vec2(a.left() + 36., a.center().y);
        ui.painter().fill(Rect::from_center_size(badge, Vec2::splat(34.)), Corner::Capsule, accent);
        // The check is drawn anew with every choice.
        ui.painter().icon(badge, 19. * (0.6 + 0.4 * t), Icon::Check, on_top(accent).fade(t));
        text(ui, sub(a, 68., 13., room, 20.), tr("In your dock now"), 12.5, Weight::Medium, muted_color());
        let mut style = TextStyle::new(25.).weight(Weight::Medium);
        if own {
            style = style.face(ui.ctx.text.face(&o.font));
        }
        let l = ui.layout_text(label, &style);
        let k = (room / l.size.x).min(38. / l.size.y).min(1.);
        let at = vec2(a.left() + 68. + 14. * (1. - t), a.top() + 53. - l.size.y * k * 0.5);
        ui.painter().text_scaled(at, &l, text_color().fade(t), k, at);
        if own && pill(ui, "studio-font-back", sub(a, a.width() - size - 14., 24., size, 36.), back, None, false) {
            o.font.clear()
        }
    }

    fn studio_opened(&mut self, ui: &mut Ui, o: &mut Options) {
        section_title(ui, tr("Opened"));
        let names = [tr("Rounded"), tr("Square"), tr("Round"), tr("No cover")];
        self.dock_choice(ui, "studio-cover", tr("Album cover"), &mut o.cover, &names);
        o.heart ^= self.setting_switch(ui, tr("Like button"), o.heart);
        if nacre::effect(ui, tr("Lyrics button"), tr("In the open dock, next to the heart. It shows the line that is sung, there and at rest."), o.lyrics) {
            o.lyrics ^= true
        }
        o.volume ^= self.setting_switch(ui, tr("Volume"), o.volume);
    }

    fn studio_rest(&mut self, ui: &mut Ui, o: &mut Options) {
        section_title(ui, tr("Progress bar"));
        o.times ^= self.setting_switch(ui, tr("Time of the song"), o.times);
        let b = nacre::line(ui, tr("Progress bar color"));
        colors(ui, "studio-accent", b, &mut o.accent, &BAR_COLORS, None);
        section_title(ui, tr("At rest"));
        self.dock_choice(ui, "dock-rest", tr("It shows"), &mut o.rest, &[tr("Full"), tr("Song"), tr("Waves")]);
    }

    fn studio_body(&mut self, ui: &mut Ui, o: &mut Options) {
        section_title(ui, tr("Body"));
        self.studio_slider(ui, "dock-size", tr("Size"), &mut o.size, SIZES);
        // Whole steps, so the picture of the dock is not made anew all the time.
        o.size = (o.size * 40.).round() / 40.;
        self.studio_slider(ui, "studio-round", tr("Rounded corners"), &mut o.round, (0., 1.));
        self.studio_slider(ui, "dock-flow", tr("Curved edges"), &mut o.flow, (0., 1.));
        self.studio_slider(ui, "studio-shadow", tr("Shadow"), &mut o.shadow, (0., 1.));
    }

    fn studio_place(&mut self, ui: &mut Ui, o: &mut Options) {
        section_title(ui, tr("Outline"));
        self.studio_slider(ui, "studio-outline", tr("Width"), &mut o.outline, OUTLINES);
        // A line thinner than this is only dirt.
        if o.outline < 0.3 {
            o.outline = 0.;
        }
        let enabled = ui.enabled;
        ui.enabled &= o.outline > 0.;
        let b = nacre::line(ui, tr("Outline color"));
        colors(ui, "studio-line", b, &mut o.line, &BAR_COLORS, None);
        ui.enabled = enabled;
        section_title(ui, tr("Place and motion"));
        self.dock_choice(ui, "studio-motion", tr("Opening"), &mut o.motion, &[tr("Lively"), tr("Soft"), tr("Quick")]);
        self.dock_choice(ui, "studio-place", tr("Place on the screen"), &mut o.place, &[tr("Left"), tr("Middle"), tr("Right")]);
    }

    fn studio_keys(&mut self, ui: &mut Ui, o: &mut Options) {
        section_title(ui, tr("Keyboard"));
        // The line changes the kept choices on its own.
        self.extra.dock = o.clone();
        let enabled = ui.enabled;
        ui.enabled &= o.on;
        self.dock_keys(ui);
        ui.enabled = enabled;
        *o = self.extra.dock.sound();
        para(ui, tr("In a game that holds the mouse, the keys open the dock and free the pointer. Escape gives both back."))
    }

    fn studio_when(&mut self, ui: &mut Ui, o: &mut Options) {
        section_title(ui, tr("When it is seen"));
        self.dock_choice(ui, "dock-full", tr("Over full-screen apps"), &mut o.full, &[tr("Games"), tr("Always"), tr("Never")]);
        para(ui, tr("The dock stays in sight over games. Over a film it waits until the pointer touches the top edge."));
        let about = tr("You still see it, but captures and screen sharing show what is behind it.");
        if nacre::effect(ui, tr("Hide it from screenshots and recordings"), about, !o.captured) {
            o.captured ^= true
        }
    }

    /// Whether there is a dock at all, at the right of the title.
    fn studio_switch(&mut self, ui: &mut Ui) {
        let a = row(ui, 0.);
        let label = tr("Show the dock");
        let wide = ui.ctx.measure(label, 14., Weight::Medium).x;
        let b = sub(a, a.width() - 56., -44., 56., 32.);
        if a.width() > wide + 300. {
            text(ui, sub(b, -wide - 12., 0., wide + 2., 32.), label, 14., Weight::Medium, muted_color())
        }
        let mut on = self.extra.dock.on;
        let r = ui.in_rect("studio-on", b, |ui| ui.add(toggle(&mut on).scale(0.86)));
        ui.ctx.access_label(r.id, label);
        if r.changed() {
            self.switch_dock(ui.ctx)
        }
    }
}

/// By name, whether written large or small.
fn in_order(names: &mut Vec<String>) {
    names.sort_by_cached_key(|n| n.to_lowercase());
    names.dedup()
}

/// The parts of the page in one bar. The light behind the chosen one glides to it.
fn studio_tabs(ui: &mut Ui, a: Rect, tab: &mut usize) {
    let each = a.width() / PARTS.len() as f32;
    let widest = PARTS.iter().map(|p| ui.ctx.measure(tr(p.0), 14., Weight::Semibold).x).fold(0., f32::max);
    let beside = widest + 44. < each;
    let accent = accent_color();
    ui.painter().fill(a, look::TILE, Color::white(0.05));
    ui.painter().stroke(a, look::TILE, 1., Color::white(0.06));
    let x = ui.ctx.animate(ui.make_id("studio-tab"), *tab as f32, Tuning::new(0.32, 1.));
    let light = sub(a, x * each, 0., each, a.height()).shrink(4.);
    ui.painter().fill(light, look::ROW, accent.fade(0.22));
    ui.painter().stroke(light, look::ROW, 1., accent.fade(0.5));
    for (n, (label, i)) in PARTS.into_iter().enumerate() {
        let b = sub(a, n as f32 * each, 0., each, a.height());
        let (r, h) = hit(ui, ("studio-part", n), b, tr(label));
        if let Some(node) = ui.access(r.id, rust_glass::accessibility::Role::RadioButton, b) {
            node.selected(*tab == n);
        }
        let on = (1. - (x - n as f32).abs()).clamp(0., 1.);
        let c = muted_color().lerp(text_color(), on.max(h));
        let k = 1. - 0.04 * press(ui, &r);
        if beside {
            let w = ui.ctx.measure(tr(label), 14., Weight::Semibold).x;
            let left = b.center().x - (w + 27.) * 0.5;
            touch::nav_icon(ui, r.id, r.hovered, vec2(left + 9., b.center().y), 18. * k, i, c);
            draw_text(ui, rect(left + 27., b.top(), w + 4., b.height()), tr(label), 14., Weight::Semibold, c, false)
        } else {
            touch::nav_icon(ui, r.id, r.hovered, vec2(b.center().x, b.top() + 19.), 18. * k, i, c);
            draw_text(ui, sub(b, 2., 31., each - 4., 16.), tr(label), 11.5, Weight::Semibold, c, true)
        }
        if r.clicked() {
            *tab = n
        }
    }
}
