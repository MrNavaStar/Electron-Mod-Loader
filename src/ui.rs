use crate::{
    model::Config,
    storage::Paths,
};
use eframe::egui;
use uuid::Uuid;

pub(crate) enum Action {
    AddApp,
    RemoveApp(Uuid),
    OpenOptions(Uuid),
    BackToApps,
    Launch(Uuid),
    CreateShortcut(Uuid),
    AddMod(Uuid),
    RemoveMod(Uuid, String),
    SetModEnabled(Uuid, String, bool),
}

pub(super) fn draw_apps(ui: &mut egui::Ui, config: &Config, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.heading("Applications");
        if ui.button("Add application").clicked() {
            actions.push(Action::AddApp);
        }
    });
    ui.label("Choose an Electron executable to manage or launch.");
    ui.add_space(8.0);

    if config.apps.is_empty() {
        ui.label("No applications added yet.");
        return;
    }

    egui::ScrollArea::vertical().show(ui, |ui| {
        for app in &config.apps {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    if ui.button("Options").clicked() {
                        actions.push(Action::OpenOptions(app.id));
                    }
                    ui.vertical(|ui| {
                        ui.strong(&app.name);
                        ui.small(app.executable.display().to_string());
                    });
                    if ui.button("Launch").clicked() {
                        actions.push(Action::Launch(app.id));
                    }
                    if ui.button("Desktop shortcut").clicked() {
                        actions.push(Action::CreateShortcut(app.id));
                    }
                    if ui.button("Remove").clicked() {
                        actions.push(Action::RemoveApp(app.id));
                    }
                });
            });
        }
    });
}

pub(super) fn draw_options(
    ui: &mut egui::Ui,
    config: &Config,
    paths: &Paths,
    app_id: Uuid,
    actions: &mut Vec<Action>,
) {
    let Some(app) = config.apps.iter().find(|app| app.id == app_id) else {
        ui.label("This application is no longer configured.");
        if ui.button("Back").clicked() {
            actions.push(Action::BackToApps);
        }
        return;
    };

    ui.horizontal(|ui| {
        if ui.button("Back").clicked() {
            actions.push(Action::BackToApps);
        }
        ui.heading(format!("{} — Mods", app.name));
        if ui.button("Add mod").clicked() {
            actions.push(Action::AddMod(app_id));
        }
    });
    ui.label("JavaScript files are copied to the managed mod library and enabled per application.");
    ui.label(
        "Enabled mods are injected into the application through the Chrome DevTools remote \
         debugging protocol when you launch it.",
    );
    ui.add_space(8.0);

    match paths.read_mods() {
        Ok(mods) if mods.is_empty() => {
            ui.label("No JavaScript mods in the managed library.");
        }
        Ok(mods) => {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for item in mods {
                    let mut enabled = app.enabled_mods.contains(&item.name);
                    ui.group(|ui| {
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut enabled, "").changed() {
                                actions.push(Action::SetModEnabled(
                                    app_id,
                                    item.name.clone(),
                                    enabled,
                                ));
                            }
                            ui.vertical(|ui| {
                                ui.strong(&item.name);
                                if let Some(description) = item.description {
                                    ui.small(description);
                                }
                            });
                            if ui.button("Remove mod").clicked() {
                                actions.push(Action::RemoveMod(app_id, item.name));
                            }
                        });
                    });
                }
            });
        }
        Err(error) => {
            ui.colored_label(egui::Color32::LIGHT_RED, format!("Could not list mods: {error}"));
        }
    }
}
