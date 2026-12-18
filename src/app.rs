use crate::{
    model::{AppResult, Config, ElectronApp},
    shortcut,
    storage::{unique_mod_path, Paths},
    ui::{self, Action},
};
use directories::UserDirs;
use eframe::egui;
use std::{
    fs,
    path::Path,
    process::Command,
};
use uuid::Uuid;

pub struct ModManager {
    paths: Paths,
    config: Config,
    options_for: Option<Uuid>,
    message: Option<String>,
}

impl ModManager {
    pub fn new() -> AppResult<Self> {
        let paths = Paths::new()?;
        let config = paths.load_config()?;
        Ok(Self {
            paths,
            config,
            options_for: None,
            message: None,
        })
    }

    fn set_message(&mut self, message: impl Into<String>) {
        self.message = Some(message.into());
    }

    fn save(&mut self) {
        match self.paths.save_config(&self.config) {
            Ok(()) => self.message = None,
            Err(error) => self.set_message(format!("Could not save settings: {error}")),
        }
    }

    fn handle_action(&mut self, action: Action) {
        let result = match action {
            Action::AddApp => self.add_app(),
            Action::RemoveApp(id) => {
                self.config.apps.retain(|app| app.id != id);
                self.save();
                Ok(())
            }
            Action::OpenOptions(id) => {
                self.options_for = Some(id);
                Ok(())
            }
            Action::BackToApps => {
                self.options_for = None;
                Ok(())
            }
            Action::Launch(id) => self.launch(id),
            Action::CreateShortcut(id) => self.create_shortcut(id),
            Action::AddMod(id) => self.add_mod(id),
            Action::RemoveMod(id, name) => self.remove_mod(id, &name),
            Action::SetModEnabled(id, name, enabled) => {
                self.set_mod_enabled(id, name, enabled);
                self.save();
                Ok(())
            }
        };
        if let Err(error) = result {
            self.set_message(error);
        }
    }

    fn add_app(&mut self) -> AppResult<()> {
        let Some(executable) = rfd::FileDialog::new()
            .add_filter("Windows applications", &["exe"])
            .pick_file()
        else {
            return Ok(());
        };

        if !executable.is_file() {
            return Err("The selected application does not exist.".to_owned());
        }
        let name = executable
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Electron app")
            .to_owned();
        self.config.apps.push(ElectronApp {
            id: Uuid::new_v4(),
            name,
            executable,
            enabled_mods: Vec::new(),
        });
        self.save();
        Ok(())
    }

    fn launch(&mut self, id: Uuid) -> AppResult<()> {
        launch_from_config(&self.config, id)
    }

    fn add_mod(&mut self, app_id: Uuid) -> AppResult<()> {
        let Some(source) = rfd::FileDialog::new()
            .add_filter("JavaScript files", &["js"])
            .pick_file()
        else {
            return Ok(());
        };
        let file_name = source
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| "The selected mod has an invalid filename.".to_owned())?;
        if source
            .extension()
            .and_then(|extension| extension.to_str())
            .map_or(true, |extension| !extension.eq_ignore_ascii_case("js"))
        {
            return Err("Only JavaScript (.js) files can be added as mods.".to_owned());
        }

        let managed_dir = self
            .paths
            .mods_dir()
            .canonicalize()
            .map_err(|error| error.to_string())?;
        let source_is_managed = source
            .canonicalize()
            .map_err(|error| error.to_string())?
            .parent()
            == Some(managed_dir.as_path());
        let destination = if source_is_managed {
            source.clone()
        } else {
            unique_mod_path(self.paths.mods_dir(), file_name)
        };

        if source != destination {
            fs::copy(&source, &destination).map_err(|error| {
                format!("Could not copy {} into the mod library: {error}", source.display())
            })?;
        }

        let stored_name = destination
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| "The mod was copied with an invalid filename.".to_owned())?
            .to_owned();
        let app = self
            .config
            .apps
            .iter_mut()
            .find(|app| app.id == app_id)
            .ok_or_else(|| "The selected application is no longer configured.".to_owned())?;
        if !app.enabled_mods.contains(&stored_name) {
            app.enabled_mods.push(stored_name);
        }
        self.save();
        Ok(())
    }

    fn remove_mod(&mut self, app_id: Uuid, name: &str) -> AppResult<()> {
        let path = self.paths.mods_dir().join(name);
        if path.exists() {
            fs::remove_file(&path)
                .map_err(|error| format!("Could not remove {}: {error}", path.display()))?;
        }
        for app in &mut self.config.apps {
            app.enabled_mods.retain(|enabled| enabled != name);
        }
        if self.options_for == Some(app_id) {
            self.save();
        }
        Ok(())
    }

    fn set_mod_enabled(&mut self, app_id: Uuid, name: String, enabled: bool) {
        if let Some(app) = self.config.apps.iter_mut().find(|app| app.id == app_id) {
            if enabled && !app.enabled_mods.contains(&name) {
                app.enabled_mods.push(name);
            } else if !enabled {
                app.enabled_mods.retain(|enabled_name| enabled_name != &name);
            }
        }
    }

    fn create_shortcut(&mut self, id: Uuid) -> AppResult<()> {
        let app = self
            .config
            .apps
            .iter()
            .find(|app| app.id == id)
            .ok_or_else(|| "The selected application is no longer configured.".to_owned())?;
        let desktop = UserDirs::new()
            .and_then(|user_dirs| user_dirs.desktop_dir().map(Path::to_path_buf))
            .ok_or_else(|| "Could not determine the desktop folder.".to_owned())?;
        fs::create_dir_all(&desktop).map_err(|error| error.to_string())?;
        let shortcut_path = desktop.join(format!("{} (Mod Loader).lnk", app.name));
        shortcut::create_for_app(&shortcut_path, app)?;
        self.set_message(format!("Created shortcut: {}", shortcut_path.display()));
        Ok(())
    }
}

impl eframe::App for ModManager {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut actions = Vec::new();
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Electron Mod Loader");
            ui.add_space(8.0);

            if let Some(id) = self.options_for {
                ui::draw_options(ui, &self.config, &self.paths, id, &mut actions);
            } else {
                ui::draw_apps(ui, &self.config, &mut actions);
            }

            if let Some(message) = &self.message {
                ui.add_space(8.0);
                ui.colored_label(egui::Color32::LIGHT_RED, message);
            }
        });

        for action in actions {
            self.handle_action(action);
        }
    }
}

pub fn launch_configured_app(id: Uuid) -> AppResult<()> {
    let paths = Paths::new()?;
    let config = paths.load_config()?;
    launch_from_config(&config, id)
}

fn launch_from_config(config: &Config, id: Uuid) -> AppResult<()> {
    let app = config
        .apps
        .iter()
        .find(|app| app.id == id)
        .ok_or_else(|| "The selected application is no longer configured.".to_owned())?;
    Command::new(&app.executable)
        .spawn()
        .map_err(|error| format!("Could not launch {}: {error}", app.executable.display()))?;
    Ok(())
}
