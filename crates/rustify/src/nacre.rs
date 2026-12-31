//! Nacre Patcher: the name of the motion layer on top of Rustify, its page and
//! the switches for the effects it adds.
use super::*;
use look::smooth;

mod page;
pub use page::middle;

pub const NAME: &str = "Nacre Patcher";
pub const VERSION: &str = "2.1.0";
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
pub const PEARL: Color = Color::hex(0xfbf7ff);
/// Seconds the card needs to come up.
const GATHER: f32 = 1.1;

/// What the page sets, for the search in the settings of Rustify.
pub const SETTINGS: [&str; 23] = [
    NAME, "Settings of Nacre Patcher", "Progress bar", "Cursor", "Nacre Dock", "App color", "Take the color of the song", "Same loudness for all songs",
    "Crossfade", "Look for lyrics elsewhere", "Game mode", "On battery, 30 fps", "Effects", "Living background", "Living lyrics", "Travelling covers",
    "Cover in the background", "Blurred artwork", "Themes", "Drawing beside the game", "Let the game go first", "Keep the dock still", "Make room when a game starts",
];
const APP_COLORS: [u32; 5] = [0x9b8cff, 0x4fa8ff, 0xff6f91, 0xff9f4a, 0xffd54a];

/// "Rustify" in the title bar with the small name of the patch behind it.
pub fn wordmark(ui: &mut Ui) {
    // The menu of the glass version carries the name itself while it is open.
    let there = ui.ctx.try_get::<u64>(Id::new("name-in-column")).is_some_and(|f| f + 1 >= ui.ctx.frame);
    let shown = 1. - ui.ctx.animate_bool(Id::new("name-moves"), there, Tuning::new(0.3, 1.)).clamp(0., 1.);
    if shown < 0.01 {
        return;
    }
    ui.opacity *= shown;
    let w = ui.ctx.measure("Rustify", 13., Weight::Bold).x;
    text(ui, rect(24., 7., w + 4., 26.), "Rustify", 13., Weight::Bold, text_color());
    let small = rect(24. + w + 7., 8., 120., 26.);
    text(ui, small, NAME, 11., Weight::Medium, look::FAINT);
}

/// The entry in the side menu. Under the pointer the shell gets its colours,
/// a wave goes through its ribs and it lets a pearl go, which rolls below the name, lights up every
/// letter it passes and comes to rest behind the last one. It rolls back when
/// the pointer leaves.
#[allow(clippy::too_many_arguments)]
pub fn entry(ui: &mut Ui, shell: &mut emblem::Emblem, b: Rect, at: Vec2, size: f32, colors: [Color; 2], hover: f32, [sweep, news]: [f32; 2], narrow: bool) {
    let sweep = sweep.clamp(0., 1.);
    shell.mark(ui, at, size, sweep, colors[0].lerp(Color::white(1.), hover));
    let mut p = ui.painter();
    // With a new version out the pearl stays.
    let shown = smooth(sweep * 6.).max(news);
    if narrow {
        // Without the name it circles the shell.
        let angle = std::f32::consts::TAU * sweep - 0.8;
        if shown > 0.01 {
            pearl(&mut p, at + vec2(angle.cos(), angle.sin()) * 15., shown);
        }
        return;
    }
    drop(p);
    let l = ui.layout_text(NAME, &TextStyle::new(14.5).weight(Weight::Semibold));
    let pos = vec2((b.left() + 44.).round(), (b.center().y - l.size.y * 0.5).round());
    let end = (pos.x + l.size.x + 9.).min(b.right() - 7.);
    let lit = smooth(sweep * 6.);
    let x = at.x + (end - at.x) * sweep;
    // The one that stays has rolled to its place behind the name.
    let way = sweep.max(news);
    let ball = vec2(at.x + (end - at.x) * way, b.center().y + 2. + 11. * (way * std::f32::consts::PI).sin().max(0.).powf(0.7));
    let long = NAME.len() as f32;
    let hue = ROSE.lerp(SKY, sweep).lerp(PEARL, 0.35);
    let mut p = ui.painter();
    p.text_scaled_fill(pos, &l, [colors[1], hue], 1., pos, |byte| {
        let letter = pos.x + l.size.x * (byte as f32 + 0.5) / long;
        let near = (-((letter - x) / 13.).powi(2)).exp();
        let lift = 0.17 * near * (1. - sweep.powi(8)) * lit;
        (smooth((x - letter) / 16. + 0.5) * lit, lift)
    });
    if shown > 0.01 {
        pearl(&mut p, ball, smooth(way * 6.));
    }
}

/// A small pearl. In the menu it says that there is something new.
pub fn pearl(p: &mut rust_glass::Painter, c: Vec2, alpha: f32) {
    let size = 5.4;
    for (hue, off) in [(ROSE, vec2(-0.7, -0.4)), (SKY, vec2(0.7, 0.5)), (MINT, vec2(0.3, -0.7))] {
        p.fill(Rect::from_center_size(c + off, vec2(size, size)), Corner::Capsule, hue.fade(0.9 * alpha));
    }
    p.fill(Rect::from_center_size(c, vec2(size, size)), Corner::Capsule, PEARL.fade(alpha));
}

/// A line of this page with the place for its control.
pub fn line(ui: &mut Ui, label: &str) -> Rect {
    let size = library::control_width(ui);
    library::setting_row(ui, label, size)
}

/// A switch with a line about what it does, or two. Returns `true` when it was used.
pub fn effect(ui: &mut Ui, label: &str, about: &str, mut on: bool) -> bool {
    let w = (ui.available_width() - 105.).max(1.);
    let about = ui.layout_text(about, &TextStyle::new(13.).wrap(w));
    let a = row(ui, (about.size.y + 53.).round().max(70.));
    let theme = css::active();
    let fill = theme.surface_bg.map(|c| c.fade(0.45)).unwrap_or(Color::white(0.044));
    ui.painter()
        .fill(a, look::ROW, fill.fade(theme.surface_opacity.unwrap_or(1.)));
    text(ui, sub(a, 15., 11., w, 25.), label, 15., Weight::Medium, text_color());
    ui.painter().text(vec2(a.left() + 15., a.top() + 37.), &about, muted_color());
    ui.in_rect(label, sub(a, a.width() - 70., a.height() * 0.5 - 16., 56., 32.), |ui| {
        ui.add(toggle(&mut on).scale(0.86))
    })
    .changed()
}

/// Up to 1.10 Nacre kept the volume as a plain factor, with the loudness of a usual song in it. Rustify now
/// does all of that itself, so an old one moves to where it sounds the same. What it calls the place of the
/// slider is found here, and [`Preferences::move_volume`] goes on from there.
pub fn move_volume(prefs: &mut rustify_core::user_data::Preferences, extra: &mut Extras) {
    if std::mem::take(&mut extra.uneven) {
        extra.no_normalize = true
    }
    if prefs.volume_steps || extra.nacre.is_empty() {
        return;
    }
    // Nobody had touched the volume that the original started with.
    let place = |stored: f32| if stored == 0.8 { 0.5 } else { (stored.max(0.) / 0.355).cbrt().min(1.) };
    prefs.volume = place(prefs.volume);
    prefs.volume_curve = true;
    extra.last_volume = extra.last_volume.map(place)
}

#[test]
fn an_old_volume_sounds_as_loud_as_before() {
    use rustify_core::user_data::Preferences;
    let old = |volume: f32| Preferences { volume, volume_curve: false, volume_steps: false, ..Default::default() };
    // The slider was in the middle, and the sound an eighth of what it can be.
    for stored in [0.8, 0.355 / 8.] {
        let mut prefs = old(stored);
        let mut extra = Extras { nacre: "1.10.0".into(), last_volume: Some(0.355), uneven: true, ..Default::default() };
        move_volume(&mut prefs, &mut extra);
        let moved = prefs.move_volume().expect("it goes on from there");
        assert!((prefs.volume - (1. + 0.4 * 0.125f32.log10())).abs() < 1e-3 && extra.last_volume.map(moved) == Some(1.));
        assert!(extra.no_normalize && !extra.uneven);
        // The next start leaves it alone.
        let kept = prefs.volume;
        move_volume(&mut prefs, &mut extra);
        assert_eq!(prefs.volume, kept)
    }
    // Somebody who had Rustify without Nacre is Rustify's to move.
    let mut prefs = old(0.4);
    move_volume(&mut prefs, &mut Extras::default());
    assert!(prefs.volume == 0.4 && !prefs.volume_curve)
}
