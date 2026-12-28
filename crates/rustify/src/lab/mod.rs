//! Dev only, behind the `lab` cargo feature: offline fixtures, the runtime tuner, scripted walks.
use super::*;

pub mod fixture;
mod report;
mod tune;
#[cfg(test)]
pub(crate) mod walk;
pub use tune::{look, Lab};

/// Plays the album that `RUSTIFY_PLAY` names once the window is there, to measure a real one.
pub fn play(d: &mut Desk) {
    let Ok(album) = std::env::var("RUSTIFY_PLAY") else { return };
    let r = Route::item(&format!("spotify:album:{album}"));
    d.ensure(&r);
    if d.audio.now_playing.is_none() && !d.audio.audio_loading {
        let page = d.pages.get(&r).cloned();
        if let Some((label, uri, tracks)) = page.as_ref().and_then(|p| p.playback()) {
            d.start(label, uri, tracks, 1)
        }
    }
}
