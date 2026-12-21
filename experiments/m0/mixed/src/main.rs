#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use calamine::{Reader, open_workbook_auto};
use eframe::{egui, egui_glow};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use three_d as td;
use three_d::InnerSpace;
type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

fn bundle() -> Fallible<PathBuf> {
    Ok(std::env::current_exe()?
        .parent()
        .ok_or("missing executable parent")?
        .to_path_buf())
}

mod pdf_worker;
fn workbook(base: &Path) -> Fallible<Vec<Vec<String>>> {
    let mut book = open_workbook_auto(base.join("fixtures/sample.xlsx"))?;
    let name = book.sheet_names().first().ok_or("empty workbook")?.clone();
    let range = book.worksheet_range(&name)?;
    Ok(range
        .rows()
        .map(|r| r.iter().map(ToString::to_string).collect())
        .collect())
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
    if rows.len() != 4 || rows[1][0] != "AHU-01" || rows[3][0] != "FCU-02" {
        return Err("workbook values differ".into());
    }
    println!("PASS: workbook values");
    let model = cpu_model(base)?;
    if model.geometries.len() < 2 {
        return Err("expected at least two model primitives".into());
    }
    println!("PASS: GLB primitive count");
    let pdf = raster(base)?;
    if !pdf
        .pixels()
        .any(|p| p.0[0] < 80 && p.0[1] < 80 && p.0[2] < 80)
    {
        return Err("PDF raster has no dark marks".into());
    }
    println!(
        "PASS: workbook rows={}, GLB primitives={}, PDF raster={}x{}; no GUI/GPU claim",
        rows.len(),
        model.geometries.len(),
        pdf.width(),
        pdf.height()
    );
    Ok(())
}

type CameraVector = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq)]
struct CameraFrame {
    outward: CameraVector,
    right: CameraVector,
    up: CameraVector,
}

fn vector_dot(a: CameraVector, b: CameraVector) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn vector_cross(a: CameraVector, b: CameraVector) -> CameraVector {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn vector_scale(vector: CameraVector, scale: f32) -> CameraVector {
    vector.map(|component| component * scale)
}

fn vector_add(a: CameraVector, b: CameraVector) -> CameraVector {
    std::array::from_fn(|axis| a[axis] + b[axis])
}

fn vector_length(vector: CameraVector) -> f32 {
    vector_dot(vector, vector).sqrt()
}

fn vector_normalize(vector: CameraVector) -> CameraVector {
    let length = vector_length(vector);
    if length.is_finite() && length > f32::EPSILON {
        vector_scale(vector, 1.0 / length)
    } else {
        [0.0, 0.0, 1.0]
    }
}

fn camera_frame(
    outward: CameraVector,
    preferred_up: CameraVector,
    preferred_right: CameraVector,
) -> CameraFrame {
    let outward = vector_normalize(outward);
    let mut right = vector_cross(preferred_up, outward);
    if vector_length(right) < 1.0e-4 {
        let projection = vector_scale(outward, vector_dot(preferred_right, outward));
        right = std::array::from_fn(|axis| preferred_right[axis] - projection[axis]);
    }
    if vector_length(right) < 1.0e-4 {
        let fallback = if outward[2].abs() < 0.9 {
            [0.0, 0.0, 1.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        right = vector_cross(fallback, outward);
    }
    let right = vector_normalize(right);
    let up = vector_normalize(vector_cross(outward, right));
    let right = vector_normalize(vector_cross(up, outward));
    CameraFrame { outward, right, up }
}

fn rotate_camera_vector(vector: CameraVector, axis: CameraVector, angle: f32) -> CameraVector {
    let axis = vector_normalize(axis);
    let cosine = angle.cos();
    let sine = angle.sin();
    let cross = vector_cross(axis, vector);
    let parallel = vector_scale(axis, vector_dot(axis, vector) * (1.0 - cosine));
    vector_add(
        vector_add(vector_scale(vector, cosine), vector_scale(cross, sine)),
        parallel,
    )
}

fn pan_delta(motion: egui::Vec2, height: f32, view_height: f32, frame: CameraFrame) -> [f32; 3] {
    let scale = view_height / height.max(1.0);
    std::array::from_fn(|axis| scale * (-motion.x * frame.right[axis] + motion.y * frame.up[axis]))
}

fn orbit_pose(pose: &mut CameraPose, delta: egui::Vec2) {
    orbit_pose_around_pivot(pose, pose.target, delta);
}

fn orbit_pose_around_pivot(pose: &mut CameraPose, pivot: CameraVector, delta: egui::Vec2) {
    let world_up = [0.0, 0.0, 1.0];
    let horizontal = -delta.x * 0.009;
    let outward = rotate_camera_vector(pose.frame.outward, world_up, horizontal);
    let right = rotate_camera_vector(pose.frame.right, world_up, horizontal);
    let mut offset = std::array::from_fn(|axis| pose.target[axis] - pivot[axis]);
    offset = rotate_camera_vector(offset, world_up, horizontal);

    let vertical = -delta.y * 0.009;
    let candidate_outward = rotate_camera_vector(outward, right, vertical);
    let candidate_up = vector_cross(candidate_outward, right);
    let (final_outward, final_offset) = if vector_dot(candidate_up, world_up) > 0.02 {
        (
            candidate_outward,
            rotate_camera_vector(offset, right, vertical),
        )
    } else {
        (outward, offset)
    };
    pose.target = vector_add(pivot, final_offset);
    pose.frame = camera_frame(final_outward, world_up, right);
}

#[derive(Clone, Copy)]
struct CameraPose {
    target: [f32; 3],
    distance: f32,
    frame: CameraFrame,
    initial_frame: CameraFrame,
    fit: f32,
    fit_distance: f32,
    zoom: f32,
    center: [f32; 3],
}
impl CameraPose {
    fn new(center: [f32; 3], distance: f32) -> Self {
        Self::new_with_up(center, distance, [0.0, 0.0, 1.0])
    }
    fn new_y_up(center: [f32; 3], distance: f32) -> Self {
        Self::new_with_up(center, distance, [0.0, 1.0, 0.0])
    }
    fn new_with_up(center: [f32; 3], distance: f32, world_up: CameraVector) -> Self {
        let initial_frame = camera_frame([1.0, -1.0, 1.0], world_up, [1.0, 0.0, 0.0]);
        Self {
            target: center,
            center,
            distance,
            fit: distance * 2.0 * (22.5_f32.to_radians()).tan(),
            fit_distance: distance,
            frame: initial_frame,
            initial_frame,
            zoom: 1.0,
        }
    }
    fn reset(&mut self) {
        self.target = self.center;
        self.distance = self.fit_distance;
        self.frame = self.initial_frame;
        self.zoom = 1.0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AxisFace {
    Top,
    Bottom,
    Front,
    Back,
    Left,
    Right,
}

impl AxisFace {
    const ALL: [Self; 6] = [
        Self::Top,
        Self::Bottom,
        Self::Front,
        Self::Back,
        Self::Left,
        Self::Right,
    ];

    fn vector(self) -> CameraVector {
        match self {
            Self::Top => [0.0, 0.0, 1.0],
            Self::Bottom => [0.0, 0.0, -1.0],
            Self::Front => [0.0, -1.0, 0.0],
            Self::Back => [0.0, 1.0, 0.0],
            Self::Left => [-1.0, 0.0, 0.0],
            Self::Right => [1.0, 0.0, 0.0],
        }
    }

    fn short(self) -> &'static str {
        match self {
            Self::Top => "T",
            Self::Bottom => "B",
            Self::Front => "F",
            Self::Back => "Bk",
            Self::Left => "L",
            Self::Right => "R",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Top => "Top",
            Self::Bottom => "Bottom",
            Self::Front => "Front",
            Self::Back => "Back",
            Self::Left => "Left",
            Self::Right => "Right",
        }
    }
}

#[cfg(test)]
#[derive(Clone, Copy)]
enum ViewSnap {
    Face(AxisFace),
    Iso { horizontal: f32, vertical: f32 },
}

fn face_frame(face: AxisFace, current: CameraFrame) -> CameraFrame {
    let preferred_up = match face {
        AxisFace::Top | AxisFace::Bottom => [0.0, -1.0, 0.0],
        _ => [0.0, 0.0, 1.0],
    };
    camera_frame(face.vector(), preferred_up, current.right)
}

fn isometric_frame(current: CameraFrame, horizontal: f32, vertical: f32) -> CameraFrame {
    let aim = vector_normalize(vector_add(
        vector_add(current.outward, vector_scale(current.right, horizontal)),
        vector_scale(current.up, vertical),
    ));
    camera_frame(aim, current.up, current.right)
}

fn world_isometric_directions() -> [CameraVector; 8] {
    std::array::from_fn(|index| {
        let signs = [
            if index & 1 == 0 { -1.0 } else { 1.0 },
            if index & 2 == 0 { -1.0 } else { 1.0 },
            if index & 4 == 0 { -1.0 } else { 1.0 },
        ];
        vector_normalize(signs)
    })
}

fn closest_axis_face(outward: CameraVector) -> AxisFace {
    AxisFace::ALL
        .into_iter()
        .max_by(|a, b| vector_dot(outward, a.vector()).total_cmp(&vector_dot(outward, b.vector())))
        .unwrap_or(AxisFace::Front)
}

fn axis_face_for_frame(frame: CameraFrame) -> Option<AxisFace> {
    AxisFace::ALL
        .into_iter()
        .find(|face| vector_dot(frame.outward, face.vector()) > 0.999)
}

fn is_isometric(outward: CameraVector) -> bool {
    let diagonal = 1.0 / 3.0_f32.sqrt();
    outward
        .iter()
        .all(|component| (component.abs() - diagonal).abs() < 0.02)
}

fn camera_for_pose(pose: CameraPose, viewport: td::Viewport) -> td::Camera {
    let target = td::vec3(pose.target[0], pose.target[1], pose.target[2]);
    let direction = td::vec3(
        pose.frame.outward[0],
        pose.frame.outward[1],
        pose.frame.outward[2],
    );
    let eye = target + direction * pose.distance;
    let up = td::vec3(pose.frame.up[0], pose.frame.up[1], pose.frame.up[2]);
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
    if denominator.abs() < f32::EPSILON {
        return false;
    }
    let target = td::vec3(pose.target[0], pose.target[1], pose.target[2]);
    let distance = (target - origin).dot(forward) / denominator;
    if !distance.is_finite() || distance < 0.0 {
        return false;
    }
    let anchor = origin + direction * distance;
    let next_zoom = (pose.zoom * factor).clamp(0.05, 500.0);
    let actual_factor = next_zoom / pose.zoom;
    if actual_factor == 1.0 {
        return false;
    }
    let target_delta = (anchor - target) * (1.0 - 1.0 / actual_factor);
    pose.target = [
        pose.target[0] + target_delta.x,
        pose.target[1] + target_delta.y,
        pose.target[2] + target_delta.z,
    ];
    pose.zoom = next_zoom;
    true
}

#[cfg(test)]
fn snap_camera(pose: &mut CameraPose, snap: ViewSnap) {
    match snap {
        ViewSnap::Face(face) => pose.frame = face_frame(face, pose.frame),
        ViewSnap::Iso {
            horizontal,
            vertical,
        } => {
            pose.frame = isometric_frame(pose.frame, horizontal, vertical);
        }
    }
}

fn frame_matches(a: CameraFrame, b: CameraFrame) -> bool {
    vector_dot(a.outward, b.outward) > 0.999 && vector_dot(a.up, b.up) > 0.999
}

fn view_snap_active(pose: CameraPose, target: CameraFrame) -> bool {
    frame_matches(pose.frame, target)
}

fn north_up_available(pose: CameraPose) -> bool {
    vector_dot(pose.frame.outward, AxisFace::Top.vector()) > 0.999
}

fn north_up_aligned(frame: CameraFrame) -> bool {
    vector_dot(frame.up, [0.0, -1.0, 0.0]) > 0.999
}

fn north_up_frame(current: CameraFrame) -> CameraFrame {
    face_frame(AxisFace::Top, current)
}

fn north_up_angle(frame: CameraFrame) -> f32 {
    let north = [0.0, -1.0, 0.0];
    let screen_x = vector_dot(north, frame.right);
    let screen_y = -vector_dot(north, frame.up);
    screen_x.atan2(-screen_y)
}

fn view_pad_label(frame: CameraFrame) -> &'static str {
    if let Some(face) = axis_face_for_frame(frame) {
        return face.short();
    }
    if is_isometric(frame.outward) {
        "ISO"
    } else {
        "ORB"
    }
}

fn iso_label(outward: CameraVector) -> String {
    let x = if outward[0] < 0.0 { "Left" } else { "Right" };
    let y = if outward[1] < 0.0 { "Front" } else { "Back" };
    let z = if outward[2] < 0.0 { "Bottom" } else { "Top" };
    format!("ISO · {y} / {x} / {z}")
}

#[derive(Clone)]
struct PadTarget {
    frame: CameraFrame,
    tooltip: String,
}

fn view_pad_targets(pose: CameraPose) -> [Option<PadTarget>; 9] {
    let mut targets: [Option<PadTarget>; 9] = std::array::from_fn(|_| None);
    let corners = [
        (0, -1.0, 1.0),
        (2, 1.0, 1.0),
        (6, -1.0, -1.0),
        (8, 1.0, -1.0),
    ];
    let mut corner_aims: Vec<_> = corners
        .into_iter()
        .map(|(cell, horizontal, vertical)| {
            let frame = isometric_frame(pose.frame, horizontal, vertical);
            (cell, frame.outward)
        })
        .collect();
    if axis_face_for_frame(pose.frame).is_some() {
        for (cell, aim) in corner_aims {
            let frame = camera_frame(aim, pose.frame.up, pose.frame.right);
            targets[cell] = Some(PadTarget {
                tooltip: iso_label(frame.outward),
                frame,
            });
        }
    } else {
        let mut candidates = world_isometric_directions().to_vec();
        if is_isometric(pose.frame.outward) {
            candidates.retain(|candidate| vector_dot(*candidate, pose.frame.outward) < 0.999);
        }
        let mut assigned = Vec::new();
        while !corner_aims.is_empty() && !candidates.is_empty() {
            let best = corner_aims
                .iter()
                .enumerate()
                .flat_map(|(aim_index, (_, aim))| {
                    candidates
                        .iter()
                        .enumerate()
                        .map(move |(candidate_index, candidate)| {
                            (aim_index, candidate_index, vector_dot(*aim, *candidate))
                        })
                })
                .max_by(|a, b| a.2.total_cmp(&b.2));
            let Some((aim_index, candidate_index, _)) = best else {
                break;
            };
            let (cell, _) = corner_aims.remove(aim_index);
            let outward = candidates.remove(candidate_index);
            assigned.push((cell, outward));
        }
        for (cell, outward) in assigned {
            let frame = camera_frame(outward, pose.frame.up, pose.frame.right);
            targets[cell] = Some(PadTarget {
                tooltip: iso_label(frame.outward),
                frame,
            });
        }
    }

    if axis_face_for_frame(pose.frame).is_some() {
        for (cell, outward) in [
            (1, pose.frame.up),
            (3, vector_scale(pose.frame.right, -1.0)),
            (5, pose.frame.right),
            (7, vector_scale(pose.frame.up, -1.0)),
        ] {
            let target_face = closest_axis_face(outward);
            let frame = face_frame(target_face, pose.frame);
            targets[cell] = Some(PadTarget {
                frame,
                tooltip: target_face.label().to_owned(),
            });
        }
    } else {
        let is_iso = is_isometric(pose.frame.outward);
        let nearest = closest_axis_face(pose.frame.outward);
        let visible_faces: Vec<_> = AxisFace::ALL
            .into_iter()
            .filter(|face| vector_dot(pose.frame.outward, face.vector()) > 1.0e-4)
            .filter(|face| is_iso || *face != nearest)
            .collect();
        let slots = [
            (1, [0.0_f32, -1.0_f32]),
            (3, [-1.0, 0.0]),
            (5, [1.0, 0.0]),
            (7, [0.0, 1.0]),
        ];
        let mut assigned = Vec::new();
        for face in visible_faces {
            let projected = [
                vector_dot(face.vector(), pose.frame.right),
                -vector_dot(face.vector(), pose.frame.up),
            ];
            let slot = slots
                .iter()
                .filter(|(cell, _)| !assigned.iter().any(|(used, _)| used == cell))
                .max_by(|(_, a), (_, b)| {
                    (projected[0] * a[0] + projected[1] * a[1])
                        .total_cmp(&(projected[0] * b[0] + projected[1] * b[1]))
                });
            if let Some((cell, _)) = slot {
                assigned.push((*cell, face));
            }
        }
        for (cell, face) in assigned {
            let frame = face_frame(face, pose.frame);
            targets[cell] = Some(PadTarget {
                frame,
                tooltip: face.label().to_owned(),
            });
        }
    }
    targets
}

fn draw_north_arrow(ui: &egui::Ui, response: &egui::Response, angle: f32) {
    if !ui.is_rect_visible(response.rect) {
        return;
    }
    let center = response.rect.left_center() + egui::vec2(12.0, 0.0);
    let direction = egui::vec2(angle.sin(), -angle.cos());
    let side = egui::vec2(-direction.y, direction.x);
    let tip = center + direction * 5.0;
    let tail = center - direction * 4.0;
    let stroke = egui::Stroke::new(1.3, ui.visuals().text_color());
    let painter = ui.painter();
    painter.line_segment([tail, tip], stroke);
    painter.line_segment([tip, tip - direction * 3.0 + side * 2.0], stroke);
    painter.line_segment([tip, tip - direction * 3.0 - side * 2.0], stroke);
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
        if !point.x.is_finite() || !point.y.is_finite() {
            return None;
        }
        min.x = min.x.min(point.x);
        min.y = min.y.min(point.y);
        max.x = max.x.max(point.x);
        max.y = max.y.max(point.y);
    }
    if !any_in_front {
        return None;
    }
    Some(egui::Rect::from_min_max(min, max))
}

fn rectangle_selects(projected: egui::Rect, area: egui::Rect, window: bool) -> bool {
    if window {
        projected.min.x >= area.min.x
            && projected.max.x <= area.max.x
            && projected.min.y >= area.min.y
            && projected.max.y <= area.max.y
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
    view.bounds
        .iter()
        .filter_map(|(&id, &bounds)| {
            let parts = view.parts.get(&id)?;
            if !view.visible.any_shown(parts) {
                return None;
            }
            let projected = entity_screen_bounds(camera, bounds, viewport, pixels_per_point)?;
            rectangle_selects(projected, area, window).then_some(id)
        })
        .collect()
}

fn selected_bounds_center(
    bounds: &std::collections::BTreeMap<u32, ifc_scene::Bounds3>,
    selected: &std::collections::BTreeSet<u32>,
) -> Option<[f32; 3]> {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    let mut found = false;
    for entity in selected {
        let Some(bounds) = bounds.get(entity) else {
            continue;
        };
        for axis in 0..3 {
            min[axis] = min[axis].min(bounds.min[axis]);
            max[axis] = max[axis].max(bounds.max[axis]);
        }
        found = true;
    }
    found.then(|| std::array::from_fn(|axis| (min[axis] + max[axis]) * 0.5))
}

fn pick_entity(
    view: &IfcView,
    camera: &td::Camera,
    pixel: (f32, f32),
) -> Result<Option<u32>, String> {
    let visible_entities: std::collections::BTreeSet<_> = view
        .parts
        .iter()
        .filter_map(|(&id, parts)| view.visible.any_shown(parts).then_some(id))
        .collect();
    let visible_parts: Vec<_> = view
        .entity_by_part
        .iter()
        .enumerate()
        .filter_map(|(part, id)| visible_entities.contains(id).then_some(part))
        .collect();
    let scene = view.scene.lock();
    let geometries: Vec<_> = visible_parts
        .iter()
        .filter_map(|&part| scene.model.get(part))
        .collect();
    let hit = td::pick(&scene.context, camera, pixel, geometries, td::Cull::None)
        .map_err(|error| error.to_string())?;
    Ok(hit.and_then(|hit| {
        visible_parts
            .get(hit.geometry_id as usize)
            .and_then(|&part| view.entity_by_part.get(part))
            .copied()
    }))
}

fn ifc_view_pad_rect(viewport: egui::Rect, north_up: bool) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(viewport.right() - 104.0, viewport.top() + 8.0),
        egui::vec2(96.0, if north_up { 118.0 } else { 96.0 }),
    )
}

fn draw_diagonal_arrow(ui: &egui::Ui, rect: egui::Rect, dx: f32, dy: f32, color: egui::Color32) {
    let center = rect.center();
    let dir = egui::vec2(dx, dy).normalized();
    let tail = center - dir * 5.0;
    let head = center + dir * 5.0;
    let stroke = egui::Stroke::new(1.5, color);
    ui.painter().line_segment([tail, head], stroke);
    let perp = egui::vec2(-dir.y, dir.x);
    let wing = 3.8;
    ui.painter()
        .line_segment([head, head - dir * wing + perp * wing], stroke);
    ui.painter()
        .line_segment([head, head - dir * wing - perp * wing], stroke);
}

fn show_ifc_view_pad(
    context: &egui::Context,
    viewport: egui::Rect,
    index: usize,
    pose: &mut CameraPose,
) -> bool {
    let mut changed = false;
    let targets = view_pad_targets(*pose);
    egui::Area::new(egui::Id::new(("ifc-view-pad", index)))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::RIGHT_TOP)
        .fixed_pos(egui::pos2(viewport.right() - 8.0, viewport.top() + 8.0))
        .show(context, |ui| {
            ui.spacing_mut().button_padding = egui::vec2(1.0, 1.0);
            let (pad_rect, _) =
                ui.allocate_exact_size(egui::vec2(96.0, 96.0), egui::Sense::hover());
            let center = pad_rect.center();
            let visuals = ui.visuals();
            ui.painter().circle_filled(center, 47.0, visuals.window_fill);
            ui.painter().circle_stroke(
                center,
                47.0,
                egui::Stroke::new(1.0, visuals.window_stroke.color),
            );
            let cell_size = 24.0;
            let step = 27.0;
            for cell in 0..9 {
                let col = (cell % 3) as f32 - 1.0;
                let row = (cell / 3) as f32 - 1.0;
                let cell_center = center + egui::vec2(col * step, row * step);
                let cell_rect =
                    egui::Rect::from_center_size(cell_center, egui::vec2(cell_size, cell_size));
                let id = ui.id().with(("pad-cell", index, cell));
                let top_click_id = ui.id().with(("pad-top-click", index));
                if cell == 4 {
                    let label = view_pad_label(pose.frame);
                    let near = closest_axis_face(pose.frame.outward);
                    let resp = ui.interact(cell_rect, id, egui::Sense::click());
                    ui.painter()
                        .circle_filled(cell_center, 12.0, visuals.selection.bg_fill);
                    ui.painter().text(
                        cell_center,
                        egui::Align2::CENTER_CENTER,
                        label,
                        egui::FontId::proportional(9.5),
                        visuals.selection.stroke.color,
                    );
                    if resp.clicked() && north_up_available(*pose) {
                        let now = std::time::Instant::now();
                        let prev = ui
                            .ctx()
                            .data_mut(|d| d.get_temp::<std::time::Instant>(top_click_id));
                        if prev.is_some_and(|t| now.duration_since(t).as_millis() <= 450) {
                            pose.frame = north_up_frame(pose.frame);
                            changed = true;
                            ui.ctx().data_mut(|d| d.remove::<std::time::Instant>(top_click_id));
                        } else {
                            ui.ctx().data_mut(|d| d.insert_temp(top_click_id, now));
                        }
                    }
                    let tip = if north_up_available(*pose) {
                        format!("{label} · Double-click for Project North")
                    } else {
                        format!("{label} · near {}", near.label())
                    };
                    resp.on_hover_text(tip);
                } else if let Some(target) = &targets[cell] {
                    let resp = ui.interact(cell_rect, id, egui::Sense::click());
                    let active = view_snap_active(*pose, target.frame);
                    let fill = if active {
                        visuals.selection.bg_fill
                    } else if resp.hovered() {
                        visuals.widgets.hovered.bg_fill
                    } else {
                        egui::Color32::TRANSPARENT
                    };
                    if fill != egui::Color32::TRANSPARENT {
                        ui.painter().circle_filled(cell_center, 11.5, fill);
                    }
                    let fg = if active {
                        visuals.selection.stroke.color
                    } else {
                        visuals.text_color()
                    };
                    match cell {
                        0 => draw_diagonal_arrow(ui, cell_rect, -1.0, -1.0, fg),
                        2 => draw_diagonal_arrow(ui, cell_rect, 1.0, -1.0, fg),
                        6 => draw_diagonal_arrow(ui, cell_rect, -1.0, 1.0, fg),
                        8 => draw_diagonal_arrow(ui, cell_rect, 1.0, 1.0, fg),
                        _ => {
                            let face = closest_axis_face(target.frame.outward);
                            ui.painter().text(
                                cell_center,
                                egui::Align2::CENTER_CENTER,
                                face.short(),
                                egui::FontId::proportional(10.5),
                                fg,
                            );
                        }
                    }
                    if resp.clicked() {
                        let is_top = closest_axis_face(target.frame.outward) == AxisFace::Top;
                        if is_top {
                            let now = std::time::Instant::now();
                            let prev = ui
                                .ctx()
                                .data_mut(|d| d.get_temp::<std::time::Instant>(top_click_id));
                            if prev.is_some_and(|t| now.duration_since(t).as_millis() <= 450) {
                                pose.frame = north_up_frame(target.frame);
                                ui.ctx().data_mut(|d| d.remove::<std::time::Instant>(top_click_id));
                            } else {
                                pose.frame = camera_frame(
                                    AxisFace::Top.vector(),
                                    pose.frame.up,
                                    pose.frame.right,
                                );
                                ui.ctx().data_mut(|d| d.insert_temp(top_click_id, now));
                            }
                        } else {
                            pose.frame = target.frame;
                        }
                        changed = true;
                    }
                    resp.on_hover_text(&target.tooltip);
                }
            }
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
    grid_lines: Vec<cai_m0_ifc::IfcGridLine>,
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
                if let Some(entity) = entity_by_part.get_mut(part) {
                    *entity = id;
                }
            }
        }
        let base_colors = gpu.iter().map(|part| part.material.color).collect();
        Ok(Self {
            scene: Arc::new(egui::mutex::Mutex::new(Scene {
                context: context.clone(),
                model: gpu,
            })),
            pose: CameraPose::new(model.center, model.radius * 3.5),
            parts: model.parts_by_entity,
            entities: model.entities,
            bounds: model.bounds_by_entity,
            entity_by_part,
            globals: model.globals,
            grid_lines: model.grid_lines,
            visible: ifc_scene::Visibility::new(count),
            triangles: model.triangles,
            selected: Default::default(),
            box_start: None,
            base_colors,
        })
    }

    fn set_selection(&mut self, selection: std::collections::BTreeSet<u32>) {
        if self.selected == selection {
            return;
        }
        let changed: Vec<_> = self
            .selected
            .symmetric_difference(&selection)
            .copied()
            .collect();
        self.selected = selection;
        let mut scene = self.scene.lock();
        for id in changed {
            if let Some(parts) = self.parts.get(&id) {
                for &part in parts {
                    if let Some(model_part) = scene.model.get_mut(part) {
                        model_part.material.color = if self.selected.contains(&id) {
                            td::Srgba::new_opaque(64, 174, 255)
                        } else {
                            self.base_colors
                                .get(part)
                                .copied()
                                .unwrap_or(td::Srgba::WHITE)
                        };
                    }
                }
            }
        }
    }

    fn select(&mut self, id: u32, add: bool) {
        let mut selection = if add {
            self.selected.clone()
        } else {
            Default::default()
        };
        selection.insert(id);
        self.set_selection(selection);
    }

    fn remove_selection(&mut self, id: u32) {
        let mut selection = self.selected.clone();
        selection.remove(&id);
        self.set_selection(selection);
    }

    fn hide_selected(&mut self) {
        for id in &self.selected {
            if let Some(parts) = self.parts.get(id) {
                self.visible.set(parts, false);
            }
        }
    }

    fn isolate_selection(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        for (id, parts) in &self.parts {
            self.visible.set(parts, self.selected.contains(id));
        }
    }
}

struct Scene {
    context: td::Context,
    model: td::Model<td::ColorMaterial>,
}
mod app_data;
mod audio_preview;
mod docx_preview;
mod dwg_preview;
mod folder_tree;
mod ifc_scene;
mod image_preview;
mod markup;
mod shell;
mod text_preview;
mod theme;
mod xlsx_preview;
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
    last_full: bool,
    html_webview_rect: Option<(usize, egui::Rect)>,
    #[cfg(windows)]
    html_webview: Option<(usize, String, wry::WebView)>,
}

#[cfg(windows)]
fn file_url_from_path(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let mut encoded = String::with_capacity(raw.len() + 16);
    encoded.push_str("file:///");
    for byte in raw.as_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => {
                encoded.push(*byte as char);
            }
            b => {
                encoded.push_str(&format!("%{b:02X}"));
            }
        }
    }
    encoded
}
fn raster_extent(native: egui::Vec2, turns: u8) -> egui::Vec2 {
    if turns % 2 == 0 {
        native
    } else {
        egui::vec2(native.y, native.x)
    }
}

fn raster_uv(turns: u8) -> [[f32; 2]; 4] {
    let corners = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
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
    let next_pan =
        anchor - viewport.center() - source_point * next_scale + extent * (next_scale * 0.5);
    (next_zoom, next_pan)
}

fn paint_raster(
    painter: &egui::Painter,
    texture: egui::TextureId,
    rect: egui::Rect,
    turns: u8,
    opacity: u8,
) {
    if opacity == 0 || !painter.clip_rect().intersects(rect) {
        return;
    }
    let mut mesh = egui::Mesh::with_texture(texture);
    let positions = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    let color = egui::Color32::from_rgba_unmultiplied(255, 255, 255, opacity);
    mesh.vertices.extend(
        positions
            .into_iter()
            .zip(raster_uv(turns))
            .map(|(pos, uv)| egui::epaint::Vertex {
                pos,
                uv: egui::pos2(uv[0], uv[1]),
                color,
            }),
    );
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
    left_pan: bool,
    continuous_prev_height: Option<f32>,
    continuous_next_height: Option<f32>,
    markup: &mut markup::Markup,
    page: markup::Page,
    active: bool,
) -> (bool, f32, egui::Vec2, Option<i32>, Option<egui::Rect>, egui::Response) {
    let extent = raster_extent(native, turns);
    let available = ui.available_size().max(egui::vec2(1.0, 1.0));
    let fit_scale = raster_fit_scale(available, extent, fit);
    let (viewport, response) = ui.allocate_exact_size(available, egui::Sense::click_and_drag());
    let mut scale = fit_scale * zoom;
    let mut activate = false;
    let mut page_step = None;
    if response.hovered() {
        let (wheel, zoom_delta, modifiers) =
            ui.input(|input| (input.smooth_scroll_delta, input.zoom_delta(), input.modifiers));
        if (zoom_delta - 1.0).abs() > 1e-4 {
            if let Some(anchor) = ui
                .input(|input| input.pointer.hover_pos())
                .filter(|p| viewport.contains(*p))
            {
                (zoom, pan) = zoom_raster_at_anchor(
                    zoom,
                    pan,
                    extent,
                    viewport,
                    fit_scale,
                    anchor,
                    zoom_delta,
                );
                scale = fit_scale * zoom;
                activate = true;
            }
        } else if modifiers.ctrl && wheel.y.abs() > f32::EPSILON {
            if let Some(anchor) = ui
                .input(|input| input.pointer.hover_pos())
                .filter(|p| viewport.contains(*p))
            {
                (zoom, pan) = zoom_raster_at_anchor(
                    zoom,
                    pan,
                    extent,
                    viewport,
                    fit_scale,
                    anchor,
                    (wheel.y * 0.002).exp(),
                );
                scale = fit_scale * zoom;
                activate = true;
            }
        } else if wheel.y.abs() > f32::EPSILON || wheel.x.abs() > f32::EPSILON {
            if modifiers.shift {
                pan.x += wheel.y;
            } else {
                pan.x += wheel.x;
                let base_max_pan_y = ((extent.y * scale - available.y) * 0.5).max(0.0);
                let max_pan_y = if let Some(prev_h) = continuous_prev_height {
                    (extent.y * scale * 0.5 + 12.0 + prev_h * 0.5).max(base_max_pan_y)
                } else {
                    base_max_pan_y
                };
                let min_pan_y = if let Some(next_h) = continuous_next_height {
                    -(extent.y * scale * 0.5 + 12.0 + next_h * 0.5).max(base_max_pan_y)
                } else {
                    -base_max_pan_y
                };
                let next_y = pan.y + wheel.y;
                if continuous_next_height.is_some()
                    && wheel.y < -0.5
                    && next_y <= -(extent.y * scale * 0.5 + 6.0)
                {
                    pan.y = next_y;
                    page_step = Some(1);
                } else if continuous_prev_height.is_some()
                    && wheel.y > 0.5
                    && next_y >= (extent.y * scale * 0.5 + 6.0)
                {
                    pan.y = next_y;
                    page_step = Some(-1);
                } else {
                    pan.y = next_y.clamp(min_pan_y, max_pan_y);
                }
            }
            activate = true;
        }
    }
    if response.dragged_by(egui::PointerButton::Middle)
        || (left_pan && markup.tool.is_none() && response.dragged_by(egui::PointerButton::Primary))
    {
        pan += response.drag_motion();
        activate = true;
    }
    let max_pan_x = ((extent.x * scale - available.x) * 0.5).max(0.0);
    let base_max_pan_y = ((extent.y * scale - available.y) * 0.5).max(0.0);
    let max_pan_y = if let Some(prev_h) = continuous_prev_height {
        (extent.y * scale * 0.5 + 12.0 + prev_h * 0.5).max(base_max_pan_y)
    } else {
        base_max_pan_y
    };
    let min_pan_y = if let Some(next_h) = continuous_next_height {
        -(extent.y * scale * 0.5 + 12.0 + next_h * 0.5).max(base_max_pan_y)
    } else {
        -base_max_pan_y
    };
    pan.x = pan.x.clamp(-max_pan_x, max_pan_x);
    pan.y = pan.y.clamp(min_pan_y, max_pan_y);
    let image_rect = egui::Rect::from_min_size(
        viewport.center() - extent * (scale * 0.5) + pan,
        extent * scale,
    );
    let painter = ui.painter().with_clip_rect(viewport);
    paint_raster(&painter, texture, image_rect, turns, 255);
    let (marked, captured) = markup.overlay(ui, &response, image_rect, turns, page, active);
    if response.hovered() {
        let pan_mode = left_pan && markup.tool.is_none();
        if response.dragged_by(egui::PointerButton::Middle)
            || (pan_mode && response.dragged_by(egui::PointerButton::Primary))
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if pan_mode {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
    }
    activate |= response.clicked()
        && response
            .interact_pointer_pos()
            .is_some_and(|point| image_rect.contains(point))
        && !marked;
    (activate, zoom, pan, page_step, captured, response)
}

impl Probe {
    fn new(cc: &eframe::CreationContext<'_>, base: &Path, demo: bool) -> Fallible<Self> {
        let app_paths = app_data::AppPaths::resolve(base);
        app_paths.ensure_dirs();
        let disk_cfg = app_data::AppConfig::load(&app_paths.config_file());
        let stored_theme = disk_cfg
            .as_ref()
            .map(|c| c.theme.clone())
            .or_else(|| cc.storage.and_then(|s| s.get_string(theme::STORAGE_KEY)));
        let theme = theme::Mode::read(stored_theme.as_deref());
        theme.install(&cc.egui_ctx);
        let favorites = if let Some(cfg) = &disk_cfg {
            Some(
                cfg.favorite_paths
                    .iter()
                    .map(|p| p.to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("\n"),
            )
        } else {
            cc.storage
                .and_then(|s| s.get_string("cai.favorite-folders.v1"))
        };
        // The normal Explorer never loads the bundled demo files or creates a 3D model at startup.
        let (rows, pdf, scene, gpu, sample_img) = if demo {
            let img = raster(base)?;
            let pdf = cc.egui_ctx.load_texture(
                "sample-pdf",
                egui::ColorImage::from_rgba_unmultiplied(
                    [img.width() as usize, img.height() as usize],
                    img.as_raw(),
                ),
                egui::TextureOptions::LINEAR,
            );
            let rows = workbook(base)?;
            let cpu = cpu_model(base)?;
            let context = td::Context::from_gl_context(
                cc.gl.as_ref().ok_or("glow context unavailable")?.clone(),
            )?;
            let model = td::Model::<td::ColorMaterial>::new(&context, &cpu)?;
            (
                rows,
                Some(pdf),
                Some(Arc::new(egui::mutex::Mutex::new(Scene {
                    context: context.clone(),
                    model,
                }))),
                Some(context),
                Some(img),
            )
        } else {
            (Vec::new(), None, None, None, None)
        };
        let mut shell = shell::Shell::new(base, theme, favorites, demo);
        if let Some(cfg) = &disk_cfg {
            shell.pinned_roots = cfg.pinned_roots.clone();
        } else if let Some(saved) = cc.storage.and_then(|s| s.get_string("cai.pinned-roots.v1")) {
            shell.pinned_roots = saved
                .lines()
                .filter(|line| !line.is_empty())
                .map(PathBuf::from)
                .collect();
        }
        shell.configure_app_data(app_paths);
        if let Some(img) = sample_img {
            shell.seed_raster_cpu_image((0, 0), img);
        }
        Ok(Self {
            shell,
            mode: 0,
            active: 0,
            rows,
            pdf,
            scene,
            fixture_camera: CameraPose::new_y_up([0.0; 3], 8.0),
            visible: [true; 2],
            gpu,
            gpu_attempted: demo,
            last_full: false,
            html_webview_rect: None,
            #[cfg(windows)]
            html_webview: None,
        })
    }
    fn model_pane(&mut self, ui: &mut egui::Ui, index: usize) {
        if index == 2 {
            self.fixture_model_pane(ui, index);
        } else {
            self.ifc_model_pane(ui, index);
        }
    }

    fn fixture_model_pane(&mut self, ui: &mut egui::Ui, index: usize) {
        let (rect, response) = ui.allocate_exact_size(
            ui.available_size().max(egui::vec2(1.0, 1.0)),
            egui::Sense::click_and_drag(),
        );
        if response.clicked() || response.dragged() {
            self.shell.activate(&mut self.active, index);
        }
        let Some(scene) = self.scene.clone() else {
            return;
        };
        let pose = &mut self.fixture_camera;
        if response.dragged_by(egui::PointerButton::Secondary) {
            let view_height = pose.distance * 2.0 * (22.5_f32.to_radians()).tan();
            let delta = pan_delta(
                response.drag_motion(),
                rect.height(),
                view_height,
                pose.frame,
            );
            for (target, movement) in pose.target.iter_mut().zip(delta) {
                *target += movement;
            }
            ui.ctx().request_repaint();
        } else if response.dragged_by(egui::PointerButton::Primary)
            && ui.input(|i| i.modifiers.shift)
        {
            orbit_pose(pose, -response.drag_motion());
        }
        if response.hovered() {
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            pose.distance =
                (pose.distance * (-wheel * 0.003).exp()).clamp(pose.fit * 0.25, pose.fit * 5.0);
        }
        let (frame, distance, origin, fit) = (pose.frame, pose.distance, pose.target, pose.fit);
        let visible = self.visible;
        let workspace = self.shell.theme.palette().workspace;
        ui.painter().add(egui::PaintCallback {
            rect,
            callback: Arc::new(egui_glow::CallbackFn::new(move |info, _| {
                let v = info.viewport_in_pixels();
                let clip = info.viewport.intersect(info.clip_rect);
                let c = egui::epaint::ViewportInPixels::from_points(
                    &clip,
                    info.pixels_per_point,
                    info.screen_size_px,
                );
                if v.width_px <= 0 || v.height_px <= 0 || c.width_px <= 0 || c.height_px <= 0 {
                    return;
                }
                let scene = scene.lock();
                let viewport = td::Viewport {
                    x: v.left_px,
                    y: v.from_bottom_px,
                    width: v.width_px as u32,
                    height: v.height_px as u32,
                };
                let scissor = td::ScissorBox {
                    x: c.left_px,
                    y: c.from_bottom_px,
                    width: c.width_px as u32,
                    height: c.height_px as u32,
                };
                let center = td::vec3(origin[0], origin[1], origin[2]);
                let eye = center
                    + td::vec3(frame.outward[0], frame.outward[1], frame.outward[2]) * distance;
                let up = td::vec3(frame.up[0], frame.up[1], frame.up[2]);
                let camera = td::Camera::new_perspective(
                    viewport,
                    eye,
                    center,
                    up,
                    td::degrees(45.0),
                    fit * 0.001,
                    fit * 100.0,
                );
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
                let objects = scene
                    .model
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| visible.get(*i).copied().unwrap_or(true))
                    .map(|(_, m)| m as &dyn td::Object);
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
        let show_north_up = false;
        let pad_rect = ifc_view_pad_rect(rect, show_north_up);
        let pointer = ui.input(|input| input.pointer.interact_pos());
        let over_pad = pointer.is_some_and(|point| pad_rect.contains(point));
        let mut activated = response.clicked() || response.dragged();
        let mut selection_error = None;
        let workspace = self.shell.theme.palette().workspace;
        {
            let Some(view) = self.shell.ifc_mut(index) else {
                return;
            };

            if response.dragged_by(egui::PointerButton::Middle) && !over_pad {
                let view_height = view.pose.fit / view.pose.zoom;
                let delta = pan_delta(
                    response.drag_motion(),
                    rect.height() * pixels_per_point,
                    view_height,
                    view.pose.frame,
                );
                for (target, movement) in view.pose.target.iter_mut().zip(delta) {
                    *target += movement;
                }
                activated = true;
            } else if response.dragged_by(egui::PointerButton::Primary)
                && ui.input(|input| input.modifiers.shift)
                && !over_pad
            {
                let pivot =
                    selected_bounds_center(&view.bounds, &view.selected).unwrap_or(view.pose.target);
                orbit_pose_around_pivot(&mut view.pose, pivot, response.drag_motion());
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
                        activated |= zoom_pose_at_anchor(
                            &mut view.pose,
                            viewport,
                            pixel,
                            (wheel * 0.003).exp(),
                        );
                    }
                }
            }

            let modifiers = ui.input(|input| input.modifiers);
            if response.drag_started_by(egui::PointerButton::Primary)
                && !modifiers.shift
                && !modifiers.ctrl
                && !over_pad
            {
                view.box_start = response.interact_pointer_pos();
            }
            if response.dragged_by(egui::PointerButton::Primary)
                && !modifiers.shift
                && !modifiers.ctrl
                && !over_pad
            {
                if let (Some(start), Some(end)) = (view.box_start, response.interact_pointer_pos())
                {
                    if (end - start).length() >= 4.0 {
                        let area = egui::Rect::from_two_pos(start, end);
                        let (fill, stroke) = if end.x >= start.x {
                            (
                                egui::Color32::from_rgba_unmultiplied(55, 145, 245, 36),
                                egui::Color32::from_rgb(90, 175, 255),
                            )
                        } else {
                            (
                                egui::Color32::from_rgba_unmultiplied(64, 185, 115, 36),
                                egui::Color32::from_rgb(95, 210, 140),
                            )
                        };
                        ui.painter().rect_filled(area, 1.0, fill);
                        ui.painter().rect_stroke(
                            area,
                            1.0,
                            egui::Stroke::new(1.0, stroke),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
            }
            let mut primary_click = response.clicked_by(egui::PointerButton::Primary) && !over_pad;
            if response.drag_stopped_by(egui::PointerButton::Primary) {
                if let Some(start) = view.box_start.take() {
                    if let Some(end) = response.interact_pointer_pos() {
                        if (end - start).length() >= 4.0 {
                            let camera = camera_for_pose(view.pose, viewport);
                            let selection = box_selected_entities(
                                view,
                                &camera,
                                rect,
                                pixels_per_point,
                                start,
                                end,
                            );
                            view.set_selection(selection);
                            activated = true;
                        } else if !over_pad {
                            primary_click = true;
                        }
                    }
                }
            }
            if primary_click {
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
            if response.hovered() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                view.set_selection(Default::default());
                activated = true;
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
            let cull_camera = camera_for_pose(view.pose, viewport);
            let mut draw_mask = (*visible).clone();
            for (&id, &bounds) in &view.bounds {
                if let Some(parts) = view.parts.get(&id) {
                    if let Some(projected) =
                        entity_screen_bounds(&cull_camera, bounds, rect, pixels_per_point)
                    {
                        if !projected.intersects(rect) {
                            for &part in parts {
                                if let Some(flag) = draw_mask.get_mut(part) {
                                    *flag = false;
                                }
                            }
                        }
                    }
                }
            }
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
                    if viewport_pixels.width_px <= 0
                        || viewport_pixels.height_px <= 0
                        || scissor.width_px <= 0
                        || scissor.height_px <= 0
                    {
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
                    let objects = scene
                        .model
                        .iter()
                        .enumerate()
                        .filter(|(part, _)| draw_mask.get(*part).copied().unwrap_or(false))
                        .map(|(_, model_part)| model_part as &dyn td::Object);
                    target.render_partially(scissor, &camera, objects, &[]);
                })),
            });

            if show_ifc_view_pad(ui.ctx(), rect, index, &mut view.pose) {
                activated = true;
            }
            if !view.grid_lines.is_empty() {
                let painter = ui.painter().with_clip_rect(rect);
                let cam_pos = cull_camera.position();
                let cam_dir = (cull_camera.target() - cam_pos).normalize();
                let near_z = 0.2_f32;
                let project = |p: td::Vec3| -> Option<egui::Pos2> {
                    let px = cull_camera.pixel_at_position(p);
                    let pt = egui::pos2(
                        rect.left() + px.x / pixels_per_point,
                        rect.bottom() - px.y / pixels_per_point,
                    );
                    (pt.x.is_finite()
                        && pt.y.is_finite()
                        && pt.x.abs() < 50_000.0
                        && pt.y.abs() < 50_000.0)
                        .then_some(pt)
                };
                let grid_stroke =
                    egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(110, 170, 225, 115));
                for gl in &view.grid_lines {
                    let mut p0 = td::vec3(gl.start[0], gl.start[1], gl.start[2]);
                    let mut p1 = td::vec3(gl.end[0], gl.end[1], gl.end[2]);
                    let d0 = (p0 - cam_pos).dot(cam_dir);
                    let d1 = (p1 - cam_pos).dot(cam_dir);
                    if d0 < near_z && d1 < near_z {
                        continue;
                    }
                    if d0 < near_z {
                        let t = (near_z - d0) / (d1 - d0).max(1e-6);
                        p0 = p0 + (p1 - p0) * t;
                    } else if d1 < near_z {
                        let t = (near_z - d1) / (d0 - d1).max(1e-6);
                        p1 = p1 + (p0 - p1) * t;
                    }
                    if let (Some(a), Some(b)) = (project(p0), project(p1)) {
                        painter.line_segment([a, b], grid_stroke);
                        if d1 >= near_z && !gl.tag.is_empty() && rect.contains(b) {
                            painter.circle_filled(
                                b,
                                8.5,
                                egui::Color32::from_rgba_unmultiplied(30, 40, 54, 210),
                            );
                            painter.circle_stroke(b, 8.5, grid_stroke);
                            painter.text(
                                b,
                                egui::Align2::CENTER_CENTER,
                                &gl.tag,
                                egui::FontId::proportional(9.5),
                                egui::Color32::from_rgb(220, 235, 250),
                            );
                        }
                    }
                }
            }
            if !modifiers.ctrl {
                response.context_menu(|ui| {
                    if ui
                        .add_enabled(
                            !view.selected.is_empty(),
                            egui::Button::new("Hide selected"),
                        )
                        .clicked()
                    {
                        view.hide_selected();
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            !view.selected.is_empty(),
                            egui::Button::new("Isolate selected"),
                        )
                        .clicked()
                    {
                        view.isolate_selection();
                        ui.close();
                    }
                    if ui.button("Show all").clicked() {
                        view.visible.show_all();
                        ui.close();
                    }
                    if ui.button("Fit").clicked() {
                        view.pose.reset();
                        ui.close();
                    }
                });
            }
        }
        if activated {
            self.shell.activate(&mut self.active, index);
            ui.ctx().request_repaint();
        }
        if let Some(error) = selection_error {
            self.shell
                .report_preview_error(format!("IFC selection failed: {error}"));
        }
    }
    fn raster_descriptor(&self, index: usize) -> Option<(egui::TextureId, egui::Vec2)> {
        let texture = if index == 0 {
            self.pdf.as_ref()?
        } else {
            self.shell.raster(index)?
        };
        Some((texture.id(), texture.resolution_vec2()))
    }

    fn raster_pane(&mut self, ui: &mut egui::Ui, index: usize) {
        let Some(primary) = self.raster_descriptor(index) else {
            return;
        };
        let turns = self.shell.raster_quarter_turns(index);
        let mut zoom = self.shell.raster_zoom(index);
        let fit = self.shell.raster_fit(index);
        let pan = self.shell.raster_pan(index);
        let pixels_per_point = ui.pixels_per_point();
        if let Some(compare) = self.shell.comparison(index) {
            if let Some(other) = self.raster_descriptor(compare.other) {
                let available = ui.available_size().max(egui::vec2(1.0, 1.0));
                let (viewport, response) =
                    ui.allocate_exact_size(available, egui::Sense::click_and_drag());
                let layers = [primary, other];
                let extent = layers.map(|(_, size)| raster_extent(size, turns));
                let union = extent[0].max(extent[1]);
                let fit_scale = raster_fit_scale(available, union, fit);
                let mut scale = fit_scale * zoom;
                let mut pan = pan;
                let mut interacted = false;
                let mut compare = compare;
                let origin_before = viewport.center() - union * (scale * 0.5) + pan;
                if response.hovered() {
                    let wheel = ui.input(|input| input.smooth_scroll_delta.y);
                    if wheel.abs() > f32::EPSILON {
                        if let Some(anchor) = ui
                            .input(|input| input.pointer.hover_pos())
                            .filter(|p| viewport.contains(*p))
                        {
                            let factor = (wheel * 0.002).exp();
                            if compare.locked {
                                (zoom, pan) = zoom_raster_at_anchor(
                                    zoom,
                                    pan,
                                    union,
                                    viewport,
                                    fit_scale,
                                    anchor,
                                    factor,
                                );
                                scale = fit_scale * zoom;
                            } else {
                                let anchor_in_union = (anchor - origin_before) / scale;
                                compare.zoom_top_at(anchor_in_union, factor);
                                self.shell.set_comparison(index, compare);
                            }
                            interacted = true;
                        }
                    }
                }
                if compare.locked {
                    if response.dragged_by(egui::PointerButton::Middle)
                        || response.dragged_by(egui::PointerButton::Primary)
                    {
                        pan += response.drag_motion();
                        interacted = true;
                    }
                } else if response.dragged_by(egui::PointerButton::Primary)
                    || response.dragged_by(egui::PointerButton::Middle)
                {
                    self.shell
                        .pan_comparison_top(index, response.drag_motion(), scale);
                    if let Some(updated) = self.shell.comparison(index) {
                        compare = updated;
                    }
                    interacted = true;
                }
                self.shell.set_raster_view(index, zoom, pan);
                let required_width = pdf_render_target_width(
                    primary.1,
                    available,
                    fit,
                    zoom,
                    turns,
                    pixels_per_point,
                );
                self.shell
                    .ensure_pdf_resolution(ui.ctx(), index, required_width);
                let origin = viewport.center() - union * (scale * 0.5) + pan;
                let painter = ui.painter().with_clip_rect(viewport);
                let top_alpha = ((u16::from(compare.opacity) * 255 + 50) / 100) as u8;
                for (i, layer) in compare.layer_order().into_iter().enumerate() {
                    let layer_scale = scale * compare.layer_scale(layer);
                    let rect = egui::Rect::from_min_size(
                        origin + compare.screen_offset(layer, scale),
                        extent[layer] * layer_scale,
                    );
                    paint_raster(
                        &painter,
                        layers[layer].0,
                        rect,
                        turns,
                        if i == 0 { 255 } else { top_alpha },
                    );
                }
                if response.clicked() || interacted {
                    self.shell.activate(&mut self.active, index);
                }
                return;
            }
        }
        let page = self.shell.markup_page(index);
        let available = ui.available_size().max(egui::vec2(1.0, 1.0));
        let continuous = self.shell.pdf_continuous(index);
        let prev_page = if continuous {
            self.shell.pdf_prev_page_descriptor(ui.ctx(), index)
        } else {
            None
        };
        let next_page = if continuous {
            self.shell.pdf_next_page_descriptor(ui.ctx(), index)
        } else {
            None
        };
        let extent = raster_extent(primary.1, turns);
        let fit_scale = raster_fit_scale(available, extent, fit);
        let scale = fit_scale * zoom;
        let prev_scaled_size = prev_page.map(|(_, prev_native)| {
            let prev_extent = raster_extent(prev_native, turns);
            let target_w = extent.x * scale;
            let prev_scale = target_w / prev_extent.x.max(1.0);
            prev_extent * prev_scale
        });
        let next_scaled_size = next_page.map(|(_, next_native)| {
            let next_extent = raster_extent(next_native, turns);
            let target_w = extent.x * scale;
            let next_scale = target_w / next_extent.x.max(1.0);
            next_extent * next_scale
        });
        let left_pan = self.shell.left_pan;
        let (activate, zoom, pan, page_step, captured, response) = show_raster(
            ui,
            primary.0,
            primary.1,
            fit,
            zoom,
            pan,
            turns,
            left_pan,
            prev_scaled_size.map(|s| s.y),
            next_scaled_size.map(|s| s.y),
            &mut self.shell.markup,
            page,
            self.active == index,
        );
        let primary_h = extent.y * scale;
        let painter = ui.painter().with_clip_rect(response.rect);
        if let (Some((prev_tex, _)), Some(prev_size)) = (prev_page, prev_scaled_size) {
            let prev_rect = egui::Rect::from_min_size(
                egui::pos2(
                    response.rect.center().x - prev_size.x * 0.5 + pan.x,
                    response.rect.center().y - primary_h * 0.5 - 12.0 - prev_size.y + pan.y,
                ),
                prev_size,
            );
            paint_raster(&painter, prev_tex, prev_rect, turns, 255);
        }
        if let (Some((next_tex, _)), Some(next_size)) = (next_page, next_scaled_size) {
            let next_rect = egui::Rect::from_min_size(
                egui::pos2(
                    response.rect.center().x - next_size.x * 0.5 + pan.x,
                    response.rect.center().y + primary_h * 0.5 + 12.0 + pan.y,
                ),
                next_size,
            );
            paint_raster(&painter, next_tex, next_rect, turns, 255);
        }
        if let Some(captured_rect) = captured {
            self.shell
                .capture_raster_region(ui.ctx(), page, captured_rect);
        }
        response.context_menu(|ui| self.shell.raster_context_menu(ui, index, page));
        self.shell.set_raster_view(index, zoom, pan);
        if let Some(step) = page_step {
            self.shell.step_pdf_page(ui.ctx(), index, step);
            if continuous {
                let adj_y = if step > 0 {
                    let h2 = next_scaled_size.map_or(primary_h, |s| s.y);
                    pan.y + (primary_h + h2) * 0.5 + 12.0
                } else {
                    let h0 = prev_scaled_size.map_or(primary_h, |s| s.y);
                    pan.y - (primary_h + h0) * 0.5 - 12.0
                };
                self.shell
                    .set_raster_view(index, zoom, egui::vec2(pan.x, adj_y));
            }
        }
        let required_width =
            pdf_render_target_width(primary.1, available, fit, zoom, turns, pixels_per_point);
        self.shell
            .ensure_pdf_resolution(ui.ctx(), index, required_width);
        if activate {
            self.shell.activate(&mut self.active, index);
        }
    }

    fn pane(&mut self, ui: &mut egui::Ui, index: usize, size: egui::Vec2) {
        ui.push_id(index, |ui| {
            let area = egui::Rect::from_min_size(ui.next_widget_position(), size);
            if self.mode != 0
                && ui.input(|i| i.pointer.any_pressed())
                && ui.rect_contains_pointer(area)
                && self.active != index
            {
                self.shell.activate(&mut self.active, index);
            }
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(area)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
                |ui| {
                    ui.set_clip_rect(ui.clip_rect().intersect(area));
                    ui.set_min_size(size);
                    match index {
                        0 => self.raster_pane(ui, index),
                        1 => {
                            egui::ScrollArea::both().show(ui, |ui| {
                                egui::Grid::new("sheet").striped(true).show(ui, |ui| {
                                    for row in &self.rows {
                                        for value in row {
                                            if ui.selectable_label(false, value).clicked() {
                                                self.shell.activate(&mut self.active, index);
                                            }
                                        }
                                        ui.end_row();
                                    }
                                });
                            });
                        }
                        2 => self.model_pane(ui, index),
                        _ if self.shell.has_workbook(index) => {
                            if self.shell.workbook_pane(ui, index) {
                                self.shell.activate(&mut self.active, index);
                            }
                        }
                        _ if self.shell.has_docx(index) => {
                            if self.shell.docx_pane(ui, index) {
                                self.shell.activate(&mut self.active, index);
                            }
                        }
                        _ if self.shell.has_audio(index) => {
                            if self.shell.audio_pane(ui, index) {
                                self.shell.activate(&mut self.active, index);
                            }
                        }
                        _ if self.shell.has_video(index) => {
                            if self.shell.video_pane(ui, index) {
                                self.shell.activate(&mut self.active, index);
                            }
                        }
                        _ if self.shell.has_cad(index) => {
                            if self.shell.cad_pane(ui, index) {
                                self.shell.activate(&mut self.active, index);
                            }
                        }
                        _ if self.shell.ifc(index).is_some() => self.model_pane(ui, index),
                        _ => {
                            if self.shell.raster(index).is_some() {
                                self.raster_pane(ui, index);
                            } else if self.shell.is_html(index) && !self.shell.html_code_mode(index) {
                                #[cfg(windows)]
                                if self.mode == 0 && index == self.active {
                                    let avail = ui.available_size().max(egui::vec2(1.0, 1.0));
                                    let (rect, _) =
                                        ui.allocate_exact_size(avail, egui::Sense::hover());
                                    self.html_webview_rect = Some((index, rect));
                                    return;
                                }
                                if let Some(blocks) = self.shell.html_rendered_blocks(index) {
                                    let p = self.shell.theme.palette();
                                    egui::ScrollArea::vertical().show(ui, |ui| {
                                        ui.vertical_centered(|ui| {
                                            let w = (ui.available_width() - 32.0).min(820.0).max(240.0);
                                            egui::Frame::new()
                                                .fill(p.panel)
                                                .stroke(egui::Stroke::new(1.0, p.border))
                                                .corner_radius(3.0)
                                                .inner_margin(egui::Margin::symmetric(28, 22))
                                                .show(ui, |ui| {
                                                    ui.set_width(w);
                                                    for (kind, text) in blocks {
                                                        match kind {
                                                            1..=4 => {
                                                                let sz = match kind {
                                                                    1 => 22.0,
                                                                    2 => 18.0,
                                                                    3 => 15.5,
                                                                    _ => 14.0,
                                                                };
                                                                ui.add_space(6.0);
                                                                ui.add(
                                                                    egui::Label::new(
                                                                        egui::RichText::new(text)
                                                                            .size(sz)
                                                                            .strong()
                                                                            .color(p.primary),
                                                                    )
                                                                    .wrap()
                                                                    .selectable(true),
                                                                );
                                                                ui.add_space(4.0);
                                                            }
                                                            5 => {
                                                                ui.add(
                                                                    egui::Label::new(
                                                                        egui::RichText::new(format!("  •  {text}"))
                                                                            .size(13.5)
                                                                            .color(p.primary),
                                                                    )
                                                                    .wrap()
                                                                    .selectable(true),
                                                                );
                                                            }
                                                            6 => {
                                                                egui::Frame::new()
                                                                    .fill(p.background)
                                                                    .stroke(egui::Stroke::new(1.0, p.border))
                                                                    .inner_margin(egui::Margin::same(10))
                                                                    .show(ui, |ui| {
                                                                        ui.add(
                                                                            egui::Label::new(
                                                                                egui::RichText::new(text)
                                                                                    .monospace()
                                                                                    .size(12.5),
                                                                            )
                                                                            .wrap()
                                                                            .selectable(true),
                                                                        );
                                                                    });
                                                            }
                                                            7 => {
                                                                ui.separator();
                                                            }
                                                            _ => {
                                                                ui.add(
                                                                    egui::Label::new(
                                                                        egui::RichText::new(text)
                                                                            .size(13.5)
                                                                            .color(p.primary),
                                                                    )
                                                                    .wrap()
                                                                    .selectable(true),
                                                                );
                                                                ui.add_space(5.0);
                                                            }
                                                        }
                                                    }
                                                });
                                        });
                                    });
                                }
                            } else if let Some(body) = self.shell.text(index) {
                                egui::ScrollArea::both().show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(egui::RichText::new(body).monospace())
                                            .selectable(true),
                                    );
                                });
                            }
                        }
                    }
                },
            );
        });
    }
}
impl eframe::App for Probe {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.shell.save_app_config();
        storage.set_string(theme::STORAGE_KEY, self.shell.theme.stored().to_owned());
        storage.set_string(
            "cai.favorite-folders.v1",
            self.shell
                .favorite_paths
                .iter()
                .map(|p| p.to_string_lossy())
                .collect::<Vec<_>>()
                .join("\n"),
        );
        storage.set_string(
            "cai.pinned-roots.v1",
            self.shell
                .pinned_roots
                .iter()
                .map(|p| p.to_string_lossy())
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        if !self.gpu_attempted && self.shell.needs_ifc_gpu() {
            self.gpu_attempted = true;
            self.gpu = frame
                .gl()
                .and_then(|gl| td::Context::from_gl_context(gl.clone()).ok());
        }
        if self.shell.full != self.last_full {
            self.last_full = self.shell.full;
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.shell.full));
        }
        self.html_webview_rect = None;
        self.shell_frame(ui);
        #[cfg(windows)]
        {
            let popup_open = egui::Popup::is_any_open(ui.ctx());
            if let Some((doc_id, rect)) = self.html_webview_rect.take().filter(|_| !popup_open) {
                if rect.width() > 24.0 && rect.height() > 24.0 {
                    let target_url = self
                        .shell
                        .document_path(doc_id)
                        .map(file_url_from_path);
                    if let Some(url) = target_url {
                        let bounds = wry::Rect {
                            position: wry::dpi::LogicalPosition::new(
                                f64::from(rect.min.x),
                                f64::from(rect.min.y),
                            )
                            .into(),
                            size: wry::dpi::LogicalSize::new(
                                f64::from(rect.width()),
                                f64::from(rect.height()),
                            )
                            .into(),
                        };
                        let reuse = self
                            .html_webview
                            .as_ref()
                            .is_some_and(|(id, prev_url, _)| *id == doc_id && *prev_url == url);
                        if reuse {
                            if let Some((_, _, wv)) = &self.html_webview {
                                let _ = wv.set_bounds(bounds);
                                let _ = wv.set_visible(true);
                            }
                        } else {
                            self.html_webview = None;
                            if let Ok(wv) = wry::WebViewBuilder::new()
                                .with_url(&url)
                                .with_bounds(bounds)
                                .build_as_child(frame)
                            {
                                self.html_webview = Some((doc_id, url, wv));
                            }
                        }
                    }
                }
            } else if let Some((_, _, wv)) = &self.html_webview {
                let _ = wv.set_visible(false);
            }
        }
    }
}
fn run() -> Fallible<()> {
    let base = bundle()?;
    let mut args = std::env::args_os().skip(1);
    let verb = args.next();
    match verb.as_deref().and_then(|v| v.to_str()) {
        Some("--pdf-worker" | "--pdf-preview-check") => {
            let path = args.next().map(PathBuf::from).ok_or("expected PDF path")?;
            let page: u32 = args
                .next()
                .ok_or("expected zero-based page number")?
                .to_str()
                .ok_or("invalid page number")?
                .parse()?;
            let worker = verb.as_deref().and_then(|v| v.to_str()) == Some("--pdf-worker");
            let target_width = if worker {
                args.next()
                    .ok_or("expected PDF render width")?
                    .to_str()
                    .ok_or("invalid PDF render width")?
                    .parse()?
            } else {
                pdf_preview::INITIAL_RENDER_WIDTH
            };
            if args.next().is_some() {
                return Err("unexpected PDF argument".into());
            }
            if worker {
                pdf_worker::render(&base, &path, page, target_width)
            } else {
                let rendered = pdf_preview::render(&path, page, target_width)?;
                println!(
                    "PASS: selected PDF page {page} raster={}x{} pages={}",
                    rendered.image.width(),
                    rendered.image.height(),
                    rendered.pages
                );
                Ok(())
            }
        }
        Some("--ifc-preview-check") => {
            let path = args.next().map(PathBuf::from).ok_or("expected IFC path")?;
            let scene = ifc_scene::load(&path)?;
            let mapped = scene.parts_by_entity.iter().all(|(id, parts)| {
                parts.iter().all(|&part| {
                    scene
                        .model
                        .geometries
                        .get(part)
                        .is_some_and(|entry| entry.name.ends_with(&format!("(#{id})")))
                })
            });
            if !mapped {
                return Err("IFC source-to-mesh mapping is invalid".into());
            }
            println!(
                "ifc={} entities={} primitives={} triangles={} #30={}",
                scene.model.name,
                scene.parts_by_entity.len(),
                scene.model.geometries.len(),
                scene.triangles,
                scene.globals.get(&30).map(String::as_str).unwrap_or("-")
            );
            Ok(())
        }
        Some("--xlsx-preview-check") => {
            let path = args.next().map(PathBuf::from).ok_or("expected XLSX path")?;
            let workbook = xlsx_preview::load(&path).map_err(std::io::Error::other)?;
            let sheet = workbook
                .sheets
                .first()
                .ok_or("Workbook has no visible sheets")?;
            let first = sheet
                .rows
                .first()
                .and_then(|row| row.first())
                .map(String::as_str)
                .unwrap_or("");
            println!(
                "sheet={} sheets={} first={} rows={} clipped={}",
                sheet.name,
                workbook.sheets.len(),
                first,
                sheet.rows.len(),
                workbook.clipped || sheet.clipped
            );
            Ok(())
        }
        Some("--self-test") => check(&base),
        mode => {
            let demo = mode == Some("--demo");
            let app_paths = app_data::AppPaths::resolve(&base);
            app_paths.ensure_dirs();
            #[cfg(windows)]
            unsafe {
                std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", app_paths.webview_cache_dir());
            }
            eframe::run_native(
                "CAI-Files",
                eframe::NativeOptions {
                    renderer: eframe::Renderer::Glow,
                    depth_buffer: 24,
                    viewport: egui::ViewportBuilder::default()
                        .with_app_id("CAI-Files")
                        .with_inner_size([1200.0, 750.0]),
                    ..Default::default()
                },
                Box::new(move |cc| {
                    Ok(Box::new(
                        Probe::new(cc, &base, demo)
                            .map_err(|e| std::io::Error::other(e.to_string()))?,
                    ))
                }),
            )?;
            Ok(())
        }
    }
}
fn main() {
    if let Err(err) = run() {
        eprintln!("{err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod camera_tests {
    use super::*;
    fn point_on_target_plane(
        pose: CameraPose,
        viewport: td::Viewport,
        pixel: (f32, f32),
    ) -> td::Vector3<f32> {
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

        let (next_zoom, next_pan) =
            zoom_raster_at_anchor(zoom, pan, extent, viewport, fit_scale, anchor, 1.6);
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
        let initial =
            pdf_render_target_width(native, viewport, shell::RasterFit::Page, 1.0, 0, 1.0);
        let zoomed = pdf_render_target_width(native, viewport, shell::RasterFit::Page, 2.0, 0, 2.0);
        let capped = pdf_render_target_width(native, viewport, shell::RasterFit::Page, 4.0, 0, 4.0);
        assert_eq!(initial, pdf_preview::INITIAL_RENDER_WIDTH);
        assert_eq!(zoomed, 2400);
        assert_eq!(capped, pdf_preview::MAX_RENDER_WIDTH);
    }

    #[test]
    fn pan_moves_target_in_camera_plane_with_drag_direction() {
        let drag = egui::vec2(12.0, 18.0);
        let front = face_frame(AxisFace::Front, CameraPose::new([0.0; 3], 10.0).frame);
        let flat = pan_delta(drag, 600.0, 8.0, front);
        assert!(flat[0] < 0.0 && flat[2] > 0.0);
        assert_eq!(flat[1], 0.0);
        let top = face_frame(AxisFace::Top, front);
        let rotated = pan_delta(egui::vec2(12.0, 0.0), 600.0, 8.0, top);
        assert!(rotated[0] > 0.0 && rotated[2].abs() < 1e-6);
        let reversed = pan_delta(-drag, 600.0, 8.0, front);
        for (a, b) in flat.into_iter().zip(reversed) {
            assert!((a + b).abs() < 1e-6);
        }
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
    fn view_snap_sets_ifc_z_up_orthographic_orientation() {
        let mut pose = CameraPose::new([0.0; 3], 10.0);
        snap_camera(&mut pose, ViewSnap::Face(AxisFace::Top));
        assert_eq!(pose.frame.outward, AxisFace::Top.vector());
        assert_eq!(pose.frame.up, [0.0, -1.0, 0.0]);
        assert_eq!(view_pad_label(pose.frame), "T");

        snap_camera(&mut pose, ViewSnap::Face(AxisFace::Right));
        assert_eq!(pose.frame.outward, AxisFace::Right.vector());
        assert_eq!(pose.frame.up, [0.0, 0.0, 1.0]);

        let iso = isometric_frame(pose.frame, 1.0, 1.0);
        snap_camera(
            &mut pose,
            ViewSnap::Iso {
                horizontal: 1.0,
                vertical: 1.0,
            },
        );
        assert!(view_snap_active(pose, iso));
        assert_eq!(view_pad_label(pose.frame), "ISO");

        snap_camera(&mut pose, ViewSnap::Face(AxisFace::Front));
        assert_eq!(view_pad_label(pose.frame), "F");
        assert_eq!(pose.frame.outward, AxisFace::Front.vector());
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
    fn view_pad_cardinal_slots_follow_the_current_camera_frame() {
        let mut pose = CameraPose::new([0.0; 3], 10.0);
        snap_camera(&mut pose, ViewSnap::Face(AxisFace::Front));
        let front = view_pad_targets(pose);
        assert_eq!(
            closest_axis_face(front[1].as_ref().unwrap().frame.outward),
            AxisFace::Top
        );
        assert_eq!(
            closest_axis_face(front[3].as_ref().unwrap().frame.outward),
            AxisFace::Left
        );
        assert_eq!(
            closest_axis_face(front[5].as_ref().unwrap().frame.outward),
            AxisFace::Right
        );
        assert_eq!(
            closest_axis_face(front[7].as_ref().unwrap().frame.outward),
            AxisFace::Bottom
        );

        snap_camera(&mut pose, ViewSnap::Face(AxisFace::Top));
        let top = view_pad_targets(pose);
        assert_eq!(
            closest_axis_face(top[1].as_ref().unwrap().frame.outward),
            AxisFace::Front
        );
        assert_eq!(
            closest_axis_face(top[3].as_ref().unwrap().frame.outward),
            AxisFace::Right
        );
        assert_eq!(
            closest_axis_face(top[5].as_ref().unwrap().frame.outward),
            AxisFace::Left
        );
        assert_eq!(
            closest_axis_face(top[7].as_ref().unwrap().frame.outward),
            AxisFace::Back
        );
    }

    #[test]
    fn view_pad_iso_targets_are_unique_and_match_world_axes() {
        let mut pose = CameraPose::new([0.0; 3], 10.0);
        let corners = [0, 2, 6, 8];
        let targets = view_pad_targets(pose);
        let current = pose.frame.outward;
        let mut directions = Vec::new();
        for cell in corners {
            let outward = targets[cell].as_ref().unwrap().frame.outward;
            assert!(is_isometric(outward));
            assert!(vector_dot(outward, current) < 0.999);
            assert!(
                !directions
                    .iter()
                    .any(|existing| vector_dot(*existing, outward) > 0.999)
            );
            directions.push(outward);
        }

        snap_camera(&mut pose, ViewSnap::Face(AxisFace::Front));
        let face_targets = view_pad_targets(pose);
        for cell in corners {
            assert!(is_isometric(
                face_targets[cell].as_ref().unwrap().frame.outward
            ));
        }
    }

    #[test]
    fn north_up_control_tracks_top_view_and_resets_to_world_north() {
        let mut pose = CameraPose::new([0.0; 3], 10.0);
        snap_camera(&mut pose, ViewSnap::Face(AxisFace::Top));
        assert!(north_up_available(pose));
        assert!(north_up_aligned(pose.frame));

        pose.frame = camera_frame(AxisFace::Top.vector(), [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert!(north_up_available(pose));
        assert!(!north_up_aligned(pose.frame));
        assert!(north_up_angle(pose.frame).abs() > 0.1);
        pose.frame = north_up_frame(pose.frame);
        assert!(north_up_aligned(pose.frame));

        snap_camera(&mut pose, ViewSnap::Face(AxisFace::Front));
        assert!(!north_up_available(pose));
    }

    #[test]
    fn selected_entity_bounds_define_the_orbit_center() {
        let bounds = std::collections::BTreeMap::from([
            (
                1,
                ifc_scene::Bounds3 {
                    min: [0.0, 0.0, 0.0],
                    max: [2.0, 4.0, 2.0],
                },
            ),
            (
                2,
                ifc_scene::Bounds3 {
                    min: [4.0, -2.0, 2.0],
                    max: [8.0, 2.0, 6.0],
                },
            ),
        ]);
        let selection = std::collections::BTreeSet::from([1, 2]);
        assert_eq!(
            selected_bounds_center(&bounds, &selection),
            Some([4.0, 1.0, 3.0])
        );
        assert_eq!(
            selected_bounds_center(&bounds, &std::collections::BTreeSet::new()),
            None
        );
    }

    #[test]
    fn horizontal_orbit_follows_revit_drag_direction() {
        let mut pose = CameraPose::new([0.0; 3], 10.0);
        snap_camera(&mut pose, ViewSnap::Face(AxisFace::Front));
        let initial = pose.frame;
        orbit_pose(&mut pose, egui::vec2(25.0, 0.0));
        assert!(pose.frame.outward[0] < 0.0);
        assert!(pose.frame.outward[2].abs() < 1e-6);
        orbit_pose(&mut pose, egui::vec2(-25.0, 0.0));
        assert!(
            vector_length(std::array::from_fn(
                |axis| pose.frame.outward[axis] - initial.outward[axis]
            )) < 1e-5
        );

        orbit_pose(&mut pose, egui::vec2(0.0, 25.0));
        assert!(pose.frame.outward[2] > 0.0);
    }

    #[test]
    fn orbit_around_selected_pivot_keeps_distance_to_pivot() {
        let mut pose = CameraPose::new([0.0, 0.0, 0.0], 10.0);
        let pivot = [3.0, 2.0, 1.0];
        let before = vector_length(std::array::from_fn(|axis| pose.target[axis] - pivot[axis]));
        orbit_pose_around_pivot(&mut pose, pivot, egui::vec2(30.0, 15.0));
        let after = vector_length(std::array::from_fn(|axis| pose.target[axis] - pivot[axis]));
        assert!((before - after).abs() < 1e-4);
        assert!(pose.frame.right[2].abs() < 1e-5);
    }

    #[test]
    fn orthographic_fit_uses_world_space_view_height() {
        let viewport = td::Viewport::new_at_origo(800, 600);
        let mut pose = CameraPose::new([0.0; 3], 10.0);
        snap_camera(&mut pose, ViewSnap::Face(AxisFace::Front));
        let camera = camera_for_pose(pose, viewport);
        let target = td::vec3(0.0, 0.0, 0.0);
        let above = td::vec3(0.0, 0.0, 1.0);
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
        assert_eq!(raster_uv(0), [[0., 0.], [1., 0.], [1., 1.], [0., 1.]]);
        assert_eq!(raster_uv(1), [[0., 1.], [0., 0.], [1., 0.], [1., 1.]]);
        assert_eq!(raster_uv(2), [[1., 1.], [0., 1.], [0., 0.], [1., 0.]]);
        assert_eq!(raster_uv(3), [[1., 0.], [1., 1.], [0., 1.], [0., 0.]]);
        assert_eq!(raster_uv(4), raster_uv(0));
    }
}
