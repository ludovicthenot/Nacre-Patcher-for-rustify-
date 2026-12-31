//! The keys that open the dock from anywhere: Ctrl with one or two more, whatever the listener presses.
//! Before they count, Rustify looks at who has them already and says so.
use super::*;
use crate::{
    hotkeys,
    motion::since,
    shortcuts::{Action, Shortcut},
};
use look::ease_out;
use rust_glass::{input::Modifiers, paint::Painter};

/// The usual keys, and those that older versions offered besides them.
pub const USUAL: &str = "Ctrl+Alt+N";
const OLD: &str = "Ctrl+F8";
const WARM: Color = Color::rgb(1., 0.74, 0.32);
const FINE: Color = Color::rgb(0.42, 0.88, 0.62);
/// Heights of the card.
const SHUT: f32 = 70.;
const OPEN: f32 = 228.;
/// How long good news stays before the card folds up.
const GLAD: f64 = 1.5;

/// Keys that belong to Windows. No program gets them.
const WINDOWS: [(&str, &str); 4] = [
    ("Ctrl+Alt+Delete", "Security screen|keys"),
    ("Ctrl+Shift+Escape", "Task Manager|keys"),
    ("Ctrl+Escape", "Start menu|keys"),
    ("Ctrl+Alt+Tab", "Open windows|keys"),
];
/// Keys that mean the same in most programs.
const COMMON: [(&str, &str); 48] = [
    ("Ctrl+C", "Copy|keys"),
    ("Ctrl+X", "Cut|keys"),
    ("Ctrl+V", "Paste|keys"),
    ("Ctrl+Shift+V", "Paste without its look|keys"),
    ("Ctrl+Z", "Undo|keys"),
    ("Ctrl+Y", "Redo|keys"),
    ("Ctrl+Shift+Z", "Redo|keys"),
    ("Ctrl+A", "Select all|keys"),
    ("Ctrl+S", "Save|keys"),
    ("Ctrl+Shift+S", "Save as|keys"),
    ("Ctrl+F", "Find|keys"),
    ("Ctrl+H", "Replace or history|keys"),
    ("Ctrl+P", "Print|keys"),
    ("Ctrl+O", "Open a file|keys"),
    ("Ctrl+N", "New window|keys"),
    ("Ctrl+Shift+N", "New folder or private window|keys"),
    ("Ctrl+T", "New tab|keys"),
    ("Ctrl+Shift+T", "Open a closed tab again|keys"),
    ("Ctrl+W", "Close the tab|keys"),
    ("Ctrl+Shift+W", "Close the window|keys"),
    ("Ctrl+F4", "Close the tab|keys"),
    ("Ctrl+Tab", "Next tab|keys"),
    ("Ctrl+Shift+Tab", "Previous tab|keys"),
    ("Ctrl+PageUp", "Previous tab|keys"),
    ("Ctrl+PageDown", "Next tab|keys"),
    ("Ctrl+R", "Load the page again|keys"),
    ("Ctrl+F5", "Load the page again|keys"),
    ("Ctrl+L", "Address bar|keys"),
    ("Ctrl+D", "Add a bookmark|keys"),
    ("Ctrl+J", "Downloads|keys"),
    ("Ctrl+K", "Search or add a link|keys"),
    ("Ctrl+Q", "Quit the app|keys"),
    ("Ctrl+B", "Bold|keys"),
    ("Ctrl+I", "Italic|keys"),
    ("Ctrl+U", "Underline|keys"),
    ("Ctrl+Enter", "Send|keys"),
    ("Ctrl++", "Zoom|keys"),
    ("Ctrl+-", "Zoom|keys"),
    ("Ctrl+0", "Zoom|keys"),
    ("Ctrl+Left", "Move by a word|keys"),
    ("Ctrl+Right", "Move by a word|keys"),
    ("Ctrl+Shift+Left", "Select words|keys"),
    ("Ctrl+Shift+Right", "Select words|keys"),
    ("Ctrl+Backspace", "Delete a word|keys"),
    ("Ctrl+Delete", "Delete a word|keys"),
    ("Ctrl+Home", "Start of the page|keys"),
    ("Ctrl+End", "End of the page|keys"),
    ("Ctrl+Shift+Delete", "Clear the history|keys"),
];

/// Who has the keys that were pressed.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Owner {
    Nobody,
    /// What Windows does with them, where that is known.
    Windows(Option<&'static str>),
    /// Another program that runs now.
    Program,
    Rustify(Action),
    /// Most programs, and what for.
    Common(&'static str),
    /// They type this.
    Letter(char),
}
impl Owner {
    /// The listener can take them all the same.
    fn yields(self) -> bool {
        !matches!(self, Self::Windows(_) | Self::Program)
    }
}

/// Keys that were pressed for the dock.
#[derive(Clone, PartialEq, Debug)]
struct Trial {
    /// Nothing for keys that cannot be asked for.
    keys: Option<Shortcut>,
    caps: Vec<String>,
    owner: Owner,
}

/// The card with the keys, while it is unfolded.
#[derive(Default)]
pub struct Recorder {
    pub open: bool,
    drawn: f64,
    /// Ctrl was held in the last picture.
    held: bool,
    trial: Option<Trial>,
    /// How often keys came without Ctrl.
    missed: u32,
    /// When free keys were taken over.
    glad: Option<f64>,
    #[cfg(test)]
    pub at: Rect,
}

/// What is known about these keys without asking the system. `keys` as in the lists above.
fn known(keys: &str) -> Owner {
    let find = |list: &[(&'static str, &'static str)]| list.iter().find(|k| k.0 == keys).map(|k| k.1);
    match (find(&WINDOWS), find(&COMMON)) {
        (Some(what), _) => Owner::Windows(Some(what)),
        (_, Some(what)) => Owner::Common(what),
        // Browsers go to a tab by its number.
        _ => match keys.strip_prefix("Ctrl+") {
            Some(n) if n.len() == 1 && n.as_bytes()[0].is_ascii_digit() => Owner::Common("Go to a tab|keys"),
            _ => Owner::Nobody,
        },
    }
}

impl Options {
    /// The keys that open the dock.
    pub fn shortcut(&self) -> Option<Shortcut> {
        match (&self.combo, self.keys) {
            (Some(s), _) if s.is_empty() => None,
            (Some(s), _) => Shortcut::parse(s).filter(|s| s.command).or_else(|| Shortcut::parse(USUAL)),
            // Chosen from a list in older versions.
            (None, 0) => Shortcut::parse(USUAL),
            (None, 1) => Shortcut::parse(OLD),
            _ => None,
        }
    }
}

/// How the held modifiers are called, Ctrl first and always there.
fn held(m: Modifiers) -> Vec<String> {
    let more = [(m.alt, "Alt"), (m.shift, "Shift")];
    std::iter::once("Ctrl").chain(more.into_iter().filter(|h| h.0).map(|h| h.1)).map(str::to_owned).collect()
}

impl Desk {
    /// Listens for the new keys. Whatever takes the listener elsewhere ends it.
    pub fn hear_dock_keys(&mut self, ctx: &mut Context) {
        let input = &mut ctx.input;
        let held_now = input.modifiers.command;
        let was = std::mem::replace(&mut self.v.dock_keys.held, held_now && input.focused);
        if self.route != Route::Studio || self.v.expanded || ctx.time - self.v.dock_keys.drawn > 0.5 {
            return self.v.dock_keys = Recorder::default();
        }
        if !input.focused {
            // Windows opened something of its own instead of passing the keys on.
            if was && self.v.dock_keys.glad.is_none() {
                let mut caps = held(input.modifiers);
                caps.push("…".into());
                self.v.dock_keys.trial = Some(Trial { keys: None, caps, owner: Owner::Windows(None) })
            }
            return;
        }
        for (key, m) in std::mem::take(&mut input.keys) {
            if key == Key::Escape && !m.command {
                return self.v.dock_keys = Recorder::default();
            }
            if self.v.dock_keys.glad.is_some() {
                continue;
            }
            // Win and Control on its own are not what is asked for.
            if m.system || !m.command {
                self.v.dock_keys.missed += 1;
                self.v.dock_keys.trial = None;
                continue;
            }
            let trial = self.try_dock_keys(key, input.place, m);
            let free = trial.owner == Owner::Nobody;
            self.v.dock_keys.trial = Some(trial);
            if free {
                self.take_dock_keys(ctx.time);
            }
            break;
        }
    }
    fn try_dock_keys(&self, key: Key, place: Option<char>, m: Modifiers) -> Trial {
        let Some(keys) = Shortcut::global(key, place, m).filter(|s| !matches!(s.key, Key::Escape | Key::Tab | Key::Enter)) else {
            let name = match key {
                Key::Escape => "Escape",
                Key::Tab => "Tab",
                Key::Enter => "Enter",
                _ => "?",
            };
            let mut caps = held(m);
            caps.push(name.into());
            let owner = match known(&caps.join("+")) {
                Owner::Nobody => Owner::Windows(None),
                owner => owner,
            };
            return Trial { keys: None, caps, owner };
        };
        let owner = if self.extra.dock.shortcut() == Some(keys) {
            Owner::Nobody
        } else {
            match known(&keys.text()) {
                Owner::Nobody | Owner::Common(_) if !hotkeys::free(keys) => Owner::Program,
                Owner::Nobody => match (self.extra.shortcuts.holder(keys, self.extra.hotkeys), hotkeys::types(keys)) {
                    (Some(action), _) => Owner::Rustify(action),
                    (_, Some(c)) => Owner::Letter(c),
                    _ => Owner::Nobody,
                },
                owner => owner,
            }
        };
        Trial { keys: Some(keys), caps: keys.caps(), owner }
    }
    /// The pressed keys open the dock from now on.
    fn take_dock_keys(&mut self, now: f64) {
        let Some(keys) = self.v.dock_keys.trial.as_ref().and_then(|t| t.keys) else { return };
        self.extra.shortcuts.free(keys);
        let text = keys.text();
        self.extra.dock.combo = (text != USUAL).then_some(text);
        self.extra.dock.keys = 0;
        self.v.dock_keys.glad = Some(now);
        self.save()
    }

    /// The line with the keys. It unfolds to listen for others.
    pub fn dock_keys(&mut self, ui: &mut Ui) {
        let now = ui.ctx.time;
        self.v.dock_keys.drawn = now;
        if self.v.dock_keys.glad.is_some_and(|t| now - t > GLAD) {
            self.v.dock_keys = Recorder::default()
        }
        let open = self.v.dock_keys.open;
        let t = ui.ctx.animate_bool(ui.make_id("dock-keys-open"), open, Tuning::SMOOTH).clamp(0., 1.);
        let lost = !open && self.dock.as_ref().is_some_and(|d| d.link.taken.load(Ordering::Relaxed));
        let a = row(ui, SHUT + (OPEN - SHUT) * t);
        #[cfg(test)]
        {
            self.v.dock_keys.at = a
        }
        let theme = css::active();
        let fill = theme.surface_bg.map(|c| c.fade(0.45)).unwrap_or(Color::white(0.044));
        ui.painter().fill(a, look::ROW, fill.fade(theme.surface_opacity.unwrap_or(1.)));

        // What it is, and at the right the keys there are with the way to others.
        let caps = self.extra.dock.shortcut().map_or_else(Vec::new, Shortcut::caps);
        let label = if open { tr("Cancel") } else { tr("Change|keys") };
        let size = ui.ctx.measure(label, 14., Weight::Semibold).x + 34.;
        let mut x = a.width() - 14. - size;
        if pill(ui, "dock-keys-change", sub(a, x, 17., size, 36.), label, None, false) {
            self.v.dock_keys = Recorder { open: !open, drawn: now, ..Recorder::default() }
        }
        x -= 12.;
        let shown = ui.opacity;
        ui.opacity = shown * (1. - t);
        if caps.is_empty() {
            let words = tr("No keys");
            x -= ui.ctx.measure(words, 13.5, Weight::Medium).x;
            text(ui, sub(a, x, 0., a.width() - x, SHUT), words, 13.5, Weight::Medium, muted_color())
        }
        for cap in caps.iter().rev() {
            let wide = (ui.ctx.measure(cap, 13., Weight::Semibold).x + 18.).max(30.);
            x -= wide;
            key_cap(ui, sub(a, x, 20., wide, 28.), cap, 13., 0., None);
            x -= 6.
        }
        ui.opacity = shown;
        let w = (if open { a.width() - size - 26. } else { x } - 24.).max(60.);
        let title = snug(ui, tr("Open with keys"), TextStyle::new(15.).weight(Weight::Medium), w).size;
        text(ui, sub(a, 15., 11., w, 25.), tr("Open with keys"), title, Weight::Medium, text_color());
        let (words, color) = if lost {
            (tr("Another app has these keys now, so they do not open the dock."), WARM)
        } else {
            (tr("From any app and from games"), muted_color())
        };
        let about = clamp(ui, words, 13., Weight::Regular, w, 1);
        ui.painter().text(vec2(a.left() + 15., a.top() + 37.), &about, color);

        if t > 0.01 {
            ui.opacity = shown * ((t - 0.4) / 0.6).clamp(0., 1.);
            let clip = ui.clip;
            ui.clip = clip.intersect(a);
            self.dock_keys_heard(ui, sub(a, 0., SHUT, a.width(), OPEN - SHUT));
            ui.clip = clip;
            ui.opacity = shown
        }
    }
    /// The keys as they are held, and what there is to say about them.
    fn dock_keys_heard(&mut self, ui: &mut Ui, a: Rect) {
        let now = ui.ctx.time;
        let still = ui.ctx.theme.reduce_motion;
        let m = ui.ctx.input.modifiers;
        let (trial, glad) = (self.v.dock_keys.trial.clone(), self.v.dock_keys.glad.is_some());
        // Those of a new attempt take the place of the old ones as soon as something is held again.
        let caps = trial.as_ref().map_or_else(|| held(m), |t| t.caps.clone());
        let last = trial.is_some().then(|| caps.len() - 1);
        let light = trial.as_ref().map(|t| if t.owner == Owner::Nobody || glad { FINE } else { WARM });

        // Without Ctrl the keys shake their head.
        let missed = self.v.dock_keys.missed;
        let shook = since(ui.ctx, Id::new("dock-keys-missed"), missed);
        let age = (now - shook) as f32;
        let shake = if missed > 0 && !still && age < 0.5 { (age * 38.).sin() * 7. * (1. - age * 2.).powi(2) } else { 0. };

        const H: f32 = 46.;
        const GAP: f32 = 9.;
        let slots: [&str; 3] = ["Ctrl", "Alt", "Shift"];
        let there = |name: &str| caps.iter().take(last.unwrap_or(caps.len())).any(|c| c == name);
        // Every key has a place that opens and closes, so the others make room for it.
        let mut parts: Vec<(String, f32, f32, f32)> = Vec::new();
        for name in slots {
            let on = ui.ctx.animate_bool(ui.make_id(("dock-key", name)), there(name), Tuning::SNAP).clamp(0., 1.);
            let down = match name {
                "Ctrl" => m.command,
                "Alt" => m.alt,
                _ => m.shift,
            };
            let down = ui.ctx.animate_bool(ui.make_id(("dock-key-down", name)), down && !glad, Tuning::PRESS).clamp(0., 1.);
            parts.push((name.into(), on, down, ui.ctx.measure(name, 17., Weight::Semibold).x + 34.))
        }
        let name = last.map_or("", |n| caps[n].as_str());
        let landed = since(ui.ctx, Id::new("dock-key-last"), (name.to_owned(), caps.len()));
        let lands = if still || last.is_none() { 1. } else { ease_out(((now - landed) as f32 / 0.26).min(1.)) };
        let wide = if last.is_some() { (ui.ctx.measure(name, 17., Weight::Semibold).x + 34.).max(H) } else { H };
        let wide = ui.ctx.animate(ui.make_id("dock-key-wide"), wide, Tuning::SNAP);
        let total: f32 = parts.iter().map(|p| (p.3 + GAP) * p.1).sum::<f32>() + wide;
        let mut x = (a.width() - total) * 0.5 + shake;
        let shown = ui.opacity;
        for (name, on, down, wide) in &parts {
            if *on > 0.01 {
                let k = 0.7 + 0.3 * on;
                let b = Rect::from_center_size(a.min + vec2(x + wide * on * 0.5, 8. + H * 0.5), vec2(*wide, H) * k);
                ui.opacity = shown * on;
                key_cap(ui, b, name, 17. * k, *down, light)
            }
            x += (wide + GAP) * on;
        }
        let b = sub(a, x, 8., wide, H);
        if last.is_some() {
            ui.opacity = shown * lands;
            key_cap(ui, b.translate(vec2(0., -14. * (1. - lands))), name, 17., 1. - lands, light)
        } else {
            // The place of the key that is still to come breathes.
            let breath = if still { 0.5 } else { 0.5 - 0.5 * (now as f32 * 2.4).cos() };
            ui.opacity = shown;
            ui.painter().fill(b, 12., Color::white(0.03 + 0.03 * breath));
            ui.painter().stroke(b, 12., 1.5, accent_color().fade(0.35 + 0.45 * breath));
            ui.painter().icon(b.center(), 17., Icon::Plus, muted_color());
            if !still {
                ui.ctx.request_repaint()
            }
        }
        ui.opacity = shown;

        let keys = caps.join("+");
        let owner = trial.as_ref().map(|t| t.owner);
        let words = match owner {
            None if missed > 0 => tr("It has to start with Ctrl. Hold Ctrl, then press one or two more keys.").into(),
            None => tr("Hold Ctrl, then press one or two more keys.").into(),
            _ if glad => tf("{keys} opens the dock from now on.", &[("keys", &keys)]),
            Some(Owner::Nobody) => String::new(),
            Some(Owner::Windows(Some(what))) => tf("Windows keeps {keys} for itself: {what}.", &[("keys", &keys), ("what", tr(what))]),
            Some(Owner::Windows(None)) => tr("Windows keeps these keys for itself.").into(),
            Some(Owner::Program) => tf("Another app that is open uses {keys} already.", &[("keys", &keys)]),
            Some(Owner::Rustify(action)) => tf("Rustify uses {keys} already: {what}.", &[("keys", &keys), ("what", tr(action.label()))]),
            Some(Owner::Common(what)) => tf("Careful, {keys} is used in most apps: {what}. It would only open the dock.", &[("keys", &keys), ("what", tr(what))]),
            Some(Owner::Letter(c)) => tf("Careful, {keys} types {what} on your keyboard. It would only open the dock.", &[("keys", &keys), ("what", &c.to_string())]),
        };
        // New words come up from below.
        let came = since(ui.ctx, Id::new("dock-keys-words"), &words);
        let up = if still { 1. } else { ease_out(((now - came) as f32 / 0.3).min(1.)) };
        if up < 1. || lands < 1. || shake != 0. || glad {
            ui.ctx.request_repaint()
        }
        let l = clamp(ui, &words, 13.5, Weight::Medium, a.width() - 70., 2);
        let color = light.unwrap_or_else(muted_color);
        let sign = owner.map(|o| if o == Owner::Nobody || glad { Icon::CheckCircle } else { Icon::Warning });
        let room = if sign.is_some() { 24. } else { 0. };
        let at = a.min + vec2((a.width() - l.size.x - room) * 0.5 + room, 62. + 6. * (1. - up) + (36. - l.size.y) * 0.5);
        if let Some(sign) = sign {
            ui.painter().icon(vec2(at.x - 14., at.y + l.size.y * 0.5), 17., sign, color.fade(up))
        }
        let ink = if light.is_some() { text_color() } else { muted_color() };
        ui.painter().text(at, &l, ink.fade(up));

        // What can be done now.
        if glad {
            return;
        }
        let ask = trial.as_ref().is_some_and(|t| t.keys.is_some() && t.owner.yields());
        let choices: Vec<(&str, &str)> = match (ask, trial.is_some()) {
            (true, _) => vec![("use", tr("Use them anyway")), ("again", tr("Choose others|keys"))],
            (_, true) => vec![("again", tr("Choose others|keys"))],
            _ => {
                let own = self.extra.dock.combo.is_some() || self.extra.dock.keys > 0;
                let any = self.extra.dock.shortcut().is_some();
                [(own, ("usual", tr("Default keys"))), (any, ("none", tr("No keys")))].into_iter().filter(|c| c.0).map(|c| c.1).collect()
            }
        };
        let sizes: Vec<f32> = choices.iter().map(|c| ui.ctx.measure(c.1, 14., Weight::Semibold).x + 34.).collect();
        let mut x = (a.width() - sizes.iter().sum::<f32>() - 8. * (sizes.len().max(1) - 1) as f32) * 0.5;
        for ((key, label), size) in choices.into_iter().zip(sizes) {
            if pill(ui, ("dock-keys", key), sub(a, x, 108., size, 36.), label, None, key == "use") {
                match key {
                    "use" => self.take_dock_keys(now),
                    "again" => self.v.dock_keys = Recorder { open: true, drawn: now, ..Recorder::default() },
                    _ => {
                        self.extra.dock.keys = 0;
                        self.extra.dock.combo = (key == "none").then(String::new);
                        self.v.dock_keys = Recorder::default();
                        self.save()
                    }
                }
            }
            x += size + 8.
        }
    }
}

/// A key as on a keyboard: its top on a side that is seen until it is pressed down.
fn key_cap(ui: &mut Ui, a: Rect, name: &str, size: f32, down: f32, light: Option<Color>) {
    let deep = (a.height() * 0.09).max(2.);
    let corner = a.height() * 0.27;
    let top = rect(a.left(), a.top() + deep * down, a.width(), a.height() - deep);
    let on = ui.ctx.animate_bool(ui.make_id(("cap-light", name, size > 14.)), light.is_some(), Tuning::SMOOTH).clamp(0., 1.);
    let tint = light.unwrap_or(WHITE);
    let mut p: Painter = ui.painter();
    p.fill(rect(a.left(), a.top() + deep, a.width(), a.height() - deep), corner, Color::BLACK.fade(0.42));
    p.fill(top, corner, Color::hex(0x34343a).lerp(accent_color(), 0.55 * down).lerp(tint, 0.16 * on));
    p.stroke(top, corner, 1., Color::white(0.16).lerp(tint, 0.6 * on));
    drop(p);
    let c = top.center();
    let l = ui.layout_text(name, &TextStyle::new(size).weight(Weight::Semibold));
    ui.painter().text(c - l.size * 0.5, &l, WHITE)
}

#[test]
fn keys_that_are_used_elsewhere_are_known() {
    assert_eq!(known("Ctrl+C"), Owner::Common("Copy|keys"));
    assert_eq!(known("Ctrl+4"), Owner::Common("Go to a tab|keys"));
    assert!(!known("Ctrl+Shift+Escape").yields() && known("Ctrl+V").yields());
    assert_eq!(known(USUAL), Owner::Nobody);
    assert_eq!(known("Ctrl+F8"), Owner::Nobody);
    // Every one can be pressed, and is written as the keys are.
    for (keys, _) in COMMON {
        match Shortcut::parse(keys) {
            Some(s) => assert_eq!(s.text(), keys),
            None => assert!(keys.ends_with("Tab") || keys.ends_with("Enter"), "{keys}"),
        }
    }
}
#[test]
fn keys_of_older_versions_still_open_the_dock() {
    let of = |s: &str| serde_json::from_str::<Options>(s).unwrap().shortcut().map(Shortcut::text);
    assert_eq!(of("{}").as_deref(), Some(USUAL));
    assert_eq!(of(r#"{"keys":1}"#).as_deref(), Some(OLD));
    assert_eq!(of(r#"{"keys":2}"#), None);
    assert_eq!(of(r#"{"combo":""}"#), None);
    assert_eq!(of(r#"{"keys":1,"combo":"Ctrl+Shift+D"}"#).as_deref(), Some("Ctrl+Shift+D"));
    // Nothing that is typed all day, whatever the file says.
    assert_eq!(of(r#"{"combo":"D"}"#).as_deref(), Some(USUAL));
}
