//! Fast read-only DWG/DXF drawing reader using acadrust.
use acadrust::{
    CadDocument, DwgReader, DxfReader,
    entities::EntityType,
    objects::ObjectType,
    tables::Layer,
};
use eframe::egui::Color32;
use std::{
    collections::{HashMap, HashSet},
    f64::consts::TAU,
    fs,
    path::Path,
};

const MAX_SOURCE: u64 = 64 * 1024 * 1024;
const MAX_SEGMENTS_PER_SPACE: usize = 1_500_000;
const CHUNK_SIZE: usize = 512;

pub(super) struct SegChunk {
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub start: usize,
    pub len: usize,
}

pub(super) struct CadSpace {
    pub name: String,
    pub is_model: bool,
    pub segments: Vec<([f32; 2], [f32; 2], Color32, f32)>,
    pub chunks: Vec<SegChunk>,
    pub wipeouts: Vec<Vec<[f32; 2]>>,
    /// (pos, world_height, anchor_0_to_8, rotation_rad, prewrapped_text, color)
    pub texts: Vec<([f32; 2], f32, u8, f32, String, Color32)>,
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

struct DocIndex<'a> {
    layers: HashMap<String, &'a Layer>,
    linetypes: HashMap<String, f32>,
    blocks: HashMap<String, Vec<&'a EntityType>>,
    base_points: HashMap<String, [f64; 2]>,
    ltscale: f64,
}

impl<'a> DocIndex<'a> {
    fn build(doc: &'a CadDocument) -> Self {
        let mut layers = HashMap::with_capacity(doc.layers.len());
        for l in doc.layers.iter() {
            layers.insert(l.name.to_ascii_lowercase(), l);
        }
        let mut linetypes = HashMap::with_capacity(doc.line_types.len());
        for lt in doc.line_types.iter() {
            let key = lt.name.trim().to_ascii_lowercase();
            let dash = lt
                .elements
                .iter()
                .find_map(|e| (e.length > 1e-4).then_some(e.length as f32))
                .or_else(|| {
                    (lt.pattern_length > 1e-4).then_some((lt.pattern_length * 0.5) as f32)
                })
                .unwrap_or_else(|| fallback_dash_for_name(&key));
            linetypes.insert(key, dash);
        }
        let mut blocks: HashMap<String, Vec<&'a EntityType>> =
            HashMap::with_capacity(doc.block_records.len());
        let mut base_points: HashMap<String, [f64; 2]> = HashMap::new();
        for br in doc.block_records.iter() {
            let key = br.name.to_ascii_lowercase();
            let mut list = Vec::new();
            for e in doc.entities_in_block(&br.name) {
                if let EntityType::Block(b) = e {
                    if b.base_point.x.abs() > 1e-6 || b.base_point.y.abs() > 1e-6 {
                        base_points.insert(key.clone(), [b.base_point.x, b.base_point.y]);
                    }
                } else {
                    list.push(e);
                }
            }
            blocks.insert(key, list);
        }
        Self {
            layers,
            linetypes,
            blocks,
            base_points,
            ltscale: doc.header.linetype_scale.max(0.01),
        }
    }

    fn layer(&self, name: &str) -> Option<&'a Layer> {
        self.layers.get(&name.to_ascii_lowercase()).copied()
    }
}

fn fallback_dash_for_name(lt_lower: &str) -> f32 {
    if lt_lower.is_empty()
        || lt_lower == "continuous"
        || lt_lower == "bylayer"
        || lt_lower == "byblock"
    {
        0.0
    } else if lt_lower.contains("dot") {
        2.0
    } else if lt_lower.contains("center") || lt_lower.contains("phantom") {
        10.0
    } else {
        6.0
    }
}

struct LayerInterner {
    to_id: HashMap<String, u16>,
}

impl LayerInterner {
    fn new() -> Self {
        Self {
            to_id: HashMap::new(),
        }
    }
    fn id(&mut self, layer: &str) -> u16 {
        let key = layer.to_ascii_lowercase();
        if let Some(&id) = self.to_id.get(&key) {
            return id;
        }
        let next = self.to_id.len().min(u16::MAX as usize) as u16;
        self.to_id.insert(key, next);
        next
    }
}

struct SpaceBuilder {
    space: CadSpace,
    seg_layers: Vec<u16>,
    text_layers: Vec<u16>,
}

impl SpaceBuilder {
    fn new(name: String, is_model: bool) -> Self {
        Self {
            space: CadSpace {
                name,
                is_model,
                segments: Vec::new(),
                chunks: Vec::new(),
                wipeouts: Vec::new(),
                texts: Vec::new(),
                min: [f32::INFINITY, f32::INFINITY],
                max: [f32::NEG_INFINITY, f32::NEG_INFINITY],
            },
            seg_layers: Vec::new(),
            text_layers: Vec::new(),
        }
    }

    fn push_seg(&mut self, a: [f32; 2], b: [f32; 2], color: Color32, dash: f32, layer_id: u16) {
        if !a[0].is_finite() || !a[1].is_finite() || !b[0].is_finite() || !b[1].is_finite() {
            return;
        }
        if self.space.segments.len() >= MAX_SEGMENTS_PER_SPACE {
            return;
        }
        for p in [a, b] {
            self.space.min[0] = self.space.min[0].min(p[0]);
            self.space.min[1] = self.space.min[1].min(p[1]);
            self.space.max[0] = self.space.max[0].max(p[0]);
            self.space.max[1] = self.space.max[1].max(p[1]);
        }
        self.space.segments.push((a, b, color, dash));
        self.seg_layers.push(layer_id);
    }

    fn push_text(
        &mut self,
        pos: [f32; 2],
        h: f32,
        anchor: u8,
        rot: f32,
        text: String,
        color: Color32,
        layer_id: u16,
    ) {
        if !pos[0].is_finite() || !pos[1].is_finite() {
            return;
        }
        self.space.texts.push((pos, h, anchor, rot, text, color));
        self.text_layers.push(layer_id);
    }

    fn finalize(mut self) -> (CadSpace, Vec<u16>, Vec<u16>) {
        if !self.space.min[0].is_finite() {
            self.space.min = [0.0, 0.0];
            self.space.max = [100.0, 100.0];
        }
        self.space.chunks = build_chunks(&self.space.segments);
        (self.space, self.seg_layers, self.text_layers)
    }
}

fn build_chunks(segments: &[([f32; 2], [f32; 2], Color32, f32)]) -> Vec<SegChunk> {
    let mut chunks = Vec::with_capacity((segments.len() + CHUNK_SIZE - 1) / CHUNK_SIZE);
    let mut start = 0;
    while start < segments.len() {
        let end = (start + CHUNK_SIZE).min(segments.len());
        let mut min = [f32::INFINITY, f32::INFINITY];
        let mut max = [f32::NEG_INFINITY, f32::NEG_INFINITY];
        for &(a, b, _, _) in &segments[start..end] {
            min[0] = min[0].min(a[0]).min(b[0]);
            min[1] = min[1].min(a[1]).min(b[1]);
            max[0] = max[0].max(a[0]).max(b[0]);
            max[1] = max[1].max(a[1]).max(b[1]);
        }
        chunks.push(SegChunk {
            min,
            max,
            start,
            len: end - start,
        });
        start = end;
    }
    chunks
}

pub(super) fn load(path: &Path) -> Result<CadDrawing, String> {
    if !accepts(path) || !fs::symlink_metadata(path).map_err(|e| e.to_string())?.is_file() {
        return Err("Select a regular DWG or DXF file".into());
    }
    let doc = load_cad_doc(path)?;
    let main_idx = DocIndex::build(&doc);

    let mut xref_docs: Vec<(String, CadDocument)> = Vec::new();
    if let Some(parent) = path.parent() {
        for br in doc.block_records.iter() {
            if xref_docs.len() >= 12 {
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
                            xref_docs.push((br.name.to_ascii_lowercase(), xdoc));
                        }
                    }
                }
            }
        }
    }
    let xref_indices: HashMap<String, DocIndex<'_>> = xref_docs
        .iter()
        .map(|(k, xdoc)| (k.clone(), DocIndex::build(xdoc)))
        .collect();

    let mut interner = LayerInterner::new();
    let mut spaces = Vec::new();
    let mut total_entities = 0_usize;

    let (model, model_seg_layers, model_text_layers) = extract_space(
        &main_idx,
        &xref_indices,
        "*model_space",
        "Model".to_owned(),
        true,
        &mut interner,
        &mut total_entities,
    );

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
                layouts.push((bname.to_ascii_lowercase(), label));
            }
        }
    }
    layouts.sort_by(|a, b| a.1.cmp(&b.1));

    for (block_key, label) in layouts {
        let mut builder = SpaceBuilder::new(label, false);
        if let Some(ents) = main_idx.blocks.get(&block_key) {
            let xf = Xform2::identity();
            for &entity in ents {
                total_entities += 1;
                collect_entity(
                    &main_idx,
                    &xref_indices,
                    entity,
                    xf,
                    "",
                    Color32::from_rgb(255, 255, 255),
                    0.0,
                    0,
                    false,
                    &mut interner,
                    &mut builder,
                );
                if builder.space.segments.len() >= MAX_SEGMENTS_PER_SPACE {
                    break;
                }
            }
            // Project Model_Space into active Paper Space viewports in a single O(M) pass.
            for &entity in ents {
                if let EntityType::Viewport(vp) = entity {
                    if vp.id > 1
                        && !vp.common.invisible
                        && vp.width > 0.0
                        && vp.height > 0.0
                        && vp.view_height > 1e-4
                        && !model.segments.is_empty()
                    {
                        let frozen_ids: HashSet<u16> = vp
                            .frozen_layers
                            .iter()
                            .filter_map(|h| {
                                doc.layers
                                    .iter()
                                    .find(|l| l.handle == *h)
                                    .and_then(|l| interner.to_id.get(&l.name.to_ascii_lowercase()))
                                    .copied()
                            })
                            .collect();
                        let scale = vp.height / vp.view_height;
                        let twist = vp.twist_angle;
                        let (ts, tc) = twist.sin_cos();
                        let project = |pt: [f32; 2]| -> [f32; 2] {
                            let dx = f64::from(pt[0]) - vp.view_target.x;
                            let dy = f64::from(pt[1]) - vp.view_target.y;
                            let rx = dx * tc - dy * ts - vp.view_center.x;
                            let ry = dx * ts + dy * tc - vp.view_center.y;
                            [
                                (vp.center.x + rx * scale) as f32,
                                (vp.center.y + ry * scale) as f32,
                            ]
                        };
                        let min_x = (vp.center.x - vp.width * 0.5) as f32;
                        let max_x = (vp.center.x + vp.width * 0.5) as f32;
                        let min_y = (vp.center.y - vp.height * 0.5) as f32;
                        let max_y = (vp.center.y + vp.height * 0.5) as f32;
                        let has_frozen = !frozen_ids.is_empty();
                        for (&(a, b, color, dash), &lid) in
                            model.segments.iter().zip(&model_seg_layers)
                        {
                            if has_frozen && frozen_ids.contains(&lid) {
                                continue;
                            }
                            if let Some((ca, cb)) = clip_segment_rect(
                                project(a),
                                project(b),
                                min_x,
                                min_y,
                                max_x,
                                max_y,
                            ) {
                                builder.push_seg(ca, cb, color, dash * scale as f32, lid);
                            }
                        }
                        for ((pos, h, anchor, rot, text, color), &lid) in
                            model.texts.iter().zip(&model_text_layers)
                        {
                            if has_frozen && frozen_ids.contains(&lid) {
                                continue;
                            }
                            let pp = project(*pos);
                            if pp[0] >= min_x
                                && pp[0] <= max_x
                                && pp[1] >= min_y
                                && pp[1] <= max_y
                            {
                                builder.push_text(
                                    pp,
                                    *h * scale as f32,
                                    *anchor,
                                    *rot + twist as f32,
                                    text.clone(),
                                    *color,
                                    lid,
                                );
                            }
                        }
                    }
                }
            }
        }
        let (space, _, _) = builder.finalize();
        spaces.push(space);
    }

    spaces.insert(0, model);
    Ok(CadDrawing {
        spaces,
        entity_count: total_entities,
    })
}

fn extract_space(
    idx: &DocIndex<'_>,
    xrefs: &HashMap<String, DocIndex<'_>>,
    block_key: &str,
    label: String,
    is_model: bool,
    interner: &mut LayerInterner,
    total_entities: &mut usize,
) -> (CadSpace, Vec<u16>, Vec<u16>) {
    let mut builder = SpaceBuilder::new(label, is_model);
    let xf = Xform2::identity();
    if let Some(ents) = idx.blocks.get(block_key) {
        for &entity in ents {
            *total_entities += 1;
            collect_entity(
                idx,
                xrefs,
                entity,
                xf,
                "",
                Color32::from_rgb(255, 255, 255),
                0.0,
                0,
                false,
                interner,
                &mut builder,
            );
            if builder.space.segments.len() >= MAX_SEGMENTS_PER_SPACE {
                break;
            }
        }
    }
    builder.finalize()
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

fn resolve_entity_color(
    idx: &DocIndex<'_>,
    common: &acadrust::entities::EntityCommon,
    parent_layer: &str,
    parent_color: Color32,
) -> Color32 {
    if let Some((r, g, b)) = common.color.rgb() {
        return Color32::from_rgb(r, g, b);
    }
    let ci = common.color.index().unwrap_or(256);
    if ci == 0 {
        return parent_color;
    }
    if ci == 256 {
        let layer_name = effective_layer(&common.layer, parent_layer);
        if let Some(layer) = idx.layer(layer_name) {
            if let Some((r, g, b)) = layer.color.rgb() {
                return Color32::from_rgb(r, g, b);
            }
            return aci_index_to_color(layer.color.index().unwrap_or(7));
        }
        return Color32::from_rgb(255, 255, 255);
    }
    aci_index_to_color(ci)
}

fn resolve_dash_world(
    idx: &DocIndex<'_>,
    common: &acadrust::entities::EntityCommon,
    parent_layer: &str,
    parent_dash: f32,
) -> f32 {
    let raw_lt = common.linetype.trim().to_ascii_lowercase();
    if raw_lt == "byblock" {
        return parent_dash;
    }
    let resolved_lt = if raw_lt.is_empty() || raw_lt == "bylayer" {
        let layer_name = effective_layer(&common.layer, parent_layer);
        idx.layer(layer_name)
            .map(|l| l.line_type.trim().to_ascii_lowercase())
            .unwrap_or_default()
    } else {
        raw_lt
    };
    if resolved_lt.is_empty()
        || resolved_lt == "continuous"
        || resolved_lt == "bylayer"
        || resolved_lt == "byblock"
    {
        return 0.0;
    }
    let base = idx
        .linetypes
        .get(&resolved_lt)
        .copied()
        .unwrap_or_else(|| fallback_dash_for_name(&resolved_lt));
    if base <= 0.0 {
        return 0.0;
    }
    let scale = (common.linetype_scale * idx.ltscale).max(0.01) as f32;
    base * scale
}

// Standard AutoCAD Color Index (ACI) 0..=255 RGB palette.
fn aci_index_to_color(index: u16) -> Color32 {
    let i = index.min(255) as usize;
    let [r, g, b] = match i {
        0 => [255, 255, 255],
        1 => [255, 0, 0],
        2 => [255, 255, 0],
        3 => [0, 255, 0],
        4 => [0, 255, 255],
        5 => [0, 0, 255],
        6 => [255, 0, 255],
        7 => [255, 255, 255],
        8 => [128, 128, 128],
        9 => [192, 192, 192],
        250 => [51, 51, 51],
        251 => [91, 91, 91],
        252 => [132, 132, 132],
        253 => [173, 173, 173],
        254 => [214, 214, 214],
        255 => [255, 255, 255],
        10..=249 => {
            // AutoCAD ACI 10..249: 24 hue families x 10 shades (5 brightness x 2 saturation).
            let hue_idx = (i - 10) / 10; // 0..23
            let shade = (i - 10) % 10; // 0..9
            let h = (hue_idx as f32) * 15.0; // degrees 0..345
            let val = match shade / 2 {
                0 => 1.00,
                1 => 0.80,
                2 => 0.60,
                3 => 0.45,
                _ => 0.30,
            };
            let sat = if shade % 2 == 0 { 1.0 } else { 0.5 };
            hsv_to_rgb(h, sat, val)
        }
        _ => [255, 255, 255],
    };
    Color32::from_rgb(r, g, b)
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match (h as i32) / 60 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [
        ((r + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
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

fn prewrap_mtext(text: &str, rect_width: f64, height: f64) -> String {
    if rect_width <= 1e-4 || height <= 1e-4 {
        return text.to_owned();
    }
    // Average proportional glyph width ~0.62 * height; pre-wrap once so zoom never re-wraps.
    let max_chars = ((rect_width / (height * 0.62)).floor() as usize).max(4);
    let mut out = String::with_capacity(text.len() + 16);
    for (li, line) in text.split('\n').enumerate() {
        if li > 0 {
            out.push('\n');
        }
        let mut cur_len = 0_usize;
        for word in line.split_whitespace() {
            let wlen = word.chars().count();
            if cur_len > 0 && cur_len + 1 + wlen > max_chars {
                out.push('\n');
                cur_len = 0;
            } else if cur_len > 0 {
                out.push(' ');
                cur_len += 1;
            }
            out.push_str(word);
            cur_len += wlen;
        }
    }
    out
}

/// Exact 2x3 affine matrix: x' = a*x + b*y + tx, y' = c*x + d*y + ty
#[derive(Clone, Copy)]
struct Xform2 {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    tx: f64,
    ty: f64,
}

impl Xform2 {
    fn identity() -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            tx: 0.0,
            ty: 0.0,
        }
    }
    fn translate(tx: f64, ty: f64) -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            tx,
            ty,
        }
    }
    fn trs(tx: f64, ty: f64, sx: f64, sy: f64, rot: f64) -> Self {
        let (s, cs) = rot.sin_cos();
        Self {
            a: cs * sx,
            b: -s * sy,
            c: s * sx,
            d: cs * sy,
            tx,
            ty,
        }
    }
    fn apply(self, x: f64, y: f64) -> [f32; 2] {
        [
            (self.a * x + self.b * y + self.tx) as f32,
            (self.c * x + self.d * y + self.ty) as f32,
        ]
    }
    fn compose(self, rhs: Self) -> Self {
        Self {
            a: self.a * rhs.a + self.b * rhs.c,
            b: self.a * rhs.b + self.b * rhs.d,
            c: self.c * rhs.a + self.d * rhs.c,
            d: self.c * rhs.b + self.d * rhs.d,
            tx: self.a * rhs.tx + self.b * rhs.ty + self.tx,
            ty: self.c * rhs.tx + self.d * rhs.ty + self.ty,
        }
    }
    fn scale_x(self) -> f64 {
        self.a.hypot(self.c)
    }
    fn scale_y(self) -> f64 {
        self.b.hypot(self.d)
    }
    fn transform_angle(self, local_rot: f64) -> f32 {
        let (s, cs) = local_rot.sin_cos();
        let dx = self.a * cs + self.b * s;
        let dy = self.c * cs + self.d * s;
        dy.atan2(dx) as f32
    }
}

/// AutoCAD Arbitrary Axis Algorithm: maps 2D OCS (x, y) into WCS (x, y) for entities with normal != (0, 0, 1).
fn ocs_xform(n: acadrust::Vector3) -> Xform2 {
    if n.z > 0.999 && n.x.abs() < 1e-4 && n.y.abs() < 1e-4 {
        return Xform2::identity();
    }
    let len = (n.x * n.x + n.y * n.y + n.z * n.z).sqrt();
    if len < 1e-9 {
        return Xform2::identity();
    }
    let az = [n.x / len, n.y / len, n.z / len];
    let ax_raw = if az[0].abs() < (1.0 / 64.0) && az[1].abs() < (1.0 / 64.0) {
        // cross((0, 1, 0), az)
        [az[2], 0.0, -az[0]]
    } else {
        // cross((0, 0, 1), az)
        [-az[1], az[0], 0.0]
    };
    let ax_len = (ax_raw[0] * ax_raw[0] + ax_raw[1] * ax_raw[1] + ax_raw[2] * ax_raw[2]).sqrt();
    if ax_len < 1e-9 {
        return Xform2::identity();
    }
    let ax = [ax_raw[0] / ax_len, ax_raw[1] / ax_len, ax_raw[2] / ax_len];
    // ay = cross(az, ax)
    let ay = [
        az[1] * ax[2] - az[2] * ax[1],
        az[2] * ax[0] - az[0] * ax[2],
        az[0] * ax[1] - az[1] * ax[0],
    ];
    Xform2 {
        a: ax[0],
        b: ay[0],
        c: ax[1],
        d: ay[1],
        tx: 0.0,
        ty: 0.0,
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_entity(
    idx: &DocIndex<'_>,
    xrefs: &HashMap<String, DocIndex<'_>>,
    entity: &EntityType,
    xf: Xform2,
    parent_layer: &str,
    parent_color: Color32,
    parent_dash: f32,
    depth: usize,
    in_xref: bool,
    interner: &mut LayerInterner,
    out: &mut SpaceBuilder,
) {
    if out.space.segments.len() >= MAX_SEGMENTS_PER_SPACE {
        return;
    }
    let common = entity.common();
    if common.invisible {
        return;
    }
    let eff_layer = effective_layer(&common.layer, parent_layer);
    if let EntityType::Insert(_) = entity {
        // AutoCAD rule: FROZEN layer hides entire INSERT; OFF layer only hides children on layer "0".
        if idx.layer(eff_layer).is_some_and(|l| l.flags.frozen) {
            return;
        }
    } else if idx
        .layer(eff_layer)
        .is_some_and(|l| l.flags.off || l.flags.frozen)
    {
        return;
    }
    let lid = interner.id(eff_layer);

    match entity {
        EntityType::Line(l) => {
            let color = resolve_entity_color(idx, &l.common, parent_layer, parent_color);
            let dash = resolve_dash_world(idx, &l.common, parent_layer, parent_dash);
            out.push_seg(
                xf.apply(l.start.x, l.start.y),
                xf.apply(l.end.x, l.end.y),
                color,
                dash,
                lid,
            );
        }
        EntityType::Circle(c) => {
            let color = resolve_entity_color(idx, &c.common, parent_layer, parent_color);
            let dash = resolve_dash_world(idx, &c.common, parent_layer, parent_dash);
            let ex = xf.compose(ocs_xform(c.normal));
            let steps = 20;
            let mut prev = ex.apply(c.center.x + c.radius, c.center.y);
            for i in 1..=steps {
                let a = (i as f64 / steps as f64) * TAU;
                let cur = ex.apply(c.center.x + c.radius * a.cos(), c.center.y + c.radius * a.sin());
                out.push_seg(prev, cur, color, dash, lid);
                prev = cur;
            }
        }
        EntityType::Arc(arc) => {
            let color = resolve_entity_color(idx, &arc.common, parent_layer, parent_color);
            let dash = resolve_dash_world(idx, &arc.common, parent_layer, parent_dash);
            let ex = xf.compose(ocs_xform(arc.normal));
            let mut sweep = arc.end_angle - arc.start_angle;
            if sweep <= 0.0 {
                sweep += TAU;
            }
            let steps = ((sweep / TAU) * 24.0).ceil().clamp(6.0, 24.0) as usize;
            let mut prev = ex.apply(
                arc.center.x + arc.radius * arc.start_angle.cos(),
                arc.center.y + arc.radius * arc.start_angle.sin(),
            );
            for i in 1..=steps {
                let a = arc.start_angle + sweep * (i as f64 / steps as f64);
                let cur = ex.apply(
                    arc.center.x + arc.radius * a.cos(),
                    arc.center.y + arc.radius * a.sin(),
                );
                out.push_seg(prev, cur, color, dash, lid);
                prev = cur;
            }
        }
        EntityType::LwPolyline(pl) => {
            let color = resolve_entity_color(idx, &pl.common, parent_layer, parent_color);
            let dash = resolve_dash_world(idx, &pl.common, parent_layer, parent_dash);
            if pl.vertices.len() < 2 {
                return;
            }
            let ex = xf.compose(ocs_xform(pl.normal));
            for w in pl.vertices.windows(2) {
                emit_bulge_seg(
                    out,
                    ex,
                    [w[0].location.x, w[0].location.y],
                    [w[1].location.x, w[1].location.y],
                    w[0].bulge,
                    color,
                    dash,
                    lid,
                );
            }
            if pl.is_closed {
                let first = &pl.vertices[0];
                let last = &pl.vertices[pl.vertices.len() - 1];
                emit_bulge_seg(
                    out,
                    ex,
                    [last.location.x, last.location.y],
                    [first.location.x, first.location.y],
                    last.bulge,
                    color,
                    dash,
                    lid,
                );
            }
        }
        EntityType::Polyline2D(pl) => {
            let color = resolve_entity_color(idx, &pl.common, parent_layer, parent_color);
            let dash = resolve_dash_world(idx, &pl.common, parent_layer, parent_dash);
            if pl.vertices.len() < 2 {
                return;
            }
            for w in pl.vertices.windows(2) {
                emit_bulge_seg(
                    out,
                    xf,
                    [w[0].location.x, w[0].location.y],
                    [w[1].location.x, w[1].location.y],
                    w[0].bulge,
                    color,
                    dash,
                    lid,
                );
            }
            if pl.is_closed() {
                let first = &pl.vertices[0];
                let last = &pl.vertices[pl.vertices.len() - 1];
                emit_bulge_seg(
                    out,
                    xf,
                    [last.location.x, last.location.y],
                    [first.location.x, first.location.y],
                    last.bulge,
                    color,
                    dash,
                    lid,
                );
            }
        }
        EntityType::Polyline3D(pl) => {
            let color = resolve_entity_color(idx, &pl.common, parent_layer, parent_color);
            let dash = resolve_dash_world(idx, &pl.common, parent_layer, parent_dash);
            if pl.vertices.len() < 2 {
                return;
            }
            for w in pl.vertices.windows(2) {
                out.push_seg(
                    xf.apply(w[0].position.x, w[0].position.y),
                    xf.apply(w[1].position.x, w[1].position.y),
                    color,
                    dash,
                    lid,
                );
            }
            if pl.is_closed() {
                let first = &pl.vertices[0];
                let last = &pl.vertices[pl.vertices.len() - 1];
                out.push_seg(
                    xf.apply(last.position.x, last.position.y),
                    xf.apply(first.position.x, first.position.y),
                    color,
                    dash,
                    lid,
                );
            }
        }
        EntityType::Spline(sp) => {
            let color = resolve_entity_color(idx, &sp.common, parent_layer, parent_color);
            let dash = resolve_dash_world(idx, &sp.common, parent_layer, parent_dash);
            let pts = if sp.fit_points.len() >= 2 {
                &sp.fit_points
            } else {
                &sp.control_points
            };
            for w in pts.windows(2) {
                out.push_seg(
                    xf.apply(w[0].x, w[0].y),
                    xf.apply(w[1].x, w[1].y),
                    color,
                    dash,
                    lid,
                );
            }
        }
        EntityType::Ellipse(el) => {
            let color = resolve_entity_color(idx, &el.common, parent_layer, parent_color);
            let dash = resolve_dash_world(idx, &el.common, parent_layer, parent_dash);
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
                    out.push_seg(prev, cur, color, dash, lid);
                    prev = cur;
                }
            }
        }
        EntityType::Solid(s) => {
            let color = resolve_entity_color(idx, &s.common, parent_layer, parent_color);
            let p0 = xf.apply(s.first_corner.x, s.first_corner.y);
            let p1 = xf.apply(s.second_corner.x, s.second_corner.y);
            let p2 = xf.apply(s.fourth_corner.x, s.fourth_corner.y);
            let p3 = xf.apply(s.third_corner.x, s.third_corner.y);
            out.push_seg(p0, p1, color, 0.0, lid);
            out.push_seg(p1, p2, color, 0.0, lid);
            out.push_seg(p2, p3, color, 0.0, lid);
            out.push_seg(p3, p0, color, 0.0, lid);
        }
        EntityType::Leader(leader) => {
            if leader.vertices.len() >= 2 {
                let color = resolve_entity_color(idx, &leader.common, parent_layer, parent_color);
                let dash = resolve_dash_world(idx, &leader.common, parent_layer, parent_dash);
                for w in leader.vertices.windows(2) {
                    out.push_seg(
                        xf.apply(w[0].x, w[0].y),
                        xf.apply(w[1].x, w[1].y),
                        color,
                        dash,
                        lid,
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
                        let ah = (leader.text_height.max(1.5) * 0.8 * xf.scale_x()) as f32;
                        out.push_seg(
                            tip,
                            [
                                tip[0] + ux * ah + px * ah * 0.45,
                                tip[1] + uy * ah + py * ah * 0.45,
                            ],
                            color,
                            0.0,
                            lid,
                        );
                        out.push_seg(
                            tip,
                            [
                                tip[0] + ux * ah - px * ah * 0.45,
                                tip[1] + uy * ah - py * ah * 0.45,
                            ],
                            color,
                            0.0,
                            lid,
                        );
                    }
                }
            }
        }
        EntityType::Text(t) => {
            let cleaned = clean_mtext(&t.value);
            if !cleaned.is_empty() {
                let color = resolve_entity_color(idx, &t.common, parent_layer, parent_color);
                let ex = xf.compose(ocs_xform(t.normal));
                use acadrust::entities::{TextHorizontalAlignment as H, TextVerticalAlignment as V};
                let pt = if t.horizontal_alignment != H::Left
                    || t.vertical_alignment != V::Baseline
                {
                    t.alignment_point
                        .filter(|ap| ap.x.abs() > 1e-6 || ap.y.abs() > 1e-6)
                        .unwrap_or(t.insertion_point)
                } else {
                    t.insertion_point
                };
                let h_idx: u8 = match t.horizontal_alignment {
                    H::Center | H::Middle => 1,
                    H::Right => 2,
                    _ => 0,
                };
                let v_idx: u8 = match t.vertical_alignment {
                    V::Top => 0,
                    V::Middle => 1,
                    _ => 2,
                };
                let anchor = v_idx * 3 + h_idx;
                let pos = ex.apply(pt.x, pt.y);
                let rot = ex.transform_angle(t.rotation);
                out.push_text(
                    pos,
                    (t.height * ex.scale_y()).max(1e-4) as f32,
                    anchor,
                    rot,
                    cleaned,
                    color,
                    lid,
                );
            }
        }
        EntityType::MText(t) => {
            let cleaned = clean_mtext(&t.value);
            if !cleaned.is_empty() {
                let color = resolve_entity_color(idx, &t.common, parent_layer, parent_color);
                let wrapped = prewrap_mtext(&cleaned, t.rectangle_width, t.height);
                use acadrust::entities::AttachmentPoint as AP;
                let (h_idx, v_idx): (u8, u8) = match t.attachment_point {
                    AP::TopLeft => (0, 0),
                    AP::TopCenter => (1, 0),
                    AP::TopRight => (2, 0),
                    AP::MiddleLeft => (0, 1),
                    AP::MiddleCenter => (1, 1),
                    AP::MiddleRight => (2, 1),
                    AP::BottomLeft => (0, 2),
                    AP::BottomCenter => (1, 2),
                    AP::BottomRight => (2, 2),
                };
                let lines: Vec<&str> = wrapped.split('\n').collect();
                let line_step = t.height.max(1e-4) * 1.6667;
                let total_span = (lines.len().saturating_sub(1) as f64) * line_step;
                let start_down = match v_idx {
                    0 => 0.0,
                    1 => -total_span * 0.5,
                    _ => -total_span,
                };
                let (sr, cr) = t.rotation.sin_cos();
                let world_h = (t.height * xf.scale_y()).max(1e-4) as f32;
                let rot = xf.transform_angle(t.rotation);
                let row_anchor = v_idx * 3 + h_idx;
                for (li, line) in lines.iter().enumerate() {
                    if line.is_empty() {
                        continue;
                    }
                    let d = start_down + (li as f64) * line_step;
                    let lx = t.insertion_point.x + d * sr;
                    let ly = t.insertion_point.y - d * cr;
                    out.push_text(
                        xf.apply(lx, ly),
                        world_h,
                        row_anchor,
                        rot,
                        (*line).to_owned(),
                        color,
                        lid,
                    );
                }
            }
        }
        EntityType::AttributeEntity(attr) => {
            if attr.flags.invisible {
                return;
            }
            let cleaned = clean_mtext(&attr.value);
            if !cleaned.is_empty() {
                let color = resolve_entity_color(idx, &attr.common, parent_layer, parent_color);
                let pos = xf.apply(attr.insertion_point.x, attr.insertion_point.y);
                let rot = xf.transform_angle(attr.rotation);
                out.push_text(
                    pos,
                    (attr.height * xf.scale_y()).max(1e-4) as f32,
                    6,
                    rot,
                    cleaned,
                    color,
                    lid,
                );
            }
        }
        EntityType::AttributeDefinition(attdef) => {
            if attdef.flags.invisible || (depth > 0 && !attdef.flags.constant) {
                return;
            }
            let cleaned = clean_mtext(&attdef.default_value);
            if !cleaned.is_empty() {
                let color = resolve_entity_color(idx, &attdef.common, parent_layer, parent_color);
                let pos = xf.apply(attdef.insertion_point.x, attdef.insertion_point.y);
                let rot = xf.transform_angle(attdef.rotation);
                out.push_text(
                    pos,
                    (attdef.height * xf.scale_y()).max(1e-4) as f32,
                    6,
                    rot,
                    cleaned,
                    color,
                    lid,
                );
            }
        }
        EntityType::Hatch(h) => {
            if h.is_solid || h.pattern.name.eq_ignore_ascii_case("SOLID") {
                return;
            }
            let color = resolve_entity_color(idx, &h.common, parent_layer, parent_color);
            let dash = resolve_dash_world(idx, &h.common, parent_layer, parent_dash);
            for path in &h.paths {
                let mut poly_pts: Vec<[f64; 2]> = Vec::new();
                for edge in &path.edges {
                    match edge {
                        acadrust::entities::BoundaryEdge::Line(l) => {
                            if poly_pts.is_empty() {
                                poly_pts.push([l.start.x, l.start.y]);
                            }
                            poly_pts.push([l.end.x, l.end.y]);
                            out.push_seg(
                                xf.apply(l.start.x, l.start.y),
                                xf.apply(l.end.x, l.end.y),
                                color,
                                dash,
                                lid,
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
                                out.push_seg(prev, cur, color, dash, lid);
                                prev = cur;
                            }
                        }
                        acadrust::entities::BoundaryEdge::Polyline(poly) => {
                            if poly.vertices.len() >= 2 {
                                for v in &poly.vertices {
                                    poly_pts.push([v.x, v.y]);
                                }
                                for w in poly.vertices.windows(2) {
                                    out.push_seg(
                                        xf.apply(w[0].x, w[0].y),
                                        xf.apply(w[1].x, w[1].y),
                                        color,
                                        dash,
                                        lid,
                                    );
                                }
                                if poly.is_closed {
                                    let f = poly.vertices[0];
                                    let l = poly.vertices[poly.vertices.len() - 1];
                                    out.push_seg(
                                        xf.apply(l.x, l.y),
                                        xf.apply(f.x, f.y),
                                        color,
                                        dash,
                                        lid,
                                    );
                                }
                            }
                        }
                        _ => (),
                    }
                }
                if poly_pts.len() >= 3 {
                    emit_hatch_fill(&poly_pts, h, xf, color, lid, out);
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
                    out.space.wipeouts.push(pts);
                } else if pts.len() == 2 {
                    let a = pts[0];
                    let b = pts[1];
                    out.space
                        .wipeouts
                        .push(vec![a, [b[0], a[1]], b, [a[0], b[1]]]);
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
                out.push_seg(p0, p1, color, 0.0, lid);
                out.push_seg(p1, p2, color, 0.0, lid);
                out.push_seg(p2, p3, color, 0.0, lid);
                out.push_seg(p3, p0, color, 0.0, lid);
            }
        }
        EntityType::Insert(ins) if depth < 8 => {
            let ins_layer = eff_layer;
            let ins_color = resolve_entity_color(idx, &ins.common, parent_layer, parent_color);
            let ins_dash = resolve_dash_world(idx, &ins.common, parent_layer, parent_dash);
            for attr in &ins.attributes {
                if attr.common.invisible || attr.flags.invisible {
                    continue;
                }
                let attr_layer = effective_layer(&attr.common.layer, ins_layer);
                if idx
                    .layer(attr_layer)
                    .is_some_and(|l| l.flags.off || l.flags.frozen)
                {
                    continue;
                }
                let cleaned = clean_mtext(&attr.value);
                if !cleaned.is_empty() {
                    let color = resolve_entity_color(idx, &attr.common, ins_layer, ins_color);
                    let pos = xf.apply(attr.insertion_point.x, attr.insertion_point.y);
                    let rot = xf.transform_angle(attr.rotation);
                    let alid = interner.id(attr_layer);
                    out.push_text(
                        pos,
                        (attr.height * xf.scale_y()).max(1e-4) as f32,
                        6,
                        rot,
                        cleaned,
                        color,
                        alid,
                    );
                }
            }
            let bkey = ins.block_name.to_ascii_lowercase();
            let base = idx.base_points.get(&bkey).copied().unwrap_or([0.0, 0.0]);
            let ocs = ocs_xform(ins.normal);
            let child = Xform2::trs(
                ins.insert_point.x,
                ins.insert_point.y,
                ins.x_scale(),
                ins.y_scale(),
                ins.rotation,
            );
            let base_shift = Xform2::translate(-base[0], -base[1]);
            let next_xf = xf.compose(ocs).compose(child).compose(base_shift);
            if let Some(subs) = idx.blocks.get(&bkey).filter(|v| !v.is_empty()) {
                for &sub in subs {
                    collect_entity(
                        idx,
                        xrefs,
                        sub,
                        next_xf,
                        ins_layer,
                        ins_color,
                        ins_dash,
                        depth + 1,
                        in_xref,
                        interner,
                        out,
                    );
                    if out.space.segments.len() >= MAX_SEGMENTS_PER_SPACE {
                        break;
                    }
                }
            } else if !in_xref {
                if let Some(xidx) = xrefs.get(&bkey) {
                    if let Some(subs) = xidx.blocks.get("*model_space") {
                        for &sub in subs {
                            collect_entity(
                                xidx,
                                xrefs,
                                sub,
                                next_xf,
                                ins_layer,
                                ins_color,
                                ins_dash,
                                depth + 1,
                                true,
                                interner,
                                out,
                            );
                            if out.space.segments.len() >= MAX_SEGMENTS_PER_SPACE {
                                break;
                            }
                        }
                    }
                }
            }
        }
        _ => (),
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_bulge_seg(
    out: &mut SpaceBuilder,
    xf: Xform2,
    p0: [f64; 2],
    p1: [f64; 2],
    bulge: f64,
    color: Color32,
    dash: f32,
    lid: u16,
) {
    if bulge.abs() < 1e-4 {
        out.push_seg(
            xf.apply(p0[0], p0[1]),
            xf.apply(p1[0], p1[1]),
            color,
            dash,
            lid,
        );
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
        out.push_seg(
            xf.apply(p0[0], p0[1]),
            xf.apply(p1[0], p1[1]),
            color,
            dash,
            lid,
        );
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
    let steps = ((theta.abs() / TAU) * 16.0).ceil().clamp(4.0, 16.0) as usize;
    let mut prev = xf.apply(p0[0], p0[1]);
    for i in 1..=steps {
        let a = a0 + theta * (i as f64 / steps as f64);
        let cur = xf.apply(cx + radius * a.cos(), cy + radius * a.sin());
        out.push_seg(prev, cur, color, dash, lid);
        prev = cur;
    }
}

fn emit_hatch_fill(
    poly: &[[f64; 2]],
    h: &acadrust::entities::Hatch,
    xf: Xform2,
    color: Color32,
    lid: u16,
    out: &mut SpaceBuilder,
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
        let step = (span / 14.0).max(h.pattern_scale * 2.0);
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
        let step = raw_step.clamp(span / 24.0, span / 4.0);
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
                out.push_seg(
                    xf.apply(wx0, wy0),
                    xf.apply(wx1, wy1),
                    color,
                    0.0,
                    lid,
                );
            }
            y += step;
        }
    }
}
