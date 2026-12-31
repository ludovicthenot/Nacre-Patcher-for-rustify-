//! A cover that leaves the place it was clicked and lands in the player.
use super::*;

/// Seconds a cover may wait in the player for its song to start.
const PATIENCE: f64 = 6.;

#[derive(Clone)]
pub struct Flight {
    art: ImageSet,
    from: Rect,
    /// The song that was asked for. Nothing for a whole playlist.
    song: Option<String>,
    before: Option<Track>,
    at: f64,
    length: f64,
}

#[cfg(test)]
impl Flight {
    pub fn wants(&self) -> Option<&str> {
        self.song.as_deref()
    }
}

/// Where the cover is after the part `t` of its way. It takes off at once,
/// rises a little and shrinks as it comes in.
fn path(from: Rect, to: Rect, t: f32) -> Rect {
    let e = 1. - (1. - t.clamp(0., 1.)).powf(2.7);
    let (a, b) = (from.center(), to.center());
    let height = ((b - a).length() * 0.16).min(120.);
    let top = vec2((a.x + b.x) * 0.5, a.y.min(b.y) - height);
    let center = a * ((1. - e) * (1. - e)) + top * (2. * e * (1. - e)) + b * (e * e);
    // Grows slightly right after take-off, as if it came closer.
    let near = 1. + 0.14 * (std::f32::consts::PI * t.clamp(0., 1.)).sin();
    let size = (from.size() + (to.size() - from.size()) * e) * near;
    Rect::from_center_size(center, size)
}

impl Desk {
    /// Sends a cover from `from` to the player.
    pub fn launch(&mut self, ctx: &mut Context, from: Rect, art: &ImageSet, song: Option<&str>) {
        let to = self.cover_home();
        if self.extra.reduce || self.extra.no_flight || self.v.expanded || art.sources.is_empty() || to.width() < 1. {
            return;
        }
        let way = (to.center() - from.center()).length() as f64;
        self.v.toss = Some(Flight {
            art: art.clone(),
            from,
            song: song.map(str::to_owned),
            before: self.audio.now_playing.clone(),
            at: ctx.time,
            length: (0.42 + way / 5200.).min(0.66),
        });
        ctx.request_repaint();
    }
    /// The cover the player keeps showing until the flight lands.
    pub fn waiting_cover(&self) -> Option<Option<Track>> {
        self.v.toss.as_ref().map(|f| f.before.clone())
    }
    /// Draws the cover on its way, above everything, and ends the flight.
    pub fn fly(&mut self, ctx: &mut Context) {
        let Some(f) = self.v.toss.clone() else {
            return;
        };
        let to = self.cover_home();
        let age = ctx.time - f.at;
        let t = (age / f.length) as f32;
        let now = self.audio.now_playing.as_ref();
        let started = now.map(|t| &t.uri) != f.before.as_ref().map(|t| &t.uri);
        let same = now.is_some_and(|n| match &f.song {
            Some(uri) => *uri == n.uri,
            None => n.art.pick(80) == f.art.pick(80),
        });
        if self.v.expanded || self.extra.reduce {
            self.v.toss = None;
            return;
        }
        if t >= 1. && (started || same || age > PATIENCE) {
            self.v.toss = None;
            if !same {
                // A playlist lands as itself and turns over to its first song.
                self.v.bar_cover_old = Some(f.art.clone());
                self.v.bar_cover_since = ctx.time;
            }
            ctx.request_repaint();
        } else if t < 1. {
            ctx.request_repaint();
        }
        if t >= 1. && self.v.toss.is_none() && same {
            return;
        }
        if t >= 1. && !self.v.landed {
            self.v.landed = true;
            self.v.landed_at = ctx.time;
        } else if t < 1. {
            self.v.landed = false;
        }
        let k = look::pop(ctx, (ctx.time - self.v.landed_at) as f32, if t >= 1. { 0.12 } else { 0. });
        let b = path(f.from, to, t).scale_from_center(k, k);
        let screen = ctx.screen;
        let id = Id::new("flight");
        let layer = ctx.layer(id, Order::Popover);
        let mut ui = Ui::new(ctx, layer, id, screen);
        let lift = (std::f32::consts::PI * t.clamp(0., 1.)).sin();
        ui.painter().shadow(
            b.translate(vec2(0., 14. * lift)),
            look::cover_corner(b.width()),
            8. + 22. * lift,
            Color::black(0.5 * lift),
        );
        self.art.disc = css::orbit() * look::smooth(t);
        self.cover(&mut ui, b, &f.art, false, Icon::Music);
        self.art.disc = 0.;
    }
}

#[test]
fn a_flight_starts_at_the_click_and_ends_in_the_player() {
    let (from, to) = (rect(500., 200., 44., 44.), rect(31., 750., 64., 64.));
    let near = |a: Rect, b: Rect| (a.center() - b.center()).length() < 0.5 && (a.width() - b.width()).abs() < 0.5;
    assert!(near(path(from, to, 0.), from));
    assert!(near(path(from, to, 1.), to));
    // It leaves upwards, although the player is below.
    assert!(path(from, to, 0.03).center().y < from.center().y);
}
