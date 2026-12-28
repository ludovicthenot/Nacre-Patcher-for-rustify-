//! The person who is signed in: the bubble in the toolbar, and what only
//! they see on their own profile.
use crate::*;
use meter::{MINT, ROSE, SKY};
use portrait::{Draft, Photo};
use rust_glass::paint::{Knot, Painter};
use std::f32::consts::TAU;

/// How much of the ring shows while nothing happens.
const REST: f32 = 0.36;
/// Where its bright end stands then, clockwise from the right.
const HEAD: f32 = -0.55;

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

/// A line of light around `c`. It ends at the angle `head`, covers `share`
/// of the circle and fades towards its tail until it closes.
fn halo(p: &mut Painter, c: Vec2, radius: f32, width: f32, head: f32, share: f32, alpha: f32) {
    let share = share.clamp(0., 1.);
    let steps = (share * 60.).ceil().max(2.) as usize;
    let closed = look::smooth((share - 0.8) / 0.2);
    let knots: Vec<Knot> = (0..=steps)
        .map(|i| {
            let along = i as f32 / steps as f32;
            let angle = head - TAU * share * (1. - along);
            let light = along.powf(1.4) + (1. - along.powf(1.4)) * closed;
            let at = c + vec2(angle.cos(), angle.sin()) * radius;
            Knot::new(at, width * (0.45 + 0.55 * light), hue(angle / TAU).fade(alpha * light))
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

    /// The bubble: the photo, and a ring of light that closes under the
    /// pointer and turns while something loads.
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
        let photo = Rect::from_center_size(c, Vec2::splat(size - 7. + open));
        match &user {
            Some((_, name, avatar)) => self.face(ui, photo, name, avatar),
            None => {
                let mut p = ui.painter();
                p.fill(photo, Corner::Capsule, Color::white(0.08));
                p.icon(c, 17., Icon::User, WHITE.fade(0.85));
            }
        }
        let radius = size * 0.5 - 0.9;
        let spin = if self.extra.reduce { 0. } else { (ui.ctx.time * 5. % TAU as f64) as f32 * turning };
        let share = (REST + (1. - REST) * open) * (1. - turning) + REST * turning;
        let mut p = ui.painter();
        p.stroke(Rect::from_center_size(c, Vec2::splat(radius * 2. + 1.)), Corner::Capsule, 1., Color::white(0.14 * (1. - open)));
        halo(&mut p, c, radius, 1.9, HEAD + open * 1.9 + spin, share, 0.9 + 0.1 * open);
        drop(p);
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
        ui.painter().gradient(a, Corner::Capsule, ROSE.lerp(SKY, 0.5), SKY.lerp(MINT, 0.35), vec2(0.5, 1.));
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
                halo(&mut ui.painter(), c, 13., 2.2, turn, 0.4, t);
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
    pub(crate) fn my_buttons(&mut self, ui: &mut Ui, at: Vec2, p: &UserProfileView) {
        let editable = !(p.name_locked && p.image_locked);
        let mut wide = |s: &str| ui.ctx.measure(s, 14., Weight::Semibold).x + 51.;
        let words = [if editable { wide(tr("Edit profile")) + 10. } else { 0. }, wide(tr("Copy link")) + 10., wide(tr("Settings"))];
        // Where the words have no room for all three, the last ones keep only their picture.
        let room = ui.available().right().min(ui.clip.right() - 16.) - at.x;
        let whole: f32 = words.iter().sum();
        let link = whole - words[2] + 38. <= room;
        let settings = whole <= room;
        let mut x = at.x;
        let mut button = |ui: &mut Ui, key: &str, label: &str, i: Icon, spelled: bool| {
            let w = if spelled { ui.ctx.measure(label, 14., Weight::Semibold).x + 51. } else { 38. };
            let b = rect(x, at.y, w, 38.);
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
        if button(ui, "my-link", tr("Copy link"), Icon::Link, link) {
            menus::copy(ui.ctx, &p.uri);
        }
        if button(ui, "my-settings", tr("Settings"), Icon::Gear, settings) {
            self.visit(Route::Settings);
        }
    }
}
