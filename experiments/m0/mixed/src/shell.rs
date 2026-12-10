//! Reference-aligned M0 shell, not the production CAI framework.
use super::Probe;
use eframe::egui::{self, Color32, RichText};
use std::path::{Path, PathBuf};

const LABELS: [&str; 3] = ["sample.pdf", "sample.xlsx", "sample.glb"];
const TYPES: [&str; 3] = ["PDF", "Excel", "3D"];
const BG: Color32 = Color32::from_rgb(32, 34, 38);
const PANEL: Color32 = Color32::from_rgb(37, 39, 43);
const BAR: Color32 = Color32::from_rgb(48, 50, 55);
const CANVAS: Color32 = Color32::from_rgb(23, 27, 32);
const ACCENT: Color32 = Color32::from_rgb(107, 165, 220);

pub(super) fn visuals() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.panel_fill = PANEL;
    v.window_fill = BG;
    v.extreme_bg_color = CANVAS;
    v.override_text_color = Some(Color32::from_rgb(215, 219, 224));
    v.selection.bg_fill = Color32::from_rgb(55, 65, 77);
    v.selection.stroke = egui::Stroke::new(1.0, ACCENT);
    v
}
fn frame(fill: Color32) -> egui::Frame {
    egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(7, 4))
}
pub(super) struct Shell {
    base: PathBuf,
    tabs: Vec<usize>,
    search: String,
    nav: bool,
    inspector: bool,
    favorites: bool,
    view_ribbon: bool,
    ribbon: bool,
    full: bool,
    properties: bool,
    pdf_zoom: f32,
}
impl Shell {
    pub(super) fn new(base: &Path) -> Self {
        Self { base: base.to_path_buf(), tabs: vec![0], search: String::new(), nav: true, inspector: true, favorites: false, view_ribbon: false, ribbon: true, full: false, properties: false, pdf_zoom: 1.0 }
    }
    pub(super) fn pdf_zoom(&self) -> f32 { self.pdf_zoom }
    fn open(&mut self, active: &mut usize, index: usize, new_tab: bool) {
        if !self.tabs.contains(&index) {
            if new_tab || self.tabs.is_empty() {
                self.tabs.push(index);
            } else if let Some(pos) = self.tabs.iter().position(|x| *x == *active) {
                self.tabs[pos] = index;
            }
        }
        *active = index;
        self.properties = false;
    }
    fn close(&mut self, active: &mut usize, index: usize) {
        if let Some(pos) = self.tabs.iter().position(|x| *x == index) {
            self.tabs.remove(pos);
            if *active == index {
                *active = self.tabs.get(pos.saturating_sub(1)).copied().unwrap_or(0);
            }
        }
    }
}
impl Probe {
    pub(super) fn shell_frame(&mut self, ui: &mut egui::Ui) {
        if ui.input(|i| i.key_pressed(egui::Key::F11)) { self.shell.full = !self.shell.full; }
        if self.shell.full {
            egui::Panel::top("focus-controls").resizable(false).frame(frame(BAR)).show(ui, |ui| {
                if ui.button("Exit full screen (F11)").clicked() { self.shell.full = false; }
                ui.label("Reading mode");
            });
            self.workspace(ui, false);
            return;
        }
        egui::Panel::top("brand").resizable(false).frame(frame(BAR)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("CAI").size(19.0).strong());
                ui.weak("/");
                ui.label("Explorer");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Full screen").clicked() { self.shell.full = true; }
                    if ui.button(if self.shell.ribbon {"Hide ribbon"} else {"Show ribbon"}).clicked() { self.shell.ribbon = !self.shell.ribbon; }
                    ui.weak("M0 • READ-ONLY FIXTURES");
                });
            });
        });
        egui::Panel::top("menu").resizable(false).frame(frame(PANEL)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Close active tab").clicked() { let id = self.active; self.shell.close(&mut self.active, id); }
                });
                ui.menu_button("View", |ui| {
                    ui.checkbox(&mut self.shell.nav, "Explorer");
                    ui.checkbox(&mut self.shell.inspector, "Inspector");
                    ui.checkbox(&mut self.shell.ribbon, "Ribbon");
                    ui.checkbox(&mut self.shell.full, "Full screen");
                });
                ui.menu_button("Help", |ui| { ui.label("M0 research build. Bundled documents only."); });
            });
        });
        if self.shell.ribbon {
            egui::Panel::top("ribbon").resizable(false).frame(frame(BAR)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let label = if self.shell.tabs.is_empty() { "Document" } else { TYPES[self.active] };
                    if ui.selectable_label(!self.shell.view_ribbon, label).clicked() { self.shell.view_ribbon = false; }
                    if ui.selectable_label(self.shell.view_ribbon, "View").clicked() { self.shell.view_ribbon = true; }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if self.shell.view_ribbon {
                        for (i, (glyph, label)) in [("▣", "Single View"), ("▥", "Tile Vertical"), ("▤", "Tile Horizontal")].iter().enumerate() {
                            if ui.add_sized([94.0, 43.0], egui::Button::new(format!("{glyph}\n{label}")).selected(self.mode == i)).clicked() { self.mode = i; }
                        }
                    } else if self.shell.tabs.is_empty() {
                        ui.weak("Select a document in Explorer");
                    } else {
                        match self.active {
                            0 => {
                                if ui.button("Fit Page").clicked() { self.shell.pdf_zoom = 1.0; }
                                if ui.button("Zoom +").clicked() { self.shell.pdf_zoom = (self.shell.pdf_zoom * 1.2).min(4.0); }
                                if ui.button("Zoom -").clicked() { self.shell.pdf_zoom = (self.shell.pdf_zoom / 1.2).max(0.25); }
                                ui.label("Page 1 / 1");
                            }
                            1 => { ui.label("Equipment sheet • Read only"); }
                            _ => {
                                if ui.button("Fit").clicked() { self.distance = 8.0; self.yaw = 0.6; self.pitch = 0.45; }
                                if ui.button("Show All").clicked() { self.visible = [true; 2]; }
                                ui.weak("Shift+left drag: orbit • Wheel: zoom");
                            }
                        }
                    }
                });
            });
        }
        egui::Panel::bottom("status").resizable(false).frame(frame(PANEL)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Ready").color(Color32::from_rgb(148, 196, 160)));
                ui.separator(); ui.weak("Read-only preview");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.weak("M0 feasibility • not production"); });
            });
        });
        egui::Panel::left("activity").exact_size(42.0).resizable(false).frame(frame(BAR)).show(ui, |ui| {
            if ui.add_sized([30.0, 37.0], egui::Button::new("▤").selected(self.shell.nav && !self.shell.favorites)).on_hover_text("Explorer").clicked() {
                if self.shell.nav && !self.shell.favorites { self.shell.nav = false; } else { self.shell.nav = true; self.shell.favorites = false; }
            }
            if ui.add_sized([30.0, 37.0], egui::Button::new("☆").selected(self.shell.nav && self.shell.favorites)).on_hover_text("Favorites").clicked() {
                if self.shell.nav && self.shell.favorites { self.shell.nav = false; } else { self.shell.nav = true; self.shell.favorites = true; }
            }
            if ui.add_sized([30.0, 37.0], egui::Button::new("▥").selected(self.shell.inspector)).on_hover_text("Inspector").clicked() { self.shell.inspector = !self.shell.inspector; }
        });
        if self.shell.nav {
            egui::Panel::left("explorer").default_size(246.0).size_range(150.0..=380.0).frame(frame(PANEL)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(if self.shell.favorites {"FAVORITES"} else {"PROJECT EXPLORER"});
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.small_button("×").clicked() { self.shell.nav = false; } });
                });
                ui.separator();
                if self.shell.favorites { ui.weak("Favorites persistence not implemented in this spike."); return; }
                ui.add(egui::TextEdit::singleline(&mut self.shell.search).hint_text("Filter files..."));
                ui.weak("Bundled fixture folder only");
                ui.separator();
                let q = self.shell.search.to_lowercase();
                egui::CollapsingHeader::new("fixtures").default_open(true).show(ui, |ui| {
                    for (i, name) in LABELS.iter().enumerate() {
                        if !name.contains(&q) || !self.shell.base.join("fixtures").join(name).is_file() { continue; }
                        let response = ui.selectable_label(!self.shell.tabs.is_empty() && self.active == i, format!("{}   {name}", ["PDF", "XLS", "GLB"][i]));
                        let ctrl = ui.input(|x| x.modifiers.ctrl || x.modifiers.shift);
                        if response.clicked() && !ctrl { self.shell.open(&mut self.active, i, false); }
                        response.context_menu(|ui| {
                            if ui.button("View in New Tab").clicked() { self.shell.open(&mut self.active, i, true); }
                        });
                    }
                });
            });
        }
        if self.shell.inspector {
            egui::Panel::right("inspector").default_size(260.0).size_range(150.0..=380.0).frame(frame(PANEL)).show(ui, |ui| {
                let object_tree = !self.shell.tabs.is_empty() && self.active == 2 && !self.shell.properties;
                ui.horizontal(|ui| {
                    ui.strong(if object_tree {"OBJECT TREE"} else {"PROPERTIES"});
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if ui.small_button("×").clicked() { self.shell.inspector = false; } });
                });
                ui.separator();
                if self.shell.tabs.is_empty() { ui.weak("No document selected"); return; }
                if self.active == 2 {
                    ui.horizontal(|ui| {
                        if ui.selectable_label(!self.shell.properties, "Object Tree").clicked() { self.shell.properties = false; }
                        if ui.selectable_label(self.shell.properties, "Properties").clicked() { self.shell.properties = true; }
                    });
                }
                if object_tree {
                    if ui.button("Show All").clicked() { self.visible = [true; 2]; }
                    egui::CollapsingHeader::new("GLB nodes (fixture)").default_open(true).show(ui, |ui| {
                        for (i, name) in ["AHU", "FCU"].iter().enumerate() { ui.checkbox(&mut self.visible[i], *name); }
                    });
                } else {
                    ui.label(RichText::new(LABELS[self.active]).strong());
                    ui.weak("FILE INFORMATION");
                    ui.separator();
                    ui.label(format!("Type   {}", TYPES[self.active]));
                    if let Ok(m) = std::fs::metadata(self.shell.base.join("fixtures").join(LABELS[self.active])) { ui.label(format!("Size   {} bytes", m.len())); }
                    ui.label("Access   Read only");
                    ui.label("Source   Bundled fixture");
                }
            });
        }
        self.workspace(ui, true);
    }

    fn workspace(&mut self, ui: &mut egui::Ui, chrome: bool) {
        egui::CentralPanel::default().frame(frame(CANVAS)).show(ui, |ui| {
            if chrome {
                ui.horizontal_wrapped(|ui| {
                    let tabs = self.shell.tabs.clone();
                    for id in tabs {
                        if ui.selectable_label(id == self.active, LABELS[id]).clicked() { self.active = id; self.shell.properties = false; }
                        if ui.small_button("×").on_hover_text(format!("Close {}", LABELS[id])).clicked() { self.shell.close(&mut self.active, id); }
                        ui.separator();
                    }
                });
                ui.separator();
            }
            let tabs = self.shell.tabs.clone();
            if tabs.is_empty() { ui.centered_and_justified(|ui| { ui.weak("Select a file in Explorer"); }); return; }
            let available = ui.available_size().max(egui::vec2(1.0, 1.0));
            let n = tabs.len() as f32;
            let gap = ui.spacing().item_spacing;
            match self.mode {
                0 => self.pane(ui, self.active, available),
                1 => { ui.horizontal_top(|ui| {
                    let size = egui::vec2(((available.x-(n-1.0)*gap.x)/n).max(1.0), available.y);
                    for i in tabs { self.pane(ui, i, size); }
                }); }
                _ => {
                    let size = egui::vec2(available.x, ((available.y-(n-1.0)*gap.y)/n).max(1.0));
                    for i in tabs { self.pane(ui, i, size); }
                }
            }
        });
    }
}
