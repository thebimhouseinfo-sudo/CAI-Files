use std::{path::{Path, PathBuf}, sync::Arc};
use calamine::{Reader, open_workbook_auto};
use eframe::{egui, egui_glow};
use pdfium_render::prelude::*;
use three_d as td;
type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

fn bundle() -> Fallible<PathBuf> {
    Ok(std::env::current_exe()?.parent().ok_or("missing executable parent")?.to_path_buf())
}

// The decoder is invoked only on the bundled, authored test fixture.
// Production cancellation/timeouts and arbitrary document handling are NOT implemented.
fn pdf_worker(base: &Path) -> Fallible<()> {
    let pdfium = Pdfium::new(Pdfium::bind_to_library(base.join("pdfium.dll"))?);
    let doc = pdfium.load_pdf_from_file(&base.join("fixtures/sample.pdf"), None)?;
    let page = doc.pages().get(0)?;
    let bitmap = page.render_with_config(&PdfRenderConfig::new().set_target_width(900).set_maximum_height(1200))?;
    let mut png = std::io::Cursor::new(Vec::new());
    bitmap.as_image()?.write_to(&mut png, image::ImageFormat::Png)?;
    use std::io::Write;
    std::io::stdout().lock().write_all(png.get_ref())?;
    Ok(())
}
fn workbook(base: &Path) -> Fallible<Vec<Vec<String>>> {
    let mut book = open_workbook_auto(base.join("fixtures/sample.xlsx"))?;
    let name = book.sheet_names().first().ok_or("empty workbook")?.clone();
    let range = book.worksheet_range(&name)?;
    Ok(range.rows().map(|r| r.iter().map(ToString::to_string).collect()).collect())
}
fn cpu_model(base: &Path) -> Fallible<td::CpuModel> {
    let p = base.join("fixtures/sample.glb");
    let mut assets = three_d_asset::io::load(&[&p])?;
    Ok(assets.deserialize(&p)?)
}
fn raster(base: &Path) -> Fallible<image::RgbaImage> {
    let exe = std::env::current_exe()?;
    let result = std::process::Command::new(exe).arg("--pdf-worker").output()?;
    if !result.status.success() { return Err(format!("PDF worker exit {:?}: {}", result.status.code(), String::from_utf8_lossy(&result.stderr)).into()); }
    let img = image::load_from_memory(&result.stdout)?.to_rgba8();
    if img.width() == 0 || img.height() == 0 { return Err("empty raster".into()); }
    let _ = base;
    Ok(img)
}
fn check(base: &Path) -> Fallible<()> {
    let rows = workbook(base)?;
    if rows.len() != 4 || rows[1][0] != "AHU-01" || rows[3][0] != "FCU-02" { return Err("workbook values differ".into()); }
    let model = cpu_model(base)?;
    if model.geometries.len() < 2 { return Err("expected at least two model primitives".into()); }
    let pdf = raster(base)?;
    if !pdf.pixels().any(|p| p.0[0] < 80 && p.0[1] < 80 && p.0[2] < 80) { return Err("PDF raster has no dark marks".into()); }
    println!("PASS: workbook rows={}, GLB primitives={}, PDF raster={}x{}; no GUI/GPU claim", rows.len(), model.geometries.len(), pdf.width(), pdf.height());
    Ok(())
}

struct Scene { context: td::Context, model: td::Model<td::ColorMaterial> }
struct Probe {
    mode: usize,
    active: usize,
    rows: Vec<Vec<String>>,
    pdf: egui::TextureHandle,
    scene: Arc<egui::mutex::Mutex<Scene>>,
    yaw: f32,
    pitch: f32,
    distance: f32,
    visible: [bool; 2],
}
impl Probe {
    fn new(cc: &eframe::CreationContext<'_>, base: &Path) -> Fallible<Self> {
        let img = raster(base)?;
        let pdf = cc.egui_ctx.load_texture("sample-pdf", egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()), egui::TextureOptions::LINEAR);
        let rows = workbook(base)?;
        let cpu = cpu_model(base)?;
        let context = td::Context::from_gl_context(cc.gl.as_ref().ok_or("glow context unavailable")?.clone())?;
        let model = td::Model::<td::ColorMaterial>::new(&context, &cpu)?;
        Ok(Self { mode: 1, active: 2, rows, pdf, scene: Arc::new(egui::mutex::Mutex::new(Scene { context, model })), yaw: 0.6, pitch: 0.45, distance: 8.0, visible: [true; 2] })
    }
    fn pane(&mut self, ui: &mut egui::Ui, index: usize, size: egui::Vec2) {
        let title = ["PDF | sample.pdf", "Excel | sample.xlsx", "3D | sample.glb"][index];
        ui.push_id(index, |ui| {
            let area = egui::Rect::from_min_size(ui.next_widget_position(), size);
            ui.scope_builder(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
                ui.set_clip_rect(ui.clip_rect().intersect(area));
                if ui.selectable_label(self.active == index, title).clicked() { self.active = index; }
                ui.separator();
                match index {
                    0 => {
                        let available = ui.available_size().max(egui::vec2(1.0, 1.0));
                        let native = self.pdf.resolution_vec2();
                        let scale = (available.x / native.x).min(available.y / native.y).min(1.0);
                        if ui.add(egui::Image::new((self.pdf.id(), native * scale)).sense(egui::Sense::click())).clicked() { self.active = index; }
                    }
                    1 => {
                        egui::ScrollArea::both().show(ui, |ui| {
                            egui::Grid::new("sheet").striped(true).show(ui, |ui| {
                                for row in &self.rows {
                                    for value in row { if ui.selectable_label(false, value).clicked() { self.active = index; } }
                                    ui.end_row();
                                }
                            });
                        });
                    }
                    _ => {
                        ui.horizontal_wrapped(|ui| {
                            ui.checkbox(&mut self.visible[0], "AHU");
                            ui.checkbox(&mut self.visible[1], "FCU");
                            if ui.button("Fit").clicked() { self.distance = 8.0; self.yaw = 0.6; self.pitch = 0.45; }
                        });
                        let (rect, response) = ui.allocate_exact_size(ui.available_size().max(egui::vec2(1.0, 1.0)), egui::Sense::click_and_drag());
                        if response.clicked() || response.dragged() { self.active = index; }
                        if response.dragged() {
                            let d = response.drag_motion();
                            self.yaw += d.x * 0.008;
                            self.pitch = (self.pitch + d.y * 0.008).clamp(-1.4, 1.4);
                        }
                        if response.hovered() {
                            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
                            self.distance = (self.distance * (-wheel * 0.003).exp()).clamp(2.0, 30.0);
                        }
                        let (yaw, pitch, distance, visible) = (self.yaw, self.pitch, self.distance, self.visible);
                        let scene = Arc::clone(&self.scene);
                        ui.painter().add(egui::PaintCallback {
                            rect,
                            callback: Arc::new(egui_glow::CallbackFn::new(move |info, _| {
                                let v = info.viewport_in_pixels();
                                let clip = info.viewport.intersect(info.clip_rect);
                                let c = egui::epaint::ViewportInPixels::from_points(&clip, info.pixels_per_point, info.screen_size_px);
                                if v.width_px <= 0 || v.height_px <= 0 || c.width_px <= 0 || c.height_px <= 0 { return; }
                                let scene = scene.lock();
                                let viewport = td::Viewport { x: v.left_px, y: v.from_bottom_px, width: v.width_px as u32, height: v.height_px as u32 };
                                let scissor = td::ScissorBox { x: c.left_px, y: c.from_bottom_px, width: c.width_px as u32, height: c.height_px as u32 };
                                let eye = td::vec3(distance * pitch.cos() * yaw.sin(), distance * pitch.sin(), distance * pitch.cos() * yaw.cos());
                                let camera = td::Camera::new_perspective(viewport, eye, td::vec3(0.0, 0.0, 0.0), td::vec3(0.0, 1.0, 0.0), td::degrees(45.0), 0.1, 100.0);
                                let target = td::RenderTarget::screen(&scene.context, info.screen_size_px[0], info.screen_size_px[1]);
                                target.clear_partially(scissor, td::ClearState::color_and_depth(0.09, 0.12, 0.16, 1.0, 1.0));
                                let objects = scene.model.iter().enumerate().filter(|(i, _)| visible.get(*i).copied().unwrap_or(true)).map(|(_, m)| m as &dyn td::Object);
                                target.render_partially(scissor, &camera, objects, &[]);
                            })),
                        });
                    }
                }
            });
        });
    }
}
impl eframe::App for Probe {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("CAI | M0 Mixed Viewer Spike");
            ui.label("Bundled test fixtures only • Native Rust • not production");
            ui.horizontal(|ui| {
                for (i, label) in ["Single View", "Tile Vertical", "Tile Horizontal"].iter().enumerate() {
                    ui.selectable_value(&mut self.mode, i, *label);
                }
                ui.separator();
                for (i, label) in ["PDF", "Excel", "3D"].iter().enumerate() { ui.selectable_value(&mut self.active, i, *label); }
            });
            ui.separator();
            let available = ui.available_size().max(egui::vec2(1.0, 1.0));
            let gap = ui.spacing().item_spacing;
            match self.mode {
                0 => self.pane(ui, self.active, available),
                1 => { ui.horizontal_top(|ui| {
                    let size = egui::vec2(((available.x-2.0*gap.x)/3.0).max(1.0), available.y);
                    for i in 0..3 { self.pane(ui, i, size); }
                }); }
                _ => {
                    let size = egui::vec2(available.x, ((available.y-2.0*gap.y)/3.0).max(1.0));
                    for i in 0..3 { self.pane(ui, i, size); }
                }
            }
        });
    }
}
fn run() -> Fallible<()> {
    let base = bundle()?;
    match std::env::args().nth(1).as_deref() {
        Some("--pdf-worker") => pdf_worker(&base),
        Some("--self-test") => check(&base),
        _ => {
            eframe::run_native("CAI M0 Mixed", eframe::NativeOptions {
                renderer: eframe::Renderer::Glow,
                depth_buffer: 24,
                viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 750.0]),
                ..Default::default()
            }, Box::new(move |cc| Ok(Box::new(Probe::new(cc, &base).map_err(|e| std::io::Error::other(e.to_string()))?))))?;
            Ok(())
        }
    }
}
fn main() {
    if let Err(err) = run() { eprintln!("{err}"); std::process::exit(1); }
}
