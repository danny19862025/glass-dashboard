use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tao::dpi::PhysicalPosition;
use tao::window::Window;

/// Where the widget sits and whether it floats over other windows.
/// Kept apart from the dashboard data so a bad layout file never touches it.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Placement {
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub on_top: bool,
    /// Glass tint from the Settings slider, 0 (fully transparent) to 100.
    pub tint: u8,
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
pub fn default_position(window: &Window) -> Option<PhysicalPosition<i32>> {
    let monitor = window.primary_monitor().or_else(|| window.current_monitor())?;
    let margin = (24.0 * monitor.scale_factor()) as i32;
    let width = (RAIL_WIDTH * monitor.scale_factor()).round() as i32;
    Some(PhysicalPosition::new(
        monitor.position().x + monitor.size().width as i32 - width - margin,
        monitor.position().y + margin,
    ))
}

pub const RAIL_WIDTH: f64 = 84.0;
pub const PANEL_GAP: f64 = 12.0;
/// Full window width when open: sidebar, gap and the panel card.
pub const PANEL_WIDTH: f64 = RAIL_WIDTH + PANEL_GAP + 340.0;
pub const PANEL_RADIUS: f64 = 24.0;
pub const HEIGHT: f64 = 800.0;

/// Whether the panel is open, and which side of it the sidebar sits on.
/// The sidebar keeps its place on screen; the panel opens toward the middle
/// of the monitor so it never spills off the edge.
#[derive(Debug, Clone, Copy, Default)]
pub struct Layout {
    pub open: bool,
    pub rail_right: bool,
}

// Opening and closing only work out where the window goes; `shape::apply`
// moves and resizes it, because tao's own resize re-adds caption styles.
impl Layout {
    /// Opens the panel and returns the window's new top-left corner.
    pub fn open(&mut self, window: &Window) -> Option<PhysicalPosition<i32>> {
        if self.open {
            return None;
        }
        self.rail_right = rail_belongs_right(window);
        self.open = true;
        let pos = window.outer_position().ok()?;
        Some(if self.rail_right { PhysicalPosition::new(pos.x - growth(window), pos.y) } else { pos })
    }

    /// Folds the panel away and returns the window's new top-left corner.
    pub fn close(&mut self, window: &Window) -> Option<PhysicalPosition<i32>> {
        if !self.open {
            return None;
        }
        self.open = false;
        let pos = window.outer_position().ok()?;
        Some(if self.rail_right { PhysicalPosition::new(pos.x + growth(window), pos.y) } else { pos })
    }

    /// Where the sidebar itself is, given the window's position. This is what
    /// gets saved, so the widget always reopens as a sidebar in the same spot.
    pub fn rail_position(&self, window: &Window, pos: PhysicalPosition<i32>) -> PhysicalPosition<i32> {
        if self.open && self.rail_right {
            PhysicalPosition::new(pos.x + growth(window), pos.y)
        } else {
            pos
        }
    }

    /// Script that tells the page how to lay itself out.
    pub fn script(&self) -> String {
        format!("window.glassLayout && window.glassLayout({}, {});", self.open, self.rail_right)
    }
}

fn growth(window: &Window) -> i32 {
    ((PANEL_WIDTH - RAIL_WIDTH) * window.scale_factor()).round() as i32
}

fn rail_belongs_right(window: &Window) -> bool {
    let (Some(monitor), Ok(pos)) = (window.current_monitor(), window.outer_position()) else {
        return false;
    };
    let monitor_mid = monitor.position().x + monitor.size().width as i32 / 2;
    pos.x + window.outer_size().width as i32 / 2 > monitor_mid
}
