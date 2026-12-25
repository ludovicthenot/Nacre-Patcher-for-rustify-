//! The person who is signed in: the bubble in the toolbar, and what only
//! they see on their own profile.
use crate::*;
use meter::{MINT, ROSE, SKY};
use rust_glass::paint::{Knot, Painter};
use std::f32::consts::TAU;

/// How much of the ring shows while nothing happens.
const REST: f32 = 0.36;
/// Where its bright end stands then, clockwise from the right.
const HEAD: f32 = -0.55;

/// Mother-of-pearl once around a circle, without a seam.
fn hue(turn: f32) -> Color {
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
            // Without a photo the first letter of the name stands in for it.
            Some((_, name, avatar)) if avatar.sources.is_empty() && !name.trim().is_empty() => {
                let first: String = name.trim().chars().take(1).flat_map(char::to_uppercase).collect();
                ui.painter().gradient(photo, Corner::Capsule, ROSE.lerp(SKY, 0.5), SKY.lerp(MINT, 0.35), vec2(0.5, 1.));
                center(ui, photo, &first, 16., Weight::Bold, Color::hex(0x17131f));
            }
            Some((_, _, avatar)) => self.cover(ui, photo, avatar, true, Icon::User),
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
            self.morph_open(page, avatar, true, Icon::User, photo);
        } else if self.errors.contains_key(&Route::Profile) {
            self.v.me_wanted = None;
            self.v.next_transition = Some(Transition::SlideX(1.));
            self.go(Route::Settings);
        }
    }

    /// Where other profiles have a button to follow them.
    pub(crate) fn my_buttons(&mut self, ui: &mut Ui, at: Vec2, uri: &str) {
        let mut x = at.x;
        let mut button = |ui: &mut Ui, key: &str, label: &str, icon: Icon| {
            let w = ui.ctx.measure(label, 14., Weight::Semibold).x + 51.;
            let b = rect(x, at.y, w, 38.);
            x += w + 10.;
            pill(ui, key, b, label, Some(icon), false)
        };
        if button(ui, "my-link", tr("Copy link"), Icon::Link) {
            menus::copy(ui.ctx, uri);
        }
        if button(ui, "my-settings", tr("Settings"), Icon::Gear) {
            self.navigate_side(Route::Settings, 7);
        }
    }
}
