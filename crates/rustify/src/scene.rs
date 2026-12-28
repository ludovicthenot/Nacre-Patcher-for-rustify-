//! Where everything stands in the full screen view, and the words next to the
//! cover.
use super::*;
use look::smooth;
use menus::Menu;
use std::rc::Rc;

/// Height of the line the cover and the title fold into while scrolling.
pub const DOCK: f32 = 84.;
const DOCKED: f32 = 60.;
/// Empty space between the listening view and the cards below it.
pub const BELOW: f32 = 10.;

/// The places for one size of the window.
pub struct Scene {
    /// Cover while listening, next to the lyrics, and folded away.
    hero: Rect,
    aside: Rect,
    dock: Rect,
    /// Words next to the cover, and under it when the lyrics are open.
    pub words: Rect,
    pub caption: Rect,
    pub title: Rect,
    pub verse: Rect,
    /// Where the next song waits. Nothing in small windows.
    pub next: Option<Rect>,
    pub wide: bool,
}

impl Scene {
    pub fn new(a: Rect) -> Self {
        let (w, h) = (a.width(), a.height());
        let wide = w >= 620. && w > h * 1.15;
        let column = w.min(1120.);
        let dock = sub(a, (w - column) * 0.5, 8., DOCKED, DOCKED);
        let title = rect(dock.right() + 18., dock.top(), (column - 260.).max(80.), DOCKED);
        if wide {
            let z = (h * 0.70).min(w * 0.38).max(120.);
            let gap = (w * 0.06).clamp(44., 104.);
            let wait = (z * 0.30).clamp(92., 168.);
            let edge = if w >= 960. { wait + 62. } else { 0. };
            let text = (w - edge - z - gap - 56.).min(560.);
            let x = (w - edge - z - gap - text) * 0.5;
            // Slightly above the middle: the eye wants more room below.
            let y = (h - z) * 0.44;
            let hero = sub(a, x, y, z, z);
            let small = (h * 0.50).min(w * 0.25).max(110.);
            let left = (w * 0.05).max(24.);
            let caption = 92.;
            let top = (h - small - 26. - caption) * 0.46;
            let aside = sub(a, left, top.max(0.), small, small);
            let from = left + small + (w * 0.055).max(36.);
            Self {
                hero,
                aside,
                dock,
                words: sub(a, x + z + gap, y, text, z),
                caption: rect(aside.left(), aside.bottom() + 26., small, caption),
                title,
                verse: sub(a, from, 0., w - from - 8., h),
                next: (edge > 0.).then(|| {
                    sub(a, w - wait - 26., y + (z - wait) * 0.5 - 22., wait, wait)
                }),
                wide,
            }
        } else {
            let words = 168.;
            let z = (w * 0.78).min(h - words - 40.).max(85.);
            let y = ((h - z - words - 32.) * 0.4).max(0.);
            let hero = sub(a, (w - z) * 0.5, y, z, z);
            let text = z.max((w - 24.).min(320.));
            Self {
                hero,
                aside: hero.scale_from_center(0.9, 0.9),
                dock,
                words: rect(a.center().x - text * 0.5, hero.bottom() + 32., text, words),
                caption: rect(a.left(), a.top(), 0., 0.),
                title,
                verse: a,
                next: None,
                wide,
            }
        }
    }
    /// Distance to scroll until the cover is folded away.
    pub fn travel(a: Rect) -> f32 {
        (a.height() + BELOW - DOCK).max(1.)
    }
    /// The cover, `lyrics` of the way to the lyrics and `folded` of the way
    /// into the top line. The folding is straight, as are the cards that push
    /// it, so the space between the two only ever shrinks evenly.
    pub fn cover(&self, lyrics: f32, folded: f32) -> Rect {
        self.hero.lerp(&self.aside, lyrics).lerp(&self.dock, folded)
    }
}

/// The way of the cover out of the player: up first, then across.
pub fn takeoff(from: Rect, to: Rect, t: f32) -> Rect {
    let up = 1. - (1. - t.clamp(0., 1.)).powf(1.7);
    let at = vec2(
        rust_glass::geometry::lerp(from.center().x, to.center().x, t),
        rust_glass::geometry::lerp(from.center().y, to.center().y, up),
    );
    Rect::from_center_size(at, from.size().lerp(to.size(), t))
}

/// How the words next to the cover appear right now.
#[derive(Clone, Copy)]
pub struct Entry {
    /// Seconds since the song came or the view opened.
    pub age: f32,
    /// Distance of the cover from its place, in covers. The words follow it,
    /// every line a little later than the one above.
    pub side: f32,
    pub alpha: f32,
}
impl Entry {
    fn line(&self, n: f32) -> (f32, Vec2) {
        let e = look::ease_out((self.age - 0.10 - 0.07 * n) / 0.55);
        let there = 1. - smooth(self.side.abs() * 3.4);
        let shift = vec2(self.side * (110. + 60. * n), 24. * (1. - e));
        (self.alpha * e * there, shift)
    }
}

/// Text that climbs into its lines letter by letter.
fn climb(ui: &mut Ui, at: Vec2, l: &Rc<rust_glass::text::TextLayout>, len: usize, size: f32, age: f32) {
    let total = 0.62;
    if ui.ctx.theme.reduce_motion || age >= total + 0.5 {
        return ui.painter().text(at, l, WHITE);
    }
    ui.ctx.request_repaint();
    let len = len.max(1) as f32;
    ui.painter().text_kinetic(at, l, [WHITE.fade(0.), WHITE], 1., at, |byte| {
        let e = look::ease_out((age - 0.4 * byte as f32 / len) / total);
        rust_glass::paint::Ink {
            fill: e,
            lift: -0.42 * (1. - e) * (size / 60.).min(1.),
            ..Default::default()
        }
    });
}

impl Desk {
    /// Title, artists and album. `big` for the listening view, otherwise the
    /// short form under the small cover.
    pub fn headline(&mut self, ui: &mut Ui, r: Rect, song: &Track, big: bool, e: Entry, live: bool) {
        if e.alpha < 0.004 || r.width() < 40. {
            return;
        }
        let page = ui.opacity;
        let sizes: &[f32] = if big { &[64., 54., 46., 39., 33., 28.] } else { &[21.] };
        let most = if big && r.height() > 230. { 3. } else { 2. };
        let album = song.album.as_ref().filter(|a| !a.name.is_empty());
        let can_like = song.narration.is_none() && !local_files::is_local_uri(&song.uri);
        let (artist, rest) = if big { (21., 15.) } else { (15., 13.) };
        let heart = if big && can_like { 66. } else { 0. };
        let below = if big { 14. } else { 4. };
        let under = below + artist * 1.5 + if album.is_some() { rest * 1.7 } else { 0. } + heart;
        let mut size = 0.;
        let mut title = song.title.clone();
        let mut layout = None;
        for s in sizes {
            size = *s;
            let style = TextStyle::new(size).weight(Weight::Bold).wrap(r.width());
            let l = ui.layout_text(&title, &style);
            let lines = (l.size.y / (size * 1.3)).round();
            // Two lines read best; the smallest size may use a third.
            let fits = lines <= if size <= 33. { most } else { 2. }
                && l.size.x <= r.width() + 1.
                && (!big || l.size.y + under <= r.height());
            layout = Some(l);
            if fits {
                break;
            }
        }
        let mut l = layout.unwrap();
        let mut room = most * size * 1.36;
        if big {
            room = room.min((r.height() - under).max(size * 1.36));
        }
        while l.size.y > room && title.chars().count() > 8 {
            title = ellipsize(&title, title.chars().count() * 4 / 5);
            let style = TextStyle::new(size).weight(Weight::Bold).wrap(r.width());
            l = ui.layout_text(&title, &style);
        }
        let all = l.size.y + under;
        let mut y = if big && r.height() > 200. {
            r.center().y - all * 0.5
        } else {
            r.top()
        };

        let (_, shift) = e.line(0.);
        ui.opacity = page * (e.alpha * (1. - smooth(e.side.abs() * 3.4)));
        let at = vec2(r.left() + shift.x, y);
        climb(ui, at, &l, title.len(), size, e.age - 0.06);
        y += l.size.y + below;

        let (alpha, shift) = e.line(1.);
        ui.opacity = page * alpha;
        let row = rect(r.left() + shift.x, y + shift.y, r.width(), artist * 1.5);
        let mut targets = Vec::new();
        let id = ui.make_id(("stage-artists", big));
        let hit_artist = artist_links(
            ui,
            id,
            row,
            &song.artists,
            &song.artist_names,
            artist,
            Weight::Medium,
            Color::white(0.82),
            &mut targets,
        );
        if live {
            for (rect, artist) in targets {
                self.v.right_targets.push((rect, Menu::artist(artist)));
            }
            if let Some(hit) = hit_artist {
                if hit.secondary {
                    self.popup(ui.ctx, Menu::artist(hit.artist))
                } else {
                    self.open(ui.ctx, &hit.artist.uri)
                }
            }
        }
        y += artist * 1.5;
        if let Some(album) = album {
            let (alpha, shift) = e.line(2.);
            ui.opacity = page * alpha;
            let row = rect(r.left() + shift.x, y + shift.y, r.width(), rest * 1.7);
            let wide = ui.layout_text(&album.name, &TextStyle::new(rest)).size.x;
            let spot = rect(row.left(), row.top(), wide.min(row.width()), row.height());
            let (response, h) = hit(ui, ("stage-album", big), spot, tr("Go to album"));
            text(ui, row, &album.name, rest, Weight::Regular, MUTED.lerp(WHITE, h));
            if live && response.clicked() && !album.uri.is_empty() {
                self.open(ui.ctx, &album.uri)
            }
            y += rest * 1.7;
        }
        if heart > 0. {
            let (alpha, shift) = e.line(3.);
            ui.opacity = page * alpha;
            // The drawing, not its button, lines up with the text.
            let b = rect(r.left() + shift.x - 10., y + shift.y + 20., 44., 44.);
            if icon(ui, "stage-fav", b, Icon::Heart, tr("Like"), self.saved(&song.uri)) && live {
                self.like(ui.ctx, song)
            }
        }
        if e.age < 1.2 {
            ui.ctx.request_repaint()
        }
        ui.opacity = page;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cover_keeps_its_distance() {
        for (w, h) in [(1270., 604.), (1640., 860.), (900., 520.), (788., 440.), (700., 640.), (430., 560.), (2400., 1200.)] {
            let a = rect(34., 102., w, h);
            let s = Scene::new(a);
            let hero = s.cover(0., 0.);
            assert!(a.contains(hero.min) && a.contains(hero.max), "{w}x{h}");
            // Words and cover never share space.
            if s.wide {
                assert!(s.words.left() - hero.right() >= 44.);
                assert!(a.bottom() - hero.bottom() >= h * 0.14);
                assert!(s.words.width() >= 300., "{w}x{h}");
                assert!(s.words.right() <= s.next.map_or(a.right(), |n| n.left() - 24.));
                assert!(s.next.is_none_or(|n| n.right() <= a.right() - 20.));
                assert!(s.verse.left() - s.cover(1., 0.).right() >= 36.);
            } else {
                assert!(s.words.top() - hero.bottom() >= 30.);
                assert!(s.words.bottom() <= a.bottom());
            }
            // The cards push the cover and never reach it.
            for i in 0..=20 {
                let p = i as f32 / 20.;
                let cards = a.top() + a.height() + BELOW - p * Scene::travel(a);
                assert!(cards - s.cover(0., p).bottom() >= 12., "{w}x{h} at {p}");
            }
        }
    }

    #[test]
    fn the_cover_leaves_and_reaches_its_places() {
        let (from, to) = (rect(31., 751., 64., 64.), rect(200., 150., 420., 420.));
        assert_eq!(takeoff(from, to, 0.), from);
        assert!((takeoff(from, to, 1.).center() - to.center()).length() < 0.01);
    }
}
