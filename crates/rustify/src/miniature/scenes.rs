//! The windows of the themes that stand in a scene of their own: an eclipse, a horizon, rain on a
//! pane, a cut and an eye of letters.
use super::*;
use rust_glass::paint::Knot;

/// The tone of the song in these pictures.
const SONG: Color = Color { r: 0.937, g: 0.42, b: 0.27, a: 1. };

/// Where things are in the picture: on the grid that all pictures share.
struct Sheet {
    a: Rect,
    x: f32,
    y: f32,
    k: f32,
    edge: f32,
    words: Color,
    muted: Color,
    accent: Color,
    ground: Color,
    solid: Color,
}
impl Sheet {
    fn new(a: Rect, t: &CustomTheme) -> Self {
        let (x, y) = (a.width() / GRID.x, a.height() / GRID.y);
        let k = x.min(y);
        Self {
            a, x, y, k,
            edge: 8. * (k / 1.9).max(1.),
            words: t.text.unwrap_or(WHITE),
            muted: t.muted.unwrap_or(MUTED),
            accent: t.accent.unwrap_or(ACCENT),
            ground: t.bg_top.unwrap_or(Color::BLACK),
            solid: t.solid.unwrap_or(Color::hex(0x1b1b1e)),
        }
    }
    fn dot(&self, l: f32, top: f32) -> Vec2 {
        self.a.min + vec2(l * self.x, top * self.y)
    }
    fn at(&self, l: f32, top: f32, w: f32, h: f32) -> Rect {
        sub(self.a, l * self.x, top * self.y, w * self.x, h * self.y)
    }
    /// A square around a place, so covers keep their shape in every window.
    fn square(&self, l: f32, top: f32, size: f32) -> Rect {
        Rect::from_center_size(self.dot(l, top), Vec2::splat(size * self.k))
    }
    /// A word that is too small to be read.
    fn bar(&self, p: &mut Pen, l: f32, top: f32, w: f32, c: Color) {
        p.fill(Rect::from_center_size(self.dot(l + w * 0.5, top), vec2(w * self.x, 1.3 * self.k)), Corner::Capsule, c)
    }
    fn chips(&self, p: &mut Pen, top: f32) {
        for (n, (from, w)) in [(122., 8.), (131.5, 11.), (144., 12.)].into_iter().enumerate() {
            let b = self.at(from, top, w, 5.2);
            p.fill(b, Corner::Capsule, if n == 0 { self.words } else { Color::white(0.1) });
            p.fill(Rect::from_center_size(b.center(), vec2(b.width() - 4.6 * self.x, 1.2 * self.y)), Corner::Capsule, if n == 0 { self.ground } else { self.words.fade(0.85) })
        }
    }
    fn search(&self, p: &mut Pen, l: f32, top: f32) {
        let b = self.at(l, top - 2.6, 20., 5.2);
        p.fill(b, Corner::Capsule, self.solid);
        p.icon(vec2(b.left() + 3.4 * self.k, b.center().y), 2.4 * self.k, Icon::Search, self.muted);
        p.fill(rect(b.left() + 6. * self.k, b.center().y - 0.5 * self.k, 8. * self.k, self.k), Corner::Capsule, self.muted.fade(0.6))
    }
    fn end(&self, p: &mut Pen) {
        p.stroke(self.a, self.edge, 1., Color::white(0.1))
    }
}

/// The dark disc before the sun, with clouds that it lights from behind.
pub(super) fn eclipse(ui: &mut Ui, a: Rect, t: CustomTheme, song: f32, life: f32) {
    let s = Sheet::new(a, &t);
    let k = s.k;
    let mut p = ui.painter();
    let inside = p.add_mask(a, s.edge, false, Default::default());
    p.gradient(a, s.edge, s.ground, SONG.lerp(Color::BLACK, 0.72), vec2(0., 1.));
    let sun = s.dot(80., 35.);
    let r = 12.4 * k;
    p.with_mask(inside, |p| {
        p.shadow(Rect::from_center_size(sun, Vec2::splat(4.4 * r)), Corner::Capsule, 14. * k, SONG.fade(lerp(0.30, 0.46, life)));
        // Banks of clouds, the near ones darker.
        for n in 0..16 {
            let v = |of: u32| scenery::noise(n, of);
            let deep = n as f32 / 15.;
            let mid = s.dot(170. * v(41) - 5. + 6. * life * (0.4 + deep) * if n % 2 == 0 { 1. } else { -1. }, lerp(58., 99., deep) + 5. * v(42));
            let size = vec2(lerp(26., 54., v(43)) * s.x, lerp(3., 8., v(44)) * s.y);
            let lit = SONG.lerp(Color::BLACK, lerp(0.15, 0.66, v(45)));
            p.shadow(Rect::from_center_size(mid, size), Corner::Capsule, 4.5 * k, lit.fade(0.62))
        }
    });
    // ----- the places on their arc -----
    let far = 42. * k;
    let hub = s.dot(80., 5.6) + vec2(0., far);
    let on = |n: f32| {
        let turn = -TAU * 0.25 + lerp(-0.46, 0.46, n / 6.);
        hub + vec2(turn.cos(), turn.sin()) * far
    };
    p.arc(hub, far - 2.6 * k, 0.25 * k, -TAU * 0.25 - 0.5, 1., Color::white(0.16), Color::white(0.16));
    for (n, i) in [Icon::Home, Icon::Books, Icon::Heart, Icon::Clock, Icon::Folder, Icon::Palette, Icon::Gear].into_iter().enumerate() {
        p.icon(on(n as f32), 2.7 * k, i, if n == 0 { s.words } else { s.muted })
    }

    // ----- the sun behind the cover -----
    p.shadow(Rect::from_center_size(sun, Vec2::splat(2.12 * r)), Corner::Capsule, 2.6 * k, SONG.lerp(s.accent, 0.35));
    for n in 0..26 {
        let turn = n as f32 / 26. * TAU + 0.10 * life;
        let tall = lerp(0.2, 1.7, scenery::noise(n, 47)) * lerp(0.8, 1.35, life) * k;
        let way = vec2(turn.cos(), turn.sin());
        let bend = vec2(-way.y, way.x) * 0.9 * k;
        p.path(&[
            Knot { at: sun + way * r, width: 1.1 * k, color: SONG.lerp(s.accent, 0.3) },
            Knot { at: sun + way * (r + tall * 0.7) + bend * 0.5, width: 0.6 * k, color: SONG },
            Knot { at: sun + way * (r + tall * 1.2) + bend, width: 0.1 * k, color: SONG.fade(0.) },
        ])
    }
    p.stroke(Rect::from_center_size(sun, Vec2::splat(2.04 * r)), Corner::Capsule, 0.5 * k, s.accent);
    p.fill(Rect::from_center_size(sun, Vec2::splat(2. * r)), Corner::Capsule, Color::hex(0x050404));
    cover(&mut p, Rect::from_center_size(sun, Vec2::splat(1.62 * r)), 0.81 * r, 0, None);
    // The song goes around it as a bead of light.
    let turn = song * TAU - TAU * 0.25;
    let bead = sun + vec2(turn.cos(), turn.sin()) * r * 1.01;
    p.shadow(Rect::from_center_size(bead, Vec2::splat(3. * k)), Corner::Capsule, 1.6 * k, s.accent);
    p.fill(Rect::from_center_size(bead, Vec2::splat(1.3 * k)), Corner::Capsule, Color::WHITE);

    // ----- the shortcuts at its sides -----
    for n in 0..4 {
        let (top, push) = (25. + 6.4 * n as f32, if n == 1 || n == 2 { 1.8 } else { 0. });
        cover(&mut p, s.square(57.5 - push, top, 4.8), 1.2 * k, [3, 0, 2, 4][n], None);
        let wide = [9., 15., 13., 10.][n];
        s.bar(&mut p, 53.4 - push - wide, top, wide, if n == 1 { s.accent } else { s.words.fade(0.9) });
        cover(&mut p, s.square(102.5 + push, top, 4.8), 1.2 * k, [1, 5, 3, 2][n], None);
        s.bar(&mut p, 106.6 + push, top, [11., 7., 11., 9.][n], s.words.fade(0.9))
    }
    s.chips(&mut p, 10.8);
    s.search(&mut p, 14.5, 6.4);

    // ----- the covers, largest in the middle -----
    p.with_mask(inside, |p| {
        for (n, (l, size)) in [(23.5, 13.), (40.5, 15.2), (59., 17.6), (80., 20.), (101., 17.6), (119.5, 15.2), (136.5, 13.)].into_iter().enumerate() {
            let up = life * (1. - (n as f32 - 3.).abs() / 3.) * 1.2;
            let b = s.square(l, 71. - up, size);
            cover(p, b, size * 0.17 * k, [5, 2, 4, 1, 0, 3, 2][n], None);
            p.fill(rect(b.left(), b.bottom() + 1.8 * k, size * 0.6 * k, 1.3 * k), Corner::Capsule, s.words.fade(0.9))
        }
    });
    // ----- the player lies in the clouds -----
    buttons(&mut p, s.dot(66., 94.), k * 0.86, s.words, s.muted, s.ground);
    dance(&mut p, s.at(86., 91.6, 38., 4.8), 26, song, life, s.accent);
    for (n, i) in [Icon::Lyrics, Icon::MusicQueue, Icon::Volume].into_iter().enumerate() {
        p.icon(s.dot(136. + 7. * n as f32, 94.), 2.9 * k, i, s.muted)
    }
    s.bar(&mut p, 4., 95.8, 9., s.muted.fade(0.7));
    s.end(&mut p);
    let names = vec![(s.at(4.6, 10.4, 40., 6.), tr("Good evening"), 5.2, s.words), (s.at(4., 90., 26., 4.), NAMES[0], 3.4, s.words)];
    drop(p);
    words_on(ui, names, k)
}

/// A low sun at the end of a neon road, billboards beside it, and the deck in the dashboard.
pub(super) fn horizon(ui: &mut Ui, a: Rect, t: CustomTheme, song: f32, life: f32) {
    let s = Sheet::new(a, &t);
    let k = s.k;
    let (pink, violet) = (Color::hex(0xf0397c), Color::hex(0x3a0d54));
    let mut p = ui.painter();
    let inside = p.add_mask(a, s.edge, false, Default::default());
    let sea = 50.;
    let (mid, line) = (s.dot(80., sea).x, s.dot(0., sea).y);
    p.with_mask(inside, |p| {
        p.fill(a, 0., s.ground);
        p.gradient(s.at(0., 8., 160., sea - 8.), 0., violet.fade(0.), violet, vec2(0., 1.));
        p.gradient(s.at(0., sea - 13., 160., 13.), 0., pink.fade(0.), pink.fade(0.55), vec2(0., 1.));
        p.gradient(s.at(0., sea, 160., 26.), 0., violet.lerp(s.ground, 0.2), s.ground, vec2(0., 1.))
    });
    // ----- the sun with its stripes, which go down -----
    let r = 18.5 * k;
    let sun = Rect::from_center_size(vec2(mid, line - 0.40 * r), Vec2::splat(2. * r));
    let sky = p.add_mask(s.at(0., 0., 160., sea), 0., false, Default::default());
    p.with_mask(sky, |p| {
        p.shadow(sun, Corner::Capsule, 9. * k, pink.fade(0.65));
        p.gradient(sun, Corner::Capsule, Color::hex(0xffd873), pink, vec2(0., 1.));
        let step = 2.9 * k;
        for n in 0..8 {
            let y = sun.top() + 0.62 * r + step * (n as f32 + life.fract());
            let tall = ((y - sun.top()) / (2. * r) - 0.28).max(0.) * 2.6 * k;
            let half = (r * r - (y - sun.center().y).powi(2)).max(0.).sqrt() + 0.4 * k;
            p.fill(rect(mid - half, y, 2. * half, tall), 0., Color::hex(0x7b1a5c))
        }
    });
    // ----- mountains and the road -----
    for (side, color) in [(-1., pink), (1., pink), (-1., Color::hex(0x5fd0ff)), (1., Color::hex(0x5fd0ff))] {
        let near = f32::from(color.b > 0.9);
        let knots: Vec<Knot> = [0., 2.4, 4.2, 3.4, 6.4, 5.2, 8.6].into_iter().enumerate().map(|(n, h)| {
            Knot { at: s.dot(80. + side * (22. + 9.6 * n as f32 + 5. * near), sea - h * (1. - 0.45 * near)), width: 0.35 * k, color: color.fade(0.75) }
        }).collect();
        p.with_mask(sky, |p| p.path(&knots))
    }
    let ground = p.add_mask(s.at(0., sea, 160., 100. - sea), 0., false, Default::default());
    p.with_mask(ground, |p| {
        for n in -9..=9 {
            let to = vec2(mid + n as f32 * 17. * s.x, a.bottom());
            p.path(&[Knot { at: vec2(mid + n as f32 * 1.1 * s.x, line), width: 0.2 * k, color: pink.fade(0.75) }, Knot { at: to, width: 0.4 * k, color: pink.fade(0.22) }])
        }
        for n in 0..9 {
            let y = 3.4 / (9. - n as f32 - life.fract() + 0.2) * 9.;
            p.fill(rect(a.left(), line + y * s.y, a.width(), 0.3 * k), 0., pink.fade(0.62 - 0.045 * n as f32))
        }
    });
    p.fill(rect(a.left(), line, a.width(), 0.45 * k), 0., Color::hex(0xffb27a));
    // ----- the top -----
    p.fill(s.at(4.6, 3.4, 9., 5.), Corner::Capsule, s.solid);
    p.fill(s.at(15., 3.4, 17., 5.), Corner::Capsule, s.solid);
    s.bar(&mut p, 18., 5.9, 8., s.words.fade(0.85));
    s.chips(&mut p, 10.);
    // ----- billboards, smaller towards the sun -----
    for (n, size) in [15., 12., 9.4, 7.4].into_iter().enumerate() {
        let far = [6., 23.4, 37.6, 49.][n];
        let low = [57.6, 54.8, 52.4, 50.6][n];
        for (side, art) in [(false, [3, 1, 0, 5][n]), (true, [2, 4, 1, 3][n])] {
            let x = if side { s.dot(160. - far, 0.).x - size * k * 0.9 } else { s.dot(far, 0.).x };
            let b = rect(x, s.dot(0., low).y - size * k, size * k * 0.9, size * k);
            cover(&mut p, b, size * 0.17 * k, art, None);
            let light = if side { Color::hex(0x7fdcff) } else { Color::hex(0xff86b8) };
            p.fill(rect(b.left() + 0.8 * k, b.bottom() + 0.9 * k, b.width() - 1.6 * k, 0.45 * k), Corner::Capsule, light)
        }
    }
    // ----- a section -----
    for n in 0..7 {
        let b = rect(s.dot(4.6 + 21.8 * n as f32, 0.).x, s.dot(0., 67.4 - life).y, 19. * k, 19. * k);
        cover(&mut p, b, 3.2 * k, [2, 1, 4, 0, 5, 3, 2][n], None)
    }
    p.gradient(s.at(0., 74., 160., 12.), 0., s.ground.fade(0.), s.ground, vec2(0., 1.));
    p.with_mask(inside, |p| p.fill(s.at(0., 86., 160., 14.), 0., s.ground));
    // ----- the deck -----
    let deck = s.at(18., 82.4, 124., 15.2);
    p.gradient(deck, 3. * k, Color::hex(0x2f1f4e), Color::hex(0x170e2b), vec2(0., 1.));
    p.stroke(deck, 3. * k, 0.25 * k, pink.fade(0.7));
    let tape = s.at(19.6, 84., 19.4, 12.);
    p.fill(tape, 1.6 * k, Color::hex(0x4b3773));
    let label = Rect { min: tape.min + Vec2::splat(k), max: tape.max - vec2(k, 2.2 * k) };
    p.gradient(label, 0.9 * k, Color::hex(0x39406e), SONG, vec2(0., 1.));
    p.fill(Rect::from_center_size(label.center(), vec2(11. * k, 4. * k)), Corner::Capsule, Color::hex(0x120a20));
    for x in [-3.2, 3.2] {
        let c = label.center() + vec2(x * k, 0.);
        p.fill(Rect::from_center_size(c, Vec2::splat(2.6 * k)), Corner::Capsule, Color::hex(0xe9e2f2));
        for n in 0..3 {
            let turn = life * 4. + n as f32 * std::f32::consts::PI / 3.;
            let way = vec2(turn.cos(), turn.sin()) * 0.95 * k;
            p.line(c - way, c + way, 0.4 * k, Color::hex(0x120a20))
        }
    }
    let glass = s.at(41., 84., 72., 7.6);
    p.fill(glass, 1.4 * k, Color::hex(0x0b0615));
    let (l, w) = (43., 68.);
    s.bar(&mut p, l, 90., w * song, s.accent);
    for n in 0..14 {
        let from = l + w * song + 2. + n as f32 * (w * (1. - song) - 2.) / 14.;
        p.fill(Rect::from_center_size(s.dot(from, 90.), vec2(0.9 * k, 0.5 * k)), Corner::Capsule, Color::white(0.3))
    }
    for n in 0..8 {
        let key = s.at(41. + 9.05 * n as f32, 92.6, 8.4, 3.4);
        p.fill(key, 0.9 * k, if n == 0 { pink.fade(0.45) } else { Color::white(0.10) });
        p.fill(Rect::from_center_size(key.center(), Vec2::splat(1.1 * k)), Corner::Capsule, if n == 0 { s.words } else { s.muted })
    }
    buttons(&mut p, s.dot(127.4, 87.4), k * 0.56, s.words, s.muted, s.ground);
    for (n, i) in [Icon::Lyrics, Icon::MusicQueue, Icon::Volume].into_iter().enumerate() {
        p.icon(s.dot(121. + 6.4 * n as f32, 94.), 2.4 * k, i, s.muted)
    }
    s.end(&mut p);
    let names = vec![
        (s.at(4.6, 9.4, 50., 6.4), tr("Good evening"), 5.4, s.words),
        (s.at(4.6, 60.6, 50., 5.), tr("Made for you"), 4., s.words),
        (s.at(43., 84.6, 26., 4.), NAMES[0], 3., s.words),
    ];
    drop(p);
    words_on(ui, names, k)
}

/// A street at night behind a wet window.
pub(super) fn pane(ui: &mut Ui, a: Rect, t: CustomTheme, song: f32, life: f32) {
    let s = Sheet::new(a, &t);
    let k = s.k;
    let mut p = ui.painter();
    let inside = p.add_mask(a, s.edge, false, Default::default());
    p.gradient(a, s.edge, s.ground, t.bg_bottom.unwrap_or(s.ground), vec2(0., 1.));
    let lamps = [(62., 16., 46., 20., SONG, 0.42), (132., 20., 40., 24., SONG, 0.62), (92., 28., 34., 14., Color::hex(0x9a4a78), 0.5), (12., 34., 34., 20., Color::hex(0x7a3f66), 0.5), (150., 60., 30., 26., SONG, 0.2)];
    p.with_mask(inside, |p| {
        for (l, top, w, h, c, much) in lamps {
            p.shadow(Rect::from_center_size(s.dot(l, top), vec2(w * s.x, h * s.y)), Corner::Capsule, 9. * k, c.fade(much))
        }
        // Every drop holds the street upside down: dark above, bright below.
        for n in 0..210 {
            let v = |of: u32| scenery::noise(n, of);
            let large = v(51).powi(4);
            let size = lerp(0.35, 1.7, large) * k;
            let slide = if large > 0.42 { 9. * life * v(52) } else { 0. };
            let (l, top) = (160. * v(53), 100. * v(54) + slide);
            let mid = s.dot(l, top);
            let lit = lamps.iter().map(|(x, y, ..)| 1. - (((l - x) / 46.).powi(2) + ((top - y) / 34.).powi(2)).sqrt().min(1.)).fold(0.12, f32::max);
            if slide > 0.5 {
                p.path(&[Knot { at: s.dot(l, top - slide * 1.5), width: size * 0.2, color: Color::white(0.) }, Knot { at: mid, width: size * 0.7, color: Color::white(0.10) }])
            }
            let tone = SONG.lerp(Color::hex(0xdfeaf5), 0.35 + 0.3 * v(55));
            p.gradient(Rect::from_center_size(mid, vec2(size, size * 1.16)), Corner::Capsule, Color::black(0.5), tone.fade(0.25 + 0.75 * lit), vec2(0., 1.))
        }
    });
    // ----- the places and the song on the left -----
    for (n, wide) in [7., 8., 12., 8., 10., 8., 9.].into_iter().enumerate() {
        s.bar(&mut p, 5., 6.2 + 4.6 * n as f32, wide, if n == 0 { s.words } else { s.muted.fade(0.8) })
    }
    let song_at = 15.7;
    cover(&mut p, s.square(song_at, 58., 24.), 4. * k, 0, None);
    s.bar(&mut p, 3.4, 78., 9., s.muted.fade(0.7));
    dance(&mut p, s.at(3.4, 80.6, 24.6, 3.6), 20, song, life, s.accent);
    buttons(&mut p, s.dot(song_at, 88.8), k * 0.66, s.words, s.muted, s.ground);
    for (n, i) in [Icon::Lyrics, Icon::MusicQueue, Icon::Connect, Icon::Volume].into_iter().enumerate() {
        p.icon(s.dot(5.6 + 6.8 * n as f32, 95.8), 2.5 * k, i, s.muted)
    }
    s.search(&mut p, 87., 6.4);
    s.chips(&mut p, 10.4);

    // ----- the panes of the window -----
    let tile = |p: &mut Pen, b: Rect, n: usize, wide: f32| {
        let corner = 2.2 * k;
        let hole = p.add_mask(b, corner, false, Default::default());
        let side = b.width().max(b.height());
        p.with_mask(hole, |p| {
            cover(p, Rect::from_center_size(b.center(), Vec2::splat(side)), 0., n, None);
            p.gradient(Rect { min: vec2(b.left(), b.center().y), max: b.max }, 0., Color::black(0.), Color::black(0.6), vec2(0., 1.))
        });
        p.stroke(b, corner, 0.25 * k, Color::white(0.12));
        p.fill(rect(b.left() + 1.8 * k, b.bottom() - 3. * k, wide * k, 1.3 * k), Corner::Capsule, s.words)
    };
    tile(&mut p, s.at(33.2, 29., 40.8, 31.), 1, 14.);
    for (n, (l, top, w, which)) in [(75., 29., 40.8, 3), (116.8, 29., 19.8, 0), (137.6, 29., 19.8, 5), (75., 45., 19.9, 2), (95.9, 45., 19.9, 4), (116.8, 45., 19.8, 1), (137.6, 45., 19.8, 3)].into_iter().enumerate() {
        tile(&mut p, s.at(l, top, w, 15.), which, [10., 9., 7., 11., 9., 8., 9.][n])
    }
    let page = p.add_mask(a, s.edge, false, Feather { bottom: 8. * k, ..Default::default() });
    p.with_mask(page, |p| {
        for (n, (l, w, which)) in [(33.2, 31.6, 2), (65.8, 19., 1), (85.8, 23.8, 4), (110.6, 19.2, 0), (130.8, 26.6, 5)].into_iter().enumerate() {
            tile(p, s.at(l, 70., w, 17.6), which, [9., 8., 9., 8., 9.][n]);
            tile(p, s.at(l, 91.4, w, 17.6), (which + 3) % 6, 8.)
        }
    });
    s.end(&mut p);
    let names = vec![
        (s.at(33.2, 9.6, 50., 6.4), tr("Good evening"), 5.4, s.words),
        (s.at(33.2, 62.6, 50., 5.), tr("Made for you"), 4., s.words),
        (s.at(3.4, 72.2, 25., 4.), NAMES[0], 3.4, s.words),
    ];
    drop(p);
    words_on(ui, names, k)
}

/// One cut through the window: the song on one side, the pages on the other.
pub(super) fn blade(ui: &mut Ui, a: Rect, t: CustomTheme, song: f32, life: f32) {
    let s = Sheet::new(a, &t);
    let k = s.k;
    let mut p = ui.painter();
    let inside = p.add_mask(a, s.edge, false, Default::default());
    let ground = s.ground.lerp(SONG, 0.05);
    p.fill(a, s.edge, ground);
    // Where the cut is at a height, further to the right while the pointer is there.
    let cut = |top: f32| 53.8 + 3. * look::smooth(life) - 0.118 * top;
    let (from, to) = (s.dot(cut(-20.), -20.), s.dot(cut(120.), 120.));
    let way = (to - from).normalized();
    let side = vec2(-way.y, way.x) * if way.y > 0. { -1. } else { 1. };
    p.with_mask(inside, |p| {
        let z = 58. * s.x.max(s.y);
        cover(p, rect(a.left(), a.top(), z, z), 0., 0, None);
        p.gradient(s.at(0., 34., 60., 34.), 0., ground.fade(0.), ground, vec2(0., 1.));
        p.fill(s.at(0., 67.8, 60., 33.), 0., ground);
        // The other side lies over it, up to the cut.
        let half = 70. * s.x;
        p.line(from + side * half, to + side * half, 2. * half, ground);
        p.shadow(Rect::from_center_size(s.dot(cut(30.), 30.), vec2(2. * k, 40. * s.y)), Corner::Capsule, 4. * k, SONG.fade(0.3));
        p.path(&[
            Knot { at: s.dot(cut(0.), 0.), width: 0.25 * k, color: SONG.fade(0.35) },
            Knot { at: s.dot(cut(30.), 30.), width: 0.7 * k, color: Color::hex(0xffe3d2) },
            Knot { at: s.dot(cut(66.), 66.), width: 0.35 * k, color: SONG.fade(0.6) },
            Knot { at: s.dot(cut(100.), 100.), width: 0.2 * k, color: SONG.fade(0.3) },
        ])
    });
    for (n, i) in [Icon::Home, Icon::Books, Icon::Heart, Icon::Clock, Icon::Folder, Icon::Palette, Icon::Gear].into_iter().enumerate() {
        let top = 32. + 5.4 * n as f32;
        p.icon(s.dot(cut(top) + 3.6, top), 2.7 * k, i, if n == 0 { s.words } else { s.muted })
    }
    // ----- the song -----
    s.bar(&mut p, 4., 77.4, 9., s.muted.fade(0.7));
    dance(&mut p, s.at(4., 79.6, 33., 3.8), 24, song, life, s.accent);
    buttons(&mut p, s.dot(20.4, 87.8), k * 0.8, s.words, s.muted, ground);
    for (n, i) in [Icon::Lyrics, Icon::MusicQueue, Icon::Connect, Icon::Volume].into_iter().enumerate() {
        p.icon(s.dot(8.4 + 8. * n as f32, 95.6), 2.6 * k, i, s.muted)
    }
    // ----- the page follows the cut -----
    s.chips(&mut p, 10.8);
    s.search(&mut p, 62.4, 6.4);
    let mut names = vec![(s.at(62.4, 10., 50., 7.), tr("Good evening"), 6., s.words), (s.at(4., 71.6, 34., 4.4), NAMES[0], 3.6, s.words)];
    for (n, name) in ["Liked Songs", NAMES[1], NAMES[0], NAMES[2], NAMES[4]].into_iter().enumerate() {
        let top = 20.4 + 6.4 * n as f32;
        names.push((s.at(cut(top) + 10., top - 2.8, 46., 5.6), tr(name), 4.6, if n == 0 { s.words } else { s.muted }))
    }
    let big = s.square(140., 34., 30.);
    cover(&mut p, big, 5. * k, 4, None);
    names.push((s.at(cut(58.) + 9., 56.4, 50., 5.), tr("Made for you"), 4., s.words));
    let page = p.add_mask(a, s.edge, false, Feather { right: 4. * k, ..Default::default() });
    p.with_mask(page, |p| {
        for n in 0..5 {
            let b = s.square(63. + 21.6 * n as f32, 72. + 1.1 * n as f32 - life, 17.4);
            cover(p, b, 3. * k, [2, 1, 4, 3, 5][n], None);
            p.fill(rect(b.left(), b.bottom() + 1.8 * k, 9. * k, 1.3 * k), Corner::Capsule, s.words.fade(0.9))
        }
    });
    s.end(&mut p);
    drop(p);
    words_on(ui, names, k)
}

/// An eye of letters behind the page. It follows the pointer onto the picture.
pub(super) fn letters(ui: &mut Ui, a: Rect, t: CustomTheme, song: f32, life: f32) {
    let s = Sheet::new(a, &t);
    let k = s.k;
    ui.painter().gradient(a, s.edge, s.ground, t.bg_bottom.unwrap_or(s.ground), vec2(0., 1.));
    // The same rows at every size, so growing lays nothing out again.
    let rows = crate::eyes::sketch((look::smooth(life) * 5.).round() as usize);
    let style = TextStyle::new(40.).weight(Weight::Bold).mono();
    let high = 2.62 * k;
    let bone = Color::hex(0xb9b3b4);
    for (n, row) in rows.iter().enumerate() {
        for (text, c) in row.iter().zip([bone.fade(0.85), SONG, Color::hex(0xfaf3ee)]) {
            if text.is_empty() {
                continue;
            }
            let l = ui.layout_text(text, &style);
            // A cell of these letters is a little more than half as wide as it is tall.
            let scale = high * 0.94 / 40.;
            let q = vec2(s.dot(80., 0.).x - 0.5 * crate::eyes::SKETCH as f32 * high * 0.55, s.dot(0., 10.6).y + n as f32 * high);
            ui.painter().text_scaled(q, &l, c, scale, q)
        }
    }
    let mut p = ui.painter();
    // ----- the player at the bottom -----
    cover(&mut p, s.square(6.4, 93.6, 5.8), 1.1 * k, 0, None);
    s.bar(&mut p, 10.8, 95., 8., s.muted.fade(0.7));
    buttons(&mut p, s.dot(80., 92.4), k * 0.62, s.words, s.muted, s.ground);
    let (l, w) = (62., 36.);
    s.bar(&mut p, l, 96.8, w * song, s.words);
    for n in 0..12 {
        let from = l + w * song + 2. + n as f32 * (w * (1. - song) - 2.) / 12.;
        p.fill(Rect::from_center_size(s.dot(from, 96.8), vec2(0.9 * k, 0.5 * k)), Corner::Capsule, Color::white(0.3))
    }
    for (n, i) in [Icon::Lyrics, Icon::MusicQueue, Icon::Connect, Icon::Volume].into_iter().enumerate() {
        p.icon(s.dot(130. + 6.6 * n as f32, 93.8), 2.6 * k, i, s.muted)
    }
    for n in 0..76 {
        p.fill(Rect::from_center_size(s.dot(5. + 2. * n as f32, 87.6), vec2(0.35 * k, 0.8 * k)), Corner::Capsule, SONG.fade(0.55))
    }
    // ----- the kinds of eyes, the page and the places -----
    for n in 0..5 {
        s.bar(&mut p, 147.6, 27.6 + 3.4 * n as f32, [6., 4.6, 7.4, 7., 5.][n], if n == 0 { s.words } else { s.muted.fade(0.6) })
    }
    for n in 0..8 {
        let b = s.at(4.6 + 38. * (n % 4) as f32, 49. + 6.8 * (n / 4) as f32, 36.8, 6.);
        p.fill(b, 1.4 * k, Color::white(0.055));
        cover(&mut p, rect(b.left() + 0.6 * k, b.center().y - 2.4 * k, 4.8 * k, 4.8 * k), 0.8 * k, [3, 1, 0, 5, 2, 4, 1, 3][n], None);
        p.fill(rect(b.left() + 7. * k, b.center().y - 0.65 * k, [10., 9., 15., 8., 12., 10., 9., 11.][n] * k, 1.3 * k), Corner::Capsule, s.words.fade(0.9))
    }
    for n in 0..7 {
        let b = rect(s.dot(4.6 + 19. * n as f32, 0.).x, s.dot(0., 68.2 - life).y, 17. * k, 17. * k);
        cover(&mut p, b, 2.9 * k, [2, 1, 4, 3, 5, 0, 2][n], None)
    }
    let mut from = 6.;
    for (n, wide) in [5., 7., 10., 7., 9., 7., 7.].into_iter().enumerate() {
        s.bar(&mut p, from, 5.4, wide, if n == 0 { s.words } else { s.muted.fade(0.7) });
        if n == 0 {
            for (x, d) in [(from - 1.4, 0.8 * k), (from + wide + 1.4, -0.8 * k)] {
                let c = s.dot(x, 5.4);
                p.path(&[vec2(d, -1.5 * k), vec2(0., -1.5 * k), vec2(0., 1.5 * k), vec2(d, 1.5 * k)].map(|to| Knot { at: c + to, width: 0.4 * k, color: SONG }))
            }
        }
        from += wide + 4.
    }
    s.search(&mut p, 127., 5.4);
    s.end(&mut p);
    drop(p);
    words_on(ui, vec![(s.at(4.6, 11.4, 34., 6.4), tr("Good evening"), 4.6, s.words), (s.at(4.6, 62.6, 50., 5.), tr("Made for you"), 3.6, s.words), (s.at(10.8, 90.6, 22., 3.6), NAMES[0], 3., s.words)], k)
}

/// A quiet dark page beside a list of places, and the player as a capsule that floats over the covers.
pub(super) fn apple(ui: &mut Ui, a: Rect, t: CustomTheme, song: f32, life: f32) {
    let s = Sheet::new(a, &t);
    let (x, y, k) = (s.x, s.y, s.k);
    let page = t.bg_top.unwrap_or(apple::PAGE);
    let mut p = ui.painter();
    p.fill(a, s.edge, page);

    // ----- the places -----
    let side = s.at(1.4, 2.2, 28., 95.6);
    let round = s.edge * 0.8;
    p.fill(side, round, page.lerp(Color::WHITE, 0.055));
    p.stroke(side, round, (0.25 * k).max(0.7), Color::white(0.09));
    let field = s.at(4., 11., 22.8, 5.4);
    p.fill(field, Corner::Capsule, Color::white(0.09));
    p.icon(vec2(field.left() + 3. * k, field.center().y), 2.6 * k, Icon::Search, s.muted);
    p.fill(rect(field.left() + 5.6 * k, field.center().y - 0.5 * k, 8. * k, k), Corner::Capsule, s.muted.fade(0.6));
    let places = [Icon::Home, Icon::Sparkles, Icon::Broadcast, Icon::Clock, Icon::User, Icon::Disc, Icon::Music];
    for (n, i) in places.into_iter().enumerate() {
        // The songs of the library stand below their own small title.
        let top = 21.6 + 6.2 * n as f32 + if n > 2 { 6. } else { 0. };
        if n == 0 {
            p.fill(s.at(3.2, top - 2.8, 24.4, 5.6), 1.5 * k, Color::white(0.11))
        }
        p.icon(s.dot(6.2, top), 3. * k, i, s.accent);
        s.bar(&mut p, 9.4, top, [7., 5., 8., 12., 8., 9., 7.][n], s.words.fade(0.88))
    }
    s.bar(&mut p, 5., 39.6, 8., s.muted.fade(0.6));

    // ----- the page -----
    let l = 35.;
    let mut names = vec![(s.at(l, 6., 60., 8.), tr("Home"), 7., s.words), (s.at(l, 16.4, 60., 5.), tr("Made for you"), 4., s.words)];
    let inside = p.add_mask(a, s.edge, false, Feather { right: 6. * k, ..Default::default() });
    let slide = 7. * life;
    p.with_mask(inside, |p| {
        let from = p.add_mask(Rect { min: s.dot(l - 3., 0.), max: a.max }, 0., false, Feather { left: 3. * k * life, ..Default::default() });
        p.with_mask(from, |p| {
            // Tall cards: the cover runs out into a tone of its own, with the words on it.
            let (wide, tall) = (31. * k, 39. * k);
            for n in 0..4 {
                let b = rect(s.dot(l - slide, 0.).x + n as f32 * (wide + 3.2 * k), s.dot(0., 22.6).y, wide, tall);
                let tone = Color::hex([0x21395c, 0x3a1457, 0x123c49, 0x5e2b21][n]);
                p.fill(b, 2.4 * k, tone);
                cover(p, sub(b, 0., 0., wide, wide), 2.4 * k, [0, 2, 1, 4][n], None);
                p.gradient(sub(b, 0., wide * 0.72, wide, wide * 0.3), 0., tone.fade(0.), tone, vec2(0., 1.));
                p.fill(sub(b, 0., wide, wide, tall - wide - 2.4 * k), 0., tone);
                for (line, (w, c)) in [(17., 0.92), (12., 0.5)].into_iter().enumerate() {
                    p.fill(sub(b, 3. * k, wide + (0.6 + 3. * line as f32) * k, w * k, 1.3 * k), Corner::Capsule, Color::white(c))
                }
            }
            let size = 19. * k;
            let top = s.dot(0., 22.6).y + tall + 9.6 * k;
            for n in 0..6 {
                let b = rect(s.dot(l - 0.6 * slide, 0.).x + n as f32 * (size + 2.8 * k), top, size, size);
                cover(p, b, 1.5 * k, [5, 3, 0, 1, 4, 2][n], None);
                p.fill(rect(b.left(), b.bottom() + 1.8 * k, [12., 10., 13., 9., 12., 11.][n] * k, 1.2 * k), Corner::Capsule, s.words.fade(0.85))
            }
        })
    });
    let second = s.dot(l, 22.6).y + 41.4 * k;
    names.push((Rect { min: vec2(s.dot(l, 0.).x, second), max: vec2(a.right(), second + 6. * k) }, tr("Recently played"), 4., s.words));

    // ----- the player -----
    let bar = Rect::from_center_size(vec2(s.dot(94., 0.).x, a.bottom() - 7.6 * k), vec2((104. * k).min(116. * x), 8.6 * k));
    p.shadow(bar.translate(vec2(0., 1.2 * k)), Corner::Capsule, 5. * k, Color::black(0.45));
    p.fill(bar, Corner::Capsule, page.lerp(Color::WHITE, 0.13));
    p.stroke(bar, Corner::Capsule, (0.25 * k).max(0.7), Color::white(0.16));
    let mid = bar.center().y;
    for (dx, i, size) in [(5.4, Icon::Shuffle, 2.5), (10.6, Icon::Backward, 3.2), (16., Icon::Pause, 4.), (21.4, Icon::Forward, 3.2), (26.6, Icon::Repeat, 2.5)] {
        p.icon(vec2(bar.left() + dx * k, mid), size * k, i, if size > 3. { s.words } else { s.muted })
    }
    let art = rect(bar.left() + 31.4 * k, mid - 3. * k, 6. * k, 6. * k);
    cover(&mut p, art, k, 0, None);
    let end = bar.right() - 21. * k;
    names.push((Rect { min: vec2(art.right() + 1.8 * k, mid - 3.2 * k), max: vec2(end, mid) }, NAMES[0], 2.6, s.words));
    p.fill(rect(art.right() + 1.8 * k, mid + 0.4 * k, 10. * k, k), Corner::Capsule, s.muted.fade(0.65));
    let way = Rect { min: vec2(art.right() + 1.8 * k, mid + 2.5 * k), max: vec2(end, mid + 3.2 * k) };
    p.fill(way, Corner::Capsule, Color::white(0.2));
    p.fill(Rect { max: vec2(way.left() + way.width() * song, way.max.y), ..way }, Corner::Capsule, s.words.lerp(s.accent, life));
    for (n, i) in [Icon::Lyrics, Icon::MusicQueue, Icon::Volume].into_iter().enumerate() {
        p.icon(vec2(bar.right() - (15.8 - 5.4 * n as f32) * k, mid), 2.8 * k, i, s.muted)
    }
    s.end(&mut p);
    drop(p);
    // The pages under the list are never wider than the picture.
    names.iter_mut().for_each(|n| n.0.max.x = n.0.max.x.min(a.right() - 2. * y));
    words_on(ui, names, k)
}
