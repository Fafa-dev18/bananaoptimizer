use crate::engine::backup::load_all_backups;
use crate::engine::executor::ensure_admin_or_relaunch;
use crate::engine::restore_point::{create_restore_point, system_restore_enabled};
use crate::logger::LOGGER;
use crate::tweaks::{all_tweaks, Risk, Tweak, TweakResult};
use crate::apps::{catalog, winget};
use crate::ui::components::{ActionRow, LogPanel, RiskModal};
use crate::ui::theme::apply_banana_theme;
use anyhow::Result;
use egui::{CentralPanel, SidePanel, TopBottomPanel, Ui};
use std::collections::HashMap;
use std::sync::mpsc;
use std::thread;

#[derive(Default)]
pub struct BananaApp {
    pub selected_tab: usize,
    pub tweak_results: HashMap<String, TweakResult>,
    pub log_panel: LogPanel,
    pub risk_modal: RiskModal,
    pub create_rp_requested: bool,
    pub rp_created: bool,
    pub is_admin: bool,
    pub winget_ok: bool,
    pub selected_apps: Vec<usize>,
    tx: Option<mpsc::Sender<AppCmd>>,
    rx: Option<mpsc::Receiver<AppCmd>>,
}

#[derive(Debug)]
enum AppCmd {
    RunTweak { id: String, create_rp: bool },
    RevertTweak { id: String },
    RevertBackup { path: std::path::PathBuf },
    CreateRestorePoint,
}

impl BananaApp {
    pub fn new(ctx: egui::Context) -> Self {
        apply_banana_theme(&ctx);
        let is_admin = unsafe { windows::Win32::UI::Shell::IsUserAnAdmin().as_bool() };
        let winget_ok = winget::winget_available();
        let (tx, rx) = mpsc::channel();
        Self {
            selected_tab: 0,
            log_panel: LogPanel { open: true, auto_scroll: true },
            risk_modal: RiskModal { open: false, title: String::new(), message: String::new(), on_confirm: None, on_cancel: None },
            is_admin,
            winget_ok,
            tx: Some(tx),
            rx: Some(rx),
            ..Default::default()
        }
    }

    fn tweak_category_order() -> Vec<&'static str> {
        vec!["Debloat & Telemetria", "Limpeza", "Rede & Input Lag", "Registro & Serviços"]
    }

    fn tweaks_by_category(&self) -> Vec<(&'static str, Vec<&'static Tweak>)> {
        let mut map: HashMap<&'static str, Vec<&'static Tweak>> = HashMap::new();
        for t in all_tweaks() {
            map.entry(t.category).or_default().push(t);
        }
        Self::tweak_category_order().into_iter()
            .filter_map(|cat| map.remove(cat).map(|v| (cat, v)))
            .collect()
    }

    fn spawn_worker(&self) {
        let tx = self.tx.as_ref().unwrap().clone();
        let rx = self.rx.as_ref().unwrap();
        std::thread::spawn(move || {
            while let Ok(cmd) = rx.recv() {
                match cmd {
                    AppCmd::RunTweak { id, create_rp } => {
                        if let Some(tweak) = all_tweaks().into_iter().find(|t| t.id == id) {
                            let _ = tweak.run_with_backup(create_rp);
                        }
                    }
                    AppCmd::RevertTweak { id } => {
                        if let Some(tweak) = all_tweaks().into_iter().find(|t| t.id == id) {
                            let _ = (tweak.revert_fn)();
                        }
                    }
                    AppCmd::RevertBackup { path } => {
                        let _ = crate::engine::backup::revert_backup_file(&path);
                    }
                    AppCmd::CreateRestorePoint => {
                        let _ = create_restore_point("BananaOptimizer: antes de alterações");
                    }
                }
            }
        });
    }
}

impl eframe::App for BananaApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.tx.is_some() && self.rx.is_some() {
            self.spawn_worker();
            self.tx = None;
            self.rx = None;
        }

        apply_banana_theme(ctx);

        egui::TopBottomPanel::top("header").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("🍌 BananaOptimizer").size(22.0).strong().color(crate::ui::theme::BANANA_YELLOW));
                ui.separator();
                ui.label(format!("v{}", env!("CARGO_PKG_VERSION")));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (icon, color) = if self.is_admin { ("✅", crate::ui::theme::RISK_SAFE) } else { ("⚠️", crate::ui::theme::RISK_ADVANCED) };
                    ui.label(egui::RichText::new(format!("{} Admin", icon)).color(color).size(12.0));
                    if ui.button(egui::RichText::new("🛡 Criar Ponto de Restauração")).clicked() {
                        if let Some(tx) = &self.tx { let _ = tx.send(AppCmd::CreateRestorePoint); }
                    }
                    if self.rp_created {
                        ui.label(egui::RichText::new("Ponto criado ✓").color(crate::ui::theme::RISK_SAFE).size(11.0));
                    }
                });
            });
        });

        egui::SidePanel::left("tabs").min_width(220.0).show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new("CATEGORIAS").size(11.0).strong().color(crate::ui::theme::TEXT_MUTED));
            });
            ui.separator();
            let tabs = ["Otimização & Debloat", "Limpeza", "Rede & Input Lag", "Registro & Serviços", "Apps (Winget)", "Restaurar / Logs"];
            for (i, tab) in tabs.iter().enumerate() {
                let selected = self.selected_tab == i;
                if ui.selectable_label(selected, *tab).clicked() {
                    self.selected_tab = i;
                }
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            match self.selected_tab {
                0..=3 => self.render_tweaks_tab(ui),
                4 => self.render_apps_tab(ui),
                5 => self.render_restore_tab(ui),
                _ => {}
            }
        });

        egui::TopBottomPanel::bottom("log").resizable(true).min_height(180.0).show(ctx, |ui| {
            self.log_panel.show(ui, &LOGGER);
        });

        self.risk_modal.show(ctx);
        self.handle_pending_actions();
    }
}

impl BananaApp {
    fn render_tweaks_tab(&mut self, ui: &mut egui::Ui) {
        let tx = self.tx.as_ref().unwrap().clone();
        let risk_modal = &mut self.risk_modal as *mut RiskModal;
        let rp_created = self.rp_created;
        let is_admin = self.is_admin;
        let tweak_list = self.tweaks_by_category();

        egui::ScrollArea::vertical().show(ui, |ui| {
            for (cat, tweaks) in tweak_list {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(cat).size(16.0).strong().color(crate::ui::theme::BANANA_YELLOW));
                    ui.separator();
                });
                for tweak in tweaks {
                    let applied = self.tweak_results.contains_key(tweak.id);
                    let risk = tweak.risk;
                    let requires_admin = tweak.requires_admin;
                    let can_run = self.is_admin || !requires_admin;

                    let tweak_id = tweak.id;
                    let needs_confirm = matches!(risk, Risk::Moderate | Risk::Advanced);
                    let requires_rp = !self.rp_created && needs_confirm;

                    let tx_clone = self.tx.as_ref().unwrap().clone();
                    let risk_modal_ptr = risk_modal;
                    let on_apply = move || {
                        if needs_confirm {
                            unsafe {
                                *risk_modal_ptr = crate::ui::components::RiskModal {
                                    open: true,
                                    title: format!("⚠ {} — {}", risk_label(risk), tweak.title),
                                    message: format!(
                                        "{}\n\n{}\n\n{}",
                                        tweak.description,
                                        risk_detail(risk),
                                        if requires_rp { "⚠ Recomendado criar Ponto de Restauração antes de prosseguir." } else { "" }
                                    ),
                                    on_confirm: Some(Box::new(move || {
                                        if requires_rp {
                                            let _ = tx_clone.send(AppCmd::CreateRestorePoint);
                                        }
                                        let _ = tx_clone.send(AppCmd::RunTweak { id: tweak_id.to_string(), create_rp: requires_rp });
                                    })),
                                    on_cancel: None,
                                };
                            }
                        } else {
                            let _ = tx_clone.send(AppCmd::RunTweak { id: tweak_id.to_string(), create_rp: false });
                        }
                    };

                    let tx_clone = self.tx.as_ref().unwrap().clone();
                    let on_revert = move || {
                        let _ = tx_clone.send(AppCmd::RevertTweak { id: tweak_id.to_string() });
                    };

                    if !can_run {
                        ui.add_enabled(false, ActionRow::new(
                            tweak.title, tweak.description, risk, applied,
                            || {}, Some(|| {})
                        ));
                        ui.label(egui::RichText::new("Requer Administrador").size(11.0).color(crate::ui::theme::RISK_ADVANCED));
                    } else {
                        ui.add(ActionRow::new(tweak.title, tweak.description, risk, applied, on_apply, Some(on_revert)));
                    }
                    ui.separator();
                }
            }
        });
    }

    fn render_apps_tab(&mut self, ui: &mut egui::Ui) {
        if !self.winget_ok {
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new("winget não encontrado").size(16.0).color(crate::ui::theme::RISK_ADVANCED));
                ui.label("Instale o Windows Package Manager (App Installer) pela Microsoft Store.");
            });
            return;
        }
        let cats = catalog::apps_by_category();
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (cat, apps) in cats {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(cat).size(16.0).strong().color(crate::ui::theme::BANANA_YELLOW));
                    ui.separator();
                });
                for app in apps {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(app.name).size(13.0).color(crate::ui::theme::TEXT_PRIMARY));
                        ui.label(egui::RichText::new(app.description).size(12.0).color(crate::ui::theme::TEXT_MUTED));
                    });
                }
                ui.separator();
            }
        });
    }

    fn render_restore_tab(&mut self, ui: &mut egui::Ui) {
        let tx = self.tx.as_ref().unwrap().clone();
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Backups salvos").size(16.0).strong());
            if ui.button("Atualizar").clicked() {}
        });
        ui.separator();
        let backups = load_all_backups();
        for (path, bf) in backups {
            let tx_clone = self.tx.as_ref().unwrap().clone();
            let p = path.clone();
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new(path.file_name().unwrap().to_string_lossy()).strong());
                        ui.label(format!("{} entrada(s) • {}", bf.entries.len(), bf.created_at));
                    });
                    if ui.button("Reverter este backup").clicked() {
                        let _ = tx_clone.send(AppCmd::RevertBackup { path: p });
                    }
                });
            });
        }
    }
}

fn risk_label(r: Risk) -> &'static str {
    match r { Risk::Safe => "Seguro", Risk::Moderate => "Moderado", Risk::Advanced => "Avançado" }
}
fn risk_detail(r: Risk) -> &'static str {
    match r {
        Risk::Safe => "Esta ação é reversível e não deve causar efeitos colaterais.",
        Risk::Moderate => "Pode alterar comportamento de recursos do Windows (ex.: Store, Xbox, busca).",
        Risk::Advanced => "Risco de quebrar funções específicas (áudio, impressão, login, rede).",
    }
}