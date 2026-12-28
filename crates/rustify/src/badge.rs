//! The logo of Rustify, drawn instead of loaded so that its bars can play: five
//! bars of frosted glass on a violet tile, in the measures of `assets/rustify_logo.png`.
use super::*;
use rust_glass::Painter;

/// Height of each bar as a part of the tile.
pub const BARS: [f32; 5] = [0.260, 0.428, 0.598, 0.371, 0.232];
/// Width of a bar, and from the middle of one to the next.
pub const BAR: f32 = 0.090;
pub const PITCH: f32 = 0.1406;
/// How round the tile is.
pub const ROUND: f32 = 0.24;
/// The upper and the lower color of the tile, and of its bars.
const TILE: [Color; 2] = [Color::hex(0x8a63ff), Color::hex(0x491fa8)];
pub const FROST: [Color; 2] = [Color::hex(0xffffff), Color::hex(0xc9bcf0)];

/// Draws the logo with sides of `size` around `c`. `play` stretches each bar and is 1 at rest.
pub fn draw(p: &mut Painter, c: Vec2, size: f32, alpha: f32, play: impl Fn(usize) -> f32) {
    let b = Rect::from_center_size(c, Vec2::splat(size));
    // The rims turn to mud where they are thinner than a pixel, as in the small icons.
    let rim = size >= 48.;
    p.gradient(b, size * ROUND, TILE[0].fade(alpha), TILE[1].fade(alpha), vec2(0., 1.));
    if rim {
        let w = size / 90.;
        p.stroke(b, size * ROUND, w * 2.2, Color::hex(0xb9a2ff).fade(0.22 * alpha));
        p.stroke(b, size * ROUND, w, Color::hex(0xd6c8ff).fade(0.42 * alpha));
    }
    for (i, high) in BARS.into_iter().enumerate() {
        let at = c + vec2((i as f32 - 2.) * PITCH * size, 0.);
        let bar = Rect::from_center_size(at, vec2(BAR, (high * play(i)).max(BAR)) * size);
        if rim {
            p.shadow(bar.translate(vec2(0., size * 0.012)), Corner::Capsule, size * 0.05, Color::hex(0x2a0f72).fade(0.30 * alpha));
        }
        p.gradient(bar, Corner::Capsule, FROST[0].fade(alpha), FROST[1].fade(alpha), vec2(0., 1.));
        if rim {
            p.stroke(bar.shrink(size * 0.006), Corner::Capsule, size * 0.012, Color::white(0.55 * alpha));
        }
    }
}

/// The logo as the icon of windows and of the tray.
pub fn icon() -> rust_glass::WindowIcon {
    let img = image::load_from_memory(include_bytes!("../../../assets/rustify_logo_64.png")).expect("the logo").into_rgba8();
    rust_glass::WindowIcon { width: img.width(), height: img.height(), rgba: img.into_raw() }
}

#[cfg(test)]
#[test]
fn the_icon_is_the_logo() {
    let icon = icon();
    assert_eq!((icon.width, icon.height, icon.rgba.len()), (64, 64, 64 * 64 * 4));
    let at = |x: usize, y: usize| &icon.rgba[(y * 64 + x) * 4..][..4];
    assert_eq!(at(0, 0)[3], 0);
    assert!(at(32, 32)[..3].iter().all(|v| *v > 220), "the middle bar");
    assert!(at(32, 8)[2] > 200 && at(32, 8)[1] < 140, "the violet of the tile");
}
