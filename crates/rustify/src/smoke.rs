use super::*;
use rust_glass::{headless::Headless, input::Event as E};

struct Demo(Desk, ImageId);
impl App for Demo {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        self.0.tick(ctx);
        self.0.shell(ctx, self.1);
    }
}

fn signed_out_app(host: &mut Headless) -> Rustify {
    load_fonts(&mut host.ctx);
    fonts(&mut host.ctx, Skin::Glass);
    Rustify {
        #[cfg(windows)]
        start_minimized: false,
        window: None,
        auth: Auth::Start("Connect your Spotify account to get started."),
        auth_device: false,
        rx: mpsc::channel().1,
        task: None,
        desk: None,
        glow: Some(glow(&mut host.ctx)),
        login_since: None,
        proxy: None,
        intro: None,
        css: css::CssWatcher::new(css::default_css_path()),
        display: None,
        stored_zoom: 0,
        stored_reduce: false,
        stored_skin: Some(Skin::Glass),
        mini: mini::MiniWindow::default(),
        calm: Default::default(),
        show: false,
        quiet: None,
    }
}

#[cfg(feature = "lab")]
#[test]
#[ignore = "needs a GPU"]
fn audit_of_the_sign_in() {
    for name in ["start", "retry", "waiting", "checking", "proxy"] {
        crate::lab::walk::audit::screen_in_all_languages(&format!("login-{name}"), || {
            let mut host = Headless::new(760, 540, 1.).unwrap();
            host.ctx.theme.dark = true;
            host.ctx.set_accessibility(true);
            let mut app = signed_out_app(&mut host);
            app.auth = match name {
                "start" => Auth::Start(tr("Connect your Spotify account to get started.")),
                "retry" => Auth::Start(tr("Your code expired. Request a new one.")),
                "waiting" => Auth::Waiting { code: "ABCD 1234".into(), url: "https://spotify.com/pair".into(), base: "spotify.com/pair".into(), end: Instant::now() + Duration::from_secs(180) },
                _ => Auth::Checking,
            };
            if name == "proxy" {
                app.proxy = Some(proxy::Form::default())
            }
            host.step(&mut app, 0.02, &[E::Focus(true)]);
            host.settle(&mut app, 0.8);
            host
        })
    }
}

#[test]
#[ignore = "renders sign-in with a simulated pairing code on a GPU"]
fn login_screens() {
    let mut host = Headless::new(760, 540, 1.).unwrap();
    host.ctx.theme.dark = true;
    let mut app = signed_out_app(&mut host);
    let save = |h: &Headless, name: &str| {
        if let Some(dir) = std::env::var_os("RUSTIFY_SETUP_SHOTS") {
            image::RgbaImage::from_raw(760, 540, h.pixels())
                .unwrap().save(PathBuf::from(dir).join(name)).unwrap();
        }
    };
    host.step(&mut app, 0.02, &[E::Focus(true)]);
    host.settle(&mut app, 0.6);
    save(&host, "login.png");
    app.auth = Auth::Waiting {
        code: "ABCD 1234".into(),
        url: "https://spotify.com/pair".into(),
        base: "spotify.com/pair".into(),
        end: Instant::now() + Duration::from_secs(180),
    };
    host.settle(&mut app, 0.3);
    save(&host, "pairing.png");
    host.step(&mut app, 0.04, &[E::Key(Key::Escape)]);
    assert!(matches!(app.auth, Auth::Start(_)));
    for (w, h, tag) in [(760, 540, "small"), (1340, 844, "normal")] {
        for language in [Language::English, Language::German, Language::Russian] {
            i18n::set(language);
            let mut host = Headless::new(w, h, 1.).unwrap();
            host.ctx.theme.dark = true;
            host.ctx.set_accessibility(true);
            app.glow = Some(glow(&mut host.ctx));
            app.auth = Auth::Checking;
            app.login_since = None;
            let save = |host: &Headless, name: &str| {
                if let Some(dir) = std::env::var_os("RUSTIFY_SETUP_SHOTS") {
                    image::RgbaImage::from_raw(w, h, host.pixels())
                        .unwrap().save(PathBuf::from(dir).join(format!("proxy-{tag}-{language:?}-{name}.png"))).unwrap();
                }
            };
            let press = |host: &mut Headless, app: &mut Rustify, label: &str| {
                let at = host.ctx.access_nodes().iter().rev().find(|n| n.label == label).unwrap_or_else(|| panic!("no widget named {label:?}")).rect.center();
                for e in [E::PointerMoved(at), E::PointerDown, E::PointerUp] {
                    host.step(app, 0.04, &[e]);
                }
                host.settle(app, 0.8);
            };
            host.step(&mut app, 0.02, &[E::Focus(true)]);
            host.settle(&mut app, 0.6);
            save(&host, "checking");
            press(&mut host, &mut app, tr("Proxy settings"));
            save(&host, "auto");
            press(&mut host, &mut app, tr("Auto"));
            save(&host, "types");
            // The first Escape closes the menu, not the form.
            host.step(&mut app, 0.04, &[E::Key(Key::Escape)]);
            host.settle(&mut app, 0.8);
            assert!(app.proxy.is_some());
            press(&mut host, &mut app, tr("Auto"));
            press(&mut host, &mut app, "SOCKS5");
            save(&host, "empty");
            for (label, text) in [("Host", "proxy.example.com"), ("Port", "1080"), ("Username", "listener"), ("Password", "secret")] {
                assert!(host.ctx.access_nodes().iter().any(|n| n.label == tr("Apply and reconnect") && n.disabled) == matches!(label, "Host" | "Port"));
                press(&mut host, &mut app, tr(label));
                host.step(&mut app, 0.04, &[E::Text(text.into())]);
            }
            host.settle(&mut app, 0.5);
            save(&host, "filled");
            host.step(&mut app, 0.04, &[E::Key(Key::Escape)]);
            assert!(app.proxy.is_some(), "it only leaves the field");
            host.step(&mut app, 0.04, &[E::Key(Key::Escape)]);
            assert!(app.proxy.is_none() && matches!(app.auth, Auth::Checking));
        }
    }
    i18n::set(Language::English);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "uses a signed-in session and a GPU to check the Home overlay"]
async fn live_home_news() {
    let mut host = Headless::new(1100, 760, 1.).unwrap();
    host.ctx.theme.dark = true;
    let mut desk = Desk::new(AuthSession::from_default().await.ok().expect("session"));
    desk.v.restore = None;
    desk.news = Some(updater::News::default());
    let mut app = Demo(desk, glow(&mut host.ctx));
    let start = Instant::now();
    while !app.0.news.as_ref().unwrap().visible() {
        host.step(&mut app, 0.04, &[]);
        assert!(start.elapsed().as_secs() < 30, "Home did not load");
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    assert!(app.0.pages.contains_key(&Route::home()));
    host.settle(&mut app, 0.8);
    if let Some(dir) = std::env::var_os("RUSTIFY_SETUP_SHOTS") {
        let frame = image::RgbaImage::from_raw(1100, 760, host.pixels()).unwrap();
        image::imageops::crop_imm(&frame, 260, 145, 580, 470)
            .to_image().save(PathBuf::from(dir).join("home-news.png")).unwrap();
    }
    host.step(&mut app, 0.04, &[E::Key(Key::F(11))]);
    assert!(!app.0.v.fullscreen);
    host.step(&mut app, 0.04, &[E::PointerMoved(vec2(550., 535.))]);
    host.step(&mut app, 0.04, &[E::PointerDown]);
    host.step(&mut app, 0.04, &[E::PointerUp]);
    host.settle(&mut app, 0.5);
    assert!(app.0.news.is_none());
    assert_eq!(app.0.route, Route::home());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "uses a profile with a photo and a GPU; never calls login::logout"]
async fn live_profile_and_sign_out_dialog() {
    let mut host = Headless::new(1100, 760, 1.).unwrap();
    host.ctx.theme.dark = true;
    let mut desk = Desk::new(AuthSession::from_default().await.ok().expect("session"));
    desk.v.restore = None;
    desk.extra.reduce = false;
    desk.go(Route::Settings);
    // Block the ordinary art queue until the photo arrives.
    let limit = desk.jobs.limit.clone();
    let slots = limit.acquire_many(limit.available_permits() as u32).await.unwrap();
    let mut app = Demo(desk, glow(&mut host.ctx));
    let start = Instant::now();
    let mut profile_at = None;
    loop {
        host.step(&mut app, 0.04, &[]);
        if let Some(Page::Profile(p)) = app.0.pages.get(&Route::Profile).map(AsRef::as_ref) {
            let ready = profile_at.get_or_insert_with(Instant::now);
            assert!(p.avatar.pick(80).is_some(), "test account needs a photo");
            if app.0.art.color(&p.avatar).is_some() {
                eprintln!("profile photo ready {} ms after profile, cover slots occupied", ready.elapsed().as_millis());
                break;
            }
        }
        assert!(start.elapsed().as_secs() < 25, "missing profile photo");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    drop(slots);
    host.settle(&mut app, 0.6);
    let open = |host: &mut Headless, app: &mut Demo| {
        app.0.popup(&mut host.ctx, menus::Menu::Logout);
        host.settle(app, 0.35);
        assert!(matches!(app.0.v.menu, Some(menus::Menu::Logout)));
    };
    let click = |host: &mut Headless, app: &mut Demo, pos| {
        host.step(app, 0.03, &[E::PointerMoved(pos)]);
        host.step(app, 0.03, &[E::PointerDown]);
        host.step(app, 0.03, &[E::PointerUp]);
    };
    let finish_cancel = |host: &mut Headless, app: &mut Demo| {
        assert!(app.0.v.menu_exit.is_some());
        host.step(app, 0.06, &[E::Key(Key::F(11))]);
        assert!(app.0.v.menu.is_some() && !app.0.v.fullscreen);
        host.settle(app, 0.2);
        assert!(app.0.v.menu.is_none() && !app.0.v.logout);
    };
    let dj = app.0.dj.anchor.center();
    open(&mut host, &mut app);
    if let Some(dir) = std::env::var_os("RUSTIFY_SETUP_SHOTS") {
        let frame = image::RgbaImage::from_raw(1100, 760, host.pixels()).unwrap();
        image::imageops::crop_imm(&frame, 230, 180, 640, 400)
            .to_image().save(PathBuf::from(&dir).join("sign-out.png")).unwrap();
        image::imageops::crop_imm(&frame, dj.x as u32 - 60, dj.y as u32 - 48, 120, 96)
            .to_image().save(PathBuf::from(dir).join("sign-out-dj.png")).unwrap();
    }
    host.step(&mut app, 0.03, &[E::Key(Key::F(11))]);
    assert!(!app.0.v.fullscreen);
    click(&mut host, &mut app, vec2(430., 425.));
    assert!(app.0.v.menu_exit.is_some());
    host.step(&mut app, 0.085, &[]);
    assert!(app.0.v.menu.is_some());
    if let Some(dir) = std::env::var_os("RUSTIFY_SETUP_SHOTS") {
        let frame = image::RgbaImage::from_raw(1100, 760, host.pixels()).unwrap();
        image::imageops::crop_imm(&frame, 230, 180, 640, 400)
            .to_image().save(PathBuf::from(dir).join("sign-out-closing.png")).unwrap();
    }
    host.settle(&mut app, 0.2);
    assert!(app.0.v.menu.is_none() && !app.0.v.logout);
    open(&mut host, &mut app);
    click(&mut host, &mut app, dj);
    finish_cancel(&mut host, &mut app);
    assert!(!app.0.dj.open);
    open(&mut host, &mut app);
    host.step(&mut app, 0.03, &[E::Key(Key::Escape)]);
    finish_cancel(&mut host, &mut app);
    app.0.popup(&mut host.ctx, menus::Menu::Clear);
    host.settle(&mut app, 0.35);
    click(&mut host, &mut app, vec2(560., 441.));
    finish_cancel(&mut host, &mut app);
    open(&mut host, &mut app);
    click(&mut host, &mut app, vec2(660., 425.));
    assert!(!app.0.v.logout);
    host.settle(&mut app, 0.22);
    assert!(app.0.v.menu.is_none() && app.0.v.logout);
    app.0.v.logout = false;
    app.0.extra.reduce = true;
    open(&mut host, &mut app);
    click(&mut host, &mut app, vec2(430., 425.));
    assert!(app.0.v.menu.is_none() && !app.0.v.logout);
    app.0.v.expanded = true;
    host.settle(&mut app, 0.35);
    click(&mut host, &mut app, dj);
    assert!(app.0.dj.open);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "uses a signed-in session with liked songs, cached audio and a GPU"]
async fn live_memory_navigation() {
    async fn settle(host: &mut Headless, app: &mut Demo) {
        let start = Instant::now();
        loop {
            host.step(app, 0.05, &[]);
            tokio::time::sleep(Duration::from_millis(40)).await;
            if start.elapsed().as_millis() > 900
                && app.0.loading.is_empty()
                && app.0.art.idle()
                && !app.0.movie.busy()
                && !app.0.audio.audio_loading
            {
                break;
            }
            assert!(start.elapsed().as_secs() < 30, "page load timed out");
        }
    }
    let mut host = Headless::new(1100, 760, 1.).unwrap();
    host.ctx.theme.dark = true;
    let mut desk = Desk::new(AuthSession::from_default().await.ok().expect("session"));
    desk.v.restore = None;
    desk.extra.canvas = true;
    desk.player.set_auto_advance(false);
    desk.player.set_volume(0.);
    let mut app = Demo(desk, glow(&mut host.ctx));
    settle(&mut host, &mut app).await;
    eprintln!("home ready");
    let liked = Route::item(LIKED);
    let tracks = app.0.pages[&liked].playback().unwrap().2;
    let album = tracks
        .iter()
        .find_map(|t| t.album.as_ref())
        .unwrap()
        .uri
        .clone();
    let artist = tracks
        .iter()
        .find_map(|t| t.artists.first())
        .unwrap()
        .uri
        .clone();
    let cache = AudioCache::default_dir();
    let mut songs = tracks
        .iter()
        .filter(|t| cache.open(&t.uri).is_some())
        .take(3)
        .cloned()
        .collect::<Vec<_>>();
    if songs.is_empty() {
        for entry in std::fs::read_dir(cache.dir()).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "ogg") {
                let id = path.file_stem().unwrap().to_string_lossy();
                if id.len() == 22 {
                    songs.push(Track {
                        uri: format!("spotify:track:{id}"),
                        playable: true,
                        ..Default::default()
                    });
                }
                if songs.len() == 3 {
                    break;
                }
            }
        }
    }
    assert!(!songs.is_empty());
    for (i, song) in songs.into_iter().enumerate() {
        eprintln!("cached track {i}");
        app.0.player.play_track(song);
        settle(&mut host, &mut app).await;
        assert!(app.0.audio.is_playing() && app.0.audio.position_ms > 200);
        assert!(app.0.movie.frames.is_empty());
    }
    for (label, route) in [
        ("liked", liked),
        ("album", Route::item(&album)),
        ("artist", Route::item(&artist)),
        ("home", Route::home()),
    ] {
        eprintln!("page {label}");
        app.0.go(route);
        settle(&mut host, &mut app).await;
        assert!(app.0.pages.contains_key(&app.0.route));
        for _ in 0..8 {
            host.step(
                &mut app,
                0.04,
                &[
                    E::PointerMoved(vec2(575., 410.)),
                    E::Scroll(vec2(0., -210.)),
                ],
            );
        }
        settle(&mut host, &mut app).await;
    }
    app.0.v.pane = Pane::Details;
    settle(&mut host, &mut app).await;
    eprintln!("details frames={}", app.0.movie.frames.len());
    if app.0.movie.frames.is_empty() {
        // Tracks without a Canvas still exercise texture upload and cleanup.
        app.0.movie.available = Some(true);
        let size = (worker::VW * worker::VH * 3 / 2) as usize;
        app.0.movie.frames.push(Arc::new(vec![128; size]));
        host.step(&mut app, 0.05, &[]);
    }
    let frame = Arc::downgrade(&app.0.movie.frames[0]);
    app.0.v.pane = Pane::None;
    settle(&mut host, &mut app).await;
    settle(&mut host, &mut app).await;
    assert!(frame.upgrade().is_none());
    assert!(app.0.movie.frames.is_empty() && !app.0.movie.busy());
    app.0.player.stop();
    settle(&mut host, &mut app).await;
    eprintln!("idle");
    tokio::time::sleep(Duration::from_secs(2)).await;
}

#[test]
#[ignore = "requires an audio output, GPU and synthetic cache fixtures"]
fn memory_playback() {
    let cache = AudioCache::new(std::env::var("RUSTIFY_RAM_DIR").unwrap(), 512 << 20);
    let rt = tokio::runtime::Runtime::new().unwrap();
    let session = rt.block_on(AuthSession::from_default()).ok().unwrap();
    let player = Player::spawn_with(session, cache.clone());
    player.set_auto_advance(false);
    player.set_volume(0.);
    let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
    wait(400);
    for (name, duration_ms) in [
        ("normal", 240000),
        ("vorbis", 240000),
        ("large", 420000),
        ("normal", 240000),
    ] {
        assert!(cache.dir().join(format!("{name}.ogg")).is_file());
        eprintln!("start {name}");
        player.play_track(Track {
            uri: format!("spotify:track:{name}"),
            duration_ms,
            playable: true,
            ..Default::default()
        });
        let until = Instant::now() + Duration::from_secs(30);
        while player.snapshot().position_ms < 220 {
            assert!(player.snapshot().error.is_none() && Instant::now() < until);
            wait(25);
        }
        eprintln!("playing {name}");
        wait(700);
        player.seek_ms(115000);
        wait(750);
        assert!((115150..117000).contains(&player.snapshot().position_ms));
        player.toggle_pause();
        wait(400);
        assert!(player.snapshot().paused);
        player.toggle_pause();
        wait(200);
        player.stop();
        wait(500);
        eprintln!("stopped {name}");
    }
    struct Gallery(Art, usize);
    impl App for Gallery {
        fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
            for _ in 0..4 {
                self.0.insert(
                    ctx,
                    self.1.to_string(),
                    Ok((
                        600,
                        600,
                        vec![160; 600 * 600 * 4],
                        0,
                        vec![160; 80 * 80 * 4],
                    )),
                );
                self.1 += 1;
            }
        }
    }
    let mut host = rust_glass::headless::Headless::new(1100, 760, 1.).unwrap();
    let mut app = Gallery(Art::default(), 0);
    eprintln!("gallery");
    for _ in 0..50 {
        host.step(&mut app, 0.04, &[]);
    }
    wait(600);
    eprintln!("end");
    drop(host);
    player.set_repeat(RepeatMode::Track);
    player.set_auto_advance(true);
    for (name, duration_ms) in [("vorbis", 240000), ("normal", 240000), ("large", 420000)] {
        eprintln!("repeat {name}");
        let serial = player.snapshot().finished_serial;
        player.play_track(Track {
            uri: format!("spotify:track:{name}"),
            duration_ms,
            playable: true,
            ..Default::default()
        });
        player.seek_ms(duration_ms - 350);
        let until = Instant::now() + Duration::from_secs(5);
        loop {
            let state = player.snapshot();
            if state.finished_serial > serial && (150..2000).contains(&state.position_ms) {
                assert_eq!(state.finished_serial, serial + 1);
                break;
            }
            assert!(
                state.error.is_none() && Instant::now() < until,
                "repeat failed: {name}, pos={}, loops={}",
                state.position_ms,
                state.finished_serial - serial
            );
            wait(25);
        }
        player.stop();
        wait(350);
    }
    player.set_auto_advance(false);
    let mp3 = std::fs::read(cache.dir().join("local.mp3")).unwrap();
    player.play_track(Track {
        narration: Some(rustify_core::dj::Clip::from_mp3(mp3, "Test".into())),
        duration_ms: 5000,
        playable: true,
        ..Default::default()
    });
    wait(700);
    let state = player.snapshot();
    assert!(state.is_playing() && state.position_ms > 200 && state.dj_level > 0.);
    player.stop();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "uses a signed-in Premium account, audio output and a GPU; sends a DJ request"]
async fn live_ui_dj() {
    let mut host = Headless::new(1100, 760, 1.).unwrap();
    host.ctx.theme.dark = true;
    host.ctx.set_accessibility(true);
    let mut desk = Desk::new(AuthSession::from_default().await.ok().expect("session"));
    desk.v.restore = None;
    desk.player.set_volume(0.);
    desk.extra.skip_dj_speech = false;
    desk.player.send(PlayerCommand::SkipDjSpeech(false));
    let mut app = Demo(desk, glow(&mut host.ctx));
    fn preview(h: &Headless, name: &str) {
        let Ok(dir) = std::env::var("RUSTIFY_DJ_PREVIEW_DIR") else {
            return;
        };
        let _ = std::fs::create_dir_all(&dir);
        if let Some(frame) = image::RgbaImage::from_raw(1100, 760, h.pixels()) {
            let _ = frame.save(std::path::Path::new(&dir).join(name));
        }
    }
    fn click(h: &mut Headless, app: &mut Demo, x: f32, y: f32) {
        h.step(app, 0.04, &[E::PointerMoved(vec2(x, y))]);
        h.step(app, 0.04, &[E::PointerDown]);
        h.step(app, 0.04, &[E::PointerUp]);
    }
    /// Presses the DJ button, wherever the layout has put it.
    fn button(h: &mut Headless, app: &mut Demo) {
        let p = app.0.dj.anchor.center();
        click(h, app, p.x, p.y);
    }
    /// Presses a control of the open DJ panel.
    fn panel(h: &mut Headless, app: &mut Demo, label: &str) {
        let inside = app.0.dj.bounds;
        let p = h.ctx.access_nodes().iter().rev().find(|n| n.label == tr(label) && inside.contains(n.rect.center()));
        let p = p.unwrap_or_else(|| panic!("no {label:?} in the panel")).rect.center();
        click(h, app, p.x, p.y);
    }
    fn advance(h: &mut Headless, app: &mut Demo, secs: f64) {
        for _ in 0..(secs * 60.).round() as usize {
            h.step(app, 1.0 / 60., &[]);
        }
    }
    async fn playing(h: &mut Headless, app: &mut Demo, voice: bool) {
        let start = Instant::now();
        loop {
            h.step(app, 0.06, &[]);
            let a = &app.0.audio;
            assert!(a.error.is_none(), "audio output failed: {:?}", a.error);
            if a.is_playing()
                && a.position_ms > 200
                && a.context_uri == rustify_core::dj::URI
                && a.now_playing
                    .as_ref()
                    .is_some_and(|t| t.narration.is_some() == voice)
            {
                return;
            }
            assert!(
                start.elapsed().as_secs() < 45,
                "DJ playback timed out (voice={voice})"
            );
            tokio::time::sleep(Duration::from_millis(70)).await;
        }
    }
    host.step(&mut app, 0.03, &[E::Focus(true)]);
    // Rapid toggles while the liquid is still moving must not drop a click.
    for i in 0..4 {
        button(&mut host, &mut app);
        host.step(&mut app, 0.05, &[]);
        assert_eq!(app.0.dj.open, i % 2 == 0, "rapid DJ click {i}");
    }
    host.settle(&mut app, 0.5);
    assert!(!app.0.dj.open);
    button(&mut host, &mut app);
    advance(&mut host, &mut app, 0.12);
    preview(&host, "opening.png");
    advance(&mut host, &mut app, 0.14);
    preview(&host, "opening2.png");
    advance(&mut host, &mut app, 0.16);
    preview(&host, "opening3.png");
    host.settle(&mut app, 0.55);
    assert!(app.0.dj.open && !app.0.audio.playing);
    preview(&host, "idle.png");
    click(&mut host, &mut app, 1092., 740.);
    assert!(!app.0.dj.open, "outside click should close DJ");
    button(&mut host, &mut app);
    host.settle(&mut app, 0.55);
    assert!(app.0.dj.open);
    panel(&mut host, &mut app, "Let DJ pick");
    advance(&mut host, &mut app, 0.27);
    assert!(app.0.dj.waiting());
    preview(&host, "thinking.png");
    advance(&mut host, &mut app, 0.35);
    preview(&host, "thinking2.png");
    playing(&mut host, &mut app, true).await;
    host.settle(&mut app, 0.4);
    preview(&host, "speech.png");
    panel(&mut host, &mut app, "Skip speech");
    playing(&mut host, &mut app, false).await;
    panel(&mut host, &mut app, "Collapse DJ");
    assert!(!app.0.dj.open);
    advance(&mut host, &mut app, 0.12);
    preview(&host, "closing.png");
    host.settle(&mut app, 0.55);
    button(&mut host, &mut app);
    host.settle(&mut app, 0.55);
    panel(&mut host, &mut app, "Ask DJ for music…");
    assert!(app.0.dj.editing);
    host.step(&mut app, 0.04, &[E::Text("Late night synthwave".into())]);
    host.settle(&mut app, 0.2);
    panel(&mut host, &mut app, "Send request");
    assert!(app.0.dj.waiting());
    advance(&mut host, &mut app, 0.27);
    preview(&host, "sending.png");
    playing(&mut host, &mut app, true).await;
    host.settle(&mut app, 0.4);
    preview(&host, "reply.png");
    panel(&mut host, &mut app, "Auto-skip voice");
    assert!(app.0.extra.skip_dj_speech);
    playing(&mut host, &mut app, false).await;
    assert!(app
        .0
        .audio
        .upcoming
        .iter()
        .all(|u| u.track.narration.is_none()));
    host.step(&mut app, 0.04, &[E::Key(Key::Escape)]);
    assert!(!app.0.dj.open && app.0.audio.is_playing());
    host.settle(&mut app, 0.5);
    app.0.expand_player();
    host.settle(&mut app, 0.6);
    button(&mut host, &mut app);
    host.settle(&mut app, 0.55);
    assert!(app.0.dj.open);
    panel(&mut host, &mut app, "Ask DJ for music…");
    assert!(app.0.dj.editing);
    preview(&host, "over-player.png");
    panel(&mut host, &mut app, "Send request");
    assert!(!app.0.dj.waiting(), "an empty request must not be sent");
    panel(&mut host, &mut app, "Ask DJ for music…");
    host.step(&mut app, 0.04, &[E::Text("Chill jazz for cooking".into())]);
    host.step(&mut app, 0.04, &[E::Key(Key::Enter)]);
    assert!(app.0.dj.waiting(), "Enter should submit the request");
    host.step(&mut app, 0.04, &[E::Key(Key::Escape)]);
    assert!(!app.0.dj.open);
    app.0.player.stop()
}

// Run explicitly on a signed-in development machine. Never print server payloads.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "uses the current Spotify session"]
async fn live_catalog() {
    let s = AuthSession::from_default().await.ok().expect("session");
    let api = ApiClient::from_session(&s);
    let pf = Pathfinder::new(api.clone());
    let (songs, spoken) = load_search_with_shows(&pf, "Lex Fridman")
        .await
        .ok()
        .expect("search");
    assert!(!spoken.is_empty() || songs.top.is_some());
    let (plan, country) = actions::account_summary(&api).await.ok().expect("summary");
    assert!(!plan.is_empty() && !country.is_empty());
    let show = podcast::load_show(&pf, "spotify:show:6SL7O7EJ83lk4ONyCCyWY7", 0, 10)
        .await
        .ok()
        .expect("book");
    assert!(show.show.is_audiobook && !show.episodes.is_empty());
    let ep = podcast::load_episode(&pf, "spotify:episode:7Cc2IgwpnRm2OS32OWIPqX")
        .await
        .ok()
        .expect("episode");
    assert!(!ep.show_uri.is_empty());
    let info = canvas::load_canvas(&pf, "spotify:track:3zOYmiNOuyDL0ClxJcEJ0T")
        .await
        .ok()
        .flatten()
        .expect("canvas");
    let bytes = canvas::download_canvas(&api, &info)
        .await
        .ok()
        .expect("clip");
    let frames = native::decode_canvas(bytes).expect("decoder");
    println!("{} frames", frames.len());
    assert!(frames.len() > 5 && frames[0] != frames[5]);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "uses a signed-in session and a GPU to scroll through search results"]
async fn live_search_scroll() {
    let mut host = Headless::new(1400, 900, 1.).unwrap();
    host.ctx.theme.dark = true;
    host.ctx.theme.glass_tint = 0.22;
    host.ctx.theme.thick.blur = 32.;
    let mut desk = Desk::new(AuthSession::from_default().await.ok().expect("session"));
    desk.v.restore = None;
    desk.news = None;
    let route = Route::Search("hello world".into());
    desk.go(route.clone());
    desk.v.search_filter = 3;
    let mut app = Demo(desk, glow(&mut host.ctx));
    let save = |h: &Headless, name: &str| {
        if let Some(dir) = std::env::var_os("RUSTIFY_SETUP_SHOTS") {
            image::RgbaImage::from_raw(1400, 900, h.pixels())
                .unwrap().save(PathBuf::from(dir).join(name)).unwrap();
        }
    };
    let cards = |app: &Demo| -> Vec<String> {
        match app.0.pages.get(&route).map(AsRef::as_ref) {
            Some(Page::Search(s)) => s.playlists.iter().map(|c| c.uri.clone()).collect(),
            _ => Vec::new(),
        }
    };
    let more = |app: &Demo| {
        matches!(
            app.0.pages.get(&route).map(AsRef::as_ref),
            Some(Page::Search(s)) if s.next.contains_key(&SearchGroup::Playlists)
        )
    };
    let offset = |app: &Demo| {
        let key = (route.clone(), app.0.v.search_filter);
        app.0.v.search_scroll.get(&key).map_or(0., |p| p.y)
    };
    host.step(&mut app, 0.02, &[E::Focus(true), E::PointerMoved(vec2(800., 600.))]);
    let start = Instant::now();
    while cards(&app).len() <= 30 {
        host.step(&mut app, 0.03, &[]);
        assert!(start.elapsed().as_secs() < 30, "no second page");
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    host.settle(&mut app, 1.);
    save(&host, "search-top.png");

    // Frame cost near the start and far down the list.
    let mut cost = Vec::new();
    let mut frames = Vec::new();
    while cards(&app).len() < 400 && more(&app) {
        host.step(&mut app, 1. / 60., &[E::Scroll(vec2(0., -60.))]);
        frames.push(host.info.last.ui_ms);
        if frames.len() == 60 {
            frames.sort_by(f32::total_cmp);
            cost.push((cards(&app).len(), frames[30], frames[57]));
            frames.clear();
        }
        assert!(start.elapsed().as_secs() < 60, "stuck at {} results", cards(&app).len());
        tokio::time::sleep(Duration::from_millis(4)).await;
    }
    for (n, mid, high) in &cost {
        println!("{n} results: ui {mid:.2} ms median, {high:.2} ms p95");
    }
    host.settle(&mut app, 1.5);
    save(&host, "search-deep.png");
    let (all, y) = (cards(&app), offset(&app));
    assert_eq!(all.iter().collect::<HashSet<_>>().len(), all.len(), "duplicates");
    assert!(y > 2000., "{y}");

    // Folding the sidebar fits more cards in a row. The same ones stay in view.
    let item = |app: &Demo| app.0.v.search_scroll[&(route.clone(), 3)].item;
    let first = item(&app);
    app.0.extra.compact = true;
    host.settle(&mut app, 1.);
    save(&host, "search-folded.png");
    assert!(offset(&app) < y - 500. && item(&app) == first);
    app.0.extra.compact = false;
    host.settle(&mut app, 1.);
    assert!((offset(&app) - y).abs() < 1. && item(&app) == first);
    // Another filter starts at its own top, and this one stays where it was.
    app.0.v.search_filter = 2;
    host.settle(&mut app, 0.5);
    save(&host, "search-albums.png");
    assert_eq!(offset(&app), 0.);
    app.0.v.search_filter = 3;
    host.settle(&mut app, 0.5);
    assert!((offset(&app) - y).abs() < 1., "{} {y}", offset(&app));

    // Opening a result and going back keeps the results and the position, even
    // after the scroll area itself is forgotten.
    app.0.go(Route::item(&all[0]));
    host.settle(&mut app, 1.);
    host.ctx.set_retention(Duration::ZERO);
    for _ in 0..1900 {
        host.step(&mut app, 1., &[]);
    }
    app.0.history_back();
    host.settle(&mut app, 1.);
    save(&host, "search-back.png");
    assert!(app.0.route == route);
    assert!(cards(&app).starts_with(&all));
    assert!((offset(&app) - y).abs() < 1., "{} {y}", offset(&app));
}

/// Plays a scripted state instead of the real player, so every screen can be
/// drawn without an account, network or sound.
struct Scripted {
    desk: Desk,
    glow: ImageId,
    state: Arc<PlayerState>,
}
impl App for Scripted {
    fn update(&mut self, ctx: &mut Context, info: &FrameInfo) {
        let _ = info;
        self.sound(ctx);
        self.desk.shell(ctx, self.glow);
    }
    fn sleep(&mut self, ctx: &mut Context) {
        self.desk.sleep(ctx)
    }
    fn awake(&mut self, ctx: &mut Context) {
        self.glow = glow(ctx);
        self.desk.awake(ctx);
        demo_art(&mut self.desk, ctx)
    }
}
impl Scripted {
    /// Everything but the picture.
    fn sound(&mut self, ctx: &mut Context) {
        // The real player may have been clicked. It must see its own state here,
        // or every frame would look like a new song.
        let own = self.desk.player.snapshot();
        let shown = std::mem::replace(&mut self.desk.audio, own);
        self.desk.tick(ctx);
        self.desk.audio = shown;
        self.desk.track_transition(ctx, &self.state);
        self.desk.audio = self.state.clone();
        look::melt(ctx, self.desk.accent_goal());
        css::apply_to_context(ctx, ACCENT);
        // Made-up music: a kick twice a second under a moving melody.
        let t = ctx.time as f32;
        let kick = (-(t * 2.).fract() * 5.).exp();
        self.desk.v.beat.meter.raw = std::array::from_fn(|i| {
            let u = i as f32 / meter::BANDS as f32;
            let bass = (1. - u * 5.).max(0.) * (0.06 + 0.22 * kick);
            let tune = 0.13 * (u * 38. + t * 1.7).sin() * (u * 11. - t * 2.3).cos();
            0.70 - 0.26 * u + bass + tune
        });
        if (t * 2.).floor() != ((t - ctx.dt) * 2.).floor() {
            self.desk.v.beat.meter.strike(1., 0.5);
        }
    }
}

const DEMO_HUES: [f32; 10] = [0.02, 0.58, 0.12, 0.83, 0.36, 0.95, 0.48, 0.68, 0.08, 0.28];
/// The covers of the made-up songs. Another theme lets go of them, and nothing could load them again.
fn demo_art(desk: &mut Desk, ctx: &mut Context) {
    for (i, hue) in DEMO_HUES.into_iter().enumerate() {
        let draw = |n: u32| {
            let mut out = Vec::with_capacity((n * n * 4) as usize);
            for y in 0..n {
                for x in 0..n {
                    let (u, v) = (x as f32 / n as f32, y as f32 / n as f32);
                    let k = (i % 4) as f32;
                    let d = ((u - 0.3 - 0.1 * k).powi(2) + (v - 0.6 + 0.08 * k).powi(2)).sqrt();
                    let ring = ((d * (9. + 3. * k)).sin() * 0.5 + 0.5).powi(3);
                    let c = Color::from_hsv((hue + 0.12 * v) % 1., 0.75 - 0.3 * ring, 0.25 + 0.65 * ring);
                    out.extend([(c.r * 255.) as u8, (c.g * 255.) as u8, (c.b * 255.) as u8, 255]);
                }
            }
            out
        };
        let image = (320, 320, draw(320), Color::from_hsv(hue, 0.6, 0.5).to_hex(), draw(80));
        desk.art.insert(ctx, format!("demo:{i}"), Ok(image));
    }
}

type Playing = Box<dyn Fn(usize, u64) -> Arc<PlayerState> + Send>;

/// A window full of made-up music, and the route of a playlist in it.
async fn demo_set(w: u32, h: u32, ppp: f32) -> (Headless, Scripted, Route, Playing) {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    // No session, settings or network of the person running this may be used.
    for key in ["LOCALAPPDATA", "APPDATA", "HOME", "XDG_DATA_HOME"] {
        std::env::set_var(key, dir.join("data"));
    }
    for key in ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY"] {
        std::env::set_var(key, "http://127.0.0.1:9");
    }
    std::env::set_var("SPOTIFY_ACCESS_TOKEN", "demo");
    std::fs::create_dir_all(dir.join("data")).unwrap();

    let mut host = Headless::new(w, h, ppp).unwrap();
    host.ctx.theme.dark = true;
    host.ctx.theme.accent = ACCENT;
    host.ctx.theme.focus_ring = false;
    host.ctx.theme.body_size = 15.;
    host.ctx.theme.glass_tint = 0.22;
    host.ctx.theme.thick.blur = 32.;
    host.ctx.theme.regular.blur = 24.;
    host.ctx.theme.lens.liquidity = 0.72;
    let glow = glow(&mut host.ctx);
    let mut desk = Desk::new(AuthSession::from_default().await.ok().expect("offline session"));
    desk.v.restore = None;
    desk.news = None;
    desk.extra.canvas = false;

    let art = move |i: usize| ImageSet {
        sources: vec![ImageSource {
            url: format!("demo:{}", i % DEMO_HUES.len()),
            width: Some(320),
            height: Some(320),
        }],
    };
    demo_art(&mut desk, &mut host.ctx);
    let names = ["Midnight Harbour", "Paper Lanterns", "Slow Orbit", "A Letter to the Tide That Never Came Back Home", "Glass Garden",
        "Northern Lines", "Afterglow", "Velvet Static", "Copper Sky", "Undertow"];
    let artists = ["Ilse Varga", "The Low Rooms", "Kanto", "Mira Osei", "Halden"];
    let track = move |i: usize| Track {
        uri: format!("spotify:track:{i:022}"),
        title: names[i % names.len()].into(),
        artists: vec![ArtistRef {
            uri: format!("spotify:artist:{:022}", i % 5),
            name: artists[i % 5].into(),
        }],
        artist_names: artists[i % 5].into(),
        duration_ms: 165_000 + i as u64 * 7_300,
        art: art(i),
        album: Some(AlbumRef {
            uri: format!("spotify:album:{:022}", i % 4),
            name: names[(i + 4) % names.len()].into(),
        }),
        playable: true,
        ..Default::default()
    };
    let card = |i: usize| Card {
        uri: format!("spotify:playlist:{i:022}"),
        kind: EntityKind::Playlist,
        title: names[(i * 3 + 1) % names.len()].into(),
        subtitle: artists[i % 5].into(),
        art: art(i * 3 + 1),
        color: None,
        round: false,
        track: None,
    };
    let section = |title: &str, from: usize, n: usize| HomeSection {
        title: title.into(),
        subtitle: String::new(),
        cards: (from..from + n).map(card).collect(),
        ..Default::default()
    };
    let home = HomeData {
        greeting: "Good evening".into(),
        chips: vec![],
        sections: vec![section("", 0, 8), section("Made for you", 8, 14), section("Jump back in", 22, 14)],
    };
    desk.pages.insert(Route::home(), Arc::new(Page::Home(home)));
    let list = PlaylistPage {
        uri: card(4).uri,
        title: "Glass Garden Sessions".into(),
        owner: "Demo".into(),
        art: art(3),
        tracks: (0..24).map(track).collect(),
        total_tracks: 24,
        ..Default::default()
    };
    let list_route = Route::item(&list.uri);
    desk.pages.insert(list_route.clone(), Arc::new(Page::List(list)));
    let library = LibraryV3 {
        items: (0..12)
            .map(|i| LibraryItem {
                uri: card(i).uri,
                name: card(i).title,
                art: card(i).art,
                ..Default::default()
            })
            .collect(),
        total_count: 12,
        ..Default::default()
    };
    desk.pages.insert(Route::library(), Arc::new(Page::Library(library)));

    let playing = move |i: usize, position_ms: u64| {
        let t = track(i);
        Arc::new(PlayerState {
            duration_ms: t.duration_ms,
            now_playing: Some(t),
            playing: true,
            position_ms,
            context_label: "Glass Garden Sessions".into(),
            upcoming: Arc::new((i + 1..i + 4)
                .map(|n| rustify_player::UpcomingItem {
                    source: rustify_player::UpcomingSource::Context(n),
                    track: track(n),
                })
                .collect()),
            ..Default::default()
        })
    };
    let app = Scripted { desk, glow, state: playing(1, 68_000) };
    (host, app, list_route, Box::new(playing))
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "times the colour wave of a new cover on a GPU, at the size of a real window"]
async fn flood_cost() {
    let (mut host, mut app, _, playing) = demo_set(2560, 1600, 1.5).await;
    println!("{}", host.describe());
    // The same quality the real window uses.
    host.ctx.quality = Quality::Reduced;
    host.step(&mut app, 0.016, &[E::Focus(true)]);
    host.settle(&mut app, 2.);
    let steps = [
        ("still", None),
        ("still line", None),
        ("still curve", None),
        ("living", None),
        ("flood", Some(3)),
        ("full screen", None),
        ("full screen line", None),
        ("lyrics", None),
        ("lyrics line", None),
    ];
    for (name, next) in steps {
        app.desk.extra.bar.shape = match name {
            _ if name.ends_with(" line") => meter::LINE,
            "still curve" => meter::CURVE,
            _ => meter::MIRROR,
        };
        if let Some(n) = next {
            app.state = playing(n, 1_000);
        }
        app.desk.extra.no_drift = name.starts_with("still");
        app.desk.v.expanded = name.starts_with("full screen") || name.starts_with("lyrics");
        // A bare line without a wave is what the bar would cost at least.
        app.desk.extra.bar.cursor = usize::from(name.ends_with(" line"));
        if name == "lyrics" {
            demo_lyrics(&mut app);
            app.desk.show_mode(1);
        }
        if name != "flood" {
            host.settle(&mut app, 2.);
        }
        let (mut gpu, mut cpu) = (Vec::new(), Vec::new());
        for _ in 0..150 {
            host.step(&mut app, 1. / 120., &[]);
            gpu.push(host.info.last.gpu_ms.unwrap_or(0.));
            cpu.push(host.info.last.ui_ms + host.info.last.encode_ms);
        }
        let first: Vec<String> = gpu[100..116].iter().map(|v| format!("{v:.1}")).collect();
        println!("{name}: frames {}", first.join(" "));
        let mean = gpu.iter().sum::<f32>() / gpu.len() as f32;
        for v in [&mut gpu, &mut cpu] {
            v.sort_by(f32::total_cmp);
        }
        println!(
            "{name}: gpu {mean:.2} ms mean, {:.2} ms median, {:.2} ms p95; cpu {:.2} ms median, {:.2} ms p95",
            gpu[75], gpu[142], cpu[75], cpu[142]
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "draws the main screens and their motion offline on a GPU into RUSTIFY_DEMO_DIR"]
async fn demo_screens() {
    const W: u32 = 1340;
    const H: u32 = 844;
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (mut host, mut app, list_route, playing) = demo_set(W, H, 1.).await;
    let save = |h: &Headless, name: &str| {
        image::RgbaImage::from_raw(W, H, h.pixels()).unwrap().save(dir.join(name)).unwrap();
    };
    let run = |host: &mut Headless, app: &mut Scripted, seconds: f32| {
        for _ in 0..(seconds * 60.).round() as usize {
            host.step(app, 1. / 60., &[]);
        }
    };

    host.step(&mut app, 0.016, &[E::Focus(true), E::PointerMoved(vec2(900., 20.))]);
    run(&mut host, &mut app, 1.5);
    app.desk.v.entered = -1.;
    app.desk.v.transition = Transition::Reveal;
    app.desk.go(Route::Settings);
    run(&mut host, &mut app, 0.8);
    save(&host, "10-settings.png");
    app.desk.go(Route::home());
    run(&mut host, &mut app, 0.12);
    save(&host, "01-home-in-a.png");
    run(&mut host, &mut app, 0.16);
    save(&host, "02-home-in-b.png");
    run(&mut host, &mut app, 1.2);
    save(&host, "03-home.png");
    host.step(&mut app, 0.016, &[E::PointerMoved(vec2(700., 560.))]);
    run(&mut host, &mut app, 0.6);
    save(&host, "04-home-hover.png");
    host.step(&mut app, 0.016, &[E::PointerMoved(vec2(1296., 363.))]);
    host.step(&mut app, 0.016, &[E::PointerDown]);
    host.step(&mut app, 0.016, &[E::PointerUp]);
    run(&mut host, &mut app, 0.12);
    save(&host, "12-shelf.png");
    run(&mut host, &mut app, 0.8);
    app.state = playing(3, 1_000);
    run(&mut host, &mut app, 0.18);
    save(&host, "05-track-a.png");
    run(&mut host, &mut app, 0.25);
    save(&host, "06-track-b.png");
    run(&mut host, &mut app, 1.6);
    app.state = playing(3, 90_000);
    run(&mut host, &mut app, 3.0);
    save(&host, "07-track-end.png");
    app.desk.navigate_side(Route::Files, 5);
    run(&mut host, &mut app, 0.1);
    save(&host, "13-nav.png");
    run(&mut host, &mut app, 0.6);
    app.desk.navigate_side(Route::Settings, 7);
    run(&mut host, &mut app, 0.09);
    save(&host, "14-page-a.png");
    run(&mut host, &mut app, 0.08);
    save(&host, "15-page-b.png");
    run(&mut host, &mut app, 1.);
    app.desk.go(list_route);
    run(&mut host, &mut app, 0.2);
    save(&host, "08-playlist-in.png");
    run(&mut host, &mut app, 1.4);
    save(&host, "09-playlist.png");
    app.desk.v.expanded = true;
    run(&mut host, &mut app, 1.4);
    save(&host, "11-expanded.png");
}

/// Every control that changes state, on one small sheet.
#[derive(Default)]
struct Controls {
    on: bool,
    pick: usize,
    playing: bool,
    liked: bool,
    chip: bool,
    repeat: usize,
    window: Option<usize>,
    maximized: bool,
}
impl App for Controls {
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        region(ctx, "controls", rect(0., 0., 330., 180.), |ui| {
            ui.painter().fill(rect(0., 0., 330., 180.), 0., Color::hex(0x161616));
            if let Some(n) = chrome::window_buttons(ui, rect(96., 134., chrome::BUTTONS, 32.), self.maximized) {
                self.window = Some(n);
                self.maximized ^= n == 1;
            }
            ui.in_rect("switch", rect(14., 14., 60., 32.), |ui| {
                ui.add(toggle(&mut self.on));
            });
            ui.in_rect("choice", rect(92., 14., 224., 36.), |ui| {
                ui.add(segments(&mut self.pick, &["Off", "All", "One"]).width(224.));
            });
            if play(ui, "play", rect(14., 68., 46., 46.), self.playing, false) {
                self.playing = !self.playing
            }
            if icon(ui, "heart", rect(74., 72., 38., 38.), Icon::Heart, "", self.liked) {
                self.liked = !self.liked
            }
            icon(ui, "shuffle", rect(12., 132., 38., 38.), Icon::Shuffle, "", false);
            icon(ui, "previous", rect(52., 132., 38., 38.), Icon::Backward, "", false);
            icon(ui, "next", rect(122., 72., 38., 38.), Icon::Forward, "", false);
            let glyph = [Icon::Repeat, Icon::RepeatOne][self.repeat];
            if icon(ui, "repeat", rect(170., 72., 38., 38.), glyph, "", true) {
                self.repeat = 1 - self.repeat
            }
            if pill(ui, "chip", rect(222., 74., 94., 34.), "Music", None, self.chip) {
                self.chip = !self.chip
            }
        });
    }
}

#[test]
#[ignore = "films every control that changes state on a GPU into RUSTIFY_DEMO_DIR"]
fn control_states() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    const S: u32 = 2;
    const W: u32 = 330 * S;
    const H: u32 = 180 * S;
    let mut host = Headless::new(W, H, S as f32).unwrap();
    host.ctx.theme.dark = true;
    host.ctx.theme.focus_ring = false;
    host.ctx.theme.lens.liquidity = 0.72;
    let mut app = Controls::default();
    host.step(&mut app, 0.016, &[E::Focus(true)]);
    host.settle(&mut app, 0.4);
    let targets = [
        vec2(44., 30.),
        vec2(280., 32.),
        vec2(37., 91.),
        vec2(93., 91.),
        vec2(141., 91.),
        vec2(189., 91.),
        vec2(250., 91.),
        vec2(119., 150.),
        vec2(165., 150.),
        vec2(211., 150.),
        vec2(93., 91.),
        vec2(37., 91.),
        vec2(31., 151.),
        vec2(71., 151.),
    ];
    // Each control is clicked on its own, and its part of the sheet is filmed.
    let shots = [0.03f32, 0.06, 0.09, 0.13, 0.18, 0.24, 0.32, 0.42, 0.56, 0.80];
    let area = [
        (2, 4, 84, 56),
        (84, 4, 240, 56),
        (8, 60, 58, 62),
        (66, 60, 54, 62),
        (116, 60, 50, 62),
        (164, 60, 50, 62),
        (216, 60, 106, 62),
        (90, 126, 150, 48),
        (90, 126, 150, 48),
        (90, 126, 150, 48),
        (66, 60, 54, 62),
        (8, 60, 58, 62),
        (8, 122, 46, 56),
        (48, 122, 46, 56),
    ];
    let mut film = image::RgbaImage::new(shots.len() as u32 * 240 * S, 14 * 62 * S);
    for (row, (at, (x, y, w, h))) in targets.into_iter().zip(area).enumerate() {
        host.step(&mut app, 0.016, &[E::PointerMoved(at)]);
        host.step(&mut app, 0.016, &[E::PointerDown]);
        host.step(&mut app, 0.016, &[E::PointerUp]);
        let mut t = 0.;
        for (column, shot) in shots.into_iter().enumerate() {
            while t < shot {
                host.step(&mut app, 1. / 120., &[]);
                t += 1. / 120.;
            }
            let frame = image::RgbaImage::from_raw(W, H, host.pixels()).unwrap();
            let part = image::imageops::crop_imm(&frame, x * S, y * S, w * S, h * S).to_image();
            let to = (column as i64 * 240 * S as i64, row as i64 * 62 * S as i64);
            image::imageops::replace(&mut film, &part, to.0, to.1);
        }
    }
    film.save(dir.join("controls.png")).unwrap();
    assert!(app.on && app.pick == 2 && !app.playing && !app.liked && app.repeat == 1 && app.chip);
    assert!(app.maximized && app.window == Some(2));
}

fn demo_lyrics(app: &mut Scripted) {
    let song = app.state.now_playing.clone().unwrap();
    let now = app.state.position_ms;
    let words = [
        "Lanterns along the quiet water",
        "Every colour learning how to breathe",
        "Hold the evening, let it turn slowly",
        "We were only passing underneath",
        "Carry me over",
    ];
    let lines = words.into_iter().enumerate().map(|(i, text)| lyrics::LyricLine {
        start_ms: (now + i as u64 * 4_000).saturating_sub(4_200),
        words: text.into(),
        ..Default::default()
    });
    let page = lyrics::Lyrics {
        sync_type: "LINE_SYNCED".into(),
        lines: lines.collect(),
        ..Default::default()
    };
    app.desk.pages.insert(Route::Lyrics(song.uri), Arc::new(Page::Lyrics(page)));
}

/// The scripted app with the opening on top, as `Rustify` draws it.
struct Opening(Scripted, Option<intro::Intro>, bool);
impl App for Opening {
    fn update(&mut self, ctx: &mut Context, info: &FrameInfo) {
        if self.2 {
            self.0.update(ctx, info);
        } else {
            background(ctx, self.0.glow, look::GLOW);
        }
        if self.1.as_mut().is_some_and(|i| !i.draw(ctx, self.2)) {
            self.1 = None;
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the travelling cover, the swipe, the lyrics and the opening into RUSTIFY_DEMO_DIR"]
async fn motion_films() {
    const W: u32 = 1340;
    const H: u32 = 844;
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (mut host, app, list_route, playing) = demo_set(W, H, 1.).await;
    let shot = |h: &Headless| {
        let full = image::RgbaImage::from_raw(W, H, h.pixels()).unwrap();
        image::imageops::resize(&full, W / 2, H / 2, image::imageops::FilterType::Triangle)
    };
    let sheet = |name: &str, frames: Vec<image::RgbaImage>| {
        let rows = (frames.len() as u32).div_ceil(3);
        let mut film = image::RgbaImage::new(3 * W / 2, rows * H / 2);
        for (i, frame) in frames.iter().enumerate() {
            let (x, y) = (i as u32 % 3 * W / 2, i as u32 / 3 * H / 2);
            image::imageops::replace(&mut film, frame, x as i64, y as i64);
        }
        film.save(dir.join(name)).unwrap();
    };
    fn run<A: App>(host: &mut Headless, app: &mut A, seconds: f32) {
        for _ in 0..(seconds * 120.).round() as usize {
            host.step(app, 1. / 120., &[]);
        }
    }

    // The opening: before the session is there, then into the player.
    host.step(&mut Opening(app, None, true), 0.016, &[E::Focus(true)]);
    let (mut host, app, _, _) = demo_set(W, H, 1.).await;
    let mut open = Opening(app, Some(Default::default()), false);
    host.step(&mut open, 0.016, &[E::Focus(true)]);
    let mut film = Vec::new();
    for (step, ready) in [(0.2, false), (0.2, false), (0.13, false), (0.06, false), (0.1, false), (0.2, false), (0.5, true), (0.18, true), (0.1, true), (0.1, true), (0.1, true), (0.6, true)] {
        open.2 = ready;
        run(&mut host, &mut open, step);
        film.push(shot(&host));
    }
    assert!(open.1.is_none(), "the opening ends");
    sheet("20-opening.png", film);
    let mut app = open.0;

    // A song is clicked in a playlist.
    app.desk.v.entered = -1.;
    app.desk.v.transition = Transition::Reveal;
    app.desk.go(list_route);
    host.step(&mut app, 0.016, &[E::PointerMoved(vec2(700., 670.))]);
    run(&mut host, &mut app, 2.2);
    host.step(&mut app, 0.016, &[E::PointerDown]);
    host.step(&mut app, 0.016, &[E::PointerUp]);
    assert!(app.desk.v.toss.is_some(), "the click sends the cover off");
    let mut film = Vec::new();
    for (i, step) in [0.03, 0.08, 0.1, 0.12, 0.14, 0.12, 0.2, 0.3, 0.6].into_iter().enumerate() {
        if i == 4 {
            let row = app.desk.v.toss.as_ref().and_then(|f| f.wants()).unwrap();
            let n: usize = row.rsplit(':').next().unwrap().parse().unwrap();
            app.state = playing(n, 0);
        }
        run(&mut host, &mut app, step);
        film.push(shot(&host));
    }
    assert!(app.desk.v.toss.is_none(), "the cover has landed");
    sheet("21-flight.png", film);

    // Full screen: the cover comes out of the player.
    let full = |h: &Headless, name: &str| {
        image::RgbaImage::from_raw(W, H, h.pixels()).unwrap().save(dir.join(name)).unwrap()
    };
    run(&mut host, &mut app, 0.6);
    host.step(&mut app, 0.016, &[E::PointerMoved(vec2(63., 783.))]);
    host.step(&mut app, 0.016, &[E::PointerDown]);
    host.step(&mut app, 0.016, &[E::PointerUp]);
    assert!(app.desk.v.expanded);
    let mut film = Vec::new();
    for step in [0.03, 0.05, 0.06, 0.07, 0.08, 0.1, 0.14, 0.25, 1.2] {
        run(&mut host, &mut app, step);
        film.push(shot(&host));
    }
    sheet("25-open.png", film);
    full(&host, "26-listening.png");
    app.state = playing(3, 0);
    run(&mut host, &mut app, 2.);
    full(&host, "27-long-title.png");

    // The end of a song: the next one turns round, then comes in.
    let end = playing(3, 0).duration_ms;
    host.step(&mut app, 0.016, &[E::PointerMoved(vec2(700., 20.))]);
    let mut film = Vec::new();
    app.state = playing(3, end - 20_000);
    run(&mut host, &mut app, 0.6);
    film.push(shot(&host));
    app.state = playing(3, end - 9_000);
    run(&mut host, &mut app, 0.6);
    film.push(shot(&host));
    full(&host, "32-due.png");
    app.state = playing(4, 0);
    for step in [0.06, 0.07, 0.07, 0.08, 0.1, 0.14, 0.8] {
        run(&mut host, &mut app, step);
        film.push(shot(&host));
    }
    sheet("32-next.png", film);
    app.state = playing(3, 0);
    run(&mut host, &mut app, 1.);

    // Leaning towards the pointer, then a swipe to the next song.
    host.step(&mut app, 0.016, &[E::PointerMoved(vec2(180., 250.))]);
    run(&mut host, &mut app, 0.8);
    let mut film = vec![shot(&host)];
    host.step(&mut app, 0.016, &[E::PointerMoved(vec2(440., 480.))]);
    run(&mut host, &mut app, 0.7);
    film.push(shot(&host));
    let playing_before = app.desk.audio.playing;
    host.step(&mut app, 0.008, &[E::PointerDown]);
    for i in 1..=24 {
        host.step(&mut app, 0.008, &[E::PointerMoved(vec2(440. - 9. * i as f32, 480.))]);
        if i == 14 {
            film.push(shot(&host));
        }
    }
    film.push(shot(&host));
    let side = app.desk.v.stage.side();
    assert!((-0.5..-0.35).contains(&side), "the cover follows the pointer: {side}");
    host.step(&mut app, 0.008, &[E::PointerUp]);
    run(&mut host, &mut app, 0.05);
    film.push(shot(&host));
    app.state = playing(4, 0);
    for step in [0.03, 0.08, 0.14, 1.2] {
        run(&mut host, &mut app, step);
        film.push(shot(&host));
    }
    assert_eq!(app.desk.audio.playing, playing_before, "a swipe is not a click");
    sheet("22-swipe.png", film);

    // The artist below: the cover folds away.
    app.desk.v.stage.jump = true;
    let mut film = Vec::new();
    for step in [0.05, 0.05, 0.06, 0.08, 0.12, 0.9] {
        run(&mut host, &mut app, step);
        film.push(shot(&host));
    }
    sheet("28-scroll.png", film);
    app.desk.v.stage.reset = true;
    run(&mut host, &mut app, 1.);

    // To the lyrics.
    demo_lyrics(&mut app);
    app.desk.show_mode(1);
    let mut film = Vec::new();
    for step in [0.06, 0.08, 0.1, 0.12, 0.2, 0.8] {
        run(&mut host, &mut app, step);
        film.push(shot(&host));
    }
    sheet("29-to-lyrics.png", film);

    // Lyrics, word by word.
    app.state = playing(6, 20_000);
    demo_lyrics(&mut app);
    app.desk.show_mode(1);
    let mut film = Vec::new();
    for i in 0..6 {
        let at = 20_000 + i * 380;
        for k in 0..45 {
            app.state = playing(6, at + k * 8);
            host.step(&mut app, 1. / 120., &[]);
        }
        film.push(shot(&host));
        if i == 3 {
            image::RgbaImage::from_raw(W, H, host.pixels()).unwrap().save(dir.join("23-lyrics-full.png")).unwrap();
        }
    }
    sheet("23-lyrics.png", film);

    // Back into the player.
    app.desk.show_mode(0);
    run(&mut host, &mut app, 1.2);
    app.desk.v.expanded = false;
    let mut film = Vec::new();
    for step in [0.03, 0.05, 0.06, 0.07, 0.1, 0.4] {
        run(&mut host, &mut app, step);
        film.push(shot(&host));
    }
    sheet("30-close.png", film);

    // The background, one song long.
    app.desk.go(Route::home());
    run(&mut host, &mut app, 1.5);
    let mut film = Vec::new();
    for phase in [0., 0.7, 1.4, 2.8, 4.2, 5.6] {
        app.desk.v.beat.drift = phase;
        run(&mut host, &mut app, 0.02);
        film.push(shot(&host));
    }
    sheet("24-living.png", film);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "draws the full screen in windows of several sizes into RUSTIFY_DEMO_DIR"]
async fn full_screen_sizes() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    for (w, h) in [(820u32, 620u32), (960, 1000), (1706, 1066)] {
        let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
        app.state = playing(3, 68_000);
        host.step(&mut app, 0.016, &[E::Focus(true)]);
        app.desk.v.expanded = true;
        host.settle(&mut app, 2.);
        for mode in [0, 1] {
            demo_lyrics(&mut app);
            app.desk.show_mode(mode);
            host.settle(&mut app, 1.5);
            image::RgbaImage::from_raw(w, h, host.pixels())
                .unwrap()
                .save(dir.join(format!("31-size-{w}-{mode}.png")))
                .unwrap();
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the search field into RUSTIFY_DEMO_DIR"]
async fn search_film() {
    const W: u32 = 1340;
    const H: u32 = 844;
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (mut host, mut app, list_route, playing) = demo_set(W, H, 1.).await;
    app.desk.extra.local_recent.clear();
    app.desk.v.history_searches.clear();
    for n in 0..4 {
        let song = playing(n, 0).now_playing.clone().unwrap();
        app.desk.remember_history(RecentItem {
            uri: song.uri.clone(),
            title: song.title.clone(),
            subtitle: "Song".into(),
            art: song.art.clone(),
            kind: EntityKind::Track,
            color: None,
            added_at: String::new(),
            artists: Vec::new(),
        });
    }
    // Only the part of the window around the field.
    let (x, w, h) = (380, 830, 470);
    let sheet = |name: &str, frames: Vec<image::RgbaImage>| {
        let mut film = image::RgbaImage::new(3 * w, (frames.len() as u32).div_ceil(3) * h);
        for (i, frame) in frames.iter().enumerate() {
            let part = image::imageops::crop_imm(frame, x, 0, w, h).to_image();
            image::imageops::replace(&mut film, &part, (i as u32 % 3 * w) as i64, (i as u32 / 3 * h) as i64);
        }
        film.save(dir.join(name)).unwrap();
    };
    let shot = |h: &Headless| image::RgbaImage::from_raw(W, H, h.pixels()).unwrap();
    let run = |host: &mut Headless, app: &mut Scripted, seconds: f32| {
        for _ in 0..(seconds * 120.).round() as usize {
            host.step(app, 1. / 120., &[]);
        }
    };
    app.desk.go(list_route);
    host.step(&mut app, 0.016, &[E::Focus(true), E::PointerMoved(vec2(1200., 600.))]);
    run(&mut host, &mut app, 5.5);
    let small = app.desk.v.search_rect;
    let mut film = vec![shot(&host)];
    host.step(&mut app, 0.016, &[E::PointerMoved(small.center())]);
    host.step(&mut app, 0.016, &[E::PointerDown]);
    host.step(&mut app, 0.016, &[E::PointerUp]);
    for step in [0.03, 0.05, 0.07, 0.07, 0.08, 0.1, 0.14, 1.] {
        run(&mut host, &mut app, step);
        film.push(shot(&host));
    }
    sheet("33-search-open.png", film);
    let large = app.desk.v.search_rect;
    assert!(app.desk.v.search_history_open && large.width() > small.width() * 1.5);

    let mut film = Vec::new();
    host.step(&mut app, 0.016, &[E::PointerMoved(vec2(1200., 600.))]);
    host.step(&mut app, 0.016, &[E::PointerDown]);
    host.step(&mut app, 0.016, &[E::PointerUp]);
    for step in [0.04, 0.07, 0.1, 0.14, 1.2] {
        run(&mut host, &mut app, step);
        film.push(shot(&host));
    }
    assert!(!app.desk.v.search_history_open);
    assert!((app.desk.v.search_rect.width() - small.width()).abs() < 1., "it rests small again");
    // Halfway into the next word.
    let wait = 3.6 - (host.ctx.time % 3.6) as f32;
    run(&mut host, &mut app, wait + 0.14);
    film.push(shot(&host));
    host.step(&mut app, 0.016, &[E::PointerMoved(small.center())]);
    host.step(&mut app, 0.016, &[E::PointerDown]);
    host.step(&mut app, 0.016, &[E::PointerUp]);
    run(&mut host, &mut app, 1.);
    host.step(&mut app, 0.016, &[E::Text("Midnight".into())]);
    for step in [0.08, 0.2, 1.] {
        run(&mut host, &mut app, step);
        film.push(shot(&host));
    }
    assert_eq!(app.desk.v.query, "Midnight");
    assert!(matches!(app.desk.route, Route::Search(_)));
    sheet("34-search-use.png", film);
}

/// The scripted app with the title bar text of the real window.
struct Titled(Scripted, Option<intro::Intro>);
impl App for Titled {
    fn update(&mut self, ctx: &mut Context, info: &FrameInfo) {
        self.0.update(ctx, info);
        if std::mem::take(&mut self.0.desk.v.replay_intro) {
            self.1 = Some(intro::Intro::replay());
        }
        if self.1.as_mut().is_some_and(|i| !i.draw(ctx, true)) {
            self.1 = None;
        }
        let id = Id::new("chrome");
        let layer = ctx.layer(id, Order::Bar);
        let area = ctx.screen;
        nacre::wordmark(&mut Ui::new(ctx, layer, id, area));
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the shell on the page of Nacre Patcher into RUSTIFY_DEMO_DIR"]
async fn emblem_film() {
    const W: u32 = 2680;
    const H: u32 = 1688;
    const CELL: u32 = 380;
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (mut host, mut app, ..) = demo_set(W, H, 2.).await;
    host.step(&mut app, 0.016, &[E::Focus(true), E::PointerMoved(vec2(900., 600.))]);
    let run = |host: &mut Headless, app: &mut Scripted, seconds: f32| {
        for _ in 0..(seconds * 120.).round() as usize {
            host.step(app, 1. / 120., &[]);
        }
    };
    run(&mut host, &mut app, 2.);
    app.desk.navigate_side(Route::Nacre, 8);
    let mut sheet = image::RgbaImage::new(CELL * 8, CELL * 3);
    let mut middle = vec2(0., 0.);
    for n in 0..24u32 {
        // The opening, then the music, then the pointer on its way across.
        run(&mut host, &mut app, if n < 16 { 0.10 } else { 0.05 });
        if n >= 16 {
            let x = middle.x - 60. + 17. * (n - 16) as f32;
            host.step(&mut app, 1. / 120., &[E::PointerMoved(vec2(x, middle.y - 30.))]);
            run(&mut host, &mut app, 0.2);
        }
        middle = app.desk.v.emblem.middle;
        let all = image::RgbaImage::from_raw(W, H, host.pixels()).unwrap();
        if n == 15 {
            all.save(dir.join("40-emblem-page.png")).unwrap();
        }
        let (left, top) = ((middle.x * 2.) as u32 - CELL / 2, (middle.y * 2.) as u32 - CELL / 2);
        let part = image::imageops::crop_imm(&all, left, top, CELL, CELL).to_image();
        image::imageops::replace(&mut sheet, &part, (n % 8 * CELL) as i64, (n / 8 * CELL) as i64);
    }
    sheet.save(dir.join("40-emblem.png")).unwrap();
    let full = cursor::drawing(emblem::DRAWING, 1000).unwrap();
    full.save(dir.join("40-emblem-full.png")).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the shell in the side menu into RUSTIFY_DEMO_DIR"]
async fn mark_film() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    const CELL: (u32, u32) = (420, 150);
    let mut sheet = image::RgbaImage::new(CELL.0 * 3, CELL.1 * 4);
    for (column, w) in [(0, 2010), (2, 1140)] {
        let (mut host, mut app, ..) = demo_set(w, 1266, 1.5).await;
        host.step(&mut app, 0.016, &[E::Focus(true), E::PointerMoved(vec2(500., 300.))]);
        let run = |host: &mut Headless, app: &mut Scripted, seconds: f32| {
            for _ in 0..(seconds * 120.).round() as usize {
                host.step(app, 1. / 120., &[]);
            }
        };
        run(&mut host, &mut app, 2.);
        for n in 0..if column == 0 { 8 } else { 4 } {
            match n {
                0 => {}
                1 => {
                    host.step(&mut app, 0.004, &[E::PointerMoved(vec2(50., 844. - 151.))]);
                    run(&mut host, &mut app, 0.12);
                }
                6 | 3 if n == 6 || column == 2 => {
                    host.step(&mut app, 0.004, &[E::PointerDown]);
                    host.step(&mut app, 0.004, &[E::PointerUp]);
                    host.step(&mut app, 0.004, &[E::PointerMoved(vec2(500., 300.))]);
                    run(&mut host, &mut app, 1.5);
                }
                _ => run(&mut host, &mut app, 0.1),
            }
            let all = image::RgbaImage::from_raw(w, 1266, host.pixels()).unwrap();
            let part = image::imageops::crop_imm(&all, 0, 970, CELL.0, CELL.1).to_image();
            image::imageops::replace(&mut sheet, &part, ((column + n / 4) * CELL.0) as i64, (n % 4 * CELL.1) as i64);
        }
    }
    sheet.save(dir.join("41-mark.png")).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "draws the page of Nacre Patcher into RUSTIFY_DEMO_DIR"]
async fn nacre_page() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    for (w, h) in [(1340, 844), (760, 540), (1100, 1700)] {
        let (mut host, app, ..) = demo_set(w, h, 1.).await;
        let mut app = Titled(app, None);
        let save = |h: &Headless, name: &str| {
            let name = format!("35-nacre-{w}-{name}.png");
            image::RgbaImage::from_raw(w, h.pixels().len() as u32 / 4 / w, h.pixels()).unwrap().save(dir.join(name)).unwrap()
        };
        let run = |host: &mut Headless, app: &mut Titled, seconds: f32| {
            for _ in 0..(seconds * 120.).round() as usize {
                host.step(app, 1. / 120., &[]);
            }
        };
        host.step(&mut app, 0.016, &[E::Focus(true)]);
        run(&mut host, &mut app, 1.5);
        // The entry of the side menu above the settings.
        let entry = app.0.desk.v.marks.nacre.unwrap().center();
        host.step(&mut app, 0.016, &[E::PointerMoved(entry)]);
        host.step(&mut app, 0.016, &[E::PointerDown]);
        host.step(&mut app, 0.016, &[E::PointerUp]);
        assert!(app.0.desk.route == Route::Nacre, "the entry opens the page");
        run(&mut host, &mut app, 0.3);
        save(&host, "in");
        if h > 1000 {
            let file = dir.join("ball.png");
            cutout::tests::ball(|x, y| [if (x / 8 + y / 8) % 2 == 0 { 255. } else { 214. }; 3]).save(&file).unwrap();
            let import = cursor::import(&file).unwrap();
            assert_eq!(import.other.as_ref().map(|o| o.1), Some(cursor::Cut::Free));
            app.0.desk.take_import(&mut host.ctx, import);
            app.0.desk.extra.bar.cursor = meter::PICTURE;
        }
        run(&mut host, &mut app, 2.);
        save(&host, "page");
        if h > 1000 {
            let file = dir.join("photo.png");
            cutout::tests::ball(cutout::tests::busy).save(&file).unwrap();
            let import = cursor::import(&file).unwrap();
            assert_eq!(import.other.as_ref().map(|o| o.1), Some(cursor::Cut::Round));
            app.0.desk.take_import(&mut host.ctx, import);
            run(&mut host, &mut app, 1.);
            save(&host, "photo");
        }
        if h != 844 {
            continue;
        }
        host.step(&mut app, 0.016, &[E::PointerMoved(vec2(1200., 140.))]);
        run(&mut host, &mut app, 1.);
        save(&host, "lean");
        app.0.desk.navigate_side(Route::Settings, 7);
        run(&mut host, &mut app, 0.09);
        save(&host, "to-settings");
        run(&mut host, &mut app, 1.);
        app.0.desk.navigate_side(Route::Nacre, 8);
        app.0.desk.v.replay_intro = true;
        run(&mut host, &mut app, 0.12);
        save(&host, "replay");
        run(&mut host, &mut app, 3.);
        assert!(app.1.is_none(), "the opening ends again");
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "walks through both tours and draws them into RUSTIFY_DEMO_DIR"]
async fn the_tour() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let file = dir.join("Nacre Patcher.exe");
    let theme = std::env::var("RUSTIFY_TOUR_THEME").ok();
    for (w, h) in [(1340, 844), (760, 540)] {
        // The second one is for somebody who had Nacre Patcher before.
        for again in [false, true] {
            let (mut host, mut app, ..) = demo_set(w, h, 1.).await;
            i18n::set(i18n::Language::from_locale(&std::env::var("RUSTIFY_SHOTS_LANG").unwrap_or_default()));
            let kind = if again { "news" } else { "tour" };
            let save = |h: &Headless, name: &str| {
                let name = format!("36-{kind}-{w}-{name}.png");
                image::RgbaImage::from_raw(w, h.pixels().len() as u32 / 4 / w, h.pixels()).unwrap().save(dir.join(name)).unwrap()
            };
            let run = |host: &mut Headless, app: &mut Scripted, seconds: f32| {
                for _ in 0..(seconds * 120.).round() as usize {
                    host.step(app, 1. / 120., &[]);
                }
            };
            std::fs::write(&file, b"an app and Nacre.Launcher.1").unwrap();
            host.step(&mut app, 0.016, &[E::Focus(true)]);
            if let Some(theme) = &theme {
                app.desk.allow_themes(&mut host.ctx, true);
                app.desk.use_theme_named(&mut host.ctx, theme);
                run(&mut host, &mut app, 3.);
            }
            run(&mut host, &mut app, 1.);
            assert!(app.desk.v.tour.is_none());
            app.desk.v.welcome = Some(nacre::Welcome { launcher: Some(file.clone()), again });
            app.desk.v.rustify_new = true;
            run(&mut host, &mut app, 2.8);
            assert!(app.desk.v.tour.is_some(), "it starts by itself");
            save(&host, "0");
            // The card with the news, what the new Rustify brought, and the end of the launcher.
            let last = if again { 2 } else { 11 } - (!again && !dock::POSSIBLE) as usize;
            for n in 1..=last {
                host.step(&mut app, 0.016, &[E::Key(Key::Enter)]);
                run(&mut host, &mut app, 0.16);
                if n < 3 {
                    save(&host, &format!("{n}-on-the-way"));
                }
                run(&mut host, &mut app, if n == last { 1. } else { 2.2 });
                assert!(file.exists() || n == last, "it is only deleted at the end");
                save(&host, &n.to_string());
            }
            for _ in 0..30 {
                std::thread::sleep(Duration::from_millis(10));
                run(&mut host, &mut app, 0.1);
            }
            assert!(!file.exists(), "the launcher has removed itself");
            save(&host, "end");
            host.step(&mut app, 0.016, &[E::Key(Key::Enter)]);
            run(&mut host, &mut app, 0.6);
            assert!(app.desk.v.tour.is_none() && !app.desk.v.rustify_new);
        }
    }
}

/// The page where the dock gets its look, with a picture from
/// RUSTIFY_DOCK_PICTURE on it.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "draws the page of the dock into RUSTIFY_DEMO_DIR"]
async fn dock_studio() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    for (w, h) in [(1340, 844), (760, 540)] {
        let (mut host, mut app, ..) = demo_set(w, h, 1.).await;
        i18n::set(i18n::Language::from_locale(&std::env::var("RUSTIFY_SHOTS_LANG").unwrap_or_default()));
        let save = |h: &Headless, name: &str| {
            let name = format!("37-studio-{w}-{name}.png");
            image::RgbaImage::from_raw(w, h.pixels().len() as u32 / 4 / w, h.pixels()).unwrap().save(dir.join(name)).unwrap()
        };
        let run = |host: &mut Headless, app: &mut Scripted, seconds: f32, first: &[E]| {
            for n in 0..(seconds * 120.).round() as usize {
                host.step(app, 1. / 120., if n == 0 { first } else { &[] });
            }
        };
        run(&mut host, &mut app, 1., &[E::Focus(true)]);
        app.desk.go(Route::Nacre);
        run(&mut host, &mut app, 1., &[]);
        save(&host, "nacre");
        app.desk.go(Route::Studio);
        run(&mut host, &mut app, 1.5, &[]);
        save(&host, "plain");
        app.desk.take_dock_picture(&mut host.ctx, Some(String::new()));
        run(&mut host, &mut app, 1., &[]);
        save(&host, "picture");
        // The picture follows the hand.
        app.desk.extra.dock.zoom = 2.;
        run(&mut host, &mut app, 0.5, &[E::PointerMoved(vec2(w as f32 * 0.6, 290.))]);
        run(&mut host, &mut app, 0.1, &[E::PointerDown]);
        run(&mut host, &mut app, 0.1, &[E::PointerMoved(vec2(w as f32 * 0.6 - 80., 290.))]);
        run(&mut host, &mut app, 0.1, &[E::PointerUp]);
        assert!(app.desk.extra.dock.pan[0] > 0.55, "{:?}", app.desk.extra.dock.pan);
        app.desk.extra.dock.font = "Segoe Print".into();
        app.desk.v.studio.as_mut().unwrap().show(1, false);
        run(&mut host, &mut app, 1., &[]);
        save(&host, "rest");
        for (n, tab) in ["themes", "ground", "text", "content", "shape", "behavior"].into_iter().enumerate() {
            app.desk.v.studio.as_mut().unwrap().show(n, true);
            std::thread::sleep(Duration::from_millis(300));
            run(&mut host, &mut app, 1., &[]);
            save(&host, tab);
            run(&mut host, &mut app, 0.8, &[E::Scroll(vec2(0., -400.))]);
            save(&host, &format!("{tab}-below"));
            run(&mut host, &mut app, 0.8, &[E::Scroll(vec2(0., 2000.))]);
        }
        app.desk.go(Route::Nacre);
        run(&mut host, &mut app, 2., &[]);
        assert!(app.desk.v.studio.is_none(), "it goes when nobody looks");
    }
}

#[cfg(windows)]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "draws the news about a new Nacre Patcher into RUSTIFY_DEMO_DIR"]
async fn a_new_nacre() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    for (w, h) in [(1340, 844), (760, 540)] {
        let (mut host, mut app, ..) = demo_set(w, h, 1.).await;
        host.ctx.set_accessibility(true);
        i18n::set(i18n::Language::from_locale(&std::env::var("RUSTIFY_SHOTS_LANG").unwrap_or_default()));
        let save = |h: &Headless, name: &str| {
            let name = format!("38-renew-{w}-{name}.png");
            image::RgbaImage::from_raw(w, h.pixels().len() as u32 / 4 / w, h.pixels()).unwrap().save(dir.join(name)).unwrap()
        };
        let run = |host: &mut Headless, app: &mut Scripted, seconds: f32, first: &[E]| {
            for n in 0..(seconds * 60.).round() as usize {
                host.step(app, 1. / 60., if n == 0 { first } else { &[] });
            }
        };
        run(&mut host, &mut app, 6., &[E::Focus(true)]);
        for (step, name) in ["none", "offer", "load", "failed"].into_iter().enumerate() {
            app.desk.go(Route::home());
            app.desk.fresh = renew::Renew::pretend(step);
            run(&mut host, &mut app, 1.5, &[]);
            save(&host, name);
            app.desk.go(Route::Nacre);
            run(&mut host, &mut app, 1.5, &[]);
            save(&host, &format!("{name}-page"));
        }
        run(&mut host, &mut app, 1.5, &[E::PointerMoved(vec2(w as f32 * 0.6, 260.)), E::Scroll(vec2(0., -9000.))]);
        save(&host, "about");
        // Closed once, it stays away.
        app.desk.fresh = renew::Renew::pretend(1);
        app.desk.go(Route::home());
        run(&mut host, &mut app, 1.5, &[]);
        save(&host, "again");
        let at = host.ctx.access_nodes().iter().rev().find(|n| n.label == i18n::tr("Not Now")).expect("the cross").rect.center();
        run(&mut host, &mut app, 0.1, &[E::PointerMoved(at)]);
        run(&mut host, &mut app, 0.1, &[E::PointerDown]);
        run(&mut host, &mut app, 1.5, &[E::PointerUp]);
        save(&host, "closed");
        assert!(app.desk.extra.renew_closed == "9.9.0", "the cross closes it");
    }
}

/// Words with a time for each, a rest in front and one held note.
fn sung_lyrics(app: &mut Scripted, start: u64, sync: &str) {
    let song = app.state.now_playing.clone().unwrap();
    let say = |at: u64, words: &str, steps: &[u64]| {
        let mut from = 0;
        let mut syllables = Vec::new();
        for (word, start_ms) in words.split_inclusive(' ').zip(steps) {
            syllables.push(lyrics::Syllable { start: from, start_ms: start + at + start_ms, end_ms: None });
            from += word.len();
        }
        lyrics::LyricLine { start_ms: start + at, words: words.into(), syllables, end_ms: None }
    };
    let page = lyrics::Lyrics {
        sync_type: sync.into(),
        provider_display_name: Some("LRCLIB".into()),
        lines: vec![
            say(6_000, "Lanterns along the quiet water", &[0, 500, 800, 950, 1300]),
            say(8_400, "Every colour learning how to breathe", &[0, 350, 700, 1100, 1300, 1500]),
            say(12_000, "Hold the evening", &[0, 300, 500]),
            say(14_600, "We were only passing underneath", &[0, 250, 500, 900, 1300]),
            say(17_000, "Carry me over, carry me slowly home", &[0, 300, 450, 900, 1200, 1350, 1800]),
            say(20_000, "Until the harbour lets us go", &[0, 300, 450, 900, 1200, 1350]),
            say(23_000, "Nobody sleeps by the sea", &[0, 500, 900, 1100, 1250]),
        ],
        ..Default::default()
    };
    app.desk.pages.insert(Route::Lyrics(song.uri), Arc::new(Page::Lyrics(page)));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the lyrics into RUSTIFY_DEMO_DIR"]
async fn lyrics_film() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    for (w, h) in [(1340u32, 844u32), (700, 760)] {
        let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
        i18n::set(i18n::Language::from_locale(&std::env::var("RUSTIFY_SHOTS_LANG").unwrap_or_default()));
        let save = |h: &Headless, name: &str| {
            let name = format!("39-lyrics-{w}-{name}.png");
            image::RgbaImage::from_raw(w, h.pixels().len() as u32 / 4 / w, h.pixels()).unwrap().save(dir.join(name)).unwrap()
        };
        let mut now = 20_000u64;
        let start = now;
        app.state = playing(6, now);
        sung_lyrics(&mut app, start, "SYLLABLE_SYNCED");
        host.step(&mut app, 0.016, &[E::Focus(true), E::PointerMoved(vec2(40., 20.))]);
        app.desk.v.expanded = true;
        app.desk.show_mode(1);
        let mut to = |host: &mut Headless, app: &mut Scripted, at: u64, first: &[E]| {
            let mut n = 0;
            while now < start + at {
                now += 8;
                app.state = playing(6, now);
                host.step(app, 0.008, if n == 0 { first } else { &[] });
                n += 1;
            }
        };
        for (at, name) in [(3_600, "rest"), (5_800, "rest-end"), (7_000, "first"), (8_380, "a0"), (8_460, "a1"), (8_540, "a2"), (8_640, "a3"), (8_780, "a4"), (9_000, "a5"), (10_700, "held"), (13_100, "long"), (15_400, "fourth")] {
            to(&mut host, &mut app, at, &[]);
            save(&host, name);
        }
        // Looking around by hand makes everything readable, and it comes back.
        let p = vec2(w as f32 * 0.55, h as f32 * 0.52);
        to(&mut host, &mut app, 15_500, &[E::PointerMoved(p)]);
        to(&mut host, &mut app, 16_300, &[E::Scroll(vec2(0., -90.))]);
        save(&host, "by-hand");
        to(&mut host, &mut app, 21_000, &[E::PointerMoved(vec2(40., 20.))]);
        save(&host, "back");
        app.desk.v.expanded = false;
        app.desk.v.pane = Pane::Lyrics;
        to(&mut host, &mut app, 23_600, &[]);
        save(&host, "pane");
        app.desk.v.pane = Pane::None;
        app.desk.v.expanded = true;
        sung_lyrics(&mut app, start, "UNSYNCED");
        to(&mut host, &mut app, 25_600, &[]);
        save(&host, "untimed");
        let uri = app.state.now_playing.as_ref().unwrap().uri.clone();
        app.desk.forget_lyrics();
        app.desk.errors.insert(Route::Lyrics(uri), "none".into());
        to(&mut host, &mut app, 27_000, &[]);
        save(&host, "missing");
    }
}

/// While a window is minimized or dragged very small nothing may break.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "draws tiny windows with the demo data"]
async fn tiny_windows() {
    for (w, h) in [(1, 1), (160, 28), (254, 60), (300, 200), (480, 360)] {
        let (mut host, mut app, ..) = demo_set(w, h, 1.).await;
        for route in [Route::home(), Route::Nacre, Route::Bars, Route::Studio, Route::Settings, Route::item(LIKED)] {
            app.desk.navigate_side(route, 1);
            for pane in [Pane::None, Pane::Queue, Pane::Lyrics] {
                app.desk.v.pane = pane;
                app.desk.v.expanded = pane == Pane::Queue;
                for _ in 0..12 {
                    host.step(&mut app, 1. / 30., &[]);
                }
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "draws the progress bar with the wave as cursor into RUSTIFY_DEMO_DIR"]
async fn bar_film_wave() {
    bar_film(0, "wave").await;
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "draws the progress bar with the pearl as cursor into RUSTIFY_DEMO_DIR"]
async fn bar_film_pearl() {
    bar_film(1, "pearl").await;
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "draws the progress bar with a picture as cursor into RUSTIFY_DEMO_DIR"]
async fn bar_film_image() {
    bar_film(2, "image").await;
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "draws the app in another color into RUSTIFY_DEMO_DIR"]
async fn app_color() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (w, h) = (1340, 844);
    let (mut host, mut app, _, playing) = demo_set(w, h, 1.).await;
    i18n::set(i18n::Language::from_locale(&std::env::var("RUSTIFY_SHOTS_LANG").unwrap_or_default()));
    app.state = playing(1, 70_000);
    let mut run = |app: &mut Scripted, seconds: f32, first: &[E], name: &str| {
        for n in 0..(seconds * 60.).round() as usize {
            host.step(app, 1. / 60., if n == 0 { first } else { &[] });
        }
        image::RgbaImage::from_raw(w, h, host.pixels()).unwrap().save(dir.join(format!("38-color-{name}.png"))).unwrap()
    };
    run(&mut app, 2., &[E::Focus(true), E::PointerMoved(vec2(700., 400.))], "usual");
    app.desk.extra.accent = Some(0xff6f91);
    run(&mut app, 2., &[], "own");
    app.desk.extra.accent_song = true;
    run(&mut app, 2., &[], "song");
    app.desk.navigate_side(Route::Settings, 7);
    run(&mut app, 2., &[], "settings");
    for n in 0..5 {
        for _ in 0..5 {
            run(&mut app, 0.02, &[E::Scroll(vec2(0., -110.))], &format!("settings-{n}"));
        }
        run(&mut app, 0.8, &[], &format!("settings-{n}"));
    }
}
#[tokio::test(flavor = "multi_thread")]
#[ignore = "films one design of the bar turning into another into RUSTIFY_DEMO_DIR"]
async fn bar_turns() {
    const W: u32 = 2010;
    const H: u32 = 1266;
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (mut host, mut app, _, playing) = demo_set(W, H, 1.5).await;
    app.state = playing(0, 70_000);
    host.step(&mut app, 0.016, &[E::Focus(true), E::PointerMoved(vec2(700., 600.))]);
    for (n, shape) in [meter::MIRROR, meter::CURVE, meter::SILK, meter::RINGS, meter::COLUMNS].into_iter().enumerate() {
        app.desk.extra.bar = meter::Style { shape, ..Default::default() };
        for k in 0..60 {
            for _ in 0..4 {
                host.step(&mut app, 1. / 120., &[]);
            }
            let all = image::RgbaImage::from_raw(W, H, host.pixels()).unwrap();
            let line = app.desk.v.bar_line;
            let left = (line.left() * 1.5) as u32 - 20;
            let wide = (line.width() * 1.5) as u32 + 40;
            image::imageops::crop_imm(&all, left, H - 105, wide.min(W - left), 90)
                .to_image()
                .save(dir.join(format!("turn-{n}-{k:03}.png")))
                .unwrap();
        }
    }
}
async fn bar_film(cursor: usize, name: &str) {
    const W: u32 = 2010;
    const H: u32 = 1266;
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (mut host, mut app, _, playing) = demo_set(W, H, 1.5).await;
    let run = |host: &mut Headless, app: &mut Scripted, seconds: f32| {
        for _ in 0..(seconds * 60.).round() as usize {
            host.step(app, 1. / 60., &[]);
        }
    };
    host.step(&mut app, 0.016, &[E::Focus(true), E::PointerMoved(vec2(700., 600.))]);
    app.desk.navigate_side(Route::Nacre, 8);
    run(&mut host, &mut app, 2.5);
    let shot = |h: &Headless| image::RgbaImage::from_raw(W, H, h.pixels()).unwrap();
    shot(&host).save(dir.join(format!("36-bar-page-{name}.png"))).unwrap();
    // The player bar of every look, one below the other.
    let star = dir.join(format!("star-{name}.svg"));
    std::fs::write(&star, cursor::tests::STAR).unwrap();
    let star = cursor::import(&star).expect("the star is read");
    assert!(star.other.is_none(), "the star has no background");
    app.desk.take_import(&mut host.ctx, star);
    // Alone just after a kick and between two, with the pointer near, pulled
    // and in silence.
    const STEPS: [&str; 5] = ["kick", "between", "near", "pulled", "silent"];
    const STRIP: u32 = 150;
    const WIDE: u32 = 640;
    {
        let mut sheet = image::RgbaImage::new(WIDE * STEPS.len() as u32, STRIP * meter::names().len() as u32);
        // NACRE_BAR draws only that one, after a longer piece of the song.
        let only = std::env::var("NACRE_BAR").ok().and_then(|v| v.parse::<usize>().ok());
        for shape in (0..meter::names().len()).filter(|n| only.is_none_or(|o| o == *n)) {
            app.desk.extra.bar = meter::Style { shape, cursor, color: (shape + cursor) % 3, ..Default::default() };
            for (n, step) in STEPS.into_iter().enumerate() {
                app.state = playing(shape, 70_000);
                if step == "silent" {
                    let mut quiet = (*app.state).clone();
                    quiet.paused = true;
                    app.state = Arc::new(quiet);
                }
                host.step(&mut app, 1. / 120., &[E::PointerMoved(vec2(700., 600.))]);
                run(&mut host, &mut app, if only.is_some() { 7. } else { 1. });
                let line = app.desk.v.bar_line;
                let grip = vec2(line.left() + line.width() * 0.42, line.center().y);
                if matches!(step, "near" | "pulled") {
                    host.step(&mut app, 1. / 120., &[E::PointerMoved(grip)]);
                    run(&mut host, &mut app, 0.5);
                }
                while (host.ctx.time * 2.).fract() as f32 > 0.02 {
                    host.step(&mut app, 1. / 120., &[]);
                }
                if step == "pulled" {
                    host.step(&mut app, 1. / 120., &[E::PointerDown]);
                    for k in 1..=14 {
                        host.step(&mut app, 1. / 120., &[E::PointerMoved(grip + vec2(k as f32 * 9., 0.))]);
                    }
                } else {
                    run(&mut host, &mut app, if step == "between" { 0.38 } else { 0.14 });
                }
                let all = shot(&host);
                let left = (line.left() * 1.5) as u32 - 20;
                let strip = image::imageops::crop_imm(&all, left, H - 165, WIDE, STRIP).to_image();
                image::imageops::replace(&mut sheet, &strip, n as i64 * WIDE as i64, shape as i64 * STRIP as i64);
                if step == "pulled" {
                    host.step(&mut app, 1. / 120., &[E::PointerUp]);
                    run(&mut host, &mut app, 0.5);
                }
            }
        }
        sheet.save(dir.join(format!("37-bar-{name}.png"))).unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "draws the frames after a kick of the bar NACRE_BAR into RUSTIFY_DEMO_DIR"]
async fn bar_after_a_kick() {
    const W: u32 = 2680;
    const H: u32 = 1688;
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let shape = std::env::var("NACRE_BAR").ok().and_then(|v| v.parse().ok()).unwrap_or(meter::SHOAL);
    let (mut host, mut app, _, playing) = demo_set(W, H, 2.).await;
    app.desk.extra.bar = meter::Style { shape, ..Default::default() };
    app.state = playing(1, 100_000);
    host.step(&mut app, 0.016, &[E::Focus(true), E::PointerMoved(vec2(700., 300.))]);
    for _ in 0..240 {
        host.step(&mut app, 1. / 60., &[]);
    }
    while (host.ctx.time * 2.).fract() as f32 > 0.02 {
        host.step(&mut app, 1. / 120., &[]);
    }
    let line = app.desk.v.bar_line;
    let (left, wide) = ((line.left() * 2.) as u32 - 20, (line.width() * 2.) as u32 + 40);
    let mut sheet = image::RgbaImage::new(wide * 2, 8 * 130);
    for n in 0..16 {
        for _ in 0..5 {
            host.step(&mut app, 1. / 120., &[]);
        }
        let all = image::RgbaImage::from_raw(W, H, host.pixels()).unwrap();
        let strip = image::imageops::crop_imm(&all, left, (line.center().y * 2.) as u32 - 85, wide, 130).to_image();
        image::imageops::replace(&mut sheet, &strip, (n / 8) * wide as i64, (n % 8) * 130);
    }
    sheet.save(dir.join("39-after-a-kick.png")).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "opens the page with all progress bars and picks one, into RUSTIFY_DEMO_DIR"]
async fn bar_gallery() {
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    for (w, h) in [(1340, 1720), (760, 1300)] {
        let (mut host, mut app, ..) = demo_set(w, h, 1.).await;
        let save = |h: &Headless, name: &str| {
            let image = image::RgbaImage::from_raw(w, h.pixels().len() as u32 / 4 / w, h.pixels()).unwrap();
            image.save(dir.join(format!("38-bars-{w}-{name}.png"))).unwrap()
        };
        let run = |host: &mut Headless, app: &mut Scripted, seconds: f32| {
            for _ in 0..(seconds * 120.).round() as usize {
                host.step(app, 1. / 120., &[]);
            }
        };
        let click = |host: &mut Headless, app: &mut Scripted, at: Vec2| {
            for e in [E::PointerMoved(at), E::PointerDown, E::PointerUp] {
                host.step(app, 1. / 120., &[e]);
            }
        };
        host.step(&mut app, 0.016, &[E::Focus(true), E::PointerMoved(vec2(5., 5.))]);
        app.desk.navigate_side(Route::Nacre, 8);
        run(&mut host, &mut app, 2.);
        save(&host, "card");
        app.desk.go(Route::Bars);
        run(&mut host, &mut app, 0.2);
        save(&host, "in");
        run(&mut host, &mut app, 1.6);
        // The third tile on the left when there are two columns.
        let tile = vec2(w as f32 * 0.42, 520.);
        host.step(&mut app, 0.016, &[E::PointerMoved(tile)]);
        run(&mut host, &mut app, 0.6);
        save(&host, "hover");
        let before = app.desk.extra.bar.shape;
        click(&mut host, &mut app, tile);
        assert_ne!(app.desk.extra.bar.shape, before, "a click picks the design");
        run(&mut host, &mut app, 0.14);
        save(&host, "pick");
        run(&mut host, &mut app, 1.);
        save(&host, "picked");
        app.desk.history_back();
        run(&mut host, &mut app, 1.);
        assert!(app.desk.route == Route::Nacre);
        save(&host, "back");
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the volume and the side menu into RUSTIFY_DEMO_DIR"]
async fn touch_film() {
    const W: u32 = 2680;
    const H: u32 = 1688;
    const CELL: (u32, u32) = (480, 150);
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (mut host, mut app, ..) = demo_set(W, H, 2.).await;
    let run = |host: &mut Headless, app: &mut Scripted, seconds: f32| {
        for _ in 0..(seconds * 120.).round() as usize {
            host.step(app, 1. / 120., &[]);
        }
    };
    let follow = |app: &mut Scripted| {
        let mut state = (*app.state).clone();
        state.volume = app.desk.player.snapshot().volume;
        app.state = Arc::new(state);
    };
    let away = E::PointerMoved(vec2(700., 400.));
    host.step(&mut app, 0.016, &[E::Focus(true), away.clone()]);
    run(&mut host, &mut app, 2.5);
    let volume = vec2(1130., 782.);
    let nacre = vec2(90., 690.);
    // What happens, where to look, and when.
    let nav = |y: f32| (vec![E::PointerMoved(vec2(90., y))], vec2(125., y));
    let rows: Vec<(Vec<E>, Vec2, f32)> = vec![
        (vec![E::PointerMoved(volume)], volume - vec2(20., 10.), 0.05),
        (vec![E::PointerDown], volume - vec2(20., 10.), 0.05),
        (vec![E::PointerMoved(volume - vec2(70., 0.))], volume - vec2(20., 10.), 0.05),
        (vec![E::PointerUp, away.clone()], volume - vec2(20., 10.), 0.14),
        (vec![E::PointerMoved(vec2(1017., 782.)), E::PointerDown, E::PointerUp], volume - vec2(20., 10.), 0.05),
        (vec![E::PointerDown, E::PointerUp], volume - vec2(20., 10.), 0.05),
        (vec![E::PointerMoved(nacre)], vec2(125., 690.), 0.09),
        (vec![away], vec2(125., 690.), 0.09),
        (nav(646.).0, nav(646.).1, 0.06),
    ];
    let mut sheet = image::RgbaImage::new(CELL.0 * 8, CELL.1 * rows.len() as u32);
    for (y, (events, at, pause)) in rows.into_iter().enumerate() {
        for e in events {
            host.step(&mut app, 1. / 120., &[e]);
        }
        for x in 0..8u32 {
            for _ in 0..3 {
                follow(&mut app);
                run(&mut host, &mut app, pause / 3.);
            }
            let all = image::RgbaImage::from_raw(W, H, host.pixels()).unwrap();
            let (left, top) = ((at.x * 2.) as u32 - CELL.0 / 2, (at.y * 2.) as u32 - CELL.1 / 2);
            let part = image::imageops::crop_imm(&all, left, top, CELL.0, CELL.1).to_image();
            image::imageops::replace(&mut sheet, &part, (x * CELL.0) as i64, y as i64 * CELL.1 as i64);
        }
        run(&mut host, &mut app, 0.6);
    }
    sheet.save(dir.join("39-touch.png")).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "times every design of the progress bar on a GPU, at the size of a real window"]
async fn design_cost() {
    let (mut host, mut app, ..) = demo_set(2560, 1600, 1.5).await;
    host.ctx.quality = Quality::Reduced;
    host.step(&mut app, 0.016, &[E::Focus(true)]);
    host.settle(&mut app, 2.);
    app.desk.extra.no_drift = true;
    // A second round tells what is the design and what the state of the GPU.
    let designs = (0..meter::names().len()).chain([0, 1]).map(|n| (meter::names()[n], n, None));
    let pages = [
        ("living Home", 0, Some(Route::home())),
        ("page of Nacre Patcher", 0, Some(Route::Nacre)),
        ("page with all designs", 0, Some(Route::Bars)),
        ("page with all designs, paused", 0, Some(Route::Bars)),
        ("living Home again", 0, Some(Route::home())),
        ("living Home in the theme Orbit", 0, Some(Route::home())),
        ("living Home in the theme Ink", 0, Some(Route::home())),
        ("living Home in the theme Eclipse", 0, Some(Route::home())),
        ("living Home in the theme Horizon", 0, Some(Route::home())),
        ("living Home in the theme Rain", 0, Some(Route::home())),
        ("living Home in the theme Blade", 0, Some(Route::home())),
        ("living Home in the theme ASCII", 0, Some(Route::home())),
    ];
    // NACRE_COST=Eclipse measures only what has that in its name, frame by frame.
    let only = std::env::var("NACRE_COST").ok();
    for (name, shape, route) in designs.chain(pages) {
        if only.as_ref().is_some_and(|o| !name.contains(o.as_str())) {
            continue;
        }
        app.desk.extra.bar.shape = shape;
        app.desk.extra.no_drift = !name.starts_with("living");
        let mut state = (*app.state).clone();
        state.paused = name.ends_with("paused");
        app.state = Arc::new(state);
        if let Some(route) = route {
            app.desk.go(route);
        }
        if let Some((_, theme)) = name.split_once("the theme ") {
            app.desk.allow_themes(&mut host.ctx, true);
            app.desk.use_theme_named(&mut host.ctx, &theme.to_lowercase())
        }
        host.settle(&mut app, 1.5);
        let (mut gpu, mut cpu) = (Vec::new(), Vec::new());
        for _ in 0..120 {
            host.step(&mut app, if only.is_some() { 1. / 240. } else { 1. / 120. }, &[]);
            gpu.push(host.info.last.gpu_ms.unwrap_or(0.));
            cpu.push(host.info.last.ui_ms + host.info.last.encode_ms);
            if only.is_some() && gpu.len() < 25 {
                println!("{:.2} ms, {} thousand px", gpu[gpu.len() - 1], host.info.gpu.redrawn_px / 1000)
            }
        }
        gpu.sort_by(f32::total_cmp);
        cpu.sort_by(f32::total_cmp);
        println!("{name}: gpu {:.2} ms, p95 {:.2}; cpu {:.2} ms, p95 {:.2}", gpu[60], gpu[114], cpu[60], cpu[114]);
    }
}

fn close(seen: &[u8], wanted: [u8; 3]) -> bool {
    seen.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) <= 2)
}

/// Changes in opposite corners span the window. What lies between them must
/// stay on screen: a frame that cleared it flashed in the light clear color.
#[test]
#[ignore = "draws on a GPU"]
fn changes_in_opposite_corners_keep_the_rest() {
    struct Corners(f32);
    impl App for Corners {
        fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
            let s = ctx.screen;
            let mut p = ctx.background();
            p.fill(s, 0., Color::rgb(0.1, 0.1, 0.3));
            for at in [s.min, s.max - vec2(20., 20.)] {
                p.fill(Rect::from_min_size(at, vec2(20., 20.)), 0., Color::white(self.0));
            }
        }
    }
    let mut host = Headless::new(1280, 800, 1.).unwrap();
    for i in 0..4 {
        host.step(&mut Corners(0.2 + 0.2 * i as f32), 0.01, &[]);
        let at = (400 * 1280 + 640) * 4;
        assert!(close(&host.pixels()[at..at + 3], [26, 26, 77]), "frame {i}");
        assert!(i == 0 || host.info.gpu.redrawn_px < 10_000, "frame {i}");
    }
}

/// An image that was removed while something still shows it is not there,
/// instead of a white block.
#[test]
#[ignore = "draws on a GPU"]
fn a_removed_image_is_not_white() {
    struct Late(ImageId);
    impl App for Late {
        fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
            let s = ctx.screen;
            let mut p = ctx.background();
            p.fill(s, 0., Color::rgb(0.1, 0.1, 0.3));
            p.image(s, 0., self.0, rect(0., 0., 1., 1.), Color::WHITE);
        }
    }
    let mut host = Headless::new(320, 200, 1.).unwrap();
    let id = host.ctx.add_image(1, 1, vec![200, 0, 0, 255]);
    host.step(&mut Late(id), 0.01, &[]);
    let at = (100 * 320 + 160) * 4;
    assert!(close(&host.pixels()[at..at + 3], [200, 0, 0]));
    host.ctx.remove_image(id);
    host.set_full_redraw(true);
    host.step(&mut Late(id), 0.01, &[]);
    assert!(close(&host.pixels()[at..at + 3], [26, 26, 77]));
}

/// Only the parts of a window that changed are drawn. They must fit together
/// to the same picture as a frame drawn in full.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "compares frames drawn in part with full ones on a GPU"]
async fn partial_frames_match_full_ones() {
    let (w, h) = (1500, 940);
    let (mut host, mut app, list, playing) = demo_set(w, h, 1.25).await;
    host.ctx.quality = Quality::Reduced;
    host.step(&mut app, 0.016, &[E::Focus(true), E::PointerMoved(vec2(500., 300.))]);
    let mut partial = 0;
    for (n, route) in [Route::home(), list, Route::Nacre, Route::Bars, Route::home()].into_iter().enumerate() {
        app.desk.go(route);
        app.desk.extra.no_drift = n % 2 == 0;
        app.desk.v.expanded = n == 4;
        app.state = playing(n, 30_000);
        for shot in 0..9 {
            for _ in 0..[7, 23, 61][shot % 3] {
                host.step(&mut app, 1. / 120., &[E::PointerMoved(vec2(300. + 90. * shot as f32, 300.))]);
                let drawn = host.info.gpu.redrawn_px;
                partial += usize::from(drawn > 0 && drawn < (w * h / 2) as u64);
            }
            let part = host.pixels();
            host.set_full_redraw(true);
            host.step(&mut app, 0., &[]);
            host.set_full_redraw(false);
            let full = host.pixels();
            let off = part.iter().zip(&full).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
            let count = part.iter().zip(&full).filter(|(a, b)| a.abs_diff(**b) > 6).count();
            println!("page {n}, frame {shot}: off by {off} at most, {count} values by more than 6");
            assert!(count < 60, "page {n}, frame {shot}");
        }
    }
    println!("{partial} frames drawn in part");
    assert!(partial > 100, "many frames are drawn in part: {partial}");
}

mod mini_film;
mod said_film;
mod stats_film;
mod shop_film;
mod showcase;

/// What the app keeps in memory while it is used and afterwards.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "tells what a window of the size of a laptop screen keeps in memory, on a GPU"]
async fn memory_use() {
    use windows::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
    let mb = |b: u64| b as f32 / 1048576.;
    let process = || {
        let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
        let size = std::mem::size_of_val(&m) as u32;
        unsafe { GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut m).cast(), size) }.unwrap();
        mb(m.PrivateUsage as u64)
    };
    println!("{:>16}: process {:.0} MB", "nothing yet", process());
    let empty = Headless::new(2560, 1504, 1.5).unwrap();
    println!("{:>16}: process {:.0} MB, GPU {:.0} MB", "an empty window", process(), mb(empty.memory().1));
    drop(empty);
    let (mut host, mut app, playlist, playing) = demo_set(2560, 1504, 1.5).await;
    app.state = playing(1, 30_000);
    println!("{}", host.describe());
    let tell = |host: &Headless, name: &str| {
        let (used, kept, kinds) = host.memory();
        let kinds: Vec<_> = kinds.iter().take(8).map(|(n, c, b)| format!("{n} {c}x {:.1}", mb(*b))).collect();
        println!("{name:>16}: process {:.0} MB, GPU {:.0} of {:.0} MB; {}", process(), mb(used), mb(kept), kinds.join(", "));
    };
    let run = |host: &mut Headless, app: &mut Scripted, seconds: f32, first: &[E]| {
        for n in 0..(seconds * 60.) as usize {
            host.step(app, 1. / 60., if n == 0 { first } else { &[] });
        }
    };
    run(&mut host, &mut app, 2., &[E::Focus(true), E::PointerMoved(vec2(700., 500.))]);
    tell(&host, "home");
    // As many covers as a few pages bring.
    for i in 0..150u8 {
        let n = if i % 3 == 0 { 600 } else { 300 };
        let art = (n, n, vec![i; (n * n * 4) as usize], 0, vec![i; 80 * 80 * 4]);
        app.desk.art.insert(&mut host.ctx, format!("more:{i}"), Ok(art));
        if i % 4 == 0 {
            run(&mut host, &mut app, 0.05, &[]);
        }
    }
    run(&mut host, &mut app, 1., &[]);
    tell(&host, "150 covers");
    app.desk.go(playlist);
    run(&mut host, &mut app, 1.5, &[]);
    tell(&host, "a playlist");
    run(&mut host, &mut app, 0.1, &[E::PointerDown]);
    run(&mut host, &mut app, 0.1, &[E::PointerUp]);
    demo_lyrics(&mut app);
    app.desk.v.pane = Pane::Lyrics;
    run(&mut host, &mut app, 1.5, &[]);
    tell(&host, "with lyrics");
    app.desk.v.expanded = true;
    run(&mut host, &mut app, 2., &[]);
    tell(&host, "full screen");
    app.desk.v.expanded = false;
    app.desk.v.pane = Pane::None;
    run(&mut host, &mut app, 20., &[]);
    tell(&host, "20 s later");
    let later = std::time::Instant::now() + traces::COVERS.calm;
    app.desk.art.fade(&mut host.ctx, later, None);
    run(&mut host, &mut app, 1., &[]);
    std::thread::sleep(Duration::from_secs(6));
    run(&mut host, &mut app, 3., &[]);
    tell(&host, "covers faded");
    app.desk.art.rest(&mut host.ctx);
    host.rest();
    tell(&host, "out of sight");
    // The driver gives the memory back a moment later, when it is asked again.
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(400));
        host.rest();
    }
    tell(&host, "8 s later");
    run(&mut host, &mut app, 1., &[]);
    tell(&host, "back");
    // What putting it aside costs a window that is in use.
    let paced = |host: &mut Headless, app: &mut Scripted| {
        let mut times: Vec<f32> = (0..240)
            .map(|_| {
                let t = std::time::Instant::now();
                host.step(app, 1. / 240., &[]);
                t.elapsed().as_secs_f32() * 1000.
            })
            .collect();
        let first = times[0];
        times.sort_by(f32::total_cmp);
        println!("frames: first {first:.1}, middle {:.1}, slowest {:.1} ms; {:.0} MB in RAM", times[120], times[239], sillage::process::used().unwrap() as f32 / 1048576.);
    };
    paced(&mut host, &mut app);
    for _ in 0..3 {
        sillage::process::put_aside();
        println!("put aside: {:.0} MB in RAM", sillage::process::used().unwrap() as f32 / 1048576.);
        paced(&mut host, &mut app);
    }
    let before = host.pixels();
    app.desk.art.rest(&mut host.ctx);
    host.rest();
    let (_, _, kinds) = host.memory();
    assert!(!kinds.iter().any(|k| ["scene", "backdrop", "half", "wall"].contains(&k.0.as_str())));
    let t = std::time::Instant::now();
    host.step(&mut app, 0.001, &[]);
    println!("the first frame back took {:.1} ms", t.elapsed().as_secs_f32() * 1000.);
    let after = host.pixels();
    let differ = before.iter().zip(&after).filter(|(a, b)| a.abs_diff(**b) > 12).count();
    println!("{:.2} % of it differs", differ as f32 * 100. / before.len() as f32);
    assert!(differ * 50 < before.len(), "the window must come back as it was");
}

/// Runs the app like its window does on a screen of 240 Hz: a frame is drawn
/// when something asked for one. Tells how many that are and what they cost.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "counts and times the frames of a window in front and behind others, on a GPU"]
async fn idle_cost() {
    let (mut host, mut app, _, playing) = demo_set(2010, 1266, 1.5).await;
    host.ctx.quality = Quality::Reduced;
    let clip: Vec<Arc<Vec<u8>>> = (0..96)
        .map(|n| Arc::new((0..(worker::VW * worker::VH * 3 / 2) as usize).map(|i| ((i / 97 + n * 5) % 200) as u8).collect()))
        .collect();
    for (name, front, play, video, pane) in [
        ("in front, paused", true, false, false, Pane::None),
        ("in front, playing", true, true, false, Pane::None),
        ("in front, film", true, true, true, Pane::Details),
        ("behind, paused", false, false, false, Pane::None),
        ("behind, playing", false, true, false, Pane::None),
        ("behind, details", false, true, false, Pane::Details),
        ("behind, lyrics", false, true, false, Pane::Lyrics),
        ("behind, film", false, true, true, Pane::Details),
    ] {
        app.state = playing(1, 30_000);
        if !play {
            let mut s = (*app.state).clone();
            s.paused = true;
            app.state = Arc::new(s);
        }
        demo_lyrics(&mut app);
        app.desk.extra.canvas = video;
        app.desk.v.pane = pane;
        app.desk.movie = Default::default();
        app.desk.movie.uri = app.state.now_playing.as_ref().unwrap().uri.clone();
        app.desk.movie.available = Some(video);
        if video {
            app.desk.movie.video_loaded(host.ctx.time, clip.clone());
            app.desk.movie.available = Some(true);
        }
        host.step(&mut app, 1. / 240., &[E::Focus(front), E::PointerLeft]);
        for _ in 0..240 {
            host.step(&mut app, 1. / 120., &[]);
        }
        let (mut frames, mut ms, mut wait) = (0, 0., 0.);
        let mut state = (*app.state).clone();
        for tick in 0..240 * 4 {
            wait += 1. / 240.;
            if !(host.ctx.wants_repaint() || host.ctx.repaint_deadline().is_some_and(|at| at <= host.ctx.time + wait)) {
                continue;
            }
            state.position_ms = 30_000 + if play { tick * 1000 / 240 } else { 0 };
            app.state = Arc::new(state.clone());
            host.step(&mut app, wait, &[]);
            wait = 0.;
            frames += 1;
            ms += host.info.last.ui_ms + host.info.last.encode_ms;
        }
        println!("{name}: {:.0} frames a second, {:.2} ms each, {:.1} % of a core", frames as f32 / 4., ms / frames.max(1) as f32, ms / 40.);
    }
}

/// A profile of somebody who does not exist.
fn demo_me(app: &Scripted, uri: &str) -> rustify_core::catalog::UserProfileView {
    let Some(Page::Home(home)) = app.desk.pages.get(&Route::home()).map(|p| p.as_ref().clone()) else { panic!() };
    let cards = |from: usize, round: bool| -> Vec<Card> {
        home.sections[1].cards.iter().skip(from).map(|c| Card { round, ..c.clone() }).collect()
    };
    rustify_core::catalog::UserProfileView {
        uri: uri.into(),
        display_name: "Ilse Varga".into(),
        image: cards(2, true)[0].art.clone(),
        followers: 38,
        following: 21,
        is_current_user: true,
        public_playlists: cards(0, false),
        followers_list: cards(3, true),
        recent_artists: cards(5, true),
        top_artists: cards(1, true),
        top_tracks: match app.desk.pages.values().find_map(|p| if let Page::List(l) = p.as_ref() { Some(l) } else { None }) {
            Some(l) => l.tracks[3..8].to_vec(),
            None => panic!("the list of the demo"),
        },
        ..Default::default()
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "draws the bubble and the page of the own profile on a GPU into RUSTIFY_DEMO_DIR"]
async fn own_profile() {
    const S: f32 = 1.5;
    const W: u32 = 2010;
    const H: u32 = 1266;
    let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
    let (mut host, mut app, _, _) = demo_set(W, H, S).await;
    let me = "spotify:user:demo";
    let view = demo_me(&app, me);
    let user = |art: &ImageSet| rustify_core::actions::UserProfile {
        uri: me.into(),
        display_name: view.display_name.clone(),
        avatar: art.clone(),
        ..Default::default()
    };
    let known = Arc::new(Page::Profile(user(&view.image)));
    let route = Route::User(me.into());
    let shot = |h: &Headless| image::RgbaImage::from_raw(W, H, h.pixels()).unwrap();
    let run = |host: &mut Headless, app: &mut Scripted, seconds: f32| {
        for _ in 0..(seconds * 120.).round() as usize {
            host.step(app, 1. / 120., &[]);
        }
    };
    let mut strip = Vec::new();
    // Not known yet, known without a photo, and known.
    host.step(&mut app, 0.016, &[E::Focus(true), E::PointerMoved(vec2(700., 500.))]);
    app.desk.loading.insert(Route::Profile, app.desk.serial);
    run(&mut host, &mut app, 1.);
    strip.push(shot(&host));
    app.desk.loading.clear();
    app.desk.pages.insert(Route::Profile, Arc::new(Page::Profile(user(&ImageSet::default()))));
    run(&mut host, &mut app, 1.5);
    strip.push(shot(&host));
    app.desk.pages.insert(Route::Profile, known);
    app.desk.pages.insert(route.clone(), Arc::new(Page::User(view)));
    run(&mut host, &mut app, 1.5);
    strip.push(shot(&host));
    strip[2].save(dir.join("me-home.png")).unwrap();
    let at = app.desk.v.me_at.expect("the bubble").center();
    host.step(&mut app, 0.016, &[E::PointerMoved(at)]);
    for wait in [0.08, 0.1, 0.8] {
        run(&mut host, &mut app, wait);
        strip.push(shot(&host));
    }
    host.step(&mut app, 0.016, &[E::PointerDown]);
    run(&mut host, &mut app, 0.1);
    strip.push(shot(&host));
    host.step(&mut app, 0.016, &[E::PointerUp]);
    assert!(app.desk.route == route, "a click opens the profile, not the settings");
    for n in 0..3 {
        run(&mut host, &mut app, 0.07);
        shot(&host).save(dir.join(format!("me-open-{n}.png"))).unwrap();
    }
    run(&mut host, &mut app, 1.5);
    shot(&host).save(dir.join("me-page.png")).unwrap();
    let (x, y) = ((at.x * S) as u32 - 45, (at.y * S) as u32 - 45);
    let mut film = image::RgbaImage::new(90 * 4 * strip.len() as u32, 90 * 4);
    for (i, frame) in strip.iter().enumerate() {
        let part = image::imageops::crop_imm(frame, x, y, 90, 90).to_image();
        let part = image::imageops::resize(&part, 360, 360, image::imageops::FilterType::CatmullRom);
        image::imageops::replace(&mut film, &part, i as i64 * 360, 0);
    }
    film.save(dir.join("me-bubble.png")).unwrap();

    // The photo and the name under the pointer, and the dialog of the name.
    host.step(&mut app, 0.016, &[E::PointerMoved(vec2(828., 200.))]);
    run(&mut host, &mut app, 0.6);
    shot(&host).save(dir.join("me-photo.png")).unwrap();
    host.step(&mut app, 0.016, &[E::PointerMoved(vec2(828., 322.))]);
    run(&mut host, &mut app, 0.6);
    shot(&host).save(dir.join("me-name.png")).unwrap();
    host.step(&mut app, 0.016, &[E::PointerDown]);
    host.step(&mut app, 0.016, &[E::PointerUp]);
    run(&mut host, &mut app, 0.6);
    shot(&host).save(dir.join("me-dialog.png")).unwrap();
    let file = dir.join("me-new.png");
    image::RgbaImage::from_fn(900, 640, |x, y| image::Rgba([(x / 4) as u8, 90, (y / 3) as u8, 255])).save(&file).unwrap();
    app.desk.take_portrait(&mut host.ctx, Some(portrait::import(&file)));
    let Some(menus::Menu::Me(draft)) = &mut app.desk.v.menu else { panic!("the dialog") };
    assert!(matches!(draft.photo, portrait::Photo::New(_)));
    draft.name = "Ilse V.".into();
    run(&mut host, &mut app, 0.6);
    shot(&host).save(dir.join("me-dialog-new.png")).unwrap();
    // Without a network the save fails, and the page goes back.
    host.step(&mut app, 0.016, &[E::PointerMoved(vec2(1340. / 2. + 484. / 2. - 22. - 57., 422. + 162. - 22. - 19.))]);
    host.step(&mut app, 0.016, &[E::PointerDown]);
    host.step(&mut app, 0.016, &[E::PointerUp]);
    let name = |app: &Scripted| match app.desk.pages[&route].as_ref() {
        Page::User(p) => p.display_name.clone(),
        _ => String::new(),
    };
    run(&mut host, &mut app, 0.3);
    assert_eq!(name(&app), "Ilse V.");
    shot(&host).save(dir.join("me-saved.png")).unwrap();
    for _ in 0..100 {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        run(&mut host, &mut app, 0.02);
        if app.desk.pending.is_none() {
            break;
        }
    }
    assert_eq!(name(&app), "Ilse Varga");
    app.desk.loading.clear();
    app.desk.history_back();
    assert!(app.desk.route == Route::home());
}
