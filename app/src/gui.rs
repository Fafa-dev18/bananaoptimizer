use crate::catalog::*;
use crate::engine::{self, ApplyOptions};
use crate::model::*;
use crate::storage;
use crate::win;
use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

pub fn run() {
    win::hide_console_window();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 700.0])
            .with_min_inner_size([700.0, 500.0])
            .with_title("BananaOptimizer")
            .with_app_id("com.bananaoptimizer.app"),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "BananaOptimizer",
        options,
        Box::new(|_cc| Ok(Box::new(App::new()))),
    );
}

#[derive(Default)]
struct AppState {
    computing: AtomicBool,
    report: Option<ApplyReport>,
    revert_report: Option<RevertReport>,
    system_info: SystemInfo,
    selected_ids: Vec<String>,
    selected_mode: String,
    dry_run: bool,
    create_restore_point: bool,
    message: String,
}

struct App {
    state: Arc<Mutex<AppState>>,
    scroll_offset: f32,
    show_revert_dialog: bool,
}

impl App {
    fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(AppState::default())),
            scroll_offset: 0.0,
            show_revert_dialog: false,
        }
    }

    fn set_message(&self, text: impl Into<String>) {
        let mut s = self.state.lock().unwrap();
        s.message = text.into();
    }

    fn spawn_apply(&self, ctx: egui::Context, selected: Vec<String>, options: ApplyOptions) {
        self.state.lock().unwrap().computing.store(true, Ordering::Relaxed);
        let state_clone = self.state.clone();
        let ctx_clone = ctx.clone();
        thread::spawn(move || {
            let report = crate::engine::apply(
                &selected,
                options,
                &mut |msg| {
                    let m = msg.to_string();
                    let mut s = state_clone.lock().unwrap();
                    s.message = m.clone();
                    drop(s);
                    ctx_clone.request_repaint();
                },
            );
            let mut s = state_clone.lock().unwrap();
            s.report = Some(report);
            s.computing.store(false, Ordering::Relaxed);
        });
    }

    fn spawn_revert(&self, ctx: egui::Context) {
        self.state.lock().unwrap().computing.store(true, Ordering::Relaxed);
        let state_clone = self.state.clone();
        let ctx_clone = ctx.clone();
        thread::spawn(move || {
            let report = crate::engine::revert_all(&mut |msg| {
                let m = msg.to_string();
                let mut s = state_clone.lock().unwrap();
                s.message = m.clone();
                drop(s);
                ctx_clone.request_repaint();
            });
            let mut s = state_clone.lock().unwrap();
            s.revert_report = Some(report);
            s.computing.store(false, Ordering::Relaxed);
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let mut state = self.state.lock().unwrap();
        let computing = state.computing.load(Ordering::Relaxed);
        let msg = state.message.clone();
        drop(state);

        ctx.set_visuals(egui::Visuals::dark());
        ctx.style_mut(|style| {
            style.spacing.button_padding = egui::vec2(16.0, 10.0);
            style.spacing.item_spacing = egui::vec2(12.0, 8.0);
            style.visuals.button_frame = false;
        });

        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let icon = egui::RichText::new("🍌").size(28.0);
                let title = egui::RichText::new("BananaOptimizer")
                    .size(24.0)
                    .strong()
                    .color(egui::Color32::from_rgb(255, 214, 0));
                ui.label(icon);
                ui.label(title);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if computing {
                        ui.spinner();
                        ui.label("Aplicando...");
                    } else if ui.button("✕ Fechar").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            });
            ui.separator();
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink(false)
                .id_salt("main_scroll")
                .show(ui, |ui| {
                    ui.set_min_width(640.0);
                    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                        ui.heading("Otimize seu Windows em 1 clique");
                        ui.label(
                            "Debloat, telemetria, input lag, limpeza, rede e desempenho.\n100% gratuito, open source e feito em Rust.",
                        );
                        ui.separator();

                        let sys = {
                            let s = self.state.lock().unwrap();
                            s.system_info.clone()
                        };

                        ui.group(|ui| {
                            ui.heading("Sistema");
                            ui.label(format!("{}", sys.os));
                            ui.label(format!("CPU: {} • Memória: {:.1} GB", sys.cpu, sys.ram_gb));
                            ui.label(format!(
                                "Administrador: {} | Modo: {}",
                                if sys.admin { "sim" } else { "não" },
                                if sys.portable { "portable" } else { "instalado" }
                            ));
                        });

                        ui.separator();

                        ui.group(|ui| {
                            ui.heading("Escolha o que otimizar");
                            ui.horizontal(|ui| {
                                let modes = [
                                    ("default", "Recomendado"),
                                    ("all", "Todas (avançado)"),
                                    ("gaming", "Apenas gaming"),
                                ];
                                for (id, label) in modes {
                                    let mut selected = {
                                        let s = self.state.lock().unwrap();
                                        s.selected_mode == id.to_string()
                                    };
                                    if ui.selectable_label(selected, label).clicked() {
                                        let mut s = self.state.lock().unwrap();
                                        s.selected_mode = id.to_string();
                                        s.selected_ids = selected_ids(id);
                                    }
                                }
                            });
                            ui.label("Ou marque individualmente:");
                            egui::Grid::new("features_grid")
                                .num_columns(3)
                                .spacing([16.0, 8.0])
                                .show(ui, |ui| {
                                    for feature in features() {
                                        let id = feature.id.to_string();
                                        let mut already_selected = {
                                            let s = self.state.lock().unwrap();
                                            s.selected_ids.contains(&id)
                                        };
                                        if ui
                                            .checkbox(&mut already_selected, feature.title)
                                            .changed()
                                        {
                                            let mut s = self.state.lock().unwrap();
                                            if already_selected {
                                                s.selected_ids.push(id.clone());
                                            } else {
                                                s.selected_ids.retain(|x| x != &id);
                                            }
                                        }
                                        ui.label(feature.category);
                                        ui.end_row();
                                    }
                                });
                        });

                        ui.separator();

                        ui.group(|ui| {
                            ui.heading("Opções");
                            let mut dry_run = {
                                let s = self.state.lock().unwrap();
                                s.dry_run
                            };
                            if ui.checkbox(&mut dry_run, "Simulação (sem alterar nada) — recomendado antes da primeira vez").changed() {
                                let mut s = self.state.lock().unwrap();
                                s.dry_run = dry_run;
                            }
                            let mut restore = {
                                let s = self.state.lock().unwrap();
                                s.create_restore_point
                            };
                            if ui
                                .checkbox(
                                    &mut restore,
                                    "Criar ponto de restauração do Windows antes",
                                )
                                .changed()
                            {
                                let mut s = self.state.lock().unwrap();
                                s.create_restore_point = restore;
                            }
                            ui.label(
                                "Se não for administrador, apenas as otimizações de usuário serão aplicadas.",
                            );
                        });

                        ui.separator();

                        ui.group(|ui| {
                            ui.heading("Aplicar otimizações");
                            ui.horizontal(|ui| {
                                let apply_btn = ui.add_enabled(
                                    !computing,
                                    egui::Button::new("🚀 Aplicar otimizações selecionadas"),
                                );
                                if apply_btn.clicked() {
                                    let selected = {
                                        let s = self.state.lock().unwrap();
                                        s.selected_ids.clone()
                                    };
                                    let options = ApplyOptions {
                                        dry_run: {
                                            let s = self.state.lock().unwrap();
                                            s.dry_run
                                        },
                                        create_restore_point: {
                                            let s = self.state.lock().unwrap();
                                            s.create_restore_point
                                        },
                                    };
                                    self.spawn_apply(ctx.clone(), selected, options);
                                }
                                let dry_btn = ui.add_enabled(
                                    !computing,
                                    egui::Button::new("🧪 Simulação"),
                                );
                                if dry_btn.clicked() {
                                    let selected = {
                                        let s = self.state.lock().unwrap();
                                        s.selected_ids.clone()
                                    };
                                    self.spawn_apply(
                                        ctx.clone(),
                                        selected,
                                        ApplyOptions {
                                            dry_run: true,
                                            create_restore_point: false,
                                        },
                                    );
                                }
                            });
                        });

                        if !msg.is_empty() {
                            ui.separator();
                            ui.label(egui::RichText::new(&msg).color(egui::Color32::YELLOW));
                        }

                        if let Some(report) = {
                            let s = self.state.lock().unwrap();
                            s.report.clone()
                        } {
                            ui.separator();
                            ui.group(|ui| {
                                ui.heading("Resultado");
                                ui.label(format!(
                                    "Registro: {} | Serviços: {} | Arquivos: {} | Apps: {} | Espaço: {} | Erros: {}",
                                    report.changed_registry,
                                    report.changed_services,
                                    report.removed_files,
                                    report.removed_apps,
                                    format_bytes(report.freed_bytes),
                                    report.errors
                                ));
                                for line in &report.lines {
                                    ui.label(line);
                                }
                            });
                        }

                        ui.separator();

                        ui.group(|ui| {
                            ui.heading("Transparência / Reverter");
                            ui.label("O BananaOptimizer cria um backup antes de cada otimização. Você pode reverter tudo.");
                            ui.horizontal(|ui| {
                                if ui.button("🔙 Reverter todos os backups").clicked() {
                                    self.show_revert_dialog = true;
                                }
                                if ui.button("📄 Ver log recente").clicked() {
                                    let logs = crate::storage::read_recent_log(20);
                                    self.set_message(logs.join("\n"));
                                }
                            });
                        });

                        if self.show_revert_dialog {
                            egui::Window::new("Confirmar reversão")
                                .collapsible(false)
                                .resizable(false)
                                .show(ctx, |ui| {
                                    ui.label("Isso restaurará todos os valores de registro e serviços salvos nos backups. Reinicie o PC depois.");
                                    ui.separator();
                                    ui.horizontal(|ui| {
                                        if ui.button("Sim, reverter tudo").clicked() {
                                            self.show_revert_dialog = false;
                                            self.spawn_revert(ctx.clone());
                                        }
                                        if ui.button("Cancelar").clicked() {
                                            self.show_revert_dialog = false;
                                        }
                                    });
                                });
                        }

                        if let Some(report) = {
                            let s = self.state.lock().unwrap();
                            s.revert_report.clone()
                        } {
                            ui.separator();
                            ui.group(|ui| {
                                ui.heading("Resultado da reversão");
                                ui.label(format!(
                                    "Registro restaurado: {} | Serviços restaurados: {} | Erros: {}",
                                    report.restored_registry,
                                    report.restored_services,
                                    report.errors
                                ));
                                for line in &report.lines {
                                    ui.label(line);
                                }
                            });
                        }

                        ui.separator();
                        ui.label(format!("BananaOptimizer v{APP_VERSION} • Código aberto sob licença MIT"));
                        ui.hyperlink("https://github.com/bananaoptimizer/bananaoptimizer");
                    });
                });
        });
    }
}
