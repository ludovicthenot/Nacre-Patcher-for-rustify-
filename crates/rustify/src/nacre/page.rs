//! The page of Nacre Patcher: who it is, what it changes, and who makes it.
use super::*;
use look::smooth;
use rust_glass::{geometry::lerp, text::TextAlign};

/// Text in the middle of the page is easier to read when its lines are short.
const MEASURE: f32 = 580.;
const GAP: f32 = 12.;
/// Height of the little scene at the top of an effect.
const SCENE: f32 = 104.;

/// A paragraph in the middle, laid out.
struct Lines(std::rc::Rc<rust_glass::text::TextLayout>, f32);
fn lines(ui: &mut Ui, s: &str, size: f32, weight: Weight, w: f32) -> Lines {
    Lines(ui.layout_text(s, &TextStyle::new(size).weight(weight).wrap(w).align(TextAlign::Center)), w)
}
impl Lines {
    fn tall(&self) -> f32 {
        self.0.size.y
    }
    /// Draws it below `y` around the middle of `a`, and returns where it ends.
    fn draw(&self, ui: &mut Ui, a: Rect, y: f32, c: Color) -> f32 {
        ui.painter().text(vec2((a.center().x - self.1 * 0.5).round(), y.round()), &self.0, c);
        y + self.tall()
    }
}

/// A surface that takes a little of the color of the app while what it holds is on.
fn lit(ui: &mut Ui, a: Rect, corner: f32, on: f32) {
    let theme = css::active();
    let rest = theme.surface_bg.map_or(Color::white(0.05), |c| c.fade(0.5)).fade(theme.surface_opacity.unwrap_or(1.));
    let accent = accent_color();
    let mut p = ui.painter();
    p.fill(a, corner, rest);
    p.gradient(a, corner, accent.fade(0.20 * on), accent.fade(0.05 * on), vec2(0.6, 1.));
    p.stroke(a, corner, 1., Color::white(0.07).lerp(accent.fade(0.36), on))
}
/// The sign of a setting: grey glass when it is off, the color of the app when it is on. It acts when the
/// setting is switched on, `age` seconds ago.
fn sign(ui: &mut Ui, id: Id, c: Vec2, i: Icon, on: f32, age: f32) {
    let b = Rect::from_center_size(c, Vec2::splat(44.));
    let accent = accent_color();
    let ink = if accent.luma() > 0.5 { Color::black(0.86) } else { WHITE };
    ui.painter().fill(b, 14., Color::white(0.09).lerp(accent, on));
    gesture::alive(ui, id, false, age, b.center(), 22., i, muted_color().lerp(ink, on))
}

/// The four effects, as they are drawn in their little scenes.
#[derive(Clone, Copy, PartialEq)]
enum Scene {
    Opening,
    Covers,
    Lyrics,
    Light,
}
/// One turn of a scene. It ends as it began, and that is also how it looks at rest.
fn scene(p: &mut rust_glass::Painter, a: Rect, what: Scene, t: f32) {
    use std::f32::consts::{PI, TAU};
    let accent = accent_color();
    let c = a.center();
    match what {
        Scene::Opening => {
            let far = 7. + 32. * (PI * t).sin();
            for (n, hue) in [ROSE, SKY, MINT].into_iter().enumerate() {
                let angle = TAU * (n as f32 / 3. + smooth(t)) - 0.6;
                let at = c + vec2(angle.cos(), angle.sin()) * far;
                p.shadow(Rect::from_center_size(at, Vec2::splat(26.)), Corner::Capsule, 14., hue.fade(0.55));
                p.fill(Rect::from_center_size(at, Vec2::splat(20.)), Corner::Capsule, hue.fade(0.9))
            }
            let whole = 1. - (PI * t).sin();
            p.gradient(Rect::from_center_size(c, Vec2::splat(33.)), Corner::Capsule, Color::WHITE.fade(whole), PEARL.lerp(SKY, 0.25).fade(whole), vec2(0.3, 1.))
        }
        Scene::Covers => {
            let bar = Rect::from_center_size(vec2(c.x, a.bottom() - 22.), vec2(a.width() * 0.62, 24.));
            let (from, to) = (vec2(bar.left() + bar.width() * 0.72, a.top() + 28.), vec2(bar.left() + 14., bar.center().y));
            for n in 0..3 {
                let at = from + vec2((n as f32 - 1.) * 34., 0.);
                p.fill(Rect::from_center_size(at, Vec2::splat(26.)), 7., Color::white(0.12))
            }
            p.fill(bar, 9., Color::white(0.10));
            p.fill(Rect::from_min_size(vec2(bar.left() + 32., bar.center().y - 2.), vec2(bar.width() * 0.5, 4.)), Corner::Capsule, Color::white(0.22));
            // It leaves the player unseen, and flies there again in an arc.
            let seen = if t < 0.5 { 1. - smooth(t / 0.18) + smooth((t - 0.2) / 0.12) } else { 1. };
            let way = if t < 0.19 { 1. } else { smooth((t - 0.3) / 0.6) };
            let at = from + (to - from) * way - vec2(0., 24. * (PI * way).sin());
            let side = lerp(26., 16., way);
            let b = Rect::from_center_size(at, Vec2::splat(side));
            p.shadow(b, 7., 10., accent.fade(0.5 * seen));
            p.gradient(b, side * 0.27, accent.lerp(WHITE, 0.25).fade(seen), accent.fade(seen), vec2(0.4, 1.))
        }
        Scene::Lyrics => {
            const WORDS: [&[f32]; 2] = [&[34., 22., 46.], &[26., 52., 30.]];
            let count = 6.;
            let mut n = 0.;
            for (line, words) in WORDS.iter().enumerate() {
                let whole = words.iter().sum::<f32>() + 9. * (words.len() - 1) as f32;
                let mut x = c.x - whole * 0.5;
                for w in *words {
                    // The light goes out first, then comes back word by word.
                    let at = 0.16 + 0.74 * n / count;
                    let sung = if t < 0.14 { 1. - smooth(t / 0.14) } else { smooth((t - at) / 0.1) };
                    let swell = if t < 0.14 { 0. } else { (-((t - at - 0.06) / 0.05).powi(2)).exp() };
                    let b = Rect::from_center_size(vec2(x + w * 0.5, c.y + (line as f32 - 0.5) * 24.), vec2(*w, 11.) * (1. + 0.16 * swell));
                    p.fill(b, Corner::Capsule, Color::white(0.16).lerp(accent.lerp(WHITE, 0.2), sung));
                    x += w + 9.;
                    n += 1.
                }
            }
        }
        Scene::Light => {
            for (n, hue) in [accent, SKY, ROSE].into_iter().enumerate() {
                let k = n as f32 * 2.1;
                let at = c + vec2((n as f32 - 1.) * a.width() * 0.24 + 26. * (TAU * t + k).sin(), 14. * (TAU * t + k * 1.7).cos());
                p.shadow(Rect::from_center_size(at, Vec2::splat(44.)), Corner::Capsule, 30., hue.fade(0.6))
            }
        }
    }
}

impl Desk {
    pub fn nacre(&mut self, ui: &mut Ui) {
        self.nacre_card(ui);
        #[cfg(windows)]
        self.renew_row(ui);
        ui.space(10.);
        self.stats_way(ui);
        ui.space(10.);
        self.look_choice(ui);
        ui.space(10.);
        #[cfg(windows)]
        {
            self.rest_choice(ui);
            ui.space(10.);
        }
        self.effects(ui);
        ui.space(10.);
        self.bar_settings(ui);
        ui.space(10.);
        self.dock_settings(ui);
        ui.space(10.);
        self.sound_choice(ui);
        ui.space(22.);
        self.about_nacre(ui)
    }

    /// The way to what one has listened to, with the last two weeks as pearls.
    fn stats_way(&mut self, ui: &mut Ui) {
        let a = row(ui, 84.);
        let (r, h) = hit(ui, "stats-way", a, tr("Your listening"));
        let b = a.shrink(1.5 * press(ui, &r));
        surface(ui, b, 20., h);
        let mut p = ui.painter();
        p.gradient(b, 20., ROSE.fade(0.10), SKY.fade(0.10), vec2(1., 0.4));
        // The thread is pulled tight under the pointer.
        let hang = 13. * (1. - 0.7 * h);
        let at = |n: usize| vec2(b.left() + 28. + n as f32 * 13., b.center().y - 5. + hang * ((n as f32 + 0.5) / 7. * std::f32::consts::PI).sin());
        let knots: Vec<_> = (0..7).map(|n| rust_glass::paint::Knot::new(at(n), 1.3, Color::white(0.2))).collect();
        p.path(&knots);
        for n in 0..7 {
            stats::pearl(&mut p, at(n), 11., 1., n as f32 / 7.)
        }
        drop(p);
        let x = 136.;
        text(ui, sub(b, x, 19., b.width() - x - 60., 24.), tr("Your listening"), 16.5, Weight::Semibold, text_color());
        text(ui, sub(b, x, 43., b.width() - x - 60., 20.), tr("Time, songs, artists, and your Wrapped whenever you like."), 13., Weight::Regular, muted_color());
        ui.painter().icon(vec2(b.right() - 30. + 4. * h, b.center().y), 18., Icon::ChevronRight, muted_color());
        if r.clicked() {
            self.visit(Route::Stats)
        }
    }
    /// The name on a sheet of mother-of-pearl. Its colours shift with the
    /// pointer, the way the real thing does when it is turned in the light.
    fn nacre_card(&mut self, ui: &mut Ui) {
        let a = row(ui, 316.);
        let still = self.extra.reduce || ui.ctx.theme.reduce_motion;
        let lean = match ui.ctx.input.pointer {
            Some(p) if !still && ui.clip.contains(p) && a.contains(p) => {
                vec2((p.x - a.center().x) / a.width() * 2., (p.y - a.center().y) / a.height() * 2.)
            }
            _ => Vec2::ZERO,
        };
        let id = ui.make_id("nacre-lean");
        let lean = ui.ctx.animate_vec2(id, lean, Tuning::new(0.55, 1.)).value();
        let age = look::entrance(ui.ctx, "nacre-card");
        let gathered = if still { 1. } else { look::ease_out(age / GATHER) };
        if gathered < 1. {
            ui.ctx.request_repaint();
        }
        surface(ui, a, look::PANEL, 0.);
        let turn = vec2(1. + lean.x * 0.5, 0.45 + lean.y * 0.45);
        let shown = ui.opacity;
        let mut p = ui.painter();
        p.gradient(a, look::PANEL, ROSE.fade(0.17), SKY.fade(0.13), turn);
        p.gradient(a, look::PANEL, MINT.fade(0.), MINT.fade(0.09), vec2(-turn.y, 1.));
        drop(p);
        self.emblem(ui, vec2(a.center().x, a.top() + 114.), 164.);
        let w = ui.ctx.measure(NAME, 36., Weight::Bold).x.min(a.width() - 40.);
        let name = rect((a.center().x - w * 0.5).round(), a.top() + 206., w + 2., 46.);
        look::rising_title(ui, name, NAME, 36., Weight::Bold, WHITE);
        ui.opacity = shown * smooth(gathered * 1.6 - 0.4);
        center(ui, sub(a, 20., 252., a.width() - 40., 24.), tr("Add-on for Rustify"), 16., Weight::Medium, MUTED);
        let version = tf("Version {version}  ·  Rustify {rustify}", &[("version", VERSION), ("rustify", updater::CURRENT_VERSION)]);
        center(ui, sub(a, 20., 278., a.width() - 40., 20.), &version, 13., Weight::Medium, look::FAINT);
        ui.opacity = shown;
    }

    /// Color, background and themes.
    fn look_choice(&mut self, ui: &mut Ui) {
        heading(ui, tr("Look of the app"));
        let b = line(ui, tr("App color"));
        // While the song gives the color the others wait, and picking one takes over from it.
        let opacity = ui.opacity;
        ui.opacity *= 1. - 0.5 * self.extra.accent_song as u8 as f32;
        if dock::colors(ui, "app-color", b, &mut self.extra.accent, &APP_COLORS, Some(look::ACCENT)) {
            self.extra.accent_song = false;
            self.save()
        }
        ui.opacity = opacity;
        if effect(ui, tr("Take the color of the song"), tr("The color melts into the next one when the song changes."), self.extra.accent_song) {
            self.extra.accent_song ^= true;
            self.save()
        }
        // Solid surfaces have nothing behind them to see.
        if !css::spotify() && !css::solid() {
            let about = tr("The cover of the song fills the window behind the glass, out of focus.");
            if effect(ui, tr("Cover in the background"), about, self.cover_behind()) {
                // A theme may have brought a background along, which hides the cover.
                let on = !self.cover_behind();
                self.extra.set_theme_setting("blurred-artwork", Some(on.into()));
                if on {
                    self.extra.set_theme_setting("background", None);
                    css::set_backdrop(false, true)
                }
                self.save()
            }
        }
        if ui.ctx.theme.flat.is_none() {
            let about = tr("Every cover lies on a piece of liquid glass together with its name, as in earlier versions. Uses more graphics power.");
            if effect(ui, tr("Liquid glass around the music"), about, self.extra.glass_cards) {
                self.extra.glass_cards ^= true;
                self.save()
            }
        }
        if effect(ui, tr("Themes"), tr("Adds the page with the themes of Rustify to the menu. Without them the app keeps the look of Nacre."), self.extra.themes) {
            let on = !self.extra.themes;
            self.switch_themes(ui.ctx, on)
        }
        // The way there comes in with the one in the menu.
        let t = self.themes_place(ui.ctx);
        if t > 0.01 {
            let (clip, opacity, a) = (ui.clip, ui.opacity, row(ui, 44. * t));
            ui.clip = clip.intersect(a.expand2(vec2(20., 0.)));
            ui.opacity *= smooth(t * 1.6 - 0.6);
            let label = tr("Open the themes");
            let w = ui.ctx.measure(label, 14., Weight::Semibold).x + 51.;
            let b = Rect::from_center_size(vec2(a.center().x.round(), a.top() + 22. - 12. * (1. - t)), vec2(w, 36.));
            if pill(ui, label, b, label, Some(Icon::Palette), false) && t > 0.5 {
                self.visit(Route::Themes)
            }
            (ui.clip, ui.opacity) = (clip, opacity)
        }
    }

    /// When the app leaves the computer to others.
    #[cfg(windows)]
    fn rest_choice(&mut self, ui: &mut Ui) {
        heading(ui, tr("Games and battery"));
        let mut on = !self.extra.no_game_mode;
        let open = ui.ctx.animate_bool(ui.make_id("game-open"), on, Tuning::new(0.34, 1.)).clamp(0., 1.);
        let mut games = self.extra.games;
        let rows = [
            (tr("Drawing beside the game"), tr("For a window on a second screen.")),
            (tr("Let the game go first"), tr("The processor serves the game before Rustify.")),
            (tr("Keep the dock still"), tr("It shows the song without moving.")),
            (tr("Make room when a game starts"), tr("What nobody looks at leaves the memory at once.")),
        ];
        let about = tr("While a game fills the screen, Rustify leaves the computer to it. The music goes on.");
        let more = rows.len() as f32 * 58. + 10.;
        let (a, changed) = feature(ui, Icon::Flash, tr("Game mode"), about, &mut on, more * smooth(open));
        if changed {
            self.extra.no_game_mode = !on;
            self.save()
        }
        if open > 0.01 {
            let (clip, opacity, enabled) = (ui.clip, ui.opacity, ui.enabled);
            ui.clip = clip.intersect(a);
            ui.opacity *= smooth(open * 1.4 - 0.4);
            ui.enabled &= on;
            let top = a.bottom() - more * smooth(open);
            let control = 150f32.min(a.width() * 0.4);
            for (n, (label, note)) in rows.into_iter().enumerate() {
                let b = rect(a.left() + 80., top + n as f32 * 58., a.width() - 98., 58.);
                ui.painter().fill(sub(b, 0., 0., b.width(), 1.), 0., Color::white(0.08));
                let w = b.width() - if n == 0 { control } else { 56. } - 14.;
                text(ui, sub(b, 0., 9., w, 22.), label, 14.5, Weight::Medium, text_color());
                text(ui, sub(b, 0., 30., w, 18.), note, 12.5, Weight::Regular, muted_color());
                if n == 0 {
                    let mut i = games.chosen();
                    let names = calm::FRAMES.map(|f| f.to_string());
                    let names = [names[0].as_str(), &names[1], &names[2]];
                    if ui.in_rect("game-frames", sub(b, b.width() - control, 12., control, 34.), |ui| ui.add(segments(&mut i, &names).width(control))).changed() {
                        games.frames = Some(i as u8)
                    }
                    continue;
                }
                let off = match n {
                    1 => &mut games.no_yield,
                    2 => &mut games.lively_dock,
                    _ => &mut games.keep_memory,
                };
                let mut on = !*off;
                if ui.in_rect(label, sub(b, b.width() - 52., 13., 52., 32.), |ui| ui.add(toggle(&mut on).scale(0.8))).changed() {
                    *off = !on
                }
            }
            (ui.clip, ui.opacity, ui.enabled) = (clip, opacity, enabled);
        }
        if games != self.extra.games {
            self.extra.games = games;
            self.save()
        }
        let mut saves = !self.extra.no_battery_saver;
        let about = tr("Without the charger the app draws less often, and the battery lasts longer.");
        if feature(ui, Icon::Moon, tr("On battery, 30 fps"), about, &mut saves, 0.).1 {
            self.extra.no_battery_saver = !saves;
            self.save()
        }
    }

    /// Each effect with a little scene of what it does. It plays when the pointer comes.
    fn effects(&mut self, ui: &mut Ui) {
        heading(ui, tr("Effects"));
        let resting = self.extra.reduce || ui.ctx.theme.reduce_motion;
        if resting {
            para(ui, tr("These effects rest while Reduce motion is on in Settings."));
        }
        let all = [
            (Scene::Opening, tr("Opening animation"), tr("Three drops of light become a pearl at start, and it opens into the app."), !self.extra.no_intro),
            (Scene::Covers, tr("Travelling covers"), tr("The cover flies to the player when you start a song."), !self.extra.no_flight),
            (Scene::Lyrics, tr("Living lyrics"), tr("Each word swells a little while it is sung."), !self.extra.no_swell),
            (Scene::Light, tr("Living background"), tr("The colors behind the app drift with the music. Uses more graphics power."), !self.extra.no_drift),
        ];
        let cols = if ui.available_width() < 560. { 1 } else { 2 };
        let w = (ui.available_width() - GAP * (cols - 1) as f32) / cols as f32;
        let enabled = ui.enabled;
        for pair in all.chunks(cols) {
            let notes: Vec<_> = pair.iter().map(|e| ui.layout_text(e.2, &TextStyle::new(13.).wrap(w - 36.))).collect();
            let a = row(ui, SCENE + 66. + notes.iter().map(|l| l.size.y).fold(0., f32::max));
            for (n, ((what, label, _, on), note)) in pair.iter().zip(&notes).enumerate() {
                let b = sub(a, n as f32 * (w + GAP), 0., w, a.height());
                let still = *what == Scene::Light && (!self.extra.theme_switch("blurred-artwork") || self.extra.eco);
                ui.enabled = enabled && !resting && !still;
                let mut on = *on;
                let id = ui.make_id(("effect", *label));
                let t = ui.ctx.animate_bool(id.with("on"), on, Tuning::new(0.3, 1.)).clamp(0., 1.);
                lit(ui, b, 20., t);
                let stage = sub(b, 8., 8., w - 16., SCENE - 8.);
                let over = ui.enabled && self.over(ui, b);
                let age = touch::since_hover(ui.ctx, id, over);
                let turn = if touch::within(ui, age, 2.2) { age / 2.2 } else { 0. };
                let clip = ui.clip;
                ui.clip = clip.intersect(stage);
                let opacity = ui.opacity;
                let mut p = ui.painter();
                p.fill(stage, 14., Color::black(0.22));
                drop(p);
                ui.opacity *= 0.35 + 0.65 * t;
                scene(&mut ui.painter(), stage, *what, turn);
                (ui.clip, ui.opacity) = (clip, opacity);
                text(ui, sub(b, 18., SCENE + 14., w - 96., 24.), label, 15.5, Weight::Semibold, text_color());
                ui.painter().text(vec2(b.left() + 18., b.top() + SCENE + 44.), note, muted_color());
                if ui.in_rect(label, sub(b, w - 70., SCENE + 10., 54., 32.), |ui| ui.add(toggle(&mut on).scale(0.86))).changed() {
                    let off = match what {
                        Scene::Opening => &mut self.extra.no_intro,
                        Scene::Covers => &mut self.extra.no_flight,
                        Scene::Lyrics => &mut self.extra.no_swell,
                        Scene::Light => &mut self.extra.no_drift,
                    };
                    *off = !on;
                    self.save()
                }
            }
        }
        ui.enabled = enabled;
        let labels = [tr("Play the opening"), tr("Play the tour"), tr("What’s new")];
        let sizes = labels.map(|l| ui.ctx.measure(l, 14., Weight::Semibold).x + 51.);
        // The last one goes below the others where the page is narrow.
        let whole = sizes.iter().sum::<f32>() + 2. * GAP;
        let two = whole > ui.available_width();
        let a = row(ui, if two { 88. } else { 44. });
        let x = (a.width() - if two { whole - sizes[2] - GAP } else { whole }) * 0.5;
        let last = if two { vec2((a.width() - sizes[2]) * 0.5, 50.) } else { vec2(x + sizes[0] + sizes[1] + 2. * GAP, 6.) };
        ui.enabled = enabled && !resting;
        if pill(ui, "play-opening", sub(a, x, 6., sizes[0], 36.), labels[0], Some(Icon::Play), false) {
            self.v.replay_intro = true;
            ui.ctx.request_repaint();
        }
        ui.enabled = enabled;
        if pill(ui, "play-tour", sub(a, x + sizes[0] + GAP, 6., sizes[1], 36.), labels[1], Some(Icon::Sparkles), false) {
            self.start_tour(None, false);
        }
        if pill(ui, "play-news", sub(a, last.x, last.y, sizes[2], 36.), labels[2], Some(Icon::Star), false) {
            self.start_tour(None, true);
        }
    }

    /// Whether the cover of the song fills the window behind the glass.
    fn cover_behind(&self) -> bool {
        self.extra.theme_switch("blurred-artwork") && self.extra.theme_choice("background") != "From the theme"
    }
    fn sound_choice(&mut self, ui: &mut Ui) {
        heading(ui, tr("Sound and lyrics"));
        let even = tr("Turns loud songs down as Spotify does, so that the volume stays the same from one song to the next.");
        if effect(ui, tr("Same loudness for all songs"), even, !self.extra.no_normalize) {
            self.extra.no_normalize ^= true;
            self.player.normalize(self.extra.normalized());
            self.save()
        }
        let steps = [0u8, 2, 4, 8, 12];
        let mut i = steps.iter().position(|s| *s >= self.extra.crossfade).unwrap_or(steps.len() - 1);
        let b = line(ui, tr("Crossfade"));
        if ui.in_rect("crossfade", b, |ui| ui.add(segments(&mut i, &[tr("Off"), "2 s", "4 s", "8 s", "12 s"]).width(b.width()))).changed() {
            self.extra.crossfade = steps[i];
            self.save()
        }
        para(ui, tr("The end of a song blends into the next one. Needs Auto-advance."));
        let elsewhere = tr("When Spotify has none, or does not know the time of each word, Nacre asks LRCLIB, AMLL, NetEase and lyrics.ovh. They only get the title and artist or the address of the song, and nothing about you.");
        if effect(ui, tr("Look for lyrics elsewhere"), elsewhere, !self.extra.only_spotify_lyrics) {
            self.extra.only_spotify_lyrics ^= true;
            self.forget_lyrics();
            self.save()
        }
        self.said_settings(ui)
    }

    /// The end of the page: one sheet, signed with the shell, and everything on its middle axis.
    fn about_nacre(&mut self, ui: &mut Ui) {
        let w = ui.available_width();
        let wrap = MEASURE.min(w - 48.);
        let craft = lines(ui, tr("A French developer with a passion for design. Made in France."), 15., Weight::Medium, wrap);
        let story = lines(ui, tr("Nacre Patcher is a one-person project, built with a lot of passion for design, motion and music. It started as a wish for a Spotify app that is light and beautiful at the same time, and it keeps growing."), 14., Weight::Regular, wrap);
        let word = lines(ui, tr("Nacre is the French word for mother-of-pearl, the light inside a shell. That is where the colors come from."), 14., Weight::Regular, wrap);
        let thanks = lines(ui, tr("Nacre Patcher adds motion design to Rustify. Rustify itself is made by Davidonchik and its contributors and shared under the MIT license."), 12.5, Weight::Regular, wrap);
        let icon_by = lines(ui, tr("Shell icon from Lucide, ISC license."), 12.5, Weight::Regular, wrap);
        let doors = [(tr("Nacre Patcher on GitHub"), Icon::Heart, ""), (tr("What’s new"), Icon::Sparkles, "/releases/latest"), (tr("Share an idea or report a bug"), Icon::Info, "/issues")];
        let narrow = w < 560.;
        let door = if narrow { w - 40. } else { (w - 40. - 2. * GAP) / 3. };
        let names: Vec<_> = doors.iter().map(|d| lines(ui, d.0, 14., Weight::Semibold, door - 24.)).collect();
        let door_h = 66. + names.iter().map(Lines::tall).fold(0., f32::max);
        let doors_h = if narrow { 3. * door_h + 2. * GAP } else { door_h };
        let tall = 186. + craft.tall() + 22. + story.tall() + 14. + word.tall() + 28. + doors_h + 24. + thanks.tall() + 6. + icon_by.tall() + 34. + 22.;
        let a = row(ui, tall);
        mark_heading(ui, a, tr("About Nacre Patcher"));
        surface(ui, a, look::PANEL, 0.);
        let mut p = ui.painter();
        p.gradient(a, look::PANEL, ROSE.fade(0.13), SKY.fade(0.10), vec2(1., 0.7));
        p.gradient(a, look::PANEL, MINT.fade(0.), MINT.fade(0.08), vec2(-0.5, 1.));
        self.v.emblem.still(&mut p, vec2(a.center().x, a.top() + 74.), 92.);
        drop(p);
        center(ui, sub(a, 20., 136., w - 40., 36.), AUTHOR, 28., Weight::Bold, WHITE);
        let mut y = craft.draw(ui, a, a.top() + 178., text_color());
        y = story.draw(ui, a, y + 22., muted_color());
        y = word.draw(ui, a, y + 14., muted_color()) + 28.;
        for (n, ((label, i, page), name)) in doors.iter().zip(&names).enumerate() {
            let b = if narrow { rect(a.left() + 20., y + n as f32 * (door_h + GAP), door, door_h) } else { rect(a.left() + 20. + n as f32 * (door + GAP), y, door, door_h) };
            let (r, h) = hit(ui, ("door", n), b, label);
            let b = b.shrink(2. * press(ui, &r)).translate(vec2(0., -2. * h));
            let mut p = ui.painter();
            p.fill(b, 18., Color::white(0.06 + 0.05 * h));
            p.stroke(b, 18., 1., Color::white(0.08 + 0.10 * h));
            drop(p);
            touch::nav_icon(ui, r.id, r.hovered, vec2(b.center().x, b.top() + 30.), 22., *i, muted_color().lerp(accent_color(), h));
            name.draw(ui, b, b.top() + 50., text_color());
            if r.clicked() {
                ui.ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(format!("{HOME}{page}")));
            }
        }
        y = thanks.draw(ui, a, y + doors_h + 24., look::FAINT);
        y = icon_by.draw(ui, a, y + 6., look::FAINT);
        let label = tr("Rustify on GitHub");
        let size = ui.ctx.measure(label, 13., Weight::Semibold).x + 2.;
        if link_text_ex(ui, "rustify-home", rect((a.center().x - size * 0.5).round(), y + 10., size, 22.), label, 13., Weight::Semibold, text_color()).0 {
            ui.ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl("https://github.com/Davidonchik/rustify".into()))
        }
        #[cfg(windows)]
        if let Some(original) = setup::patch::original() {
            let about = lines(ui, tr("The original Rustify was kept. Going back takes Nacre Patcher out, your music and settings stay."), 13., Weight::Regular, wrap);
            let a = row(ui, about.tall() + 62.);
            let y = about.draw(ui, a, a.top() + 8., muted_color());
            let label = tr("Go back to the original");
            let size = ui.ctx.measure(label, 14., Weight::Semibold).x + 51.;
            let b = rect((a.center().x - size * 0.5).round(), y + 12., size, 36.);
            if pill(ui, "original", b, label, Some(Icon::Backward), false) && !self.updater.restore(ui.ctx, original) {
                ui.ctx.toast(Some(Icon::Warning), tr("Couldn’t bring the original back."));
            }
        }
    }
}

/// [`action`] in the middle of the page.
pub fn middle(ui: &mut Ui, label: &str, i: Icon, primary: bool) -> bool {
    let w = ui.ctx.measure(label, 14., Weight::Semibold).x + 51.;
    let a = row(ui, 44.);
    pill(ui, label, Rect::from_center_size(vec2(a.center().x.round(), a.center().y), vec2(w, 36.)), label, Some(i), primary)
}
/// A setting that matters: its sign, what it does and a switch, with `more` room below that for
/// what belongs to it. Returns where it is and whether the switch was used.
fn feature(ui: &mut Ui, i: Icon, label: &str, about: &str, on: &mut bool, more: f32) -> (Rect, bool) {
    let w = (ui.available_width() - 80. - 92.).max(60.);
    let about = ui.layout_text(about, &TextStyle::new(13.5).wrap(w));
    let head = (about.size.y + 58.).round().max(84.);
    let a = row(ui, head + more);
    let t = ui.ctx.animate_bool(ui.make_id((label, "on")), *on, Tuning::new(0.3, 1.)).clamp(0., 1.);
    lit(ui, a, 22., t);
    let mid = a.top() + head * 0.5;
    let id = ui.make_id((label, "sign"));
    // How far the change is, and nothing for a page that has just opened.
    let news = motion::changed(ui.ctx, id.with("flip"), *on, 1.);
    let age = if *on && news < 1. { news } else { f32::INFINITY };
    sign(ui, id, vec2(a.left() + 42., mid), i, t, age);
    let top = (mid - (26. + about.size.y) * 0.5).round();
    text(ui, rect(a.left() + 80., top, w, 24.), label, 16.5, Weight::Semibold, text_color());
    ui.painter().text(vec2(a.left() + 80., top + 26.), &about, muted_color());
    let r = ui.in_rect(label, rect(a.right() - 74., mid - 16., 58., 32.), |ui| ui.add(toggle(on).scale(0.94)));
    (a, r.changed())
}
