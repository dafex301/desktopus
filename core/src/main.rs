//! The commands of the app as a program of its own, for work on the code.
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::exit(desktopus_core::cli::answer(&args));
}
