use std::{path::{Path, PathBuf}, sync::Arc};
use calamine::{Reader, open_workbook_auto};
use eframe::{egui, egui_glow};
use three_d as td;
use three_d::InnerSpace;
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

fn pan_delta(motion: egui::Vec2, height: f32, view_height: f32, yaw: f32, pitch: f32) -> [f32; 3] {
    let scale = view_height / height.max(1.0);
    let right = [yaw.cos(), 0.0, -yaw.sin()];
    let up = [-yaw.sin()*pitch.sin(), pitch.cos(), -yaw.cos()*pitch.sin()];
    std::array::from_fn(|axis| scale * (-motion.x * right[axis] + motion.y * up[axis]))
}

fn orbit_pose(pose: &mut CameraPose, delta: egui::Vec2) {
    pose.yaw -= delta.x * 0.008;
    pose.pitch = (pose.pitch + delta.y * 0.008).clamp(-1.56, 1.56);
}

#[derive(Clone, Copy)]
struct CameraPose {
    target: [f32; 3],
    distance: f32,
    yaw: f32,
    pitch: f32,
    fit: f32,
    fit_distance: f32,
    zoom: f32,
    center: [f32; 3],
}
impl CameraPose {
    fn new(center: [f32; 3], distance: f32) -> Self {
        Self {
            target: center,
            center,
            distance,
            fit: distance * 2.0 * (22.5_f32.to_radians()).tan(),
            fit_distance: distance,
            yaw: 0.6,
            pitch: 0.45,
            zoom: 1.0,
        }
    }
    fn reset(&mut self) {
        *self = Self::new(self.center, self.fit_distance);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ViewSnap {
    Top,
    Front,
    Right,
    IsoTopLeft,
    IsoTopRight,
    IsoBottomLeft,
    IsoBottomRight,
}

fn camera_for_pose(pose: CameraPose, viewport: td::Viewport) -> td::Camera {
    let target = td::vec3(pose.target[0], pose.target[1], pose.target[2]);
    let direction = td::vec3(
        pose.pitch.cos() * pose.yaw.sin(),
        pose.pitch.sin(),
        pose.pitch.cos() * pose.yaw.cos(),
    );
    let eye = target + direction * pose.distance;
    let up = td::vec3(
        -pose.yaw.sin() * pose.pitch.sin(),
        pose.pitch.cos(),
        -pose.yaw.cos() * pose.pitch.sin(),
    );
    let visible_height = pose.fit / pose.zoom;
    td::Camera::new_orthographic(
        viewport,
        eye,
        target,
        up,
        visible_height / pose.distance,
        0.01,
        pose.distance + pose.fit * 100.0,
    )
}

fn zoom_pose_at_anchor(
    pose: &mut CameraPose,
    viewport: td::Viewport,
    pixel: (f32, f32),
    factor: f32,
) -> bool {
    let camera = camera_for_pose(*pose, viewport);
    let origin = camera.position_at_pixel(pixel);
    let direction = camera.view_direction_at_pixel(pixel);
    let forward = camera.view_direction();
    let denominator = direction.dot(forward);
    if denominator.abs() < f32::EPSILON { return false; }
    let target = td::vec3(pose.target[0], pose.target[1], pose.target[2]);
    let distance = (target - origin).dot(forward) / denominator;
    if !distance.is_finite() || distance < 0.0 { return false; }
    let anchor = origin + direction * distance;
    let next_zoom = (pose.zoom * factor).clamp(0.25, 8.0);
    let actual_factor = next_zoom / pose.zoom;
    if actual_factor == 1.0 { return false; }
    let target_delta = (anchor - target) * (1.0 - 1.0 / actual_factor);
    pose.target = [
        pose.target[0] + target_delta.x,
        pose.target[1] + target_delta.y,
        pose.target[2] + target_delta.z,
    ];
    pose.zoom = next_zoom;
    true
}

fn snap_camera(pose: &mut CameraPose, snap: ViewSnap) {
    let quarter = std::f32::consts::FRAC_PI_2;
    let diagonal = std::f32::consts::FRAC_PI_4;
    let isometric_pitch = 35.264_f32.to_radians();
    match snap {
        ViewSnap::Top => (pose.yaw, pose.pitch) = (0.0, quarter),
        ViewSnap::Front => (pose.yaw, pose.pitch) = (0.0, 0.0),
        ViewSnap::Right => (pose.yaw, pose.pitch) = (quarter, 0.0),
        ViewSnap::IsoTopLeft => (pose.yaw, pose.pitch) = (-diagonal, isometric_pitch),
        ViewSnap::IsoTopRight => (pose.yaw, pose.pitch) = (3.0 * diagonal, isometric_pitch),
        ViewSnap::IsoBottomLeft => (pose.yaw, pose.pitch) = (-diagonal, -isometric_pitch),
        ViewSnap::IsoBottomRight => (pose.yaw, pose.pitch) = (diagonal, -isometric_pitch),
    }
}

fn view_snap_active(pose: CameraPose, snap: ViewSnap) -> bool {
    if snap == ViewSnap::Top {
        return (pose.pitch - std::f32::consts::FRAC_PI_2).abs() < 0.02;
    }
    let mut target = pose;
    snap_camera(&mut target, snap);
    let yaw_delta = (pose.yaw - target.yaw + std::f32::consts::PI)
        .rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    yaw_delta.abs() < 0.02 && (pose.pitch - target.pitch).abs() < 0.02
}

fn north_up_available(pose: CameraPose) -> bool {
    let yaw_delta = (pose.yaw + std::f32::consts::PI)
        .rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    view_snap_active(pose, ViewSnap::Top) && yaw_delta.abs() > 0.02
}

fn view_pad_label(pose: CameraPose) -> &'static str {
    let quarter = std::f32::consts::FRAC_PI_2;
    let pitch_tolerance = 0.02;
    if (pose.pitch - quarter).abs() < pitch_tolerance { return "Top"; }
    if (pose.pitch + quarter).abs() < pitch_tolerance { return "Bottom"; }
    if pose.pitch.abs() < pitch_tolerance {
        let yaw = pose.yaw.rem_euclid(std::f32::consts::TAU);
        if yaw < pitch_tolerance || (std::f32::consts::TAU - yaw) < pitch_tolerance { return "Front"; }
        if (yaw - std::f32::consts::PI).abs() < pitch_tolerance { return "Back"; }
        if (yaw - quarter).abs() < pitch_tolerance { return "Right"; }
        if (yaw - 3.0 * quarter).abs() < pitch_tolerance { return "Left"; }
    }
    "ISO"
}

fn entity_screen_bounds(
    camera: &td::Camera,
    bounds: ifc_scene::Bounds3,
    viewport: egui::Rect,
    pixels_per_point: f32,
) -> Option<egui::Rect> {
    let forward = camera.view_direction();
    let camera_position = camera.position();
    let mut min = egui::pos2(f32::INFINITY, f32::INFINITY);
    let mut max = egui::pos2(f32::NEG_INFINITY, f32::NEG_INFINITY);
    let mut any_in_front = false;
    for corner in bounds.corners() {
        let world = td::vec3(corner[0], corner[1], corner[2]);
        any_in_front |= (world - camera_position).dot(forward) > 0.0;
        let pixel = camera.pixel_at_position(world);
        let point = egui::pos2(
            viewport.left() + pixel.x / pixels_per_point,
            viewport.bottom() - pixel.y / pixels_per_point,
        );
        if !point.x.is_finite() || !point.y.is_finite() { return None; }
        min.x = min.x.min(point.x);
        min.y = min.y.min(point.y);
        max.x = max.x.max(point.x);
        max.y = max.y.max(point.y);
    }
    if !any_in_front { return None; }
    Some(egui::Rect::from_min_max(min, max))
}

fn rectangle_selects(projected: egui::Rect, area: egui::Rect, window: bool) -> bool {
    if window {
        projected.min.x >= area.min.x && projected.max.x <= area.max.x
            && projected.min.y >= area.min.y && projected.max.y <= area.max.y
    } else {
        projected.intersects(area)
    }
}

fn box_selected_entities(
    view: &IfcView,
    camera: &td::Camera,
    viewport: egui::Rect,
    pixels_per_point: f32,
    start: egui::Pos2,
    end: egui::Pos2,
) -> std::collections::BTreeSet<u32> {
    let area = egui::Rect::from_two_pos(start, end);
    let window = end.x >= start.x;
    view.bounds.iter().filter_map(|(&id, &bounds)| {
        let parts = view.parts.get(&id)?;
        if !view.visible.any_shown(parts) { return None; }
        let projected = entity_screen_bounds(camera, bounds, viewport, pixels_per_point)?;
        rectangle_selects(projected, area, window).then_some(id)
    }).collect()
}

fn selected_bounds_center(
    bounds: &std::collections::BTreeMap<u32, ifc_scene::Bounds3>,
    selected: &std::collections::BTreeSet<u32>,
) -> Option<[f32; 3]> {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    let mut found = false;
    for entity in selected {
        let Some(bounds) = bounds.get(entity) else { continue; };
        for axis in 0..3 {
            min[axis] = min[axis].min(bounds.min[axis]);
            max[axis] = max[axis].max(bounds.max[axis]);
        }
        found = true;
    }
    found.then(|| std::array::from_fn(|axis| (min[axis] + max[axis]) * 0.5))
}

fn pick_entity(view: &IfcView, camera: &td::Camera, pixel: (f32, f32)) -> Result<Option<u32>, String> {
    let visible_entities: std::collections::BTreeSet<_> = view.parts.iter()
        .filter_map(|(&id, parts)| view.visible.any_shown(parts).then_some(id))
        .collect();
    let visible_parts: Vec<_> = view.entity_by_part.iter().enumerate()
        .filter_map(|(part, id)| visible_entities.contains(id).then_some(part))
        .collect();
    let scene = view.scene.lock();
    let geometries: Vec<_> = visible_parts.iter().filter_map(|&part| scene.model.get(part)).collect();
    let hit = td::pick(&scene.context, camera, pixel, geometries, td::Cull::None)
        .map_err(|error| error.to_string())?;
    Ok(hit.and_then(|hit| visible_parts.get(hit.geometry_id as usize)
        .and_then(|&part| view.entity_by_part.get(part))
        .copied()))
}

fn ifc_view_pad_rect(viewport: egui::Rect, north_up: bool) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(viewport.right() - 104.0, viewport.top() + 8.0),
        egui::vec2(96.0, if north_up { 118.0 } else { 96.0 }),
    )
}

fn ifc_pad_snap_button(ui: &mut egui::Ui, pose: CameraPose, snap: ViewSnap, label: &str, tooltip: &str) -> bool {
    ui.add_sized([26.0, 26.0], egui::Button::new(label).selected(view_snap_active(pose, snap)))
        .on_hover_text(tooltip)
        .clicked()
}

fn show_ifc_view_pad(
    context: &egui::Context,
    viewport: egui::Rect,
    index: usize,
    pose: &mut CameraPose,
) -> bool {
    let mut changed = false;
    egui::Area::new(egui::Id::new(("ifc-view-pad", index)))
        .order(egui::Order::Foreground)
        .fixed_pos(ifc_view_pad_rect(viewport, north_up_available(*pose)).min)
        .show(context, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                if north_up_available(*pose) {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_sized([36.0, 20.0], egui::Button::new("↑ N"))
                            .on_hover_text("North Up")
                            .clicked() {
                            pose.yaw = 0.0;
                            changed = true;
                        }
                    });
                }
                egui::Grid::new(("ifc-view-pad-grid", index))
                    .spacing(egui::vec2(2.0, 2.0))
                    .show(ui, |ui| {
                        for (snap, label, tooltip) in [
                            (ViewSnap::IsoTopLeft, "↖", "ISO · Front / Left / Top"),
                            (ViewSnap::Top, "T", "Top"),
                            (ViewSnap::IsoTopRight, "↗", "ISO · Back / Right / Top"),
                        ] {
                            if ifc_pad_snap_button(ui, *pose, snap, label, tooltip) {
                                snap_camera(pose, snap);
                                changed = true;
                            }
                        }
                        ui.end_row();
                        if ifc_pad_snap_button(ui, *pose, ViewSnap::Front, "F", "Front") {
                            snap_camera(pose, ViewSnap::Front);
                            changed = true;
                        }
                        ui.add_sized([26.0, 26.0], egui::Button::new(view_pad_label(*pose))
                            .selected(true).sense(egui::Sense::hover()));
                        if ifc_pad_snap_button(ui, *pose, ViewSnap::Right, "R", "Right") {
                            snap_camera(pose, ViewSnap::Right);
                            changed = true;
                        }
                        ui.end_row();
                        for (snap, label, tooltip) in [
                            (ViewSnap::IsoBottomLeft, "↙", "ISO · Front / Left / Bottom"),
                            (ViewSnap::IsoBottomRight, "↘", "ISO · Front / Right / Bottom"),
                        ] {
                            if snap == ViewSnap::IsoBottomRight {
                                let _ = ui.allocate_space(egui::vec2(26.0, 26.0));
                            }
                            if ifc_pad_snap_button(ui, *pose, snap, label, tooltip) {
                                snap_camera(pose, snap);
                                changed = true;
                            }
                        }
                    });
            });
        });
    changed
}
struct IfcView {
    scene: Arc<egui::mutex::Mutex<Scene>>,
    pose: CameraPose,
    parts: std::collections::BTreeMap<u32, Vec<usize>>,
    entities: std::collections::BTreeMap<u32, ifc_scene::IfcEntity>,
    bounds: std::collections::BTreeMap<u32, ifc_scene::Bounds3>,
    entity_by_part: Vec<u32>,
    globals: std::collections::BTreeMap<u32, String>,
    visible: ifc_scene::Visibility,
    selected: std::collections::BTreeSet<u32>,
    box_start: Option<egui::Pos2>,
    base_colors: Vec<td::Srgba>,
    triangles: usize,
}
impl IfcView {
    fn new(context: &td::Context, model: ifc_scene::IfcScene) -> Fallible<Self> {
        let gpu = td::Model::<td::ColorMaterial>::new(context, &model.model)?;
        let count = model.model.geometries.len();
        let mut entity_by_part = vec![0; count];
        for (&id, parts) in &model.parts_by_entity {
            for &part in parts {
                if let Some(entity) = entity_by_part.get_mut(part) { *entity = id; }
            }
        }
        let base_colors = gpu.iter().map(|part| part.material.color).collect();
        Ok(Self {
            scene: Arc::new(egui::mutex::Mutex::new(Scene { context: context.clone(), model: gpu })),
            pose: CameraPose::new(model.center, model.radius * 3.5),
            parts: model.parts_by_entity,
            entities: model.entities,
            bounds: model.bounds_by_entity,
            entity_by_part,
            globals: model.globals,
            visible: ifc_scene::Visibility::new(count), triangles: model.triangles,
            selected: Default::default(),
            box_start: None,
            base_colors,
        })
    }

    fn set_selection(&mut self, selection: std::collections::BTreeSet<u32>) {
        self.pose.target = selected_bounds_center(&self.bounds, &selection).unwrap_or(self.pose.center);
        if self.selected == selection { return; }
        let changed: Vec<_> = self.selected.symmetric_difference(&selection).copied().collect();
        self.selected = selection;
        let mut scene = self.scene.lock();
        for id in changed {
            if let Some(parts) = self.parts.get(&id) {
                for &part in parts {
                    if let Some(model_part) = scene.model.get_mut(part) {
                        model_part.material.color = if self.selected.contains(&id) {
                            td::Srgba::new_opaque(64, 174, 255)
                        } else {
                            self.base_colors.get(part).copied().unwrap_or(td::Srgba::WHITE)
                        };
                    }
                }
            }
        }
    }

    fn select(&mut self, id: u32, add: bool) {
        let mut selection = if add { self.selected.clone() } else { Default::default() };
        selection.insert(id);
        self.set_selection(selection);
    }

    fn remove_selection(&mut self, id: u32) {
        let mut selection = self.selected.clone();
        selection.remove(&id);
        self.set_selection(selection);
    }
}

struct Scene { context: td::Context, model: td::Model<td::ColorMaterial> }
mod folder_tree;
mod shell;
mod theme;
mod text_preview;
mod image_preview;
mod docx_preview;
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

fn raster_fit_scale(available: egui::Vec2, extent: egui::Vec2, fit: shell::RasterFit) -> f32 {
    let scale = match fit {
        shell::RasterFit::Page => (available.x / extent.x).min(available.y / extent.y),
        shell::RasterFit::Width => available.x / extent.x,
    };
    scale.max(0.01)
}

fn pdf_render_target_width(
    native: egui::Vec2,
    available: egui::Vec2,
    fit: shell::RasterFit,
    zoom: f32,
    turns: u8,
    pixels_per_point: f32,
) -> u32 {
    let scale = raster_fit_scale(available, raster_extent(native, turns), fit) * zoom;
    let required = native.x * scale * pixels_per_point;
    if !required.is_finite() {
        return pdf_preview::INITIAL_RENDER_WIDTH;
    }
    (required.ceil() as u32)
        .max(pdf_preview::INITIAL_RENDER_WIDTH)
        .min(pdf_preview::MAX_RENDER_WIDTH)
}

fn zoom_raster_at_anchor(
    zoom: f32,
    pan: egui::Vec2,
    extent: egui::Vec2,
    viewport: egui::Rect,
    fit_scale: f32,
    anchor: egui::Pos2,
    factor: f32,
) -> (f32, egui::Vec2) {
    let old_scale = fit_scale * zoom;
    let old_origin = viewport.center() - extent * (old_scale * 0.5) + pan;
    let source_point = (anchor - old_origin) / old_scale;
    let next_zoom = (zoom * factor).clamp(0.25, 4.0);
    let next_scale = fit_scale * next_zoom;
    let next_pan = anchor - viewport.center() - source_point * next_scale + extent * (next_scale * 0.5);
    (next_zoom, next_pan)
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

fn show_raster(
    ui: &mut egui::Ui,
    texture: egui::TextureId,
    native: egui::Vec2,
    fit: shell::RasterFit,
    mut zoom: f32,
    mut pan: egui::Vec2,
    turns: u8,
    markup: &mut markup::Markup,
    page: markup::Page,
    active: bool,
) -> (bool, f32, egui::Vec2) {
    let extent = raster_extent(native, turns);
    let available = ui.available_size().max(egui::vec2(1.0, 1.0));
    let fit_scale = raster_fit_scale(available, extent, fit);
    let (viewport, response) = ui.allocate_exact_size(available, egui::Sense::click_and_drag());
    let mut scale = fit_scale * zoom;
    let mut activate = false;
    if response.hovered() {
        let wheel = ui.input(|input| input.smooth_scroll_delta.y);
        if wheel.abs() > f32::EPSILON {
            if let Some(anchor) = ui.input(|input| input.pointer.hover_pos()).filter(|p| viewport.contains(*p)) {
                (zoom, pan) = zoom_raster_at_anchor(zoom, pan, extent, viewport, fit_scale, anchor, (wheel * 0.002).exp());
                scale = fit_scale * zoom;
                activate = true;
            }
        }
    }
    if response.dragged_by(egui::PointerButton::Middle) {
        pan += response.drag_motion();
        activate = true;
    }
    let image_rect = egui::Rect::from_min_size(viewport.center() - extent * (scale * 0.5) + pan, extent * scale);
    let painter = ui.painter().with_clip_rect(viewport);
    paint_raster(&painter, texture, image_rect, turns, 255);
    let marked = markup.overlay(ui, &response, image_rect, turns, page, active);
    activate |= response.clicked() &&
        response.interact_pointer_pos().is_some_and(|point| image_rect.contains(point)) && !marked;
    (activate, zoom, pan)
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
        if index == 2 {
            self.fixture_model_pane(ui, index);
        } else {
            self.ifc_model_pane(ui, index);
        }
    }

    fn fixture_model_pane(&mut self, ui: &mut egui::Ui, index: usize) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size().max(egui::vec2(1.0, 1.0)), egui::Sense::click_and_drag());
        if response.clicked() || response.dragged() { self.shell.activate(&mut self.active, index); }
        let Some(scene) = self.scene.clone() else { return; };
        let pose = &mut self.fixture_camera;
        if response.dragged_by(egui::PointerButton::Secondary) {
            let view_height = pose.distance * 2.0 * (22.5_f32.to_radians()).tan();
            let delta = pan_delta(response.drag_motion(), rect.height(), view_height, pose.yaw, pose.pitch);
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
        let visible = self.visible;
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

    fn ifc_model_pane(&mut self, ui: &mut egui::Ui, index: usize) {
        let available = ui.available_size().max(egui::vec2(1.0, 1.0));
        let (rect, response) = ui.allocate_exact_size(available, egui::Sense::click_and_drag());
        let pixels_per_point = ui.pixels_per_point();
        let viewport = td::Viewport::new_at_origo(
            (rect.width() * pixels_per_point).round().max(1.0) as u32,
            (rect.height() * pixels_per_point).round().max(1.0) as u32,
        );
        let show_north_up = self.shell.ifc(index).is_some_and(|view| north_up_available(view.pose));
        let pad_rect = ifc_view_pad_rect(rect, show_north_up);
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let over_pad = pointer.is_some_and(|point| pad_rect.contains(point));
        let mut activated = response.clicked() || response.dragged();
        let mut selection_error = None;
        let workspace = self.shell.theme.palette().workspace;
        {
        let Some(view) = self.shell.ifc_mut(index) else { return; };

        if response.dragged_by(egui::PointerButton::Middle) && !over_pad {
            let view_height = view.pose.fit / view.pose.zoom;
            let delta = pan_delta(response.drag_motion(), rect.height() * pixels_per_point, view_height, view.pose.yaw, view.pose.pitch);
            for (target, movement) in view.pose.target.iter_mut().zip(delta) { *target += movement; }
            activated = true;
        } else if response.dragged_by(egui::PointerButton::Primary)
            && ui.input(|input| input.modifiers.shift) && !over_pad {
            if let Some(pivot) = selected_bounds_center(&view.bounds, &view.selected) {
                view.pose.target = pivot;
            }
            orbit_pose(&mut view.pose, response.drag_motion());
            activated = true;
        }

        if response.hovered() && !over_pad {
            let wheel = ui.input(|input| input.smooth_scroll_delta.y);
            if wheel.abs() > f32::EPSILON {
                if let Some(point) = pointer.filter(|point| rect.contains(*point)) {
                    let pixel = (
                        (point.x - rect.left()) * pixels_per_point,
                        (rect.bottom() - point.y) * pixels_per_point,
                    );
                    activated |= zoom_pose_at_anchor(&mut view.pose, viewport, pixel, (wheel * 0.003).exp());
                }
            }
        }

        let modifiers = ui.input(|input| input.modifiers);
        if response.drag_started_by(egui::PointerButton::Primary)
            && !modifiers.shift && !modifiers.ctrl && !over_pad {
            view.box_start = response.interact_pointer_pos();
        }
        if response.dragged_by(egui::PointerButton::Primary)
            && !modifiers.shift && !modifiers.ctrl && !over_pad {
            if let (Some(start), Some(end)) = (view.box_start, response.interact_pointer_pos()) {
                let area = egui::Rect::from_two_pos(start, end);
                ui.painter().rect_filled(area, 1.0, egui::Color32::from_rgba_unmultiplied(55, 145, 245, 36));
                ui.painter().rect_stroke(
                    area,
                    1.0,
                    egui::Stroke::new(1.0, egui::Color32::from_rgb(90, 175, 255)),
                    egui::StrokeKind::Inside,
                );
            }
        }
        if response.drag_stopped_by(egui::PointerButton::Primary) {
            if let Some(start) = view.box_start.take() {
                if let Some(end) = response.interact_pointer_pos() {
                    let camera = camera_for_pose(view.pose, viewport);
                    let selection = box_selected_entities(view, &camera, rect, pixels_per_point, start, end);
                    view.set_selection(selection);
                    activated = true;
                }
            }
        } else if response.clicked_by(egui::PointerButton::Primary) && !over_pad {
            if let Some(point) = response.interact_pointer_pos() {
                let pixel = (
                    (point.x - rect.left()) * pixels_per_point,
                    (rect.bottom() - point.y) * pixels_per_point,
                );
                let camera = camera_for_pose(view.pose, viewport);
                match pick_entity(view, &camera, pixel) {
                    Ok(Some(id)) => view.select(id, modifiers.ctrl),
                    Ok(None) if !modifiers.ctrl => view.set_selection(Default::default()),
                    Ok(None) => (),
                    Err(error) => selection_error = Some(error),
                }
                activated = true;
            }
        }
        if response.clicked_by(egui::PointerButton::Secondary) && modifiers.ctrl && !over_pad {
            if let Some(point) = response.interact_pointer_pos() {
                let pixel = (
                    (point.x - rect.left()) * pixels_per_point,
                    (rect.bottom() - point.y) * pixels_per_point,
                );
                let camera = camera_for_pose(view.pose, viewport);
                match pick_entity(view, &camera, pixel) {
                    Ok(Some(id)) => view.remove_selection(id),
                    Ok(None) => (),
                    Err(error) => selection_error = Some(error),
                }
                activated = true;
            }
        }

        let visible = view.visible.snapshot();
        let scene = Arc::clone(&view.scene);
        let pose = view.pose;
        ui.painter().add(egui::PaintCallback {
            rect,
            callback: Arc::new(egui_glow::CallbackFn::new(move |info, _| {
                let viewport_pixels = info.viewport_in_pixels();
                let clip = info.viewport.intersect(info.clip_rect);
                let scissor = egui::epaint::ViewportInPixels::from_points(
                    &clip,
                    info.pixels_per_point,
                    info.screen_size_px,
                );
                if viewport_pixels.width_px <= 0 || viewport_pixels.height_px <= 0
                    || scissor.width_px <= 0 || scissor.height_px <= 0 {
                    return;
                }
                let scene = scene.lock();
                let viewport = td::Viewport {
                    x: viewport_pixels.left_px,
                    y: viewport_pixels.from_bottom_px,
                    width: viewport_pixels.width_px as u32,
                    height: viewport_pixels.height_px as u32,
                };
                let scissor = td::ScissorBox {
                    x: scissor.left_px,
                    y: scissor.from_bottom_px,
                    width: scissor.width_px as u32,
                    height: scissor.height_px as u32,
                };
                let camera = camera_for_pose(pose, viewport);
                let target = td::RenderTarget::screen(
                    &scene.context,
                    info.screen_size_px[0],
                    info.screen_size_px[1],
                );
                target.clear_partially(
                    scissor,
                    td::ClearState::color_and_depth(
                        f32::from(workspace.r()) / 255.0,
                        f32::from(workspace.g()) / 255.0,
                        f32::from(workspace.b()) / 255.0,
                        1.0,
                        1.0,
                    ),
                );
                let objects = scene.model.iter().enumerate()
                    .filter(|(part, _)| visible.get(*part).copied().unwrap_or(false))
                    .map(|(_, model_part)| model_part as &dyn td::Object);
                target.render_partially(scissor, &camera, objects, &[]);
            })),
        });

        if show_ifc_view_pad(ui.ctx(), rect, index, &mut view.pose) {
            activated = true;
        }
        if !modifiers.ctrl {
            response.context_menu(|ui| {
                if ui.add_enabled(!view.selected.is_empty(), egui::Button::new("Hide selected")).clicked() {
                    for id in &view.selected {
                        if let Some(parts) = view.parts.get(id) { view.visible.set(parts, false); }
                    }
                    ui.close();
                }
                if ui.button("Show all").clicked() { view.visible.show_all(); ui.close(); }
                if ui.button("Fit").clicked() { view.pose.reset(); ui.close(); }
            });
        }
        }
        if activated {
            self.shell.activate(&mut self.active, index);
            ui.ctx().request_repaint();
        }
        if let Some(error) = selection_error {
            self.shell.report_preview_error(format!("IFC selection failed: {error}"));
        }
    }
    fn raster_descriptor(&self, index: usize) -> Option<(egui::TextureId, egui::Vec2)> {
        let texture = if index == 0 { self.pdf.as_ref()? } else { self.shell.raster(index)? };
        Some((texture.id(), texture.resolution_vec2()))
    }

    fn raster_pane(&mut self, ui: &mut egui::Ui, index: usize) {
        let Some(primary) = self.raster_descriptor(index) else { return; };
        let turns = self.shell.raster_quarter_turns(index);
        let mut zoom = self.shell.raster_zoom(index);
        let fit = self.shell.raster_fit(index);
        let pan = self.shell.raster_pan(index);
        let pixels_per_point = ui.pixels_per_point();
        if let Some(compare) = self.shell.comparison(index) {
            if let Some(other) = self.raster_descriptor(compare.other) {
                let available = ui.available_size().max(egui::vec2(1.0, 1.0));
                let (viewport, response) = ui.allocate_exact_size(available, egui::Sense::click_and_drag());
                let layers = [primary, other];
                let extent = layers.map(|(_, size)| raster_extent(size, turns));
                let union = extent[0].max(extent[1]);
                let fit_scale = raster_fit_scale(available, union, fit);
                let mut scale = fit_scale * zoom;
                let mut pan = pan;
                let mut interacted = false;
                if response.hovered() {
                    let wheel = ui.input(|input| input.smooth_scroll_delta.y);
                    if wheel.abs() > f32::EPSILON {
                        if let Some(anchor) = ui.input(|input| input.pointer.hover_pos()).filter(|p| viewport.contains(*p)) {
                            (zoom, pan) = zoom_raster_at_anchor(zoom, pan, union, viewport, fit_scale, anchor, (wheel * 0.002).exp());
                            scale = fit_scale * zoom;
                            interacted = true;
                        }
                    }
                }
                if response.dragged_by(egui::PointerButton::Middle) {
                    pan += response.drag_motion();
                    interacted = true;
                }
                self.shell.set_raster_view(index, zoom, pan);
                let required_width = pdf_render_target_width(
                    primary.1, available, fit, zoom, turns, pixels_per_point,
                );
                self.shell.ensure_pdf_resolution(ui.ctx(), index, required_width);
                let mut compare = compare;
                if response.dragged_by(egui::PointerButton::Primary) {
                    self.shell.pan_comparison_top(index, response.drag_motion(), scale);
                    if let Some(updated) = self.shell.comparison(index) { compare = updated; }
                }
                let origin = viewport.center() - union * (scale * 0.5) + pan;
                let painter = ui.painter().with_clip_rect(viewport);
                let top_alpha = ((u16::from(compare.opacity) * 255 + 50) / 100) as u8;
                for (i, layer) in compare.layer_order().into_iter().enumerate() {
                    let rect = egui::Rect::from_min_size(origin + compare.screen_offset(layer, scale), extent[layer] * scale);
                    paint_raster(&painter, layers[layer].0, rect, turns, if i == 0 { 255 } else { top_alpha });
                }
                if response.clicked() || interacted { self.shell.activate(&mut self.active, index); }
                return;
            }
        }
        let page = self.shell.markup_page(index);
        let available = ui.available_size().max(egui::vec2(1.0, 1.0));
        let (activate, zoom, pan) = show_raster(
            ui, primary.0, primary.1, fit, zoom, pan, turns,
            &mut self.shell.markup, page, self.active == index,
        );
        self.shell.set_raster_view(index, zoom, pan);
        let required_width = pdf_render_target_width(
            primary.1, available, fit, zoom, turns, pixels_per_point,
        );
        self.shell.ensure_pdf_resolution(ui.ctx(), index, required_width);
        if activate {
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
                    _ if self.shell.has_workbook(index) => {
                        if self.shell.workbook_pane(ui, index) { self.shell.activate(&mut self.active, index); }
                    }
                    _ if self.shell.has_docx(index) => {
                        if self.shell.docx_pane(ui, index) { self.shell.activate(&mut self.active, index); }
                    }
                    _ if self.shell.ifc(index).is_some() => self.model_pane(ui, index),
                    _ => {
                        if self.shell.raster(index).is_some() {
                            self.raster_pane(ui, index);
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
            let worker = verb.as_deref().and_then(|v| v.to_str()) == Some("--pdf-worker");
            let target_width = if worker {
                args.next().ok_or("expected PDF render width")?
                    .to_str().ok_or("invalid PDF render width")?.parse()?
            } else {
                pdf_preview::INITIAL_RENDER_WIDTH
            };
            if args.next().is_some() { return Err("unexpected PDF argument".into()); }
            if worker {
                pdf_worker::render(&base, &path, page, target_width)
            } else {
                let rendered = pdf_preview::render(&path, page, target_width)?;
                println!("PASS: selected PDF page {page} raster={}x{} pages={}", rendered.image.width(), rendered.image.height(), rendered.pages);
                Ok(())
            }
        }
        Some("--ifc-preview-check") => {
            let path = args.next().map(PathBuf::from).ok_or("expected IFC path")?;
            let scene = ifc_scene::load(&path)?;
            let mapped = scene.parts_by_entity.iter().all(|(id, parts)| parts.iter().all(|&part| {
                scene.model.geometries.get(part).is_some_and(|entry| entry.name.ends_with(&format!("(#{id})")))
            }));
            if !mapped { return Err("IFC source-to-mesh mapping is invalid".into()); }
            println!("ifc={} entities={} primitives={} triangles={} #30={}", scene.model.name,
                scene.parts_by_entity.len(), scene.model.geometries.len(), scene.triangles,
                scene.globals.get(&30).map(String::as_str).unwrap_or("-"));
            Ok(())
        }
        Some("--xlsx-preview-check") => {
            let path = args.next().map(PathBuf::from).ok_or("expected XLSX path")?;
            let workbook = xlsx_preview::load(&path).map_err(std::io::Error::other)?;
            let sheet = workbook.sheets.first().ok_or("Workbook has no visible sheets")?;
            let first = sheet.rows.first().and_then(|row| row.first()).map(String::as_str).unwrap_or("");
            println!("sheet={} sheets={} first={} rows={} clipped={}", sheet.name, workbook.sheets.len(), first, sheet.rows.len(), workbook.clipped || sheet.clipped);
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
    fn point_on_target_plane(pose: CameraPose, viewport: td::Viewport, pixel: (f32, f32)) -> td::Vector3<f32> {
        let camera = camera_for_pose(pose, viewport);
        let origin = camera.position_at_pixel(pixel);
        let direction = camera.view_direction_at_pixel(pixel);
        let forward = camera.view_direction();
        let target = td::vec3(pose.target[0], pose.target[1], pose.target[2]);
        origin + direction * ((target - origin).dot(forward) / direction.dot(forward))
    }

    #[test]
    fn raster_zoom_keeps_the_pointer_anchor_fixed() {
        let viewport = egui::Rect::from_min_size(egui::pos2(20.0, 30.0), egui::vec2(640.0, 480.0));
        let extent = egui::vec2(800.0, 600.0);
        let fit_scale = raster_fit_scale(viewport.size(), extent, shell::RasterFit::Page);
        let zoom = 1.4;
        let pan = egui::vec2(17.0, -23.0);
        let anchor = egui::pos2(420.0, 280.0);
        let old_scale = fit_scale * zoom;
        let old_origin = viewport.center() - extent * (old_scale * 0.5) + pan;
        let document_point = (anchor - old_origin) / old_scale;

        let (next_zoom, next_pan) = zoom_raster_at_anchor(zoom, pan, extent, viewport, fit_scale, anchor, 1.6);
        let next_scale = fit_scale * next_zoom;
        let next_origin = viewport.center() - extent * (next_scale * 0.5) + next_pan;

        assert!((next_origin + document_point * next_scale - anchor).length() < 1e-4);
    }

    #[test]
    fn raster_fit_modes_use_the_rotated_viewport_extent() {
        let viewport = egui::vec2(640.0, 480.0);
        let portrait = egui::vec2(600.0, 1200.0);
        let page = raster_fit_scale(viewport, portrait, shell::RasterFit::Page);
        let width = raster_fit_scale(viewport, portrait, shell::RasterFit::Width);
        assert!((page - 0.4).abs() < 1e-6);
        assert!((width - 640.0 / 600.0).abs() < 1e-6);
    }

    #[test]
    fn pdf_render_resolution_tracks_zoom_and_is_bounded() {
        let native = egui::vec2(900.0, 1200.0);
        let viewport = egui::vec2(600.0, 800.0);
        let initial = pdf_render_target_width(native, viewport, shell::RasterFit::Page, 1.0, 0, 1.0);
        let zoomed = pdf_render_target_width(native, viewport, shell::RasterFit::Page, 2.0, 0, 2.0);
        let capped = pdf_render_target_width(native, viewport, shell::RasterFit::Page, 4.0, 0, 4.0);
        assert_eq!(initial, pdf_preview::INITIAL_RENDER_WIDTH);
        assert_eq!(zoomed, 2400);
        assert_eq!(capped, pdf_preview::MAX_RENDER_WIDTH);
    }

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

    #[test]
    fn orthographic_zoom_keeps_the_target_plane_point_under_the_pointer() {
        let viewport = td::Viewport::new_at_origo(800, 600);
        let pixel = (190.0, 420.0);
        let mut pose = CameraPose::new([2.0, -1.0, 4.0], 12.0);
        let before = point_on_target_plane(pose, viewport, pixel);
        assert!(zoom_pose_at_anchor(&mut pose, viewport, pixel, 1.7));
        let after = point_on_target_plane(pose, viewport, pixel);
        assert!((after - before).magnitude() < 1e-4);
    }

    #[test]
    fn rectangle_direction_selects_window_or_crossing_semantics() {
        let object = egui::Rect::from_min_max(egui::pos2(10.0, 10.0), egui::pos2(20.0, 20.0));
        let partial = egui::Rect::from_min_max(egui::pos2(15.0, 15.0), egui::pos2(30.0, 30.0));
        let contained = egui::Rect::from_min_max(egui::pos2(5.0, 5.0), egui::pos2(25.0, 25.0));
        assert!(!rectangle_selects(object, partial, true));
        assert!(rectangle_selects(object, partial, false));
        assert!(rectangle_selects(object, contained, true));
    }

    #[test]
    fn view_snap_sets_orthographic_orientation() {
        let mut pose = CameraPose::new([0.0; 3], 10.0);
        snap_camera(&mut pose, ViewSnap::Top);
        assert!((pose.pitch - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        snap_camera(&mut pose, ViewSnap::Right);
        assert!((pose.yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert_eq!(pose.pitch, 0.0);
        snap_camera(&mut pose, ViewSnap::IsoTopRight);
        assert!((pose.yaw - 3.0 * std::f32::consts::FRAC_PI_4).abs() < 1e-6);
        assert!(view_snap_active(pose, ViewSnap::IsoTopRight));
        assert_eq!(view_pad_label(pose), "ISO");
        snap_camera(&mut pose, ViewSnap::Front);
        assert_eq!(view_pad_label(pose), "Front");
    }

    #[test]
    fn view_pad_fits_within_a_regular_viewport() {
        let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(640.0, 480.0));
        let pad = ifc_view_pad_rect(viewport, false);
        assert!(viewport.contains_rect(pad));
        assert_eq!(pad.width(), 96.0);
        assert_eq!(pad.right(), viewport.right() - 8.0);
        assert_eq!(pad.top(), viewport.top() + 8.0);

        let north_up_pad = ifc_view_pad_rect(viewport, true);
        assert!(viewport.contains_rect(north_up_pad));
        assert_eq!(north_up_pad.height(), 118.0);
    }

    #[test]
    fn north_up_control_is_only_available_for_rotated_top_view() {
        let mut pose = CameraPose::new([0.0; 3], 10.0);
        snap_camera(&mut pose, ViewSnap::Top);
        assert!(!north_up_available(pose));

        pose.yaw = 0.4;
        assert!(north_up_available(pose));
        assert_eq!(view_pad_label(pose), "Top");

        snap_camera(&mut pose, ViewSnap::Front);
        assert!(!north_up_available(pose));
    }

    #[test]
    fn selected_entity_bounds_define_the_orbit_center() {
        let bounds = std::collections::BTreeMap::from([
            (1, ifc_scene::Bounds3 { min: [0.0, 0.0, 0.0], max: [2.0, 4.0, 2.0] }),
            (2, ifc_scene::Bounds3 { min: [4.0, -2.0, 2.0], max: [8.0, 2.0, 6.0] }),
        ]);
        let selection = std::collections::BTreeSet::from([1, 2]);
        assert_eq!(selected_bounds_center(&bounds, &selection), Some([4.0, 1.0, 3.0]));
        assert_eq!(selected_bounds_center(&bounds, &std::collections::BTreeSet::new()), None);
    }

    #[test]
    fn horizontal_orbit_follows_revit_drag_direction() {
        let mut pose = CameraPose::new([0.0; 3], 10.0);
        let yaw = pose.yaw;
        let pitch = pose.pitch;
        orbit_pose(&mut pose, egui::vec2(25.0, 0.0));
        assert!(pose.yaw < yaw);
        assert_eq!(pose.pitch, pitch);
        orbit_pose(&mut pose, egui::vec2(-25.0, 0.0));
        assert!((pose.yaw - yaw).abs() < 1e-6);
    }

    #[test]
    fn orthographic_fit_uses_world_space_view_height() {
        let viewport = td::Viewport::new_at_origo(800, 600);
        let mut pose = CameraPose::new([0.0; 3], 10.0);
        snap_camera(&mut pose, ViewSnap::Front);
        let camera = camera_for_pose(pose, viewport);
        let target = td::vec3(0.0, 0.0, 0.0);
        let above = td::vec3(0.0, 1.0, 0.0);
        let above_pixel = camera.pixel_at_position(above);
        let target_pixel = camera.pixel_at_position(target);
        let pixel_distance = ((above_pixel.x - target_pixel.x).powi(2)
            + (above_pixel.y - target_pixel.y).powi(2))
            .sqrt();
        assert!((pixel_distance - 600.0 / pose.fit).abs() < 1e-3);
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
