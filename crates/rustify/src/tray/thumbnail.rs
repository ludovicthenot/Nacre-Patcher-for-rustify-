//! Playback buttons under the Windows taskbar thumbnail. All calls run on the window thread.
//!
//! Windows shows still icons there. For half a second after a press the button gets new ones, one after the
//! other: the heart fills, the arrows push off, play turns into pause.
use super::Command;
use crate::i18n::tr;
use rust_glass::Icon;
use std::{cell::Cell, f32::consts::PI, time::Instant};
use windows::{
    core::{w, Result},
    Win32::{
        Foundation::{HWND, WPARAM},
        System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER},
        UI::{
            Shell::{
                ITaskbarList3, TaskbarList, THBF_ENABLED, THBF_HIDDEN, THBN_CLICKED, THB_FLAGS,
                THB_ICON, THB_TOOLTIP, THUMBBUTTON,
            },
            WindowsAndMessaging::{CreateIcon, DestroyIcon, KillTimer, RegisterWindowMessageW, SetTimer, HICON},
        },
    },
};

const PREVIOUS: u32 = 1;
const TOGGLE: u32 = 2;
const NEXT: u32 = 3;
const LIKE: u32 = 4;
/// How long a button moves, in seconds, and how far apart its icons are, in milliseconds. Each of them
/// is a call to Explorer.
const LONG: f32 = 0.5;
const STEP: u32 = 33;
const TIMER: usize = 0x4e61;

thread_local! {
    static READY: Cell<Option<HWND>> = const { Cell::new(None) };
    // None until a player session is available, and again after sign-out.
    static PLAYING: Cell<Option<bool>> = const { Cell::new(None) };
    // Whether the current track is liked, or None when there is nothing to like.
    static LIKED: Cell<Option<bool>> = const { Cell::new(None) };
    // The button that was pressed last, and the one that moves.
    static PRESSED: Cell<Option<(u32, Instant)>> = const { Cell::new(None) };
    static MOVES: Cell<Option<(u32, Instant)>> = const { Cell::new(None) };
    static STILL: Cell<bool> = const { Cell::new(false) };
}

pub fn register() -> u32 {
    unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) }
}

pub fn command(wp: WPARAM) -> Option<Command> {
    if wp.0 >> 16 != THBN_CLICKED as usize {
        return None;
    }
    let id = wp.0 as u32 & 0xffff;
    if (PREVIOUS..=LIKE).contains(&id) {
        PRESSED.set(Some((id, Instant::now())));
        if matches!(id, PREVIOUS | NEXT) {
            begin(id)
        }
    }
    match id {
        LIKE => Some(Command::ToggleLike),
        PREVIOUS => Some(Command::Previous),
        TOGGLE => Some(Command::Toggle),
        NEXT => Some(Command::Next),
        _ => None,
    }
}

struct Glyph(HICON);

const N: usize = 32;

/// An icon on its way: how large it is, how far to the right in pixels, and how much of it is seen.
#[derive(Clone, Copy)]
struct Look {
    icon: Icon,
    size: f32,
    x: f32,
    seen: f32,
}
fn rest(icon: Icon) -> Look {
    Look { icon, size: 1., x: 0., seen: 1. }
}
/// Pops up a little too large and settles.
fn pops(t: f32) -> f32 {
    1. - 0.62 * (-9. * t).exp() * (19. * t).cos()
}
/// What the button `id` shows `t` seconds after it began to move, `on` being its state now.
fn step(id: u32, t: f32, on: bool, icons: [Icon; 2]) -> [Look; 2] {
    let [off_icon, on_icon] = icons;
    let (from, to) = if on { (off_icon, on_icon) } else { (on_icon, off_icon) };
    let gone = Look { seen: 0., ..rest(to) };
    if !(0. ..LONG).contains(&t) {
        return [rest(to), gone];
    }
    match id {
        PREVIOUS | NEXT => {
            let far = if id == NEXT { 7. } else { -7. };
            let q = t / LONG;
            [Look { x: far * (q.sqrt() * PI).sin(), ..rest(to) }, gone]
        }
        _ => {
            let away = (t / 0.13).min(1.);
            let new = (t - 0.06).max(0.);
            let old = Look { size: 1. - 0.5 * away, seen: 1. - away, ..rest(from) };
            [Look { size: pops(new).clamp(0.2, 1.12), seen: (new / 0.08).min(1.), ..rest(to) }, old]
        }
    }
}
/// The coverage of all of them, on top of each other.
fn drawn(looks: &[Look]) -> Vec<u8> {
    let mut out = vec![0u8; N * N];
    for l in looks.iter().filter(|l| l.seen > 0.) {
        let px = ((N as f32 * l.size / 2.).round() * 2.).max(4.) as i32;
        let (mask, ..) = l.icon.rasterize(px as u32);
        let (left, top) = ((N as i32 - px) / 2 + l.x.round() as i32, (N as i32 - px) / 2);
        for y in 0..px {
            for x in 0..px {
                let (to_x, to_y) = (x + left, y + top);
                if (0..N as i32).contains(&to_x) && (0..N as i32).contains(&to_y) {
                    let a = (mask[(y * px + x) as usize] as f32 * l.seen) as u8;
                    let to = &mut out[to_y as usize * N + to_x as usize];
                    *to = (*to).max(a)
                }
            }
        }
    }
    out
}

impl Glyph {
    fn new(looks: &[Look]) -> Result<Self> {
        // A 32-bit icon with a dark edge stays legible on both light and dark thumbnails.
        let mask = drawn(looks);
        let mut pixels = [[0u8; 4]; N * N];
        for y in 1..N - 1 {
            for x in 1..N - 1 {
                let i = y * N + x;
                let a = mask[i];
                let edge = mask[i - 1]
                    .max(mask[i + 1])
                    .max(mask[i - N])
                    .max(mask[i + N]);
                pixels[i] = [a, a, a, a.max(edge)];
            }
        }
        let and_mask = [0u8; N * N / 8];
        // CreateIcon copies both buffers. Rows of the monochrome mask are DWORD aligned.
        unsafe {
            CreateIcon(
                None,
                N as i32,
                N as i32,
                1,
                32,
                and_mask.as_ptr(),
                pixels.as_ptr().cast(),
            )
            .map(Self)
        }
    }
}

impl Drop for Glyph {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}

fn button(id: u32, icon: &Glyph, tip: &str, enabled: bool) -> THUMBBUTTON {
    let mut button = THUMBBUTTON {
        dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
        iId: id,
        hIcon: icon.0,
        dwFlags: if enabled { THBF_ENABLED } else { THBF_HIDDEN },
        ..Default::default()
    };
    for (dst, unit) in button.szTip.iter_mut().take(259).zip(tip.encode_utf16()) {
        *dst = unit;
    }
    button
}

fn publish(window: HWND, add: bool) -> Result<()> {
    let playing = PLAYING.get();
    let enabled = playing.is_some();
    let liked = LIKED.get();
    let label = if playing == Some(true) { tr("Pause") } else { tr("Play") };
    let moves = MOVES.get().map(|(id, at)| (id, at.elapsed().as_secs_f32()));
    let glyph = |id: u32, on: bool, icons: [Icon; 2]| {
        let t = moves.filter(|m| m.0 == id).map_or(LONG, |m| m.1);
        Glyph::new(&step(id, t, on, icons))
    };
    // The sign of a liked song is that of the player in the window.
    let like = glyph(LIKE, liked == Some(true), if crate::css::spotify() { [Icon::PlusCircle, Icon::CheckCircle] } else { [Icon::HeartOutline, Icon::Heart] })?;
    let previous = glyph(PREVIOUS, true, [Icon::Backward; 2])?;
    let toggle = glyph(TOGGLE, playing == Some(true), [Icon::Play, Icon::Pause])?;
    let next = glyph(NEXT, true, [Icon::Forward; 2])?;
    let like_label = if liked == Some(true) { tr("Remove from Liked Songs") } else { tr("Add to Liked Songs") };
    let buttons = [
        button(LIKE, &like, like_label, enabled && liked.is_some()),
        button(PREVIOUS, &previous, tr("Previous track"), enabled),
        button(TOGGLE, &toggle, label, enabled),
        button(NEXT, &next, tr("Next track"), enabled),
    ];
    // winit initializes OLE on the window thread. Explorer copies the icons during the call.
    unsafe {
        let taskbar: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)?;
        taskbar.HrInit()?;
        if add && taskbar.ThumbBarAddButtons(window, &buttons).is_ok() {
            return Ok(());
        }
        taskbar.ThumbBarUpdateButtons(window, &buttons)
    }
}

pub fn created(window: HWND) {
    // Explorer may recreate the taskbar button when the window returns from the tray.
    READY.set(Some(window));
    let _ = publish(window, true);
}

pub fn refresh() {
    if let Some(window) = READY.get() {
        let _ = publish(window, false);
    }
}

/// Whether nothing may move.
pub fn still(still: bool) {
    STILL.set(still)
}
pub fn is_still() -> bool {
    STILL.get()
}

unsafe extern "system" fn tick(window: HWND, _: u32, _: usize, _: u32) {
    if MOVES.get().is_none_or(|(_, at)| at.elapsed().as_secs_f32() >= LONG) {
        MOVES.set(None);
        let _ = KillTimer(Some(window), TIMER);
    }
    refresh()
}
/// Lets the button `id` move, if there is a window to show it.
fn begin(id: u32) {
    let Some(window) = READY.get().filter(|_| !STILL.get()) else { return };
    MOVES.set(Some((id, Instant::now())));
    // The same timer again only starts over.
    if unsafe { SetTimer(Some(window), TIMER, STEP, Some(tick)) } == 0 {
        MOVES.set(None)
    }
}
/// The state of the button `id` changed. It only moves for a hand that is there to see it.
fn changed(id: u32) {
    if PRESSED.get().is_some_and(|(pressed, at)| pressed == id && at.elapsed().as_secs_f32() < 2.) {
        PRESSED.set(None);
        begin(id)
    }
    refresh()
}

pub fn status(playing: Option<bool>) {
    if PLAYING.replace(playing) != playing {
        changed(TOGGLE)
    }
}

pub fn liked(liked: Option<bool>) {
    if LIKED.replace(liked) != liked {
        changed(LIKE)
    }
}

pub fn reset() {
    if let Some(window) = READY.get().filter(|_| MOVES.take().is_some()) {
        let _ = unsafe { KillTimer(Some(window), TIMER) };
    }
    READY.set(None);
    PLAYING.set(None);
    LIKED.set(None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_have_native_icons_and_terminated_tooltips() -> Result<()> {
        for glyph in [Icon::PlusCircle, Icon::CheckCircle, Icon::HeartOutline, Icon::Heart, Icon::Backward, Icon::Play, Icon::Pause, Icon::Forward] {
            let icon = Glyph::new(&[rest(glyph)])?;
            let shown = button(TOGGLE, &icon, "Пауза", true);
            assert!(!shown.hIcon.0.is_null());
            assert_eq!(shown.dwFlags, THBF_ENABLED);
            assert_eq!(String::from_utf16_lossy(&shown.szTip[..5]), "Пауза");
            assert_eq!(shown.szTip[5], 0);
            let hidden = button(TOGGLE, &icon, &"x".repeat(300), false);
            assert_eq!(hidden.dwFlags, THBF_HIDDEN);
            assert_eq!(hidden.szTip[259], 0);
        }
        Ok(())
    }

    #[test]
    fn a_pressed_button_moves_and_comes_to_rest() {
        let hearts = [Icon::HeartOutline, Icon::Heart];
        for (id, icons) in [(LIKE, hearts), (TOGGLE, [Icon::Play, Icon::Pause]), (NEXT, [Icon::Forward; 2])] {
            for on in [false, true] {
                let end = drawn(&step(id, LONG, on, icons));
                assert_eq!(end, icons[on as usize].rasterize(N as u32).0);
                assert_ne!(drawn(&step(id, 0.16, on, icons)), end);
                // The last step before that is close to it already.
                let last = drawn(&step(id, LONG - 0.02, on, icons));
                let off = last.iter().zip(&end).filter(|(a, b)| a.abs_diff(**b) > 90).count();
                assert!(off < N * N / 20, "{id} {on}: {off}");
            }
        }
    }

    #[test]
    fn only_thumbnail_clicks_dispatch_playback_commands() {
        let click = |id| command(WPARAM(((THBN_CLICKED << 16) | id) as usize));
        assert_eq!(click(LIKE), Some(Command::ToggleLike));
        assert_eq!(click(PREVIOUS), Some(Command::Previous));
        assert_eq!(click(TOGGLE), Some(Command::Toggle));
        assert_eq!(click(NEXT), Some(Command::Next));
        assert_eq!(click(99), None);
        assert_eq!(command(WPARAM(TOGGLE as usize)), None);
    }
}
