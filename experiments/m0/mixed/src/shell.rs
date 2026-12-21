//! Reference-aligned M0 shell, not the production CAI framework.
use super::{
    Probe,
    folder_tree::{self, Entry, Kind},
    theme::Mode,
};
use eframe::egui::{self, Color32, RichText};
use std::path::{Path, PathBuf};
use std::{
    collections::{BTreeSet, HashMap},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

const LABELS: [&str; 3] = ["sample.pdf", "sample.xlsx", "sample.glb"];
const TYPES: [&str; 3] = ["PDF", "Excel", "3D"];
fn frame(fill: Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .inner_margin(egui::Margin::symmetric(7, 4))
}

fn panel_header(ui: &mut egui::Ui, title: &str, p: super::theme::Palette) -> bool {
    let mut close_clicked = false;
    let resp = egui::Frame::new()
        .fill(p.header)
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_min_height(20.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(title).size(11.0).strong().color(p.primary));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(
                        ui,
                        Glyph::Close,
                        "Hide panel",
                        false,
                        egui::vec2(17.0, 19.0),
                        p.selected,
                        p.tab_indicator,
                    )
                    .clicked()
                    {
                        close_clicked = true;
                    }
                });
            });
        });
    let rect = resp.response.rect;
    ui.painter().line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        egui::Stroke::new(1.0, p.border),
    );
    close_clicked
}

fn ribbon_group(
    ui: &mut egui::Ui,
    _title: &str,
    _p: super::theme::Palette,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        add_contents(ui);
    });
    ui.separator();
}

#[derive(Clone, Copy)]
enum Glyph {
    Explorer,
    Favorites,
    Inspector,
    Single,
    Vertical,
    Horizontal,
    Home,
    Close,
    Drive,
    Refresh,
    CollapseAll,
    ExpandAll,
    Pin,
    Hidden,
    Fit,
    Hide,
    Isolate,
    ShowAll,
    ZoomIn,
    ZoomOut,
    RotateLeft,
    RotateRight,
    FitWidth,
    Copy,
}

fn icon_button(
    ui: &mut egui::Ui,
    glyph: Glyph,
    label: &str,
    on: bool,
    size: egui::Vec2,
    fill: Color32,
    indicator: Color32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let paint = ui.painter();
        let visuals = ui.style().interact(&response);
        let bg = if response.hovered() || response.is_pointer_button_down_on() {
            visuals.weak_bg_fill
        } else if on {
            fill
        } else {
            Color32::TRANSPARENT
        };
        paint.rect_filled(rect, 2.0, bg);
        if on {
            paint.line_segment(
                [rect.left_top(), rect.left_bottom()],
                egui::Stroke::new(2.0, indicator),
            );
        }
        if response.has_focus() {
            paint.rect_stroke(
                rect.shrink(1.0),
                2.0,
                egui::Stroke::new(1.0, indicator),
                egui::StrokeKind::Inside,
            );
        }
        let c = rect.center();
        let s = egui::Stroke::new(1.25, visuals.fg_stroke.color);
        let at = |x, y| c + egui::vec2(x, y);
        let line = |a, b| paint.line_segment([a, b], s);
        match glyph {
            Glyph::Close => {
                line(at(-3.5, -3.5), at(3.5, 3.5));
                line(at(3.5, -3.5), at(-3.5, 3.5));
            }
            Glyph::Favorites => {
                let pts = (0..10)
                    .map(|i| {
                        let angle =
                            -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                        let r = if i % 2 == 0 { 7.5 } else { 3.4 };
                        at(r * angle.cos(), r * angle.sin())
                    })
                    .collect();
                paint.add(egui::Shape::closed_line(pts, s));
            }
            Glyph::Explorer => {
                paint.add(egui::Shape::closed_line(
                    vec![
                        at(-7.5, -5.5),
                        at(-2.0, -5.5),
                        at(0.0, -3.0),
                        at(7.5, -3.0),
                        at(7.5, 5.5),
                        at(-7.5, 5.5),
                    ],
                    s,
                ));
            }
            Glyph::Drive => {
                paint.rect_stroke(
                    egui::Rect::from_center_size(c, egui::vec2(14.0, 9.5)),
                    2.0,
                    s,
                    egui::StrokeKind::Inside,
                );
                line(at(-4.5, 2.0), at(4.5, 2.0));
                paint.circle_filled(at(3.5, -1.2), 1.1, visuals.fg_stroke.color);
            }
            Glyph::Refresh => {
                let pts: Vec<egui::Pos2> = (0..=16)
                    .map(|i| {
                        let a = -0.35 + (i as f32 / 16.0) * std::f32::consts::PI * 1.65;
                        at(5.0 * a.cos(), 5.0 * a.sin())
                    })
                    .collect();
                paint.add(egui::Shape::line(pts, s));
                line(at(4.5, -1.8), at(1.5, -2.8));
                line(at(4.5, -1.8), at(5.5, -4.8));
            }
            Glyph::CollapseAll => {
                line(at(-4.5, -1.5), at(0.0, -5.0));
                line(at(0.0, -5.0), at(4.5, -1.5));
                line(at(-4.5, 2.5), at(0.0, -1.0));
                line(at(0.0, -1.0), at(4.5, 2.5));
                line(at(-5.0, 5.0), at(5.0, 5.0));
            }
            Glyph::ExpandAll => {
                line(at(-5.0, -5.0), at(5.0, -5.0));
                line(at(-4.5, -2.5), at(0.0, 1.0));
                line(at(0.0, 1.0), at(4.5, -2.5));
                line(at(-4.5, 1.5), at(0.0, 5.0));
                line(at(0.0, 5.0), at(4.5, 1.5));
            }
            Glyph::Pin => {
                line(at(-1.5, -5.5), at(5.5, 1.5));
                line(at(-3.5, -1.5), at(1.5, 3.5));
                line(at(-1.5, -5.5), at(-3.5, -1.5));
                line(at(5.5, 1.5), at(1.5, 3.5));
                line(at(-1.0, 1.0), at(-5.5, 5.5));
            }
            Glyph::Hidden => {
                let top: Vec<egui::Pos2> = (0..=8)
                    .map(|i| {
                        let t = (i as f32 / 8.0) * 2.0 - 1.0;
                        at(t * 6.5, -3.5 * (1.0 - t * t))
                    })
                    .collect();
                let bot: Vec<egui::Pos2> = (0..=8)
                    .map(|i| {
                        let t = (i as f32 / 8.0) * 2.0 - 1.0;
                        at(t * 6.5, 3.5 * (1.0 - t * t))
                    })
                    .collect();
                paint.add(egui::Shape::line(top, s));
                paint.add(egui::Shape::line(bot, s));
                paint.circle_stroke(c, 1.8, s);
            }
            Glyph::Fit => {
                line(at(-6.0, -6.0), at(-2.0, -6.0));
                line(at(-6.0, -6.0), at(-6.0, -2.0));
                line(at(6.0, -6.0), at(2.0, -6.0));
                line(at(6.0, -6.0), at(6.0, -2.0));
                line(at(-6.0, 6.0), at(-2.0, 6.0));
                line(at(-6.0, 6.0), at(-6.0, 2.0));
                line(at(6.0, 6.0), at(2.0, 6.0));
                line(at(6.0, 6.0), at(6.0, 2.0));
            }
            Glyph::Hide => {
                line(at(-6.0, -6.0), at(6.0, 6.0));
                paint.circle_stroke(c, 3.5, s);
            }
            Glyph::Isolate => {
                paint.rect_stroke(
                    egui::Rect::from_center_size(c, egui::vec2(7.0, 7.0)),
                    0.5,
                    s,
                    egui::StrokeKind::Inside,
                );
                paint.rect_stroke(
                    egui::Rect::from_center_size(c, egui::vec2(13.0, 13.0)),
                    1.0,
                    egui::Stroke::new(1.0, visuals.fg_stroke.color.linear_multiply(0.5)),
                    egui::StrokeKind::Inside,
                );
            }
            Glyph::ShowAll => {
                paint.rect_stroke(
                    egui::Rect::from_center_size(c, egui::vec2(12.0, 12.0)),
                    1.0,
                    s,
                    egui::StrokeKind::Inside,
                );
                line(at(-3.0, 0.0), at(-0.5, 3.0));
                line(at(-0.5, 3.0), at(4.0, -3.0));
            }
            Glyph::ZoomIn => {
                paint.circle_stroke(at(-1.5, -1.5), 4.5, s);
                line(at(2.0, 2.0), at(6.0, 6.0));
                line(at(-3.5, -1.5), at(0.5, -1.5));
                line(at(-1.5, -3.5), at(-1.5, 0.5));
            }
            Glyph::ZoomOut => {
                paint.circle_stroke(at(-1.5, -1.5), 4.5, s);
                line(at(2.0, 2.0), at(6.0, 6.0));
                line(at(-3.5, -1.5), at(0.5, -1.5));
            }
            Glyph::RotateLeft => {
                let r = 5.2_f32;
                let pts: Vec<egui::Pos2> = (0..=12)
                    .map(|i| {
                        let a = -std::f32::consts::FRAC_PI_2 - (i as f32 / 12.0) * 4.7;
                        egui::pos2(c.x + r * a.cos(), c.y + r * a.sin())
                    })
                    .collect();
                paint.add(egui::Shape::line(pts, s));
                line(at(-5.2, 0.0), at(-2.5, -2.5));
                line(at(-5.2, 0.0), at(-7.5, -2.5));
            }
            Glyph::RotateRight => {
                let r = 5.2_f32;
                let pts: Vec<egui::Pos2> = (0..=12)
                    .map(|i| {
                        let a = -std::f32::consts::FRAC_PI_2 + (i as f32 / 12.0) * 4.7;
                        egui::pos2(c.x + r * a.cos(), c.y + r * a.sin())
                    })
                    .collect();
                paint.add(egui::Shape::line(pts, s));
                line(at(5.2, 0.0), at(2.5, -2.5));
                line(at(5.2, 0.0), at(7.5, -2.5));
            }
            Glyph::FitWidth => {
                line(at(-6.0, 0.0), at(6.0, 0.0));
                line(at(-6.0, 0.0), at(-3.0, -3.0));
                line(at(-6.0, 0.0), at(-3.0, 3.0));
                line(at(6.0, 0.0), at(3.0, -3.0));
                line(at(6.0, 0.0), at(3.0, 3.0));
            }
            Glyph::Copy => {
                paint.rect_stroke(
                    egui::Rect::from_center_size(at(1.5, 1.5), egui::vec2(8.0, 10.0)),
                    1.0,
                    s,
                    egui::StrokeKind::Inside,
                );
                line(at(-5.0, -6.0), at(2.0, -6.0));
                line(at(-5.0, -6.0), at(-5.0, 3.0));
                line(at(-5.0, 3.0), at(-3.0, 3.0));
            }
            _ => {
                paint.rect_stroke(
                    egui::Rect::from_center_size(c, egui::vec2(15.0, 12.0)),
                    1.0,
                    s,
                    egui::StrokeKind::Inside,
                );
                match glyph {
                    Glyph::Inspector => {
                        line(at(2.0, -5.5), at(2.0, 5.5));
                    }
                    Glyph::Vertical => {
                        line(at(0.0, -5.5), at(0.0, 5.5));
                    }
                    Glyph::Horizontal => {
                        line(at(-7.0, 0.0), at(7.0, 0.0));
                    }
                    Glyph::Home => {
                        line(at(-7.0, -1.0), at(0.0, -7.0));
                        line(at(0.0, -7.0), at(7.0, -1.0));
                        line(at(-5.0, -2.0), at(-5.0, 6.0));
                        line(at(5.0, -2.0), at(5.0, 6.0));
                        line(at(-5.0, 6.0), at(-1.0, 6.0));
                        line(at(1.0, 6.0), at(5.0, 6.0));
                        line(at(-1.0, 6.0), at(-1.0, 1.0));
                        line(at(-1.0, 1.0), at(1.0, 1.0));
                        line(at(1.0, 1.0), at(1.0, 6.0));
                    }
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
    search_results: Option<Arc<folder_tree::SearchMatches>>,
    search_error: Option<String>,
    search_generation: u64,
    search_cancel: Option<Arc<AtomicBool>>,
    pending_search: Option<mpsc::Receiver<SearchCompletion>>,
    nav: bool,
    inspector: bool,
    favorites: bool,
    pub(super) favorite_paths: Vec<PathBuf>,
    pub(super) pinned_roots: Vec<PathBuf>,
    pin: Option<PinState>,
    selected_folder: Option<PathBuf>,
    folder_text: String,
    folder: PathBuf,
    at_home: bool,
    folder_rows: HashMap<PathBuf, Result<Vec<Entry>, String>>,
    sort: folder_tree::SortOptions,
    show_hidden: bool,
    hidden_extensions: BTreeSet<String>,
    filter_draft: Option<BTreeSet<String>>,
    tree_epoch: u64,
    folder_error: Option<String>,
    error_details_open: bool,
    name_form: Option<NameForm>,
    shortcut_form: Option<ShortcutForm>,
    move_form: Option<MoveForm>,
    selected_files: BTreeSet<PathBuf>,
    range_anchor: Option<PathBuf>,
    range_end: Option<PathBuf>,
    range_request: Option<PathBuf>,
    copy_sources: Vec<PathBuf>,
    cut: bool,
    pending_copy: Option<PendingCopy>,
    pending_delete: Option<PendingDelete>,
    operation_notice: Option<String>,
    ribbon: bool,
    pub(super) full: bool,
    properties: bool,
    demo: bool,
    raster_zoom: HashMap<usize, f32>,
    raster_fit: HashMap<usize, RasterFit>,
    raster_pan: HashMap<usize, egui::Vec2>,
    raster_turns: HashMap<usize, u8>,
    pdf_quality_since: HashMap<usize, PdfQualityRequest>,
    pdf_quality_failed: HashMap<(usize, u32), u32>,
    pdf_continuous: HashMap<usize, bool>,
    pdf_page_cache: HashMap<(usize, u32), egui::TextureHandle>,
    raster_cpu_images: HashMap<super::markup::Page, Arc<image::RgbaImage>>,
    combined_pdfs: HashMap<usize, Vec<(PathBuf, u32)>>,
    pub(super) left_pan: bool,
    cad_bw: bool,
    html_code_mode: HashMap<usize, bool>,
    pub(super) markup: super::markup::Markup,
    comparisons: HashMap<usize, Comparison>,
    pub(super) theme: Mode,
    pub(super) app_paths: super::app_data::AppPaths,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum PreviewKind {
    Pdf,
    Image,
    Xlsx,
    Docx,
    Ifc,
    Dwg,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum RasterFit {
    #[default]
    Page,
    Width,
}
impl PreviewKind {
    fn select(path: &Path) -> Option<Self> {
        if super::pdf_worker::accepts(path) {
            Some(Self::Pdf)
        } else if super::image_preview::accepts(path) {
            Some(Self::Image)
        } else if super::docx_preview::accepts(path) {
            Some(Self::Docx)
        } else if super::xlsx_preview::accepts(path) {
            Some(Self::Xlsx)
        } else if super::dwg_preview::accepts(path) {
            Some(Self::Dwg)
        } else if path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("ifc"))
        {
            Some(Self::Ifc)
        } else {
            None
        }
    }
    fn render(self, path: &Path, page: u32, pdf_width: u32) -> Result<Decoded, String> {
        match self {
            Self::Pdf => {
                let r = super::pdf_preview::render(path, page, pdf_width)?;
                Ok(Decoded::Raster(RenderedRaster {
                    image: r.image,
                    pages: Some(r.pages),
                }))
            }
            Self::Image => super::image_preview::raster(path)
                .map(|image| Decoded::Raster(RenderedRaster { image, pages: None })),
            Self::Xlsx => super::xlsx_preview::load(path).map(Decoded::Workbook),
            Self::Docx => super::docx_preview::load(path).map(Decoded::Docx),
            Self::Ifc => super::ifc_scene::load(path)
                .map(Decoded::Ifc)
                .map_err(|err| err.to_string()),
            Self::Dwg => super::dwg_preview::load(path).map(Decoded::Cad),
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::Image => "Image",
            Self::Xlsx => "Excel",
            Self::Docx => "Word (DOCX)",
            Self::Ifc => "IFC",
            Self::Dwg => "CAD (DWG/DXF)",
        }
    }
}
enum Decoded {
    Raster(RenderedRaster),
    Workbook(super::xlsx_preview::Workbook),
    Docx(super::docx_preview::Document),
    Ifc(super::ifc_scene::IfcScene),
    Cad(super::dwg_preview::CadDrawing),
}
struct RenderedRaster {
    image: image::RgbaImage,
    pages: Option<u32>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PdfPage {
    index: u32,
    count: u32,
}

fn pdf_page_number(value: &str, count: u32) -> Option<u32> {
    let value = value.trim();
    if !value.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    value
        .parse::<u32>()
        .ok()?
        .checked_sub(1)
        .filter(|&index| index < count)
}

fn spreadsheet_column_name(mut index: usize) -> String {
    let mut name = String::new();
    loop {
        name.insert(0, char::from(b'A' + (index % 26) as u8));
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    name
}

fn selection_tsv(
    sheet: &super::xlsx_preview::Sheet,
    selection: CellRange,
) -> Result<String, &'static str> {
    const MAX_CELLS: usize = 100_000;
    const MAX_BYTES: usize = 4 * 1024 * 1024;
    let (top, left, bottom, right) = selection.bounds();
    let cell_count = (bottom - top + 1)
        .checked_mul(right - left + 1)
        .ok_or("Selection is too large to copy")?;
    if cell_count > MAX_CELLS {
        return Err("Selection is too large to copy");
    }
    let mut output = String::new();
    for row in top..=bottom {
        if row != top {
            output.push_str("\r\n");
        }
        for column in left..=right {
            if column != left {
                output.push('\t');
            }
            let value = sheet.cell(row, column);
            if value
                .chars()
                .any(|character| matches!(character, '\t' | '\r' | '\n' | '"'))
            {
                output.push('"');
                output.push_str(&value.replace('"', "\"\""));
                output.push('"');
            } else {
                output.push_str(value);
            }
            if output.len() > MAX_BYTES {
                return Err("Selection is too large to copy");
            }
        }
    }
    Ok(output)
}

#[derive(Clone, Copy)]
pub(super) struct Comparison {
    pub(super) other: usize,
    pub(super) opacity: u8,
    pub(super) swapped: bool,
    pub(super) locked: bool,
    offsets: [egui::Vec2; 2],
    scales: [f32; 2],
}

impl Comparison {
    fn new(other: usize) -> Self {
        Self {
            other,
            opacity: 50,
            swapped: false,
            locked: false,
            offsets: [egui::Vec2::ZERO; 2],
            scales: [1.0, 1.0],
        }
    }
    pub(super) fn layer_order(self) -> [usize; 2] {
        if self.swapped { [1, 0] } else { [0, 1] }
    }
    pub(super) fn screen_offset(self, layer: usize, scale: f32) -> egui::Vec2 {
        self.offsets[layer] * scale
    }
    pub(super) fn layer_scale(self, layer: usize) -> f32 {
        self.scales[layer]
    }
    fn shift_top(&mut self, delta: egui::Vec2, scale: f32) {
        if scale.is_finite() && scale > 0.0 {
            let top = self.layer_order()[1];
            self.offsets[top] += delta / scale;
        }
    }
    pub(super) fn zoom_top_at(&mut self, anchor_in_union: egui::Vec2, factor: f32) {
        let top = self.layer_order()[1];
        let old_s = self.scales[top];
        let new_s = (old_s * factor).clamp(0.1, 20.0);
        if (new_s - old_s).abs() > 1e-6 {
            let ratio = new_s / old_s;
            self.offsets[top] = anchor_in_union - (anchor_in_union - self.offsets[top]) * ratio;
            self.scales[top] = new_s;
        }
    }
    fn rotate_alignment(&mut self, clockwise: bool) {
        self.offsets = self.offsets.map(|v| {
            if clockwise {
                egui::vec2(-v.y, v.x)
            } else {
                egui::vec2(v.y, -v.x)
            }
        });
    }
}

enum DocumentBody {
    Text(String),
    Raster(PreviewKind, egui::TextureHandle, Option<PdfPage>),
    Workbook(ExcelSession),
    Docx(DocxSession),
    Ifc(super::IfcView),
    Audio(super::audio_preview::AudioSession),
    Video(super::audio_preview::VideoSession),
    Cad(CadSession),
}

struct CadSession {
    drawing: super::dwg_preview::CadDrawing,
    active_space: usize,
    views: Vec<(f32, egui::Vec2)>,
}

impl CadSession {
    fn new(drawing: super::dwg_preview::CadDrawing) -> Self {
        let count = drawing.spaces.len().max(1);
        let active_space = if drawing.spaces.len() > 1 { 1 } else { 0 };
        Self {
            drawing,
            active_space,
            views: vec![(1.0, egui::Vec2::ZERO); count],
        }
    }
}

struct ExcelSession {
    workbook: super::xlsx_preview::Workbook,
    active_sheet: usize,
    views: Vec<ExcelSheetView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CellRange {
    anchor: (usize, usize),
    end: (usize, usize),
}

impl CellRange {
    fn new(anchor: (usize, usize), end: (usize, usize)) -> Self {
        Self { anchor, end }
    }
    fn bounds(self) -> (usize, usize, usize, usize) {
        (
            self.anchor.0.min(self.end.0),
            self.anchor.1.min(self.end.1),
            self.anchor.0.max(self.end.0),
            self.anchor.1.max(self.end.1),
        )
    }
    fn contains(self, row: usize, column: usize) -> bool {
        let (top, left, bottom, right) = self.bounds();
        (top..=bottom).contains(&row) && (left..=right).contains(&column)
    }
}

struct ExcelSheetView {
    selection: Option<CellRange>,
    drag_anchor: Option<(usize, usize)>,
    filter: String,
    matching_rows: Option<Vec<usize>>,
    hidden_rows: BTreeSet<usize>,
    hidden_columns: BTreeSet<usize>,
    column_widths: HashMap<usize, f32>,
    column_filters: HashMap<usize, BTreeSet<String>>,
    filter_search: String,
    zoom: f32,
}

impl Default for ExcelSheetView {
    fn default() -> Self {
        Self {
            selection: None,
            drag_anchor: None,
            filter: String::new(),
            matching_rows: None,
            hidden_rows: BTreeSet::new(),
            hidden_columns: BTreeSet::new(),
            column_widths: HashMap::new(),
            column_filters: HashMap::new(),
            filter_search: String::new(),
            zoom: 1.0,
        }
    }
}

const EXCEL_DEFAULT_COLUMN_WIDTH: f32 = 132.0;
const EXCEL_MIN_COLUMN_WIDTH: f32 = 48.0;
const EXCEL_MAX_COLUMN_WIDTH: f32 = 600.0;

fn auto_fit_column_width(sheet: &super::xlsx_preview::Sheet, column: usize) -> f32 {
    let longest = sheet
        .rows
        .iter()
        .map(|row| row.get(column).map_or(0, |value| value.chars().count()))
        .max()
        .unwrap_or_default();
    ((longest as f32 * 7.5) + 24.0).clamp(EXCEL_MIN_COLUMN_WIDTH, EXCEL_MAX_COLUMN_WIDTH)
}

impl ExcelSession {
    fn new(workbook: super::xlsx_preview::Workbook) -> Self {
        let views = workbook
            .sheets
            .iter()
            .map(|sheet| {
                let mut view = ExcelSheetView::default();
                for column in 0..sheet.columns {
                    view.column_widths
                        .insert(column, auto_fit_column_width(sheet, column));
                }
                view
            })
            .collect();
        Self {
            workbook,
            active_sheet: 0,
            views,
        }
    }
}

struct DocxSession {
    document: super::docx_preview::Document,
    search: String,
    matching_paragraphs: Option<Vec<usize>>,
    zoom: f32,
    textures: Vec<Option<egui::TextureHandle>>,
}

impl DocxSession {
    fn new(document: super::docx_preview::Document) -> Self {
        let img_count = document.images.len();
        Self {
            document,
            search: String::new(),
            matching_paragraphs: None,
            zoom: 1.0,
            textures: vec![None; img_count],
        }
    }
}
#[derive(Clone, Copy)]
enum RasterDestination {
    Open { new_tab: bool },
    Page { tab: usize, index: u32 },
    Prefetch { tab: usize, index: u32 },
}
struct Document {
    path: PathBuf,
    body: DocumentBody,
}
struct PendingRaster {
    path: PathBuf,
    kind: PreviewKind,
    destination: RasterDestination,
    pdf_width: u32,
    discarded: bool,
    result: mpsc::Receiver<Result<Decoded, String>>,
}
struct PdfQualityRequest {
    page: u32,
    width: u32,
    since: Instant,
}

enum NameOperation {
    NewFolder,
    NewText,
    NewHtml,
    Rename(PathBuf),
}
struct ShortcutForm {
    parent: PathBuf,
    name: String,
    target: String,
    error: Option<String>,
}
struct MoveForm {
    sources: Vec<PathBuf>,
    destination: String,
    error: Option<String>,
}
struct SearchCompletion {
    generation: u64,
    root: PathBuf,
    query: String,
    result: Result<folder_tree::SearchMatches, String>,
}
struct PendingCopy {
    destination: PathBuf,
    sources: Vec<PathBuf>,
    moving: Vec<PathBuf>,
    result: mpsc::Receiver<CopySummary>,
}
struct PendingDelete {
    sources: Vec<PathBuf>,
    result: mpsc::Receiver<std::io::Result<folder_tree::DeleteOutcome>>,
}
#[derive(Default)]
struct CopySummary {
    copied: usize,
    first_error: Option<String>,
    aborted: bool,
    unconfirmed: usize,
}

fn copy_batch(sources: &[PathBuf], destination: &Path, cut: bool) -> CopySummary {
    match folder_tree::transfer_entries(sources, destination, cut) {
        Ok(outcome) if outcome.aborted => CopySummary {
            aborted: true,
            ..Default::default()
        },
        Ok(outcome) => CopySummary {
            copied: sources.len().saturating_sub(outcome.unconfirmed),
            aborted: outcome.aborted,
            unconfirmed: outcome.unconfirmed,
            ..Default::default()
        },
        Err(err) => CopySummary {
            first_error: Some(err.to_string()),
            ..Default::default()
        },
    }
}

enum SelectionKey {
    All,
    Clear,
    Range(isize),
}

fn visible_file_range(
    visible: &[PathBuf],
    anchor: Option<&Path>,
    hit: &Path,
) -> Option<(BTreeSet<PathBuf>, bool)> {
    let hit_index = visible.iter().position(|path| path.as_path() == hit)?;
    let anchor_index = anchor.and_then(|anchor| visible.iter().position(|p| p.as_path() == anchor));
    let from = anchor_index.unwrap_or(hit_index);
    let span = from.min(hit_index)..=from.max(hit_index);
    Some((
        visible[span].iter().cloned().collect(),
        anchor_index.is_some(),
    ))
}

fn copy_targets(selected: &BTreeSet<PathBuf>, hit: &Path) -> Vec<PathBuf> {
    if selected.contains(hit) {
        selected.iter().cloned().collect()
    } else {
        vec![hit.to_owned()]
    }
}
struct NameForm {
    parent: PathBuf,
    op: NameOperation,
    name: String,
    error: Option<String>,
}

fn same_file_path(a: &Path, b: &Path) -> bool {
    a == b
        || match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        }
}

fn contains_path(parent: &Path, child: &Path) -> bool {
    match (std::fs::canonicalize(parent), std::fs::canonicalize(child)) {
        (Ok(parent), Ok(child)) => child.starts_with(parent),
        _ => false,
    }
}

fn rename_blocked(
    base: &Path,
    documents: &HashMap<usize, Document>,
    pending: Option<&PendingRaster>,
    path: &Path,
) -> bool {
    let affects =
        |protected: &Path| same_file_path(path, protected) || contains_path(path, protected);
    LABELS
        .iter()
        .any(|label| affects(&base.join("fixtures").join(label)))
        || documents.values().any(|doc| affects(&doc.path))
        || pending.is_some_and(|job| affects(&job.path))
}

fn file_extension_key(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .filter(|ext| !ext.is_empty())
        .map_or_else(|| "(no ext)".to_owned(), |ext| format!(".{}", ext.to_ascii_lowercase()))
}

fn copy_path_action(ui: &mut egui::Ui, path: &Path) {
    if ui.button("Copy Path").clicked() {
        ui.ctx().copy_text(path.display().to_string());
        ui.close();
    }
}

fn folder_path_from_input(value: &str) -> Option<PathBuf> {
    let value = value.trim();
    let value = value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .or_else(|| {
            value
                .strip_prefix('\'')
                .and_then(|value| value.strip_suffix('\''))
        })
        .unwrap_or(value)
        .trim();
    (!value.is_empty()).then(|| PathBuf::from(value))
}

fn is_home_location(value: &str) -> bool {
    folder_path_from_input(value)
        .and_then(|path| {
            path.to_str()
                .map(|path| path.eq_ignore_ascii_case("This PC"))
        })
        .unwrap_or(false)
}

struct PinState {
    root: PathBuf,
    restore_folder: PathBuf,
    restore_home: bool,
    restore_selected_folder: Option<PathBuf>,
    restore_selection: BTreeSet<PathBuf>,
    restore_anchor: Option<PathBuf>,
    restore_end: Option<PathBuf>,
    restore_request: Option<PathBuf>,
}

impl Shell {
    pub(super) fn new(
        base: &Path,
        theme: Mode,
        saved_favorites: Option<String>,
        demo: bool,
    ) -> Self {
        let folder = if demo {
            base.join("fixtures")
        } else {
            base.to_path_buf()
        };
        let favorite_paths = saved_favorites
            .unwrap_or_default()
            .lines()
            .filter(|line| !line.is_empty())
            .map(PathBuf::from)
            .collect();
        let mut out = Self {
            base: base.to_path_buf(),
            demo,
            tabs: if demo { vec![0] } else { Vec::new() },
            documents: HashMap::new(),
            next_document: LABELS.len(),
            preview_error: None,
            pending_raster: None,
            search: String::new(),
            search_results: None,
            search_error: None,
            search_generation: 0,
            search_cancel: None,
            pending_search: None,
            nav: true,
            inspector: true,
            favorites: false,
            favorite_paths,
            pinned_roots: Vec::new(),
            pin: None,
            selected_folder: None,
            folder_text: folder.to_string_lossy().into_owned(),
            folder: folder.clone(),
            at_home: false,
            folder_rows: HashMap::new(),
            sort: folder_tree::SortOptions::default(),
            show_hidden: false,
            hidden_extensions: BTreeSet::new(),
            filter_draft: None,
            tree_epoch: 0,
            folder_error: None,
            error_details_open: false,
            name_form: None,
            shortcut_form: None,
            move_form: None,
            selected_files: BTreeSet::new(),
            range_anchor: None,
            range_end: None,
            range_request: None,
            copy_sources: Vec::new(),
            cut: false,
            pending_copy: None,
            pending_delete: None,
            operation_notice: None,
            ribbon: true,
            full: false,
            properties: false,
            raster_zoom: HashMap::new(),
            raster_fit: HashMap::new(),
            raster_pan: HashMap::new(),
            raster_turns: HashMap::new(),
            pdf_quality_since: HashMap::new(),
            pdf_quality_failed: HashMap::new(),
            pdf_continuous: HashMap::new(),
            pdf_page_cache: HashMap::new(),
            raster_cpu_images: HashMap::new(),
            combined_pdfs: HashMap::new(),
            left_pan: true,
            cad_bw: false,
            html_code_mode: HashMap::new(),
            markup: Default::default(),
            comparisons: HashMap::new(),
            theme,
            app_paths: super::app_data::AppPaths::resolve(base),
        };
        out.browse(folder);
        out
    }
    pub(super) fn configure_app_data(&mut self, app_paths: super::app_data::AppPaths) {
        self.app_paths = app_paths;
    }
    pub(super) fn save_app_config(&self) {
        let cfg = super::app_data::AppConfig {
            schema_version: super::app_data::CONFIG_SCHEMA_VERSION,
            theme: self.theme.stored().to_owned(),
            pinned_roots: self.pinned_roots.clone(),
            favorite_paths: self.favorite_paths.clone(),
        };
        let _ = cfg.save_atomic(&self.app_paths.config_file());
    }
    fn open_builtin_file(
        &mut self,
        ctx: &egui::Context,
        active: &mut usize,
        path: &Path,
        new_tab: bool,
    ) {
        if super::text_preview::accepts(path) {
            self.open_text(active, path, new_tab);
        } else if let Some(kind) = PreviewKind::select(path) {
            self.open_raster(ctx, active, path, kind, new_tab);
        } else if super::audio_preview::accepts(path) {
            self.open_audio_playlist(active, vec![path.to_owned()], new_tab);
        } else if super::audio_preview::accepts_video(path) {
            self.open_video(active, path, new_tab);
        } else {
            let kind = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| format!(".{}", e.to_ascii_lowercase()))
                .unwrap_or_else(|| "This".to_owned());
            self.discard_raster();
            self.preview_error = None;
            self.operation_notice = Some(format!(
                "{kind} files have no built-in viewer yet. Double-click to open in the default app."
            ));
        }
    }
    fn go_home(&mut self) {
        self.cancel_search();
        self.at_home = true;
        self.folder_text = "This PC".to_owned();
        self.selected_folder = None;
        self.folder_error = None;
        self.name_form = None;
        self.shortcut_form = None;
        self.move_form = None;
        self.clear_selection();
    }
    fn browse(&mut self, folder: PathBuf) -> bool {
        match folder_tree::children(&folder) {
            Ok(entries) => {
                if self.folder != folder {
                    self.name_form = None;
                    self.shortcut_form = None;
                    self.move_form = None;
                    self.clear_selection();
                    self.selected_folder = None;
                    if self
                        .pin
                        .as_ref()
                        .is_some_and(|pin| !folder.starts_with(&pin.root))
                    {
                        self.pin = None;
                    }
                }
                self.folder_rows.clear();
                self.folder_rows.insert(folder.clone(), Ok(entries));
                self.folder_error = None;
                self.folder_text = folder.to_string_lossy().into_owned();
                self.folder = folder;
                self.at_home = false;
                self.start_search();
                true
            }
            Err(err) => {
                self.folder_error = Some(format!("Cannot open {}: {err}", folder.display()));
                false
            }
        }
    }
    fn new_actions(&mut self, ui: &mut egui::Ui, parent: &Path) {
        if ui.button("Folder…").clicked() {
            self.name_form = Some(NameForm {
                parent: parent.to_owned(),
                op: NameOperation::NewFolder,
                name: String::new(),
                error: None,
            });
            self.shortcut_form = None;
            self.move_form = None;
            ui.close();
            return;
        }
        let shortcut = ui.add_enabled(cfg!(windows), egui::Button::new("Shortcut…"));
        if !cfg!(windows) {
            shortcut
                .clone()
                .on_disabled_hover_text("Native shortcuts are available in the Windows build.");
        }
        if shortcut.clicked() {
            self.name_form = None;
            self.move_form = None;
            self.shortcut_form = Some(ShortcutForm {
                parent: parent.to_owned(),
                name: String::new(),
                target: String::new(),
                error: None,
            });
            ui.close();
            return;
        }
        let op = if ui.button("Text File…").clicked() {
            Some(NameOperation::NewText)
        } else if ui.button("HTML File…").clicked() {
            Some(NameOperation::NewHtml)
        } else {
            None
        };
        if let Some(op) = op {
            self.shortcut_form = None;
            self.move_form = None;
            self.name_form = Some(NameForm {
                parent: parent.to_owned(),
                op,
                name: String::new(),
                error: None,
            });
            ui.close();
        }
    }
    fn start_search(&mut self) {
        self.cancel_search();
        self.search_results = None;
        self.search_error = None;
        let query = self.search.trim().to_lowercase();
        if query.is_empty() || self.at_home {
            return;
        }

        self.search_generation = self.search_generation.wrapping_add(1);
        let generation = self.search_generation;
        let root = self.folder.clone();
        let show_hidden = self.show_hidden;
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = Arc::clone(&cancel);
        let (sender, receiver) = mpsc::channel();
        let spawn = std::thread::Builder::new()
            .name("cai-explorer-search".to_owned())
            .spawn(move || {
                let result = folder_tree::search(&root, &query, show_hidden, &worker_cancel)
                    .map_err(|error| error.to_string());
                let _ = sender.send(SearchCompletion {
                    generation,
                    root,
                    query,
                    result,
                });
            });
        match spawn {
            Ok(_) => {
                self.search_cancel = Some(cancel);
                self.pending_search = Some(receiver);
            }
            Err(error) => self.search_error = Some(format!("Cannot start search: {error}")),
        }
    }
    fn cancel_search(&mut self) {
        if let Some(cancel) = self.search_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        self.pending_search = None;
    }
    fn poll_search(&mut self, context: &egui::Context) {
        let Some(receiver) = self.pending_search.as_ref() else {
            return;
        };
        match receiver.try_recv() {
            Ok(completion) => {
                self.pending_search = None;
                self.search_cancel = None;
                if completion.generation != self.search_generation
                    || completion.root != self.folder
                    || completion.query != self.search.trim().to_lowercase()
                {
                    return;
                }
                match completion.result {
                    Ok(matches) => {
                        if matches.skipped_directories > 0 {
                            self.search_error = Some(format!(
                                "Search skipped {} inaccessible or deeply nested folder(s).",
                                matches.skipped_directories,
                            ));
                        }
                        self.search_results = Some(Arc::new(matches));
                    }
                    Err(error) => self.search_error = Some(format!("Search failed: {error}")),
                }
            }
            Err(mpsc::TryRecvError::Empty) => {
                context.request_repaint_after(Duration::from_millis(50))
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.pending_search = None;
                self.search_cancel = None;
                self.search_error = Some("Search stopped unexpectedly.".to_owned());
            }
        }
    }
    fn path_is_protected(&self, path: &Path) -> bool {
        rename_blocked(
            &self.base,
            &self.documents,
            self.pending_raster.as_ref(),
            path,
        ) || (std::fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
            && contains_path(path, &self.folder))
    }
    fn invalidate_path_cache(&mut self, path: &Path) {
        self.folder_rows
            .retain(|cached, _| !cached.starts_with(path));
        if let Some(parent) = path.parent() {
            self.folder_rows.remove(parent);
        }
    }
    fn remap_folder_paths(&mut self, old: &Path, new: &Path) {
        for favorite in &mut self.favorite_paths {
            if let Ok(relative) = favorite.strip_prefix(old) {
                *favorite = new.join(relative);
            }
        }
        if let Ok(relative) = self.folder.strip_prefix(old) {
            self.folder = new.join(relative);
            self.folder_text = self.folder.to_string_lossy().into_owned();
        }
    }
    fn stage_clipboard(&mut self, sources: Vec<PathBuf>, cut: bool) {
        if sources.is_empty() {
            return;
        }
        if cut && sources.iter().any(|source| self.path_is_protected(source)) {
            self.operation_notice = Some(
                "Close open/loading documents and leave the current folder before cutting protected items."
                    .to_owned(),
            );
            return;
        }
        let count = sources.len();
        let verb = if cut { "move" } else { "copy" };
        match folder_tree::write_clipboard_files(&sources, cut) {
            Ok(()) => {
                self.operation_notice = Some(format!("Ready to {verb} {count} item(s)"));
            }
            Err(err) => {
                self.operation_notice = Some(format!(
                    "Ready to {verb} {count} item(s) in app (system clipboard unavailable: {err})"
                ));
            }
        }
        self.cut = cut;
        self.copy_sources = sources;
    }
    fn has_paste_items(&self) -> bool {
        !self.copy_sources.is_empty() || folder_tree::clipboard_has_files()
    }
    fn paste_into(&mut self, ctx: &egui::Context, destination: &Path) {
        if self.pending_copy.is_some() || self.pending_delete.is_some() {
            return;
        }
        match folder_tree::read_clipboard_files() {
            Ok((paths, is_cut)) if !paths.is_empty() => {
                self.copy_sources = paths;
                self.cut = is_cut;
            }
            Ok(_) => {}
            Err(err) if self.copy_sources.is_empty() => {
                self.operation_notice = Some(format!("Cannot read system clipboard: {err}"));
                return;
            }
            Err(_) => {}
        }
        self.start_copy(ctx, destination);
    }
    fn start_copy(&mut self, ctx: &egui::Context, destination: &Path) {
        if self.pending_copy.is_some() || self.pending_delete.is_some() {
            return;
        }
        if self.copy_sources.is_empty() {
            return;
        }
        let sources = self.copy_sources.clone();
        let cut = self.cut;
        if cut && sources.iter().any(|source| self.path_is_protected(source)) {
            self.operation_notice = Some("Close open/loading documents and leave the current folder before moving protected items.".to_owned());
            return;
        }
        let moving = if cut { sources.clone() } else { Vec::new() };
        let destination = destination.to_owned();
        let worker_dest = destination.clone();
        let worker_sources = sources.clone();
        let (tx, result) = mpsc::channel();
        let repaint = ctx.clone();
        match std::thread::Builder::new()
            .name("cai-file-copy".into())
            .spawn(move || {
                let _ = tx.send(copy_batch(&worker_sources, &worker_dest, cut));
                repaint.request_repaint();
            }) {
            Ok(_) => {
                self.operation_notice = Some(format!(
                    "{} to {}…",
                    if cut { "Moving" } else { "Copying" },
                    destination.display()
                ));
                self.pending_copy = Some(PendingCopy {
                    destination,
                    sources,
                    moving,
                    result,
                });
            }
            Err(err) => self.operation_notice = Some(format!("Could not start transfer: {err}")),
        }
    }
    fn poll_copy(&mut self) {
        let Some(copy) = self.pending_copy.as_ref() else {
            return;
        };
        let result = match copy.result.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => CopySummary {
                copied: 0,
                first_error: Some(
                    "Transfer worker disconnected; inspect source and destination before retrying"
                        .into(),
                ),
                aborted: false,
                unconfirmed: 0,
            },
        };
        let Some(copy) = self.pending_copy.take() else {
            return;
        };
        self.folder_rows.remove(&copy.destination);
        let was_move = !copy.moving.is_empty();
        let verb = if was_move { "Moved" } else { "Copied" };
        if was_move {
            for source in &copy.moving {
                self.invalidate_path_cache(source);
            }
        }
        if was_move && result.first_error.is_none() && !result.aborted && result.unconfirmed == 0 {
            self.copy_sources.clear();
            for source in &copy.moving {
                if let Some(name) = source.file_name() {
                    self.remap_folder_paths(source, &copy.destination.join(name));
                }
                self.selected_files.remove(source);
            }
        } else if was_move {
            self.copy_sources = copy.sources.clone();
        }
        self.operation_notice = Some(if result.aborted {
            self.copy_sources = copy.sources.clone();
            format!("{verb} operation canceled; check the destination and source before retrying.")
        } else if let Some(error) = result.first_error {
            format!("{verb} failed: {error}")
        } else if result.unconfirmed > 0 {
            self.copy_sources = copy.sources.clone();
            format!(
                "{verb} operation could not confirm {} item(s). Check the source and destination before retrying.",
                result.unconfirmed
            )
        } else {
            format!(
                "{verb} {} item(s) to {}",
                result.copied,
                copy.destination.display()
            )
        });
    }
    fn start_delete(&mut self, ctx: &egui::Context, sources: Vec<PathBuf>) {
        if self.pending_copy.is_some() || self.pending_delete.is_some() || sources.is_empty() {
            return;
        }
        if sources.iter().any(|source| self.path_is_protected(source)) {
            self.operation_notice = Some("Close open/loading documents and leave the current folder before deleting protected items.".to_owned());
            return;
        }
        let worker_sources = sources.clone();
        let (tx, result) = mpsc::channel();
        let repaint = ctx.clone();
        match std::thread::Builder::new()
            .name("cai-file-delete".into())
            .spawn(move || {
                let _ = tx.send(folder_tree::delete_entries_to_recycle_bin(&worker_sources));
                repaint.request_repaint();
            }) {
            Ok(_) => {
                self.operation_notice =
                    Some(format!("Moving {} item(s) to Recycle Bin…", sources.len()));
                self.pending_delete = Some(PendingDelete { sources, result });
            }
            Err(err) => {
                self.operation_notice =
                    Some(format!("Could not start Recycle Bin operation: {err}"))
            }
        }
    }
    fn poll_delete(&mut self) {
        let Some(job) = self.pending_delete.as_ref() else {
            return;
        };
        let result = match job.result.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                Err(std::io::Error::other("Recycle Bin worker disconnected"))
            }
        };
        let Some(job) = self.pending_delete.take() else {
            return;
        };
        for source in &job.sources {
            self.invalidate_path_cache(source);
        }
        self.clear_selection();
        self.copy_sources.clear();
        self.cut = false;
        self.operation_notice = Some(match result {
            Ok(outcome) if outcome.aborted => "Recycle Bin operation canceled; some items may already have moved. Check the refreshed folder before retrying.".to_owned(),
            Ok(outcome) if outcome.unconfirmed > 0 => format!(
                "Recycle Bin operation could not confirm removal of {} item(s). Check the refreshed folder before retrying.",
                outcome.unconfirmed
            ),
            Ok(_) => format!("Moved {} item(s) to Recycle Bin", job.sources.len()),
            Err(err) => format!("Recycle Bin operation failed: {err}. Check the folder and Recycle Bin before retrying."),
        });
    }
    fn toggle_pinned_root(&mut self, root: PathBuf) {
        if let Some(pos) = self.pinned_roots.iter().position(|r| *r == root) {
            self.pinned_roots.remove(pos);
        } else {
            self.pinned_roots.push(root);
        }
    }
    fn folder_actions(&mut self, ui: &mut egui::Ui, folder: &Path, entry_actions: bool) {
        let protected = self.path_is_protected(folder);
        ui.menu_button("New", |ui| self.new_actions(ui, folder));
        let is_pinned = self.pinned_roots.iter().any(|r| r == folder);
        if is_pinned {
            if ui.button("Unpin from Sidebar").clicked() {
                self.toggle_pinned_root(folder.to_owned());
                ui.close();
            }
        } else if ui.button("Pin to Sidebar").clicked() {
            self.toggle_pinned_root(folder.to_owned());
            ui.close();
        }
        if self
            .favorite_paths
            .iter()
            .any(|favorite| favorite == folder)
        {
            if ui.button("Remove from Favorites").clicked() {
                self.favorite_paths.retain(|favorite| favorite != folder);
                ui.close();
            }
        } else if ui.button("Add to Favorites").clicked() {
            self.favorite(folder.to_owned());
            ui.close();
        }
        ui.separator();
        if entry_actions {
            let rename = ui.add_enabled(
                cfg!(windows)
                    && !protected
                    && self.pending_copy.is_none()
                    && self.pending_delete.is_none(),
                egui::Button::new("Rename Folder…"),
            );
            if protected {
                rename.clone().on_disabled_hover_text(
                    "This folder contains an open/loading document or bundled fixture.",
                );
            }
            if !cfg!(windows) {
                rename
                    .clone()
                    .on_disabled_hover_text("Folder rename is available in the Windows build.");
            }
            if rename.clicked() {
                if let (Some(parent), Some(name)) =
                    (folder.parent(), folder.file_name().and_then(|n| n.to_str()))
                {
                    self.name_form = Some(NameForm {
                        parent: parent.to_owned(),
                        op: NameOperation::Rename(folder.to_owned()),
                        name: name.to_owned(),
                        error: None,
                    });
                }
                ui.close();
            }
            let cut = ui.add_enabled(
                cfg!(windows)
                    && !protected
                    && self.pending_copy.is_none()
                    && self.pending_delete.is_none(),
                egui::Button::new("Cut Folder"),
            );
            if protected {
                cut.clone().on_disabled_hover_text(
                    "This folder contains an open/loading document or bundled fixture.",
                );
            }
            if cut.clicked() {
                self.stage_clipboard(vec![folder.to_owned()], true);
                ui.close();
            }
            let copy = ui.add_enabled(
                cfg!(windows) && self.pending_copy.is_none() && self.pending_delete.is_none(),
                egui::Button::new("Copy Folder"),
            );
            if !cfg!(windows) {
                copy.clone()
                    .on_disabled_hover_text("Folder transfer is available in the Windows build.");
            }
            if copy.clicked() {
                self.stage_clipboard(vec![folder.to_owned()], false);
                ui.close();
            }
            let move_to = ui.add_enabled(
                cfg!(windows)
                    && !protected
                    && self.pending_copy.is_none()
                    && self.pending_delete.is_none(),
                egui::Button::new("Move to…"),
            );
            if move_to.clicked() {
                self.name_form = None;
                self.shortcut_form = None;
                self.move_form = Some(MoveForm {
                    sources: vec![folder.to_owned()],
                    destination: String::new(),
                    error: None,
                });
                ui.close();
            }
        }
        if ui
            .add_enabled(
                cfg!(windows)
                    && self.has_paste_items()
                    && self.pending_copy.is_none()
                    && self.pending_delete.is_none(),
                egui::Button::new(if !self.copy_sources.is_empty() && self.cut {
                    "Paste into Folder (Move)"
                } else {
                    "Paste into Folder"
                }),
            )
            .clicked()
        {
            self.paste_into(ui.ctx(), folder);
            ui.close();
        }
        copy_path_action(ui, folder);
        if entry_actions {
            ui.separator();
            let delete = ui.add_enabled(
                cfg!(windows)
                    && !protected
                    && self.pending_copy.is_none()
                    && self.pending_delete.is_none(),
                egui::Button::new("Move Folder to Recycle Bin…"),
            );
            if protected {
                delete.clone().on_disabled_hover_text(
                    "This folder contains an open/loading document or bundled fixture.",
                );
            }
            if delete.clicked() {
                self.start_delete(ui.ctx(), vec![folder.to_owned()]);
                ui.close();
            }
        }
        ui.separator();
        let properties = ui.add_enabled(cfg!(windows), egui::Button::new("Properties…"));
        if !cfg!(windows) {
            properties
                .clone()
                .on_disabled_hover_text("Properties is available in the Windows build.");
        }
        if properties.clicked() {
            match folder_tree::show_properties(folder) {
                Ok(()) => (),
                Err(error) => {
                    self.operation_notice = Some(format!("Cannot open folder properties: {error}"))
                }
            }
            ui.close();
        }
    }
    fn file_actions(&mut self, ui: &mut egui::Ui, path: &Path) {
        let targets = copy_targets(&self.selected_files, path);
        let open = ui.add_enabled(cfg!(windows), egui::Button::new("Open"));
        if !cfg!(windows) {
            open.clone()
                .on_disabled_hover_text("Open is available in the Windows build.");
        }
        if open.clicked() {
            match folder_tree::open_associated(path) {
                Ok(()) => (),
                Err(error) => {
                    self.operation_notice = Some(format!("Cannot open {}: {error}", path.display()))
                }
            }
            ui.close();
        }
        let open_with = ui.add_enabled(cfg!(windows), egui::Button::new("Open With…"));
        if !cfg!(windows) {
            open_with
                .clone()
                .on_disabled_hover_text("Open With is available in the Windows build.");
        }
        if open_with.clicked() {
            match folder_tree::open_with_dialog(path) {
                Ok(()) => (),
                Err(error) => {
                    self.operation_notice =
                        Some(format!("Cannot open the Open With dialog: {error}"))
                }
            }
            ui.close();
        }
        ui.separator();
        let protected = self.path_is_protected(path);
        let rename = ui.add_enabled(
            cfg!(windows)
                && !protected
                && self.pending_copy.is_none()
                && self.pending_delete.is_none(),
            egui::Button::new("Rename…"),
        );
        if protected {
            rename.clone().on_disabled_hover_text(
                "Close this document before renaming. Bundled fixtures cannot be renamed.",
            );
        }
        if rename.clicked() {
            if let (Some(parent), Some(name)) =
                (path.parent(), path.file_name().and_then(|n| n.to_str()))
            {
                self.name_form = Some(NameForm {
                    parent: parent.to_owned(),
                    op: NameOperation::Rename(path.to_owned()),
                    name: name.to_owned(),
                    error: None,
                });
            }
            ui.close();
        }
        let can_cut = cfg!(windows)
            && self.pending_copy.is_none()
            && !targets.iter().any(|source| self.path_is_protected(source));
        let label = if targets.len() > 1 {
            format!("Cut {} Selected Files", targets.len())
        } else {
            "Cut File".to_owned()
        };
        if ui
            .add_enabled(
                can_cut && self.pending_delete.is_none(),
                egui::Button::new(label),
            )
            .clicked()
        {
            self.stage_clipboard(targets.clone(), true);
            ui.close();
        }
        let can_move = cfg!(windows)
            && self.pending_copy.is_none()
            && self.pending_delete.is_none()
            && !targets.iter().any(|source| self.path_is_protected(source));
        if ui
            .add_enabled(can_move, egui::Button::new("Move to…"))
            .clicked()
        {
            self.name_form = None;
            self.shortcut_form = None;
            self.move_form = Some(MoveForm {
                sources: targets.clone(),
                destination: String::new(),
                error: None,
            });
            ui.close();
        }
        let label = if targets.len() > 1 {
            format!("Copy {} Selected Files", targets.len())
        } else {
            "Copy File".to_owned()
        };
        if ui
            .add_enabled(
                cfg!(windows) && self.pending_copy.is_none() && self.pending_delete.is_none(),
                egui::Button::new(label),
            )
            .clicked()
        {
            self.stage_clipboard(targets.clone(), false);
            ui.close();
        }
        let paste = ui.add_enabled(
            cfg!(windows)
                && self.has_paste_items()
                && self.pending_copy.is_none()
                && self.pending_delete.is_none(),
            egui::Button::new("Paste into Containing Folder"),
        );
        if paste.clicked() {
            if let Some(parent) = path.parent() {
                self.paste_into(ui.ctx(), parent);
            }
            ui.close();
        }
        copy_path_action(ui, path);
        let zip_targets: Vec<PathBuf> = targets
            .iter()
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
            })
            .cloned()
            .collect();
        if !zip_targets.is_empty() {
            let extract_label = if zip_targets.len() > 1 {
                format!("Extract {} ZIPs to folders", zip_targets.len())
            } else {
                "Extract to folder".to_owned()
            };
            if ui.button(extract_label).clicked() {
                let mut ok_count = 0_usize;
                let mut err_msg = None;
                for zp in &zip_targets {
                    let dest_dir = zp.with_extension("");
                    match extract_zip_to_dir(zp, &dest_dir) {
                        Ok(()) => ok_count += 1,
                        Err(e) => {
                            err_msg = Some(e);
                            break;
                        }
                    }
                }
                if let Some(err) = err_msg {
                    self.operation_notice = Some(format!("Extract failed: {err}"));
                } else {
                    self.operation_notice =
                        Some(format!("Extracted {ok_count} archive(s) to folder(s)."));
                    if let Some(parent) = path.parent() {
                        self.folder_rows.remove(parent);
                    }
                }
                ui.close();
            }
        }
        ui.separator();
        let delete_blocked = targets.iter().any(|source| self.path_is_protected(source));
        let can_delete = cfg!(windows)
            && self.pending_copy.is_none()
            && self.pending_delete.is_none()
            && !delete_blocked;
        let label = if targets.len() > 1 {
            format!("Move {} files to Recycle Bin…", targets.len())
        } else {
            "Move to Recycle Bin…".to_owned()
        };
        let delete = ui.add_enabled(can_delete, egui::Button::new(label));
        if !can_delete {
            let reason = if !cfg!(windows) {
                "Recycle Bin is available in the Windows build."
            } else if self.pending_delete.is_some() || self.pending_copy.is_some() {
                "Wait for the current file operation to finish."
            } else if delete_blocked {
                "Close open or loading files first. Bundled fixtures are protected."
            } else {
                "Select an existing file."
            };
            delete.clone().on_disabled_hover_text(reason);
        }
        if delete.clicked() {
            self.start_delete(ui.ctx(), targets);
            ui.close();
        }
        ui.separator();
        let properties = ui.add_enabled(cfg!(windows), egui::Button::new("Properties…"));
        if !cfg!(windows) {
            properties
                .clone()
                .on_disabled_hover_text("Properties is available in the Windows build.");
        }
        if properties.clicked() {
            match folder_tree::show_properties(path) {
                Ok(()) => (),
                Err(error) => {
                    self.operation_notice = Some(format!("Cannot open file properties: {error}"))
                }
            }
            ui.close();
        }
    }
    fn name_form(&mut self, ui: &mut egui::Ui) {
        let Some(mut form) = self.name_form.take() else {
            return;
        };
        let mut save = false;
        let mut cancel = false;
        ui.group(|ui| {
            match &form.op {
                NameOperation::NewFolder => {
                    ui.strong("New Folder");
                }
                NameOperation::NewText => {
                    ui.strong("New Text File");
                    ui.weak(".txt is added if missing");
                }
                NameOperation::NewHtml => {
                    ui.strong("New HTML File");
                    ui.weak(".html is added if missing");
                }
                NameOperation::Rename(source) => {
                    let is_folder =
                        std::fs::symlink_metadata(source).is_ok_and(|metadata| metadata.is_dir());
                    ui.strong(if is_folder {
                        "Rename Folder"
                    } else {
                        "Rename File"
                    });
                    ui.weak(source.display().to_string());
                }
            }
            ui.weak(format!("In {}", form.parent.display()));
            let field = ui.add(egui::TextEdit::singleline(&mut form.name).hint_text("Name"));
            save = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                save |= ui
                    .button(if matches!(&form.op, NameOperation::Rename(_)) {
                        "Rename"
                    } else {
                        "Create"
                    })
                    .clicked();
                cancel = ui.button("Cancel").clicked();
            });
            if let Some(err) = &form.error {
                ui.label(err);
            }
        });
        if cancel {
            return;
        }
        if !save {
            self.name_form = Some(form);
            return;
        }
        {
            if (self.pending_copy.is_some() || self.pending_delete.is_some())
                && matches!(&form.op, NameOperation::Rename(_))
            {
                form.error = Some("Wait for the file operation to finish.".into());
                self.name_form = Some(form);
                return;
            }
            let result = match &form.op {
                NameOperation::NewFolder => folder_tree::create_folder(&form.parent, &form.name),
                NameOperation::NewText => folder_tree::create_text_file(&form.parent, &form.name),
                NameOperation::NewHtml => folder_tree::create_html_file(&form.parent, &form.name),
                NameOperation::Rename(source) if self.path_is_protected(source) => {
                    Err(std::io::Error::other(
                        "Close open/loading documents and leave the current folder before renaming protected items.",
                    ))
                }
                NameOperation::Rename(source) => folder_tree::rename_entry(source, &form.name),
            };
            match result {
                Ok(new_path) => {
                    if let NameOperation::Rename(source) = &form.op {
                        let source = source.clone();
                        self.invalidate_path_cache(&source);
                        self.remap_folder_paths(&source, &new_path);
                    }
                    self.folder_rows.remove(&form.parent);
                }
                Err(err) => {
                    form.error = Some(format!("No change made: {err}"));
                    self.name_form = Some(form);
                }
            }
        }
    }
    fn move_form(&mut self, ui: &mut egui::Ui) {
        let Some(mut form) = self.move_form.take() else {
            return;
        };
        let mut submit = false;
        let mut cancel = false;
        ui.group(|ui| {
            ui.strong(format!("Move {} item(s)", form.sources.len()));
            let width = ui.available_width();
            let field = ui.add(
                egui::TextEdit::singleline(&mut form.destination)
                    .hint_text("Destination folder path")
                    .desired_width(width),
            );
            submit = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                submit |= ui.button("Move").clicked();
                cancel = ui.button("Cancel").clicked();
            });
            if let Some(error) = &form.error {
                ui.label(error);
            }
        });
        if cancel {
            return;
        }
        if !submit {
            self.move_form = Some(form);
            return;
        }
        if self.pending_copy.is_some() || self.pending_delete.is_some() {
            form.error = Some("Wait for the current file operation to finish.".to_owned());
            self.move_form = Some(form);
            return;
        }
        let Some(destination) = folder_path_from_input(&form.destination) else {
            form.error = Some("Enter an absolute destination folder path.".to_owned());
            self.move_form = Some(form);
            return;
        };
        if !std::fs::symlink_metadata(&destination).is_ok_and(|metadata| metadata.is_dir()) {
            form.error = Some("Destination must be an existing folder.".to_owned());
            self.move_form = Some(form);
            return;
        }
        self.copy_sources = form.sources;
        self.cut = true;
        self.start_copy(ui.ctx(), &destination);
    }
    fn shortcut_form(&mut self, ui: &mut egui::Ui) {
        let Some(mut form) = self.shortcut_form.take() else {
            return;
        };
        let mut submit = false;
        let mut cancel = false;
        ui.group(|ui| {
            ui.strong("New Shortcut");
            ui.weak(format!("In {}", form.parent.display()));
            let name = ui.add(
                egui::TextEdit::singleline(&mut form.name)
                    .hint_text("Shortcut name")
                    .desired_width(ui.available_width()),
            );
            let target = ui.add(
                egui::TextEdit::singleline(&mut form.target)
                    .hint_text("Target file or folder path")
                    .desired_width(ui.available_width()),
            );
            submit = (name.lost_focus() || target.lost_focus())
                && ui.input(|input| input.key_pressed(egui::Key::Enter));
            ui.horizontal(|ui| {
                submit |= ui.button("Create Shortcut").clicked();
                cancel = ui.button("Cancel").clicked();
            });
            if let Some(error) = &form.error {
                ui.label(error);
            }
        });
        if cancel {
            return;
        }
        if !submit {
            self.shortcut_form = Some(form);
            return;
        }
        let Some(target) = folder_path_from_input(&form.target) else {
            form.error = Some("Enter an absolute target file or folder path.".to_owned());
            self.shortcut_form = Some(form);
            return;
        };
        let result = folder_tree::create_shortcut(&form.parent, &form.name, &target);
        match result {
            Ok(_) => {
                self.folder_rows.remove(&form.parent);
            }
            Err(error) => {
                form.error = Some(format!("No shortcut created: {error}"));
                self.shortcut_form = Some(form);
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
        let Some(hit) = self.range_request.take() else {
            return;
        };
        let Some((selected, used_anchor)) =
            visible_file_range(visible, self.range_anchor.as_deref(), &hit)
        else {
            return;
        };
        self.selected_files = selected;
        if !used_anchor {
            self.range_anchor = Some(hit.clone());
        }
        self.range_end = Some(hit);
    }

    fn selection_keys(&mut self, ui: &egui::Ui, visible: &[PathBuf], focused: Option<&Path>) {
        let Some(focused) = focused else {
            return;
        };
        let key = ui.input_mut(|i| {
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::A) {
                Some(SelectionKey::All)
            } else if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
                Some(SelectionKey::Clear)
            } else if i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowUp) {
                Some(SelectionKey::Range(-1))
            } else if i.consume_key(egui::Modifiers::SHIFT, egui::Key::ArrowDown) {
                Some(SelectionKey::Range(1))
            } else {
                None
            }
        });
        if let Some(key) = key {
            self.apply_selection_key(visible, focused, key);
            ui.ctx().request_repaint();
        }
    }

    fn explorer_clipboard_keys(&mut self, ui: &egui::Ui, active: usize, focused: Option<&Path>) {
        if !cfg!(windows) || self.at_home || ui.ctx().egui_wants_keyboard_input() {
            return;
        }
        if self.pending_copy.is_some() || self.pending_delete.is_some() {
            return;
        }
        let excel_has_selection = self.documents.get(&active).is_some_and(|doc| {
            matches!(
                &doc.body,
                DocumentBody::Workbook(wb)
                    if wb.views.get(wb.active_sheet).is_some_and(|v| v.selection.is_some())
            )
        });
        let copy_targets: Vec<PathBuf> = if !self.selected_files.is_empty() {
            self.selected_files.iter().cloned().collect()
        } else if let Some(path) = focused {
            vec![path.to_owned()]
        } else if let Some(folder) = &self.selected_folder {
            vec![folder.clone()]
        } else {
            Vec::new()
        };
        let allow_copy = !copy_targets.is_empty() && (focused.is_some() || !excel_has_selection);
        if allow_copy && ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::C)) {
            self.stage_clipboard(copy_targets, false);
            return;
        }
        if allow_copy && ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::X)) {
            self.stage_clipboard(copy_targets, true);
            return;
        }
        let markup_wants_paste = self.markup.has_clipboard_image() && self.markup.tool.is_some();
        if !markup_wants_paste
            && self.has_paste_items()
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::V))
        {
            let destination = self
                .selected_folder
                .clone()
                .or_else(|| focused.and_then(|p| p.parent()).map(Path::to_path_buf))
                .or_else(|| {
                    self.selected_files
                        .iter()
                        .next()
                        .and_then(|p| p.parent())
                        .map(Path::to_path_buf)
                })
                .unwrap_or_else(|| self.folder.clone());
            self.paste_into(ui.ctx(), &destination);
        }
    }

    fn apply_selection_key(&mut self, visible: &[PathBuf], focused: &Path, key: SelectionKey) {
        if !visible.iter().any(|p| p.as_path() == focused) {
            return;
        }
        match key {
            SelectionKey::All => {
                self.selected_files = visible.iter().cloned().collect();
                self.range_anchor = Some(focused.to_owned());
                self.range_end = Some(focused.to_owned());
            }
            SelectionKey::Clear => self.clear_selection(),
            SelectionKey::Range(step) => {
                let row_index = |path: &Path| visible.iter().position(|p| p.as_path() == path);
                let at = self
                    .range_end
                    .as_deref()
                    .and_then(row_index)
                    .or_else(|| row_index(focused));
                if let Some(next) = at
                    .and_then(|index| index.checked_add_signed(step))
                    .and_then(|idx| visible.get(idx))
                {
                    if self.range_anchor.as_deref().and_then(row_index).is_none() {
                        self.range_anchor = Some(focused.to_owned());
                    }
                    self.range_request = Some(next.clone());
                    self.apply_range_request(visible);
                }
            }
        }
    }

    fn file_row(
        &mut self,
        ui: &mut egui::Ui,
        path: &Path,
        name: String,
        active: bool,
    ) -> (egui::Response, bool, bool) {
        let modifiers = ui.input(|x| x.modifiers);
        let fallback_color = self.theme.palette().secondary;
        let row = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                draw_file_type_icon(ui, path, fallback_color);
                ui.add(
                    egui::Button::selectable(active || self.selected_files.contains(path), name)
                        .sense(egui::Sense::click_and_drag()),
                )
            })
            .inner
            .on_hover_text(path.display().to_string());
        if cfg!(windows) {
            let sources = if self.selected_files.contains(path) {
                copy_targets(&self.selected_files, path)
            } else {
                vec![path.to_owned()]
            };
            row.dnd_set_drag_payload(sources);
        }
        if row.clicked() {
            row.request_focus();
        }
        if modifiers.ctrl {
            if row.clicked() {
                self.selected_files.insert(path.to_owned());
                self.range_anchor = Some(path.to_owned());
                self.range_end = Some(path.to_owned());
            }
            if row.secondary_clicked() {
                self.selected_files.remove(path);
            }
        } else if modifiers.shift && row.clicked() {
            self.range_request = Some(path.to_owned());
        }
        let open = row.clicked() && !modifiers.ctrl && !modifiers.shift;
        if row.double_clicked() && !modifiers.ctrl && !modifiers.shift {
            if let Err(error) = folder_tree::open_associated(path) {
                self.operation_notice = Some(format!("Cannot open {}: {error}", path.display()));
            }
        }
        if open {
            self.selected_files.clear();
            self.range_anchor = Some(path.to_owned());
            self.range_end = Some(path.to_owned());
        }
        (row, open, !modifiers.ctrl)
    }
    fn handle_drop(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        destination: &Path,
        drop_handled: &mut bool,
    ) {
        if !cfg!(windows) || *drop_handled {
            return;
        }
        let internal_hover = response.dnd_hover_payload::<Vec<PathBuf>>().is_some();
        let external_hover = response.contains_pointer()
            && ui.ctx().input(|input| !input.raw.hovered_files.is_empty());
        if internal_hover || external_hover {
            ui.painter().rect_stroke(
                response.rect,
                2.0,
                egui::Stroke::new(1.5, ui.visuals().selection.stroke.color),
                egui::StrokeKind::Inside,
            );
        }
        let internal = response.dnd_release_payload::<Vec<PathBuf>>();
        let sources = if let Some(sources) = internal {
            // Move by default when dragging between folders; hold Ctrl to copy.
            self.cut = !ui.ctx().input(|input| input.modifiers.ctrl);
            sources.as_ref().clone()
        } else if response.contains_pointer() {
            let sources = ui.ctx().input(|input| {
                input
                    .raw
                    .dropped_files
                    .iter()
                    .filter_map(|file| {
                        let path = file.path().to_path_buf();
                        (!path.as_os_str().is_empty()).then_some(path)
                    })
                    .collect::<Vec<_>>()
            });
            if sources.is_empty() {
                return;
            }
            // Copy by default when dropping from external apps; hold Shift to move.
            self.cut = ui.ctx().input(|input| input.modifiers.shift);
            sources
        } else {
            return;
        };
        if sources.is_empty() {
            return;
        }
        self.copy_sources = sources;
        self.start_copy(ui.ctx(), destination);
        *drop_handled = true;
    }
    fn tree(
        &mut self,
        ui: &mut egui::Ui,
        folder: &Path,
        active: &mut usize,
        q: &str,
        matches: Option<&folder_tree::SearchMatches>,
        depth: usize,
        visible: &mut Vec<PathBuf>,
        focused: &mut Option<PathBuf>,
        drop_handled: &mut bool,
    ) {
        if depth == 0 && !q.is_empty() && matches.is_none() {
            ui.weak("Searching current folder…");
            return;
        }
        if depth == 32 {
            ui.weak("Enter this folder's path to browse deeper.");
            return;
        }
        let rows = self
            .folder_rows
            .entry(folder.to_path_buf())
            .or_insert_with(|| folder_tree::children(folder).map_err(|e| e.to_string()))
            .clone();
        let rows = match rows {
            Ok(rows) => rows,
            Err(err) => {
                ui.weak("Folder cannot be listed — see status bar.");
                self.operation_notice = Some(format!("Cannot list folder: {err}"));
                return;
            }
        };
        let mut rows = rows;
        folder_tree::sort_entries(&mut rows, self.sort);
        let group_now = std::time::SystemTime::now();
        let mut last_group: Option<String> = None;
        let show_groups = self.sort.group_by != folder_tree::GroupBy::None;
        for entry in rows {
            if entry.hidden && !self.show_hidden {
                continue;
            }
            let path = entry.path.clone();
            if matches.is_some_and(|matches| !matches.visible.contains(&path)) {
                continue;
            }
            if entry.kind == Kind::File
                && self.hidden_extensions.contains(&file_extension_key(&path))
            {
                continue;
            }
            if show_groups {
                let (_, grp_label) =
                    folder_tree::entry_group(&entry, self.sort.group_by, group_now);
                if last_group.as_deref() != Some(grp_label.as_str()) {
                    if last_group.is_some() {
                        ui.add_space(4.0);
                    }
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(&grp_label)
                                .small()
                                .strong()
                                .color(self.theme.palette().secondary),
                        );
                    });
                    ui.separator();
                    last_group = Some(grp_label);
                }
            }
            if entry.kind == Kind::Folder {
                let selected = self.selected_folder.as_deref() == Some(path.as_path());
                let expand_for_search =
                    matches.is_some_and(|matches| matches.expanded.contains(&path));
                let id = egui::Id::new((self.tree_epoch, &path));
                let mut header = egui::collapsing_header::CollapsingState::load_with_default_open(
                    ui.ctx(),
                    id,
                    false,
                );
                if expand_for_search {
                    header.set_open(true);
                }
                let mut add_clicked = false;
                let mut folder_clicked = false;
                let mut folder_double_clicked = false;
                let mut label_resp = None;
                let header_row = ui.horizontal(|ui| {
                    ui.set_min_width(ui.available_width());
                    let (icon_r, toggle) =
                        ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::click());
                    let c = icon_r.center();
                    let stroke = ui.visuals().widgets.noninteractive.fg_stroke;
                    let fill = if header.is_open() {
                        Color32::from_rgb(235, 190, 90)
                    } else {
                        Color32::from_rgb(215, 170, 75)
                    };
                    let tab = egui::Rect::from_min_size(
                        egui::pos2(c.x - 6.5, c.y - 5.5),
                        egui::vec2(5.5, 2.5),
                    );
                    let body = egui::Rect::from_min_size(
                        egui::pos2(c.x - 6.5, c.y - 3.5),
                        egui::vec2(13.0, 9.0),
                    );
                    ui.painter().rect_filled(tab, 1.0, fill);
                    ui.painter().rect_filled(body, 1.5, fill);
                    ui.painter().rect_stroke(
                        body,
                        1.5,
                        egui::Stroke::new(0.8, stroke.color),
                        egui::StrokeKind::Inside,
                    );
                    if toggle.clicked() {
                        header.toggle(ui);
                    }
                    let label = ui.selectable_label(selected, entry.name.clone());
                    folder_clicked |= label.clicked();
                    folder_double_clicked |= label.double_clicked();
                    if cfg!(windows) {
                        label.dnd_set_drag_payload(vec![path.clone()]);
                    }
                    label_resp = Some(label);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let add = ui.menu_button("+", |ui| self.new_actions(ui, &path));
                        add_clicked |= add.response.clicked();
                    });
                    toggle
                });
                let toggle = header_row.inner;
                let response = header_row.response;
                header.show_body_indented(&response, ui, |ui| {
                    self.tree(
                        ui,
                        &path,
                        active,
                        q,
                        matches,
                        depth + 1,
                        visible,
                        focused,
                        drop_handled,
                    )
                });
                self.handle_drop(ui, &response, &path, drop_handled);
                if (toggle.clicked() || folder_clicked || response.clicked()) && !add_clicked {
                    self.selected_folder = Some(path.clone());
                    self.selected_files.clear();
                }
                if folder_double_clicked && !add_clicked {
                    if let Some(mut state) =
                        egui::collapsing_header::CollapsingState::load(ui.ctx(), id)
                    {
                        state.toggle(ui);
                        state.store(ui.ctx());
                    }
                }
                if let Some(label) = label_resp {
                    label
                        .on_hover_text(path.display().to_string())
                        .context_menu(|ui| self.folder_actions(ui, &path, true));
                }
                response
                    .on_hover_text(path.display().to_string())
                    .context_menu(|ui| self.folder_actions(ui, &path, true));
                continue;
            }
            if entry.kind == Kind::File && self.hidden_extensions.contains(&file_extension_key(&path))
            {
                continue;
            }
            let preview = (self.demo && entry.kind == Kind::File)
                .then(|| {
                    LABELS
                        .iter()
                        .position(|name| path == self.base.join("fixtures").join(name))
                })
                .flatten();
            if preview.is_none() && entry.kind == Kind::File {
                visible.push(path.clone());
            }
            ui.push_id(&path, |ui| {
                if let Some(i) = preview {
                    let row = ui.selectable_label(!self.tabs.is_empty() && *active == i, entry.name);
                    if row.clicked() && !ui.input(|x| x.modifiers.ctrl || x.modifiers.shift) {
                        self.open(active, i, false);
                    }
                    row.context_menu(|ui| {
                        if ui.button("View in New Tab").clicked() { self.open(active, i, true); ui.close(); }
                        ui.separator();
                        copy_path_action(ui, &path);
                    });
                } else if entry.kind == Kind::File {
                    let selected = self.documents.get(active).is_some_and(|d| d.path == path);
                    let (row, open_now, menu) = self.file_row(ui, &path, entry.name, selected);
                    if row.has_focus() { *focused = Some(path.clone()); }
                    if open_now {
                        self.open_builtin_file(ui.ctx(), active, &path, false);
                    }
                    if menu {
                        let is_pdf = PreviewKind::select(&path) == Some(PreviewKind::Pdf);
                        let is_audio = super::audio_preview::accepts(&path);
                        let has_viewer = super::text_preview::accepts(&path)
                            || PreviewKind::select(&path).is_some()
                            || is_audio
                            || super::audio_preview::accepts_video(&path);
                        row.context_menu(|ui| {
                            if has_viewer {
                                let label = if is_audio { "Play in New Tab" } else { "View in New Tab" };
                                if ui.button(label).clicked() {
                                    self.open_builtin_file(ui.ctx(), active, &path, true);
                                    ui.close();
                                }
                            }
                            if is_pdf && self.selected_files.len() > 1 && self.selected_files.iter().all(|p| PreviewKind::select(p) == Some(PreviewKind::Pdf)) {
                                if ui.button(format!("View Together ({} PDFs)", self.selected_files.len())).clicked() {
                                    let pdfs: Vec<PathBuf> = self.selected_files.iter().cloned().collect();
                                    for pdf in pdfs {
                                        self.open_raster(ui.ctx(), active, &pdf, PreviewKind::Pdf, true);
                                    }
                                    ui.close();
                                }
                            }
                            self.file_actions(ui, &path);
                        });
                    }
                } else {
                    ui.label(entry.name).on_hover_text("Listed only; preview is unavailable for this entry.")
                        .context_menu(|ui| copy_path_action(ui, &path));
                }
            });
        }
    }
    fn source_is_moving(&self, path: &Path) -> bool {
        self.pending_copy
            .as_ref()
            .is_some_and(|job| job.moving.iter().any(|source| source == path))
    }
    fn source_is_deleting(&self, path: &Path) -> bool {
        self.pending_delete
            .as_ref()
            .is_some_and(|job| job.sources.iter().any(|source| source == path))
    }
    fn open_text(&mut self, active: &mut usize, path: &Path, new_tab: bool) {
        if self.source_is_moving(path) {
            self.preview_error = Some("Wait for the file move to finish.".into());
            return;
        }
        if self.source_is_deleting(path) {
            self.preview_error = Some("Wait for the Recycle Bin operation to finish.".into());
            return;
        }
        self.discard_raster();
        self.preview_error = None;
        if let Some(id) = self
            .documents
            .iter()
            .find_map(|(id, d)| (d.path.as_path() == path).then_some(*id))
        {
            self.open(active, id, new_tab);
            return;
        }
        let body = match super::text_preview::read(path) {
            Ok(body) => body,
            Err(err) => {
                self.preview_error = Some(format!("Cannot preview {}: {err}", path.display()));
                return;
            }
        };
        let id = self.next_document;
        self.next_document += 1;
        self.documents.insert(
            id,
            Document {
                path: path.to_owned(),
                body: DocumentBody::Text(body),
            },
        );
        self.open(active, id, new_tab);
    }
    pub(super) fn title(&self, index: usize) -> String {
        if let Some(label) = LABELS.get(index) {
            return (*label).to_owned();
        }
        self.documents
            .get(&index)
            .and_then(|d| d.path.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Document".to_owned())
    }
    pub(super) fn text(&self, index: usize) -> Option<&str> {
        match &self.documents.get(&index)?.body {
            DocumentBody::Text(body) => Some(body),
            _ => None,
        }
    }
    pub(super) fn raster(&self, index: usize) -> Option<&egui::TextureHandle> {
        match &self.documents.get(&index)?.body {
            DocumentBody::Raster(_, texture, _) => Some(texture),
            _ => None,
        }
    }
    pub(super) fn has_workbook(&self, index: usize) -> bool {
        self.documents
            .get(&index)
            .is_some_and(|doc| matches!(&doc.body, DocumentBody::Workbook(_)))
    }
    pub(super) fn has_docx(&self, index: usize) -> bool {
        self.documents
            .get(&index)
            .is_some_and(|doc| matches!(&doc.body, DocumentBody::Docx(_)))
    }
    pub(super) fn workbook_pane(&mut self, ui: &mut egui::Ui, index: usize) -> bool {
        const ROW_HEADER: f32 = 48.0;
        let p = self.theme.palette();
        let Some(DocumentBody::Workbook(session)) = self
            .documents
            .get_mut(&index)
            .map(|document| &mut document.body)
        else {
            return false;
        };
        if session.workbook.sheets.is_empty() {
            ui.weak("Workbook has no visible worksheets.");
            return false;
        }

        let mut interacted = false;
        let selected_sheet = session.active_sheet.min(session.workbook.sheets.len() - 1);
        session.active_sheet = selected_sheet;
        let workbook_clipped = session.workbook.clipped;
        let (workbook, views) = (&session.workbook, &mut session.views);
        let sheet = &workbook.sheets[selected_sheet];
        let view = &mut views[selected_sheet];

        let (cell_addr, cell_preview) = if let Some(sel) = view.selection {
            let (r, c) = sel.anchor;
            let addr = format!("{}{}", spreadsheet_column_name(c), r + 1);
            let val = sheet.cell(r, c).replace('\n', " | ");
            (addr, val)
        } else {
            (String::new(), String::new())
        };
        egui::Frame::new()
            .fill(p.panel)
            .stroke(egui::Stroke::new(1.0, p.border))
            .inner_margin(egui::Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let addr_text = if cell_addr.is_empty() {
                        "--".to_owned()
                    } else {
                        cell_addr
                    };
                    ui.add_sized(
                        [54.0, 18.0],
                        egui::Label::new(RichText::new(addr_text).strong().color(p.primary)),
                    );
                    ui.separator();
                    ui.label(RichText::new("fx").italics().color(p.secondary));
                    ui.add(
                        egui::Label::new(RichText::new(cell_preview).color(p.primary)).truncate(),
                    );
                    if workbook_clipped || sheet.clipped {
                        ui.with_layout(
                            egui::Layout::right_to_left(egui::Align::Center),
                            |ui| {
                                ui.weak("Partial");
                            },
                        );
                    }
                });
            });

        let visible_rows: Vec<usize> = (0..sheet.rows.len())
            .filter(|row| !view.hidden_rows.contains(row))
            .filter(|row| {
                view.matching_rows
                    .as_ref()
                    .is_none_or(|matches| matches.binary_search(row).is_ok())
            })
            .filter(|&row| {
                view.column_filters.iter().all(|(&col, allowed)| {
                    allowed.contains(sheet.cell(row, col))
                })
            })
            .collect();
        let visible_columns: Vec<usize> = (0..sheet.columns)
            .filter(|column| !view.hidden_columns.contains(column))
            .collect();
        if ui.input(|input| input.modifiers.ctrl && input.key_pressed(egui::Key::C)) {
            if let Some(selection) = view.selection {
                if let Ok(text) = selection_tsv(sheet, selection) {
                    ui.ctx().copy_text(text);
                }
            }
        }
        let row_height = (23.0 * view.zoom).round();
        let column_widths: Vec<f32> = visible_columns
            .iter()
            .map(|column| {
                view.column_widths
                    .get(column)
                    .copied()
                    .unwrap_or(EXCEL_DEFAULT_COLUMN_WIDTH)
                    * view.zoom
            })
            .collect();
        let row_header = (ROW_HEADER * view.zoom).round();
        let grid_line = egui::Stroke::new(1.0, p.border);
        let font_id = egui::FontId::proportional((12.0 * view.zoom).clamp(9.0, 20.0));
        let header_font = egui::FontId::proportional((11.0 * view.zoom).clamp(8.5, 18.0));
        let sheet_bar_height = 28.0;
        let grid_height = (ui.available_height() - sheet_bar_height).max(80.0);
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), grid_height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                egui::ScrollArea::horizontal()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                        ui.set_min_width(row_header + column_widths.iter().sum::<f32>());
                        ui.horizontal(|ui| {
                            let (corner, _) = ui.allocate_exact_size(
                                egui::vec2(row_header, row_height),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(corner, 0.0, p.header);
                            ui.painter().rect_stroke(
                                corner,
                                0.0,
                                grid_line,
                                egui::StrokeKind::Inside,
                            );
                            for (&column, &column_width) in
                                visible_columns.iter().zip(&column_widths)
                            {
                                let label = spreadsheet_column_name(column);
                                let selected = view.selection.is_some_and(|range| {
                                    let (_, left, _, right) = range.bounds();
                                    (left..=right).contains(&column)
                                });
                                let (rect, resp) = ui.allocate_exact_size(
                                    egui::vec2(column_width, row_height),
                                    egui::Sense::click(),
                                );
                                let fill = if selected {
                                    p.selected
                                } else if resp.hovered() {
                                    p.hover
                                } else {
                                    p.header
                                };
                                ui.painter().rect_filled(rect, 0.0, fill);
                                ui.painter().rect_stroke(
                                    rect,
                                    0.0,
                                    grid_line,
                                    egui::StrokeKind::Inside,
                                );
                                ui.painter().with_clip_rect(rect).text(
                                    rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    &label,
                                    header_font.clone(),
                                    if selected { p.selected_text } else { p.primary },
                                );
                                if resp.clicked() {
                                    let last_row = sheet.rows.len().saturating_sub(1);
                                    view.selection =
                                        Some(CellRange::new((0, column), (last_row, column)));
                                    interacted = true;
                                }
                                let col_filtered = view.column_filters.contains_key(&column);
                                if col_filtered {
                                    ui.painter().circle_filled(
                                        egui::pos2(rect.right() - 7.0, rect.center().y),
                                        3.0,
                                        p.accent,
                                    );
                                }
                                resp.context_menu(|ui| {
                                    ui.strong(format!("Filter Column {label}"));
                                    ui.add(
                                        egui::TextEdit::singleline(&mut view.filter_search)
                                            .hint_text("Search values")
                                            .desired_width(150.0),
                                    );
                                    let mut unique: BTreeSet<String> = BTreeSet::new();
                                    for r in 0..sheet.rows.len() {
                                        unique.insert(sheet.cell(r, column).to_owned());
                                        if unique.len() >= 200 {
                                            break;
                                        }
                                    }
                                    ui.horizontal(|ui| {
                                        if ui.small_button("Select All").clicked() {
                                            view.column_filters.remove(&column);
                                        }
                                        if ui.small_button("Clear None").clicked() {
                                            view.column_filters.insert(column, BTreeSet::new());
                                        }
                                    });
                                    ui.separator();
                                    let q = view.filter_search.trim().to_lowercase();
                                    egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                                        for val in &unique {
                                            if !q.is_empty() && !val.to_lowercase().contains(&q) {
                                                continue;
                                            }
                                            let mut checked = view
                                                .column_filters
                                                .get(&column)
                                                .is_none_or(|set| set.contains(val));
                                            let display_val =
                                                if val.is_empty() { "(Blanks)" } else { val.as_str() };
                                            if ui.checkbox(&mut checked, display_val).changed() {
                                                let set = view
                                                    .column_filters
                                                    .entry(column)
                                                    .or_insert_with(|| unique.clone());
                                                if checked {
                                                    set.insert(val.clone());
                                                    if set.len() == unique.len() {
                                                        view.column_filters.remove(&column);
                                                    }
                                                } else {
                                                    set.remove(val);
                                                }
                                            }
                                        }
                                    });
                                    interacted = true;
                                });
                            }
                        });
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show_rows(ui, row_height, visible_rows.len(), |ui, row_range| {
                                ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                                let pointer_down = ui.input(|input| {
                                    input.pointer.button_down(egui::PointerButton::Primary)
                                });
                                for display_row in row_range {
                                    let row = visible_rows[display_row];
                                    let row_even = display_row % 2 == 1;
                                    let row_selected = view.selection.is_some_and(|range| {
                                        let (top, _, bottom, _) = range.bounds();
                                        (top..=bottom).contains(&row)
                                    });
                                    ui.horizontal(|ui| {
                                        let (hdr_rect, hdr_resp) = ui.allocate_exact_size(
                                            egui::vec2(row_header, row_height),
                                            egui::Sense::click(),
                                        );
                                        let hdr_fill = if row_selected {
                                            p.selected
                                        } else if hdr_resp.hovered() {
                                            p.hover
                                        } else {
                                            p.header
                                        };
                                        ui.painter().rect_filled(hdr_rect, 0.0, hdr_fill);
                                        ui.painter().rect_stroke(
                                            hdr_rect,
                                            0.0,
                                            grid_line,
                                            egui::StrokeKind::Inside,
                                        );
                                        ui.painter().with_clip_rect(hdr_rect).text(
                                            hdr_rect.center(),
                                            egui::Align2::CENTER_CENTER,
                                            (row + 1).to_string(),
                                            header_font.clone(),
                                            if row_selected {
                                                p.selected_text
                                            } else {
                                                p.secondary
                                            },
                                        );
                                        if hdr_resp.clicked() {
                                            let last_column = sheet.columns.saturating_sub(1);
                                            view.selection =
                                                Some(CellRange::new((row, 0), (row, last_column)));
                                            interacted = true;
                                        }
                                        for (vis_col_idx, (&column, &column_width)) in
                                            visible_columns.iter().zip(&column_widths).enumerate()
                                        {
                                            let value = sheet.cell(row, column);
                                            let selected = view
                                                .selection
                                                .is_some_and(|range| range.contains(row, column));
                                            let (cell_rect, response) = ui.allocate_exact_size(
                                                egui::vec2(column_width, row_height),
                                                egui::Sense::click_and_drag(),
                                            );
                                            let merge = sheet.merge_at(row, column);
                                            let is_merge_slave = merge.is_some_and(|(r0, c0, _, _)| {
                                                row != r0 || column != c0
                                            });
                                            let draw_rect = if let Some((r0, c0, r1, c1)) = merge {
                                                if row == r0 && column == c0 {
                                                    let mw: f32 = visible_columns[vis_col_idx..]
                                                        .iter()
                                                        .zip(&column_widths[vis_col_idx..])
                                                        .take_while(|&(&c, _)| c <= c1)
                                                        .map(|(_, &w)| w)
                                                        .sum();
                                                    let mr = visible_rows[display_row..]
                                                        .iter()
                                                        .take_while(|&&r| r <= r1)
                                                        .count()
                                                        .max(1) as f32
                                                        * row_height;
                                                    egui::Rect::from_min_size(
                                                        cell_rect.min,
                                                        egui::vec2(mw.max(column_width), mr),
                                                    )
                                                } else {
                                                    cell_rect
                                                }
                                            } else {
                                                cell_rect
                                            };
                                            if !is_merge_slave {
                                                let cell_fill = if selected {
                                                    p.selected
                                                } else if response.hovered() {
                                                    p.hover
                                                } else if row_even {
                                                    p.panel
                                                } else {
                                                    p.workspace
                                                };
                                                ui.painter().rect_filled(draw_rect, 0.0, cell_fill);
                                                ui.painter().rect_stroke(
                                                    draw_rect,
                                                    0.0,
                                                    if selected {
                                                        egui::Stroke::new(1.0, p.accent)
                                                    } else {
                                                        grid_line
                                                    },
                                                    egui::StrokeKind::Inside,
                                                );
                                            }
                                            if !is_merge_slave && !value.is_empty() {
                                                let text_rect =
                                                    draw_rect.shrink2(egui::vec2(6.0, 2.0));
                                                let numeric = value.trim().parse::<f64>().is_ok();
                                                let (pos, align) = if merge.is_some() && !numeric {
                                                    (
                                                        draw_rect.center(),
                                                        egui::Align2::CENTER_CENTER,
                                                    )
                                                } else if numeric {
                                                    (
                                                        egui::pos2(
                                                            text_rect.right(),
                                                            draw_rect.center().y,
                                                        ),
                                                        egui::Align2::RIGHT_CENTER,
                                                    )
                                                } else {
                                                    (
                                                        egui::pos2(
                                                            text_rect.left(),
                                                            cell_rect.center().y,
                                                        ),
                                                        egui::Align2::LEFT_CENTER,
                                                    )
                                                };
                                                ui.painter().with_clip_rect(text_rect).text(
                                                    pos,
                                                    align,
                                                    value,
                                                    font_id.clone(),
                                                    if selected {
                                                        p.selected_text
                                                    } else {
                                                        p.primary
                                                    },
                                                );
                                            }
                                            if response.drag_started() {
                                                let shift = ui.input(|input| input.modifiers.shift);
                                                let anchor = if shift {
                                                    view.selection
                                                        .map_or((row, column), |range| range.anchor)
                                                } else {
                                                    (row, column)
                                                };
                                                view.drag_anchor = Some(anchor);
                                                view.selection =
                                                    Some(CellRange::new(anchor, (row, column)));
                                                interacted = true;
                                            }
                                            if response.hovered() && pointer_down {
                                                if let Some(anchor) = view.drag_anchor {
                                                    view.selection =
                                                        Some(CellRange::new(anchor, (row, column)));
                                                    interacted = true;
                                                }
                                            }
                                            if response.clicked() {
                                                let shift = ui.input(|input| input.modifiers.shift);
                                                let anchor = if shift {
                                                    view.selection
                                                        .map_or((row, column), |range| range.anchor)
                                                } else {
                                                    (row, column)
                                                };
                                                view.selection =
                                                    Some(CellRange::new(anchor, (row, column)));
                                                interacted = true;
                                            }
                                        }
                                    });
                                }
                                if !pointer_down {
                                    view.drag_anchor = None;
                                }
                            });
                    });
            },
        );
        if visible_rows.is_empty() {
            ui.weak(if sheet.rows.is_empty() {
                "This worksheet has no populated rows."
            } else {
                "No rows match the filter or visibility settings."
            });
        }
        egui::Frame::new()
            .fill(p.docbar)
            .inner_margin(egui::Margin::symmetric(6, 3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let mut next_sheet = selected_sheet;
                    for (sheet_index, s) in session.workbook.sheets.iter().enumerate() {
                        if ui
                            .selectable_label(selected_sheet == sheet_index, &s.name)
                            .clicked()
                        {
                            next_sheet = sheet_index;
                            interacted = true;
                        }
                    }
                    session.active_sheet = next_sheet;
                });
            });
        interacted
    }
    fn excel_ribbon_controls(&mut self, ui: &mut egui::Ui, index: usize) {
        let p = self.theme.palette();
        let Some(DocumentBody::Workbook(session)) = self
            .documents
            .get_mut(&index)
            .map(|document| &mut document.body)
        else {
            return;
        };
        if session.workbook.sheets.is_empty() {
            return;
        }
        let selected_sheet = session.active_sheet.min(session.workbook.sheets.len() - 1);
        let sheet = &session.workbook.sheets[selected_sheet];
        let view = &mut session.views[selected_sheet];
        ribbon_group(ui, "FILTER", p, |ui| {
            let filter = ui.add(
                egui::TextEdit::singleline(&mut view.filter)
                    .desired_width(130.0)
                    .hint_text("Search sheet"),
            );
            if filter.changed() {
                let query = view.filter.to_lowercase();
                view.matching_rows = if query.is_empty() {
                    None
                } else {
                    Some(
                        sheet
                            .rows
                            .iter()
                            .enumerate()
                            .filter(|(_, row)| {
                                row.iter().any(|cell| cell.to_lowercase().contains(&query))
                            })
                            .map(|(row, _)| row)
                            .collect(),
                    )
                };
            }
            let active_col = view.selection.map(|s| s.bounds().1);
            if let Some(col) = active_col {
                let col_name = spreadsheet_column_name(col);
                let has_col_filter = view.column_filters.contains_key(&col);
                ui.menu_button(
                    if has_col_filter {
                        format!("Filter {col_name}*")
                    } else {
                        format!("Filter {col_name}")
                    },
                    |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut view.filter_search)
                                .hint_text("Search values")
                                .desired_width(150.0),
                        );
                        let mut unique: BTreeSet<String> = BTreeSet::new();
                        for r in 0..sheet.rows.len() {
                            unique.insert(sheet.cell(r, col).to_owned());
                            if unique.len() >= 200 {
                                break;
                            }
                        }
                        ui.horizontal(|ui| {
                            if ui.small_button("Select All").clicked() {
                                view.column_filters.remove(&col);
                            }
                            if ui.small_button("Clear None").clicked() {
                                view.column_filters.insert(col, BTreeSet::new());
                            }
                        });
                        ui.separator();
                        let q = view.filter_search.trim().to_lowercase();
                        egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                            for val in &unique {
                                if !q.is_empty() && !val.to_lowercase().contains(&q) {
                                    continue;
                                }
                                let mut checked = view
                                    .column_filters
                                    .get(&col)
                                    .is_none_or(|set| set.contains(val));
                                let display_val =
                                    if val.is_empty() { "(Blanks)" } else { val.as_str() };
                                if ui.checkbox(&mut checked, display_val).changed() {
                                    let set = view
                                        .column_filters
                                        .entry(col)
                                        .or_insert_with(|| unique.clone());
                                    if checked {
                                        set.insert(val.clone());
                                        if set.len() == unique.len() {
                                            view.column_filters.remove(&col);
                                        }
                                    } else {
                                        set.remove(val);
                                    }
                                }
                            }
                        });
                    },
                )
                .response
                .on_hover_text("Excel-style column value filter (or right-click column header)");
            }
            if (!view.filter.is_empty() || !view.column_filters.is_empty())
                && ui
                    .button("Clear")
                    .on_hover_text("Clear all sheet and column filters")
                    .clicked()
            {
                view.filter.clear();
                view.filter_search.clear();
                view.matching_rows = None;
                view.column_filters.clear();
            }
        });
        ribbon_group(ui, "CELLS & VIEW", p, |ui| {
            if ui
                .add_enabled(view.selection.is_some(), egui::Button::new("Copy"))
                .on_hover_text("Copy selected range (Ctrl+C)")
                .clicked()
            {
                if let Some(selection) = view.selection {
                    if let Ok(text) = selection_tsv(sheet, selection) {
                        ui.ctx().copy_text(text);
                    }
                }
            }
            let has_hidden_rows = !view.hidden_rows.is_empty();
            let row_toggle_label = if has_hidden_rows && view.selection.is_none() {
                "Unhide Rows"
            } else if has_hidden_rows {
                "Unhide Rows"
            } else {
                "Hide Rows"
            };
            if ui
                .add_enabled(
                    has_hidden_rows || view.selection.is_some(),
                    egui::Button::new(row_toggle_label),
                )
                .on_hover_text("Toggle Hide / Unhide rows")
                .clicked()
            {
                if has_hidden_rows {
                    view.hidden_rows.clear();
                } else if let Some(selection) = view.selection {
                    let (top, _, bottom, _) = selection.bounds();
                    view.hidden_rows.extend(top..=bottom);
                }
            }
            let has_hidden_cols = !view.hidden_columns.is_empty();
            let col_toggle_label = if has_hidden_cols {
                "Unhide Cols"
            } else {
                "Hide Cols"
            };
            if ui
                .add_enabled(
                    has_hidden_cols || view.selection.is_some(),
                    egui::Button::new(col_toggle_label),
                )
                .on_hover_text("Toggle Hide / Unhide columns")
                .clicked()
            {
                if has_hidden_cols {
                    view.hidden_columns.clear();
                } else if let Some(selection) = view.selection {
                    let (_, left, _, right) = selection.bounds();
                    view.hidden_columns.extend(left..=right);
                }
            }
            if ui
                .add_enabled(view.selection.is_some(), egui::Button::new("Auto-Fit"))
                .on_hover_text("Auto-fit selected column widths")
                .clicked()
            {
                if let Some((_, left, _, right)) = view.selection.map(CellRange::bounds) {
                    for column in left..=right {
                        view.column_widths
                            .insert(column, auto_fit_column_width(sheet, column));
                    }
                }
            }
        });
        ribbon_group(ui, "ZOOM", p, |ui| {
            if icon_button(
                ui,
                Glyph::ZoomOut,
                "Zoom out",
                false,
                egui::vec2(24.0, 22.0),
                p.selected,
                p.tab_indicator,
            )
            .clicked()
            {
                view.zoom = (view.zoom / 1.1).clamp(0.6, 2.0);
            }
            ui.label(format!("{:.0}%", view.zoom * 100.0));
            if icon_button(
                ui,
                Glyph::ZoomIn,
                "Zoom in",
                false,
                egui::vec2(24.0, 22.0),
                p.selected,
                p.tab_indicator,
            )
            .clicked()
            {
                view.zoom = (view.zoom * 1.1).clamp(0.6, 2.0);
            }
        });
    }
    fn docx_ribbon_controls(&mut self, ui: &mut egui::Ui, index: usize) {
        let p = self.theme.palette();
        let Some(DocumentBody::Docx(session)) = self
            .documents
            .get_mut(&index)
            .map(|document| &mut document.body)
        else {
            return;
        };
        let search = ui.add(
            egui::TextEdit::singleline(&mut session.search)
                .hint_text("Find in document...")
                .desired_width(180.0),
        );
        if search.changed() {
            let query = session.search.trim().to_lowercase();
            session.matching_paragraphs = if query.is_empty() {
                None
            } else {
                Some(
                    session
                        .document
                        .paragraphs
                        .iter()
                        .enumerate()
                        .filter(|(_, paragraph)| paragraph.to_lowercase().contains(&query))
                        .map(|(idx, _)| idx)
                        .collect(),
                )
            };
        }
        if !session.search.is_empty()
            && icon_button(
                ui,
                Glyph::Close,
                "Clear search",
                false,
                egui::vec2(22.0, 22.0),
                p.selected,
                p.tab_indicator,
            )
            .clicked()
        {
            session.search.clear();
            session.matching_paragraphs = None;
        }
        ui.separator();
        if icon_button(
            ui,
            Glyph::ZoomOut,
            "Zoom out",
            false,
            egui::vec2(24.0, 22.0),
            p.selected,
            p.tab_indicator,
        )
        .clicked()
        {
            session.zoom = (session.zoom / 1.1).clamp(0.7, 1.8);
        }
        if ui
            .small_button(format!("{:.0}%", session.zoom * 100.0))
            .on_hover_text("Reset zoom to 100%")
            .clicked()
        {
            session.zoom = 1.0;
        }
        if icon_button(
            ui,
            Glyph::ZoomIn,
            "Zoom in",
            false,
            egui::vec2(24.0, 22.0),
            p.selected,
            p.tab_indicator,
        )
        .clicked()
        {
            session.zoom = (session.zoom * 1.1).clamp(0.7, 1.8);
        }
        ui.separator();
        if icon_button(
            ui,
            Glyph::Copy,
            "Copy all text",
            false,
            egui::vec2(24.0, 22.0),
            p.selected,
            p.tab_indicator,
        )
        .clicked()
        {
            ui.ctx().copy_text(session.document.paragraphs.join("\n"));
        }
    }
    pub(super) fn docx_pane(&mut self, ui: &mut egui::Ui, index: usize) -> bool {
        const ROW_HEIGHT: f32 = 28.0;
        let Some(DocumentBody::Docx(session)) = self
            .documents
            .get_mut(&index)
            .map(|document| &mut document.body)
        else {
            return false;
        };
        let mut interacted = false;
        let matching = session.matching_paragraphs.as_deref();
        if let Some(matches) = matching {
            self.operation_notice = Some(format!("{} matching paragraph(s)", matches.len()));
        } else if self
            .operation_notice
            .as_deref()
            .is_some_and(|n| n.ends_with("matching paragraph(s)"))
        {
            self.operation_notice = None;
        }
        let clip_id = egui::Id::new(("docx-clip-notice", index));
        if session.document.clipped
            && matching.is_none()
            && !ui.data(|d| d.get_temp::<bool>(clip_id).unwrap_or(false))
        {
            self.operation_notice = Some("Preview truncated at the safe text limit.".to_owned());
            ui.data_mut(|d| d.insert_temp(clip_id, true));
        }
        let zoom = session.zoom;
        let p = self.theme.palette();
        let paper_bg = Color32::WHITE;
        let paper_ink = Color32::from_rgb(28, 32, 40);
        let paper_border = Color32::from_rgb(205, 212, 222);
        let table_header_bg = Color32::from_rgb(238, 242, 248);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let avail_w = ui.available_width();
                let doc_width = (avail_w - 32.0).min(800.0).max(240.0);
                let side_pad = ((avail_w - doc_width - 72.0) * 0.5).max(8.0);
                ui.horizontal(|ui| {
                    ui.add_space(side_pad);
                    egui::Frame::new()
                        .fill(paper_bg)
                        .stroke(egui::Stroke::new(1.0, paper_border))
                        .corner_radius(3.0)
                        .inner_margin(egui::Margin::symmetric(36, 28))
                        .show(ui, |ui| {
                            ui.set_width(doc_width);
                            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                            if let Some(matches) = matching {
                                for &idx in matches {
                                    let paragraph = &session.document.paragraphs[idx];
                                    if paragraph.is_empty() {
                                        continue;
                                    }
                                    let resp = ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(paragraph)
                                                .size(13.5 * zoom)
                                                .color(paper_ink)
                                                .background_color(Color32::from_rgb(255, 242, 168)),
                                        )
                                        .wrap()
                                        .selectable(true),
                                    );
                                    if resp.clicked() {
                                        interacted = true;
                                    }
                                    ui.add_space(5.0 * zoom);
                                }
                            } else {
                                for (b_idx, block) in session.document.blocks.iter().enumerate() {
                                    match block {
                                        super::docx_preview::DocBlock::Heading(lvl, text) => {
                                            let sz = match lvl {
                                                1 => 21.0,
                                                2 => 17.5,
                                                3 => 15.0,
                                                _ => 13.5,
                                            } * zoom;
                                            ui.add_space(6.0 * zoom);
                                            if ui
                                                .add(
                                                    egui::Label::new(
                                                        egui::RichText::new(text)
                                                            .size(sz)
                                                            .strong()
                                                            .color(paper_ink),
                                                    )
                                                    .wrap()
                                                    .selectable(true),
                                                )
                                                .clicked()
                                            {
                                                interacted = true;
                                            }
                                            ui.add_space(4.0 * zoom);
                                        }
                                        super::docx_preview::DocBlock::Paragraph {
                                            text,
                                            bold,
                                            italic,
                                            bullet,
                                        } => {
                                            if text.trim().is_empty() {
                                                ui.add_space(7.0 * zoom);
                                                continue;
                                            }
                                            let shown = if *bullet {
                                                format!("  •  {text}")
                                            } else {
                                                text.clone()
                                            };
                                            let mut rt = egui::RichText::new(shown)
                                                .size(13.0 * zoom)
                                                .color(paper_ink);
                                            if *bold {
                                                rt = rt.strong();
                                            }
                                            if *italic {
                                                rt = rt.italics();
                                            }
                                            if ui
                                                .add(egui::Label::new(rt).wrap().selectable(true))
                                                .clicked()
                                            {
                                                interacted = true;
                                            }
                                            ui.add_space(4.0 * zoom);
                                        }
                                        super::docx_preview::DocBlock::Image(img_idx) => {
                                            if let Some(img) = session.document.images.get(*img_idx)
                                            {
                                                if session.textures[*img_idx].is_none() {
                                                    let ci =
                                                        egui::ColorImage::from_rgba_unmultiplied(
                                                            [img.width, img.height],
                                                            &img.rgba,
                                                        );
                                                    session.textures[*img_idx] =
                                                        Some(ui.ctx().load_texture(
                                                            format!("docx-img-{index}-{img_idx}"),
                                                            ci,
                                                            egui::TextureOptions::LINEAR,
                                                        ));
                                                }
                                                if let Some(tex) = &session.textures[*img_idx] {
                                                    let max_w = (doc_width - 24.0).max(120.0);
                                                    let w = (img.width as f32 * zoom).min(max_w);
                                                    let h = w
                                                        * (img.height as f32
                                                            / img.width.max(1) as f32);
                                                    ui.add_space(6.0 * zoom);
                                                    ui.image((tex.id(), egui::vec2(w, h)));
                                                    ui.add_space(6.0 * zoom);
                                                }
                                            }
                                        }
                                        super::docx_preview::DocBlock::Table { col_widths, rows } => {
                                            let cols = if !col_widths.is_empty() {
                                                col_widths.len()
                                            } else {
                                                rows.iter()
                                                    .map(|r| r.iter().map(|c| c.span).sum::<usize>())
                                                    .max()
                                                    .unwrap_or(1)
                                                    .max(1)
                                            };
                                            let usable = (doc_width - 16.0).max(120.0);
                                            let widths: Vec<f32> = if col_widths.len() == cols {
                                                let sum: f32 =
                                                    col_widths.iter().sum::<f32>().max(1.0);
                                                col_widths
                                                    .iter()
                                                    .map(|&w| (w / sum * usable).max(24.0))
                                                    .collect()
                                            } else {
                                                vec![(usable / cols as f32).max(32.0); cols]
                                            };
                                            ui.add_space(6.0 * zoom);
                                            let cell_font =
                                                egui::FontId::proportional(12.0 * zoom);
                                            for (r_idx, r) in rows.iter().enumerate() {
                                                let mut col_cursor = 0_usize;
                                                let mut measured = Vec::with_capacity(r.len());
                                                let mut row_h = (22.0 * zoom).max(18.0);
                                                for cell in r {
                                                    let span = cell.span.max(1);
                                                    let cw: f32 = (col_cursor
                                                        ..(col_cursor + span).min(widths.len()))
                                                        .map(|ci| widths[ci])
                                                        .sum::<f32>()
                                                        .max(24.0);
                                                    col_cursor += span;
                                                    let bg = if let Some([cr, cg, cb]) = cell.fill {
                                                        Color32::from_rgb(cr, cg, cb)
                                                    } else if r_idx == 0 {
                                                        table_header_bg
                                                    } else {
                                                        paper_bg
                                                    };
                                                    let luma = 0.299 * f32::from(bg.r())
                                                        + 0.587 * f32::from(bg.g())
                                                        + 0.114 * f32::from(bg.b());
                                                    let fg = if luma < 125.0 {
                                                        Color32::WHITE
                                                    } else {
                                                        paper_ink
                                                    };
                                                    let galley = ui.painter().layout(
                                                        cell.text.clone(),
                                                        cell_font.clone(),
                                                        fg,
                                                        (cw - 12.0).max(12.0),
                                                    );
                                                    row_h = row_h.max(galley.size().y + 10.0);
                                                    measured.push((cw, bg, fg, galley));
                                                }
                                                let total_w: f32 =
                                                    measured.iter().map(|(w, ..)| *w).sum();
                                                let (row_rect, _) = ui.allocate_exact_size(
                                                    egui::vec2(total_w, row_h),
                                                    egui::Sense::hover(),
                                                );
                                                let mut x = row_rect.left();
                                                let painter = ui.painter();
                                                for (cw, bg, fg, galley) in measured {
                                                    let cell_rect = egui::Rect::from_min_size(
                                                        egui::pos2(x, row_rect.top()),
                                                        egui::vec2(cw, row_h),
                                                    );
                                                    painter.rect_filled(cell_rect, 0.0, bg);
                                                    painter.rect_stroke(
                                                        cell_rect,
                                                        0.0,
                                                        egui::Stroke::new(1.0, paper_border),
                                                        egui::StrokeKind::Inside,
                                                    );
                                                    painter
                                                        .with_clip_rect(cell_rect.shrink(4.0))
                                                        .galley(
                                                            cell_rect.left_top()
                                                                + egui::vec2(6.0, 5.0),
                                                            galley,
                                                            fg,
                                                        );
                                                    x += cw;
                                                }
                                            }
                                            ui.add_space(8.0 * zoom);
                                        }
                                    }
                                }
                            }
                            });
                        });
                });
            });
        if session.document.paragraphs.is_empty() {
            ui.weak("No readable text paragraphs found.");
        }
        interacted
    }
    pub(super) fn has_audio(&self, index: usize) -> bool {
        self.documents
            .get(&index)
            .is_some_and(|doc| matches!(&doc.body, DocumentBody::Audio(_)))
    }
    pub(super) fn has_video(&self, index: usize) -> bool {
        self.documents
            .get(&index)
            .is_some_and(|doc| matches!(&doc.body, DocumentBody::Video(_)))
    }
    pub(super) fn has_cad(&self, index: usize) -> bool {
        self.documents
            .get(&index)
            .is_some_and(|doc| matches!(&doc.body, DocumentBody::Cad(_)))
    }
    pub(super) fn cad_pane(&mut self, ui: &mut egui::Ui, index: usize) -> bool {
        let p = self.theme.palette();
        let Some(DocumentBody::Cad(session)) = self
            .documents
            .get_mut(&index)
            .map(|document| &mut document.body)
        else {
            return false;
        };
        if session.drawing.spaces.is_empty() {
            ui.weak("No drawable CAD spaces found.");
            return false;
        }
        let mut interacted = false;
        let space_idx = session.active_space.min(session.drawing.spaces.len() - 1);
        session.active_space = space_idx;
        let space = &session.drawing.spaces[space_idx];
        let (zoom, pan) = &mut session.views[space_idx];

        let bar_h = 28.0;
        let canvas_h = (ui.available_height() - bar_h).max(60.0);
        let available = egui::vec2(ui.available_width().max(1.0), canvas_h);
        let (rect, response) = ui.allocate_exact_size(available, egui::Sense::click_and_drag());
        let world_w = (space.max[0] - space.min[0]).max(1e-3);
        let world_h = (space.max[1] - space.min[1]).max(1e-3);
        let world_cx = (space.min[0] + space.max[0]) * 0.5;
        let world_cy = (space.min[1] + space.max[1]) * 0.5;
        let fit_scale = ((rect.width() * 0.92) / world_w).min((rect.height() * 0.92) / world_h);

        if response.hovered() {
            let (wheel, zoom_delta) = ui.input(|i| (i.smooth_scroll_delta.y, i.zoom_delta()));
            let factor = if (zoom_delta - 1.0).abs() > 1e-4 {
                zoom_delta
            } else if wheel.abs() > f32::EPSILON {
                (wheel * 0.0025).exp()
            } else {
                1.0
            };
            if (factor - 1.0).abs() > 1e-4 {
                let next_zoom = (*zoom * factor).clamp(0.05, 200.0);
                let actual = next_zoom / *zoom;
                if let Some(anchor) = ui.input(|i| i.pointer.hover_pos()) {
                    let delta_from_center = anchor - rect.center();
                    *pan = (*pan - delta_from_center) * actual + delta_from_center;
                }
                *zoom = next_zoom;
                interacted = true;
            }
        }
        if response.dragged_by(egui::PointerButton::Primary)
            || response.dragged_by(egui::PointerButton::Middle)
        {
            *pan += response.drag_motion();
            interacted = true;
        }
        if response.double_clicked() {
            *zoom = 1.0;
            *pan = egui::Vec2::ZERO;
            interacted = true;
        }

        let scale = fit_scale * *zoom;
        let center = rect.center() + *pan;
        let to_screen = |pt: [f32; 2]| -> egui::Pos2 {
            egui::pos2(
                center.x + (pt[0] - world_cx) * scale,
                center.y - (pt[1] - world_cy) * scale,
            )
        };
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 0.0, p.workspace);
        let bw = self.cad_bw;
        let light_mode = self.theme == Mode::Light;
        let map_color = |c: Color32| -> Color32 {
            if bw {
                if light_mode {
                    Color32::from_rgb(20, 24, 30)
                } else {
                    Color32::from_rgb(232, 238, 246)
                }
            } else if light_mode {
                if c.r() > 235 && c.g() > 235 && c.b() > 235 {
                    Color32::from_rgb(22, 26, 34)
                } else if c.r() > 220 && c.g() > 220 && c.b() < 90 {
                    // Darken bright yellow slightly on white paper so it remains legible.
                    Color32::from_rgb(185, 145, 0)
                } else if c.r() < 90 && c.g() > 220 && c.b() > 220 {
                    Color32::from_rgb(0, 155, 175)
                } else if c.r() < 90 && c.g() > 220 && c.b() < 90 {
                    Color32::from_rgb(0, 165, 65)
                } else {
                    c
                }
            } else {
                c
            }
        };
        let inv_scale = 1.0 / scale.max(1e-9);
        let vis_min_x = world_cx + (rect.left() - center.x) * inv_scale;
        let vis_max_x = world_cx + (rect.right() - center.x) * inv_scale;
        let vis_min_y = world_cy - (rect.bottom() - center.y) * inv_scale;
        let vis_max_y = world_cy - (rect.top() - center.y) * inv_scale;
        let mut drawn = 0_usize;
        const MAX_DRAWN_PER_FRAME: usize = 80_000;
        'chunks: for chunk in &space.chunks {
            if chunk.max[0] < vis_min_x
                || chunk.min[0] > vis_max_x
                || chunk.max[1] < vis_min_y
                || chunk.min[1] > vis_max_y
            {
                continue;
            }
            for &(a, b, color, dash) in &space.segments[chunk.start..chunk.start + chunk.len] {
                let sa = to_screen(a);
                let sb = to_screen(b);
                let min_x = sa.x.min(sb.x);
                let max_x = sa.x.max(sb.x);
                let min_y = sa.y.min(sb.y);
                let max_y = sa.y.max(sb.y);
                if max_x < rect.left()
                    || min_x > rect.right()
                    || max_y < rect.top()
                    || min_y > rect.bottom()
                {
                    continue;
                }
                let span_px = (max_x - min_x) + (max_y - min_y);
                if span_px < 0.75 {
                    continue;
                }
                let stroke = egui::Stroke::new(1.0, map_color(color));
                if dash > 0.0 && span_px >= 6.0 {
                    let dash_px = (dash * scale).clamp(2.5, 28.0);
                    if dash_px >= 2.5 && span_px > dash_px * 1.4 {
                        painter.add(egui::Shape::dashed_line(
                            &[sa, sb],
                            stroke,
                            dash_px,
                            (dash_px * 0.55).max(2.0),
                        ));
                    } else {
                        painter.line_segment([sa, sb], stroke);
                    }
                } else {
                    painter.line_segment([sa, sb], stroke);
                }
                drawn += 1;
                if drawn >= MAX_DRAWN_PER_FRAME {
                    break 'chunks;
                }
            }
        }
        for poly in &space.wipeouts {
            let pts: Vec<egui::Pos2> = poly.iter().map(|pt| to_screen(*pt)).collect();
            if pts.len() >= 3 {
                painter.add(egui::Shape::convex_polygon(
                    pts,
                    p.workspace,
                    egui::Stroke::NONE,
                ));
            }
        }
        for (pos, h, anchor, rot, text, color) in &space.texts {
            let px_h = *h * scale;
            if px_h < 1.5 {
                continue;
            }
            let px_h = px_h.min(512.0);
            let sp = to_screen(*pos);
            if !rect.expand(400.0).contains(sp) {
                continue;
            }
            let c = map_color(*color);
            let font = egui::FontId::proportional(px_h);
            let galley = painter.layout_no_wrap(text.clone(), font, c);
            let sz = galley.size();
            let ax = match anchor % 3 {
                1 => sz.x * 0.5,
                2 => sz.x,
                _ => 0.0,
            };
            let ay = match anchor / 3 {
                1 => sz.y * 0.5,
                2 => sz.y,
                _ => 0.0,
            };
            let (s, cs) = (-*rot).sin_cos();
            let draw_pos = egui::pos2(
                sp.x - (ax * cs - ay * s),
                sp.y - (ax * s + ay * cs),
            );
            painter.add(egui::epaint::TextShape::new(draw_pos, galley, c).with_angle(-*rot));
        }

        egui::Frame::new()
            .fill(p.docbar)
            .inner_margin(egui::Margin::symmetric(6, 3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let mut next = space_idx;
                    for (i, s) in session.drawing.spaces.iter().enumerate() {
                        if ui.selectable_label(space_idx == i, &s.name).clicked() {
                            next = i;
                            interacted = true;
                        }
                    }
                    session.active_space = next;
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(format!("{} segments", space.segments.len()));
                    });
                });
            });
        interacted
    }
    pub(super) fn audio_pane(&mut self, ui: &mut egui::Ui, index: usize) -> bool {
        let Some(DocumentBody::Audio(session)) = self
            .documents
            .get_mut(&index)
            .map(|document| &mut document.body)
        else {
            return false;
        };
        let p = self.theme.palette();
        let state = session.snapshot();
        if state.playing {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
        let mut interacted = false;
        let (drop_inner, dropped) = ui.dnd_drop_zone::<Vec<PathBuf>, _>(
            egui::Frame::new().inner_margin(egui::Margin::same(16)),
            |ui| {
                let track_name = session
                    .tracks
                    .get(state.current)
                    .and_then(|pt| pt.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "No track selected".into());

                egui::Frame::new()
                    .fill(p.panel)
                    .stroke(egui::Stroke::new(1.0, p.border))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::same(14))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (badge_rect, _) = ui.allocate_exact_size(
                                egui::vec2(44.0, 44.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(badge_rect, 8.0, p.accent);
                            let bc = badge_rect.center();
                            let note_c = Color32::WHITE;
                            ui.painter().circle_filled(
                                egui::pos2(bc.x - 4.0, bc.y + 5.0),
                                3.8,
                                note_c,
                            );
                            ui.painter().circle_filled(
                                egui::pos2(bc.x + 5.0, bc.y + 3.5),
                                3.8,
                                note_c,
                            );
                            ui.painter().line_segment(
                                [
                                    egui::pos2(bc.x - 0.8, bc.y + 5.0),
                                    egui::pos2(bc.x - 0.8, bc.y - 8.0),
                                ],
                                egui::Stroke::new(2.0, note_c),
                            );
                            ui.painter().line_segment(
                                [
                                    egui::pos2(bc.x + 8.2, bc.y + 3.5),
                                    egui::pos2(bc.x + 8.2, bc.y - 9.5),
                                ],
                                egui::Stroke::new(2.0, note_c),
                            );
                            ui.painter().line_segment(
                                [
                                    egui::pos2(bc.x - 0.8, bc.y - 8.0),
                                    egui::pos2(bc.x + 8.2, bc.y - 9.5),
                                ],
                                egui::Stroke::new(3.0, note_c),
                            );
                            ui.add_space(8.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(&track_name)
                                        .size(16.0)
                                        .strong()
                                        .color(p.primary),
                                );
                                let status_text = if state.error.is_some() {
                                    "Playback error"
                                } else if state.playing {
                                    "Playing"
                                } else {
                                    "Paused"
                                };
                                ui.label(
                                    RichText::new(format!(
                                        "Track {} of {}  •  {status_text}",
                                        state.current + 1,
                                        session.tracks.len()
                                    ))
                                    .size(12.0)
                                    .color(p.secondary),
                                );
                            });
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let dur = state.duration_secs.unwrap_or(0.0).max(0.0);
                            let frac = if dur > 0.01 {
                                (state.elapsed_secs / dur).clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            let time_text = if dur > 0.01 {
                                format!(
                                    "{} / {}",
                                    format_mmss(state.elapsed_secs),
                                    format_mmss(dur)
                                )
                            } else {
                                format_mmss(state.elapsed_secs)
                            };
                            ui.add(
                                egui::ProgressBar::new(frac)
                                    .desired_width((ui.available_width() - 90.0).max(80.0)),
                            );
                            ui.label(RichText::new(time_text).size(11.5).color(p.secondary));
                        });
                        if let Some(err) = &state.error {
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("Cannot decode: {err}"))
                                        .color(Color32::from_rgb(220, 110, 110)),
                                );
                                if let Some(current_path) = session.tracks.get(state.current) {
                                    if ui.button("Open in System Player").clicked() {
                                        let _ = folder_tree::open_associated(current_path);
                                        interacted = true;
                                    }
                                }
                            });
                        }
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(state.current > 0, egui::Button::new("Prev"))
                                .clicked()
                            {
                                session.play_index(state.current.saturating_sub(1));
                                interacted = true;
                            }
                            let play_label = if state.playing { "Pause" } else { "Play" };
                            let play_btn = egui::Button::new(
                                RichText::new(play_label).color(Color32::WHITE).strong(),
                            )
                            .fill(p.accent);
                            if ui.add(play_btn).clicked() {
                                session.toggle_pause();
                                interacted = true;
                            }
                            if ui.button("Stop").clicked() {
                                session.stop();
                                interacted = true;
                            }
                            if ui
                                .add_enabled(
                                    state.current + 1 < session.tracks.len(),
                                    egui::Button::new("Next"),
                                )
                                .clicked()
                            {
                                session.play_index(state.current + 1);
                                interacted = true;
                            }
                            ui.add_space(8.0);
                            let mut loop_on = state.loop_playlist;
                            if ui.toggle_value(&mut loop_on, "Loop").changed() {
                                session.set_loop(loop_on);
                                interacted = true;
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let mut vol = state.volume;
                                    ui.label(
                                        RichText::new(format!("{:.0}%", vol * 100.0))
                                            .size(11.5)
                                            .color(p.secondary),
                                    );
                                    if ui
                                        .add(
                                            egui::Slider::new(&mut vol, 0.0..=1.5)
                                                .show_value(false),
                                        )
                                        .changed()
                                    {
                                        session.set_volume(vol);
                                        interacted = true;
                                    }
                                    ui.label(RichText::new("Vol").size(12.0).color(p.secondary));
                                },
                            );
                        });
                    });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.strong(format!("Playlist ({})", session.tracks.len()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak("Drag audio files here to queue");
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (i, track) in session.tracks.iter().enumerate() {
                        let name = track
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| track.display().to_string());
                        let is_curr = i == state.current;
                        let clicked = ui
                            .horizontal(|ui| {
                                let (icon_r, _) = ui.allocate_exact_size(
                                    egui::vec2(16.0, 16.0),
                                    egui::Sense::hover(),
                                );
                                let ic = icon_r.center();
                                let col = if is_curr { p.accent } else { p.secondary };
                                if is_curr && state.playing {
                                    ui.painter().add(egui::Shape::convex_polygon(
                                        vec![
                                            egui::pos2(ic.x - 3.5, ic.y - 4.5),
                                            egui::pos2(ic.x - 3.5, ic.y + 4.5),
                                            egui::pos2(ic.x + 4.5, ic.y),
                                        ],
                                        col,
                                        egui::Stroke::NONE,
                                    ));
                                } else {
                                    ui.painter().circle_filled(
                                        egui::pos2(ic.x - 2.0, ic.y + 3.0),
                                        2.3,
                                        col,
                                    );
                                    ui.painter().line_segment(
                                        [
                                            egui::pos2(ic.x + 0.2, ic.y + 3.0),
                                            egui::pos2(ic.x + 0.2, ic.y - 4.5),
                                        ],
                                        egui::Stroke::new(1.5, col),
                                    );
                                    ui.painter().line_segment(
                                        [
                                            egui::pos2(ic.x + 0.2, ic.y - 4.5),
                                            egui::pos2(ic.x + 4.2, ic.y - 3.0),
                                        ],
                                        egui::Stroke::new(1.8, col),
                                    );
                                }
                                ui.selectable_label(is_curr, format!("{}. {name}", i + 1))
                                    .clicked()
                            })
                            .inner;
                        if clicked {
                            session.play_index(i);
                            interacted = true;
                        }
                    }
                });
            },
        );
        let drop_resp = &drop_inner.response;
        let hovered_external = drop_resp.contains_pointer()
            && ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
        if drop_resp.dnd_hover_payload::<Vec<PathBuf>>().is_some() || hovered_external {
            ui.painter().rect_stroke(
                drop_resp.rect,
                6.0,
                egui::Stroke::new(2.0, p.accent),
                egui::StrokeKind::Inside,
            );
        }
        if let Some(dropped) = dropped {
            let extra: Vec<PathBuf> = dropped
                .iter()
                .filter(|p| super::audio_preview::accepts(p))
                .cloned()
                .collect();
            if !extra.is_empty() {
                session.append_tracks(extra);
                interacted = true;
            }
        } else if drop_resp.contains_pointer() {
            let ext_paths: Vec<PathBuf> = ui.ctx().input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .map(|f| f.path().to_path_buf())
                    .filter(|p| super::audio_preview::accepts(p))
                    .collect()
            });
            if !ext_paths.is_empty() {
                session.append_tracks(ext_paths);
                interacted = true;
            }
        }
        interacted
    }
    pub(super) fn video_pane(&mut self, ui: &mut egui::Ui, index: usize) -> bool {
        let Some(DocumentBody::Video(session)) = self
            .documents
            .get_mut(&index)
            .map(|document| &mut document.body)
        else {
            return false;
        };
        let p = self.theme.palette();
        let state = session.snapshot();
        if state.playing {
            ui.ctx().request_repaint_after(Duration::from_millis(33));
        }
        if let Some(frame) = &state.frame {
            if state.frame_seq != session.last_seq {
                session.last_seq = state.frame_seq;
                let img = (**frame).clone();
                match &mut session.texture {
                    Some(tex) => tex.set(img, egui::TextureOptions::LINEAR),
                    None => {
                        session.texture = Some(ui.ctx().load_texture(
                            format!("video-{index}"),
                            img,
                            egui::TextureOptions::LINEAR,
                        ));
                    }
                }
            }
        }
        let mut interacted = false;
        let path = session.path.clone();
        ui.vertical(|ui| {
            egui::Frame::new()
                .fill(p.panel)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let play_label = if state.playing { "Pause" } else { "Play" };
                        if ui.button(play_label).clicked() {
                            session.toggle_pause();
                            interacted = true;
                        }
                        if ui.button("Stop").clicked() {
                            session.stop();
                            interacted = true;
                        }
                        if ui.button("Restart").clicked() {
                            session.restart();
                            interacted = true;
                        }
                        let dur = state.duration_secs.unwrap_or(0.0).max(0.0);
                        let frac = if dur > 0.01 {
                            (state.position_secs / dur).clamp(0.0, 1.0) as f32
                        } else {
                            0.0
                        };
                        let time_str = if dur > 0.01 {
                            format!(
                                "{} / {}",
                                format_mmss(state.position_secs as f32),
                                format_mmss(dur as f32)
                            )
                        } else {
                            format_mmss(state.position_secs as f32)
                        };
                        ui.add(
                            egui::ProgressBar::new(frac)
                                .desired_width((ui.available_width() - 290.0).max(70.0)),
                        );
                        ui.label(RichText::new(time_str).size(11.5).color(p.secondary));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("System Player").clicked() {
                                let _ = folder_tree::open_associated(&path);
                                interacted = true;
                            }
                            let mut vol = state.volume;
                            ui.label(
                                RichText::new(format!("{:.0}%", vol * 100.0))
                                    .size(11.5)
                                    .color(p.secondary),
                            );
                            if ui
                                .add(
                                    egui::Slider::new(&mut vol, 0.0..=1.5)
                                        .show_value(false),
                                )
                                .changed()
                            {
                                session.set_volume(vol);
                                interacted = true;
                            }
                            ui.label(RichText::new("Vol").size(11.5).color(p.secondary));
                        });
                    });
                });
            let avail = ui.available_size().max(egui::vec2(1.0, 1.0));
            let (rect, _) = ui.allocate_exact_size(avail, egui::Sense::hover());
            ui.painter().rect_filled(rect, 0.0, Color32::BLACK);
            if let Some(tex) = &session.texture {
                let sz = tex.size_vec2();
                let s = (rect.width() / sz.x.max(1.0)).min(rect.height() / sz.y.max(1.0));
                let draw_sz = sz * s;
                let draw_rect = egui::Rect::from_center_size(rect.center(), draw_sz);
                ui.painter().image(
                    tex.id(),
                    draw_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else if let Some(err) = &state.error {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("Cannot decode video: {err}"),
                    egui::FontId::proportional(14.0),
                    Color32::from_rgb(220, 120, 120),
                );
            } else {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Loading video...",
                    egui::FontId::proportional(14.0),
                    Color32::GRAY,
                );
            }
        });
        interacted
    }
    fn open_audio_playlist(&mut self, active: &mut usize, tracks: Vec<PathBuf>, new_tab: bool) {
        if tracks.is_empty() {
            return;
        }
        let primary = tracks[0].clone();
        if !new_tab && tracks.len() == 1 {
            if let Some(id) = self.documents.iter().find_map(|(id, d)| {
                (matches!(&d.body, DocumentBody::Audio(_)) && d.path == primary).then_some(*id)
            }) {
                self.open(active, id, false);
                return;
            }
        }
        let id = self.next_document;
        self.next_document += 1;
        let session = super::audio_preview::AudioSession::new(tracks);
        self.documents.insert(
            id,
            Document {
                path: primary,
                body: DocumentBody::Audio(session),
            },
        );
        self.open(active, id, new_tab);
    }
    fn open_video(&mut self, active: &mut usize, path: &Path, new_tab: bool) {
        if let Some(id) = self.documents.iter().find_map(|(id, d)| {
            (matches!(&d.body, DocumentBody::Video(_)) && d.path.as_path() == path).then_some(*id)
        }) {
            self.open(active, id, new_tab);
            return;
        }
        let id = self.next_document;
        self.next_document += 1;
        self.documents.insert(
            id,
            Document {
                path: path.to_owned(),
                body: DocumentBody::Video(super::audio_preview::VideoSession::new(path.to_owned())),
            },
        );
        self.open(active, id, new_tab);
    }
    pub(super) fn ifc(&self, index: usize) -> Option<&super::IfcView> {
        match &self.documents.get(&index)?.body {
            DocumentBody::Ifc(view) => Some(view),
            _ => None,
        }
    }
    pub(super) fn ifc_mut(&mut self, index: usize) -> Option<&mut super::IfcView> {
        match &mut self.documents.get_mut(&index)?.body {
            DocumentBody::Ifc(view) => Some(view),
            _ => None,
        }
    }
    fn kind(&self, index: usize) -> &'static str {
        match self.documents.get(&index).map(|doc| &doc.body) {
            Some(DocumentBody::Raster(kind, _, _)) => kind.label(),
            Some(DocumentBody::Text(_)) => "Text",
            Some(DocumentBody::Workbook(_)) => "Excel",
            Some(DocumentBody::Docx(_)) => "Word (DOCX)",
            Some(DocumentBody::Ifc(_)) => "IFC",
            Some(DocumentBody::Audio(_)) => "Audio",
            Some(DocumentBody::Video(_)) => "Video",
            Some(DocumentBody::Cad(_)) => "CAD (DWG/DXF)",
            None => TYPES.get(index).copied().unwrap_or("Document"),
        }
    }
    pub(super) fn needs_ifc_gpu(&self) -> bool {
        self.pending_raster
            .as_ref()
            .is_some_and(|job| !job.discarded && job.kind == PreviewKind::Ifc)
    }
    pub(super) fn report_preview_error(&mut self, message: String) {
        self.preview_error = Some(message);
    }
    fn discard_raster(&mut self) {
        if let Some(job) = &mut self.pending_raster {
            job.discarded = true;
        }
    }
    pub(super) fn activate(&mut self, active: &mut usize, index: usize) {
        if *active != index {
            self.discard_raster();
        }
        *active = index;
    }
    fn open_raster(
        &mut self,
        ctx: &egui::Context,
        active: &mut usize,
        path: &Path,
        kind: PreviewKind,
        new_tab: bool,
    ) {
        if self.source_is_moving(path) {
            self.preview_error = Some("Wait for the file move to finish.".into());
            return;
        }
        if self.source_is_deleting(path) {
            self.preview_error = Some("Wait for the Recycle Bin operation to finish.".into());
            return;
        }
        self.preview_error = None;
        if let Some(id) = self
            .documents
            .iter()
            .find_map(|(id, d)| (d.path.as_path() == path).then_some(*id))
        {
            self.open(active, id, new_tab);
            return;
        }
        self.start_raster(ctx, path, kind, RasterDestination::Open { new_tab });
    }
    pub(super) fn markup_page(&self, tab: usize) -> super::markup::Page {
        (tab, self.pdf_page(tab).map_or(0, |page| page.index))
    }
    fn pdf_page(&self, tab: usize) -> Option<PdfPage> {
        match &self.documents.get(&tab)?.body {
            DocumentBody::Raster(PreviewKind::Pdf, _, page) => *page,
            _ => None,
        }
    }
    fn next_pdf_request(&self, tab: usize, step: i32) -> Option<u32> {
        let page = self.pdf_page(tab)?;
        page.index
            .checked_add_signed(step)
            .filter(|&n| n < page.count)
    }
    pub(super) fn step_pdf_page(&mut self, ctx: &egui::Context, tab: usize, step: i32) {
        if let Some(index) = self.next_pdf_request(tab, step) {
            if let (Some(tex), Some(page)) = (
                self.pdf_page_cache.get(&(tab, index)).cloned(),
                self.pdf_page(tab),
            ) {
                if let Some(doc) = self.documents.get_mut(&tab) {
                    doc.body = DocumentBody::Raster(
                        PreviewKind::Pdf,
                        tex,
                        Some(PdfPage {
                            index,
                            count: page.count,
                        }),
                    );
                    let cont = self.pdf_continuous(tab);
                    if let Some(pan) = self.raster_pan.get_mut(&tab) {
                        pan.y = if cont {
                            if step > 0 { 1.0e6 } else { -1.0e6 }
                        } else {
                            0.0
                        };
                    }
                    return;
                }
            }
            if self.pending_raster.is_some() {
                return;
            }
            if let Some(path) = self.documents.get(&tab).map(|doc| doc.path.clone()) {
                self.start_raster(ctx, &path, PreviewKind::Pdf, RasterDestination::Page { tab, index });
                let cont = self.pdf_continuous(tab);
                if let Some(pan) = self.raster_pan.get_mut(&tab) {
                    pan.y = if cont {
                        if step > 0 { 1.0e6 } else { -1.0e6 }
                    } else {
                        0.0
                    };
                }
            }
        }
    }
    fn pdf_navigation(&mut self, ui: &mut egui::Ui, tab: usize) {
        let Some(page) = self.pdf_page(tab) else {
            return;
        };
        let mut go = None;
        let can_load = self.pending_raster.is_none();
        if ui
            .add_enabled(can_load && page.index > 0, egui::Button::new("|<"))
            .on_hover_text("First page (Home)")
            .clicked()
        {
            go = Some(0);
        }
        for (label, step) in [("Prev", -1), ("Next", 1)] {
            let dest = self.next_pdf_request(tab, step);
            if ui
                .add_enabled(dest.is_some() && can_load, egui::Button::new(label))
                .clicked()
            {
                go = dest;
            }
        }
        if ui
            .add_enabled(
                can_load && page.index + 1 < page.count,
                egui::Button::new(">|"),
            )
            .on_hover_text("Last page (End)")
            .clicked()
        {
            go = Some(page.count.saturating_sub(1));
        }
        if can_load {
            if ui.input(|i| i.key_pressed(egui::Key::PageDown)) {
                if let Some(dest) = self.next_pdf_request(tab, 1) {
                    go = Some(dest);
                }
            } else if ui.input(|i| i.key_pressed(egui::Key::PageUp)) {
                if let Some(dest) = self.next_pdf_request(tab, -1) {
                    go = Some(dest);
                }
            }
        }
        ui.label(format!("Page {} / {}", page.index + 1, page.count));
        let input_id = ui.id().with(("pdf-page-number", tab));
        let mut page_input = ui
            .data_mut(|data| data.get_temp::<String>(input_id))
            .unwrap_or_default();
        let field = ui.add_enabled(
            self.pending_raster.is_none(),
            egui::TextEdit::singleline(&mut page_input)
                .desired_width(54.0)
                .hint_text("Page"),
        );
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let target = pdf_page_number(&page_input, page.count);
        if !page_input.trim().is_empty() && target.is_none() {
            ui.weak(format!("Enter 1–{}", page.count));
        }
        let jump = ui
            .add_enabled(
                self.pending_raster.is_none() && target.is_some(),
                egui::Button::new("Go"),
            )
            .clicked();
        if (jump || enter) && self.pending_raster.is_none() {
            if let Some(index) = target {
                if index != page.index {
                    go = Some(index);
                }
                page_input.clear();
            }
        }
        ui.data_mut(|data| data.insert_temp(input_id, page_input));
        if let Some(index) = go {
            let path = self.documents[&tab].path.clone();
            self.start_raster(
                ui.ctx(),
                &path,
                PreviewKind::Pdf,
                RasterDestination::Page { tab, index },
            );
        }
    }
    fn start_raster(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        kind: PreviewKind,
        destination: RasterDestination,
    ) {
        self.start_raster_at_width(
            ctx,
            path,
            kind,
            destination,
            super::pdf_preview::INITIAL_RENDER_WIDTH,
        );
    }
    fn start_raster_at_width(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        kind: PreviewKind,
        destination: RasterDestination,
        pdf_width: u32,
    ) -> bool {
        // A discarded result does not free the process slot before the worker exits.
        if self.pending_raster.is_some() {
            self.preview_error =
                Some("One preview is still loading; retry after it finishes.".to_owned());
            return false;
        }
        self.preview_error = None;
        let index = match destination {
            RasterDestination::Open { .. } => 0,
            RasterDestination::Page { index, .. } | RasterDestination::Prefetch { index, .. } => {
                index
            }
        };
        let (tx, result) = mpsc::channel();
        let selected = path.to_owned();
        let repaint = ctx.clone();
        match std::thread::Builder::new()
            .name("cai-raster-preview".into())
            .spawn(move || {
                let _ = tx.send(kind.render(&selected, index, pdf_width));
                repaint.request_repaint();
            }) {
            Ok(_) => {
                self.pending_raster = Some(PendingRaster {
                    path: path.to_owned(),
                    kind,
                    destination,
                    pdf_width,
                    discarded: false,
                    result,
                });
                true
            }
            Err(err) => {
                self.preview_error = Some(format!("Cannot start preview: {err}"));
                false
            }
        }
    }
    pub(super) fn ensure_pdf_resolution(
        &mut self,
        ctx: &egui::Context,
        tab: usize,
        required_width: u32,
    ) {
        let Some(page) = self.pdf_page(tab) else {
            self.pdf_quality_since.remove(&tab);
            return;
        };
        let Some(current_width) = self
            .raster(tab)
            .map(|texture| texture.resolution_vec2().x.round() as u32)
        else {
            return;
        };
        let width = super::pdf_preview::render_width_for(required_width);
        let key = (tab, page.index);
        if width <= current_width || self.pdf_quality_failed.get(&key) == Some(&width) {
            self.pdf_quality_since.remove(&tab);
            return;
        }

        let now = Instant::now();
        let request = self
            .pdf_quality_since
            .entry(tab)
            .or_insert(PdfQualityRequest {
                page: page.index,
                width,
                since: now,
            });
        if request.page != page.index || request.width != width {
            *request = PdfQualityRequest {
                page: page.index,
                width,
                since: now,
            };
        }
        let elapsed = now.duration_since(request.since);
        let debounce = Duration::from_millis(180);
        if self.pending_raster.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
            return;
        }
        if elapsed < debounce {
            ctx.request_repaint_after(debounce - elapsed);
            return;
        }

        let path = self.documents[&tab].path.clone();
        if self.start_raster_at_width(
            ctx,
            &path,
            PreviewKind::Pdf,
            RasterDestination::Page {
                tab,
                index: page.index,
            },
            width,
        ) {
            self.pdf_quality_since.remove(&tab);
        } else {
            self.pdf_quality_since.remove(&tab);
            self.pdf_quality_failed.insert(key, width);
        }
    }
    fn poll_raster(
        &mut self,
        ctx: &egui::Context,
        active: &mut usize,
        gpu: Option<&super::td::Context>,
    ) {
        let Some(job) = self.pending_raster.as_ref() else {
            return;
        };
        let result = match job.result.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
                return;
            }
            Err(mpsc::TryRecvError::Disconnected) => Err("Preview worker disconnected".to_owned()),
        };
        let job = self
            .pending_raster
            .take()
            .expect("polled existing raster job");
        if job.discarded {
            return;
        }
        self.preview_error = None;
        let rendered = match result {
            Ok(image) => image,
            Err(err) => {
                if job.kind == PreviewKind::Pdf
                    && job.pdf_width > super::pdf_preview::INITIAL_RENDER_WIDTH
                {
                    if let RasterDestination::Page { tab, index } = job.destination {
                        self.pdf_quality_failed.insert((tab, index), job.pdf_width);
                    }
                }
                self.preview_error = Some(format!("Cannot preview {}: {err}", job.path.display()));
                return;
            }
        };
        let rendered_width = match &rendered {
            Decoded::Raster(image) => Some(image.image.width()),
            _ => None,
        };
        // Validate the destination before allocating or mutating a view.
        let is_prefetch = matches!(job.destination, RasterDestination::Prefetch { .. });
        let (id, index) = match job.destination {
            RasterDestination::Open { .. } => (self.next_document, 0),
            RasterDestination::Page { tab, index } | RasterDestination::Prefetch { tab, index }
                if *active == tab
                    && self
                        .documents
                        .get(&tab)
                        .is_some_and(|doc| doc.path == job.path) =>
            {
                (tab, index)
            }
            RasterDestination::Page { .. } | RasterDestination::Prefetch { .. } => return,
        };
        let body = match rendered {
            Decoded::Workbook(workbook)
                if job.kind == PreviewKind::Xlsx
                    && matches!(job.destination, RasterDestination::Open { .. }) =>
            {
                DocumentBody::Workbook(ExcelSession::new(workbook))
            }
            Decoded::Docx(document)
                if job.kind == PreviewKind::Docx
                    && matches!(job.destination, RasterDestination::Open { .. }) =>
            {
                DocumentBody::Docx(DocxSession::new(document))
            }
            Decoded::Ifc(scene)
                if job.kind == PreviewKind::Ifc
                    && matches!(job.destination, RasterDestination::Open { .. }) =>
            {
                let Some(gpu) = gpu else {
                    self.preview_error = Some("No viewport available for IFC".into());
                    return;
                };
                match super::IfcView::new(gpu, scene) {
                    Ok(view) => DocumentBody::Ifc(view),
                    Err(err) => {
                        self.preview_error = Some(format!("Cannot create IFC viewport: {err}"));
                        return;
                    }
                }
            }
            Decoded::Cad(drawing)
                if job.kind == PreviewKind::Dwg
                    && matches!(job.destination, RasterDestination::Open { .. }) =>
            {
                DocumentBody::Cad(CadSession::new(drawing))
            }
            Decoded::Raster(rendered) => {
                let page = match rendered.pages {
                    Some(count) if job.kind == PreviewKind::Pdf && index < count => {
                        Some(PdfPage { index, count })
                    }
                    None if job.kind == PreviewKind::Image => None,
                    _ => {
                        self.preview_error = Some("Invalid raster page metadata".into());
                        return;
                    }
                };
                let image = rendered.image;
                let size = [image.width() as usize, image.height() as usize];
                self.raster_cpu_images
                    .insert((id, index), Arc::new(image.clone()));
                let texture = ctx.load_texture(
                    format!("raster-preview-{id}-{index}"),
                    egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()),
                    egui::TextureOptions::LINEAR,
                );
                if job.kind == PreviewKind::Pdf {
                    self.pdf_page_cache.insert((id, index), texture.clone());
                }
                DocumentBody::Raster(job.kind, texture, page)
            }
            _ => {
                self.preview_error = Some("Unexpected preview format".into());
                return;
            }
        };
        if let RasterDestination::Page { tab, index } = job.destination {
            let key = (tab, index);
            if job.kind == PreviewKind::Pdf
                && rendered_width.is_some_and(|width| width < job.pdf_width)
            {
                self.pdf_quality_failed.insert(key, job.pdf_width);
            } else {
                self.pdf_quality_failed.remove(&key);
            }
        }
        if is_prefetch {
            return;
        }
        self.documents.insert(
            id,
            Document {
                path: job.path,
                body,
            },
        );
        if let RasterDestination::Open { new_tab } = job.destination {
            self.next_document += 1;
            self.open(active, id, new_tab);
        }
    }
    fn favorite(&mut self, folder: PathBuf) {
        if !self.favorite_paths.contains(&folder) {
            self.favorite_paths.push(folder);
        }
    }
    fn pin_folder(&mut self, root: PathBuf) {
        if self.pin.as_ref().is_some_and(|pin| pin.root == root) {
            return;
        }
        let entries = match folder_tree::children(&root) {
            Ok(entries) => entries,
            Err(error) => {
                self.folder_error = Some(format!("Cannot pin {}: {error}", root.display()));
                return;
            }
        };
        if self.pin.is_none() {
            self.pin = Some(PinState {
                root: root.clone(),
                restore_folder: self.folder.clone(),
                restore_home: self.at_home,
                restore_selected_folder: self.selected_folder.clone(),
                restore_selection: self.selected_files.clone(),
                restore_anchor: self.range_anchor.clone(),
                restore_end: self.range_end.clone(),
                restore_request: self.range_request.clone(),
            });
        } else if let Some(pin) = &mut self.pin {
            pin.root = root.clone();
        }
        self.folder = root.clone();
        self.at_home = false;
        self.selected_folder = Some(root.clone());
        self.folder_text = root.to_string_lossy().into_owned();
        self.folder_rows.insert(root, Ok(entries));
        self.folder_error = None;
        self.name_form = None;
        self.clear_selection();
    }
    fn unpin_folder(&mut self) {
        let Some(pin) = self.pin.take() else {
            return;
        };
        self.folder = pin.restore_folder;
        self.at_home = pin.restore_home;
        self.selected_folder = pin.restore_selected_folder;
        if self.at_home {
            self.folder_text = "This PC".to_owned();
            self.folder_error = None;
        } else {
            self.folder_text = self.folder.to_string_lossy().into_owned();
            match folder_tree::children(&self.folder) {
                Ok(entries) => {
                    self.folder_rows.insert(self.folder.clone(), Ok(entries));
                    self.folder_error = None;
                }
                Err(error) => {
                    self.folder_error =
                        Some(format!("Cannot restore {}: {error}", self.folder.display()))
                }
            }
        }
        self.selected_files = pin.restore_selection;
        self.range_anchor = pin.restore_anchor;
        self.range_end = pin.restore_end;
        self.range_request = pin.restore_request;
        self.name_form = None;
    }
    pub(super) fn raster_zoom(&self, index: usize) -> f32 {
        self.raster_zoom.get(&index).copied().unwrap_or(1.0)
    }
    pub(super) fn raster_fit(&self, index: usize) -> RasterFit {
        self.raster_fit.get(&index).copied().unwrap_or_default()
    }
    pub(super) fn raster_pan(&self, index: usize) -> egui::Vec2 {
        self.raster_pan
            .get(&index)
            .copied()
            .unwrap_or(egui::Vec2::ZERO)
    }
    pub(super) fn set_raster_view(&mut self, index: usize, zoom: f32, pan: egui::Vec2) {
        self.raster_zoom.insert(index, zoom.clamp(0.25, 4.0));
        self.raster_pan.insert(index, pan);
    }
    fn fit_page(&mut self, index: usize) {
        self.raster_fit.remove(&index);
        self.raster_zoom.remove(&index);
        self.raster_pan.remove(&index);
        self.pdf_quality_since.remove(&index);
    }
    fn fit_width(&mut self, index: usize) {
        self.raster_fit.insert(index, RasterFit::Width);
        self.raster_zoom.remove(&index);
        self.raster_pan.remove(&index);
    }
    fn change_zoom(&mut self, index: usize, factor: Option<f32>) {
        if let Some(factor) = factor {
            let zoom = (self.raster_zoom(index) * factor).clamp(0.25, 4.0);
            let pan = self.raster_pan(index) * (zoom / self.raster_zoom(index));
            self.raster_zoom.insert(index, zoom);
            self.raster_pan.insert(index, pan);
        } else {
            self.fit_page(index);
        }
    }
    pub(super) fn pdf_continuous(&self, index: usize) -> bool {
        self.pdf_continuous.get(&index).copied().unwrap_or(true)
    }
    pub(super) fn pdf_prev_page_descriptor(
        &mut self,
        ctx: &egui::Context,
        tab: usize,
    ) -> Option<(egui::TextureId, egui::Vec2)> {
        let page = self.pdf_page(tab)?;
        if page.index == 0 {
            return None;
        }
        let prev = page.index - 1;
        if let Some(tex) = self.pdf_page_cache.get(&(tab, prev)) {
            return Some((tex.id(), tex.resolution_vec2()));
        }
        if self.pending_raster.is_none() {
            if let Some(path) = self.documents.get(&tab).map(|d| d.path.clone()) {
                let _ = self.start_raster_at_width(
                    ctx,
                    &path,
                    PreviewKind::Pdf,
                    RasterDestination::Prefetch { tab, index: prev },
                    super::pdf_preview::INITIAL_RENDER_WIDTH,
                );
            }
        }
        None
    }
    pub(super) fn pdf_next_page_descriptor(
        &mut self,
        ctx: &egui::Context,
        tab: usize,
    ) -> Option<(egui::TextureId, egui::Vec2)> {
        let page = self.pdf_page(tab)?;
        let next = page.index + 1;
        if next >= page.count {
            return None;
        }
        if let Some(tex) = self.pdf_page_cache.get(&(tab, next)) {
            return Some((tex.id(), tex.resolution_vec2()));
        }
        if self.pending_raster.is_none() {
            if let Some(path) = self.documents.get(&tab).map(|d| d.path.clone()) {
                let _ = self.start_raster_at_width(
                    ctx,
                    &path,
                    PreviewKind::Pdf,
                    RasterDestination::Prefetch { tab, index: next },
                    super::pdf_preview::INITIAL_RENDER_WIDTH,
                );
            }
        }
        None
    }
    pub(super) fn raster_context_menu(
        &mut self,
        ui: &mut egui::Ui,
        index: usize,
        page: super::markup::Page,
    ) {
        if ui.button("Fit Page").clicked() {
            self.fit_page(index);
            ui.close();
        }
        if ui.button("Fit Width").clicked() {
            self.fit_width(index);
            ui.close();
        }
        if ui.button("Zoom +").clicked() {
            self.change_zoom(index, Some(1.2));
            ui.close();
        }
        if ui.button("Zoom −").clicked() {
            self.change_zoom(index, Some(1.0 / 1.2));
            ui.close();
        }
        ui.separator();
        if ui.button("Rotate Left 90°").clicked() {
            let next = (self.raster_quarter_turns(index) + 3) % 4;
            if next == 0 {
                self.raster_turns.remove(&index);
            } else {
                self.raster_turns.insert(index, next);
            }
            ui.close();
        }
        if ui.button("Rotate Right 90°").clicked() {
            let next = (self.raster_quarter_turns(index) + 1) % 4;
            if next == 0 {
                self.raster_turns.remove(&index);
            } else {
                self.raster_turns.insert(index, next);
            }
            ui.close();
        }
        ui.separator();
        if ui.button("Screenshot Region").clicked() {
            self.markup.tool = Some(super::markup::Tool::Screenshot);
            ui.close();
        }
        if ui
            .add_enabled(
                self.markup.has_clipboard_image(),
                egui::Button::new("Paste Screenshot"),
            )
            .clicked()
        {
            self.markup.paste_clipboard_image(page);
            ui.close();
        }
        ui.separator();
        let mode_label = if self.left_pan {
            "Left-Drag: Switch to Select"
        } else {
            "Left-Drag: Switch to Pan"
        };
        if ui.button(mode_label).clicked() {
            self.left_pan = !self.left_pan;
            if self.left_pan {
                if self.markup.tool == Some(super::markup::Tool::Select) {
                    self.markup.tool = None;
                }
            } else {
                self.markup.tool = Some(super::markup::Tool::Select);
            }
            ui.close();
        }
    }
    pub(super) fn seed_raster_cpu_image(
        &mut self,
        page: super::markup::Page,
        image: image::RgbaImage,
    ) {
        self.raster_cpu_images.insert(page, Arc::new(image));
    }
    pub(super) fn document_path(&self, index: usize) -> Option<&Path> {
        self.documents.get(&index).map(|d| d.path.as_path())
    }
    pub(super) fn is_html(&self, index: usize) -> bool {
        self.documents.get(&index).is_some_and(|d| {
            d.path
                .extension()
                .and_then(|s| s.to_str())
                .is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm")
                })
        })
    }
    pub(super) fn html_code_mode(&self, index: usize) -> bool {
        self.html_code_mode.get(&index).copied().unwrap_or(false)
    }
    pub(super) fn html_rendered_blocks(&self, index: usize) -> Option<Vec<(u8, String)>> {
        // Returns (kind, text): 1..=4 = Heading, 0 = Paragraph, 5 = Bullet, 6 = Code, 7 = Rule
        let raw = self.text(index)?;
        let mut blocks: Vec<(u8, String)> = Vec::new();
        let mut cur = String::new();
        let mut cur_kind = 0_u8;
        let mut in_tag = false;
        let mut tag_buf = String::new();
        let mut skip_block = false;
        let mut in_pre = false;
        let lower = raw.to_ascii_lowercase();
        let bytes = raw.as_bytes();
        let flush = |blocks: &mut Vec<(u8, String)>, cur: &mut String, kind: u8| {
            let decoded = cur
                .replace("&nbsp;", " ")
                .replace("&amp;", "&")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&#39;", "'");
            let trimmed = decoded.trim();
            if !trimmed.is_empty() {
                blocks.push((kind, trimmed.to_owned()));
            }
            cur.clear();
        };
        let mut i = 0;
        while i < bytes.len() {
            if !in_tag && lower[i..].starts_with("<script") {
                skip_block = true;
                in_tag = true;
                tag_buf.clear();
            } else if !in_tag && lower[i..].starts_with("<style") {
                skip_block = true;
                in_tag = true;
                tag_buf.clear();
            } else if skip_block && lower[i..].starts_with("</script>") {
                skip_block = false;
                i += 9;
                continue;
            } else if skip_block && lower[i..].starts_with("</style>") {
                skip_block = false;
                i += 8;
                continue;
            }
            let ch = raw[i..].chars().next()?;
            if ch == '<' {
                in_tag = true;
                tag_buf.clear();
            } else if ch == '>' {
                in_tag = false;
                if !skip_block {
                    let t = tag_buf.trim().to_ascii_lowercase();
                    let name = t.split_whitespace().next().unwrap_or("");
                    match name {
                        "h1" => {
                            flush(&mut blocks, &mut cur, cur_kind);
                            cur_kind = 1;
                        }
                        "h2" => {
                            flush(&mut blocks, &mut cur, cur_kind);
                            cur_kind = 2;
                        }
                        "h3" => {
                            flush(&mut blocks, &mut cur, cur_kind);
                            cur_kind = 3;
                        }
                        "h4" | "h5" | "h6" => {
                            flush(&mut blocks, &mut cur, cur_kind);
                            cur_kind = 4;
                        }
                        "li" => {
                            flush(&mut blocks, &mut cur, cur_kind);
                            cur_kind = 5;
                        }
                        "pre" => {
                            flush(&mut blocks, &mut cur, cur_kind);
                            in_pre = true;
                            cur_kind = 6;
                        }
                        "/pre" => {
                            flush(&mut blocks, &mut cur, cur_kind);
                            in_pre = false;
                            cur_kind = 0;
                        }
                        "hr" | "hr/" => {
                            flush(&mut blocks, &mut cur, cur_kind);
                            blocks.push((7, String::new()));
                            cur_kind = 0;
                        }
                        "br" | "br/" => cur.push('\n'),
                        "p" | "div" | "tr" | "/p" | "/div" | "/tr" | "/li" | "/h1" | "/h2"
                        | "/h3" | "/h4" | "/h5" | "/h6" => {
                            flush(&mut blocks, &mut cur, cur_kind);
                            cur_kind = 0;
                        }
                        "td" | "th" => cur.push_str("  |  "),
                        _ => {
                            if !cur.ends_with(' ') && !cur.ends_with('\n') && !cur.is_empty() {
                                cur.push(' ');
                            }
                        }
                    }
                }
            } else if in_tag {
                if tag_buf.len() < 32 {
                    tag_buf.push(ch);
                }
            } else if !skip_block {
                if !in_pre && (ch == '\r' || ch == '\n') {
                    if !cur.ends_with(' ') && !cur.is_empty() {
                        cur.push(' ');
                    }
                } else {
                    cur.push(ch);
                }
            }
            i += ch.len_utf8();
        }
        flush(&mut blocks, &mut cur, cur_kind);
        Some(blocks)
    }
    pub(super) fn capture_raster_region(
        &mut self,
        ctx: &egui::Context,
        page: super::markup::Page,
        source_rect: egui::Rect,
    ) {
        let Some(img) = self.raster_cpu_images.get(&page) else {
            return;
        };
        let w = img.width();
        let h = img.height();
        if w == 0 || h == 0 {
            return;
        }
        let x0 = ((source_rect.min.x.clamp(0.0, 1.0) * w as f32).floor() as u32).min(w - 1);
        let y0 = ((source_rect.min.y.clamp(0.0, 1.0) * h as f32).floor() as u32).min(h - 1);
        let x1 = ((source_rect.max.x.clamp(0.0, 1.0) * w as f32).ceil() as u32).clamp(x0 + 1, w);
        let y1 = ((source_rect.max.y.clamp(0.0, 1.0) * h as f32).ceil() as u32).clamp(y0 + 1, h);
        let cw = (x1 - x0) as usize;
        let ch = (y1 - y0) as usize;
        let mut rgba = Vec::with_capacity(cw * ch * 4);
        for y in y0..y1 {
            for x in x0..x1 {
                rgba.extend_from_slice(&img.get_pixel(x, y).0);
            }
        }
        let color_img = egui::ColorImage::from_rgba_unmultiplied([cw, ch], &rgba);
        self.markup.set_clipboard_image(ctx, color_img);
    }
    pub(super) fn raster_quarter_turns(&self, index: usize) -> u8 {
        self.raster_turns.get(&index).copied().unwrap_or(0)
    }

    pub(super) fn comparison(&self, primary: usize) -> Option<Comparison> {
        self.comparisons.get(&primary).copied()
    }
    pub(super) fn set_comparison(&mut self, primary: usize, compare: Comparison) {
        self.comparisons.insert(primary, compare);
    }
    pub(super) fn pan_comparison_top(&mut self, primary: usize, delta: egui::Vec2, scale: f32) {
        if let Some(compare) = self.comparisons.get_mut(&primary) {
            compare.shift_top(delta, scale);
        }
    }
    fn drop_comparisons(&mut self, tab: usize) {
        self.comparisons
            .retain(|&primary, compare| primary != tab && compare.other != tab);
    }
    fn compare_controls(&mut self, ui: &mut egui::Ui, primary: usize) {
        let current = self.comparison(primary).map(|compare| compare.other);
        let candidates: Vec<usize> = self
            .tabs
            .iter()
            .copied()
            .filter(|&tab| tab != primary && (tab == 0 || self.raster(tab).is_some()))
            .collect();
        let mut selected = current;
        egui::ComboBox::from_id_salt(("compare", primary))
            .selected_text(match current {
                Some(other) => format!("Compare: {}", self.title(other)),
                None => "Compare…".to_owned(),
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut selected, None, "Off");
                if candidates.is_empty() {
                    ui.weak("Open another PDF or image in a new tab first.");
                }
                for tab in candidates {
                    let row = ui.selectable_value(&mut selected, Some(tab), self.title(tab));
                    if let Some(doc) = self.documents.get(&tab) {
                        row.on_hover_text(doc.path.display().to_string());
                    }
                }
            });
        if selected != current {
            if let Some(other) = selected {
                self.comparisons.insert(primary, Comparison::new(other));
            } else {
                self.comparisons.remove(&primary);
            }
        }
        let mut reset_view = false;
        if let Some(compare) = self.comparisons.get_mut(&primary) {
            ui.label("Opacity");
            ui.add(egui::Slider::new(&mut compare.opacity, 0..=100).suffix("%"));
            if ui
                .selectable_label(
                    compare.locked,
                    if compare.locked { "Locked" } else { "Unlocked" },
                )
                .on_hover_text(
                    "Unlocked: zoom/pan top layer only. Locked: zoom/pan both layers together.",
                )
                .clicked()
            {
                compare.locked = !compare.locked;
            }
            if ui.button("Swap").on_hover_text("Swap top and bottom layers").clicked() {
                compare.swapped = !compare.swapped;
            }
            if ui
                .button("Reset")
                .on_hover_text("Reset alignment, zoom, and pan")
                .clicked()
            {
                compare.offsets = [egui::Vec2::ZERO; 2];
                compare.scales = [1.0, 1.0];
                reset_view = true;
            }
        }
        if reset_view {
            self.raster_zoom.remove(&primary);
            self.raster_pan.remove(&primary);
        }
    }

    pub(super) fn zoom_controls(&mut self, ui: &mut egui::Ui, index: usize) {
        let p = self.theme.palette();
        if icon_button(
            ui,
            Glyph::RotateLeft,
            "Rotate Left 90° (source file unchanged)",
            false,
            egui::vec2(24.0, 22.0),
            p.selected,
            p.tab_indicator,
        )
        .clicked()
        {
            let next = (self.raster_quarter_turns(index) + 3) % 4;
            if next == 0 {
                self.raster_turns.remove(&index);
            } else {
                self.raster_turns.insert(index, next);
            }
            if let Some(compare) = self.comparisons.get_mut(&index) {
                compare.rotate_alignment(false);
            }
        }
        if icon_button(
            ui,
            Glyph::RotateRight,
            "Rotate Right 90° (source file unchanged)",
            false,
            egui::vec2(24.0, 22.0),
            p.selected,
            p.tab_indicator,
        )
        .clicked()
        {
            let next = (self.raster_quarter_turns(index) + 1) % 4;
            if next == 0 {
                self.raster_turns.remove(&index);
            } else {
                self.raster_turns.insert(index, next);
            }
            if let Some(compare) = self.comparisons.get_mut(&index) {
                compare.rotate_alignment(true);
            }
        }
        if icon_button(
            ui,
            Glyph::Fit,
            "Fit Page",
            false,
            egui::vec2(24.0, 22.0),
            p.selected,
            p.tab_indicator,
        )
        .clicked()
        {
            self.fit_page(index);
        }
        if icon_button(
            ui,
            Glyph::FitWidth,
            "Fit Width",
            false,
            egui::vec2(24.0, 22.0),
            p.selected,
            p.tab_indicator,
        )
        .clicked()
        {
            self.fit_width(index);
        }
        if icon_button(
            ui,
            Glyph::ZoomIn,
            "Zoom In",
            false,
            egui::vec2(24.0, 22.0),
            p.selected,
            p.tab_indicator,
        )
        .clicked()
        {
            self.change_zoom(index, Some(1.2));
        }
        if icon_button(
            ui,
            Glyph::ZoomOut,
            "Zoom Out",
            false,
            egui::vec2(24.0, 22.0),
            p.selected,
            p.tab_indicator,
        )
        .clicked()
        {
            self.change_zoom(index, Some(1.0 / 1.2));
        }
        let pct = format!("{:.0}%", self.raster_zoom(index) * 100.0);
        if ui
            .button(pct)
            .on_hover_text("Reset zoom to 100%")
            .clicked()
        {
            self.change_zoom(index, None);
        }
        if self.pdf_page(index).is_some() {
            let continuous = self.pdf_continuous(index);
            if ui
                .selectable_label(!continuous, "Single")
                .on_hover_text("Single page view")
                .clicked()
            {
                self.pdf_continuous.insert(index, false);
            }
            if ui
                .selectable_label(continuous, "Continuous")
                .on_hover_text("Continuous multi-page scroll view")
                .clicked()
            {
                self.pdf_continuous.insert(index, true);
            }
        }
        if ui
            .selectable_label(self.left_pan, if self.left_pan { "Pan" } else { "Select" })
            .on_hover_text("Left-drag mode: Pan or Select (also in right-click menu)")
            .clicked()
        {
            self.left_pan = !self.left_pan;
            if self.left_pan {
                if self.markup.tool == Some(super::markup::Tool::Select) {
                    self.markup.tool = None;
                }
            } else {
                self.markup.tool = Some(super::markup::Tool::Select);
            }
        }
    }
    fn open(&mut self, active: &mut usize, index: usize, new_tab: bool) {
        self.discard_raster();
        if !self.tabs.contains(&index) {
            if new_tab || self.tabs.is_empty() {
                self.tabs.push(index);
            } else if let Some(pos) = self.tabs.iter().position(|x| *x == *active) {
                self.tabs[pos] = index;
                self.documents.remove(active);
                self.pdf_quality_since.remove(active);
                self.pdf_quality_failed
                    .retain(|(tab, _), _| *tab != *active);
                self.raster_zoom.remove(active);
                self.raster_fit.remove(active);
                self.raster_pan.remove(active);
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
            self.pdf_quality_since.remove(&index);
            self.pdf_quality_failed.retain(|(tab, _), _| *tab != index);
            self.pdf_continuous.remove(&index);
            self.pdf_page_cache.retain(|(tab, _), _| *tab != index);
            self.raster_cpu_images.retain(|&(tab, _), _| tab != index);
            self.combined_pdfs.remove(&index);
            self.raster_zoom.remove(&index);
            self.raster_fit.remove(&index);
            self.raster_pan.remove(&index);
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
        self.shell
            .poll_raster(ui.ctx(), &mut self.active, self.gpu.as_ref());
        self.shell.poll_copy();
        self.shell.poll_delete();
        let p = self.shell.theme.palette();
        if ui.input(|i| i.key_pressed(egui::Key::F11))
            || (self.shell.full
                && self.shell.markup.tool.is_none()
                && ui.input(|i| i.key_pressed(egui::Key::Escape)))
        {
            self.shell.full = !self.shell.full;
        }
        if !self.shell.full {
            egui::Panel::top("menu")
                .resizable(false)
                .frame(frame(p.panel))
                .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.menu_button("File", |ui| {
                        if ui.button("Close active tab").clicked() {
                            let id = self.active;
                            self.shell.close(&mut self.active, id);
                        }
                    });
                    ui.menu_button("View", |ui| {
                        ui.checkbox(&mut self.shell.nav, "Explorer");
                        ui.checkbox(&mut self.shell.inspector, "Inspector");
                        ui.checkbox(&mut self.shell.ribbon, "Ribbon");
                        ui.checkbox(&mut self.shell.full, "Full screen");
                        ui.separator();
                        for (i, label) in [
                            (0, "Single View"),
                            (1, "Tile Vertical"),
                            (2, "Tile Horizontal"),
                        ] {
                            if ui.selectable_label(self.mode == i, label).clicked() {
                                self.mode = i;
                                ui.close();
                            }
                        }
                        ui.separator();
                        for (mode, label) in
                            [(Mode::Dark, "Dark theme"), (Mode::Light, "Light theme")]
                        {
                            if ui
                                .selectable_label(self.shell.theme == mode, label)
                                .clicked()
                            {
                                self.shell.theme = mode;
                                mode.activate(ui.ctx());
                                ui.close();
                            }
                        }
                    });
                    ui.menu_button("Help", |ui| {
                        ui.label(
                            "CAI-Files preview build. Use Explorer to open a supported local file.",
                        );
                    });
                });
            });
        }
        if self.shell.ribbon && !self.shell.full {
            egui::Panel::top("ribbon")
                .resizable(false)
                .frame(egui::Frame::new().fill(p.ribbon))
                .show(ui, |ui| {
                    let body = egui::Frame::new()
                        .fill(p.ribbon)
                        .inner_margin(egui::Margin::symmetric(8, 3))
                        .show(ui, |ui| {
                            ui.set_min_height(26.0);
                            ui.horizontal(|ui| {
                                if self.shell.tabs.is_empty() {
                                    ui.weak("Select a document in Explorer to view tools");
                                } else {
                                    let icon_path =
                                        self.shell.document_path(self.active).unwrap_or_else(
                                            || match self.active {
                                                0 => Path::new("document.pdf"),
                                                1 => Path::new("sheet.xlsx"),
                                                2 => Path::new("model.ifc"),
                                                _ => Path::new("file"),
                                            },
                                        );
                                    let kind_label = self.shell.kind(self.active);
                                    draw_file_type_icon(ui, icon_path, p.secondary)
                                        .on_hover_text(kind_label);
                                    ui.separator();
                                    match self.active {
                                        0 => {
                                            self.shell.zoom_controls(ui, self.active);
                                            ui.separator();
                                            ui.label("Page 1 / 1");
                                            self.shell.compare_controls(ui, self.active);
                                            if self.shell.comparison(self.active).is_none() {
                                                ui.separator();
                                                let page = self.shell.markup_page(self.active);
                                                self.shell.markup.controls(ui, page);
                                                if self.shell.markup.tool
                                                    == Some(super::markup::Tool::Select)
                                                {
                                                    self.shell.left_pan = false;
                                                }
                                            }
                                        }
                                        1 => {
                                            ui.label("Equipment sheet • Read only");
                                        }
                                        2 => {
                                            if ui.button("Fit").clicked() {
                                                self.fixture_camera.reset();
                                            }
                                            if ui.button("Show All").clicked() {
                                                self.visible = [true; 2];
                                            }
                                            ui.separator();
                                            ui.weak(
                                                "Shift+left: orbit   |   Right drag: pan   |   Wheel: zoom",
                                            );
                                        }
                                        _ if self.shell.ifc(self.active).is_some() => {
                                            if let Some(view) = self.shell.ifc_mut(self.active) {
                                                ribbon_group(ui, "CAMERA", p, |ui| {
                                                    if icon_button(
                                                        ui,
                                                        Glyph::Fit,
                                                        "Fit model to view",
                                                        false,
                                                        egui::vec2(26.0, 24.0),
                                                        p.selected,
                                                        p.tab_indicator,
                                                    )
                                                    .clicked()
                                                    {
                                                        view.pose.reset();
                                                    }
                                                });
                                                ribbon_group(ui, "VISIBILITY", p, |ui| {
                                                    if icon_button(
                                                        ui,
                                                        Glyph::Hide,
                                                        "Hide Selected objects",
                                                        false,
                                                        egui::vec2(26.0, 24.0),
                                                        p.selected,
                                                        p.tab_indicator,
                                                    )
                                                    .clicked()
                                                        && !view.selected.is_empty()
                                                    {
                                                        view.hide_selected();
                                                    }
                                                    if icon_button(
                                                        ui,
                                                        Glyph::Isolate,
                                                        "Isolate Selected objects",
                                                        false,
                                                        egui::vec2(26.0, 24.0),
                                                        p.selected,
                                                        p.tab_indicator,
                                                    )
                                                    .clicked()
                                                        && !view.selected.is_empty()
                                                    {
                                                        view.isolate_selection();
                                                    }
                                                    if icon_button(
                                                        ui,
                                                        Glyph::ShowAll,
                                                        "Show All objects",
                                                        false,
                                                        egui::vec2(26.0, 24.0),
                                                        p.selected,
                                                        p.tab_indicator,
                                                    )
                                                    .clicked()
                                                    {
                                                        view.visible.show_all();
                                                    }
                                                });
                                            }
                                            ribbon_group(ui, "NAVIGATION", p, |ui| {
                                                ui.weak(
                                                    "Shift+left: orbit  |  Middle: pan  |  Wheel: zoom  |  Drag: select",
                                                );
                                            });
                                        }
                                        _ if self.shell.has_workbook(self.active) => {
                                            self.shell.excel_ribbon_controls(ui, self.active);
                                        }
                                        _ if self.shell.has_cad(self.active) => {
                                            let mut toggle_bw = false;
                                            let bw_on = self.shell.cad_bw;
                                            if let Some(DocumentBody::Cad(session)) = self
                                                .shell
                                                .documents
                                                .get_mut(&self.active)
                                                .map(|d| &mut d.body)
                                            {
                                                let idx = session
                                                    .active_space
                                                    .min(session.views.len().saturating_sub(1));
                                                ribbon_group(ui, "CAD VIEW", p, |ui| {
                                                    if icon_button(
                                                        ui,
                                                        Glyph::Fit,
                                                        "Fit drawing to view",
                                                        false,
                                                        egui::vec2(24.0, 22.0),
                                                        p.selected,
                                                        p.tab_indicator,
                                                    )
                                                    .clicked()
                                                    {
                                                        if let Some(v) = session.views.get_mut(idx) {
                                                            *v = (1.0, egui::Vec2::ZERO);
                                                        }
                                                    }
                                                    if icon_button(
                                                        ui,
                                                        Glyph::ZoomIn,
                                                        "Zoom in",
                                                        false,
                                                        egui::vec2(24.0, 22.0),
                                                        p.selected,
                                                        p.tab_indicator,
                                                    )
                                                    .clicked()
                                                    {
                                                        if let Some(v) = session.views.get_mut(idx) {
                                                            v.0 = (v.0 * 1.25).clamp(0.05, 200.0);
                                                        }
                                                    }
                                                    if icon_button(
                                                        ui,
                                                        Glyph::ZoomOut,
                                                        "Zoom out",
                                                        false,
                                                        egui::vec2(24.0, 22.0),
                                                        p.selected,
                                                        p.tab_indicator,
                                                    )
                                                    .clicked()
                                                    {
                                                        if let Some(v) = session.views.get_mut(idx) {
                                                            v.0 = (v.0 / 1.25).clamp(0.05, 200.0);
                                                        }
                                                    }
                                                    if ui
                                                        .selectable_label(bw_on, "B&W")
                                                        .on_hover_text("Toggle Monochrome Black & White mode")
                                                        .clicked()
                                                    {
                                                        toggle_bw = true;
                                                    }
                                                });
                                                ribbon_group(ui, "SPACES", p, |ui| {
                                                    for (i, s) in
                                                        session.drawing.spaces.iter().enumerate()
                                                    {
                                                        if ui
                                                            .selectable_label(
                                                                session.active_space == i,
                                                                &s.name,
                                                            )
                                                            .clicked()
                                                        {
                                                            session.active_space = i;
                                                        }
                                                    }
                                                });
                                            }
                                            if toggle_bw {
                                                self.shell.cad_bw = !self.shell.cad_bw;
                                            }
                                        }
                                        _ if self.shell.is_html(self.active) => {
                                            let code_mode = self.shell.html_code_mode(self.active);
                                            ribbon_group(ui, "HTML", p, |ui| {
                                                if ui
                                                    .selectable_label(!code_mode, "Render")
                                                    .on_hover_text("Readable text view (scripts isolated)")
                                                    .clicked()
                                                {
                                                    self.shell.html_code_mode.insert(self.active, false);
                                                }
                                                if ui
                                                    .selectable_label(code_mode, "Code")
                                                    .on_hover_text("Raw HTML source view")
                                                    .clicked()
                                                {
                                                    self.shell.html_code_mode.insert(self.active, true);
                                                }
                                            });
                                        }
                                        _ if self.shell.has_docx(self.active) => {
                                            self.shell.docx_ribbon_controls(ui, self.active);
                                        }
                                        _ if self.shell.raster(self.active).is_some() => {
                                            self.shell.zoom_controls(ui, self.active);
                                            ui.separator();
                                            if self.shell.kind(self.active) == "PDF" {
                                                self.shell.pdf_navigation(ui, self.active);
                                            } else {
                                                ui.label("Image preview • Read only");
                                            }
                                            self.shell.compare_controls(ui, self.active);
                                            if self.shell.comparison(self.active).is_none() {
                                                ui.separator();
                                                let page = self.shell.markup_page(self.active);
                                                self.shell.markup.controls(ui, page);
                                                if self.shell.markup.tool
                                                    == Some(super::markup::Tool::Select)
                                                {
                                                    self.shell.left_pan = false;
                                                }
                                            }
                                        }
                                        _ => {
                                            ui.label("UTF-8 text • Read only");
                                        }
                                    }
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        for (i, glyph, label) in [
                                            (2, Glyph::Horizontal, "Tile Horizontal"),
                                            (1, Glyph::Vertical, "Tile Vertical"),
                                            (0, Glyph::Single, "Single View"),
                                        ] {
                                            if icon_button(
                                                ui,
                                                glyph,
                                                label,
                                                self.mode == i,
                                                egui::vec2(24.0, 22.0),
                                                p.selected,
                                                p.tab_indicator,
                                            )
                                            .clicked()
                                            {
                                                self.mode = i;
                                            }
                                        }
                                        ui.separator();
                                    },
                                );
                            });
                        });
                    let rb_rect = body.response.rect;
                    ui.painter().line_segment(
                        [rb_rect.left_bottom(), rb_rect.right_bottom()],
                        egui::Stroke::new(1.0, p.border),
                    );
                });
        }
        if !self.shell.full {
            egui::Panel::bottom("status")
                .resizable(false)
                .frame(frame(p.panel))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Ready").color(p.success));
                        ui.separator();
                        if !self.shell.selected_files.is_empty() {
                            ui.label(format!("{} selected", self.shell.selected_files.len()));
                            if ui
                                .small_button("Clear selection")
                                .on_hover_text("Clear the file selection")
                                .clicked()
                            {
                                self.shell.clear_selection();
                            }
                            ui.separator();
                        }
                        if let Some(notice) = self.shell.operation_notice.clone() {
                            let short: String = if notice.chars().count() > 110 {
                                notice.chars().take(109).collect::<String>() + "…"
                            } else {
                                notice.clone()
                            };
                            ui.label(short).on_hover_text(notice);
                            if ui.small_button("×").on_hover_text("Dismiss").clicked() {
                                self.shell.operation_notice = None;
                            }
                        }
                        if self
                            .shell
                            .pending_raster
                            .as_ref()
                            .is_some_and(|p| !p.discarded)
                        {
                            ui.weak("Loading preview…");
                            if ui.small_button("Cancel").clicked() {
                                self.shell.discard_raster();
                            }
                        }
                        if self.shell.preview_error.is_some() {
                            if ui.button("Preview failed — Details").clicked() {
                                self.shell.error_details_open = true;
                            }
                            if ui.button("Copy error").clicked() {
                                if let Some(error) = &self.shell.preview_error {
                                    ui.ctx().copy_text(error.clone());
                                }
                            }
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.weak("M0 feasibility • not production");
                        });
                    });
                });
            egui::Panel::left("activity")
                .exact_size(42.0)
                .resizable(false)
                .frame(frame(p.activity))
                .show(ui, |ui| {
                    if icon_button(
                        ui,
                        Glyph::Explorer,
                        "Explorer",
                        self.shell.nav && !self.shell.favorites,
                        egui::vec2(37.0, 36.0),
                        p.activity_selected,
                        p.activity_indicator,
                    )
                    .clicked()
                    {
                        if self.shell.nav && !self.shell.favorites {
                            self.shell.nav = false;
                        } else {
                            self.shell.nav = true;
                            self.shell.favorites = false;
                        }
                    }
                    if icon_button(
                        ui,
                        Glyph::Favorites,
                        "Favorites",
                        self.shell.nav && self.shell.favorites,
                        egui::vec2(37.0, 36.0),
                        p.activity_selected,
                        p.activity_indicator,
                    )
                    .clicked()
                    {
                        if self.shell.nav && self.shell.favorites {
                            self.shell.nav = false;
                        } else {
                            self.shell.nav = true;
                            self.shell.favorites = true;
                        }
                    }
                    let roots = self.shell.pinned_roots.clone();
                    if !roots.is_empty() {
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(2.0);
                        let max_h = (ui.available_height() - 56.0).max(40.0);
                        egui::ScrollArea::vertical()
                            .id_salt("pinned-roots")
                            .max_height(max_h)
                            .auto_shrink([true, true])
                            .show(ui, |ui| {
                                for root in roots {
                                    let active = !self.shell.at_home
                                        && self.shell.folder.starts_with(&root)
                                        && self.shell.nav
                                        && !self.shell.favorites;
                                    let resp = pinned_root_button(ui, &root, active, p);
                                    if resp.clicked() {
                                        self.shell.nav = true;
                                        self.shell.favorites = false;
                                        self.shell.browse(root.clone());
                                    }
                                    resp.context_menu(|ui| {
                                        if ui.button("Unpin from Sidebar").clicked() {
                                            self.shell.toggle_pinned_root(root.clone());
                                            ui.close();
                                        }
                                    });
                                }
                            });
                    }
                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Center), |ui| {
                        ui.add_space(6.0);
                        if icon_button(
                            ui,
                            Glyph::Inspector,
                            "Inspector",
                            self.shell.inspector,
                            egui::vec2(37.0, 36.0),
                            p.activity_selected,
                            p.activity_indicator,
                        )
                        .clicked()
                        {
                            self.shell.inspector = !self.shell.inspector;
                        }
                    });
                });
        } else {
            egui::Area::new(egui::Id::new("exit-full-screen"))
                .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-10.0, 10.0))
                .show(ui.ctx(), |ui| {
                    if ui.button("Exit Full Screen (F11)").clicked() {
                        self.shell.full = false;
                    }
                });
        }
        if self.shell.nav && !self.shell.full {
            egui::Panel::left("explorer")
                .default_size(246.0)
                .size_range(150.0..=380.0)
                .frame(egui::Frame::new().fill(p.panel))
                .show(ui, |ui| {
                    self.shell.poll_search(ui.ctx());
                    let title = if self.shell.favorites {
                        "FAVORITES"
                    } else {
                        "PROJECT EXPLORER"
                    };
                    if panel_header(ui, title, p) {
                        self.shell.nav = false;
                    }
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(7, 6))
                        .show(ui, |ui| {
                    if self.shell.favorites {
                        if let Some(err) = &self.shell.folder_error {
                            ui.label(err);
                        }
                        let add_target =
                            self.shell.selected_folder.clone().or_else(|| {
                                (!self.shell.at_home).then(|| self.shell.folder.clone())
                            });
                        ui.horizontal(|ui| {
                            if let Some(target) = add_target {
                                if ui.small_button("Add selected folder").clicked() {
                                    self.shell.favorite(target);
                                }
                            } else {
                                ui.weak("Select a folder in Explorer to add it here.");
                            }
                        });
                        if self.shell.favorite_paths.is_empty() {
                            ui.weak("Right-click a folder to add it here.");
                        }
                        for folder in self.shell.favorite_paths.clone() {
                            let label = folder
                                .file_name()
                                .map(|v| v.to_string_lossy().into_owned())
                                .unwrap_or_else(|| folder.display().to_string());
                            let row = ui
                                .push_id(&folder, |ui| {
                                    ui.selectable_label(self.shell.folder == folder, label)
                                })
                                .inner
                                .on_hover_text(folder.display().to_string());
                            if row.clicked() && self.shell.browse(folder.clone()) {
                                self.shell.favorites = false;
                            }
                            row.context_menu(|ui| {
                                if ui.button("Focus folder").clicked() {
                                    if self.shell.browse(folder.clone()) {
                                        self.shell.favorites = false;
                                    }
                                    ui.close();
                                }
                                if ui.button("Remove from Favorites").clicked() {
                                    self.shell.favorite_paths.retain(|p| p != &folder);
                                    ui.close();
                                }
                            });
                        }
                        return;
                    }
                    ui.horizontal(|ui| {
                        if icon_button(
                            ui,
                            Glyph::Home,
                            "Home · show available drives",
                            self.shell.at_home,
                            egui::vec2(23.0, 22.0),
                            p.selected,
                            p.tab_indicator,
                        )
                        .clicked()
                        {
                            self.shell.go_home();
                        }
                        ui.menu_button("This PC", |ui| match folder_tree::drive_roots() {
                            Ok(roots) if roots.is_empty() => {
                                ui.weak("No mounted drives.");
                            }
                            Ok(roots) => {
                                for root in roots {
                                    let label = root.display().to_string();
                                    if ui
                                        .selectable_label(
                                            self.shell.folder.starts_with(&root),
                                            label,
                                        )
                                        .clicked()
                                    {
                                        self.shell.browse(root);
                                        ui.close();
                                    }
                                }
                            }
                            Err(error) => {
                                ui.weak("Drives unavailable — see status bar.");
                                self.shell.operation_notice =
                                    Some(format!("Cannot list drives: {error}"));
                            }
                        });
                        let width = (ui.available_width() - 36.0).max(40.0);
                        let field = ui.add(
                            egui::TextEdit::singleline(&mut self.shell.folder_text)
                                .hint_text("Paste a folder path and press Enter")
                                .desired_width(width),
                        );
                        let enter = field.lost_focus()
                            && ui.input(|input| input.key_pressed(egui::Key::Enter));
                        let go = ui.small_button("Go").clicked();
                        if enter || go {
                            if is_home_location(&self.shell.folder_text) {
                                self.shell.go_home();
                            } else if let Some(folder) =
                                folder_path_from_input(&self.shell.folder_text)
                            {
                                self.shell.browse(folder);
                            } else {
                                self.shell.folder_error = Some("Enter a folder path.".into());
                            }
                        }
                    });
                    if let Some(err) = &self.shell.folder_error {
                        ui.label(err);
                    }
                    ui.horizontal(|ui| {
                        let width = (ui.available_width() - 96.0).max(40.0);
                        let field = ui.add(
                            egui::TextEdit::singleline(&mut self.shell.search)
                                .hint_text("Search current folder")
                                .desired_width(width),
                        );
                        if field.changed() {
                            self.shell.clear_selection();
                            self.shell.start_search();
                        }
                        let filter_label = if self.shell.hidden_extensions.is_empty() {
                            "Filter"
                        } else {
                            "Filter*"
                        };
                        let filter_btn = ui.button(filter_label);
                        let filter_popup = egui::Popup::from_toggle_button_response(&filter_btn)
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                            .show(|ui| {
                                ui.set_min_width(230.0);
                                let mut exts = BTreeSet::new();
                                if let Some(Ok(entries)) =
                                    self.shell.folder_rows.get(&self.shell.folder)
                                {
                                    for entry in entries {
                                        if entry.kind == Kind::File {
                                            exts.insert(file_extension_key(&entry.path));
                                        }
                                    }
                                }
                                let mut draft = self
                                    .shell
                                    .filter_draft
                                    .take()
                                    .unwrap_or_else(|| self.shell.hidden_extensions.clone());
                                ui.label(RichText::new("Show file types").small().strong());
                                ui.horizontal(|ui| {
                                    if ui.small_button("Select all").clicked() {
                                        draft.clear();
                                    }
                                    if ui
                                        .small_button("Deselect all")
                                        .on_hover_text("Hide every type, then tick the one you want")
                                        .clicked()
                                    {
                                        draft.extend(exts.iter().cloned());
                                    }
                                });
                                ui.separator();
                                if exts.is_empty() {
                                    ui.weak("No files in current folder");
                                } else {
                                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                                        for ext in &exts {
                                            let mut shown = !draft.contains(ext);
                                            if ui.checkbox(&mut shown, ext).changed() {
                                                if shown {
                                                    draft.remove(ext);
                                                } else {
                                                    draft.insert(ext.clone());
                                                }
                                            }
                                        }
                                    });
                                }
                                ui.separator();
                                let mut apply = false;
                                let mut cancel = false;
                                ui.horizontal(|ui| {
                                    if ui.button("Apply").clicked() {
                                        apply = true;
                                    }
                                    if ui.button("Cancel").clicked() {
                                        cancel = true;
                                    }
                                });
                                if apply {
                                    self.shell.hidden_extensions = draft;
                                    self.shell.filter_draft = None;
                                    ui.close();
                                } else if cancel {
                                    self.shell.filter_draft = None;
                                    ui.close();
                                } else {
                                    self.shell.filter_draft = Some(draft);
                                }
                            });
                        if filter_popup.is_none() {
                            self.shell.filter_draft = None;
                        }
                        let sort_label = if self.shell.sort.group_by != folder_tree::GroupBy::None
                            || self.shell.sort.rules[1].is_some()
                            || self.shell.sort.rules[2].is_some()
                        {
                            "Sort*"
                        } else {
                            "Sort"
                        };
                        let sort_btn = ui.button(sort_label);
                        egui::Popup::from_toggle_button_response(&sort_btn)
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                            .show(|ui| {
                                ui.set_min_width(190.0);
                                ui.label("Sort by");
                                let first = self.shell.sort.rules[0];
                                for by in folder_tree::SortBy::ALL {
                                    let on = first.is_some_and(|r| r.by == by)
                                        && self.shell.sort.rules[1].is_none()
                                        && self.shell.sort.rules[2].is_none();
                                    if ui.selectable_label(on, by.label()).clicked() {
                                        let ascending = first.map_or(true, |r| r.ascending);
                                        self.shell.sort.rules = [
                                            Some(folder_tree::SortRule { by, ascending }),
                                            None,
                                            None,
                                        ];
                                        ui.close();
                                    }
                                }
                                ui.separator();
                                let asc = first.map_or(true, |r| r.ascending);
                                if ui
                                    .button(if asc { "Ascending" } else { "Descending" })
                                    .clicked()
                                {
                                    for rule in self.shell.sort.rules.iter_mut().flatten() {
                                        rule.ascending = !asc;
                                    }
                                    ui.close();
                                }
                                ui.checkbox(&mut self.shell.sort.folders_first, "Folders first");
                                ui.separator();
                                let combo_active = self.shell.sort.rules[1].is_some()
                                    || self.shell.sort.rules[2].is_some();
                                egui::CollapsingHeader::new(if combo_active {
                                    "Combine rules *"
                                } else {
                                    "Combine rules"
                                })
                                .id_salt("sort-combine")
                                .show(ui, |ui| {
                                    for slot in 0..3 {
                                        let current = self.shell.sort.rules[slot];
                                        let title = match current {
                                            Some(r) => format!(
                                                "{}. {} ({})",
                                                slot + 1,
                                                r.by.label(),
                                                if r.ascending { "Asc" } else { "Desc" }
                                            ),
                                            None => format!("{}. None", slot + 1),
                                        };
                                        egui::CollapsingHeader::new(title)
                                            .id_salt(("sort-slot", slot))
                                            .show(ui, |ui| {
                                                if slot > 0
                                                    && ui
                                                        .selectable_label(current.is_none(), "None")
                                                        .clicked()
                                                {
                                                    self.shell.sort.rules[slot] = None;
                                                }
                                                for by in folder_tree::SortBy::ALL {
                                                    let on = current.is_some_and(|r| r.by == by);
                                                    if ui.selectable_label(on, by.label()).clicked() {
                                                        let ascending =
                                                            current.map_or(true, |r| r.ascending);
                                                        self.shell.sort.rules[slot] =
                                                            Some(folder_tree::SortRule { by, ascending });
                                                    }
                                                }
                                                if let Some(rule) =
                                                    self.shell.sort.rules[slot].as_mut()
                                                {
                                                    if ui
                                                        .button(if rule.ascending {
                                                            "Ascending"
                                                        } else {
                                                            "Descending"
                                                        })
                                                        .clicked()
                                                    {
                                                        rule.ascending = !rule.ascending;
                                                    }
                                                }
                                            });
                                    }
                                });
                                egui::CollapsingHeader::new(format!(
                                    "Group by: {}",
                                    self.shell.sort.group_by.label()
                                ))
                                .id_salt("sort-group")
                                .show(ui, |ui| {
                                    for g in folder_tree::GroupBy::ALL {
                                        if ui
                                            .selectable_label(self.shell.sort.group_by == g, g.label())
                                            .clicked()
                                        {
                                            self.shell.sort.group_by = g;
                                        }
                                    }
                                });
                            });
                    });
                    if let Some(error) = &self.shell.search_error {
                        ui.weak(error);
                    }
                    let q = self.shell.search.trim().to_lowercase();
                    let search_matches = self.shell.search_results.clone();
                    let current = self.shell.folder.clone();
                    let label = current
                        .file_name()
                        .map(|v| v.to_string_lossy().into_owned())
                        .unwrap_or_else(|| current.display().to_string());
                    let mut drop_handled = false;
                    if self.shell.at_home {
                        ui.horizontal(|ui| {
                            ui.strong("This PC");
                            ui.weak("Available drives");
                        });
                    } else {
                        ui.horizontal(|ui| {
                            let current_row = ui
                                .selectable_label(false, RichText::new(label).strong())
                                .on_hover_text(current.display().to_string());
                            self.shell
                                .handle_drop(ui, &current_row, &current, &mut drop_handled);
                            current_row
                                .context_menu(|ui| self.shell.folder_actions(ui, &current, false));
                            ui.menu_button("+", |ui| self.shell.new_actions(ui, &current))
                                .response
                                .on_hover_text("New");
                        });
                        self.shell.name_form(ui);
                        self.shell.move_form(ui);
                        self.shell.shortcut_form(ui);
                    }
                    ui.horizontal(|ui| {
                        if icon_button(
                            ui,
                            Glyph::Refresh,
                            "Refresh current folder",
                            false,
                            egui::vec2(24.0, 22.0),
                            p.selected,
                            p.tab_indicator,
                        )
                        .clicked()
                            && !self.shell.at_home
                        {
                            self.shell.browse(current.clone());
                        }
                        if icon_button(
                            ui,
                            Glyph::CollapseAll,
                            "Collapse all folders",
                            false,
                            egui::vec2(24.0, 22.0),
                            p.selected,
                            p.tab_indicator,
                        )
                        .clicked()
                        {
                            self.shell.tree_epoch = self.shell.tree_epoch.wrapping_add(1);
                        }
                        if icon_button(
                            ui,
                            Glyph::ExpandAll,
                            "Expand folders (2 levels)",
                            false,
                            egui::vec2(24.0, 22.0),
                            p.selected,
                            p.tab_indicator,
                        )
                        .clicked()
                            && !self.shell.at_home
                        {
                            let root_entries = self
                                .shell
                                .folder_rows
                                .entry(current.clone())
                                .or_insert_with(|| {
                                    folder_tree::children(&current).map_err(|e| e.to_string())
                                })
                                .clone();
                            if let Ok(entries) = root_entries {
                                for entry in entries {
                                    if entry.kind == Kind::Folder {
                                        let sub = entry.path;
                                        self.shell.folder_rows.entry(sub.clone()).or_insert_with(
                                            || folder_tree::children(&sub).map_err(|e| e.to_string()),
                                        );
                                        let id = egui::Id::new((self.shell.tree_epoch, &sub));
                                        let mut state =
                                            egui::collapsing_header::CollapsingState::load_with_default_open(
                                                ui.ctx(),
                                                id,
                                                false,
                                            );
                                        state.set_open(true);
                                        state.store(ui.ctx());
                                    }
                                }
                            }
                        }
                        if icon_button(
                            ui,
                            Glyph::Hidden,
                            if self.shell.show_hidden {
                                "Hide hidden files & folders"
                            } else {
                                "Show hidden files & folders"
                            },
                            self.shell.show_hidden,
                            egui::vec2(24.0, 22.0),
                            p.selected,
                            p.tab_indicator,
                        )
                        .clicked()
                        {
                            self.shell.show_hidden = !self.shell.show_hidden;
                            self.shell.start_search();
                        }
                        if !self.shell.at_home {
                            let target = self
                                .shell
                                .selected_folder
                                .clone()
                                .unwrap_or_else(|| current.clone());
                            let is_pinned = self.shell.pinned_roots.contains(&target);
                            let tip = if is_pinned {
                                "Unpin from sidebar"
                            } else if self.shell.selected_folder.is_some() {
                                "Pin selected folder to sidebar"
                            } else {
                                "Pin current folder to sidebar"
                            };
                            if icon_button(
                                ui,
                                Glyph::Pin,
                                tip,
                                is_pinned,
                                egui::vec2(24.0, 22.0),
                                p.selected,
                                p.tab_indicator,
                            )
                            .clicked()
                            {
                                self.shell.toggle_pinned_root(target);
                            }
                        }
                    });
                    ui.separator();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let mut visible = Vec::new();
                        let mut focused = None;
                        if self.shell.at_home {
                            let user_folders = standard_user_folders();
                            if !user_folders.is_empty() {
                                ui.weak("Quick Access");
                                for (label, udir) in user_folders {
                                    let selected = self.shell.folder == udir;
                                    let resp = ui.horizontal(|ui| {
                                        let ic = icon_button(
                                            ui,
                                            Glyph::Explorer,
                                            &label,
                                            selected,
                                            egui::vec2(24.0, 22.0),
                                            p.selected,
                                            p.tab_indicator,
                                        );
                                        let row = ui.selectable_label(selected, &label);
                                        ic.clicked() || row.clicked()
                                    });
                                    if resp.inner {
                                        self.shell.browse(udir);
                                    }
                                }
                                ui.separator();
                            }
                            match folder_tree::drive_info() {
                                Ok(drives) if drives.is_empty() => {
                                    ui.weak("No mounted drives.");
                                }
                                Ok(drives) => {
                                    for drive in drives {
                                        let label = drive.root.display().to_string();
                                        let selected = self.shell.folder.starts_with(&drive.root);
                                        let resp = ui.horizontal(|ui| {
                                            let ic = icon_button(
                                                ui,
                                                Glyph::Drive,
                                                &label,
                                                selected,
                                                egui::vec2(24.0, 22.0),
                                                p.selected,
                                                p.tab_indicator,
                                            );
                                            let row = ui.selectable_label(selected, &label);
                                            if drive.total_bytes > 0 {
                                                let used = drive
                                                    .total_bytes
                                                    .saturating_sub(drive.free_bytes);
                                                let frac = (used as f32 / drive.total_bytes as f32)
                                                    .clamp(0.0, 1.0);
                                                let free_gb =
                                                    drive.free_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
                                                let total_gb =
                                                    drive.total_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
                                                let (bar_rect, _) = ui.allocate_exact_size(
                                                    egui::vec2(64.0, 8.0),
                                                    egui::Sense::hover(),
                                                );
                                                ui.painter().rect_filled(
                                                    bar_rect,
                                                    1.0,
                                                    p.background,
                                                );
                                                let fill_rect = egui::Rect::from_min_size(
                                                    bar_rect.min,
                                                    egui::vec2(bar_rect.width() * frac, bar_rect.height()),
                                                );
                                                ui.painter().rect_filled(
                                                    fill_rect,
                                                    1.0,
                                                    if frac > 0.9 {
                                                        Color32::from_rgb(205, 95, 95)
                                                    } else {
                                                        p.accent
                                                    },
                                                );
                                                ui.painter().rect_stroke(
                                                    bar_rect,
                                                    1.0,
                                                    egui::Stroke::new(1.0, p.border),
                                                    egui::StrokeKind::Inside,
                                                );
                                                ui.weak(format!("{free_gb:.0}/{total_gb:.0} GB"));
                                            }
                                            ic.clicked() || row.clicked()
                                        });
                                        if resp.inner {
                                            self.shell.browse(drive.root);
                                        }
                                    }
                                }
                                Err(error) => {
                                    ui.weak("Drives unavailable — see status bar.");
                                    self.shell.operation_notice =
                                        Some(format!("Cannot list drives: {error}"));
                                }
                            }
                        } else {
                            self.shell.tree(
                                ui,
                                &current,
                                &mut self.active,
                                &q,
                                search_matches.as_deref(),
                                0,
                                &mut visible,
                                &mut focused,
                                &mut drop_handled,
                            );
                            if !drop_handled {
                                let panel_rect = ui.clip_rect();
                                let pointer_in_panel = ui
                                    .ctx()
                                    .pointer_hover_pos()
                                    .is_some_and(|pos| panel_rect.contains(pos));
                                let ext_hover = pointer_in_panel
                                    && ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
                                if ext_hover {
                                    ui.painter().rect_stroke(
                                        panel_rect.shrink(2.0),
                                        2.0,
                                        egui::Stroke::new(
                                            1.5,
                                            ui.visuals().selection.stroke.color,
                                        ),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                                if pointer_in_panel {
                                    let dropped: Vec<PathBuf> = ui.ctx().input(|i| {
                                        i.raw
                                            .dropped_files
                                            .iter()
                                            .filter_map(|file| {
                                                let path = file.path().to_path_buf();
                                                (!path.as_os_str().is_empty()).then_some(path)
                                            })
                                            .collect()
                                    });
                                    if !dropped.is_empty() {
                                        self.shell.cut = ui.ctx().input(|i| i.modifiers.shift);
                                        self.shell.copy_sources = dropped;
                                        self.shell.start_copy(ui.ctx(), &current);
                                        drop_handled = true;
                                    }
                                }
                            }
                        }
                        self.shell.apply_range_request(&visible);
                        // Ignore shortcuts while editing a file name or showing its dialog.
                        if self.shell.name_form.is_none()
                            && self.shell.move_form.is_none()
                            && self.shell.shortcut_form.is_none()
                        {
                            self.shell.selection_keys(ui, &visible, focused.as_deref());
                            self.shell.explorer_clipboard_keys(
                                ui,
                                self.active,
                                focused.as_deref(),
                            );
                        }
                    });
                    });
                });
        }
        if self.shell.inspector && !self.shell.full {
            egui::Panel::right("inspector")
                .default_size(260.0)
                .size_range(150.0..=380.0)
                .frame(egui::Frame::new().fill(p.panel))
                .show(ui, |ui| {
                    let is_model = !self.shell.tabs.is_empty()
                        && (self.active == 2 || self.shell.ifc(self.active).is_some());
                    let object_tree = is_model && !self.shell.properties;
                    if panel_header(
                        ui,
                        if object_tree {
                            "OBJECT TREE"
                        } else {
                            "PROPERTIES"
                        },
                        p,
                    ) {
                        self.shell.inspector = false;
                    }
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                    if self.shell.tabs.is_empty() {
                        ui.weak("No document selected");
                        return;
                    }
                    if is_model {
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(!self.shell.properties, "Object Tree")
                                .clicked()
                            {
                                self.shell.properties = false;
                            }
                            if ui
                                .selectable_label(self.shell.properties, "Properties")
                                .clicked()
                            {
                                self.shell.properties = true;
                            }
                        });
                    }
                    if object_tree {
                        if let Some(view) = self.shell.ifc_mut(self.active) {
                            ui.horizontal_wrapped(|ui| {
                                if ui.button("Show All").clicked() {
                                    view.visible.show_all();
                                }
                                if ui
                                    .add_enabled(
                                        !view.selected.is_empty(),
                                        egui::Button::new("Hide"),
                                    )
                                    .clicked()
                                {
                                    view.hide_selected();
                                }
                                if ui
                                    .add_enabled(
                                        !view.selected.is_empty(),
                                        egui::Button::new("Isolate"),
                                    )
                                    .clicked()
                                {
                                    view.isolate_selection();
                                }
                                if !view.selected.is_empty() {
                                    ui.weak(format!("{} selected", view.selected.len()));
                                }
                            });
                            egui::ScrollArea::vertical()
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_max_width(ui.available_width());
                                let mut categories =
                                    std::collections::BTreeMap::<String, Vec<u32>>::new();
                                for &id in view.parts.keys() {
                                    let class = view
                                        .entities
                                        .get(&id)
                                        .map_or("Unclassified", |entity| entity.ifc_type.as_str());
                                    if let Some(list) = categories.get_mut(class) {
                                        list.push(id);
                                    } else {
                                        categories.insert(class.to_owned(), vec![id]);
                                    }
                                }
                                for (class, ids) in categories {
                                    let category_parts: Vec<usize> = ids
                                        .iter()
                                        .filter_map(|id| view.parts.get(id))
                                        .flatten()
                                        .copied()
                                        .collect();
                                    let mut category_shown = view.visible.any_shown(&category_parts);
                                    ui.horizontal_top(|ui| {
                                        if ui.checkbox(&mut category_shown, "").changed() {
                                            view.visible.set(&category_parts, category_shown);
                                        }
                                        ui.vertical(|ui| {
                                            let header_resp = egui::CollapsingHeader::new(format!(
                                                "{class} ({})",
                                                ids.len()
                                            ))
                                            .default_open(true)
                                            .show(ui, |ui| {
                                                for id in &ids {
                                                    let Some(parts) = view.parts.get(id).cloned()
                                                    else {
                                                        continue;
                                                    };
                                                    let mut shown = view.visible.shown(&parts);
                                                    ui.horizontal(|ui| {
                                                        if ui.checkbox(&mut shown, "").changed() {
                                                            view.visible.set(&parts, shown);
                                                        }
                                                        let name = view
                                                            .entities
                                                            .get(id)
                                                            .and_then(|entity| entity.name.as_deref())
                                                            .unwrap_or("");
                                                        let label = if name.is_empty() {
                                                            format!("#{id}")
                                                        } else {
                                                            format!("#{id}  {name}")
                                                        };
                                                        let row = ui.add(
                                                            egui::Button::selectable(
                                                                view.selected.contains(id),
                                                                label,
                                                            )
                                                            .truncate(),
                                                        );
                                                        if row.clicked() {
                                                            view.select(
                                                                *id,
                                                                ui.input(|input| input.modifiers.ctrl),
                                                            );
                                                        }
                                                        if row
                                                            .clicked_by(egui::PointerButton::Secondary)
                                                            && ui.input(|input| input.modifiers.ctrl)
                                                        {
                                                            view.remove_selection(*id);
                                                        }
                                                        let row = if let Some(global) =
                                                            view.globals.get(id)
                                                        {
                                                            row.on_hover_text(format!(
                                                                "GlobalId: {global}"
                                                            ))
                                                        } else {
                                                            row
                                                        };
                                                        if !ui.input(|input| input.modifiers.ctrl) {
                                                            row.context_menu(|ui| {
                                                                if ui.button("Select").clicked() {
                                                                    view.select(*id, false);
                                                                    ui.close();
                                                                }
                                                                if ui.button("Isolate").clicked() {
                                                                    view.select(*id, false);
                                                                    view.isolate_selection();
                                                                    ui.close();
                                                                }
                                                                let toggle = if shown {
                                                                    "Hide"
                                                                } else {
                                                                    "Show"
                                                                };
                                                                if ui.button(toggle).clicked() {
                                                                    view.visible.set(&parts, !shown);
                                                                    ui.close();
                                                                }
                                                            });
                                                        }
                                                    });
                                                }
                                            });
                                            header_resp.header_response.context_menu(|ui| {
                                                let toggle = if category_shown {
                                                    "Hide Category"
                                                } else {
                                                    "Show Category"
                                                };
                                                if ui.button(toggle).clicked() {
                                                    view.visible.set(&category_parts, !category_shown);
                                                    ui.close();
                                                }
                                                if ui.button("Select Category").clicked() {
                                                    view.set_selection(ids.iter().copied().collect());
                                                    ui.close();
                                                }
                                                if ui.button("Isolate Category").clicked() {
                                                    view.set_selection(ids.iter().copied().collect());
                                                    view.isolate_selection();
                                                    ui.close();
                                                }
                                            });
                                        });
                                    });
                                }
                            });
                        } else {
                            if ui.button("Show All").clicked() {
                                self.visible = [true; 2];
                            }
                            egui::CollapsingHeader::new("GLB nodes (fixture)")
                                .default_open(true)
                                .show(ui, |ui| {
                                    for (i, name) in ["AHU", "FCU"].iter().enumerate() {
                                        ui.checkbox(&mut self.visible[i], *name);
                                    }
                                });
                        }
                    } else {
                        ui.label(RichText::new(self.shell.title(self.active)).strong());
                        self.shell.markup.selected_mark_properties_ui(ui);
                        if let Some(view) = self.shell.ifc(self.active) {
                            if !view.selected.is_empty() {
                                ui.strong(if view.selected.len() == 1 {
                                    "SELECTED IFC OBJECT"
                                } else {
                                    "SELECTED IFC OBJECTS"
                                });
                                for id in &view.selected {
                                    let Some(entity) = view.entities.get(id) else {
                                        continue;
                                    };
                                    ui.separator();
                                    ui.label(format!("{}  #{id}", entity.ifc_type));
                                    if let Some(name) = &entity.name {
                                        ui.label(format!("Name   {name}"));
                                    }
                                    if let Some(global) = &entity.global_id {
                                        ui.label(format!("GlobalId   {global}"));
                                    }
                                    for (name, value) in entity.properties.iter().take(100) {
                                        let mut chars = value.chars();
                                        let value = chars.by_ref().take(256).collect::<String>();
                                        let suffix =
                                            if chars.next().is_some() { "..." } else { "" };
                                        ui.label(format!("{name}   {value}{suffix}"));
                                    }
                                    if entity.properties.len() > 100 {
                                        ui.weak(format!(
                                            "Showing 100 of {} properties",
                                            entity.properties.len()
                                        ));
                                    }
                                }
                                ui.separator();
                            }
                        }
                        ui.weak("FILE INFORMATION");
                        ui.separator();
                        ui.label(format!("Type   {}", self.shell.kind(self.active)));
                        if let Some(doc) = self.shell.documents.get(&self.active) {
                            ui.label(doc.path.display().to_string());
                            match &doc.body {
                                DocumentBody::Text(body) => {
                                    ui.label(format!("Preview   {} bytes", body.len()));
                                }
                                DocumentBody::Workbook(workbook) => {
                                    ui.label(format!(
                                        "Worksheets   {}",
                                        workbook.workbook.sheets.len()
                                    ));
                                    if let Some(sheet) =
                                        workbook.workbook.sheets.get(workbook.active_sheet)
                                    {
                                        ui.label(format!("Active sheet   {}", sheet.name));
                                    }
                                }
                                DocumentBody::Docx(document) => {
                                    ui.label(format!(
                                        "Paragraphs   {}",
                                        document.document.paragraphs.len()
                                    ));
                                    ui.weak("Text-only extraction; layout not preserved");
                                }
                                DocumentBody::Ifc(view) => {
                                    ui.label(format!("Entities   {}", view.parts.len()));
                                    ui.label(format!("Triangles   {}", view.triangles));
                                }
                                DocumentBody::Raster(_, texture, page) => {
                                    let [w, h] = texture.size();
                                    ui.label(format!("{w} × {h} px"));
                                    if let Some(page) = page {
                                        ui.label(format!(
                                            "Page   {} / {}",
                                            page.index + 1,
                                            page.count
                                        ));
                                    }
                                }
                                DocumentBody::Audio(session) => {
                                    ui.label(format!("Tracks   {}", session.tracks.len()));
                                }
                                DocumentBody::Video(_) => {
                                    ui.label("Built-in Media Foundation video");
                                }
                                DocumentBody::Cad(session) => {
                                    ui.label(format!("Entities   {}", session.drawing.entity_count));
                                    ui.label(format!("Spaces   {}", session.drawing.spaces.len()));
                                }
                            }
                        } else if let Some(label) = LABELS.get(self.active) {
                            if let Ok(m) =
                                std::fs::metadata(self.shell.base.join("fixtures").join(label))
                            {
                                ui.label(format!("Size   {} bytes", m.len()));
                            }
                            ui.label("Source   Bundled fixture");
                        }
                        ui.label("Access   Read only");
                    }
                    });
                });
        }
        self.workspace(ui, !self.shell.full);
        if self.shell.error_details_open {
            if let Some(error) = self.shell.preview_error.clone() {
                let mut open = true;
                egui::Window::new("Preview error details")
                    .open(&mut open)
                    .resizable(true)
                    .default_size(egui::vec2(640.0, 360.0))
                    .show(ui.ctx(), |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Full diagnostic output:");
                            if ui.button("Copy details").clicked() {
                                ui.ctx().copy_text(error.clone());
                            }
                        });
                        let mut details = error.clone();
                        ui.add(
                            egui::TextEdit::multiline(&mut details)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY)
                                .desired_rows(14),
                        );
                    });
                self.shell.error_details_open = open;
            } else {
                self.shell.error_details_open = false;
            }
        }
    }

    fn workspace(&mut self, ui: &mut egui::Ui, chrome: bool) {
        let p = self.shell.theme.palette();
        egui::CentralPanel::default()
            .frame(frame(p.workspace))
            .show(ui, |ui| {
                if chrome {
                    let bar = egui::Frame::new().fill(p.docbar).show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                        ui.horizontal_wrapped(|ui| {
                            let tabs = self.shell.tabs.clone();
                            for id in tabs {
                                let active = id == self.active;
                                let title = self.shell.title(id);
                                let tile = egui::Frame::new()
                                    .fill(if active { p.workspace } else { p.docbar })
                                    .inner_margin(egui::Margin::symmetric(8, 5))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            let tab_text = if active {
                                                RichText::new(title.as_str()).strong()
                                            } else {
                                                RichText::new(title.as_str()).color(p.secondary)
                                            };
                                            if ui.selectable_label(active, tab_text).clicked() {
                                                self.shell.activate(&mut self.active, id);
                                                self.shell.properties = false;
                                            }
                                            ui.add_space(4.0);
                                            if icon_button(
                                                ui,
                                                Glyph::Close,
                                                &format!("Close {title}"),
                                                false,
                                                egui::vec2(16.0, 16.0),
                                                p.selected,
                                                p.tab_indicator,
                                            )
                                            .clicked()
                                            {
                                                self.shell.close(&mut self.active, id);
                                            }
                                        });
                                    });
                                let r = tile.response.rect;
                                ui.painter().line_segment(
                                    [r.right_top(), r.right_bottom()],
                                    egui::Stroke::new(1.0, p.border),
                                );
                                if active {
                                    ui.painter().line_segment(
                                        [r.left_top(), r.right_top()],
                                        egui::Stroke::new(2.0, p.tab_indicator),
                                    );
                                }
                            }
                        });
                    });
                    let br = bar.response.rect;
                    ui.painter().line_segment(
                        [br.left_bottom(), br.right_bottom()],
                        egui::Stroke::new(1.0, p.border),
                    );
                    ui.add_space(2.0);
                }
                let tabs = self.shell.tabs.clone();
                if tabs.is_empty() {
                    ui.centered_and_justified(|ui| {
                        ui.weak("Select a file in Explorer");
                    });
                    return;
                }
                let available = ui.available_size().max(egui::vec2(1.0, 1.0));
                let n = tabs.len() as f32;
                let sep = 2.0;
                match self.mode {
                    0 => self.pane(ui, self.active, available),
                    1 => {
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                            let size = egui::vec2(
                                ((available.x - (n - 1.0) * sep) / n).max(1.0),
                                available.y,
                            );
                            for (pos, i) in tabs.into_iter().enumerate() {
                                if pos > 0 {
                                    let (rect, _) = ui.allocate_exact_size(
                                        egui::vec2(sep, available.y),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().rect_filled(rect, 0.0, p.border);
                                }
                                self.pane(ui, i, size);
                            }
                        });
                    }
                    _ => {
                        ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                        let size = egui::vec2(
                            available.x,
                            ((available.y - (n - 1.0) * sep) / n).max(1.0),
                        );
                        for (pos, i) in tabs.into_iter().enumerate() {
                            if pos > 0 {
                                let (rect, _) = ui.allocate_exact_size(
                                    egui::vec2(available.x, sep),
                                    egui::Sense::hover(),
                                );
                                ui.painter().rect_filled(rect, 0.0, p.border);
                            }
                            self.pane(ui, i, size);
                        }
                    }
                }
            });
    }
}

fn format_mmss(secs: f32) -> String {
    let total = secs.max(0.0).round() as u64;
    format!("{:02}:{:02}", total / 60, total % 60)
}

#[derive(Clone, Copy)]
enum FileCategory {
    Pdf,
    Excel,
    Document,
    Drawing,
    Ifc,
    Model3d,
    Image,
    Audio,
    Video,
    Code,
    Archive,
    Other,
}

fn classify_file(path: &Path) -> FileCategory {
    let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
        return FileCategory::Other;
    };
    match ext.to_ascii_lowercase().as_str() {
        "pdf" => FileCategory::Pdf,
        "xlsx" | "xlsm" | "xlsb" | "xls" | "ods" | "csv" => FileCategory::Excel,
        "doc" | "docx" | "rtf" | "odt" | "txt" | "md" => FileCategory::Document,
        "dwg" | "dxf" => FileCategory::Drawing,
        "ifc" => FileCategory::Ifc,
        "glb" | "gltf" | "obj" | "fbx" | "stl" | "step" | "stp" | "3ds" | "rvt" | "nwd"
        | "nwc" => FileCategory::Model3d,
        "png" | "jpg" | "jpeg" | "bmp" | "gif" | "tif" | "tiff" | "webp" | "ico" | "tga"
        | "svg" => FileCategory::Image,
        "mp3" | "wav" | "ogg" | "flac" | "m4a" | "aac" | "wma" => FileCategory::Audio,
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "m4v" => FileCategory::Video,
        "html" | "htm" | "css" | "js" | "ts" | "jsx" | "tsx" | "rs" | "py" | "json" | "toml"
        | "yaml" | "yml" | "xml" | "c" | "cpp" | "h" | "hpp" | "cs" | "java" | "go" | "sh"
        | "ps1" | "sql" => FileCategory::Code,
        "zip" | "rar" | "7z" | "tar" | "gz" => FileCategory::Archive,
        _ => FileCategory::Other,
    }
}

fn pinned_root_button(
    ui: &mut egui::Ui,
    root: &Path,
    active: bool,
    p: super::theme::Palette,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(37.0, 36.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let paint = ui.painter();
        let bg = if response.hovered() {
            p.hover
        } else if active {
            p.activity_selected
        } else {
            Color32::TRANSPARENT
        };
        paint.rect_filled(rect, 2.0, bg);
        if active {
            paint.line_segment(
                [rect.left_top(), rect.left_bottom()],
                egui::Stroke::new(2.0, p.activity_indicator),
            );
        }
        let c = rect.center();
        let fill = Color32::from_rgb(215, 170, 75);
        let tab = egui::Rect::from_min_size(
            egui::pos2(c.x - 9.0, c.y - 9.0),
            egui::vec2(8.0, 3.5),
        );
        let body = egui::Rect::from_min_size(
            egui::pos2(c.x - 9.0, c.y - 6.0),
            egui::vec2(18.0, 14.0),
        );
        paint.rect_filled(tab, 1.0, fill);
        paint.rect_filled(body, 2.0, fill);
        let name = root
            .file_name()
            .map(|v| v.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.display().to_string());
        let initial: String = name
            .chars()
            .next()
            .map(|ch| ch.to_uppercase().collect())
            .unwrap_or_default();
        paint.text(
            egui::pos2(c.x, c.y + 1.5),
            egui::Align2::CENTER_CENTER,
            initial,
            egui::FontId::proportional(11.0),
            Color32::from_rgb(60, 45, 15),
        );
    }
    response.on_hover_text(root.display().to_string())
}

fn draw_file_type_icon(ui: &mut egui::Ui, path: &Path, neutral: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let at = |x: f32, y: f32| egui::pos2(c.x + x, c.y + y);
    let cat = classify_file(path);
    match cat {
        FileCategory::Pdf => {
            let col = Color32::from_rgb(220, 82, 82);
            let box_r = egui::Rect::from_center_size(c, egui::vec2(11.0, 13.0));
            p.rect_stroke(box_r, 1.5, egui::Stroke::new(1.2, col), egui::StrokeKind::Inside);
            p.rect_filled(
                egui::Rect::from_min_size(egui::pos2(box_r.left() + 1.5, c.y - 1.5), egui::vec2(8.0, 4.0)),
                0.5,
                col,
            );
        }
        FileCategory::Excel => {
            let col = Color32::from_rgb(65, 168, 102);
            let box_r = egui::Rect::from_center_size(c, egui::vec2(12.0, 12.0));
            let s = egui::Stroke::new(1.1, col);
            p.rect_stroke(box_r, 1.0, s, egui::StrokeKind::Inside);
            p.line_segment([egui::pos2(box_r.left(), c.y - 1.5), egui::pos2(box_r.right(), c.y - 1.5)], s);
            p.line_segment([egui::pos2(box_r.left(), c.y + 2.5), egui::pos2(box_r.right(), c.y + 2.5)], s);
            p.line_segment([egui::pos2(c.x - 1.0, box_r.top()), egui::pos2(c.x - 1.0, box_r.bottom())], s);
        }
        FileCategory::Document => {
            let col = Color32::from_rgb(82, 148, 226);
            let box_r = egui::Rect::from_center_size(c, egui::vec2(11.0, 13.0));
            let s = egui::Stroke::new(1.1, col);
            p.rect_stroke(box_r, 1.5, s, egui::StrokeKind::Inside);
            p.line_segment([at(-3.0, -2.5), at(3.0, -2.5)], s);
            p.line_segment([at(-3.0, 0.5), at(3.0, 0.5)], s);
            p.line_segment([at(-3.0, 3.5), at(1.5, 3.5)], s);
        }
        FileCategory::Drawing => {
            let col = Color32::from_rgb(56, 184, 195);
            let s = egui::Stroke::new(1.2, col);
            p.rect_stroke(
                egui::Rect::from_center_size(c, egui::vec2(12.5, 11.0)),
                1.0,
                s,
                egui::StrokeKind::Inside,
            );
            p.line_segment([at(-4.0, 3.0), at(4.0, -3.0)], s);
            p.circle_stroke(at(-2.5, -1.8), 1.8, s);
        }
        FileCategory::Ifc | FileCategory::Model3d => {
            let col = if matches!(cat, FileCategory::Ifc) {
                Color32::from_rgb(106, 142, 240)
            } else {
                Color32::from_rgb(165, 114, 232)
            };
            let s = egui::Stroke::new(1.15, col);
            let top = at(0.0, -5.8);
            let tl = at(-5.2, -2.8);
            let tr = at(5.2, -2.8);
            let bl = at(-5.2, 3.2);
            let br = at(5.2, 3.2);
            let bot = at(0.0, 6.0);
            let mid = at(0.0, 0.2);
            for (a, b) in [
                (top, tr), (tr, br), (br, bot), (bot, bl), (bl, tl), (tl, top),
                (tl, mid), (tr, mid), (mid, bot),
            ] {
                p.line_segment([a, b], s);
            }
        }
        FileCategory::Image => {
            let col = Color32::from_rgb(224, 154, 68);
            let s = egui::Stroke::new(1.15, col);
            p.rect_stroke(
                egui::Rect::from_center_size(c, egui::vec2(12.5, 10.5)),
                1.2,
                s,
                egui::StrokeKind::Inside,
            );
            p.circle_filled(at(-3.0, -2.0), 1.3, col);
            p.line_segment([at(-4.5, 3.5), at(-1.0, 0.0)], s);
            p.line_segment([at(-1.0, 0.0), at(1.2, 2.0)], s);
            p.line_segment([at(1.2, 2.0), at(3.2, -0.5)], s);
            p.line_segment([at(3.2, -0.5), at(5.0, 3.5)], s);
        }
        FileCategory::Audio => {
            let col = Color32::from_rgb(223, 107, 158);
            p.circle_filled(at(-3.0, 3.8), 2.1, col);
            p.circle_filled(at(3.2, 2.5), 2.1, col);
            p.line_segment([at(-1.2, 3.8), at(-1.2, -4.5)], egui::Stroke::new(1.4, col));
            p.line_segment([at(5.0, 2.5), at(5.0, -5.5)], egui::Stroke::new(1.4, col));
            p.line_segment([at(-1.2, -4.5), at(5.0, -5.5)], egui::Stroke::new(2.0, col));
        }
        FileCategory::Video => {
            let col = Color32::from_rgb(224, 108, 85);
            p.rect_stroke(
                egui::Rect::from_center_size(c, egui::vec2(13.0, 10.0)),
                1.5,
                egui::Stroke::new(1.2, col),
                egui::StrokeKind::Inside,
            );
            p.add(egui::Shape::convex_polygon(
                vec![at(-2.0, -2.8), at(-2.0, 2.8), at(3.2, 0.0)],
                col,
                egui::Stroke::NONE,
            ));
        }
        FileCategory::Code => {
            let col = Color32::from_rgb(92, 184, 150);
            let s = egui::Stroke::new(1.3, col);
            p.line_segment([at(-2.2, -3.5), at(-5.5, 0.0)], s);
            p.line_segment([at(-5.5, 0.0), at(-2.2, 3.5)], s);
            p.line_segment([at(2.2, -3.5), at(5.5, 0.0)], s);
            p.line_segment([at(5.5, 0.0), at(2.2, 3.5)], s);
            p.line_segment([at(0.8, -4.0), at(-0.8, 4.0)], s);
        }
        FileCategory::Archive => {
            let col = Color32::from_rgb(201, 162, 75);
            let s = egui::Stroke::new(1.2, col);
            let box_r = egui::Rect::from_center_size(c, egui::vec2(12.0, 11.5));
            p.rect_stroke(box_r, 1.2, s, egui::StrokeKind::Inside);
            p.line_segment([egui::pos2(box_r.left(), c.y - 2.0), egui::pos2(box_r.right(), c.y - 2.0)], s);
            p.line_segment([at(0.0, -2.0), at(0.0, 4.5)], s);
        }
        FileCategory::Other => {
            let box_r = egui::Rect::from_center_size(c, egui::vec2(10.5, 12.5));
            p.rect_stroke(
                box_r,
                1.2,
                egui::Stroke::new(1.1, neutral),
                egui::StrokeKind::Inside,
            );
        }
    }
    response
}

fn standard_user_folders() -> Vec<(String, PathBuf)> {
    let base = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);
    let Some(home) = base else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for name in ["Desktop", "Documents", "Downloads", "Pictures", "Music", "Videos"] {
        let p = home.join(name);
        if p.is_dir() {
            out.push((name.to_owned(), p));
        }
    }
    out
}

fn extract_zip_to_dir(zip_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let file = std::fs::File::open(zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dest_dir).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out_path = dest_dir.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out_file = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out_file).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spreadsheet_columns_and_range_copy_keep_excel_coordinates() {
        assert_eq!(spreadsheet_column_name(0), "A");
        assert_eq!(spreadsheet_column_name(25), "Z");
        assert_eq!(spreadsheet_column_name(26), "AA");
        assert_eq!(spreadsheet_column_name(701), "ZZ");
        let sheet = super::super::xlsx_preview::Sheet {
            name: "Sheet".into(),
            rows: vec![
                vec!["A1".into(), "tab\tvalue".into()],
                vec!["quote\"value".into(), "line\nbreak".into()],
            ],
            columns: 2,
            clipped: false,
            merged: Vec::new(),
        };
        assert_eq!(
            selection_tsv(&sheet, CellRange::new((0, 0), (1, 1))).unwrap(),
            "A1\t\"tab\tvalue\"\r\n\"quote\"\"value\"\t\"line\nbreak\"",
        );
    }

    #[test]
    fn excel_auto_fit_uses_full_cell_text_with_a_safe_width_limit() {
        let sheet = super::super::xlsx_preview::Sheet {
            name: "Sheet".into(),
            rows: vec![
                vec!["x".into(), "short".into(), "long".repeat(100)],
                vec!["".into(), "wider text".into(), String::new()],
            ],
            columns: 3,
            clipped: false,
            merged: Vec::new(),
        };
        assert_eq!(auto_fit_column_width(&sheet, 0), EXCEL_MIN_COLUMN_WIDTH);
        assert!(auto_fit_column_width(&sheet, 1) > auto_fit_column_width(&sheet, 0));
        assert_eq!(auto_fit_column_width(&sheet, 2), EXCEL_MAX_COLUMN_WIDTH);
    }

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
        assert_eq!(
            visible_file_range(&ordered, Some(&ordered[0]), &ordered[2]),
            Some((expected.clone(), true))
        );
        assert_eq!(
            visible_file_range(&ordered, Some(&ordered[2]), &ordered[0]),
            Some((expected, true))
        );
        assert_eq!(
            visible_file_range(&ordered, Some(Path::new("hidden.txt")), &ordered[3]),
            Some((BTreeSet::from([ordered[3].clone()]), false))
        );
        assert!(visible_file_range(&ordered, Some(&ordered[0]), Path::new("hidden.txt")).is_none());
    }

    #[test]
    fn pin_temporarily_changes_tree_root_and_unpin_restores_selection_without_favoriting() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let base = std::env::temp_dir().join(format!("cai-pin-{}-{stamp}", std::process::id()));
        let prior = base.join("prior");
        let pinned = base.join("pinned");
        std::fs::create_dir_all(&prior).unwrap();
        std::fs::create_dir_all(&pinned).unwrap();
        let mut shell = Shell::new(&base, Mode::Dark, None, false);
        assert!(shell.browse(prior.clone()));
        shell.selected_folder = Some(prior.clone());
        let selected = prior.join("selected.txt");
        shell.selected_files.insert(selected.clone());
        shell.range_anchor = Some(selected.clone());
        shell.favorite(prior.clone());

        shell.pin_folder(pinned.clone());

        assert_eq!(shell.folder, pinned);
        assert!(shell.pin.is_some());
        assert_eq!(shell.selected_folder.as_deref(), Some(pinned.as_path()));
        assert_eq!(shell.favorite_paths, vec![prior.clone()]);
        assert!(shell.selected_files.is_empty());
        assert!(shell.browse(pinned.clone()));
        assert!(
            shell.pin.is_some(),
            "refreshing the pinned root should not unpin it"
        );

        shell.unpin_folder();

        assert_eq!(shell.folder, prior);
        assert_eq!(shell.selected_folder.as_deref(), Some(prior.as_path()));
        assert_eq!(shell.selected_files, BTreeSet::from([selected.clone()]));
        assert_eq!(shell.range_anchor.as_deref(), Some(selected.as_path()));
        assert_eq!(shell.favorite_paths, vec![base.join("prior")]);
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn pasted_folder_paths_accept_shell_quotes_and_reject_empty_input() {
        assert_eq!(
            folder_path_from_input(r#"  "C:\Project Files"  "#),
            Some(PathBuf::from(r"C:\Project Files"))
        );
        assert_eq!(
            folder_path_from_input("'folder name'"),
            Some(PathBuf::from("folder name"))
        );
        assert_eq!(folder_path_from_input("  "), None);
        assert!(is_home_location(r#" "this pc" "#));
        assert!(!is_home_location("C:\\Project"));
    }

    #[test]
    fn home_shows_the_virtual_drive_root_without_losing_the_last_folder() {
        let current = std::env::temp_dir();
        let mut shell = Shell::new(&current, Mode::Dark, None, false);
        shell.selected_folder = Some(current.join("child"));

        shell.go_home();

        assert!(shell.at_home);
        assert_eq!(shell.folder, current);
        assert_eq!(shell.folder_text, "This PC");
        assert!(shell.selected_folder.is_none());
        assert!(shell.browse(current.clone()));
        assert!(!shell.at_home);
        assert_eq!(shell.folder, current);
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
    fn batch_copy_reports_collisions_before_starting_any_transfer() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("cai-copy-batch-{}-{stamp}", std::process::id()));
        let dest = root.join("out");
        std::fs::create_dir_all(&dest).unwrap();
        let a = root.join("a.txt");
        let b = root.join("b.txt");
        std::fs::write(&a, "copy").unwrap();
        std::fs::write(&b, "next file").unwrap();
        std::fs::write(dest.join("a.txt"), "preserve").unwrap();
        let result = copy_batch(&[a.clone(), b], &dest, false);
        let got = (
            std::fs::read_to_string(dest.join("a.txt")).unwrap(),
            dest.join("b.txt").exists(),
            std::fs::read_to_string(&a).unwrap(),
            std::fs::read_to_string(&root.join("b.txt")).unwrap(),
        );
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(result.copied, 0);
        assert!(result.first_error.unwrap().contains("a.txt"));
        assert_eq!(
            got,
            ("preserve".into(), false, "copy".into(), "next file".into())
        );
    }

    #[test]
    fn normal_shell_starts_on_empty_folder_without_demo_tabs_or_fixtures() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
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
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("cai-tabs-{}-{t}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        struct Cleanup(PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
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
        shell.pending_raster = Some(PendingRaster {
            path: path.clone(),
            kind: PreviewKind::Pdf,
            destination: RasterDestination::Open { new_tab: false },
            pdf_width: super::super::pdf_preview::INITIAL_RENDER_WIDTH,
            discarded: false,
            result,
        });
        shell.open(&mut active, 1, true);
        tx.send(Ok(Decoded::Raster(RenderedRaster {
            image: image::RgbaImage::new(1, 1),
            pages: Some(3),
        })))
        .unwrap();
        shell.poll_raster(&ctx, &mut active, None);
        assert_eq!(active, 1);
        assert_eq!(shell.tabs, vec![0, 1]);
        assert!(shell.documents.is_empty());
        let (tx, result) = mpsc::channel();
        shell.pending_raster = Some(PendingRaster {
            path,
            kind: PreviewKind::Pdf,
            destination: RasterDestination::Open { new_tab: false },
            pdf_width: super::super::pdf_preview::INITIAL_RENDER_WIDTH,
            discarded: false,
            result,
        });
        tx.send(Err("render failed".to_owned())).unwrap();
        shell.poll_raster(&ctx, &mut active, None);
        assert_eq!(active, 1);
        assert_eq!(shell.tabs, vec![0, 1]);
        assert!(
            shell
                .preview_error
                .as_deref()
                .unwrap()
                .contains("render failed")
        );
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
        shell.fit_width(1);
        shell.set_raster_view(1, 2.0, egui::vec2(12.0, -7.0));
        assert_eq!(shell.raster_fit(1), RasterFit::Width);
        assert_eq!(shell.raster_pan(1), egui::vec2(12.0, -7.0));
        shell.fit_page(1);
        assert_eq!(shell.raster_fit(1), RasterFit::Page);
        assert_eq!(shell.raster_pan(1), egui::Vec2::ZERO);
        shell.close(&mut active, 1);
        assert_eq!(shell.raster_zoom(1), 1.0);
        assert_eq!(shell.raster_pan(1), egui::Vec2::ZERO);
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
    fn folder_mutations_are_blocked_when_they_would_stale_an_open_document_or_current_path() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "cai-protected-folder-{}-{stamp}",
            std::process::id()
        ));
        let open_folder = root.join("open-folder");
        std::fs::create_dir_all(&open_folder).unwrap();
        let open_file = open_folder.join("open.txt");
        std::fs::write(&open_file, "open").unwrap();
        let mut shell = Shell::new(&root, Mode::Dark, None, false);
        shell.documents.insert(
            55,
            Document {
                path: open_file,
                body: DocumentBody::Text("open".into()),
            },
        );
        assert!(shell.path_is_protected(&open_folder));

        let current = root.join("current");
        std::fs::create_dir(&current).unwrap();
        let unrelated = root.join("unrelated");
        std::fs::create_dir(&unrelated).unwrap();
        shell.folder = current.clone();
        assert!(shell.path_is_protected(&current));
        assert!(shell.path_is_protected(&root));
        assert!(!shell.path_is_protected(&unrelated));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn moving_a_folder_remaps_favorites_and_the_current_browser_path() {
        let old = PathBuf::from("/tmp/cai-old-folder");
        let new = PathBuf::from("/tmp/cai-new-folder");
        let mut shell = Shell::new(&std::env::temp_dir(), Mode::Dark, None, false);
        shell.folder = old.join("current");
        shell.favorite_paths = vec![old.clone(), old.join("saved")];

        shell.remap_folder_paths(&old, &new);

        assert_eq!(shell.folder, new.join("current"));
        assert_eq!(shell.favorite_paths, vec![new.clone(), new.join("saved")]);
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
                path: path.clone(),
                kind: PreviewKind::Pdf,
                destination,
                pdf_width: super::super::pdf_preview::INITIAL_RENDER_WIDTH,
                discarded: false,
                result,
            });
            assert!(tx.send(result_value).is_ok());
        };
        let ok = || {
            Ok(Decoded::Raster(RenderedRaster {
                image: image::RgbaImage::new(1, 1),
                pages: Some(2),
            }))
        };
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
        inject(
            &mut shell,
            RasterDestination::Page { tab, index: 0 },
            Err("read error".into()),
        );
        shell.poll_raster(&ctx, &mut active, None);
        assert_eq!(shell.pdf_page(tab).unwrap().index, 1);
        assert_eq!(shell.tabs, vec![0, tab]);
        assert_eq!(active, tab);
    }
}
