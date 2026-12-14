use std::{path::{Path, PathBuf}, sync::Arc};
use calamine::{Reader, open_workbook_auto};
use eframe::{egui, egui_glow};
use three_d as td;
type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

fn bundle() -> Fallible<PathBuf> {
    Ok(std::env::current_exe()?.parent().ok_or("missing executable parent")?.to_path_buf())
}

mod pdf_worker;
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
mod pdf_preview;
fn raster(base: &Path) -> Fallible<image::RgbaImage> {
    pdf_preview::raster(&base.join("fixtures/sample.pdf"), 0).map_err(Into::into)
}
fn check(base: &Path) -> Fallible<()> {
    let rows = workbook(base)?;
    if rows.len() != 4 || rows[1][0] != "AHU-01" || rows[3][0] != "FCU-02" { return Err("workbook values differ".into()); }
    println!("PASS: workbook values");
    let model = cpu_model(base)?;
    if model.geometries.len() < 2 { return Err("expected at least two model primitives".into()); }
    println!("PASS: GLB primitive count");
    let pdf = raster(base)?;
    if !pdf.pixels().any(|p| p.0[0] < 80 && p.0[1] < 80 && p.0[2] < 80) { return Err("PDF raster has no dark marks".into()); }
    println!("PASS: workbook rows={}, GLB primitives={}, PDF raster={}x{}; no GUI/GPU claim", rows.len(), model.geometries.len(), pdf.width(), pdf.height());
    Ok(())
}

fn pan_delta(motion: egui::Vec2, height: f32, distance: f32, yaw: f32, pitch: f32) -> [f32; 3] {
    let scale = 2.0 * distance * (22.5_f32.to_radians()).tan() / height.max(1.0);
    let right = [yaw.cos(), 0.0, -yaw.sin()];
    let up = [-yaw.sin()*pitch.sin(), pitch.cos(), -yaw.cos()*pitch.sin()];
    std::array::from_fn(|axis| scale * (-motion.x * right[axis] + motion.y * up[axis]))
}

#[derive(Clone, Copy)]
struct CameraPose { target: [f32; 3], distance: f32, yaw: f32, pitch: f32, fit: f32, center: [f32; 3] }
impl CameraPose {
    fn new(center: [f32; 3], distance: f32) -> Self {
        Self { target: center, center, distance, fit: distance, yaw: 0.6, pitch: 0.45 }
    }
    fn reset(&mut self) { *self = Self::new(self.center, self.fit); }
}
struct IfcView {
    scene: Arc<egui::mutex::Mutex<Scene>>,
    pose: CameraPose,
    parts: std::collections::BTreeMap<u32, Vec<usize>>,
    globals: std::collections::BTreeMap<u32, String>,
    visible: ifc_scene::Visibility,
    triangles: usize,
}
impl IfcView {
    fn new(context: &td::Context, model: ifc_scene::IfcScene) -> Fallible<Self> {
        let gpu = td::Model::<td::ColorMaterial>::new(context, &model.model)?;
        let count = model.model.geometries.len();
        Ok(Self {
            scene: Arc::new(egui::mutex::Mutex::new(Scene { context: context.clone(), model: gpu })),
            pose: CameraPose::new(model.center, model.radius * 3.5),
            parts: model.parts_by_entity, globals: model.globals,
            visible: ifc_scene::Visibility::new(count), triangles: model.triangles,
        })
    }
}

struct Scene { context: td::Context, model: td::Model<td::ColorMaterial> }
mod folder_tree;
mod shell;
mod theme;
mod text_preview;
mod image_preview;
mod markup;
mod xlsx_preview;
mod ifc_scene;
struct Probe {
    shell: shell::Shell,
    mode: usize,
    active: usize,
    rows: Vec<Vec<String>>,
    pdf: Option<egui::TextureHandle>,
    scene: Option<Arc<egui::mutex::Mutex<Scene>>>,
    fixture_camera: CameraPose,
    visible: [bool; 2],
    gpu: Option<td::Context>,
    gpu_attempted: bool,
}
fn raster_extent(native: egui::Vec2, turns: u8) -> egui::Vec2 {
    if turns % 2 == 0 { native } else { egui::vec2(native.y, native.x) }
}

fn raster_uv(turns: u8) -> [[f32; 2]; 4] {
    let corners = [[0.,0.], [1.,0.], [1.,1.], [0.,1.]];
    std::array::from_fn(|corner| corners[(corner + 4 - usize::from(turns % 4)) % 4])
}

fn paint_raster(painter: &egui::Painter, texture: egui::TextureId, rect: egui::Rect, turns: u8, opacity: u8) {
    if opacity == 0 || !painter.clip_rect().intersects(rect) { return; }
    let mut mesh = egui::Mesh::with_texture(texture);
    let positions = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()];
    let color = egui::Color32::from_rgba_unmultiplied(255, 255, 255, opacity);
    mesh.vertices.extend(positions.into_iter().zip(raster_uv(turns)).map(|(pos, uv)| egui::epaint::Vertex {
        pos, uv: egui::pos2(uv[0], uv[1]), color,
    }));
    mesh.indices.extend([0, 1, 2, 0, 2, 3]);
    painter.add(egui::Shape::mesh(mesh));
}

fn show_raster(ui: &mut egui::Ui, texture: egui::TextureId, native: egui::Vec2, zoom: f32, turns: u8, markup: &mut markup::Markup, page: markup::Page, active: bool) -> bool {
    let extent = raster_extent(native, turns);
    let available = ui.available_size().max(egui::vec2(1.0, 1.0));
    let scale = (available.x / extent.x).min(available.y / extent.y).min(1.0) * zoom;
    egui::ScrollArea::both().show(ui, |ui| {
        let (rect, response) = ui.allocate_exact_size(extent * scale, egui::Sense::click());
        paint_raster(ui.painter(), texture, rect, turns, 255);
        let marked = markup.overlay(ui, &response, rect, turns, page, active);
        response.clicked() && !marked
    }).inner
}

impl Probe {
    fn new(cc: &eframe::CreationContext<'_>, base: &Path, demo: bool) -> Fallible<Self> {
        let stored = cc.storage.and_then(|s| s.get_string(theme::STORAGE_KEY));
        let theme = theme::Mode::read(stored.as_deref());
        theme.install(&cc.egui_ctx);
        let favorites = cc.storage.and_then(|s| s.get_string("cai.favorite-folders.v1"));
        // The normal Explorer never loads the bundled demo files or creates a 3D model at startup.
        let (rows, pdf, scene, gpu) = if demo {
            let img = raster(base)?;
            let pdf = cc.egui_ctx.load_texture("sample-pdf", egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw()), egui::TextureOptions::LINEAR);
            let rows = workbook(base)?;
            let cpu = cpu_model(base)?;
            let context = td::Context::from_gl_context(cc.gl.as_ref().ok_or("glow context unavailable")?.clone())?;
            let model = td::Model::<td::ColorMaterial>::new(&context, &cpu)?;
            (rows, Some(pdf), Some(Arc::new(egui::mutex::Mutex::new(Scene { context: context.clone(), model }))), Some(context))
        } else { (Vec::new(), None, None, None) };
        Ok(Self { shell: shell::Shell::new(base, theme, favorites, demo), mode: 0, active: 0, rows, pdf, scene,
            fixture_camera: CameraPose::new([0.0; 3], 8.0), visible: [true; 2], gpu, gpu_attempted: demo })
    }
    fn model_pane(&mut self, ui: &mut egui::Ui, index: usize) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size().max(egui::vec2(1.0, 1.0)), egui::Sense::click_and_drag());
        if response.clicked() || response.dragged() { self.shell.activate(&mut self.active, index); }
        let (pose, scene, visible) = if index == 2 {
            let Some(scene) = &self.scene else { return; };
            (&mut self.fixture_camera, Arc::clone(scene), self.visible.to_vec())
        } else if let Some(view) = self.shell.ifc_mut(index) {
            (&mut view.pose, Arc::clone(&view.scene), view.visible.snapshot())
        } else { return; };
        if response.dragged_by(egui::PointerButton::Secondary) {
            let delta = pan_delta(response.drag_motion(), rect.height(), pose.distance, pose.yaw, pose.pitch);
            for (target, movement) in pose.target.iter_mut().zip(delta) { *target += movement; }
            ui.ctx().request_repaint();
        } else if response.dragged_by(egui::PointerButton::Primary) && ui.input(|i| i.modifiers.shift) {
            let d = response.drag_motion();
            pose.yaw += d.x * 0.008;
            pose.pitch = (pose.pitch + d.y * 0.008).clamp(-1.4, 1.4);
        }
        if response.hovered() {
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            pose.distance = (pose.distance * (-wheel * 0.003).exp()).clamp(pose.fit * 0.25, pose.fit * 5.0);
        }
        let (yaw, pitch, distance, origin, fit) = (pose.yaw, pose.pitch, pose.distance, pose.target, pose.fit);
        let workspace = self.shell.theme.palette().workspace;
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
                let center = td::vec3(origin[0],origin[1],origin[2]);
                let eye = center + td::vec3(distance * pitch.cos() * yaw.sin(), distance * pitch.sin(), distance * pitch.cos() * yaw.cos());
                let camera = td::Camera::new_perspective(viewport, eye, center, td::vec3(0.0, 1.0, 0.0), td::degrees(45.0), fit * 0.001, fit * 100.0);
                let target = td::RenderTarget::screen(&scene.context, info.screen_size_px[0], info.screen_size_px[1]);
                target.clear_partially(scissor, td::ClearState::color_and_depth(f32::from(workspace.r())/255.0, f32::from(workspace.g())/255.0, f32::from(workspace.b())/255.0, 1.0, 1.0));
                let objects = scene.model.iter().enumerate().filter(|(i, _)| visible.get(*i).copied().unwrap_or(true)).map(|(_, m)| m as &dyn td::Object);
                target.render_partially(scissor, &camera, objects, &[]);
            })),
        });
    }
    fn raster_descriptor(&self, index: usize) -> Option<(egui::TextureId, egui::Vec2)> {
        let texture = if index == 0 { self.pdf.as_ref()? } else { self.shell.raster(index)? };
        Some((texture.id(), texture.resolution_vec2()))
    }

    fn raster_pane(&mut self, ui: &mut egui::Ui, index: usize) {
        let Some(primary) = self.raster_descriptor(index) else { return; };
        let turns = self.shell.raster_quarter_turns(index);
        let zoom = self.shell.raster_zoom(index);
        if let Some(compare) = self.shell.comparison(index) {
            if let Some(other) = self.raster_descriptor(compare.other) {
                let available = ui.available_size().max(egui::vec2(1.0, 1.0));
                let (viewport, response) = ui.allocate_exact_size(available, egui::Sense::click_and_drag());
                 let layers = [primary, other];
                let extent = layers.map(|(_, size)| raster_extent(size, turns));
                let union = extent[0].max(extent[1]);
                let scale = (viewport.width() / union.x).min(viewport.height() / union.y).min(1.0) * zoom;
                let mut compare = compare;
                if response.dragged_by(egui::PointerButton::Primary) {
                    self.shell.pan_comparison_top(index, response.drag_delta(), scale);
                    if let Some(updated) = self.shell.comparison(index) { compare = updated; }
                }
                let origin = viewport.center() - union * (scale * 0.5);
                let painter = ui.painter().with_clip_rect(viewport);
                let top_alpha = ((u16::from(compare.opacity) * 255 + 50) / 100) as u8;
                for (i, layer) in compare.layer_order().into_iter().enumerate() {
                    let rect = egui::Rect::from_min_size(origin + compare.screen_offset(layer, scale), extent[layer] * scale);
                    paint_raster(&painter, layers[layer].0, rect, turns, if i == 0 { 255 } else { top_alpha });
                }
                if response.clicked() { self.shell.activate(&mut self.active, index); }
                return;
            }
        }
        let page = self.shell.markup_page(index);
        if show_raster(ui, primary.0, primary.1, zoom, turns, &mut self.shell.markup, page, self.active == index) {
            self.shell.activate(&mut self.active, index);
        }
    }

    fn pane(&mut self, ui: &mut egui::Ui, index: usize, size: egui::Vec2) {
        let title = self.shell.title(index);
        ui.push_id(index, |ui| {
            let area = egui::Rect::from_min_size(ui.next_widget_position(), size);
            ui.scope_builder(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
                ui.set_clip_rect(ui.clip_rect().intersect(area));
                ui.set_min_size(size);
                if self.mode != 0 {
                    if ui.selectable_label(self.active == index, title.as_str()).clicked() { self.shell.activate(&mut self.active, index); }
                    ui.separator();
                }
                match index {
                    0 => self.raster_pane(ui, index),
                    1 => {
                        egui::ScrollArea::both().show(ui, |ui| {
                            egui::Grid::new("sheet").striped(true).show(ui, |ui| {
                                for row in &self.rows {
                                    for value in row { if ui.selectable_label(false, value).clicked() { self.shell.activate(&mut self.active, index); } }
                                    ui.end_row();
                                }
                            });
                        });
                    }
                    2 => self.model_pane(ui, index),
                    _ if self.shell.ifc(index).is_some() => self.model_pane(ui, index),
                    _ => {
                        if self.shell.raster(index).is_some() {
                            self.raster_pane(ui, index);
                        } else if let Some(sheet) = self.shell.sheet(index) {
                            ui.strong(format!("Sheet: {}", sheet.name));
                            if sheet.clipped { ui.weak("Partial preview: limited rows, columns or long cell values."); }
                            egui::ScrollArea::both().show(ui, |ui| {
                                egui::Grid::new("real-sheet").striped(true).show(ui, |ui| {
                                    for (line, row) in sheet.rows.iter().enumerate() {
                                        ui.weak((line + 1).to_string());
                                        for value in row { ui.add(egui::Label::new(value.as_str()).selectable(true)); }
                                        ui.end_row();
                                    }
                                });
                            });
                        } else if let Some(body) = self.shell.text(index) {
                            egui::ScrollArea::both().show(ui, |ui| {
                                ui.add(egui::Label::new(egui::RichText::new(body).monospace()).selectable(true));
                            });
                        }
                    }
                }
            });
        });
    }
}
impl eframe::App for Probe {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string(theme::STORAGE_KEY, self.shell.theme.stored().to_owned());
        storage.set_string("cai.favorite-folders.v1", self.shell.favorite_paths.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("\n"));
    }
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if !self.gpu_attempted && self.shell.needs_ifc_gpu() {
            self.gpu_attempted = true;
            self.gpu = frame.gl().and_then(|gl| td::Context::from_gl_context(gl.clone()).ok());
        }
        self.shell_frame(ui);
    }
}
fn run() -> Fallible<()> {
    let base = bundle()?;
    let mut args = std::env::args_os().skip(1);
    let verb = args.next();
    match verb.as_deref().and_then(|v| v.to_str()) {
        Some("--pdf-worker" | "--pdf-preview-check") => {
            let path = args.next().map(PathBuf::from).ok_or("expected PDF path")?;
            let page: u32 = args.next().ok_or("expected zero-based page number")?
                .to_str().ok_or("invalid page number")?.parse()?;
            if args.next().is_some() { return Err("unexpected PDF argument".into()); }
            if verb.as_deref().and_then(|v| v.to_str()) == Some("--pdf-worker") {
                pdf_worker::render(&base, &path, page)
            } else {
                let rendered = pdf_preview::render(&path, page)?;
                println!("PASS: selected PDF page {page} raster={}x{} pages={}", rendered.image.width(), rendered.image.height(), rendered.pages);
                Ok(())
            }
        }
        Some("--ifc-preview-check") => {
            let path = args.next().map(PathBuf::from).ok_or("expected IFC path")?;
            let scene = ifc_scene::load(&path)?;
            let mapped = scene.parts_by_entity.iter().all(|(id, parts)| parts.iter().all(|&part| {
                scene.model.geometries.get(part).is_some_and(|entry| entry.name == format!("#{id}"))
            }));
            if !mapped { return Err("IFC source-to-mesh mapping is invalid".into()); }
            println!("ifc={} entities={} primitives={} triangles={} #30={}", scene.model.name,
                scene.parts_by_entity.len(), scene.model.geometries.len(), scene.triangles,
                scene.globals.get(&30).map(String::as_str).unwrap_or("-"));
            Ok(())
        }
        Some("--xlsx-preview-check") => {
            let path = args.next().map(PathBuf::from).ok_or("expected XLSX path")?;
            let sheet = xlsx_preview::load(&path).map_err(std::io::Error::other)?;
            let first = sheet.rows.first().and_then(|row| row.first()).map(String::as_str).unwrap_or("");
            println!("sheet={} first={} rows={} clipped={}", sheet.name, first, sheet.rows.len(), sheet.clipped);
            Ok(())
        }
        Some("--self-test") => check(&base),
        mode => {
            let demo = mode == Some("--demo");
            eframe::run_native("CAI-Files", eframe::NativeOptions {
                renderer: eframe::Renderer::Glow,
                depth_buffer: 24,
                viewport: egui::ViewportBuilder::default().with_app_id("CAI-Files").with_inner_size([1200.0, 750.0]),
                ..Default::default()
            }, Box::new(move |cc| Ok(Box::new(Probe::new(cc, &base, demo).map_err(|e| std::io::Error::other(e.to_string()))?))))?;
            Ok(())
        }
    }
}
fn main() {
    if let Err(err) = run() { eprintln!("{err}"); std::process::exit(1); }
}

#[cfg(test)]
mod camera_tests {
    use super::*;
    #[test]
    fn pan_moves_target_in_camera_plane_with_drag_direction() {
        let drag = egui::vec2(12.0, 18.0);
        let flat = pan_delta(drag, 600.0, 8.0, 0.0, 0.0);
        assert!(flat[0] < 0.0 && flat[1] > 0.0);
        assert_eq!(flat[2], 0.0);
        let rotated = pan_delta(egui::vec2(12.0, 0.0), 600.0, 8.0, std::f32::consts::FRAC_PI_2, 0.0);
        assert!(rotated[0].abs() < 1e-6 && rotated[2] > 0.0);
        let reversed = pan_delta(-drag, 600.0, 8.0, 0.0, 0.0);
        for (a,b) in flat.into_iter().zip(reversed) { assert!((a+b).abs() < 1e-6); }
    }
}

#[cfg(test)]
mod raster_rotation_tests {
    use super::*;

    #[test]
    fn clockwise_quarter_turn_swaps_extent_and_samples_bottom_left_at_top_left() {
        let native = egui::vec2(640.0, 480.0);
        assert_eq!(raster_extent(native, 1), egui::vec2(480.0, 640.0));
        assert_eq!(raster_extent(native, 2), native);
        assert_eq!(raster_extent(native, 3), egui::vec2(480.0, 640.0));
        assert_eq!(raster_extent(native, 4), native);
        assert_eq!(raster_uv(0), [[0.,0.], [1.,0.], [1.,1.], [0.,1.]]);
        assert_eq!(raster_uv(1), [[0.,1.], [0.,0.], [1.,0.], [1.,1.]]);
        assert_eq!(raster_uv(2), [[1.,1.], [0.,1.], [0.,0.], [1.,0.]]);
        assert_eq!(raster_uv(3), [[1.,0.], [1.,1.], [0.,1.], [0.,0.]]);
        assert_eq!(raster_uv(4), raster_uv(0));
    }
}
