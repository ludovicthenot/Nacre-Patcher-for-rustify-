//! What the arrangements of the window share: the controls of the song below each other, and the songs
//! that come next.
use super::*;
use menus::Menu;
use stage::phase;

/// One of the songs that come next.
pub const NEXT: f32 = 54.;

impl Desk {
    /// The names of the song and everything it is controlled with, 266 high below `y`. The names begin
    /// `aside` further to the right.
    pub fn song_controls(&mut self, ui: &mut Ui, left: f32, w: f32, y: f32, aside: f32) {
        let tempo = self.current_tempo();
        self.v.heart_at_end = true;
        self.track_line_tempo(ui, rect(left + aside, y + 1., w - aside, 52.), 17., tempo.as_ref());
        self.v.heart_at_end = false;
        self.song_deck(ui, left, w, y)
    }
    /// The same without the names, which end 54 below `y`.
    pub fn song_deck(&mut self, ui: &mut Ui, left: f32, w: f32, y: f32) {
        let speaking = self.audio.now_playing.as_ref().is_some_and(|t| t.narration.is_some());
        let mid = left + w * 0.5;
        let line = rect(left - 6., y + 62., w + 12., 32.);
        if !speaking {
            self.progress(ui, line)
        }
        let k = (w / 300.).clamp(0.86, 1.1);
        self.transport(ui, vec2(mid, y + 124.), k);
        let loud = rect(left + w * 0.14, y + 162., w * 0.72, 34.);
        self.volume(ui, loud);

        let tools = [
            (Icon::Lyrics, "Lyrics", Pane::Lyrics),
            (Icon::MusicQueue, "Queue", Pane::Queue),
            (Icon::TrackDetails, "Song details", Pane::Details),
            (Icon::Connect, "Devices", Pane::Connect),
        ];
        let dj = self.dj_access == Some(true);
        let step = w / (tools.len() + 1 + dj as usize) as f32;
        let place = |n: usize| Rect::from_center_size(vec2(left + step * (n as f32 + 0.5), y + 226.), Vec2::splat(38.));
        for (n, (i, label, pane)) in tools.into_iter().enumerate() {
            if icon(ui, label, place(n), i, tr(label), self.pane_shown(pane)) {
                self.flip(pane)
            }
        }
        if dj {
            self.dj_button(ui, place(tools.len()))
        }
        let more = place(tools.len() + dj as usize);
        self.more_button(ui, more, true);
        self.v.marks.bar = Some(line);
        self.v.marks.panes = Some(place(0).union(place(1)))
    }
    /// The songs that come next, each one press away. They move up by one when the song changes.
    pub fn next_songs(&mut self, ui: &mut Ui, a: Rect, count: usize, live: bool) {
        text(ui, sub(a, 0., 0., a.width(), 28.), tr("Next up"), 13., Weight::Semibold, MUTED);
        let audio = self.audio.clone();
        let t = if self.extra.reduce || self.v.bar_old.is_none() { 1. } else { phase(ui.ctx.time, self.v.bar_since, 0.42) };
        if t < 1. {
            ui.ctx.request_repaint()
        }
        let (clip, opacity) = (ui.clip, ui.opacity);
        ui.clip = clip.intersect(Rect { min: vec2(a.left() - 8., a.top() + 28.), max: vec2(a.right() + 8., a.bottom()) });
        for (n, item) in audio.upcoming.iter().take(count).enumerate() {
            let b = sub(a, -8., 32. + (n as f32 + (1. - t) * self.v.bar_sign.max(0.)) * NEXT, a.width() + 16., NEXT - 2.);
            let (r, h) = hit(ui, ("next", n), b, &item.track.title);
            ui.opacity = opacity * if n + 1 == count { t } else { 1. };
            ui.painter().fill(b, 14., Color::white(0.07 * h));
            let c = sub(b, 8., 6., 40., 40.);
            self.cover(ui, c, &item.track.art, false, Icon::Music);
            if h > 0.01 {
                let mut p = ui.painter();
                p.fill(c, cover_radius(40.), Color::black(0.5 * h));
                p.icon(c.center(), 18., Icon::Play, Color::WHITE.fade(h))
            }
            text(ui, sub(b, 60., 7., b.width() - 70., 20.), item_title(&item.track.uri, &item.track.title), 14., Weight::Semibold, WHITE);
            text(ui, sub(b, 60., 26., b.width() - 70., 18.), i18n::label(&item.track.artist_names), 12.5, Weight::Regular, MUTED);
            if r.clicked() && live {
                self.play_next_up(ui.ctx, n)
            } else if r.secondary_clicked {
                self.popup(ui.ctx, Menu::track(item.track.clone(), None))
            }
        }
        (ui.clip, ui.opacity) = (clip, opacity)
    }
}
