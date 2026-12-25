//! The buttons below the small picture that Windows shows over the icon in the
//! taskbar: previous, play or pause, next and like.
use super::*;
use rust_glass::context::Waker;
use std::cell::RefCell;
use windows::{
    core::w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
        UI::{
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
};

/// What the buttons show.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Shown {
    pub song: bool,
    pub playing: bool,
    /// `None` where a song cannot be liked.
    pub liked: Option<bool>,
}

struct Bar {
    window: HWND,
    list: Option<ITaskbarList3>,
    /// Windows made the button in the taskbar, so it can take ours.
    ready: bool,
    added: bool,
    shown: Option<Shown>,
    icons: [HICON; 6],
    waker: Option<Waker>,
}
thread_local! {
    static BAR: RefCell<Option<Bar>> = const { RefCell::new(None) };
}

const FIRST: u32 = 0x4e50;
const SIDE: u32 = 40;
/// Previous, play, pause, next, heart and full heart.
const DRAWN: [&str; 6] = [
    r#"<path d="M27 11.5 14.5 20 27 28.5Z" fill="C" stroke="C" stroke-width="4" stroke-linejoin="round"/><path d="M10 11v18" stroke="C" stroke-width="3.6" stroke-linecap="round"/>"#,
    r#"<path d="M14.5 10.5 29 20 14.5 29.5Z" fill="C" stroke="C" stroke-width="5" stroke-linejoin="round"/>"#,
    r#"<path d="M14.5 11v18M25.5 11v18" stroke="C" stroke-width="6" stroke-linecap="round"/>"#,
    r#"<path d="M13 11.5 25.5 20 13 28.5Z" fill="C" stroke="C" stroke-width="4" stroke-linejoin="round"/><path d="M30 11v18" stroke="C" stroke-width="3.6" stroke-linecap="round"/>"#,
    r#"<path d="M20 31C13 26 8 21.500 8 16.300A6.300 6.300 0 0 1 20 13.500 6.300 6.300 0 0 1 32 16.300C32 21.500 27 26 20 31Z" fill="none" stroke="C" stroke-width="3" stroke-linejoin="round"/>"#,
    r#"<path d="M20 31C13 26 8 21.500 8 16.300A6.300 6.300 0 0 1 20 13.500 6.300 6.300 0 0 1 32 16.300C32 21.500 27 26 20 31Z" fill="C" stroke="C" stroke-width="3" stroke-linejoin="round"/>"#,
];

/// One picture in the color `ink`, as rows of RGBA that are not multiplied by
/// their alpha.
fn draw(n: usize, ink: &str) -> Option<Vec<u8>> {
    use resvg::{tiny_skia, usvg};
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40">{}</svg>"#, DRAWN[n].replace("\"C\"", &format!("\"{ink}\"")));
    let tree = usvg::Tree::from_str(&svg, &Default::default(), &Default::default()).ok()?;
    let mut map = tiny_skia::Pixmap::new(SIDE, SIDE)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(SIDE as f32 / 40., SIDE as f32 / 40.), &mut map.as_mut());
    Some(map.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    }).collect())
}

fn icon(rgba: &[u8]) -> Option<HICON> {
    let bgra: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
    let mask = vec![0u8; (SIDE * SIDE / 8) as usize];
    unsafe { CreateIcon(None, SIDE as i32, SIDE as i32, 1, 32, mask.as_ptr(), bgra.as_ptr()) }.ok()
}

/// Whether the taskbar is light.
fn light() -> bool {
    setup::install::CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_u32("SystemUsesLightTheme"))
        .is_ok_and(|v| v == 1)
}

/// Before the window is shown, so nothing is missed.
pub fn init(window: HWND) {
    let ink = if light() { "#1b1b1f" } else { "#ffffff" };
    let icons = std::array::from_fn(|n| {
        let ink = if n == 5 { "#f0568c" } else { ink };
        draw(n, ink).and_then(|p| icon(&p)).unwrap_or_default()
    });
    let bar = Bar { window, list: None, ready: false, added: false, shown: None, icons, waker: None };
    BAR.with_borrow_mut(|b| *b = Some(bar));
    unsafe {
        let _ = SetWindowSubclass(window, Some(listen), 7, 0);
    }
}

/// What brings the app to look at a click right away.
pub fn wake_with(waker: Option<Waker>) {
    BAR.with_borrow_mut(|b| {
        if let Some(b) = b {
            b.waker = waker
        }
    });
}

unsafe extern "system" fn listen(w: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, _: usize) -> LRESULT {
    thread_local! {
        static CREATED: u32 = unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) };
    }
    if msg == CREATED.with(|c| *c) && msg != 0 {
        // Also when the window comes back from the tray.
        let shown = BAR.with_borrow_mut(|b| {
            let b = b.as_mut()?;
            (b.ready, b.added) = (true, false);
            b.shown.take()
        });
        status(shown.unwrap_or_default());
    }
    if msg == WM_COMMAND && (wp.0 >> 16) as u32 == THBN_CLICKED {
        let command = match (wp.0 as u32 & 0xffff).wrapping_sub(FIRST) {
            0 => Some(tray::Command::Previous),
            1 => Some(tray::Command::Toggle),
            2 => Some(tray::Command::Next),
            3 => Some(tray::Command::Like),
            _ => None,
        };
        if let Some(c) = command {
            tray::request(c);
            BAR.with_borrow(|b| {
                if let Some(w) = b.as_ref().and_then(|b| b.waker.as_ref()) {
                    w.wake()
                }
            });
            return LRESULT(0);
        }
    }
    if msg == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(w, Some(listen), id);
    }
    DefSubclassProc(w, msg, wp, lp)
}

fn buttons(s: Shown, icons: &[HICON; 6]) -> [THUMBBUTTON; 4] {
    let one = |n: u32, icon: usize, tip: &str, on: bool| {
        let mut b = THUMBBUTTON {
            dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
            iId: FIRST + n,
            hIcon: icons[icon],
            dwFlags: if on { THBF_ENABLED } else { THBF_DISABLED },
            ..Default::default()
        };
        let mut words = [0u16; 260];
        for (to, c) in words.iter_mut().zip(tip.encode_utf16().take(259)) {
            *to = c;
        }
        b.szTip = words;
        b
    };
    let liked = s.liked == Some(true);
    [
        one(0, 0, tr("Previous"), s.song),
        one(1, if s.playing { 2 } else { 1 }, if s.playing { tr("Pause") } else { tr("Play") }, s.song),
        one(2, 3, tr("Next"), s.song),
        one(3, if liked { 5 } else { 4 }, if liked { tr("Remove from Liked Songs") } else { tr("Add to Liked Songs") }, s.liked.is_some()),
    ]
}

/// Brings the buttons up to date. Cheap when nothing changed.
///
/// A program that takes the place of the taskbar can keep Windows from taking
/// buttons at all. Then this tries again with the next change, not every frame.
pub fn status(s: Shown) {
    BAR.with_borrow_mut(|b| {
        let Some(b) = b.as_mut() else { return };
        if b.shown == Some(s) {
            return;
        }
        b.shown = Some(s);
        if !b.ready {
            return;
        }
        unsafe {
            if b.list.is_none() {
                b.list = CoCreateInstance::<_, ITaskbarList3>(&TaskbarList, None, CLSCTX_INPROC_SERVER)
                    .ok()
                    .filter(|l| l.HrInit().is_ok());
            }
            let Some(list) = &b.list else { return };
            let all = buttons(s, &b.icons);
            // A window that comes back from the tray may still have its old
            // buttons. Adding them again would leave those as they were.
            let fresh = !b.added && list.ThumbBarAddButtons(b.window, &all).is_ok();
            b.added = list.ThumbBarUpdateButtons(b.window, &all).is_ok() || fresh;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_button_has_a_picture() {
        for n in 0..DRAWN.len() {
            let p = draw(n, "#ffffff").unwrap();
            let seen = p.chunks_exact(4).filter(|p| p[3] > 200).count();
            assert!(seen > 90, "{n}: {seen}");
            assert!(p.chunks_exact(4).all(|p| p[3] < 200 || p[0] > 250));
        }
    }
    #[test]
    #[ignore = "puts a small window on the taskbar for some seconds"]
    fn a_real_taskbar_takes_the_buttons() {
        use windows::Win32::{System::Com::*, UI::WindowsAndMessaging::*};
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let style = WS_OVERLAPPEDWINDOW | WINDOW_STYLE(0x100);
            let w = CreateWindowExW(WS_EX_APPWINDOW, w!("Static"), w!("Rustify test"), style, 200, 200, 420, 260, None, None, None, None).unwrap();
            init(w);
            status(Shown { song: true, playing: true, liked: Some(false) });
            let _ = ShowWindow(w, SW_SHOWNOACTIVATE);
            let begun = std::time::Instant::now();
            let mut m = MSG::default();
            while begun.elapsed().as_secs_f32() < 3. {
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            // Without this mark the taskbar is one of another program.
            let own = FindWindowW(w!("Shell_TrayWnd"), None).is_ok_and(|t| !GetPropW(t, w!("TaskbandHWND")).is_invalid());
            if !own {
                println!("another program stands in for the taskbar, so it takes no buttons");
            }
            assert_eq!(BAR.with_borrow(|b| b.as_ref().unwrap().added), own);
            status(Shown { song: true, playing: false, liked: Some(true) });
            // What the taskbar sends for a click on the heart.
            SendMessageW(w, WM_COMMAND, Some(WPARAM(((THBN_CLICKED << 16) | (FIRST + 3)) as usize)), None);
            assert!(matches!(tray::next(), Some(tray::Command::Like)));
            DestroyWindow(w).unwrap();
        }
    }
    #[test]
    fn the_buttons_follow_the_song() {
        let icons: [HICON; 6] = std::array::from_fn(|n| HICON((n + 1) as _));
        let b = buttons(Shown { song: true, playing: true, liked: None }, &icons);
        assert_eq!((b[1].hIcon, b[3].dwFlags), (icons[2], THBF_DISABLED));
        let b = buttons(Shown { song: true, playing: false, liked: Some(true) }, &icons);
        assert_eq!((b[1].hIcon, b[3].hIcon, b[3].dwFlags), (icons[1], icons[5], THBF_ENABLED));
    }
}
