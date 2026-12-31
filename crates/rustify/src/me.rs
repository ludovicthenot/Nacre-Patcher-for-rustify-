//! The person who is signed in: the bubble in the toolbar, and what only
//! they see on their own profile.
use crate::*;
use meter::{MINT, ROSE, SKY};
use portrait::{Draft, Photo};
use rust_glass::paint::{Knot, Painter};
use std::f32::consts::TAU;

/// Where the drop is thickest at rest, clockwise from the right.
const LEAN: f32 = 0.8;

/// Mother-of-pearl once around a circle, without a seam.
pub(crate) fn hue(turn: f32) -> Color {
    let x = turn.rem_euclid(1.) * 3.;
    let part = look::smooth(x.fract());
    match x as usize {
        0 => ROSE.lerp(MINT, part),
        1 => MINT.lerp(SKY, part),
        _ => SKY.lerp(ROSE, part),
    }
}

/// A drop of liquid that lies around a photo of the radius `r`: thick towards `lean` and thin on the other
/// side. `even` lets it run once around, as thick everywhere. The gap between the two stays open.
pub(crate) fn drop_around(p: &mut Painter, c: Vec2, r: f32, thick: f32, lean: f32, even: f32, hue: Color) {
    let gap = r * 0.075 + 0.6;
    let off = thick * 0.5 * (1. - even);
    let outer = r + gap + thick * 0.72;
    let at = c + vec2(lean.cos(), lean.sin()) * off;
    let body = Rect::from_center_size(at, Vec2::splat(outer * 2.));
    let hole = Rect::from_center_size(c, Vec2::splat((r + gap) * 2.));
    let out = p.add_mask(hole, Corner::Capsule, true, Default::default());
    let (_, _, value) = hue.to_hsv();
    let deep = hue.lerp(Color::BLACK, 0.42 * value).alpha(hue.a);
    p.with_mask(out, |p| {
        p.shadow(body.shrink(thick * 0.4), Corner::Capsule, thick * 2.6, hue.fade(0.42));
        // The light comes from above, like on the glass around it.
        p.gradient(body, Corner::Capsule, hue.lerp(WHITE, 0.42), deep, vec2(0.25, 1.));
        p.stroke(body.shrink(0.5), Corner::Capsule, 0.8, Color::white(0.34 * hue.a))
    })
}
/// A short tail of light that runs in a circle while something loads.
fn wheel(p: &mut Painter, c: Vec2, radius: f32, width: f32, head: f32, color: Color) {
    let knots: Vec<Knot> = (0..=24)
        .map(|i| {
            let along = i as f32 / 24.;
            let angle = head - TAU * 0.4 * (1. - along);
            Knot::new(c + vec2(angle.cos(), angle.sin()) * radius, width * (0.4 + 0.6 * along), color.fade(along.powf(1.4)))
        })
        .collect();
    p.path(&knots);
}

impl Desk {
    pub(crate) fn my_uri(&self) -> Option<&str> {
        match self.pages.get(&Route::Profile)?.as_ref() {
            Page::Profile(user) => Some(&user.uri).filter(|u| u.starts_with("spotify:user:")).map(String::as_str),
            _ => None,
        }
    }

    /// The color of what plays, or of the photo while nothing does.
    pub(crate) fn drop_color(&mut self, ctx: &mut Context, photo: Option<&ImageSet>) -> Color {
        let song = self.audio.now_playing.as_ref().and_then(|t| self.art.color(&t.art));
        let goal = song.or_else(|| photo.and_then(|a| self.art.color(a))).map_or_else(accent_color, |c| look::from_cover(Color::hex(c)));
        let id = Id::new("me-drop");
        let from = ctx.try_get::<Color>(id).unwrap_or(goal);
        let far = (from.r - goal.r).abs() + (from.g - goal.g).abs() + (from.b - goal.b).abs();
        let now = if far < 0.012 || ctx.theme.reduce_motion || !ctx.input.focused { goal } else { from.lerp(goal, 1. - (-4.5 * ctx.dt).exp()) };
        if now != goal {
            ctx.request_repaint()
        }
        ctx.set(id, now);
        now
    }
    /// The bubble: the photo, and a drop of the color of the music around it. It runs once around
    /// under the pointer, and circles while something loads.
    pub(crate) fn me(&mut self, ui: &mut Ui, b: Rect) {
        let user = match self.pages.get(&Route::Profile).map(|p| p.as_ref()) {
            Some(Page::Profile(user)) => Some((user.uri.clone(), user.display_name.clone(), user.avatar.clone())),
            _ => None,
        };
        let page = self.my_uri().map(|u| Route::User(u.to_owned()));
        let here = page.as_ref() == Some(&self.route);
        let busy = self.loading.contains_key(&Route::Profile) && user.is_none()
            || here && self.loading.contains_key(&self.route);

        self.v.me_at = Some(b);
        let (r, _) = hit(ui, "me", b, tr("Profile"));
        let down = press(ui, &r);
        let open = ui
            .ctx
            .animate_bool(r.id.with("ring"), r.hovered || here, Tuning::new(0.5, 1.))
            .clamp(0., 1.);
        let turning = ui.ctx.animate_bool(r.id.with("busy"), busy, Tuning::new(0.4, 1.)).clamp(0., 1.);
        let c = b.center();
        let size = b.width() * (1. - 0.05 * down);
        let thick = size * 0.075;
        let photo = Rect::from_center_size(c, Vec2::splat(size * 0.755));
        let hue = self.drop_color(ui.ctx, user.as_ref().map(|u| &u.2));
        match &user {
            Some((_, name, avatar)) => self.face(ui, photo, name, avatar),
            None => {
                let mut p = ui.painter();
                p.fill(photo, Corner::Capsule, Color::white(0.08));
                p.icon(c, 17., Icon::User, WHITE.fade(0.85));
            }
        }
        let spin = if self.extra.reduce { 0. } else { (ui.ctx.time * 5. % TAU as f64) as f32 * turning };
        drop_around(&mut ui.painter(), c, photo.width() * 0.5, thick, LEAN + open * 2.4 + spin, open * (1. - turning), hue);
        if turning > 0.001 {
            ui.ctx.request_repaint();
        }

        if r.clicked() && !here {
            self.v.me_wanted = Some(self.route.clone());
            if user.is_none() && !self.loading.contains_key(&Route::Profile) {
                self.reload(Route::Profile);
            }
        }
        // The name of the profile may still be on its way.
        let Some(asked) = self.v.me_wanted.clone() else { return };
        if asked != self.route {
            self.v.me_wanted = None;
        } else if let (Some(page), Some((_, _, avatar))) = (page, user) {
            self.v.me_wanted = None;
            if self.errors.contains_key(&page) {
                self.reload(page.clone());
            }
            if avatar.sources.is_empty() || !self.morph_open(page.clone(), avatar, true, Icon::User, photo, false) {
                self.go(page);
            }
        } else if self.errors.contains_key(&Route::Profile) {
            self.v.me_wanted = None;
            self.v.next_transition = Some(Transition::SlideX(1.));
            self.go(Route::Settings);
        }
    }

    /// The photo, or the first letter of the name where there is none.
    fn face(&mut self, ui: &mut Ui, a: Rect, name: &str, art: &ImageSet) {
        let first: String = name.trim().chars().take(1).flat_map(char::to_uppercase).collect();
        if !art.sources.is_empty() || first.is_empty() {
            self.cover(ui, a, art, true, Icon::User);
            return;
        }
        let hue = self.drop_color(ui.ctx, None);
        ui.painter().gradient(a, Corner::Capsule, hue.lerp(WHITE, 0.35), hue, vec2(0.5, 1.));
        center(ui, a, &first, a.width() * 0.44, Weight::Bold, Color::hex(0x17131f));
    }

    /// A photo that can be changed: under the pointer it says so.
    fn face_button(&mut self, ui: &mut Ui, a: Rect, name: &str, art: &ImageSet, busy: bool) -> bool {
        let (r, t) = hit(ui, "my-photo", a, tr("Choose a photo"));
        let down = press(ui, &r);
        let a = a.shrink(a.width() * 0.012 * down);
        self.face(ui, a, name, art);
        let t = ui.ctx.animate_bool(r.id.with("busy"), busy, Tuning::new(0.3, 1.)).clamp(0., 1.).max(t);
        if t > 0.001 {
            ui.painter().fill(a, Corner::Capsule, Color::black(0.56 * t));
            let c = a.center();
            if busy {
                let turn = if self.extra.reduce { 0. } else { (ui.ctx.time * 5. % TAU as f64) as f32 };
                wheel(&mut ui.painter(), c, 13., 2.2, turn, WHITE.fade(t));
                ui.ctx.request_repaint();
            } else {
                let rise = 5. * (1. - t);
                ui.painter().icon(c - vec2(0., 11. - rise), 24., Icon::Camera, WHITE.fade(t));
                let line = rect(a.left(), c.y + 6. + rise, a.width(), 22.);
                center(ui, line, tr("Choose a photo"), 12.5, Weight::Semibold, WHITE.fade(t));
            }
        }
        r.clicked() && !busy
    }

    pub(crate) fn my_photo(&mut self, ui: &mut Ui, a: Rect, p: &UserProfileView) {
        if p.image_locked {
            self.face(ui, a, &p.display_name, &p.image);
        } else if self.face_button(ui, a, &p.display_name, &p.image, false) {
            self.edit_me(ui.ctx, true);
        }
    }

    /// What lies under the name: it opens the dialog, and shows a pencil.
    pub(crate) fn my_name(&mut self, ui: &mut Ui, a: Rect, name: &str, size: f32, p: &UserProfileView) {
        if p.name_locked {
            return;
        }
        let w = (ui.ctx.measure(name, size, Weight::Bold).x + 44.).min(a.width());
        let a = rect(a.left(), a.top(), w, a.height());
        let (r, t) = hit(ui, "my-name", a, tr("Edit profile"));
        if t > 0.001 {
            let at = vec2(a.right() - 18. - 6. * (1. - t), a.center().y + 3.);
            ui.painter().icon(at, 19., Icon::Pencil, WHITE.fade(0.75 * t));
        }
        if r.clicked() {
            self.edit_me(ui.ctx, false);
        }
    }

    /// The dialog that edits the profile. It gives back what to send.
    pub(crate) fn me_dialog(&mut self, ui: &mut Ui, a: Rect, draft: &mut Draft, close: &mut bool) -> Option<changes::Change> {
        const LONGEST: usize = 32;
        heading(ui, tr("Edit profile"));
        let photo = sub(a, 0., 50., 136., 136.);
        let art = draft.shown();
        let mut pick = false;
        if draft.image_locked {
            self.face(ui, photo, &draft.name, &art);
        } else {
            pick = self.face_button(ui, photo, &draft.name, &art, draft.picking);
        }
        let side = sub(a, 162., 54., a.width() - 162., 120.);
        text(ui, sub(side, 2., 0., side.width(), 20.), tr("Name"), 13., Weight::Semibold, MUTED);
        let field = sub(side, 0., 25., side.width(), 42.);
        if draft.name_locked {
            text(ui, field, &draft.name, 17., Weight::Semibold, WHITE);
        } else {
            let r = ui.in_rect("my-name", field, |ui| {
                ui.add(TextEdit::new(&mut draft.name).width(field.width()).hint(tr("Name")))
            });
            if std::mem::take(&mut self.v.menu_focus) {
                TextEdit::focus_end(ui.ctx, r.id, &draft.name);
            }
            if let Some((end, _)) = draft.name.char_indices().nth(LONGEST) {
                draft.name.truncate(end);
            }
        }
        if !draft.image_locked && !art.sources.is_empty() {
            let label = tr("Remove photo");
            let w = ui.ctx.measure(label, 14., Weight::Semibold).x + 51.;
            if pill(ui, "my-photo-off", sub(side, 0., 82., w, 36.), label, Some(Icon::Trash), false) {
                draft.photo = if draft.art.sources.is_empty() { Photo::Keep } else { Photo::Remove };
                draft.note = None;
            }
        }
        let (note, color) = match draft.note {
            Some(note) => (note, DANGER),
            None => (tr("Your name and photo change everywhere on Spotify."), MUTED),
        };
        text(ui, sub(a, 0., 200., a.width(), 22.), note, 13., Weight::Medium, color);
        let save = menus::buttons(ui, a, tr("Save"), Tone::Main, close);
        if pick {
            // The menu is out of its place while it is drawn.
            draft.picking = true;
            self.jobs.pick_portrait(None);
        }
        if !save || draft.picking || draft.name.trim().is_empty() && !draft.name_locked {
            return None;
        }
        if self.pending.is_some() {
            draft.note = Some(tr("Wait for the current edit to finish"));
            return None;
        }
        let change = draft.change();
        *close |= change.is_none();
        change
    }

    /// Where other profiles have a button to follow them.
    pub(crate) fn my_buttons(&mut self, ui: &mut Ui, a: Rect, p: &UserProfileView) {
        let editable = !(p.name_locked && p.image_locked);
        let mut wide = |s: &str| ui.ctx.measure(s, 14., Weight::Semibold).x + 51.;
        let words = [wide(tr("Your listening")) + 10., if editable { wide(tr("Edit profile")) + 10. } else { 0. }, wide(tr("Copy link")) + 10., wide(tr("Settings"))];
        // Where the words have no room for all three, the last ones keep only their picture.
        let room = a.width();
        let whole: f32 = words.iter().sum();
        let link = whole - words[3] + 38. <= room;
        let settings = whole <= room;
        let used = words[0] + words[1] + if link { words[2] } else { 48. } + if settings { words[3] } else { 38. };
        let (mut x, top) = (a.center().x - used * 0.5, a.top());
        let mut button = |ui: &mut Ui, key: &str, label: &str, i: Icon, spelled: bool| {
            let w = if spelled { ui.ctx.measure(label, 14., Weight::Semibold).x + 51. } else { 38. };
            let b = rect(x, top, w, 38.);
            x += w + 10.;
            if spelled {
                return pill(ui, key, b, label, Some(i), false);
            }
            ui.painter().fill(b, Corner::Capsule, Color::white(0.08));
            icon(ui, key, b, i, label, false)
        };
        if editable && button(ui, "my-edit", tr("Edit profile"), Icon::Pencil, true) {
            self.edit_me(ui.ctx, false);
        }
        if button(ui, "my-stats", tr("Your listening"), Icon::Sparkles, true) {
            self.visit(Route::Stats);
        }
        if button(ui, "my-link", tr("Copy link"), Icon::Link, link) {
            menus::copy(ui.ctx, &p.uri);
        }
        if button(ui, "my-settings", tr("Settings"), Icon::Gear, settings) {
            self.visit(Route::Settings);
        }
    }
}
