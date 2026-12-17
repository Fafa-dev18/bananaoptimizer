use crate::tweaks::Risk;
use crate::ui::theme::*;
use egui::{Color32, RichText, Ui, Widget};

pub fn risk_badge(ui: &mut Ui, risk: Risk) {
    let (label, color) = match risk {
        Risk::Safe => ("Seguro", RISK_SAFE),
        Risk::Moderate => ("Moderado", RISK_MODERATE),
        Risk::Advanced => ("Avançado", RISK_ADVANCED),
    };
    ui.label(RichText::new(label).size(10.0).strong().color(Color32::BLACK));
    let rect = ui.min_rect();
    ui.painter().rect_filled(rect.expand(4.0), 4.0, color);
}

pub struct ActionRow<'a> {
    pub title: &'a str,
    pub desc: &'a str,
    pub risk: Risk,
    pub applied: bool,
    pub on_apply: Box<dyn FnOnce() + 'a>,
    pub on_revert: Option<Box<dyn FnOnce() + 'a>>,
}

impl<'a> ActionRow<'a> {
    pub fn new(title: &'a str, desc: &'a str, risk: Risk, applied: bool,
               on_apply: impl FnOnce() + 'a,
               on_revert: Option<impl FnOnce() + 'a>) -> Self {
        Self { title, desc, risk, applied, on_apply: Box::new(on_apply), on_revert: on_revert.map(|f| Box::new(f) as Box<dyn FnOnce() + 'a>) }
    }
}

impl<'a> Widget for ActionRow<'a> {
    fn ui(self, ui: &mut Ui) -> egui::Response {
        egui::Frame::none()
            .fill(BG_CARD)
            .stroke(egui::Stroke::new(1.0_f32, BORDER_SUBTLE))
            .rounding(egui::CornerRadius::same(10.0_f32))
            .inner_margin(egui::Margin::symmetric(16.0_f32, 12.0_f32))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(self.title).size(15.0).strong().color(TEXT_PRIMARY));
                        ui.label(RichText::new(self.desc).size(12.0).color(TEXT_MUTED));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        risk_badge(ui, self.risk);
                        if self.applied {
                            if let Some(revert) = self.on_revert {
                                if ui.button(RichText::new("↩ Reverter").color(Color32::BLACK)).clicked() { revert(); }
                            }
                        } else {
                            if ui.button(RichText::new("▶ Aplicar").color(Color32::BLACK)).clicked() { (self.on_apply)(); }
                        }
                    });
                });
            })
            .response
    }
}

pub struct RiskModal {
    pub open: bool,
    pub title: String,
    pub message: String,
    pub on_confirm: Option<Box<dyn FnOnce()>>,
    pub on_cancel: Option<Box<dyn FnOnce()>>,
}

impl RiskModal {
    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.open { return; }
        let mut open = self.open;
        egui::Window::new("⚠ Confirmação de Risco")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.set_min_width(420.0);
                ui.label(RichText::new(&self.title).size(16.0).strong().color(BANANA_YELLOW));
                ui.separator();
                ui.label(RichText::new(&self.message).size(13.0).color(TEXT_PRIMARY));
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("Cancelar").size(13.0)).clicked() {
                        if let Some(c) = self.on_cancel.take() { c(); }
                        open = false;
                    }
                    if ui.button(RichText::new("Entendo os riscos, aplicar").size(13.0).color(Color32::BLACK)).clicked() {
                        if let Some(c) = self.on_confirm.take() { c(); }
                        open = false;
                    }
                });
            });
        self.open = open;
    }
}

pub struct LogPanel {
    pub open: bool,
    pub auto_scroll: bool,
}

impl LogPanel {
    pub fn show(&mut self, ui: &mut Ui, logger: &crate::logger::Logger) {
        if !self.open { return; }
        egui::Frame::none().fill(BG_DEEP).stroke(egui::Stroke::new(1.0_f32, BORDER_SUBTLE)).rounding(10.0_f32).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("📋 Log de Execução").strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Limpar").clicked() { }
                    ui.checkbox(&mut self.auto_scroll, "Auto-scroll");
                });
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .stick_to_bottom(self.auto_scroll)
                .show(ui, |ui| {
                    for entry in logger.snapshot() {
                        let color = match entry.level {
                            crate::logger::LogLevel::Info => TEXT_MUTED,
                            crate::logger::LogLevel::Warn => Color32::from_rgb(0xF5, 0x9E, 0x0B),
                            crate::logger::LogLevel::Error => Color32::from_rgb(0xEF, 0x44, 0x44),
                            crate::logger::LogLevel::Success => RISK_SAFE,
                            crate::logger::LogLevel::Cmd => BANANA_YELLOW,
                        };
                        ui.label(RichText::new(format!("[{}] {}", entry.timestamp, entry.message))
                            .size(11.0).color(color).font(egui::FontId::monospace(11.0)));
                    }
                });
        });
    }
}