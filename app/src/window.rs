//! The main window and the small panel over the tray icon. Both exist only while they are
//! needed: the browser engine takes most of the memory, the tray alone a few megabytes.
use desktopus_core::store::Store;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconEvent};
use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// Which windows hold changes that are not on the device yet: main, tray.
static UNSAVED: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];
/// The user closed the main window while it held such changes.
static CLOSING: AtomicBool = AtomicBool::new(false);
/// Whether the page in the main window listens to events by now.
static LISTENS: AtomicBool = AtomicBool::new(false);
/// The device a main window that is still starting should open.
static OPEN: Mutex<Option<String>> = Mutex::new(None);

/// Creating a window from an event handler can lock up on Windows, so that happens on a thread.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

#[tauri::command]
pub fn unsaved(window: WebviewWindow, on: bool) {
    let tray = window.label() == "tray";
    UNSAVED[usize::from(tray)].store(on, SeqCst);
    if on {
        return;
    }
    // Nothing is left to wait for, so a window that nobody sees can go.
    if tray {
        if !WANTED.load(SeqCst) {
            forget_later(window.app_handle());
        }
    } else if CLOSING.load(SeqCst) {
        std::thread::spawn(move || {
            let _guard = ONE_AT_A_TIME.lock();
            if CLOSING.load(SeqCst) && !UNSAVED[0].load(SeqCst) {
                let _ = window.destroy();
            }
        });
    }
}

/// Closing the main window only hides it for as long as it holds changes.
pub fn keep_hidden(window: &tauri::Window) -> bool {
    let keep = window.label() == "main" && UNSAVED[0].load(SeqCst);
    CLOSING.store(keep, SeqCst);
    keep
}

pub fn show(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let _guard = ONE_AT_A_TIME.lock();
        CLOSING.store(false, SeqCst);
        let window = app.get_webview_window("main").or_else(|| {
            let theme = chosen_theme();
            let w = WebviewWindowBuilder::from_config(&app, &app.config().app.windows[0]).ok()?.visible(false).theme(theme).build().ok()?;
            // Before the page is there, so that nothing flashes white in the dark.
            background(&w, theme);
            fit(&w);
            Some(w)
        });
        if let Some(w) = window {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
    });
}

/// Keeps a new window on its screen when that is smaller, for example one that stands upright.
fn fit(w: &WebviewWindow) {
    let (Ok(Some(m)), Ok(outer), Ok(inner)) = (w.current_monitor(), w.outer_size(), w.inner_size()) else { return };
    let (work, frame) = (m.work_area(), (outer.width - inner.width, outer.height - inner.height));
    let (width, height) = (outer.width.min(work.size.width), outer.height.min(work.size.height));
    if (width, height) != (outer.width, outer.height) {
        let _ = w.set_size(PhysicalSize::new(width - frame.0, height - frame.1));
    }
    let middle = |at: i32, room: u32, size: u32| at + (room - size) as i32 / 2;
    let _ = w.set_position(PhysicalPosition::new(middle(work.position.x, work.size.width, width), middle(work.position.y, work.size.height, height)));
}

/// The main window is gone.
pub fn closed() {
    LISTENS.store(false, SeqCst);
    UNSAVED[0].store(false, SeqCst);
}

/// Shows the main window on one device, or as it is when the id is empty.
#[tauri::command]
pub fn open_device(app: AppHandle, id: String) {
    hide(&app);
    if id.is_empty() {
        // Nothing to say to the page.
    } else if LISTENS.load(SeqCst) {
        let _ = app.emit_to("main", "open-device", id);
    } else {
        *OPEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(id);
    }
    show(&app);
}

/// The main page asks this once, when it listens to `open-device`.
#[tauri::command]
pub fn take_open_device() -> Option<String> {
    LISTENS.store(true, SeqCst);
    OPEN.lock().unwrap_or_else(|e| e.into_inner()).take()
}

// ---- Light and dark ----

fn theme_file() -> std::path::PathBuf {
    Store::system().home().join("theme.txt")
}

fn chosen(word: Option<&str>) -> Option<Theme> {
    match word {
        Some("light") => Some(Theme::Light),
        Some("dark") => Some(Theme::Dark),
        _ => None,
    }
}

/// None follows the system.
fn chosen_theme() -> Option<Theme> {
    chosen(std::fs::read_to_string(theme_file()).ok().as_deref())
}

/// The two backgrounds of `appTheme` in ui/theme.js.
fn background(w: &WebviewWindow, theme: Option<Theme>) {
    let dark = theme.or_else(|| w.theme().ok()) == Some(Theme::Dark);
    let _ = w.set_background_color(Some(if dark { Color(0x10, 0x12, 0x15, 255) } else { Color(0xec, 0xee, 0xf0, 255) }));
}

/// The page keeps the choice itself. This is for the title bar and for the next start.
#[tauri::command]
pub fn window_theme(app: AppHandle, theme: Option<String>) {
    let theme = chosen(theme.as_deref());
    let _ = match theme {
        Some(t) => std::fs::create_dir_all(Store::system().home()).and_then(|_| std::fs::write(theme_file(), t.to_string())),
        None => std::fs::remove_file(theme_file()),
    };
    for label in ["main", "tray"] {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.set_theme(theme);
            if label == "main" {
                background(&w, theme);
            }
        }
    }
}

// ---- The panel over the tray icon ----

/// Around the panel. Its shadow is drawn in there where the window is transparent.
const GAP: f64 = 16.0;
const WIDTH: f64 = 416.0;
/// A transparent window is always this high and the panel sits at its end, so it never jumps
/// when its content changes. A solid one follows the height of the page.
const HEIGHT: f64 = 680.0;
const CLEAR: bool = cfg!(windows);
/// A hidden panel opens at once. After this time it is not worth its memory any more.
const KEEP: Duration = Duration::from_secs(30);

/// Left, top, right, bottom in screen pixels.
type Area = [f64; 4];

struct Panel {
    icon: Area,
    height: f64,
    hidden_at: Option<Instant>,
    /// The button went down while the panel was open.
    closing: bool,
}
static PANEL: Mutex<Panel> = Mutex::new(Panel { icon: [0.0; 4], height: HEIGHT, hidden_at: None, closing: false });
/// The user opened it and has not closed it since.
static WANTED: AtomicBool = AtomicBool::new(false);
/// Counts up when it opens or closes, so an old timer does nothing.
static TURN: AtomicU32 = AtomicU32::new(0);

fn panel() -> std::sync::MutexGuard<'static, Panel> {
    PANEL.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn clicked(app: &AppHandle, event: TrayIconEvent) {
    let TrayIconEvent::Click { button: MouseButton::Left, button_state, rect, .. } = event else { return };
    if button_state == MouseButtonState::Down {
        // The press already took the focus away and so closed the panel. It must not open it again.
        let mut p = panel();
        p.closing = WANTED.load(SeqCst) || p.hidden_at.is_some_and(|t| t.elapsed() < Duration::from_millis(300));
        return;
    }
    if std::mem::take(&mut panel().closing) {
        return hide(app);
    }
    let (at, size) = (rect.position.to_physical::<f64>(1.0), rect.size.to_physical::<f64>(1.0));
    panel().icon = [at.x, at.y, at.x + size.width, at.y + size.height];
    WANTED.store(true, SeqCst);
    TURN.fetch_add(1, SeqCst);
    let app = app.clone();
    std::thread::spawn(move || {
        let _guard = ONE_AT_A_TIME.lock();
        if let Some(w) = app.get_webview_window("tray") {
            let _ = app.emit_to("tray", "tray-show", settle(&app, &w));
            appear(&w);
        } else if let Some(w) = build(&app) {
            // The page calls tray_ready when there is something to see.
            settle(&app, &w);
            forget_later(&app);
        }
    });
}

fn build(app: &AppHandle) -> Option<WebviewWindow> {
    let top = spot(app).is_some_and(|s| s.top);
    let url = format!("tray.html?{}{}", if CLEAR { "clear" } else { "solid" }, if top { "&top" } else { "" });
    UNSAVED[1].store(false, SeqCst);
    let builder = WebviewWindowBuilder::new(app, "tray", WebviewUrl::App(url.into()))
        .title("Desktopus")
        .theme(chosen_theme())
        .visible(false)
        .decorations(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .shadow(!CLEAR);
    #[cfg(not(target_os = "macos"))]
    let builder = builder.transparent(CLEAR);
    builder.build().ok()
}

struct Spot {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    /// The taskbar is at the top, so the panel hangs down.
    top: bool,
}

fn spot(app: &AppHandle) -> Option<Spot> {
    let (icon, height) = { let p = panel(); (p.icon, p.height) };
    let (x, y) = ((icon[0] + icon[2]) / 2.0, (icon[1] + icon[3]) / 2.0);
    let area = |at: &PhysicalPosition<i32>, size: &PhysicalSize<u32>| {
        let (x, y) = (f64::from(at.x), f64::from(at.y));
        [x, y, x + f64::from(size.width), y + f64::from(size.height)]
    };
    let monitors = app.available_monitors().ok()?;
    let here = monitors.iter().find(|m| { let a = area(m.position(), m.size()); x >= a[0] && x < a[2] && y >= a[1] && y < a[3] });
    let m = here.or(monitors.first())?;
    let work = m.work_area();
    let room = if CLEAR { 2.0 * GAP } else { 0.0 };
    let gap = if CLEAR { 0.0 } else { GAP };
    let s = m.scale_factor();
    Some(place(icon, area(m.position(), m.size()), area(&work.position, &work.size), [(WIDTH + room) * s, height * s], gap * s))
}

/// Next to the taskbar, centred on the icon, and always inside the work area.
fn place(icon: Area, screen: Area, work: Area, [width, height]: [f64; 2], gap: f64) -> Spot {
    let (x, y) = ((icon[0] + icon[2]) / 2.0, (icon[1] + icon[3]) / 2.0);
    let bars = [work[0] - screen[0], work[1] - screen[1], screen[2] - work[2], screen[3] - work[3]];
    // A taskbar that hides itself takes no room. Then the icon tells where it is.
    let hides = bars.iter().all(|b| *b <= 0.0);
    let far = if hides { [screen[0] - x, screen[1] - y, x - screen[2], y - screen[3]] } else { bars };
    let side = (0..4).max_by(|a, b| far[*a].total_cmp(&far[*b])).unwrap_or(3);
    let mut free = work;
    if hides {
        // Left and top end where the icon ends, right and bottom where it starts.
        free[side] = if side < 2 { icon[side + 2].max(work[side]) } else { icon[side - 2].min(work[side]) };
    }
    let height = height.min(free[3] - free[1] - 2.0 * gap);
    let within = |v: f64, low: f64, high: f64| v.min(high).max(low);
    let (left, right) = (free[0] + gap, free[2] - gap - width);
    let (upper, lower) = (free[1] + gap, free[3] - gap - height);
    let (x, y) = match side {
        0 => (left, within(y - height / 2.0, upper, lower)),
        1 => (within(x - width / 2.0, left, right), upper),
        2 => (right, within(y - height / 2.0, upper, lower)),
        _ => (within(x - width / 2.0, left, right), lower),
    };
    Spot { x, y, width, height, top: side == 1 }
}

/// Returns whether the panel hangs from the top.
fn settle(app: &AppHandle, w: &WebviewWindow) -> bool {
    let Some(s) = spot(app) else { return false };
    let at = PhysicalPosition::new(s.x.round() as i32, s.y.round() as i32);
    // Moving to a screen with another scale changes the size, and a new size can move it.
    let _ = w.set_position(at);
    let _ = w.set_size(PhysicalSize::new(s.width.round() as u32, s.height.round() as u32));
    let _ = w.set_position(at);
    s.top
}

fn appear(w: &WebviewWindow) {
    if WANTED.load(SeqCst) {
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// The page is drawn, or in a solid window has a new height.
#[tauri::command]
pub async fn tray_ready(app: AppHandle, window: WebviewWindow, height: f64) {
    if window.label() != "tray" {
        return;
    }
    if !CLEAR {
        panel().height = height.clamp(100.0, 2000.0);
        settle(&app, &window);
    }
    if !window.is_visible().unwrap_or(false) {
        appear(&window);
    }
}

pub fn hide(app: &AppHandle) {
    if !WANTED.swap(false, SeqCst) {
        return;
    }
    panel().hidden_at = Some(Instant::now());
    TURN.fetch_add(1, SeqCst);
    if let Some(w) = app.get_webview_window("tray") {
        let _ = w.hide();
        let _ = app.emit_to("tray", "tray-hide", ());
    }
    forget_later(app);
}

#[tauri::command]
pub fn hide_tray(app: AppHandle) {
    hide(&app);
}

/// Frees the window when nobody opened it again. Also one whose page never got ready.
fn forget_later(app: &AppHandle) {
    let (app, turn) = (app.clone(), TURN.load(SeqCst));
    std::thread::spawn(move || {
        std::thread::sleep(KEEP);
        let _guard = ONE_AT_A_TIME.lock();
        let Some(w) = app.get_webview_window("tray") else { return };
        // With changes on their way to the device, `unsaved` starts this again.
        if TURN.load(SeqCst) == turn && !UNSAVED[1].load(SeqCst) && !w.is_visible().unwrap_or(false) {
            WANTED.store(false, SeqCst);
            let _ = w.destroy();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = [0.0, 0.0, 1920.0, 1080.0];
    const SIZE: [f64; 2] = [448.0, 680.0];

    fn at(icon: [f64; 2], screen: Area, work: Area, size: [f64; 2], gap: f64) -> (f64, f64, f64, bool) {
        let s = place([icon[0] - 12.0, icon[1] - 20.0, icon[0] + 12.0, icon[1] + 20.0], screen, work, size, gap);
        assert!(s.x >= work[0] && s.y >= work[1] && s.x + s.width <= work[2] && s.y + s.height <= work[3], "{} {}", s.x, s.y);
        (s.x, s.y, s.height, s.top)
    }

    #[test]
    fn the_panel_sits_beside_the_taskbar_on_every_side() {
        // Near the corner, in the middle, and an icon in the little window above the taskbar.
        assert_eq!(at([1700.0, 1056.0], SCREEN, [0.0, 0.0, 1920.0, 1032.0], SIZE, 0.0), (1472.0, 352.0, 680.0, false));
        assert_eq!(at([960.0, 1056.0], SCREEN, [0.0, 0.0, 1920.0, 1032.0], SIZE, 0.0), (736.0, 352.0, 680.0, false));
        assert_eq!(at([1600.0, 960.0], SCREEN, [0.0, 0.0, 1920.0, 1032.0], SIZE, 0.0), (1376.0, 352.0, 680.0, false));
        assert_eq!(at([1700.0, 20.0], SCREEN, [0.0, 40.0, 1920.0, 1080.0], SIZE, 16.0), (1456.0, 56.0, 680.0, true));
        assert_eq!(at([24.0, 1000.0], SCREEN, [48.0, 0.0, 1920.0, 1080.0], SIZE, 0.0), (48.0, 400.0, 680.0, false));
        assert_eq!(at([1896.0, 500.0], SCREEN, [0.0, 0.0, 1872.0, 1080.0], SIZE, 0.0), (1424.0, 160.0, 680.0, false));
        // The taskbar hides itself.
        assert_eq!(at([1700.0, 1056.0], SCREEN, SCREEN, SIZE, 0.0), (1472.0, 356.0, 680.0, false));
        assert_eq!(at([1000.0, 24.0], SCREEN, SCREEN, SIZE, 0.0), (776.0, 44.0, 680.0, true));
        assert_eq!(at([20.0, 700.0], SCREEN, SCREEN, SIZE, 0.0), (32.0, 360.0, 680.0, false));
    }

    #[test]
    fn it_fits_small_and_second_screens() {
        // A second screen on the left at 150%, and one that is too low for the panel.
        let second = [-2560.0, 200.0, 0.0, 1640.0];
        assert_eq!(at([-100.0, 1610.0], second, [-2560.0, 200.0, 0.0, 1568.0], [672.0, 1020.0], 0.0), (-672.0, 548.0, 1020.0, false));
        assert_eq!(at([1300.0, 750.0], [0.0, 0.0, 1366.0, 768.0], [0.0, 0.0, 1366.0, 600.0], SIZE, 16.0), (902.0, 16.0, 568.0, false));
    }

    #[test]
    fn a_device_waits_for_a_starting_window_once() {
        *OPEN.lock().unwrap() = Some("1d57:fa60".into());
        assert_eq!(take_open_device().as_deref(), Some("1d57:fa60"));
        assert!(LISTENS.load(SeqCst));
        assert_eq!(take_open_device(), None);
        closed();
        assert!(!LISTENS.load(SeqCst));
    }

    #[test]
    fn unknown_words_follow_the_system() {
        assert_eq!((chosen(Some("dark")), chosen(Some("light")), chosen(Some("blue")), chosen(None)), (Some(Theme::Dark), Some(Theme::Light), None, None));
    }
}
