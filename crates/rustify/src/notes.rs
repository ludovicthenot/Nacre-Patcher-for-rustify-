//! A few words on a song, in the playlist it is in: why it is there, who showed it, what it was the
//! song of. They are written on a small sheet of paper that folds up next to the title, and stay on
//! this computer.
use crate::*;
use look::{ease_out, smooth};
use pages::is_liked;
use rust_glass::Painter;
use meter::{MINT, PEARL, ROSE, SKY};
use rust_glass::geometry::lerp;
use rust_glass::theme::Surface;
use rust_glass::widgets::text_edit::TextEdit;
use std::collections::BTreeMap;

/// By playlist, and in it by song.
pub type Notes = BTreeMap<String, BTreeMap<String, String>>;
/// Letters on one sheet.
const MOST: usize = 240;
const SHEET: Vec2 = vec2(318., 232.);
const INK: Color = Color::hex(0x2a2433);
/// Of the mark next to a title, and how much of the line it takes.
const MARK: f32 = 13.;
pub const MARK_W: f32 = 22.;

/// How a sheet goes away.
#[derive(Clone, Copy, PartialEq)]
enum Leaves {
    /// It folds up and lands next to the title.
    Kept,
    /// Nothing was written, or nothing changed.
    Closed,
    /// It falls.
    Thrown,
}
/// The sheet that is written on.
pub struct Paper {
    list: String,
    song: Box<Track>,
    text: String,
    /// There was a note before.
    old: Option<String>,
    from: Vec2,
    color: Color,
    opened: f64,
    focused: bool,
    leaves: Option<(Leaves, f64)>,
    /// The mark next to the title, where the line of the song is in view.
    home: Option<Rect>,
}

/// One name for the songs one likes, which have two addresses.
fn key(list: &str) -> &str {
    if is_liked(list) { LIKED } else { list }
}
/// Paper with a little of the color of the cover, at the top and at the bottom.
fn tones(color: Color) -> (Color, Color) {
    let (h, s, _) = color.to_hsv();
    (Color::hex(0xfdfbff), Color::from_hsv(h, s.min(0.55) * 0.22, 0.95))
}
/// A sheet whose upper right corner is folded in by `ear` points.
fn sheet(p: &mut Painter, a: Rect, round: f32, ear: f32, (top, end): (Color, Color)) {
    let ear = ear.min(a.width() * 0.5).min(a.height() * 0.5);
    let corner = Rect { min: vec2(a.right() - ear, a.top()), max: vec2(a.right(), a.top() + ear) };
    // All but the corner, then the half of the corner that is still there.
    let rest = p.add_mask(corner, 0., true, Default::default());
    p.with_mask(rest, |p| p.gradient(a, round, top, end, vec2(0.2, 1.)));
    let inner = vec2(corner.left(), corner.bottom());
    let half = Rect::from_center_size(inner, Vec2::splat(ear * std::f32::consts::SQRT_2));
    let turn = std::f32::consts::FRAC_PI_4;
    let here = p.add_mask(corner, 0., false, Default::default());
    p.with_mask(here, |p| p.turned(turn, |p| p.fill(half, 0., top)));
    // The back of the paper is darker, and its tip as round as the sheet.
    let flap = p.add_mask(Rect { min: corner.min, max: corner.max + vec2(ear, 0.) }, (round * 0.5).min(ear * 0.45), false, Default::default());
    p.with_mask(flap, |p| {
        let only = p.add_mask(corner, 0., false, Default::default());
        p.with_mask(only, |p| p.turned(turn, |p| p.gradient(half, 0., end.lerp(ROSE, 0.22).lerp(INK, 0.10), end.lerp(SKY, 0.30).lerp(INK, 0.16), vec2(1., 0.))))
    })
}

impl Desk {
    /// What is written on this song, in this playlist.
    pub fn note(&self, list: &str, song: &str) -> Option<&str> {
        // Most have none at all.
        if self.extra.notes.is_empty() {
            return None;
        }
        self.extra.notes.get(key(list))?.get(song).map(String::as_str)
    }
    /// Writes on it, or takes the note away when nothing is left of it.
    pub fn set_note(&mut self, list: &str, song: &str, text: &str) {
        let text = text.trim();
        let all = &mut self.extra.notes;
        if text.is_empty() {
            if let Some(of) = all.get_mut(key(list)) {
                of.remove(song);
                if of.is_empty() {
                    all.remove(key(list));
                }
            }
        } else {
            all.entry(key(list).into()).or_default().insert(song.into(), text.into());
        }
        self.save()
    }
    /// The playlist on screen, if this song is in it.
    pub fn note_list(&self, song: &str) -> Option<String> {
        match &**self.pages.get(&self.route)? {
            Page::List(l) if l.tracks.iter().any(|t| t.uri == song) => Some(l.uri.clone()),
            _ => None,
        }
    }
    /// Takes a sheet out of what was pressed.
    pub fn write_note(&mut self, ctx: &mut Context, list: String, song: Box<Track>, from: Vec2) {
        let old = self.note(&list, &song.uri).map(String::from);
        let color = song.color.or_else(|| self.art.color(&song.art)).unwrap_or(0xb9a7d8);
        ctx.request_repaint();
        self.v.paper = Some(Paper {
            text: old.clone().unwrap_or_default(),
            color: Color::hex(color),
            opened: ctx.time,
            focused: false,
            leaves: None,
            home: None,
            list,
            song,
            old,
            from,
        })
    }
    /// The folded sheet behind the title of a song that has a note. It unfolds under the pointer.
    pub fn note_mark(&mut self, ui: &mut Ui, id: Id, x: f32, mid: f32, list: &str, t: &Track) {
        let Some(words) = self.note(list, &t.uri).map(String::from) else { return };
        let a = Rect::from_center_size(vec2(x + MARK_W * 0.5, mid), Vec2::splat(MARK));
        let (r, h) = hit(ui, id, a.expand(4.), &tf("Note: {text}", &[("text", &words)]));
        // The sheet that is written on right now lands here.
        let mut there = 1.;
        if let Some(s) = self.v.paper.as_mut().filter(|s| s.song.uri == t.uri && key(&s.list) == key(list)) {
            s.home = Some(a);
            there = match s.leaves {
                Some((Leaves::Kept, at)) => ((stage::phase(ui.ctx.time, at, 0.42) - 0.86) / 0.14).clamp(0., 1.),
                Some(_) => 1.,
                None => 0.25,
            }
        }
        let grown = a.scale_from_center(1. + 0.14 * h, 1. + 0.14 * h);
        let color = t.color.or_else(|| self.art.color(&t.art)).unwrap_or(0xb9a7d8);
        on_color(ui, |ui| {
            let was = ui.opacity;
            ui.opacity *= there * (0.86 + 0.14 * h);
            let mut p = ui.painter();
            sheet(&mut p, grown, 3.2, lerp(5., 3., h), tones(Color::hex(color)));
            for (n, w) in [(0, 0.42), (1, 0.62), (2, 0.5)] {
                let y = grown.top() + grown.height() * (0.36 + 0.2 * n as f32);
                let from = grown.left() + grown.width() * 0.2;
                p.line(vec2(from, y), vec2(from + grown.width() * w, y), 1., INK.fade(0.55))
            }
            drop(p);
            ui.opacity = was
        });
        if r.clicked() {
            self.write_note(ui.ctx, list.into(), Box::new(t.clone()), a.center())
        } else if self.v.paper.is_none() && self.v.menu.is_none() {
            self.unfolded(ui.ctx, r.id, a, r.hovered, &words, tones(Color::hex(color)))
        }
    }
    /// The words of a note above its mark. It opens downwards along its crease, or at once with
    /// reduced motion.
    fn unfolded(&mut self, ctx: &mut Context, id: Id, from: Rect, open: bool, words: &str, tone: (Color, Color)) {
        let t = ctx.animate_bool(id.with("unfolds"), open, Tuning::new(if open { 0.34 } else { 0.2 }, 1.)).clamp(0., 1.);
        if t < 0.01 {
            return;
        }
        let style = TextStyle::new(13.5).weight(Weight::Medium).wrap(236.);
        let l = ctx.text.layout(words, &style);
        let size = vec2((l.size.x + 32.).max(74.), l.size.y + 26.);
        let screen = ctx.screen.shrink(8.);
        let up = from.top() - size.y - 10. > screen.top();
        let y = if up { from.top() - size.y - 8. } else { from.bottom() + 8. };
        let full = Rect::from_min_size(vec2(from.center().x - 22., y), size).clamp_inside(screen);
        let still = ctx.theme.reduce_motion;
        let grow = if still { 1. } else { smooth(t) };
        // It grows out of the mark, and stays with it on that side.
        let (w, h) = (lerp(30., size.x, ease_out(grow)), lerp(16., size.y, grow));
        let left = lerp(from.left() - 4., full.left(), grow);
        let a = Rect::from_min_size(vec2(left, if up { full.bottom() - h } else { full.top() }), vec2(w, h));
        let layer = ctx.layer(Id::new("note"), Order::Tooltip);
        let was = ctx.set_negative(false);
        let mut p = ctx.painter(layer, Rect::EVERYTHING);
        p.opacity = smooth((t * 2.5).min(1.));
        p.shadow(a.translate(vec2(0., 5.)), 13., 16., Color::black(0.42));
        sheet(&mut p, a, 13., lerp(8., 15., grow), tone);
        let inside = p.add_mask(a.shrink(4.), 8., false, Default::default());
        p.with_mask(inside, |p| p.text(vec2(a.left() + 16., full.top() + 13. + if up { 0. } else { a.top() - full.top() }), &l, INK.fade(((t - 0.45) / 0.55).clamp(0., 1.))));
        drop(p);
        ctx.set_negative(was);
    }
    /// The sheet that is written on. All that was written is kept when it is left.
    pub fn paper_view(&mut self, ctx: &mut Context) {
        let Some(mut s) = self.v.paper.take() else { return };
        let now = ctx.time;
        let still = self.extra.reduce || ctx.theme.reduce_motion;
        let open = if still { 1. } else { stage::phase(now, s.opened, 0.42) };
        let gone = s.leaves.map_or(0., |(how, at)| stage::phase(now, at, if still { 0.12 } else if how == Leaves::Kept { 0.42 } else { 0.26 }));
        if gone >= 1. {
            return ctx.request_repaint();
        }
        if open < 1. || s.leaves.is_some() {
            ctx.request_repaint()
        }
        let writes = s.leaves.is_none();
        let screen = ctx.screen;
        // The page stays as it is, only a little darker. Its songs are what the note is about.
        let shade = ctx.layer(Id::new("paper-shade"), Order::Modal);
        if writes {
            ctx.interact(Id::new("paper-block"), screen, screen, shade, Sense::Click);
        }
        ctx.painter(shade, screen).fill(screen, 0., Color::black(0.34 * open * (1. - gone)));
        let size = vec2(SHEET.x.min(screen.width() - 32.), SHEET.y.min(screen.height() - 32.));
        let rest = Rect::from_min_size(s.from + vec2(18., -64.), size).clamp_inside(screen.shrink(16.));

        // On its way the sheet is small, folded at the middle, and leans a little.
        let mut a = rest;
        let (mut lean, mut alpha, mut ear) = (0., 1., 26.);
        if !still {
            let k = ease_out(open);
            let mid = s.from + (rest.center() - s.from) * k;
            let unfold = smooth(((open - 0.18) / 0.82).clamp(0., 1.));
            a = Rect::from_center_size(mid, vec2(size.x * lerp(0.16, 1., k), size.y * lerp(0.08, 1., unfold)));
            // Its corner folds last, when it lies straight.
            let straight = (open / 0.5).min(1.);
            (lean, alpha) = (0.10 * (1. - smooth(straight)), smooth((open * 4.).min(1.)));
            ear = 26. * smooth(((open - 0.5) / 0.5).clamp(0., 1.));
            match s.leaves {
                Some((Leaves::Kept, _)) => {
                    let to = s.home.unwrap_or(Rect::from_center_size(s.from, Vec2::splat(MARK)));
                    // First it folds, then it flies in a bow.
                    let (fold, fly) = (smooth((gone * 2.2).min(1.)), smooth(((gone - 0.12) / 0.88).max(0.)));
                    let bow = vec2(0., -34. * (fly * std::f32::consts::PI).sin());
                    let from = vec2(size.x, lerp(size.y, size.y * 0.5, fold));
                    a = Rect::from_center_size(rest.center() + (to.center() - rest.center()) * fly + bow, from + (to.size() - from) * fly);
                    lean = if gone > 0.12 { -0.16 * (fly * std::f32::consts::PI).sin() } else { 0. };
                    ear = 26. * (1. - (gone / 0.12).min(1.))
                }
                Some((Leaves::Thrown, _)) => {
                    let g = ((gone - 0.17) / 0.83).max(0.).powi(2);
                    a = rest.scale_from_center(1. - 0.5 * g, 1. - 0.5 * g).translate(vec2(-24. * gone, 190. * g));
                    (lean, alpha, ear) = (-0.5 * g, 1. - smooth(gone), 26. * (1. - (gone * 6.).min(1.)))
                }
                Some((Leaves::Closed, _)) => {
                    let k = 1. - 0.08 * smooth(gone);
                    a = rest.scale_from_center(k, k);
                    alpha = 1. - smooth(gone)
                }
                None => {}
            }
        } else {
            alpha = 1. - gone
        }
        // What stands on the paper comes when it lies there, and leaves first.
        let words = if still { 1. } else { smooth(((open - 0.55) / 0.45).clamp(0., 1.)) } * (1. - smooth((gone * 5.).min(1.)));
        let was = ctx.set_negative(false);
        let layer = ctx.layer(Id::new("paper"), Order::Popup);
        let tone = tones(s.color);
        {
            let mut p = ctx.painter(layer, Rect::EVERYTHING);
            p.opacity = alpha;
            let round = 20f32.min(a.height() * 0.28);
            p.turned(lean, |p| {
                p.shadow(a.translate(vec2(0., 12. * a.width() / size.x)), round, 34. * a.width() / size.x, Color::black(0.5));
            });
            if lean == 0. {
                for (hue, d) in [(ROSE, vec2(-1., -0.4)), (SKY, vec2(1., 0.6)), (MINT, vec2(0.3, 1.))] {
                    p.shadow(a.translate(d * 2.), round, 5., hue.fade(0.30))
                }
                sheet(&mut p, a, round, ear, tone)
            } else {
                // A mask does not turn, so a leaning sheet has no fold.
                p.turned(lean, |p| p.gradient(a, round, tone.0, tone.1, vec2(0.2, 1.)))
            }
        }
        let mut leaves = None;
        {
            let id = Id::new("paper");
            let mut ui = Ui::new(ctx, layer, id, rest);
            ui.opacity = alpha * words;
            ui.enabled &= writes && open > 0.4;
            ui.surface = Surface::Content { dark: false };
            let ui = &mut ui;
            let art = rect(rest.left() + 18., rest.top() + 16., 34., 34.);
            self.cover(ui, art, &s.song.art, false, Icon::Music);
            let line = rect(art.right() + 11., art.top() - 1., rest.width() - 110., 18.);
            paper_line(ui, line, &s.song.title, 13.5, Weight::Bold, INK);
            paper_line(ui, line.translate(vec2(0., 17.)), &s.song.artist_names, 12., Weight::Medium, INK.fade(0.62));
            let field = Rect { min: vec2(rest.left() + 6., rest.top() + 58.), max: vec2(rest.right() - 6., rest.bottom() - 54.) };
            if s.text.is_empty() {
                let style = TextStyle::new(ui.ctx.theme.body_size).wrap(field.width() - 28.);
                let l = ui.layout_text(tr("Why is this song here?"), &style);
                ui.painter().text(field.min + vec2(14., 11.), &l, INK.fade(0.42))
            }
            let was = s.text.clone();
            let rows = ((field.height() - 22.) / (ui.ctx.theme.body_size * 1.28).ceil()).floor().max(2.) as usize;
            let r = ui.in_rect("words", field, |ui| ui.add(TextEdit::new(&mut s.text).rows(rows).width(field.width()).hint(tr("Why is this song here?")).text_only()));
            self.v.editing |= r.focused;
            if !s.focused {
                // The menu it came from takes the keys away once more when it is gone.
                s.focused = self.v.menu.is_none();
                TextEdit::focus_end(ui.ctx, r.id, &s.text)
            }
            let long = s.text.chars().count();
            if long > MOST {
                s.text = if was.chars().count() <= MOST { was } else { s.text.chars().take(MOST).collect() }
            }
            let foot = rest.bottom() - 46.;
            let left = MOST.saturating_sub(long);
            let near = ui.ctx.animate_bool(id.with("near"), left < 60, Tuning::SNAP).clamp(0., 1.);
            if s.old.is_some() {
                let bin = rect(rest.left() + 14., foot, 32., 32.);
                let (r, h) = hit(ui, "note-bin", bin, tr("Remove the note"));
                let k = press(ui, &r);
                ui.painter().fill(bin.shrink(1.5 * k), Corner::Capsule, INK.fade(0.09 * h));
                gesture::alive(ui, r.id, r.hovered, k, bin.center(), 17. - k, Icon::Trash, INK.fade(0.55 + 0.35 * h));
                if r.hovered {
                    tooltip(ui.ctx, r.id, bin, tr("Remove the note"))
                }
                if r.clicked() {
                    leaves = Some(Leaves::Thrown)
                }
            }
            if near > 0.01 {
                let at = rect(rest.left() + if s.old.is_some() { 54. } else { 20. }, foot, 60., 32.);
                paper_line(ui, at, &left.to_string(), 12.5, Weight::Medium, INK.fade(0.6 * near))
            }
            let label = tr("Keep");
            let w = ui.ctx.measure(label, 13.5, Weight::Semibold).x + 36.;
            let b = rect(rest.right() - 14. - w, foot, w, 32.);
            // There is something to keep only once it says something else.
            let new = s.text.trim() != s.old.as_deref().unwrap_or("");
            let ready = ui.ctx.animate_bool(id.with("ready"), new, Tuning::SNAP).clamp(0., 1.);
            let (r, h) = hit(ui, "note-keep", b, label);
            let b = b.shrink(1.5 * press(ui, &r));
            ui.painter().fill(b, Corner::Capsule, INK.fade(lerp(0.10, 0.92, ready) + 0.06 * h));
            let l = ui.layout_text(label, &TextStyle::new(13.5).weight(Weight::Semibold));
            ui.painter().text_centered(b, &l, INK.lerp(PEARL, ready), 1.);
            let enter = writes && ui.ctx.input.modifiers.ctrl && ui.ctx.input.take_key(Key::Enter);
            if r.clicked() || enter || ui.ctx.pressed_outside(rest) {
                leaves = Some(Leaves::Kept)
            }
            if ui.ctx.input.take_key(Key::Escape) {
                leaves = Some(Leaves::Closed)
            }
        }
        ctx.set_negative(was);
        if let Some(mut how) = leaves.filter(|_| writes) {
            let text = if how == Leaves::Thrown { String::new() } else { s.text.trim().to_owned() };
            let old = s.old.clone().unwrap_or_default();
            match how {
                Leaves::Kept if text.is_empty() => how = if old.is_empty() { Leaves::Closed } else { Leaves::Thrown },
                _ => {}
            }
            if how != Leaves::Closed && text != old {
                self.set_note(&s.list, &s.song.uri, &text)
            }
            // A mark that was there is what it lands on. A new one is drawn with the next frame.
            s.leaves = Some((how, now));
            ctx.set_focus(None);
            ctx.request_repaint()
        }
        self.v.paper = Some(s)
    }
}
/// Dark words on the paper, on one line.
fn paper_line(ui: &mut Ui, a: Rect, s: &str, size: f32, weight: Weight, c: Color) {
    let style = TextStyle::new(size).weight(weight);
    let short = fitted(ui, s, &style, a.width());
    let l = ui.layout_text(short.as_ref().map_or(s, |s| s.as_str()), &style);
    ui.painter().text(vec2(a.left(), a.center().y - l.size.y * 0.5), &l, c)
}

#[test]
fn liked_songs_have_one_name() {
    assert_eq!(key(LIKED), key(LIKED_SONGS_URI));
    assert_eq!(key("spotify:playlist:a"), "spotify:playlist:a");
}
