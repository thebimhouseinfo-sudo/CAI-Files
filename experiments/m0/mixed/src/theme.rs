//! Shared CAI visual tokens in the M0 shell; no viewer or document state.
use eframe::egui::{self, Color32, CornerRadius, Stroke};

pub(crate) const STORAGE_KEY: &str = "cai.theme.v1";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    #[default]
    Dark,
    Light,
}

#[derive(Clone, Copy)]
pub(crate) struct Palette {
    pub background: Color32,
    pub panel: Color32,
    pub header: Color32,
    pub menu: Color32,
    pub ribbon: Color32,
    pub toolbar: Color32,
    pub activity: Color32,
    pub activity_selected: Color32,
    pub docbar: Color32,
    pub status: Color32,
    pub workspace: Color32,
    pub border: Color32,
    pub primary: Color32,
    pub secondary: Color32,
    pub accent: Color32,
    pub success: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub selected_text: Color32,
    pub tab_indicator: Color32,
    pub activity_indicator: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

impl Mode {
    pub fn read(raw: Option<&str>) -> Self {
        if raw == Some("light") {
            Self::Light
        } else {
            Self::Dark
        }
    }

    pub fn stored(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    fn egui_theme(self) -> egui::Theme {
        match self {
            Self::Dark => egui::Theme::Dark,
            Self::Light => egui::Theme::Light,
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            // Explorer concept 0.6: app, menu, activity bar, docbar, toolbar and status CSS.
            Self::Dark => Palette {
                background: rgb(0x202226),
                panel: rgb(0x25272b),
                header: rgb(0x303237),
                menu: rgb(0x27292d),
                ribbon: rgb(0x33363b),
                toolbar: rgb(0x292c31),
                activity: rgb(0x292b30),
                activity_selected: rgb(0x35383e),
                docbar: rgb(0x26292d),
                status: rgb(0x25282d),
                workspace: rgb(0x171b20),
                border: rgb(0x3b3d42),
                primary: rgb(0xd7dbe0),
                secondary: rgb(0xb8c0ca),
                accent: rgb(0x6ba5dc),
                success: rgb(0x94c4a0),
                hover: rgb(0x343b45),
                selected: rgb(0x22466e),
                selected_text: rgb(0xffffff),
                tab_indicator: rgb(0x8bb4da),
                activity_indicator: rgb(0x8ab5db),
            },
            Self::Light => Palette {
                background: rgb(0xf0f2f5),
                panel: rgb(0xf6f7f9),
                header: rgb(0xe4e8ed),
                menu: rgb(0xeff1f4),
                ribbon: rgb(0xe9edf2),
                toolbar: rgb(0xeff2f6),
                activity: rgb(0xe9edf2),
                activity_selected: rgb(0xdbe5f1),
                docbar: rgb(0xe8edf2),
                status: rgb(0xecf0f5),
                workspace: rgb(0xfbfcfd),
                border: rgb(0xbac4d0),
                primary: rgb(0x202a36),
                secondary: rgb(0x3f4956),
                accent: rgb(0x275e96),
                success: rgb(0x2b6749),
                hover: rgb(0xdde8f5),
                selected: rgb(0xc2dbf5),
                selected_text: rgb(0x0b253d),
                tab_indicator: rgb(0x275e96),
                activity_indicator: rgb(0x275e96),
            },
        }
    }

    pub fn visuals(self) -> egui::Visuals {
        let p = self.palette();
        let mut v = match self {
            Self::Dark => egui::Visuals::dark(),
            Self::Light => egui::Visuals::light(),
        };
        v.panel_fill = p.panel;
        v.window_fill = p.header;
        v.window_stroke = Stroke::new(1.0, p.border);
        v.window_corner_radius = CornerRadius::same(3);
        v.menu_corner_radius = CornerRadius::same(3);
        v.extreme_bg_color = p.background;
        v.text_edit_bg_color = Some(p.background);
        v.faint_bg_color = p.toolbar;
        v.override_text_color = None;
        v.weak_text_color = Some(p.secondary);
        v.hyperlink_color = p.accent;
        v.selection.bg_fill = p.selected;
        v.selection.stroke = Stroke::new(1.0, p.selected_text);
        v.disabled_alpha = 0.55;
        for (w, fill, weak_fill, border, fg) in [
            (
                &mut v.widgets.noninteractive,
                p.panel,
                p.panel,
                p.border,
                p.primary,
            ),
            (
                &mut v.widgets.inactive,
                p.header,
                Color32::TRANSPARENT,
                p.border,
                p.primary,
            ),
            (&mut v.widgets.hovered, p.hover, p.hover, p.border, p.primary),
            (
                &mut v.widgets.active,
                p.selected,
                p.selected,
                p.accent,
                p.selected_text,
            ),
            (
                &mut v.widgets.open,
                p.selected,
                p.selected,
                p.accent,
                p.selected_text,
            ),
        ] {
            w.bg_fill = fill;
            w.weak_bg_fill = weak_fill;
            w.bg_stroke = Stroke::new(1.0, border);
            w.fg_stroke = Stroke::new(1.0, fg);
            w.corner_radius = CornerRadius::same(2);
            w.expansion = 0.0;
        }
        v
    }

    pub fn install(self, ctx: &egui::Context) {
        #[cfg(windows)]
        {
            for path in [
                r"C:\Windows\Fonts\segoeui.ttf",
                r"C:\Windows\Fonts\arial.ttf",
            ] {
                if let Ok(bytes) = std::fs::read(path) {
                    let mut fonts = egui::FontDefinitions::default();
                    fonts.font_data.insert(
                        "windows_ui".to_owned(),
                        std::sync::Arc::new(egui::FontData::from_owned(bytes)),
                    );
                    fonts
                        .families
                        .entry(egui::FontFamily::Proportional)
                        .or_default()
                        .insert(0, "windows_ui".to_owned());
                    fonts
                        .families
                        .entry(egui::FontFamily::Monospace)
                        .or_default()
                        .push("windows_ui".to_owned());
                    ctx.set_fonts(fonts);
                    break;
                }
            }
        }
        // Install both theme slots. set_visuals alone writes just the currently
        // active slot, which can differ after the first native input frame.
        for mode in [Self::Dark, Self::Light] {
            ctx.set_visuals_of(mode.egui_theme(), mode.visuals());
            ctx.style_mut_of(mode.egui_theme(), |s| {
                s.spacing.item_spacing = egui::vec2(5.0, 4.0);
                s.spacing.button_padding = egui::vec2(7.0, 3.0);
                s.spacing.interact_size.y = 22.0;
                s.text_styles
                    .insert(egui::TextStyle::Body, egui::FontId::proportional(12.0));
                s.text_styles
                    .insert(egui::TextStyle::Button, egui::FontId::proportional(12.0));
            });
        }
        self.activate(ctx);
    }

    pub fn activate(self, ctx: &egui::Context) {
        ctx.set_theme(self.egui_theme());
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_without_renderer(ctx: &egui::Context, system_theme: egui::Theme) {
        let mut output = ctx.run_ui(
            egui::RawInput {
                system_theme: Some(system_theme),
                ..Default::default()
            },
            |_| {},
        );
        output.textures_delta.clear();
    }

    #[test]
    fn installs_both_slots_and_obeys_explicit_choice() {
        let ctx = egui::Context::default();
        Mode::Dark.install(&ctx);
        for os in [egui::Theme::Light, egui::Theme::Dark] {
            run_without_renderer(&ctx, os);
            assert_eq!(ctx.theme(), egui::Theme::Dark);
            assert_eq!(
                ctx.style_of(egui::Theme::Dark).visuals.panel_fill,
                rgb(0x25272b)
            );
            assert_eq!(
                ctx.style_of(egui::Theme::Light).visuals.panel_fill,
                rgb(0xf6f7f9)
            );
        }
        Mode::Light.activate(&ctx);
        run_without_renderer(&ctx, egui::Theme::Dark);
        assert_eq!(ctx.theme(), egui::Theme::Light);
    }

    #[test]
    fn restores_explicit_preferences_and_defaults_safely() {
        for mode in [Mode::Dark, Mode::Light] {
            assert_eq!(Mode::read(Some(mode.stored())), mode);
        }
        assert_eq!(Mode::read(None), Mode::Dark);
        assert_eq!(Mode::read(Some("corrupt")), Mode::Dark);
    }

    #[test]
    fn text_tokens_meet_normal_text_contrast_on_their_surfaces() {
        fn l(c: Color32) -> f64 {
            let linear = |v: u8| {
                let f = f64::from(v) / 255.0;
                if f <= 0.04045 {
                    f / 12.92
                } else {
                    ((f + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
        }
        fn contrast(a: Color32, b: Color32) -> f64 {
            let (a, b) = (l(a), l(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        }
        for mode in [Mode::Dark, Mode::Light] {
            let p = mode.palette();
            for bg in [
                p.background,
                p.panel,
                p.header,
                p.menu,
                p.ribbon,
                p.toolbar,
                p.activity,
                p.activity_selected,
                p.docbar,
                p.status,
                p.workspace,
                p.hover,
                p.selected,
            ] {
                assert!(contrast(p.primary, bg) >= 4.5);
                assert!(
                    contrast(p.secondary, bg) >= 4.5,
                    "{mode:?} secondary on {bg:?}: {:.2}",
                    contrast(p.secondary, bg)
                );
            }
            assert!(contrast(p.selected_text, p.selected) >= 4.5);
            assert!(contrast(p.success, p.status) >= 4.5);
        }
    }
}
