mod app;
mod inject;
mod model;
mod shortcut;
mod storage;
mod ui;

use app::{launch_configured_app, ModManager};
use uuid::Uuid;

fn main() -> eframe::Result<()> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() == Some("--launch") {
        let Some(id) = args.next().and_then(|value| Uuid::parse_str(&value).ok()) else {
            eprintln!("Invalid or missing application ID.");
            return Ok(());
        };
        if let Err(error) = launch_configured_app(id) {
            eprintln!("{error}");
        }
        return Ok(());
    }

    let manager = ModManager::new().map_err(|error| {
        eprintln!("Could not load application settings: {error}");
        eframe::Error::AppCreation(Box::new(std::io::Error::other(error)))
    })?;
    eframe::run_native(
        "Electron Mod Loader",
        eframe::NativeOptions::default(),
        Box::new(move |_creation_context| Ok(Box::new(manager))),
    )
}
