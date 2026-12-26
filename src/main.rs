// Release builds are a windowed app with no console behind them.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod feeds;
mod history;
mod ical;
mod inbox;
mod links;
mod mail;
mod media;
mod package;
mod protocol;
mod secret;
mod shape;
mod startup;
mod store;
mod widget;
mod worker;

use std::path::PathBuf;
use std::time::{Duration, Instant};
use std::sync::Arc;

use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Window, WindowBuilder};
use wry::http::Request;
use wry::WebViewBuilder;

use store::Store;
use widget::{Layout, Orientation, Placement};

const SAVE_DELAY: Duration = Duration::from_millis(500);

/// Messages the page sends through `window.ipc.postMessage`.
#[derive(Debug)]
enum WidgetEvent {
    Drag,
    Close,
    Open,
    Collapse,
    Minimize(bool),
    Pin(bool),
    Tint(u8),
    Animated(bool),
    OpenLink(String),
    Startup(bool),
    NotificationSettings,
    NotificationAccess,
    InboxAllow,
    Media(media::Command),
    Orient(Orientation),
    Zoom(f64),
}

impl WidgetEvent {
    fn parse(message: &str) -> Option<Self> {
        match message {
            "drag" => Some(Self::Drag),
            "close" => Some(Self::Close),
            "open" => Some(Self::Open),
            "collapse" => Some(Self::Collapse),
            "minimize:on" => Some(Self::Minimize(true)),
            "minimize:off" => Some(Self::Minimize(false)),
            "pin:on" => Some(Self::Pin(true)),
            "pin:off" => Some(Self::Pin(false)),
            "motion:animated" => Some(Self::Animated(true)),
            "motion:standard" => Some(Self::Animated(false)),
            "startup:on" => Some(Self::Startup(true)),
            "startup:off" => Some(Self::Startup(false)),
            "settings:notifications" => Some(Self::NotificationSettings),
            "settings:notification-access" => Some(Self::NotificationAccess),
            "inbox:allow" => Some(Self::InboxAllow),
            "layout:vertical" => Some(Self::Orient(Orientation::Vertical)),
            "layout:horizontal" => Some(Self::Orient(Orientation::Horizontal)),
            other if other.starts_with("tint:") => {
                let value: u8 = other["tint:".len()..].parse().ok()?;
                Some(Self::Tint(value.min(100)))
            }
            other if other.starts_with("zoom:") => {
                let value: f64 = other["zoom:".len()..].parse().ok()?;
                (0.5..=8.0).contains(&value).then_some(Self::Zoom(value))
            }
            other if other.starts_with("open:") => {
                let url = &other["open:".len()..];
                history::ai_service(url).map(|_| Self::OpenLink(url.to_string()))
            }
            other if other.starts_with("media:") => media::Command::parse(&other["media:".len()..]).map(Self::Media),
            other if other.starts_with("page:") => links::page(&other["page:".len()..]).map(Self::OpenLink),
            other if other.starts_with("wa:") => links::whatsapp_message(&other["wa:".len()..]).map(Self::OpenLink),
            other if other.starts_with("tg:") => links::telegram_chat(&other["tg:".len()..]).map(Self::OpenLink),
            other => {
                let service = other.strip_prefix("ai:")?;
                links::AI_PAGES.iter().find(|(name, _)| *name == service).map(|(_, url)| Self::OpenLink(url.to_string()))
            }
        }
    }
}

/// Turns the sidebar into a bar or back, keeping it where it was (moved just
/// enough to stay on screen) and reopening the panel if it was open. Returns
/// the sidebar's new position.
fn reorient(window: &Window, webview: &wry::WebView, layout: &mut Layout, to: Orientation) -> Option<tao::dpi::PhysicalPosition<i32>> {
    let was_open = layout.open;
    let rail = widget::window_position(window).map(|pos| layout.rail_position(window, pos));
    layout.open = false;
    layout.orientation = to;
    let rail = rail.map(|pos| widget::fit_on_monitor(window, layout, pos));
    shape::apply(window, layout, rail.map(|r| layout.window_for_rail(window, r)));
    if was_open {
        let moved = layout.open_at(window, rail);
        shape::apply(window, layout, moved);
    }
    tell_page(webview, layout);
    rail
}

/// Turns opening at sign-in on or off, then tells the page what actually happened.
fn apply_startup(webview: &wry::WebView, on: bool, data: Option<&PathBuf>) {
    let result = match data {
        Some(path) => startup::set(on, path),
        None => Err(std::io::Error::other("the data file could not be opened")),
    };
    let error = match result {
        Ok(()) => serde_json::Value::Null,
        Err(e) => serde_json::Value::String(format!("Could not change this setting: {e}")),
    };
    let script = format!("window.glassStartup({}, {error});", startup::is_on());
    if let Err(e) = webview.evaluate_script(&script) {
        eprintln!("could not update the page: {e}");
    }
}

fn set_layer(window: &Window, on_top: bool) {
    window.set_always_on_bottom(!on_top);
    window.set_always_on_top(on_top);
}

/// Opens through the shell from this process, which owns the click, so Windows
/// lets the browser come to the front. Handing the link to explorer.exe instead
/// opened it in a background tab behind whatever window was already in front.
#[cfg(windows)]
fn shell_open(url: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (verb, target) = (wide("open"), wide(url));
    // SAFETY: both strings are NUL-terminated and outlive the call.
    let code = unsafe {
        ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), target.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL)
    } as isize;
    // ShellExecuteW reports failure as a value of 32 or less.
    if code <= 32 {
        eprintln!("could not open {url}: ShellExecute error {code}");
    }
}

#[cfg(not(windows))]
fn shell_open(url: &str) {
    let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    if let Err(e) = std::process::Command::new(opener).arg(url).spawn() {
        eprintln!("could not open {url}: {e}");
    }
}

/// Tells the page which edge the sidebar hugs, without opening the panel yet.
fn side_page(webview: &wry::WebView, layout: &Layout) {
    let script = format!("window.glassSide && window.glassSide({});", layout.flipped);
    if let Err(e) = webview.evaluate_script(&script) {
        eprintln!("could not update the page side: {e}");
    }
}

fn tell_page(webview: &wry::WebView, layout: &Layout) {
    if let Err(e) = webview.evaluate_script(&layout.script()) {
        eprintln!("could not update the page layout: {e}");
    }
}

fn main() -> wry::Result<()> {
    // Wayland hides global window coordinates and ignores set_outer_position(),
    // so the widget cannot remember its spot, anchor the rail when opening, or
    // tell which side of the screen it sits on. Prefer X11/XWayland when
    // available unless the user explicitly chose a GDK backend.
    #[cfg(target_os = "linux")]
    if std::env::var_os("GDK_BACKEND").is_none() && std::env::var_os("DISPLAY").is_some() {
        std::env::set_var("GDK_BACKEND", "x11");
    }

    let data_file = package::data_path();
    let placement_file = data_file
        .as_ref()
        .map(|p| Placement::path_for(p))
        .unwrap_or_else(|_| PathBuf::from("widget.json"));
    let mut placement = Placement::load(&placement_file);
    let startup_data = data_file.as_ref().ok().cloned();
    if let Some(path) = &startup_data {
        startup::keep_current(path);
    }
    let player = media::start();
    let app = data_file.and_then(Store::open).map(|store| {
        let store = Arc::new(store);
        let background = protocol::Background {
            feeds: feeds::start(Arc::clone(&store)),
            recents: history::start(Arc::clone(&store)),
            inbox: inbox::start(Arc::clone(&store)),
            mail: mail::start(Arc::clone(&store)),
            media: Arc::clone(&player),
        };
        (store, background)
    });

    // The notification prompt must come from the window's thread, which runs the event loop.
    let inbox = app.as_ref().ok().map(|(_, background)| Arc::clone(&background.inbox));
    let event_loop = EventLoopBuilder::<WidgetEvent>::with_user_event().build();
    let builder = WindowBuilder::new();
    // tao's frameless "shadow" mode keeps an invisible resize border inside the
    // window, which would push the sidebar off-centre within its pill shape.
    #[cfg(windows)]
    let builder = {
        use tao::platform::windows::{IconExtWindows, WindowBuilderExtWindows};
        // Resource 1 is the icon build.rs embeds in the exe.
        let icon = tao::window::Icon::from_resource(1, None).map_err(|e| eprintln!("could not load the app icon: {e}")).ok();
        builder.with_undecorated_shadow(false).with_window_icon(icon)
    };
    let mut layout = Layout {
        orientation: placement.orientation,
        fixed: cfg!(target_os = "linux"),
        ..Layout::default()
    };
    #[cfg(target_os = "linux")]
    {
        layout.zoom = shape::expected_zoom();
    }
    let (width, height) = layout.size();
    let window = builder
        .with_title("Glass")
        .with_inner_size(LogicalSize::new(width, height))
        .with_resizable(false)
        .with_decorations(false)
        .with_transparent(true)
        .with_visible(false)
        .build(&event_loop)
        .expect("the OS refused to create a window");
    shape::suppress_frame_painting(&window);

    let start = placement
        .position()
        .filter(|&pos| widget::is_visible(&window, pos))
        .or_else(|| widget::default_position(&window, &layout));
    if let Some(pos) = start {
        let rail = widget::fit_on_monitor(&window, &layout, pos);
        let corner = layout.window_for_rail(&window, rail);
        window.set_outer_position(corner);
        #[cfg(target_os = "linux")]
        shape::place_when_shown(&window, corner);
    }
    set_layer(&window, placement.on_top);

    let protocol = move |_id: wry::WebViewId, request: Request<Vec<u8>>| match &app {
        Ok((store, background)) => protocol::handle(store, background, &request),
        Err(e) => protocol::error_page(&e.to_string()),
    };
    let proxy = event_loop.create_proxy();
    let ipc = move |request: Request<String>| match WidgetEvent::parse(request.body()) {
        Some(event) => {
            if proxy.send_event(event).is_err() {
                eprintln!("widget is shutting down; ignored {:?}", request.body());
            }
        }
        None => eprintln!("unknown widget message {:?}", request.body()),
    };

    // The packaged build cannot write next to its exe, where the web view keeps its cache by default.
    let mut web_context = package::web_view_dir().map(|dir| wry::WebContext::new(Some(dir)));
    let builder = match web_context.as_mut() {
        Some(context) => WebViewBuilder::new_with_web_context(context),
        None => WebViewBuilder::new(),
    };
    let builder = builder
        .with_custom_protocol(String::from("app"), protocol)
        .with_ipc_handler(ipc)
        .with_initialization_script(format!(
            "window.__glass = {{ onTop: {}, tint: {}, startup: {}, horizontal: {}, fixed: {}, animated: {} }};",
            placement.on_top,
            placement.tint,
            startup::is_on(),
            layout.horizontal(),
            layout.fixed,
            placement.animated
        ))
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_url("app://localhost/");
    #[cfg(not(target_os = "linux"))]
    let webview = builder.build(&window)?;
    #[cfg(target_os = "linux")]
    let webview = {
        use tao::platform::unix::WindowExtUnix;
        use wry::WebViewBuilderExtUnix;
        let vbox = window.default_vbox().expect("the GTK window has no default box");
        builder.build_gtk(vbox)?
    };
    window.set_visible(true);
    // Shape only once visible: showing the window makes tao re-apply styles.
    shape::apply(&window, &layout, None);

    // Moves and slider drags fire many events; save once they settle.
    let mut save_at: Option<Instant> = None;
    // Set when the widget lands on a monitor with different display scaling;
    // the shape is recut once Windows has applied the new size.
    let mut reshape = false;
    let settle = || Some(Instant::now() + SAVE_DELAY);

    event_loop.run(move |event, _, control_flow| {
        let mut close = false;
        match event {
            Event::UserEvent(WidgetEvent::Drag) => {
                if let Err(e) = window.drag_window() {
                    eprintln!("could not start dragging: {e}");
                }
            }
            Event::UserEvent(WidgetEvent::Orient(to)) if to != layout.orientation => {
                if let Some(rail) = reorient(&window, &webview, &mut layout, to) {
                    placement.remember(rail);
                }
                placement.orientation = to;
                placement.save(&placement_file);
            }
            // The page's pixel ratio includes the window's own scale.
            Event::UserEvent(WidgetEvent::Zoom(ratio)) => {
                let zoom = ratio / window.scale_factor();
                if (zoom - layout.zoom).abs() > 0.01 {
                    let rail = widget::window_position(&window).map(|pos| layout.rail_position(&window, pos));
                    layout.zoom = zoom;
                    let to = rail.map(|pos| layout.window_for_rail(&window, widget::fit_on_monitor(&window, &layout, pos)));
                    shape::apply(&window, &layout, to);
                }
            }
            Event::UserEvent(WidgetEvent::Startup(on)) => apply_startup(&webview, on, startup_data.as_ref()),
            Event::UserEvent(WidgetEvent::Pin(on_top)) => {
                placement.on_top = on_top;
                shape::without_shape(&window, &layout, || set_layer(&window, on_top));
                placement.save(&placement_file);
            }
            Event::UserEvent(WidgetEvent::Close) => close = true,
            Event::UserEvent(WidgetEvent::Minimize(on)) if on != layout.minimized => {
                let to = if on { layout.minimize(&window) } else { layout.restore(&window) };
                shape::apply(&window, &layout, to);
                tell_page(&webview, &layout);
            }
            // The page pins the sidebar to the side it stays on *before* the
            // window grows or shrinks, so the sidebar never slides across the
            // window while the new size and the new layout arrive one by one.
            Event::UserEvent(WidgetEvent::Open) => {
                // A finished focus session opens the panel even while minimized.
                if layout.minimized {
                    let to = layout.restore(&window);
                    shape::apply(&window, &layout, to);
                }
                let to = layout.open(&window);
                side_page(&webview, &layout);
                shape::apply(&window, &layout, to);
                tell_page(&webview, &layout);
            }
            Event::UserEvent(WidgetEvent::Collapse) => {
                let to = layout.close(&window);
                tell_page(&webview, &layout);
                shape::apply(&window, &layout, to);
            }
            // The page draws the tint itself; the shell only remembers it.
            Event::UserEvent(WidgetEvent::Tint(tint)) => {
                placement.tint = tint;
                save_at = settle();
            }
            Event::UserEvent(WidgetEvent::Animated(animated)) => {
                placement.animated = animated;
                placement.save(&placement_file);
            }
            Event::UserEvent(WidgetEvent::OpenLink(url)) => shell_open(&url),
            // Windows has no supported switch for Do not disturb; open the page that has it.
            Event::UserEvent(WidgetEvent::NotificationSettings) => shell_open("ms-settings:notifications"),
            Event::UserEvent(WidgetEvent::NotificationAccess) => shell_open("ms-settings:privacy-notifications"),
            Event::UserEvent(WidgetEvent::InboxAllow) => match &inbox {
                Some(inbox) => inbox.request_access(),
                None => eprintln!("recent messages are unavailable because the data file could not be opened"),
            },
            Event::UserEvent(WidgetEvent::Media(command)) => player.send(command),
            Event::WindowEvent { event: WindowEvent::Moved(pos), .. } => {
                if !widget::is_wayland(&window) {
                    placement.remember(layout.rail_position(&window, pos));
                    save_at = settle();
                }
            }
            Event::WindowEvent {
                event: WindowEvent::ScaleFactorChanged { scale_factor, new_inner_size },
                ..
            } => {
                *new_inner_size = shape::size_for(&layout, scale_factor);
                reshape = true;
            }
            Event::WindowEvent { event: WindowEvent::Resized(_), .. } if reshape => {
                reshape = false;
                shape::apply(&window, &layout, None);
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => close = true,
            _ => {}
        }
        if close {
            placement.save(&placement_file);
            *control_flow = ControlFlow::Exit;
            return;
        }
        *control_flow = match save_at {
            Some(at) if Instant::now() >= at => {
                placement.save(&placement_file);
                save_at = None;
                ControlFlow::Wait
            }
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        };
    });
}

#[cfg(test)]
mod tests {
    use super::{Orientation, WidgetEvent};

    #[test]
    fn tint_is_parsed_and_capped() {
        assert!(matches!(WidgetEvent::parse("tint:0"), Some(WidgetEvent::Tint(0))));
        assert!(matches!(WidgetEvent::parse("tint:250"), Some(WidgetEvent::Tint(100))));
        assert!(WidgetEvent::parse("tint:abc").is_none());
        assert!(WidgetEvent::parse("tint:-1").is_none());
        assert!(matches!(WidgetEvent::parse("zoom:1.45"), Some(WidgetEvent::Zoom(z)) if z == 1.45));
        assert!(WidgetEvent::parse("zoom:0").is_none());
        assert!(WidgetEvent::parse("zoom:NaN").is_none());
    }

    #[test]
    fn shell_settings_messages_are_exact() {
        assert!(matches!(WidgetEvent::parse("minimize:on"), Some(WidgetEvent::Minimize(true))));
        assert!(matches!(WidgetEvent::parse("minimize:off"), Some(WidgetEvent::Minimize(false))));
        assert!(matches!(WidgetEvent::parse("settings:notifications"), Some(WidgetEvent::NotificationSettings)));
        assert!(matches!(WidgetEvent::parse("startup:on"), Some(WidgetEvent::Startup(true))));
        assert!(WidgetEvent::parse("settings:ms-settings:privacy").is_none());
        assert!(matches!(WidgetEvent::parse("layout:horizontal"), Some(WidgetEvent::Orient(Orientation::Horizontal))));
        assert!(WidgetEvent::parse("layout:diagonal").is_none());
        assert!(matches!(WidgetEvent::parse("motion:animated"), Some(WidgetEvent::Animated(true))));
        assert!(matches!(WidgetEvent::parse("motion:standard"), Some(WidgetEvent::Animated(false))));
        assert!(WidgetEvent::parse("motion:fast").is_none());
        assert!(matches!(WidgetEvent::parse("media:next"), Some(WidgetEvent::Media(super::media::Command::Next))));
        assert!(WidgetEvent::parse("media:stop").is_none());
    }

    #[test]
    fn only_known_ai_pages_open() {
        let opens = |message: &str| match WidgetEvent::parse(message) {
            Some(WidgetEvent::OpenLink(url)) => Some(url),
            _ => None,
        };
        assert_eq!(opens("ai:claude").as_deref(), Some("https://claude.ai/recents"));
        assert_eq!(opens("open:https://claude.ai/chat/abc").as_deref(), Some("https://claude.ai/chat/abc"));
        assert!(opens("ai:https://example.com").is_none());
        assert!(opens("ai:").is_none());
        assert!(opens("open:https://example.com/").is_none());
        assert!(opens("open:file:///C:/Windows/notepad.exe").is_none());
        assert_eq!(opens("page:github").as_deref(), Some("https://github.com/danny19862025/glass-dashboard"));
        assert!(opens("page:file:///C:/Windows").is_none());
        assert!(opens("wa:61400111222\nSee you at 6").is_some_and(|url| url.ends_with("See%20you%20at%206")));
        assert!(opens("wa:0400111222").is_none());
    }
}
