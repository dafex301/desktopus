//! The pages of mouse, keyboard, controller and other HID devices.
mod changes;
mod controls;
mod keyboard;
mod macros;
mod mouse;
mod pad;
mod page;
mod parts;
mod session;
mod settings;
#[cfg(test)]
mod tests;

use kit::{Cx, Device, Page, Result, Services, Source};
use std::sync::Arc;

#[derive(Clone, Copy)]
enum Which { All, Quick, Slow }
struct Pages(Arc<session::Hub>, Which);
impl Source for Pages {
    fn list(&self) -> Result<Vec<Device>> { match self.1 { Which::All => self.0.list(), Which::Quick => self.0.list_quick(), Which::Slow => self.0.list_slow() } }
    fn open(&self, device: &Device, cx: &mut Cx) -> Box<dyn Page> { page::open(&self.0, device, cx) }
    fn settle(&self) { self.0.settle(); }
}
pub fn source(services: &Arc<Services>) -> Arc<dyn Source> { Arc::new(Pages(session::Hub::new(services), Which::All)) }
/// The same in two parts: what answers at once, and the mice that need seconds.
pub fn sources(services: &Arc<Services>) -> [Arc<dyn Source>; 2] {
    let hub = session::Hub::new(services);
    [Arc::new(Pages(hub.clone(), Which::Quick)), Arc::new(Pages(hub, Which::Slow))]
}
