use crate::app::BananaApp;
use crate::engine::executor::ensure_admin_or_relaunch;
use crate::logger::init_logger;
use anyhow::Result;
use eframe::egui;
use std::sync::Arc;

fn main() -> Result<()> {
    init_logger();
    if let Err(e) = ensure_admin_or_relaunch() {
        tracing::warn!("Falha ao elevar privilégios: {}", e);
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([900.0, 600.0])
            .with_title("BananaOptimizer")
            .with_app_id("com.bananaoptimizer.app")
            .with_window_icon(load_icon()),
        centered: true,
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };

    eframe::run_native(
        "BananaOptimizer",
        options,
        Box::new(|cc| {
            setup_fonts(&cc.egui_ctx);
            setup_theme(&cc.egui_ctx);
            Ok(Box::new(BananaApp::new(cc.egui_ctx.clone())))
        }),
    )?;
    Ok(())
}

fn load_icon() -> Option<egui::IconData> {
    None
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    ctx.set_fonts(fonts);
}

fn setup_theme(ctx: &egui::Context) {
    use egui::{Color32, Visuals, Style, CornerRadius, Shadow, Stroke, Widgets};

    let mut style = Style::default();
    style.visuals = Visuals {
        dark_mode: true,
        override_text_color: Some(Color32::from_rgb(0xE8, 0xE8, 0xE8)),
        window_corner_radius: CornerRadius::same(10),
        window_shadow: Shadow::NONE,
        panel_fill: Color32::from_rgb(0x14, 0x14, 0x18),
        extreme_bg_color: Color32::from_rgb(0x0D, 0x0D, 0x10),
        faint_bg_color: Color32::from_rgb(0x1A, 0x1A, 0x20),
        widgets: Widgets {
            noninteractive: egui::widgets::Noninteractive {
                bg_fill: Color32::from_rgb(0x1E, 0x1E, 0x24),
                weak_bg_fill: Color32::from_rgb(0x24, 0x24, 0x2C),
                bg_stroke: Stroke::new(1.0, Color32::from_rgb(0x30, 0x30, 0x3A)),
                fg_stroke: Stroke::new(1.0, Color32::from_rgb(0xA0, 0xA0, 0xA0)),
                rounding: CornerRadius::same(8),
                expansion: 0.0,
            },
            inactive: egui::widgets::Button {
                bg_fill: Color32::from_rgb(0x26, 0x26, 0x2E),
                weak_bg_fill: Color32::from_rgb(0x2E, 0x2E, 0x38),
                bg_stroke: Stroke::new(1.0, Color32::from_rgb(0x3A, 0x3A, 0x44)),
                fg_stroke: Stroke::new(1.0, Color32::from_rgb(0xE0, 0xE0, 0xE0)),
                rounding: CornerRadius::same(8),
                expansion: 1.0,
            },
            hovered: egui::widgets::Button {
                bg_fill: Color32::from_rgb(0x32, 0x32, 0x3C),
                weak_bg_fill: Color32::from_rgb(0x3A, 0x3A, 0x44),
                bg_stroke: Stroke::new(1.0, Color32::from_rgb(0xFA, 0xCC, 0x15)),
                fg_stroke: Stroke::new(1.0, Color32::WHITE),
                rounding: CornerRadius::same(8),
                expansion: 2.0,
            },
            active: egui::widgets::Button {
                bg_fill: Color32::from_rgb(0xFA, 0xCC, 0x15),
                weak_bg_fill: Color32::from_rgb(0xFA, 0xCC, 0x15),
                bg_stroke: Stroke::new(1.0, Color32::from_rgb(0xE6, 0xB8, 0x00)),
                fg_stroke: Stroke::new(1.0, Color32::BLACK),
                rounding: CornerRadius::same(8),
                expansion: 1.0,
            },
            open: egui::widgets::Button { ..Default::default() },
        },
        ..Default::default()
    };
    style.spacing.item_spacing = egui::vec2(12.0, 10.0);
    style.spacing.button_padding = egui::vec2(18.0, 12.0);
    style.spacing.indent = 24.0;
    style.spacing.window_margin = egui::style::Margin::same(16);
    ctx.set_style(style);
}