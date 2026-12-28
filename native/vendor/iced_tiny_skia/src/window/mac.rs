//! The window on macOS. `softbuffer` hands out an empty buffer for every picture there, so the whole window had to be drawn
//! again each time. This one keeps the last picture, so only what changed is drawn, and shows it through memory that the
//! system reads directly.
#![allow(unsafe_code)]
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, msg_send};
use objc2_core_foundation::{
    CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint,
};
use objc2_io_surface::{
    IOSurfaceLockOptions, IOSurfaceRef, kIOSurfaceBytesPerElement,
    kIOSurfaceColorSpace, kIOSurfaceHeight, kIOSurfacePixelFormat, kIOSurfaceWidth,
};
use objc2_quartz_core::{CALayer, CATransaction, kCAGravityTopLeft};
use softbuffer::Rect;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::num::NonZeroU32;

/// One is on the screen, one waits for it, and one is free.
const USUAL: usize = 3;
const MOST: usize = 5;

struct Page {
    memory: CFRetained<IOSurfaceRef>,
    /// What changed since this one was last filled.
    old: Vec<Rect>,
}

pub struct Surface {
    root: Retained<CALayer>,
    layer: Retained<CALayer>,
    width: usize,
    height: usize,
    pixels: Vec<u32>,
    /// False until `pixels` holds a whole picture.
    drawn: bool,
    /// The one that was shown last is at the end.
    pages: Vec<Page>,
}

impl Drop for Surface {
    fn drop(&mut self) {
        self.layer.removeFromSuperlayer();
    }
}

impl Surface {
    pub fn new(window: &impl HasWindowHandle) -> Option<Self> {
        let _ = MainThreadMarker::new()?;
        let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: the handle holds a living NSView, and this is the main thread.
        let root: Retained<CALayer> = unsafe {
            let view: &AnyObject = handle.ns_view.cast().as_ref();
            let _: () = msg_send![view, setWantsLayer: true];
            let layer: Option<Retained<CALayer>> = msg_send![view, layer];
            layer?
        };
        let layer = CALayer::new();
        layer.setAnchorPoint(CGPoint::new(0.0, 0.0));
        layer.setGeometryFlipped(true);
        layer.setOpaque(true);
        // While the window is being resized the picture stays in its corner.
        layer.setContentsGravity(unsafe { kCAGravityTopLeft });
        root.addSublayer(&layer);
        Some(Self { root, layer, width: 0, height: 0, pixels: vec![], drawn: false, pages: vec![] })
    }

    pub fn resize(&mut self, width: NonZeroU32, height: NonZeroU32) {
        (self.width, self.height) = (width.get() as usize, height.get() as usize);
        // The same piece of memory for every size while the window is being resized.
        self.pixels.clear();
        self.pixels.resize(self.width * self.height, 0);
        self.pages.clear();
        self.drawn = false;
    }

    pub fn pixels(&mut self) -> &mut [u32] {
        &mut self.pixels
    }

    /// 1: `pixels` holds the last picture. 0: it holds nothing.
    pub fn age(&self) -> u8 {
        u8::from(self.drawn)
    }

    /// Shows `pixels`, of which only `changed` is new. None when the system has no memory for it.
    pub fn present(&mut self, changed: &[Rect]) -> Option<()> {
        for page in &mut self.pages {
            page.old.extend_from_slice(changed);
            // A long list costs more than the whole picture.
            if page.old.len() > 32 {
                page.old = whole(self.width, self.height);
            }
        }
        let free = self.pages.iter().position(|p| !p.memory.is_in_use());
        let mut page = match free {
            Some(at) if self.pages.len() >= USUAL => self.pages.remove(at),
            None if self.pages.len() >= MOST => self.pages.remove(0),
            _ => Page { memory: memory(self.width, self.height)?, old: whole(self.width, self.height) },
        };
        self.fill(&page)?;
        page.old.clear();

        CATransaction::begin();
        // Without this every picture would fade in.
        CATransaction::setDisableActions(true);
        self.layer.setFrame(self.root.bounds());
        self.layer.setContentsScale(self.root.contentsScale());
        let contents: &AnyObject = (*page.memory).as_ref();
        // SAFETY: a surface is one of the kinds of contents that a layer takes.
        unsafe { self.layer.setContents(Some(contents)) };
        CATransaction::commit();

        self.pages.push(page);
        self.drawn = true;
        Some(())
    }

    fn fill(&self, page: &Page) -> Option<()> {
        let memory = &page.memory;
        // SAFETY: the memory is only touched while it is locked, and only inside its rows.
        unsafe {
            if memory.lock(IOSurfaceLockOptions::empty(), std::ptr::null_mut()) != 0 {
                return None;
            }
            let (start, row) = (memory.base_address().cast::<u8>().as_ptr(), memory.bytes_per_row());
            for r in &page.old {
                let (x, y) = (r.x as usize, r.y as usize);
                let (w, h) = ((r.width.get() as usize).min(self.width.saturating_sub(x)), (r.height.get() as usize).min(self.height.saturating_sub(y)));
                for y in y..y + h {
                    let to = std::slice::from_raw_parts_mut(start.add(y * row).cast::<u32>().add(x), w);
                    // Nothing shines through a window, also where nothing was drawn.
                    for (to, from) in to.iter_mut().zip(&self.pixels[y * self.width + x..][..w]) {
                        *to = from | 0xff00_0000;
                    }
                }
            }
            let _ = memory.unlock(IOSurfaceLockOptions::empty(), std::ptr::null_mut());
        }
        Some(())
    }
}

fn whole(width: usize, height: usize) -> Vec<Rect> {
    let side = |v: usize| NonZeroU32::new(v as u32).unwrap_or(NonZeroU32::MIN);
    vec![Rect { x: 0, y: 0, width: side(width), height: side(height) }]
}

fn memory(width: usize, height: usize) -> Option<CFRetained<IOSurfaceRef>> {
    let number = |v: usize| CFNumber::new_i64(v as i64);
    let values = [number(width), number(height), number(4), number(u32::from_be_bytes(*b"BGRA") as usize)];
    // SAFETY: these are the names and kinds of values that a surface asks for.
    unsafe {
        let keys: [&CFString; 4] = [kIOSurfaceWidth, kIOSurfaceHeight, kIOSurfaceBytesPerElement, kIOSurfacePixelFormat];
        let values: [&CFType; 4] = [&values[0], &values[1], &values[2], &values[3]];
        let how = CFDictionary::from_slices(&keys, &values);
        let memory = IOSurfaceRef::new(how.as_opaque())?;
        // Without a name for its colours the system guesses, and blue comes out different.
        memory.set_value(kIOSurfaceColorSpace, &CFString::from_static_str("kCGColorSpaceSRGB"));
        Some(memory)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_page_gets_only_what_changed_and_is_never_see_through() {
        let layer = CALayer::new();
        let mut s = Surface { root: CALayer::new(), layer, width: 0, height: 0, pixels: vec![], drawn: false, pages: vec![] };
        let side = |v| NonZeroU32::new(v).unwrap();
        s.resize(side(7), side(5));
        assert_eq!(s.age(), 0);
        let look = |s: &Surface| {
            let m = &s.pages.last().unwrap().memory;
            // SAFETY: nobody else uses it.
            unsafe {
                assert_eq!(m.lock(IOSurfaceLockOptions::ReadOnly, std::ptr::null_mut()), 0);
                let all: Vec<u32> = (0..5).flat_map(|y| std::slice::from_raw_parts(m.base_address().cast::<u8>().as_ptr().add(y * m.bytes_per_row()).cast::<u32>(), 7).to_vec()).collect();
                let _ = m.unlock(IOSurfaceLockOptions::ReadOnly, std::ptr::null_mut());
                all
            }
        };
        for n in 0..12u32 {
            // Each time another place changes. Older pages have to catch up.
            let (x, y) = (n % 7, n % 5);
            let width = side(if x < 6 { 2 } else { 1 });
            for i in 0..width.get() { s.pixels()[(y * 7 + x + i) as usize] = 0x1000 + n; }
            s.present(&[Rect { x, y, width, height: side(1) }]).unwrap();
            assert_eq!(s.age(), 1);
            assert_eq!(look(&s), s.pixels.iter().map(|p| p | 0xff00_0000).collect::<Vec<_>>());
        }
        assert!(s.pages.len() <= MOST);
        // Another size starts again.
        s.resize(side(3), side(3));
        assert_eq!((s.age(), s.pages.len()), (0, 0));
    }
}
