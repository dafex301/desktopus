#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The program: one tray icon, and windows that exist only while they are needed.
mod app;
mod artist;
mod home;
mod news;
mod panel;
mod stage;

use kit::iced;

fn main() -> iced::Result {
    // `Desktopus scan` and the like: answers in the terminal, also while the app runs. No window.
    if let Some(words) = desktopus_core::cli::words() { desk::terminal(); std::process::exit(desktopus_core::cli::answer(&words)); }
    // After an update the old copy may need a moment to end.
    update::wait_for_old();
    let hidden = desk::startup::hidden();
    // A second start only shows the window of the first.
    let Some(_only) = desk::single::first(|| app::post(app::Msg::Show(None))) else { return Ok(()) };
    desk::log::start();
    desktopus_core::store::Store::system().prepare(news::VERSION);
    // Before any window: a version that was fetched last time is put in now.
    if news::at_start(hidden) { desk::log::end(); return Ok(()); }
    // Together with the 3D pictures at most half of the processor, at ordinary priority: sound and games come first. A Mac is told that someone is waiting for them.
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    let _ = rayon::ThreadPoolBuilder::new().num_threads((cores / 8).max(1)).start_handler(|_| desk::drawing()).build_global();
    let mut d = iced::daemon(move || app::App::start(hidden), app::App::update, app::App::view).title("Desktopus").subscription(app::App::watch).theme(app::App::look)
        .style(|_, _| iced::theme::Style { background_color: iced::Color::TRANSPARENT, text_color: iced::Color::BLACK }).default_font(kit::MEDIUM);
    for f in kit::FONTS { d = d.font(f); }
    d.run()
}
