//! The pages of sound outputs with their equalizer, cameras, microphones and OBS.
mod audio;
#[cfg(windows)]
mod camera;
#[cfg(target_os = "macos")]
#[path = "camera_mac.rs"]
mod camera;
mod controls;
mod effects;
mod laptop;
pub mod live;
pub mod looks;
mod math;
mod obs;
pub mod sound;
pub mod studio;

use kit::{Services, Source};
use std::sync::Arc;

/// Sound outputs, then cameras and microphones.
pub fn sources(_: &Arc<Services>) -> Vec<Arc<dyn Source>> { vec![Arc::new(sound::Sounds::system()), Arc::new(studio::Studio::system())] }
