use crate::core::image as raster;
use crate::core::{Rectangle, Size};
use crate::graphics;

use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::RefCell;
use std::collections::hash_map;

#[derive(Debug)]
pub struct Pipeline {
    cache: RefCell<Cache>,
}

impl Pipeline {
    pub fn new() -> Self {
        Self {
            cache: RefCell::new(Cache::default()),
        }
    }

    pub fn load(
        &self,
        handle: &raster::Handle,
    ) -> Result<raster::Allocation, raster::Error> {
        let mut cache = self.cache.borrow_mut();
        let image = cache.allocate(handle)?;

        #[allow(unsafe_code)]
        Ok(unsafe {
            raster::allocate(handle, Size::new(image.width(), image.height()))
        })
    }

    pub fn dimensions(&self, handle: &raster::Handle) -> Option<Size<u32>> {
        let mut cache = self.cache.borrow_mut();
        let image = cache.allocate(handle).ok()?;

        Some(Size::new(image.width(), image.height()))
    }

    pub fn draw(
        &mut self,
        handle: &raster::Handle,
        filter_method: raster::FilterMethod,
        bounds: Rectangle,
        opacity: f32,
        pixels: &mut tiny_skia::PixmapMut<'_>,
        transform: tiny_skia::Transform,
        clip_mask: Option<&tiny_skia::Mask>,
    ) {
        let mut cache = self.cache.borrow_mut();

        let Ok(image) = cache.allocate(handle) else {
            return;
        };

        let width_scale = bounds.width / image.width() as f32;
        let height_scale = bounds.height / image.height() as f32;

        let transform = transform.pre_scale(width_scale, height_scale);

        let quality = match filter_method {
            raster::FilterMethod::Linear => tiny_skia::FilterQuality::Bilinear,
            raster::FilterMethod::Nearest => tiny_skia::FilterQuality::Nearest,
        };

        pixels.draw_pixmap(
            (bounds.x / width_scale) as i32,
            (bounds.y / height_scale) as i32,
            image,
            &tiny_skia::PixmapPaint {
                quality,
                opacity,
                ..Default::default()
            },
            transform,
            clip_mask,
        );
    }

    pub fn opaque(&self, handle: &raster::Handle) -> bool {
        let mut cache = self.cache.borrow_mut();
        cache.allocate(handle).is_ok() && cache.entries[&handle.id()].as_ref().is_some_and(|e| e.opaque)
    }

    /// A picture that is shown in its own size is copied row by row, on all cores. False when it is not.
    pub fn copy(&self, handle: &raster::Handle, bounds: Rectangle, clip: Rectangle, opacity: f32, pixels: &mut tiny_skia::PixmapMut<'_>) -> bool {
        use rayon::prelude::*;
        let mut cache = self.cache.borrow_mut();
        if cache.allocate(handle).is_err() { return false; }
        let entry = cache.entries[&handle.id()].as_ref().unwrap();
        let (w, h) = (entry.width as usize, entry.height as usize);
        if (bounds.width - w as f32).abs() > 1.01 || (bounds.height - h as f32).abs() > 1.01 || opacity < 1.0 { return false; }
        let (pw, ph) = (pixels.width() as i32, pixels.height() as i32);
        let (left, top) = (bounds.x.round() as i32, bounds.y.round() as i32);
        let (x0, y0) = (left.max(clip.x.round() as i32).max(0), top.max(clip.y.round() as i32).max(0));
        let (x1, y1) = ((left + w as i32).min((clip.x + clip.width).round() as i32).min(pw), (top + h as i32).min((clip.y + clip.height).round() as i32).min(ph));
        if x0 >= x1 || y0 >= y1 { return true; }
        let to: &mut [u32] = bytemuck::cast_slice_mut(pixels.data_mut());
        to.par_chunks_exact_mut(pw as usize).enumerate().skip(y0 as usize).take((y1 - y0) as usize).for_each(|(y, row)| {
            let line = (y as i32 - top) as usize;
            let from = &entry.pixels.get()[line * w..][(x0 - left) as usize..(x1 - left) as usize];
            let row = &mut row[x0 as usize..x1 as usize];
            if entry.solid[line] { row.copy_from_slice(from); return; }
            for (t, f) in row.iter_mut().zip(from) {
                let k = 255 - (f >> 24);
                if k == 0 { *t = *f; } else if *f != 0 {
                    // Two channels at once.
                    let even = (*t & 0x00ff_00ff) * k + 0x0080_0080;
                    let odd = ((*t >> 8) & 0x00ff_00ff) * k + 0x0080_0080;
                    *t = f + (((even + ((even >> 8) & 0x00ff_00ff)) >> 8) & 0x00ff_00ff) + ((odd + ((odd >> 8) & 0x00ff_00ff)) & 0xff00_ff00);
                }
            }
        });
        true
    }

    pub fn trim_cache(&mut self) {
        self.cache.borrow_mut().trim();
    }
}

#[derive(Debug, Default)]
struct Cache {
    entries: FxHashMap<raster::Id, Option<Entry>>,
    hits: FxHashSet<raster::Id>,
}

impl Cache {
    pub fn allocate(
        &mut self,
        handle: &raster::Handle,
    ) -> Result<tiny_skia::PixmapRef<'_>, raster::Error> {
        let id = handle.id();

        if let hash_map::Entry::Vacant(entry) = self.entries.entry(id) {
            use rayon::prelude::*;
            let turn = |p: &[u8]| -> u32 {
                let a = u32::from(p[3]);
                let one = |v: u8| { let t = u32::from(v) * a + 128; (t + (t >> 8)) >> 8 };
                if a == 255 { u32::from(p[2]) | u32::from(p[1]) << 8 | u32::from(p[0]) << 16 | 255 << 24 } else { one(p[2]) | one(p[1]) << 8 | one(p[0]) << 16 | a << 24 }
            };
            // Pixels in memory are ready for the window: blue, green, red, alpha, multiplied. They are used without a copy.
            let (width, height, buffer) = if let raster::Handle::Rgba { width, height, pixels, .. } = handle {
                (*width, *height, Pixels::Ready(pixels.clone()))
            } else {
                match graphics::image::load(handle) {
                    Ok(image) => (image.width(), image.height(), Pixels::Own(image.as_raw().chunks_exact(4).map(turn).collect())),
                    Err(error) => {
                        let _ = entry.insert(None);
                        return Err(error);
                    }
                }
            };
            if width == 0 || height == 0 {
                return Err(raster::Error::Empty);
            }
            let solid: Vec<bool> = buffer.get().par_chunks_exact(width as usize).with_min_len(64).map(|r| r.iter().fold(u32::MAX, |a, p| a & p) >> 24 == 255).collect();
            let opaque = solid.iter().all(|s| *s);

            let _ = entry.insert(Some(Entry {
                width,
                height,
                opaque,
                solid,
                pixels: buffer,
            }));
        }

        let _ = self.hits.insert(id);

        Ok(self
            .entries
            .get(&id)
            .unwrap()
            .as_ref()
            .map(|entry| {
                tiny_skia::PixmapRef::from_bytes(
                    bytemuck::cast_slice(entry.pixels.get()),
                    entry.width,
                    entry.height,
                )
                .expect("Build pixmap from image bytes")
            })
            .expect("Image should be allocated"))
    }

    fn trim(&mut self) {
        self.entries.retain(|key, _| self.hits.contains(key));
        self.hits.clear();
    }
}

#[derive(Debug)]
struct Entry {
    width: u32,
    height: u32,
    opaque: bool,
    /// Rows without a see-through pixel.
    solid: Vec<bool>,
    pixels: Pixels,
}

#[derive(Debug)]
enum Pixels { Own(Vec<u32>), Ready(crate::core::Bytes) }
impl Pixels { fn get(&self) -> &[u32] { match self { Self::Own(v) => v, Self::Ready(b) => bytemuck::cast_slice(b) } } }
