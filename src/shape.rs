//! Cuts the widget window into a pill-shaped sidebar plus, when it is open,
//! a rounded panel card beside it. The page draws the glass itself; the region
//! makes the gap and the rounded corners click-through to the desktop.

use tao::dpi::PhysicalPosition;
use tao::window::Window;

use crate::widget::{Layout, Rect, PANEL_RADIUS, RAIL_WIDTH};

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
    let (width, height) = layout.size();
    let (width, height) = (px(width), px(height));
    // Region right and bottom edges are exclusive, hence the +1s.
    let round_rect = |r: Rect, radius: f64| {
        let (x, y) = (px(r.x), px(r.y));
        let d = px(radius * 2.0);
        // SAFETY: plain GDI call; the caller owns the returned region.
        unsafe { CreateRoundRectRgn(x, y, x + px(r.w) + 1, y + px(r.h) + 1, d, d) }
    };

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

    // SAFETY: plain GDI calls on handles created here; ownership of `region`
    // passes to the system only when SetWindowRgn succeeds.
    unsafe {
        let region = round_rect(layout.rail(), RAIL_WIDTH / 2.0);
        if region.is_null() {
            eprintln!("could not create the sidebar shape");
            return;
        }
        if let Some(panel_rect) = layout.panel() {
            let panel = round_rect(panel_rect, PANEL_RADIUS);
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
    let (width, height) = layout.size();
    tao::dpi::LogicalSize::new(width, height).to_physical(scale)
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

/// How much larger the page will draw itself, going by the desktop's font DPI.
/// The page reports the real figure once it has loaded.
#[cfg(target_os = "linux")]
pub fn expected_zoom() -> f64 {
    use gtk::prelude::ObjectExt;

    // In 1024ths of a dot per inch; -1 when the desktop sets none.
    let dpi = gtk::Settings::default().map_or(-1, |s| s.property::<i32>("gtk-xft-dpi"));
    if dpi > 0 { f64::from(dpi) / 1024.0 / 96.0 } else { 1.0 }
}

/// Puts the window's corner at `pos` again once it is on screen. The window has
/// invisible room for the panel on both sides, so a sidebar at the screen edge
/// puts part of it off-screen, and KWin moves such a window back when it first
/// shows. KWin leaves it alone when the move is asked for the way a pager does.
#[cfg(target_os = "linux")]
pub fn place_when_shown(window: &Window, pos: PhysicalPosition<i32>) {
    use gtk::glib::{object::Cast, Propagation};
    use gtk::prelude::{WidgetExt, WidgetExtManual};
    use tao::platform::unix::WindowExtUnix;

    let placed = std::cell::Cell::new(false);
    window.gtk_window().connect_map_event(move |gtk_win, _| {
        // Native Wayland has no X11 window and no way to place one.
        if let Some(x11) = gtk_win.window().and_then(|w| w.downcast::<gdkx11::X11Window>().ok()) {
            if !placed.replace(true) {
                if let Err(e) = move_as_pager(x11.xid(), pos) {
                    eprintln!("could not place the widget: {e}");
                }
            }
        }
        Propagation::Proceed
    });
}

/// Sends the window manager a `_NET_MOVERESIZE_WINDOW` request for `xid`.
#[cfg(target_os = "linux")]
fn move_as_pager(xid: std::ffi::c_ulong, pos: PhysicalPosition<i32>) -> Result<(), String> {
    use std::ffi::c_long;
    use x11_dl::xlib;

    const NORTH_WEST: c_long = 1;
    const HAS_X_AND_Y: c_long = (1 << 8) | (1 << 9);
    const FROM_PAGER: c_long = 2 << 12;

    let x = xlib::Xlib::open().map_err(|e| e.to_string())?;
    // SAFETY: plain Xlib calls on a connection opened and closed here; the name
    // is NUL-terminated and `event` outlives the call that reads it.
    unsafe {
        let display = (x.XOpenDisplay)(std::ptr::null());
        if display.is_null() {
            return Err(String::from("no X11 display"));
        }
        let mut data = xlib::ClientMessageData::new();
        data.set_long(0, NORTH_WEST | HAS_X_AND_Y | FROM_PAGER);
        data.set_long(1, c_long::from(pos.x));
        data.set_long(2, c_long::from(pos.y));
        let mut event = xlib::XEvent {
            client_message: xlib::XClientMessageEvent {
                type_: xlib::ClientMessage,
                serial: 0,
                send_event: xlib::True,
                display,
                window: xid,
                message_type: (x.XInternAtom)(display, c"_NET_MOVERESIZE_WINDOW".as_ptr(), xlib::False),
                format: 32,
                data,
            },
        };
        let root = (x.XDefaultRootWindow)(display);
        let mask = xlib::SubstructureRedirectMask | xlib::SubstructureNotifyMask;
        let sent = (x.XSendEvent)(display, root, xlib::False, mask, &mut event);
        (x.XCloseDisplay)(display);
        if sent == 0 {
            return Err(String::from("the request could not be sent"));
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn apply(window: &Window, layout: &Layout, to: Option<PhysicalPosition<i32>>) {
    use gtk::cairo::{RectangleInt, Region};
    use gtk::prelude::{GtkWindowExt, WidgetExt};
    use tao::platform::unix::WindowExtUnix;

    let (width, height) = layout.size();
    let (w, h) = (width.round() as i32, height.round() as i32);
    let gtk_win = window.gtk_window();
    let scale = window.scale_factor();

    gtk_win.set_size_request(w, h);
    if let Some(pos) = to {
        let x = (pos.x as f64 / scale).round() as i32;
        let y = (pos.y as f64 / scale).round() as i32;
        gtk_win.move_(x, y);
    }
    gtk_win.resize(w, h);

    // Only the sidebar and the open panel take clicks; the rest of the
    // transparent window passes them through to whatever is behind it.
    if !gtk_win.is_realized() {
        gtk_win.realize();
    }
    let Some(gdk_win) = gtk_win.window() else { return };
    let rect = |r: Rect| RectangleInt::new(r.x.round() as i32, r.y.round() as i32, r.w.round() as i32, r.h.round() as i32);
    let region = Region::create_rectangle(&rect(layout.rail()));
    if let Some(panel) = layout.panel() {
        if let Err(e) = region.union_rectangle(&rect(panel)) {
            eprintln!("could not add the panel to the click area: {e}");
        }
    }
    gdk_win.input_shape_combine_region(&region, 0, 0);
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn apply(window: &Window, layout: &Layout, to: Option<PhysicalPosition<i32>>) {
    let (width, height) = layout.size();
    let size = tao::dpi::LogicalSize::new(width, height);
    if layout.open {
        if let Some(pos) = to {
            window.set_outer_position(pos);
        }
        window.set_inner_size(size);
    } else {
        // Shrink before moving when closing so the window never extends off-screen
        // and gets clamped back by the window manager.
        window.set_inner_size(size);
        if let Some(pos) = to {
            window.set_outer_position(pos);
        }
    }
}
