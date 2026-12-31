//! Mini-player: one existing player and one native window, with a reversible
//! always-on-top compact presentation. No network or authentication changes.
use super::*;
use rust_glass::winit::{
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    window::WindowLevel,
};

mod face;
mod words;
use face::Dress;

const MINI_W: f64 = 320.;
const MINI_H: f64 = 320.;
const MINI_MIN_W: f64 = 320.;
const MINI_MIN_H: f64 = 104.;
const LYRICS_H: f64 = 460.;
const LYRICS_MIN_H: f64 = 290.;
const NORMAL_MIN_W: f64 = 760.;
const NORMAL_MIN_H: f64 = 540.;
/// On a Mac the window keeps its proportions, and only its corners change its size.
const CORNERS: bool = cfg!(target_os = "macos");
/// How far a corner reaches into the window. The system rounds it, so that the outer part is not there.
const CORNER: f32 = 22.;

/// A corner of the window that is dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pull {
    left: bool,
    top: bool,
    begins: bool,
}
fn corner_rect(a: Rect, left: bool, top: bool) -> Rect {
    sub(a, if left { 0. } else { a.width() - CORNER }, if top { 0. } else { a.height() - CORNER }, CORNER, CORNER)
}
/// Whether the pointer is on a corner that changes the size of the window.
pub fn on_corner(ctx: &Context) -> bool {
    CORNERS && ctx.input.pointer.is_some_and(|p| {
        [(true, true), (false, true), (true, false), (false, false)].iter().any(|&(left, top)| corner_rect(ctx.screen, left, top).contains(p))
    })
}
/// The frame after a corner was dragged `by` that much, with the opposite corner where it was. `tall` is
/// the height for a width of one. All of it has its origin at the bottom, as the desktop of macOS.
fn pulled([x, y, w, h]: [f64; 4], by: [f64; 2], c: Pull, tall: f64, most: f64) -> [f64; 4] {
    let out = [if c.left { -by[0] } else { by[0] }, if c.top { by[1] } else { -by[1] }];
    // Along the diagonal, so that both directions count.
    let wider = (out[0] + out[1] * tall) / (1. + tall * tall);
    let width = (w + wider).clamp(MINI_MIN_W, most.max(MINI_MIN_W)).round();
    let height = (width * tall).round();
    [if c.left { x + w - width } else { x }, if c.top { y } else { y + h - height }, width, height]
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Placement {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

/// Clamp the complete client rectangle to a monitor. i64 avoids overflow
/// with negative monitor positions and large virtual desktop coordinates.
fn fit_placement(mut p: Placement, monitor: Placement, margin: u32) -> Placement {
    let mx = margin.min(monitor.width.saturating_sub(1) / 2);
    let my = margin.min(monitor.height.saturating_sub(1) / 2);
    p.width = p.width.min(monitor.width.saturating_sub(mx * 2)).max(1);
    p.height = p.height.min(monitor.height.saturating_sub(my * 2)).max(1);
    let left = i64::from(monitor.x) + i64::from(mx);
    let top = i64::from(monitor.y) + i64::from(my);
    let right = i64::from(monitor.x) + i64::from(monitor.width) - i64::from(mx) - i64::from(p.width);
    let bottom = i64::from(monitor.y) + i64::from(monitor.height) - i64::from(my) - i64::from(p.height);
    p.x = i64::from(p.x).clamp(left.min(right), right.max(left))
        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    p.y = i64::from(p.y).clamp(top.min(bottom), bottom.max(top))
        .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    p
}

/// The same size in points on a monitor of another scale.
fn rescale(mut p: Placement, by: f64) -> Placement {
    p.width = (f64::from(p.width) * by).round() as u32;
    p.height = (f64::from(p.height) * by).round() as u32;
    p
}

fn monitor_placement(m: &rust_glass::winit::monitor::MonitorHandle) -> Placement {
    let pos = m.position();
    let size = m.size();
    Placement { x: pos.x, y: pos.y, width: size.width, height: size.height }
}
/// Whether the middle of `p` is on the monitor.
fn holds(m: Placement, p: Placement) -> bool {
    let (x, y) = (i64::from(p.x) + i64::from(p.width / 2), i64::from(p.y) + i64::from(p.height / 2));
    let (left, top) = (i64::from(m.x), i64::from(m.y));
    (left..left + i64::from(m.width)).contains(&x) && (top..top + i64::from(m.height)).contains(&y)
}
fn capture(w: &Window) -> Placement {
    let size = w.inner_size();
    // Wayland does not expose outer position. Never force a position there.
    let pos = w.outer_position().ok().or_else(|| w.current_monitor().map(|m| m.position()))
        .unwrap_or_default();
    Placement { x: pos.x, y: pos.y, width: size.width, height: size.height }
}
fn fit_window_placement(w: &Window, mut p: Placement, monitor: Placement, margin: u32) -> Placement {
    let inner=w.inner_size();
    let outer=w.outer_size();
    let frame_w=outer.width.saturating_sub(inner.width);
    let frame_h=outer.height.saturating_sub(inner.height);
    p.width=p.width.saturating_add(frame_w);
    p.height=p.height.saturating_add(frame_h);
    p=fit_placement(p,monitor,margin);
    p.width=p.width.saturating_sub(frame_w).max(1);
    p.height=p.height.saturating_sub(frame_h).max(1);
    p
}
fn request(w: &Window, p: Placement) {
    let place = || {
        if w.outer_position().is_ok() {
            w.set_outer_position(PhysicalPosition::new(p.x, p.y));
        }
    };
    // Windows scales a window that comes to a monitor with another scale. Moved while it is the
    // smaller of the two, it is there as a whole before it gets its size.
    let now = w.inner_size();
    let grows = p.width > now.width || p.height > now.height;
    if grows { place() }
    let _ = w.request_inner_size(PhysicalSize::new(p.width, p.height));
    if !grows { place() }
}

struct Saved {
    normal: Placement,
    maximize: bool,
    monitor: Option<Placement>,
    scale: f64,
}

/// Native geometry is kept only in memory; mini mode never alters preferences.
#[derive(Default)]
pub struct MiniWindow {
    saved: Option<Saved>,
    last_normal: Option<Placement>,
    last_normal_monitor: Option<Placement>,
    lyrics_compact: Option<PhysicalSize<u32>>,
    /// Where it was and how large when it was closed.
    left_at: Option<Placement>,
    presented_mini: bool,
    reveal_started: Option<f64>,
    /// The place it opens at, and until when that is looked after.
    opening: Option<(Placement, Instant)>,
    /// The frame and the pointer when a corner was taken.
    pulling: Option<([f64; 4], [f64; 2])>,
}
/// How long the system may still change the window after it was made small.
const SETTLES: Duration = Duration::from_millis(700);
fn is_size(size: PhysicalSize<u32>, p: Placement) -> bool {
    size.width.abs_diff(p.width) <= 2 && size.height.abs_diff(p.height) <= 2
}
impl MiniWindow {
    /// A corner is dragged.
    pub fn pull(&mut self, w: &Window, c: Pull) {
        let Some((frame, pointer)) = chrome::frame_and_pointer(w).filter(|_| self.active()) else { return };
        self.opening = None;
        if c.begins {
            self.pulling = Some((frame, pointer))
        }
        let Some((from, at)) = self.pulling else { return };
        let tall = if self.lyrics_open() { LYRICS_H / MINI_W } else { MINI_H / MINI_W };
        let scale = w.scale_factor().max(0.25);
        let most = w.current_monitor().map_or(f64::MAX, |m| {
            let s = m.size().to_logical::<f64>(scale);
            (s.width - 32.).min((s.height - 64.) / tall)
        });
        let to = pulled(from, [pointer[0] - at[0], pointer[1] - at[1]], c, tall, most);
        if to == frame {
            return;
        }
        chrome::set_frame(w, to);
        // Without the lyrics it is as wide as it was made with them.
        if self.lyrics_compact.is_some() {
            let side = (to[2] * scale).round() as u32;
            self.lyrics_compact = Some(PhysicalSize::new(side, side))
        }
    }
    /// Keeps the window small while it opens. One that filled the screen can still be on its way back to
    /// its old size, and would end up with that. Returns whether to look again soon.
    pub fn settle(&mut self, w: &Window) -> bool {
        let Some((p, until)) = self.opening else { return false };
        if Instant::now() >= until {
            self.opening = None;
            return false;
        }
        if !is_size(w.inner_size(), p) {
            request(w, p)
        }
        true
    }

    pub fn active(&self) -> bool { self.saved.is_some() }
    pub fn lyrics_open(&self)->bool { self.lyrics_compact.is_some() }

    // Start on the first frame drawn in the new mode. Resizing the swapchain
    // once keeps transient window sizes out of the layout and restore state.
    fn reveal(&mut self, mini: bool, now: f64, reduce_motion: bool) -> f32 {
        if self.presented_mini != mini {
            self.presented_mini = mini;
            self.reveal_started = Some(now);
        }
        let Some(start) = self.reveal_started else { return 0.; };
        let duration = if mini { 0.20 } else { 0.24 };
        let t = ((now - start) / duration).clamp(0., 1.) as f32;
        if reduce_motion || t >= 1. {
            self.reveal_started = None;
            return 0.;
        }
        (1. - t).powi(2)
    }

    pub fn finish_frame(&mut self, ctx: &mut Context, drew_mini: bool) {
        let fade = self.reveal(drew_mini, ctx.time, ctx.theme.reduce_motion);
        if fade == 0. { return; }
        let screen = ctx.screen;
        let layer = ctx.layer(Id::new("mini-reveal"), Order::Tooltip);
        let shade = css::active().bg_bottom.unwrap_or(Color::hex(0x090911));
        let (top, bottom) = if drew_mini { (0.32, 0.65) } else { (0.65, 0.32) };
        ctx.painter(layer, screen).gradient(screen, 0., shade.fade(top * fade),
            shade.fade(bottom * fade), vec2(0., 1.));
        ctx.request_repaint();
    }

    /// Expand/collapse only the compact window. Preserve normal restore state
    /// and always-on-top; no focus request or provider action.
    pub fn toggle_lyrics(&mut self,w:&Window) {
        if !self.active() { return; }
        self.opening = None;
        let scale=w.scale_factor().max(0.25);
        let mut p=capture(w);
        let opening=self.lyrics_compact.is_none();
        if opening {
            self.lyrics_compact=Some(w.inner_size());
            p.height=(LYRICS_H*scale).round() as u32;
            if CORNERS {
                // The same proportions at every size, as far as the screen has room.
                let tall = LYRICS_H / MINI_W;
                let room = w.current_monitor().map_or(f64::MAX, |m| f64::from(m.size().height) - 64. * scale);
                let width = f64::from(p.width).min(room / tall);
                (p.width, p.height) = (width.round() as u32, (width * tall).round() as u32)
            }
        } else if let Some(old)=self.lyrics_compact.take() {
            p.width=old.width;p.height=old.height;
        }
        if let Some(m)=w.current_monitor().or_else(||w.primary_monitor()) {
            p=fit_window_placement(w,p,monitor_placement(&m),(12.*scale).round()as u32);
        }
        let min_h=if opening {LYRICS_MIN_H}else{MINI_MIN_H};
        w.set_min_inner_size(Some(LogicalSize::new(
            MINI_MIN_W.min(p.width as f64/scale),min_h.min(p.height as f64/scale))));
        request(w,p);
    }

    pub fn observe(&mut self, w: &Window) {
        if !self.active() && !w.is_maximized() && w.fullscreen().is_none() {
            let p = capture(w);
            let scale = w.scale_factor().max(0.25);
            // Avoid saving a transient compact geometry while exit is in flight.
            if f64::from(p.width) / scale >= NORMAL_MIN_W - 2.
                && f64::from(p.height) / scale >= NORMAL_MIN_H - 2. {
                self.last_normal = Some(p);
                self.last_normal_monitor = w.current_monitor().map(|m| monitor_placement(&m));
            }
        }
    }

    /// Explicit open/raise action. Never call focus_window or force focus.
    pub fn enter(&mut self, w: &Window) -> bool {
        if self.active() {
            w.set_visible(true);
            w.set_minimized(false);
            return true;
        }
        if w.fullscreen().is_some() { return false; }
        self.observe(w);
        let scale = w.scale_factor().max(0.25);
        let current = if w.is_minimized() == Some(true) {
            self.last_normal.unwrap_or_else(|| capture(w))
        } else { capture(w) };
        let monitor = w.current_monitor().or_else(|| w.primary_monitor())
            .map(|m| monitor_placement(&m));
        // A pathological tiny monitor cannot host the minimum usable
        // controls. Leave the ordinary window unchanged, rather than hiding
        // transport actions or installing a smaller native minimum.
        if let Some(m)=monitor {
            let inner=w.inner_size();let outer=w.outer_size();
            let frame_w=outer.width.saturating_sub(inner.width);
            let frame_h=outer.height.saturating_sub(inner.height);
            if f64::from(m.width.saturating_sub(frame_w))<(MINI_MIN_W+32.)*scale ||
                f64::from(m.height.saturating_sub(frame_h))<(MINI_MIN_H+32.)*scale {
                return false;
            }
        }
        let maximize = w.is_maximized();
        let normal = if maximize {
            self.last_normal.unwrap_or(Placement {
                width: (1340. * scale).round() as u32,
                height: (844. * scale).round() as u32, ..current
            })
        } else {
            self.last_normal.unwrap_or(current)
        };
        let normal_monitor = if maximize { self.last_normal_monitor.or(monitor) } else { monitor };
        self.saved = Some(Saved { normal, maximize, monitor: normal_monitor, scale });
        w.set_visible(true);
        w.set_minimized(false);
        // macOS moves the window back to its old size little by little, after this returns. The new size
        // alone takes it out of the zoomed state there.
        #[cfg(not(target_os = "macos"))]
        w.set_maximized(false);
        let mut p = Placement {
            width: (MINI_W * scale).round() as u32,
            height: (MINI_H * scale).round() as u32, ..current
        };
        if let Some(m) = monitor {
            // The first time it opens in the corner below, over the taskbar, and later where it was left.
            let room = |v: f64| (v * scale).round() as i32;
            p.x = m.x.saturating_add(m.width as i32 - p.width as i32 - room(20.));
            p.y = m.y.saturating_add(m.height as i32 - p.height as i32 - room(68.));
            p = self.left_at.unwrap_or(p);
            let home = w.available_monitors().map(|m| monitor_placement(&m)).find(|m| holds(*m, p)).unwrap_or(m);
            p = fit_window_placement(w, p, home, (12. * scale).round() as u32);
        }
        w.set_min_inner_size(Some(LogicalSize::new(
            MINI_MIN_W.min(f64::from(p.width) / scale),
            MINI_MIN_H.min(f64::from(p.height) / scale),
        )));
        w.set_window_level(WindowLevel::AlwaysOnTop);
        chrome::compact(w, true);
        request(w, p);
        self.opening = Some((p, Instant::now() + SETTLES));
        true
    }

    /// Restore original geometry (or clamp it to a remaining monitor if the
    /// original display vanished), old maximized state, and normal window level.
    pub fn exit(&mut self, w: &Window) {
        let Some(saved) = self.saved.take() else { return; };
        if w.is_minimized() != Some(true) {
            let mut p = capture(w);
            if let Some(size) = self.lyrics_compact {
                (p.width, p.height) = (size.width, size.height)
            }
            self.left_at = Some(p);
        }
        self.lyrics_compact=None;
        self.opening = None;
        w.set_window_level(WindowLevel::Normal);
        chrome::compact(w, false);
        let old_monitor = saved.monitor.and_then(|old| w.available_monitors()
            .find(|m| m.position() == PhysicalPosition::new(old.x, old.y)));
        // The scale of the monitor it goes to, which may not be the one it is on.
        let target = old_monitor.clone().or_else(|| w.current_monitor());
        let scale = target.as_ref().map_or_else(|| w.scale_factor(), |m| m.scale_factor()).max(0.25);
        let monitor = target.as_ref().map(monitor_placement);
        let mut p = saved.normal;
        if old_monitor.is_none() { p = rescale(p, scale / saved.scale); }
        if let Some(m) = monitor { p = fit_window_placement(w, p, m, 0); }
        // Normal minima on supported screens. If a monitor is physically too
        // small avoid forcing larger than the fitted restore bounds.
        w.set_min_inner_size(Some(LogicalSize::new(
            NORMAL_MIN_W.min(f64::from(p.width) / scale),
            NORMAL_MIN_H.min(f64::from(p.height) / scale),
        )));
        request(w, p);
        w.set_maximized(saved.maximize);
        self.last_normal = Some(p);
        self.last_normal_monitor = monitor;
    }
}

#[derive(Clone)]
pub struct Snapshot {
    pub track_key: String,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub loading: bool,
    pub has_track: bool,
    pub can_toggle: bool,
    pub can_previous: bool,
    pub can_next: bool,
    pub can_seek: bool,
    pub can_volume: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub ab_available: bool,
    pub ab: rustify_player::AbRepeat,
    pub lyrics: LyricsPanel,
    pub lyric_mode: LyricMode,
    pub lyric_offset: i64,
    /// The least time between two frames while they light up.
    pub light_gap: Duration,
    pub shortcuts: shortcuts::Shortcuts,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MiniAction {
    Restore, Move, Pull(Pull), Lyrics, LoadLyrics, Toggle, Previous, Next, Like, Mute, Volume(f32), Seek(u64),
    Ab(rustify_player::AbRepeatAction),
}

#[derive(Clone, Copy, Debug, Default)]
struct Caps { toggle: bool, previous: bool, next: bool, seek: bool, volume: bool }
fn remote_caps(device: &connect::DeviceView, restrictions: connect::RemoteRestrictions,
               playing: bool, has_track: bool, duration: u64) -> Caps {
    if device.is_offline || !device.can_be_controlled || restrictions.remote_control {
        return Caps::default();
    }
    Caps {
        toggle: has_track && if playing { !restrictions.pause } else { !restrictions.resume },
        previous: has_track && !restrictions.skip_prev,
        next: has_track && !restrictions.skip_next,
        seek: has_track && duration > 0 && !restrictions.seek,
        volume: !device.disable_volume,
    }
}

#[derive(Clone,Default)]
pub struct LyricsPanel {
    pub open:bool,
    pub local:bool,
    pub loading:bool,
    pub can_load:bool,
    pub page:Option<Arc<Page>>,
    /// The lines in another language, and whether they are to be seen.
    pub said:Option<Arc<rustify_core::translate::Translated>>,
    pub say:bool,
}

/// One bounded sidecar worker at a time. Immediately clear displayed lyrics
/// on a track change; an old worker result is discarded.
#[derive(Default)]
pub struct MiniLyricsCache{
    uri:Option<String>,path:Option<PathBuf>,ready:bool,requested:bool,page:Option<Arc<Page>>,
    worker:Option<(PathBuf,mpsc::Receiver<Option<Arc<Page>>>)>,
}
impl MiniLyricsCache{
    pub fn clear(&mut self){self.uri=None;self.path=None;self.ready=false;self.requested=false;self.page=None;}
    fn uri_path(&mut self,uri:Option<&str>){
        if self.uri.as_deref()!=uri{
            self.uri=uri.map(str::to_owned);
            let path=uri.filter(|u|local_files::is_local_uri(u)).and_then(local_files::path_for_uri);
            self.set_path(path);
        }
    }
    pub fn request_uri(&mut self,uri:Option<&str>){
        self.uri_path(uri);self.requested=true;self.ready=false;
    }
    pub fn load_uri(&mut self,ctx:&mut Context,uri:Option<&str>)->LyricsPanel{
        self.uri_path(uri);
        if self.path.is_some()&&!self.requested{self.requested=true;self.ready=false;}
        self.poll(ctx)
    }
    pub fn request_path(&mut self,path:Option<PathBuf>){
        self.set_path(path);self.requested=true;self.ready=false;
    }
    pub fn load_path(&mut self,ctx:&mut Context,path:Option<PathBuf>)->LyricsPanel{
        self.set_path(path);self.poll(ctx)
    }
    fn set_path(&mut self,path:Option<PathBuf>){
        if self.path!=path{self.path=path;self.ready=false;self.requested=false;self.page=None;}
    }
    fn poll(&mut self,ctx:&mut Context)->LyricsPanel{
        let result=self.worker.as_ref().and_then(|(_,rx)|match rx.try_recv(){
            Ok(page)=>Some(page),Err(mpsc::TryRecvError::Disconnected)=>Some(None),
            Err(mpsc::TryRecvError::Empty)=>None,
        });
        if let Some(page)=result{
            let (path,_)=self.worker.take().unwrap();
            if self.requested&&self.path.as_ref()==Some(&path){self.page=page;self.ready=true;}
        }
        if self.requested&&!self.ready&&self.worker.is_none(){
            if let Some(path)=self.path.clone(){
                let (tx,rx)=mpsc::channel();let work=path.clone();
                std::thread::spawn(move||{
                    let page=local_files::lyrics(&work).map(|l|Arc::new(Page::Lyrics(l)));
                    let _=tx.send(page);
                });
                self.worker=Some((path,rx));
            }
        }
        if self.worker.is_some(){ctx.request_repaint_after(Duration::from_millis(80));}
        LyricsPanel{open:true,local:true,loading:self.requested&&self.path.is_some()&&!self.ready,
            can_load:self.path.is_some()&&(!self.requested||self.ready&&self.page.is_none()),page:self.page.clone(),..Default::default()}
    }
}
type ArtPixels = (u32, u32, Vec<u8>);

/// A bounded CPU worker, one at a time even if tracks change rapidly. The
/// image texture is created only on the UI thread and released on track change.
#[derive(Default)]
pub struct MiniArtwork {
    uri: Option<String>,
    path: Option<PathBuf>,
    ready: bool,
    image: Option<ImageId>,
    worker: Option<(PathBuf, mpsc::Receiver<Option<ArtPixels>>)>,
}
fn decode_local_cover(path: &std::path::Path) -> Option<ArtPixels> {
    let bytes = local_files::embedded_cover(path)?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?.thumbnail(512,512).into_rgba8();
    let (w,h) = image.dimensions();
    let mut square=image::RgbaImage::from_pixel(512,512,image::Rgba([26,27,50,255]));
    image::imageops::overlay(&mut square,&image,i64::from((512-w)/2),i64::from((512-h)/2));
    Some((512,512,square.into_raw()))
}
impl MiniArtwork {
    pub fn clear(&mut self, ctx: &mut Context) {
        if let Some(id) = self.image.take() { ctx.remove_image(id); }
        self.path = None;
        self.uri = None;
        self.ready = false;
        // Keep one outstanding worker until it finishes; its stale result
        // will be discarded. Do not launch parallel decodes on rapid switching.
    }
    pub fn draw_uri(&mut self, ui: &mut Ui, a: Rect, uri: Option<&str>) {
        if self.uri.as_deref()!=uri {
            self.uri=uri.map(str::to_owned);
            let path=uri.filter(|u| local_files::is_local_uri(u)).and_then(local_files::path_for_uri);
            self.update_path(ui.ctx,path);
        }
        self.paint(ui,a);
    }
    pub fn draw_path(&mut self, ui: &mut Ui, a: Rect, path: Option<PathBuf>) {
        self.update_path(ui.ctx,path);
        self.paint(ui,a);
    }
    fn update_path(&mut self, ctx: &mut Context, path: Option<PathBuf>) {
        if self.path!=path {
            if let Some(id)=self.image.take() { ctx.remove_image(id); }
            self.path=path;
            self.ready=false;
        }
    }
    fn paint(&mut self, ui: &mut Ui, a: Rect) {
        let result = self.worker.as_ref().and_then(|(_,rx)| match rx.try_recv() {
            Ok(pixels)=>Some(pixels),
            Err(mpsc::TryRecvError::Disconnected)=>Some(None),
            Err(mpsc::TryRecvError::Empty)=>None,
        });
        if let Some(pixels)=result {
            let (path,_) = self.worker.take().unwrap();
            if self.path.as_ref()==Some(&path) {
                self.ready=true;
                if let Some((w,h,rgba))=pixels { self.image=Some(ui.ctx.add_image(w,h,rgba)); }
            }
        }
        if self.worker.is_none() && !self.ready {
            if let Some(path)=self.path.clone() {
                let (tx,rx)=mpsc::channel();
                let work_path=path.clone();
                std::thread::spawn(move || { let _=tx.send(decode_local_cover(&work_path)); });
                self.worker=Some((path,rx));
            }
        }
        if self.worker.is_some() { ui.ctx.request_repaint_after(Duration::from_millis(80)); }
        if let Some(image)=self.image {
            let target=(a.width()/a.height().max(1.)).max(0.01);
            let uv=if target>1. {let h=1./target;rect(0.,(1.-h)*0.5,1.,h)}
                else {rect((1.-target)*0.5,0.,target,1.)};
            ui.painter().image(a,0.,image,uv,WHITE);
        } else { default_art(ui,a); }
    }
}

pub fn default_art(ui: &mut Ui, a: Rect) {
    let theme=css::active();
    let accent=accent_color();
    let top=theme.bg_top.unwrap_or(Color::hex(0x30264d)).lerp(accent,0.13);
    let bottom=theme.bg_bottom.unwrap_or(Color::hex(0x101020));
    let mut p = ui.painter();
    p.gradient(a,0.,top,bottom,vec2(0.8,1.));
    p.icon(a.center(),(a.width().min(a.height())*0.30).max(16.),Icon::Music,accent.fade(0.72));
}

fn label_node(ui: &mut Ui, key: &str, r: Rect, label: &str) {
    let id=ui.make_id(key);
    if let Some(n)=ui.access(id,rust_glass::accessibility::Role::Label,r) { n.label(label); }
}
fn marker_start(ab:rustify_player::AbRepeat)->Option<u64> {
    use rustify_player::AbRepeat::*;
    match ab { Off=>None,Start(a)|Active{start_ms:a,..}=>Some(a) }
}

fn remote_lyrics_route(uri: &str) -> Option<Route> {
    uri.starts_with("spotify:track:").then(|| Route::Lyrics(uri.to_owned()))
}

/// The first address of a cover.
fn name_of(art: &ImageSet) -> Option<&str> {
    art.sources.first().map(|s| s.url.as_str())
}
/// The cover that is shown and the one before it, for the moment one makes room for the other.
#[derive(Default)]
pub struct Sleeves {
    now: ImageSet,
    before: ImageSet,
    /// 1 when the next song came and -1 when it went back.
    way: i32,
    at: f64,
}
impl Sleeves {
    fn follow(&mut self, art: ImageSet, now: f64) {
        if self.way == 0 {
            self.way = 1
        }
        if name_of(&art) != name_of(&self.now) {
            self.before = std::mem::replace(&mut self.now, art);
            self.at = now;
        } else if self.way < 0 && now - self.at > 1.5 {
            // What comes by itself is the next one.
            self.way = 1
        }
    }
}

impl Desk {
    pub fn can_mini_player(&self) -> bool {
        // Mini mode follows any track already present in the normal player.
        // Leave provider loading/selection to the existing main player.
        !self.v.fullscreen && (self.audio.now_playing.is_some() || self.route==Route::Files)
    }
    fn mini_caps(&self)->Caps {
        let has_track=self.audio.now_playing.is_some();
        if let Some(id)=self.remote_target() {
            let Some(cluster)=self.v.connect.cluster.as_ref().filter(|_|self.v.connect.connected) else {return Caps::default()};
            let Some(device)=cluster.active().filter(|d|d.id==id) else {return Caps::default()};
            remote_caps(device,cluster.player.restrictions,self.audio.is_on(),has_track,self.audio.duration_ms)
        } else {
            Caps {toggle:has_track,previous:has_track,next:has_track,
                seek:has_track&&self.audio.duration_ms>0,volume:true}
        }
    }

    pub fn mini_ui(&mut self,ctx:&mut Context,glow:ImageId,lyrics_open:bool)->Option<MiniAction>{
        let song=self.audio.now_playing.clone();
        let has_track=song.is_some();
        let caps=self.mini_caps();
        let volume=self.remote_target().and_then(|id|self.v.connect_volume.as_ref()
            .filter(|v|v.target==id).map(|v|v.value)).unwrap_or(self.audio.volume);
        let lyric_panel=if !lyrics_open { LyricsPanel::default() }
            else if let Some(t)=song.as_ref() {
                if local_files::is_local_uri(&t.uri){
                    self.v.mini_lyrics.load_uri(ctx,Some(&t.uri))
                }else{
                    self.v.mini_lyrics.clear();
                    let key=Route::Lyrics(t.uri.clone());
                    let mut panel=LyricsPanel{open:true,page:self.pages.get(&key).cloned(),..Default::default()};
                    if remote_lyrics_route(&t.uri).is_some() {
                        if self.errors.contains_key(&key) {
                            panel.can_load=true;
                        } else {
                            self.ensure(&key);
                            panel.loading=self.loading.contains_key(&key);
                        }
                    }
                    panel
                }
            }else{self.v.mini_lyrics.clear();LyricsPanel{open:true,..Default::default()}};
        let mut lyric_panel = lyric_panel;
        if let (Some(t), Some(Page::Lyrics(l))) = (&song, lyric_panel.page.clone().as_deref()) {
            lyric_panel.said = self.said(&t.uri, l, true);
            lyric_panel.say = self.extra.translate;
        }
        let tint = song.as_ref().and_then(|t| t.color.or_else(|| self.art.color(&t.art))).unwrap_or(0x8056fa);
        let sleeve = song.as_ref().map(|t| t.art.clone()).unwrap_or_default();
        self.v.mini_sleeves.follow(sleeve, ctx.time);
        self.beat(ctx);
        let before = self.v.mini_sleeves.before.clone();
        let dress = Dress {
            bar: self.bar_look(ctx, 10.),
            shape: self.v.beat.meter.shape(),
            kick: self.v.beat.meter.kick() * self.v.beat.life,
            liked: song.as_ref().filter(|t| !local_files::is_local_uri(&t.uri) && t.narration.is_none()).map(|t| self.saved(&t.uri)),
            way: self.v.mini_sleeves.way,
            sleeve: song.as_ref().map(|t| name_of(&t.art).unwrap_or(&t.uri).to_owned()).unwrap_or_default(),
            wall: song.as_ref().and_then(|t| self.art.mini_backdrop(ctx, &t.art)),
            last: self.art.mini_backdrop(ctx, &before),
            tint,
        };
        let snap=Snapshot {
            track_key:song.as_ref().map(|t|format!("{}:{}",t.uri,self.audio.playback_generation)).unwrap_or_default(),
            title:song.as_ref().map(|t|t.title.clone()).unwrap_or_else(||tr("Nothing playing").into()),
            artist:song.as_ref().map(|t|t.artist_names.clone()).unwrap_or_default(),
            playing:self.audio.is_playing(),loading:self.audio.audio_loading&&!self.audio.paused,has_track,
            can_toggle:caps.toggle,can_previous:caps.previous,can_next:caps.next,
            can_seek:caps.seek,can_volume:caps.volume,position_ms:self.audio.position_ms,
            duration_ms:self.audio.duration_ms,volume,ab_available:self.ab_available(),ab:self.audio.ab_repeat,
            lyrics:lyric_panel,lyric_mode:self.extra.lyric_mode,lyric_offset:self.extra.offset as i64,light_gap:self.light_gap(),
            shortcuts:self.extra.shortcuts.clone(),
        };
        face::draw(ctx, glow, &snap, &dress, &mut |ui, a, last| {
            if last {
                return self.art.cached_mini_cover(ui, a, &before);
            }
            let Some(t) = &song else {
                self.v.mini_artwork.clear(ui.ctx);
                default_art(ui, a);
                return true;
            };
            if local_files::is_playable_local(&t.uri) {
                self.v.mini_artwork.draw_uri(ui, a, Some(&t.uri));
            } else {
                self.v.mini_artwork.clear(ui.ctx);
                if !self.art.cached_mini_cover(ui, a, &t.art) {
                    default_art(ui, a);
                }
            }
            true
        })
    }

    pub fn request_mini_lyrics(&mut self){
        if let Some(t)=self.audio.now_playing.as_ref(){
            let uri=t.uri.clone();
            if local_files::is_local_uri(&uri){self.v.mini_lyrics.request_uri(Some(&uri));}
            else if let Some(route)=remote_lyrics_route(&uri){self.reload(route);}
        }
    }
    pub fn mini_action(&mut self,ctx:&mut Context,action:MiniAction){
        let now=ctx.time;
        if !self.can_mini_player(){return;}
        let caps=self.mini_caps();
        match action {
            MiniAction::Restore|MiniAction::Move|MiniAction::Pull(_)|MiniAction::Lyrics=>{},
            MiniAction::LoadLyrics=>self.request_mini_lyrics(),
            MiniAction::Toggle if caps.toggle=>self.toggle(),
            MiniAction::Previous if caps.previous=>{ self.v.mini_sleeves.way=-1; self.skip(-1) },
            MiniAction::Next if caps.next=>{ self.v.mini_sleeves.way=1; self.skip(1) },
            MiniAction::Like=>if let Some(t)=self.audio.now_playing.clone() { self.like(ctx,&t) },
            MiniAction::Seek(ms) if caps.seek=>self.seek_active(ms.min(self.audio.duration_ms)),
            MiniAction::Mute if caps.volume=>self.mute(),
            MiniAction::Volume(v) if caps.volume&&v.is_finite()=>
                self.change_volume(self.remote_target().map(str::to_owned),v.clamp(0.,1.),now),
            MiniAction::Ab(action) if self.ab_available()=>self.ab_action(action),
            _=>{},
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn dress(ctx: &Context) -> Dress {
        let bar = meter::Look {
            style: Default::default(), tint: meter::Tint::Plain(WHITE), reach: 10., ppp: ctx.pixels_per_point, picture: None,
            pull: 0., near: 0., button: None, room: 14., before: None,
        };
        Dress { bar, shape: meter::Meter::default().shape(), kick: 0., liked: Some(false), way: 1, sleeve: "one".into(), wall: None, last: None, tint: 0x8056fa }
    }
    #[test]
    fn a_corner_keeps_the_proportions_and_the_opposite_corner() {
        let from = [100., 200., 320., 320.];
        for (left, top) in [(true, true), (false, true), (true, false), (false, false)] {
            let c = Pull { left, top, begins: false };
            let out = [if left { -50. } else { 50. }, if top { 50. } else { -50. }];
            let [x, y, w, h] = pulled(from, out, c, 1., 900.);
            assert_eq!((w, h), (370., 370.));
            assert_eq!(if left { x + w } else { x }, if left { 420. } else { 100. });
            assert_eq!(if top { y } else { y + h }, if top { 200. } else { 520. });
            // Neither smaller than it opens, nor larger than the screen.
            assert_eq!(pulled(from, out.map(|v| -v), c, 1., 900.), from);
            assert_eq!(pulled(from, out.map(|v| v * 100.), c, 1., 900.)[2..], [900., 900.]);
        }
        let c = Pull { left: false, top: false, begins: false };
        let tall = LYRICS_H / MINI_W;
        let [_, _, w, h] = pulled([0., 0., 320., 388.], [80., 0.], c, tall, 900.);
        assert!(w > 320. && (h / w - tall).abs() < 0.01);
    }
    #[test]
    fn mini_reveal_runs_once_in_each_direction_and_respects_reduced_motion() {
        let mut window=MiniWindow::default();
        assert_eq!(window.reveal(false,0.,false),0.);
        for (mini,start) in [(true,1.),(false,2.)] {
            assert_eq!(window.reveal(mini,start,false),1.);
            let mid=window.reveal(mini,start+0.1,false);
            assert!(mid>0. && mid<1.);
            assert_eq!(window.reveal(mini,start+0.3,false),0.);
        }
        assert_eq!(window.reveal(true,3.,true),0.);
        assert_eq!(window.reveal(true,3.01,false),0.);
    }
    #[test]
    fn disabled_remote_controls_follow_actual_capabilities() {
        let mut d=connect::DeviceView{can_be_controlled:true,..Default::default()};
        let mut restrictions=connect::RemoteRestrictions::default();
        let c=remote_caps(&d,restrictions,true,true,60000);
        assert!(c.toggle&&c.previous&&c.next&&c.seek&&c.volume);
        restrictions.pause=true;restrictions.skip_next=true;restrictions.seek=true;
        d.disable_volume=true;
        let c=remote_caps(&d,restrictions,true,true,60000);
        assert!(!c.toggle&&c.previous&&!c.next&&!c.seek&&!c.volume);
        assert!(remote_caps(&d,restrictions,false,true,60000).toggle);
        d.is_offline=true;
        let c=remote_caps(&d,restrictions,false,true,60000);
        assert!(!c.toggle&&!c.previous&&!c.next&&!c.seek&&!c.volume);
    }

    #[test]
    fn oversized_and_negative_monitor_placement_clamps_without_overflow() {
        let monitor=Placement{x:-1920,y:-120,width:1920,height:1080};
        let p=fit_placement(Placement{x:1000,y:-400,width:2000,height:1500},monitor,16);
        assert_eq!(p,Placement{x:-1904,y:-104,width:1888,height:1048});
        let unchanged=Placement{x:-1000,y:100,width:760,height:540};
        assert_eq!(fit_placement(unchanged,monitor,0),unchanged);
        let other=Placement{x:0,y:0,width:1280,height:720};
        assert_eq!(fit_placement(unchanged,other,0).x,0);
    }
    #[test]
    fn mini_decodes_embedded_png_and_letterboxes_without_network() {
        use image::ImageFormat;
        let mut png=std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(8,4,image::Rgba([200,30,10,255])))
            .write_to(&mut png,ImageFormat::Png).unwrap();
        let bytes=png.into_inner();
        let payload=[b"\0image/png\0\x03\0".as_slice(),&bytes].concat();
        let mut tag=b"APIC".to_vec();
        tag.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        tag.extend_from_slice(&[0,0]);
        tag.extend_from_slice(&payload);
        let n=tag.len() as u32;
        let size=[(n>>21) as u8&127,(n>>14) as u8&127,(n>>7) as u8&127,n as u8&127];
        let mut wav=b"RIFF".to_vec();
        wav.extend(32036u32.to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(8000u32.to_le_bytes());
        wav.extend(16000u32.to_le_bytes());
        wav.extend(2u16.to_le_bytes()); wav.extend(16u16.to_le_bytes());
        wav.extend(b"data"); wav.extend(32000u32.to_le_bytes()); wav.extend(vec![0u8;32000]);
        let fixture=[b"ID3\x03\0\0".as_slice(),&size,&tag,&wav].concat();
        #[cfg(unix)]
        let tmp = std::env::temp_dir().canonicalize().unwrap();
        #[cfg(not(unix))]
        let tmp = std::env::temp_dir();
        let path=tmp.join(format!("rustify-mini-png-{}-{}.wav",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::write(&path,&fixture).unwrap();
        let result=decode_local_cover(&path);
        let _=std::fs::remove_file(&path);
        let (w,h,pixels)=result.expect("embedded cover");
        assert_eq!((w,h),(512,512));
        assert_eq!(&pixels[..4],&[26,27,50,255]);
        let p=(256*512+256)*4;
        assert_eq!(&pixels[p..p+4],&[200,30,10,255]);
    }

    #[test]
    fn remote_lyrics_use_the_same_track_route_as_the_main_player() {
        let uri = "spotify:track:4UgQtwlW2Kd6fyv3y6DQ3e";
        assert!(matches!(remote_lyrics_route(uri), Some(Route::Lyrics(u)) if u == uri));
        assert!(remote_lyrics_route("spotify:episode:123").is_none());
        assert!(remote_lyrics_route("spotify:local:a:b:c").is_none());
    }

    /// Zero credentials and zero Desk construction. Actual Rust Glass GPU
    /// renderer, pointer input and accessibility nodes.
    #[test]
    #[ignore = "requires Headless GPU in a disposable offline environment"]
    fn mini_headless_pointer_controls() {
        use rust_glass::{headless::Headless,input::Event as E,accessibility::Role};
        use rustify_player::AbRepeat;
        struct Demo { snapshot:Snapshot, glow:ImageId, cover:ImageId, actions:Vec<MiniAction> }
        impl App for Demo {
            fn update(&mut self,ctx:&mut Context,_:&FrameInfo) {
                let cover=self.cover;
                if let Some(a)=face::draw(ctx,self.glow,&self.snapshot,&dress(ctx),&mut |ui,r,_|{ui.painter().image(r,0.,cover,UV,WHITE);true}) {
                    self.actions.push(a);
                    match a {
                        MiniAction::Toggle=>self.snapshot.playing=!self.snapshot.playing,
                        MiniAction::Volume(v)=>self.snapshot.volume=v,
                        MiniAction::Mute=>self.snapshot.volume=0.,
                        MiniAction::Seek(ms)=>self.snapshot.position_ms=self.snapshot.ab.seek_target(ms),
                        MiniAction::Ab(action)=>{self.snapshot.ab.apply(action,self.snapshot.position_ms,self.snapshot.duration_ms);},
                        _=>{},
                    }
                }
            }
        }
        i18n::set(i18n::Language::English);
        // 320 logical points at 100%, cover-first square at both scales, a thin bar and rectangle.
        for (w,h,dpi) in [(320,104,1.),(640,208,2.),(320,320,1.),(400,400,1.25),(640,640,2.),(472,148,1.),(944,296,2.)] {
            let mut host=Headless::new(w,h,dpi).unwrap();
            host.ctx.theme.dark=true;
            host.ctx.theme.glass_tint=0.22;
            host.ctx.theme.thick.blur=32.;
            host.ctx.theme.regular.blur=24.;
            host.ctx.set_accessibility(true);
            let glow=super::glow(&mut host.ctx);
            // Original, synthetic album art: distant mountains at sunset
            // and a night road. No provider image, stream or account.
            let mut pixels=Vec::with_capacity(256*256*4);
            for y in 0..256_i32 {for x in 0..256_i32 {
                let yf=y as f32/256.;
                let xf=x as f32/256.;
                let fade=(1.-((yf-0.51).abs()*2.).min(1.)).powi(3);
                let sun=((xf-0.52).powi(2)+(yf-0.39).powi(2)).sqrt()<0.20;
                let peak1=0.57-0.13*(xf*19.).sin().abs()-0.09*(xf*7.).sin().abs();
                let peak2=0.66-0.09*(xf*14.+1.).sin().abs();
                let (r,g,b)=if yf>0.68 {
                    let t=(yf-0.68)/0.32;
                    let road=(xf-0.51).abs()<(0.02+t*0.32);
                    let lane=(xf-0.51).abs()<0.003+t*0.009 &&
                        ((1./(t+0.08))*1.4).fract()>0.52;
                    if lane {(239,176,94)}
                    else if road {(30,38,47)}
                    else {(10,25,34)}
                }else if yf>peak2 {(13,35,48)}
                else if yf>peak1 {(42,47,61)}
                else if sun {(245,154,82)}
                else {((22.+155.*fade)as u8,(37.+40.*fade)as u8,(78.+10.*fade)as u8)};
                pixels.extend([r,g,b,255]);
            }}
            let cover=host.ctx.add_image(256,256,pixels);
            let mut app=Demo{glow,cover,actions:Vec::new(),snapshot:Snapshot {
                track_key:"synthetic:local:1".into(),
                title:"Night Drive — Extended Mix".into(),artist:"Synthetic local fixture".into(),
                playing:true,loading:false,has_track:true,can_toggle:true,can_previous:true,can_next:true,
                can_seek:true,can_volume:true,position_ms:42000,duration_ms:225000,volume:0.65,
                ab_available:true,ab:AbRepeat::Off,lyrics:LyricsPanel::default(),
                lyric_mode:LyricMode::Fill,lyric_offset:0,light_gap:Duration::ZERO,shortcuts:Default::default(),
            }};
            host.step(&mut app,0.05,&[E::Focus(true)]);
            for _ in 0..8 {host.step(&mut app,0.05,&[])}
            let click=|h:&mut Headless,a:&mut Demo,label:&str| {
                let n=h.ctx.access_nodes().iter().find(|n|n.label==label&&n.role==Role::Button)
                    .unwrap_or_else(||panic!("missing {label}"));
                assert!(!n.disabled,"disabled {label}");
                let p=n.rect.center();
                h.step(a,0.05,&[E::PointerMoved(p)]);
                h.step(a,0.05,&[E::PointerDown]);
                h.step(a,0.05,&[E::PointerUp]);
                h.step(a,0.05,&[]);
            };
            let drag=|h:&mut Headless,a:&mut Demo,label:&str,start:f32,end:f32| {
                let r=h.ctx.access_nodes().iter().find(|n|n.label==label&&n.role==Role::Slider)
                    .unwrap_or_else(||panic!("missing slider {label}")).rect;
                let p=|f:f32|vec2(r.left()+r.width()*f,r.center().y);
                h.step(a,0.05,&[E::PointerMoved(p(start))]);
                h.step(a,0.05,&[E::PointerDown]);
                h.step(a,0.05,&[E::PointerMoved(p(end))]);
                h.step(a,0.05,&[E::PointerUp]);
                h.step(a,0.05,&[]);
            };
            if let Some(dir)=std::env::var_os("RUSTIFY_MINI_SHOTS") {
                image::RgbaImage::from_raw(w,h,host.pixels()).unwrap()
                    .save(PathBuf::from(dir).join(format!("mini-cover-clean-{w}x{h}@{dpi}.png"))).unwrap();
            }
            if w==320 && h==320 {
                let restore=host.ctx.access_nodes().iter().find(|n|n.label=="Restore window").unwrap().id;
                // The keyboard wakes the controls up and reaches every one of them.
                for _ in 0..12 {
                    host.step(&mut app,0.05,&[E::Key(Key::Tab)]);
                    if host.ctx.shows_focus(restore) {break}
                }
                assert!(host.ctx.shows_focus(restore));
                host.step(&mut app,0.05,&[E::Key(Key::Enter)]);
                assert_eq!(app.actions.last(),Some(&MiniAction::Restore));
            }
            click(&mut host,&mut app,"Pause"); assert!(!app.snapshot.playing);
            click(&mut host,&mut app,"Play"); assert!(app.snapshot.playing);
            click(&mut host,&mut app,"Previous"); assert_eq!(app.actions.last(),Some(&MiniAction::Previous));
            click(&mut host,&mut app,"Next"); assert_eq!(app.actions.last(),Some(&MiniAction::Next));
            let speaks=host.ctx.access_nodes().iter().find(|n|n.label=="Mute  ·  M").map(|n|n.rect.center());
            if let Some(at)=speaks {
                host.step(&mut app,0.05,&[E::PointerMoved(at)]);
                for _ in 0..12 {host.step(&mut app,0.05,&[])}
                drag(&mut host,&mut app,"Volume",0.65,0.40);
                assert!((0.15..0.6).contains(&app.snapshot.volume),"volume {}",app.snapshot.volume);
            } else {
                let at=vec2(host.ctx.screen.width()*0.5,20.);
                host.step(&mut app,0.05,&[E::PointerMoved(at)]);
                host.step(&mut app,0.05,&[E::Scroll(vec2(0.,-112.))]);
                assert!(app.snapshot.volume<0.64,"wheel {}",app.snapshot.volume);
            }
            let loops=face::is_cover(host.ctx.screen);
            if loops {
                click(&mut host,&mut app,"Set loop start A");
                assert_eq!(app.snapshot.ab,AbRepeat::Start(42000));
            }
            drag(&mut host,&mut app,"Playback position",0.2,0.61);
            assert!(app.snapshot.position_ms>100000,"seek {}",app.snapshot.position_ms);
            if loops {
                click(&mut host,&mut app,"Set loop end B (at least 0.5 s after A)");
                assert!(app.snapshot.ab.bounds().is_some());
            }
            click(&mut host,&mut app,"Add to Liked Songs"); assert_eq!(app.actions.last(),Some(&MiniAction::Like));
            // Save settled controls and real rendered sample art. Nothing
            // touches native playback, provider traffic or credentials.
            host.step(&mut app,0.05,&[E::PointerLeft]);
            for _ in 0..22 {host.step(&mut app,0.05,&[])}
            if let Some(dir)=std::env::var_os("RUSTIFY_MINI_SHOTS") {
                image::RgbaImage::from_raw(w,h,host.pixels()).unwrap()
                    .save(PathBuf::from(dir).join(format!("mini-spotify-{w}x{h}@{dpi}.png"))).unwrap();
            }
            if speaks.is_some() {click(&mut host,&mut app,"Mute  ·  M"); assert_eq!(app.snapshot.volume,0.);}
            // Remote-style restrictions visibly disable controls and do not emit actions.
            app.snapshot.can_toggle=false;app.snapshot.can_previous=false;app.snapshot.can_next=false;
            app.snapshot.can_seek=false;app.snapshot.can_volume=false;app.snapshot.ab_available=false;
            host.step(&mut app,0.05,&[]);
            for label in ["Pause","Previous","Next","Playback position","Volume"] {
                if label=="Volume"&&speaks.is_none() {continue}
                assert!(host.ctx.access_nodes().iter().find(|n|n.label==label).unwrap().disabled,"{label}");
            }
            let before=app.actions.len();
            host.step(&mut app,0.05,&[E::Key(Key::Space)]);
            assert_eq!(app.actions.len(),before);
            click(&mut host,&mut app,"Restore window");assert_eq!(app.actions.last(),Some(&MiniAction::Restore));
            host.step(&mut app,0.05,&[E::Key(Key::Escape)]);
            assert_eq!(app.actions.last(),Some(&MiniAction::Restore));
        }
    }

    #[test]
    fn local_lrc_and_plain_lyrics_parse_without_fabricating_timing(){
        let timed=lyrics::parse_lrc(true,b"[ar:Metadata]\n[00:03.50][00:10.000]Second synthetic line\n[00:01]First original line\n[00:99]bad timestamp").unwrap();
        assert_eq!(timed.sync_type,"LINE_SYNCED");
        assert_eq!(timed.lines.iter().map(|l|l.start_ms).collect::<Vec<_>>(),vec![1000,3500,10000]);
        assert_eq!(crate::playback::active_line(&timed,4000),Some(1));
        let plain=lyrics::parse_lrc(false,b"Synthetic line A\nSynthetic line B").unwrap();
        assert_eq!(plain.sync_type,"UNSYNCED");
        assert!(crate::playback::active_line(&plain,5000).is_none());
        assert!(lyrics::parse_lrc(true,b"[ar:x]\n[00:99]bad").is_none());
        assert!(lyrics::parse_lrc(false,&vec![b'a';128*1024+1]).is_none());
    }

    #[test]
    fn explicit_local_lyrics_request_and_track_switch_discard_stale_content(){
        #[cfg(unix)]
        let tmp = std::env::temp_dir().canonicalize().unwrap();
        #[cfg(not(unix))]
        let tmp = std::env::temp_dir();
        let dir=tmp.join(format!("mini-lyrics-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&dir).unwrap();
        let first=dir.join("first.wav");let second=dir.join("second.wav");
        std::fs::write(&first,b"synthetic").unwrap();std::fs::write(&second,b"synthetic").unwrap();
        std::fs::write(first.with_extension("lrc"),b"[00:00]first synthetic lyrics").unwrap();
        std::fs::write(second.with_extension("lrc"),b"[00:00]second synthetic lyrics").unwrap();
        let mut cache=MiniLyricsCache::default();let mut ctx=Context::new();
        let before=cache.load_path(&mut ctx,Some(first.clone()));
        assert!(before.page.is_none()&&before.can_load&&!before.loading&&cache.worker.is_none());
        cache.request_path(Some(first.clone()));
        let until=Instant::now()+Duration::from_secs(3);
        let first_page=loop{
            let state=cache.load_path(&mut ctx,Some(first.clone()));
            if let Some(page)=state.page{break page;}
            assert!(Instant::now()<until,"local lyrics worker timeout");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(matches!(first_page.as_ref(),Page::Lyrics(l)if l.lines[0].words=="first synthetic lyrics"));
        let switched=cache.load_path(&mut ctx,Some(second.clone()));
        assert!(switched.page.is_none()&&switched.can_load&&!switched.loading&&cache.worker.is_none());
        cache.request_path(Some(second.clone()));
        let until=Instant::now()+Duration::from_secs(3);
        let second_page=loop{
            let state=cache.load_path(&mut ctx,Some(second.clone()));
            if let Some(page)=state.page{break page;}
            assert!(Instant::now()<until,"local lyrics worker timeout");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert!(matches!(second_page.as_ref(),Page::Lyrics(l)if l.lines[0].words=="second synthetic lyrics"));
        cache.clear();
        assert!(cache.page.is_none());
        let _=std::fs::remove_dir_all(dir);
    }

    #[test]
    #[ignore="requires Headless GPU; lyrics fixture contains original synthetic lines, no network"]
    fn mini_headless_lyrics_toggle_follow_and_empty(){
        use rust_glass::{headless::Headless,input::Event as E,accessibility::Role};
        struct Demo{snapshot:Snapshot,glow:ImageId,actions:Vec<MiniAction>}
        impl App for Demo{fn update(&mut self,ctx:&mut Context,_:&FrameInfo){
            if let Some(a)=face::draw(ctx,self.glow,&self.snapshot,&dress(ctx),&mut |ui,r,_|{default_art(ui,r);true}){
                self.actions.push(a);
                if a==MiniAction::Lyrics{self.snapshot.lyrics.open=!self.snapshot.lyrics.open;}
            }
        }}
        i18n::set(i18n::Language::English);
        for (w,h,dpi) in [(320,388,1.),(400,485,1.25),(640,776,2.),(472,388,1.),(944,776,2.)]{
            let mut host=Headless::new(w,h,dpi).unwrap();
            host.ctx.theme.dark=true;host.ctx.set_accessibility(true);
            let glow=super::glow(&mut host.ctx);
            let lines=b"[00:00]The room is quiet, the night is blue
[00:05]A little light moves through the air
[00:10]We follow the road past sleeping lights
[00:15]The morning waits beyond the hill
[00:20]A new day slowly starts";
            let page=Arc::new(Page::Lyrics(lyrics::parse_lrc(true,lines).unwrap()));
            let mut app=Demo{glow,actions:Vec::new(),snapshot:Snapshot{
                track_key:"synthetic:lyrics:1".into(),title:"Night Drive".into(),artist:"Original synthetic fixture".into(),
                playing:true,loading:false,has_track:true,can_toggle:true,can_previous:true,can_next:true,
                can_seek:true,can_volume:true,position_ms:1000,duration_ms:24000,volume:0.68,
                ab_available:false,ab:rustify_player::AbRepeat::Off,
                lyrics:LyricsPanel{page:Some(page),local:true,..Default::default()},
                lyric_mode:LyricMode::Fill,lyric_offset:0,light_gap:Duration::ZERO,shortcuts:Default::default(),
            }};
            host.step(&mut app,0.05,&[E::Focus(true)]);
            for _ in 0..5{host.step(&mut app,0.05,&[]);}
            let btn=host.ctx.access_nodes().iter().find(|n|n.role==Role::Button&&n.label=="Lyrics").unwrap().rect.center();
            host.step(&mut app,0.05,&[E::PointerMoved(btn)]);host.step(&mut app,0.05,&[E::PointerDown]);host.step(&mut app,0.05,&[E::PointerUp]);
            for _ in 0..15{host.step(&mut app,0.05,&[]);}
            assert!(app.snapshot.lyrics.open&&app.actions.contains(&MiniAction::Lyrics),"{w}x{h}: {:?}",app.actions);
            let selected=|h:&Headless,label:&str|h.ctx.access_nodes().iter().any(|n|n.label==label&&n.selected==Some(true));
            assert!(selected(&host,"The room is quiet, the night is blue"));
            app.snapshot.position_ms=11000;
            host.step(&mut app,0.05,&[E::PointerLeft]);
            for _ in 0..25{host.step(&mut app,0.05,&[]);}
            assert!(selected(&host,"We follow the road past sleeping lights"));
            assert!(!selected(&host,"The room is quiet, the night is blue"));
            if let Some(dir)=std::env::var_os("RUSTIFY_MINI_SHOTS"){
                image::RgbaImage::from_raw(w,h,host.pixels()).unwrap()
                    .save(PathBuf::from(dir).join(format!("mini-lyrics-{w}x{h}@{dpi}.png"))).unwrap();
            }
            app.snapshot.track_key="synthetic:lyrics:none".into();
            app.snapshot.lyrics.page=None;
            app.snapshot.lyrics.local=false;
            host.step(&mut app,0.05,&[]);
            assert!(host.ctx.access_nodes().iter().any(|n|n.label=="Lyrics unavailable"));
            assert!(!host.ctx.access_nodes().iter().any(|n|n.label=="We follow the road past sleeping lights"));
            host.step(&mut app,0.05,&[E::Key(Key::Escape)]);
            assert!(!app.snapshot.lyrics.open);
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "opens a temporary borderless Windows window"]
    fn mini_native_windows_restore() {
        use rust_glass::winit::{
            event_loop::EventLoop, platform::windows::EventLoopBuilderExtWindows,
        };
        let event_loop = EventLoop::builder().with_any_thread(true).build().unwrap();
        let attrs = Window::default_attributes().with_title("Rustify mini geometry test")
            .with_decorations(false).with_active(false)
            .with_inner_size(LogicalSize::new(900., 600.))
            .with_min_inner_size(LogicalSize::new(NORMAL_MIN_W, NORMAL_MIN_H));
        #[allow(deprecated)]
        let w = event_loop.create_window(attrs).unwrap();
        chrome::native_frame(&w, true);
        let mut mini = MiniWindow::default();
        let original = capture(&w);
        assert!(mini.enter(&w));
        let size = w.inner_size().to_logical::<f64>(w.scale_factor());
        assert!((size.width - MINI_W).abs() < 1. && (size.height - MINI_H).abs() < 1.);
        mini.toggle_lyrics(&w);
        mini.observe(&w);
        mini.exit(&w);
        assert_eq!(capture(&w), original);
    }

    /// Native X11/WM smoke (not the renderer test). Run only on a disposable
    /// Xvfb + EWMH window manager display, never on the user's desktop.
    #[cfg(target_os="linux")]
    #[test]
    #[ignore = "requires isolated X11 display and EWMH window manager"]
    fn mini_native_x11_restore_and_level() {
        use rust_glass::winit::{
            application::ApplicationHandler, event::WindowEvent,
            event_loop::{ActiveEventLoop, ControlFlow, EventLoop}, window::WindowId,
            platform::x11::EventLoopBuilderExtX11,
            raw_window_handle::{HasWindowHandle, RawWindowHandle},
        };
        assert_eq!(std::env::var("RUSTIFY_MINI_NATIVE_ISOLATED").as_deref(),Ok("1"));
        let above = |w:&Window| -> bool {
            let raw=w.window_handle().unwrap().as_raw();
            let id=match raw {
                RawWindowHandle::Xlib(h)=>h.window as u64,
                RawWindowHandle::Xcb(h)=>h.window.get() as u64,
                _=>panic!("not native X11")
            };
            let out=std::process::Command::new("xprop")
                .args(["-id",&format!("0x{id:x}"),"_NET_WM_STATE"])
                .output().unwrap();
            assert!(out.status.success(),"xprop failed");
            let props=String::from_utf8_lossy(&out.stdout);
            eprintln!("Native X11 properties: {props}");
            props.contains("_NET_WM_STATE_ABOVE")
        };
        struct Native<F> { window:Option<Window>, mini:MiniWindow, state:u8,
            since:Instant, original:Option<Placement>, above:F }
        impl<F:Fn(&Window)->bool> ApplicationHandler for Native<F> {
            fn resumed(&mut self,el:&ActiveEventLoop) {
                let attrs=Window::default_attributes().with_title("Rustify mini native QA")
                    .with_inner_size(LogicalSize::new(900.,600.))
                    .with_min_inner_size(LogicalSize::new(760.,540.))
                    .with_visible(true);
                let w=el.create_window(attrs).unwrap();
                w.set_outer_position(PhysicalPosition::new(120,90));
                self.window=Some(w);
                self.since=Instant::now();
            }
            fn window_event(&mut self,_:&ActiveEventLoop,_:WindowId,_:WindowEvent) {}
            fn about_to_wait(&mut self,el:&ActiveEventLoop) {
                let Some(w)=self.window.as_ref() else {return;};
                el.set_control_flow(ControlFlow::WaitUntil(Instant::now()+Duration::from_millis(80)));
                if self.since.elapsed()<Duration::from_millis(900) {return;}
                match self.state {
                    0=>{
                        let old=capture(w);
                        eprintln!("Native original: {old:?}");
                        self.original=Some(old);
                        self.mini.observe(w);
                        assert!(self.mini.enter(w));
                        self.state=1;self.since=Instant::now();
                    }
                    1=>{
                        let p=capture(w);
                        let scale=w.scale_factor();
                        eprintln!("Native mini: {p:?}; dpi {scale}");
                        assert!(self.mini.active());
                        assert!((f64::from(p.width)/scale-MINI_W).abs()<=4.);
                        assert!((f64::from(p.height)/scale-MINI_H).abs()<=4.);
                        assert!((self.above)(w),"window manager did not report always-on-top");
                        assert!(!w.is_maximized());
                        self.mini.exit(w);
                        self.state=2;self.since=Instant::now();
                    }
                    _=>{
                        let p=capture(w);
                        let old=self.original.unwrap();
                        eprintln!("Native restored: {p:?}");
                        assert!(!self.mini.active());
                        assert!(!(self.above)(w),"always-on-top still set after exit");
                        assert_eq!((p.width,p.height),(old.width,old.height));
                        assert!((p.x-old.x).abs()<=8 && (p.y-old.y).abs()<=8,"position {p:?} != {old:?}");
                        el.exit();
                    }
                }
            }
        }
        let mut builder=EventLoop::builder();
        builder.with_x11().with_any_thread(true);
        let el=builder.build().unwrap();
        let mut app=Native{window:None,mini:MiniWindow::default(),state:0,
            since:Instant::now(),original:None,above};
        el.run_app(&mut app).unwrap();
        assert_eq!(app.state,2);
    }

}
