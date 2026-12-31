//! 8D audio: the song goes around the head of who listens. The sound itself is made in `rustify_audio`.
//! Here is its part of the equalizer, with a picture of where the song is right now.
use crate::*;
use rust_glass::{
    paint::{Knot, Painter},
};
use std::f32::consts::{PI, TAU};

/// Seconds for a turn.
const PACES: [f32; 3] = [14., 9., 5.5];
const USUAL: u8 = 1;
/// Its number among the effects.
pub const EFFECT: u8 = 8;
/// How much room it takes below the line of the effects.
pub const HIGH: f32 = 124.;
/// The orbit in the picture, which is seen from behind the listener and a little from above.
const ORBIT: Vec2 = vec2(62., 21.);
const TAIL: usize = 26;

impl Extras {
    fn pace_8d(&self) -> usize {
        (self.eight_d_pace.unwrap_or(USUAL) as usize).min(PACES.len() - 1)
    }
    /// Turns per second, or 0 without it.
    pub fn orbit(&self) -> f32 {
        if self.eq_enabled && self.eq_effect == EFFECT { 1. / PACES[self.pace_8d()] } else { 0. }
    }
}

/// Where the song is in the picture around `c`, and how close to who looks, from 0 to 1.
fn place(c: Vec2, angle: f32, open: f32) -> (Vec2, f32) {
    let (side, front) = angle.sin_cos();
    (c + vec2(side * ORBIT.x * open, -front * ORBIT.y * open), 0.5 - 0.5 * front)
}

impl Desk {
    /// The part of the equalizer for it, `on` being how far it is unfolded. Returns whether something is
    /// to be saved.
    pub fn eight_d(&mut self, ui: &mut Ui, a: Rect, on: f32) -> bool {
        let was = ui.opacity;
        ui.opacity = was * ((on - 0.45) / 0.55).clamp(0., 1.);
        let on = if self.extra.eq_enabled { on } else { 0. };
        let labels = [tr("Slow|8d"), tr("Medium|8d"), tr("Fast|8d")];
        // Both side by side in the middle, or the picture alone where there is no room.
        let (art, size) = (170., 246f32.min(a.width()));
        let beside = a.width() > art + size + 24.;
        let x = if beside { (a.width() - art - 24. - size) * 0.5 } else { (a.width() - size) * 0.5 };
        let head = if beside { sub(a, x, 0., art, a.height()) } else { sub(a, (a.width() - art) * 0.5, -8., art, a.height() - 34.) };
        let b = if beside { sub(a, x + art + 24., a.height() * 0.5 - 17., size, 34.) } else { sub(a, x, a.height() - 36., size, 34.) };
        self.head_8d(ui, head, on);
        let mut pace = self.extra.pace_8d();
        let changed = ui.in_rect("8d-pace", b, |ui| ui.add(Segmented::new(&mut pace, &labels).width(b.width()))).changed();
        ui.opacity = was;
        if changed {
            self.extra.eight_d_pace = Some(pace as u8);
            self.player.equalizer().configure(self.extra.eq_config())
        }
        changed
    }
    /// The head with its headphones, and the song on its way around it.
    fn head_8d(&mut self, ui: &mut Ui, a: Rect, on: f32) {
        let still = ui.ctx.theme.reduce_motion;
        let c = vec2(a.center().x, a.center().y + 4.);
        // The sound says where it is some hundred times a second, not at every picture. In between it is
        // carried on, and what is wrong with that is made good little by little.
        let id = ui.make_id("8d-angle");
        let heard = self.player.equalizer().angle();
        let (mut angle, before, known): (f32, f32, bool) = ui.ctx.get(id);
        let moving = on > 0.01 && self.extra.orbit() > 0. && self.audio.is_on() && self.remote_target().is_none();
        if !known || still {
            angle = heard
        } else if moving {
            angle += TAU * self.extra.orbit() * ui.ctx.dt;
            // Before the first sound there is nothing to follow.
            if heard != before {
                let off = (heard - angle + PI).rem_euclid(TAU) - PI;
                angle += off * if off.abs() > 1. { 1. } else { (ui.ctx.dt * 60.).min(0.25) }
            }
        }
        ui.ctx.set(id, (angle, heard, true));
        if moving && ui.ctx.input.focused {
            if still { ui.ctx.request_repaint_after(Duration::from_millis(500)) } else { ui.ctx.request_repaint() }
        }

        let hue = accent_color();
        let ink = text_color();
        let open = 0.55 + 0.45 * on;
        let (at, near) = place(c, angle, open);
        let ring = |p: &mut Painter, front: bool| {
            // The half behind the head is drawn before it.
            let knots = (0..=24)
                .map(|n| {
                    let t = n as f32 / 24. * PI + if front { PI * 0.5 } else { -PI * 0.5 };
                    let (at, near) = place(c, t, open);
                    Knot::new(at, 1.2 + 0.8 * near, ink.fade((0.08 + 0.12 * near) * (0.6 + 0.4 * on)))
                })
                .collect::<Vec<_>>();
            p.path(&knots)
        };
        let comet = |p: &mut Painter| {
            let tail = (0..=TAIL)
                .map(|n| {
                    let t = n as f32 / TAIL as f32;
                    let (at, near) = place(c, angle - 1.5 * (1. - t), open);
                    Knot::new(at, (0.6 + 5. * t * t) * (0.7 + 0.5 * near), hue.fade(on * t * t * (0.35 + 0.5 * near)))
                })
                .collect::<Vec<_>>();
            p.path(&tail);
            let z = 5.5 + 5. * near;
            p.shadow(Rect::from_center_size(at, Vec2::splat(z)), Corner::Capsule, 9. + 7. * near, hue.fade(0.85 * on));
            p.fill(Rect::from_center_size(at, Vec2::splat(z)), Corner::Capsule, ink.lerp(hue.lerp(WHITE, 0.35), on).fade(0.35 + 0.65 * on))
        };
        let mut p = ui.painter();
        ring(&mut p, false);
        if near < 0.5 {
            comet(&mut p)
        }
        // The head, seen from behind.
        let head = Rect::from_center_size(c + vec2(0., -7.), vec2(37., 45.));
        p.gradient(head, Corner::Capsule, Color::gray(0.34), Color::gray(0.17), vec2(0., 1.));
        p.stroke(head, Corner::Capsule, 1., Color::white(0.13));
        p.arc(head.center() + vec2(0., -2.), 23.5, 3.6, -PI, PI, Color::white(0.62), Color::white(0.62));
        // The ear that hears more is brighter.
        let side = angle.sin() * on;
        for s in [-1., 1.] {
            let loud = (0.5 + 0.5 * s * side) * on;
            let ear = Rect::from_center_size(head.center() + vec2(s * 23.5, 4.), vec2(8.5 + 1.5 * loud, 19. + 3. * loud));
            if on > 0.01 {
                p.shadow(ear, 4.5, 12., hue.fade(0.6 * loud * loud))
            }
            p.fill(ear, 4.5, Color::white(0.62).lerp(hue.lerp(WHITE, 0.25), loud))
        }
        ring(&mut p, true);
        if near >= 0.5 {
            comet(&mut p)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_off_until_it_is_wanted_and_survives_a_restart() {
        assert_eq!(rustify_player::EqEffect::from_index(EFFECT as usize), rustify_player::EqEffect::EightD);
        let mut e = Extras { eq_effect: EFFECT, ..Default::default() };
        assert_eq!(e.eq_config().orbit, 0., "like the other effects it needs the equalizer");
        e.eq_enabled = true;
        assert!((e.eq_config().orbit - 1. / 9.).abs() < 1e-6);
        e.eight_d_pace = Some(2);
        let again: Extras = serde_json::from_str(&serde_json::to_string(&e).unwrap()).unwrap();
        assert_eq!(again.orbit(), e.orbit());
        e.eight_d_pace = Some(200);
        assert!(e.orbit() > 0.);
    }

    #[test]
    fn the_song_is_seen_where_it_is_heard() {
        let c = vec2(0., 0.);
        assert!(place(c, PI * 0.5, 1.).0.x > 60., "on the right after a quarter of a turn");
        assert!(place(c, 0., 1.).1 < 0.01, "far away in front");
        assert!(place(c, PI, 1.).1 > 0.99);
    }
}
