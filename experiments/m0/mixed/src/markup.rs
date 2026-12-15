use eframe::egui::{self, Color32, Pos2, Rect, Stroke, StrokeKind};
use std::collections::HashMap;

pub(super) type Page = (usize, u32);

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Frame,
    Highlight,
}

#[derive(Default)]
pub(super) struct Markup {
    marks: HashMap<Page, Vec<(Rect, Tool)>>,
    tool: Option<Tool>,
    start: Option<(Page, Pos2)>,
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
            (v.x / surface.width()).clamp(0., 1.),
            (v.y / surface.height()).clamp(0., 1.),
        ),
        (4 - turns % 4) % 4,
    )
}
fn point_to_view(p: Pos2, surface: Rect, turns: u8) -> Pos2 {
    let p = rotate(p, turns);
    surface.min + egui::vec2(p.x * surface.width(), p.y * surface.height())
}

impl Markup {
    pub(super) fn remove_tab(&mut self, tab: usize) {
        self.marks.retain(|&(id, _), _| id != tab);
        if self.start.is_some_and(|((id, _), _)| id == tab) {
            self.start = None;
        }
    }
    pub(super) fn controls(&mut self, ui: &mut egui::Ui, page: Page) {
        for (tool, name) in [(Tool::Frame, "Rectangle"), (Tool::Highlight, "Highlight")] {
            if ui.selectable_label(self.tool == Some(tool), name).clicked() {
                self.tool = if self.tool == Some(tool) {
                    None
                } else {
                    Some(tool)
                };
                self.start = None;
            }
        }
        if ui.button("Undo markup").clicked() {
            if self.start.take().is_none() {
                if let Some(marks) = self.marks.get_mut(&page) {
                    marks.pop();
                }
            }
        }
        if self.tool.is_some() {
            if ui.button("Exit markup").clicked() {
                self.tool = None;
                self.start = None;
            }
            ui.weak("Click two corners • session only");
        }
    }
    fn click(&mut self, page: Page, point: Pos2, tool: Tool) {
        if let Some((key, start)) = self.start.take().filter(|(key, _)| *key == page) {
            let rect = Rect::from_two_pos(start, point);
            if rect.width() > 0.001 && rect.height() > 0.001 {
                self.marks.entry(key).or_default().push((rect, tool));
            }
        } else {
            self.start = Some((page, point));
        }
    }
    pub(super) fn overlay(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        surface: Rect,
        turns: u8,
        page: Page,
        active: bool,
    ) -> bool {
        let tool = self.tool.filter(|_| active);
        if let Some(tool) = tool {
            if response.clicked() {
                if let Some(p) = response
                    .interact_pointer_pos()
                    .filter(|point| surface.contains(*point))
                {
                    self.click(page, point_to_source(p, surface, turns), tool);
                }
            }
        }
        let painter = ui.painter().with_clip_rect(surface);
        if let Some(marks) = self.marks.get(&page) {
            for &(r, tool) in marks {
                let r = Rect::from_two_pos(
                    point_to_view(r.min, surface, turns),
                    point_to_view(r.max, surface, turns),
                );
                match tool {
                    Tool::Frame => {
                        painter.rect_stroke(
                            r,
                            0.0,
                            Stroke::new(2.0, Color32::LIGHT_BLUE),
                            StrokeKind::Inside,
                        );
                    }
                    Tool::Highlight => {
                        painter.rect_filled(
                            r,
                            0.0,
                            Color32::from_rgba_unmultiplied(255, 218, 0, 82),
                        );
                    }
                }
            }
        }
        if let Some((_, start)) = self.start.filter(|(key, _)| *key == page && tool.is_some()) {
            painter.circle_filled(
                point_to_view(start, surface, turns),
                4.0,
                Color32::LIGHT_BLUE,
            );
        }
        tool.is_some()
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
