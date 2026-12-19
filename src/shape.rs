//! Cuts the widget window into a pill-shaped sidebar plus, when it is open,
//! a rounded panel card beside it. The page draws the glass itself; the region
//! makes the gap and the rounded corners click-through to the desktop.

use tao::dpi::PhysicalPosition;
use tao::window::Window;

use crate::widget::{Layout, HEIGHT, PANEL_GAP, PANEL_RADIUS, PANEL_WIDTH, RAIL_WIDTH};

/// Also sizes the window exactly, and moves it when `to` is given. tao keeps a
/// hidden caption on frameless windows; Windows enforces that caption's minimum
/// width (wider than the sidebar) and paints it into the window once it has a
/// custom region. So the caption styles are removed here, and anything that
/// lets tao touch window flags must run inside `without_shape`.
#[cfg(windows)]
pub fn apply(window: &Window, layout: &Layout, to: Option<PhysicalPosition<i32>>) {
    use tao::platform::windows::WindowExtWindows;
    use windows_sys::Win32::Graphics::Gdi::{
        CombineRgn, CreateRoundRectRgn, DeleteObject, SetWindowRgn, RGN_ERROR, RGN_OR,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED, SWP_NOACTIVATE,
        SWP_NOCOPYBITS, SWP_NOMOVE, SWP_NOZORDER, WS_CAPTION, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
        WS_THICKFRAME,
    };
    let hwnd = window.hwnd() as windows_sys::Win32::Foundation::HWND;

    let scale = window.scale_factor();
    let px = |v: f64| (v * scale).round() as i32;
    let width = px(if layout.open { PANEL_WIDTH } else { RAIL_WIDTH });
    let height = px(HEIGHT);
    let rail = px(RAIL_WIDTH);
    let rail_x = if layout.open && layout.rail_right { width - rail } else { 0 };

    let frame = (WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX) as isize;
    // SAFETY: reads and writes the style of a window this process owns.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
        SetWindowLongPtrW(hwnd, GWL_STYLE, (style & !frame) | WS_POPUP as isize);
        let (x, y, keep) = match to {
            Some(p) => (p.x, p.y, 0),
            None => (0, 0, SWP_NOMOVE),
        };
        SetWindowPos(hwnd, std::ptr::null_mut(), x, y, width, height,
            keep | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS | SWP_FRAMECHANGED);
    }

    // Region right and bottom edges are exclusive, hence the +1s.
    // SAFETY: plain GDI calls on handles created here; ownership of `region`
    // passes to the system only when SetWindowRgn succeeds.
    unsafe {
        let region = CreateRoundRectRgn(rail_x, 0, rail_x + rail + 1, height + 1, rail, rail);
        if region.is_null() {
            eprintln!("could not create the sidebar shape");
            return;
        }
        if layout.open {
            let gap = px(PANEL_GAP);
            let (left, right) = if layout.rail_right { (0, width - rail - gap) } else { (rail + gap, width) };
            let round = px(PANEL_RADIUS * 2.0);
            let panel = CreateRoundRectRgn(left, 0, right + 1, height + 1, round, round);
            if panel.is_null() || CombineRgn(region, region, panel, RGN_OR) == RGN_ERROR {
                eprintln!("could not add the panel to the widget shape");
            }
            if !panel.is_null() {
                DeleteObject(panel);
            }
        }
        if SetWindowRgn(hwnd, region, 1) == 0 {
            eprintln!("could not apply the widget shape");
            DeleteObject(region);
        }
        use windows_sys::Win32::Graphics::Gdi::{
            RedrawWindow, RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE,
        };
        RedrawWindow(hwnd, std::ptr::null(), std::ptr::null_mut(), RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN);
    }
}

/// Physical window size for this layout at a given display scale.
pub fn size_for(layout: &Layout, scale: f64) -> tao::dpi::PhysicalSize<u32> {
    let width = if layout.open { PANEL_WIDTH } else { RAIL_WIDTH };
    tao::dpi::LogicalSize::new(width, HEIGHT).to_physical(scale)
}

/// Stops Windows painting a classic title bar into the glass. A window with a
/// custom region loses the DWM frame, so the default handling of frame paint
/// and activation messages would draw the old caption and title text.
#[cfg(windows)]
pub fn suppress_frame_painting(window: &Window) {
    use tao::platform::windows::WindowExtWindows;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{WM_NCACTIVATE, WM_NCPAINT};

    unsafe extern "system" fn frame_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        // SAFETY: forwards to the next window procedure in the chain.
        unsafe {
            match msg {
                WM_NCPAINT => 0,
                // lParam -1 tells the default handler not to repaint the frame;
                // tao still receives the message and tracks focus as usual.
                WM_NCACTIVATE => DefSubclassProc(hwnd, msg, wparam, -1),
                _ => DefSubclassProc(hwnd, msg, wparam, lparam),
            }
        }
    }

    // SAFETY: subclasses a window owned by this thread; `frame_proc` keeps no state.
    if unsafe { SetWindowSubclass(window.hwnd() as HWND, Some(frame_proc), 1, 0) } == 0 {
        eprintln!("could not stop title-bar painting");
    }
}

#[cfg(not(windows))]
pub fn suppress_frame_painting(_window: &Window) {}

/// Runs `f` with the custom shape removed, then puts the shape back. Used for
/// tao calls that re-apply window styles, so the caption they bring back is
/// never painted into the glass.
pub fn without_shape(window: &Window, layout: &Layout, f: impl FnOnce()) {
    #[cfg(windows)]
    {
        use tao::platform::windows::WindowExtWindows;
        // SAFETY: clearing the region of a window this process owns.
        unsafe {
            windows_sys::Win32::Graphics::Gdi::SetWindowRgn(window.hwnd() as _, std::ptr::null_mut(), 0);
        }
    }
    f();
    apply(window, layout, None);
}

#[cfg(not(windows))]
pub fn apply(window: &Window, layout: &Layout, to: Option<PhysicalPosition<i32>>) {
    use tao::dpi::LogicalSize;
    let width = if layout.open { PANEL_WIDTH } else { RAIL_WIDTH };
    if let Some(pos) = to {
        window.set_outer_position(pos);
    }
    window.set_inner_size(LogicalSize::new(width, HEIGHT));
}
