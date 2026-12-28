//! The page where the dock gets its look. Its upper part is the dock itself,
//! drawn by the same code as the one on the screen, over a made up desktop.
use super::face::{Face, OPEN, REST, ROOM};
use super::*;
use look::smooth;
use rust_glass::{input::Event as Input, liquid::Backdrop, overlay::Overlay, paint::Feather};

/// Height of the made up desktop, and of the choice below it.
const VIEW: f32 = 236.;
const TABS: f32 = 38.;
/// The desktop in pixels. It is soft enough to be drawn larger.
const WALL: (usize, usize) = (320, 100);
/// Fonts of Windows with a character of their own come first.
const FONTS: [&str; 12] = [
    "Segoe Print", "Ink Free", "Comic Sans MS", "Segoe Script", "Bahnschrift", "Georgia", "Impact", "Consolas", "Cooper Black",
    "Gabriola", "Trebuchet MS", "Palatino Linotype",
];
const LETTER_COLORS: [u32; 6] = [0xffffff, 0x15151a, 0xffe9b8, 0x9fd8ff, 0xffb3d1, 0xb6f2c8];
const BAR_COLORS: [u32; 6] = [0xffffff, 0x15151a, 0xff6b9a, 0x4aa8ff, 0xffc23d, 0x6fe0b0];

pub struct Studio {
    host: Overlay,
    face: Face,
    link: Arc<Link>,
    sent: Option<State>,
    art: Option<String>,
    task: Option<tokio::task::JoinHandle<()>>,
    /// The desktop: its colors, and as a picture.
    wall: Vec<[f32; 3]>,
    wall_image: ImageId,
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
    /// There is a picture to switch on.
    kept: bool,
    query: String,
    all: bool,
    names: Vec<String>,
    search: Option<std::sync::mpsc::Receiver<Vec<String>>>,
    /// The look before it was reset.
    before: Option<Options>,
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
        let bytes = wall.iter().flat_map(|c| [c[0], c[1], c[2], 1.].map(|v| (v * 255.) as u8)).collect();
        let wall_image = ctx.add_image(WALL.0 as u32, WALL.1 as u32, bytes);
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
            wall_image,
            image: None,
            size: (0, 0),
            looked: None,
            drawn: ctx.time,
            stepped: f64::NEG_INFINITY,
            open: true,
            was_open: false,
            moved: 0.,
            tab: 0,
            kept: skin::kept().is_some(),
            query: String::new(),
            all: false,
            names: Vec::new(),
            search: Some(search),
            before: None,
        }
    }

    #[cfg(test)]
    pub fn show(&mut self, tab: usize, open: bool) {
        (self.tab, self.open) = (tab, open);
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
            let seen: Vec<_> = (0..cells.0 * cells.1)
                .map(|i| {
                    let (x, y) = ((i % cells.0) as f32 * k + place[0] as f32, (i / cells.0) as f32 * k);
                    let u = (x / area.width() * WALL.0 as f32).clamp(0., WALL.0 as f32 - 1.) as usize;
                    let v = (y / VIEW * WALL.1 as f32).clamp(0., WALL.1 as f32 - 1.) as usize;
                    self.wall[v * WALL.0 + u]
                })
                .collect();
            self.host.backdrop.see(cells, step, [0, 0, cells.0, cells.1], &seen, None);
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
                // Its colors are multiplied by their coverage there.
                let mut out = Vec::with_capacity(size.0 * size.1 * 4);
                for p in self.host.pixels().as_chunks::<4>().0 {
                    let a = p[3] as u32;
                    match a {
                        0 => out.extend([0; 4]),
                        255 => out.extend([p[2], p[1], p[0], 255]),
                        _ => out.extend([p[2], p[1], p[0]].map(|v| (v as u32 * 255 / a).min(255) as u8).into_iter().chain([p[3]])),
                    }
                }
                let new = ctx.add_image(size.0 as u32, size.1 as u32, out);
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
            s.image.into_iter().chain([s.wall_image]).for_each(|i| ctx.remove_image(i));
        }
    }

    pub fn take_dock_picture(&mut self, ctx: &mut Context, ok: bool) {
        if !ok {
            return ctx.toast(Some(Icon::Warning), tr("This image can't be read. Try a PNG, JPG, WebP or SVG."));
        }
        let o = &mut self.extra.dock;
        (o.picture, o.zoom, o.pan, o.strip) = (true, 1., [0.5; 2], 0.5);
        self.v.dock_skins += 1;
        if let Some(s) = &mut self.v.studio {
            s.kept = true;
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
                s.names.insert(0, name.clone());
            }
        }
        self.extra.dock.font = name;
        self.v.dock_skins += 1;
        self.save();
        ctx.request_repaint();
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
        }
        let mut o = self.extra.dock.sound();
        let was = o.clone();

        // The dock stays in sight while the rows go by below it.
        let window = ui.clip;
        let mut head = row(ui, VIEW + 12. + TABS);
        if window.height() > 600. {
            let down = (window.top() + 8. - head.top()).max(0.);
            head = head.translate(vec2(0., down));
        }
        let mask = ui.mask;
        ui.clip.min.y = ui.clip.min.y.max(head.bottom() + 4.);
        let list = Rect { min: vec2(window.left(), head.bottom() + 4.), max: window.max };
        ui.mask = ui.painter().add_mask(list, 0., false, Feather { top: 12., ..Default::default() });
        let page = ui.opacity;
        let age = look::entrance(ui.ctx, ("studio", s.tab));
        ui.opacity = page * if ui.ctx.theme.reduce_motion { 1. } else { smooth(age / 0.22) };
        if age < 0.22 {
            ui.ctx.request_repaint();
        }
        match s.tab {
            0 => self.studio_ground(ui, &mut s, &mut o),
            1 => self.studio_letters(ui, &mut s, &mut o),
            2 => self.studio_parts(ui, &mut o),
            _ => self.studio_shape(ui, &mut o),
        }
        ui.space(4.);
        if o != was {
            s.before = None;
        }
        match s.before.take() {
            Some(old) => {
                if action(ui, tr("Undo"), Icon::ChevronLeft, false) {
                    o = old;
                } else {
                    s.before = Some(old);
                }
            }
            None if o != o.plain() => {
                if action(ui, tr("Reset the look"), Icon::Repeat, false) {
                    s.before = Some(o.clone());
                    o = o.plain();
                }
            }
            None => (),
        }
        ui.opacity = page;
        ui.mask = mask;
        ui.clip = window;

        self.studio_view(ui, &mut s, sub(head, 0., 0., head.width(), VIEW), &mut o);
        let tabs = [tr("Background"), tr("Text"), tr("Content"), tr("Shape")];
        let b = sub(head, 0., VIEW + 12., head.width(), TABS);
        ui.in_rect("studio-tabs", b, |ui| ui.add(segments(&mut s.tab, &tabs).width(b.width())));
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

        let mut state = self.dock_state();
        state.options = o.clone();
        if !state.song() {
            state = State {
                uri: "sample".into(),
                title: tr("Name of the song").into(),
                artist: tr("Artist").into(),
                playing: true,
                // Without a song there is no sound to look at.
                elsewhere: true,
                can_like: true,
                duration: 214_000,
                position: s.sent.as_ref().filter(|p| p.uri == "sample").map_or(71_000, |p| p.position_now()),
                volume: 0.6,
                locked: false,
                ..state
            };
        }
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
        p.image(a, look::TILE, s.wall_image, whole, Color::WHITE);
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

    fn studio_ground(&mut self, ui: &mut Ui, s: &mut Studio, o: &mut Options) {
        let a = row(ui, 70.);
        let mut p = ui.painter();
        p.fill(a, look::ROW, Color::white(0.044));
        let frame = sub(a, 12., 11., 48., 48.);
        p.fill(frame, look::ROW, Color::white(0.07));
        p.icon(frame.center(), 21., Icon::Photo, if o.picture { accent_color() } else { MUTED });
        drop(p);
        let label = tr("Choose image");
        let wide = ui.ctx.measure(label, 14., Weight::Semibold).x + 34.;
        let more = if s.kept { 62. } else { 0. };
        let w = (a.width() - 72. - wide - 26. - more).max(1.);
        text(ui, sub(a, 74., 11., w, 25.), tr("Background image"), 15., Weight::Medium, text_color());
        let about = if o.picture { tr("Drag it in the preview to move it.") } else { tr("You can also drop the file on this page.") };
        text(ui, sub(a, 74., 36., w, 22.), about, 13., Weight::Regular, muted_color());
        if s.kept {
            ui.in_rect("studio-picture", sub(a, a.width() - wide - 12. - 60., 19., 50., 32.), |ui| {
                ui.add(toggle(&mut o.picture).scale(0.86))
            });
        }
        if pill(ui, "studio-file", sub(a, a.width() - wide - 12., 17., wide, 36.), label, None, !s.kept) {
            self.jobs.take_dock_picture(None);
        }
        if o.picture {
            self.studio_slider(ui, "studio-zoom", tr("Zoom"), &mut o.zoom, skin::ZOOM);
            self.studio_slider(ui, "studio-strip", tr("Part seen at rest"), &mut o.strip, (0., 1.));
            self.studio_slider(ui, "studio-blur", tr("Blur"), &mut o.blur, (0., 1.));
            self.studio_slider(ui, "studio-veil", tr("Text contrast"), &mut o.veil, (0., 1.));
            self.studio_slider(ui, "studio-strength", tr("Image opacity"), &mut o.strength, (0., 1.));
        }
        let enabled = ui.enabled;
        // Below a picture that covers everything none of this is seen.
        ui.enabled &= !(o.picture && s.face.covered);
        let names = [tr("Liquid glass"), tr("Artwork"), tr("Plain")];
        self.dock_choice(ui, "dock-material", tr("Material"), &mut o.material, &names);
        let active = ui.enabled;
        ui.enabled &= o.material != ARTWORK;
        let b = nacre::line(ui, tr("Color"));
        colors(ui, "dock-color", b, &mut o.color, &COLORS, None);
        ui.enabled = active && o.material == GLASS;
        self.studio_slider(ui, "dock-clear", tr("Transparency"), &mut o.clear, (0., 1.));
        ui.enabled = enabled;
    }

    fn studio_letters(&mut self, ui: &mut Ui, s: &mut Studio, o: &mut Options) {
        let b = nacre::line(ui, tr("Text color"));
        colors(ui, "studio-text", b, &mut o.text, &LETTER_COLORS, None);
        self.studio_slider(ui, "studio-letters", tr("Text size"), &mut o.letters, LETTERS);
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
        let query = s.query.trim().to_lowercase();
        let has = |n: &str| s.names.iter().any(|x| x == n);
        let mut names: Vec<&str> = Vec::new();
        if query.is_empty() {
            names.push("");
            if !o.font.is_empty() && !FONTS.contains(&o.font.as_str()) {
                names.push(&o.font);
            }
            names.extend(FONTS.into_iter().filter(|n| has(n)));
        }
        if s.all || !query.is_empty() {
            let more: Vec<&str> = s.names.iter().map(|n| n.as_str()).filter(|n| !names.contains(n)).collect();
            names.extend(more.into_iter().filter(|n| n.to_lowercase().contains(&query)));
        }
        if names.is_empty() {
            para(ui, tr("No font has this name."));
        }
        const TILE: f32 = 52.;
        const GAP: f32 = 8.;
        let columns = (ui.available_width() / 190.).floor().clamp(2., 4.) as usize;
        let lines = names.len().div_ceil(columns);
        let all = row(ui, (lines as f32 * (TILE + GAP) - GAP).max(0.));
        let wide = (all.width() + GAP) / columns as f32;
        let mut picked = None;
        for (i, name) in names.iter().enumerate() {
            let a = sub(all, (i % columns) as f32 * wide, (i / columns) as f32 * (TILE + GAP), wide - GAP, TILE);
            if !a.intersects(&ui.clip) {
                continue;
            }
            let label = if name.is_empty() { tr("Default") } else { name };
            let (r, h) = hit(ui, ("studio-font", *name), a, label);
            let d = press(ui, &r);
            let on = ui.ctx.animate_bool(r.id.with("on"), o.font == *name, Tuning::new(0.26, 1.)).clamp(0., 1.);
            let b = a.shrink(1.5 * d);
            let mut style = TextStyle::new(16.5).weight(Weight::Medium);
            if !name.is_empty() {
                style = style.face(ui.ctx.text.face(name));
            }
            let l = ui.layout_text(label, &style);
            let k = ((b.width() - 24.) / l.size.x).min(1.);
            let mut p = ui.painter();
            p.fill(b, look::ROW, Color::white(0.044 + 0.04 * h + 0.03 * on));
            p.stroke(b, look::ROW, 1.7, accent_color().fade(on));
            let at = b.center() - l.size * k * 0.5;
            p.text_scaled(at, &l, muted_color().lerp(text_color(), h.max(on)), k, at);
            if r.clicked() {
                picked = Some(name.to_string());
            }
        }
        if let Some(name) = picked {
            o.font = name;
        }
        if query.is_empty() && !s.names.is_empty() {
            let label = if s.all { tr("Show fewer") } else { tr("All fonts") };
            if action(ui, label, if s.all { Icon::ChevronUp } else { Icon::ChevronDown }, false) {
                s.all ^= true;
            }
        }
    }

    fn studio_parts(&mut self, ui: &mut Ui, o: &mut Options) {
        let b = nacre::line(ui, tr("Progress bar color"));
        colors(ui, "studio-accent", b, &mut o.accent, &BAR_COLORS, None);
        let names = [tr("Rounded"), tr("Square"), tr("Round"), tr("No cover")];
        self.dock_choice(ui, "studio-cover", tr("Album cover"), &mut o.cover, &names);
        self.dock_choice(ui, "dock-rest", tr("At rest"), &mut o.rest, &[tr("Full"), tr("Song"), tr("Waves")]);
        o.heart ^= self.setting_switch(ui, tr("Like button"), o.heart);
        o.volume ^= self.setting_switch(ui, tr("Volume"), o.volume);
        o.times ^= self.setting_switch(ui, tr("Time of the song"), o.times);
    }

    fn studio_shape(&mut self, ui: &mut Ui, o: &mut Options) {
        self.studio_slider(ui, "dock-size", tr("Size"), &mut o.size, SIZES);
        // Whole steps, so the picture of the dock is not made anew all the time.
        o.size = (o.size * 40.).round() / 40.;
        self.studio_slider(ui, "studio-round", tr("Rounded corners"), &mut o.round, (0., 1.));
        self.studio_slider(ui, "dock-flow", tr("Curved edges"), &mut o.flow, (0., 1.));
        self.studio_slider(ui, "studio-outline", tr("Outline"), &mut o.outline, OUTLINES);
        // A line thinner than this is only dirt.
        if o.outline < 0.3 {
            o.outline = 0.;
        }
        let enabled = ui.enabled;
        ui.enabled &= o.outline > 0.;
        let b = nacre::line(ui, tr("Outline color"));
        colors(ui, "studio-line", b, &mut o.line, &BAR_COLORS, None);
        ui.enabled = enabled;
        self.studio_slider(ui, "studio-shadow", tr("Shadow"), &mut o.shadow, (0., 1.));
        self.dock_choice(ui, "studio-motion", tr("Opening"), &mut o.motion, &[tr("Lively"), tr("Soft"), tr("Quick")]);
        self.dock_choice(ui, "studio-place", tr("Place on the screen"), &mut o.place, &[tr("Left"), tr("Middle"), tr("Right")]);
    }
}
