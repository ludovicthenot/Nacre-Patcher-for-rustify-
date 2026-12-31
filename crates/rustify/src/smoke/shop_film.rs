//! Films the pages where Rustify and the dock get their look, and what a hidden window brings back.
use super::*;

struct Set {
    host: Headless,
    app: Scripted,
    dir: PathBuf,
    name: String,
}
impl Set {
    async fn new(size: (u32, u32), ppp: f32, name: &str) -> Self {
        let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
        let (mut host, app, ..) = demo_set(size.0, size.1, ppp).await;
        i18n::set(i18n::Language::from_locale(&std::env::var("RUSTIFY_SHOTS_LANG").unwrap_or_default()));
        host.ctx.set_accessibility(true);
        let mut set = Self { host, app, dir, name: format!("{name}-{}", size.0) };
        set.run(1., &[E::Focus(true)]);
        set
    }
    fn run(&mut self, seconds: f32, first: &[E]) {
        for n in 0..(seconds * 120.).round().max(1.) as usize {
            self.host.step(&mut self.app, 1. / 120., if n == 0 { first } else { &[] });
        }
    }
    fn picture(&self) -> image::RgbaImage {
        let px = self.host.pixels();
        let (w, h) = (self.host.ctx.screen.width() * self.host.ctx.pixels_per_point, self.host.ctx.screen.height() * self.host.ctx.pixels_per_point);
        image::RgbaImage::from_raw(w.round() as u32, h.round() as u32, px).unwrap()
    }
    fn save(&self, name: &str) {
        self.picture().save(self.dir.join(format!("{}-{name}.png", self.name))).unwrap()
    }
    fn find(&self, label: &str) -> Option<Vec2> {
        let on = self.host.ctx.screen;
        self.host.ctx.access_nodes().iter().rev().find(|n| n.label == label && on.contains(n.rect.center())).map(|n| n.rect.center())
    }
    /// Scrolls until this is seen above the player.
    fn reveal(&mut self, label: &str) {
        let on = self.host.ctx.screen;
        self.run(0.6, &[E::PointerMoved(on.center() + vec2(60., 60.)), E::Scroll(vec2(0., 9000.))]);
        for _ in 0..40 {
            let node = self.host.ctx.access_nodes().iter().rev().find(|n| n.label == label).map(|n| n.rect.center().y);
            if node.is_some_and(|y| y < on.bottom() - 150.) {
                break;
            }
            self.run(0.3, &[E::PointerMoved(on.center() + vec2(60., 60.)), E::Scroll(vec2(0., -70.))]);
        }
    }
    fn click(&mut self, label: &str) {
        let at = self.find(label).unwrap_or_else(|| panic!("nothing is called {label:?}"));
        self.run(0.05, &[E::PointerMoved(at)]);
        self.run(0.05, &[E::PointerDown]);
        self.run(0.05, &[E::PointerUp]);
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the choice of a font for the dock into RUSTIFY_DEMO_DIR"]
async fn fonts_film() {
    let mut s = Set::new((2000, 1260), 1.5, "80-fonts").await;
    s.app.desk.go(Route::Studio);
    s.run(1., &[]);
    std::thread::sleep(Duration::from_millis(900));
    s.click("Text");
    s.run(1., &[E::PointerMoved(vec2(700., 640.))]);
    s.run(1., &[E::Scroll(vec2(0., -3000.))]);
    s.save("a-few");
    let all = s.host.ctx.access_nodes().iter().find(|n| n.label.starts_with("All ")).unwrap().label.clone();
    s.click(&all);
    s.run(1., &[E::PointerMoved(vec2(700., 640.))]);
    s.save("b-all");
    s.run(1., &[E::Scroll(vec2(0., -900.))]);
    s.save("c-below");
    let names: Vec<_> = s.host.ctx.access_nodes().iter().filter(|n| n.role == rust_glass::accessibility::Role::RadioButton).map(|n| (n.label.clone(), n.rect)).collect();
    println!("{} on the page: {names:?}", names.len());
    let pick = names.iter().find(|n| n.1.center().y > 560. && n.1.center().y < 700.).unwrap().0.clone();
    s.click(&pick);
    s.save("d-pressed");
    s.run(1., &[]);
    s.save(&format!("e-{pick}"));
    assert_eq!(s.app.desk.extra.dock.font, pick);
    let at = |s: &Set, name: &str| s.host.ctx.access_nodes().iter().find(|n| n.label == name && n.role == rust_glass::accessibility::Role::RadioButton).map(|n| n.rect);
    let before = names.iter().find(|n| n.0 == pick).unwrap().1;
    assert!((at(&s, &pick).unwrap().top() - before.top()).abs() < 1., "it stays where it was pressed");
}

/// Every page looks the same before the window was hidden and after it came back.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "hides and shows the window on several pages, with pictures into RUSTIFY_DEMO_DIR"]
async fn a_hidden_window_brings_everything_back() {
    let mut s = Set::new((1500, 960), 1., "81-back").await;
    s.app.desk.extra.reduce = true;
    let folder = user_data::data_dir();
    assert!(folder.to_string_lossy().contains("lab") || folder.starts_with(std::env::temp_dir()), "{folder:?} is not a throw-away profile");
    image::RgbaImage::from_fn(64, 64, |x, y| image::Rgba([255, (x * 4) as u8, (y * 4) as u8, 255])).save(folder.join("nacre-cursor.png")).unwrap();
    s.app.desk.extra.bar.cursor = meter::PICTURE;
    let mut wrong = Vec::new();
    let worlds = [("", Route::Themes), ("", Route::Nacre), ("", Route::Studio), ("horizon", Route::Home(String::new())), ("rain", Route::Home(String::new())), ("eclipse", Route::Home(String::new())), ("ascii", Route::Home(String::new()))];
    for (theme, route) in worlds {
        let name = format!("{route:?}-{theme}").to_lowercase().replace(['(', ')', '"'], "");
        s.app.desk.use_theme_named(&mut s.host.ctx, theme);
        demo_art(&mut s.app.desk, &mut s.host.ctx);
        s.app.desk.go(route);
        for _ in 0..12 {
            s.run(0.25, &[]);
            std::thread::sleep(Duration::from_millis(80))
        }
        let before = s.picture();
        s.save(&format!("{name}-a"));
        s.host.sleep(&mut s.app);
        for _ in 0..12 {
            s.run(0.25, &[]);
            std::thread::sleep(Duration::from_millis(80))
        }
        let after = s.picture();
        s.save(&format!("{name}-b"));
        let far = before.pixels().zip(after.pixels()).filter(|(a, b)| (0..3).any(|k| a[k].abs_diff(b[k]) > 28)).count();
        println!("{name}: {far} pixels are different");
        if far > 300 {
            wrong.push(name)
        }
    }
    // A picture that is chosen after that is the one on the bar.
    let file = folder.join("another.png");
    image::RgbaImage::from_fn(64, 64, |x, y| if (x as i32 - 32).pow(2) + (y as i32 - 32).pow(2) < 900 { image::Rgba([0, 255, 0, 255]) } else { image::Rgba([0; 4]) }).save(&file).unwrap();
    let green = |s: &Set| s.picture().pixels().filter(|p| p[1] > 230 && p[0] < 60 && p[2] < 60).count();
    let old = green(&s);
    let import = cursor::import(&file).expect("a picture");
    s.app.desk.take_import(&mut s.host.ctx, import);
    s.run(1., &[]);
    s.save("new-cursor");
    println!("green before {old}, after {}", green(&s));
    assert!(green(&s) > old + 60, "the new picture is not on the bar");
    assert!(wrong.is_empty(), "{wrong:?} did not come back")
}

/// The themes of the dock: one is saved, renamed, tried on, worn, changed, removed and brought back.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the page of the dock into RUSTIFY_DEMO_DIR"]
async fn dock_film() {
    for (size, ppp, tag) in [((2100, 1320), 1.5, "wide"), ((760, 900), 1., "narrow")] {
        let mut s = Set::new(size, ppp, &format!("83-{tag}")).await;
        let away = vec2(s.host.ctx.screen.right() - 6., 60.);
        s.app.desk.extra.dock.on = true;
        s.app.desk.extra.dock_looks = [
            ("Honey", dock::Options { material: dock::PLAIN, color: Some(0xffc23d), cover: dock::ROUND, font: "Georgia".into(), round: 0.2, ..Default::default() }),
            ("Night train", dock::Options { material: dock::PLAIN, color: Some(0x15151a), accent: Some(0xff6b9a), outline: 1.5, line: Some(0xff6b9a), font: "Bahnschrift".into(), flow: 0., ..Default::default() }),
            ("Clear water", dock::Options { clear: 1., color: Some(0x4aa8ff), cover: dock::SQUARE, font: "Segoe Print".into(), round: 1., ..Default::default() }),
        ]
        .into_iter()
        .enumerate()
        .map(|(n, (name, options))| dock::looks::Look { id: n as u32 + 1, name: name.into(), options })
        .collect();
        s.app.desk.go(Route::Studio);
        s.run(0.3, &[E::PointerMoved(away)]);
        s.save("a-coming");
        s.run(1.6, &[]);
        s.save("b-themes");
        let at = s.find(&tf("Use “{name}”", &[("name", "Honey")])).unwrap();
        s.run(0.9, &[E::PointerMoved(at)]);
        s.save("c-tried");
        assert_eq!(s.app.desk.extra.dock.font, "", "it is only tried on");
        s.run(0.9, &[E::PointerDown, E::PointerUp]);
        s.run(0.5, &[E::PointerMoved(away)]);
        s.save("d-worn");
        assert_eq!((s.app.desk.extra.dock.font.as_str(), s.app.desk.extra.dock.on, s.app.desk.extra.dock_look), ("Georgia", true, 1));
        s.app.desk.extra.dock.accent = Some(0x4aa8ff);
        s.run(1., &[]);
        s.save("e-changed");
        s.click(tr("Save as a new theme"));
        s.run(0.9, &[]);
        s.save("f-saved");
        assert_eq!(s.app.desk.extra.dock_looks.len(), 4);
        s.run(0.4, &[E::Text("Blue honey".into())]);
        s.run(0.6, &[E::Key(Key::Enter)]);
        s.run(0.6, &[E::PointerMoved(away)]);
        s.save("g-named");
        assert_eq!(s.app.desk.extra.dock_looks[3].name, "Blue honey");
        s.reveal(&tf("Remove “{name}”", &[("name", "Honey")]));
        s.click(&tf("Remove “{name}”", &[("name", "Honey")]));
        s.run(0.8, &[E::PointerMoved(away)]);
        s.save("h-removed");
        assert_eq!(s.app.desk.extra.dock_looks.len(), 3);
        s.click(tr("Undo"));
        s.run(0.8, &[E::PointerMoved(away)]);
        assert_eq!(s.app.desk.extra.dock_looks[0].name, "Honey");
        for (n, part) in ["Background", "Text", "Content", "Shape", "Behavior"].into_iter().enumerate() {
            s.click(tr(part));
            s.run(0.06, &[E::PointerMoved(away)]);
            s.save(&format!("p{n}-coming"));
            s.run(1., &[]);
            s.save(&format!("p{n}-top"));
            s.run(1., &[E::PointerMoved(s.host.ctx.screen.center() + vec2(100., 60.)), E::Scroll(vec2(0., -700.))]);
            s.save(&format!("p{n}-below"));
        }
    }
}

/// The three parts of the page of the themes, in several looks and sizes.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the page of the themes into RUSTIFY_DEMO_DIR"]
async fn themes_film() {
    for (size, ppp, tag) in [((2100, 1320), 1.5, "wide"), ((760, 900), 1., "narrow")] {
        let mut s = Set::new(size, ppp, &format!("82-{tag}")).await;
        let middle = vec2(s.host.ctx.screen.center().x, s.host.ctx.screen.center().y);
        for look in ["liquid-glass", "eclipse", "spotify", "apple-music"] {
            s.app.desk.themes = Default::default();
            s.app.desk.allow_themes(&mut s.host.ctx, true);
            s.app.desk.use_theme_named(&mut s.host.ctx, look);
            demo_art(&mut s.app.desk, &mut s.host.ctx);
            s.app.desk.go(Route::Themes);
            for (n, tab) in [themes::Tab::Shop, themes::Tab::Mine, themes::Tab::Whole].into_iter().enumerate() {
                (s.app.desk.themes.tab, s.app.desk.themes.from_top) = (tab, true);
                s.run(0.12, &[E::PointerMoved(middle)]);
                s.save(&format!("{look}-{n}-coming"));
                s.run(1.4, &[]);
                std::thread::sleep(Duration::from_millis(250));
                s.run(0.6, &[]);
                s.save(&format!("{look}-{n}-top"));
                s.run(0.9, &[E::Scroll(vec2(0., -620.))]);
                s.save(&format!("{look}-{n}-below"));
                s.run(0.9, &[E::Scroll(vec2(0., -3000.))]);
                s.save(&format!("{look}-{n}-end"));
            }
        }
    }
}

/// The news about a new version at the top of the window, in several looks.
#[cfg(windows)]
#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the news about a new version into RUSTIFY_DEMO_DIR"]
async fn news_film() {
    for (size, ppp, tag) in [((2100, 1320), 1.5, "wide"), ((760, 900), 1., "narrow")] {
        let mut s = Set::new(size, ppp, &format!("84-{tag}")).await;
        for look in ["liquid-glass", "eclipse", "horizon", "spotify", "apple-music"] {
            s.app.desk.use_theme_named(&mut s.host.ctx, look);
            s.app.desk.extra.renew_closed.clear();
            s.app.desk.fresh = renew::Renew::pretend(0);
            s.app.desk.go(Route::home());
            s.run(2., &[]);
            s.app.desk.fresh = renew::Renew::pretend(1);
            for n in 0..6 {
                s.run(0.1, &[]);
                if look == "liquid-glass" {
                    s.save(&format!("{look}-0{n}"))
                }
            }
            s.run(1.2, &[]);
            s.save(&format!("{look}-there"));
            s.click(tr("Not Now"));
            s.run(1., &[]);
            s.save(&format!("{look}-closed"));
            assert_eq!(s.app.desk.extra.renew_closed, "9.9.0");
            // The same version stays away after the next start, a newer one does not.
            s.app.desk.fresh = renew::Renew::pretend(1);
            s.run(1., &[]);
            assert!(!s.host.ctx.access_nodes().iter().any(|n| n.label == tr("Not Now")), "{look}");
        }
    }
}

/// The card after an update: with a happy new year and without, in several looks and sizes.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the card after an update into RUSTIFY_DEMO_DIR"]
async fn letter_film() {
    for (size, ppp, tag) in [((2100, 1320), 1.5, "wide"), ((760, 540), 1., "narrow")] {
        let mut s = Set::new(size, ppp, &format!("85-{tag}")).await;
        for look in ["liquid-glass", "averse", "spotify", "apple-music"] {
            s.app.desk.allow_themes(&mut s.host.ctx, true);
            s.app.desk.use_theme_named(&mut s.host.ctx, look);
            demo_art(&mut s.app.desk, &mut s.host.ctx);
            s.app.desk.go(Route::home());
            s.run(2., &[]);
            // As it is after an update.
            s.app.desk.v.welcome = Some(nacre::Welcome { launcher: None, again: true });
            s.run(0.9, &[]);
            assert!(s.app.desk.v.tour.is_none());
            for n in 0..200 {
                if s.app.desk.v.tour.is_some() {
                    break;
                }
                assert!(n < 199, "it opens by itself");
                s.run(0.02, &[]);
            }
            s.app.desk.v.tour.as_mut().unwrap().year = Some(2027);
            for n in 0..24 {
                s.run(0.2, &[]);
                if look == "liquid-glass" || n == 9 {
                    s.save(&format!("{look}-{n:02}"));
                }
            }
            s.run(1.5, &[]);
            s.save(&format!("{look}-rest"));
            // It rests then, and a press on the shell sends the pearls up again.
            s.click(tr("Play the shell again"));
            s.run(1.2, &[]);
            s.save(&format!("{look}-again"));
            s.click(tr("Happy listening!"));
            s.run(0.12, &[]);
            s.save(&format!("{look}-leaving"));
            s.run(0.6, &[]);
            assert!(s.app.desk.v.tour.is_none(), "one press and it is gone");
            // At another time of the year it only brings the news.
            s.app.desk.start_tour(None, true);
            s.app.desk.v.tour.as_mut().unwrap().year = None;
            s.run(2.5, &[]);
            s.save(&format!("{look}-usual"));
            s.run(0.6, &[E::Key(Key::Escape)]);
            assert!(s.app.desk.v.tour.is_none());
        }
        s.app.desk.extra.reduce = true;
        s.app.desk.start_tour(None, true);
        s.app.desk.v.tour.as_mut().unwrap().year = Some(2027);
        s.run(0.1, &[]);
        s.save("still");
        s.run(0.6, &[E::Key(Key::Enter)]);
        assert!(s.app.desk.v.tour.is_none());
    }
}

/// The same card with the song it begins: silence, the song on its way, music, and a pause.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the card with the most played song into RUSTIFY_DEMO_DIR"]
async fn letter_song_film() {
    for (size, ppp, tag) in [((2100, 1320), 1.5, "wide"), ((760, 540), 1., "narrow")] {
        let mut s = Set::new(size, ppp, &format!("86-{tag}")).await;
        demo_art(&mut s.app.desk, &mut s.host.ctx);
        let song = s.app.state.now_playing.clone().unwrap();
        let tops = account::Tops { songs: vec![song.clone()], artists: Vec::new() };
        s.app.desk.v.stats.account.tops.insert(account::Reach::Year, Some(Arc::new(tops)));
        s.app.desk.extra.no_connect = true;
        let set = |s: &mut Set, paused: bool, at: u64| {
            let mut state = (*s.app.state).clone();
            (state.paused, state.position_ms) = (paused, at);
            s.app.state = Arc::new(state);
        };
        set(&mut s, true, 0);
        s.app.desk.go(Route::home());
        s.run(2., &[]);
        assert!(!s.app.desk.audio.is_playing());
        s.app.desk.start_tour(None, true);
        s.app.desk.v.tour.as_mut().unwrap().year = Some(2027);
        s.run(0.4, &[]);
        s.save("0-coming");
        s.run(0.8, &[]);
        s.save("1-waits");
        // The first pearl goes up with the music.
        set(&mut s, false, 400);
        for n in 0..14 {
            s.run(0.25, &[]);
            s.save(&format!("2-{n:02}"));
        }
        s.run(3., &[]);
        s.save("3-music");
        s.click(tr("Happy listening!"));
        s.run(0.8, &[]);
        assert!(s.app.desk.v.tour.is_none());
        s.save("4-after");
    }
}
