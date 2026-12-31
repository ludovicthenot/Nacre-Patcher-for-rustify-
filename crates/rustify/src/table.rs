//! A playlist that several people fill. They sit around its cover like around a table, with an empty
//! place for whoever is invited. The same table is laid for an invitation that was accepted.
use crate::*;
use look::{ease_out, smooth};
use meter::{MINT, PEARL, ROSE, SKY};
use rust_glass::{geometry::lerp, Painter};
use rustify_core::together::{self, Member};
use std::f32::consts::{PI, TAU};

const SIZE: Vec2 = vec2(432., 520.);
const COVER: f32 = 112.;
const FACE: f32 = 50.;
/// Of the circle that the people sit on.
const REACH: f32 = 112.;
/// More than these are counted.
const SEATS: usize = 9;

#[derive(Clone, PartialEq)]
enum Letter {
    /// Nobody asked for one yet.
    None,
    Asked,
    /// The link, and when it was copied.
    Here(String, f64),
    Failed,
}
#[derive(Clone, Copy, PartialEq)]
enum Coming {
    /// Not an invitation of somebody else.
    No,
    Reads,
    Asked,
    /// Taken in, since this time.
    In(f64),
    Failed,
}
/// The window around a shared playlist.
pub struct Table {
    uri: String,
    name: String,
    /// The secret of an invitation, where there is one.
    token: String,
    coming: Coming,
    letter: Letter,
    /// Who was pressed, by username.
    picked: Option<String>,
    /// Who is taken out right now, and since when.
    parting: Option<(String, f64)>,
    from: Rect,
    opened: f64,
    closing: Option<f64>,
}

/// What the page says of the people of a playlist.
fn people(p: Option<&Page>) -> &[Member] {
    match p {
        Some(Page::List(l)) => &l.members,
        _ => &[],
    }
}
/// A place on the circle. The first one is at the upper left, so that two people face each other.
fn seat(n: f32, of: usize) -> f32 {
    -PI * 0.75 + TAU * n / of.max(1) as f32
}
/// An empty place, as a circle of dashes that `turn`s.
fn empty(p: &mut Painter, c: Vec2, r: f32, turn: f32, color: Color) {
    const DASHES: usize = 14;
    for n in 0..DASHES {
        p.arc(c, r, 1.6, turn + TAU * n as f32 / DASHES as f32, TAU / DASHES as f32 * 0.55, color, color)
    }
}

/// The color of somebody without a picture. It is always the same one.
fn hue(username: &str) -> Color {
    let sum = username.bytes().fold(7u32, |sum, b| sum.wrapping_mul(31).wrapping_add(b as u32));
    Color::from_hsv((sum % 360) as f32 / 360., 0.34, 0.86)
}

impl Desk {
    /// Somebody's picture, or their first letter.
    fn person(&mut self, ui: &mut Ui, b: Rect, m: &Member) {
        if !m.art.is_empty() {
            return self.cover(ui, b, &m.picture(), true, Icon::Person);
        }
        let c = hue(&m.username);
        let first = m.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
        on_color(ui, |ui| {
            ui.painter().gradient(b, Corner::Capsule, c.lerp(Color::WHITE, 0.35), c, vec2(0.4, 1.));
            let l = ui.layout_text(&first, &TextStyle::new((b.height() * 0.42).round()).weight(Weight::Bold));
            ui.painter().text_centered(b, &l, c.lerp(Color::BLACK, 0.72), 1.)
        })
    }
    /// Lays the table for a playlist of one's own, or one with several people.
    pub fn open_table(&mut self, ctx: &mut Context, uri: String, name: String, from: Rect) {
        self.lay(ctx, Table { uri, name, token: String::new(), coming: Coming::No, letter: Letter::None, picked: None, parting: None, from, opened: ctx.time, closing: None })
    }
    /// Somebody invited the listener with a link.
    pub fn open_invitation(&mut self, ctx: &mut Context, (uri, token): (String, String), from: Rect) {
        self.lay(ctx, Table { uri, name: String::new(), token, coming: Coming::Reads, letter: Letter::None, picked: None, parting: None, from, opened: ctx.time, closing: None })
    }
    fn lay(&mut self, ctx: &mut Context, t: Table) {
        self.ensure(&Route::item(&t.uri));
        ctx.set_focus(None);
        ctx.request_repaint();
        self.v.table = Some(t)
    }
    pub fn invited(&mut self, ctx: &mut Context, uri: String, link: Option<String>) {
        let now = ctx.time;
        let Some(s) = self.v.table.as_mut().filter(|s| s.uri == uri) else { return };
        s.letter = match link {
            Some(link) => {
                ctx.copy_text(link.clone());
                Letter::Here(link, now)
            }
            // An answer that comes late does not take a link away.
            None if matches!(s.letter, Letter::Here(..)) => return,
            None => Letter::Failed,
        };
        ctx.request_repaint()
    }
    pub fn joined(&mut self, ctx: &mut Context, uri: String, ok: bool) {
        let now = ctx.time;
        if ok {
            self.reload(Route::item(&uri));
            self.reload(Route::library())
        }
        if let Some(s) = self.v.table.as_mut().filter(|s| s.uri == uri) {
            s.coming = if ok { Coming::In(now) } else { Coming::Failed };
            ctx.request_repaint()
        } else if ok {
            ctx.toast(Some(Icon::People), tr("You can add songs to this playlist now"))
        }
    }
    pub fn parted(&mut self, ctx: &mut Context, uri: String, username: String, ok: bool) {
        let me = self.jobs.user.eq_ignore_ascii_case(&username);
        if ok {
            if let Some(p) = self.pages.get_mut(&Route::item(&uri)) {
                if let Page::List(l) = Arc::make_mut(p) {
                    l.members.retain(|m| m.username != username);
                    if me {
                        (l.shared, l.invites) = (false, false)
                    }
                }
            }
        } else {
            ctx.toast(Some(Icon::Warning), tr("Spotify did not take this change."))
        }
        if let Some(s) = self.v.table.as_mut().filter(|s| s.uri == uri) {
            s.parting = None;
            if ok {
                s.picked = None;
                if me {
                    s.closing = Some(ctx.time)
                }
            }
        }
        ctx.request_repaint()
    }
    /// Whether several people can fill this playlist, as far as its page tells.
    pub fn at_table(&self, uri: &str) -> bool {
        people(self.pages.get(&Route::item(uri)).map(AsRef::as_ref)).len() > 1
    }
    /// The people of a playlist as a small pile, or a button that invites the first one. Returns its width.
    pub fn table_faces(&mut self, ui: &mut Ui, at: Vec2, l: (&str, &str), z: f32) -> f32 {
        let page = self.pages.get(&Route::item(l.0)).cloned();
        let all = people(page.as_deref());
        const STEP: f32 = 0.66;
        let shown = all.len().min(4);
        let more = all.len() - shown;
        let w = z + (shown.saturating_sub(1) + (more > 0) as usize) as f32 * z * STEP;
        let a = rect(at.x, at.y - z * 0.5, w, z);
        let label = if all.len() > 1 { tr("Who fills this playlist") } else { tr("Invite others") };
        let (r, h) = hit(ui, "table-faces", a.expand(3.), label);
        let since = motion::since(ui.ctx, r.id.with("came"), (l.0, all.len()));
        let k = press(ui, &r);
        // The pile opens like a hand of cards under the pointer.
        for n in (0..shown + (more > 0) as usize).rev() {
            let came = motion::arrived(ui.ctx, since, n);
            let c = vec2(a.left() + z * 0.5 + n as f32 * z * (STEP + 0.1 * h), at.y);
            let b = Rect::from_center_size(c, Vec2::splat(z * (0.6 + 0.4 * came) - 2. * k));
            let was = ui.opacity;
            ui.opacity *= came;
            if n < shown {
                self.person(ui, b, &all[n]);
                ui.painter().stroke(b.expand(0.75), Corner::Capsule, 1.5, Color::black(0.35))
            } else {
                ui.painter().fill(b, Corner::Capsule, Color::gray(0.24 + 0.08 * h));
                center(ui, b, &format!("+{more}"), z * 0.36, Weight::Semibold, WHITE)
            }
            ui.opacity = was
        }
        if r.hovered {
            tooltip(ui.ctx, r.id, a, label)
        }
        if r.clicked() {
            self.open_table(ui.ctx, l.0.into(), l.1.into(), a)
        }
        w + z * 0.1 * shown as f32
    }
    pub fn table_view(&mut self, ctx: &mut Context) {
        let Some(mut s) = self.v.table.take() else { return };
        let (now, still) = (ctx.time, self.extra.reduce || ctx.theme.reduce_motion);
        let t = match s.closing {
            Some(at) => if still { 0. } else { 1. - stage::phase(now, at, 0.22) },
            None => if still { 1. } else { stage::phase(now, s.opened, 0.36) },
        }
        .clamp(0., 1.);
        if s.closing.is_some() && t <= 0.001 {
            return ctx.request_repaint();
        }
        if t < 1. {
            ctx.request_repaint()
        }
        let screen = ctx.screen;
        let layer = ctx.layer(Id::new("table-scrim"), Order::Modal);
        ctx.interact(Id::new("table-block"), screen, screen, layer, Sense::Click);
        let mut p = ctx.painter(layer, screen);
        p.blur(screen, 0., 18. * t);
        p.fill(screen, 0., Color::black(0.5 * t));
        drop(p);
        let size = vec2(SIZE.x.min(screen.width() - 32.), SIZE.y.min(screen.height() - 32.));
        let area = Rect::from_center_size(screen.center(), size);
        let mut out = s.closing.is_none() && (ctx.pressed_outside(area) || ctx.input.take_key(Key::Escape));
        ctx.clear_focus_list();
        let k = 0.94 + 0.06 * t;
        let grown = area.scale_from_center(k, k).translate((s.from.center() - area.center()) * 0.12 * (1. - t));
        Panel::new("table", grown).corner(30.).padding(0.).presence(t).order(Order::Popup).show(ctx, |ui| {
            ui.opacity *= t;
            ui.enabled &= s.closing.is_none();
            out |= self.table(ui, grown, &mut s, now, still)
        });
        if out && s.closing.is_none() {
            s.closing = Some(now);
            ctx.request_repaint()
        }
        self.v.table = Some(s)
    }
    /// What is in the window. Returns whether it should close.
    fn table(&mut self, ui: &mut Ui, a: Rect, s: &mut Table, now: f64, still: bool) -> bool {
        let mut out = false;
        let route = Route::item(&s.uri);
        let page = self.pages.get(&route).cloned();
        let list = match page.as_deref() {
            Some(Page::List(l)) => Some(l),
            _ => None,
        };
        let name = list.map(|l| l.title.as_str()).filter(|n| !n.is_empty()).unwrap_or(&s.name).to_owned();
        let guest = s.coming != Coming::No;
        let title = match s.coming {
            Coming::No => tr("Fill it together"),
            Coming::In(_) => tr("You are in"),
            _ => tr("You are invited"),
        };
        let id = ui.make_id("title");
        motion::roll(ui, id, rect(a.left() + 28., a.top() + 24., a.width() - 100., 30.), title, matches!(s.coming, Coming::In(_)) as i32, 21., Weight::Bold, text_color(), false);
        text(ui, rect(a.left() + 28., a.top() + 52., a.width() - 100., 20.), &name, 13., Weight::Regular, muted_color());
        out |= icon(ui, "table-close", rect(a.right() - 58., a.top() + 24., 34., 34.), Icon::Close, tr("Close"), false);

        let foot = 128.;
        let ring = Rect { min: vec2(a.left(), a.top() + 82.), max: vec2(a.right(), a.bottom() - foot) };
        let c = ring.center();
        let reach = REACH.min(ring.height() * 0.5 - FACE * 0.5 - 4.);
        let color = Color::hex(list.and_then(|l| l.color.or_else(|| self.art.color(&l.art))).unwrap_or(0xb9a7d8)).lerp(Color::WHITE, 0.25);
        let since = s.opened + 0.12;
        let came = |ctx: &mut Context, n: usize| if still { 1. } else { motion::arrived(ctx, since, n * 3) };

        // The table is wider than its cover, in the light of it.
        let laid = came(ui.ctx, 0);
        {
            let mut p = ui.painter();
            let disc = Rect::from_center_size(c, Vec2::splat(2. * reach * (0.7 + 0.3 * laid)));
            p.fill(disc, Corner::Capsule, color.fade(0.07 * laid));
            p.stroke(disc, Corner::Capsule, 1.5, Color::white(0.14 * laid));
        }
        let art = Rect::from_center_size(c, Vec2::splat(COVER.min(reach * 1.05)));
        let none = ImageSet::default();
        self.cover(ui, art, list.map_or(&none, |l| &l.art), false, Icon::Music);

        // A light goes round once when an invitation left, or when somebody sat down.
        let lit = match (&s.letter, s.coming) {
            (_, Coming::In(at)) => ((now - at) / 1.1) as f32,
            (Letter::Here(_, at), _) => ((now - at) / 1.1) as f32,
            _ => 1.,
        };
        let me = match self.pages.get(&Route::Profile).map(AsRef::as_ref) {
            Some(Page::Profile(u)) => u.avatar.clone(),
            _ => ImageSet::default(),
        };
        let user = self.jobs.user.clone();
        let mine = |m: &Member| !user.is_empty() && m.username.eq_ignore_ascii_case(&user);
        let mut all: Vec<Member> = people(page.as_deref()).to_vec();
        if guest {
            // One sits down at the empty place, and not somewhere else.
            all.retain(|m| !mine(m))
        }
        let invites = list.is_some_and(|l| l.invites || l.owner == "You");
        let open = guest || invites;
        let many = all.len().saturating_sub(SEATS);
        all.truncate(SEATS);
        let of = all.len() + open as usize + (many > 0) as usize;
        let at = |angle: f32, r: f32| c + vec2(angle.cos(), angle.sin()) * r;
        let glide = Tuning::new(0.5, 1.);
        for (n, m) in all.iter().enumerate() {
            let id = Id::new(("seat", &s.uri, &m.username));
            let angle = seat(n as f32, of);
            let angle = if still { angle } else { ui.ctx.animate(id, angle, glide) };
            let there = came(ui.ctx, n + 1);
            let gone = s.parting.as_ref().filter(|p| p.0 == m.username).map_or(0., |p| smooth(stage::phase(now, p.1, 0.3)));
            let mid = at(angle, reach * (0.55 + 0.45 * ease_out(there)) + 14. * gone);
            let b = Rect::from_center_size(mid, Vec2::splat(FACE * (0.6 + 0.4 * there)));
            let (r, h) = hit(ui, ("seat", &m.username), b, &m.name);
            let on = turned(ui, r.id.with("on"), s.picked.as_ref() == Some(&m.username));
            let b = b.expand(2.5 * h.max(on) - 2. * press(ui, &r));
            let was = ui.opacity;
            ui.opacity *= there * (1. - 0.6 * gone);
            if on > 0.01 {
                for (hue, d) in [(ROSE, vec2(-1., -0.5)), (SKY, vec2(1., 0.6)), (MINT, vec2(0.3, 1.))] {
                    ui.painter().fill(b.expand(3.).translate(d * 1.2), Corner::Capsule, hue.fade(0.55 * on))
                }
                ui.painter().fill(b.expand(3.), Corner::Capsule, PEARL.fade(on))
            }
            self.person(ui, b, m);
            ui.opacity = was;
            if r.hovered {
                tooltip(ui.ctx, r.id, b, &m.name)
            }
            if r.clicked() {
                s.picked = if s.picked.as_ref() == Some(&m.username) { None } else { Some(m.username.clone()) }
            }
        }
        if many > 0 {
            let b = Rect::from_center_size(at(seat(all.len() as f32, of), reach), Vec2::splat(FACE - 6.));
            ui.painter().fill(b, Corner::Capsule, Color::gray(0.26));
            center(ui, b, &format!("+{many}"), 14., Weight::Semibold, WHITE)
        }
        let mut write = false;
        if open {
            let id = Id::new(("seat", &s.uri, "empty"));
            let to = seat(of as f32 - 1., of);
            let angle = if still { to } else { ui.ctx.animate(id, to, glide) };
            let there = came(ui.ctx, all.len() + 1);
            let mid = at(angle, reach);
            let b = Rect::from_center_size(mid, Vec2::splat(FACE));
            // The guest comes from outside and sits down.
            let sits = match s.coming {
                Coming::In(at) => if still { 1. } else { ease_out(stage::phase(now, at, 0.55)) },
                _ => 0.,
            };
            let asks = matches!(s.letter, Letter::Asked) || s.coming == Coming::Asked;
            let (r, h) = if guest { (None, 0.) } else {
                let (r, h) = hit(ui, "seat-empty", b, tr("Copy an invitation"));
                (Some(r), h)
            };
            write = r.as_ref().is_some_and(|r| r.clicked());
            let turn = if asks && !still {
                ui.ctx.request_repaint();
                (now * 1.6 % TAU as f64) as f32
            } else {
                0.
            };
            let was = ui.opacity;
            ui.opacity *= there;
            let z = FACE * 0.5 * (0.7 + 0.3 * there) + h;
            {
                let mut p = ui.painter();
                // Something has to lie under it, or the table shows through.
                p.fill(Rect::from_center_size(mid, Vec2::splat(2. * z)), Corner::Capsule, Color::white(0.05 + 0.07 * h));
                empty(&mut p, mid, z, turn, Color::white(0.55 + 0.35 * h).fade(1. - sits));
                if sits < 1. {
                    p.icon(mid, 20., if guest { Icon::Person } else { Icon::Plus }, Color::white(0.7 + 0.3 * h).fade(1. - sits))
                }
            }
            if sits > 0. {
                let from = at(angle, reach + 110.);
                let b = Rect::from_center_size(from + (mid - from) * sits, Vec2::splat(FACE * lerp(1.25, 1., sits)));
                ui.opacity *= (sits * 3.).min(1.);
                self.cover(ui, b, &me, true, Icon::Person)
            }
            ui.opacity = was;
            if lit < 1. && !still {
                ui.ctx.request_repaint();
                let k = smooth(lit.max(0.));
                let fade = (1. - k).min(k * 6.).clamp(0., 1.);
                ui.painter().arc(c, reach, 3., angle + TAU * k - 1.1, 1.1, PEARL.fade(0.), PEARL.fade(fade))
            }
        }

        // Below: what this means, and the one button for it.
        let words = rect(a.left() + 28., a.bottom() - foot + 4., a.width() - 56., 40.);
        let b = rect(a.left() + 28., a.bottom() - 28. - 44., a.width() - 56., 44.);
        let picked = s.picked.as_ref().and_then(|u| all.iter().find(|m| m.username == *u)).cloned();
        // What was pressed and is not here any more is forgotten.
        if picked.is_none() {
            s.picked = None
        }
        let state = (picked.as_ref().map(|m| m.username.clone()), std::mem::discriminant(&s.letter), std::mem::discriminant(&s.coming), page.is_some());
        let id = ui.make_id("foot");
        let turns = motion::changed(ui.ctx, id, state, 0.3);
        let was = ui.opacity;
        ui.opacity *= smooth(turns);
        let rise = 6. * (1. - ease_out(turns));
        let words = words.translate(vec2(0., rise));
        let mut say = |ui: &mut Ui, s: &str| {
            let l = clamp(ui, s, 13., Weight::Regular, words.width(), 2);
            ui.painter().text(vec2(words.left(), words.bottom() - l.size.y), &l, muted_color())
        };
        if let Some(m) = picked {
            let myself = mine(&m);
            let what = if m.owner { tr("Made this playlist") } else if myself { tr("You add songs here") } else { tr("Adds songs here") };
            text(ui, sub(words, 0., 0., words.width(), 20.), &m.name, 15., Weight::Semibold, text_color());
            text(ui, sub(words, 0., 20., words.width(), 18.), what, 13., Weight::Regular, muted_color());
            let goes = !m.owner && (invites || myself);
            let half = if goes { (b.width() - 10.) * 0.5 } else { b.width() };
            if button(ui, "seat-profile", sub(b, 0., 0., half, b.height()), tr("See the profile"), Some(Icon::Person), 14., Tone::Main, false) {
                self.go(Route::User(format!("spotify:user:{}", m.username)));
                out = true
            }
            if goes {
                let label = if myself { tr("Leave") } else { tr("Take out") };
                if button(ui, "seat-out", sub(b, half + 10., 0., half, b.height()), label, Some(Icon::PersonMinus), 14., Tone::Danger, false) && s.parting.is_none() {
                    s.parting = Some((m.username.clone(), now));
                    self.jobs.part(s.uri.clone(), m.username)
                }
            }
        } else if guest {
            let (line, label) = match s.coming {
                Coming::In(_) => (tr("Whatever you add is there for everybody."), tr("Open the playlist")),
                Coming::Failed => (tr("This invitation does not work any more. They last for seven days, so ask for a new one."), tr("Look at the playlist")),
                _ => (tr("You can add, move and remove songs in this playlist. Everybody in it sees your name."), tr("Join")),
            };
            say(ui, line);
            if button(ui, "table-join", b, label, Some(if matches!(s.coming, Coming::In(_) | Coming::Failed) { Icon::Open } else { Icon::PersonPlus }), 14.5, Tone::Main, true) {
                match s.coming {
                    Coming::Reads => {
                        s.coming = Coming::Asked;
                        self.jobs.join(s.uri.clone(), s.token.clone())
                    }
                    Coming::Asked | Coming::No => {}
                    _ => {
                        self.go(route);
                        out = true
                    }
                }
            }
        } else if invites {
            let (line, label, sign) = match &s.letter {
                Letter::Here(..) => (tr("The link is in your clipboard. Send it to a friend, it works for seven days."), tr("Copy it again"), Icon::Copy),
                Letter::Failed => (tr("Spotify gave no invitation. Try it again in a moment."), tr("Try again"), Icon::Refresh),
                _ => (tr("Whoever has the link can add, move and remove songs. It works for seven days."), tr("Copy an invitation"), Icon::Link),
            };
            say(ui, line);
            if button(ui, "table-invite", b, label, Some(sign), 14.5, Tone::Main, true) {
                write = true
            }
        } else {
            say(ui, tr("Press somebody to see who it is."))
        }
        ui.opacity = was;
        if write {
            match &mut s.letter {
                Letter::Asked => {}
                Letter::Here(link, at) => {
                    ui.ctx.copy_text(link.clone());
                    *at = now
                }
                other => {
                    *other = Letter::Asked;
                    self.jobs.invite(s.uri.clone())
                }
            }
        }
        out
    }
}

/// An invitation in what was typed or pasted into the search.
pub fn invitation(s: &str) -> Option<(String, String)> {
    together::invitation(s)
}
