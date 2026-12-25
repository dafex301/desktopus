//! The device drivers of PeriHub, without its app. Written for Desktopus: see VENDORED.md.

pub mod apex;
pub mod battery;
pub mod color;
pub mod config;
pub mod confirmed;
pub mod conflicts;
pub mod corsair;
pub mod effects;
pub mod error;
pub mod g300;
pub mod hid_descriptor;
pub mod hidpp;
pub mod kblayout;
pub mod ledmap;
pub mod manager;
pub mod mouse;
pub mod peripheral;
pub mod replay;
pub mod undo;
pub mod worker;
pub mod writes;

mod left_out;
#[cfg(target_os = "linux")]
use left_out::focus;
#[cfg(windows)]
use left_out::rawinput;
use left_out::{game_lighting, softmacro};

pub use color::Rgb;
pub use error::{Error, Result};
