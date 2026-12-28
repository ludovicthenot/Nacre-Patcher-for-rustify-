//! The choice between the two versions of the interface, on the first start and in Settings.
use super::*;
use crate::css::CustomTheme;
use rust_glass::accessibility::Role;

/// Width of one of the versions in `w`.
fn card_width(w: f32) -> f32 {
    let n = Skin::ALL.len() as f32;
    (w - 16. * (n - 1.)) / n
}
/// How tall [`cards`] are when they get `w`.
pub fn cards_height(w: f32) -> f32 {
    (card_width(w) - 24.) * 0.6 + 106.
}
/// All versions next to each other. Returns the one that was pressed.
pub fn cards(ui: &mut Ui, a: Rect, on: Option<Skin>) -> Option<Skin> {
    let w = card_width(a.width());
    let mut picked = None;
    let came = ui.make_id("came");
    let came = motion::since(ui.ctx, came, ());
    for (n, (skin, name)) in Skin::ALL.into_iter().enumerate() {
        let b = sub(a, n as f32 * (w + 16.), 0., w, a.height());
        let what = match skin {
            Skin::Spotify => tr("Looks like the desktop app. Lightest on the GPU."),
            Skin::Glass => tr("Blurred glass over the artwork."),
            Skin::Apple => tr("Looks like Music on a Mac."),
        };
        let (r, h) = hit_line(ui, ("skin", n), b, name);
        if let Some(node) = ui.ctx.access_edit(r.id) {
            node.label = format!("{name}. {what}");
            // Nothing is chosen on the first start.
            if on.is_some() {
                node.role = Role::RadioButton;
                node.toggled(on == Some(skin));
            }
        }
        let t = ui.ctx.animate_bool(r.id.with("on"), on == Some(skin), Tuning::SNAP);
        // One after the other, from a little below. What takes the press is there from the start.
        let up = motion::arrived(ui.ctx, came + 0.1, n * 3);
        let opacity = ui.opacity;
        ui.opacity *= up;
        let song = motion::plays(ui, r.id, h);
        let lift = h * 3. - 2. * press(ui, &r);
        let b = b.translate(vec2(0., 26. * (1. - up) - lift));
        ui.painter().fill(b, 12., Color::white(0.06 + 0.05 * h));
        ui.painter().stroke(b, 12., 2., accent_color().fade(t.max(h * 0.5)));
        let pic = sub(b, 12., 12., w - 24., (w - 24.) * 0.6);
        miniature::draw(ui, pic, CustomTheme::default(), skin, song, h);
        text(ui, sub(b, 14., pic.height() + 20., w - 28., 24.), name, 16., Weight::Bold, WHITE);
        let l = clamp(ui, what, 13., Weight::Regular, w - 28., 3);
        ui.painter().text(vec2(b.left() + 14., pic.bottom() + 34.), &l, muted_color());
        ui.opacity = opacity;
        if r.clicked() {
            picked = Some(skin);
            motion::load(ui.ctx, name, Color::hex(0x131316), ACCENT)
        }
    }
    picked
}
/// The first thing a new listener sees. What was chosen comes back once the loading covers the window.
pub fn choose(ctx: &mut Context) -> Option<Skin> {
    let id = Id::new("chosen-skin");
    let mut chosen: Option<Skin> = ctx.try_get(id).flatten();
    let picked = ask(ctx);
    chosen = chosen.or(picked);
    let done = chosen.filter(|_| motion::covered(ctx));
    ctx.set(id, chosen.filter(|_| done.is_none()));
    done
}
fn ask(ctx: &mut Context) -> Option<Skin> {
    let s = ctx.screen;
    let w = (s.width() - 64.).min(1040.);
    let h = cards_height(w);
    let area = Rect::from_center_size(s.center(), vec2(w, h + 104.));
    region(ctx, "choose-skin", area, |ui| {
        let (title, note) = (tr("How should Rustify look?"), tr("You can switch at any time on the Themes page."));
        let came = ui.make_id("came");
        let came = motion::since(ui.ctx, came, ());
        let up = motion::arrived(ui.ctx, came, 0);
        let opacity = ui.opacity;
        ui.opacity *= up;
        let (a, b) = (sub(area, 0., 14. * (1. - up), w, 44.), sub(area, 0., 48. + 14. * (1. - up), w, 24.));
        mark_heading(ui, a, title);
        center_snug(ui, a, title, 32., Weight::Bold, WHITE);
        if let Some(n) = ui.access(ui.make_id("note"), Role::Label, b) {
            n.label(note);
        }
        center_snug(ui, b, note, 15., Weight::Regular, MUTED);
        ui.opacity = opacity;
        cards(ui, sub(area, 0., 104., w, h), None)
    })
}
/// Remembers the choice of somebody who has not signed in yet. Afterwards [`Desk::save`] does.
pub fn store(skin: Skin) {
    store_to(&user_data::data_dir().join("interface.json"), skin)
}

fn store_to(path: &std::path::Path, skin: Skin) {
    let old = user_data::read_settings(path);
    let mut all = old.as_ref().and_then(|b| serde_json::from_slice::<serde_json::Map<_, _>>(b).ok()).unwrap_or_else(|| {
        // What cannot be read is kept, like [`Desk::new`] does.
        if old.is_some() {
            let _ = std::fs::copy(path, path.with_extension("json.bak"));
        }
        Default::default()
    });
    all.insert("skin".into(), serde_json::json!(skin));
    let _ = user_data::write_settings(path, serde_json::Value::Object(all).to_string().as_bytes());
}

impl Desk {
    pub fn set_skin(&mut self, ctx: &mut Context, skin: Skin) {
        self.use_theme_named(ctx, themes::official(skin))
    }
    /// Switches everything of [`Extras::themes`] on or off.
    pub fn allow_themes(&mut self, ctx: &mut Context, on: bool) {
        let skin = self.extra.skin;
        if on {
            self.extra.with_themes()
        } else {
            self.extra.themes = false;
            self.extra.without_themes()
        }
        if !on {
            for way in [&mut self.v.past, &mut self.v.forward] {
                way.retain(|r| !matches!(r, Route::Theme(_)))
            }
        }
        css::set_colors(self.extra.palette().copied().unwrap_or_default());
        css::set_backdrop(self.extra.theme_choice("background") == "From the theme", true);
        if self.extra.skin != skin {
            self.show_skin(ctx, self.extra.skin.unwrap_or_default())
        }
        self.dress(ctx);
        self.save()
    }
    pub fn show_skin(&mut self, ctx: &mut Context, skin: Skin) {
        self.extra.skin = Some(skin);
        css::set_skin(skin);
        css::set_colors(self.extra.palette().copied().unwrap_or_default());
        fonts(ctx, skin);
        self.look = Look::of(skin);
        self.look.apply(ctx);
        if apple::Place::of(&self.route).is_some() {
            // Only that version has these pages.
            self.switch(Route::home())
        }
        // Only one of the two keeps blurred covers.
        self.art.clear(ctx);
        ctx.close_popups();
        // The page this was chosen on would vanish under them.
        if self.v.pane == Pane::Lyrics {
            self.v.pane = Pane::None
        }
        ctx.request_repaint()
    }
}

#[test]
fn themes_that_are_switched_off_come_back_as_they_were() {
    let mut e = Extras { skin: Some(Skin::Glass), custom: Some("orbit".into()), ..Default::default() };
    e.set_color_theme(Some("nord"));
    let red = css::ThemeColors { accent: Some(0xff0000), ..Default::default() };
    e.palettes.insert("orbit".into(), red);
    e.without_themes();
    assert!(e.skin == Some(Skin::Glass) && e.custom.is_none() && e.theme_colors.is_empty() && e.palettes.is_empty());
    // The next start finds nothing to put away and keeps what there is.
    e.without_themes();
    e.with_themes();
    assert!(e.themes && e.worn() == "orbit" && e.color_theme() == Some("nord") && e.palettes.get("orbit") == Some(&red));
    e.without_themes();
    assert_eq!(e.worn(), "orbit", "they are wanted now");
    // The look of Nacre itself is nothing to put away.
    let mut e = Extras { skin: Some(Skin::Glass), ..Default::default() };
    e.without_themes();
    assert!(e.worn_before.is_none());
}
