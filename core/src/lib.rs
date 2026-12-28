//! Desktopus core: find peripherals, identify them from data files, and read or
//! change their settings. Rules only, no AI and no network access.
pub mod cli;
pub mod definition;
pub mod engine;
pub mod families;
pub mod hid;
pub mod keycodes;
pub mod live;
pub mod macros;
pub mod model;
pub mod monitor;
pub mod scan;
pub mod sound;
pub mod store;
pub mod studio;

pub type Result<T> = std::result::Result<T, String>;
