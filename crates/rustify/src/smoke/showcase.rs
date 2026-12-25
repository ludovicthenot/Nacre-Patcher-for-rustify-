//! Draws the pictures of the README with made-up songs. The frames are put
//! together by `scripts/showcase.py`.
use super::*;

const W: u32 = 1340;
const H: u32 = 844;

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
    /// Runs at 120 frames a second and keeps 24 of them.
    fn run<A: App>(&mut self, host: &mut Headless, app: &mut A, seconds: f32) {
        for _ in 0..(seconds * 24.).round() as usize {
            skip(host, app, 5. / 120.);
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
    // The opening, into the player.
    let (mut host, app, _, playing) = demo_set(W, H, 1.).await;
    let mut open = Quiet(Opening(app, Some(Default::default()), false));
    let mut film = Film::new("opening", (W, H));
    host.step(&mut open, 0.016, &[E::Focus(true), E::PointerMoved(vec2(900., 20.))]);
    for step in 0..34 {
        open.0 .2 = step > 30;
        film.run(&mut host, &mut open, 1. / 24.);
    }
    film.run(&mut host, &mut open, 2.6);

    // The cover goes to full screen, then the lyrics.
    let mut app = Quiet(open.0 .0);
    app.0.state = playing(6, 20_000);
    app.0.desk.go(Route::home());
    skip(&mut host, &mut app, 1.5);
    let mut film = Film::new("stage", (W, H));
    film.run(&mut host, &mut app, 0.4);
    app.0.desk.v.expanded = true;
    film.run(&mut host, &mut app, 1.7);
    demo_lyrics(&mut app.0);
    app.0.desk.show_mode(1);
    for k in 0..84 {
        app.0.state = playing(6, 20_000 + k * 1000 / 24);
        film.run(&mut host, &mut app, 1. / 24.);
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
#[ignore = "draws every design of the progress bar into RUSTIFY_DEMO_DIR"]
async fn showcase_bars() {
    const TALL: u32 = 2480;
    let (mut host, app, ..) = demo_set(W, TALL, 1.).await;
    let mut app = Quiet(app);
    host.step(&mut app, 0.016, &[E::Focus(true), E::PointerMoved(vec2(5., 5.))]);
    app.0.desk.go(Route::Bars);
    skip(&mut host, &mut app, 3.);
    Film::new("bars", (W, TALL)).run(&mut host, &mut app, 4.);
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
