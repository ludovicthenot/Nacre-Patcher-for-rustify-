//! The window of the dock on Windows. It never takes the focus, its empty
//! places let clicks through, and it sleeps until there is something to draw.
use super::{face::*, scene::{Scene, Want}, *};
use rust_glass::{context::Cursor, input::Event as Input, liquid::Backdrop, overlay::{Overlay, Part}};
use std::{cell::RefCell, ffi::c_void};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::{Dwm::DwmFlush, Gdi::*},
        System::LibraryLoader::{GetProcAddress, LoadLibraryW},
        System::Threading::{
            CreateWaitableTimerExW, GetCurrentThread, SetThreadPriority, SetWaitableTimer, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, INFINITE,
            THREAD_PRIORITY_ABOVE_NORMAL, TIMER_ALL_ACCESS,
        },
        UI::{
            HiDpi::{GetDpiForWindow, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2},
            Input::KeyboardAndMouse::{
                RegisterHotKey, ReleaseCapture, SetCapture, TrackMouseEvent, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
                MOD_SHIFT, TME_LEAVE, TRACKMOUSEEVENT, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RIGHT, VIRTUAL_KEY, VK_SPACE, VK_UP,
            },
            WindowsAndMessaging::*,
        },
    },
};

/// Something new is in the link.
const NEWS: u32 = WM_APP + 1;
/// The glass has something else behind it.
pub const SCENE: u32 = WM_APP + 2;
const WM_MOUSELEAVE: u32 = 0x02A3;
const CLASS: PCWSTR = w!("NacreDock");
/// When frames were drawn, in milliseconds, and whether the dock was turning.
#[cfg(test)]
pub static FRAMES: Mutex<Vec<([f64; 4], bool)>> = Mutex::new(Vec::new());
/// Seconds the dock shows itself after it was switched on.
const GREET: f32 = 4.;

#[derive(Default)]
struct Inbox {
    events: Vec<Input>,
    /// The keys that open the dock were pressed.
    called: bool,
    /// Another window came to the front.
    lost: bool,
    keys: Vec<Press>,
    news: bool,
    scene: bool,
    tracking: bool,
    /// The left end of the window inside the room, in pixels.
    left: i32,
    ppp: f32,
    hand: bool,
}
thread_local! {
    static INBOX: RefCell<Inbox> = RefCell::default();
}

pub fn nudge(window: isize) {
    if window != 0 {
        unsafe { let _ = PostMessageW(Some(HWND(window as *mut c_void)), NEWS, WPARAM(0), LPARAM(0)); }
    }
}

pub fn spawn(link: Arc<Link>, greet: bool) {
    let run = move || {
        if let Err(e) = unsafe { run(link, greet) } {
            eprintln!("Nacre Dock: {e}");
        }
    };
    let _ = std::thread::Builder::new().name("nacre-dock".into()).spawn(run);
}

unsafe extern "system" fn answer(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = || {
        let (x, y) = (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32);
        INBOX.with_borrow(|i| vec2((x + i.left) as f32, y as f32) / i.ppp.max(0.1))
    };
    let push = |e: Input| INBOX.with_borrow_mut(|i| i.events.push(e));
    match msg {
        WM_MOUSEMOVE => {
            push(Input::PointerMoved(at()));
            if !INBOX.with_borrow_mut(|i| std::mem::replace(&mut i.tracking, true)) {
                let mut t = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                // A test moves a pointer that is somewhere else.
                if !cfg!(test) {
                    let _ = TrackMouseEvent(&mut t);
                }
            }
        }
        WM_MOUSELEAVE => {
            INBOX.with_borrow_mut(|i| i.tracking = false);
            push(Input::PointerLeft);
        }
        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            push(Input::PointerMoved(at()));
            push(Input::PointerDown);
        }
        WM_LBUTTONUP => {
            push(Input::PointerMoved(at()));
            push(Input::PointerUp);
            let _ = ReleaseCapture();
        }
        WM_MOUSEWHEEL => push(Input::Scroll(vec2(0., (wp.0 >> 16) as i16 as f32 / 120. * 56.))),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_HOTKEY => INBOX.with_borrow_mut(|i| i.called = true),
        WM_ACTIVATE if wp.0 & 0xffff == 0 => INBOX.with_borrow_mut(|i| i.lost = true),
        WM_KEYDOWN => {
            let held = lp.0 & (1 << 30) != 0;
            let key = match VIRTUAL_KEY(wp.0 as u16) {
                VK_UP => Some(Press::Volume(0.05)),
                VK_DOWN => Some(Press::Volume(-0.05)),
                _ if held => None,
                VK_SPACE => Some(Press::Toggle),
                VK_RIGHT => Some(Press::Next),
                VK_LEFT => Some(Press::Previous),
                VK_ESCAPE => Some(Press::Close),
                VIRTUAL_KEY(0x4C) => Some(Press::Like),
                _ => None,
            };
            INBOX.with_borrow_mut(|i| i.keys.extend(key));
        }
        WM_SETCURSOR => {
            let hand = INBOX.with_borrow(|i| i.hand);
            if let Ok(c) = LoadCursorW(None, if hand { IDC_HAND } else { IDC_ARROW }) {
                SetCursor(Some(c));
            }
            return LRESULT(1);
        }
        NEWS | WM_DISPLAYCHANGE | WM_DPICHANGED => INBOX.with_borrow_mut(|i| i.news = true),
        SCENE => INBOX.with_borrow_mut(|i| i.scene = true),
        // Only the app closes it.
        WM_CLOSE => (),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

/// The picture Windows shows.
pub struct Surface {
    pub dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    pub bits: *mut u8,
    pub size: (usize, usize),
}
impl Surface {
    pub unsafe fn new(size: (usize, usize)) -> windows::core::Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.0 as i32,
                biHeight: -(size.1 as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let dc = CreateCompatibleDC(None);
        let bitmap = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(b) => b,
            Err(e) => {
                let _ = DeleteDC(dc);
                return Err(e);
            }
        };
        let before = SelectObject(dc, bitmap.into());
        Ok(Self { dc, bitmap, before, bits: bits.cast(), size })
    }
    unsafe fn take(&mut self, from: &[u8], part: Part) {
        let row = self.size.0 * 4;
        let _ = GdiFlush();
        for y in part[1]..part[3] {
            let (a, b) = (y * row + part[0] * 4, y * row + part[2] * 4);
            std::ptr::copy_nonoverlapping(from[a..b].as_ptr(), self.bits.add(a), b - a);
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// A window in front that needs the place of the dock.
#[derive(PartialEq, Clone, Copy, Debug)]
enum Front {
    Free,
    /// A game fills the screen.
    Game,
    /// A film or a presentation fills the screen.
    Film,
    /// Rustify itself is below the dock and shows the song anyway.
    Own,
}

unsafe fn front(w: HWND, screen: RECT, pill: RECT) -> Front {
    let mut r = RECT::default();
    if w.is_invalid() || GetWindowRect(w, &mut r).is_err() {
        return Front::Free;
    }
    let mut process = 0;
    GetWindowThreadProcessId(w, Some(&mut process));
    if process == std::process::id() {
        let below = r.left < pill.right && r.right > pill.left && r.top < pill.bottom && r.bottom > pill.top;
        return if below { Front::Own } else { Front::Free };
    }
    let covers = r.left <= screen.left && r.top <= screen.top && r.right >= screen.right && r.bottom >= screen.bottom;
    // A window with a title bar is only maximized.
    let titled = GetWindowLongW(w, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
    if !covers || titled {
        return Front::Free;
    }
    let mut name = [0u16; 32];
    let n = GetClassNameW(w, &mut name).max(0) as usize;
    let desktop = ["Progman", "WorkerW", "XamlExplorerHostIslandWindow", "Shell_TrayWnd"];
    if desktop.contains(&String::from_utf16_lossy(&name[..n]).as_str()) {
        Front::Free
    } else if crate::instance::process_path(process).is_some_and(|p: std::path::PathBuf| shows_films(&p)) {
        Front::Film
    } else {
        Front::Game
    }
}

/// Whether a game fills one of the screens and is played.
pub fn game_ahead() -> bool {
    unsafe {
        let w = GetForegroundWindow();
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let known = GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut info).as_bool();
        known && matches!(front(w, info.rcMonitor, RECT::default()), Front::Game)
    }
}

/// Whether what this program shows on the full screen is to be watched. All
/// others are taken for games.
fn shows_films(exe: &std::path::Path) -> bool {
    const NAMES: [&str; 26] = [
        "chrome", "msedge", "firefox", "opera", "opera_gx", "brave", "vivaldi", "zen", "arc", "librewolf", "chromium", "iexplore",
        "vlc", "mpv", "mpvnet", "mpc-hc", "mpc-hc64", "mpc-be64", "potplayermini64", "wmplayer", "microsoft.media.player", "video.ui",
        "applicationframehost", "powerpnt", "plex", "stremio",
    ];
    exe.file_stem().and_then(|n| n.to_str()).is_some_and(|n| NAMES.contains(&n.to_ascii_lowercase().as_str()))
}

/// Where the pointer is, if it can be seen. Games hide it while they use it.
unsafe fn pointer() -> Option<POINT> {
    let mut c = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..Default::default() };
    (GetCursorInfo(&mut c).is_ok() && c.flags == CURSOR_SHOWING).then_some(c.ptScreenPos)
}

/// Waits for the next picture of the screen.
struct Pace(Option<unsafe extern "system" fn(u32, *const HANDLE, u32) -> u32>);
impl Pace {
    unsafe fn new() -> Self {
        // Windows 11 has a clock for this. Waiting for the desktop itself to be
        // drawn, as before, takes several pictures when it is busy.
        let clock = LoadLibraryW(w!("dcomp.dll"))
            .ok()
            .and_then(|m| GetProcAddress(m, windows::core::s!("DCompositionWaitForCompositorClock")));
        Self(clock.map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(u32, *const HANDLE, u32) -> u32>(f)))
    }
    unsafe fn wait(&self) {
        // 0 is the clock, more is the time that ran out.
        let ticked = self.0.is_some_and(|f| f(0, std::ptr::null(), 40) == 0);
        if !ticked && DwmFlush().is_err() {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// The window that had the keyboard and the mouse before the keys opened the
/// dock.
#[derive(Clone, Copy)]
struct Guest {
    window: HWND,
    pointer: POINT,
}
impl Guest {
    /// Brings the dock to the front. A game lets go of the mouse then, as it
    /// does for every other window.
    unsafe fn welcome(dock: HWND, at: POINT) -> Self {
        let mut pointer = POINT::default();
        let _ = GetCursorPos(&mut pointer);
        let guest = Self { window: GetForegroundWindow(), pointer };
        let _ = ShowWindow(dock, SW_SHOWNOACTIVATE);
        let _ = SetForegroundWindow(dock);
        let _ = ClipCursor(None);
        let _ = SetCursorPos(at.x, at.y);
        guest
    }
    /// Gives everything back, unless the person went on to something else.
    unsafe fn farewell(self, dock: HWND) {
        if GetForegroundWindow() == dock && IsWindow(Some(self.window)).as_bool() {
            let _ = SetForegroundWindow(self.window);
            let _ = SetCursorPos(self.pointer.x, self.pointer.y);
        }
    }
}

struct Timer(HANDLE);
impl Drop for Timer {
    fn drop(&mut self) {
        unsafe { let _ = CloseHandle(self.0); }
    }
}

unsafe fn run(link: Arc<Link>, greet: bool) -> windows::core::Result<()> {
    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    // It has little to do, but that has to be ready in time.
    let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
    let class = WNDCLASSW { lpfnWndProc: Some(answer), lpszClassName: CLASS, ..Default::default() };
    // Fails harmlessly when the dock was open before.
    RegisterClassW(&class);
    let style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let hwnd = CreateWindowExW(style, CLASS, w!("Nacre Dock"), WS_POPUP, 0, 0, 1, 1, None, None, None, None)?;
    link.window.store(hwnd.0 as isize, Ordering::Release);
    let timer = Timer(CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0)?);

    let pace = Pace::new();
    let mut host = Overlay::new();
    let mut face = Face::new(link.clone(), &mut host.ctx);
    let mut surface: Option<Surface> = None;
    let mut scene: Option<Scene> = None;
    let mut screen = RECT::default();
    let start = Instant::now();
    let mut due = Some(start);
    let mut watch = start;
    // When something last came from a hand or the player.
    let mut stirred = start;
    let mut first = true;
    let mut shown: Option<[i32; 4]> = None;
    let mut stood = 0;
    let mut captured = None;
    let mut touching = 0;
    let mut place = Front::Free;
    let mut raised = start;
    let mut through = false;
    let mut guest: Option<Guest> = None;
    let mut keys = None;
    let mut greeting = greet.then(|| start + Duration::from_secs_f32(GREET));
    INBOX.with_borrow_mut(|i| *i = Inbox { news: true, events: vec![Input::Focus(true)], ..Default::default() });
    loop {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if link.quit.load(Ordering::Acquire) {
            link.window.store(0, Ordering::Release);
            if let Some(g) = guest.take() {
                g.farewell(hwnd);
            }
            let _ = DestroyWindow(hwnd);
            return Ok(());
        }
        let (news, events) = INBOX.with_borrow_mut(|i| (std::mem::take(&mut i.news), std::mem::take(&mut i.events)));
        let seen = INBOX.with_borrow_mut(|i| std::mem::take(&mut i.scene));
        if news {
            let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(monitor, &mut info).as_bool() && info.rcMonitor != screen {
                screen = info.rcMonitor;
                // Moves it to that screen first, so its scale is the right one.
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), screen.left, screen.top, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                shown = None;
            }
        }
        let options = link.state.lock().unwrap().options.sound();
        let ppp = GetDpiForWindow(hwnd).max(96) as f32 / 96. * options.size;
        let size = ((ROOM.x * ppp).round() as usize, (ROOM.y * ppp).round() as usize);
        if surface.as_ref().is_none_or(|s| s.size != size) {
            surface = Some(Surface::new(size)?);
            link.side.store((COVER * ppp).round() as u32, Ordering::Relaxed);
            INBOX.with_borrow_mut(|i| i.ppp = ppp);
            shown = None;
        }
        // Tests stay out of the way of a dock that is in use.
        let aside = if cfg!(test) { size.0 as i32 + 60 } else { 0 };
        let spare = screen.right - screen.left - size.0 as i32;
        let beside = ((12. * ppp) as i32).min(spare / 2);
        let left = screen.left - aside
            + match options.place {
                LEFT => beside,
                RIGHT => spare - beside,
                _ => spare / 2,
            };
        let middle = left + aside + size.0 as i32 / 2;
        if left != stood {
            stood = left;
            shown = None;
            // What is behind it is another place now.
            scene = None;
        }
        let now = Instant::now();

        if now >= watch || news {
            if captured != Some(options.captured) {
                captured = Some(options.captured);
                let mode = if options.captured { WDA_NONE } else { WDA_EXCLUDEFROMCAPTURE };
                let _ = SetWindowDisplayAffinity(hwnd, mode);
            }
            let half = (110. * ppp) as i32;
            let pill = RECT { left: middle - half, right: middle + half, top: screen.top, bottom: screen.top + (30. * ppp) as i32 };
            // While the dock has the keyboard, what was in front before counts.
            let ahead = guest.map_or_else(|| GetForegroundWindow(), |g| g.window);
            place = front(ahead, screen, pill);
            greeting = greeting.filter(|t| now < *t);
            let tucked = match place {
                Front::Free => false,
                Front::Game => options.full == HIDE,
                Front::Film => options.full != STAY,
                Front::Own => greeting.is_none(),
            };
            let frozen = place == Front::Game && face.state.games;
            if frozen != face.frozen {
                face.frozen = frozen;
                due = Some(now);
            }
            if tucked != face.tucked {
                face.tucked = tucked;
                due = Some(now);
            }
            let full = matches!(place, Front::Game | Front::Film);
            let away = (tucked || place == Front::Game) && !face.open && face.state.song() && !(full && options.full == HIDE);
            if away {
                // The window is gone, or lets everything through to the game,
                // so the edge is looked at from here.
                let over = pointer().is_some_and(|p| p.y <= screen.top && p.x >= pill.left && p.x <= pill.right);
                touching = if over { touching + 1 } else { 0 };
                // In a full-screen app only a pointer that stays is meant.
                if touching >= if full { 3 } else { 1 } {
                    touching = 0;
                    face.touched = true;
                    due = Some(now);
                }
            } else {
                touching = 0;
            }
            // Games put themselves on top as well.
            if !tucked && shown.is_some() && !news && now >= raised + Duration::from_millis(700) {
                raised = now;
                let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, keep);
            }
            watch = now + Duration::from_millis(if away { 100 } else { 700 });
        }
        let (called, lost, pressed) =
            INBOX.with_borrow_mut(|i| (std::mem::take(&mut i.called), std::mem::take(&mut i.lost), std::mem::take(&mut i.keys)));
        if keys != Some(options.keys) {
            keys = Some(options.keys);
            let _ = UnregisterHotKey(Some(hwnd), 1);
            // Tests leave the keys of the person alone.
            if let Some((name, shift, alt, key)) = KEYS.get(options.keys).filter(|_| !cfg!(test)) {
                let with = |on: bool, m| if on { m } else { Default::default() };
                let mods = MOD_CONTROL | MOD_NOREPEAT | with(*shift, MOD_SHIFT) | with(*alt, MOD_ALT);
                if let Err(e) = RegisterHotKey(Some(hwnd), 1, mods, *key) {
                    eprintln!("Nacre Dock: {name} is in use elsewhere: {e}");
                }
            }
        }
        if called {
            face.call();
            if face.called {
                let middle = POINT { x: middle, y: screen.top + (70. * ppp) as i32 };
                guest.get_or_insert_with(|| Guest::welcome(hwnd, middle));
            }
            due = Some(now);
        } else if lost && guest.is_some() {
            face.key(Press::Close, host.ctx.time);
            due = Some(now);
        }
        for key in pressed {
            face.key(key, host.ctx.time);
            stirred = now;
            due = Some(now);
        }
        if seen {
            if let Some(shot) = scene.as_ref().and_then(Scene::take) {
                let w = shot.want;
                host.backdrop.see(w.size, w.step, w.part, &shot.cells, w.hole);
                due = Some(now);
            }
        }
        if news || !events.is_empty() {
            stirred = now;
        }
        if news || !events.is_empty() || first {
            due = Some(now);
        }

        if due.is_some_and(|t| t <= now) {
            first = false;
            #[cfg(test)]
            let mut laps = [start.elapsed().as_secs_f64() * 1e3; 4];
            let part = host.step(&mut face, size, ppp, start.elapsed().as_secs_f64(), &events);
            #[cfg(test)]
            { laps[1] = start.elapsed().as_secs_f64() * 1e3; }
            let hand = host.ctx.cursor != Cursor::Default;
            INBOX.with_borrow_mut(|i| i.hand = hand);
            let s = surface.as_mut().unwrap();
            if let Some(part) = part {
                s.take(host.pixels(), part);
            }
            match face.used {
                None => {
                    if shown.take().is_some() {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                        INBOX.with_borrow_mut(|i| i.tracking = false);
                    }
                }
                Some(_) => {
                    // Always the whole room: a window that changes its size
                    // costs frames, and clicks fall through what is empty.
                    let x = 0;
                    let crop = [0, 0, size.0 as i32, size.1 as i32];
                    let moved = shown != Some(crop);
                    if moved || part.is_some() {
                        // What changed, inside the window.
                        let dirty = part.map(|p| RECT {
                            left: (p[0] as i32 - x).max(0),
                            top: p[1] as i32,
                            right: (p[2] as i32).min(crop[2]) - x,
                            bottom: (p[3] as i32).min(crop[3]),
                        });
                        let at = POINT { x: left + x, y: screen.top };
                        let source = POINT { x, y: 0 };
                        let extent = SIZE { cx: crop[2] - x, cy: crop[3] };
                        let blend = BLENDFUNCTION {
                            BlendOp: AC_SRC_OVER as u8,
                            BlendFlags: 0,
                            SourceConstantAlpha: 255,
                            AlphaFormat: AC_SRC_ALPHA as u8,
                        };
                        let info = UPDATELAYEREDWINDOWINFO {
                            cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
                            hdcDst: HDC::default(),
                            pptDst: &at,
                            psize: &extent,
                            hdcSrc: s.dc,
                            pptSrc: &source,
                            crKey: COLORREF(0),
                            pblend: &blend,
                            dwFlags: ULW_ALPHA,
                            prcDirty: match &dirty {
                                Some(d) if !moved => d,
                                _ => std::ptr::null(),
                            },
                        };
                        INBOX.with_borrow_mut(|i| i.left = x);
                        let _ = UpdateLayeredWindowIndirect(hwnd, &info);
                        if shown.is_none() {
                            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                        }
                        shown = Some(crop);
                    }
                }
            }
            #[cfg(test)]
            {
                laps[2] = start.elapsed().as_secs_f64() * 1e3;
                FRAMES.lock().unwrap().push((laps, face.turning));
            }
            // The glass looks at the desktop while it can be seen. Reading the
            // screen would take time from a game, so over one the glass is dark.
            // Behind a picture nobody sees it.
            if place == Front::Game || face.covered {
                scene = None;
                if !host.backdrop.is_empty() {
                    host.backdrop.clear();
                    host.ctx.request_repaint();
                }
            } else if options.material == GLASS {
                let step = Backdrop::step_for(ppp);
                let cells = (size.0.div_ceil(step), size.1.div_ceil(step));
                let still = link.state.lock().unwrap().still;
                let want = if face.used.is_none() || face.turning && !host.backdrop.is_empty() {
                    // Reading the screen would hold up the pictures of an
                    // opening dock, and what it saw before is good enough.
                    Want::default()
                } else {
                    let cell = |v: f32, max: usize| ((v * ppp / step as f32).max(0.) as usize).min(max);
                    let r = face.hole.expand(1.);
                    let (x, y) = (cell(r.left(), cells.0), cell(r.top(), cells.1));
                    let hole = [x, y, cell(r.right(), cells.0 - 1) + 1 - x, cell(r.bottom(), cells.1 - 1) + 1 - y];
                    Want {
                        origin: (left, screen.top),
                        step,
                        size: cells,
                        // All of the room, so the glass is ready when it opens.
                        part: [0, 0, cells.0, cells.1],
                        hole: options.captured.then_some(hole),
                        every: if still { 400 } else if face.open { 40 } else { 140 },
                    }
                };
                scene.get_or_insert_with(|| Scene::new(hwnd)).want(want);
            } else if scene.take().is_some() {
                host.backdrop.clear();
            }
            if host.backdrop.moving() {
                let wait = if face.open { 1. / 60. } else { 1. / 30. };
                host.ctx.request_repaint_after(Duration::from_secs_f64(wait));
            }
            if !face.called {
                if let Some(g) = guest.take() {
                    g.farewell(hwnd);
                }
            }
            // Only the music moves an open dock that nobody touches, and that
            // needs no more than 60 pictures a second.
            let calm = face.open && !face.turning && !host.ctx.input.down && now >= stirred + Duration::from_millis(450);
            if host.ctx.wants_repaint() && calm {
                due = Some(now + Duration::from_micros(16_000));
            } else if host.ctx.wants_repaint() {
                due = Some(now);
                if link.state.lock().unwrap().still {
                    std::thread::sleep(Duration::from_millis(12));
                } else {
                    pace.wait();
                }
                continue;
            } else {
                due = host.ctx.repaint_deadline().map(|t| start + Duration::from_secs_f64(t.max(0.)));
            }
        }
        // At rest it is only something to look at in a game: the mouse goes
        // on to what is below.
        let pass = place == Front::Game && !face.open && guest.is_none();
        if pass != through {
            through = pass;
            let flag = if pass { WS_EX_TRANSPARENT } else { WINDOW_EX_STYLE(0) };
            SetWindowLongW(hwnd, GWL_EXSTYLE, (style | flag).0 as i32);
        }
        // Sleeps until the next picture, the next look around or a message.
        let next = due.map_or(watch, |d| d.min(watch)).saturating_duration_since(Instant::now());
        let ticks = -(next.as_nanos().max(100) as i64 / 100);
        let _ = SetWaitableTimer(timer.0, &ticks, 0, None, None, false);
        MsgWaitForMultipleObjectsEx(Some(&[timer.0]), INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
    }
}

#[cfg(test)]
#[test]
fn films_and_games_are_told_apart() {
    let films = |p: &str| shows_films(std::path::Path::new(p));
    assert!(films(r"C:\Program Files\Google\Chrome\Application\chrome.exe") && films(r"C:\VLC\VLC.EXE"));
    assert!(!films(r"C:\Program Files (x86)\Overwatch\_retail_\Overwatch.exe") && !films(r"D:\chrome\game.exe"));
}
