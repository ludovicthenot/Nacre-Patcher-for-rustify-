//! The opening: three drops of light spin together into a pearl. The moment
//! they meet, a string of light swings and raises the name. Then the pearl
//! itself opens: it becomes the ring the app comes out of.
use super::*;
use look::smooth;
use rust_glass::paint::Feather;
use meter::{pearl, Tint, MINT, PEARL, ROSE, SKY};

/// Seconds until the three drops are one pearl.
const MEET: f32 = 0.52;
/// Shortest time on screen, and how long the way into the app takes.
const SHOWN: f64 = 1.35;
const LEAVE: f64 = 0.72;
/// Width of the pearl in points.
const PEARL_SIZE: f32 = 19.;
const NAME: &str = "Rustify";

#[derive(Default)]
pub struct Intro {
    born: Option<f64>,
    leave: Option<f64>,
    /// Played again from inside the app, which darkens first.
    again: bool,
}

/// How far the string is away from its rest, `d` from its middle and `t` after
/// the drops met. `half` is half its length.
pub fn swing(d: f32, t: f32, half: f32) -> f32 {
    if t <= 0. {
        return 0.;
    }
    let u = (d / half).clamp(-1., 1.);
    let held = 1. - u * u;
    // The whole string gives way, and short waves run outwards from the pearl.
    let give = 30. * (-4.6 * t).exp() * (t * 15.).sin();
    let front = 620. * t;
    let reached = smooth((front - d.abs()) / 60.);
    let waves = 9. * (-3.4 * t).exp() * reached * (d.abs() * 0.075 - t * 30.).sin();
    // While it waits it breathes.
    let calm = 3.2 * smooth((t - 0.7) / 0.8) * (t * 2.7).sin();
    held * (give + waves + calm)
}

/// The string of light around `c`, `t` seconds after the drops met.
fn string(p: &mut rust_glass::Painter, c: Vec2, half: f32, t: f32) {
    let steps = (half / 2.).ceil().clamp(8., 260.) as usize;
    let point = |i: usize| {
        let d = half * (2. * i as f32 / steps as f32 - 1.);
        c + vec2(d, swing(d, t, half))
    };
    for i in 0..steps {
        let u = (i as f32 + 0.5) / steps as f32;
        // It fades towards its ends. Pieces overlap, so the colour does it.
        let edge = smooth((0.5 - (u - 0.5).abs()) / 0.34);
        let near = (-((u - 0.5) * 2. * half / 60.).powi(2)).exp();
        let hue = Tint::Pearl.at(u).lerp(Color::WHITE, 0.6 * near);
        p.line(point(i), point(i + 1), 2.4, look::BASE_BOTTOM.lerp(hue, edge));
    }
}

/// The three drops on their way into the middle, `t` from 0 to 1. They spin
/// faster the closer they get, each with a tail of light.
fn drops(p: &mut rust_glass::Painter, c: Vec2, t: f32) {
    const TAIL: usize = 16;
    for (n, hue) in [ROSE, SKY, MINT].into_iter().enumerate() {
        let at = |t: f32| {
            let t = t.clamp(0., 1.);
            let angle = n as f32 * std::f32::consts::TAU / 3. - 1.2 + 5.4 * t * t;
            c + vec2(angle.cos(), angle.sin()) * (132. * (1. - t * t))
        };
        let shown = smooth(t / 0.35);
        for k in (0..TAIL).rev() {
            let left = 1. - (k as f32 + 0.5) / TAIL as f32;
            let (a, b) = (at(t - 0.017 * k as f32), at(t - 0.017 * (k + 1) as f32));
            p.line(a, b, 1. + 6. * left * left, look::BASE_BOTTOM.lerp(hue, 0.75 * left * left * shown));
        }
        let size = 6. + 5. * t;
        let b = Rect::from_center_size(at(t), vec2(size, size));
        p.shadow(b.expand(3.), Corner::Capsule, 12., hue.fade(0.55 * shown));
        p.fill(b, Corner::Capsule, hue.lerp(Color::WHITE, 0.35).fade(shown));
    }
}

impl Intro {
    pub fn replay() -> Self {
        Self { again: true, ..Default::default() }
    }
    /// Draws one frame over everything. `ready` says that the app behind is
    /// there. Returns `false` when the opening is over.
    pub fn draw(&mut self, ctx: &mut Context, ready: bool) -> bool {
        if ctx.theme.reduce_motion {
            return false;
        }
        let now = ctx.time;
        let age = now - *self.born.get_or_insert(now);
        // Anyone in a hurry clicks or types and is in.
        let hurry = (ctx.input.pressed && age > 0.) || !ctx.input.keys.is_empty();
        if ready && self.leave.is_none() && (age > SHOWN || hurry) {
            self.leave = Some(now);
        }
        let out = self.leave.map_or(0., |at| ((now - at) / LEAVE) as f32);
        if out >= 1. {
            return false;
        }
        ctx.request_repaint();
        // Messages wait until the app is there.
        ctx.hold_toasts();
        let screen = ctx.screen;
        let id = Id::new("intro");
        let layer = ctx.layer(id, Order::Popup);
        let mut ui = Ui::new(ctx, layer, id, screen);
        let c = screen.center();
        let c = vec2(c.x.round(), c.y.round() + 8.);
        let age = age as f32;
        let dark = if self.again { smooth(age / 0.24) } else { 1. };
        // Seconds since the drops met.
        let hit = age - MEET;

        // The pearl holds its breath and then opens until the app is all there.
        let far = vec2(screen.width() * 0.5, screen.height() * 0.5 + 8.).length() + 30.;
        let wide = ((out - 0.14) / 0.86).clamp(0., 1.);
        let open = far * wide * wide * (1.6 - 0.6 * wide);
        let hole = Rect::from_center_size(c, vec2(open, open) * 2.);

        // Everything of the opening lies outside the ring, which wipes it away.
        let half = 230f32.min(screen.width() * 0.36) * look::ease_out((hit + 0.02) / 0.55);
        let l = ui.layout_text(NAME, &TextStyle::new(38.).weight(Weight::Bold));
        let small = ui.layout_text(nacre::NAME, &TextStyle::new(12.5).weight(Weight::Medium));
        let mut p = ui.painter();
        let mask = p.add_mask(hole, Corner::Capsule, true, Default::default());
        p.with_mask(mask, |p| {
            let (top, bottom) = (look::BASE_TOP.lerp(look::BASE_BOTTOM, 0.55), look::BASE_BOTTOM);
            p.gradient(screen, 0., top.fade(dark), bottom.fade(dark), vec2(0., 1.));
            if half > 2. && hit > 0. {
                string(p, c, half, hit);
            }
        });
        if hit > 0. {
            // The wave raises the name, from the middle outwards.
            let pos = vec2((c.x - l.size.x * 0.5).round(), c.y + 34.);
            let count = NAME.len() as f32;
            let window = rect(pos.x - 6., c.y + 22., l.size.x + 12., l.size.y + 34.);
            let feather = Feather { top: 14., ..Default::default() };
            let mut inner = 0;
            p.with_mask(mask, |p| inner = p.add_mask(window, 0., false, feather));
            let leave = smooth(out / 0.30);
            p.with_mask(inner, |p| {
                p.text_scaled_fill(pos, &l, [PEARL.fade(0.), PEARL.fade(1. - leave)], 1., pos, |byte| {
                    let side = ((byte as f32 + 0.5) / count - 0.5).abs() * 2.;
                    let t = hit - 0.04 - 0.20 * side;
                    let come = look::ease_out(t / 0.55);
                    // Each letter rolls once more with the string.
                    let roll = 0.05 * (-3. * t.max(0.)).exp() * (t * 13.).sin();
                    (smooth(t / 0.22), roll - 0.75 * (1. - come))
                });
            });
            // The patch signs below, as small as in the title bar.
            let come = look::ease_out((hit - 0.34) / 0.6);
            if come > 0. {
                let pos = vec2((c.x - small.size.x * 0.5).round(), pos.y + l.size.y + 3. + 7. * (1. - come));
                p.with_mask(mask, |p| p.text(pos, &small, look::FAINT.fade(come * (1. - leave))));
            }
        }

        let flash = if hit < 0. { 0. } else { (-4.5 * hit).exp() };
        if hit < 0. {
            drops(&mut p, c, age / MEET);
        } else if wide <= 0. {
            // It jumps a little when it forms, and draws in before it opens.
            let at = c + vec2(0., swing(0., hit, half.max(1.)));
            let squash = 0.30 * (-8. * hit).exp() * (hit * 24.).cos();
            let grown = PEARL_SIZE * (1. - 0.22 * smooth(out / 0.14));
            p.shadow(
                Rect::from_center_size(at, vec2(16., 16.) + vec2(64., 14.) * flash),
                Corner::Capsule,
                20. + 26. * flash,
                Tint::Pearl.at(0.5).fade(0.22 + 0.5 * flash),
            );
            pearl(&mut p, at, vec2(grown * (1. + squash), grown * (1. - squash)), 1.3, 1.);
        } else {
            // The pearl is the ring: thick at first, a hair at the end.
            let light = 1. - smooth((wide - 0.35) / 0.65);
            let thick = 1.2 + (PEARL_SIZE * 0.39 - 1.2) * (1. - wide).powi(3) + 7. * wide * (1. - wide);
            p.shadow(hole.expand(thick), Corner::Capsule, 26., Tint::Pearl.at(0.5).fade(0.30 * light * (1. - wide)));
            for (hue, off) in [(ROSE, vec2(-1.3, -0.8)), (SKY, vec2(1.3, 0.9)), (MINT, vec2(0.5, -1.3))] {
                let apart = off * (1. + 7. * wide);
                p.stroke(hole.expand(thick).translate(apart), Corner::Capsule, thick, hue.fade(0.8 * light));
            }
            p.stroke(hole.expand(thick), Corner::Capsule, thick, PEARL.fade(light));
        }
        drop(p);
        if !ready && age > 2.4 {
            center(
                &mut ui,
                rect(c.x - 200., c.y + 118., 400., 26.),
                tr("Connecting to Spotify…"),
                14.,
                Weight::Medium,
                MUTED.fade(smooth((age - 2.4) / 0.5)),
            );
        }
        true
    }
}

#[test]
fn the_opening_waits_for_the_app_and_then_ends() {
    let mut ctx = Context::new();
    let mut intro = Intro::default();
    let mut frame = |time: f64, ready: bool| {
        ctx.begin_frame(vec2(800., 600.), 1., time, &[]);
        let on = intro.draw(&mut ctx, ready);
        ctx.end_frame();
        on
    };
    assert!(frame(0., false) && frame(5., false));
    assert!(frame(5.1, true) && frame(5.5, true));
    assert!(!frame(5.1 + LEAVE, true));
}

#[test]
fn the_string_is_held_at_its_ends_and_comes_to_rest() {
    for t in [0.05, 0.2, 0.6, 3.] {
        assert!(swing(200., t, 200.).abs() < 1e-3 && swing(-200., t, 200.).abs() < 1e-3);
    }
    assert_eq!(swing(0., -0.1, 200.), 0.);
    let most = |t: f32| (0..60).map(|i| swing(0., t + i as f32 * 0.01, 200.).abs()).fold(0., f32::max);
    assert!(most(0.) > 12. && most(3.) < 4.);
}
