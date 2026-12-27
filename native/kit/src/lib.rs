//! What every part of the window shares: devices, pages, their settings as data, and how those are drawn.
//! docs/native.md explains it.
pub mod draw;
pub mod icon;
pub mod item;
pub mod latest;
pub mod names;
pub mod page;
pub mod preview;
pub mod store;
pub mod theme;

pub use iced;
pub use item::{Action, Choice, Event, Item, Kind, LookCard};
pub use page::{Backup, Cx, Device, Notice, Page, Post, Scene, Services, Source, Tab};
pub use theme::Theme;

pub type Result<T> = std::result::Result<T, String>;

use iced::{Font, font};
const fn onest(weight: font::Weight) -> Font {
    Font { family: font::Family::Name("Onest"), weight, stretch: font::Stretch::Normal, style: font::Style::Normal }
}
pub const MEDIUM: Font = onest(font::Weight::Medium);
pub const SEMI: Font = onest(font::Weight::Semibold);
pub const BOLD: Font = onest(font::Weight::Bold);
pub const FONTS: [&[u8]; 3] = [include_bytes!("../assets/Onest-Medium.ttf"), include_bytes!("../assets/Onest-SemiBold.ttf"), include_bytes!("../assets/Onest-Bold.ttf")];
