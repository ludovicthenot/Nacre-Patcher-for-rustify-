//! What moves, as rows of frames: one picture after the other, to look at every step of a motion.
use super::*;

/// `n` pictures, `step` frames apart.
fn film(w: &mut Walk, name: &str, n: usize, step: usize) {
    for f in 0..n {
        w.save(&format!("{name}-{f}"));
        w.frames(step)
    }
}
#[test]
#[ignore = "needs a GPU"]
fn film_first_start() {
    let mut host = Headless::new(NORMAL.0, NORMAL.1, 1.).expect("a GPU");
    host.ctx.theme.dark = true;
    host.ctx.set_accessibility(true);
    let mut app = Choice(None);
    let out = PathBuf::from(std::env::var("LAB_OUT").unwrap_or("target/ui-lab/shots".into()));
    let mut n = 0;
    let mut shoot = |host: &Headless| {
        let image = image::RgbaImage::from_raw(NORMAL.0, NORMAL.1, host.pixels()).expect("a full frame");
        image.save(out.join(format!("film-first-{n:02}.png"))).expect("a writable folder");
        n += 1
    };
    for _ in 0..8 {
        for _ in 0..5 {
            host.step(&mut app, 1. / 60., &[])
        }
        shoot(&host)
    }
    let card = host.ctx.access_nodes().iter().find(|n| n.label.starts_with("Liquid Glass.")).map(|n| n.rect).expect("a card");
    host.step(&mut app, 1. / 60., &[E::PointerMoved(card.center())]);
    for _ in 0..90 {
        host.step(&mut app, 1. / 60., &[])
    }
    shoot(&host);
    for e in [E::PointerDown, E::PointerUp] {
        host.step(&mut app, 1. / 60., &[e])
    }
    for _ in 0..7 {
        shoot(&host);
        for _ in 0..6 {
            host.step(&mut app, 1. / 60., &[])
        }
    }
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs RUSTIFY_FIXTURE and a GPU"]
async fn film_themes() {
    let mut w = Walk::playing(NORMAL).await;
    w.app.0.allow_themes(&mut w.host.ctx, true);
    w.go(Route::home()).await;
    w.click("Themes");
    w.frames(3);
    film(&mut w, "film-themes-glass", 8, 4);
    w.wait().await;
    w.scroll_to("Spotify", 400.).await;
    let card = w.node("Spotify").expect("the card").rect;
    w.at(card.center());
    w.frames(30);
    w.click("Use “Spotify”");
    film(&mut w, "film-themes-switch", 12, 4);
    w.wait().await;
    assert!(css::spotify());
    w.adjust().await;
    w.scroll_to("Nord", 500.).await;
    w.click("Nord");
    film(&mut w, "film-themes-nord", 6, 3);
    w.wait().await;
    let usual_card = w.top("Default");
    w.press(usual_card);
    w.wait().await;
    w.scroll_up().await;
    w.click("All themes");
    w.wait().await;
    w.scroll_to("Liquid Glass", 400.).await;
    let card = w.node("Liquid Glass").expect("the card").rect;
    w.at(card.center());
    w.frames(30);
    w.click("Use “Liquid Glass”");
    film(&mut w, "film-themes-back", 12, 4);
    w.wait().await;
    assert!(!css::spotify());
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs RUSTIFY_FIXTURE and a GPU"]
async fn film_mix() {
    for (skin, tag) in [(Skin::Spotify, "sp"), (Skin::Glass, "glass")] {
        let mut w = Walk::playing(NORMAL).await;
        w.app.0.set_skin(&mut w.host.ctx, skin);
        w.desk().extra.mixes.remove("spotify:playlist:m_road");
        w.go(list("m_road")).await;
        w.click("Mix");
        film(&mut w, &format!("film-mix-{tag}-on"), 9, 4);
        w.wait().await;
        let first = w.top("Transition: Auto");
        w.press(first);
        w.wait().await;
        w.click("Expand to fullscreen");
        w.wait().await;
        let rise = w.top("Rise");
        w.press(rise);
        film(&mut w, &format!("film-mix-{tag}-rise"), 9, 3);
        w.wait().await;
        w.tap(Key::Escape);
        w.wait().await;
        w.desk().toggle_mix("spotify:playlist:m_road");
        film(&mut w, &format!("film-mix-{tag}-off"), 6, 4);
        w.wait().await
    }
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs RUSTIFY_FIXTURE and a GPU"]
async fn film_key() {
    for (skin, tag) in [(Skin::Spotify, "sp"), (Skin::Glass, "glass")] {
        let mut w = Walk::playing(NORMAL).await;
        w.app.0.set_skin(&mut w.host.ctx, skin);
        w.wait().await;
        let song = w.desk().audio.now_playing.clone().expect("a song");
        let tempo = w.desk().tempo(&song.uri).cloned().expect("a tempo");
        w.click(&format!("{:.0} BPM, {} {}", tempo.bpm, tr("Key"), tempo.key));
        w.wait().await;
        w.click("A semitone higher");
        w.frames(2);
        film(&mut w, &format!("film-key-{tag}-up"), 6, 3);
        w.wait().await;
        w.click("C minor");
        film(&mut w, &format!("film-key-{tag}-far"), 9, 3);
        w.wait().await;
        w.desk().change_transpose(|t| t.songs.clear())
    }
}
