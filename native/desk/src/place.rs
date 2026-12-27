//! Where windows go. All numbers are real pixels of the whole desktop, not those scaled by the system.
use std::time::{Duration, Instant};

/// Left, top, right, bottom.
pub type Area = [f64; 4];
/// Around the panel. Its shadow is drawn in there where the window is transparent.
pub const GAP: f64 = 16.0;
/// Between a solid panel and the taskbar. What hangs from the menu bar of a Mac hangs close to it.
const NEAR: f64 = if cfg!(target_os = "macos") { 6.0 } else { GAP };
/// Of the panel itself, scaled by the system.
pub const WIDTH: f64 = 416.0;
/// A transparent window is always this high and the panel sits at its end, so it never jumps when its content changes.
/// A solid one follows its content.
pub const HEIGHT: f64 = 680.0;

/// `work` is without the taskbar. Where the system does not tell it, the same as `area`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen { pub area: Area, pub work: Area, pub scale: f64 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot { pub x: f64, pub y: f64, pub width: f64, pub height: f64, /** The taskbar is at the top, so the panel hangs down. */ pub top: bool }

/// The window of the small panel. `clear`: it is transparent, and so larger than the panel by `GAP` on every side.
/// `height` is that of the window, scaled by the system.
pub fn panel(icon: Area, screen: &Screen, height: f64, clear: bool) -> Spot {
    let (room, gap, s) = if clear { (2.0 * GAP, 0.0, screen.scale) } else { (0.0, NEAR, screen.scale) };
    place(icon, screen.area, screen.work, [(WIDTH + room) * s, height * s], gap * s)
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

/// Where the main window was: left and top in real pixels, width and height scaled by the system.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Last { pub x: f64, pub y: f64, pub width: f64, pub height: f64, #[serde(default)] pub full: bool }
impl Last {
    /// Whether its title bar can still be reached. A monitor may be gone since then.
    pub fn fits(&self, screen: &Screen) -> bool {
        let (left, right) = (self.x.max(screen.work[0]), (self.x + self.width * screen.scale).min(screen.work[2]));
        self.width >= 300.0 && self.height >= 300.0 && right - left > 120.0 * screen.scale && self.y >= screen.work[1] - 12.0 * screen.scale && self.y < screen.work[3] - 60.0 * screen.scale
    }
}
/// The largest size up to the wanted one that a screen has room for, scaled by the system.
pub fn room([width, height]: [f64; 2], screen: &Screen) -> [f64; 2] {
    let of = |n: usize| (screen.work[n + 2] - screen.work[n]) / screen.scale;
    // The title bar and the borders come on top.
    [width.min(of(0) - 16.0), height.min(of(1) - 48.0)]
}

/// Left, top, width and height of the main window: in the middle, and never larger than its screen.
pub fn middle([width, height]: [f64; 2], work: Area) -> [f64; 4] {
    let (w, h) = (width.min(work[2] - work[0]), height.min(work[3] - work[1]));
    [work[0] + (work[2] - work[0] - w) / 2.0, work[1] + (work[3] - work[1] - h) / 2.0, w, h]
}

/// The screen an icon is on. winit does not know the work area, so Windows is asked.
#[cfg(windows)]
pub fn screen(icon: Area) -> Option<Screen> {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint};
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    let area = |r: RECT| [r.left, r.top, r.right, r.bottom].map(f64::from);
    unsafe {
        let m = MonitorFromPoint(POINT { x: ((icon[0] + icon[2]) / 2.0) as i32, y: ((icon[1] + icon[3]) / 2.0) as i32 }, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let (mut dpi, mut same) = (96, 96);
        if GetMonitorInfoW(m, &mut info) == 0 { return None; }
        GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
        Some(Screen { area: area(info.rcMonitor), work: area(info.rcWork), scale: f64::from(dpi) / 96.0 })
    }
}

/// Only Windows is asked. Others use the place of the icon alone.
#[cfg(not(windows))]
pub fn screen(_: Area) -> Option<Screen> { None }

/// The screen the tray icon is on, in the pixels the icon is told in.
#[cfg(not(target_os = "macos"))]
pub fn around_icon(icon: Area) -> Option<Screen> { screen(icon) }
/// A Mac counts in points, from the bottom of its first screen up. The icon comes in pixels of its own screen, from the top down.
#[cfg(target_os = "macos")]
pub fn around_icon(icon: Area) -> Option<Screen> {
    let screens = objc2_app_kit::NSScreen::screens(objc2::MainThreadMarker::new()?).to_vec();
    let high = screens.first()?.frame().size.height;
    screens.iter().map(|s| (s.frame(), s.visibleFrame(), s.backingScaleFactor())).map(|(f, v, q)| menu_bar(high, [f.origin.x, f.origin.y, f.size.width, f.size.height], v.origin.y + v.size.height, q))
        .find(|s| (s.area[0]..=s.area[2]).contains(&((icon[0] + icon[2]) / 2.0)) && (s.area[1]..=s.area[3]).contains(&((icon[1] + icon[3]) / 2.0)))
}
/// `high` is the height of the first screen, `free` where the menu bar of this one ends. The Dock is left out: the panel never hangs from it.
#[cfg(any(target_os = "macos", test))]
fn menu_bar(high: f64, [x, y, w, h]: [f64; 4], free: f64, scale: f64) -> Screen {
    let area = [x, high - y - h, x + w, high - y].map(|v| v * scale);
    Screen { area, work: [area[0], (high - free) * scale, area[2], area[3]], scale }
}

/// Makes a window with the usual frame of a Mac, which gives it round corners and a shadow, look like a panel: no buttons, and it stays where it is.
///
/// # Safety
/// `view` is the `NSView` of a window that is open, and this is the main thread.
#[cfg(target_os = "macos")]
pub unsafe fn plain(view: std::ptr::NonNull<std::ffi::c_void>) {
    use objc2_app_kit::{NSView, NSWindowButton};
    let Some(window) = unsafe { view.cast::<NSView>().as_ref() }.window() else { return };
    for b in [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton] { if let Some(b) = window.standardWindowButton(b) { b.setHidden(true); } }
    window.setMovable(false);
}

/// A new window is born on the main screen, so its first place is counted in that screen's points.
pub fn first_scale() -> f64 {
    screen([0.0; 4]).map_or(1.0, |s| s.scale)
}

/// What a click on the icon means: the press already takes the focus from an open panel and so closes it, and the
/// release must not open it again.
#[derive(Default)]
pub struct Clicks { closing: bool, hidden: Option<Instant> }
impl Clicks {
    pub fn press(&mut self, open: bool) { self.closing = open || self.hidden.is_some_and(|t| t.elapsed() < Duration::from_millis(300)); }
    /// True to open the panel, false to hide it.
    pub fn release(&mut self) -> bool { !std::mem::take(&mut self.closing) }
    /// The panel has just been hidden, for whatever reason.
    pub fn hid(&mut self) { self.hidden = Some(Instant::now()); }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = [0.0, 0.0, 1920.0, 1080.0];
    const SIZE: [f64; 2] = [448.0, 680.0];

    fn around(icon: [f64; 2]) -> Area { [icon[0] - 12.0, icon[1] - 20.0, icon[0] + 12.0, icon[1] + 20.0] }
    fn at(icon: [f64; 2], screen: Area, work: Area, size: [f64; 2], gap: f64) -> (f64, f64, f64, bool) {
        let s = place(around(icon), screen, work, size, gap);
        assert!(s.x >= work[0] && s.y >= work[1] && s.x + s.width <= work[2] && s.y + s.height <= work[3], "{} {}", s.x, s.y);
        (s.x, s.y, s.height, s.top)
    }

    #[test]
    fn a_window_comes_back_only_where_it_can_be_reached() {
        let screen = Screen { area: [0.0, 0.0, 3840.0, 2160.0], work: [0.0, 0.0, 3840.0, 2088.0], scale: 1.5 };
        let at = |x, y| Last { x, y, width: 1240.0, height: 820.0, full: false }.fits(&screen);
        assert!(at(100.0, 100.0) && at(-1500.0, 0.0) && at(3500.0, 0.0));
        assert!(!at(-1900.0, 0.0) && !at(3800.0, 0.0) && !at(100.0, -400.0) && !at(100.0, 2080.0));
        assert!(!Last::default().fits(&screen));
    }
    #[test]
    fn a_window_is_never_larger_than_a_small_screen() {
        let small = Screen { area: [0.0, 0.0, 1366.0, 768.0], work: [0.0, 0.0, 1366.0, 728.0], scale: 1.0 };
        assert_eq!(room([1240.0, 820.0], &small), [1240.0, 680.0]);
    }
    #[test]
    fn on_a_mac_the_panel_hangs_from_the_menu_bar_under_its_icon() {
        // A MacBook of 1512 by 982 points with two pixels to a point and a menu bar of 38, and a plain screen on its left whose lower ends are level.
        let own = menu_bar(982.0, [0.0, 0.0, 1512.0, 982.0], 944.0, 2.0);
        assert_eq!(own, Screen { area: [0.0, 0.0, 3024.0, 1964.0], work: [0.0, 76.0, 3024.0, 1964.0], scale: 2.0 });
        let s = place([2400.0, 0.0, 2460.0, 76.0], own.area, own.work, [WIDTH * 2.0, 600.0 * 2.0], 12.0);
        assert_eq!((s.x, s.y, s.width, s.height, s.top), (2014.0, 88.0, 832.0, 1200.0, true));
        let left = menu_bar(982.0, [-1920.0, 0.0, 1920.0, 1080.0], 1055.0, 1.0);
        assert_eq!(left, Screen { area: [-1920.0, -98.0, 0.0, 982.0], work: [-1920.0, -73.0, 0.0, 982.0], scale: 1.0 });
        // A menu bar that hides itself leaves no edge, so the icon tells.
        let hidden = place([2400.0, 0.0, 2460.0, 76.0], own.area, own.area, [832.0, 1200.0], 12.0);
        assert!(hidden.top && hidden.y == 88.0);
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
        let second = Screen { area: [-2560.0, 200.0, 0.0, 1640.0], work: [-2560.0, 200.0, 0.0, 1568.0], scale: 1.5 };
        assert_eq!(at([-100.0, 1610.0], second.area, second.work, [672.0, 1020.0], 0.0), (-672.0, 548.0, 1020.0, false));
        assert_eq!(panel(around([-100.0, 1610.0]), &second, HEIGHT, true), Spot { x: -672.0, y: 548.0, width: 672.0, height: 1020.0, top: false });
        if !cfg!(target_os = "macos") { assert_eq!(panel(around([-100.0, 1610.0]), &second, 400.0, false), Spot { x: -648.0, y: 944.0, width: 624.0, height: 600.0, top: false }); }
        assert_eq!(at([1300.0, 750.0], [0.0, 0.0, 1366.0, 768.0], [0.0, 0.0, 1366.0, 600.0], SIZE, 16.0), (902.0, 16.0, 568.0, false));
    }
    #[test]
    fn the_main_window_stays_on_its_screen() {
        assert_eq!(middle([1240.0, 820.0], [0.0, 0.0, 1920.0, 1040.0]), [340.0, 110.0, 1240.0, 820.0]);
        assert_eq!(middle([1240.0, 820.0], [-1080.0, 0.0, 0.0, 1920.0]), [-1080.0, 550.0, 1080.0, 820.0]);
    }
    #[test]
    fn a_click_on_the_icon_opens_and_closes() {
        let mut c = Clicks::default();
        c.press(false);
        assert!(c.release());
        c.press(true);
        assert!(!c.release(), "it was open");
        c.hid();
        c.press(false);
        assert!(!c.release(), "the press itself closed it");
        assert!(c.release());
    }
    #[cfg(windows)]
    #[test]
    fn windows_tells_the_work_area() {
        let s = screen([0.0; 4]).unwrap();
        assert!(s.work[0] >= s.area[0] && s.work[3] <= s.area[3] && s.scale >= 1.0 && s.area[2] > s.area[0], "{s:?}");
    }
}
