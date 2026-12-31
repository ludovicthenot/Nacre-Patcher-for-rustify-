//! What opens after an update: one card from Nacre with the news. Around the turn of the year it
//! wishes a happy one: the song the listener played the most begins, and the shell sends up a few pearls
//! that burst like fireworks.
use super::*;

/// What Nacre Patcher brought since the last version. In a small window the last ones are left out.
/// Goes with the version, so write it anew for each.
const NEWS: [(Icon, &str, &str); 5] = [
    (Icon::Globe, "Lyrics in your language", "Translated below each line, as it is sung"),
    (Icon::Star, "Your Wrapped", "Your music as a story that is only yours"),
    (Icon::MiniPlayer, "The dock and the small player", "Drawn anew, with the lyrics in them"),
    (Icon::Infinity, "8D audio", "In the equalizer: the song goes around your head"),
    (Icon::Mic, "Concerts", "When your artists play, and where"),
];
const LINE: f32 = 46.;
/// How high the sky is, in which the shell sits.
const SKY_HIGH: f32 = 142.;
const WARM: Color = Color::hex(0xffdf9e);

/// Seconds after the start, where it bursts from the middle of the sky, and how far it reaches.
const PEARLS: [(f32, Vec2, f32); 6] = [
    (0.75, vec2(-98., 50.), 40.),
    (1.10, vec2(94., 46.), 44.),
    (1.50, vec2(-26., 32.), 30.),
    (2.25, vec2(138., 72.), 31.),
    (2.55, vec2(-140., 76.), 32.),
    (2.90, vec2(40., 36.), 38.),
];
/// How long a pearl rises and how long its sparks are seen, in seconds.
const RISE: f32 = 0.62;
const GLOW: f32 = 1.35;
/// From the first start until the last spark is gone.
const SHOW: f32 = 2.90 + RISE + GLOW;
/// The first one goes up this long after the start of a show.
const LEAD: f32 = PEARLS[0].0 - 0.12;
/// How long the sound of a show is.
pub const LONG: f32 = SHOW + 0.7;
/// The song that belongs to the card is the first one of the last year.
pub const REACH: account::Reach = account::Reach::Year;
const TILE: f32 = 58.;

/// The song that plays with the card.
#[derive(Default)]
pub enum Song {
    #[default]
    Asked,
    Plays(Track),
    /// Something played already, or there is none.
    Quiet,
}

/// What is heard of the show from `skip` seconds on.
pub fn bangs(skip: f32) -> Vec<bang::Bang> {
    let one = |(start, to, reach): (f32, Vec2, f32)| bang::Bang { at: start + RISE - skip, side: to.x / 150., size: reach / 44., rise: RISE };
    PEARLS.into_iter().map(one).collect()
}

/// The year to wish for: the next one in the last days of December, this one until the end of January.
pub fn new_year((y, m, d): (i64, i64, i64)) -> Option<i64> {
    match (m, d) {
        (12, 26..) => Some(y + 1),
        (1, _) => Some(y),
        _ => None,
    }
}
pub fn today() -> (i64, i64, i64) {
    civil_from_days(ledger::clock().div_euclid(86_400))
}

/// The pearls `age` seconds after the start. `from` is the shell, `sky` the middle of its upper edge.
fn fireworks(p: &mut rust_glass::Painter, sky: Vec2, from: Vec2, age: f32, light: Color) {
    for (n, (start, to, reach)) in PEARLS.into_iter().enumerate() {
        let age = age - start;
        if !(0. ..RISE + GLOW).contains(&age) {
            continue;
        }
        let hue = [WARM, light, PEARL][n % 3];
        let goal = sky + to;
        // It goes up in a curve and is slowest where it bursts.
        let way = |t: f32| {
            let t = t.clamp(0., 1.);
            let up = 1. - (1. - t) * (1. - t);
            vec2(from.x + (goal.x - from.x) * (0.75 * t + 0.25 * t * t), from.y + (goal.y - from.y) * up)
        };
        if age < RISE {
            let t = age / RISE;
            for k in 0..9 {
                let back = k as f32 / 9.;
                let at = way(t - 0.17 * back);
                p.fill(Rect::from_center_size(at, Vec2::splat(4. - 2.6 * back)), Corner::Capsule, hue.fade((1. - back).powi(2) * smooth(t * 8.)));
            }
            continue;
        }
        let t = (age - RISE) / GLOW;
        let flash = (1. - t * 4.).max(0.);
        if flash > 0. {
            p.shadow(Rect::from_center_size(goal, Vec2::splat(reach * 0.7)), Corner::Capsule, reach * 0.8, hue.fade(0.55 * flash));
        }
        let open = 1. - (1. - t).powi(4);
        let fade = 1. - t * t;
        for (ring, count, far) in [(0, 16, 1.), (1, 9, 0.56)] {
            let hue = if ring == 0 { hue } else { Color::WHITE };
            for k in 0..count {
                // None flies quite as far as the next one.
                let odd = ((k * 7 + n * 5 + ring * 3) % 5) as f32 / 5.;
                let angle = (k as f32 + 0.3 * odd + 0.5 * ring as f32) / count as f32 * std::f32::consts::TAU + n as f32;
                let r = reach * far * (0.84 + 0.2 * odd);
                let spark = |open: f32, t: f32| goal + vec2(angle.cos(), angle.sin()) * r * open + vec2(0., 15. * t * t);
                let at = spark(open, t);
                let near = Rect::from_center_size(at, Vec2::splat(3.6 - 2.2 * t));
                p.fill(near, Corner::Capsule, hue.fade(fade));
                // A short tail, as long as it is fast.
                let before = (t - 0.05).max(0.);
                let tail = spark(1. - (1. - before).powi(4), before);
                p.line(tail, at, 1.1, hue.fade(0.45 * fade));
            }
        }
    }
}

impl Desk {
    /// Sends the pearls up, with their sound.
    fn pearls_up(&mut self, tour: &mut Tour, now: f64, still: bool) {
        tour.fire = Some(now);
        if !still {
            tour.sound = bang::play(bangs(LEAD), LONG - LEAD, self.audio.volume, self.extra.output.clone())
        }
    }
    /// Begins the song that was played the most, unless there is music already, and the show with it.
    fn letter_song(&mut self, ctx: &mut Context, tour: &mut Tour, age: f32, still: bool) {
        if tour.year.is_none() || tour.leaving.is_some() {
            return;
        }
        if matches!(tour.song, Song::Asked) {
            let busy = self.audio.is_playing() || self.audio.audio_loading || self.v.pending_play.is_some();
            // Another device may play, which is only known after a moment.
            let sure = self.extra.no_connect || self.v.connect.cluster.is_some() || age > 2.5;
            match self.most_played(REACH) {
                _ if busy || age > 7. => tour.song = Song::Quiet,
                Some(found) if sure => {
                    let mut songs = found.map_or(Vec::new(), |t| t.songs.clone());
                    songs.retain(|t| t.playable && !self.track_blocked(t));
                    tour.song = match songs.first().cloned() {
                        Some(first) => {
                            self.start(tr("Your most played songs"), "", &songs, 0);
                            Song::Plays(first)
                        }
                        None => Song::Quiet,
                    }
                }
                _ => ctx.request_repaint_after(Duration::from_millis(50)),
            }
        }
        if tour.fire.is_none() {
            // The first pearl goes up with the first sound. Music that never comes does not stop them.
            let wait = match &tour.song {
                Song::Plays(t) if self.current(&t.uri) && self.audio.position_ms > 0 => 0.5,
                Song::Plays(_) => 5.,
                Song::Asked => 3.,
                Song::Quiet => 0.5,
            };
            if age > wait {
                self.pearls_up(tour, ctx.time, still)
            } else {
                ctx.request_repaint()
            }
        }
    }

    pub(super) fn letter(&mut self, ctx: &mut Context, tour: &mut Tour, t: f32, age: f32, still: bool) {
        let (now, screen) = (ctx.time, ctx.screen);
        self.letter_song(ctx, tour, age, still);
        let version = tf("Nacre {version} is here", &[("version", nacre::VERSION)]);
        let (title, about) = match tour.year {
            Some(year) => (
                tf("Happy New Year {year}!", &[("year", &year.to_string())]),
                tr("Thank you for listening with Nacre. May your year be full of songs you play again and again."),
            ),
            None => (version.clone(), tr("Thank you for listening with Nacre. May you find a song today that you play again and again.")),
        };
        let w = CARD.min(screen.width() - 32.);
        let pad = 24.;
        let layer = ctx.layer(Id::new("tour-scrim"), Order::Modal);
        let style = TextStyle::new(15.).wrap(w - 2. * pad).align(rust_glass::text::TextAlign::Center);
        let words = Ui::new(ctx, layer, Id::new("letter-size"), screen).layout_text(about, &style);
        let head = if tour.year.is_some() { 32. } else { 6. };
        let song = if let Song::Plays(t) = &tour.song { Some(t.clone()) } else { None };
        let tile = ctx.animate_bool(Id::new("letter-tile"), song.is_some(), Tuning::new(0.5, 1.)).clamp(0., 1.);
        let bare = SKY_HIGH + 38. + words.size.y + 16. + head + 14. + 46. + 20.;
        let room = if song.is_some() { TILE + 16. } else { 0. };
        let lines = ((screen.height() - 60. - bare - room) / LINE).floor().clamp(1., NEWS.len() as f32);
        let bare = bare + room;
        let h = bare + lines * LINE;
        let place = screen.center() - vec2(w, h) * 0.5;
        let place = vec2(place.x.max(16.), place.y.max(44.));
        let glide = Tuning::new(0.5, 1.);
        let at = ctx.animate_vec2(Id::new("tour-card"), place, glide).value();
        let height = ctx.animate(Id::new("tour-card-h"), h, glide);
        // It comes down a little from above, as the word of an update did.
        let area = rect(at.x, at.y - 22. * (1. - t), w, height);
        let open = tour.leaving.is_none();
        let light = self.song_light(ctx);
        let come = |from: f32| if still { 1. } else { smooth((age - from) / 0.4) };
        let mut shell = std::mem::take(&mut self.v.wish);
        let mut done = false;
        Panel::new("tour", area).corner(30.).padding(0.).presence(t).order(Order::Popup).show(ctx, |ui| {
            ui.enabled &= open;
            let base = ui.opacity;
            let clip = ui.clip;
            ui.clip = clip.intersect(area);
            let sky = vec2(area.center().x, area.top());
            let c = sky + vec2(0., SKY_HIGH - 36.);
            // The light it all happens in is that of the song.
            {
                let mut p = ui.painter();
                let swell = come(0.1);
                p.shadow(Rect::from_center_size(c, vec2(150., 60.)), Corner::Capsule, 60., light.fade(0.26 * swell));
                p.shadow(Rect::from_center_size(c, vec2(64., 40.)), Corner::Capsule, 34., WARM.fade(0.2 * swell));
            }
            let b = Rect::from_center_size(c, vec2(76., 72.));
            let (r, over) = hit(ui, "letter-shell", b, tr("Play the shell again"));
            let down = press(ui, &r);
            if r.clicked() {
                tour.shot = Some(now);
                if tour.year.is_some() {
                    self.pearls_up(tour, now, still)
                }
            }
            let since = tour.shot.map_or(age, |at| (now - at) as f32);
            let show = tour.fire.map_or(-1., |at| (now - at) as f32 + LEAD);
            let music = (!still && self.audio.is_playing()).then_some(&self.v.beat.meter);
            shell.wish(ui, c, 62. * (1. + 0.04 * over - 0.05 * down), if still { f32::INFINITY } else { since }, music);
            if tour.year.is_some() {
                let mut p = ui.painter();
                if still {
                    // One moment of it, which stays.
                    fireworks(&mut p, sky, c, 2.3, light)
                } else if show < SHOW {
                    fireworks(&mut p, sky, c - vec2(0., 20.), show, light);
                }
            }
            // While music plays the shell moves with it.
            if !still && (show < SHOW + 0.1 && tour.year.is_some() || since < 1.6 || music.is_some() && ui.ctx.input.focused) {
                ui.ctx.request_repaint()
            }

            let left = area.left() + pad;
            let wide = w - 2. * pad;
            let mut y = area.top() + SKY_HIGH;
            // A long wish is written smaller, never cut off.
            let size = (25. * wide / ui.ctx.measure(&title, 25., Weight::Bold).x.max(1.)).min(25.).floor();
            let long = ui.ctx.measure(&title, size, Weight::Bold).x.ceil().min(wide);
            look::rising_title(ui, rect(area.center().x - long * 0.5, y, long + 2., 34.), &title, size, Weight::Bold, WHITE);
            y += 38.;
            ui.opacity = base * come(0.22);
            ui.painter().text(vec2(left, y.round()), &words, MUTED.lerp(WHITE, 0.3));
            y += words.size.y + 16.;
            if let Some(song) = &song {
                ui.opacity = base * smooth((tile - 0.35) / 0.65);
                let b = rect(left, y + 10. * (1. - tile), wide, TILE);
                let on = self.current(&song.uri) && self.audio.is_playing();
                let mut p = ui.painter();
                p.fill(b, 17., Color::white(0.07));
                p.gradient(b, 17., light.fade(0.2), light.fade(0.), vec2(1., 0.));
                drop(p);
                self.cover(ui, sub(b, 8., 8., 42., 42.), &song.art, false, Icon::Music);
                let room = wide - 62. - 56.;
                text(ui, sub(b, 62., 9., room, 21.), &song.title, 14.5, Weight::Semibold, WHITE);
                text(ui, sub(b, 62., 30., room, 18.), tr("Your most played song"), 12.5, Weight::Medium, MUTED.lerp(WHITE, 0.2));
                let play = Rect::from_center_size(vec2(b.right() - 29., b.center().y), Vec2::splat(36.));
                let loading = self.audio.audio_loading && self.current(&song.uri);
                if play_in(ui, "letter-song", play, on, loading, WHITE) {
                    if on {
                        // Silence means all of it.
                        tour.sound = None
                    }
                    self.toggle()
                }
                y += TILE + 16.;
            }
            if tour.year.is_some() {
                ui.opacity = base * come(0.3);
                center(ui, rect(left, y, wide, 20.), &version, 13., Weight::Semibold, light.lerp(WHITE, 0.45));
            }
            y += head;
            for (n, (icon, name, what)) in NEWS.into_iter().take(lines as usize).enumerate() {
                let t = come(0.36 + 0.08 * n as f32);
                ui.opacity = base * t;
                let b = rect(left, y + n as f32 * LINE + 10. * (1. - t), wide, LINE);
                let c = vec2(b.left() + 18., b.center().y);
                ui.painter().fill(Rect::from_center_size(c, Vec2::splat(36.)), 12., Color::white(0.08));
                // Each acts once when it is there.
                let there = age - 0.7 - 0.18 * n as f32;
                let id = ui.make_id(("letter", n));
                gesture::alive(ui, id, false, if there < 0. || still { f32::INFINITY } else { there }, c, 18., icon, PEARL);
                text(ui, sub(b, 50., 4., b.width() - 50., 20.), tr(name), 14.5, Weight::Semibold, WHITE);
                text(ui, sub(b, 50., 23., b.width() - 50., 18.), tr(what), 13., Weight::Regular, MUTED);
            }
            ui.opacity = base * come(0.5);
            let b = rect(left, area.bottom() - 20. - 46., wide, 46.);
            done = nacre::button(ui, "next", b, tr("Happy listening!"), true);
            let input = &mut ui.ctx.input;
            done |= open && (input.take_key(Key::Enter) || input.take_key(Key::Right) || input.take_key(Key::Escape));
            (ui.opacity, ui.clip) = (base, clip);
        });
        self.v.wish = shell;
        if done && open {
            // What the new Rustify brought and the launcher have a card of their own.
            if tour.at + 1 < tour.stops().count() {
                tour.go(tour.at + 1, now)
            } else {
                tour.leaving = Some(now)
            }
            ctx.request_repaint()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_happy_new_year_is_wished_only_around_it() {
        assert_eq!(new_year((2026, 12, 25)), None);
        assert_eq!(new_year((2026, 12, 31)), Some(2027));
        assert_eq!(new_year((2027, 1, 1)), Some(2027));
        assert_eq!(new_year((2027, 1, 31)), Some(2027));
        assert_eq!(new_year((2027, 2, 1)), None);
        assert_eq!(new_year((2027, 7, 14)), None);
    }
}
