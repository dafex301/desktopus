pub mod beken;
pub mod bitdo;
pub mod bitdo_input;
pub mod gamesir;
mod paw3311;
#[cfg(any(windows, target_os = "linux"))]
pub mod perihub;
/// PeriHub does not run on macOS.
#[cfg(not(any(windows, target_os = "linux")))]
#[path = "perihub_none.rs"]
pub mod perihub;
pub mod via;
