//! Reference-aligned M0 shell, not the production CAI framework.
use super::{Probe, folder_tree::{self, Entry, Kind}, theme::Mode};
use std::{collections::{BTreeSet, HashMap}, sync::mpsc};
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
    documents: HashMap<usize, Document>,
    next_document: usize,
    preview_error: Option<String>,
    pending_raster: Option<PendingRaster>,
    search: String,
    nav: bool,
    inspector: bool,
    favorites: bool,
    pub(super) favorite_paths: Vec<PathBuf>,
    folder_text: String,
    folder: PathBuf,
    folder_rows: HashMap<PathBuf, Result<Vec<Entry>, String>>,
    folder_error: Option<String>,
    name_form: Option<NameForm>,
    selected_files: BTreeSet<PathBuf>,
    range_anchor: Option<PathBuf>,
    range_end: Option<PathBuf>,
    range_request: Option<PathBuf>,
    copy_sources: Vec<PathBuf>,
    cut: bool,
    pending_copy: Option<PendingCopy>,
    copy_notice: Option<String>,
    view_ribbon: bool,
    ribbon: bool,
    full: bool,
    properties: bool,
    demo: bool,
    raster_zoom: HashMap<usize, f32>,
    raster_turns: HashMap<usize, u8>,
    pub(super) markup: super::markup::Markup,
    comparisons: HashMap<usize, Comparison>,
    pub(super) theme: Mode,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum PreviewKind { Pdf, Png, Xlsx, Ifc }
impl PreviewKind {
    fn select(path: &Path) -> Option<Self> {
        if super::pdf_worker::accepts(path) { Some(Self::Pdf) }
        else if super::image_preview::accepts(path) { Some(Self::Png) }
        else if super::xlsx_preview::accepts(path) { Some(Self::Xlsx) }
        else if path.extension().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("ifc")) {
            Some(Self::Ifc)
        } else { None }
    }
    fn render(self, path: &Path, page: u32) -> Result<Decoded, String> {
        match self {
            Self::Pdf => {
                let r = super::pdf_preview::render(path, page)?;
                Ok(Decoded::Raster(RenderedRaster { image: r.image, pages: Some(r.pages) }))
            }
            Self::Png => super::image_preview::raster(path).map(|image| Decoded::Raster(RenderedRaster { image, pages: None })),
            Self::Xlsx => super::xlsx_preview::load(path).map(Decoded::Sheet),
            Self::Ifc => super::ifc_scene::load(path).map(Decoded::Ifc).map_err(|err| err.to_string()),
        }
    }
    fn label(self) -> &'static str { match self { Self::Pdf => "PDF", Self::Png => "PNG", Self::Xlsx => "Excel", Self::Ifc => "IFC" } }
}
enum Decoded { Raster(RenderedRaster), Sheet(super::xlsx_preview::Sheet), Ifc(super::ifc_scene::IfcScene) }
struct RenderedRaster { image: image::RgbaImage, pages: Option<u32> }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PdfPage { index: u32, count: u32 }

fn pdf_page_number(value: &str, count: u32) -> Option<u32> {
    let value = value.trim();
    if !value.bytes().all(|c| c.is_ascii_digit()) { return None; }
    value.parse::<u32>().ok()?.checked_sub(1).filter(|&index| index < count)
}
#[derive(Clone, Copy)]
pub(super) struct Comparison {
    pub(super) other: usize,
    pub(super) opacity: u8,
    pub(super) swapped: bool,
    offsets: [egui::Vec2; 2],
}

impl Comparison {
    fn new(other: usize) -> Self { Self { other, opacity: 50, swapped: false, offsets: [egui::Vec2::ZERO; 2] } }
    pub(super) fn layer_order(self) -> [usize; 2] { if self.swapped { [1, 0] } else { [0, 1] } }
    pub(super) fn screen_offset(self, layer: usize, scale: f32) -> egui::Vec2 { self.offsets[layer] * scale }
    fn shift_top(&mut self, delta: egui::Vec2, scale: f32) {
        if scale.is_finite() && scale > 0.0 {
            let top = self.layer_order()[1];
            self.offsets[top] += delta / scale;
        }
    }
    fn rotate_alignment(&mut self) {
        self.offsets = self.offsets.map(|v| egui::vec2(-v.y, v.x));
    }
}

enum DocumentBody { Text(String), Raster(PreviewKind, egui::TextureHandle, Option<PdfPage>), Sheet(super::xlsx_preview::Sheet), Ifc(super::IfcView) }
#[derive(Clone, Copy)]
enum RasterDestination { Open { new_tab: bool }, Page { tab: usize, index: u32 } }
struct Document { path: PathBuf, body: DocumentBody }
struct PendingRaster {
    path: PathBuf,
    kind: PreviewKind,
    destination: RasterDestination,
    discarded: bool,
    result: mpsc::Receiver<Result<Decoded, String>>,
}

enum NameOperation { NewFolder, NewText, Rename(PathBuf) }
struct PendingCopy {
    destination: PathBuf,
    moving: Vec<PathBuf>,
    result: mpsc::Receiver<CopySummary>,
}
#[derive(Default)]
struct CopySummary { copied: usize, failed: Vec<PathBuf>, first_error: Option<String> }

fn copy_batch(sources: &[PathBuf], destination: &Path, cut: bool) -> CopySummary {
    let mut out = CopySummary::default();
    for source in sources {
        let result = if cut { folder_tree::move_file_into(source, destination) }
            else { folder_tree::copy_file_into(source, destination) };
        match result {
            Ok(_) => out.copied += 1,
            Err(err) => {
                out.failed.push(source.clone());
                if out.first_error.is_none() {
                    out.first_error = Some(format!("{}: {err}", source.display()));
                }
            }
        }
    }
    out
}

enum SelectionKey { All, Clear, Range(isize) }

fn visible_file_range(visible: &[PathBuf], anchor: Option<&Path>, hit: &Path) -> Option<(BTreeSet<PathBuf>, bool)> {
    let hit_index = visible.iter().position(|path| path.as_path() == hit)?;
    let anchor_index = anchor.and_then(|anchor| visible.iter().position(|p| p.as_path() == anchor));
    let from = anchor_index.unwrap_or(hit_index);
    let span = from.min(hit_index)..=from.max(hit_index);
    Some((visible[span].iter().cloned().collect(), anchor_index.is_some()))
}

fn copy_targets(selected: &BTreeSet<PathBuf>, hit: &Path) -> Vec<PathBuf> {
    if selected.contains(hit) { selected.iter().cloned().collect() } else { vec![hit.to_owned()] }
}
struct NameForm { parent: PathBuf, op: NameOperation, name: String, error: Option<String> }

fn same_file_path(a: &Path, b: &Path) -> bool {
    a == b || match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn rename_blocked(base: &Path, documents: &HashMap<usize, Document>, pending: Option<&PendingRaster>, path: &Path) -> bool {
    LABELS.iter().any(|label| same_file_path(&base.join("fixtures").join(label), path))
        || documents.values().any(|doc| same_file_path(&doc.path, path))
        || pending.is_some_and(|job| same_file_path(&job.path, path))
}

fn copy_path_action(ui: &mut egui::Ui, path: &Path) {
    if ui.button("Copy Path").clicked() {
        ui.ctx().copy_text(path.display().to_string());
        ui.close();
    }
}

impl Shell {
    pub(super) fn new(base: &Path, theme: Mode, saved_favorites: Option<String>, demo: bool) -> Self {
        let folder = if demo { base.join("fixtures") } else { base.to_path_buf() };
        let favorite_paths = saved_favorites.unwrap_or_default().lines().filter(|line| !line.is_empty()).map(PathBuf::from).collect();
        let mut out = Self { base: base.to_path_buf(), demo, tabs: if demo { vec![0] } else { Vec::new() }, documents: HashMap::new(), next_document: LABELS.len(), preview_error: None, pending_raster: None, search: String::new(), nav: true, inspector: true, favorites: false, view_ribbon: false, ribbon: true, full: false, properties: false, raster_zoom: HashMap::new(), raster_turns: HashMap::new(), markup: Default::default(), comparisons: HashMap::new(), theme, favorite_paths, folder_text: folder.to_string_lossy().into_owned(), folder: folder.clone(), folder_rows: HashMap::new(), folder_error: None, name_form: None, selected_files: BTreeSet::new(), range_anchor: None, range_end: None, range_request: None, copy_sources: Vec::new(), cut: false, pending_copy: None, copy_notice: None };
        out.browse(folder);
        out
    }
    fn browse(&mut self, folder: PathBuf) -> bool {
        match folder_tree::children(&folder) {
            Ok(entries) => {
                if self.folder != folder { self.name_form = None; self.clear_selection(); }
                self.folder_rows.clear();
                self.folder_rows.insert(folder.clone(), Ok(entries));
                self.folder_error = None;
                self.folder_text = folder.to_string_lossy().into_owned();
                self.folder = folder;
                true
            }
            Err(err) => {
                self.folder_error = Some(format!("Cannot open {}: {err}", folder.display()));
                false
            }
        }
    }
    fn new_actions(&mut self, ui: &mut egui::Ui, parent: &Path) {
        let op = if ui.button("Folder…").clicked() {
            Some(NameOperation::NewFolder)
        } else if ui.button("Text File…").clicked() {
            Some(NameOperation::NewText)
        } else {
            None
        };
        if let Some(op) = op {
            self.name_form = Some(NameForm { parent: parent.to_owned(), op, name: String::new(), error: None });
            ui.close();
        }
    }
    fn start_copy(&mut self, ctx: &egui::Context, destination: &Path) {
        if self.pending_copy.is_some() { return; }
        if self.copy_sources.is_empty() { return; }
        let sources = self.copy_sources.clone();
        let cut = self.cut;
        if cut && sources.iter().any(|source| rename_blocked(&self.base, &self.documents, self.pending_raster.as_ref(), source)) {
            self.copy_notice = Some("Close any open or loading source before moving. Bundled files cannot be moved.".to_owned());
            return;
        }
        let moving = if cut { sources.clone() } else { Vec::new() };
        let destination = destination.to_owned();
        let worker_dest = destination.clone();
        let (tx, result) = mpsc::channel();
        let repaint = ctx.clone();
        match std::thread::Builder::new().name("cai-file-copy".into()).spawn(move || {
            let _ = tx.send(copy_batch(&sources, &worker_dest, cut));
            repaint.request_repaint();
        }) {
            Ok(_) => {
                self.copy_notice = Some(format!("{} to {}…", if cut { "Moving" } else { "Copying" }, destination.display()));
                self.pending_copy = Some(PendingCopy { destination, moving, result });
            }
            Err(err) => self.copy_notice = Some(format!("Could not start transfer: {err}")),
        }
    }
    fn poll_copy(&mut self) {
        let Some(copy) = self.pending_copy.as_ref() else { return; };
        let result = match copy.result.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => CopySummary { copied: 0, failed: copy.moving.clone(), first_error: Some("Transfer worker disconnected; inspect source and destination before retrying".into()) },
        };
        let Some(copy) = self.pending_copy.take() else { return; };
        self.folder_rows.remove(&copy.destination);
        let was_move = !copy.moving.is_empty();
        let verb = if was_move { "Moved" } else { "Copied" };
        if was_move {
            self.copy_sources = result.failed.clone();
            for source in &copy.moving {
                if let Some(parent) = source.parent() { self.folder_rows.remove(parent); }
                if !result.failed.contains(source) { self.selected_files.remove(source); }
            }
        }
        self.copy_notice = Some(match result.first_error {
            None => format!("{verb} {} file(s) to {}", result.copied, copy.destination.display()),
            Some(err) => format!("{verb} {}; failed {}. First error: {err}", result.copied, result.failed.len()),
        });
    }
    fn folder_actions(&mut self, ui: &mut egui::Ui, folder: &Path) {
        if ui.add_enabled(cfg!(windows) && !self.copy_sources.is_empty() && self.pending_copy.is_none(), egui::Button::new(if self.cut { "Paste Cut Files (Move)" } else { "Paste Copied Files" })).clicked() {
            self.start_copy(ui.ctx(), folder);
            ui.close();
        }
        ui.menu_button("New", |ui| self.new_actions(ui, folder));
        copy_path_action(ui, folder);
        if ui.button("Add to Favorites").clicked() { self.favorite(folder.to_owned()); ui.close(); }
    }
    fn file_actions(&mut self, ui: &mut egui::Ui, path: &Path) {
        copy_path_action(ui, path);
        let targets = copy_targets(&self.selected_files, path);
        let label = if targets.len() > 1 { format!("Copy {} Selected Files", targets.len()) } else { "Copy File".to_owned() };
        if ui.add_enabled(cfg!(windows) && self.pending_copy.is_none(), egui::Button::new(label)).clicked() {
            self.copy_notice = Some(format!("Ready to paste {} file(s)", targets.len()));
            self.cut = false;
            self.copy_sources = targets.clone();
            ui.close();
        }
        let can_cut = cfg!(windows) && self.pending_copy.is_none()
            && !targets.iter().any(|source| rename_blocked(&self.base, &self.documents, self.pending_raster.as_ref(), source));
        let label = if targets.len() > 1 { format!("Cut {} Selected Files", targets.len()) } else { "Cut File".to_owned() };
        if ui.add_enabled(can_cut, egui::Button::new(label)).clicked() {
            self.copy_notice = Some(format!("Ready to move {} file(s) on the same volume", targets.len()));
            self.cut = true;
            self.copy_sources = targets;
            ui.close();
        }
        let open = rename_blocked(&self.base, &self.documents, self.pending_raster.as_ref(), path);
        let rename = ui.add_enabled(cfg!(windows) && !open && self.pending_copy.is_none(), egui::Button::new("Rename…"));
        if open { rename.clone().on_disabled_hover_text("Close this document before renaming. Bundled fixtures cannot be renamed."); }
        if rename.clicked() {
            if let (Some(parent), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str())) {
                self.name_form = Some(NameForm { parent: parent.to_owned(),
                    op: NameOperation::Rename(path.to_owned()), name: name.to_owned(), error: None });
            }
            ui.close();
        }
    }
    fn name_form(&mut self, ui: &mut egui::Ui) {
        let Some(form) = &mut self.name_form else { return; };
        let mut save = false;
        let mut cancel = false;
        ui.group(|ui| {
            match &form.op {
                NameOperation::NewFolder => { ui.strong("New Folder"); }
                NameOperation::NewText => { ui.strong("New Text File"); ui.weak(".txt is added if missing"); }
                NameOperation::Rename(source) => { ui.strong("Rename File"); ui.weak(source.display().to_string()); }
            }
            ui.weak(format!("In {}", form.parent.display()));
            let field = ui.add(egui::TextEdit::singleline(&mut form.name).hint_text("Name"));
            save = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                save |= ui.button(if matches!(&form.op, NameOperation::Rename(_)) {"Rename"} else {"Create"}).clicked();
                cancel = ui.button("Cancel").clicked();
            });
            if let Some(err) = &form.error { ui.label(err); }
        });
        if cancel { self.name_form = None; }
        else if save {
            if self.pending_copy.is_some() && matches!(&form.op, NameOperation::Rename(_)) {
                form.error = Some("Wait for the file transfer to finish.".into());
                return;
            }
            let result = match &form.op {
                NameOperation::NewFolder => folder_tree::create_folder(&form.parent, &form.name),
                NameOperation::NewText => folder_tree::create_text_file(&form.parent, &form.name),
                NameOperation::Rename(source) if rename_blocked(&self.base, &self.documents, self.pending_raster.as_ref(), source) =>
                    Err(std::io::Error::other("Close this document before renaming. Bundled fixtures cannot be renamed.")),
                NameOperation::Rename(source) => folder_tree::rename_file(source, &form.name),
            };
            match result {
                Ok(_) => {
                    self.folder_rows.remove(&form.parent);
                    self.name_form = None;
                }
                Err(err) => form.error = Some(format!("No change made: {err}")),
            }
        }
    }
    fn clear_selection(&mut self) {
        self.selected_files.clear();
        self.range_anchor = None;
        self.range_end = None;
        self.range_request = None;
    }

    fn apply_range_request(&mut self, visible: &[PathBuf]) {
        let Some(hit) = self.range_request.take() else { return; };
        let Some((selected, used_anchor)) = visible_file_range(visible, self.range_anchor.as_deref(), &hit) else { return; };
        self.selected_files = selected;
        if !used_anchor { self.range_anchor = Some(hit.clone()); }
        self.range_end = Some(hit);
    }

    fn selection_keys(&mut self, ui: &egui::Ui, visible: &[PathBuf], focused: Option<&Path>) {
        let Some(focused) = focused else { return; };
        let key = ui.input_mut(|i| {
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::A) { Some(SelectionKey::All) }
            else if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) { Some(SelectionKey::Clear) }
            else if i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowUp) { Some(SelectionKey::Range(-1)) }
            else if i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowDown) { Some(SelectionKey::Range(1)) }
            else { None }
        });
        if let Some(key) = key {
            self.apply_selection_key(visible, focused, key);
            ui.ctx().request_repaint();
        }
    }

    fn apply_selection_key(&mut self, visible: &[PathBuf], focused: &Path, key: SelectionKey) {
        if !visible.iter().any(|p| p.as_path() == focused) { return; }
        match key {
            SelectionKey::All => {
                self.selected_files = visible.iter().cloned().collect();
                self.range_anchor = Some(focused.to_owned());
                self.range_end = Some(focused.to_owned());
            }
            SelectionKey::Clear => self.clear_selection(),
            SelectionKey::Range(step) => {
                let row_index = |path: &Path| visible.iter().position(|p| p.as_path() == path);
                let at = self.range_end.as_deref().and_then(row_index).or_else(|| row_index(focused));
                if let Some(next) = at.and_then(|index| index.checked_add_signed(step)).and_then(|idx| visible.get(idx)) {
                    if self.range_anchor.as_deref().and_then(row_index).is_none() {
                        self.range_anchor = Some(focused.to_owned());
                    }
                    self.range_request = Some(next.clone());
                    self.apply_range_request(visible);
                }
            }
        }
    }

    fn file_row(&mut self, ui: &mut egui::Ui, path: &Path, name: String, active: bool) -> (egui::Response, bool, bool) {
        let modifiers = ui.input(|x| x.modifiers);
        let row = ui.selectable_label(active || self.selected_files.contains(path), name)
            .on_hover_text(path.display().to_string());
        if row.clicked() { row.request_focus(); }
        if modifiers.ctrl {
            if row.clicked() {
                self.selected_files.insert(path.to_owned());
                self.range_anchor = Some(path.to_owned());
                self.range_end = Some(path.to_owned());
            }
            if row.secondary_clicked() { self.selected_files.remove(path); }
        } else if modifiers.shift && row.clicked() {
            self.range_request = Some(path.to_owned());
        }
        let open = row.clicked() && !modifiers.ctrl && !modifiers.shift;
        if open {
            self.selected_files.clear();
            self.range_anchor = Some(path.to_owned());
            self.range_end = Some(path.to_owned());
        }
        (row, open, !modifiers.ctrl)
    }
    fn tree(&mut self, ui: &mut egui::Ui, folder: &Path, active: &mut usize, q: &str, depth: usize, visible: &mut Vec<PathBuf>, focused: &mut Option<PathBuf>) {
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
                    .show(ui, |ui| self.tree(ui, &path, active, q, depth + 1, visible, focused));
                header.header_response.on_hover_text(path.display().to_string()).context_menu(|ui| self.folder_actions(ui, &path));
                continue;
            }
            if !entry.name.to_lowercase().contains(q) { continue; }
            let preview = (self.demo && entry.kind == Kind::File).then(|| LABELS.iter().position(|name| path == self.base.join("fixtures").join(name))).flatten();
            if preview.is_none() && entry.kind == Kind::File { visible.push(path.clone()); }
            ui.push_id(&path, |ui| {
                if let Some(i) = preview {
                    let row = ui.selectable_label(!self.tabs.is_empty() && *active == i, entry.name);
                    if row.clicked() && !ui.input(|x| x.modifiers.ctrl || x.modifiers.shift) {
                        self.open(active, i, false);
                    }
                    row.context_menu(|ui| {
                        copy_path_action(ui, &path);
                        if ui.button("View in New Tab").clicked() { self.open(active, i, true); ui.close(); }
                    });
                } else if entry.kind == Kind::File && super::text_preview::accepts(&path) {
                    let selected = self.documents.get(active).is_some_and(|d| d.path == path);
                    let (row, open_now, menu) = self.file_row(ui, &path, entry.name, selected);
                    if row.has_focus() { *focused = Some(path.clone()); }
                    if open_now { self.open_text(active, &path, false); }
                    if menu { row.context_menu(|ui| {
                        self.file_actions(ui, &path);
                        if ui.button("View in New Tab").clicked() { self.open_text(active, &path, true); ui.close(); }
                    }); }
                } else if let Some(kind) = (entry.kind == Kind::File).then(|| PreviewKind::select(&path)).flatten() {
                    let selected = self.documents.get(active).is_some_and(|d| d.path == path);
                    let (row, open_now, menu) = self.file_row(ui, &path, entry.name, selected);
                    if row.has_focus() { *focused = Some(path.clone()); }
                    if open_now { self.open_raster(ui.ctx(), active, &path, kind, false); }
                    if menu { row.context_menu(|ui| {
                        self.file_actions(ui, &path);
                        if ui.button("View in New Tab").clicked() { self.open_raster(ui.ctx(), active, &path, kind, true); ui.close(); }
                    }); }
                } else if entry.kind == Kind::File {
                    let (row, _, menu) = self.file_row(ui, &path, entry.name, false);
                    if row.has_focus() { *focused = Some(path.clone()); }
                    if menu { row.context_menu(|ui| self.file_actions(ui, &path)); }
                } else {
                    ui.label(entry.name).on_hover_text("Listed only; preview is unavailable for this entry.")
                        .context_menu(|ui| copy_path_action(ui, &path));
                }
            });
        }
    }
    fn source_is_moving(&self, path: &Path) -> bool {
        self.pending_copy.as_ref().is_some_and(|job| job.moving.iter().any(|source| source == path))
    }
    fn open_text(&mut self, active: &mut usize, path: &Path, new_tab: bool) {
        if self.source_is_moving(path) { self.preview_error = Some("Wait for the file move to finish.".into()); return; }
        self.discard_raster();
        self.preview_error = None;
        if let Some(id) = self.documents.iter().find_map(|(id, d)| (d.path.as_path() == path).then_some(*id)) {
            self.open(active, id, new_tab);
            return;
        }
        let body = match super::text_preview::read(path) {
            Ok(body) => body,
            Err(err) => { self.preview_error = Some(format!("Cannot preview {}: {err}", path.display())); return; }
        };
        let id = self.next_document;
        self.next_document += 1;
        self.documents.insert(id, Document { path: path.to_owned(), body: DocumentBody::Text(body) });
        self.open(active, id, new_tab);
    }
    pub(super) fn title(&self, index: usize) -> String {
        if let Some(label) = LABELS.get(index) { return (*label).to_owned(); }
        self.documents.get(&index)
            .and_then(|d| d.path.file_name()).map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Document".to_owned())
    }
    pub(super) fn text(&self, index: usize) -> Option<&str> {
        match &self.documents.get(&index)?.body { DocumentBody::Text(body) => Some(body), _ => None }
    }
    pub(super) fn raster(&self, index: usize) -> Option<&egui::TextureHandle> {
        match &self.documents.get(&index)?.body { DocumentBody::Raster(_, texture, _) => Some(texture), _ => None }
    }
    pub(super) fn sheet(&self, index: usize) -> Option<&super::xlsx_preview::Sheet> {
        match &self.documents.get(&index)?.body { DocumentBody::Sheet(sheet) => Some(sheet), _ => None }
    }
    pub(super) fn ifc(&self, index: usize) -> Option<&super::IfcView> {
        match &self.documents.get(&index)?.body { DocumentBody::Ifc(view) => Some(view), _ => None }
    }
    pub(super) fn ifc_mut(&mut self, index: usize) -> Option<&mut super::IfcView> {
        match &mut self.documents.get_mut(&index)?.body { DocumentBody::Ifc(view) => Some(view), _ => None }
    }
    fn kind(&self, index: usize) -> &'static str {
        match self.documents.get(&index).map(|doc| &doc.body) {
            Some(DocumentBody::Raster(kind, _, _)) => kind.label(),
            Some(DocumentBody::Text(_)) => "Text",
            Some(DocumentBody::Sheet(_)) => "Excel",
            Some(DocumentBody::Ifc(_)) => "IFC",
            None => TYPES.get(index).copied().unwrap_or("Document"),
        }
    }
    pub(super) fn needs_ifc_gpu(&self) -> bool {
        self.pending_raster.as_ref().is_some_and(|job| !job.discarded && job.kind == PreviewKind::Ifc)
    }
    fn discard_raster(&mut self) {
        if let Some(job) = &mut self.pending_raster { job.discarded = true; }
    }
    pub(super) fn activate(&mut self, active: &mut usize, index: usize) {
        if *active != index { self.discard_raster(); }
        *active = index;
    }
    fn open_raster(&mut self, ctx: &egui::Context, active: &mut usize, path: &Path, kind: PreviewKind, new_tab: bool) {
        if self.source_is_moving(path) { self.preview_error = Some("Wait for the file move to finish.".into()); return; }
        self.preview_error = None;
        if let Some(id) = self.documents.iter().find_map(|(id, d)| (d.path.as_path() == path).then_some(*id)) {
            self.open(active, id, new_tab);
            return;
        }
        self.start_raster(ctx, path, kind, RasterDestination::Open { new_tab });
    }
    pub(super) fn markup_page(&self, tab: usize) -> super::markup::Page { (tab, self.pdf_page(tab).map_or(0, |page| page.index)) }
    fn pdf_page(&self, tab: usize) -> Option<PdfPage> {
        match &self.documents.get(&tab)?.body {
            DocumentBody::Raster(PreviewKind::Pdf, _, page) => *page,
            _ => None,
        }
    }
    fn next_pdf_request(&self, tab: usize, step: i32) -> Option<u32> {
        let page = self.pdf_page(tab)?;
        page.index.checked_add_signed(step).filter(|&n| n < page.count)
    }
    fn pdf_navigation(&mut self, ui: &mut egui::Ui, tab: usize) {
        let Some(page) = self.pdf_page(tab) else { return; };
        let mut go = None;
        for (label, step) in [("Previous", -1), ("Next", 1)] {
            let dest = self.next_pdf_request(tab, step);
            if ui.add_enabled(dest.is_some() && self.pending_raster.is_none(), egui::Button::new(label)).clicked() {
                go = dest;
            }
        }
        ui.label(format!("Page {} / {}", page.index + 1, page.count));
        let input_id = ui.id().with(("pdf-page-number", tab));
        let mut page_input = ui.data_mut(|data| data.get_temp::<String>(input_id)).unwrap_or_default();
        let field = ui.add_enabled(self.pending_raster.is_none(),
            egui::TextEdit::singleline(&mut page_input).desired_width(54.0).hint_text("Page"));
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let target = pdf_page_number(&page_input, page.count);
        if !page_input.trim().is_empty() && target.is_none() {
            ui.weak(format!("Enter 1–{}", page.count));
        }
        let jump = ui.add_enabled(self.pending_raster.is_none() && target.is_some(), egui::Button::new("Go")).clicked();
        if (jump || enter) && self.pending_raster.is_none() {
            if let Some(index) = target {
                if index != page.index { go = Some(index); }
                page_input.clear();
            }
        }
        ui.data_mut(|data| data.insert_temp(input_id, page_input));
        if let Some(index) = go {
            let path = self.documents[&tab].path.clone();
            self.start_raster(ui.ctx(), &path, PreviewKind::Pdf, RasterDestination::Page { tab, index });
        }
    }
    fn start_raster(&mut self, ctx: &egui::Context, path: &Path, kind: PreviewKind, destination: RasterDestination) {
        // A discarded result does not free the process slot before the worker exits.
        if self.pending_raster.is_some() {
            self.preview_error = Some("One preview is still loading; retry after it finishes.".to_owned());
            return;
        }
        self.preview_error = None;
        let index = match destination { RasterDestination::Open { .. } => 0, RasterDestination::Page { index, .. } => index };
        let (tx, result) = mpsc::channel();
        let selected = path.to_owned();
        let repaint = ctx.clone();
        match std::thread::Builder::new().name("cai-raster-preview".into()).spawn(move || {
            let _ = tx.send(kind.render(&selected, index));
            repaint.request_repaint();
        }) {
            Ok(_) => self.pending_raster = Some(PendingRaster { path: path.to_owned(), kind, destination, discarded: false, result }),
            Err(err) => self.preview_error = Some(format!("Cannot start preview: {err}")),
        }
    }
    fn poll_raster(&mut self, ctx: &egui::Context, active: &mut usize, gpu: Option<&super::td::Context>) {
        let Some(job) = self.pending_raster.as_ref() else { return; };
        let result = match job.result.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
                return;
            }
            Err(mpsc::TryRecvError::Disconnected) => Err("Preview worker disconnected".to_owned()),
        };
        let job = self.pending_raster.take().expect("polled existing raster job");
        if job.discarded { return; }
        self.preview_error = None;
        let rendered = match result {
            Ok(image) => image,
            Err(err) => { self.preview_error = Some(format!("Cannot preview {}: {err}", job.path.display())); return; }
        };
        // Validate the destination before allocating or mutating a view.
        let (id, index) = match job.destination {
            RasterDestination::Open { .. } => (self.next_document, 0),
            RasterDestination::Page { tab, index } if *active == tab &&
                self.documents.get(&tab).is_some_and(|doc| doc.path == job.path) => (tab, index),
            RasterDestination::Page { .. } => return,
        };
        let body = match rendered {
            Decoded::Sheet(sheet) if job.kind == PreviewKind::Xlsx &&
                matches!(job.destination, RasterDestination::Open { .. }) => DocumentBody::Sheet(sheet),
            Decoded::Ifc(scene) if job.kind == PreviewKind::Ifc &&
                matches!(job.destination, RasterDestination::Open { .. }) => {
                    let Some(gpu) = gpu else { self.preview_error = Some("No viewport available for IFC".into()); return; };
                    match super::IfcView::new(gpu, scene) {
                        Ok(view) => DocumentBody::Ifc(view),
                        Err(err) => { self.preview_error = Some(format!("Cannot create IFC viewport: {err}")); return; }
                    }
                }
            Decoded::Raster(rendered) => {
                let page = match rendered.pages {
                    Some(count) if job.kind == PreviewKind::Pdf && index < count => Some(PdfPage { index, count }),
                    None if job.kind == PreviewKind::Png => None,
                    _ => { self.preview_error = Some("Invalid raster page metadata".into()); return; }
                };
                let image = rendered.image;
                let size = [image.width() as usize, image.height() as usize];
                let texture = ctx.load_texture(format!("raster-preview-{id}-{index}"),
                    egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()), egui::TextureOptions::LINEAR);
                DocumentBody::Raster(job.kind, texture, page)
            }
            _ => { self.preview_error = Some("Unexpected preview format".into()); return; }
        };
        self.documents.insert(id, Document { path: job.path, body });
        if let RasterDestination::Open { new_tab } = job.destination {
            self.next_document += 1;
            self.open(active, id, new_tab);
        }
    }
    fn favorite(&mut self, folder: PathBuf) {
        if !self.favorite_paths.contains(&folder) { self.favorite_paths.push(folder); }
    }
    pub(super) fn raster_zoom(&self, index: usize) -> f32 {
        self.raster_zoom.get(&index).copied().unwrap_or(1.0)
    }
    fn change_zoom(&mut self, index: usize, factor: Option<f32>) {
        if let Some(factor) = factor {
            let zoom = (self.raster_zoom(index) * factor).clamp(0.25, 4.0);
            self.raster_zoom.insert(index, zoom);
        } else {
            self.raster_zoom.remove(&index);
        }
    }
    pub(super) fn raster_quarter_turns(&self, index: usize) -> u8 {
        self.raster_turns.get(&index).copied().unwrap_or(0)
    }

    pub(super) fn comparison(&self, primary: usize) -> Option<Comparison> { self.comparisons.get(&primary).copied() }
    pub(super) fn pan_comparison_top(&mut self, primary: usize, delta: egui::Vec2, scale: f32) {
        if let Some(compare) = self.comparisons.get_mut(&primary) { compare.shift_top(delta, scale); }
    }
    fn drop_comparisons(&mut self, tab: usize) {
        self.comparisons.retain(|&primary, compare| primary != tab && compare.other != tab);
    }
    fn compare_controls(&mut self, ui: &mut egui::Ui, primary: usize) {
        let current = self.comparison(primary).map(|compare| compare.other);
        let candidates: Vec<usize> = self.tabs.iter().copied()
            .filter(|&tab| tab != primary && (tab == 0 || self.raster(tab).is_some())).collect();
        let mut selected = current;
        egui::ComboBox::from_id_salt(("compare", primary)).selected_text(match current {
            Some(other) => format!("Compare: {}", self.title(other)),
            None => "Compare…".to_owned(),
        }).show_ui(ui, |ui| {
            ui.selectable_value(&mut selected, None, "Off");
            if candidates.is_empty() { ui.weak("Open another PDF or PNG in a new tab first."); }
            for tab in candidates {
                let row = ui.selectable_value(&mut selected, Some(tab), self.title(tab));
                if let Some(doc) = self.documents.get(&tab) { row.on_hover_text(doc.path.display().to_string()); }
            }
        });
        if selected != current {
            if let Some(other) = selected { self.comparisons.insert(primary, Comparison::new(other)); }
            else { self.comparisons.remove(&primary); }
        }
        if let Some(compare) = self.comparisons.get_mut(&primary) {
            ui.add(egui::Slider::new(&mut compare.opacity, 0..=100).suffix("%").text("Top opacity"));
            if ui.button("Swap layers").clicked() { compare.swapped = !compare.swapped; }
            if ui.button("Reset alignment").clicked() { compare.offsets = [egui::Vec2::ZERO; 2]; }
            ui.weak("Drag the top layer; bottom stays fixed.");
        }
    }

    fn zoom_controls(&mut self, ui: &mut egui::Ui, index: usize) {
        if ui.button("Rotate 90°").on_hover_text("Rotate view clockwise (original file unchanged)").clicked() {
            let next = (self.raster_quarter_turns(index) + 1) % 4;
            if next == 0 { self.raster_turns.remove(&index); }
            else { self.raster_turns.insert(index, next); }
            if let Some(compare) = self.comparisons.get_mut(&index) { compare.rotate_alignment(); }
        }
        if ui.button("Fit").clicked() { self.change_zoom(index, None); }
        if ui.button("Zoom +").clicked() { self.change_zoom(index, Some(1.2)); }
        if ui.button("Zoom −").clicked() { self.change_zoom(index, Some(1.0 / 1.2)); }
    }
    fn open(&mut self, active: &mut usize, index: usize, new_tab: bool) {
        self.discard_raster();
        if !self.tabs.contains(&index) {
            if new_tab || self.tabs.is_empty() {
                self.tabs.push(index);
            } else if let Some(pos) = self.tabs.iter().position(|x| *x == *active) {
                self.tabs[pos] = index;
                self.documents.remove(active);
                self.raster_zoom.remove(active);
                self.raster_turns.remove(active);
                self.markup.remove_tab(*active);
                self.drop_comparisons(*active);
            }
        }
        *active = index;
        self.properties = false;
    }
    fn close(&mut self, active: &mut usize, index: usize) {
        self.discard_raster();
        if let Some(pos) = self.tabs.iter().position(|x| *x == index) {
            self.tabs.remove(pos);
            self.documents.remove(&index);
            self.raster_zoom.remove(&index);
            self.raster_turns.remove(&index);
            self.markup.remove_tab(index);
            self.drop_comparisons(index);
            if *active == index {
                *active = self.tabs.get(pos.saturating_sub(1)).copied().unwrap_or(0);
            }
        }
    }
}
impl Probe {
    pub(super) fn shell_frame(&mut self, ui: &mut egui::Ui) {
        self.shell.poll_raster(ui.ctx(), &mut self.active, self.gpu.as_ref());
        self.shell.poll_copy();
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
                ui.menu_button("Help", |ui| { ui.label("CAI-Files preview build. Use Explorer to open a supported local file."); });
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
                                self.shell.zoom_controls(ui, self.active);
                                ui.label("Page 1 / 1");
                                self.shell.compare_controls(ui, self.active);
                                if self.shell.comparison(self.active).is_none() {
                                    let page = self.shell.markup_page(self.active);
                                    self.shell.markup.controls(ui, page);
                                }
                            }
                            1 => { ui.label("Equipment sheet • Read only"); }
                            2 => {
                                if ui.button("Fit").clicked() { self.fixture_camera.reset(); }
                                if ui.button("Show All").clicked() { self.visible = [true; 2]; }
                                ui.weak("Shift+left: orbit   |   Right drag: pan   |   Wheel: zoom");
                            }
                            _ if self.shell.ifc(self.active).is_some() => {
                                if let Some(view) = self.shell.ifc_mut(self.active) {
                                    if ui.button("Fit").clicked() { view.pose.reset(); }
                                    if ui.button("Show All").clicked() { view.visible.show_all(); }
                                }
                                ui.weak("Shift+left: orbit   |   Right drag: pan   |   Wheel: zoom");
                            }
                            _ if self.shell.raster(self.active).is_some() => {
                                self.shell.zoom_controls(ui, self.active);
                                if self.shell.kind(self.active) == "PDF" { self.shell.pdf_navigation(ui, self.active); }
                                else { ui.label("Image preview • Read only"); }
                                self.shell.compare_controls(ui, self.active);
                                if self.shell.comparison(self.active).is_none() {
                                    let page = self.shell.markup_page(self.active);
                                    self.shell.markup.controls(ui, page);
                                }
                            }
                            _ if self.shell.sheet(self.active).is_some() => { ui.label("First sheet • Read only"); }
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
                if self.shell.pending_raster.as_ref().is_some_and(|p| !p.discarded) { ui.weak("Loading preview…"); }
                if let Some(err) = &self.shell.preview_error { ui.label("Preview failed").on_hover_text(err); }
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
                    if let Some(err) = &self.shell.folder_error { ui.label(err); }
                    if self.shell.favorite_paths.is_empty() { ui.weak("Right-click a folder to add it here."); }
                    for folder in self.shell.favorite_paths.clone() {
                        let label = folder.file_name().map(|v| v.to_string_lossy().into_owned()).unwrap_or_else(|| folder.display().to_string());
                        let row = ui.push_id(&folder, |ui| ui.selectable_label(self.shell.folder == folder, label)).inner.on_hover_text(folder.display().to_string());
                        if row.clicked() && self.shell.browse(folder.clone()) { self.shell.favorites = false; }
                        row.context_menu(|ui| {
                            if ui.button("Focus folder").clicked() {
                                if self.shell.browse(folder.clone()) { self.shell.favorites = false; }
                                ui.close();
                            }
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
                if ui.add(egui::TextEdit::singleline(&mut self.shell.search).hint_text("Filter...")).changed() {
                    self.shell.clear_selection();
                }
                let q = self.shell.search.to_lowercase();
                let current = self.shell.folder.clone();
                let label = current.file_name().map(|v| v.to_string_lossy().into_owned()).unwrap_or_else(|| current.display().to_string());
                ui.horizontal(|ui| {
                    let current_row = ui.selectable_label(false, RichText::new(label).strong()).on_hover_text(current.display().to_string());
                    current_row.context_menu(|ui| self.shell.folder_actions(ui, &current));
                    ui.menu_button("+", |ui| self.shell.new_actions(ui, &current)).response.on_hover_text("New");
                });
                self.shell.name_form(ui);
                if let Some(notice) = &self.shell.copy_notice { ui.label(notice); }
                if !self.shell.selected_files.is_empty() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{} selected", self.shell.selected_files.len()));
                        if ui.small_button("Clear selection").clicked() { self.shell.clear_selection(); }
                    });
                }
                if ui.small_button("Refresh").clicked() { self.shell.browse(current.clone()); }
                if let Some(job) = self.shell.pending_raster.as_ref() {
                    if job.discarded {
                        ui.weak("Finishing discarded preview request…");
                    } else if ui.small_button("Discard pending preview").clicked() {
                        self.shell.discard_raster();
                    }
                }
                ui.weak("Preview: PDF, PNG, XLSX, IFC, TXT/MD and bundled fixtures");
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let mut visible = Vec::new();
                    let mut focused = None;
                    self.shell.tree(ui, &current, &mut self.active, &q, 0, &mut visible, &mut focused);
                    self.shell.apply_range_request(&visible);
                    // Ignore shortcuts while editing a file name or showing its dialog.
                    if self.shell.name_form.is_none() {
                        self.shell.selection_keys(ui, &visible, focused.as_deref());
                    }
                });
            });
        }
        if self.shell.inspector {
            egui::Panel::right("inspector").default_size(260.0).size_range(150.0..=380.0).frame(frame(p.panel)).show(ui, |ui| {
                let is_model = !self.shell.tabs.is_empty() && (self.active == 2 || self.shell.ifc(self.active).is_some());
                let object_tree = is_model && !self.shell.properties;
                ui.horizontal(|ui| {
                    ui.strong(if object_tree {"OBJECT TREE"} else {"PROPERTIES"});
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if icon_button(ui, Glyph::Close, "Hide panel", false, egui::vec2(17.0, 19.0), p.selected, p.tab_indicator).clicked() { self.shell.inspector = false; } });
                });
                ui.separator();
                if self.shell.tabs.is_empty() { ui.weak("No document selected"); return; }
                if is_model {
                    ui.horizontal(|ui| {
                        if ui.selectable_label(!self.shell.properties, "Object Tree").clicked() { self.shell.properties = false; }
                        if ui.selectable_label(self.shell.properties, "Properties").clicked() { self.shell.properties = true; }
                    });
                }
                if object_tree {
                    if let Some(view) = self.shell.ifc_mut(self.active) {
                        if ui.button("Show All").clicked() { view.visible.show_all(); }
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            for (id, parts) in &view.parts {
                                let mut shown = view.visible.shown(parts);
                                let label = format!("#{id}");
                                let row = ui.checkbox(&mut shown, label);
                                if row.changed() { view.visible.set(parts, shown); }
                                if let Some(global) = view.globals.get(id) { row.on_hover_text(global); }
                            }
                        });
                    } else {
                        if ui.button("Show All").clicked() { self.visible = [true; 2]; }
                        egui::CollapsingHeader::new("GLB nodes (fixture)").default_open(true).show(ui, |ui| {
                            for (i, name) in ["AHU", "FCU"].iter().enumerate() { ui.checkbox(&mut self.visible[i], *name); }
                        });
                    }
                } else {
                    ui.label(RichText::new(self.shell.title(self.active)).strong());
                    ui.weak("FILE INFORMATION");
                    ui.separator();
                    ui.label(format!("Type   {}", self.shell.kind(self.active)));
                    if let Some(doc) = self.shell.documents.get(&self.active) {
                        ui.label(doc.path.display().to_string());
                        match &doc.body {
                            DocumentBody::Text(body) => { ui.label(format!("Preview   {} bytes", body.len())); }
                            DocumentBody::Sheet(sheet) => { ui.label(format!("Sheet   {}", sheet.name)); }
                            DocumentBody::Ifc(view) => {
                                ui.label(format!("Entities   {}", view.parts.len()));
                                ui.label(format!("Triangles   {}", view.triangles));
                            }
                            DocumentBody::Raster(_, texture, page) => {
                                let [w,h] = texture.size();
                                ui.label(format!("{w} × {h} px"));
                                if let Some(page) = page { ui.label(format!("Page   {} / {}", page.index + 1, page.count)); }
                            }
                        }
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
                                        if ui.selectable_label(active, title.as_str()).clicked() { self.shell.activate(&mut self.active, id); self.shell.properties = false; }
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
    fn explorer_keys_use_visible_scope_and_extend_or_shrink_from_a_stable_anchor() {
        let mut shell = Shell::new(&std::env::temp_dir(), Mode::Dark, None, false);
        let visible = ["a.txt", "a/2.txt", "last.txt"].map(PathBuf::from);
        let not_visible = Path::new("filtered.txt");
        shell.apply_selection_key(&visible, not_visible, SelectionKey::All);
        assert!(shell.selected_files.is_empty());
        shell.apply_selection_key(&visible, &visible[0], SelectionKey::Range(1));
        assert_eq!(shell.selected_files.len(), 2);
        shell.apply_selection_key(&visible, &visible[0], SelectionKey::Range(1));
        assert_eq!(shell.selected_files.len(), 3);
        shell.apply_selection_key(&visible, &visible[0], SelectionKey::Range(-1));
        assert_eq!(shell.selected_files.len(), 2);
        assert_eq!(shell.range_anchor.as_deref(), Some(visible[0].as_path()));
        shell.apply_selection_key(&visible, &visible[0], SelectionKey::All);
        assert_eq!(shell.selected_files.len(), visible.len());
        shell.apply_selection_key(&visible, &visible[0], SelectionKey::Clear);
        assert!(shell.selected_files.is_empty());
        assert!(shell.range_anchor.is_none());
    }

    #[test]
    fn shift_range_uses_tree_order_without_hidden_rows_and_recovers_missing_anchor() {
        let ordered = ["10.txt", "nested/99.txt", "1.txt", "last.txt"].map(PathBuf::from);
        let expected = BTreeSet::from([ordered[0].clone(), ordered[1].clone(), ordered[2].clone()]);
        assert_eq!(visible_file_range(&ordered, Some(&ordered[0]), &ordered[2]), Some((expected.clone(), true)));
        assert_eq!(visible_file_range(&ordered, Some(&ordered[2]), &ordered[0]), Some((expected, true)));
        assert_eq!(visible_file_range(&ordered, Some(Path::new("hidden.txt")), &ordered[3]),
            Some((BTreeSet::from([ordered[3].clone()]), false)));
        assert!(visible_file_range(&ordered, Some(&ordered[0]), Path::new("hidden.txt")).is_none());
    }

    #[test]
    fn copy_target_is_group_only_when_clicked_item_is_selected() {
        let a = PathBuf::from("a.txt");
        let b = PathBuf::from("b.txt");
        let c = PathBuf::from("c.txt");
        let group = BTreeSet::from([b.clone(), a.clone()]);
        assert_eq!(copy_targets(&group, &b), vec![a, b]);
        assert_eq!(copy_targets(&group, &c), vec![c]);
    }

    #[cfg(windows)]
    #[test]
    fn batch_copy_reports_a_collision_and_continues_without_overwrite() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("cai-copy-batch-{}-{stamp}", std::process::id()));
        let dest = root.join("out");
        std::fs::create_dir_all(&dest).unwrap();
        let a = root.join("a.txt");
        let b = root.join("b.txt");
        std::fs::write(&a, "copy").unwrap();
        std::fs::write(&b, "next file").unwrap();
        std::fs::write(dest.join("a.txt"), "preserve").unwrap();
        let result = copy_batch(&[a.clone(), b], &dest, false);
        let got = (std::fs::read_to_string(dest.join("a.txt")).unwrap(), std::fs::read_to_string(dest.join("b.txt")).unwrap(), std::fs::read_to_string(&a).unwrap());
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!((result.copied, result.failed.len()), (1, 1));
        assert!(result.first_error.unwrap().contains("a.txt"));
        assert_eq!(got, ("preserve".into(), "next file".into(), "copy".into()));
    }

    #[test]
    fn normal_shell_starts_on_empty_folder_without_demo_tabs_or_fixtures() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let base = std::env::temp_dir().join(format!("cai-startup-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&base).unwrap();
        let shell = Shell::new(&base, Mode::Dark, None, false);
        let absent = !base.join("fixtures").exists();
        std::fs::remove_dir(&base).unwrap();
        assert!(absent);
        assert!(!shell.demo);
        assert_eq!(shell.folder, base);
        assert!(shell.tabs.is_empty());
        assert!(matches!(shell.folder_rows.get(&base), Some(Ok(rows)) if rows.is_empty()));
        assert!(shell.folder_error.is_none());
    }

    #[test]
    fn compare_swap_preserves_opacity_and_pan_and_closing_either_tab_unlinks_it() {
        let mut shell = Shell::new(&std::env::temp_dir(), Mode::Dark, None, true);
        shell.tabs = vec![0, 8, 10];
        let mut active = 0;
        shell.comparisons.insert(0, Comparison::new(8));
        shell.comparisons.insert(10, Comparison::new(0));
        shell.pan_comparison_top(0, egui::vec2(12.0, -4.0), 2.0);
        let state = shell.comparisons.get_mut(&0).unwrap();
        state.opacity = 32;
        assert_eq!(state.layer_order(), [0, 1]);
        state.swapped = true;
        assert_eq!(state.layer_order(), [1, 0]);
        assert_eq!(state.screen_offset(0, 2.0), egui::Vec2::ZERO);
        assert_eq!(state.screen_offset(1, 2.0), egui::vec2(12.0, -4.0));
        assert_eq!(state.screen_offset(1, 4.0), egui::vec2(24.0, -8.0));
        assert_eq!(state.opacity, 32);
        state.shift_top(egui::vec2(8.0, 4.0), 4.0);
        assert_eq!(state.screen_offset(0, 4.0), egui::vec2(8.0, 4.0));
        assert_eq!(state.screen_offset(1, 4.0), egui::vec2(24.0, -8.0));
        shell.close(&mut active, 8);
        assert!(shell.comparison(0).is_none());
        assert!(shell.comparison(10).is_some());
        shell.close(&mut active, 10);
        assert!(shell.comparison(10).is_none());
    }

    #[test]
    fn pdf_page_number_accepts_one_based_bounds_without_clamping() {
        assert_eq!(pdf_page_number("1", 38), Some(0));
        assert_eq!(pdf_page_number(" 38 ", 38), Some(37));
        for invalid in ["", "0", "39", "-1", "+1", "1.5", "4294967296"] {
            assert_eq!(pdf_page_number(invalid, 38), None, "{invalid:?}");
        }
        assert_eq!(pdf_page_number("1", 0), None);
    }
    #[test]
    fn failed_text_open_preserves_active_document_and_valid_opens_follow_tab_intent() {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("cai-tabs-{}-{t}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        struct Cleanup(PathBuf);
        impl Drop for Cleanup { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }
        let _cleanup = Cleanup(root.clone());
        let mut shell = Shell::new(&root, Mode::Dark, None, true);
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
    #[test]
    fn superseded_pdf_cannot_replace_current_tab_and_error_is_non_destructive() {
        let ctx = egui::Context::default();
        let mut shell = Shell::new(&std::env::temp_dir(), Mode::Dark, None, true);
        let mut active = 0;
        let path = PathBuf::from("chosen.pdf");
        let (tx, result) = mpsc::channel();
        shell.pending_raster = Some(PendingRaster { path: path.clone(), kind: PreviewKind::Pdf, destination: RasterDestination::Open { new_tab: false }, discarded: false, result });
        shell.open(&mut active, 1, true);
        tx.send(Ok(Decoded::Raster(RenderedRaster { image: image::RgbaImage::new(1, 1), pages: Some(3) }))).unwrap();
        shell.poll_raster(&ctx, &mut active, None);
        assert_eq!(active, 1);
        assert_eq!(shell.tabs, vec![0, 1]);
        assert!(shell.documents.is_empty());
        let (tx, result) = mpsc::channel();
        shell.pending_raster = Some(PendingRaster { path, kind: PreviewKind::Pdf, destination: RasterDestination::Open { new_tab: false }, discarded: false, result });
        tx.send(Err("render failed".to_owned())).unwrap();
        shell.poll_raster(&ctx, &mut active, None);
        assert_eq!(active, 1);
        assert_eq!(shell.tabs, vec![0, 1]);
        assert!(shell.preview_error.as_deref().unwrap().contains("render failed"));
    }

    #[test]
    fn zoom_is_local_to_each_tab_and_is_discarded_on_close() {
        let mut shell = Shell::new(&std::env::temp_dir(), Mode::Dark, None, true);
        let mut active = 0;
        shell.change_zoom(0, Some(2.0));
        assert_eq!(shell.raster_zoom(0), 2.0);
        shell.open(&mut active, 1, true);
        shell.change_zoom(1, Some(99.0));
        assert_eq!(shell.raster_zoom(1), 4.0);
        assert_eq!(shell.raster_zoom(0), 2.0);
        shell.change_zoom(0, None);
        assert_eq!(shell.raster_zoom(0), 1.0);
        shell.close(&mut active, 1);
        assert_eq!(shell.raster_zoom(1), 1.0);
        assert_eq!(active, 0);
    }

    #[test]
    fn inaccessible_favorite_does_not_replace_folder() {
        let root = std::env::temp_dir();
        let mut shell = Shell::new(&root, Mode::Dark, None, true);
        assert!(shell.browse(root.clone()));
        shell.favorites = true;
        let inaccessible = PathBuf::from("relative-favorite");
        shell.favorite(inaccessible.clone());
        assert!(!shell.browse(inaccessible.clone()));
        assert_eq!(shell.folder, root);
        assert_eq!(shell.favorite_paths, vec![inaccessible]);
        assert!(shell.folder_error.is_some());
    }

    #[test]
    fn pdf_navigation_keeps_tab_and_preserves_last_page_on_failure() {
        let ctx = egui::Context::default();
        let mut shell = Shell::new(&std::env::temp_dir(), Mode::Dark, None, true);
        let mut active = 0;
        let path = PathBuf::from("drawing.pdf");
        let inject = |shell: &mut Shell, destination, result_value| {
            let (tx, result) = mpsc::channel();
            shell.pending_raster = Some(PendingRaster {
                path: path.clone(), kind: PreviewKind::Pdf, destination, discarded: false, result,
            });
            assert!(tx.send(result_value).is_ok());
        };
        let ok = || Ok(Decoded::Raster(RenderedRaster { image: image::RgbaImage::new(1, 1), pages: Some(2) }));
        inject(&mut shell, RasterDestination::Open { new_tab: true }, ok());
        shell.poll_raster(&ctx, &mut active, None);
        let tab = active;
        assert_eq!(shell.pdf_page(tab), Some(PdfPage { index: 0, count: 2 }));
        assert_eq!(shell.next_pdf_request(tab, -1), None);
        assert_eq!(shell.next_pdf_request(tab, 1), Some(1));
        shell.change_zoom(tab, Some(2.0));
        inject(&mut shell, RasterDestination::Page { tab, index: 1 }, ok());
        shell.poll_raster(&ctx, &mut active, None);
        assert_eq!(shell.pdf_page(tab), Some(PdfPage { index: 1, count: 2 }));
        assert_eq!(shell.next_pdf_request(tab, 1), None);
        assert_eq!(shell.raster_zoom(tab), 2.0);
        inject(&mut shell, RasterDestination::Page { tab, index: 0 }, Err("read error".into()));
        shell.poll_raster(&ctx, &mut active, None);
        assert_eq!(shell.pdf_page(tab).unwrap().index, 1);
        assert_eq!(shell.tabs, vec![0, tab]);
        assert_eq!(active, tab);
    }

}
