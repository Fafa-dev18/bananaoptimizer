//! Interface gráfica (egui/eframe, glow). Tema escuro quente,
//! amarelo-banana como cor de ação, português claro.
//! Regra de ouro da UX: interruptor só SELECIONA. Nada muda no sistema
//! antes da simulação conferida e do clique em Aplicar.

use crate::backup;
use crate::catalog::{self, Item, Risco};
use crate::engine;
use eframe::egui;
use egui::{Color32, RichText, Rounding, Stroke, Vec2};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};

// ---------- Paleta (especificação do time de design) ----------
const FUNDO: Color32 = Color32::from_rgb(0x0B, 0x0E, 0x09);
const LATERAL: Color32 = Color32::from_rgb(0x0E, 0x11, 0x0C);
const BARRA: Color32 = Color32::from_rgb(0x10, 0x13, 0x0E);
const CARTAO: Color32 = Color32::from_rgb(0x16, 0x1B, 0x12);
const CARTAO_HOVER: Color32 = Color32::from_rgb(0x1A, 0x20, 0x15);
const ELEVADO: Color32 = Color32::from_rgb(0x1E, 0x25, 0x18);
const BORDA: Color32 = Color32::from_rgb(0x29, 0x31, 0x21);
const BORDA_FORTE: Color32 = Color32::from_rgb(0x39, 0x45, 0x2E);
const TEXTO: Color32 = Color32::from_rgb(0xF4, 0xF1, 0xE6);
const TEXTO2: Color32 = Color32::from_rgb(0xB9, 0xBD, 0xA9);
const TEXTO3: Color32 = Color32::from_rgb(0x83, 0x8A, 0x74);
const AMARELO: Color32 = Color32::from_rgb(0xFF, 0xD2, 0x3F);
const SOBRE_AMARELO: Color32 = Color32::from_rgb(0x1A, 0x16, 0x05);
const VERDE: Color32 = Color32::from_rgb(0xA3, 0xE6, 0x35);
const VERDE_FUNDO: Color32 = Color32::from_rgb(0x1B, 0x2A, 0x10);
const AMBAR: Color32 = Color32::from_rgb(0xFB, 0xBF, 0x24);
const AMBAR_FUNDO: Color32 = Color32::from_rgb(0x2B, 0x21, 0x10);
const VERMELHO: Color32 = Color32::from_rgb(0xFB, 0x71, 0x85);

#[derive(PartialEq, Clone, Copy)]
enum Tela {
    Inicio,
    Otimizacoes,
    Inicializacao,
    LimpezaApps,
    Backup,
    Sobre,
}

enum Msg {
    Estados(HashMap<&'static str, Option<bool>>),
    Info((String, String, String)),
    Simulacao(Vec<(&'static str, Vec<String>)>),
    Progresso(String),
    FimAplicacao(String),
    Inicializacao(Result<Vec<(String, String)>, String>),
    Debloat(Result<Vec<(&'static str, &'static str)>, String>),
    Aviso(String),
}

pub struct App {
    tela: Tela,
    busca: String,
    categoria: Option<&'static str>,
    selecionados: HashSet<&'static str>,
    expandidos: HashSet<&'static str>,
    estados: HashMap<&'static str, Option<bool>>,
    estados_prontos: bool,
    info: Option<(String, String, String)>,
    simulacao: Option<Vec<(&'static str, Vec<String>)>>,
    simulando: bool,
    aplicando: bool,
    progresso: Vec<String>,
    resultado: Option<String>,
    inicializacao: Option<Result<Vec<(String, String)>, String>>,
    debloat: Option<Result<Vec<(&'static str, &'static str)>, String>>,
    confirmar_remover: Option<&'static str>,
    confirmar_desfazer_tudo: bool,
    eh_admin: bool,
    carregando_inicializacao: bool,
    carregando_debloat: bool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        aplicar_tema(&cc.egui_ctx);
        let (tx, rx) = channel();
        let mut app = App {
            tela: Tela::Inicio,
            busca: String::new(),
            categoria: None,
            selecionados: HashSet::new(),
            expandidos: HashSet::new(),
            estados: HashMap::new(),
            estados_prontos: false,
            info: None,
            simulacao: None,
            simulando: false,
            aplicando: false,
            progresso: Vec::new(),
            resultado: None,
            inicializacao: None,
            debloat: None,
            confirmar_remover: None,
            confirmar_desfazer_tudo: false,
            eh_admin: engine::eh_admin(),
            carregando_inicializacao: false,
            carregando_debloat: false,
            tx,
            rx,
        };
        app.carregar_estados();
        let tx = app.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Info(engine::info_sistema()));
        });
        app
    }

    fn carregar_estados(&mut self) {
        self.estados_prontos = false;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mut mapa = HashMap::new();
            for item in catalog::CATALOGO.iter().filter(|i| engine::compativel(i)) {
                mapa.insert(item.id, engine::aplicado(item));
            }
            let _ = tx.send(Msg::Estados(mapa));
        });
    }

    fn itens_compativeis(&self) -> Vec<&'static Item> {
        catalog::CATALOGO.iter().filter(|i| engine::compativel(i)).collect()
    }

    fn simular_selecionados(&mut self) {
        if self.selecionados.is_empty() || self.simulando {
            return;
        }
        self.simulando = true;
        let ids: Vec<&'static str> = self.selecionados.iter().copied().collect();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mut out = Vec::new();
            for id in ids {
                if let Some(item) = catalog::buscar(id) {
                    out.push((id, engine::simular(item)));
                }
            }
            out.sort_by_key(|(id, _)| *id);
            let _ = tx.send(Msg::Simulacao(out));
        });
    }

    fn aplicar_selecionados(&mut self) {
        if self.aplicando {
            return;
        }
        self.aplicando = true;
        self.simulacao = None;
        self.progresso = vec!["Preparando backup…".into()];
        let ids: Vec<&'static str> = self.selecionados.iter().copied().collect();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            if engine::sistema_atual() == catalog::Sistema::Windows {
                match engine::criar_ponto_restauracao() {
                    Ok(m) => { let _ = tx.send(Msg::Progresso(m)); }
                    Err(_) => { let _ = tx.send(Msg::Progresso(
                        "Ponto de restauração não criado (sem permissão?); o backup por item vale mesmo assim.".into())); }
                }
            }
            let mut ok = 0usize;
            let mut falhas: Vec<String> = Vec::new();
            for id in &ids {
                if let Some(item) = catalog::buscar(id) {
                    match engine::aplicar(item) {
                        Ok(_) => {
                            ok += 1;
                            let _ = tx.send(Msg::Progresso(format!("Aplicado: {}", item.nome)));
                        }
                        Err(e) => {
                            falhas.push(format!("{}: {e}", item.nome));
                            let _ = tx.send(Msg::Progresso(format!("Falhou: {}", item.nome)));
                        }
                    }
                }
            }
            let mut msg = format!("Pronto: {ok} alteração(ões) aplicada(s), backup criado ao lado do programa.");
            if !falhas.is_empty() {
                msg.push_str("\n\nNão deu certo em:\n");
                for f in &falhas {
                    msg.push_str(&format!("• {f}\n"));
                }
                msg.push_str("Item que pede administrador: feche e abra o BananaOptimizer como administrador.");
            }
            let _ = tx.send(Msg::FimAplicacao(msg));
        });
    }

    fn desfazer_item(&mut self, id: &'static str) {
        if self.aplicando {
            return;
        }
        self.aplicando = true;
        self.progresso = vec!["Desfazendo…".into()];
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let msg = match catalog::buscar(id) {
                Some(item) => match engine::desfazer(item) {
                    Ok(_) => format!("Desfeito: {}. Voltou ao estado anterior.", item.nome),
                    Err(e) => format!("Não consegui desfazer {}: {e}", item.nome),
                },
                None => "Item não encontrado.".into(),
            };
            let _ = tx.send(Msg::FimAplicacao(msg));
        });
    }

    fn tratar_mensagens(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Estados(m) => {
                    self.estados = m;
                    self.estados_prontos = true;
                }
                Msg::Info(i) => self.info = Some(i),
                Msg::Simulacao(s) => {
                    self.simulando = false;
                    self.simulacao = Some(s);
                }
                Msg::Progresso(p) => self.progresso.push(p),
                Msg::FimAplicacao(m) => {
                    self.aplicando = false;
                    self.resultado = Some(m);
                    self.selecionados.clear();
                    self.carregar_estados();
                    self.inicializacao = None;
                    self.debloat = None;
                }
                Msg::Inicializacao(r) => { self.inicializacao = Some(r); self.carregando_inicializacao = false; }
                Msg::Debloat(r) => { self.debloat = Some(r); self.carregando_debloat = false; }
                Msg::Aviso(m) => {
                    self.resultado = Some(m);
                    // Lista velha depois de desativar/remover engana: recarrega.
                    self.inicializacao = None;
                    self.debloat = None;
                }
            }
        }
    }
}

fn aplicar_tema(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 10.0);
    style.spacing.button_padding = Vec2::new(16.0, 9.0);
    let v = &mut style.visuals;
    v.dark_mode = true;
    v.panel_fill = FUNDO;
    v.window_fill = ELEVADO;
    v.extreme_bg_color = Color32::from_rgb(0x12, 0x16, 0x0F);
    v.faint_bg_color = CARTAO;
    v.override_text_color = Some(TEXTO);
    v.hyperlink_color = AMARELO;
    v.selection.bg_fill = Color32::from_rgb(0x3A, 0x32, 0x10);
    v.widgets.noninteractive.bg_fill = CARTAO;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDA);
    v.widgets.inactive.bg_fill = Color32::from_rgb(0x17, 0x1D, 0x12);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDA_FORTE);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXTO);
    v.widgets.hovered.bg_fill = CARTAO_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, AMARELO);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXTO);
    v.widgets.active.bg_fill = Color32::from_rgb(0x22, 0x2A, 0x18);
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, AMARELO);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.rounding = Rounding::same(10.0);
    }
    v.window_rounding = Rounding::same(16.0);
    ctx.set_style(style);
}

// ---------- Componentes ----------
fn etiqueta(ui: &mut egui::Ui, texto: &str, cor: Color32, fundo: Color32) {
    egui::Frame::default()
        .fill(fundo)
        .rounding(Rounding::same(999.0))
        .inner_margin(egui::Margin::symmetric(9.0, 3.0))
        .show(ui, |ui| {
            ui.label(RichText::new(texto).size(11.5).color(cor).strong());
        });
}

fn botao_principal(ui: &mut egui::Ui, texto: &str, habilitado: bool) -> egui::Response {
    let (fundo, cor) = if habilitado {
        (AMARELO, SOBRE_AMARELO)
    } else {
        (Color32::from_rgb(0x2A, 0x2F, 0x22), Color32::from_rgb(0x6B, 0x72, 0x60))
    };
    ui.add_enabled(
        habilitado,
        egui::Button::new(RichText::new(texto).size(14.0).color(cor).strong())
            .fill(fundo)
            .rounding(Rounding::same(10.0))
            .min_size(Vec2::new(0.0, 40.0)),
    )
}

fn botao_secundario(ui: &mut egui::Ui, texto: &str, habilitado: bool) -> egui::Response {
    ui.add_enabled(
        habilitado,
        egui::Button::new(RichText::new(texto).size(14.0).color(TEXTO))
            .fill(Color32::from_rgb(0x17, 0x1D, 0x12))
            .stroke(Stroke::new(1.0_f32, if habilitado { AMARELO } else { BORDA }))
            .rounding(Rounding::same(10.0))
            .min_size(Vec2::new(0.0, 40.0)),
    )
}

/// Interruptor desenhado: ligado = selecionado para aplicar.
fn interruptor(ui: &mut egui::Ui, ligado: bool, ja_aplicado: bool) -> egui::Response {
    let tamanho = Vec2::new(48.0, 28.0);
    let (rect, resp) = ui.allocate_exact_size(tamanho, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let trilho = if ligado {
            AMARELO
        } else if ja_aplicado {
            Color32::from_rgb(0x3F, 0x62, 0x12)
        } else {
            Color32::from_rgb(0x30, 0x38, 0x2A)
        };
        let circulo = if ligado {
            SOBRE_AMARELO
        } else if ja_aplicado {
            Color32::from_rgb(0xD9, 0xF9, 0x9D)
        } else {
            Color32::from_rgb(0xAE, 0xB4, 0x9E)
        };
        let painter = ui.painter();
        painter.rect_filled(rect, Rounding::same(999.0), trilho);
        let x = if ligado || ja_aplicado {
            rect.right() - 14.0
        } else {
            rect.left() + 14.0
        };
        painter.circle_filled(egui::pos2(x, rect.center().y), 10.0, circulo);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn logo_banana(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(34.0, 34.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(10.0), AMARELO);
    // Banana simples: arco grosso escuro.
    let centro = rect.center() + Vec2::new(0.0, -3.0);
    let pontos: Vec<egui::Pos2> = (0..=20)
        .map(|i| {
            let t = i as f32 / 20.0;
            let ang = std::f32::consts::PI * (0.15 + 0.95 * t);
            egui::pos2(centro.x + 10.0 * ang.cos(), centro.y + 10.0 * ang.sin())
        })
        .collect();
    painter.add(egui::Shape::line(pontos, Stroke::new(4.5_f32, SOBRE_AMARELO)));
}

impl App {
    fn cabecalho(&self, ui: &mut egui::Ui, titulo: &str, subtitulo: &str) {
        ui.label(RichText::new(titulo).size(25.0).strong().color(TEXTO));
        ui.label(RichText::new(subtitulo).size(14.0).color(TEXTO2));
        ui.add_space(14.0);
    }

    fn cartao_item(&mut self, ui: &mut egui::Ui, item: &'static Item) {
        let selecionado = self.selecionados.contains(item.id);
        let estado = self.estados.get(item.id).copied().flatten();
        let ja_aplicado = estado == Some(true);
        let borda = if selecionado { AMARELO } else { BORDA };
        egui::Frame::default()
            .fill(if selecionado { Color32::from_rgb(0x1B, 0x20, 0x13) } else { CARTAO })
            .stroke(Stroke::new(1.0_f32, borda))
            .rounding(Rounding::same(14.0))
            .inner_margin(egui::Margin::same(16.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width(ui.available_width() - 70.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(item.nome).size(15.5).strong().color(TEXTO));
                            match item.risco {
                                Risco::Seguro => etiqueta(ui, "risco baixo", VERDE, VERDE_FUNDO),
                                Risco::Moderado => etiqueta(ui, "risco médio", AMBAR, AMBAR_FUNDO),
                            }
                            if ja_aplicado {
                                etiqueta(ui, "aplicado", VERDE, VERDE_FUNDO);
                            }
                            if item.admin {
                                etiqueta(ui, "administrador", AMBAR, AMBAR_FUNDO);
                            }
                        });
                        ui.label(RichText::new(item.descricao).size(13.5).color(TEXTO2));
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(format!("Ganho: {}", item.ganho)).size(12.5).color(TEXTO3));
                            ui.label(RichText::new("•").size(12.5).color(TEXTO3));
                            ui.label(RichText::new(if item.acao.tem_desfazer() {
                                "pode desfazer"
                            } else {
                                "sem desfazer (com prévia)"
                            }).size(12.5).color(TEXTO3));
                            if item.reiniciar {
                                ui.label(RichText::new("• pode pedir reiniciar").size(12.5).color(TEXTO3));
                            }
                            if selecionado {
                                ui.label(RichText::new("• selecionado").size(12.5).color(AMARELO).strong());
                            }
                        });
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        if interruptor(ui, selecionado, ja_aplicado).clicked() {
                            if selecionado {
                                self.selecionados.remove(item.id);
                            } else {
                                self.selecionados.insert(item.id);
                            }
                            self.simulacao = None;
                        }
                    });
                });
                ui.horizontal(|ui| {
                    let expandido = self.expandidos.contains(item.id);
                    if ui.small_button(if expandido { "Esconder detalhes" } else { "O que muda exatamente?" }).clicked() {
                        if expandido {
                            self.expandidos.remove(item.id);
                        } else {
                            self.expandidos.insert(item.id);
                        }
                    }
                    if ja_aplicado && item.acao.tem_desfazer()
                        && ui.small_button("Desfazer este item").clicked()
                    {
                        self.desfazer_item(item.id);
                    }
                    if !self.estados_prontos {
                        ui.label(RichText::new("verificando estado…").size(12.0).color(TEXTO3));
                    } else if estado.is_none() {
                        ui.label(RichText::new("estado: ação pontual").size(12.0).color(TEXTO3));
                    }
                });
                if self.expandidos.contains(item.id) {
                    egui::Frame::default()
                        .fill(Color32::from_rgb(0x11, 0x16, 0x0E))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(egui::Margin::same(12.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(format!("Aviso: {}", item.aviso)).size(13.0).color(TEXTO2));
                            ui.label(RichText::new(
                                "Antes de aplicar, você confere na simulação cada valor que muda. \
                                 O estado anterior vai para o backup e dá para desfazer aqui ou na tela Backup.",
                            ).size(13.0).color(TEXTO2));
                        });
                }
            });
        ui.add_space(10.0);
    }

    fn tela_inicio(&mut self, ui: &mut egui::Ui) {
        self.cabecalho(ui, "Seu PC, sem complicação",
            "Escolha um conjunto pronto ou monte suas alterações. Nada muda antes da simulação.");
        // Estado do sistema
        let (so, mem, disco) = self.info.clone().unwrap_or_else(|| {
            ("Detectando…".into(), "…".into(), "…".into())
        });
        let aplicadas = self.estados.values().filter(|v| **v == Some(true)).count();
        let total = self.itens_compativeis().len();
        ui.horizontal(|ui| {
            for (rotulo, valor) in [
                ("Sistema", so.as_str()),
                ("Memória", mem.as_str()),
                ("Disco", disco.as_str()),
            ] {
                egui::Frame::default().fill(CARTAO).stroke(Stroke::new(1.0_f32, BORDA))
                    .rounding(Rounding::same(14.0)).inner_margin(egui::Margin::same(14.0))
                    .show(ui, |ui| {
                        ui.set_min_width(190.0);
                        ui.label(RichText::new(rotulo).size(12.0).color(TEXTO3).strong());
                        ui.label(RichText::new(valor).size(16.0).strong().color(TEXTO));
                    });
            }
            egui::Frame::default().fill(CARTAO).stroke(Stroke::new(1.0_f32, BORDA))
                .rounding(Rounding::same(14.0)).inner_margin(egui::Margin::same(14.0))
                .show(ui, |ui| {
                    ui.set_min_width(190.0);
                    ui.label(RichText::new("Otimizações ativas").size(12.0).color(TEXTO3).strong());
                    ui.label(RichText::new(if self.estados_prontos {
                        format!("{aplicadas} de {total} opções")
                    } else {
                        "verificando…".into()
                    }).size(16.0).strong().color(AMARELO));
                });
        });
        ui.add_space(20.0);
        ui.label(RichText::new("Conjuntos prontos").size(17.0).strong().color(TEXTO));
        ui.label(RichText::new("Só itens de risco baixo. Você confere um a um antes de aplicar.")
            .size(13.5).color(TEXTO2));
        ui.add_space(10.0);
        let presets: [(&str, &str, &str); 3] = [
            ("essencial", "Essencial — recomendado",
             "Melhorias seguras para o dia a dia: menos anúncio, menos ruído, barra limpa."),
            ("gamer", "Gamer",
             "Prioriza o jogo aberto: Modo de Jogo, sem gravação em segundo plano, mira 1:1."),
            ("privacidade", "Privacidade",
             "Reduz coleta de dados, rastreio e busca na web. Sem prometer anonimato total."),
        ];
        ui.horizontal_top(|ui| {
            for (nome, titulo, desc) in presets {
                let itens: Vec<&Item> = catalog::preset(nome).unwrap_or_default()
                    .into_iter().filter(|i| engine::compativel(i)).collect();
                egui::Frame::default().fill(CARTAO).stroke(Stroke::new(1.0_f32, BORDA))
                    .rounding(Rounding::same(16.0)).inner_margin(egui::Margin::same(16.0))
                    .show(ui, |ui| {
                        ui.set_width(268.0);
                        ui.label(RichText::new(titulo).size(16.0).strong().color(TEXTO));
                        ui.label(RichText::new(desc).size(13.5).color(TEXTO2));
                        ui.add_space(6.0);
                        ui.label(RichText::new(format!("{} alterações • risco baixo", itens.len()))
                            .size(12.5).color(TEXTO3));
                        ui.add_space(8.0);
                        if botao_principal(ui, "Ver e simular", true).clicked() {
                            self.selecionados = itens.iter().map(|i| i.id).collect();
                            self.tela = Tela::Otimizacoes;
                            self.simular_selecionados();
                        }
                    });
            }
        });
        ui.add_space(20.0);
        egui::Frame::default().fill(VERDE_FUNDO).stroke(Stroke::new(1.0_f32, BORDA))
            .rounding(Rounding::same(14.0)).inner_margin(egui::Margin::same(16.0))
            .show(ui, |ui| {
                ui.label(RichText::new("Como ele trabalha").size(15.0).strong().color(VERDE));
                ui.label(RichText::new(
                    "Tudo acontece no seu PC, sem conta e sem enviar dados. Antes de aplicar, \
                     o estado anterior de cada ajuste vai para o backup — e cada item pode ser desfeito. \
                     Nada de desativar antivírus, limpar registro ou prometer FPS milagroso.",
                ).size(13.5).color(TEXTO2));
            });
    }

    fn tela_otimizacoes(&mut self, ui: &mut egui::Ui) {
        self.cabecalho(ui, "Otimizações",
            "Ligue apenas o que fizer sentido para você. O interruptor só seleciona; você confere tudo na simulação.");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.busca)
                .hint_text("Buscar: jogo, privacidade, rede, mouse…")
                .desired_width(340.0));
            if !self.busca.is_empty() && ui.small_button("Limpar").clicked() {
                self.busca.clear();
            }
            ui.label(RichText::new(format!(
                "{} opções neste sistema • {} selecionadas",
                self.itens_compativeis().len(), self.selecionados.len()))
                .size(13.0).color(TEXTO3));
        });
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            let todas = self.categoria.is_none();
            if ui.selectable_label(todas, "Todas").clicked() {
                self.categoria = None;
            }
            for cat in catalog::categorias() {
                if self.itens_compativeis().iter().any(|i| i.categoria == cat)
                    && ui.selectable_label(self.categoria == Some(cat), cat).clicked()
                {
                    self.categoria = Some(cat);
                }
            }
        });
        ui.add_space(14.0);
        let busca = self.busca.to_lowercase();
        let mut categoria_atual = "";
        let ordem = catalog::categorias();
        let mut itens: Vec<&'static Item> = self.itens_compativeis().into_iter()
            .filter(|i| self.categoria.map(|c| i.categoria == c).unwrap_or(true))
            .filter(|i| busca.is_empty()
                || i.nome.to_lowercase().contains(&busca)
                || i.descricao.to_lowercase().contains(&busca)
                || i.categoria.to_lowercase().contains(&busca))
            .collect();
        itens.sort_by_key(|i| ordem.iter().position(|c| *c == i.categoria).unwrap_or(usize::MAX));
        if itens.is_empty() {
            ui.label(RichText::new(format!("Nada encontrado para “{}”. Tente “jogo”, “rede” ou “privacidade”.", self.busca))
                .size(14.0).color(TEXTO2));
        }
        for item in itens {
            if item.categoria != categoria_atual {
                categoria_atual = item.categoria;
                ui.add_space(8.0);
                ui.label(RichText::new(categoria_atual).size(17.0).strong().color(AMARELO));
                ui.add_space(6.0);
            }
            self.cartao_item(ui, item);
        }
    }

    fn tela_inicializacao(&mut self, ui: &mut egui::Ui) {
        self.cabecalho(ui, "Programas que abrem ao ligar",
            "Desligar aqui não desinstala nada. O programa continua no PC e abre quando você quiser. \
             É o maior ganho real de tempo de boot.");
        if self.inicializacao.is_none() {
            if !self.carregando_inicializacao {
                self.carregando_inicializacao = true;
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(Msg::Inicializacao(engine::inicializacao_listar()));
                });
            }
            ui.label(RichText::new("Carregando…").color(TEXTO2));
            return;
        }
        match self.inicializacao.clone().unwrap() {
            Err(e) => {
                ui.label(RichText::new(format!("Não consegui listar: {e}")).color(VERMELHO));
            }
            Ok(lista) if lista.is_empty() => {
                ui.label(RichText::new("Nenhum programa na inicialização do usuário. Boot limpo.")
                    .size(14.0).color(TEXTO2));
            }
            Ok(lista) => {
                ui.label(RichText::new(format!("{} programa(s) na inicialização", lista.len()))
                    .size(13.5).color(TEXTO3));
                ui.add_space(10.0);
                for (nome, detalhe) in lista {
                    egui::Frame::default().fill(CARTAO).stroke(Stroke::new(1.0_f32, BORDA))
                        .rounding(Rounding::same(14.0)).inner_margin(egui::Margin::same(14.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_max_width(ui.available_width() - 170.0);
                                    ui.label(RichText::new(&nome).size(15.0).strong().color(TEXTO));
                                    ui.label(RichText::new(&detalhe).size(12.0).color(TEXTO3));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if botao_secundario(ui, "Não iniciar com o PC", true).clicked() {
                                        let tx = self.tx.clone();
                                        let nome2 = nome.clone();
                                        std::thread::spawn(move || {
                                            let msg = engine::inicializacao_desativar(&nome2)
                                                .unwrap_or_else(|e| format!("Falhou: {e}"));
                                            let _ = tx.send(Msg::Aviso(msg));
                                        });
                                    }
                                });
                            });
                        });
                    ui.add_space(8.0);
                }
                ui.label(RichText::new(
                    "Desativou algo e quer voltar? O comando fica guardado no backup; \
                     peça para reativar pelo terminal: inicializacao ativar \"nome\".",
                ).size(12.5).color(TEXTO3));
            }
        }
    }

    fn tela_limpeza_apps(&mut self, ui: &mut egui::Ui) {
        self.cabecalho(ui, "Limpeza e aplicativos",
            "Primeiro a prévia mostra o tamanho. Nada é apagado sem você confirmar na simulação.");
        ui.label(RichText::new("Não limpamos o registro do Windows: isso não deixa o PC mais rápido e pode causar problema.")
            .size(13.0).color(AMBAR));
        ui.add_space(12.0);
        let limpeza: Vec<&'static Item> = self.itens_compativeis().into_iter()
            .filter(|i| i.categoria == "Limpeza e espaço" || i.id.contains("limpeza") || i.id.contains("journal") || i.id.contains("flatpak"))
            .collect();
        for item in limpeza {
            self.cartao_item(ui, item);
        }
        if engine::sistema_atual() == catalog::Sistema::Windows {
            ui.add_space(14.0);
            ui.label(RichText::new("Apps pré-instalados removíveis (debloat)").size(17.0).strong().color(AMARELO));
            ui.label(RichText::new("Remover é risco médio: para voltar, só reinstalando pela Microsoft Store. Um a um, sem lista cega.")
                .size(13.5).color(TEXTO2));
            ui.add_space(10.0);
            if self.debloat.is_none() {
                if !self.carregando_debloat {
                    self.carregando_debloat = true;
                    let tx = self.tx.clone();
                    std::thread::spawn(move || {
                        let _ = tx.send(Msg::Debloat(engine::debloat_instalados()));
                    });
                }
                ui.label(RichText::new("Procurando apps instalados…").color(TEXTO2));
                return;
            }
            match self.debloat.clone().unwrap() {
                Err(e) => { ui.label(RichText::new(format!("Não consegui listar: {e}")).color(VERMELHO)); }
                Ok(lista) if lista.is_empty() => {
                    ui.label(RichText::new("Nenhum app da lista segura está instalado. PC já limpo nesse ponto.")
                        .size(14.0).color(TEXTO2));
                }
                Ok(lista) => {
                    for (pacote, nome) in lista {
                        egui::Frame::default().fill(CARTAO).stroke(Stroke::new(1.0_f32, BORDA))
                            .rounding(Rounding::same(14.0)).inner_margin(egui::Margin::same(14.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(RichText::new(nome).size(15.0).strong().color(TEXTO));
                                        ui.label(RichText::new(pacote).size(12.0).color(TEXTO3));
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if self.confirmar_remover == Some(pacote) {
                                            if botao_principal(ui, "Remover de verdade", true).clicked() {
                                                self.confirmar_remover = None;
                                                let tx = self.tx.clone();
                                                std::thread::spawn(move || {
                                                    let msg = engine::debloat_remover(pacote)
                                                        .unwrap_or_else(|e| format!("Falhou: {e}"));
                                                    let _ = tx.send(Msg::Aviso(msg));
                                                });
                                            }
                                            if ui.small_button("Cancelar").clicked() {
                                                self.confirmar_remover = None;
                                            }
                                        } else if botao_secundario(ui, "Remover", true).clicked() {
                                            self.confirmar_remover = Some(pacote);
                                        }
                                    });
                                });
                            });
                        ui.add_space(8.0);
                    }
                }
            }
        }
    }

    fn tela_backup(&mut self, ui: &mut egui::Ui) {
        self.cabecalho(ui, "Backup e desfazer",
            "Cada aplicação guarda o estado anterior antes de mudar qualquer coisa.");
        let store = backup::load();
        egui::Frame::default().fill(CARTAO).stroke(Stroke::new(1.0_f32, BORDA))
            .rounding(Rounding::same(14.0)).inner_margin(egui::Margin::same(16.0))
            .show(ui, |ui| {
                ui.label(RichText::new(format!("Arquivo de backup: {}", backup::backup_path().display()))
                    .size(13.0).color(TEXTO2));
                ui.label(RichText::new(if store.is_empty() {
                    "Vazio: nenhuma alteração aplicada por este programa ainda.".to_string()
                } else {
                    format!("{} registro(s) guardado(s) para desfazer.", store.len())
                }).size(14.0).color(TEXTO));
            });
        ui.add_space(14.0);
        if !store.is_empty() {
            if self.confirmar_desfazer_tudo {
                ui.label(RichText::new("Voltar tudo ao estado anterior ao BananaOptimizer?")
                    .size(14.0).color(AMBAR).strong());
                ui.horizontal(|ui| {
                    if botao_principal(ui, "Sim, desfazer tudo", true).clicked() {
                        self.confirmar_desfazer_tudo = false;
                        self.aplicando = true;
                        self.progresso = vec!["Desfazendo tudo…".into()];
                        let tx = self.tx.clone();
                        std::thread::spawn(move || {
                            let mut n = 0;
                            let mut falhas = 0;
                            for item in catalog::CATALOGO.iter()
                                .filter(|i| engine::compativel(i) && engine::tem_backup(i))
                            {
                                match engine::desfazer(item) {
                                    Ok(_) => n += 1,
                                    Err(_) => falhas += 1,
                                }
                            }
                            let _ = tx.send(Msg::FimAplicacao(if falhas == 0 {
                                format!("Desfazer concluído: {n} item(ns) voltaram ao estado anterior.")
                            } else {
                                format!("Desfazer parcial: {n} item(ns) voltaram, {falhas} falharam (o backup deles continua guardado).")
                            }));
                        });
                    }
                    if ui.small_button("Cancelar").clicked() {
                        self.confirmar_desfazer_tudo = false;
                    }
                });
            } else if botao_secundario(ui, "Desfazer tudo", true).clicked() {
                self.confirmar_desfazer_tudo = true;
            }
            ui.add_space(16.0);
            ui.label(RichText::new("Registros guardados").size(16.0).strong().color(TEXTO));
            ui.add_space(6.0);
            for (chave, valor) in &store {
                ui.label(RichText::new(format!("{chave} = {valor}")).size(12.0).color(TEXTO3).monospace());
            }
        }
    }

    fn tela_sobre(&mut self, ui: &mut egui::Ui) {
        self.cabecalho(ui, "Sobre e limites",
            "O que o BananaOptimizer faz — e o que ele se recusa a fazer.");
        ui.label(RichText::new(format!("Versão {} • leve, portátil, sem instalador, sem conta, sem telemetria.",
            env!("CARGO_PKG_VERSION"))).size(14.0).color(TEXTO2));
        ui.add_space(14.0);
        ui.label(RichText::new("O que não fazemos, e por quê").size(17.0).strong().color(VERMELHO));
        ui.add_space(8.0);
        for (mito, motivo) in catalog::NAO_FAZ {
            egui::Frame::default().fill(CARTAO).stroke(Stroke::new(1.0_f32, BORDA))
                .rounding(Rounding::same(14.0)).inner_margin(egui::Margin::same(14.0))
                .show(ui, |ui| {
                    ui.label(RichText::new(*mito).size(15.0).strong().color(TEXTO));
                    ui.label(RichText::new(*motivo).size(13.5).color(TEXTO2));
                });
            ui.add_space(8.0);
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tratar_mensagens();
        if self.aplicando || self.simulando || !self.estados_prontos {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }

        // Barra superior
        egui::TopBottomPanel::top("topo").exact_height(58.0)
            .frame(egui::Frame::default().fill(BARRA).inner_margin(egui::Margin::symmetric(16.0, 10.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    logo_banana(ui);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("BananaOptimizer").size(16.0).strong().color(TEXTO));
                        ui.label(RichText::new(format!("v{} • leve, portátil, reversível", env!("CARGO_PKG_VERSION")))
                            .size(11.5).color(TEXTO3));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let tem_backup = !backup::load().is_empty();
                        etiqueta(ui,
                            if tem_backup { "backup ativo" } else { "nenhum backup ainda" },
                            if tem_backup { VERDE } else { AMBAR },
                            if tem_backup { VERDE_FUNDO } else { AMBAR_FUNDO });
                        if self.eh_admin {
                            etiqueta(ui, "administrador", AMARELO, Color32::from_rgb(0x2A, 0x24, 0x10));
                        }
                    });
                });
            });

        // Rodapé de ações
        egui::TopBottomPanel::bottom("rodape").exact_height(68.0)
            .frame(egui::Frame::default().fill(BARRA).inner_margin(egui::Margin::symmetric(16.0, 12.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let texto = if self.aplicando {
                        "Aplicando…".to_string()
                    } else if self.simulando {
                        "Simulando… nada foi alterado ainda".to_string()
                    } else if self.selecionados.is_empty() {
                        "Nenhuma alteração selecionada".to_string()
                    } else {
                        let reiniciar = self.selecionados.iter()
                            .filter(|id| catalog::buscar(id).map(|i| i.reiniciar).unwrap_or(false))
                            .count();
                        format!("{} alteração(ões) selecionada(s){}",
                            self.selecionados.len(),
                            if reiniciar > 0 { format!(" • {reiniciar} pode(m) pedir reiniciar") } else { String::new() })
                    };
                    ui.label(RichText::new(texto).size(13.5).color(TEXTO2));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let pode = !self.selecionados.is_empty() && !self.aplicando && !self.simulando;
                        if botao_principal(ui, "Simular alterações", pode).clicked() {
                            self.simular_selecionados();
                        }
                        if botao_secundario(ui, "Limpar seleção", pode).clicked() {
                            self.selecionados.clear();
                            self.simulacao = None;
                        }
                    });
                });
            });

        // Barra lateral
        egui::SidePanel::left("lateral").exact_width(232.0).resizable(false)
            .frame(egui::Frame::default().fill(LATERAL).inner_margin(egui::Margin::same(12.0)))
            .show(ctx, |ui| {
                let itens: [(Tela, &str); 6] = [
                    (Tela::Inicio, "Início"),
                    (Tela::Otimizacoes, "Otimizações"),
                    (Tela::Inicializacao, "Inicialização"),
                    (Tela::LimpezaApps, "Limpeza e apps"),
                    (Tela::Backup, "Backup e desfazer"),
                    (Tela::Sobre, "Sobre e limites"),
                ];
                for (tela, nome) in itens {
                    let ativo = self.tela == tela;
                    let resp = egui::Frame::default()
                        .fill(if ativo { Color32::from_rgb(0x1C, 0x21, 0x15) } else { Color32::TRANSPARENT })
                        .rounding(Rounding::same(10.0))
                        .inner_margin(egui::Margin::symmetric(12.0, 10.0))
                        .show(ui, |ui| {
                            ui.set_min_width(184.0);
                            ui.horizontal(|ui| {
                                let (rect, _) = ui.allocate_exact_size(Vec2::new(4.0, 18.0), egui::Sense::hover());
                                if ativo {
                                    ui.painter().rect_filled(rect, Rounding::same(2.0), AMARELO);
                                }
                                ui.label(RichText::new(nome).size(14.5)
                                    .color(if ativo { Color32::from_rgb(0xFF, 0xF8, 0xD6) } else { TEXTO2 })
                                    .strong());
                            });
                        })
                        .response
                        .interact(egui::Sense::click())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if resp.clicked() {
                        self.tela = tela;
                    }
                    ui.add_space(4.0);
                }
                ui.add_space(18.0);
                egui::Frame::default().fill(Color32::from_rgb(0x14, 0x19, 0x10))
                    .stroke(Stroke::new(1.0_f32, BORDA)).rounding(Rounding::same(12.0))
                    .inner_margin(egui::Margin::same(12.0))
                    .show(ui, |ui| {
                        ui.label(RichText::new("Tudo acontece no seu PC").size(13.0).strong().color(TEXTO));
                        ui.label(RichText::new("Sem conta e sem enviar seus dados.").size(12.0).color(TEXTO3));
                    });
            });

        // Área principal
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(FUNDO).inner_margin(egui::Margin::same(26.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.set_max_width(920.0);
                    match self.tela {
                        Tela::Inicio => self.tela_inicio(ui),
                        Tela::Otimizacoes => self.tela_otimizacoes(ui),
                        Tela::Inicializacao => self.tela_inicializacao(ui),
                        Tela::LimpezaApps => self.tela_limpeza_apps(ui),
                        Tela::Backup => self.tela_backup(ui),
                        Tela::Sobre => self.tela_sobre(ui),
                    }
                });
            });

        // Janela de simulação
        if let Some(simulacao) = self.simulacao.clone() {
            let mut fechar = false;
            let mut aplicar = false;
            egui::Window::new("Confira antes de aplicar")
                .collapsible(false)
                .resizable(false)
                .default_width(640.0)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(RichText::new("Isto é só uma simulação. Nada foi alterado ainda.")
                        .size(14.0).color(AMARELO).strong());
                    ui.label(RichText::new(format!(
                        "{} alteração(ões). O backup do estado anterior é criado antes de aplicar.",
                        simulacao.len())).size(13.5).color(TEXTO2));
                    ui.add_space(10.0);
                    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        for (id, linhas) in &simulacao {
                            if let Some(item) = catalog::buscar(id) {
                                ui.label(RichText::new(item.nome).size(14.5).strong().color(TEXTO));
                                ui.label(RichText::new(format!("{} • ganho: {}", item.risco.rotulo(), item.ganho))
                                    .size(12.5).color(TEXTO3));
                                for linha in linhas {
                                    ui.label(RichText::new(linha).size(12.0).color(TEXTO2).monospace());
                                }
                                ui.add_space(10.0);
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        if botao_principal(ui, "Aplicar agora", true).clicked() {
                            aplicar = true;
                        }
                        if botao_secundario(ui, "Voltar e ajustar", true).clicked() {
                            fechar = true;
                        }
                    });
                });
            if fechar {
                self.simulacao = None;
            }
            if aplicar {
                self.aplicar_selecionados();
            }
        }

        // Progresso
        if self.aplicando {
            egui::Window::new("Aplicando alterações")
                .collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.spinner();
                    for linha in self.progresso.iter().rev().take(8).rev() {
                        ui.label(RichText::new(linha).size(13.5).color(TEXTO2));
                    }
                });
        }

        // Resultado
        if let Some(resultado) = self.resultado.clone() {
            let mut fechar = false;
            egui::Window::new("Resultado")
                .collapsible(false).resizable(false)
                .default_width(560.0)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(RichText::new(&resultado).size(14.5).color(TEXTO));
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if botao_principal(ui, "Concluir", true).clicked() {
                            fechar = true;
                        }
                        if botao_secundario(ui, "Ver backup e desfazer", true).clicked() {
                            self.tela = Tela::Backup;
                            fechar = true;
                        }
                    });
                });
            if fechar {
                self.resultado = None;
            }
        }
    }
}

pub fn run() -> i32 {
    #[cfg(windows)]
    esconder_console();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([960.0, 640.0])
            .with_title("BananaOptimizer"),
        ..Default::default()
    };
    match eframe::run_native(
        "BananaOptimizer",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    ) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("Não consegui abrir a interface gráfica: {e}");
            eprintln!("Use pelo terminal: bananaoptimizer ajuda");
            1
        }
    }
}

/// Ao abrir com dois cliques, some com a janela preta do terminal atrás.
#[cfg(windows)]
fn esconder_console() {
    use windows_sys::Win32::System::Console::GetConsoleWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
    unsafe {
        let janela = GetConsoleWindow();
        if !janela.is_null() {
            ShowWindow(janela, SW_HIDE);
        }
    }
}
