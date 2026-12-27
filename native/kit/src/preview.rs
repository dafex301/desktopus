//! Draws a panel into a picture without a window, to look at a page while making it.
use crate::draw::{self, State};
use crate::{FONTS, MEDIUM, Page, Theme};
use iced::advanced::renderer::{Headless, Style};
use iced::widget::{column, container};
use iced::{Color, Element, Fill, Renderer, Size, mouse};
use iced_runtime::user_interface::{Cache, UserInterface};
use std::path::Path;

/// RGBA pixels of anything that can be drawn.
pub fn pixels<M>(what: Element<'_, M>, size: Size, scale: f32, ground: Color) -> (u32, u32, Vec<u8>) {
    let mut fonts = iced::advanced::graphics::text::font_system().write().unwrap();
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| for f in FONTS { fonts.load_font(f.into()); });
    drop(fonts);
    let mut r = iced::futures::executor::block_on(<Renderer as Headless>::new(MEDIUM, 16.0.into(), None)).expect("a renderer");
    let mut ui = UserInterface::build(what, size, Cache::default(), &mut r);
    ui.draw(&mut r, &iced::Theme::Light, &Style { text_color: Color::BLACK }, mouse::Cursor::Unavailable);
    let real = Size::new((size.width * scale) as u32, (size.height * scale) as u32);
    (real.width, real.height, r.screenshot(real, scale, ground))
}
pub fn save(path: &Path, (w, h, px): (u32, u32, Vec<u8>)) {
    if let Some(dir) = path.parent() { let _ = std::fs::create_dir_all(dir); }
    let mut e = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).expect("a file")), w, h);
    e.set_color(png::ColorType::Rgba);
    e.write_header().and_then(|mut w| w.write_image_data(&px)).expect("a picture");
}
/// One tab of a page as the panel shows it, `high` px tall, in `device`'s colour (`#rrggbb`).
pub fn panel(page: &dyn Page, tab: &str, st: &State, device: &str, dark: bool, high: f32) -> (u32, u32, Vec<u8>) {
    let t = Theme::device(device, dark);
    let mut c = column![].spacing(12);
    let tabs = page.tabs();
    if tabs.len() > 1 { c = c.push(draw::tabs(t, tabs.iter().map(|x| (x.label.clone(), x.id == tab, ())).collect())); }
    if let Some(n) = page.notice(tab) { c = c.push(draw::notice(t, &n.text, n.action.map(|a| (a, ())))); }
    c = c.push(container(draw::items(t, &page.items(tab), st, 408.0).map(|_| ())).padding([10, 4]));
    pixels(container(c).padding(16).width(Fill).height(Fill).into(), Size::new(448.0, high), 1.5, t.panel)
}
/// Runs a page without a window: `Page::receive` gets what its work brings, for at most `ms`.
pub struct Desk { pub services: std::sync::Arc<crate::Services>, get: std::sync::mpsc::Receiver<crate::page::Mail>, post: crate::Post, /** What the page asked the window for. */ pub asks: Vec<crate::page::Ask> }
impl Desk {
    pub fn new(services: std::sync::Arc<crate::Services>) -> Self {
        let (tx, get) = std::sync::mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        Self { services, get, post: crate::Post::new(0, std::sync::Arc::new(move |_, m| drop(tx.lock().unwrap().send(m)))), asks: vec![] }
    }
    pub fn with<T>(&mut self, quick: bool, f: impl FnOnce(&mut crate::Cx) -> T) -> T {
        let mut cx = crate::Cx::new(&self.services, self.post.clone(), quick);
        let out = f(&mut cx);
        self.asks.append(&mut cx.asks);
        out
    }
    pub fn event(&mut self, page: &mut dyn Page, item: &str, e: crate::Event) { self.with(false, |cx| page.event(item, e, cx)); }
    /// Hands over everything that arrives until `done`. False when that took longer than `ms`.
    pub fn until(&mut self, page: &mut dyn Page, ms: u64, done: impl Fn(&dyn Page) -> bool) -> bool {
        let end = std::time::Instant::now() + std::time::Duration::from_millis(ms);
        while !done(page) {
            let Ok(m) = self.get.recv_timeout(end.saturating_duration_since(std::time::Instant::now())) else { return done(page) };
            self.with(false, |cx| page.receive(m, cx));
        }
        true
    }
}
