#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod artist_modal;
#[cfg(windows)]
mod autostart;
mod calm;
mod chrome;
mod connect;
mod credits;
mod css;
mod cursor;
mod cutout;
mod dj;
mod dock;
mod emblem;
mod equalizer;
mod flight;
mod gallery;
mod i18n;
mod instance;
mod intro;
mod media;
mod model;
mod stage;
mod tour;
mod touch;
mod verse;
use rust_glass::winit::window::{Fullscreen, Window};
#[cfg(any(not(windows), test))]
mod canvas_codec;
mod changes;
mod library;
mod look;
mod me;
mod menus;
mod meter;
mod nacre;
mod native;
mod pages;
mod playback;
mod portrait;
mod scene;
#[cfg(windows)]
mod renew;
mod search;
mod session;
#[cfg(windows)]
mod setup;
mod shell;
#[cfg(test)]
mod smoke;
#[cfg(windows)]
mod taskbar;
mod traces;
mod tray;
mod ui_kit;
mod updater;
mod worker;

use i18n::{format_count, format_duration_long, label, subtitle, tf, tr};
use model::*;
use rust_glass::{input::Key, prelude::*};
use rustify_core::{
    actions, canvas,
    catalog::*,
    discord, local_files, login, lyrics, lyrics_more,
    podcast::{self, ShowPage},
    user_data::{self, Preferences},
    ApiClient, AudioCache, AuthSession, Pathfinder, SpClient, SpotifyError,
};
use rustify_player::{Player, PlayerCommand, PlayerState, RepeatMode, EQ_BANDS, EQ_MAX_DB};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};
use ui_kit::*;
use worker::{Event, Jobs};

enum Auth {
    Checking,
    Start(&'static str),
    Waiting {
        code: String,
        url: String,
        base: String,
        end: Instant,
    },
    Ready(AuthSession),
    Approved(login::StoredSession),
}
struct Rustify {
    window: Option<Arc<Window>>,
    auth: Auth,
    rx: mpsc::Receiver<Auth>,
    task: Option<tokio::task::JoinHandle<()>>,
    desk: Option<Desk>,
    glow: Option<ImageId>,
    login_since: Option<f64>,
    intro: Option<intro::Intro>,
    css: css::CssWatcher,
    /// The dock asked for the window.
    show: bool,
    calm: calm::Calm,
    /// Started together with the computer: it gets ready in the tray.
    quiet: Option<Instant>,
}
fn signed_out() -> PathBuf {
    user_data::data_dir().join("signed-out")
}
impl Rustify {
    fn sync_tray_visibility(&self) {
        if let Some(w) = &self.window {
            let shown = w.is_visible() != Some(false) && w.is_minimized() != Some(true);
            tray::set_visible(shown);
        }
    }
    /// Whether it still gets ready without a window: it signs in and brings
    /// the last song back, which only happens while it draws.
    fn waking(&self) -> bool {
        let hidden = || self.window.as_ref().is_some_and(|w| w.is_visible() == Some(false));
        let ready = || self.desk.as_ref().is_some_and(|d| d.local.now_playing.is_some());
        self.quiet.is_some_and(|t| t.elapsed().as_secs() < 30) && hidden() && !ready()
    }
    fn pump_tray(&mut self, ctx: &mut Context) {
        let mut show = std::mem::take(&mut self.show);
        let mut hide = false;
        let mut quit = false;
        while let Some(command) = tray::next() {
            match command {
                tray::Command::Show => show = true,
                tray::Command::Hide => hide = true,
                tray::Command::Quit => quit = true,
                tray::Command::Toggle => {
                    if let Some(d) = self.desk.as_mut() {
                        d.toggle()
                    }
                }
                tray::Command::Like => {
                    if let Some(d) = self.desk.as_mut() {
                        if let Some(t) = d.audio.now_playing.clone() {
                            d.like(ctx, &t)
                        }
                    }
                }
                tray::Command::Next => {
                    if let Some(d) = self.desk.as_mut() {
                        d.skip(1)
                    }
                }
                tray::Command::Previous => {
                    if let Some(d) = self.desk.as_mut() {
                        d.skip(-1)
                    }
                }
            }
        }
        if quit {
            self.shutdown();
            std::process::exit(0);
        }
        if show {
            if let Some(w) = &self.window {
                w.set_visible(true);
                w.set_minimized(false);
                w.focus_window();
                w.request_redraw();
            }
            tray::set_visible(true);
            if let Some(d) = self.desk.as_mut() {
                d.v.transition = Transition::Reveal;
                d.v.transition_at = -1.;
                d.v.entered = -1.;
                d.v.prev_route = None;
                d.v.prev_page = None;
                d.v.loading_done = None;
                d.v.loading_since = None;
            } else {
                self.login_since = None;
            }
        } else if hide {
            if let Some(w) = &self.window {
                if !tray::can_hide() {
                    w.set_minimized(true);
                    return;
                }
                w.set_visible(false);
            }
            tray::set_visible(false);
        }
    }
    fn shutdown(&mut self) {
        if let Some(d) = self.desk.as_mut() {
            d.save();
            d.dock = None;
            d.connect.close();
            d.player.stop();
            if let Some(r) = &d.presence {
                r.clear()
            }
        }
        tray::shutdown();
    }
    fn connect(&mut self, device: bool) {
        if let Some(t) = self.task.take() {
            t.abort()
        }
        let (tx, rx) = mpsc::channel();
        self.rx = rx;
        self.auth = Auth::Checking;
        self.task = Some(tokio::spawn(async move {
            let event = if !device {
                match AuthSession::from_default().await {
                    Ok(s) => Auth::Ready(s),
                    Err(_) => Auth::Start(tr("Connect your Spotify account to get started.")),
                }
            } else {
                Self::pair(&tx).await
            };
            let _ = tx.send(event);
        }));
    }
    async fn pair(tx: &mpsc::Sender<Auth>) -> Auth {
        let Ok(d) = login::start_device_login(login::DEFAULT_SCOPES).await else {
            return Auth::Start(tr("Couldn’t request a code. Try again."));
        };
        let end = Instant::now() + Duration::from_secs(d.expires_in.min(3600));
        let _ = tx.send(Auth::Waiting {
            code: d.user_code,
            url: if d.verification_uri_complete.is_empty() {
                d.verification_uri.clone()
            } else {
                d.verification_uri_complete
            },
            base: d.verification_uri,
            end,
        });
        loop {
            tokio::time::sleep(Duration::from_secs(d.interval.clamp(1, 60))).await;
            if Instant::now() >= end {
                break;
            }
            match login::poll_device_token(&d.device_code).await {
                Ok(login::DevicePoll::Pending) => (),
                Ok(login::DevicePoll::Denied) => {
                    return Auth::Start(tr("Request declined. You can try again."))
                }
                Ok(login::DevicePoll::Expired) => break,
                Ok(login::DevicePoll::Approved(mut session)) => {
                    session.username = login::fetch_current_username(&session.access_token).await;
                    return Auth::Approved(session);
                }
                Err(_) => {
                    return Auth::Start(tr("Couldn’t verify this code. Check your connection."))
                }
            }
        }
        Auth::Start(tr("Your code expired. Request a new one."))
    }
    fn login_screen(&mut self, ctx: &mut Context) {
        use updater::{update_primary, update_secondary};
        let t = if ctx.theme.reduce_motion {
            1.
        } else {
            stage::phase(ctx.time, *self.login_since.get_or_insert(ctx.time), 0.36)
        };
        if t < 1. {
            ctx.request_repaint();
        }
        welcome_panel("sign", ctx.screen, t, 0.).show(ctx, |ui| {
            let a = ui.available();
            let w = a.width();
            let primary = sub(a, 142., 306., w - 142., 58.);
            let secondary = sub(a, 0., 306., 130., 58.);
            match &self.auth {
                Auth::Waiting {
                    code,
                    url,
                    base,
                    end,
                } => {
                    welcome_header(
                        ui,
                        tr("Connect Spotify"),
                        tr("Enter this code on the Spotify pairing page."),
                        t,
                        false,
                    );
                    let code_box = sub(a, 80., 147., w - 160., 68.);
                    surface(ui, code_box, 21., 0.25);
                    center(ui, code_box.shrink(8.), code, 36., Weight::Bold, accent_color());
                    center(
                        ui,
                        sub(a, 0., 222., w, 26.),
                        base,
                        14.,
                        Weight::Medium,
                        WHITE,
                    );
                    if update_primary(ui, primary, tr("Open in browser"), false, 0., false)
                        && url.starts_with("https://")
                    {
                        ui.ctx
                            .host_commands
                            .push(rust_glass::context::HostCommand::OpenUrl(url.clone()))
                    }
                    let secs = end.saturating_duration_since(Instant::now()).as_secs();
                    center(
                        ui,
                        sub(a, 0., 249., w, 28.),
                        &tf(
                            "Waiting for approval  ·  {time}",
                            &[("time", &format!("{}:{:02}", secs / 60, secs % 60))],
                        ),
                        14.,
                        Weight::Medium,
                        MUTED,
                    );
                    ui.ctx.request_repaint_after(Duration::from_millis(250));
                    if update_secondary(ui, secondary, tr("Cancel"))
                        || ui.ctx.input.take_key(Key::Escape)
                    {
                        if let Some(task) = self.task.take() {
                            task.abort()
                        }
                        self.rx = mpsc::channel().1;
                        self.auth = Auth::Start(tr("Sign in when you’re ready."));
                    }
                }
                Auth::Start(msg) => {
                    welcome_header(ui, tr("Welcome to Rustify"), msg, t, false);
                    let retry = !signed_out().exists();
                    center(
                        ui,
                        sub(a, 0., 178., w, 32.),
                        tr("Sign in through your browser"),
                        18.,
                        Weight::Semibold,
                        WHITE,
                    );
                    center(
                        ui,
                        sub(a, 0., 213., w, 28.),
                        tr("Use a one-time code to link this device to Spotify."),
                        14.,
                        Weight::Regular,
                        MUTED,
                    );
                    let slot = if retry {
                        primary
                    } else {
                        sub(a, 0., 306., w, 58.)
                    };
                    if update_primary(ui, slot, tr("Sign in with Spotify"), false, 0., false) {
                        self.connect(true)
                    } else if retry && update_secondary(ui, secondary, tr("Retry")) {
                        self.connect(false)
                    }
                }
                _ => {
                    welcome_header(ui, tr("Rustify"), tr("Connecting to Spotify…"), t, true);
                    ui.in_rect("busy", sub(a, w * 0.5 - 14., 210., 28., 28.), |ui| {
                        ui.spinner();
                    });
                    ui.ctx.request_repaint_after(Duration::from_millis(100));
                }
            }
        });
    }
}
impl App for Rustify {
    fn decorations(&self) -> bool {
        // Windows uses the custom title strip; other desktops
        // get their native window decorations for moving/closing the window.
        !cfg!(windows)
    }
    fn resting(&self) -> bool {
        self.calm.look(self.window.as_deref());
        let Some(d) = &self.desk else { return false };
        self.calm.step_back(self.calm.game() && !d.extra.no_game_mode);
        self.intro.is_none() && self.calm.view() == calm::View::Covered
    }
    fn minimized_interval(&self) -> Option<Duration> {
        if self.waking() {
            return None;
        }
        // After a click in the dock the answer should show there soon.
        let quick = self.desk.as_ref().is_some_and(|d| d.dock.as_ref().is_some_and(|d| d.busy()));
        Some(Duration::from_millis(if quick { 60 } else { 400 }))
    }
    fn minimized_update(&mut self, ctx: &mut Context) {
        self.sync_tray_visibility();
        if let Some(d) = &mut self.desk {
            d.hidden_events(ctx);
            d.fade_traces(ctx, false);
            self.show |= d.pump_dock(ctx);
            d.v.on_battery = self.calm.on_battery();
        }
        self.pump_tray(ctx);
        if let Some(d) = &mut self.desk {
            let a = d.player.snapshot();
            if let Some(media) = &mut d.media {
                d.v.media_error = media.sync(&a).is_err();
            }
            if d.v.connect_remote.is_empty() {
                d.audio = a;
            }
            d.sleep_poll(None);
            d.sync_discord();
            d.sync_tray();
            d.sync_dock(ctx);
        }
    }
    fn unseen(&mut self, ctx: &mut Context) {
        if let Some(d) = &mut self.desk {
            d.art.unseen(ctx);
        }
    }
    fn frame_limit(&self) -> Option<Duration> {
        self.desk.as_ref().and_then(|d| {
            let beside = self.calm.view() != calm::View::Front;
            let saves = d.extra.eco || !d.extra.no_battery_saver && self.calm.on_battery();
            calm::slowest([
                d.extra.fps_limit.interval(),
                (saves || beside).then_some(calm::EASY),
                (beside && self.calm.game() && !d.extra.no_game_mode || self.waking()).then_some(calm::SLOW),
            ])
        })
    }
    fn host_window(&mut self, w: Arc<Window>) {
        chrome::native_frame(&w, true);
        tray::init(w.clone());
        tray::set_visible(true);
        self.css.set_window(w.clone());
        #[cfg(windows)]
        if let Some(h) = calm::handle(&w) {
            taskbar::init(h);
        }
        self.window = Some(w)
    }

    fn setup(&mut self, ctx: &mut Context) {
        ctx.theme.dark = true;
        // Light grey by default, which flashes wherever nothing is drawn yet.
        ctx.clear_color = look::BASE_BOTTOM;
        ctx.theme.accent = ACCENT;
        ctx.theme.focus_ring = false;
        ctx.theme.body_size = 15.;
        ctx.theme.glass_tint = 0.22;
        ctx.theme.lens.liquidity = 0.72;
        ctx.theme.thick.blur = 32.;
        ctx.theme.regular.blur = 24.;
        ctx.quality = Quality::Reduced;
        #[cfg(windows)]
        taskbar::wake_with(ctx.waker());
        self.css.poll();
        css::apply_to_context(ctx, ACCENT);
        self.glow = Some(glow(ctx));
        if !signed_out().exists() {
            self.connect(false)
        }
    }
    fn update(&mut self, ctx: &mut Context, _info: &FrameInfo) {
        ctx.request_repaint_after(Duration::from_millis(400));
        self.sync_tray_visibility();
        if let Some(d) = &mut self.desk {
            self.show |= d.pump_dock(ctx);
            d.v.on_battery = self.calm.on_battery();
        }
        self.pump_tray(ctx);
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Auth::Ready(s) => {
                    self.desk = Some(Desk::new(s));
                    self.login_since = None;
                    self.auth = Auth::Checking;
                }
                Auth::Approved(s) => {
                    if login::save_stored_session(&s).is_ok() {
                        let _ = std::fs::remove_file(signed_out());
                        self.connect(false);
                    } else {
                        self.auth =
                            Auth::Start(tr("Can’t save the session. Check disk permissions."))
                    }
                }
                e => self.auth = e,
            }
        }
        self.css
            .set_enabled(self.desk.as_ref().is_some_and(|d| d.extra.custom_css));
        self.css.poll();
        if let Some(d) = self.desk.as_mut() {
            d.tick(ctx);
            look::melt(ctx, d.accent_goal());
            css::apply_to_context(ctx, look::accent());
            d.shell(ctx, self.glow.unwrap());
            d.windows(self.window.as_deref());
            if d.v.logout {
                if std::fs::write(signed_out(), b"").is_ok() && login::logout().is_ok() {
                    d.shutdown(ctx);
                    self.desk = None;
                    self.auth = Auth::Start(tr("Sign in to listen on this device."));
                } else {
                    d.v.logout = false;
                    let _ = std::fs::remove_file(signed_out());
                    ctx.toast(Some(Icon::Warning), tr("Couldn’t sign out. Try again."))
                }
            }
        } else {
            look::melt(ctx, ACCENT);
            css::apply_to_context(ctx, ACCENT);
            background(ctx, self.glow.unwrap(), look::GLOW);
            if !matches!(self.auth, Auth::Checking) {
                self.intro = None;
            }
            if self.intro.is_none() {
                self.login_screen(ctx)
            }
        }
        if self.desk.as_mut().is_some_and(|d| std::mem::take(&mut d.v.replay_intro)) {
            self.intro = Some(intro::Intro::replay());
        }
        if let Some(intro) = &mut self.intro {
            if !intro.draw(ctx, self.desk.is_some()) {
                self.intro = None;
                ctx.request_repaint();
            }
        }
        if let Some(w) = &self.window {
            chrome::controls(ctx, w)
        }
    }
    fn file_dropped(&mut self, _: &mut Context, p: &std::path::Path) {
        if let Some(d) = self.desk.as_mut() {
            if p.is_dir() {
                d.add_folder(p.to_string_lossy().into_owned());
                d.go(Route::Files)
            } else if matches!(d.v.menu, Some(menus::Menu::Me(_))) {
                d.pick_portrait(Some(p.to_path_buf()));
            } else if d.route == Route::Nacre && cursor::is_picture(p) {
                d.jobs.take_cursor(p.to_path_buf());
            } else if d.route == Route::Studio && cursor::is_picture(p) {
                d.jobs.take_dock_picture(Some(p.to_path_buf()));
            } else if d.route == Route::Studio && dock::skin::is_font(p) {
                d.jobs.take_dock_font(Some(p.to_path_buf()));
            }
        }
    }
    fn close_requested(&mut self, ctx: &mut Context) -> bool {
        let (minimize, restarting) = self
            .desk
            .as_ref()
            .map_or((true, false), |d| {
                (
                    d.extra.close_behavior == CloseBehavior::MinimizeToTray,
                    d.updater.restarting(),
                )
            });
        if !restarting
            && tray::enabled()
            && tray::can_hide()
            && !tray::exiting()
            && minimize
        {
            ctx.hide_window();
            tray::set_visible(false);
            return false;
        }
        self.shutdown();
        true
    }
}
fn run_app() -> Result<(), String> {
    #[cfg(windows)]
    if let Some(result) = setup::startup() {
        return result;
    }
    let handoff = std::env::args_os()
        .skip(1)
        .any(|arg| arg.to_str() == Some("--replace-instance"));
    let instance = match instance::acquire(handoff) {
        instance::Start::First(guard) => guard,
        instance::Start::Existing => return Ok(()),
    };
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let _enter = rt.enter();
    // Only where the tray can bring the window back.
    #[cfg(windows)]
    let quiet = std::env::args_os().skip(1).any(|a| a == autostart::QUIET);
    #[cfg(not(windows))]
    let quiet = false;
    let app = Rustify {
        window: None,
        auth: Auth::Start(tr("Sign in to listen on this device.")),
        rx: mpsc::channel().1,
        task: None,
        desk: None,
        glow: None,
        intro: (!quiet && session::opening_wanted()).then(Default::default),
        login_since: None,
        css: css::CssWatcher::new(css::default_css_path()),
        show: false,
        calm: Default::default(),
        quiet: quiet.then(Instant::now),
    };
    let result = run(
        Options {
            title: tr("Rustify").into(),
            icon: Some(chrome::app_icon()),
            size: (1340., 844.),
            min_size: (760., 540.),
            visible: !quiet,
            ..Default::default()
        },
        app,
    );
    // Dropping the runtime would wait for blocking jobs (decoding, scans) and
    // keep a closed app running.
    drop(_enter);
    rt.shutdown_timeout(Duration::from_secs(1));
    drop(instance);
    result
}

fn report_startup_error(error: &str) {
    let dir = user_data::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("startup-error.log"), format!("{error}\n"));
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
        let body: Vec<u16> = format!("{}\n\n{error}", tr("Rustify couldn’t start:"))
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let title: Vec<u16> = tr("Rustify").encode_utf16().chain(Some(0)).collect();
        unsafe {
            MessageBoxW(
                None,
                PCWSTR(body.as_ptr()),
                PCWSTR(title.as_ptr()),
                MB_OK | MB_ICONERROR,
            );
        }
    }
    #[cfg(not(windows))]
    eprintln!("Rustify couldn’t start: {error}");
}

fn main() {
    native::tune_allocator();
    let _ = i18n::init_for_launch();
    if let Err(error) = run_app() {
        report_startup_error(&error);
    }
}

struct Desk {
    #[cfg(windows)]
    setup_child: Option<std::process::Child>,
    dj: dj::PanelState,
    dj_access: Option<bool>,
    connect: connect::Receiver,
    media: Option<media::Media>,
    dock: Option<dock::Dock>,
    jobs: Jobs,
    rx: mpsc::Receiver<Event>,
    player: Player,
    audio: Arc<PlayerState>,
    local: Arc<PlayerState>,
    prefs: Preferences,
    extra: Extras,
    presence: Option<discord::DiscordPresence>,
    route: Route,
    pages: Pages,
    traces: traces::Traces,
    loading: HashMap<Route, u64>,
    errors: HashMap<Route, &'static str>,
    serial: u64,
    likes: HashSet<String>,
    pending: Option<changes::Undo>,
    art: Art,
    movie: playback::Movie,
    updater: updater::Updater,
    /// New versions of Nacre Patcher.
    #[cfg(windows)]
    fresh: renew::Renew,
    news: Option<updater::News>,
    v: View,
}
