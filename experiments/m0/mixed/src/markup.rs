use eframe::egui::{self, Color32, Pos2, Rect, Stroke, StrokeKind};
use std::collections::HashMap;

pub(super) type Page = (usize, u32);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    Select,
    Frame,
    Circle,
    Arrow,
    TextBox,
    Screenshot,
}

#[derive(Clone)]
enum MarkKind {
    Rectangle,
    Circle,
    Arrow,
    TextBox {
        text: String,
        has_arrow: bool,
        font_size: f32,
        box_size: egui::Vec2,
        text_color: Color32,
    },
    Image(egui::TextureHandle),
}

#[derive(Clone)]
struct MarkItem {
    start: Pos2,
    end: Pos2,
    kind: MarkKind,
    color: Color32,
    stroke_enabled: bool,
    fill_enabled: bool,
    fill_color: Color32,
    fill_opacity: u8,
    stroke_width: f32,
    opacity: u8,
}

impl MarkItem {
    fn effective_color(&self) -> Color32 {
        Color32::from_rgba_unmultiplied(
            self.color.r(),
            self.color.g(),
            self.color.b(),
            self.opacity,
        )
    }

    fn text_box_view_rect(&self, surface: Rect, turns: u8) -> Rect {
        let p1 = point_to_view(self.end, surface, turns);
        if let MarkKind::TextBox { box_size, .. } = &self.kind {
            let size = egui::vec2(
                (box_size.x * surface.width()).max(60.0),
                (box_size.y * surface.height()).max(26.0),
            );
            Rect::from_min_size(p1, size)
        } else {
            let p0 = point_to_view(self.start, surface, turns);
            Rect::from_two_pos(p0, p1)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragAction {
    Draw,
    Move,
    MoveStart,
    ResizeCorner(u8), // 0=TL, 1=TR, 2=BL, 3=BR
    ResizeTextBox(u8),
}

pub(super) struct Markup {
    marks: HashMap<Page, Vec<MarkItem>>,
    pub(super) tool: Option<Tool>,
    start: Option<(Page, Pos2)>,
    drag_action: Option<DragAction>,
    drag_last: Option<Pos2>,
    pub(super) selected: Option<(Page, usize)>,
    pub(super) default_color: Color32,
    pub(super) default_stroke: f32,
    pub(super) default_opacity: u8,
    pub(super) default_font_size: f32,
    clipboard_image: Option<egui::TextureHandle>,
    next_image_id: usize,
}

impl Default for Markup {
    fn default() -> Self {
        Self {
            marks: HashMap::new(),
            tool: None,
            start: None,
            drag_action: None,
            drag_last: None,
            selected: None,
            default_color: Color32::from_rgb(90, 175, 255),
            default_stroke: 2.0,
            default_opacity: 220,
            default_font_size: 14.0,
            clipboard_image: None,
            next_image_id: 1,
        }
    }
}

fn rotate(p: Pos2, turns: u8) -> Pos2 {
    match turns % 4 {
        0 => p,
        1 => egui::pos2(1.0 - p.y, p.x),
        2 => egui::pos2(1.0 - p.x, 1.0 - p.y),
        _ => egui::pos2(p.y, 1.0 - p.x),
    }
}

fn point_to_source(p: Pos2, surface: Rect, turns: u8) -> Pos2 {
    let v = p - surface.min;
    rotate(
        egui::pos2(
            (v.x / surface.width().max(1.0)).clamp(0., 1.),
            (v.y / surface.height().max(1.0)).clamp(0., 1.),
        ),
        (4 - turns % 4) % 4,
    )
}

fn point_to_view(p: Pos2, surface: Rect, turns: u8) -> Pos2 {
    let p = rotate(p, turns);
    surface.min + egui::vec2(p.x * surface.width(), p.y * surface.height())
}

fn draw_arrow_head(painter: &egui::Painter, from: Pos2, to: Pos2, stroke: Stroke) {
    let diff = to - from;
    let len = diff.length();
    if len < 2.0 {
        return;
    }
    let dir = diff / len;
    let perp = egui::vec2(-dir.y, dir.x);
    let head = (stroke.width * 4.5).clamp(7.0, 16.0);
    painter.line_segment([to, to - dir * head + perp * (head * 0.55)], stroke);
    painter.line_segment([to, to - dir * head - perp * (head * 0.55)], stroke);
}

impl Markup {
    pub(super) fn remove_tab(&mut self, tab: usize) {
        self.marks.retain(|&(id, _), _| id != tab);
        if self.start.is_some_and(|((id, _), _)| id == tab) {
            self.start = None;
        }
        if self.selected.is_some_and(|((id, _), _)| id == tab) {
            self.selected = None;
        }
    }

    pub(super) fn has_clipboard_image(&self) -> bool {
        self.clipboard_image.is_some()
    }

    pub(super) fn set_clipboard_image(&mut self, ctx: &egui::Context, image: egui::ColorImage) {
        let id = self.next_image_id;
        self.next_image_id += 1;
        let tex = ctx.load_texture(
            format!("markup-clipboard-{id}"),
            image,
            egui::TextureOptions::LINEAR,
        );
        self.clipboard_image = Some(tex);
    }

    pub(super) fn paste_clipboard_image(&mut self, page: Page) -> bool {
        let Some(tex) = self.clipboard_image.clone() else {
            return false;
        };
        let [w, h] = tex.size();
        let aspect = (w as f32 / h.max(1) as f32).clamp(0.25, 3.0);
        let box_w = 0.28_f32;
        let box_h = (box_w / aspect).clamp(0.08, 0.45);
        let item = MarkItem {
            start: egui::pos2(0.1, 0.1),
            end: egui::pos2(0.1 + box_w, 0.1 + box_h),
            kind: MarkKind::Image(tex),
            color: Color32::WHITE,
            stroke_enabled: true,
            fill_enabled: false,
            fill_color: Color32::from_rgb(255, 218, 0),
            fill_opacity: 128,
            stroke_width: 1.5,
            opacity: 255,
        };
        let list = self.marks.entry(page).or_default();
        list.push(item);
        self.selected = Some((page, list.len() - 1));
        self.tool = Some(Tool::Select);
        true
    }

    pub(super) fn delete_selected(&mut self) {
        if let Some((page, idx)) = self.selected.take() {
            if let Some(list) = self.marks.get_mut(&page) {
                if idx < list.len() {
                    list.remove(idx);
                }
            }
        }
    }

    pub(super) fn controls(&mut self, ui: &mut egui::Ui, page: Page) {
        for (tool, name, tip) in [
            (Tool::Select, "Select", "Select, move, resize, or edit markup"),
            (Tool::Frame, "Rect", "Draw rectangle markup"),
            (Tool::Circle, "Circle", "Draw circle/ellipse markup"),
            (Tool::Arrow, "Arrow", "Draw arrow markup"),
            (Tool::TextBox, "Text", "Draw text box with movable arrow"),
            (Tool::Screenshot, "Shot", "Capture a region to paste onto PDF/Image"),
        ] {
            if ui
                .selectable_label(self.tool == Some(tool), name)
                .on_hover_text(tip)
                .clicked()
            {
                self.tool = if self.tool == Some(tool) {
                    None
                } else {
                    Some(tool)
                };
                self.start = None;
                self.drag_action = None;
            }
        }
        if ui
            .add_enabled(self.clipboard_image.is_some(), egui::Button::new("Paste"))
            .on_hover_text("Paste captured screenshot as resizable markup (Ctrl+V)")
            .clicked()
        {
            self.paste_clipboard_image(page);
        }
        if ui
            .add_enabled(self.selected.is_some(), egui::Button::new("Del"))
            .on_hover_text("Delete selected markup (Del)")
            .clicked()
        {
            self.delete_selected();
        }
        if ui.button("Undo").on_hover_text("Undo last markup").clicked() {
            if self.start.take().is_none() {
                if let Some(marks) = self.marks.get_mut(&page) {
                    marks.pop();
                    self.selected = None;
                }
            }
        }
        if self.tool.is_some() && ui.button("Done").on_hover_text("Exit markup tool").clicked() {
            self.tool = None;
            self.start = None;
            self.drag_action = None;
        }
    }

    pub(super) fn selected_mark_properties_ui(&mut self, ui: &mut egui::Ui) {
        let Some((page, idx)) = self.selected else {
            return;
        };
        let mut delete_now = false;
        if let Some(list) = self.marks.get_mut(&page) {
            if let Some(item) = list.get_mut(idx) {
                ui.strong("SELECTED MARKUP");
                ui.separator();
                if !matches!(item.kind, MarkKind::Image(_)) {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut item.stroke_enabled, "Border");
                        ui.color_edit_button_srgba(&mut item.color);
                    });
                    if item.stroke_enabled {
                        ui.horizontal(|ui| {
                            ui.label("Thickness");
                            ui.add(egui::Slider::new(&mut item.stroke_width, 1.0..=10.0));
                        });
                    }
                }
                if matches!(
                    item.kind,
                    MarkKind::Rectangle | MarkKind::Circle | MarkKind::TextBox { .. }
                ) {
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut item.fill_enabled, "Fill");
                        ui.color_edit_button_srgba(&mut item.fill_color);
                    });
                    if item.fill_enabled {
                        let mut fop = (item.fill_opacity as f32 / 255.0 * 100.0).round();
                        ui.horizontal(|ui| {
                            ui.label("Fill Opacity");
                            if ui
                                .add(egui::Slider::new(&mut fop, 5.0..=100.0).suffix("%"))
                                .changed()
                            {
                                item.fill_opacity =
                                    ((fop / 100.0) * 255.0).round().clamp(10.0, 255.0) as u8;
                            }
                        });
                    }
                }
                let mut op = (item.opacity as f32 / 255.0 * 100.0).round();
                ui.horizontal(|ui| {
                    ui.label("Opacity");
                    if ui
                        .add(egui::Slider::new(&mut op, 10.0..=100.0).suffix("%"))
                        .changed()
                    {
                        item.opacity = ((op / 100.0) * 255.0).round().clamp(20.0, 255.0) as u8;
                    }
                });
                if let MarkKind::TextBox {
                    text,
                    has_arrow,
                    font_size,
                    text_color,
                    ..
                } = &mut item.kind
                {
                    ui.horizontal(|ui| {
                        ui.label("Text Color");
                        ui.color_edit_button_srgba(text_color);
                    });
                    ui.checkbox(has_arrow, "Leader arrow");
                    ui.horizontal(|ui| {
                        ui.label("Font size");
                        ui.add(egui::Slider::new(font_size, 10.0..=42.0));
                    });
                    ui.label("Text");
                    ui.add(
                        egui::TextEdit::multiline(text)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY),
                    );
                }
                ui.add_space(6.0);
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::Center), |ui| {
                    if ui
                        .button(
                            egui::RichText::new("Delete markup")
                                .color(Color32::from_rgb(225, 110, 110)),
                        )
                        .clicked()
                    {
                        delete_now = true;
                    }
                });
                ui.add_space(4.0);
                ui.separator();
            }
        }
        if delete_now {
            self.delete_selected();
        }
    }

    fn click(&mut self, page: Page, point: Pos2, tool: Tool) {
        if let Some((key, start)) = self.start.take().filter(|(key, _)| *key == page) {
            self.commit_draw(key, start, point, tool);
        } else {
            self.start = Some((page, point));
        }
    }

    fn commit_draw(&mut self, page: Page, start: Pos2, end: Pos2, tool: Tool) {
        let rect = Rect::from_two_pos(start, end);
        if rect.width() <= 0.002 && rect.height() <= 0.002 {
            return;
        }
        let (kind, color, stroke_enabled, fill_enabled, fill_color, fill_opacity, opacity) =
            match tool {
                Tool::Frame => (
                    MarkKind::Rectangle,
                    self.default_color,
                    true,
                    false,
                    Color32::from_rgb(255, 218, 0),
                    128,
                    self.default_opacity,
                ),
                Tool::Circle => (
                    MarkKind::Circle,
                    self.default_color,
                    true,
                    false,
                    Color32::from_rgb(255, 218, 0),
                    128,
                    self.default_opacity,
                ),
                Tool::Arrow => (
                    MarkKind::Arrow,
                    self.default_color,
                    true,
                    false,
                    Color32::from_rgb(255, 218, 0),
                    128,
                    self.default_opacity,
                ),
                Tool::TextBox => (
                    MarkKind::TextBox {
                        text: "Note".to_owned(),
                        has_arrow: true,
                        font_size: self.default_font_size,
                        box_size: egui::vec2(0.18, 0.06),
                        text_color: Color32::from_rgb(25, 28, 34),
                    },
                    Color32::from_rgb(220, 45, 45),
                    true,
                    true,
                    Color32::WHITE,
                    245,
                    255,
                ),
                Tool::Select | Tool::Screenshot => return,
            };
        let list = self.marks.entry(page).or_default();
        list.push(MarkItem {
            start,
            end,
            kind,
            color,
            stroke_enabled,
            fill_enabled,
            fill_color,
            fill_opacity,
            stroke_width: self.default_stroke,
            opacity,
        });
        self.selected = Some((page, list.len() - 1));
    }

    pub(super) fn overlay(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        surface: Rect,
        turns: u8,
        page: Page,
        active: bool,
    ) -> (bool, Option<Rect>) {
        let tool = self.tool.filter(|_| active);
        let mut captured_rect: Option<Rect> = None;

        if active && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.tool = None;
            self.start = None;
            self.drag_action = None;
            self.drag_last = None;
        }
        if active && ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::V)) {
            self.paste_clipboard_image(page);
        }
        if active
            && self.selected.is_some()
            && !ui.ctx().egui_wants_keyboard_input()
            && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace))
        {
            self.delete_selected();
        }

        if active {
            if let Some(active_tool) = tool {
                match active_tool {
                    Tool::Select => {
                        self.handle_select_interaction(ui, response, surface, turns, page);
                    }
                    _ => {
                        if response.drag_started_by(egui::PointerButton::Primary) {
                            if let Some(p) = response
                                .interact_pointer_pos()
                                .filter(|pt| surface.contains(*pt))
                            {
                                self.start = Some((page, point_to_source(p, surface, turns)));
                                self.drag_action = Some(DragAction::Draw);
                            }
                        } else if response.drag_stopped_by(egui::PointerButton::Primary) {
                            if self.drag_action.take() == Some(DragAction::Draw) {
                                if let (Some((key, start)), Some(p)) =
                                    (self.start.take(), response.interact_pointer_pos())
                                {
                                    if key == page {
                                        let end = point_to_source(p, surface, turns);
                                        if active_tool == Tool::Screenshot {
                                            let r = Rect::from_two_pos(start, end);
                                            if r.width() > 0.005 && r.height() > 0.005 {
                                                captured_rect = Some(r);
                                            }
                                            self.tool = None;
                                        } else {
                                            self.commit_draw(key, start, end, active_tool);
                                        }
                                    }
                                }
                            }
                        } else if response.clicked_by(egui::PointerButton::Primary)
                            && active_tool != Tool::Screenshot
                        {
                            if let Some(p) = response
                                .interact_pointer_pos()
                                .filter(|pt| surface.contains(*pt))
                            {
                                self.click(page, point_to_source(p, surface, turns), active_tool);
                            }
                        }
                    }
                }
            } else if response.clicked_by(egui::PointerButton::Primary) {
                self.pick_mark_at(response, surface, turns, page);
            }
        }

        let painter = ui.painter().with_clip_rect(surface);
        if let Some(marks) = self.marks.get(&page) {
            for (idx, item) in marks.iter().enumerate() {
                let p0 = point_to_view(item.start, surface, turns);
                let p1 = point_to_view(item.end, surface, turns);
                let r = Rect::from_two_pos(p0, p1);
                let color = item.effective_color();
                let stroke = Stroke::new(item.stroke_width, color);
                let fill_rgba = Color32::from_rgba_unmultiplied(
                    item.fill_color.r(),
                    item.fill_color.g(),
                    item.fill_color.b(),
                    item.fill_opacity,
                );
                match &item.kind {
                    MarkKind::Rectangle => {
                        if item.fill_enabled {
                            painter.rect_filled(r, 0.0, fill_rgba);
                        }
                        if item.stroke_enabled {
                            painter.rect_stroke(r, 0.0, stroke, StrokeKind::Inside);
                        }
                    }
                    MarkKind::Circle => {
                        if item.fill_enabled {
                            painter.add(egui::Shape::ellipse_filled(
                                r.center(),
                                r.size() * 0.5,
                                fill_rgba,
                            ));
                        }
                        if item.stroke_enabled {
                            painter.add(egui::Shape::ellipse_stroke(
                                r.center(),
                                r.size() * 0.5,
                                stroke,
                            ));
                        }
                    }
                    MarkKind::Arrow => {
                        if item.stroke_enabled {
                            painter.line_segment([p0, p1], stroke);
                            draw_arrow_head(&painter, p0, p1, stroke);
                        }
                    }
                    MarkKind::TextBox {
                        text,
                        has_arrow,
                        font_size,
                        text_color,
                        ..
                    } => {
                        let box_rect = item.text_box_view_rect(surface, turns);
                        if *has_arrow {
                            let candidates = [
                                box_rect.left_center(),
                                box_rect.right_center(),
                                box_rect.center_top(),
                                box_rect.center_bottom(),
                            ];
                            let anchor = candidates
                                .into_iter()
                                .min_by(|a, b| a.distance(p0).total_cmp(&b.distance(p0)))
                                .unwrap_or_else(|| box_rect.left_center());
                            painter.line_segment([anchor, p0], stroke);
                            draw_arrow_head(&painter, anchor, p0, stroke);
                        }
                        let fg_text = Color32::from_rgba_unmultiplied(
                            text_color.r(),
                            text_color.g(),
                            text_color.b(),
                            item.opacity,
                        );
                        if item.fill_enabled {
                            painter.rect_filled(box_rect, 3.0, fill_rgba);
                        }
                        if item.stroke_enabled {
                            painter.rect_stroke(box_rect, 3.0, stroke, StrokeKind::Inside);
                        }
                        painter.with_clip_rect(box_rect.shrink(4.0)).text(
                            box_rect.left_top() + egui::vec2(5.0, 4.0),
                            egui::Align2::LEFT_TOP,
                            text,
                            egui::FontId::proportional(*font_size),
                            fg_text,
                        );
                    }
                    MarkKind::Image(tex) => {
                        let mut mesh = egui::Mesh::with_texture(tex.id());
                        let tint = Color32::from_rgba_unmultiplied(255, 255, 255, item.opacity);
                        mesh.add_rect_with_uv(
                            r,
                            Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
                            tint,
                        );
                        painter.add(egui::Shape::mesh(mesh));
                        painter.rect_stroke(
                            r,
                            0.0,
                            Stroke::new(1.0, Color32::from_rgb(110, 175, 235)),
                            StrokeKind::Inside,
                        );
                    }
                }
                if self.selected == Some((page, idx)) {
                    let handle_color = Color32::from_rgb(100, 195, 255);
                    if let MarkKind::TextBox { has_arrow, .. } = &item.kind {
                        let box_rect = item.text_box_view_rect(surface, turns);
                        painter.rect_stroke(
                            box_rect.expand(3.0),
                            2.0,
                            Stroke::new(1.2, handle_color),
                            StrokeKind::Inside,
                        );
                        for corner in [
                            box_rect.left_top(),
                            box_rect.right_top(),
                            box_rect.left_bottom(),
                            box_rect.right_bottom(),
                        ] {
                            painter.rect_filled(
                                Rect::from_center_size(corner, egui::vec2(8.0, 8.0)),
                                1.0,
                                handle_color,
                            );
                        }
                        if *has_arrow {
                            painter.circle_filled(p0, 5.0, Color32::from_rgb(255, 190, 75));
                        }
                    } else {
                        painter.rect_stroke(
                            r.expand(3.0),
                            2.0,
                            Stroke::new(1.2, handle_color),
                            StrokeKind::Inside,
                        );
                        for corner in [
                            r.left_top(),
                            r.right_top(),
                            r.left_bottom(),
                            r.right_bottom(),
                        ] {
                            painter.rect_filled(
                                Rect::from_center_size(corner, egui::vec2(8.0, 8.0)),
                                1.0,
                                handle_color,
                            );
                        }
                    }
                }
            }
        }

        if let (Some((key, start)), Some(active_tool)) = (self.start, tool) {
            if key == page {
                if let Some(cur) = ui.input(|i| i.pointer.hover_pos()) {
                    let p0 = point_to_view(start, surface, turns);
                    let r = Rect::from_two_pos(p0, cur);
                    let preview_stroke = Stroke::new(1.5, self.default_color);
                    match active_tool {
                        Tool::Frame => {
                            painter.rect_stroke(r, 0.0, preview_stroke, StrokeKind::Inside);
                        }
                        Tool::Circle => {
                            painter.add(egui::Shape::ellipse_stroke(
                                r.center(),
                                r.size() * 0.5,
                                preview_stroke,
                            ));
                        }
                        Tool::Arrow | Tool::TextBox => {
                            painter.line_segment([p0, cur], preview_stroke);
                            draw_arrow_head(&painter, p0, cur, preview_stroke);
                        }
                        Tool::Screenshot => {
                            let r = r.intersect(surface);
                            let dim = Color32::from_black_alpha(95);
                            let s = surface;
                            painter.rect_filled(
                                Rect::from_min_max(s.min, egui::pos2(s.max.x, r.min.y)),
                                0.0,
                                dim,
                            );
                            painter.rect_filled(
                                Rect::from_min_max(egui::pos2(s.min.x, r.max.y), s.max),
                                0.0,
                                dim,
                            );
                            painter.rect_filled(
                                Rect::from_min_max(
                                    egui::pos2(s.min.x, r.min.y),
                                    egui::pos2(r.min.x, r.max.y),
                                ),
                                0.0,
                                dim,
                            );
                            painter.rect_filled(
                                Rect::from_min_max(
                                    egui::pos2(r.max.x, r.min.y),
                                    egui::pos2(s.max.x, r.max.y),
                                ),
                                0.0,
                                dim,
                            );
                            painter.rect_stroke(
                                r,
                                0.0,
                                Stroke::new(1.5, Color32::from_rgb(90, 175, 255)),
                                StrokeKind::Outside,
                            );
                            painter.text(
                                r.left_bottom() + egui::vec2(2.0, 4.0),
                                egui::Align2::LEFT_TOP,
                                format!("{:.0} × {:.0}", r.width(), r.height()),
                                egui::FontId::proportional(12.0),
                                Color32::WHITE,
                            );
                        }
                        Tool::Select => (),
                    }
                }
            }
        }

        if active
            && response.hovered()
            && !matches!(tool, None | Some(Tool::Select))
            && ui
                .input(|i| i.pointer.hover_pos())
                .is_some_and(|p| surface.contains(p))
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        }

        (tool.is_some(), captured_rect)
    }

    fn pick_mark_at(&mut self, response: &egui::Response, surface: Rect, turns: u8, page: Page) {
        let Some(p) = response.interact_pointer_pos().filter(|pt| surface.contains(*pt)) else {
            return;
        };
        let mut hit = None;
        if let Some(marks) = self.marks.get(&page) {
            for (idx, item) in marks.iter().enumerate().rev() {
                let hit_rect = if matches!(item.kind, MarkKind::TextBox { .. }) {
                    item.text_box_view_rect(surface, turns).expand(8.0)
                } else {
                    let p0 = point_to_view(item.start, surface, turns);
                    let p1 = point_to_view(item.end, surface, turns);
                    Rect::from_two_pos(p0, p1).expand(6.0)
                };
                if hit_rect.contains(p) {
                    hit = Some((page, idx));
                    break;
                }
            }
        }
        self.selected = hit;
    }

    fn handle_select_interaction(
        &mut self,
        _ui: &egui::Ui,
        response: &egui::Response,
        surface: Rect,
        turns: u8,
        page: Page,
    ) {
        if response.clicked_by(egui::PointerButton::Primary) {
            self.pick_mark_at(response, surface, turns, page);
            return;
        }
        if response.drag_started_by(egui::PointerButton::Primary) {
            if let Some(p) = response.interact_pointer_pos() {
                if let Some((sel_page, idx)) = self.selected.filter(|(sp, _)| *sp == page) {
                    if let Some(item) = self.marks.get(&sel_page).and_then(|l| l.get(idx)) {
                        if let MarkKind::TextBox { has_arrow, .. } = &item.kind {
                            let p0 = point_to_view(item.start, surface, turns);
                            let box_rect = item.text_box_view_rect(surface, turns);
                            if *has_arrow && p.distance(p0) <= 12.0 {
                                self.drag_action = Some(DragAction::MoveStart);
                                self.drag_last = Some(point_to_source(p, surface, turns));
                                return;
                            }
                            let corners = [
                                (0_u8, box_rect.left_top()),
                                (1_u8, box_rect.right_top()),
                                (2_u8, box_rect.left_bottom()),
                                (3_u8, box_rect.right_bottom()),
                            ];
                            for (cid, cp) in corners {
                                if p.distance(cp) <= 12.0 {
                                    self.drag_action = Some(DragAction::ResizeTextBox(cid));
                                    self.drag_last = Some(point_to_source(p, surface, turns));
                                    return;
                                }
                            }
                            if box_rect.expand(8.0).contains(p) {
                                self.drag_action = Some(DragAction::Move);
                                self.drag_last = Some(point_to_source(p, surface, turns));
                                return;
                            }
                        } else {
                            let p1 = point_to_view(item.end, surface, turns);
                            let p0 = point_to_view(item.start, surface, turns);
                            let r = Rect::from_two_pos(p0, p1);
                            let corners = [
                                (0_u8, r.left_top()),
                                (1_u8, r.right_top()),
                                (2_u8, r.left_bottom()),
                                (3_u8, r.right_bottom()),
                            ];
                            for (cid, cp) in corners {
                                if p.distance(cp) <= 12.0 {
                                    self.drag_action = Some(DragAction::ResizeCorner(cid));
                                    self.drag_last = Some(point_to_source(p, surface, turns));
                                    return;
                                }
                            }
                            if r.expand(8.0).contains(p) {
                                self.drag_action = Some(DragAction::Move);
                                self.drag_last = Some(point_to_source(p, surface, turns));
                                return;
                            }
                        }
                    }
                }
                self.pick_mark_at(response, surface, turns, page);
                if self.selected.is_some() {
                    self.drag_action = Some(DragAction::Move);
                    self.drag_last = Some(point_to_source(p, surface, turns));
                }
            }
        } else if response.dragged_by(egui::PointerButton::Primary) {
            if let (Some(action), Some(last), Some(cur), Some((sel_page, idx))) = (
                self.drag_action,
                self.drag_last,
                response.interact_pointer_pos(),
                self.selected,
            ) {
                if sel_page == page {
                    let cur_src = point_to_source(cur, surface, turns);
                    let delta = cur_src - last;
                    if let Some(item) = self.marks.get_mut(&sel_page).and_then(|l| l.get_mut(idx)) {
                        match action {
                            DragAction::Move => {
                                if matches!(item.kind, MarkKind::TextBox { .. }) {
                                    item.end += delta;
                                } else {
                                    item.start += delta;
                                    item.end += delta;
                                }
                            }
                            DragAction::MoveStart => {
                                item.start = cur_src;
                            }
                            DragAction::ResizeCorner(cid) => {
                                let p0 = point_to_view(item.start, surface, turns);
                                let p1 = point_to_view(item.end, surface, turns);
                                let mut r = Rect::from_two_pos(p0, p1);
                                match cid {
                                    0 => {
                                        r.min.x = cur.x.min(r.max.x - 10.0);
                                        r.min.y = cur.y.min(r.max.y - 10.0);
                                    }
                                    1 => {
                                        r.max.x = cur.x.max(r.min.x + 10.0);
                                        r.min.y = cur.y.min(r.max.y - 10.0);
                                    }
                                    2 => {
                                        r.min.x = cur.x.min(r.max.x - 10.0);
                                        r.max.y = cur.y.max(r.min.y + 10.0);
                                    }
                                    _ => {
                                        r.max.x = cur.x.max(r.min.x + 10.0);
                                        r.max.y = cur.y.max(r.min.y + 10.0);
                                    }
                                }
                                item.start = point_to_source(r.min, surface, turns);
                                item.end = point_to_source(r.max, surface, turns);
                            }
                            DragAction::ResizeTextBox(cid) => {
                                let mut r = item.text_box_view_rect(surface, turns);
                                match cid {
                                    0 => {
                                        r.min.x = cur.x.min(r.max.x - 48.0);
                                        r.min.y = cur.y.min(r.max.y - 24.0);
                                    }
                                    1 => {
                                        r.max.x = cur.x.max(r.min.x + 48.0);
                                        r.min.y = cur.y.min(r.max.y - 24.0);
                                    }
                                    2 => {
                                        r.min.x = cur.x.min(r.max.x - 48.0);
                                        r.max.y = cur.y.max(r.min.y + 24.0);
                                    }
                                    _ => {
                                        r.max.x = cur.x.max(r.min.x + 48.0);
                                        r.max.y = cur.y.max(r.min.y + 24.0);
                                    }
                                }
                                item.end = point_to_source(r.min, surface, turns);
                                if let MarkKind::TextBox { box_size, .. } = &mut item.kind {
                                    box_size.x = (r.width() / surface.width().max(1.0)).clamp(0.04, 0.9);
                                    box_size.y = (r.height() / surface.height().max(1.0)).clamp(0.025, 0.7);
                                }
                            }
                            DragAction::Draw => (),
                        }
                    }
                    self.drag_last = Some(cur_src);
                }
            }
        } else if response.drag_stopped_by(egui::PointerButton::Primary) {
            self.drag_action = None;
            self.drag_last = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn marks_stay_on_the_source_page_across_rotation_and_zoom() {
        let source = egui::pos2(0.125, 0.75);
        for turn in 0..4 {
            for size in [egui::vec2(200., 400.), egui::vec2(432., 317.)] {
                let surface = Rect::from_min_size(egui::pos2(19., 31.), size);
                let p = point_to_view(source, surface, turn);
                assert!((point_to_source(p, surface, turn) - source).length() < 1e-6);
            }
        }
        let mut markup = Markup::default();
        markup.click((5, 0), source, Tool::Frame);
        markup.click((5, 1), source, Tool::Frame);
        markup.click((5, 1), egui::pos2(0.5, 0.9), Tool::Frame);
        assert!(!markup.marks.contains_key(&(5, 0)));
        assert_eq!(markup.marks[&(5, 1)].len(), 1);
        markup.remove_tab(5);
        assert!(markup.marks.is_empty());
    }
}
