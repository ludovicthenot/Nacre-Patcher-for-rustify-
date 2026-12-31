//! The themes of the dock. Each one is a whole look under a name. A card shows it as the dock itself draws it,
//! and while the pointer is on the card the dock above wears it, so nothing has to be chosen blindly.
use super::face::{Face, OPEN, ROOM};
use super::studio::{seen, straight, Studio};
use super::*;
use rust_glass::{liquid::Backdrop, overlay::Overlay};

/// A look that was saved.
#[derive(Clone, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Look {
    pub id: u32,
    pub name: String,
    pub options: Options,
}
/// Longest name of one, and the most there can be.
const LONGEST: usize = 32;
const MOST: usize = 60;
/// Height of the picture on a card for its width, and of the line below it.
const SHAPE: f32 = 0.42;
const LINE: f32 = 46.;
const GAP: f32 = 16.;
/// Seconds the pointer stays on a card before the dock above tries it on.
const TRY: f64 = 0.12;

impl Options {
    /// The look of `look` on this dock. What the dock does, when and where stays as it is.
    pub fn wearing(&self, look: &Options) -> Self {
        Self {
            on: self.on,
            captured: self.captured,
            verses: self.verses,
            full: self.full,
            combo: self.combo.clone(),
            keys: self.keys,
            place: self.place,
            // A picture that was chosen can still be switched on.
            photo: if look.picture { look.photo.clone() } else { self.photo.clone() },
            ..look.clone()
        }
    }
}

/// How a look was drawn: for which width, and as which picture.
struct Shot {
    options: Options,
    scale: i32,
    image: ImageId,
    size: Vec2,
}
/// Draws one look after the other out of sight, a few steps in every frame.
struct Maker {
    id: u32,
    options: Options,
    scale: i32,
    host: Overlay,
    face: Face,
    link: Arc<Link>,
    steps: usize,
}
#[derive(Default)]
pub struct Shelf {
    shots: HashMap<u32, Shot>,
    maker: Option<Maker>,
    /// The name that is typed, and whether its field gets the keyboard.
    naming: Option<(u32, String, bool)>,
    /// The one that was removed last, and where it was.
    gone: Option<(usize, Look)>,
}
impl Shelf {
    /// The window lost its pictures.
    pub fn lose(&mut self) {
        self.shots.clear();
        self.maker = None
    }
    pub fn images(self) -> impl Iterator<Item = ImageId> {
        self.shots.into_values().map(|s| s.image)
    }
    /// The picture of a look, or the last one there was of it. Asks for a new one if it changed.
    fn shot(&mut self, ctx: &mut Context, link: &Link, wall: &[[f32; 3]], id: u32, options: &Options, card: Vec2, state: &State) -> Option<(ImageId, Vec2)> {
        // Even steps, so that a window that is pulled larger does not ask for a hundred pictures.
        let scale = (card.x * 0.9 / (OPEN.x * options.size) * 40.).floor().max(4.) as i32;
        let made = self.shots.get(&id).is_some_and(|s| s.scale == scale && s.options == *options);
        if !made && self.maker.as_ref().is_none_or(|m| m.id == id && (m.scale != scale || m.options != *options)) {
            let link = Arc::new(Link::new(link.sound.clone(), ctx.waker()));
            let mut host = Overlay::beside(ctx);
            let face = Face::new(link.clone(), &mut host.ctx);
            self.maker = Some(Maker { id, options: options.clone(), scale, host, face, link, steps: 0 })
        }
        if let Some(m) = self.maker.as_mut().filter(|m| m.id == id) {
            let ppp = ctx.pixels_per_point * scale as f32 / 40. * options.size;
            if let Some((bytes, size)) = m.step(ctx, wall, card, ppp, state) {
                let image = ctx.add_image(size.0 as u32, size.1 as u32, bytes);
                let size = vec2(size.0 as f32, size.1 as f32) / ctx.pixels_per_point;
                if let Some(old) = self.shots.insert(id, Shot { options: options.clone(), scale, image, size }) {
                    ctx.remove_image(old.image)
                }
                self.maker = None
            }
            ctx.request_repaint()
        }
        self.shots.get(&id).map(|s| (s.image, s.size))
    }
}
impl Maker {
    fn step(&mut self, ctx: &Context, wall: &[[f32; 3]], card: Vec2, ppp: f32, state: &State) -> Option<(Vec<u8>, (usize, usize))> {
        let size = ((ROOM.x * ppp).round() as usize, (ROOM.y * ppp).round() as usize);
        if self.steps == 0 {
            // It stands still, open and without a song that goes on.
            let state = State { options: self.options.clone(), still: true, playing: false, elsewhere: true, ..state.clone() };
            *self.link.state.lock().unwrap() = state;
            (self.face.open, self.face.called) = (true, true);
            let cell = Backdrop::step_for(ppp);
            let cells = (size.0.div_ceil(cell), size.1.div_ceil(cell));
            let wide = size.0 as f32 / ctx.pixels_per_point;
            let behind = seen(wall, cells, cell as f32 / ctx.pixels_per_point, (card.x - wide) * 0.5, card);
            self.host.backdrop.see(cells, cell, [0, 0, cells.0, cells.1], &behind, None)
        }
        let mine = css::active();
        for _ in 0..4 {
            self.steps += 1;
            self.host.step(&mut self.face, size, ppp, self.steps as f64 / 30., if self.steps == 1 { &[rust_glass::input::Event::Focus(true)] } else { &[] });
        }
        css::set_active(mine);
        // Its picture comes from another thread.
        let waits = self.options.picture && self.face.slack().is_none() && self.steps < 600;
        let still = !waits && (self.steps > 24 && !self.host.ctx.wants_repaint() || self.steps > 160);
        still.then(|| (straight(self.host.pixels()), size))
    }
}

/// A name that no other look has.
fn free_name(looks: &[Look], name: &str) -> String {
    let taken = |n: &str| looks.iter().any(|l| l.name == n);
    if !taken(name) {
        return name.to_owned();
    }
    (2..).map(|n| format!("{name} {n}")).find(|n| !taken(n)).unwrap()
}

impl Desk {
    /// Puts a look on the dock.
    fn wear_dock_look(&mut self, s: &mut Studio, o: &mut Options, id: u32, look: &Options, kept: bool) {
        let new = o.wearing(look);
        // What was on it and has no card can be brought back.
        s.before = (!kept).then(|| o.clone());
        s.shelf.gone = None;
        *o = new;
        self.extra.dock_look = id
    }
    fn save_dock_look(&mut self, s: &mut Studio, o: &Options) {
        let looks = &mut self.extra.dock_looks;
        let id = looks.iter().map(|l| l.id).max().unwrap_or(0) + 1;
        let name = free_name(looks, tr("My theme"));
        looks.push(Look { id, name: name.clone(), options: o.clone() });
        (self.extra.dock_look, s.before) = (id, None);
        s.shelf.naming = Some((id, name, true));
        self.save()
    }

    pub(super) fn studio_looks(&mut self, ui: &mut Ui, s: &mut Studio, o: &mut Options) {
        para(ui, tr("A theme changes the whole look of the dock at once. Rest the pointer on one to try it on above."));
        // The first one is the dock as it comes.
        let usual = Look { id: 0, name: tr("Default").into(), options: Options::default() };
        let looks: Vec<Look> = std::iter::once(usual).chain(self.extra.dock_looks.iter().cloned()).map(|l| Look { options: l.options.sound(), ..l }).collect();
        let worn = |l: &Look| o.wearing(&l.options) == *o;
        let id = self.extra.dock_look;
        let on = looks.iter().find(|l| l.id == id && worn(l)).or_else(|| looks.iter().find(|l| worn(l))).map(|l| l.id);
        self.studio_notice(ui, s, o, &looks, on);
        ui.space(6.);

        let fit = |w: f32| ((w + GAP) / (250. + GAP)).floor().max(1.) as usize;
        let state = self.sample_state(None);
        let opacity = ui.opacity;
        let came = look::entrance(ui.ctx, "dock-looks");
        let cards = cells(ui, "dock-looks", looks.len(), fit, vec2(GAP, 14.), |w| w * SHAPE + LINE);
        // The card that gets a name has to be there for that, and may lie far below.
        if s.shelf.naming.as_ref().is_some_and(|new| new.2 && !cards.iter().any(|c| looks[c.0].id == new.0)) {
            s.jump = -240.;
            ui.ctx.request_repaint()
        }
        for (n, a, there) in cards {
            // One after the other they come up from a little below.
            let t = if ui.ctx.theme.reduce_motion { 1. } else { look::ease_out(((came - n.min(8) as f32 * 0.04) / 0.36).clamp(0., 1.)) };
            if t < 1. {
                ui.ctx.request_repaint()
            }
            ui.opacity = opacity * there * t;
            self.dock_look_card(ui, s, o, &looks[n], on, a.translate(vec2(0., 12. * (1. - t))), &state)
        }
        ui.opacity = opacity
    }

    /// Says what is not saved or was just removed, and offers what one would do about it.
    fn studio_notice(&mut self, ui: &mut Ui, s: &mut Studio, o: &mut Options, looks: &[Look], on: Option<u32>) {
        const SAVE: &str = "Save as a new theme";
        let own = looks.iter().find(|l| l.id == self.extra.dock_look && l.id != 0);
        let (words, ways): (String, Vec<&str>) = if let Some((_, l)) = &s.shelf.gone {
            (tf("“{name}” was removed", &[("name", &l.name)]), vec!["Undo"])
        } else if on.is_none() {
            match own {
                Some(l) => (tf("You changed “{name}”.", &[("name", &l.name)]), vec!["Save the changes", SAVE]),
                None => (tr("This look is not saved yet.").into(), vec![SAVE]),
            }
        } else if s.before.is_some() {
            (tr("The look you had before was not saved.").into(), vec!["Bring it back"])
        } else {
            (String::new(), vec![])
        };
        let there = !ways.is_empty();
        let id = ui.make_id("dock-notice");
        // It keeps its words while it folds up.
        let last = id.with("words");
        if there {
            ui.ctx.set(last, words.clone())
        }
        let words = if there { words } else { ui.ctx.try_get(last).unwrap_or_default() };
        let t = ui.ctx.animate_bool(id, there, Tuning::new(0.32, 1.)).clamp(0., 1.);
        if t < 0.005 {
            return;
        }
        let widths: Vec<f32> = ways.iter().map(|w| button_width(ui, tr(w), 14., 34., 0.)).collect();
        let taken: f32 = widths.iter().map(|w| w + 8.).sum();
        let w = ui.available_width();
        let one = w - taken > 230.;
        let lines = flow(&widths, 8., w - 28.);
        let high = if one { 60. } else { 48. + lines.last().map_or(0., |l| (l.1 + 1) as f32 * 44.) };
        let a = row(ui, high * t);
        let (clip, shown) = (ui.clip, ui.opacity);
        ui.clip = clip.intersect(a);
        ui.opacity = shown * t;
        let accent = accent_color();
        ui.painter().fill(a, look::ROW, accent.fade(0.14));
        ui.painter().stroke(a, look::ROW, 1., accent.fade(0.3));
        text(ui, sub(a, 18., 0., w - 30. - if one { taken } else { 0. }, if one { high } else { 50. }), &words, 14.5, Weight::Medium, text_color());
        let mut x = w - taken - 6.;
        for (n, way) in ways.into_iter().enumerate() {
            let b = if one { sub(a, x, 12., widths[n], 36.) } else { sub(a, 14. + lines[n].0, 48. + lines[n].1 as f32 * 44., widths[n].min(w - 28.), 36.) };
            x += widths[n] + 8.;
            if !pill(ui, way, b, tr(way), None, n == 0) {
                continue;
            }
            match way {
                "Undo" => {
                    if let Some((at, l)) = s.shelf.gone.take() {
                        let looks = &mut self.extra.dock_looks;
                        looks.insert(at.min(looks.len()), l);
                        self.save()
                    }
                }
                "Save the changes" => {
                    let id = self.extra.dock_look;
                    if let Some(l) = self.extra.dock_looks.iter_mut().find(|l| l.id == id) {
                        l.options = o.clone()
                    }
                    self.save()
                }
                "Bring it back" => {
                    if let Some(old) = s.before.take() {
                        *o = o.wearing(&old)
                    }
                }
                _ if self.extra.dock_looks.len() < MOST => self.save_dock_look(s, o),
                _ => ui.ctx.toast(Some(Icon::Info), tr("There are too many themes. Remove one first.")),
            }
        }
        (ui.clip, ui.opacity) = (clip, shown)
    }

    fn dock_look_card(&mut self, ui: &mut Ui, s: &mut Studio, o: &mut Options, l: &Look, on: Option<u32>, a: Rect, state: &State) {
        let worn = on == Some(l.id);
        let pic = sub(a, 0., 0., a.width(), a.height() - LINE);
        let (r, h) = hit(ui, ("dock-look", l.id), pic, &tf("Use “{name}”", &[("name", &l.name)]));
        if let Some(n) = ui.access(r.id, rust_glass::accessibility::Role::RadioButton, pic) {
            n.selected(worn);
        }
        // The dock above tries it on while the pointer rests here.
        let over = motion::since(ui.ctx, r.id.with("over"), r.hovered);
        if r.hovered && !worn {
            if ui.ctx.time - over >= TRY {
                s.trying = Some(o.wearing(&l.options))
            } else {
                ui.ctx.request_repaint()
            }
        }
        let accent = accent_color();
        let t = ui.ctx.animate_bool(r.id.with("on"), worn, Tuning::SNAP).clamp(0., 1.);
        let b = pic.shrink(1.5 * press(ui, &r));
        let whole = Rect { min: Vec2::ZERO, max: Vec2::splat(1.) };
        let shot = s.shelf.shot(ui.ctx, &s.link, &s.wall, l.id, &l.options, pic.size(), state);
        let sharp = ui.ctx.pixels_per_point;
        let ready = ui.ctx.animate_bool(r.id.with("ready"), shot.is_some(), Tuning::SMOOTH).clamp(0., 1.);
        let mut p = ui.painter();
        if let Some(wall) = s.wall_image {
            p.image(b, look::TILE, wall, whole, Color::WHITE)
        }
        if let Some((image, size)) = shot {
            // It comes down from the edge, as the dock does.
            let at = vec2(b.center().x - size.x * 0.5, b.top() - 26. * (1. - ready) - 3. * (1. - h) * (1. - t));
            let at = vec2((at.x * sharp).round() / sharp, (at.y * sharp).round() / sharp);
            let mask = p.add_mask(b, look::TILE, false, Default::default());
            p.with_mask(mask, |p| p.image(Rect { min: at, max: at + size }, 0., image, whole, Color::WHITE.fade(ready)))
        }
        p.stroke(b, look::TILE, 1., Color::white(0.1));
        let out = 8. * (1. - t.max(h));
        p.stroke(b.expand(3. + out), 15. + out, 2., accent.fade(t.max(0.45 * h)));
        drop(p);
        let k = ui.ctx.animate_bool(r.id.with("mark"), worn, Tuning::PRESS).max(0.);
        if k > 0.01 {
            let c = Rect::from_center_size(vec2(b.right() - 17., b.bottom() - 17.), Vec2::splat(22. * k));
            ui.painter().fill(c, Corner::Capsule, accent);
            ui.painter().icon(c.center(), 13. * k, Icon::Check, studio::on_top(accent))
        }
        if r.clicked() && !worn {
            self.wear_dock_look(s, o, l.id, &l.options, on.is_some())
        }

        let below = sub(a, 0., pic.height() + 8., a.width(), 34.);
        if s.shelf.naming.as_ref().is_some_and(|n| n.0 == l.id) {
            return self.name_dock_look(ui, s, below);
        }
        let mut room = below.width() - 4.;
        if l.id != 0 {
            let whole = ui.opacity;
            for (label, i) in [("Remove “{name}”", Icon::Trash), ("Rename “{name}”", Icon::Pencil)] {
                let c = sub(below, room - 28., 1., 32., 32.);
                room -= 34.;
                let (r, h) = hit(ui, (label, l.id), c, &tf(label, &[("name", &l.name)]));
                let gel = PressEffect::update(ui.ctx, &r, 1.);
                ui.painter().fill(gel.rect, Corner::Capsule, Color::white(0.1 * h));
                ui.opacity = whole * (0.6 + 0.4 * h);
                touch::nav_icon(ui, r.id, r.hovered, c.center(), 16., i, text_color());
                ui.opacity = whole;
                if !r.clicked() {
                    continue;
                }
                if i == Icon::Pencil {
                    s.shelf.naming = Some((l.id, l.name.clone(), true))
                } else if let Some(at) = self.extra.dock_looks.iter().position(|x| x.id == l.id) {
                    s.shelf.gone = Some((at, self.extra.dock_looks.remove(at)));
                    s.glide = true;
                    self.save()
                }
            }
        }
        text(ui, sub(below, 3., 0., room - 6., 34.), &l.name, 14.5, Weight::Semibold, text_color())
    }
    /// The field for the name. Enter or a press elsewhere takes it over.
    fn name_dock_look(&mut self, ui: &mut Ui, s: &mut Studio, a: Rect) {
        let Some((id, name, focus)) = &mut s.shelf.naming else { return };
        let theme = &mut ui.ctx.theme;
        let usual = (std::mem::replace(&mut theme.control_height, a.height()), std::mem::replace(&mut theme.body_size, 14.));
        let r = ui.in_rect(("dock-look-name", *id), a, |ui| ui.add(TextEdit::new(name).hint(tr("Name")).width(a.width())));
        (ui.ctx.theme.control_height, ui.ctx.theme.body_size) = usual;
        ui.ctx.access_label(r.id, tr("Name"));
        self.v.editing |= r.focused;
        if std::mem::take(focus) {
            ui.ctx.set_focus(Some(r.id));
            rust_glass::widgets::text_edit::select_all(ui.ctx, r.id);
            // A new card may lie below what is seen.
            s.jump = (ui.ctx.screen.bottom() - 130. - a.bottom()).min(0.);
            return ui.ctx.request_repaint();
        }
        if r.focused {
            return;
        }
        let (id, name) = (*id, name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LONGEST).collect::<String>());
        s.shelf.naming = None;
        if let Some(l) = self.extra.dock_looks.iter_mut().find(|l| l.id == id && !name.is_empty() && l.name != name) {
            l.name = name;
            self.save()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_leaves_what_the_dock_does_alone() {
        let mine = Options { on: true, verses: true, full: 2, combo: Some("Ctrl+K".into()), place: LEFT, photo: "nacre-dock-1.jpg".into(), ..Default::default() };
        let look = Options { material: PLAIN, color: Some(0xff0000), font: "Georgia".into(), place: RIGHT, ..Default::default() };
        let new = mine.wearing(&look);
        assert_eq!((new.on, new.verses, new.full, new.place, new.photo.as_str()), (true, true, 2, LEFT, "nacre-dock-1.jpg"));
        assert_eq!((new.combo.as_deref(), new.material, new.font.as_str()), (Some("Ctrl+K"), PLAIN, "Georgia"));
        assert_eq!(new.wearing(&look), new, "worn twice it is the same");
        assert_eq!(new.wearing(&mine), mine);
    }

    #[test]
    fn names_do_not_repeat() {
        let look = |n: &str| Look { name: n.into(), ..Default::default() };
        assert_eq!(free_name(&[], "My theme"), "My theme");
        assert_eq!(free_name(&[look("My theme"), look("My theme 2")], "My theme"), "My theme 3");
    }
}
