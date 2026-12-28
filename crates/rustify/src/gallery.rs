//! The page with every design of the progress bar, each one alive.
use super::*;
use look::smooth;

const TILE: f32 = 142.;
const GAP: f32 = 12.;

impl Desk {
    /// The design in use, on the page of Nacre Patcher. Leads to all others.
    pub fn bar_card(&mut self, ui: &mut Ui) {
        let a = row(ui, 136.);
        let shape = self.extra.bar.shape.min(meter::names().len() - 1);
        let button = tr("All designs");
        let w = ui.ctx.measure(button, 14., Weight::Semibold).x + 51.;
        let b = rect(a.right() - w - 16., a.top() + 15., w, 36.);
        let over = ui.ctx.input.pointer.is_some_and(|p| b.contains(p));
        let (r, h) = hit(ui, "bar-card", a, button);
        ui.painter().fill(a, look::TILE, Color::white(0.044 + 0.03 * h));
        text(ui, sub(a, 18., 12., a.width() - w - 50., 20.), tr("Design"), 13., Weight::Medium, look::FAINT);
        text(ui, sub(a, 18., 31., a.width() - w - 50., 26.), meter::names()[shape], 18., Weight::Bold, WHITE);
        self.try_bar(ui, "bar-card", rect(a.left() + 22., a.top() + 94., a.width() - 44., 3.8), a, shape, r.hovered && !over);
        let open = pill(ui, "bar-designs", b, button, Some(Icon::Sparkles), false);
        if open || r.clicked() {
            self.v.next_transition = Some(Transition::SlideX(1.));
            self.go(Route::Bars);
        }
    }

    /// A live bar whose cursor goes to the pointer while it is `over`.
    pub fn try_bar(&mut self, ui: &mut Ui, key: &str, track: Rect, area: Rect, shape: usize, over: bool) {
        // Nothing to see in a window that is being minimized.
        if track.width() < 8. {
            return;
        }
        // The bars at rest move 60 times a second, all in the same frame. The
        // ones in between only draw what the pointer touches.
        let id = ui.make_id((key, "picture"));
        let now = ui.ctx.time;
        let seen = ui.ctx.try_get::<(meter::Shape, f64)>(id);
        let picture = match seen {
            Some((picture, tick)) if !over && tick == (now * 60.).floor() => picture,
            _ => {
                let picture = self.v.beat.meter.sample();
                ui.ctx.set(id, (picture, (now * 60.).floor()));
                picture
            }
        };
        let mut look = self.bar_look(ui.ctx, 16.);
        look.style.shape = shape;
        look.room = 40.;
        look.before = meter::turning(ui.ctx, ui.make_id((key, "turning")), shape);
        let rest = track.left() + track.width() * 0.6;
        let goal = match ui.ctx.input.pointer {
            Some(p) if over && area.contains(p) => p.x.clamp(track.left(), track.right()),
            _ => rest,
        } - track.left();
        let px = ui.ctx.animate(ui.make_id((key, "px")), goal, Tuning::new(0.26, 0.9));
        let behind = ui.ctx.animate(ui.make_id((key, "lag")), px, Tuning::new(0.34, 0.6));
        look.pull = (px - behind).clamp(-46., 46.);
        look.near = ui.ctx.animate_bool(ui.make_id((key, "near")), over, Tuning::new(0.2, 1.)).clamp(0., 1.);
        let px = track.left() + px.clamp(0., track.width());
        look.draw(&mut ui.painter(), track, px, 0., &picture);
    }

    pub fn bar_gallery(&mut self, ui: &mut Ui) {
        if action(ui, tr("Back"), Icon::ChevronLeft, false) {
            if self.v.past.last() == Some(&Route::Nacre) {
                self.history_back();
            } else {
                self.v.next_transition = Some(Transition::SlideX(-1.));
                self.go(Route::Nacre);
            }
        }
        page_title(ui, tr("Progress bars"));
        para(ui, tr("Move the pointer over a bar to try it, and click to use it."));
        ui.space(4.);

        let names = meter::names();
        let still = self.extra.reduce || ui.ctx.theme.reduce_motion;
        let age = look::entrance(ui.ctx, "bar-gallery");
        let columns = if ui.available_width() < 560. { 1 } else { 2 };
        let lines = names.len().div_ceil(columns);
        let all = row(ui, lines as f32 * (TILE + GAP) - GAP);
        let step = vec2((all.width() + GAP) / columns as f32, TILE + GAP);
        let place = |i: usize| vec2((i % columns) as f32 * step.x, (i / columns) as f32 * step.y);
        let size = vec2(step.x - GAP, TILE);
        let chosen = self.extra.bar.shape.min(names.len() - 1);
        let page = ui.opacity;
        for (i, name) in names.into_iter().enumerate() {
            // The tiles come up one after the other.
            let come = if still { 1. } else { look::ease_out((age - 0.04 * i as f32) / 0.5) };
            if come < 1. {
                ui.ctx.request_repaint();
            }
            let min = all.min + place(i) + vec2(0., 26. * (1. - come));
            let a = Rect { min, max: min + size };
            if !a.intersects(&ui.clip) {
                continue;
            }
            ui.opacity = page * smooth(come * 1.5);
            let (r, h) = hit(ui, ("bar-design", i), a, name);
            let d = press(ui, &r);
            let on = ui.ctx.animate_bool(r.id.with("on"), i == chosen, Tuning::new(0.3, 1.)).clamp(0., 1.);
            let b = a.shrink(2. * d);
            ui.painter().fill(b, look::TILE, Color::white(0.044 + 0.035 * h + 0.03 * on));
            let track = rect(a.left() + 26., a.top() + 64., a.width() - 52., 3.8);
            self.try_bar(ui, name, track, a, i, r.hovered);
            text(ui, sub(b, 22., TILE - 40., b.width() - 70., 26.), name, 15.5, Weight::Semibold, MUTED.lerp(WHITE, h.max(on)));
            if on > 0.01 {
                // The tick lands with a little swing.
                let age = look::since_click(ui.ctx, &r);
                let k = on * look::pop(ui.ctx, age, 0.3);
                let c = vec2(b.right() - 30., b.bottom() - 27.);
                let mut p = ui.painter();
                p.fill(Rect::from_center_size(c, vec2(22., 22.) * k), Corner::Capsule, accent_color());
                p.icon(c, 14. * k, Icon::Check, ink_color());
            }
            if r.clicked() && i != chosen {
                self.extra.bar.shape = i;
                self.v.beat.meter.ripple(0.9, 0.5);
            }
        }
        ui.opacity = page * smooth(age * 3. - 0.6).max(if still { 1. } else { 0. });
        let id = ui.make_id("bar-design-ring");
        let goal = place(chosen);
        let mut part = |key: &str, v: f32| ui.ctx.animate(id.with(key), v, Tuning::new(0.38, 0.86));
        let at = vec2(part("x", goal.x), part("y", goal.y));
        let ring = Rect { min: all.min + at, max: all.min + at + size };
        ui.painter().stroke(ring, look::TILE, 1.8, accent_color());
        ui.opacity = page;
    }
}
