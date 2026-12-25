//! Nacre Patcher: the name of the motion layer on top of Rustify, its page and
//! the switches for the effects it adds.
use super::*;
use look::smooth;

pub const NAME: &str = "Nacre Patcher";
pub const VERSION: &str = "1.6.0";
pub const AUTHOR: &str = "Ludovic Thenot";
/// Where it is published, and where the app looks for new versions.
pub const HOME: &str = "https://github.com/ludovicthenot/Nacre-Patcher-for-rustify-";

/// Left by the launcher in the data folder until the tour was seen.
pub const WELCOME: &str = "nacre-welcome.json";
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Welcome {
    pub launcher: Option<PathBuf>,
    /// Nacre was there before, so the tour is known.
    #[serde(default)]
    pub again: bool,
}

pub fn welcome() -> Option<Welcome> {
    if cfg!(test) {
        return None;
    }
    serde_json::from_slice(&std::fs::read(user_data::data_dir().join(WELCOME)).ok()?).ok()
}

pub fn forget_welcome() {
    if !cfg!(test) {
        let _ = std::fs::remove_file(user_data::data_dir().join(WELCOME));
    }
}

/// A button of the launcher and the tour. The main one is a pearl: its three
/// colours come out from under the white when the pointer is on it.
pub fn button(ui: &mut Ui, key: &str, a: Rect, label: &str, main: bool) -> bool {
    let (r, h) = hit(ui, key, a, label);
    let b = a.shrink(press(ui, &r) * 2.);
    let mut p = ui.painter();
    let ink = if main {
        for (hue, off) in [(ROSE, vec2(-1., -0.5)), (SKY, vec2(1., 0.6)), (MINT, vec2(0.4, -1.))] {
            p.fill(b.translate(off * (0.6 + 1.6 * h)), Corner::Capsule, hue.fade(0.55 + 0.35 * h));
        }
        p.gradient(b, Corner::Capsule, Color::WHITE, PEARL.lerp(SKY, 0.1), vec2(0.3, 1.));
        look::BASE_BOTTOM
    } else {
        p.fill(b, Corner::Capsule, Color::white(0.10 + 0.07 * h));
        p.stroke(b, Corner::Capsule, 1., Color::white(0.08 + 0.06 * h));
        WHITE
    };
    drop(p);
    let size = if b.height() > 50. { 16.5 } else { 15. };
    center(ui, b.shrink(6.), label, size, Weight::Semibold, ink);
    r.clicked()
}

/// The three colours mother-of-pearl breaks light into, and its white.
const ROSE: Color = Color::hex(0xff9ec4);
const MINT: Color = Color::hex(0x8dffd0);
const SKY: Color = Color::hex(0x8fb8ff);
const PEARL: Color = Color::hex(0xfbf7ff);
/// Seconds the layers of the shell need to come together.
const GATHER: f32 = 1.1;

/// "Rustify" in the title bar with the small name of the patch behind it.
#[cfg(any(windows, test))]
pub fn wordmark(ui: &mut Ui) {
    let w = ui.ctx.measure("Rustify", 13., Weight::Bold).x;
    text(ui, rect(24., 7., w + 4., 26.), "Rustify", 13., Weight::Bold, WHITE);
    let small = rect(24. + w + 7., 8., 120., 26.);
    text(ui, small, NAME, 11., Weight::Medium, look::FAINT);
}

/// Where a coloured layer of the shell stands, away from its middle. `lean`
/// follows the pointer, `apart` goes from 1 to 0 while the shell gathers.
fn layer(n: usize, lean: Vec2, apart: f32) -> Vec2 {
    let angle = n as f32 * std::f32::consts::TAU / 3. - 2.2;
    let out = vec2(angle.cos(), angle.sin()) * (2.6 + 26. * apart);
    out + lean * [5., -3.5, 2.][n % 3]
}

/// The entry in the side menu. Under the pointer the shell opens into its
/// colours and lets a pearl go, which rolls below the name, lights up every
/// letter it passes and comes to rest behind the last one. It rolls back when
/// the pointer leaves.
#[allow(clippy::too_many_arguments)]
pub fn entry(ui: &mut Ui, b: Rect, at: Vec2, size: f32, colors: [Color; 2], hover: f32, sweep: f32, narrow: bool) {
    let sweep = sweep.clamp(0., 1.);
    let mut p = ui.painter();
    if hover > 0.01 {
        for (n, hue) in [ROSE, MINT, SKY].into_iter().enumerate() {
            let angle = n as f32 * std::f32::consts::TAU / 3. - 2.2 + 2.6 * sweep;
            let off = vec2(angle.cos(), angle.sin()) * 1.9 * hover;
            p.icon(at + off, size, Icon::Shell, hue.fade(0.8 * hover));
        }
    }
    p.icon(at, size, Icon::Shell, colors[0].lerp(PEARL, hover));
    let pearl = |p: &mut rust_glass::Painter, c: Vec2, alpha: f32| {
        let size = 5.4;
        for (hue, off) in [(ROSE, vec2(-0.7, -0.4)), (SKY, vec2(0.7, 0.5)), (MINT, vec2(0.3, -0.7))] {
            p.fill(Rect::from_center_size(c + off, vec2(size, size)), Corner::Capsule, hue.fade(0.9 * alpha));
        }
        p.fill(Rect::from_center_size(c, vec2(size, size)), Corner::Capsule, PEARL.fade(alpha));
    };
    let shown = smooth(sweep * 6.);
    if narrow {
        // Without the name it circles the shell.
        let angle = std::f32::consts::TAU * sweep - 0.8;
        if shown > 0.01 {
            pearl(&mut p, at + vec2(angle.cos(), angle.sin()) * 15., shown);
        }
        return;
    }
    drop(p);
    let l = ui.layout_text(NAME, &TextStyle::new(15.5).weight(Weight::Semibold));
    let pos = vec2((b.left() + 46.).round(), (b.center().y - l.size.y * 0.5).round());
    let end = (pos.x + l.size.x + 9.).min(b.right() - 7.);
    let x = at.x + (end - at.x) * sweep;
    let y = b.center().y + 2. + 11. * (sweep * std::f32::consts::PI).sin().powf(0.7);
    let long = NAME.len() as f32;
    let hue = ROSE.lerp(SKY, sweep).lerp(PEARL, 0.35);
    let mut p = ui.painter();
    p.text_scaled_fill(pos, &l, [colors[1], hue], 1., pos, |byte| {
        let letter = pos.x + l.size.x * (byte as f32 + 0.5) / long;
        let near = (-((letter - x) / 13.).powi(2)).exp();
        let lift = 0.17 * near * (1. - sweep.powi(8)) * shown;
        (smooth((x - letter) / 16. + 0.5) * shown, lift)
    });
    if shown > 0.01 {
        pearl(&mut p, vec2(x, y), shown);
    }
}

impl Desk {
    pub fn nacre(&mut self, ui: &mut Ui) {
        self.nacre_card(ui);
        #[cfg(windows)]
        self.renew_row(ui);
        ui.space(6.);
        self.bar_settings(ui);
        ui.space(6.);
        self.dock_settings(ui);
        ui.space(6.);
        heading(ui, tr("Effects"));
        let resting = self.extra.reduce || ui.ctx.theme.reduce_motion;
        if resting {
            para(ui, tr("These effects rest while Reduce motion is on in Settings."));
        }
        let enabled = ui.enabled;
        ui.enabled &= !resting;
        if effect(
            ui,
            tr("Opening animation"),
            tr("Three drops of light become a pearl at start, and it opens into the app."),
            !self.extra.no_intro,
        ) {
            self.extra.no_intro ^= true
        }
        if effect(
            ui,
            tr("Travelling covers"),
            tr("The cover flies to the player when you start a song."),
            !self.extra.no_flight,
        ) {
            self.extra.no_flight ^= true
        }
        if effect(
            ui,
            tr("Living lyrics"),
            tr("Each word swells a little while it is sung."),
            !self.extra.no_swell,
        ) {
            self.extra.no_swell ^= true
        }
        let still = self.extra.plain || self.extra.eco;
        ui.enabled &= !still;
        if effect(
            ui,
            tr("Living background"),
            tr("The colors behind the app drift with the music. Uses more graphics power."),
            !self.extra.no_drift,
        ) {
            self.extra.no_drift ^= true
        }
        ui.enabled = enabled && !resting;
        ui.space(2.);
        if action(ui, tr("Play the opening"), Icon::Play, false) {
            self.v.replay_intro = true;
            ui.ctx.request_repaint();
        }
        ui.enabled = enabled;
        if action(ui, tr("Play the tour"), Icon::Sparkles, false) {
            self.start_tour(None);
        }
        ui.space(6.);
        heading(ui, tr("About Nacre Patcher"));
        self.maker(ui);
        para(ui, tr("Nacre Patcher is a one-person project, built with a lot of passion for design, motion and music. It started as a wish for a Spotify app that is light and beautiful at the same time, and it keeps growing."));
        para(ui, tr("Nacre is the French word for mother-of-pearl, the light inside a shell. That is where the colors come from."));
        for (label, icon, page) in [
            (tr("Nacre Patcher on GitHub"), Icon::Heart, ""),
            (tr("What’s new"), Icon::Sparkles, "/releases/latest"),
            (tr("Share an idea or report a bug"), Icon::Info, "/issues"),
        ] {
            if action(ui, label, icon, false) {
                let url = format!("{HOME}{page}");
                ui.ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(url));
            }
        }
        ui.space(4.);
        para(ui, tr("Nacre Patcher adds motion design to Rustify. Rustify itself is made by Davidonchik and its contributors and shared under the MIT license."));
        ui.hyperlink(tr("Rustify on GitHub"), "https://github.com/Davidonchik/rustify");
        para(ui, tr("Shell icon from Lucide, ISC license."));
        #[cfg(windows)]
        if let Some(original) = setup::patch::original() {
            ui.space(2.);
            para(ui, tr("The original Rustify was kept. Going back takes Nacre Patcher out, your music and settings stay."));
            if action(ui, tr("Go back to the original"), Icon::Backward, false) && !self.updater.restore(ui.ctx, original) {
                ui.ctx.toast(Some(Icon::Warning), tr("Couldn’t bring the original back."));
            }
        }
    }

    /// Who made it, with the shell as a signature.
    fn maker(&mut self, ui: &mut Ui) {
        let a = row(ui, 84.);
        surface(ui, a, look::ROW, 0.);
        let c = vec2(a.left() + 42., a.center().y);
        let mut p = ui.painter();
        p.gradient(a, look::ROW, ROSE.fade(0.13), SKY.fade(0.10), vec2(1., 0.5));
        p.gradient(a, look::ROW, MINT.fade(0.), MINT.fade(0.07), vec2(-0.5, 1.));
        for (n, hue) in [ROSE, MINT, SKY].into_iter().enumerate() {
            p.icon(c + layer(n, Vec2::ZERO, 0.) * 0.55, 40., Icon::Shell, hue.fade(0.75));
        }
        p.icon(c, 40., Icon::Shell, PEARL);
        drop(p);
        let w = (a.width() - 80. - 16.).max(1.);
        text(ui, sub(a, 80., 17., w, 28.), AUTHOR, 19., Weight::Bold, WHITE);
        text(ui, sub(a, 80., 45., w, 22.), tr("A French developer with a passion for design. Made in France."), 14., Weight::Medium, MUTED);
    }

    /// The name on a sheet of mother-of-pearl. Its colours shift with the
    /// pointer, the way the real thing does when it is turned in the light.
    fn nacre_card(&mut self, ui: &mut Ui) {
        let a = row(ui, 176.);
        let still = self.extra.reduce || ui.ctx.theme.reduce_motion;
        let lean = match ui.ctx.input.pointer {
            Some(p) if !still && ui.clip.contains(p) && a.contains(p) => vec2(
                (p.x - a.center().x) / a.width() * 2.,
                (p.y - a.center().y) / a.height() * 2.,
            ),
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
        let c = vec2(a.left() + 92., a.center().y);
        let size = 104.;
        let shown = ui.opacity;
        let mut p = ui.painter();
        p.gradient(a, look::PANEL, ROSE.fade(0.17), SKY.fade(0.13), turn);
        p.gradient(a, look::PANEL, MINT.fade(0.), MINT.fade(0.09), vec2(-turn.y, 1.));
        for (n, hue) in [ROSE, MINT, SKY].into_iter().enumerate() {
            let at = c + layer(n, lean, 1. - gathered);
            p.icon(at, size, Icon::Shell, hue.fade(0.75 * smooth(gathered * 1.6)));
        }
        p.icon(c, size, Icon::Shell, PEARL.fade(smooth(gathered * 2. - 1.)));
        drop(p);

        let x = a.left() + 172.;
        let w = (a.right() - 20. - x).max(1.);
        let line = |y: f32, h: f32| rect(x, a.top() + y, w, h);
        look::rising_title(ui, line(38., 44.), NAME, 33., Weight::Bold, WHITE);
        ui.opacity = shown * smooth(gathered * 1.6 - 0.4);
        text(ui, line(82., 26.), tr("Motion design for Rustify"), 16., Weight::Medium, MUTED);
        let version = tf(
            "Version {version}  ·  Rustify {rustify}",
            &[("version", VERSION), ("rustify", updater::CURRENT_VERSION)],
        );
        text(ui, line(112., 24.), &version, 13., Weight::Medium, look::FAINT);
        ui.opacity = shown;
    }
}

/// A switch with a line about what it does. Returns `true` when it was used.
pub fn effect(ui: &mut Ui, label: &str, about: &str, mut on: bool) -> bool {
    let a = row(ui, 70.);
    let theme = css::active();
    let fill = theme.surface_bg.map(|c| c.fade(0.45)).unwrap_or(Color::white(0.044));
    ui.painter()
        .fill(a, look::ROW, fill.fade(theme.surface_opacity.unwrap_or(1.)));
    let w = (a.width() - 105.).max(1.);
    text(ui, sub(a, 15., 11., w, 25.), label, 15., Weight::Medium, text_color());
    text(ui, sub(a, 15., 36., w, 22.), about, 13., Weight::Regular, muted_color());
    ui.in_rect(label, sub(a, a.width() - 70., 19., 56., 32.), |ui| {
        ui.add(switch(&mut on).scale(0.86))
    })
    .changed()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_layers_gather_around_the_shell() {
        for n in 0..3 {
            let far = layer(n, Vec2::ZERO, 1.).length();
            let near = layer(n, Vec2::ZERO, 0.).length();
            assert!(far > 20. && near < 3.);
        }
        let middle = (0..3).fold(Vec2::ZERO, |v, n| v + layer(n, Vec2::ZERO, 0.));
        assert!(middle.length() < 0.01, "no colour pulls the shell to a side");
    }
}
