# Electron Mod Loader

A Windows-focused Rust desktop application for organizing Electron executables and JavaScript mod files, and for injecting those mods into the applications at runtime.

## Features

- Add, remove, configure, and launch Electron application executables.
- Keep `.js` mod files in the application's managed data directory and enable or disable them per application.
- Show a mod description when its file begins with a `//` line comment or a `/* ... */` block comment.
- Inject every enabled mod into the application when it is launched, using the Chrome DevTools remote debugging protocol (the same approach as [itsKaynine/electron-injector](https://github.com/itsKaynine/electron-injector)): the app is started with `--remote-debugging-port`, its debug pages are discovered over HTTP, and each mod is evaluated over the DevTools WebSocket with `Runtime.evaluate`.
- Create a Windows desktop shortcut that launches the selected application through this manager, with its mods injected.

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
- `src/inject.rs` launches Electron apps with remote debugging enabled and injects the enabled mods over the DevTools protocol.
- `src/ui.rs` contains the egui views.
- `src/model.rs` defines persisted application and mod data.
- `src/storage.rs` handles configuration, mod files, and mod descriptions.
- `src/shortcut.rs` creates Windows desktop shortcuts.

## Notes on injection

- Injection requires the target application to accept Chromium's `--remote-debugging-port` flag; apps that disable it via Electron fuses or similar protections cannot be injected.
- Injection runs in the background after launch; the mod manager reports per-mod success or failure in its status line.
