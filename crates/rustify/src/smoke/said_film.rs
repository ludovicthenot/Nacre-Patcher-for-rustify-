//! Films the translation below the lyrics, in the panel, the big player and the settings.
use super::*;
use rustify_core::translate::{By, Translated};

/// The invented song of [`sung_lyrics`] in French.
pub fn french() -> Translated {
    let lines = [
        "Des lanternes au bord de l’eau calme",
        "Chaque couleur apprend à respirer",
        "Retiens le soir",
        "Nous ne faisions que passer en dessous",
        "Porte-moi au loin, ramène-moi doucement à la maison",
        "Jusqu’à ce que le port nous laisse partir",
        "Personne ne dort près de la mer",
    ];
    Translated { by: By::DeepL, lines: lines.map(String::from).to_vec() }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the translation into RUSTIFY_DEMO_DIR"]
async fn said_film() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (w, h) = (1340u32, 844u32);
    let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
    host.ctx.set_accessibility(true);
    let save = |host: &Headless, name: &str| {
        let px = host.pixels();
        image::RgbaImage::from_raw(w, px.len() as u32 / 4 / w, px).unwrap().save(dir.join(format!("51-said-{name}.png"))).unwrap()
    };
    let start = 20_000u64;
    let mut now = start + 8_000;
    app.state = playing(6, now);
    sung_lyrics(&mut app, start, "SYLLABLE_SYNCED");
    let uri = app.state.now_playing.as_ref().unwrap().uri.clone();
    app.desk.extra.translate_to = "fr".into();
    app.desk.v.pane = Pane::Lyrics;
    let mut to = |host: &mut Headless, app: &mut Scripted, ms: u64, first: &[E]| {
        for n in 0..ms / 8 {
            now += 8;
            app.state = playing(6, now);
            host.step(app, 0.008, if n == 0 { first } else { &[] });
        }
    };
    to(&mut host, &mut app, 1_200, &[E::Focus(true), E::PointerMoved(vec2(40., 20.))]);
    save(&host, "pane-0");
    let chip = host.ctx.access_nodes().iter().find(|n| n.label == "Translation").map(|n| n.rect.center()).expect("the chip");
    to(&mut host, &mut app, 80, &[E::PointerMoved(chip)]);
    to(&mut host, &mut app, 80, &[E::PointerDown]);
    // Nobody is asked in the test: the answer is put in by hand below.
    app.desk.v.said.insert(format!("fr {uri}"), said::Said::Waiting);
    to(&mut host, &mut app, 400, &[E::PointerUp]);
    assert!(app.desk.extra.translate, "the chip switches it on");
    save(&host, "pane-1-waits");
    app.desk.said_arrived(&mut host.ctx, format!("fr {uri}"), Ok(french()));
    for n in 0..5 {
        to(&mut host, &mut app, 88, &[]);
        save(&host, &format!("pane-2-opens-{n}"));
    }
    to(&mut host, &mut app, 1_600, &[]);
    save(&host, "pane-3");
    app.desk.v.expanded = true;
    app.desk.show_mode(1);
    to(&mut host, &mut app, 2_000, &[E::PointerMoved(vec2(40., 20.))]);
    save(&host, "big");
    app.desk.v.expanded = false;
    app.desk.v.pane = Pane::None;
    app.desk.go(Route::Nacre);
    to(&mut host, &mut app, 800, &[]);
    for _ in 0..14 {
        to(&mut host, &mut app, 160, &[E::PointerMoved(vec2(w as f32 * 0.6, 400.)), E::Scroll(vec2(0., -400.))]);
        if host.ctx.access_nodes().iter().any(|n| n.label == "Sign in with DeepL" && n.rect.bottom() < 700.) {
            break;
        }
    }
    to(&mut host, &mut app, 900, &[]);
    save(&host, "settings-0");
    // The browser stays closed here, so each state is put in by hand.
    let asleep = || tokio::spawn(std::future::pending::<()>()).abort_handle();
    macro_rules! press {
        ($label:expr) => {
            let at = host.ctx.access_nodes().iter().find(|n| n.label == $label).map(|n| n.rect.center()).expect($label);
            to(&mut host, &mut app, 100, &[E::PointerMoved(at)]);
            to(&mut host, &mut app, 80, &[E::PointerDown]);
            to(&mut host, &mut app, 90, &[E::PointerUp]);
        };
    }
    press!("I have a key");
    save(&host, "settings-1-key-unfolds");
    to(&mut host, &mut app, 900, &[]);
    save(&host, "settings-1-key");
    press!("Without a key");
    app.desk.v.deepl.waiting = Some(asleep());
    to(&mut host, &mut app, 1_000, &[E::PointerMoved(vec2(40., 20.))]);
    save(&host, "settings-2-waits");
    app.desk.deepl_said(&mut host.ctx, Ok(None));
    to(&mut host, &mut app, 120, &[]);
    save(&host, "settings-3-in-0");
    to(&mut host, &mut app, 900, &[]);
    save(&host, "settings-3-in-1");
}
