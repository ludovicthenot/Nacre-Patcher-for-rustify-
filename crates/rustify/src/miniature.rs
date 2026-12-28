//! The window as a small picture, in the colors and shapes of a theme: a home page with covers, the
//! library and the player. It is drawn from shapes, so it stays sharp when it grows to the window.
use super::*;
use crate::css::CustomTheme;
use rust_glass::{geometry::lerp, paint::Feather};
use std::f32::consts::TAU;

mod scenes;

type Pen<'a> = rust_glass::paint::Painter<'a>;
/// The picture is laid out on this grid, whatever its size.
const GRID: Vec2 = Vec2 { x: 160., y: 100. };
/// Songs and lists that do not exist.
const NAMES: [&str; 6] = ["Low Sun", "Slow Tide", "Neon Rain", "Paper Moons", "Glasshouse", "Night Ferry"];

/// A cover, one of six. `tint` pulls it towards the colors of a theme.
fn cover(p: &mut rust_glass::paint::Painter<'_>, a: Rect, corner: f32, n: usize, tint: Option<Color>) {
    let c = |hex: u32| {
        let c = Color::hex(hex);
        tint.map_or(c, |t| c.lerp(t, 0.34))
    };
    let (w, h) = (a.width(), a.height());
    let at = |x: f32, y: f32, size: f32| Rect::from_center_size(a.min + vec2(w * x, h * y), Vec2::splat(w * size));
    let inside = p.add_mask(a, corner, false, Default::default());
    match n % 6 {
        // The sun over the sea.
        0 => {
            // The sea lies below, so nothing of the sky shows on its edge.
            p.fill(a, corner, c(0x1b2747));
            p.with_mask(inside, |p| {
                p.gradient(sub(a, 0., 0., w, h * 0.61), 0., c(0x2b2350), c(0xef7f5b), vec2(0., 1.));
                p.shadow(at(0.5, 0.5, 0.5), Corner::Capsule, w * 0.2, c(0xffc27a).fade(0.55));
                p.fill(at(0.5, 0.5, 0.42), Corner::Capsule, c(0xffe0a3));
                p.gradient(sub(a, 0., h * 0.6, w, h * 0.4), 0., c(0x31476f), c(0x131c38), vec2(0., 1.));
                for (y, len) in [(0.67, 0.34), (0.75, 0.24), (0.83, 0.15)] {
                    p.fill(Rect::from_center_size(a.min + vec2(w * 0.5, h * y), vec2(w * len, h * 0.028)), Corner::Capsule, c(0xffd08e).fade(0.8))
                }
            })
        }
        // Waves of water, one behind the other.
        1 => {
            p.gradient(a, corner, c(0x0f4c5c), c(0x0b2530), vec2(0., 1.));
            p.with_mask(inside, |p| {
                p.fill(at(0.74, 0.24, 0.2), Corner::Capsule, c(0xe9f5db));
                for (x, y, hex) in [(0.2, 1.02, 0x1f7a8c), (0.85, 1.12, 0x2a9d8f), (0.35, 1.3, 0x83c5be)] {
                    p.fill(at(x, y, 0.95), Corner::Capsule, c(hex))
                }
            })
        }
        // Rain in neon light.
        2 => {
            p.gradient(a, corner, c(0x3a0ca3), c(0xf72585), vec2(1., 1.));
            p.with_mask(inside, |p| {
                for (n, x) in [0.12, 0.32, 0.5, 0.7, 0.9, 1.08].into_iter().enumerate() {
                    let y = [0.1, 0.42, 0.02, 0.3, 0.12, 0.5][n];
                    p.line(a.min + vec2(w * x, h * y), a.min + vec2(w * (x - 0.16), h * (y + 0.42)), w * 0.045, c([0x4cc9f0, 0xffffff, 0xffa3d1][n % 3]).fade(0.85))
                }
            })
        }
        // The moon, cut out of paper.
        3 => {
            p.gradient(a, corner, c(0x1d2b53), c(0x3f4c8a), vec2(0., 1.));
            p.with_mask(inside, |p| {
                p.fill(at(0.5, 0.48, 0.52), Corner::Capsule, c(0xf6e7c1));
                p.fill(at(0.62, 0.41, 0.46), Corner::Capsule, c(0x263566));
                for (x, y, s) in [(0.18, 0.2, 0.045), (0.82, 0.72, 0.06), (0.24, 0.78, 0.035), (0.78, 0.18, 0.035)] {
                    p.fill(at(x, y, s), Corner::Capsule, c(0xfff6dd))
                }
            })
        }
        // Panes of glass.
        4 => {
            p.gradient(a, corner, c(0xf4a261), c(0xe76f51), vec2(1., 1.));
            p.with_mask(inside, |p| {
                p.fill(sub(a, w * 0.5, 0., w * 0.5, h * 0.5), 0., c(0x2a9d8f));
                p.fill(sub(a, 0., h * 0.5, w * 0.5, h * 0.5), 0., c(0x264653));
                p.fill(at(0.5, 0.5, 0.56), Corner::Capsule, c(0xe9c46a));
                p.fill(at(0.5, 0.5, 0.24), Corner::Capsule, c(0x264653))
            })
        }
        // Rings, like the grooves of a record.
        _ => {
            p.fill(a, corner, c(0x14141c));
            p.with_mask(inside, |p| {
                for (n, hex) in [0xe63946, 0x14141c, 0xf1faee, 0x14141c, 0xe63946].into_iter().enumerate() {
                    p.fill(at(0.5, 0.5, 0.92 - 0.18 * n as f32), Corner::Capsule, c(hex))
                }
            })
        }
    }
}
/// The window in `a`. Its song is at `song`, and `life` is how much it moves, both from 0 to 1.
pub fn draw(ui: &mut Ui, a: Rect, own: CustomTheme, skin: Skin, song: f32, life: f32) {
    let (t, flat) = (css::resolve_in(own, skin), skin == Skin::Spotify);
    match t.layout.filter(|_| !flat) {
        Some(css::Layout::Dial) => return dial(ui, a, t, song, life),
        Some(css::Layout::Island) => return island(ui, a, t, song, life),
        Some(css::Layout::Eclipse) => return scenes::eclipse(ui, a, t, song, life),
        Some(css::Layout::Horizon) => return scenes::horizon(ui, a, t, song, life),
        Some(css::Layout::Pane) => return scenes::pane(ui, a, t, song, life),
        Some(css::Layout::Blade) => return scenes::blade(ui, a, t, song, life),
        Some(css::Layout::Letters) => return scenes::letters(ui, a, t, song, life),
        None if skin == Skin::Apple => return scenes::apple(ui, a, t, song, life),
        None => (),
    }
    let (x, y) = (a.width() / GRID.x, a.height() / GRID.y);
    let k = x.min(y);
    let at = |l: f32, top: f32, w: f32, h: f32| sub(a, l * x, top * y, w * x, h * y);
    // Covers and buttons keep their shape in a window of another one.
    let square = |l: f32, top: f32, size: f32| sub(a, l * x, top * y, size * k, size * k);
    let round = |l: f32, top: f32, size: f32| Rect::from_center_size(a.min + vec2(l * x, top * y), Vec2::splat(size * k));
    let (words, muted, mut accent) = (t.text.unwrap_or(WHITE), t.muted.unwrap_or(MUTED), t.accent.unwrap_or(ACCENT));
    let bg_top = t.bg_top.unwrap_or(Color::hex(0x3b2f63));
    let bg_bottom = if flat { bg_top } else { t.bg_bottom.unwrap_or(Color::hex(0x12101f)) };
    // A theme that takes the color of the cover has here that of the song in the picture.
    let dye = t.dye.map(|s| bg_top.lerp(scenery::tone(Color::hex(0xe0764f)), s));
    let (bg_top, bg_bottom) = dye.map_or((bg_top, bg_bottom), |c| (c, c));
    if t.dye.is_some() {
        accent = Color::hex(0xffb894)
    }
    let solid = t.solid.filter(|_| !flat).map(|c| dye.map_or(c, |d| d.lerp(Color::WHITE, 0.055)));
    let panel = t.panel.unwrap_or(Color::white(0.09));
    let card = t.surface_bg.unwrap_or(Color::white(0.1));
    let corner = t.radius.unwrap_or(if flat { 8. } else { 26. }) * 0.17 * k;
    let small = (t.cover_radius.unwrap_or(26.) * 0.17 * k).min(4. * k);
    let button = t.button_radius.map_or(Corner::Capsule, |r| Corner::Radius((r * 0.18 * k).min(3. * k)));
    let tint = own.accent.filter(|_| own.bg_top.is_some() && dye.is_none());
    let edge = 8. * (k / 1.9).max(1.);
    let mut p = ui.painter();
    let inside = p.add_mask(a, edge, false, Default::default());
    p.gradient(a, edge, bg_top, bg_bottom, vec2(0.25, 1.));
    if let Some(ground) = dye {
        flood(&mut p, a, inside, edge, a.min + vec2(11. * x, 92. * y), ground, life)
    }
    if !flat && solid.is_none() {
        // The cover of the song shines through the whole window.
        let [warm, cool] = if t.bg_top.is_some() { [t.bg_glow.unwrap_or(accent.fade(0.3)), accent.fade(0.2)] } else { [Color::hex(0xff8a5c).fade(0.42), Color::hex(0x5b8def).fade(0.36)] };
        p.with_mask(inside, |p| {
            p.shadow(at(78., -22., 70., 58.), Corner::Capsule, 34. * k, warm);
            p.shadow(at(-14., 48., 74., 62.), Corner::Capsule, 34. * k, cool);
        });
    }
    // Glass has light on its upper edge, and the panels of the other version have nothing.
    let sheet = |p: &mut rust_glass::paint::Painter<'_>, b: Rect, corner: Corner| {
        if flat {
            return p.fill(b, corner, panel);
        }
        if let Some(c) = solid {
            return p.fill(b, corner, c);
        }
        p.shadow(b.translate(vec2(0., 1.2 * k)), corner, 4. * k, Color::black(0.22));
        p.gradient(b, corner, panel.lerp(Color::white(0.24), 0.45), panel, vec2(0.1, 1.));
        p.stroke(b, corner, (0.3 * k).max(0.8), Color::white(0.2 * t.edge_light.unwrap_or(1.).min(1.6)));
    };
    let line = |p: &mut rust_glass::paint::Painter<'_>, l: f32, top: f32, w: f32, h: f32, c: Color| p.fill(at(l, top, w, h), Corner::Capsule, c);

    // ----- the library -----
    let (shelf_top, shelf_end) = if flat { (11., 86.) } else { (4., 84.) };
    let shelf = at(if flat { 2. } else { 4. }, shelf_top, 34., shelf_end - shelf_top);
    sheet(&mut p, shelf, Corner::Radius(corner));
    // Its header, below the mark that a card has in this corner.
    let first = shelf_top + if flat { 10. } else { 16. };
    let head = first - 5.4;
    let l = if flat { 5. } else { 7. };
    p.icon(round(l + 2., head, 0.).min, 4. * k, Icon::Library, muted);
    line(&mut p, l + 6., head - 0.8, 12., 1.6, words.fade(0.92));
    for n in 0..6 {
        let top = first + n as f32 * 10. * (shelf_end - first) / 62.;
        let on = n == 1;
        if on {
            p.fill(at(if flat { 3.5 } else { 5.5 }, top - 1.4, 31., 9.6), small * 1.1, card.lerp(accent, if flat { 0. } else { 0.1 }).alpha(card.a.max(0.12)))
        }
        cover(&mut p, square(if flat { 5. } else { 7. }, top, 6.8), if n == 4 { 3.4 * k } else { small * 0.6 }, n + 3, tint);
        let l = if flat { 14. } else { 16. };
        line(&mut p, l, top + 1.4, [13., 15., 10., 14., 9., 12.][n], 1.6, if on { accent } else { words.fade(0.92) });
        line(&mut p, l, top + 4.6, [8., 7., 11., 6., 8., 7.][n], 1.2, muted.fade(0.65))
    }

    // ----- the page -----
    let (l, r) = if flat { (38., 158.) } else { (42., 156.) };
    if flat {
        let page = at(l, 11., r - l, 75.);
        p.fill(page, corner, panel);
        // The page takes on the color of the first cover.
        p.gradient(at(l, 11., r - l, 34.), corner, accent.lerp(Color::hex(0x7a4b3a), 0.45).lerp(panel, 0.45), panel, vec2(0., 1.))
    }
    let field = if flat { card.lerp(Color::WHITE, 0.06) } else { Color::white(0.13) };
    p.fill(round(68., 5.6, 6.4), Corner::Capsule, field);
    p.icon(round(68., 5.6, 0.).min, 3.6 * k, Icon::Home, words);
    p.fill(at(73., 2.4, 42., 6.4), Corner::Capsule, field);
    p.icon(round(77., 5.6, 0.).min, 3. * k, Icon::Search, muted);
    line(&mut p, 80.5, 5., 17., 1.2, muted.fade(0.6));
    let pad = l + if flat { 5. } else { 1. };
    let wide = r - pad - if flat { 5. } else { 0. };
    let chips = if flat { 14.5 } else { 13.5 };
    for (n, (dx, w)) in [(0., 9.), (11., 13.), (26., 16.)].into_iter().enumerate() {
        let b = at(pad + dx, chips, w, 5.4);
        let (ground, ink) = if n == 0 {
            (t.button_active_bg.filter(|_| !flat).unwrap_or(words), t.button_active_color.filter(|_| !flat).unwrap_or(if flat { Color::BLACK } else { INK }))
        } else {
            (t.button_bg.unwrap_or(Color::white(0.13)), t.button_color.unwrap_or(words))
        };
        p.fill(b, button, ground);
        p.fill(Rect::from_center_size(b.center(), vec2(b.width() - 5. * x, 1.3 * y)), Corner::Capsule, ink.fade(0.9))
    }
    let tiles = chips + 8.4;
    let tile = (wide - 6.) / 3.;
    let mut names = Vec::with_capacity(12);
    for n in 0..6 {
        let (cx, cy) = (pad + (n % 3) as f32 * (tile + 3.), tiles + (n / 3) as f32 * 11.4);
        let b = at(cx, cy, tile, 9.4);
        p.fill(b, small * 0.9, card.lerp(Color::WHITE, 0.03));
        cover(&mut p, sub(b, 0., 0., b.height(), b.height()), small * 0.9, n, tint);
        let from = b.left() + b.height() + 2. * x;
        names.push((Rect { min: vec2(from, b.top()), max: vec2(b.right() - x, b.bottom()) }, NAMES[n], 3.3, if n == 0 { accent } else { words }));
        if n == 0 {
            // It plays, and dances while the pointer is on the picture.
            for i in 0..3 {
                let beat = (song * (34. + 9. * i as f32) + i as f32 * 1.9).sin() * 0.5 + 0.5;
                let tall = (1.4 + lerp(1.2 + 0.7 * i as f32, 3.4 * beat, life)) * y;
                let q = vec2(b.right() - (6.2 - 1.6 * i as f32) * x, b.center().y + 2. * y);
                p.fill(Rect { min: vec2(q.x, q.y - tall), max: vec2(q.x + 0.9 * x, q.y) }, 0.4 * k, accent)
            }
        }
    }
    let shelf_title = tiles + 25.;
    names.push((at(pad, shelf_title, 60., 6.), tr("Recently played"), 4.7, words));
    // The covers slide a little, and go on under the edge of the page.
    let edge_of_page = Rect { min: at(l, 0., 0., 0.).min, max: at(r, 86., 0., 0.).min };
    // On glass the page has no edge, so the covers fade out.
    let fade = if flat { Default::default() } else { Feather { left: 5. * k * life, right: 14. * k, ..Default::default() } };
    let page = p.add_mask(edge_of_page, if flat { corner } else { 0. }, false, fade);
    let covers = shelf_title + 7.6;
    let side = 21.6;
    let step = (side + 3.2) * k / x;
    let under = covers + side * k / y + 2.2;
    p.with_mask(page, |p| {
        for n in 0..6 {
            let left = pad + n as f32 * step - 9. * life;
            let b = square(left, covers, side);
            if !flat {
                p.shadow(b.translate(vec2(0., 1.2 * k)), small, 3. * k, Color::black(0.3))
            }
            cover(p, b, small * 1.3, [2, 4, 1, 0, 5, 3][n], tint);
            line(p, left, under, [14., 11., 15., 12., 13., 12.][n], 1.6, words.fade(0.92));
        }
    });

    // ----- the player -----
    let bar = if flat { at(0., 87., 160., 13.) } else { at(4., 86.6, 152., 10.6) };
    if !flat {
        sheet(&mut p, bar, Corner::Radius(corner.min(5.3 * k)))
    }
    let mid = bar.center().y;
    let on_bar = |l: f32, dy: f32, w: f32, h: f32| rect(a.left() + l * x, mid + dy * k, w * x, h * k);
    let b = rect(bar.left() + 2.2 * k, mid - 3.9 * k, 7.8 * k, 7.8 * k);
    cover(&mut p, b, small * 0.7, 0, tint);
    names.push((Rect { min: vec2(b.right() + 2. * x, mid - 3.9 * k), max: vec2(a.left() + 46. * x, mid) }, NAMES[0], 3.2, words));
    p.fill(rect(b.right() + 2. * x, mid + 1.3 * k, 11. * x, 1.2 * k), Corner::Capsule, muted.fade(0.65));
    let center = vec2(a.left() + 82. * x, mid - 1.7 * k);
    let play = Rect::from_center_size(center, Vec2::splat(5.8 * k));
    p.gradient(play, Corner::Capsule, t.play_bg.unwrap_or(words), t.play_bg_bottom.or(t.play_bg).unwrap_or(words), vec2(0., 1.));
    p.icon(center, 3.5 * k, Icon::Pause, t.play_color.or(t.ink).unwrap_or(INK));
    for (dx, i) in [(-7.4, Icon::Backward), (7.4, Icon::Forward)] {
        p.icon(center + vec2(dx * k, 0.), 3.4 * k, i, muted)
    }
    for (dx, i) in [(-14., Icon::Shuffle), (14., Icon::Repeat)] {
        p.icon(center + vec2(dx * k, 0.), 3. * k, i, if dx < 0. { accent } else { muted })
    }
    let way = on_bar(58., 2.9, 48., 1.1);
    let done = if flat && life < 0.01 { words } else { accent };
    p.fill(way, Corner::Capsule, Color::white(0.2));
    p.fill(Rect { max: vec2(way.left() + way.width() * song, way.max.y), ..way }, Corner::Capsule, done);
    p.fill(Rect::from_center_size(vec2(way.left() + way.width() * song, way.center().y), Vec2::splat((1.6 + 0.9 * life) * k)), Corner::Capsule, words);
    let loud = on_bar(134., -0.6, 17., 1.1);
    p.icon(vec2(loud.left() - 3.4 * k, mid), 3.4 * k, Icon::Volume, muted);
    p.fill(loud, Corner::Capsule, Color::white(0.2));
    p.fill(Rect { max: vec2(loud.left() + loud.width() * 0.62, loud.max.y), ..loud }, Corner::Capsule, words);
    p.stroke(a, edge, 1., Color::white(0.1));
    drop(p);
    words_on(ui, names, k)
}
/// The words of a picture. One size of letters for every size of it, so growing lays nothing out again.
fn words_on(ui: &mut Ui, names: Vec<(Rect, &str, f32, Color)>, k: f32) {
    for (b, s, size, c) in names {
        let l = ui.layout_text(s, &TextStyle::new(40.).weight(Weight::Bold));
        let scale = size * k / 40.;
        let scale = scale.min(b.width() / l.size.x.max(1.));
        let q = vec2(b.left(), b.center().y - l.size.y * scale * 0.5);
        ui.painter().text_scaled(q, &l, c, scale, q)
    }
}
/// The tone of the song in the picture runs out of the player at `from`, further while the pointer is there.
fn flood(p: &mut Pen, a: Rect, inside: u32, edge: f32, from: Vec2, ground: Color, life: f32) {
    let r = lerp(0.62, 0.84, life) * a.width().min(a.height() * 1.6);
    p.fill(a, edge, ground.lerp(scenery::tone(Color::hex(0x5b8def)), 0.75));
    p.with_mask(inside, |p| {
        p.fill(Rect::from_center_size(from, Vec2::splat(r * 1.86)), Corner::Capsule, ground);
        for n in 0..6 {
            let turn = 0.4 + n as f32 * 1.05 + 0.3 * life;
            let size = r * (0.62 + 0.16 * (n as f32 * 1.9 + 2. * life).sin());
            p.fill(Rect::from_center_size(from + vec2(turn.cos(), turn.sin()) * (r - size * 0.5), Vec2::splat(size)), Corner::Capsule, ground)
        }
    })
}
/// Stars that turn around `pole` while the pointer is there.
fn sky(p: &mut Pen, a: Rect, edge: f32, pole: Vec2, many: f32, life: f32) {
    let k = (a.width() / GRID.x).min(a.height() / GRID.y);
    let inside = p.add_mask(a, edge, false, Default::default());
    p.with_mask(inside, |p| {
        for n in 0..(150. * many) as usize {
            let r = scenery::noise(n, 1).sqrt() * a.width() * 0.95;
            let turn = scenery::noise(n, 2) * TAU + 0.12 * life;
            let at = pole + vec2(turn.cos(), turn.sin()) * r;
            let bright = scenery::noise(n, 3).powi(4);
            if a.contains(at) {
                p.fill(Rect::from_center_size(at, Vec2::splat(lerp(0.35, 0.8, bright) * k)), Corner::Capsule, Color::hex(0xdfe6ff).fade(lerp(0.22, 0.9, bright)))
            }
        }
    })
}
/// The way around the disc, and the planet on it.
fn planet(p: &mut Pen, mid: Vec2, ring: f32, k: f32, song: f32, ground: Color, light: Color) {
    let (way, up) = (song * TAU, TAU * 0.25);
    p.stroke(Rect::from_center_size(mid, Vec2::splat(ring * 2.)), Corner::Capsule, 0.3 * k, Color::white(0.18));
    p.arc(mid, ring, 0.5 * k, -up, way, light.fade(0.1), light);
    let at = mid + vec2((way - up).cos(), (way - up).sin()) * ring;
    p.fill(Rect::from_center_size(at, Vec2::splat(3.8 * k)), Corner::Capsule, ground);
    p.gradient(Rect::from_center_size(at, Vec2::splat(2.8 * k)), Corner::Capsule, light.lerp(Color::WHITE, 0.6), light.lerp(Color::BLACK, 0.4), vec2(0.6, 1.))
}
/// The progress of the song in `b`. It dances while the pointer is on the picture.
fn dance(p: &mut Pen, b: Rect, count: usize, song: f32, life: f32, light: Color) {
    let step = b.width() / count as f32;
    for n in 0..count {
        let wave = (n as f32 * 1.7 + song * 40.).sin() * 0.5 + 0.5;
        let tall = lerp(0.18, 0.2 + 0.8 * wave * (0.35 + 0.65 * (n as f32 * 0.9).cos().abs()), 0.25 + 0.75 * life);
        let c = vec2(b.left() + step * (n as f32 + 0.5), b.center().y);
        p.fill(Rect::from_center_size(c, vec2(step * 0.56, b.height() * tall)), Corner::Capsule, if (n as f32) < song * count as f32 { light } else { Color::white(0.24) })
    }
}
/// The buttons of a player around `mid`.
fn buttons(p: &mut Pen, mid: Vec2, k: f32, words: Color, muted: Color, ground: Color) {
    p.fill(Rect::from_center_size(mid, Vec2::splat(8. * k)), Corner::Capsule, words);
    p.icon(mid, 4.6 * k, Icon::Pause, ground);
    for (dx, i, size) in [(-13., Icon::Shuffle, 3.), (-7.8, Icon::Backward, 3.7), (7.8, Icon::Forward, 3.7), (13., Icon::Repeat, 3.)] {
        p.icon(mid + vec2(dx * k, 0.), size * k, i, if size > 3.5 { words } else { muted })
    }
}
/// The window with the song as a disc on the left, the places on an orbit around it, and a Home page
/// that begins with a constellation.
fn dial(ui: &mut Ui, a: Rect, t: CustomTheme, song: f32, life: f32) {
    let (x, y) = (a.width() / GRID.x, a.height() / GRID.y);
    let k = x.min(y);
    let dot = |l: f32, top: f32| a.min + vec2(l * x, top * y);
    let (words, muted, accent) = (t.text.unwrap_or(WHITE), t.muted.unwrap_or(MUTED), t.accent.unwrap_or(ACCENT));
    let top = t.bg_top.unwrap_or(Color::BLACK);
    let edge = 8. * (k / 1.9).max(1.);
    let light = Color::hex(0xef9a6b);
    let mid = dot(23., 29.);
    let mut p = ui.painter();
    p.gradient(a, edge, top, t.bg_bottom.unwrap_or(top), vec2(0., 1.));
    if let Some(many) = t.stars {
        sky(&mut p, a, edge, mid, many, life)
    }
    let inside = p.add_mask(a, edge, false, Default::default());

    // ----- the song and the places around it -----
    let far = 25. * k;
    p.with_mask(inside, |p| p.stroke(Rect::from_center_size(mid, Vec2::splat(2. * far)), Corner::Capsule, 0.3 * k, Color::white(0.13)));
    let on = |n: f32| {
        let turn = lerp(-1.1, 1.1, n / 6.);
        mid + vec2(turn.cos(), turn.sin()) * far
    };
    // The sun goes on to the next place while the pointer is there.
    let sun = on(look::smooth(life));
    p.shadow(Rect::from_center_size(sun, Vec2::splat(6. * k)), Corner::Capsule, 3. * k, accent.fade(0.35));
    for n in 0..7 {
        p.fill(Rect::from_center_size(on(n as f32), Vec2::splat(5.4 * k)), Corner::Capsule, top)
    }
    p.fill(Rect::from_center_size(sun, Vec2::splat(6.4 * k)), Corner::Capsule, accent);
    for (n, i) in [Icon::Home, Icon::Books, Icon::Heart, Icon::Clock, Icon::Folder, Icon::Palette, Icon::Gear].into_iter().enumerate() {
        let c = on(n as f32);
        let near = (1. - (c - sun).length() / (4. * k)).clamp(0., 1.);
        p.icon(c, 3.3 * k, i, muted.lerp(top, near));
        let wide = [7., 8., 10., 8., 9., 8., 8.][n] * k;
        p.fill(Rect { min: c + vec2(5. * k, -0.7 * k), max: c + vec2(5. * k + wide, 0.7 * k) }, Corner::Capsule, muted.lerp(words, near).fade(lerp(0.5, 0.95, near)))
    }
    planet(&mut p, mid, 18.6 * k, k, song, top, light);
    cover(&mut p, Rect::from_center_size(mid, Vec2::splat(31.5 * k)), 15.75 * k, 0, None);
    let mut names = vec![(sub(a, 4.5 * x, 57. * y, 28. * x, 6. * y), NAMES[0], 5., words)];
    p.fill(sub(a, 4.5 * x, 64.6 * y, 14. * x, 1.4 * y), Corner::Capsule, muted.fade(0.7));
    p.icon(dot(40.5, 60.4), 3.8 * k, Icon::Heart, light);
    dance(&mut p, sub(a, 4.5 * x, 69. * y, 37.5 * x, 6.4 * y), 26, song, life, accent);
    buttons(&mut p, dot(23., 83.4), k, words, muted, top);
    for (n, i) in [Icon::Lyrics, Icon::MusicQueue, Icon::TrackDetails, Icon::Connect].into_iter().enumerate() {
        p.icon(dot(9.5 + 9. * n as f32, 93.6), 3.2 * k, i, muted)
    }

    // ----- the page -----
    let (l, r) = (68., 156.);
    names.push((sub(a, l * x, 5.4 * y, 46. * x, 6. * y), tr("Good evening"), 5.4, words));
    for (n, (from, w)) in [(122., 8.), (131.5, 11.), (144., 12.)].into_iter().enumerate() {
        let b = sub(a, from * x, 5.8 * y, w * x, 5.2 * y);
        p.fill(b, Corner::Capsule, if n == 0 { words } else { Color::white(0.1) });
        p.fill(Rect::from_center_size(b.center(), vec2(b.width() - 4.6 * x, 1.2 * y)), Corner::Capsule, if n == 0 { top } else { words.fade(0.85) })
    }
    let spots: Vec<Vec2> = (0..6).map(|n| dot(l + 7. + 14.9 * n as f32, 26.5 + 2.6 * (n as f32 * 2.3 + 0.8).sin())).collect();
    for pair in spots.windows(2) {
        let way = (pair[1] - pair[0]).normalized() * (6.8 * k);
        p.line(pair[0] + way, pair[1] - way, 0.3 * k, Color::white(0.3))
    }
    for (n, c) in spots.iter().enumerate() {
        cover(&mut p, Rect::from_center_size(*c, Vec2::splat(11. * k)), 5.5 * k, n, None);
        if n == 0 {
            p.stroke(Rect::from_center_size(*c, Vec2::splat(12.6 * k)), Corner::Capsule, 0.4 * k, accent)
        }
        let wide = [7., 8., 8., 9., 8., 8.][n] * k;
        p.fill(Rect::from_center_size(*c + vec2(0., 8.4 * k), vec2(wide, 1.3 * k)), Corner::Capsule, if n == 0 { accent } else { words.fade(0.85) })
    }
    let small = 3. * k;
    for (line, title) in ["Recently played", "Made for you"].into_iter().enumerate() {
        let from = 42. + 35. * line as f32;
        names.push((sub(a, l * x, from * y, 46. * x, 5. * y), tr(title), 4.4, words));
        let page = p.add_mask(Rect { min: dot(l, 0.), max: dot(r, 100.) }, 0., false, Feather { left: 4. * k * life, right: 8. * k, bottom: 12. * k * line as f32, ..Default::default() });
        p.with_mask(page, |p| {
            for n in 0..5 {
                let left = dot(l + n as f32 * 22.8 * k / x - 8. * life * (1. - line as f32), from + 6.6);
                cover(p, rect(left.x, left.y, 19.6 * k, 19.6 * k), small * 1.2, [2, 4, 1, 0, 5][(n + 3 * line) % 5], None);
                p.fill(rect(left.x, left.y + 21.6 * k, [13., 10., 14., 11., 12.][n] * k, 1.5 * k), Corner::Capsule, words.fade(0.9))
            }
        })
    }
    // The search and the listener stand below the page.
    let solid = t.solid.unwrap_or(Color::hex(0x1b1b1e));
    let field = Rect::from_center_size(dot(112., 94.), vec2(32. * k, 6.2 * k));
    p.fill(field, Corner::Capsule, solid);
    p.icon(vec2(field.left() + 4. * k, field.center().y), 2.8 * k, Icon::Search, muted);
    p.fill(rect(field.left() + 7.4 * k, field.center().y - 0.6 * k, 13. * k, 1.2 * k), Corner::Capsule, muted.fade(0.6));
    let me = Rect::from_center_size(dot(135., 94.), Vec2::splat(6. * k));
    p.gradient(me, Corner::Capsule, Color::hex(0x8f9bd6), Color::hex(0x5a5fa8), vec2(0., 1.));
    p.stroke(a, edge, 1., Color::white(0.1));
    drop(p);
    words_on(ui, names, k)
}
/// The window as a page of a magazine, with a line of icons on the right and the player as an island.
fn island(ui: &mut Ui, a: Rect, t: CustomTheme, song: f32, life: f32) {
    let (x, y) = (a.width() / GRID.x, a.height() / GRID.y);
    let k = x.min(y);
    let dot = |l: f32, top: f32| a.min + vec2(l * x, top * y);
    let at = |l: f32, top: f32, w: f32, h: f32| sub(a, l * x, top * y, w * x, h * y);
    let (words, muted) = (t.text.unwrap_or(WHITE), t.muted.unwrap_or(MUTED));
    let light = Color::hex(0xffb894);
    let edge = 8. * (k / 1.9).max(1.);
    let top = t.bg_top.unwrap_or(Color::BLACK);
    let ground = t.dye.map_or(top, |s| top.lerp(scenery::tone(Color::hex(0xe0764f)), s));
    let solid = if t.dye.is_some() { ground.lerp(Color::WHITE, 0.055) } else { t.solid.unwrap_or(Color::hex(0x1b1b1e)) };
    let small = 3. * k;
    let bar = at(24., 84., 104., 12.);
    let mut p = ui.painter();
    let inside = p.add_mask(a, edge, false, Default::default());
    p.gradient(a, edge, ground, if t.dye.is_some() { ground } else { t.bg_bottom.unwrap_or(ground) }, vec2(0., 1.));
    if t.dye.is_some() {
        flood(&mut p, a, inside, edge, vec2(bar.left() + 6. * k, bar.center().y), ground, life)
    }

    // ----- the page -----
    let mut names = vec![(at(6., 5.6, 80., 9.), tr("Good evening"), 8.4, words)];
    for (n, (from, w)) in [(108., 8.), (117.5, 11.), (130., 12.)].into_iter().enumerate() {
        let b = at(from, 8., w, 5.2);
        p.fill(b, Corner::Capsule, if n == 0 { words } else { Color::white(0.1) });
        p.fill(Rect::from_center_size(b.center(), vec2(b.width() - 4.6 * x, 1.2 * y)), Corner::Capsule, if n == 0 { ground } else { words.fade(0.85) })
    }
    let story = at(6., 18.5, 92., 33.);
    p.gradient(story, 6.4 * k, ground.lerp(Color::hex(0x8d3f6b), 0.42), ground.lerp(Color::WHITE, 0.07), vec2(1., 0.25));
    let z = 27. * k;
    cover(&mut p, rect(story.left() + 3. * k, story.center().y - z * 0.5, z, z), 4.4 * k, 1, None);
    let from = story.left() + 34. * k;
    p.fill(rect(from, story.top() + 5. * y, 13. * k, 1.3 * k), Corner::Capsule, words.fade(0.6));
    names.push((Rect { min: vec2(from, story.top() + 8.4 * y), max: vec2(story.right() - 2. * k, story.top() + 17. * y) }, NAMES[1], 8.4, words));
    let play = Rect::from_center_size(vec2(from + 3.6 * k, story.bottom() - 7. * y), Vec2::splat(7.2 * k));
    p.fill(play, Corner::Capsule, words);
    p.icon(play.center(), 3.8 * k, Icon::Play, ground);
    for n in 0..4 {
        let b = at(102., 18.5 + 8.4 * n as f32, 40., 7.8);
        cover(&mut p, rect(b.left(), b.center().y - 3. * k, 6. * k, 6. * k), 1.4 * k, [0, 2, 4, 5][n], None);
        names.push((Rect { min: vec2(b.left() + 8.4 * k, b.top()), max: b.max }, [NAMES[0], NAMES[2], NAMES[4], NAMES[5]][n], 3.5, if n == 0 { light } else { words }))
    }
    names.push((at(6., 55., 60., 6.), tr("Recently played"), 5., words));
    let page = p.add_mask(at(0., 0., 146., 100.), 0., false, Feather { right: 6. * k, bottom: 10. * k, ..Default::default() });
    p.with_mask(page, |p| {
        let up = life * k;
        let left = dot(6., 63.5);
        cover(p, rect(left.x, left.y - up, 46. * k, 46. * k), 5.4 * k, 3, None);
        for n in 0..4 {
            let b = rect(left.x + (50. + 24. * n as f32) * k, left.y - up, 20.6 * k, 20.6 * k);
            cover(p, b, small * 1.2, [2, 0, 5, 4][n], None);
            p.fill(rect(b.left(), b.bottom() + 1.8 * k, 12. * k, 1.5 * k), Corner::Capsule, words.fade(0.9))
        }
    });

    // ----- the line of icons -----
    let on = |n: f32| dot(152.5, 24. + 9.4 * n);
    // The drop stretches on its way to the next one.
    let go = look::smooth(life);
    let (front, back) = (on((go * 1.35).min(1.)), on(((go - 0.26) / 0.74).max(0.)));
    let drop_c = solid.lerp(Color::WHITE, 0.13);
    p.fill(Rect::from_center_size(back, Vec2::splat(lerp(7.4, 6., (front - back).length() / (9.4 * y)) * k)), Corner::Capsule, drop_c);
    p.line(back, front, 4.4 * k, drop_c);
    p.fill(Rect::from_center_size(front, Vec2::splat(7.4 * k)), Corner::Capsule, drop_c);
    for (n, i) in [Icon::Home, Icon::Books, Icon::Heart, Icon::Clock, Icon::Folder, Icon::Gear].into_iter().enumerate() {
        let near = (1. - (on(n as f32) - front).length() / (6. * k)).clamp(0., 1.);
        p.icon(on(n as f32), 3.5 * k, i, muted.lerp(words, near))
    }

    // ----- the player -----
    p.shadow(bar.translate(vec2(0., 1.4 * k)), 5. * k, 4. * k, Color::black(0.3));
    p.fill(bar, 5. * k, solid);
    cover(&mut p, rect(bar.left() + 2. * k, bar.center().y - 4. * k, 8. * k, 8. * k), 1.8 * k, 0, None);
    names.push((Rect { min: vec2(bar.left() + 12.4 * k, bar.top() + 2. * y), max: vec2(bar.left() + 32. * k, bar.top() + 6.6 * y) }, NAMES[0], 3.5, words));
    p.fill(rect(bar.left() + 12.4 * k, bar.top() + 8. * y, 9. * k, 1.2 * k), Corner::Capsule, muted.fade(0.7));
    buttons(&mut p, vec2(bar.center().x, bar.top() + 4.4 * y), k * 0.72, words, muted, ground);
    dance(&mut p, Rect::from_center_size(vec2(bar.center().x, bar.top() + 9.6 * y), vec2(32. * x, 2.6 * y)), 24, song, life, light);
    for (n, i) in [Icon::Lyrics, Icon::MusicQueue, Icon::Volume].into_iter().enumerate() {
        p.icon(vec2(bar.right() - (18. - 5.6 * n as f32) * k, bar.center().y), 3. * k, i, muted)
    }
    p.stroke(a, edge, 1., Color::white(0.1));
    drop(p);
    words_on(ui, names, k)
}
