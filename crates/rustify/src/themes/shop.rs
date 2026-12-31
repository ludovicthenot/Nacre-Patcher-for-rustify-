//! The page where Rustify gets its look. It has three parts, and each says what it is about: the themes to
//! choose from, what can be changed about the one that is worn, and what holds for all of them.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub enum Tab {
    /// All themes, with the one that is worn on top.
    #[default]
    Shop,
    /// Colors, glass and shape of the theme in use.
    Mine,
    /// What no theme changes.
    Whole,
}
const TABS: [Tab; 3] = [Tab::Shop, Tab::Mine, Tab::Whole];
/// How round the large panels are.
const ROUND: f32 = 20.;
/// Where the picture of the theme in use has its words beside it instead of below.
const BESIDE: f32 = 660.;

/// The ink for something that lies on `c`.
fn ink_on(c: Color) -> Color {
    if luminance(c) > 0.3 { Color::BLACK } else { Color::WHITE }
}

impl Desk {
    pub fn themes_page(&mut self, ui: &mut Ui) {
        self.look_at_themes(ui.ctx);
        ui.spacing = 0.;
        let there = self.extra.themes;
        // Without the themes there is none to choose.
        if !there && self.themes.tab == Tab::Shop {
            self.themes.tab = Tab::Mine
        }
        page_title(ui, if there { tr("Themes") } else { tr("Appearance") });
        ui.space(6.);
        let tabs = if there { &TABS[..] } else { &TABS[1..] };
        // The second one carries the name of the theme, so nobody has to guess whose settings these are.
        let named = tf("Customize {name}", &[("name", self.worn_title())]);
        let word = |t: &Tab, long: bool| match t {
            Tab::Shop => tr("All themes"),
            Tab::Mine if long => named.as_str(),
            Tab::Mine => tr("Customize"),
            Tab::Whole => tr("Whole app"),
        };
        let w = ui.available_width();
        let widths = |ui: &mut Ui, long| tabs.iter().map(|t| ui.ctx.measure(word(t, long), 13., Weight::Semibold).x).fold(0., f32::max) + 40.;
        let mut each = widths(ui, true);
        let long = each * tabs.len() as f32 <= w;
        if !long {
            each = widths(ui, false)
        }
        let words: Vec<&str> = tabs.iter().map(|t| word(t, long)).collect();
        let mut at = tabs.iter().position(|t| *t == self.themes.tab).unwrap_or(0);
        if ui.add(segments(&mut at, &words).width((each * tabs.len() as f32).min(w))).changed() {
            self.themes.tab = tabs[at]
        }
        ui.space(18.);
        // What a tab shows comes up from a little below, once.
        let came = motion::since(ui.ctx, Id::new("themes-tab"), self.themes.tab);
        let up = motion::arrived(ui.ctx, came, 0);
        let opacity = ui.opacity;
        ui.opacity = opacity * up;
        ui.space(18. * (1. - up));
        // What is searched for in the settings hides nothing here.
        let query = std::mem::take(&mut self.v.settings_query);
        match self.themes.tab {
            Tab::Shop => self.shop(ui),
            Tab::Mine => self.own_look(ui),
            Tab::Whole => self.whole_look(ui),
        }
        self.v.settings_query = query;
        ui.opacity = opacity;
        ui.space(16.)
    }

    fn shop(&mut self, ui: &mut Ui) {
        let mut act = self.worn_card(ui);
        ui.space(30.);
        section_title(ui, tr("Choose a theme"));
        ui.space(4.);
        para(ui, tr("A theme is the whole look of Rustify. New ones come with updates."));
        ui.space(16.);
        act = self.theme_cards(ui).or(act);
        if let Some((theme, act)) = act {
            self.theme_pressed(ui.ctx, &theme, act)
        }
        ui.space(34.);
        self.suggest_theme(ui)
    }

    /// The theme in use, large, with the two things one does with it and its colors.
    fn worn_card(&mut self, ui: &mut Ui) -> Option<(Rc<Theme>, Act)> {
        let theme = self.themes.find(self.extra.worn())?.clone();
        let (state, facts) = (self.themes.state(&theme, &theme.id), self.themes.facts(&theme));
        let (colors, skin) = (self.themes.colors(&theme), theme.base.unwrap_or_default());
        let picked = self.themes.find(self.extra.color_theme().unwrap_or("")).cloned();
        // It wears the colors that were chosen for it.
        let shown = picked.filter(|t| !t.id.is_empty()).map_or(colors, |c| self.themes.colors(&c).colors_only().over(colors));
        let about = if is_ours(&theme.id) { tr(&theme.about) } else { &theme.about };
        const PAD: f32 = 18.;
        let w = ui.available_width();
        let beside = w >= BESIDE;
        let wide = if beside { (w * 0.38).clamp(280., 440.) } else { w - 2. * PAD };
        let high = wide * SHAPE;
        let room = if beside { w - wide - 3. * PAD - 6. } else { w - 2. * PAD };
        let about = clamp(ui, about, 14., Weight::Regular, room.min(560.), if beside { 3 } else { 4 });
        // From the line above the name to the dots with the colors.
        let tall = 22. + 36. + 24. + 12. + about.size.y + 18. + 36. + 18. + 30.;
        let a = row(ui, if beside { high.max(tall) } else { high + 16. + tall } + 2. * PAD);

        let came = motion::since(ui.ctx, Id::new("worn-came"), &theme.id);
        let t = css::resolve_in(shown, skin);
        let accent = t.accent.unwrap_or(ACCENT);
        surface(ui, a, ROUND, 0.);
        let mut p = ui.painter();
        p.gradient(a, ROUND, accent.fade(0.20), accent.fade(0.02), vec2(1., 0.5));
        p.stroke(a, ROUND, 1., Color::white(0.08));
        drop(p);

        let opacity = ui.opacity;
        let pic = sub(a, PAD, if beside { (a.height() - high) * 0.5 } else { PAD }, wide, high);
        let up = motion::arrived(ui.ctx, came, 0);
        let (r, h) = hit(ui, "worn-picture", pic, &tf("About “{name}”", &[("name", theme.title())]));
        let mut act = r.clicked().then_some(Act::Open);
        // It lives below the pointer, and a moment after it was put on.
        let fresh = ui.ctx.time - came < 4. && !ui.ctx.theme.reduce_motion;
        let life = ui.ctx.animate_bool(r.id.with("life"), fresh || self.over(ui, pic), Tuning::SMOOTH).clamp(0., 1.);
        let song = motion::plays(ui, r.id, life);
        let b = pic.shrink(1.5 * press(ui, &r) + 10. * (1. - up)).translate(vec2(0., -2. * h));
        ui.opacity = opacity * up;
        ui.painter().shadow(b, 12., 26., Color::black(0.34));
        miniature::draw(ui, b, shown, skin, song, life);
        ui.painter().stroke(b, 10., 1., Color::white(0.14));

        let x = if beside { pic.right() + PAD + 6. } else { a.left() + PAD };
        let mut y = if beside { a.top() + (a.height() - tall) * 0.5 } else { pic.bottom() + 16. };
        // The lines come one after the other.
        let mut n = 0;
        let mut line = |ui: &mut Ui, high: f32, gap: f32| {
            n += 1;
            let up = motion::arrived(ui.ctx, came, 2 * n);
            ui.opacity = opacity * up;
            let b = rect(x + 14. * (1. - up), y, room, high);
            y += high + gap;
            b
        };
        let b = line(ui, 22., 0.);
        let c = vec2(b.left() + 8., b.center().y);
        ui.painter().fill(Rect::from_center_size(c, Vec2::splat(16.)), Corner::Capsule, accent);
        ui.painter().icon(c, 10., Icon::Check, ink_on(accent));
        text(ui, sub(b, 23., 0., room - 23., 22.), tr("In use"), 13., Weight::Semibold, muted_color());

        let b = line(ui, 36., 0.);
        let name = theme.title();
        let long = ui.ctx.measure(name, 26., Weight::Bold).x;
        text(ui, sub(b, 0., 0., room - 100., 36.), name, 26., Weight::Bold, text_color());
        self.mark_of(ui, &theme, b.min + vec2(long.min(room - 100.) + 14., 7.));
        let b = line(ui, 24., 12.);
        self.theme_author(ui, b, &theme, state, &facts, 13.5);
        let b = line(ui, about.size.y, 18.);
        ui.painter().text(b.min, &about, muted_color());

        let b = line(ui, 36., 18.);
        let mut x = 0.;
        for (label, i, does) in [("Customize", Icon::Sliders, Act::Adjust), ("Details", Icon::Eye, Act::Open)] {
            let wide = button_width(ui, tr(label), 14., 51., 0.);
            if pill(ui, ("worn", label), sub(b, x, 0., wide.min(room - x), 36.), tr(label), Some(i), x == 0.) {
                act = Some(does)
            }
            x += wide + 8.
        }
        let b = line(ui, 30., 0.);
        let color = self.color_dots(ui, b);
        ui.opacity = opacity;
        color.or(act.map(|a| (theme, a)))
    }
    /// The first colors there are, each as a dot of itself. One press changes them.
    fn color_dots(&mut self, ui: &mut Ui, a: Rect) -> Option<(Rc<Theme>, Act)> {
        let label = tr("Colors|theme");
        let mut x = ui.ctx.measure(label, 13., Weight::Medium).x + 14.;
        text(ui, sub(a, 0., 0., x, 30.), label, 13., Weight::Medium, muted_color());
        let all = tr("All colors");
        let last = button_width(ui, all, 13., 26., 0.);
        const STEP: f32 = 34.;
        let mut act = None;
        let chosen = self.extra.color_theme().unwrap_or("").to_owned();
        let worn = self.themes.find(self.extra.worn()).cloned().unwrap_or_default();
        let count = (((a.width() - x - last - 8.) / STEP).floor().max(1.) as usize).min(9);
        let themes: Vec<_> = self.themes.listed().into_iter().filter(|t| t.fits()).take(count).collect();
        for theme in themes {
            let own = if theme.id.is_empty() { if is_ours(&worn.id) { worn.colors } else { CustomTheme::default() } } else { self.themes.colors(&theme) };
            let t = css::resolve(own);
            let on = theme.id == chosen;
            let b = sub(a, x, 1., 28., 28.);
            let (r, h) = hit(ui, ("dot", &theme.id), b, theme.title());
            if let Some(node) = ui.ctx.access_edit(r.id) {
                node.role = rust_glass::accessibility::Role::RadioButton;
                node.toggled(on);
            }
            let k = ui.ctx.animate_bool(r.id.with("on"), on, Tuning::SNAP).clamp(0., 1.);
            let c = b.center();
            let side = 22. + 2. * h - 3. * press(ui, &r);
            let top = t.bg_top.unwrap_or(css::USUAL_BG[0]);
            let bottom = if css::spotify() { top } else { t.bg_bottom.unwrap_or(css::USUAL_BG[1]) };
            let accent = t.accent.unwrap_or(ACCENT);
            let dot = Rect::from_center_size(c, Vec2::splat(side));
            let mut p = ui.painter();
            p.gradient(dot, Corner::Capsule, top.lerp(accent, 0.25), bottom, vec2(0.4, 1.));
            p.stroke(dot, Corner::Capsule, 1., Color::white(0.24));
            p.fill(Rect::from_center_size(c, Vec2::splat(9. + 2. * h)), Corner::Capsule, accent);
            p.stroke(Rect::from_center_size(c, Vec2::splat(22. + 6. * k)), Corner::Capsule, 1.8, text_color().fade(k));
            drop(p);
            if r.hovered {
                tooltip(ui.ctx, r.id, b, theme.title())
            }
            if r.clicked() && !on {
                act = Some((theme.clone(), Act::Use))
            }
            x += STEP
        }
        if chip(ui, "all-colors", sub(a, x + 6., 1., last.min(a.width() - x - 6.), 28.), all, 13., false) {
            (self.themes.tab, self.themes.from_top) = (Tab::Mine, true)
        }
        act
    }
    /// The badge that says who made a theme, if it is one that comes with the app. Returns how wide it is.
    fn mark_of(&mut self, ui: &mut Ui, theme: &Theme, at: Vec2) -> f32 {
        if theme.is_official() {
            official_mark(ui, at)
        } else if is_ours(&theme.id) {
            self.patcher_mark(ui, &theme.id, at)
        } else {
            0.
        }
    }

    /// A theme among others. A press on its picture leads to its page, and the button below puts it on.
    pub(super) fn theme_card(&mut self, ui: &mut Ui, a: Rect, theme: &Theme) -> Option<Act> {
        let (state, facts) = (self.themes.state(theme, self.in_use(theme)), self.themes.facts(theme));
        let (colors, skin) = (self.themes.colors(theme), theme.base.unwrap_or_default());
        let name = theme.title();
        let pic = sub(a, 0., 0., a.width(), a.width() * SHAPE);
        let (r, h) = hit_line(ui, ("theme", &theme.id), pic, name);
        let mut act = r.clicked().then_some(Act::Open);
        let t = ui.ctx.animate_bool(r.id.with("on"), state.on, Tuning::SNAP).clamp(0., 1.);
        let opacity = ui.opacity;
        if state.ahead {
            ui.opacity *= 0.45
        }
        let b = pic.shrink(1.5 * press(ui, &r));
        let life = ui.ctx.animate_bool(r.id.with("life"), self.over(ui, pic), Tuning::SMOOTH).clamp(0., 1.);
        let song = motion::plays(ui, r.id, life);
        // One's own has no pictures, so it is drawn. Those that come with the app live.
        match facts.pictures.first().filter(|_| !state.own && !state.fixed) {
            Some(url) => self.photo(ui, b, 10., url, false, |ui| miniature::draw(ui, b, colors, skin, song, life)),
            None => miniature::draw(ui, b, colors, skin, song, life),
        }
        let accent = css::resolve_in(colors, skin).accent.unwrap_or(ACCENT);
        ui.painter().stroke(b, 10., 1., Color::white(0.1));
        let out = 9. * (1. - t.max(h));
        ui.painter().stroke(b.expand(3. + out), 13. + out, 2., accent.fade(t.max(0.45 * h)));
        if t > 0.01 {
            let pop = ui.ctx.animate_bool(r.id.with("mark"), state.on, Tuning::PRESS).max(0.);
            let c = Rect::from_center_size(vec2(b.right() - 16., b.top() + 16.), Vec2::splat(20. * pop));
            ui.painter().fill(c, Corner::Capsule, accent);
            ui.painter().icon(c.center(), 12. * pop, Icon::Check, ink_on(accent))
        }
        // What a press on the picture does comes up below the pointer.
        if h > 0.01 {
            let word = tr("Details");
            let wide = ui.ctx.measure(word, 13., Weight::Semibold).x + 46.;
            let c = Rect::from_center_size(vec2(b.center().x, b.bottom() - 26. + 12. * (1. - h)), vec2(wide, 30.));
            ui.opacity *= h;
            ui.painter().fill(c, Corner::Capsule, Color::black(0.72));
            ui.painter().stroke(c, Corner::Capsule, 1., Color::white(0.16));
            touch::nav_icon(ui, r.id, r.hovered, vec2(c.left() + 19., c.center().y), 16., Icon::Eye, Color::WHITE);
            draw_text(ui, sub(c, 33., 0., wide - 40., 30.), word, 13., Weight::Semibold, Color::WHITE, false);
            ui.opacity = opacity
        }

        let y = pic.height() + 11.;
        let mut room = a.width() - 4.;
        if !state.ahead {
            let (word, label, does) = if state.old {
                (tr("Update"), tf("Update “{name}”", &[("name", name)]), Act::Update)
            } else if state.on {
                (tr("Customize"), tf("Customize {name}", &[("name", name)]), Act::Adjust)
            } else {
                (tr("Use"), tf("Use “{name}”", &[("name", name)]), Act::Use)
            };
            let wide = button_width(ui, word, 13., 30., 74.);
            // It takes its new width while the word changes.
            let wide = ui.ctx.animate(r.id.with("wide"), wide, Tuning::new(0.3, 1.));
            let c = sub(a, a.width() - wide, y + 3., wide, 32.);
            let (r, h) = hit(ui, ("wear", &theme.id), c, &label);
            let gel = PressEffect::update(ui.ctx, &r, 1.);
            let mut p = ui.painter();
            let corner = button_corner(gel.rect.height());
            p.fill(gel.rect, corner, Color::white(0.12 + 0.07 * h).lerp(accent.fade(0.24 + 0.12 * h), t));
            p.stroke(gel.rect, corner, 1., Color::white(0.08).lerp(accent.fade(0.5), t));
            drop(p);
            button_words(ui, c.expand2(vec2(4., 0.)), &gel, word, None, 13., Weight::Semibold, text_color());
            if r.clicked() {
                act = Some(does)
            }
            room -= wide + 12.
        }
        // The badge stands beside the name, or at the end of the line below where that is too narrow.
        let long = ui.ctx.measure(name, 14.5, Weight::Semibold).x;
        let badge = if theme.is_official() { ui.ctx.measure(tr("Official"), 12., Weight::Semibold).x + 34. } else { ui.ctx.measure(tr("Patcher"), 12., Weight::Semibold).x + 36. };
        let fits = long + 10. + badge <= room;
        text(ui, sub(a, 2., y, room, 20.), name, 14.5, Weight::Semibold, WHITE);
        let by = self.theme_author(ui, sub(a, 2., y + 21., room, 18.), theme, state, &facts, 12.5);
        if fits {
            self.mark_of(ui, theme, a.min + vec2(12. + long, y - 2.));
        } else if by + 8. + badge <= room {
            self.mark_of(ui, theme, a.min + vec2(10. + by, y + 18.));
        }
        ui.opacity = opacity;
        act
    }

    /// Everything that belongs to the theme in use, and to no other.
    fn own_look(&mut self, ui: &mut Ui) {
        self.whose(ui);
        ui.space(28.);
        if self.extra.themes {
            self.colors_of_theme(ui);
            ui.space(30.)
        }
        let shape = |d: &mut Self, ui: &mut Ui| {
            ui.spacing = 8.;
            d.shape_editor(ui, d.extra.skin.unwrap_or_default())
        };
        // A theme that draws its own background has nothing to stand beside the shape.
        if css::solid() {
            shape(self, ui);
            ui.space(16.);
            return self.ground_of_theme(ui);
        }
        two_columns(ui, "own-look", self, Self::ground_of_theme, shape)
    }
    /// Says which theme is changed here, and leads to the others.
    fn whose(&mut self, ui: &mut Ui) {
        let Some(theme) = self.themes.find(self.extra.worn()).cloned() else { return };
        let (colors, skin) = (self.themes.colors(&theme), theme.base.unwrap_or_default());
        let picked = self.themes.find(self.extra.color_theme().unwrap_or("")).filter(|t| !t.id.is_empty()).cloned();
        let shown = picked.as_ref().map_or(colors, |c| self.themes.colors(c).colors_only().over(colors));
        let name = theme.title();
        let there = self.extra.themes;
        let mut ways = Vec::new();
        if there {
            ways.push(("Change theme", Icon::Palette))
        }
        if self.extra.theme_changed() {
            ways.push(("Reset theme settings", Icon::Undo))
        }
        let w = ui.available_width();
        let widths: Vec<f32> = ways.iter().map(|(s, _)| button_width(ui, tr(s), 14., 51., 0.)).collect();
        let taken = widths.iter().map(|w| w + 8.).sum::<f32>();
        const PIC: Vec2 = vec2(152., 95.);
        let one = w - PIC.x - 46. - taken > 250.;
        let room = w - PIC.x - 46. - if one { taken + 12. } else { 0. };
        let about = ui.layout_text(tr("What you change here belongs to this theme only. Every other theme keeps its own settings."), &TextStyle::new(13.5).wrap(room));
        let words = 28. + 5. + about.size.y;
        let top = words.max(PIC.y) + 28.;
        let lines = flow(&widths, 8., w - 28.);
        let more = lines.last().map_or(0., |l| (l.1 + 1) as f32 * 44.) + 6.;
        let a = row(ui, if one || ways.is_empty() { top } else { top + more });
        let accent = css::resolve_in(shown, skin).accent.unwrap_or(ACCENT);
        surface(ui, a, ROUND, 0.);
        ui.painter().gradient(a, ROUND, accent.fade(0.16), accent.fade(0.02), vec2(1., 0.4));
        let pic = sub(a, 14., (top - PIC.y) * 0.5, PIC.x, PIC.y);
        let r = ui.ctx.interact(ui.make_id("whose-picture"), pic, ui.clip, ui.layer, Sense::Hover);
        let life = ui.ctx.animate_bool(r.id.with("life"), r.hovered, Tuning::SMOOTH).clamp(0., 1.);
        let song = motion::plays(ui, r.id, life);
        miniature::draw(ui, pic, shown, skin, song, life);
        ui.painter().stroke(pic, 10., 1., Color::white(0.14));
        let y = (top - words) * 0.5;
        let b = sub(a, PIC.x + 32., y, room, 28.);
        let long = ui.ctx.measure(name, 20., Weight::Bold).x;
        text(ui, b, name, 20., Weight::Bold, text_color());
        if long + 110. < room {
            self.mark_of(ui, &theme, b.min + vec2(long + 12., 3.));
        }
        ui.painter().text(vec2(b.left(), b.bottom() + 5.), &about, muted_color());
        let mut x = w - taken - 6.;
        for (n, (label, i)) in ways.into_iter().enumerate() {
            let b = if one { sub(a, x, (top - 36.) * 0.5, widths[n], 36.) } else { sub(a, 14. + lines[n].0, top + lines[n].1 as f32 * 44. - 2., widths[n].min(w - 28.), 36.) };
            x += widths[n] + 8.;
            if pill(ui, label, b, tr(label), Some(i), false) {
                if label == "Change theme" {
                    (self.themes.tab, self.themes.from_top) = (Tab::Shop, true)
                } else {
                    self.extra.reset_theme();
                    self.dress(ui.ctx);
                    self.save()
                }
            }
        }
    }
    fn colors_of_theme(&mut self, ui: &mut Ui) {
        self.color_filter(ui);
        ui.space(4.);
        para(ui, tr("They change the colors of this theme and leave everything else as it is."));
        ui.space(14.);
        if let Some((theme, act)) = self.color_cards(ui) {
            self.theme_pressed(ui.ctx, &theme, act)
        }
        self.gallery_state(ui)
    }
    /// What lies behind the pages of the theme, and the colors of single elements.
    fn ground_of_theme(&mut self, ui: &mut Ui) {
        ui.spacing = 8.;
        if !css::solid() {
            section_title(ui, match self.extra.skin.unwrap_or_default() {
                Skin::Spotify => tr("Background"),
                _ => tr("Background and glass"),
            });
            self.theme_settings(ui)
        }
        if self.extra.themes {
            self.color_settings(ui, "")
        }
    }

    /// What no theme changes.
    fn whole_look(&mut self, ui: &mut Ui) {
        ui.spacing = 8.;
        para(ui, tr("This stays the same, whichever theme you use."));
        ui.space(6.);
        if icons::TO_CHOOSE {
            self.app_icon(ui)
        }
        ui.space(20.);
        let size = |d: &mut Self, ui: &mut Ui| {
            section_title(ui, tr("Size and covers"));
            d.look_of_all(ui)
        };
        two_columns(ui, "whole-look", self, size, |d, ui| {
            section_title(ui, tr("Performance"));
            d.performance(ui)
        });
        ui.space(24.);
        section_title(ui, "Custom CSS");
        para(ui, tr("With Custom CSS you change colors, corners and sizes for yourself. It lies over every theme and stays on this computer."));
        ui.space(2.);
        self.own_style(ui, "")
    }
}
