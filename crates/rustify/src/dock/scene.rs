//! Looks at what is behind the dock, for its glass. Reading the screen can
//! take longer than a frame, so this happens on a thread of its own, seldom
//! while nothing moves and not at all while the dock is away.
use super::window::{Surface, SCENE};
use std::{
    sync::{Arc, Condvar, Mutex},
    time::Duration,
};
use windows::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::PostMessageW};

/// What the dock wants to know.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Want {
    /// Left and top of the room of the dock on the screen, in pixels.
    pub origin: (i32, i32),
    /// Pixels of a cell, and cells of the whole room.
    pub step: usize,
    pub size: (usize, usize),
    /// The part that is needed, in cells: left, top, width and height.
    pub part: [usize; 4],
    /// Where the dock itself is in the picture, unless captures leave it out.
    pub hole: Option<[usize; 4]>,
    /// Milliseconds between two looks. 0 waits.
    pub every: u64,
}
pub struct Shot {
    pub want: Want,
    pub cells: Vec<[f32; 3]>,
}
#[derive(Default)]
struct Desk {
    want: Want,
    /// Counts the wishes, so a new one is served at once.
    turn: u64,
    quit: bool,
}
#[derive(Default)]
struct Shared {
    desk: Mutex<Desk>,
    bell: Condvar,
    shot: Mutex<Option<Shot>>,
}
/// Dropping it ends the thread.
pub struct Scene(Arc<Shared>);

impl Drop for Scene {
    fn drop(&mut self) {
        self.0.desk.lock().unwrap().quit = true;
        self.0.bell.notify_all();
    }
}
impl Scene {
    pub fn new(window: HWND) -> Self {
        let shared = Arc::new(Shared::default());
        let (work, window) = (shared.clone(), window.0 as isize);
        let _ = std::thread::Builder::new().name("nacre-scene".into()).stack_size(256 << 10).spawn(move || watch(&work, window));
        Self(shared)
    }
    pub fn want(&self, want: Want) {
        let mut d = self.0.desk.lock().unwrap();
        if d.want != want {
            d.want = want;
            d.turn += 1;
            self.0.bell.notify_all();
        }
    }
    pub fn take(&self) -> Option<Shot> {
        self.0.shot.lock().unwrap().take()
    }
}

fn watch(shared: &Shared, window: isize) {
    let mut picture: Option<Surface> = None;
    let mut last: Option<Shot> = None;
    // Looks in a row that saw nothing new.
    let mut still = 0;
    loop {
        let (want, turn) = {
            let mut d = shared.desk.lock().unwrap();
            while !d.quit && d.want.every == 0 {
                d = shared.bell.wait(d).unwrap();
            }
            if d.quit {
                return;
            }
            (d.want, d.turn)
        };
        if let Some(cells) = unsafe { look(&mut picture, &want) } {
            let same = last.as_ref().is_some_and(|l| {
                l.want == want
                    && l.cells.iter().zip(&cells).all(|(a, b)| (0..3).all(|k| (a[k] - b[k]).abs() < 2.5 / 255.))
            });
            if same {
                still += 1;
            } else {
                still = 0;
                last = Some(Shot { want, cells: cells.clone() });
                *shared.shot.lock().unwrap() = Some(Shot { want, cells });
                unsafe {
                    let _ = PostMessageW(Some(HWND(window as *mut _)), SCENE, WPARAM(0), LPARAM(0));
                }
            }
        }
        let wait = (want.every * if still > 6 { 3 } else { 1 }).min(500.max(want.every));
        let d = shared.desk.lock().unwrap();
        let _ = shared.bell.wait_timeout_while(d, Duration::from_millis(wait), |d| !d.quit && d.turn == turn);
    }
}

/// Reads the wanted part of the screen and makes it small.
unsafe fn look(picture: &mut Option<Surface>, want: &Want) -> Option<Vec<[f32; 3]>> {
    let [x, y, w, h] = want.part;
    let k = want.step;
    let size = (want.size.0 * k, want.size.1 * k);
    if picture.as_ref().is_none_or(|p| p.size != size) {
        *picture = Surface::new(size).ok();
    }
    let p = picture.as_ref()?;
    let screen = GetDC(None);
    let (left, top) = (want.origin.0 + (x * k) as i32, want.origin.1 + (y * k) as i32);
    let read = BitBlt(p.dc, 0, 0, (w * k) as i32, (h * k) as i32, Some(screen), left, top, SRCCOPY);
    ReleaseDC(None, screen);
    read.ok()?;
    let _ = GdiFlush();
    let row = size.0 * 4;
    let bits = std::slice::from_raw_parts(p.bits, row * size.1);
    let mut cells = Vec::with_capacity(w * h);
    let share = 1. / (255. * (k * k) as f32);
    for j in 0..h {
        for i in 0..w {
            let mut sum = [0u32; 3];
            for b in 0..k {
                let at = (j * k + b) * row + i * k * 4;
                for q in bits[at..at + k * 4].chunks_exact(4) {
                    sum[0] += q[2] as u32;
                    sum[1] += q[1] as u32;
                    sum[2] += q[0] as u32;
                }
            }
            cells.push(sum.map(|v| v as f32 * share));
        }
    }
    Some(cells)
}
