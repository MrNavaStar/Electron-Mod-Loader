# Electron Mod Loader

A Windows-focused Rust desktop application for organizing Electron executables and JavaScript mod files.

## Features

- Add, remove, configure, and launch Electron application executables.
- Keep `.js` mod files in the application's managed data directory and enable or disable them per application.
- Show a mod description when its file begins with a `//` line comment or a `/* ... */` block comment.
- Create a Windows desktop shortcut that launches the selected application through this manager.

The current version manages mod files and launch shortcuts; it does **not** execute or inject JavaScript into Electron applications. Actual mod execution needs an explicit, supported integration for the target application.

## Build and run

Install the Rust toolchain, then run:

```powershell
cargo run
```

Build a release executable with:

```powershell
cargo build --release
```

Settings and managed mods are stored under the operating system's per-user local application-data directory.

## Download a Windows build

Every push builds and tests the Windows release executable. Open that commit's workflow run under the repository's **Actions** tab and download the `electron-mod-loader-windows-<commit-sha>` artifact. Artifacts are retained for 30 days.

## Project layout

- `src/main.rs` handles GUI startup and shortcut launch requests.
- `src/app.rs` owns application state and user actions.
- `src/ui.rs` contains the egui views.
- `src/model.rs` defines persisted application and mod data.
- `src/storage.rs` handles configuration, mod files, and mod descriptions.
- `src/shortcut.rs` creates Windows desktop shortcuts.
