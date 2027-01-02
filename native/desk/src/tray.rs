//! The icon in the tray with its menu.
//! Windows and macOS: make it on the main thread, once the window system's loop runs, for example on the first message.
//! Linux: it lives on a thread of its own, because it needs GTK's loop.
use crate::Result;
use crate::place::Area;
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// "Open Desktopus"
    Open,
    /// "Start at login": call `startup::set(!startup::on())`, then `Tray::start` with what the system has then.
    Start,
    Quit,
    /// The left button went down: `Clicks::press`.
    Press,
    /// It was let go on the icon, which is here: `Clicks::release`. Linux never sends these two.
    Click(Area),
}

fn menu_event(id: &str) -> Option<Event> { match id { "open" => Some(Event::Open), "startup" => Some(Event::Start), "quit" => Some(Event::Quit), _ => None } }
fn icon_event(e: TrayIconEvent) -> Option<Event> {
    let TrayIconEvent::Click { button: MouseButton::Left, button_state, rect, .. } = e else { return None };
    let (x, y) = (rect.position.x, rect.position.y);
    Some(match button_state { MouseButtonState::Down => Event::Press, MouseButtonState::Up => Event::Click([x, y, x + f64::from(rect.size.width), y + f64::from(rect.size.height)]) })
}
/// The menu bar of macOS wants a shape, which it draws white or black like the icons beside it. Elsewhere the icon keeps its color.
#[cfg(target_os = "macos")]
const PICTURE: &[u8] = include_bytes!("../../../app/icons/tray-mac.png");
#[cfg(not(target_os = "macos"))]
const PICTURE: &[u8] = include_bytes!("../../../app/icons/tray.png");
fn picture() -> Result<Icon> {
    let mut png = png::Decoder::new(PICTURE).read_info().map_err(|e| e.to_string())?;
    let mut rgba = vec![0; png.output_buffer_size()];
    let size = png.next_frame(&mut rgba).map_err(|e| e.to_string())?;
    Icon::from_rgba(rgba, size.width, size.height).map_err(|e| e.to_string())
}

struct Parts { icon: TrayIcon, start: CheckMenuItem }
impl Parts {
    fn new(start: bool, tell: impl Fn(Event) + Clone + Send + Sync + 'static) -> Result<Self> {
        let start = CheckMenuItem::with_id("startup", "Start at login", true, start, None);
        let menu = Menu::with_items(&[&MenuItem::with_id("open", "Open Desktopus", true, None), &start, &PredefinedMenuItem::separator(), &MenuItem::with_id("quit", "Quit", true, None)]).map_err(|e| e.to_string())?;
        let too = tell.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| if let Some(e) = menu_event(&e.id.0) { too(e) })));
        TrayIconEvent::set_event_handler(Some(move |e| if let Some(e) = icon_event(e) { tell(e) }));
        #[cfg(target_os = "macos")]
        let icon = TrayIconBuilder::new().with_icon_templated(picture()?);
        #[cfg(not(target_os = "macos"))]
        let icon = TrayIconBuilder::new().with_icon(picture()?);
        let icon = icon.with_id("main").with_tooltip("Desktopus").with_menu(Box::new(menu)).with_menu_on_left_click(false).build();
        Ok(Self { icon: icon.map_err(|e| e.to_string())?, start })
    }
    fn tooltip(&self, text: &str) { let _ = self.icon.set_tooltip(Some(text)); }
}

/// The icon goes when this is dropped. There can be only one in the life of a program.
#[cfg(not(target_os = "linux"))]
pub struct Tray(Parts);
#[cfg(not(target_os = "linux"))]
impl Tray {
    /// `tell` is called on the main thread, from inside the window system's loop: it must only pass the event on.
    pub fn new(start: bool, tell: impl Fn(Event) + Clone + Send + Sync + 'static) -> Result<Self> { Parts::new(start, tell).map(Self) }
    pub fn tooltip(&self, text: &str) { self.0.tooltip(text); }
    /// The check mark of "Start at login".
    pub fn start(&self, on: bool) { self.0.start.set_checked(on); }
}

#[cfg(target_os = "linux")]
pub struct Tray(());
#[cfg(target_os = "linux")]
thread_local! { static PARTS: std::cell::RefCell<Option<Parts>> = const { std::cell::RefCell::new(None) }; }
#[cfg(target_os = "linux")]
impl Tray {
    /// `tell` is called on GTK's thread.
    pub fn new(start: bool, tell: impl Fn(Event) + Clone + Send + Sync + 'static) -> Result<Self> {
        let (done, wait) = std::sync::mpsc::channel();
        std::thread::spawn(move || match gtk::init().map_err(|e| e.to_string()).and_then(|_| Parts::new(start, tell)) {
            Ok(parts) => { PARTS.set(Some(parts)); let _ = done.send(Ok(Self(()))); gtk::main(); }
            Err(e) => drop(done.send(Err(e))),
        });
        wait.recv().unwrap_or_else(|_| Err("The tray icon could not be made".into()))
    }
    fn with(f: impl FnOnce(&Parts) + Send + 'static) { gtk::glib::idle_add_once(move || PARTS.with_borrow(|p| if let Some(p) = p { f(p) })); }
    pub fn tooltip(&self, text: &str) { let text = text.to_string(); Self::with(move |p| p.tooltip(&text)); }
    /// The check mark of "Start at login".
    pub fn start(&self, on: bool) { Self::with(move |p| p.start.set_checked(on)); }
}
#[cfg(target_os = "linux")]
impl Drop for Tray { fn drop(&mut self) { gtk::glib::idle_add_once(|| { PARTS.set(None); gtk::main_quit(); }); } }

#[cfg(test)]
mod tests {
    use super::*;
    use tray_icon::{Rect, TrayIconId, dpi};
    #[test]
    fn a_left_click_tells_where_the_icon_is() {
        let click = |button, button_state| icon_event(TrayIconEvent::Click { id: TrayIconId::new("main"), position: dpi::PhysicalPosition::new(0.0, 0.0), button, button_state,
            rect: Rect { position: dpi::PhysicalPosition::new(-100.0, 20.0), size: dpi::PhysicalSize::new(24, 40) } });
        assert_eq!(click(MouseButton::Left, MouseButtonState::Down), Some(Event::Press));
        assert_eq!(click(MouseButton::Left, MouseButtonState::Up), Some(Event::Click([-100.0, 20.0, -76.0, 60.0])));
        assert_eq!(click(MouseButton::Right, MouseButtonState::Up), None);
    }
    #[test]
    fn the_icon_can_be_read() { picture().unwrap(); }
    #[test]
    #[cfg(target_os = "macos")]
    fn the_icon_in_the_menu_bar_is_only_a_shape() {
        let mut png = png::Decoder::new(PICTURE).read_info().unwrap();
        let mut px = vec![0; png.output_buffer_size()];
        let size = png.next_frame(&mut px).unwrap();
        assert_eq!((size.width, size.height, size.color_type), (72, 72, png::ColorType::Rgba));
        assert!(px.as_chunks::<4>().0.iter().all(|p| p[..3] == [0; 3]));
        let there = |x: usize, y: usize| px[(y * 72 + x) * 4 + 3] > 200;
        // Its head is there, its eyes and the corner are holes.
        assert!(there(36, 20) && !there(22, 31) && !there(49, 31) && !there(1, 1));
    }
}
