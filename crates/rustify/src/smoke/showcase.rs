//! Draws the pictures of the README with made-up songs. The frames are put
//! together by `scripts/showcase.py`.
use super::*;

const W: u32 = 1340;
const H: u32 = 844;
/// They are drawn larger than they are shown, so they stay sharp.
const SHARP: f32 = 1.5;
const BIG: (u32, u32) = (W * 3 / 2, H * 3 / 2);
const FPS: usize = 30;

/// Without the messages about a missing network.
struct Quiet<A>(A);
impl<A: App> App for Quiet<A> {
    fn update(&mut self, ctx: &mut Context, info: &FrameInfo) {
        ctx.hold_toasts();
        self.0.update(ctx, info);
    }
}

struct Film {
    dir: PathBuf,
    size: (u32, u32),
    count: usize,
}
impl Film {
    fn new(name: &str, size: (u32, u32)) -> Self {
        let dir = PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR")).join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self { dir, size, count: 0 }
    }
    fn shot(&mut self, host: &Headless) {
        let image = image::RgbaImage::from_raw(self.size.0, self.size.1, host.pixels()).unwrap();
        image.save(self.dir.join(format!("{:03}.png", self.count))).unwrap();
        self.count += 1;
    }
    /// Runs at 120 frames a second and keeps 30 of them.
    fn run<A: App>(&mut self, host: &mut Headless, app: &mut A, seconds: f32) {
        for _ in 0..(seconds * FPS as f32).round() as usize {
            skip(host, app, 4. / 120.);
            self.shot(host);
        }
    }
}
fn skip<A: App>(host: &mut Headless, app: &mut A, seconds: f32) {
    for _ in 0..(seconds * 120.).round() as usize {
        host.step(app, 1. / 120., &[]);
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "draws the pictures of the README into RUSTIFY_DEMO_DIR"]
async fn showcase() {
    // The opening. It starts and ends in the player, so the film has no seam.
    let (mut host, app, _, playing) = demo_set(BIG.0, BIG.1, SHARP).await;
    let mut open = Quiet(Opening(app, None, true));
    host.step(&mut open, 0.016, &[E::Focus(true), E::PointerMoved(vec2(900., 20.))]);
    skip(&mut host, &mut open, 2.);
    let mut film = Film::new("opening", BIG);
    film.run(&mut host, &mut open, 0.7);
    open.0 .1 = Some(intro::Intro::replay());
    film.run(&mut host, &mut open, 4.3);

    // The cover goes to full screen, then the lyrics.
    let mut app = Quiet(open.0 .0);
    app.0.state = playing(6, 20_000);
    app.0.desk.go(Route::home());
    skip(&mut host, &mut app, 1.5);
    let mut film = Film::new("stage", BIG);
    film.run(&mut host, &mut app, 0.4);
    app.0.desk.v.expanded = true;
    film.run(&mut host, &mut app, 1.7);
    demo_lyrics(&mut app.0);
    app.0.desk.show_mode(1);
    for k in 0..105 {
        app.0.state = playing(6, 20_000 + k * 1000 / FPS as u64);
        film.run(&mut host, &mut app, 1. / FPS as f32);
    }

    // Stills, sharp enough for a large screen.
    let (mut host, app, ..) = demo_set(W * 3 / 2, 1500, 1.5).await;
    let mut app = Quiet(app);
    let mut film = Film::new("stills", (W * 3 / 2, 1500));
    host.step(&mut app, 0.016, &[E::Focus(true), E::PointerMoved(vec2(900., 20.))]);
    app.0.desk.navigate_side(Route::Nacre, 8);
    skip(&mut host, &mut app, 2.5);
    film.shot(&host);
    for _ in 0..3 {
        host.step(&mut app, 0.016, &[E::PointerMoved(vec2(700., 600.)), E::Scroll(vec2(0., -520.))]);
        skip(&mut host, &mut app, 1.5);
        film.shot(&host);
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the themes, one turning into the next, into RUSTIFY_DEMO_DIR"]
async fn showcase_themes() {
    let (mut host, app, _, playing) = demo_set(BIG.0, BIG.1, SHARP).await;
    let mut app = Quiet(app);
    host.step(&mut app, 0.016, &[E::Focus(true), E::PointerMoved(vec2(900., 20.))]);
    app.0.desk.allow_themes(&mut host.ctx, true);
    app.0.desk.use_theme_named(&mut host.ctx, "eclipse");
    demo_art(&mut app.0.desk, &mut host.ctx);
    app.0.state = playing(6, 20_000);
    app.0.desk.go(Route::home());
    skip(&mut host, &mut app, 4.);
    let mut film = Film::new("themes", BIG);
    let mut at = 20_000;
    for theme in ["", "horizon", "rain", "orbit", "ascii", "blade", "ink", "eclipse"] {
        if !theme.is_empty() {
            app.0.desk.use_theme_named(&mut host.ctx, theme);
            demo_art(&mut app.0.desk, &mut host.ctx);
        }
        // The last one only comes back to the first, so that the film has no seam.
        for _ in 0..if theme == "eclipse" { 26 } else { 66 } {
            at += 1000 / FPS as u64;
            app.0.state = playing(6, at);
            film.run(&mut host, &mut app, 1. / FPS as f32);
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "draws every design of the progress bar into RUSTIFY_DEMO_DIR"]
async fn showcase_bars() {
    const TALL: u32 = 2980 * 3 / 2;
    let (mut host, app, ..) = demo_set(BIG.0, TALL, SHARP).await;
    let mut app = Quiet(app);
    host.step(&mut app, 0.016, &[E::Focus(true), E::PointerMoved(vec2(5., 5.))]);
    app.0.desk.go(Route::Bars);
    skip(&mut host, &mut app, 3.);
    Film::new("bars", (BIG.0, TALL)).run(&mut host, &mut app, 4.);
}

/// Shows where the pointer is.
struct Pointed<A>(Quiet<A>, Vec2, f32);
impl<A: App> App for Pointed<A> {
    fn update(&mut self, ctx: &mut Context, info: &FrameInfo) {
        self.0.update(ctx, info);
        let screen = ctx.screen;
        let layer = ctx.layer(Id::new("the pointer"), Order::Tooltip);
        let mut ui = Ui::new(ctx, layer, Id::new("the pointer"), screen);
        let b = Rect::from_center_size(self.1, Vec2::splat(20. - 5. * self.2));
        let mut p = ui.painter();
        p.shadow(b, Corner::Capsule, 10., Color::black(0.5));
        p.fill(b, Corner::Capsule, Color::white(0.55 + 0.3 * self.2));
        p.stroke(b, Corner::Capsule, 1.2, Color::white(0.9));
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "films the bubble, the own profile and its dialog into RUSTIFY_DEMO_DIR"]
async fn showcase_profile() {
    let (mut host, mut app, _, _) = demo_set(BIG.0, BIG.1, SHARP).await;
    let me = "spotify:user:demo";
    let view = demo_me(&app, me);
    app.desk.pages.insert(
        Route::Profile,
        Arc::new(Page::Profile(rustify_core::actions::UserProfile {
            uri: me.into(),
            display_name: view.display_name.clone(),
            avatar: view.image.clone(),
            ..Default::default()
        })),
    );
    app.desk.pages.insert(Route::User(me.into()), Arc::new(Page::User(view)));
    let mut app = Pointed(Quiet(app), vec2(840., 330.), 0.);
    host.step(&mut app, 0.016, &[E::Focus(true), E::PointerMoved(vec2(840., 330.))]);
    skip(&mut host, &mut app, 2.);
    let mut film = Film::new("profile", BIG);
    let go = |host: &mut Headless, app: &mut Pointed<Scripted>, film: &mut Film, to: Vec2, seconds: f32, click: bool| {
        let from = app.1;
        let count = (seconds * FPS as f32) as usize;
        for n in 1..=count {
            app.1 = from + (to - from) * look::smooth(n as f32 / count as f32);
            let at = app.1;
            host.step(app, 0., &[E::PointerMoved(at)]);
            film.run(host, app, 1. / FPS as f32);
        }
        if click {
            film.run(host, app, 0.25);
            app.2 = 1.;
            host.step(app, 0., &[E::PointerDown]);
            film.run(host, app, 0.1);
            app.2 = 0.;
            host.step(app, 0., &[E::PointerUp]);
        }
    };
    film.run(&mut host, &mut app, 0.4);
    let bubble = app.0 .0.desk.v.me_at.expect("the bubble").center();
    go(&mut host, &mut app, &mut film, bubble, 0.8, true);
    film.run(&mut host, &mut app, 1.2);
    go(&mut host, &mut app, &mut film, vec2(424., 211.), 0.8, true);
    film.run(&mut host, &mut app, 1.);
    let Some(menus::Menu::Me(_)) = &app.0 .0.desk.v.menu else { panic!("the dialog") };
    for end in ["Mir", "Mira O", "Mira O."] {
        if let Some(menus::Menu::Me(draft)) = &mut app.0 .0.desk.v.menu {
            draft.name = end.into();
        }
        film.run(&mut host, &mut app, 0.25);
    }
    film.run(&mut host, &mut app, 0.9);
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "draws the shell opening on its page, 60 frames a second, into RUSTIFY_DEMO_DIR"]
async fn showcase_shell() {
    let (mut host, app, ..) = demo_set(W * 2, H * 2, 2.).await;
    let mut app = Quiet(app);
    host.step(&mut app, 0.016, &[E::Focus(true), E::PointerMoved(vec2(1200., 420.))]);
    skip(&mut host, &mut app, 1.5);
    app.0.desk.navigate_side(Route::Nacre, 8);
    let film = Film::new("shell", (W * 2, H * 2));
    for n in 0..330u32 {
        // It opens, then the pointer goes along the ribs and back out.
        let t = n as f32 / 60.;
        if t > 2.6 {
            let c = app.0.desk.v.emblem.middle;
            let k = ((t - 2.6) / 2.2).min(1.);
            let at = c + vec2(-88. + 176. * k, -28. - 26. * (k * std::f32::consts::PI).sin());
            host.step(&mut app, 0., &[E::PointerMoved(at)]);
        }
        skip(&mut host, &mut app, 2. / 120.);
        let all = image::RgbaImage::from_raw(W * 2, H * 2, host.pixels()).unwrap();
        let card = image::imageops::crop_imm(&all, 556, 240, 1200, 380).to_image();
        card.save(film.dir.join(format!("{n:03}.png"))).unwrap();
    }
}
