//! The translation below the lines of a song: when it is asked for, how it unfolds, and its settings.
use crate::nacre::line;
use crate::*;
use look::smooth;
use rustify_core::deepl;
use rustify_core::lyrics::Lyrics;
use rustify_core::translate::{self, By, Translated, Trouble, LANGUAGES};

/// Size of the translation next to the words it stands below.
pub const SIZE: f32 = 0.54;

/// A song in one language.
#[derive(Clone)]
pub enum Said {
    Waiting,
    Found(Arc<Translated>),
    Nothing(Trouble),
}
/// The account or the key for DeepL, in the settings.
#[derive(Default)]
pub struct Key {
    /// What is typed into the field for the key.
    pub draft: String,
    /// Whether there is one, once that was looked up.
    pub known: Option<bool>,
    /// Whether an account is signed in, once that was looked up.
    pub account: Option<bool>,
    /// The sign-in that waits for the browser.
    pub waiting: Option<tokio::task::AbortHandle>,
    /// Whether the field for the key is unfolded.
    pub typing: bool,
}

/// How much room the translation of a line of this size takes.
pub fn style(style: &TextStyle, wrap: f32) -> TextStyle {
    TextStyle { size: (style.size * SIZE).max(12.), weight: Weight::Semibold, ..style.wrap(wrap) }
}
/// How far the translation of a line has unfolded, `away` lines from the one that is sung. They follow
/// each other outwards from there.
pub fn unfolded(t: f32, away: usize) -> f32 {
    smooth((t * 1.5 - 0.0625 * away.min(8) as f32).clamp(0., 1.))
}
/// The language the lyrics are translated into.
pub fn target(extra: &Extras) -> String {
    if LANGUAGES.iter().any(|(code, _)| *code == extra.translate_to) {
        return extra.translate_to.clone();
    }
    let own = translate::short(crate::i18n::tag());
    if LANGUAGES.iter().any(|(code, _)| *code == own) { own } else { "en".into() }
}
fn place(uri: &str, to: &str) -> String {
    format!("{to} {uri}")
}
/// Whether there is something to translate at all.
pub fn wanted(l: &Lyrics, to: &str) -> bool {
    l.language.as_deref().is_none_or(|own| translate::short(own) != to) && l.lines.iter().any(|l| l.words.chars().any(char::is_alphabetic))
}

impl Desk {
    /// The translation of a song. It is asked for when it is switched on, and stays at hand after that.
    /// Without `ask` only what is there already is looked at.
    pub fn said(&mut self, uri: &str, l: &Lyrics, ask: bool) -> Option<Arc<Translated>> {
        let to = target(&self.extra);
        let key = place(uri, &to);
        match self.v.said.get(&key) {
            Some(Said::Found(found)) if found.lines.len() == l.lines.len() => return Some(found.clone()),
            Some(Said::Waiting | Said::Nothing(_)) => return None,
            _ => {}
        }
        if ask && self.extra.translate && wanted(l, &to) {
            if self.v.said.len() >= 40 {
                self.v.said.retain(|_, s| matches!(s, Said::Waiting))
            }
            self.v.said.insert(key.clone(), Said::Waiting);
            self.jobs.translate(key, l.clone(), to);
        }
        None
    }
    pub fn said_arrived(&mut self, ctx: &mut Context, key: String, found: Result<Translated, Trouble>) {
        if let (Err(e), true) = (&found, self.extra.translate) {
            let why = match e {
                Trouble::Key if deepl::signed_in() => Some(tr("DeepL asks you to sign in again.")),
                Trouble::Key => Some(tr("DeepL does not know this key.")),
                Trouble::Spent => Some(tr("The free translations of today are used up. With a DeepL account you get more.")),
                Trouble::Failed => Some(tr("Couldn't translate these lyrics.")),
                Trouble::Same => None,
            };
            if let Some(why) = why {
                ctx.toast(Some(Icon::Globe), why)
            }
        }
        self.v.said.insert(key, match found {
            Ok(found) => Said::Found(Arc::new(found)),
            Err(e) => Said::Nothing(e),
        });
        ctx.request_repaint()
    }
    /// Switches it on or off. What failed gets another try.
    pub fn translate(&mut self) {
        self.extra.translate ^= true;
        self.v.said.retain(|_, s| !matches!(s, Said::Nothing(_)));
        self.save()
    }
    /// Whether the translation of this song is on its way, and who made it once it is there.
    pub fn said_state(&self, uri: &str) -> (bool, Option<By>) {
        match self.v.said.get(&place(uri, &target(&self.extra))) {
            Some(Said::Waiting) => (true, None),
            Some(Said::Found(found)) => (false, Some(found.by)),
            _ => (false, None),
        }
    }

    pub fn said_settings(&mut self, ui: &mut Ui) {
        let about = tr("Below each line, in your language. Only the words of the song are sent, nothing about you.");
        if nacre::effect(ui, tr("Translate lyrics"), about, self.extra.translate) {
            self.translate()
        }
        let open = ui.ctx.animate_bool(ui.make_id("said-open"), self.extra.translate, Tuning::new(0.4, 1.)).clamp(0., 1.);
        if open < 0.004 {
            return;
        }
        let page = ui.opacity;
        ui.opacity = page * smooth(open * 1.6 - 0.6);
        let b = line(ui, tr("Translate into"));
        let names: Vec<&str> = LANGUAGES.iter().map(|l| l.1).collect();
        let now = target(&self.extra);
        let mut picked = LANGUAGES.iter().position(|(code, _)| *code == now).unwrap_or(0);
        if ui.in_rect("said-to", b, |ui| ComboBox::new(&mut picked, &names).width(b.width()).max_height(220.).show(ui)) {
            self.extra.translate_to = LANGUAGES[picked].0.into();
            self.save()
        }
        self.key_row(ui);
        ui.opacity = page;
    }
    /// Opens the browser on the page of DeepL.
    fn deepl_in(&mut self) {
        let words = deepl::Farewell {
            done: tr("You are signed in to DeepL").into(),
            failed: tr("DeepL did not sign you in").into(),
            back: tr("You can close this page and go back to Rustify.").into(),
        };
        self.v.deepl.waiting = Some(self.jobs.deepl_in(words));
    }
    /// The page to open, or how the sign-in went.
    pub fn deepl_said(&mut self, ctx: &mut Context, said: Result<Option<String>, Trouble>) {
        if self.v.deepl.waiting.is_none() {
            return;
        }
        match said {
            Ok(Some(url)) => return ctx.host_commands.push(rust_glass::context::HostCommand::OpenUrl(url)),
            Ok(None) => {
                self.v.deepl.account = Some(true);
                self.v.deepl.typing = false;
                // DeepL may do better on what is there already.
                self.v.said.clear();
                ctx.toast(Some(Icon::Check), tr("You are signed in to DeepL"))
            }
            Err(_) => ctx.toast(Some(Icon::Warning), tr("DeepL did not sign you in")),
        }
        self.v.deepl.waiting = None;
        ctx.request_repaint()
    }
    /// DeepL: the account it is signed in with, and below it the key for those who have one.
    fn key_row(&mut self, ui: &mut Ui) {
        let account = *self.v.deepl.account.get_or_insert_with(deepl::signed_in);
        let known = *self.v.deepl.known.get_or_insert_with(|| translate::key().is_some());
        let waits = self.v.deepl.waiting.is_some();
        let about = if account || known {
            tr("DeepL translates your lyrics.")
        } else {
            tr("Works without an account through MyMemory, for a few songs a day. With a DeepL account, a free one too, it is better and lasts longer.")
        };
        let about = ui.layout_text(about, &TextStyle::new(13.).wrap((ui.available_width() - 30.).max(1.)));
        let below = !account && (known || self.v.deepl.typing);
        let more = ui.ctx.animate_bool(ui.make_id("deepl-more"), below, Tuning::new(0.36, 1.)).clamp(0., 1.);
        let a = row(ui, 104. + about.size.y + 48. * more);
        let theme = css::active();
        let fill = theme.surface_bg.map(|c| c.fade(0.45)).unwrap_or(Color::white(0.044));
        ui.painter().fill(a, look::ROW, fill.fade(theme.surface_opacity.unwrap_or(1.)));
        text(ui, sub(a, 15., 11., a.width() - 30., 25.), "DeepL", 15., Weight::Medium, text_color());
        ui.painter().text(vec2(a.left() + 15., a.top() + 37.), &about, muted_color());

        let page = ui.opacity;
        let y = a.top() + 53. + about.size.y;
        let wide = |ui: &mut Ui, s: &str| ui.ctx.measure(s, 14., Weight::Semibold).x + 34.;
        // One of three things is there, and each one grows in where the last one was.
        let at = |ui: &mut Ui, n: usize| turned(ui, ui.make_id(("deepl-now", n)), n == if account { 2 } else { waits as usize });
        let (start, wait, done) = (at(ui, 0), at(ui, 1), at(ui, 2));
        if account {
            ui.opacity = page * done;
            let mark = vec2(a.left() + 29., y + 18.);
            let disc = Rect::from_center_size(mark, Vec2::splat(28. * (0.5 + 0.5 * done)));
            ui.painter().fill(disc, Corner::Capsule, accent_color().fade(0.16));
            ui.painter().icon(mark, 17. * (0.4 + 0.6 * done), Icon::Check, accent_color());
            let w = wide(ui, tr("Sign out"));
            text(ui, rect(a.left() + 53. + 8. * (1. - done), y, a.width() - 80. - w, 36.), tr("You are signed in to DeepL"), 14., Weight::Medium, text_color());
            if pill(ui, "deepl-out", rect(a.right() - 15. - w, y, w, 36.), tr("Sign out"), None, false) {
                self.v.deepl.account = Some(false);
                self.jobs.deepl_out()
            }
        } else if waits {
            ui.opacity = page * wait;
            // Three pearls on their way to the browser and back.
            let time = ui.ctx.time as f32;
            for n in 0..3 {
                let up = (time * 4.2 - n as f32 * 0.75).sin().max(0.);
                let c = vec2(a.left() + 23. + 15. * n as f32, y + 19. - 5. * up * up);
                stats::pearl(&mut ui.painter(), c, (8. + 2.5 * up) * (0.4 + 0.6 * wait), 0.55 + 0.45 * up, n as f32 / 3.);
            }
            let w = wide(ui, tr("Cancel"));
            text(ui, rect(a.left() + 70., y, a.width() - 100. - w, 36.), tr("Finish in your browser"), 14., Weight::Medium, text_color());
            if pill(ui, "deepl-stop", rect(a.right() - 15. - w, y, w, 36.), tr("Cancel"), None, false) {
                if let Some(job) = self.v.deepl.waiting.take() {
                    job.abort()
                }
            }
            ui.ctx.request_repaint()
        } else {
            ui.opacity = page * start;
            let w = wide(ui, tr("Sign in with DeepL"));
            if pill(ui, "deepl-in", rect(a.left() + 15., y, w, 36.), tr("Sign in with DeepL"), None, true) {
                self.deepl_in()
            }
            if !known {
                let s = if self.v.deepl.typing { tr("Without a key") } else { tr("I have a key") };
                let w2 = wide(ui, s);
                if pill(ui, "deepl-typing", rect(a.left() + 23. + w, y, w2, 36.), s, None, false) {
                    self.v.deepl.typing ^= true
                }
            }
        }
        if more > 0.02 && !account {
            ui.opacity = page * smooth(more * 1.6 - 0.6);
            self.key_field(ui, rect(a.left() + 15., a.bottom() - 51., a.width() - 30., 36.), known)
        }
        ui.opacity = page;
    }
    /// The key for DeepL. It is typed once and never shown again.
    fn key_field(&mut self, ui: &mut Ui, a: Rect, known: bool) {
        let wide = |ui: &mut Ui, s: &str| ui.ctx.measure(s, 14., Weight::Semibold).x + 34.;
        if known {
            ui.painter().icon(vec2(a.left() + 12., a.center().y), 18., Icon::Check, accent_color());
            let w = wide(ui, tr("Remove key"));
            text(ui, rect(a.left() + 31., a.top(), a.width() - 45. - w, 36.), tr("Your key is saved, encrypted on this PC."), 14., Weight::Medium, text_color());
            if pill(ui, "deepl-forget", rect(a.right() - w, a.top(), w, 36.), tr("Remove key"), None, false) && translate::keep_key("") {
                self.v.deepl.known = Some(false);
            }
            return;
        }
        let w = wide(ui, tr("Save"));
        let field = (a.width() - 8. - w).max(80.);
        let r = ui.in_rect("deepl-key", rect(a.left(), a.top(), field, 36.), |ui| {
            ui.add(TextEdit::new(&mut self.v.deepl.draft).password().hint(tr("Paste your DeepL key")).width(field))
        });
        self.v.editing |= r.focused;
        let ready = !self.v.deepl.draft.trim().is_empty();
        let enabled = ui.enabled;
        ui.enabled &= ready;
        if pill(ui, "deepl-save", rect(a.left() + 8. + field, a.top(), w, 36.), tr("Save"), None, ready) {
            let draft = std::mem::take::<String>(&mut self.v.deepl.draft);
            if translate::keep_key(&draft) {
                self.v.deepl.known = Some(true);
                self.v.said.clear()
            } else {
                ui.ctx.toast(Some(Icon::Warning), tr("Couldn't save your key."))
            }
        }
        ui.enabled = enabled
    }
    /// Who translated it, for the line below the lyrics.
    pub fn said_by(&self, uri: &str) -> Option<String> {
        let by = self.said_state(uri).1.filter(|_| self.extra.translate)?;
        Some(tf("Translated by {name}", &[("name", by.name())]))
    }
}

#[test]
fn it_unfolds_from_the_line_that_is_sung() {
    assert_eq!((unfolded(0., 0), unfolded(1., 0), unfolded(1., 30)), (0., 1., 1.));
    assert!(unfolded(0.4, 0) > unfolded(0.4, 3) && unfolded(0.4, 3) > unfolded(0.4, 8));
}
#[test]
fn the_language_of_the_app_is_the_first_guess() {
    let mut extra = Extras::default();
    assert_eq!(target(&extra), translate::short(crate::i18n::tag()));
    extra.translate_to = "ja".into();
    assert_eq!(target(&extra), "ja");
    let line = rustify_core::lyrics::LyricLine { words: "Away".into(), ..Default::default() };
    let l = Lyrics { lines: vec![line], language: Some("ja-JP".into()), ..Default::default() };
    assert!(!wanted(&l, "ja") && wanted(&l, "fr"));
}
