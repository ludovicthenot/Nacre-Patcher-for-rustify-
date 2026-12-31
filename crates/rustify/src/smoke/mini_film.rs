//! Films the small player with made-up music.
use super::*;

struct Small {
    app: Scripted,
    open: bool,
}
impl App for Small {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        let app = &mut self.app;
        app.desk.v.mini_shown = true;
        app.sound(ctx);
        let glow = app.glow;
        if let Some(a) = app.desk.mini_ui(ctx, glow, self.open) {
            if a == crate::mini::MiniAction::Lyrics {
                self.open = !self.open
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the small player into RUSTIFY_DEMO_DIR"]
async fn mini_film() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    for (w, h) in [(320u32, 320u32), (320, 104), (472, 148), (320, 460)] {
        let (mut host, app, _, playing) = demo_set(w * 2, h * 2, 2.).await;
        let mut small = Small { app, open: false };
        small.app.desk.extra.bar.shape = if h == 148 { meter::RIBBON } else { meter::MIRROR };
        let save = |host: &Headless, name: &str| {
            let px = host.pixels();
            let tall = px.len() as u32 / 4 / (w * 2);
            image::RgbaImage::from_raw(w * 2, tall, px).unwrap().save(dir.join(format!("50-mini-{w}x{h}-{name}.png"))).unwrap()
        };
        let mut now = 68_000u64;
        let mut to = |host: &mut Headless, small: &mut Small, song: usize, ms: u64, first: &[E]| {
            for n in 0..ms / 8 {
                now += 8;
                small.app.state = playing(song, now);
                host.step(small, 0.008, if n == 0 { first } else { &[] });
            }
        };
        to(&mut host, &mut small, 1, 1_600, &[E::Focus(true)]);
        save(&host, "0-rest");
        let (x, y) = (w as f32, h as f32);
        for (n, ms) in [64, 80, 120, 500].into_iter().enumerate() {
            let first = [E::PointerMoved(vec2(x * 0.62, y * 0.3))];
            to(&mut host, &mut small, 1, ms, if n == 0 { &first } else { &[] });
            save(&host, &format!("1-wakes-{n}"));
        }
        for n in 0..4 {
            to(&mut host, &mut small, 3, 80, &[]);
            save(&host, &format!("2-song-{n}"));
        }
        to(&mut host, &mut small, 3, 900, &[]);
        save(&host, "2-song-9");
        if h != 104 {
            let at = if h >= 320 { vec2(30., y - 40.) } else { vec2(168., y * 0.5 + 9.) };
            to(&mut host, &mut small, 3, 700, &[E::PointerMoved(at)]);
            save(&host, "3-volume");
        } else {
            to(&mut host, &mut small, 3, 100, &[E::PointerMoved(vec2(30., 40.))]);
        }
        to(&mut host, &mut small, 3, 900, &[E::PointerLeft]);
        save(&host, "4-long");
        if h == 460 {
            let start = small.app.state.position_ms - 9_000;
            sung_lyrics(&mut small.app, start, "SYLLABLE_SYNCED");
            small.open = true;
            for n in 0..5 {
                to(&mut host, &mut small, 3, 72, &[]);
                save(&host, &format!("5-words-{n}"));
            }
            to(&mut host, &mut small, 3, 1_500, &[]);
            save(&host, "5-words-9");
            to(&mut host, &mut small, 3, 700, &[E::PointerMoved(vec2(160., 40.))]);
            save(&host, "6-words-awake");
            let uri = small.app.state.now_playing.as_ref().unwrap().uri.clone();
            (small.app.desk.extra.translate, small.app.desk.extra.translate_to) = (true, "fr".into());
            small.app.desk.said_arrived(&mut host.ctx, format!("fr {uri}"), Ok(said_film::french()));
            for n in 0..3 {
                to(&mut host, &mut small, 3, 120, &[E::PointerLeft]);
                save(&host, &format!("7-said-{n}"));
            }
            to(&mut host, &mut small, 3, 900, &[]);
            save(&host, "7-said-9");
        }
    }
}
