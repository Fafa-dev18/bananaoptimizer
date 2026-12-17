use egui::{Color32, Visuals, Style, CornerRadius, Shadow, Stroke, Widgets};

pub const BANANA_YELLOW: Color32 = Color32::from_rgb(0xFA, 0xCC, 0x15);
pub const BANANA_YELLOW_DIM: Color32 = Color32::from_rgb(0xE6, 0xB8, 0x00);
pub const BG_DEEP: Color32 = Color32::from_rgb(0x0D, 0x0D, 0x10);
pub const BG_PANEL: Color32 = Color32::from_rgb(0x14, 0x14, 0x18);
pub const BG_CARD: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x24);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x30, 0x30, 0x3A);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(0xE8, 0xE8, 0xE8);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0xA0, 0xA0, 0xA0);
pub const RISK_SAFE: Color32 = Color32::from_rgb(0x22, 0xC5, 0x5E);
pub const RISK_MODERATE: Color32 = Color32::from_rgb(0xFA, 0xCC, 0x15);
pub const RISK_ADVANCED: Color32 = Color32::from_rgb(0xEF, 0x44, 0x44);

pub fn apply_banana_theme(ctx: &egui::Context) {
    let mut style = Style::default();
    style.visuals = Visuals {
        dark_mode: true,
        override_text_color: Some(TEXT_PRIMARY),
        window_corner_radius: CornerRadius::same(12),
        window_shadow: Shadow::NONE,
        panel_fill: BG_PANEL,
        extreme_bg_color: BG_DEEP,
        faint_bg_color: Color32::from_rgb(0x1A, 0x1A, 0x20),
        widgets: Widgets {
            noninteractive: egui::widgets::Noninteractive {
                bg_fill: BG_CARD,
                weak_bg_fill: Color32::from_rgb(0x24, 0x24, 0x2C),
                bg_stroke: Stroke::new(1.0, BORDER_SUBTLE),
                fg_stroke: Stroke::new(1.0, TEXT_MUTED),
                rounding: CornerRadius::same(8),
                expansion: 0.0,
            },
            inactive: egui::widgets::Button {
                bg_fill: BG_CARD,
                weak_bg_fill: Color32::from_rgb(0x26, 0x26, 0x2E),
                bg_stroke: Stroke::new(1.0, BORDER_SUBTLE),
                fg_stroke: Stroke::new(1.0, TEXT_PRIMARY),
                rounding: CornerRadius::same(8),
                expansion: 1.0,
            },
            hovered: egui::widgets::Button {
                bg_fill: Color32::from_rgb(0x32, 0x32, 0x3C),
                weak_bg_fill: Color32::from_rgb(0x3A, 0x3A, 0x44),
                bg_stroke: Stroke::new(1.0, BANANA_YELLOW),
                fg_stroke: Stroke::new(1.0, Color32::WHITE),
                rounding: CornerRadius::same(8),
                expansion: 2.0,
            },
            active: egui::widgets::Button {
                bg_fill: BANANA_YELLOW,
                weak_bg_fill: BANANA_YELLOW,
                bg_stroke: Stroke::new(1.0, BANANA_YELLOW_DIM),
                fg_stroke: Stroke::new(1.0, Color32::BLACK),
                rounding: CornerRadius::same(8),
                expansion: 1.0,
            },
            open: egui::widgets::Button { ..Default::default() },
        },
        ..Default::default()
    };
    style.spacing.item_spacing = egui::vec2(14.0, 12.0);
    style.spacing.button_padding = egui::vec2(20.0, 14.0);
    style.spacing.indent = 28.0;
    style.spacing.window_margin = egui::style::Margin::same(16);
    ctx.set_style(style);
}