#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod app;
#[cfg(windows)]
mod debug_console;
mod inject;
mod model;
mod shortcut;
mod storage;
mod ui;

use app::{launch_configured_app, ModManager};
use uuid::Uuid;

/// Prints a message to stderr. `eprintln!` silently ignores write errors, so
/// this is safe even when the app runs without a console.
pub fn log(message: &str) {
    eprintln!("{message}");
}

fn main() -> eframe::Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(position) = args.iter().position(|arg| arg == "--debug") {
        args.remove(position);
        attach_debug_console();
    }

    let mut args = args.into_iter();
    if args.next().as_deref() == Some("--launch") {
        let Some(id) = args.next().and_then(|value| Uuid::parse_str(&value).ok()) else {
            log("Invalid or missing application ID.");
            return Ok(());
        };
        if let Err(error) = launch_configured_app(id) {
            log(&error);
        }
        return Ok(());
    }

    let manager = ModManager::new().map_err(|error| {
        log(&format!("Could not load application settings: {error}"));
        eframe::Error::AppCreation(Box::new(std::io::Error::other(error)))
    })?;
    eframe::run_native(
        "Electron Mod Loader",
        eframe::NativeOptions::default(),
        Box::new(move |_creation_context| Ok(Box::new(manager))),
    )
}

#[cfg(windows)]
fn attach_debug_console() {
    debug_console::attach();
}

#[cfg(not(windows))]
fn attach_debug_console() {
    // Output is already visible when the app is started from a terminal.
}