use super::*;

#[cfg(windows)]
use rust_glass::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[cfg(windows)]
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    UI::{
        HiDpi::GetDpiForWindow,
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

#[cfg(windows)]
#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: isize,
        attr: u32,
        value: *const core::ffi::c_void,
        size: u32,
    ) -> i32;
}

// Native non-client hit tests run before press/move events can be batched
// by the frame limiter. No Rust pointers are retained by the window.
#[cfg(windows)]
pub fn native_frame(w: &Window, enabled: bool) {
    if let Ok(handle) = w.window_handle() {
        if let RawWindowHandle::Win32(raw) = handle.as_raw() {
            let hwnd = HWND(raw.hwnd.get() as _);
            unsafe {
                if enabled {
                    let _ = SetWindowSubclass(hwnd, Some(test_frame), 1, 0);
                    // Windows 11 DWM rounds the borderless window corners.
                    let corner: i32 = 2; // DWMWCP_ROUND
                    let _ = DwmSetWindowAttribute(
                        hwnd.0 as isize,
                        33, // DWMWA_WINDOW_CORNER_PREFERENCE
                        (&corner as *const i32).cast(),
                        std::mem::size_of::<i32>() as u32,
                    );
                } else {
                    let _ = RemoveWindowSubclass(hwnd, Some(test_frame), 1);
                }
            }
        }
    }
}

#[cfg(not(windows))]
pub fn native_frame(_w: &Window, _enabled: bool) {}

#[cfg(windows)]
unsafe extern "system" fn test_frame(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(hwnd, Some(test_frame), id);
    }
    if msg == WM_NCHITTEST {
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r).is_ok() {
            let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.;
            let x = (lp.0 as i16 as i32 - r.left) as f32 / scale;
            let y = ((lp.0 >> 16) as i16 as i32 - r.top) as f32 / scale;
            let w = (r.right - r.left) as f32 / scale;
            let h = (r.bottom - r.top) as f32 / scale;
            if !IsZoomed(hwnd).as_bool() {
                let edge = match (x < 7., x > w - 7., y < 7., y > h - 7.) {
                    (true, _, true, _) => Some(HTTOPLEFT),
                    (true, _, _, true) => Some(HTBOTTOMLEFT),
                    (_, true, true, _) => Some(HTTOPRIGHT),
                    (_, true, _, true) => Some(HTBOTTOMRIGHT),
                    (true, _, _, _) => Some(HTLEFT),
                    (_, true, _, _) => Some(HTRIGHT),
                    (_, _, true, _) => Some(HTTOP),
                    (_, _, _, true) => Some(HTBOTTOM),
                    _ => None,
                };
                if let Some(code) = edge {
                    return LRESULT(code as isize);
                }
            }
            if y < 36. && x < w - BUTTONS {
                return LRESULT(HTCAPTION as isize);
            }
        }
    }
    DefSubclassProc(hwnd, msg, wp, lp)
}

#[cfg(windows)]
pub fn controls(ctx: &mut Context, w: &Window) {
    if w.fullscreen().is_some() {
        return;
    }
    let a = ctx.screen;
    let id = Id::new("chrome");
    let layer = ctx.layer(id, Order::Bar);
    let top = sub(a, 6., 6., a.width() - 12., 29.);
    let mut ui = Ui::new(ctx, layer, id, top);
    nacre::wordmark(&mut ui);
    let buttons = rect(a.right() - BUTTONS, 0., BUTTONS, 32.);
    match window_buttons(&mut ui, buttons, w.is_maximized()) {
        Some(0) => w.set_minimized(true),
        Some(1) => w.set_maximized(!w.is_maximized()),
        Some(_) => ui
            .ctx
            .host_commands
            .push(rust_glass::context::HostCommand::Close),
        None => {}
    }
}

/// Width of the three window buttons in the top right corner.
#[cfg(any(windows, test))]
pub const BUTTONS: f32 = 138.;

/// Minimize, maximize and close in the places Windows has them. One highlight
/// flows between the three and turns red on its way to the last one. Returns
/// the button that was clicked.
#[cfg(any(windows, test))]
pub fn window_buttons(ui: &mut Ui, a: Rect, maximized: bool) -> Option<usize> {
    use rust_glass::{animation::Spring, paint::Feather};
    let step = a.width() / 3.;
    let mut clicked = None;
    let mut over = None;
    let mut state = [(0., 0.); 3];
    let names = [
        "Minimize window",
        if maximized { "Restore window" } else { "Maximize window" },
        "Close window",
    ];
    for (n, label) in names.into_iter().enumerate() {
        let b = rect(a.left() + n as f32 * step, a.top(), step, a.height());
        let (r, _) = hit(ui, ("window-button", n), b, label);
        let lively = Tuning::new(0.40, 0.68);
        let h = ui.ctx.animate_bool(r.id.with("glyph"), r.hovered, lively);
        state[n] = (h, press(ui, &r));
        if r.hovered {
            over = Some(n)
        }
        if r.clicked() {
            clicked = Some(n)
        }
    }
    let [lead, trail, last] = ["lead", "trail", "last"].map(|k| ui.make_id(("window-buttons", k)));
    let glow = ui
        .ctx
        .animate_bool(last.with("glow"), over.is_some(), Tuning::SNAP)
        .clamp(0., 1.);
    let to = over.unwrap_or_else(|| ui.ctx.try_get(last).unwrap_or(0));
    ui.ctx.set(last, to);
    if glow < 0.05 {
        // Appear where the pointer comes in instead of flying there.
        for id in [lead, trail] {
            let mut at = Spring::default();
            at.value = to as f32;
            ui.ctx.set(id, at);
        }
    }
    let x = ui.ctx.animate(lead, to as f32, look::LEAD);
    let y = ui.ctx.animate(trail, to as f32, look::TRAIL);
    let awake = ui.ctx.input.focused || over.is_some();
    let awake = ui.ctx.animate_bool(last.with("awake"), awake, Tuning::SNAP);
    let maxed = ui
        .ctx
        .animate_bool(last.with("maxed"), maximized, Tuning::new(0.38, 0.8));
    let color = Color::white(0.42 + 0.48 * awake);

    let mut p = ui.painter();
    if glow > 0.01 {
        let slim = ((x - y).abs() * 5.).min(5.);
        let mark = rect(
            a.left() + x.min(y) * step + 3.,
            a.top() + 4. + slim * 0.5,
            (x - y).abs() * step + step - 6.,
            a.height() - 6. - slim,
        );
        let red = (x.min(y) - 1.).clamp(0., 1.);
        let c = Color::white(0.13).lerp(CLOSE, red);
        p.fill(mark, 9., c.fade(glow));
    }
    let middle = |n: usize| vec2(a.left() + (n as f32 + 0.5) * step, a.center().y + 1.);

    // The line drops towards the taskbar.
    let (h, d) = state[0];
    let c = middle(0) + vec2(0., 3. * h + 1.5 * d);
    let half = 5. - 2. * d;
    p.line(c - vec2(half, 0.), c + vec2(half, 0.), 1.2, color.lerp(WHITE, h));

    // The frame grows. Maximized, a second one slides out from behind it.
    let (h, d) = state[1];
    let c = middle(1);
    let ink = color.lerp(WHITE, h);
    let half = 4.7 - 0.9 * maxed + h * (1.1 - 0.5 * maxed) - 1.4 * d;
    let gap = maxed * (1.3 + 0.7 * h);
    let square = |at: Vec2| Rect::from_center_size(at, vec2(half * 2., half * 2.));
    let front = square(c + vec2(-gap, gap));
    if maxed > 0.02 {
        let mask = p.add_mask(front.expand(0.6), 2.4, true, Feather::default());
        p.with_mask(mask, |p| {
            p.stroke(square(c + vec2(gap, -gap)), 2.4, 1.2, ink.fade(maxed.min(1.)))
        });
    }
    p.stroke(front, 2.4, 1.2, ink);

    let (h, d) = state[2];
    cross(&mut p, middle(2), 4.9 - 1.2 * d, h, color.lerp(WHITE, h));
    clicked
}

/// Red of a close button under the pointer.
pub const CLOSE: Color = Color::hex(0xe5383b);

/// A close cross that makes a quarter turn while `h` goes from 0 to 1.
fn cross(p: &mut rust_glass::Painter, c: Vec2, half: f32, h: f32, color: Color) {
    let turn = std::f32::consts::FRAC_PI_2;
    for arm in 0..2 {
        let angle = turn * (0.5 + arm as f32 + h);
        let v = vec2(angle.cos(), angle.sin()) * half * std::f32::consts::SQRT_2;
        p.line(c - v, c + v, 1.2, color);
    }
}

/// Closes a sheet inside the window, in the style of the window buttons.
pub fn close_button(ui: &mut Ui, key: &str, b: Rect, label: &str) -> bool {
    let (r, h) = hit(ui, key, b, label);
    let d = press(ui, &r);
    let turn = ui
        .ctx
        .animate_bool(r.id.with("glyph"), r.hovered, Tuning::new(0.40, 0.68));
    let mut p = ui.painter();
    let fill = Color::white(0.10).lerp(CLOSE, h);
    p.fill(b.shrink(2. - h + 1.5 * d), Corner::Capsule, fill);
    cross(&mut p, b.center(), 4.9 - 1.2 * d, turn, Color::white(0.85).lerp(WHITE, h));
    r.clicked()
}

#[cfg(not(windows))]
pub fn controls(_ctx: &mut Context, _w: &Window) {}

/// Rounded five-bar mark matching the native title strip.
pub fn app_icon() -> rust_glass::WindowIcon {
    let mut rgba = Vec::with_capacity(64 * 64 * 4);
    for y in 0..64 {
        for x in 0..64 {
            let dx = (x as f32 - 31.5).abs();
            let dy = (y as f32 - 31.5).abs();
            let dist = ((dx - 14.).max(0.)).hypot((dy - 14.).max(0.));
            let alpha = ((17.5 - dist).clamp(0., 1.) * 255.) as u8;
            let bar = [6., 12., 18., 10., 5.]
                .into_iter()
                .enumerate()
                .any(|(i, h)| {
                    let col = 11.5 + i as f32 * 10.;
                    (x as f32 - col).hypot((dy - h).max(0.)) < 3.2
                });
            let pixel = if bar {
                [248, 240, 255, 255]
            } else {
                [75 + y / 2, 36 + y / 2, 156 + y, alpha]
            };
            rgba.extend_from_slice(&pixel);
        }
    }
    rust_glass::WindowIcon {
        width: 64,
        height: 64,
        rgba,
    }
}
