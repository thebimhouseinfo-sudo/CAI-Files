use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts, EguiPlugin, EguiPrimaryContextPass};

#[derive(Resource, Default)]
struct Probe {
    mode: usize,
    active: usize,
    entries: Vec<String>,
}

fn setup(mut commands: Commands) {
    commands.spawn(Camera2d);
    let entries = std::fs::read_dir(".")
        .into_iter()
        .flatten()
        .filter_map(std::result::Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    commands.insert_resource(Probe { entries, ..default() });
}

fn draw(mut contexts: EguiContexts, mut probe: ResMut<Probe>) -> Result {
    let ctx = contexts.ctx_mut()?;
    egui::Window::new("CAI M0 — Bevy").show(ctx, |ui| {
        ui.label("Host spike only — viewer panes are placeholders.");
        ui.horizontal(|ui| {
            for (i, title) in ["Single", "Vertical", "Horizontal"].iter().enumerate() {
                ui.selectable_value(&mut probe.mode, i, *title);
            }
        });
        ui.collapsing("Actual current directory", |ui| {
            for entry in &probe.entries {
                ui.label(entry);
            }
        });
        let labels = ["PDF placeholder", "Workbook placeholder", "3D placeholder"];
        if probe.mode == 0 {
            ui.horizontal(|ui| {
                for (i, name) in labels.iter().enumerate() {
                    ui.selectable_value(&mut probe.active, i, *name);
                }
            });
            ui.group(|ui| { ui.label(labels[probe.active]); });
        } else {
            let pane = |ui: &mut egui::Ui, active: &mut usize| {
                for (i, name) in labels.iter().enumerate() {
                    ui.group(|ui| {
                        ui.selectable_value(active, i, *name);
                        ui.label("No document loaded");
                    });
                }
            };
            if probe.mode == 1 {
                ui.horizontal(|ui| pane(ui, &mut probe.active));
            } else {
                ui.vertical(|ui| pane(ui, &mut probe.active));
            }
        }
        ui.label(format!("Active pane: {}", labels[probe.active]));
    });
    Ok(())
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(EguiPlugin::default())
        .add_systems(Startup, setup)
        .add_systems(EguiPrimaryContextPass, draw)
        .run();
}
