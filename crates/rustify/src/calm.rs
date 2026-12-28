//! How much the window may do right now. What nobody sees is not drawn, a game
//! gets the computer for itself, and a battery lasts longer.
use super::*;
use std::cell::Cell;

/// What can be seen of the window.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum View {
    /// It is used.
    #[default]
    Front,
    /// Another window is used, and at least a part of this one is in sight.
    Beside,
    /// Nothing of it can be seen.
    Covered,
}

/// Looks at the screen now and then, because looking costs time as well.
#[derive(Default)]
pub struct Calm {
    looked: Cell<Option<Instant>>,
    view: Cell<View>,
    game: Cell<bool>,
    asked: Cell<Option<Instant>>,
    battery: Cell<bool>,
    #[cfg(windows)]
    modest: Cell<bool>,
}
/// Seconds between two looks.
const LOOK: f32 = 0.3;
const ASK: f32 = 5.;
/// Frames of a window that is only seen beside the one in use, on a battery,
/// and in the energy saver.
pub const EASY: Duration = Duration::from_micros(33_333);
/// Frames of a window on another screen while a game is played.
pub const SLOW: Duration = Duration::from_millis(100);

impl Calm {
    /// Whether the computer runs on its battery.
    pub fn on_battery(&self) -> bool {
        if self.asked.get().is_none_or(|t| t.elapsed().as_secs_f32() > ASK) {
            self.asked.set(Some(Instant::now()));
            self.battery.set(on_battery());
        }
        self.battery.get()
    }
    pub fn view(&self) -> View {
        self.view.get()
    }
    pub fn game(&self) -> bool {
        self.game.get()
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use rust_glass::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::{
        Foundation::{HWND, POINT, RECT},
        System::{
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
            Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL, THREAD_PRIORITY_NORMAL},
        },
        UI::WindowsAndMessaging::*,
    };

    pub fn on_battery() -> bool {
        let mut s = SYSTEM_POWER_STATUS::default();
        unsafe { GetSystemPowerStatus(&mut s) }.is_ok() && s.ACLineStatus == 0
    }

    pub fn handle(w: &Window) -> Option<HWND> {
        match w.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(raw) => Some(HWND(raw.hwnd.get() as _)),
            _ => None,
        }
    }

    /// Whether any of a few points of the window can be seen.
    pub unsafe fn in_sight(w: HWND) -> bool {
        const SIDE: i32 = 6;
        let mut r = RECT::default();
        if GetWindowRect(w, &mut r).is_err() {
            return true;
        }
        let (wide, tall) = (r.right - r.left, r.bottom - r.top);
        for n in 0..SIDE * SIDE {
            let at = |low: i32, size: i32, i: i32| low + size * (2 * i + 1) / (2 * SIDE);
            let hit = WindowFromPoint(POINT { x: at(r.left, wide, n % SIDE), y: at(r.top, tall, n / SIDE) });
            if hit.is_invalid() {
                continue;
            }
            let top = GetAncestor(hit, GA_ROOT);
            if top == w {
                return true;
            }
            // Something may shine through this one.
            let mut process = 0;
            GetWindowThreadProcessId(top, Some(&mut process));
            let clear = GetWindowLongW(top, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 != 0;
            if clear && process != std::process::id() {
                return true;
            }
        }
        false
    }

    impl Calm {
        /// Looks where the window is among the others.
        pub fn look(&self, window: Option<&Window>) {
            let Some(w) = window.and_then(handle) else { return };
            let ahead = unsafe { GetForegroundWindow() };
            if ahead == w {
                self.view.set(View::Front);
                self.game.set(false);
                self.looked.set(None);
                return self.step_back(false);
            }
            if self.looked.get().is_some_and(|t| t.elapsed().as_secs_f32() < LOOK) {
                return;
            }
            self.looked.set(Some(Instant::now()));
            self.view.set(if unsafe { in_sight(w) } { View::Beside } else { View::Covered });
            self.game.set(dock::game_ahead());
        }

        /// While a game runs, its threads go before the one that draws here. The
        /// sound has a thread of its own and keeps its place.
        pub fn step_back(&self, modest: bool) {
            if self.modest.replace(modest) != modest {
                let place = if modest { THREAD_PRIORITY_BELOW_NORMAL } else { THREAD_PRIORITY_NORMAL };
                let _ = unsafe { SetThreadPriority(GetCurrentThread(), place) };
            }
        }
    }
}
#[cfg(windows)]
#[cfg(windows)]
use system::on_battery;

#[cfg(not(windows))]
fn on_battery() -> bool {
    false
}
#[cfg(not(windows))]
impl Calm {
    pub fn look(&self, _: Option<&Window>) {}
    pub fn step_back(&self, _: bool) {}
}

/// What the game mode does while a game is ahead. Everything is on unless it was switched off.
#[derive(Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Games {
    /// Which of [`FRAMES`] a window beside the game gets. It counts from the middle one, which is
    /// what the mode always did.
    pub frames: Option<u8>,
    /// Drawing keeps its place in the queue for the processor.
    pub no_yield: bool,
    /// The dock goes on moving.
    pub lively_dock: bool,
    /// Memory stays where it is when a game starts.
    pub keep_memory: bool,
}
/// Frames a second of a window beside a game.
pub const FRAMES: [u64; 3] = [5, 10, 30];
impl Games {
    pub fn chosen(&self) -> usize {
        self.frames.map_or(1, |n| (n as usize).min(FRAMES.len() - 1))
    }
    pub fn every(&self) -> Duration {
        Duration::from_micros(1_000_000 / FRAMES[self.chosen()])
    }
}

/// The longest wait of all that apply.
pub fn slowest(waits: impl IntoIterator<Item = Option<Duration>>) -> Option<Duration> {
    waits.into_iter().flatten().max()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_game_gets_what_was_chosen() {
        assert_eq!(Games::default().every(), SLOW);
        assert_eq!(Games { frames: Some(9), ..Default::default() }.every(), Duration::from_micros(33_333));
    }
    #[test]
    fn the_slowest_wait_counts() {
        assert_eq!(slowest([None, None]), None);
        assert_eq!(slowest([None, Some(EASY)]), Some(EASY));
        assert_eq!(slowest([Some(SLOW), Some(EASY)]), Some(SLOW));
    }
    #[cfg(windows)]
    #[test]
    #[ignore = "opens two small windows on this screen for a moment"]
    fn a_window_behind_another_is_covered() {
        use windows::{core::w, Win32::UI::WindowsAndMessaging::*};
        let open = |x: i32, side: i32| unsafe {
            // Notifies, or the pointer would fall through it.
            let style = WS_POPUP | WINDOW_STYLE(0x100);
            let w = CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("Static"), w!("calm"), style, x, 200, side, side, None, None, None, None).unwrap();
            let _ = ShowWindow(w, SW_SHOWNOACTIVATE);
            w
        };
        unsafe {
            let low = open(300, 200);
            assert!(system::in_sight(low));
            let high = open(290, 230);
            assert!(!(system::in_sight(low)), "covered as a whole");
            SetWindowPos(high, None, 350, 200, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE).unwrap();
            assert!(system::in_sight(low), "a strip can be seen");
            DestroyWindow(high).unwrap();
            assert!(system::in_sight(low));
            DestroyWindow(low).unwrap();
        }
    }
    #[cfg(windows)]
    #[test]
    fn the_battery_is_asked_only_now_and_then() {
        let calm = Calm::default();
        let first = calm.on_battery();
        let asked = calm.asked.get();
        assert_eq!(calm.on_battery(), first);
        assert_eq!(calm.asked.get(), asked);
    }
}
