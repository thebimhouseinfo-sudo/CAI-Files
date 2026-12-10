//! Reference-aligned M0 shell, not the production CAI framework.
use super::{Probe, folder_tree::{self, Entry, Kind}, theme::Mode};
use std::collections::HashMap;
use eframe::egui::{self, Color32, RichText};
use std::path::{Path, PathBuf};

const LABELS: [&str; 3] = ["sample.pdf", "sample.xlsx", "sample.glb"];
const TYPES: [&str; 3] = ["PDF", "Excel", "3D"];
fn frame(fill: Color32) -> egui::Frame {
    egui::Frame::new().fill(fill).inner_margin(egui::Margin::symmetric(7, 4))
}

#[derive(Clone, Copy)]
enum Glyph { Explorer, Favorites, Inspector, Single, Vertical, Horizontal, Close }

fn icon_button(ui: &mut egui::Ui, glyph: Glyph, label: &str, on: bool, size: egui::Vec2, fill: Color32, indicator: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let paint = ui.painter();
        let visuals = ui.style().interact(&response);
        let bg = if response.hovered() || response.is_pointer_button_down_on() { visuals.weak_bg_fill } else if on { fill } else { Color32::TRANSPARENT };
        paint.rect_filled(rect, 2.0, bg);
        if on { paint.line_segment([rect.left_top(), rect.left_bottom()], egui::Stroke::new(2.0, indicator)); }
        if response.has_focus() { paint.rect_stroke(rect.shrink(1.0), 2.0, egui::Stroke::new(1.0, indicator), egui::StrokeKind::Inside); }
        let c = rect.center();
        let s = egui::Stroke::new(1.4, visuals.fg_stroke.color);
        let at = |x, y| c + egui::vec2(x, y);
        let line = |a, b| paint.line_segment([a, b], s);
        match glyph {
            Glyph::Close => { line(at(-3.5,-3.5),at(3.5,3.5)); line(at(3.5,-3.5),at(-3.5,3.5)); }
            Glyph::Favorites => {
                let pts = (0..10).map(|i| {
                    let angle = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                    let r = if i % 2 == 0 { 8.0 } else { 3.7 };
                    at(r*angle.cos(),r*angle.sin())
                }).collect();
                paint.add(egui::Shape::closed_line(pts, s));
            }
            Glyph::Explorer => {
                paint.add(egui::Shape::closed_line(vec![at(-8.0,-6.0),at(-2.0,-6.0),at(0.0,-3.0),at(8.0,-3.0),at(8.0,6.0),at(-8.0,6.0)],s));
            }
            _ => {
                paint.rect_stroke(egui::Rect::from_center_size(c,egui::vec2(15.0,12.0)), 1.0, s, egui::StrokeKind::Inside);
                match glyph {
                    Glyph::Inspector => { line(at(2.0,-5.5),at(2.0,5.5)); }
                    Glyph::Vertical => { line(at(0.0,-5.5),at(0.0,5.5)); }
                    Glyph::Horizontal => { line(at(-7.0,0.0),at(7.0,0.0)); }
                    _ => (),
                }
            }
        }
    }
    response.on_hover_text(label)
}

pub(super) struct Shell {
    base: PathBuf,
    tabs: Vec<usize>,
    text_documents: HashMap<usize, TextDocument>,
    next_document: usize,
    preview_error: Option<String>,
    search: String,
    nav: bool,
    inspector: bool,
    favorites: bool,
    pub(super) favorite_paths: Vec<PathBuf>,
    folder_text: String,
    folder: PathBuf,
    folder_rows: HashMap<PathBuf, Result<Vec<Entry>, String>>,
    folder_error: Option<String>,
    view_ribbon: bool,
    ribbon: bool,
    full: bool,
    properties: bool,
    pdf_zoom: f32,
    pub(super) theme: Mode,
}
struct TextDocument { path: PathBuf, body: String }

impl Shell {
    pub(super) fn new(base: &Path, theme: Mode, saved_favorites: Option<String>) -> Self {
        let folder = base.join("fixtures");
        let favorite_paths = saved_favorites.unwrap_or_default().lines().filter(|line| !line.is_empty()).map(PathBuf::from).collect();
        let mut out = Self { base: base.to_path_buf(), tabs: vec![0], text_documents: HashMap::new(), next_document: LABELS.len(), preview_error: None, search: String::new(), nav: true, inspector: true, favorites: false, view_ribbon: false, ribbon: true, full: false, properties: false, pdf_zoom: 1.0, theme, favorite_paths, folder_text: folder.to_string_lossy().into_owned(), folder: folder.clone(), folder_rows: HashMap::new(), folder_error: None };
        out.browse(folder);
        out
    }
    fn browse(&mut self, folder: PathBuf) {
        match folder_tree::children(&folder) {
            Ok(entries) => {
                self.folder_rows.clear();
                self.folder_rows.insert(folder.clone(), Ok(entries));
                self.folder_error = None;
                self.folder_text = folder.to_string_lossy().into_owned();
                self.folder = folder;
            }
            Err(err) => self.folder_error = Some(format!("Cannot open folder: {err}")),
        }
    }
    fn tree(&mut self, ui: &mut egui::Ui, folder: &Path, active: &mut usize, q: &str, depth: usize) {
        if depth == 32 {
            ui.weak("Enter this folder's path to browse deeper.");
            return;
        }
        let rows = self.folder_rows.entry(folder.to_path_buf())
            .or_insert_with(|| folder_tree::children(folder).map_err(|e| e.to_string())).clone();
        let rows = match rows {
            Ok(rows) => rows,
            Err(err) => { ui.label(format!("Cannot list folder: {err}")); return; }
        };
        for entry in rows {
            let path = entry.path;
            if entry.kind == Kind::Folder {
                // Keep folders visible: the filter does not scan unopened subtrees.
                let header = egui::CollapsingHeader::new(entry.name)
                    .id_salt(&path)
                    .show(ui, |ui| self.tree(ui, &path, active, q, depth + 1));
                header.header_response.on_hover_text(path.display().to_string()).context_menu(|ui| {
                    if ui.button("Add to Favorites").clicked() { self.favorite(path.clone()); ui.close(); }
                });
                continue;
            }
            if !entry.name.to_lowercase().contains(q) { continue; }
            let preview = (entry.kind == Kind::File).then(|| LABELS.iter().position(|name| path == self.base.join("fixtures").join(name))).flatten();
            ui.push_id(&path, |ui| {
                if let Some(i) = preview {
                    let row = ui.selectable_label(!self.tabs.is_empty() && *active == i, entry.name);
                    if row.clicked() && !ui.input(|x| x.modifiers.ctrl || x.modifiers.shift) {
                        self.open(active, i, false);
                    }
                    row.context_menu(|ui| {
                        if ui.button("View in New Tab").clicked() { self.open(active, i, true); ui.close(); }
                    });
                } else if entry.kind == Kind::File && super::text_preview::accepts(&path) {
                    let selected = self.text_documents.get(active).is_some_and(|d| d.path == path);
                    let row = ui.selectable_label(selected, entry.name).on_hover_text(path.display().to_string());
                    if row.clicked() && !ui.input(|x| x.modifiers.ctrl || x.modifiers.shift) {
                        self.open_text(active, &path, false);
                    }
                    row.context_menu(|ui| {
                        if ui.button("View in New Tab").clicked() { self.open_text(active, &path, true); ui.close(); }
                    });
                } else {
                    ui.label(entry.name).on_hover_text("Listed only; preview is unavailable for this format.");
                }
            });
        }
    }
    fn open_text(&mut self, active: &mut usize, path: &Path, new_tab: bool) {
        self.preview_error = None;
        if let Some(id) = self.text_documents.iter().find_map(|(id, d)| (d.path.as_path() == path).then_some(*id)) {
            self.open(active, id, new_tab);
            return;
        }
        let body = match super::text_preview::read(path) {
            Ok(body) => body,
            Err(err) => { self.preview_error = Some(format!("Cannot preview {}: {err}", path.display())); return; }
        };
        let id = self.next_document;
        self.next_document += 1;
        self.text_documents.insert(id, TextDocument { path: path.to_owned(), body });
        self.open(active, id, new_tab);
    }
    pub(super) fn title(&self, index: usize) -> String {
        if let Some(label) = LABELS.get(index) { return (*label).to_owned(); }
        self.text_documents.get(&index)
            .and_then(|d| d.path.file_name()).map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Document".to_owned())
    }
    pub(super) fn text(&self, index: usize) -> Option<&str> {
        self.text_documents.get(&index).map(|d| d.body.as_str())
    }
    fn kind(&self, index: usize) -> &'static str {
        TYPES.get(index).copied().unwrap_or("Text")
    }
    fn favorite(&mut self, folder: PathBuf) {
        if !self.favorite_paths.contains(&folder) { self.favorite_paths.push(folder); }
    }
    pub(super) fn pdf_zoom(&self) -> f32 { self.pdf_zoom }
    fn open(&mut self, active: &mut usize, index: usize, new_tab: bool) {
        if !self.tabs.contains(&index) {
            if new_tab || self.tabs.is_empty() {
                self.tabs.push(index);
            } else if let Some(pos) = self.tabs.iter().position(|x| *x == *active) {
                self.tabs[pos] = index;
                self.text_documents.remove(active);
            }
        }
        *active = index;
        self.properties = false;
    }
    fn close(&mut self, active: &mut usize, index: usize) {
        if let Some(pos) = self.tabs.iter().position(|x| *x == index) {
            self.tabs.remove(pos);
            self.text_documents.remove(&index);
            if *active == index {
                *active = self.tabs.get(pos.saturating_sub(1)).copied().unwrap_or(0);
            }
        }
    }
}
impl Probe {
    pub(super) fn shell_frame(&mut self, ui: &mut egui::Ui) {
        let p = self.shell.theme.palette();
        if ui.input(|i| i.key_pressed(egui::Key::F11)) { self.shell.full = !self.shell.full; }
        if self.shell.full {
            egui::Panel::top("focus-controls").resizable(false).frame(frame(p.header)).show(ui, |ui| {
                if ui.button("Exit full screen (F11)").clicked() { self.shell.full = false; }
                ui.label("Reading mode");
            });
            self.workspace(ui, false);
            return;
        }
        egui::Panel::top("brand").resizable(false).frame(frame(p.header)).show(ui, |ui| {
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
        egui::Panel::top("menu").resizable(false).frame(frame(p.panel)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Close active tab").clicked() { let id = self.active; self.shell.close(&mut self.active, id); }
                });
                ui.menu_button("View", |ui| {
                    ui.checkbox(&mut self.shell.nav, "Explorer");
                    ui.checkbox(&mut self.shell.inspector, "Inspector");
                    ui.checkbox(&mut self.shell.ribbon, "Ribbon");
                    ui.checkbox(&mut self.shell.full, "Full screen");
                    ui.separator();
                    for (mode, label) in [(Mode::Dark, "Dark theme"), (Mode::Light, "Light theme")] {
                        if ui.selectable_label(self.shell.theme == mode, label).clicked() {
                            self.shell.theme = mode;
                            mode.activate(ui.ctx());
                            ui.close();
                        }
                    }
                });
                ui.menu_button("Help", |ui| { ui.label("M0 research build. Bundled documents only."); });
            });
        });
        if self.shell.ribbon {
            egui::Panel::top("ribbon").resizable(false).frame(frame(p.header)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let label = if self.shell.tabs.is_empty() { "Document" } else { self.shell.kind(self.active) };
                    if ui.selectable_label(!self.shell.view_ribbon, label).clicked() { self.shell.view_ribbon = false; }
                    if ui.selectable_label(self.shell.view_ribbon, "View").clicked() { self.shell.view_ribbon = true; }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if self.shell.view_ribbon {
                        for (i, (glyph, label)) in [(Glyph::Single, "Single View"), (Glyph::Vertical, "Tile Vertical"), (Glyph::Horizontal, "Tile Horizontal")].into_iter().enumerate() {
                            ui.vertical(|ui| {
                                ui.set_min_width(84.0);
                                if icon_button(ui, glyph, label, self.mode == i, egui::vec2(28.0, 21.0), p.selected, p.tab_indicator).clicked() { self.mode = i; }
                                if ui.selectable_label(self.mode == i, label).clicked() { self.mode = i; }
                            });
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
                            2 => {
                                if ui.button("Fit").clicked() { self.distance = 8.0; self.yaw = 0.6; self.pitch = 0.45; self.target = [0.0; 3]; }
                                if ui.button("Show All").clicked() { self.visible = [true; 2]; }
                                ui.weak("Shift+left: orbit   |   Right drag: pan   |   Wheel: zoom");
                            }
                            _ => { ui.label("UTF-8 text • Read only"); }
                        }
                    }
                });
            });
        }
        egui::Panel::bottom("status").resizable(false).frame(frame(p.panel)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Ready").color(p.success));
                ui.separator(); ui.weak("Read-only preview");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.weak("M0 feasibility • not production"); });
            });
        });
        egui::Panel::left("activity").exact_size(42.0).resizable(false).frame(frame(p.activity)).show(ui, |ui| {
            if icon_button(ui, Glyph::Explorer, "Explorer", self.shell.nav && !self.shell.favorites, egui::vec2(37.0, 36.0), p.activity_selected, p.activity_indicator).clicked() {
                if self.shell.nav && !self.shell.favorites { self.shell.nav = false; } else { self.shell.nav = true; self.shell.favorites = false; }
            }
            if icon_button(ui, Glyph::Favorites, "Favorites", self.shell.nav && self.shell.favorites, egui::vec2(37.0, 36.0), p.activity_selected, p.activity_indicator).clicked() {
                if self.shell.nav && self.shell.favorites { self.shell.nav = false; } else { self.shell.nav = true; self.shell.favorites = true; }
            }
            if icon_button(ui, Glyph::Inspector, "Inspector", self.shell.inspector, egui::vec2(37.0, 36.0), p.activity_selected, p.activity_indicator).clicked() { self.shell.inspector = !self.shell.inspector; }
        });
        if self.shell.nav {
            egui::Panel::left("explorer").default_size(246.0).size_range(150.0..=380.0).frame(frame(p.panel)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(if self.shell.favorites {"FAVORITES"} else {"PROJECT EXPLORER"});
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if icon_button(ui, Glyph::Close, "Hide panel", false, egui::vec2(17.0, 19.0), p.selected, p.tab_indicator).clicked() { self.shell.nav = false; } });
                });
                ui.separator();
                if self.shell.favorites {
                    if self.shell.favorite_paths.is_empty() { ui.weak("Right-click a folder to add it here."); }
                    for folder in self.shell.favorite_paths.clone() {
                        let label = folder.file_name().map(|v| v.to_string_lossy().into_owned()).unwrap_or_else(|| folder.display().to_string());
                        let row = ui.push_id(&folder, |ui| ui.selectable_label(self.shell.folder == folder, label)).inner.on_hover_text(folder.display().to_string());
                        if row.clicked() { self.shell.browse(folder.clone()); self.shell.favorites = false; }
                        row.context_menu(|ui| {
                            if ui.button("Focus folder").clicked() { self.shell.browse(folder.clone()); self.shell.favorites = false; ui.close(); }
                            if ui.button("Remove from Favorites").clicked() { self.shell.favorite_paths.retain(|p| p != &folder); ui.close(); }
                        });
                    }
                    return;
                }
                ui.horizontal(|ui| {
                    let field = ui.add(egui::TextEdit::singleline(&mut self.shell.folder_text).hint_text("Folder path").desired_width((ui.available_width()-45.0).max(32.0)));
                    if (field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) || ui.small_button("Go").clicked() {
                        let folder = PathBuf::from(self.shell.folder_text.trim());
                        self.shell.browse(folder);
                    }
                });
                if let Some(err) = &self.shell.folder_error { ui.label(err); }
                if let Some(err) = &self.shell.preview_error { ui.label(err); }
                ui.add(egui::TextEdit::singleline(&mut self.shell.search).hint_text("Filter..."));
                let q = self.shell.search.to_lowercase();
                let current = self.shell.folder.clone();
                let label = current.file_name().map(|v| v.to_string_lossy().into_owned()).unwrap_or_else(|| current.display().to_string());
                let current_row = ui.selectable_label(false, RichText::new(label).strong()).on_hover_text(current.display().to_string());
                current_row.context_menu(|ui| {
                    if ui.button("Add to Favorites").clicked() { self.shell.favorite(current.clone()); ui.close(); }
                });
                if ui.small_button("Refresh").clicked() { self.shell.browse(current.clone()); }
                ui.weak("Preview: TXT/MD and bundled fixtures");
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.shell.tree(ui, &current, &mut self.active, &q, 0);
                });
            });
        }
        if self.shell.inspector {
            egui::Panel::right("inspector").default_size(260.0).size_range(150.0..=380.0).frame(frame(p.panel)).show(ui, |ui| {
                let object_tree = !self.shell.tabs.is_empty() && self.active == 2 && !self.shell.properties;
                ui.horizontal(|ui| {
                    ui.strong(if object_tree {"OBJECT TREE"} else {"PROPERTIES"});
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if icon_button(ui, Glyph::Close, "Hide panel", false, egui::vec2(17.0, 19.0), p.selected, p.tab_indicator).clicked() { self.shell.inspector = false; } });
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
                    ui.label(RichText::new(self.shell.title(self.active)).strong());
                    ui.weak("FILE INFORMATION");
                    ui.separator();
                    ui.label(format!("Type   {}", self.shell.kind(self.active)));
                    if let Some(doc) = self.shell.text_documents.get(&self.active) {
                        ui.label(doc.path.display().to_string());
                        ui.label(format!("Preview   {} bytes", doc.body.len()));
                    } else if let Some(label) = LABELS.get(self.active) {
                        if let Ok(m) = std::fs::metadata(self.shell.base.join("fixtures").join(label)) { ui.label(format!("Size   {} bytes", m.len())); }
                        ui.label("Source   Bundled fixture");
                    }
                    ui.label("Access   Read only");
                }
            });
        }
        self.workspace(ui, true);
    }

    fn workspace(&mut self, ui: &mut egui::Ui, chrome: bool) {
        let p = self.shell.theme.palette();
        egui::CentralPanel::default().frame(frame(p.workspace)).show(ui, |ui| {
            if chrome {
                frame(p.docbar).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let tabs = self.shell.tabs.clone();
                        for id in tabs {
                            let active = id == self.active;
                            let title = self.shell.title(id);
                            let tile = egui::Frame::new().fill(if active { p.workspace } else { p.docbar })
                                .stroke(egui::Stroke::new(1.0, p.border)).inner_margin(egui::Margin::symmetric(4, 2))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        if ui.selectable_label(active, title.as_str()).clicked() { self.active = id; self.shell.properties = false; }
                                        if icon_button(ui, Glyph::Close, &format!("Close {title}"), false, egui::vec2(17.0, 19.0), p.selected, p.tab_indicator).clicked() { self.shell.close(&mut self.active, id); }
                                    });
                                });
                            if active {
                                ui.painter().line_segment([tile.response.rect.left_top(), tile.response.rect.right_top()], egui::Stroke::new(2.0, p.tab_indicator));
                            }
                        }
                    });
                });
                ui.add_space(4.0);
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_text_open_preserves_active_document_and_valid_opens_follow_tab_intent() {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("cai-tabs-{}-{t}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        struct Cleanup(PathBuf);
        impl Drop for Cleanup { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
        let _cleanup = Cleanup(root.clone());
        let mut shell = Shell::new(&root, Mode::Dark, None);
        let mut active = 0;
        let a = root.join("a.txt");
        let b = root.join("b.md");
        std::fs::write(&a, "selected A").unwrap();
        std::fs::write(&b, "selected B").unwrap();
        shell.open_text(&mut active, &a, false);
        let a_id = active;
        assert_eq!(shell.tabs, vec![a_id]);
        assert_eq!(shell.text(a_id), Some("selected A"));
        shell.open_text(&mut active, &root.join("missing.txt"), false);
        assert_eq!(active, a_id);
        assert!(shell.preview_error.is_some());
        shell.open_text(&mut active, &b, true);
        let b_id = active;
        assert_eq!(shell.tabs, vec![a_id, b_id]);
        assert_eq!(shell.text(b_id), Some("selected B"));
        shell.open_text(&mut active, &a, false);
        assert_eq!(active, a_id);
        assert_eq!(shell.tabs, vec![a_id, b_id]);
        shell.close(&mut active, a_id);
        assert_eq!(active, b_id);
        assert_eq!(shell.text(a_id), None);
    }
}
