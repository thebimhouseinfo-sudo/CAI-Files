use eframe::egui;

#[derive(Default)]
struct Probe {
    mode: usize,
    active: usize,
    entries: Vec<String>,
}

impl Probe {
    fn new() -> Self {
        let entries = std::fs::read_dir(".")
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        Self { entries, ..Self::default() }
    }
}

impl eframe::App for Probe {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("CAI M0 — eframe");
            ui.label("Host spike only — viewer panes are placeholders.");
            ui.horizontal(|ui| {
                for (i, title) in ["Single", "Vertical", "Horizontal"].iter().enumerate() {
                    ui.selectable_value(&mut self.mode, i, *title);
                }
            });
            ui.collapsing("Actual current directory", |ui| {
                for entry in &self.entries {
                    ui.label(entry);
                }
            });
            let labels = ["PDF placeholder", "Workbook placeholder", "3D placeholder"];
            if self.mode == 0 {
                ui.horizontal(|ui| {
                    for (i, name) in labels.iter().enumerate() {
                        ui.selectable_value(&mut self.active, i, *name);
                    }
                });
                ui.group(|ui| { ui.label(labels[self.active]); });
            } else {
                let pane = |ui: &mut egui::Ui, active: &mut usize| {
                    for (i, name) in labels.iter().enumerate() {
                        ui.group(|ui| {
                            ui.selectable_value(active, i, *name);
                            ui.label("No document loaded");
                        });
                    }
                };
                if self.mode == 1 {
                    ui.horizontal(|ui| pane(ui, &mut self.active));
                } else {
                    ui.vertical(|ui| pane(ui, &mut self.active));
                }
            }
            ui.label(format!("Active pane: {}", labels[self.active]));
        });
    }
}

fn main() -> eframe::Result {
    eframe::run_native(
        "CAI M0 eframe",
        eframe::NativeOptions::default(),
        Box::new(|_| Ok(Box::new(Probe::new()))),
    )
}
