//! The menu of the icon beside the clock: a small dark window with the song, the buttons of the player and
//! the way out. Windows draws the usual one in white and has no say in its shape.
//!
//! It is painted without the GPU, only when something in it changes, and is gone as soon as it closes.
use super::thumbnail;
use crate::i18n::tr;
use rust_glass::Icon;
use std::{cell::RefCell, time::Instant};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM},
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_DOWN, VK_ESCAPE, VK_LBUTTON, VK_LEFT, VK_RBUTTON, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP},
            WindowsAndMessaging::*,
        },
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Previous,
    Toggle,
    Next,
    Window,
    Quit,
}
/// In the order the arrow keys go.
const ALL: [Pick; 5] = [Pick::Previous, Pick::Toggle, Pick::Next, Pick::Window, Pick::Quit];

/// Its size in points, and the room around it for the shadow.
const SIZE: (f32, f32) = (244., 212.);
const AROUND: f32 = 26.;
const CORNER: f32 = 16.;
/// Seconds it takes to appear, and how far it rises meanwhile.
const COMES: f32 = 0.13;
const RISES: f32 = 7.;
const TIMER: usize = 1;

/// All that can be seen of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    /// The song, or nothing.
    pub song: String,
    pub playing: bool,
    /// Whether the window of the app is in sight.
    pub shown: bool,
    pub over: Option<Pick>,
    pub down: bool,
}

fn place(pick: Pick) -> [f32; 4] {
    let (mid, w) = (SIZE.0 * 0.5, SIZE.0 - 16.);
    match pick {
        Pick::Previous => [mid - 78., 70., 40., 40.],
        Pick::Toggle => [mid - 21., 69., 42., 42.],
        Pick::Next => [mid + 38., 70., 40., 40.],
        Pick::Window => [8., 129., w, 36.],
        Pick::Quit => [8., 167., w, 36.],
    }
}
/// What lies at this place, in points from the corner of the menu.
pub fn at(x: f32, y: f32) -> Option<Pick> {
    ALL.into_iter().find(|p| {
        let [l, t, w, h] = place(*p);
        x >= l && x < l + w && y >= t && y < t + h
    })
}

/// Pixels with their opacity multiplied in, blue first, as Windows wants them.
pub struct Sheet {
    pub size: (i32, i32),
    pub px: Vec<u8>,
    k: f32,
}
impl Sheet {
    fn blend(&mut self, i: usize, [r, g, b]: [f32; 3], a: f32) {
        let px = &mut self.px[i * 4..i * 4 + 4];
        for (to, c) in px.iter_mut().zip([b, g, r, 255.]) {
            *to = (*to as f32 * (1. - a) + c * a).round() as u8
        }
    }
    /// Fills a rounded rectangle, or draws its edge `line` points wide. `soft` blurs it.
    fn round(&mut self, [x, y, w, h]: [f32; 4], corner: f32, color: [f32; 3], alpha: f32, line: f32, soft: f32) {
        let k = self.k;
        let [x, y, w, h, corner, line] = [(AROUND + x) * k, (AROUND + y) * k, w * k, h * k, corner * k, line * k];
        let edge = (soft * k).max(1.);
        let (from, to) = (|v: f32| (v - edge).floor().max(0.) as i32, |v: f32, most: i32| ((v + edge).ceil() as i32).min(most));
        let (cx, cy) = (x + w * 0.5, y + h * 0.5);
        for py in from(y)..to(y + h, self.size.1) {
            for px in from(x)..to(x + w, self.size.0) {
                let (dx, dy) = ((px as f32 + 0.5 - cx).abs() - w * 0.5 + corner, (py as f32 + 0.5 - cy).abs() - h * 0.5 + corner);
                let far = dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - corner;
                let far = if line > 0. { (far + line * 0.5).abs() - line * 0.5 } else { far };
                let seen = (0.5 - far / edge).clamp(0., 1.);
                let seen = if soft > 0. { seen * seen * (3. - 2. * seen) } else { seen };
                if seen > 0. {
                    self.blend((py * self.size.0 + px) as usize, color, alpha * seen)
                }
            }
        }
    }
    fn icon(&mut self, icon: Icon, x: f32, y: f32, size: f32, color: [f32; 3], alpha: f32) {
        let n = (size * self.k).round().max(1.) as i32;
        let (mask, ..) = icon.rasterize(n as u32);
        let (left, top) = (((AROUND + x) * self.k - n as f32 * 0.5).round() as i32, ((AROUND + y) * self.k - n as f32 * 0.5).round() as i32);
        for py in 0..n {
            for px in 0..n {
                let a = mask[(py * n + px) as usize];
                if a > 0 {
                    self.blend(((py + top) * self.size.0 + px + left) as usize, color, alpha * a as f32 / 255.)
                }
            }
        }
    }
    fn logo(&mut self, x: f32, y: f32, size: f32) {
        let n = (size * self.k).round() as u32;
        let from = crate::icons::chosen().picture(n.max(32));
        let Some(img) = image::RgbaImage::from_raw(from.width, from.height, from.rgba) else { return };
        let img = image::imageops::resize(&img, n, n, image::imageops::FilterType::CatmullRom);
        let (left, top) = (((AROUND + x) * self.k).round() as u32, ((AROUND + y) * self.k).round() as u32);
        for (px, py, c) in img.enumerate_pixels() {
            let [r, g, b, a] = c.0.map(f32::from);
            self.blend(((py + top) * self.size.0 as u32 + px + left) as usize, [r, g, b], a / 255.)
        }
    }
    /// One line of words that ends in dots where it is too long.
    fn text(&mut self, s: &str, [x, y, w, h]: [f32; 4], size: f32, bold: bool, color: [f32; 3], alpha: f32) {
        let k = self.k;
        let (wide, high) = ((w * k) as i32, (h * k) as i32);
        let (left, top) = (((AROUND + x) * k).round() as i32, ((AROUND + y) * k).round() as i32);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: wide,
                biHeight: -high,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut words: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            let Ok(map) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(dc);
                return;
            };
            let name = if bold { w!("Segoe UI Semibold") } else { w!("Segoe UI") };
            let weight = if bold { 600 } else { 400 };
            let font = CreateFontW(-(size * k).round() as i32, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, name);
            let old = (SelectObject(dc, map.into()), SelectObject(dc, font.into()));
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0xffffff));
            let mut area = RECT { left: 0, top: 0, right: wide, bottom: high };
            DrawTextW(dc, &mut words, &mut area, DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX);
            let _ = GdiFlush();
            let seen = std::slice::from_raw_parts(bits as *const u8, (wide * high * 4) as usize);
            for py in 0..high {
                for px in 0..wide {
                    let a = seen[((py * wide + px) * 4 + 1) as usize];
                    if a > 0 {
                        self.blend(((py + top) * self.size.0 + px + left) as usize, color, alpha * a as f32 / 255.)
                    }
                }
            }
            SelectObject(dc, old.0);
            SelectObject(dc, old.1);
            let _ = DeleteObject(font.into());
            let _ = DeleteObject(map.into());
            let _ = DeleteDC(dc);
        }
    }
}

const WHITE: [f32; 3] = [255.; 3];

/// Paints the menu, `k` pixels for a point.
pub fn paint(face: &Face, k: f32) -> Sheet {
    let size = (((SIZE.0 + 2. * AROUND) * k).ceil() as i32, ((SIZE.1 + 2. * AROUND) * k).ceil() as i32);
    let mut s = Sheet { size, px: vec![0; (size.0 * size.1 * 4) as usize], k };
    let all = [0., 0., SIZE.0, SIZE.1];
    s.round([5., 11., SIZE.0 - 10., SIZE.1 - 10.], CORNER, [0.; 3], 0.5, 0., 26.);
    s.round(all, CORNER, [15., 15., 18.], 1., 0., 0.);
    s.round(all, CORNER, WHITE, 0.11, 1., 0.);

    s.logo(16., 16., 34.);
    let words = |y: f32, h: f32| [60., y, SIZE.0 - 76., h];
    s.text("Rustify", words(14., 20.), 14., true, WHITE, 1.);
    s.text(if face.song.is_empty() { "Nacre Patcher" } else { &face.song }, words(33., 18.), 12., false, WHITE, 0.6);

    let lit = |p: Pick| if face.over != Some(p) { 0. } else if face.down { 1.5 } else { 1. };
    for (p, icon) in [(Pick::Previous, Icon::Backward), (Pick::Next, Icon::Forward)] {
        let b = place(p);
        s.round(b, 20., WHITE, 0.09 * lit(p), 0., 0.);
        s.icon(icon, b[0] + 20., b[1] + 20., 21., WHITE, 0.72 + 0.18 * lit(p))
    }
    let [x, y, z, _] = place(Pick::Toggle);
    let less = 1.5 * (lit(Pick::Toggle) - 1.).max(0.) * 2.;
    s.round([x + less, y + less, z - 2. * less, z - 2. * less], z * 0.5, WHITE, if lit(Pick::Toggle) > 0. { 1. } else { 0.92 }, 0., 0.);
    s.icon(if face.playing { Icon::Pause } else { Icon::Play }, x + z * 0.5, y + z * 0.5, 22., [15., 15., 18.], 1.);

    s.round([16., 120., SIZE.0 - 32., 1.], 0.5, WHITE, 0.09, 0., 0.);
    let show = if face.shown { (Icon::EyeOff, tr("Hide Rustify")) } else { (Icon::Open, tr("Show Rustify")) };
    for (p, (icon, label)) in [(Pick::Window, show), (Pick::Quit, (Icon::Close, tr("Quit Rustify")))] {
        let (b, on) = (place(p), lit(p));
        let color = if p == Pick::Quit && on > 0. { [255., 122., 122.] } else { WHITE };
        s.round(b, 10., color, 0.085 * on, 0., 0.);
        s.icon(icon, b[0] + 21., b[1] + 18., 17., color, 0.7 + 0.2 * on.min(1.));
        s.text(label, [b[0] + 42., b[1], b[2] - 52., b[3]], 14., false, color, 0.92)
    }
    s
}

// ----- the window -----

struct Menu {
    window: HWND,
    /// Where its picture goes, with the room for the shadow.
    corner: (i32, i32),
    k: f32,
    face: Face,
    sheet: Sheet,
    since: Instant,
    done: fn(Pick),
}
thread_local! {
    static OPEN: RefCell<Option<Menu>> = const { RefCell::new(None) };
}

impl Menu {
    /// How much of it is there already.
    fn come(&self) -> f32 {
        if thumbnail::is_still() {
            return 1.;
        }
        let t = (self.since.elapsed().as_secs_f32() / COMES).min(1.);
        1. - (1. - t).powi(3)
    }
    fn show(&self) {
        let t = self.come();
        let rise = ((1. - t) * RISES * self.k).round() as i32;
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: (t * 255.) as u8, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        let (w, h) = self.sheet.size;
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut bits = std::ptr::null_mut();
            if let Ok(map) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                std::ptr::copy_nonoverlapping(self.sheet.px.as_ptr(), bits as *mut u8, self.sheet.px.len());
                let old = SelectObject(dc, map.into());
                let to = POINT { x: self.corner.0, y: self.corner.1 + rise };
                let _ = UpdateLayeredWindow(self.window, None, Some(&to), Some(&SIZE_OF(w, h)), Some(dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
                SelectObject(dc, old);
                let _ = DeleteObject(map.into());
            }
            let _ = DeleteDC(dc);
        }
    }
    fn set(&mut self, face: Face) {
        if face != self.face {
            self.face = face;
            self.sheet = paint(&self.face, self.k);
            self.show()
        }
    }
    fn under(&self, lp: LPARAM) -> Option<Pick> {
        let (x, y) = (lp.0 as i16 as f32, (lp.0 >> 16) as i16 as f32);
        at(x / self.k - AROUND, y / self.k - AROUND)
    }
}
#[allow(non_snake_case)]
fn SIZE_OF(cx: i32, cy: i32) -> SIZE {
    SIZE { cx, cy }
}

/// Changes what is seen, if it is open.
pub fn update(change: impl FnOnce(&mut Face)) {
    OPEN.with(|open| {
        if let Some(menu) = open.borrow_mut().as_mut() {
            let mut face = menu.face.clone();
            change(&mut face);
            menu.set(face)
        }
    })
}
pub fn close() {
    // The window asks for its state while it goes.
    let menu = OPEN.with(|open| open.borrow_mut().take());
    if let Some(menu) = menu {
        let _ = unsafe { DestroyWindow(menu.window) };
    }
}
fn chosen(pick: Pick) {
    let done = OPEN.with(|open| open.borrow().as_ref().map(|m| m.done));
    // The buttons of the player stay for the next song.
    if matches!(pick, Pick::Window | Pick::Quit) {
        close()
    }
    if let Some(done) = done {
        done(pick)
    }
}

unsafe extern "system" fn proc(window: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEMOVE | WM_LBUTTONDOWN => {
            OPEN.with(|open| {
                if let Some(menu) = open.borrow_mut().as_mut() {
                    let face = Face { over: menu.under(lp), down: wp.0 & 1 != 0, ..menu.face.clone() };
                    menu.set(face)
                }
            });
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let pick = OPEN.with(|open| open.borrow().as_ref().and_then(|m| m.under(lp)));
            update(|f| f.down = false);
            if let Some(pick) = pick {
                chosen(pick)
            }
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let key = wp.0 as u16;
            let over = OPEN.with(|open| open.borrow().as_ref().and_then(|m| m.face.over));
            let n = over.and_then(|p| ALL.iter().position(|a| *a == p));
            if key == VK_ESCAPE.0 {
                close()
            } else if key == VK_DOWN.0 || key == VK_RIGHT.0 || key == VK_TAB.0 {
                update(|f| f.over = Some(ALL[n.map_or(0, |n| (n + 1) % ALL.len())]))
            } else if key == VK_UP.0 || key == VK_LEFT.0 {
                update(|f| f.over = Some(ALL[n.map_or(ALL.len() - 1, |n| (n + ALL.len() - 1) % ALL.len())]))
            } else if let Some(pick) = over.filter(|_| key == VK_RETURN.0 || key == VK_SPACE.0) {
                chosen(pick)
            }
            return LRESULT(0);
        }
        WM_ACTIVATE if wp.0 & 0xffff == WA_INACTIVE as usize => {
            close();
            return LRESULT(0);
        }
        WM_TIMER => {
            let mut point = POINT::default();
            let _ = GetCursorPos(&mut point);
            let inside = WindowFromPoint(point) == window;
            // Where Windows did not hand the keyboard over, a click elsewhere says nothing to this window.
            if !inside && [VK_LBUTTON, VK_RBUTTON].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0) {
                close();
                return LRESULT(0);
            }
            let coming = OPEN.with(|open| {
                open.borrow_mut().as_mut().is_some_and(|menu| {
                    let coming = menu.since.elapsed().as_secs_f32() < COMES + 0.05;
                    if coming {
                        menu.show()
                    }
                    if !inside && menu.face.over.is_some() && menu.face.down {
                        menu.face.down = false
                    }
                    coming
                })
            });
            if !coming {
                SetTimer(Some(window), TIMER, 60, None);
            }
            return LRESULT(0);
        }
        _ => (),
    }
    DefWindowProcW(window, msg, wp, lp)
}

/// Opens the menu above `point`, or below where there is no room. `done` hears what was picked.
pub fn open(point: (i32, i32), face: Face, done: fn(Pick)) -> bool {
    close();
    let point = POINT { x: point.0, y: point.1 };
    unsafe {
        let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut info);
        let (mut dpi, mut same) = (96, 96);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
        let k = dpi as f32 / 96.;
        let px = |v: f32| (v * k).round() as i32;
        let (w, h, free) = (px(SIZE.0), px(SIZE.1), info.rcWork);
        let x = (point.x - w / 2).min(free.right - w - px(8.)).max(free.left + px(8.));
        let above = (point.y - px(10.)).min(free.bottom - px(8.)) - h;
        let y = if above < free.top + px(8.) { point.y + px(10.) } else { above };
        let corner = (x - px(AROUND), y - px(AROUND));

        let Ok(module) = GetModuleHandleW(None) else { return false };
        let name = w!("Rustify.Tray.Menu");
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: module.into(),
            lpszClassName: name,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        // The second time it is there already.
        RegisterClassW(&class);
        let sheet = paint(&face, k);
        let (w, h) = sheet.size;
        let style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
        let Ok(window) = CreateWindowExW(style, name, PCWSTR::null(), WS_POPUP, corner.0, corner.1, w, h, None, None, Some(module.into()), None) else {
            return false;
        };
        let menu = Menu { window, corner, k, face, sheet, since: Instant::now(), done };
        menu.show();
        OPEN.with(|open| *open.borrow_mut() = Some(menu));
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        let _ = SetForegroundWindow(window);
        SetTimer(Some(window), TIMER, 10, None);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face() -> Face {
        Face { song: "Midnight Harbour — The Low Rooms".into(), playing: true, shown: false, over: None, down: false }
    }

    #[test]
    fn every_part_can_be_hit_and_none_covers_another() {
        for p in ALL {
            let [x, y, w, h] = place(p);
            assert_eq!(at(x + w * 0.5, y + h * 0.5), Some(p));
            assert!(x >= 8. && y >= 8. && x + w <= SIZE.0 - 7. && y + h <= SIZE.1 - 7., "{p:?}");
            for q in ALL.into_iter().filter(|q| *q != p) {
                let [a, b, c, d] = place(q);
                assert!(x + w <= a || a + c <= x || y + h <= b || b + d <= y, "{p:?} {q:?}")
            }
        }
        assert_eq!(at(2., 2.), None);
    }

    #[test]
    fn it_is_dark_with_round_corners() {
        let s = paint(&face(), 1.5);
        let px = |x: f32, y: f32| {
            let i = (((y + AROUND) * 1.5) as i32 * s.size.0 + ((x + AROUND) * 1.5) as i32) as usize * 4;
            [s.px[i], s.px[i + 1], s.px[i + 2], s.px[i + 3]]
        };
        assert!(px(1., 1.)[3] < 200, "the corner is round");
        let ground = px(SIZE.0 * 0.5, 6.);
        assert!(ground[3] == 255 && ground[0] < 30);
        assert!(px(SIZE.0 * 0.5 - 15., 90.)[1] > 200, "the play button is white");
        // What is multiplied in can never be more than the opacity.
        assert!(s.px.chunks_exact(4).all(|p| p[0].max(p[1]).max(p[2]) <= p[3].saturating_add(1)));
    }

    /// Far outside of every screen, so nobody sees it.
    #[test]
    #[ignore = "opens the real window of the menu, outside of the screen"]
    fn the_window_answers_and_closes() {
        thread_local!(static HEARD: RefCell<Vec<Pick>> = const { RefCell::new(Vec::new()) });
        assert!(open((0, 0), face(), |p| HEARD.with(|h| h.borrow_mut().push(p))));
        let (window, k) = OPEN.with(|o| {
            let mut o = o.borrow_mut();
            let m = o.as_mut().unwrap();
            m.corner = (-20_000, -20_000);
            m.show();
            (m.window, m.k)
        });
        let click = |p: Pick| {
            let [x, y, w, h] = place(p);
            let (x, y) = (((x + w * 0.5 + AROUND) * k) as isize, ((y + h * 0.5 + AROUND) * k) as isize);
            for msg in [WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP] {
                unsafe { SendMessageW(window, msg, Some(WPARAM(0)), Some(LPARAM(y << 16 | x))) };
            }
        };
        click(Pick::Next);
        update(|f| f.playing = false);
        click(Pick::Toggle);
        assert!(OPEN.with(|o| o.borrow().is_some()), "it stays for the player");
        click(Pick::Window);
        assert!(OPEN.with(|o| o.borrow().is_none()));
        assert!(!unsafe { IsWindow(Some(window)) }.as_bool());
        assert_eq!(HEARD.take(), [Pick::Next, Pick::Toggle, Pick::Window]);
    }

    #[test]
    #[ignore = "draws the menu into RUSTIFY_DEMO_DIR"]
    fn menu_pictures() {
        let dir = std::path::PathBuf::from(std::env::var_os("RUSTIFY_DEMO_DIR").expect("RUSTIFY_DEMO_DIR"));
        let faces = [
            face(),
            Face { over: Some(Pick::Window), ..face() },
            Face { over: Some(Pick::Quit), playing: false, song: String::new(), shown: true, ..face() },
            Face { over: Some(Pick::Next), song: "A Letter to the Tide That Never Came Back Home — Halden".into(), ..face() },
        ];
        for (n, f) in faces.iter().enumerate() {
            let s = paint(f, 1.5);
            let img = image::RgbaImage::from_fn(s.size.0 as u32, s.size.1 as u32, |x, y| {
                let i = ((y * s.size.0 as u32 + x) * 4) as usize;
                let a = 1. - s.px[i + 3] as f32 / 255.;
                let on = |c: u8, under: f32| (c as f32 + under * a) as u8;
                image::Rgba([on(s.px[i + 2], 96.), on(s.px[i + 1], 106.), on(s.px[i], 124.), 255])
            });
            img.save(dir.join(format!("62-tray-{n}.png"))).unwrap()
        }
    }
}
