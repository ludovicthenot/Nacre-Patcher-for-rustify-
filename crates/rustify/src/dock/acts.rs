//! Small scenes the dock plays: it presents a new song, gives thanks for a
//! heart and sings along.
use super::face::{Face, Row};
use super::*;
use look::{ease_out, smooth};
use rust_glass::{animation::Spring, paint::Feather, paint::Ink, ui::Ui};

/// Seconds a new song is presented, counted from its cover.
const HAIL: f64 = 2.3;
/// It does not wait longer than this for a cover that is slow to come.
const HAIL_MOST: f64 = 4.2;
/// How much taller and wider the dock is meanwhile.
pub const HAIL_TALL: f32 = 14.;
pub const HAIL_WIDE: f32 = 13.;
/// Seconds of the thanks for a heart.
const LOVE: f32 = 1.45;
/// Widest line of a song at rest.
const VERSE_WIDE: f32 = 350.;
/// Seconds it says that a song has no lyrics.
const SORRY: f64 = 2.8;
/// A line shows itself a little early, so it can be read in time.
const EARLY: u64 = 140;
const ARRIVE: f32 = 0.44;
const SPREAD: f32 = 0.26;

/// The lines of a song with the moment each of them starts.
pub type Lines = Arc<Vec<(u64, String)>>;

/// The line that is sung at `at`, and when it is over.
fn line_at(lines: &[(u64, String)], at: u64) -> (Option<usize>, Option<u64>) {
    let next = lines.partition_point(|l| l.0 <= at);
    let now = next.checked_sub(1).filter(|n| lines[*n].1.chars().any(char::is_alphanumeric));
    (now, lines.get(next).map(|l| l.0))
}

#[derive(Default)]
pub struct Acts {
    /// When the song changed in sight.
    hail_at: Option<f64>,
    pub hail: f32,
    /// The song and whether it was liked a moment ago.
    heart: (String, bool),
    loved_at: Option<f64>,
    /// The line that is shown, the one before it, and since when.
    verse: Option<String>,
    before: Option<String>,
    verse_at: f64,
    /// Start and end of the line in the song.
    spell: (u64, u64),
    /// The button was pressed for the lyrics, which may still be on their way.
    asked: Option<f64>,
    /// Since when it says that there are none.
    none_at: Option<f64>,
    /// How far lines take the place of the name, or of the artist in the open dock.
    pub sung: f32,
}

impl Face {
    pub(super) fn present(&mut self, now: f64) {
        self.acts.hail_at = Some(now);
    }

    /// Decides what is played now.
    pub(super) fn act(&mut self, ctx: &mut Context, liked: bool, now: f64) {
        let quiet = self.state.still || self.open || self.tucked || !self.state.song();
        let until = self.acts.hail_at.map(|t| (self.cover_at.max(t) + HAIL).min(t + HAIL_MOST));
        let left = until.map_or(0., |t| t - now);
        if left <= 0. || quiet {
            self.acts.hail_at = None;
        } else {
            ctx.request_repaint_after(Duration::from_secs_f64(left + 0.001));
        }
        let hails = self.acts.hail_at.is_some();
        let tuning = if hails { Tuning::new(0.44, 0.74) } else { Tuning::new(0.42, 1.) };
        self.acts.hail = ctx.animate_bool(Id::new("dock-hail"), hails, tuning);

        let known = self.acts.heart.0 == self.state.uri;
        if known && liked && !self.acts.heart.1 && !self.state.still {
            self.acts.loved_at = Some(now);
        } else if !liked || !known {
            self.acts.loved_at = None;
        }
        if !known || liked != self.acts.heart.1 {
            self.acts.heart = (self.state.uri.clone(), liked);
        }
        if self.love(now).is_some() {
            ctx.request_repaint();
        }

        let sings = self.state.options.sings() && self.state.can_sing && self.state.song();
        if self.acts.asked.is_some_and(|t| !known || !sings || now - t > 12.) {
            self.acts.asked = None;
        }
        if let Some(lines) = self.state.lines.as_ref().filter(|_| self.acts.asked.is_some()) {
            self.acts.asked = None;
            self.acts.none_at = lines.is_empty().then_some(now);
        }
        let sorry = self.acts.none_at.map(|t| t + SORRY - now).filter(|left| *left > 0. && sings && known);
        if let Some(left) = sorry {
            ctx.request_repaint_after(Duration::from_secs_f64(left + 0.001));
        } else {
            self.acts.none_at = None;
        }
        let none = tr("No lyrics found for this track.").to_owned();
        // Lines rest over a game, like everything else, unless somebody looks.
        let line = match (&self.state.lines, sings && (!self.frozen || self.open)) {
            _ if sorry.is_some() => {
                self.acts.spell = (0, 1);
                Some(&none)
            }
            (Some(lines), true) => {
                let at = self.state.position_now() + EARLY;
                let (n, next) = line_at(lines, at);
                if let Some(next) = next.filter(|_| self.state.playing) {
                    ctx.request_repaint_after(Duration::from_millis(next - at + 1));
                }
                if let Some(n) = n {
                    self.acts.spell = (lines[n].0, next.unwrap_or(self.state.duration));
                }
                n.map(|n| &lines[n].1)
            }
            _ => None,
        };
        if line != self.acts.verse.as_ref() {
            let line = line.cloned();
            self.acts.before = std::mem::replace(&mut self.acts.verse, line);
            self.acts.verse_at = now;
        }
        let sings = self.acts.verse.is_some() && !hails;
        self.acts.sung = ctx.animate_bool(Id::new("dock-verse"), sings, Tuning::new(0.30, 1.)).clamp(0., 1.);
    }

    /// The button in the open dock.
    pub(super) fn sing(&mut self, on: bool, now: f64) {
        self.acts.asked = on.then_some(now);
        self.acts.none_at = None;
    }

    /// How much a song without lines takes the light from the button.
    pub(super) fn speechless(&self) -> bool {
        self.state.options.sings() && self.state.lines.as_ref().is_some_and(|l| l.is_empty())
    }

    /// Whether something here changes the size of the dock at rest.
    pub(super) fn acting(&self) -> bool {
        self.acts.hail.abs() > 0.004
    }

    /// Width of the line at rest, if one is sung.
    pub(super) fn verse_width(&self, ctx: &mut Context) -> Option<f32> {
        let line = self.acts.verse.as_ref().filter(|_| self.acts.hail_at.is_none())?;
        let size = 12.5 * self.state.options.letters;
        Some((ctx.measure(line, size, Weight::Semibold).x + 1.).min(VERSE_WIDE).ceil())
    }

    /// Seconds since a heart was given, while it is celebrated.
    pub(super) fn love(&self, now: f64) -> Option<f32> {
        self.acts.loved_at.map(|t| (now - t) as f32).filter(|age| *age < LOVE)
    }

    /// How much the heart takes the place of the bars at rest.
    pub(super) fn love_room(&self, now: f64) -> f32 {
        self.love(now).map_or(0., |age| smooth(age / 0.14) * (1. - smooth((age - LOVE + 0.30) / 0.30)))
    }

    /// The light of a given heart runs through the body.
    pub(super) fn glow(&self, ui: &mut Ui, body: Rect, from: Vec2, now: f64) {
        let Some(age) = self.love(now) else { return };
        let q = (age / 0.95).min(1.);
        let c = accent_color();
        let reach = 14. + body.width() * 0.9 * ease_out(q);
        let mut p = ui.painter();
        let mask = p.add_mask(body, Corner::Radius(14. + 14. * (body.height() / OPEN_TALL).min(1.)), false, Feather::default());
        p.with_mask(mask, |p| {
            let ball = Rect::from_center_size(from, Vec2::splat(reach));
            p.shadow(ball, Corner::Capsule, 26. + reach * 0.35, c.fade(0.34 * (1. - q).powf(1.4)));
        });
    }

    /// The heart at rest: the bars close up into it.
    pub(super) fn heart_at_rest(&self, ui: &mut Ui, at: Vec2, now: f64) {
        let Some(age) = self.love(now) else { return };
        let room = self.love_room(now);
        let c = accent_color();
        touch::heart(ui, at, 15. * (0.5 + 0.5 * room), 1., 0., c, c.fade(room), age - 0.06, true);
    }

    /// Pearls roll from the button to the cover, which jumps a little for each.
    /// Returns how much larger the cover is.
    pub(super) fn pearls(&self, ui: &mut Ui, from: Vec2, to: Vec2, now: f64) -> f32 {
        const COUNT: usize = 5;
        const FLY: f32 = 0.52;
        let Some(age) = self.love(now) else { return 0. };
        let mut p = ui.painter();
        let mut jump = 0.;
        for n in 0..COUNT {
            let own = age - 0.14 - 0.065 * n as f32;
            let q = own / FLY;
            if q >= 1. {
                let since = own - FLY;
                jump += 0.016 * (-9. * since).exp() * (since * 60.).min(1.);
            } else if q > 0. {
                let turn = n as f32 - (COUNT - 1) as f32 * 0.5;
                // Slow away from the button, fast into the cover.
                let along = q * q * (1.6 - 0.6 * q);
                let arch = (std::f32::consts::PI * along).sin();
                let at = from.lerp(to, along) + vec2(0., arch * (9. * turn - 6.));
                let size = 7. - 0.6 * turn.abs();
                let hue = [meter::ROSE, meter::SKY, accent_color(), meter::MINT, PEARL][n];
                let alpha = smooth(q * 6.) * (1. - smooth((q - 0.86) / 0.14));
                p.shadow(Rect::from_center_size(at, Vec2::splat(size)), Corner::Capsule, 6., hue.fade(0.5 * alpha));
                p.fill(Rect::from_center_size(at, Vec2::splat(size)), Corner::Capsule, hue.lerp(WHITE, 0.45).fade(alpha));
            }
        }
        jump
    }

    /// The line that is sung, in the place of the name, and in that of the artist in the open dock.
    pub(super) fn verse(&self, ui: &mut Ui, body: Rect, t: f32, now: f64) {
        let (rest, open) = (1. - smooth(t / 0.25), smooth((t - 0.40) / 0.45));
        let k = self.state.options.letters;
        let (size, area, rest) = if open > 0. {
            (13. * k, face::below(&self.state, body), open)
        } else {
            let wide = (body.width() - 50.).max(1.);
            (12.5 * k, rect(body.left() + 35., body.top() + body.height().min(face::REST) * 0.5 - 13., wide, 26.), rest)
        };
        let wide = area.width();
        let shown = self.acts.sung * rest;
        if rest < 0.01 {
            return;
        }
        let row = Row { area, size, rest: size, weight: Weight::Semibold, color: text_color().fade(shown) };
        let age = (now - self.acts.verse_at) as f32;
        if let Some(old) = &self.acts.before {
            arrive(ui, old, &Row { color: text_color().fade(rest), ..row }, age, true, 1., accent_color(), 0.);
        }
        let Some(line) = self.acts.verse.as_ref().filter(|_| shown > 0.01) else { return };
        // A line that is too long moves on while it is sung.
        let over = ui.ctx.measure(line, size, Weight::Semibold).x + 2. - wide;
        let slide = if over > 2. && !self.state.still {
            let (start, end) = self.acts.spell;
            let q = (self.state.position_now() + EARLY).saturating_sub(start) as f32 / (end - start).clamp(1, 9_000) as f32;
            if self.state.playing && q < 0.9 {
                ui.ctx.request_repaint_after(Duration::from_millis(33));
            }
            over * smooth((q - 0.22) / 0.60)
        } else {
            0.
        };
        arrive(ui, line, &row, age - if self.acts.before.is_some() { 0.08 } else { 0. }, false, 1., accent_color(), slide);
    }
}
/// Height of the open dock, which makes its corners round.
const OPEN_TALL: f32 = face::OPEN.y;
const PEARL: Color = meter::PEARL;

/// How long a line needs to come or go.
pub fn arrival(s: &str) -> f32 {
    ARRIVE + SPREAD * (s.chars().count() as f32 / 24.).min(1.) + 0.35
}

/// Letters drop in one after the other, in the color of the song, and cool
/// down to that of the text. With `leave` they shrink away in the same
/// direction. `slide` moves the line to the left.
#[allow(clippy::too_many_arguments)]
pub fn arrive(ui: &mut Ui, s: &str, r: &Row, age: f32, leave: bool, sign: f32, hue: Color, slide: f32) {
    let s = s.lines().next().unwrap_or("");
    let l = ui.layout_text(s, &TextStyle::new(r.size).weight(r.weight));
    let over = l.size.x - r.area.width();
    let ppp = ui.ctx.pixels_per_point;
    let on = |v: f32| (v * ppp).round() / ppp;
    let pos = vec2(on(r.area.left()) - slide, on(r.area.center().y - l.size.y * 0.5));
    let still = ui.ctx.theme.reduce_motion;
    if leave && (still || age > ARRIVE + SPREAD) {
        return;
    }
    let moves = !still && age < arrival(s);
    if moves {
        ui.ctx.request_repaint();
    }
    let feather = Feather { left: slide.min(14.), right: (over + 2. - slide).clamp(0., 20.), ..Default::default() };
    let long = over > 0.5;
    let count = s.chars().count().max(1) as f32;
    let spread = SPREAD * (count / 24.).min(1.);
    let len = s.len().max(1) as f32;
    let mut p = ui.painter();
    let mask = long.then(|| p.add_mask(r.area.expand2(vec2(0., 10.)), 0., false, feather));
    let draw = |p: &mut rust_glass::Painter| {
        if !moves {
            return p.text_scaled_fill(pos, &l, [r.color, r.color], 1., pos, |_| (0., 0.));
        }
        let clear = r.color.fade(0.);
        p.text_kinetic(pos, &l, [clear, r.color], 1., pos, |byte| {
            let own = age - spread * byte as f32 / len;
            if leave {
                let q = (own / 0.17).clamp(0., 1.);
                return Ink { fill: 1., lift: sign * 0.75 * q * q, grow: -0.35 * q, word: byte, tint: Some(r.color.fade((1. - q).powi(2))), front: None };
            }
            let q = (own / ARRIVE).clamp(0., 1.);
            // A soft landing with a small swing.
            let gone = (-7.5 * q).exp() * (6.5 * q).cos() * (1. - q);
            let warm = 1. - smooth((own - 0.10) / 0.55);
            let c = r.color.lerp(hue.fade(r.color.a), 0.9 * warm).fade(smooth(q * 3.2));
            Ink { fill: 1., lift: -sign * 0.85 * gone, grow: 0.30 * gone.abs(), word: byte, tint: Some(c), front: None }
        })
    };
    match mask {
        Some(m) => p.with_mask(m, |p| draw(p)),
        None => draw(&mut p),
    }
}

/// The spring behind the presentation, for the first frame.
pub fn ready(ctx: &mut Context) {
    ctx.set(Id::new("dock-hail"), Spring::new(0.));
    ctx.set(Id::new("dock-verse"), Spring::new(0.));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_line_is_there_from_its_start_to_the_next() {
        let l: Vec<(u64, String)> = [(1_000, "One"), (3_000, "♪"), (5_000, "Two")].map(|(t, s)| (t, s.into())).into();
        assert_eq!(line_at(&l, 0), (None, Some(1_000)));
        assert_eq!(line_at(&l, 1_000), (Some(0), Some(3_000)));
        assert_eq!(line_at(&l, 4_000), (None, Some(5_000)));
        assert_eq!(line_at(&l, 9_000), (Some(2), None));
        assert_eq!(line_at(&[], 9_000), (None, None));
    }
}
