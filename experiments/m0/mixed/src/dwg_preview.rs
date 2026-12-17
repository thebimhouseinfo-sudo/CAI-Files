//! Fast read-only DWG/DXF drawing reader using acadrust.
use acadrust::{
    CadDocument, DwgReader, DxfReader,
    entities::EntityType,
    objects::ObjectType,
};
use eframe::egui::Color32;
use std::{
    collections::{HashMap, HashSet},
    f64::consts::TAU,
    fs,
    path::Path,
};

const MAX_SOURCE: u64 = 64 * 1024 * 1024;
const MAX_SEGMENTS_PER_SPACE: usize = 2_000_000;

pub(super) struct CadSpace {
    pub name: String,
    pub is_model: bool,
    pub segments: Vec<([f32; 2], [f32; 2], Color32, f32)>,
    pub wipeouts: Vec<Vec<[f32; 2]>>,
    pub texts: Vec<([f32; 2], f32, f32, f32, String, Color32)>,
    pub min: [f32; 2],
    pub max: [f32; 2],
}

pub(super) struct CadDrawing {
    pub spaces: Vec<CadSpace>,
    pub entity_count: usize,
}

pub(super) fn accepts(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("dwg") || ext.eq_ignore_ascii_case("dxf"))
}

fn load_cad_doc(path: &Path) -> Result<CadDocument, String> {
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_SOURCE {
        return Err("CAD drawing exceeds the 64 MiB preview size limit".into());
    }
    let is_dxf = path
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("dxf"));
    if is_dxf {
        let reader = DxfReader::from_file(path).map_err(|e| e.to_string())?;
        reader.read().map_err(|e| e.to_string())
    } else {
        let mut reader = DwgReader::from_file(path).map_err(|e| e.to_string())?;
        reader.read().map_err(|e| e.to_string())
    }
}

pub(super) fn load(path: &Path) -> Result<CadDrawing, String> {
    if !accepts(path) || !fs::symlink_metadata(path).map_err(|e| e.to_string())?.is_file() {
        return Err("Select a regular DWG or DXF file".into());
    }
    let doc = load_cad_doc(path)?;
    let mut xrefs: HashMap<String, CadDocument> = HashMap::new();
    if let Some(parent) = path.parent() {
        for br in doc.block_records.iter() {
            if xrefs.len() >= 16 {
                break;
            }
            if (br.flags.is_xref || br.flags.is_xref_overlay) && !br.xref_path.trim().is_empty() {
                let raw_rel = br.xref_path.trim().replace('\\', "/");
                let candidate = parent.join(&raw_rel);
                let resolved = if candidate.is_file() {
                    Some(candidate)
                } else {
                    let direct = Path::new(br.xref_path.trim());
                    if direct.is_file() {
                        Some(direct.to_path_buf())
                    } else {
                        direct
                            .file_name()
                            .map(|f| parent.join(f))
                            .filter(|p| p.is_file())
                    }
                };
                if let Some(xp) = resolved {
                    if xp != path {
                        if let Ok(xdoc) = load_cad_doc(&xp) {
                            xrefs.insert(br.name.to_ascii_lowercase(), xdoc);
                        }
                    }
                }
            }
        }
    }

    let mut spaces = Vec::new();
    let mut total_entities = 0_usize;

    let model = extract_space(
        &doc,
        &xrefs,
        "*Model_Space",
        "Model".to_owned(),
        true,
        &HashSet::new(),
        &mut total_entities,
    );
    let model_segments = model.segments.clone();
    let model_texts = model.texts.clone();
    let model_min = model.min;
    let model_max = model.max;
    spaces.push(model);

    let mut layouts: Vec<(String, String)> = Vec::new();
    for block in doc.block_records.iter() {
        let bname = &block.name;
        if bname.eq_ignore_ascii_case("*Model_Space") {
            continue;
        }
        if bname.to_ascii_lowercase().starts_with("*paper_space")
            || doc.objects.contains_key(&block.layout)
        {
            let label = doc
                .objects
                .get(&block.layout)
                .and_then(|obj| match obj {
                    ObjectType::Layout(layout) => {
                        let n = layout.name.trim();
                        (!n.is_empty()).then(|| n.to_owned())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| bname.trim_start_matches('*').to_owned());
            if !label.eq_ignore_ascii_case("Model") {
                layouts.push((bname.clone(), label));
            }
        }
    }
    layouts.sort_by(|a, b| a.1.cmp(&b.1));
    for (block_name, label) in layouts {
        let mut space = extract_space(
            &doc,
            &xrefs,
            &block_name,
            label,
            false,
            &HashSet::new(),
            &mut total_entities,
        );
        // Project Model_Space into any active Paper Space viewports using the viewport's camera.
        for entity in doc.entities_in_block(&block_name) {
            if let EntityType::Viewport(vp) = entity {
                if vp.id > 1
                    && !vp.common.invisible
                    && vp.width > 0.0
                    && vp.height > 0.0
                    && !model_segments.is_empty()
                {
                    let vp_frozen: HashSet<String> = vp
                        .frozen_layers
                        .iter()
                        .filter_map(|h| {
                            doc.layers
                                .iter()
                                .find(|l| l.handle == *h)
                                .map(|l| l.name.to_ascii_lowercase())
                        })
                        .collect();
                    let (src_segs, src_texts) = if vp_frozen.is_empty() {
                        (&model_segments, &model_texts)
                    } else {
                        let mut dummy = 0_usize;
                        let filtered = extract_space(
                            &doc,
                            &xrefs,
                            "*Model_Space",
                            String::new(),
                            true,
                            &vp_frozen,
                            &mut dummy,
                        );
                        // Store into local bindings via Cow-like approach below
                        let (mcx, mcy, scale, twist) = if vp.view_height > 0.0 {
                            (
                                vp.view_target.x + vp.view_center.x,
                                vp.view_target.y + vp.view_center.y,
                                vp.height / vp.view_height,
                                vp.twist_angle,
                            )
                        } else {
                            let mw = (model_max[0] - model_min[0]).max(1e-3) as f64;
                            let mh = (model_max[1] - model_min[1]).max(1e-3) as f64;
                            (
                                (model_min[0] + model_max[0]) as f64 * 0.5,
                                (model_min[1] + model_max[1]) as f64 * 0.5,
                                ((vp.width * 0.9) / mw).min((vp.height * 0.9) / mh),
                                0.0,
                            )
                        };
                        let (ts, tc) = twist.sin_cos();
                        let project = |pt: [f32; 2]| -> [f32; 2] {
                            let dx = f64::from(pt[0]) - mcx;
                            let dy = f64::from(pt[1]) - mcy;
                            [
                                (vp.center.x + (dx * tc - dy * ts) * scale) as f32,
                                (vp.center.y + (dx * ts + dy * tc) * scale) as f32,
                            ]
                        };
                        let min_x = (vp.center.x - vp.width * 0.5) as f32;
                        let max_x = (vp.center.x + vp.width * 0.5) as f32;
                        let min_y = (vp.center.y - vp.height * 0.5) as f32;
                        let max_y = (vp.center.y + vp.height * 0.5) as f32;
                        for &(a, b, color, dash) in &filtered.segments {
                            if let Some((ca, cb)) =
                                clip_segment_rect(project(a), project(b), min_x, min_y, max_x, max_y)
                            {
                                push_seg(&mut space, ca, cb, color, dash * scale as f32);
                            }
                        }
                        for (pos, h, wrap_w, rot, text, color) in &filtered.texts {
                            let pp = project(*pos);
                            if pp[0] >= min_x && pp[0] <= max_x && pp[1] >= min_y && pp[1] <= max_y
                            {
                                space.texts.push((
                                    pp,
                                    *h * scale as f32,
                                    *wrap_w * scale as f32,
                                    *rot + twist as f32,
                                    text.clone(),
                                    *color,
                                ));
                            }
                        }
                        continue;
                    };
                    let _ = (src_segs, src_texts);
                    let (mcx, mcy, scale, twist) = if vp.view_height > 0.0 {
                        (
                            vp.view_target.x + vp.view_center.x,
                            vp.view_target.y + vp.view_center.y,
                            vp.height / vp.view_height,
                            vp.twist_angle,
                        )
                    } else {
                        let mw = (model_max[0] - model_min[0]).max(1e-3) as f64;
                        let mh = (model_max[1] - model_min[1]).max(1e-3) as f64;
                        (
                            (model_min[0] + model_max[0]) as f64 * 0.5,
                            (model_min[1] + model_max[1]) as f64 * 0.5,
                            ((vp.width * 0.9) / mw).min((vp.height * 0.9) / mh),
                            0.0,
                        )
                    };
                    let (ts, tc) = twist.sin_cos();
                    let project = |pt: [f32; 2]| -> [f32; 2] {
                        let dx = f64::from(pt[0]) - mcx;
                        let dy = f64::from(pt[1]) - mcy;
                        let rx = dx * tc - dy * ts;
                        let ry = dx * ts + dy * tc;
                        [
                            (vp.center.x + rx * scale) as f32,
                            (vp.center.y + ry * scale) as f32,
                        ]
                    };
                    let min_x = (vp.center.x - vp.width * 0.5) as f32;
                    let max_x = (vp.center.x + vp.width * 0.5) as f32;
                    let min_y = (vp.center.y - vp.height * 0.5) as f32;
                    let max_y = (vp.center.y + vp.height * 0.5) as f32;
                    for &(a, b, color, dash) in &model_segments {
                        let pa = project(a);
                        let pb = project(b);
                        if let Some((ca, cb)) =
                            clip_segment_rect(pa, pb, min_x, min_y, max_x, max_y)
                        {
                            push_seg(&mut space, ca, cb, color, dash * scale as f32);
                        }
                    }
                    for (pos, h, wrap_w, rot, text, color) in &model_texts {
                        let pp = project(*pos);
                        if pp[0] >= min_x && pp[0] <= max_x && pp[1] >= min_y && pp[1] <= max_y {
                            space.texts.push((
                                pp,
                                *h * scale as f32,
                                *wrap_w * scale as f32,
                                *rot + twist as f32,
                                text.clone(),
                                *color,
                            ));
                        }
                    }
                }
            }
        }
        spaces.push(space);
    }

    Ok(CadDrawing {
        spaces,
        entity_count: total_entities,
    })
}

fn clip_segment_rect(
    a: [f32; 2],
    b: [f32; 2],
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
) -> Option<([f32; 2], [f32; 2])> {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let mut t0 = 0.0_f32;
    let mut t1 = 1.0_f32;
    for (p, q) in [
        (-dx, a[0] - min_x),
        (dx, max_x - a[0]),
        (-dy, a[1] - min_y),
        (dy, max_y - a[1]),
    ] {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                if r > t0 {
                    t0 = r;
                }
            } else {
                if r < t0 {
                    return None;
                }
                if r < t1 {
                    t1 = r;
                }
            }
        }
    }
    Some((
        [a[0] + t0 * dx, a[1] + t0 * dy],
        [a[0] + t1 * dx, a[1] + t1 * dy],
    ))
}

fn effective_layer<'a>(entity_layer: &'a str, parent_layer: &'a str) -> &'a str {
    if (entity_layer.is_empty() || entity_layer == "0") && !parent_layer.is_empty() {
        parent_layer
    } else {
        entity_layer
    }
}

fn find_layer<'a>(doc: &'a CadDocument, layer_name: &str) -> Option<&'a acadrust::tables::Layer> {
    doc.layers
        .get(layer_name)
        .or_else(|| doc.layers.iter().find(|l| l.name.eq_ignore_ascii_case(layer_name)))
}

fn is_layer_frozen(
    doc: &CadDocument,
    layer_name: &str,
    extra_frozen: &HashSet<String>,
) -> bool {
    find_layer(doc, layer_name).is_some_and(|l| l.flags.frozen)
        || extra_frozen.contains(&layer_name.to_ascii_lowercase())
}

fn is_layer_off(doc: &CadDocument, layer_name: &str) -> bool {
    find_layer(doc, layer_name).is_some_and(|l| l.flags.off)
}

fn is_layer_hidden(doc: &CadDocument, layer_name: &str) -> bool {
    find_layer(doc, layer_name).is_some_and(|l| l.flags.off || l.flags.frozen)
}

fn is_entity_hidden(
    doc: &CadDocument,
    common: &acadrust::entities::EntityCommon,
    parent_layer: &str,
    extra_frozen: &HashSet<String>,
) -> bool {
    if common.invisible {
        return true;
    }
    let layer = effective_layer(&common.layer, parent_layer);
    is_layer_frozen(doc, layer, extra_frozen) || is_layer_off(doc, layer)
}

fn resolve_entity_color(
    doc: &CadDocument,
    common: &acadrust::entities::EntityCommon,
    parent_layer: &str,
) -> Color32 {
    if let Some((r, g, b)) = common.color.rgb() {
        return Color32::from_rgb(r, g, b);
    }
    let idx = common.color.index().unwrap_or(256);
    let resolved_idx = if idx == 256 || idx == 0 {
        let layer_name = effective_layer(&common.layer, parent_layer);
        doc.layers
            .get(layer_name)
            .and_then(|l| l.color.index())
            .unwrap_or(7)
    } else {
        idx
    };
    aci_index_to_color(resolved_idx)
}

fn aci_index_to_color(index: u16) -> Color32 {
    match index {
        1 => Color32::from_rgb(235, 85, 85),
        2 => Color32::from_rgb(235, 215, 80),
        3 => Color32::from_rgb(90, 210, 110),
        4 => Color32::from_rgb(80, 215, 220),
        5 => Color32::from_rgb(95, 145, 240),
        6 => Color32::from_rgb(215, 110, 225),
        7 => Color32::from_rgb(215, 222, 232),
        8 => Color32::from_rgb(130, 138, 148),
        9 => Color32::from_rgb(175, 182, 192),
        10..=19 => Color32::from_rgb(230, 95, 85),
        20..=29 => Color32::from_rgb(235, 140, 75),
        30..=49 => Color32::from_rgb(235, 185, 75),
        50..=69 => Color32::from_rgb(175, 225, 85),
        70..=109 => Color32::from_rgb(85, 205, 125),
        110..=139 => Color32::from_rgb(85, 205, 205),
        140..=179 => Color32::from_rgb(95, 155, 235),
        180..=219 => Color32::from_rgb(185, 115, 230),
        220..=249 => Color32::from_rgb(225, 115, 175),
        250..=255 => {
            let v = 70 + ((index - 250) as u8) * 32;
            Color32::from_rgb(v, v, v)
        }
        _ => Color32::from_rgb(215, 222, 232),
    }
}

fn resolve_dash_world(doc: &CadDocument, common: &acadrust::entities::EntityCommon) -> f32 {
    let lt = common.linetype.trim().to_ascii_uppercase();
    let dashed = !lt.is_empty()
        && lt != "CONTINUOUS"
        && lt != "BYLAYER"
        && lt != "BYBLOCK";
    if !dashed {
        return 0.0;
    }
    let scale = (common.linetype_scale * doc.header.linetype_scale.max(0.01)).max(0.05);
    let base = if lt.contains("DOT") {
        2.0
    } else if lt.contains("CENTER") || lt.contains("PHANTOM") {
        10.0
    } else {
        6.0
    };
    (base * scale) as f32
}

fn clean_mtext(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '{' || c == '}' {
            i += 1;
            continue;
        }
        if c == '\\' && i + 1 < chars.len() {
            let next = chars[i + 1];
            if next == 'P' {
                out.push('\n');
                i += 2;
                continue;
            }
            if next == '~' {
                out.push(' ');
                i += 2;
                continue;
            }
            if matches!(next, '\\' | '{' | '}') {
                out.push(next);
                i += 2;
                continue;
            }
            if next == 'S' || next == 's' {
                i += 2;
                while i < chars.len() && chars[i] != ';' {
                    let ch = chars[i];
                    out.push(if ch == '^' || ch == '#' { '/' } else { ch });
                    i += 1;
                }
                if i < chars.len() && chars[i] == ';' {
                    i += 1;
                }
                continue;
            }
            if matches!(next, 'f' | 'F' | 'H' | 'W' | 'Q' | 'T' | 'C' | 'A' | 'p') {
                i += 2;
                while i < chars.len() && chars[i] != ';' {
                    i += 1;
                }
                if i < chars.len() && chars[i] == ';' {
                    i += 1;
                }
                continue;
            }
            if matches!(next, 'L' | 'l' | 'O' | 'o' | 'K' | 'k') {
                i += 2;
                continue;
            }
        }
        if c == '%' && i + 2 < chars.len() && chars[i + 1] == '%' {
            match chars[i + 2] {
                'd' | 'D' => {
                    out.push('°');
                    i += 3;
                    continue;
                }
                'c' | 'C' => {
                    out.push('Ø');
                    i += 3;
                    continue;
                }
                'p' | 'P' => {
                    out.push('±');
                    i += 3;
                    continue;
                }
                'u' | 'U' | 'o' | 'O' => {
                    i += 3;
                    continue;
                }
                _ => (),
            }
        }
        out.push(c);
        i += 1;
    }
    out.trim().to_owned()
}

#[derive(Clone, Copy)]
struct Xform2 {
    tx: f64,
    ty: f64,
    sx: f64,
    sy: f64,
    rot: f64,
}

impl Xform2 {
    fn identity() -> Self {
        Self {
            tx: 0.0,
            ty: 0.0,
            sx: 1.0,
            sy: 1.0,
            rot: 0.0,
        }
    }
    fn apply(self, x: f64, y: f64) -> [f32; 2] {
        let sx = x * self.sx;
        let sy = y * self.sy;
        let (s, c) = self.rot.sin_cos();
        [(self.tx + sx * c - sy * s) as f32, (self.ty + sx * s + sy * c) as f32]
    }
    fn compose(self, child: Self) -> Self {
        let p = self.apply(child.tx, child.ty);
        Self {
            tx: f64::from(p[0]),
            ty: f64::from(p[1]),
            sx: self.sx * child.sx,
            sy: self.sy * child.sy,
            rot: self.rot + child.rot,
        }
    }
}

fn extract_space(
    doc: &CadDocument,
    xrefs: &HashMap<String, CadDocument>,
    block_name: &str,
    label: String,
    is_model: bool,
    extra_frozen: &HashSet<String>,
    total_entities: &mut usize,
) -> CadSpace {
    let mut space = CadSpace {
        name: label,
        is_model,
        segments: Vec::new(),
        wipeouts: Vec::new(),
        texts: Vec::new(),
        min: [f32::INFINITY, f32::INFINITY],
        max: [f32::NEG_INFINITY, f32::NEG_INFINITY],
    };
    let xf = Xform2::identity();
    for entity in doc.entities_in_block(block_name) {
        *total_entities += 1;
        collect_entity(doc, xrefs, entity, xf, "", extra_frozen, 0, &mut space);
        if space.segments.len() >= MAX_SEGMENTS_PER_SPACE {
            break;
        }
    }
    if !space.min[0].is_finite() {
        space.min = [0.0, 0.0];
        space.max = [100.0, 100.0];
    }
    space
}

fn push_seg(space: &mut CadSpace, a: [f32; 2], b: [f32; 2], color: Color32, dash: f32) {
    if !a[0].is_finite() || !a[1].is_finite() || !b[0].is_finite() || !b[1].is_finite() {
        return;
    }
    if space.segments.len() >= MAX_SEGMENTS_PER_SPACE {
        return;
    }
    for p in [a, b] {
        space.min[0] = space.min[0].min(p[0]);
        space.min[1] = space.min[1].min(p[1]);
        space.max[0] = space.max[0].max(p[0]);
        space.max[1] = space.max[1].max(p[1]);
    }
    space.segments.push((a, b, color, dash));
}

fn collect_entity(
    doc: &CadDocument,
    xrefs: &HashMap<String, CadDocument>,
    entity: &EntityType,
    xf: Xform2,
    parent_layer: &str,
    extra_frozen: &HashSet<String>,
    depth: usize,
    space: &mut CadSpace,
) {
    if space.segments.len() >= MAX_SEGMENTS_PER_SPACE {
        return;
    }
    if entity.common().invisible {
        return;
    }
    if let EntityType::Insert(ins) = entity {
        let ins_layer = effective_layer(&ins.common.layer, parent_layer);
        // AutoCAD rule: a FROZEN layer hides the entire INSERT; an OFF layer only hides
        // child entities on layer "0" (which inherit ins_layer), NOT children on other ON layers.
        if is_layer_frozen(doc, ins_layer, extra_frozen) {
            return;
        }
    } else if is_entity_hidden(doc, entity.common(), parent_layer, extra_frozen) {
        return;
    }
    match entity {
        EntityType::Line(l) => {
            let color = resolve_entity_color(doc, &l.common, parent_layer);
            let dash = resolve_dash_world(doc, &l.common);
            push_seg(
                space,
                xf.apply(l.start.x, l.start.y),
                xf.apply(l.end.x, l.end.y),
                color,
                dash,
            );
        }
        EntityType::Circle(c) => {
            let color = resolve_entity_color(doc, &c.common, parent_layer);
            let dash = resolve_dash_world(doc, &c.common);
            let steps = 20;
            let mut prev = xf.apply(c.center.x + c.radius, c.center.y);
            for i in 1..=steps {
                let a = (i as f64 / steps as f64) * TAU;
                let cur = xf.apply(c.center.x + c.radius * a.cos(), c.center.y + c.radius * a.sin());
                push_seg(space, prev, cur, color, dash);
                prev = cur;
            }
        }
        EntityType::Arc(arc) => {
            let color = resolve_entity_color(doc, &arc.common, parent_layer);
            let dash = resolve_dash_world(doc, &arc.common);
            let mut sweep = arc.end_angle - arc.start_angle;
            if sweep <= 0.0 {
                sweep += TAU;
            }
            let steps = ((sweep / TAU) * 24.0).ceil().clamp(6.0, 24.0) as usize;
            let mut prev = xf.apply(
                arc.center.x + arc.radius * arc.start_angle.cos(),
                arc.center.y + arc.radius * arc.start_angle.sin(),
            );
            for i in 1..=steps {
                let a = arc.start_angle + sweep * (i as f64 / steps as f64);
                let cur = xf.apply(
                    arc.center.x + arc.radius * a.cos(),
                    arc.center.y + arc.radius * a.sin(),
                );
                push_seg(space, prev, cur, color, dash);
                prev = cur;
            }
        }
        EntityType::LwPolyline(pl) => {
            let color = resolve_entity_color(doc, &pl.common, parent_layer);
            let dash = resolve_dash_world(doc, &pl.common);
            if pl.vertices.len() < 2 {
                return;
            }
            for w in pl.vertices.windows(2) {
                emit_bulge_seg(
                    space,
                    xf,
                    [w[0].location.x, w[0].location.y],
                    [w[1].location.x, w[1].location.y],
                    w[0].bulge,
                    color,
                    dash,
                );
            }
            if pl.is_closed {
                let first = &pl.vertices[0];
                let last = &pl.vertices[pl.vertices.len() - 1];
                emit_bulge_seg(
                    space,
                    xf,
                    [last.location.x, last.location.y],
                    [first.location.x, first.location.y],
                    last.bulge,
                    color,
                    dash,
                );
            }
        }
        EntityType::Polyline2D(pl) => {
            let color = resolve_entity_color(doc, &pl.common, parent_layer);
            let dash = resolve_dash_world(doc, &pl.common);
            if pl.vertices.len() < 2 {
                return;
            }
            for w in pl.vertices.windows(2) {
                emit_bulge_seg(
                    space,
                    xf,
                    [w[0].location.x, w[0].location.y],
                    [w[1].location.x, w[1].location.y],
                    w[0].bulge,
                    color,
                    dash,
                );
            }
            if pl.is_closed() {
                let first = &pl.vertices[0];
                let last = &pl.vertices[pl.vertices.len() - 1];
                emit_bulge_seg(
                    space,
                    xf,
                    [last.location.x, last.location.y],
                    [first.location.x, first.location.y],
                    last.bulge,
                    color,
                    dash,
                );
            }
        }
        EntityType::Polyline3D(pl) => {
            let color = resolve_entity_color(doc, &pl.common, parent_layer);
            let dash = resolve_dash_world(doc, &pl.common);
            if pl.vertices.len() < 2 {
                return;
            }
            for w in pl.vertices.windows(2) {
                push_seg(
                    space,
                    xf.apply(w[0].position.x, w[0].position.y),
                    xf.apply(w[1].position.x, w[1].position.y),
                    color,
                    dash,
                );
            }
            if pl.is_closed() {
                let first = &pl.vertices[0];
                let last = &pl.vertices[pl.vertices.len() - 1];
                push_seg(
                    space,
                    xf.apply(last.position.x, last.position.y),
                    xf.apply(first.position.x, first.position.y),
                    color,
                    dash,
                );
            }
        }
        EntityType::Spline(sp) => {
            let color = resolve_entity_color(doc, &sp.common, parent_layer);
            let dash = resolve_dash_world(doc, &sp.common);
            let pts = if sp.fit_points.len() >= 2 {
                &sp.fit_points
            } else {
                &sp.control_points
            };
            for w in pts.windows(2) {
                push_seg(
                    space,
                    xf.apply(w[0].x, w[0].y),
                    xf.apply(w[1].x, w[1].y),
                    color,
                    dash,
                );
            }
        }
        EntityType::Ellipse(el) => {
            let color = resolve_entity_color(doc, &el.common, parent_layer);
            let dash = resolve_dash_world(doc, &el.common);
            let a_len = el.major_axis.x.hypot(el.major_axis.y);
            if a_len > 1e-6 {
                let rot = el.major_axis.y.atan2(el.major_axis.x);
                let b_len = a_len * el.minor_axis_ratio;
                let (sr, cr) = rot.sin_cos();
                let mut sweep = el.end_parameter - el.start_parameter;
                if sweep <= 0.0 {
                    sweep += TAU;
                }
                let steps = ((sweep / TAU) * 24.0).ceil().clamp(8.0, 24.0) as usize;
                let eval = |t: f64| -> [f32; 2] {
                    let lx = a_len * t.cos();
                    let ly = b_len * t.sin();
                    xf.apply(
                        el.center.x + lx * cr - ly * sr,
                        el.center.y + lx * sr + ly * cr,
                    )
                };
                let mut prev = eval(el.start_parameter);
                for i in 1..=steps {
                    let t = el.start_parameter + sweep * (i as f64 / steps as f64);
                    let cur = eval(t);
                    push_seg(space, prev, cur, color, dash);
                    prev = cur;
                }
            }
        }
        EntityType::Solid(s) => {
            let color = resolve_entity_color(doc, &s.common, parent_layer);
            let p0 = xf.apply(s.first_corner.x, s.first_corner.y);
            let p1 = xf.apply(s.second_corner.x, s.second_corner.y);
            let p2 = xf.apply(s.fourth_corner.x, s.fourth_corner.y);
            let p3 = xf.apply(s.third_corner.x, s.third_corner.y);
            push_seg(space, p0, p1, color, 0.0);
            push_seg(space, p1, p2, color, 0.0);
            push_seg(space, p2, p3, color, 0.0);
            push_seg(space, p3, p0, color, 0.0);
        }
        EntityType::Leader(leader) => {
            if leader.vertices.len() >= 2 {
                let color = resolve_entity_color(doc, &leader.common, parent_layer);
                let dash = resolve_dash_world(doc, &leader.common);
                for w in leader.vertices.windows(2) {
                    push_seg(
                        space,
                        xf.apply(w[0].x, w[0].y),
                        xf.apply(w[1].x, w[1].y),
                        color,
                        dash,
                    );
                }
                if leader.arrow_enabled {
                    let tip = xf.apply(leader.vertices[0].x, leader.vertices[0].y);
                    let nxt = xf.apply(leader.vertices[1].x, leader.vertices[1].y);
                    let dx = nxt[0] - tip[0];
                    let dy = nxt[1] - tip[1];
                    let len = (dx * dx + dy * dy).sqrt();
                    if len > 1e-4 {
                        let ux = dx / len;
                        let uy = dy / len;
                        let px = -uy;
                        let py = ux;
                        let ah = (leader.text_height.max(1.5) * 0.8 * xf.sx.abs()) as f32;
                        push_seg(
                            space,
                            tip,
                            [tip[0] + ux * ah + px * ah * 0.45, tip[1] + uy * ah + py * ah * 0.45],
                            color,
                            0.0,
                        );
                        push_seg(
                            space,
                            tip,
                            [tip[0] + ux * ah - px * ah * 0.45, tip[1] + uy * ah - py * ah * 0.45],
                            color,
                            0.0,
                        );
                    }
                }
            }
        }
        EntityType::Text(t) => {
            let cleaned = clean_mtext(&t.value);
            if !cleaned.is_empty() {
                let color = resolve_entity_color(doc, &t.common, parent_layer);
                let pos = xf.apply(t.insertion_point.x, t.insertion_point.y);
                let rot = (xf.rot + t.rotation) as f32;
                space.texts.push((
                    pos,
                    (t.height * xf.sy.abs()).max(1e-4) as f32,
                    0.0,
                    rot,
                    cleaned,
                    color,
                ));
            }
        }
        EntityType::MText(t) => {
            let cleaned = clean_mtext(&t.value);
            if !cleaned.is_empty() {
                let color = resolve_entity_color(doc, &t.common, parent_layer);
                let pos = xf.apply(t.insertion_point.x, t.insertion_point.y);
                let wrap_w = (t.rectangle_width * xf.sx.abs()).max(0.0) as f32;
                let rot = (xf.rot + t.rotation) as f32;
                space.texts.push((
                    pos,
                    (t.height * xf.sy.abs()).max(1e-4) as f32,
                    wrap_w,
                    rot,
                    cleaned,
                    color,
                ));
            }
        }
        EntityType::AttributeEntity(attr) => {
            if attr.flags.invisible {
                return;
            }
            let cleaned = clean_mtext(&attr.value);
            if !cleaned.is_empty() {
                let color = resolve_entity_color(doc, &attr.common, parent_layer);
                let pos = xf.apply(attr.insertion_point.x, attr.insertion_point.y);
                let rot = (xf.rot + attr.rotation) as f32;
                space.texts.push((
                    pos,
                    (attr.height * xf.sy.abs()).max(1e-4) as f32,
                    0.0,
                    rot,
                    cleaned,
                    color,
                ));
            }
        }
        EntityType::AttributeDefinition(attdef) => {
            if attdef.flags.invisible || (depth > 0 && !attdef.flags.constant) {
                return;
            }
            let cleaned = clean_mtext(&attdef.default_value);
            if !cleaned.is_empty() {
                let color = resolve_entity_color(doc, &attdef.common, parent_layer);
                let pos = xf.apply(attdef.insertion_point.x, attdef.insertion_point.y);
                let rot = (xf.rot + attdef.rotation) as f32;
                space.texts.push((
                    pos,
                    (attdef.height * xf.sy.abs()).max(1e-4) as f32,
                    0.0,
                    rot,
                    cleaned,
                    color,
                ));
            }
        }
        EntityType::Hatch(h) => {
            if h.is_solid || h.pattern.name.eq_ignore_ascii_case("SOLID") {
                return;
            }
            let color = resolve_entity_color(doc, &h.common, parent_layer);
            let dash = resolve_dash_world(doc, &h.common);
            for path in &h.paths {
                let mut poly_pts: Vec<[f64; 2]> = Vec::new();
                for edge in &path.edges {
                    match edge {
                        acadrust::entities::BoundaryEdge::Line(l) => {
                            if poly_pts.is_empty() {
                                poly_pts.push([l.start.x, l.start.y]);
                            }
                            poly_pts.push([l.end.x, l.end.y]);
                            push_seg(
                                space,
                                xf.apply(l.start.x, l.start.y),
                                xf.apply(l.end.x, l.end.y),
                                color,
                                dash,
                            );
                        }
                        acadrust::entities::BoundaryEdge::CircularArc(arc) => {
                            let mut sweep = arc.end_angle - arc.start_angle;
                            if sweep <= 0.0 {
                                sweep += TAU;
                            }
                            let steps = ((sweep / TAU) * 16.0).ceil().clamp(6.0, 16.0) as usize;
                            let mut prev = xf.apply(
                                arc.center.x + arc.radius * arc.start_angle.cos(),
                                arc.center.y + arc.radius * arc.start_angle.sin(),
                            );
                            for i in 1..=steps {
                                let a = arc.start_angle + sweep * (i as f64 / steps as f64);
                                let wx = arc.center.x + arc.radius * a.cos();
                                let wy = arc.center.y + arc.radius * a.sin();
                                poly_pts.push([wx, wy]);
                                let cur = xf.apply(wx, wy);
                                push_seg(space, prev, cur, color, dash);
                                prev = cur;
                            }
                        }
                        acadrust::entities::BoundaryEdge::Polyline(poly) => {
                            if poly.vertices.len() >= 2 {
                                for v in &poly.vertices {
                                    poly_pts.push([v.x, v.y]);
                                }
                                for w in poly.vertices.windows(2) {
                                    push_seg(
                                        space,
                                        xf.apply(w[0].x, w[0].y),
                                        xf.apply(w[1].x, w[1].y),
                                        color,
                                        dash,
                                    );
                                }
                                if poly.is_closed {
                                    let f = poly.vertices[0];
                                    let l = poly.vertices[poly.vertices.len() - 1];
                                    push_seg(
                                        space,
                                        xf.apply(l.x, l.y),
                                        xf.apply(f.x, f.y),
                                        color,
                                        dash,
                                    );
                                }
                            }
                        }
                        _ => (),
                    }
                }
                if poly_pts.len() >= 3 {
                    emit_hatch_fill(&poly_pts, h, xf, color, space);
                }
            }
        }
        EntityType::Wipeout(w) => {
            if w.clip_boundary_vertices.len() >= 2 {
                let sx = if w.size.x.abs() > 1e-6 { w.size.x } else { 1.0 };
                let sy = if w.size.y.abs() > 1e-6 { w.size.y } else { 1.0 };
                let pts: Vec<[f32; 2]> = w
                    .clip_boundary_vertices
                    .iter()
                    .map(|v| {
                        let u = v.x / sx + 0.5;
                        let vv = 0.5 - v.y / sy;
                        let wx = w.insertion_point.x + w.u_vector.x * u + w.v_vector.x * vv;
                        let wy = w.insertion_point.y + w.u_vector.y * u + w.v_vector.y * vv;
                        xf.apply(wx, wy)
                    })
                    .collect();
                if pts.len() >= 3 {
                    space.wipeouts.push(pts);
                } else if pts.len() == 2 {
                    let a = pts[0];
                    let b = pts[1];
                    space.wipeouts.push(vec![a, [b[0], a[1]], b, [a[0], b[1]]]);
                }
            }
        }
        EntityType::Viewport(vp) => {
            if vp.id > 1 {
                let color = Color32::from_rgb(100, 145, 195);
                let hw = vp.width * 0.5;
                let hh = vp.height * 0.5;
                let p0 = xf.apply(vp.center.x - hw, vp.center.y - hh);
                let p1 = xf.apply(vp.center.x + hw, vp.center.y - hh);
                let p2 = xf.apply(vp.center.x + hw, vp.center.y + hh);
                let p3 = xf.apply(vp.center.x - hw, vp.center.y + hh);
                push_seg(space, p0, p1, color, 0.0);
                push_seg(space, p1, p2, color, 0.0);
                push_seg(space, p2, p3, color, 0.0);
                push_seg(space, p3, p0, color, 0.0);
            }
        }
        EntityType::Insert(ins) if depth < 8 => {
            let ins_layer = effective_layer(&ins.common.layer, parent_layer);
            for attr in &ins.attributes {
                if attr.common.invisible || attr.flags.invisible {
                    continue;
                }
                let attr_layer = effective_layer(&attr.common.layer, ins_layer);
                if is_layer_hidden(doc, attr_layer) {
                    continue;
                }
                let cleaned = clean_mtext(&attr.value);
                if !cleaned.is_empty() {
                    let color = resolve_entity_color(doc, &attr.common, ins_layer);
                    let pos = xf.apply(attr.insertion_point.x, attr.insertion_point.y);
                    let rot = (xf.rot + attr.rotation) as f32;
                    space.texts.push((
                        pos,
                        (attr.height * xf.sy.abs()).max(1e-4) as f32,
                        0.0,
                        rot,
                        cleaned,
                        color,
                    ));
                }
            }
            let child = Xform2 {
                tx: ins.insert_point.x,
                ty: ins.insert_point.y,
                sx: ins.x_scale(),
                sy: ins.y_scale(),
                rot: ins.rotation,
            };
            let next_xf = xf.compose(child);
            let mut had_entities = false;
            for sub in doc.entities_in_block(&ins.block_name) {
                had_entities = true;
                collect_entity(
                    doc,
                    xrefs,
                    sub,
                    next_xf,
                    ins_layer,
                    extra_frozen,
                    depth + 1,
                    space,
                );
                if space.segments.len() >= MAX_SEGMENTS_PER_SPACE {
                    break;
                }
            }
            if !had_entities {
                if let Some(xdoc) = xrefs.get(&ins.block_name.to_ascii_lowercase()) {
                    for sub in xdoc.entities_in_block("*Model_Space") {
                        collect_entity(
                            xdoc,
                            xrefs,
                            sub,
                            next_xf,
                            ins_layer,
                            extra_frozen,
                            depth + 1,
                            space,
                        );
                        if space.segments.len() >= MAX_SEGMENTS_PER_SPACE {
                            break;
                        }
                    }
                }
            }
        }
        _ => (),
    }
}

fn emit_bulge_seg(
    space: &mut CadSpace,
    xf: Xform2,
    p0: [f64; 2],
    p1: [f64; 2],
    bulge: f64,
    color: Color32,
    dash: f32,
) {
    if bulge.abs() < 1e-4 {
        push_seg(space, xf.apply(p0[0], p0[1]), xf.apply(p1[0], p1[1]), color, dash);
        return;
    }
    let dx = p1[0] - p0[0];
    let dy = p1[1] - p0[1];
    let chord = dx.hypot(dy);
    if chord < 1e-6 {
        return;
    }
    let theta = 4.0 * bulge.atan();
    let half_theta = theta * 0.5;
    let sin_h = half_theta.sin();
    if sin_h.abs() < 1e-6 {
        push_seg(space, xf.apply(p0[0], p0[1]), xf.apply(p1[0], p1[1]), color, dash);
        return;
    }
    let radius = (chord * 0.5 / sin_h).abs();
    let sag_offset = (chord * 0.5) / half_theta.tan();
    let mx = (p0[0] + p1[0]) * 0.5;
    let my = (p0[1] + p1[1]) * 0.5;
    let ux = -dy / chord;
    let uy = dx / chord;
    let cx = mx + ux * sag_offset;
    let cy = my + uy * sag_offset;
    let a0 = (p0[1] - cy).atan2(p0[0] - cx);
    let steps = ((theta.abs() / TAU) * 20.0).ceil().clamp(4.0, 20.0) as usize;
    let mut prev = xf.apply(p0[0], p0[1]);
    for i in 1..=steps {
        let a = a0 + theta * (i as f64 / steps as f64);
        let cur = xf.apply(cx + radius * a.cos(), cy + radius * a.sin());
        push_seg(space, prev, cur, color, dash);
        prev = cur;
    }
}

fn emit_hatch_fill(
    poly: &[[f64; 2]],
    h: &acadrust::entities::Hatch,
    xf: Xform2,
    color: Color32,
    space: &mut CadSpace,
) {
    let mut angles: Vec<(f64, f64)> = Vec::new();
    for pl in &h.pattern.lines {
        let raw_step = pl.offset.y.hypot(pl.offset.x) * h.pattern_scale.max(0.05);
        if raw_step > 1e-4 {
            angles.push((pl.angle + h.pattern_angle, raw_step));
        }
    }
    if angles.is_empty() {
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for &[x, y] in poly {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
        let span = (max_x - min_x).max(max_y - min_y).max(1.0);
        let step = (span / 16.0).max(h.pattern_scale * 2.0);
        angles.push((h.pattern_angle + std::f64::consts::FRAC_PI_4, step));
        let pname = h.pattern.name.to_ascii_uppercase();
        if pname.contains("NET") || pname.contains("CROSS") || pname.contains("GRID") {
            angles.push((
                h.pattern_angle + std::f64::consts::FRAC_PI_4 + std::f64::consts::FRAC_PI_2,
                step,
            ));
        }
    }
    for (ang, raw_step) in angles.into_iter().take(2) {
        let (s, c) = ang.sin_cos();
        let rot_pts: Vec<[f64; 2]> = poly
            .iter()
            .map(|&[x, y]| [x * c + y * s, -x * s + y * c])
            .collect();
        let mut ry_min = f64::INFINITY;
        let mut ry_max = f64::NEG_INFINITY;
        for &[_, ry] in &rot_pts {
            ry_min = ry_min.min(ry);
            ry_max = ry_max.max(ry);
        }
        let span = (ry_max - ry_min).max(1e-3);
        let step = raw_step.clamp(span / 36.0, span / 4.0);
        let mut y = ry_min + step * 0.5;
        let mut xs = Vec::new();
        while y < ry_max {
            xs.clear();
            for i in 0..rot_pts.len() {
                let a = rot_pts[i];
                let b = rot_pts[(i + 1) % rot_pts.len()];
                if (a[1] <= y && b[1] > y) || (b[1] <= y && a[1] > y) {
                    let t = (y - a[1]) / (b[1] - a[1]);
                    xs.push(a[0] + t * (b[0] - a[0]));
                }
            }
            xs.sort_by(f64::total_cmp);
            for pair in xs.chunks_exact(2) {
                let wx0 = pair[0] * c - y * s;
                let wy0 = pair[0] * s + y * c;
                let wx1 = pair[1] * c - y * s;
                let wy1 = pair[1] * s + y * c;
                push_seg(space, xf.apply(wx0, wy0), xf.apply(wx1, wy1), color, 0.0);
            }
            y += step;
        }
    }
}
