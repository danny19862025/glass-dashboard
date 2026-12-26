use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tao::dpi::PhysicalPosition;
use tao::window::Window;

/// Where the widget sits and whether it floats over other windows.
/// Kept apart from the dashboard data so a bad layout file never touches it.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Placement {
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub on_top: bool,
    /// Glass tint from the Settings slider, 0 (fully transparent) to 100.
    pub tint: u8,
    /// The Animated look from Settings; off is the standard one.
    pub animated: bool,
    pub orientation: Orientation,
}

impl Default for Placement {
    /// A new install floats on top on Linux, where a widget behind every other
    /// window looks as if the app never opened.
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            on_top: cfg!(target_os = "linux"),
            tint: 0,
            animated: false,
            orientation: Orientation::default(),
        }
    }
}

impl Placement {
    pub fn path_for(data_file: &Path) -> PathBuf {
        data_file.with_file_name("widget.json")
    }

    /// A missing or unreadable layout file just means "use the default spot".
    pub fn load(path: &Path) -> Self {
        match std::fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|e| {
                eprintln!("ignoring {}: {e}", path.display());
                Self::default()
            }),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, path: &Path) {
        let result = serde_json::to_vec_pretty(self)
            .map_err(std::io::Error::from)
            .and_then(|bytes| std::fs::write(path, bytes));
        if let Err(e) = result {
            eprintln!("could not save widget position to {}: {e}", path.display());
        }
    }

    pub fn position(&self) -> Option<PhysicalPosition<i32>> {
        Some(PhysicalPosition::new(self.x?, self.y?))
    }

    pub fn remember(&mut self, pos: PhysicalPosition<i32>) {
        self.x = Some(pos.x);
        self.y = Some(pos.y);
    }
}

/// True when the window's top-left corner lands on some connected monitor,
/// so a position saved on a now-unplugged screen is not restored off-screen.
pub fn is_visible(window: &Window, pos: PhysicalPosition<i32>) -> bool {
    window.available_monitors().any(|m| {
        let origin = m.position();
        let size = m.size();
        pos.x >= origin.x
            && pos.y >= origin.y
            && pos.x < origin.x + size.width as i32 - 40
            && pos.y < origin.y + size.height as i32 - 40
    })
}

/// Default spot: the top-right corner of the primary monitor.
pub fn default_position(window: &Window, layout: &Layout) -> Option<PhysicalPosition<i32>> {
    let monitor = window.primary_monitor().or_else(|| window.current_monitor())?;
    let margin = (24.0 * monitor.scale_factor()) as i32;
    let width = (layout.rail().w * monitor.scale_factor()).round() as i32;
    Some(PhysicalPosition::new(
        monitor.position().x + monitor.size().width as i32 - width - margin,
        monitor.position().y + margin,
    ))
}

/// True when running natively on Wayland, where clients cannot read or set
/// global window coordinates.
#[cfg(target_os = "linux")]
pub fn is_wayland(window: &Window) -> bool {
    use gdk::prelude::DisplayExtManual;
    use gtk::prelude::WidgetExt;
    use tao::platform::unix::WindowExtUnix;
    window.gtk_window().display().backend().is_wayland()
}

#[cfg(not(target_os = "linux"))]
pub fn is_wayland(_window: &Window) -> bool {
    false
}

/// Current top-left corner of the window in physical pixels.
/// On Linux/X11, reads directly from GTK so it is never stale after a move.
#[cfg(target_os = "linux")]
pub fn window_position(window: &Window) -> Option<PhysicalPosition<i32>> {
    use gtk::prelude::GtkWindowExt;
    use tao::platform::unix::WindowExtUnix;
    let (x, y) = window.gtk_window().position();
    let scale = window.scale_factor();
    Some(PhysicalPosition::new(
        (x as f64 * scale).round() as i32,
        (y as f64 * scale).round() as i32,
    ))
}

#[cfg(not(target_os = "linux"))]
pub fn window_position(window: &Window) -> Option<PhysicalPosition<i32>> {
    window.outer_position().ok()
}

/// Moves the sidebar's corner `pos` just enough that the sidebar fits in the usable part of
/// the monitor it is on (clear of the taskbar), e.g. after turning a sidebar
/// at the screen edge into a long bar.
pub fn fit_on_monitor(window: &Window, layout: &Layout, pos: PhysicalPosition<i32>) -> PhysicalPosition<i32> {
    let Some((left, top, right, bottom)) = work_area(window, pos) else { return pos };
    let scale = window.scale_factor();
    let rail = layout.rail();
    let (w, h) = ((rail.w * scale).round() as i32, (rail.h * scale).round() as i32);
    let max_x = (right - w).max(left);
    let max_y = (bottom - h).max(top);
    PhysicalPosition::new(pos.x.clamp(left, max_x), pos.y.clamp(top, max_y))
}

/// Left, top, right and bottom of the work area (the monitor minus the
/// taskbar) of the monitor nearest to `pos`.
#[cfg(windows)]
fn work_area(_window: &Window, pos: PhysicalPosition<i32>) -> Option<(i32, i32, i32, i32)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    // SAFETY: MONITORINFO is plain data; cbSize is set before the call reads it.
    unsafe {
        let monitor = MonitorFromPoint(POINT { x: pos.x, y: pos.y }, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return None;
        }
        let r = info.rcWork;
        Some((r.left, r.top, r.right, r.bottom))
    }
}

#[cfg(target_os = "linux")]
fn work_area(window: &Window, pos: PhysicalPosition<i32>) -> Option<(i32, i32, i32, i32)> {
    use gdk::prelude::MonitorExt;
    use gtk::prelude::WidgetExt;
    use tao::platform::unix::WindowExtUnix;
    if is_wayland(window) {
        return None;
    }
    let display = window.gtk_window().display();
    let scale = window.scale_factor();
    let lx = (pos.x as f64 / scale).round() as i32;
    let ly = (pos.y as f64 / scale).round() as i32;
    let monitor = display.monitor_at_point(lx, ly).or_else(|| display.primary_monitor())?;
    let wa = monitor.workarea();
    let s = monitor.scale_factor();
    Some((
        wa.x() * s,
        wa.y() * s,
        (wa.x() + wa.width()) * s,
        (wa.y() + wa.height()) * s,
    ))
}

#[cfg(not(any(windows, target_os = "linux")))]
fn work_area(_window: &Window, _pos: PhysicalPosition<i32>) -> Option<(i32, i32, i32, i32)> {
    None
}

/// Thickness of the sidebar (or bar) and its length along the screen edge.
pub const RAIL_WIDTH: f64 = 84.0;
pub const RAIL_LENGTH: f64 = 800.0;
pub const PANEL_GAP: f64 = 12.0;
pub const PANEL_RADIUS: f64 = 24.0;
/// The panel card beside a vertical sidebar, and below or above a horizontal bar.
const SIDE_PANEL: (f64, f64) = (340.0, RAIL_LENGTH);
const BAR_PANEL: (f64, f64) = (400.0, 640.0);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Orientation {
    #[default]
    Vertical,
    Horizontal,
}

/// A rectangle in logical pixels, relative to the window's top-left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Whether the panel is open, and on which side of the sidebar. The sidebar
/// keeps its place on screen; the panel opens toward the middle of the monitor
/// so it never spills off the edge. `flipped` puts the panel left of a
/// vertical sidebar, or above a horizontal bar.
///
/// `fixed` (Linux) keeps the window one size with the sidebar in the middle and
/// room for the panel on both sides; empty parts are click-through. Opening and
/// closing then never move or resize the window, which X11 window managers and
/// the web view would otherwise redraw a frame apart, making the sidebar jump.
#[derive(Debug, Clone, Copy, Default)]
pub struct Layout {
    pub open: bool,
    pub flipped: bool,
    pub orientation: Orientation,
    pub fixed: bool,
    /// Only the minimize button shows. Never set while the panel is open.
    pub minimized: bool,
    /// How much larger the page draws itself than its CSS sizes, on top of the
    /// window's own scale. WebKitGTK follows the desktop's font DPI, so this is
    /// 1.45 on a Plasma screen at 145%. The window and its click area have to
    /// grow with it. 0 means not known yet, and counts as 1.
    pub zoom: f64,
}

impl Rect {
    fn scaled(self, by: f64) -> Self {
        Self { x: self.x * by, y: self.y * by, w: self.w * by, h: self.h * by }
    }
}

// Opening and closing only work out where the window goes; `shape::apply`
// moves and resizes it, because tao's own resize re-adds caption styles.
impl Layout {
    pub fn horizontal(&self) -> bool {
        self.orientation == Orientation::Horizontal
    }

    fn page_zoom(&self) -> f64 {
        if self.zoom > 0.0 { self.zoom } else { 1.0 }
    }

    /// The window's size in logical pixels.
    pub fn size(&self) -> (f64, f64) {
        let (w, h) = self.page_size();
        (w * self.page_zoom(), h * self.page_zoom())
    }

    /// Where the sidebar sits in the window, in logical pixels.
    pub fn rail(&self) -> Rect {
        self.page_rail().scaled(self.page_zoom())
    }

    /// Where the open panel sits in the window, in logical pixels.
    pub fn panel(&self) -> Option<Rect> {
        self.page_panel().map(|panel| panel.scaled(self.page_zoom()))
    }

    // The same three in the page's own CSS pixels.
    fn page_size(&self) -> (f64, f64) {
        let (thick, long) = (RAIL_WIDTH, RAIL_LENGTH);
        if self.fixed {
            return if self.horizontal() {
                (long, thick + 2.0 * (PANEL_GAP + BAR_PANEL.1))
            } else {
                (thick + 2.0 * (PANEL_GAP + SIDE_PANEL.0), long)
            };
        }
        if self.minimized {
            return (thick, thick);
        }
        match (self.horizontal(), self.open) {
            (false, false) => (thick, long),
            (false, true) => (thick + PANEL_GAP + SIDE_PANEL.0, long),
            (true, false) => (long, thick),
            (true, true) => (long, thick + PANEL_GAP + BAR_PANEL.1),
        }
    }

    fn page_rail(&self) -> Rect {
        let (w, h) = self.page_size();
        if self.fixed {
            let long = if self.minimized { RAIL_WIDTH } else { RAIL_LENGTH };
            return if self.horizontal() {
                Rect { x: 0.0, y: BAR_PANEL.1 + PANEL_GAP, w: long, h: RAIL_WIDTH }
            } else {
                Rect { x: SIDE_PANEL.0 + PANEL_GAP, y: 0.0, w: RAIL_WIDTH, h: long }
            };
        }
        match (self.horizontal(), self.open && self.flipped) {
            (false, false) => Rect { x: 0.0, y: 0.0, w: RAIL_WIDTH, h },
            (false, true) => Rect { x: w - RAIL_WIDTH, y: 0.0, w: RAIL_WIDTH, h },
            (true, false) => Rect { x: 0.0, y: 0.0, w, h: RAIL_WIDTH },
            (true, true) => Rect { x: 0.0, y: h - RAIL_WIDTH, w, h: RAIL_WIDTH },
        }
    }

    fn page_panel(&self) -> Option<Rect> {
        if !self.open {
            return None;
        }
        let rail = self.page_rail();
        // The panel starts this far past the sidebar's leading edge.
        let after = RAIL_WIDTH + PANEL_GAP;
        Some(match (self.horizontal(), self.flipped) {
            (false, false) => Rect { x: rail.x + after, y: 0.0, w: SIDE_PANEL.0, h: SIDE_PANEL.1 },
            (false, true) => Rect { x: rail.x - PANEL_GAP - SIDE_PANEL.0, y: 0.0, w: SIDE_PANEL.0, h: SIDE_PANEL.1 },
            (true, flipped) => Rect {
                x: (RAIL_LENGTH - BAR_PANEL.0) / 2.0,
                y: if flipped { rail.y - PANEL_GAP - BAR_PANEL.1 } else { rail.y + after },
                w: BAR_PANEL.0,
                h: BAR_PANEL.1,
            },
        })
    }

    /// Where the sidebar sits inside the window, in physical pixels.
    fn rail_offset(&self, scale: f64) -> (i32, i32) {
        let rail = self.rail();
        ((rail.x * scale).round() as i32, (rail.y * scale).round() as i32)
    }

    /// Opens the panel and returns the window's new top-left corner.
    pub fn open(&mut self, window: &Window) -> Option<PhysicalPosition<i32>> {
        let rail = window_position(window).map(|pos| self.rail_position(window, pos));
        self.open_at(window, rail)
    }

    /// Opens the panel beside a sidebar whose top-left corner is `rail`.
    pub fn open_at(&mut self, window: &Window, rail: Option<PhysicalPosition<i32>>) -> Option<PhysicalPosition<i32>> {
        if self.open {
            return None;
        }
        let rail = rail?;
        self.flipped = past_middle(window, self, rail);
        self.open = true;
        if self.fixed {
            return None;
        }
        Some(self.window_for_rail(window, rail))
    }

    /// Folds the panel away and returns the window's new top-left corner.
    pub fn close(&mut self, window: &Window) -> Option<PhysicalPosition<i32>> {
        if !self.open {
            return None;
        }
        let pos = window_position(window)?;
        let rail = self.rail_position(window, pos);
        self.open = false;
        if self.fixed {
            return None;
        }
        Some(self.window_for_rail(window, rail))
    }

    /// Shrinks the widget to its minimize button, folding the panel first, and
    /// returns the window's new top-left corner.
    pub fn minimize(&mut self, window: &Window) -> Option<PhysicalPosition<i32>> {
        let to = self.close(window);
        self.minimized = true;
        to
    }

    /// Brings the full sidebar back. The button may have been dragged near a
    /// screen edge, so the returned corner is moved to where the sidebar fits.
    pub fn restore(&mut self, window: &Window) -> Option<PhysicalPosition<i32>> {
        self.minimized = false;
        let rail = self.rail_position(window, window_position(window)?);
        Some(self.window_for_rail(window, fit_on_monitor(window, self, rail)))
    }

    /// Where the sidebar itself is, given the window's position. This is what
    /// gets saved, so the widget always reopens as a sidebar in the same spot.
    pub fn rail_position(&self, window: &Window, pos: PhysicalPosition<i32>) -> PhysicalPosition<i32> {
        let (dx, dy) = self.rail_offset(window.scale_factor());
        PhysicalPosition::new(pos.x + dx, pos.y + dy)
    }

    /// The window's top-left corner that puts the sidebar at `rail`.
    pub fn window_for_rail(&self, window: &Window, rail: PhysicalPosition<i32>) -> PhysicalPosition<i32> {
        let (dx, dy) = self.rail_offset(window.scale_factor());
        PhysicalPosition::new(rail.x - dx, rail.y - dy)
    }

    /// Script that tells the page how to lay itself out.
    pub fn script(&self) -> String {
        format!(
            "window.glassLayout && window.glassLayout({}, {}, {}, {});",
            self.open,
            self.flipped,
            self.horizontal(),
            self.minimized
        )
    }
}

/// True when the widget's centre is past the middle of its monitor: to the
/// right for a vertical sidebar, below it for a horizontal bar.
fn past_middle(window: &Window, layout: &Layout, pos: PhysicalPosition<i32>) -> bool {
    // Native Wayland cannot move windows to anchor a flipped rail, so keep the
    // rail on the window's top-left edge to avoid jumping on click.
    if is_wayland(window) {
        return false;
    }
    let Some(monitor) = window.current_monitor() else {
        return false;
    };
    let rail_px = (RAIL_WIDTH * layout.page_zoom() * window.scale_factor()).round() as i32;
    if layout.horizontal() {
        pos.y + rail_px / 2 > monitor.position().y + monitor.size().height as i32 / 2
    } else {
        pos.x + rail_px / 2 > monitor.position().x + monitor.size().width as i32 / 2
    }
}

#[cfg(test)]
mod tests {
    use super::{Layout, Orientation, Rect, RAIL_WIDTH, Placement};

    fn layout(orientation: Orientation, open: bool, flipped: bool) -> Layout {
        Layout { open, flipped, orientation, ..Layout::default() }
    }

    #[test]
    fn vertical_panel_opens_beside_the_sidebar() {
        let right = layout(Orientation::Vertical, true, false);
        assert_eq!(right.size(), (436.0, 800.0));
        assert_eq!(right.rail(), Rect { x: 0.0, y: 0.0, w: RAIL_WIDTH, h: 800.0 });
        assert_eq!(right.panel().map(|p| p.x), Some(96.0));

        let left = layout(Orientation::Vertical, true, true);
        assert_eq!(left.rail().x, 436.0 - RAIL_WIDTH);
        assert_eq!(left.panel().map(|p| p.x), Some(0.0));
    }

    #[test]
    fn horizontal_panel_opens_below_or_above_the_bar() {
        let folded = layout(Orientation::Horizontal, false, false);
        assert_eq!(folded.size(), (800.0, RAIL_WIDTH));
        assert!(folded.panel().is_none());

        let below = layout(Orientation::Horizontal, true, false);
        assert_eq!(below.size(), (800.0, 736.0));
        assert_eq!(below.rail(), Rect { x: 0.0, y: 0.0, w: 800.0, h: RAIL_WIDTH });
        assert_eq!(below.panel(), Some(Rect { x: 200.0, y: 96.0, w: 400.0, h: 640.0 }));

        let above = layout(Orientation::Horizontal, true, true);
        assert_eq!(above.rail().y, 736.0 - RAIL_WIDTH);
        assert_eq!(above.panel().map(|p| p.y), Some(0.0));
    }

    #[test]
    fn fixed_window_keeps_the_sidebar_in_the_middle() {
        let mut l = Layout { fixed: true, ..Layout::default() };
        assert_eq!(l.size(), (788.0, 800.0));
        assert_eq!(l.rail().x, 352.0);
        assert!(l.panel().is_none());
        l.open = true;
        assert_eq!(l.rail().x, 352.0);
        assert_eq!(l.panel().map(|p| p.x), Some(448.0));
        l.flipped = true;
        assert_eq!(l.rail().x, 352.0);
        assert_eq!(l.panel().map(|p| p.x), Some(0.0));
        l.orientation = Orientation::Horizontal;
        assert_eq!(l.size(), (800.0, 1388.0));
        assert_eq!(l.rail().y, 652.0);
        assert_eq!(l.panel().map(|p| p.y), Some(0.0));
        l.flipped = false;
        assert_eq!(l.panel().map(|p| p.y), Some(748.0));
    }

    #[test]
    fn window_and_click_area_grow_with_the_page() {
        let l = Layout { fixed: true, open: true, zoom: 1.5, ..Layout::default() };
        assert_eq!(l.size(), (1182.0, 1200.0));
        assert_eq!(l.rail(), Rect { x: 528.0, y: 0.0, w: 126.0, h: 1200.0 });
        assert_eq!(l.panel(), Some(Rect { x: 672.0, y: 0.0, w: 510.0, h: 1200.0 }));
    }

    #[test]
    fn minimized_widget_is_just_one_button() {
        for orientation in [Orientation::Vertical, Orientation::Horizontal] {
            let minimized = Layout { minimized: true, ..layout(orientation, false, true) };
            assert_eq!(minimized.size(), (RAIL_WIDTH, RAIL_WIDTH));
            assert_eq!(minimized.rail(), Rect { x: 0.0, y: 0.0, w: RAIL_WIDTH, h: RAIL_WIDTH });
            assert!(minimized.panel().is_none());
        }
    }

    #[test]
    fn fixed_window_minimizes_in_place() {
        for orientation in [Orientation::Vertical, Orientation::Horizontal] {
            let full = Layout { fixed: true, ..layout(orientation, false, false) };
            let minimized = Layout { minimized: true, ..full };
            assert_eq!(minimized.size(), full.size());
            assert_eq!(minimized.rail(), Rect { w: RAIL_WIDTH, h: RAIL_WIDTH, ..full.rail() });
        }
    }

    #[test]
    fn folded_widget_is_just_the_sidebar() {
        let folded = layout(Orientation::Vertical, false, true);
        assert_eq!(folded.rail(), Rect { x: 0.0, y: 0.0, w: RAIL_WIDTH, h: 800.0 });
    }

    #[test]
    fn layout_files_from_before_the_animated_option_stay_standard() {
        let old: Placement = serde_json::from_str(r#"{"x":10,"y":20,"on_top":true,"tint":40}"#).unwrap();
        assert!(!old.animated);
        assert_eq!((old.x, old.tint), (Some(10), 40));

        let saved = serde_json::to_string(&Placement { animated: true, ..old }).unwrap();
        assert!(serde_json::from_str::<Placement>(&saved).unwrap().animated);
    }
}
