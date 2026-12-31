//! The next concerts of an artist: a shelf of tickets on the page, and a window with the whole tour. The
//! tickets themselves are sold elsewhere, in the browser.
use crate::*;
use look::{ease_out, smooth};
use meter::ROSE;
use rust_glass::geometry::lerp;
use rust_glass::widgets::scroll::ScrollArea;
use rustify_core::concerts::{Concert, Evening};
use std::collections::HashMap;

/// A ticket on the shelf, and the part of it that is torn off at the door.
const TICKET: Vec2 = vec2(292., 96.);
const STUB: f32 = 78.;
const ROUND: f32 = 18.;
/// Of the half circles where a ticket is torn.
const NOTCH: f32 = 7.;
const LINE: f32 = 62.;

/// The window with a whole tour.
pub struct Tour {
    /// The artist it is about.
    uri: String,
    name: String,
    color: Color,
    /// A picture of them, for the large ticket.
    art: ImageSet,
    pub list: Vec<Concert>,
    /// How many there are, as long as only the first ones are here.
    count: usize,
    waiting: bool,
    on: usize,
    /// By concert, `None` while it is asked for.
    evenings: HashMap<String, Option<Arc<Evening>>>,
    from: Rect,
    opened: f64,
    closing: Option<f64>,
    /// When a ticket was torn off, on the way to its shop.
    torn: f64,
}

/// `12`, `Jan` and `Tuesday`
fn day_words(c: &Concert) -> (String, &'static str, &'static str) {
    let (y, m, d) = c.date().unwrap_or((2000, 1, 1));
    let day = model::days_from_civil(y, m as i64, d as i64);
    (d.to_string(), tr(stats::MONTH[m as usize - 1]), tr(stats::WEEKDAYS[stats::weekday(day)]))
}
/// How far away it is, where that is worth saying.
fn soon(c: &Concert) -> Option<String> {
    Some(match -model::days_ago(&format!("{}T12:00:00Z", c.start.get(..10)?))? {
        0 => tr("Today").into(),
        1 => tr("Tomorrow").into(),
        n @ 2..=30 => i18n::tn("In {count} day", "In {count} days", n as u64),
        _ => return None,
    })
}
/// The color of the stub, and of the words on it.
fn paper(color: Color) -> (Color, Color) {
    let (h, s, v) = color.to_hsv();
    let c = Color::from_hsv(h, s.min(0.62), v.clamp(0.62, 0.92));
    (c, if c.luma() > 0.52 { Color::hex(0x17141d) } else { Color::WHITE })
}
/// The part `a` of the shape `whole`, with half of a round hole at each of `seams`, where it is torn.
fn piece(ui: &mut Ui, whole: Rect, a: Rect, notch: f32, seams: &[Vec2], draw: impl FnOnce(&mut rust_glass::Painter, Rect)) {
    let old = ui.mask;
    let mut mask = ui.painter().add_mask(a, 0., false, Default::default());
    for c in seams {
        ui.mask = mask;
        mask = ui.painter().add_mask(Rect::from_center_size(*c, Vec2::splat(2. * notch)), Corner::Capsule, true, Default::default());
    }
    ui.mask = mask;
    draw(&mut ui.painter(), whole);
    ui.mask = old
}
/// The dots along which it is torn. They let go of each other as `gap` opens.
fn dots(p: &mut rust_glass::Painter, from: Vec2, to: Vec2, ink: Color, gap: f32) {
    let long = (to - from).length();
    let n = (long / 7.).floor().max(1.) as usize;
    for i in 0..=n {
        let at = from + (to - from) * (i as f32 / n as f32);
        p.fill(Rect::from_center_size(at, Vec2::splat(2.2)), Corner::Capsule, ink.fade(1. - gap))
    }
}
/// The ground of a ticket that is torn at `x`, by `gap` points. The stub is on the left.
fn ticket(ui: &mut Ui, a: Rect, x: f32, gap: f32, color: Color, h: f32) {
    let (stub, body) = (sub(a, 0., 0., x, a.height()).translate(vec2(-gap, 0.)), sub(a, x, 0., a.width() - x, a.height()).translate(vec2(gap * 0.4, 0.)));
    let seam = |r: Rect, x: f32| [vec2(x, r.top()), vec2(x, r.bottom())];
    let whole = |r: Rect, left: bool| if left { Rect { min: r.min, max: r.max + vec2(ROUND * 2., 0.) } } else { Rect { min: r.min - vec2(ROUND * 2., 0.), max: r.max } };
    piece(ui, whole(body, false), body, NOTCH, &seam(body, body.left()), |p, r| {
        p.fill(r, ROUND, Color::white(0.085 + 0.05 * h));
        p.stroke(r, ROUND, 1., Color::white(0.10 + 0.06 * h));
    });
    let (c, ink) = paper(color);
    on_color(ui, |ui| {
        piece(ui, whole(stub, true), stub, NOTCH, &seam(stub, stub.right()), |p, r| {
            p.gradient(r, ROUND, c.lerp(Color::WHITE, 0.16 + 0.1 * h), c, vec2(0.5, 1.));
            p.stroke(r, ROUND, 1., Color::white(0.18));
        });
        dots(&mut ui.painter(), vec2(a.left() + x - 0.5, a.top() + NOTCH + 6.), vec2(a.left() + x - 0.5, a.bottom() - NOTCH - 6.), ink.fade(0.42), (gap / 3.).min(1.))
    })
}

impl Desk {
    /// The next concerts as a shelf of tickets.
    pub fn concert_shelf(&mut self, ui: &mut Ui, a: &ArtistPage) {
        let today: Vec<&Concert> = a.concerts.iter().filter(|c| model::days_ago(&format!("{}T12:00:00Z", c.start.get(..10).unwrap_or_default())).is_none_or(|n| n <= 0)).collect();
        if today.is_empty() {
            return;
        }
        ui.space(if css::apple() { 22. } else if css::spotify() { 17. } else { 11. });
        let (x, clip) = (ui.next_pos().x, ui.clip);
        let rest = if css::spotify() || css::apple() { 0. } else { 6. };
        let bleed = (x - clip.left() - rest, clip.right() - x - ui.available_width() - rest);
        ui.spacing = 0.;
        let head = row(ui, 38.);
        let line = row(ui, TICKET.y + 14.);
        if !head.union(line).intersects(&ui.clip) {
            return;
        }
        let color = Color::hex(a.color.unwrap_or(0x8f7fb8));
        let mut open = None;
        let title = tr("On tour");
        mark_heading(ui, head, title);
        if css::apple() {
            if self.section_link(ui, "concerts-all", sub(head, 0., 0., head.width(), 30.), title, true) {
                open = Some((0, head))
            }
        } else {
            text(ui, sub(head, 0., 0., head.width() - 96., 32.), title, section_size(), Weight::Bold, WHITE);
            let label = tr("All dates");
            let w = ui.ctx.measure(label, 12.5, Weight::Semibold).x + 12.;
            let b = sub(head, head.width() - w, 4., w, 28.);
            let (r, h) = hit(ui, "concerts-all", b, label);
            text(ui, b, label, 12.5, Weight::Semibold, MUTED.lerp(WHITE, h));
            if r.clicked() {
                open = Some((0, b))
            }
        }
        const GAP: f32 = 14.;
        let view = rect(line.left() - bleed.0, line.top(), line.width() + bleed.0 + bleed.1, line.height());
        let content = today.len() as f32 * (TICKET.x + GAP) - GAP;
        let max = (content - line.width() + self.below_sheet(line.right())).max(0.);
        let since = motion::since(ui.ctx, ui.make_id("concerts-came"), &a.uri);
        ui.in_rect("concerts", view, |ui| {
            let soft = if css::spotify() || css::apple() { (0., 0.) } else { (bleed.0.clamp(0., 40.), bleed.1.clamp(0., 40.)) };
            ScrollArea::horizontal().id("strip").speed(motion::speed(Move::Shelves)).height(view.height()).fade_sides(soft.0, soft.1).show(ui, |ui| {
                ui.spacing = 0.;
                let area = ui.allocate(vec2(max + view.width(), view.height()));
                for (n, c) in today.iter().enumerate() {
                    let b = sub(area, bleed.0 + n as f32 * (TICKET.x + GAP), 5., TICKET.x, TICKET.y);
                    if !b.intersects(&ui.clip) {
                        continue;
                    }
                    let t = motion::arrived(ui.ctx, since, n);
                    let was = ui.opacity;
                    ui.opacity *= t;
                    if self.ticket(ui, n, b.translate(vec2(18. * (1. - t), 0.)), c, color) {
                        open = Some((n, b))
                    }
                    ui.opacity = was
                }
            });
            let ends = (view.left() + pages::PADDLE_EDGE, view.right().min(self.v.apple.free) - pages::PADDLE_EDGE - pages::PADDLE.x);
            let page = ((line.width() + GAP) / (TICKET.x + GAP)).floor().max(1.) * (TICKET.x + GAP);
            self.strip_arrows(ui, "concerts", view, ends, view.top() + 5. + TICKET.y * 0.5, page, max)
        });
        if let Some((n, from)) = open {
            let uri = today[n].uri.clone();
            let list: Vec<Concert> = today.into_iter().cloned().collect();
            self.open_tour(ui.ctx, a, list, &uri, from)
        }
    }
    fn ticket(&mut self, ui: &mut Ui, n: usize, a: Rect, c: &Concert, color: Color) -> bool {
        let (day, month, weekday) = day_words(c);
        let label = format!("{}, {}, {}", c.city, c.venue, i18n::format_date(None, c.date().map_or(1, |d| d.1 as usize), c.date().map_or(1, |d| d.2 as usize)));
        let (r, h) = hit(ui, ("concert", n), a, &label);
        let b = a.shrink(1.6 * press(ui, &r));
        // The stub comes off a little under the pointer. It is torn off when the ticket is taken.
        let gap = if self.extra.reduce { 0. } else { 5. * ease_out(h) };
        ticket(ui, b, STUB, gap, color, h);
        let (_, ink) = paper(color);
        let stub = sub(b, -gap, 0., STUB, b.height());
        on_color(ui, |ui| {
            center(ui, sub(stub, 0., 15., STUB, 16.), month, 12.5, Weight::Semibold, ink.fade(0.82));
            center(ui, sub(stub, 0., 30., STUB, 42.), &day, 34., Weight::Bold, ink)
        });
        let words = sub(b, STUB + 16. + gap * 0.4, 0., b.width() - STUB - 28., b.height());
        text(ui, sub(words, 0., 15., words.width(), 22.), if c.festival { &c.title } else { &c.city }, 16., Weight::Bold, text_color());
        let place = if c.festival { &c.city } else { &c.venue };
        text(ui, sub(words, 0., 37., words.width(), 20.), place, 13., Weight::Regular, muted_color());
        let when = [Some(soon(c).unwrap_or_else(|| weekday.into())), c.time().map(String::from)].into_iter().flatten().collect::<Vec<_>>().join(", ");
        text(ui, sub(words, 0., 60., words.width(), 20.), &when, 12.5, Weight::Medium, text_color().fade(0.86));
        r.clicked()
    }

    pub fn open_tour(&mut self, ctx: &mut Context, a: &ArtistPage, list: Vec<Concert>, uri: &str, from: Rect) {
        ctx.close_popups();
        ctx.set_focus(None);
        let waiting = a.concert_count > a.concerts.len();
        if waiting {
            self.jobs.concerts(a.uri.clone())
        }
        self.v.gigs = Some(Tour {
            uri: a.uri.clone(),
            name: a.name.clone(),
            color: Color::hex(a.color.unwrap_or(0x8f7fb8)),
            art: if a.header_art.sources.is_empty() { a.art.clone() } else { a.header_art.clone() },
            on: list.iter().position(|c| c.uri == uri).unwrap_or(0),
            count: a.concert_count.max(list.len()),
            list,
            waiting,
            evenings: HashMap::new(),
            from,
            opened: ctx.time,
            closing: None,
            torn: f64::NEG_INFINITY,
        });
        ctx.request_repaint()
    }
    pub fn concerts_arrived(&mut self, ctx: &mut Context, artist: String, all: Vec<Concert>) {
        let Some(t) = self.v.gigs.as_mut().filter(|t| t.uri == artist) else { return };
        t.waiting = false;
        // The first ones know their hall, which the whole list leaves out.
        for mut c in all {
            if let Some(old) = t.list.iter_mut().find(|o| o.uri == c.uri) {
                if old.venue.is_empty() {
                    old.venue = std::mem::take(&mut c.venue)
                }
            } else if model::days_ago(&format!("{}T12:00:00Z", &c.start[..10])).is_none_or(|n| n <= 0) {
                t.list.push(c)
            }
        }
        let on = t.list.get(t.on).map(|c| c.uri.clone());
        t.list.sort_by(|a, b| a.start.cmp(&b.start));
        t.on = t.list.iter().position(|c| Some(&c.uri) == on.as_ref()).unwrap_or(0);
        t.count = t.list.len();
        ctx.request_repaint()
    }
    pub fn evening_arrived(&mut self, ctx: &mut Context, uri: String, found: Option<Evening>) {
        let Some(t) = &mut self.v.gigs else { return };
        if let (Some(e), Some(c)) = (&found, t.list.iter_mut().find(|c| c.uri == uri)) {
            if c.venue.is_empty() {
                c.venue = e.concert.venue.clone()
            }
        }
        // A late "no" does not take away what is known.
        if found.is_some() || t.evenings.get(&uri).is_none_or(|e| e.is_none()) {
            t.evenings.insert(uri, Some(Arc::new(found.unwrap_or_default())));
        }
        ctx.request_repaint()
    }

    pub fn tour_view(&mut self, ctx: &mut Context) {
        let Some(mut s) = self.v.gigs.take() else { return };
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
        if let Some(c) = s.list.get(s.on) {
            if !s.evenings.contains_key(&c.uri) {
                s.evenings.insert(c.uri.clone(), None);
                self.jobs.evening(c.uri.clone())
            }
        }
        let screen = ctx.screen;
        let layer = ctx.layer(Id::new("tour-scrim"), Order::Modal);
        ctx.interact(Id::new("tour-block"), screen, screen, layer, Sense::Click);
        let mut p = ctx.painter(layer, screen);
        p.blur(screen, 0., 18. * t);
        p.fill(screen, 0., Color::black(0.5 * t));
        drop(p);
        let wide = screen.width() > 820.;
        let size = vec2((screen.width() - 60.).min(940.), (screen.height() - 80.).clamp(380., 620.));
        let area = Rect::from_center_size(screen.center(), size);
        let mut out = s.closing.is_none() && (ctx.pressed_outside(area) || ctx.input.take_key(Key::Escape));
        if s.closing.is_none() {
            let to = if ctx.input.take_key(Key::Down) { s.on + 1 } else if ctx.input.take_key(Key::Up) { s.on.saturating_sub(1) } else { s.on };
            s.on = to.min(s.list.len().saturating_sub(1))
        }
        ctx.clear_focus_list();
        // It grows from the ticket that was taken.
        let way = (s.from.center() - area.center()) * 0.12 * (1. - t);
        let k = 0.94 + 0.06 * t;
        let grown = area.scale_from_center(k, k).translate(way);
        Panel::new("tour", grown).corner(30.).padding(0.).presence(t).order(Order::Popup).show(ctx, |ui| {
            ui.opacity *= t;
            ui.enabled &= s.closing.is_none();
            text(ui, rect(grown.left() + 28., grown.top() + 24., grown.width() - 100., 30.), &s.name, 21., Weight::Bold, text_color());
            let dates = i18n::tn("{count} date", "{count} dates", s.count as u64);
            text(ui, rect(grown.left() + 28., grown.top() + 52., grown.width() - 100., 20.), &dates, 13., Weight::Regular, muted_color());
            out |= icon(ui, "tour-close", rect(grown.right() - 58., grown.top() + 24., 34., 34.), Icon::Close, tr("Close"), false);
            let top = grown.top() + 88.;
            let left = if wide { (grown.width() * 0.45).min(400.) } else { grown.width() - 40. };
            let below = if wide { grown.bottom() } else { top + (grown.height() - 88.) * 0.36 };
            self.tour_thread(ui, Rect { min: vec2(grown.left() + 16., top), max: vec2(grown.left() + 16. + left, below) }, &mut s);
            let big = if wide {
                Rect { min: vec2(grown.left() + left + 34., top + 4.), max: grown.max - vec2(28., 28.) }
            } else {
                Rect { min: vec2(grown.left() + 20., below + 12.), max: grown.max - vec2(20., 20.) }
            };
            self.tour_ticket(ui, big, &mut s, now, still)
        });
        if out && s.closing.is_none() {
            s.closing = Some(now);
            ctx.request_repaint()
        }
        self.v.gigs = Some(s)
    }
    /// All dates in order, like pearls on a thread. The thread is colored as far as the chosen one.
    fn tour_thread(&mut self, ui: &mut Ui, a: Rect, s: &mut Tour) {
        let glide = Tuning::new(0.32, 1.);
        ui.in_rect("tour-dates", a, |ui| {
            ScrollArea::new().id("tour-dates").fade(22., 26.).show(ui, |ui| {
                ui.spacing = 0.;
                let w = ui.available_width();
                let tall = s.list.len() as f32 * LINE;
                let area = ui.allocate(vec2(w, tall + if s.waiting { 40. } else { 12. }));
                let x = area.left() + 26.;
                let id = ui.make_id("tour-at");
                let at = ui.ctx.animate(id, s.on as f32, glide);
                let mark = rect(area.left(), area.top() + at * LINE + 3., w - 12., LINE - 6.);
                let since = s.opened + 0.10;
                {
                    let mut p = ui.painter();
                    p.fill(mark, 16., Color::white(0.10));
                    let (up, down) = (area.top() + LINE * 0.5, area.top() + tall - LINE * 0.5);
                    p.line(vec2(x, up), vec2(x, down), 2., Color::white(0.13));
                    p.line(vec2(x, up), vec2(x, up + at * LINE), 2., s.color.lerp(Color::WHITE, 0.25).fade(0.85));
                }
                let mut year = None;
                for (n, c) in s.list.iter().enumerate() {
                    let b = sub(area, 0., n as f32 * LINE, w - 12., LINE);
                    let new = c.date().map(|d| d.0);
                    let turn = n > 0 && new != year;
                    year = new;
                    if !b.intersects(&ui.clip) {
                        continue;
                    }
                    let (day, month, _) = day_words(c);
                    let (r, h) = hit(ui, ("tour-date", n), b, &format!("{day} {month}, {}", c.city));
                    let on = (1. - (at - n as f32).abs()).clamp(0., 1.);
                    let came = motion::arrived(ui.ctx, since, n);
                    let was = ui.opacity;
                    ui.opacity *= came;
                    let size = lerp(11., 20., smooth(on)) + 3. * h * (1. - on) - 2. * press(ui, &r);
                    stats::pearl(&mut ui.painter(), vec2(x, b.center().y), size * (0.4 + 0.6 * came), if at + 0.5 >= n as f32 { 1. } else { 0.35 + 0.4 * h }, n as f32 * 0.13);
                    let ink = muted_color().lerp(text_color(), on.max(0.7 * h));
                    text(ui, sub(b, 50., if turn { -8. } else { 0. }, 60., b.height()), &format!("{day} {month}"), 13., Weight::Semibold, ink);
                    if let Some(y) = new.filter(|_| turn) {
                        text(ui, sub(b, 50., 32., 60., 16.), &y.to_string(), 11.5, Weight::Medium, muted_color())
                    }
                    let words = sub(b, 116., 0., b.width() - 124., b.height());
                    let name = if c.festival { &c.title } else { &c.city };
                    let under = if c.festival { &c.city } else { &c.venue };
                    let under = [Some(under.clone()).filter(|v| !v.is_empty()), c.time().map(String::from)].into_iter().flatten().collect::<Vec<_>>().join(", ");
                    text(ui, sub(words, 0., if under.is_empty() { 20. } else { 11. }, words.width(), 21.), name, 14.5, Weight::Semibold, text_color().fade(0.88 + 0.12 * on));
                    text(ui, sub(words, 0., 31., words.width(), 18.), &under, 12., Weight::Regular, muted_color());
                    ui.opacity = was;
                    if r.clicked() {
                        s.on = n
                    }
                }
                if s.waiting {
                    ui.in_rect("tour-wait", rect(x - 9., area.top() + tall + 6., 18., 18.), |ui| ui.add(Spinner::new().size(16.)));
                }
            })
        });
    }
    /// The picture of the artist, which fades into the paper of the ticket `a` to the left and at the bottom.
    fn ticket_picture(&mut self, ui: &mut Ui, a: Rect, corner: f32, art: &ImageSet) {
        let b = Rect { min: vec2(a.left() + a.width() * 0.34, a.top()), max: a.max };
        let Some((id, uv, there)) = self.picture_in(ui, b, art) else { return };
        let old = ui.mask;
        // Two masks: the round corners of the ticket, and the way the picture runs out.
        ui.mask = ui.painter().add_mask(Rect { min: a.min, max: a.max + vec2(0., 2. * corner) }, corner, false, Default::default());
        ui.mask = ui.painter().add_mask(b, 0., false, rust_glass::paint::Feather { left: b.width() * 0.8, bottom: b.height() * 0.7, ..Default::default() });
        ui.painter().image(b, 0., id, uv, Color::WHITE.fade(0.72 * smooth(there)));
        ui.mask = old
    }
    /// The chosen evening as one large ticket. Its lower part is torn off on the way to the shop.
    fn tour_ticket(&mut self, ui: &mut Ui, a: Rect, s: &mut Tour, now: f64, still: bool) {
        let Some(c) = s.list.get(s.on).cloned() else { return };
        let evening = s.evenings.get(&c.uri).cloned().flatten();
        let turned = motion::changed(ui.ctx, ui.make_id("tour-shown"), &c.uri, 0.34);
        let came = motion::changed(ui.ctx, ui.make_id("tour-told"), (&c.uri, evening.is_some()), 0.3);
        let torn = if still { 0. } else { let x = ((now - s.torn) / 1.1) as f32; if (0. ..1.).contains(&x) { ui.ctx.request_repaint(); (x * std::f32::consts::PI).sin().powf(0.6) } else { 0. } };
        // Another date pushes it up a little, like a ticket from a block.
        let a = a.translate(vec2(0., 10. * (1. - turned)));
        let stub_h = (a.height() * 0.42).clamp(136., 200.);
        let (top, foot) = (sub(a, 0., 0., a.width(), a.height() - stub_h), sub(a, 0., a.height() - stub_h, a.width(), stub_h));
        let gap = 9. * torn;
        let (foot, top) = (foot.translate(vec2(0., gap)), top.translate(vec2(0., -gap * 0.3)));
        let big = 26.;
        let seam = |y: f32| [vec2(a.left(), y), vec2(a.right(), y)];
        let (color, ink) = paper(s.color);
        on_color(ui, |ui| {
            piece(ui, Rect { min: top.min, max: top.max + vec2(0., 2. * big) }, top, 11., &seam(top.bottom()), |p, r| {
                p.gradient(r, big, color.lerp(Color::WHITE, 0.2), color.lerp(Color::BLACK, 0.12), vec2(0.6, 1.));
                p.stroke(r, big, 1., Color::white(0.2));
            });
            self.ticket_picture(ui, top, big, &s.art);
            dots(&mut ui.painter(), vec2(a.left() + 20., foot.top()), vec2(a.right() - 20., foot.top()), ink.fade(0.4), torn)
        });
        piece(ui, Rect { min: foot.min - vec2(0., 2. * big), max: foot.max }, foot, 11., &seam(foot.top()), |p, r| {
            p.fill(r, big, Color::white(0.10));
            p.stroke(r, big, 1., Color::white(0.12));
        });
        let was = ui.opacity;
        ui.opacity *= smooth(turned);
        let (day, _, weekday) = day_words(&c);
        let (y, m, _) = c.date().unwrap_or((2000, 1, 1));
        on_color(ui, |ui| {
            let inside = top.shrink2(vec2(26., 20.));
            let line = |ui: &mut Ui, y: f32, h: f32, s: &str, size: f32, w: Weight, c: Color| text(ui, sub(inside, 0., y, inside.width(), h), s, size, w, c);
            line(ui, 0., 20., weekday, 14., Weight::Semibold, ink.fade(0.8));
            // The number rolls in from below.
            let n = ui.layout_text(&day, &TextStyle::new(76.).weight(Weight::Bold));
            ui.painter().text(vec2(inside.left() - 3., inside.top() + 14. + 14. * (1. - turned)), &n, ink);
            let beside = inside.left() + n.size.x + 12.;
            let month = tr(stats::MONTHS[m as usize - 1]);
            text(ui, rect(beside, inside.top() + 48., inside.right() - beside, 24.), month, 18., Weight::Bold, ink);
            text(ui, rect(beside, inside.top() + 71., inside.right() - beside, 20.), &y.to_string(), 14., Weight::Medium, ink.fade(0.8));
            if let Some(near) = soon(&c) {
                let w = ui.ctx.measure(&near, 12.5, Weight::Semibold).x + 22.;
                let b = rect(inside.right() - w, inside.top() - 2., w, 26.);
                ui.painter().fill(b, Corner::Capsule, ink.fade(0.16));
                center(ui, b, &near, 12.5, Weight::Semibold, ink)
            }
            let low = inside.height();
            let place = [Some(&c.city), evening.as_ref().map(|e| &e.country)].into_iter().flatten().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(", ");
            text_snug(ui, sub(inside, 0., low - 54., inside.width(), 32.), if c.festival { &c.title } else { &place }, 24., Weight::Bold, ink);
            let hall = if c.festival { &place } else { &c.venue };
            line(ui, low - 22., 22., hall, 14.5, Weight::Medium, ink.fade(0.85));
        });
        let inside = foot.shrink2(vec2(26., 20.));
        let gone = evening.as_ref().is_some_and(|e| e.status.starts_with("CANCEL"));
        let mut x = inside.left();
        let mut facts: Vec<(&str, String)> = Vec::new();
        if let Some(e) = evening.as_ref().filter(|e| !e.doors.is_empty() && e.doors != "00:00") {
            facts.push((tr("Doors"), e.doors.clone()))
        }
        if let Some(t) = c.time() {
            facts.push((tr("Starts"), t.into()))
        }
        for (label, value) in &facts {
            text(ui, rect(x, inside.top(), 90., 18.), label, 12., Weight::Medium, muted_color());
            text(ui, rect(x, inside.top() + 17., 90., 26.), value, 19., Weight::Bold, text_color());
            x += 88.
        }
        let status = evening.as_ref().and_then(|e| match e.status.as_str() {
            "RESCHEDULED" => Some(tr("New date")),
            "POSTPONED" => Some(tr("Postponed")),
            _ if gone => Some(tr("Cancelled")),
            _ => None,
        });
        ui.opacity *= smooth(came);
        if let Some(e) = &evening {
            // Who plays, one over the edge of the other.
            let faces: Vec<_> = e.guests.iter().filter(|g| !g.uri.is_empty()).take(4).collect();
            const FACE: f32 = 38.;
            let from = inside.right() - FACE - (faces.len().max(1) - 1) as f32 * 27.;
            for (n, g) in faces.iter().enumerate().rev() {
                let b = rect(from + n as f32 * 27., inside.top() + 2., FACE, FACE);
                let (r, h) = hit(ui, ("tour-guest", n), b, &g.name);
                let b = b.translate(vec2(0., -3. * h)).shrink(1.5 * press(ui, &r));
                self.cover(ui, b, &g.art, true, Icon::Person);
                if r.hovered {
                    tooltip(ui.ctx, r.id, b, &g.name)
                }
                if r.clicked() {
                    self.go(Route::item(&g.uri));
                    s.closing = Some(now)
                }
            }
            if let Some(status) = status {
                text(ui, rect(x, inside.top() + 20., (from - x - 8.).max(0.), 22.), status, 13., Weight::Semibold, ROSE)
            }
        }
        let b = rect(inside.left(), inside.bottom() - 42., inside.width(), 42.);
        match &evening {
            None => {
                ui.in_rect("tour-asks", Rect::from_center_size(vec2(b.left() + 12., b.center().y), Vec2::splat(18.)), |ui| ui.add(Spinner::new().size(18.)));
            }
            Some(_) if gone => text(ui, b, tr("This concert does not take place."), 13.5, Weight::Regular, muted_color()),
            Some(e) if e.offers.is_empty() => {
                if foot.height() > 150. {
                    text(ui, rect(b.left(), b.top() - 26., b.width(), 18.), tr("No tickets are sold here yet."), 12.5, Weight::Regular, muted_color())
                }
                if button(ui, "tour-page", b, tr("See on Spotify"), Some(Icon::Link), 14., Tone::Main, false) {
                    s.torn = now;
                    let page = c.uri.trim_start_matches("spotify:concert:");
                    ui.ctx.host_commands.push(HostCommand::OpenUrl(format!("https://open.spotify.com/concert/{page}")))
                }
            }
            Some(e) => {
                let shown = &e.offers[..e.offers.len().min(2)];
                let w = (b.width() - 10. * (shown.len() - 1) as f32) / shown.len() as f32;
                for (n, o) in shown.iter().enumerate() {
                    let b = sub(b, n as f32 * (w + 10.), 0., w, b.height());
                    let name = if shown.len() == 1 || o.name.is_empty() { tr("Get tickets").to_owned() } else { o.name.clone() };
                    if button(ui, ("tour-shop", n), b, &name, Some(Icon::Link), 14., Tone::Main, n == 0) {
                        s.torn = now;
                        ui.ctx.host_commands.push(HostCommand::OpenUrl(o.url.clone()))
                    }
                }
                let first = &shown[0];
                let seller = Some(first.name.clone()).filter(|n| !n.is_empty() && shown.len() == 1);
                let price = first.price.as_ref().map(|p| tf("from {price}", &[("price", &p.0)]));
                let note = [seller, price].into_iter().flatten().collect::<Vec<_>>().join(", ");
                if foot.height() > 150. {
                    text(ui, rect(b.left(), b.top() - 26., b.width(), 18.), &note, 12.5, Weight::Regular, muted_color())
                }
            }
        }
        ui.opacity = was
    }
}
