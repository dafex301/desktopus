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

struct Pages(Arc<session::Hub>);
impl Source for Pages {
    fn list(&self) -> Result<Vec<Device>> { self.0.list() }
    fn open(&self, device: &Device, cx: &mut Cx) -> Box<dyn Page> { page::open(&self.0, device, cx) }
    fn settle(&self) { self.0.settle(); }
}
pub fn source(services: &Arc<Services>) -> Arc<dyn Source> { Arc::new(Pages(session::Hub::new(services))) }
