//! Interface gráfica (egui/eframe, glow) v3.4.1.
//! Identidade: a mesma do site — terminal limpo em grafite quente, amarelo
//! banana como único acento, superfícies em camadas e cantos bem
//! arredondados, no espírito de um app de desktop bem acabado. Motivo:
//! arco crescente geométrico (logo, spinner, seleção).
//! Organização estilo utilitário pós-formatação: Início (presets),
//! Instaladores, Ajustes, Configuração, Atualizações, Correções,
//! Backup e Sobre — com terminal ao vivo mostrando cada comando real.
//! Abre no MODO SIMPLES (padrão, para pessoa leiga): três ações grandes
//! em linguagem comum — limpar lixo, otimização básica, PC lento — e
//! prévia antes de qualquer mudança. O modo avançado (um toque no topo)
//! mostra as 8 telas, busca, terminal e todos os presets/ajustes.
//! Regra de ouro: interruptor só SELECIONA. Nada muda antes da simulação
//! conferida; aplicar usa a seleção congelada na simulação.

use crate::backup;
use crate::catalog::{self, Item, Risco, Sistema};
use crate::engine::{self, Evento};
use eframe::egui;
use egui::{Color32, RichText, Rounding, Stroke, Vec2};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::Instant;

// ---------- Paleta grafite quente + banana ----------
const FUNDO: Color32 = Color32::from_rgb(0x16, 0x15, 0x13);
const LATERAL: Color32 = Color32::from_rgb(0x1C, 0x1A, 0x17);
const SUPERFICIE: Color32 = Color32::from_rgb(0x21, 0x1F, 0x1C);
const ELEVADO: Color32 = Color32::from_rgb(0x2B, 0x28, 0x23);
const BORDA: Color32 = Color32::from_rgb(0x35, 0x31, 0x2B);
const BORDA_FORTE: Color32 = Color32::from_rgb(0x47, 0x42, 0x38);
const TEXTO: Color32 = Color32::from_rgb(0xF2, 0xEF, 0xE9);
const TEXTO2: Color32 = Color32::from_rgb(0xB8, 0xB2, 0xA7);
const MUTED: Color32 = Color32::from_rgb(0x8A, 0x85, 0x7B);
const ACENTO: Color32 = Color32::from_rgb(0xEB, 0xC3, 0x3F);
const ACENTO_FUNDO: Color32 = Color32::from_rgb(0x2A, 0x24, 0x12);
const SOBRE_ACENTO: Color32 = Color32::from_rgb(0x1A, 0x16, 0x08);
const SUCESSO: Color32 = Color32::from_rgb(0x6F, 0xCF, 0x97);
const AVISO: Color32 = Color32::from_rgb(0xE8, 0x93, 0x3A);
const ERRO: Color32 = Color32::from_rgb(0xF0, 0x71, 0x67);
const INFO: Color32 = Color32::from_rgb(0x8F, 0xA3, 0xBF);
const TERM_FUNDO: Color32 = Color32::from_rgb(0x0C, 0x0B, 0x0A);
const TERM_TEXTO: Color32 = Color32::from_rgb(0xD8, 0xD2, 0xC4);
const TERM_DIM: Color32 = Color32::from_rgb(0x7D, 0x78, 0x6E);
// Raios aninhados: janela > cartão > controle, sem pill decorativa.
const RAIO_CARTAO: f32 = 12.0;
const RAIO_CONTROLE: f32 = 8.0;
const RAIO_JANELA: f32 = 14.0;

#[derive(PartialEq, Clone, Copy)]
enum Tela {
    Inicio,
    Instaladores,
    Ajustes,
    Configuracao,
    Atualizacoes,
    Correcoes,
    Backup,
    Sobre,
}

const TELAS: [(Tela, &str, &str); 8] = [
    (Tela::Inicio, "Início", "In"),
    (Tela::Instaladores, "Instaladores", "Is"),
    (Tela::Ajustes, "Ajustes", "Aj"),
    (Tela::Configuracao, "Configuração", "Cf"),
    (Tela::Atualizacoes, "Atualizações", "At"),
    (Tela::Correcoes, "Correções", "Co"),
    (Tela::Backup, "Backup e desfazer", "Bk"),
    (Tela::Sobre, "Sobre e limites", "So"),
];

struct LinhaTerm {
    tag: &'static str,
    tempo: String,
    texto: String,
}

#[derive(Clone)]
struct Progresso {
    titulo: String,
    total: usize,
    feitos: usize,
    ok: usize,
    falhas: usize,
    atual: String,
}

struct Simulacao {
    /// Seleção congelada: aplicar usa exatamente este vetor ordenado.
    ids: Vec<&'static str>,
    linhas: Vec<(&'static str, Vec<String>)>,
    preset: Option<&'static str>,
    ja_ativas: Vec<&'static str>,
    avisos: Vec<String>,
}

enum Msg {
    Estados(HashMap<&'static str, Option<bool>>),
    Info((String, String, String, String)),
    Admin(bool),
    Simulacao(Simulacao),
    Term(&'static str, String),
    Progresso(Progresso),
    /// fim de escrita: mensagem, recarregar estados?, recarregar listas?
    Fim(String, bool, bool),
    Inicializacao(Result<Vec<(String, String)>, String>),
    Debloat(Result<Vec<(&'static str, &'static str)>, String>),
    Winget(bool, HashSet<String>),
    Flatpak(bool, HashSet<String>),
}

pub struct App {
    /// true = modo simples (padrão): pouca informação por tela.
    modo_simples: bool,
    tela: Tela,
    busca: String,
    categoria: Option<&'static str>,
    selecionados: HashSet<&'static str>,
    expandidos: HashSet<&'static str>,
    estados: HashMap<&'static str, Option<bool>>,
    estados_prontos: bool,
    info: Option<(String, String, String, String)>,
    simulacao: Option<Simulacao>,
    simulando: bool,
    /// Um único trabalhador sequencial para escritas no backup/sistema.
    ocupado: bool,
    progresso: Option<Progresso>,
    cancelar: Arc<AtomicBool>,
    resultado: Option<String>,
    inicializacao: Option<Result<Vec<(String, String)>, String>>,
    debloat: Option<Result<Vec<(&'static str, &'static str)>, String>>,
    confirmar_remover: Option<&'static str>,
    confirmar_desfazer_tudo: bool,
    confirmar_instalar: bool,
    eh_admin: Option<bool>,
    carregando_inicializacao: bool,
    carregando_debloat: bool,
    // caches (nada de reler disco/alocar por frame)
    compativeis: Vec<&'static Item>,
    busca_texto: HashMap<&'static str, String>,
    backup_cache: backup::Store,
    // terminal
    terminal: Vec<LinhaTerm>,
    terminal_aberto: bool,
    inicio: Instant,
    // abas Windows/Linux (Ajustes e Instaladores): a aba do outro
    // sistema é só leitura, selecionar/aplicar só na do sistema atual
    aba_ajustes: Sistema,
    aba_instaladores: Sistema,
    // instaladores
    inst_sel: HashSet<&'static str>,
    inst_sel_linux: HashSet<&'static str>,
    inst_confirmar: Vec<&'static str>,
    winget: Option<(bool, HashSet<String>)>,
    winget_carregando: bool,
    flatpak: Option<(bool, HashSet<String>)>,
    flatpak_carregando: bool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    ctx: egui::Context,
}

/// Envia e acorda a UI: sem isso a tela fica em "Carregando…" até o mouse mexer.
fn enviar(tx: &Sender<Msg>, ctx: &egui::Context, msg: Msg) {
    let _ = tx.send(msg);
    ctx.request_repaint();
}

fn tag_evento(ev: Evento) -> (&'static str, String) {
    match ev {
        Evento::Comando { programa, args } => {
            let mut linha = programa;
            for a in &args {
                linha.push(' ');
                if a.contains(' ') {
                    linha.push_str(&format!("\"{a}\""));
                } else {
                    linha.push_str(a);
                }
            }
            ("CMD", linha)
        }
        Evento::Saida { texto, erro } => (if erro { "ERRO" } else { "OK" }, texto),
        Evento::Linha { texto } => ("OK", texto),
    }
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        aplicar_tema(&cc.egui_ctx);
        let (tx, rx) = channel();
        let compativeis: Vec<&'static Item> = catalog::CATALOGO
            .iter()
            .filter(|i| engine::compativel(i))
            .collect();
        let busca_texto = catalog::CATALOGO
            .iter()
            .map(|i| {
                (
                    i.id,
                    format!("{} {} {} {}", i.id, i.nome, i.descricao, i.categoria).to_lowercase(),
                )
            })
            .collect();
        let mut app = App {
            modo_simples: true,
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
            ocupado: false,
            progresso: None,
            cancelar: Arc::new(AtomicBool::new(false)),
            resultado: None,
            inicializacao: None,
            debloat: None,
            confirmar_remover: None,
            confirmar_desfazer_tudo: false,
            confirmar_instalar: false,
            eh_admin: None,
            carregando_inicializacao: false,
            carregando_debloat: false,
            compativeis,
            busca_texto,
            backup_cache: backup::load(),
            terminal: Vec::new(),
            terminal_aberto: false,
            inicio: Instant::now(),
            aba_ajustes: engine::sistema_atual(),
            aba_instaladores: engine::sistema_atual(),
            inst_sel: HashSet::new(),
            inst_sel_linux: HashSet::new(),
            inst_confirmar: Vec::new(),
            winget: None,
            winget_carregando: false,
            flatpak: None,
            flatpak_carregando: false,
            tx,
            rx,
            ctx: cc.egui_ctx.clone(),
        };
        app.carregar_estados();
        let (tx, ctx) = (app.tx.clone(), app.ctx.clone());
        std::thread::spawn(move || {
            enviar(&tx, &ctx, Msg::Info(engine::info_sistema()));
            enviar(&tx, &ctx, Msg::Admin(engine::eh_admin()));
        });
        app
    }

    fn log(&mut self, tag: &'static str, texto: String) {
        let seg = self.inicio.elapsed().as_secs();
        self.terminal.push(LinhaTerm {
            tag,
            tempo: format!("{:02}:{:02}", seg / 60, seg % 60),
            texto,
        });
        if self.terminal.len() > 1000 {
            let excesso = self.terminal.len() - 1000;
            self.terminal.drain(..excesso);
        }
    }

    fn carregar_estados(&mut self) {
        self.estados_prontos = false;
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        let ids: Vec<&'static Item> = self.compativeis.clone();
        std::thread::spawn(move || {
            // Em paralelo: cada estado é um subprocesso de leitura.
            let mapa = engine::aplicados_lote(&ids);
            enviar(&tx, &ctx, Msg::Estados(mapa));
        });
    }

    fn simular_ids(
        &mut self,
        mut ids: Vec<&'static str>,
        preset: Option<&'static str>,
        ja_ativas: Vec<&'static str>,
        avisos: Vec<String>,
    ) {
        if ids.is_empty() || self.simulando || self.ocupado {
            return;
        }
        ids.sort_unstable();
        ids.dedup();
        self.simulando = true;
        if !self.modo_simples { self.terminal_aberto = true; }
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let mut linhas = Vec::new();
            for id in &ids {
                if let Some(item) = catalog::buscar(id) {
                    linhas.push((*id, engine::simular(item)));
                }
            }
            enviar(
                &tx,
                &ctx,
                Msg::Simulacao(Simulacao { ids, linhas, preset, ja_ativas, avisos }),
            );
        });
    }

    fn simular_selecionados(&mut self) {
        let ids: Vec<&'static str> = self.selecionados.iter().copied().collect();
        self.simular_ids(ids, None, Vec::new(), Vec::new());
    }

    /// No modo simples só três telas aparecem; o resto é do avançado.
    fn tela_visivel(&self, tela: Tela) -> bool {
        !self.modo_simples
            || matches!(tela, Tela::Inicio | Tela::Backup | Tela::Sobre)
    }

    fn nome_tela(&self, tela: Tela, nome: &'static str) -> &'static str {
        if self.modo_simples {
            match tela {
                Tela::Backup => "Desfazer alterações",
                Tela::Sobre => "Sobre",
                _ => nome,
            }
        } else {
            nome
        }
    }

    /// Limpeza básica do modo simples: só cache/temporário seguro, sem
    /// administrador e sem Lixeira. Sempre passa pela prévia (simulação)
    /// com tamanho antes de apagar qualquer arquivo.
    fn limpar_lixo_simples(&mut self) {
        let ids: Vec<&'static str> = [
            "limpeza-temporarios",
            "limpeza-miniaturas",
            "limpeza-crashdumps",
            "linux-limpeza-cache",
            "linux-limpeza-miniaturas",
            "linux-limpeza-shader",
        ]
        .into_iter()
        .filter(|id| {
            catalog::buscar(id).map(|i| engine::compativel(i)).unwrap_or(false)
        })
        .collect();
        if ids.is_empty() {
            self.resultado = Some(
                "Não achei pastas de lixo seguras para limpar neste sistema.".into(),
            );
            return;
        }
        self.selecionados = ids.iter().copied().collect();
        self.simular_ids(ids, None, Vec::new(), Vec::new());
    }

    /// Abre preset: núcleo pendente pré-marcado, já-ativas fora da seleção
    /// (rotuladas), extras moderados só opt-in na simulação.
    fn abrir_preset(&mut self, def: &'static catalog::Preset) {
        let mut pendentes = Vec::new();
        let mut ja_ativas = Vec::new();
        for id in def.nucleo {
            if let Some(item) = catalog::buscar(id) {
                if !engine::compativel(item) {
                    continue;
                }
                if self.estados.get(id).copied().flatten() == Some(true) {
                    ja_ativas.push(*id);
                } else {
                    pendentes.push(*id);
                }
            }
        }
        let mut avisos = Vec::new();
        let ativo = |id: &str| self.estados.get(id).copied().flatten() == Some(true);
        if def.id == "notebook" && ativo("plano-alto-desempenho") {
            avisos.push(
                "Conflito: o plano Alto Desempenho está ativo e gasta mais bateria. \
                 Este preset não mexe nele — desfaça em Ajustes se quiser o plano anterior."
                    .to_string(),
            );
        }
        if def.id == "privacidade" && ativo("area-transferencia") {
            avisos.push(
                "Conflito: o histórico da área de transferência (Win+V) está ligado e guarda \
                 o que você copia. Este preset não desliga — desfaça em Ajustes se quiser."
                    .to_string(),
            );
        }
        self.selecionados = pendentes.iter().copied().collect();
        if pendentes.is_empty() {
            self.resultado = Some(format!(
                "Preset {}: tudo do núcleo já está ativo neste sistema. Nada para aplicar.",
                def.nome
            ));
            return;
        }
        self.simular_ids(pendentes, Some(def.id), ja_ativas, avisos);
    }

    /// Reabre elevado e fecha esta instância. Erro vira resultado
    /// visível, nunca silêncio.
    fn reabrir_admin(&mut self, ctx: &egui::Context) {
        match engine::reabrir_como_admin() {
            Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(e) => self.resultado = Some(e),
        }
    }

    fn aplicar_ids(&mut self, ids: Vec<&'static str>) {
        if self.ocupado || ids.is_empty() {
            return;
        }
        self.ocupado = true;
        self.simulacao = None;
        if !self.modo_simples { self.terminal_aberto = true; }
        self.cancelar.store(false, Ordering::SeqCst);
        let windows = engine::sistema_atual() == Sistema::Windows;
        // Ponto de restauração é bônus, não item: fora do total e da
        // contagem de falhas (sem elevação ele sempre "falhava" e
        // inflava o número que a pessoa via).
        let total = ids.len();
        self.progresso = Some(Progresso {
            titulo: "Aplicando alterações".into(),
            total,
            feitos: 0,
            ok: 0,
            falhas: 0,
            atual: "preparando backup…".into(),
        });
        let (tx, ctx, cancelar) = (self.tx.clone(), self.ctx.clone(), self.cancelar.clone());
        std::thread::spawn(move || {
            let mut prog = Progresso {
                titulo: "Aplicando alterações".into(),
                total,
                feitos: 0,
                ok: 0,
                falhas: 0,
                atual: String::new(),
            };
            if windows && engine::eh_admin() {
                prog.atual = "ponto de restauração".into();
                enviar(&tx, &ctx, Msg::Progresso(prog.clone()));
                let (tx2, ctx2) = (tx.clone(), ctx.clone());
                let mut cb = move |ev: Evento| {
                    let (tag, texto) = tag_evento(ev);
                    enviar(&tx2, &ctx2, Msg::Term(tag, texto));
                };
                match engine::criar_ponto_restauracao_com_eventos(&mut cb) {
                    Ok(m) => enviar(&tx, &ctx, Msg::Term("OK", m)),
                    Err(_) => enviar(&tx, &ctx, Msg::Term("AVISO",
                        "ponto de restauração não criado (proteção do sistema desligada?); \
                         o backup por item continua valendo".into())),
                }
                enviar(&tx, &ctx, Msg::Progresso(prog.clone()));
            } else if windows {
                enviar(&tx, &ctx, Msg::Term("AVISO",
                    "sem elevação: ponto de restauração pulado; o backup por item \
                     continua valendo".into()));
            }
            let mut cancelado = false;
            for id in &ids {
                if cancelar.load(Ordering::SeqCst) {
                    cancelado = true;
                    enviar(&tx, &ctx, Msg::Term("FIM",
                        "cancelado por você: itens seguintes não foram aplicados".into()));
                    break;
                }
                let Some(item) = catalog::buscar(id) else { continue };
                prog.atual = item.nome.to_string();
                enviar(&tx, &ctx, Msg::Progresso(prog.clone()));
                enviar(&tx, &ctx, Msg::Term("CMD", format!("aplicando: {}", item.nome)));
                let comeco = Instant::now();
                let (tx2, ctx2) = (tx.clone(), ctx.clone());
                let mut cb = move |ev: Evento| {
                    let (tag, texto) = tag_evento(ev);
                    enviar(&tx2, &ctx2, Msg::Term(tag, texto));
                };
                match engine::aplicar_com_eventos(item, &mut cb) {
                    Ok(feito) => {
                        prog.ok += 1;
                        for linha in feito {
                            enviar(&tx, &ctx, Msg::Term("OK", linha));
                        }
                        enviar(&tx, &ctx, Msg::Term("OK", format!(
                            "{} aplicado em {:.1}s", item.nome, comeco.elapsed().as_secs_f32())));
                    }
                    Err(e) => {
                        prog.falhas += 1;
                        enviar(&tx, &ctx, Msg::Term("ERRO", format!(
                            "{} falhou: {e}. Próximo passo: {}",
                            item.nome,
                            if item.admin {
                                "feche e abra o BananaOptimizer como administrador e tente de novo"
                            } else {
                                "confira o aviso do item em Ajustes; o backup do que já foi aplicado continua valendo"
                            })));
                    }
                }
                prog.feitos += 1;
                enviar(&tx, &ctx, Msg::Progresso(prog.clone()));
            }
            enviar(&tx, &ctx, Msg::Term("FIM", format!(
                "aplicação encerrada: {} ok, {} falha(s){}",
                prog.ok, prog.falhas, if cancelado { ", cancelada no meio" } else { "" })));
            enviar(&tx, &ctx, Msg::Fim(
                format!(
                    "Pronto: {} item(ns) aplicado(s), {} falha(s). Backup em {}. \
                     A seleção foi mantida; limpe quando quiser.",
                    prog.ok, prog.falhas, backup::backup_path().display()),
                true, false));
        });
    }

    fn desfazer_ids(&mut self, ids: Vec<&'static str>, titulo: &str) {
        if self.ocupado || ids.is_empty() {
            return;
        }
        self.ocupado = true;
        self.terminal_aberto = true;
        self.cancelar.store(false, Ordering::SeqCst);
        let total = ids.len();
        self.progresso = Some(Progresso {
            titulo: titulo.into(), total, feitos: 0, ok: 0, falhas: 0,
            atual: "preparando…".into(),
        });
        let (tx, ctx, cancelar) = (self.tx.clone(), self.ctx.clone(), self.cancelar.clone());
        let titulo = titulo.to_string();
        std::thread::spawn(move || {
            let mut prog = Progresso {
                titulo, total, feitos: 0, ok: 0, falhas: 0, atual: String::new(),
            };
            for id in &ids {
                if cancelar.load(Ordering::SeqCst) {
                    enviar(&tx, &ctx, Msg::Term("FIM", "desfazer cancelado por você".into()));
                    break;
                }
                let Some(item) = catalog::buscar(id) else { continue };
                prog.atual = item.nome.to_string();
                enviar(&tx, &ctx, Msg::Progresso(prog.clone()));
                enviar(&tx, &ctx, Msg::Term("CMD", format!("desfazendo: {}", item.nome)));
                let (tx2, ctx2) = (tx.clone(), ctx.clone());
                let mut cb = move |ev: Evento| {
                    let (tag, texto) = tag_evento(ev);
                    enviar(&tx2, &ctx2, Msg::Term(tag, texto));
                };
                match engine::desfazer_com_eventos(item, &mut cb) {
                    Ok(feito) => {
                        prog.ok += 1;
                        for linha in feito {
                            enviar(&tx, &ctx, Msg::Term("OK", linha));
                        }
                    }
                    Err(e) => {
                        prog.falhas += 1;
                        enviar(&tx, &ctx, Msg::Term("ERRO", format!(
                            "não consegui desfazer {}: {e}. O backup continua guardado.", item.nome)));
                    }
                }
                prog.feitos += 1;
                enviar(&tx, &ctx, Msg::Progresso(prog.clone()));
            }
            enviar(&tx, &ctx, Msg::Term("FIM", format!(
                "desfazer encerrado: {} ok, {} falha(s)", prog.ok, prog.falhas)));
            enviar(&tx, &ctx, Msg::Fim(
                format!("Desfazer concluído: {} item(ns), {} falha(s).", prog.ok, prog.falhas),
                true, false));
        });
    }

    fn instalar_ids(&mut self, ids: Vec<&'static str>) {
        if self.ocupado || ids.is_empty() {
            return;
        }
        self.ocupado = true;
        self.confirmar_instalar = false;
        self.terminal_aberto = true;
        self.cancelar.store(false, Ordering::SeqCst);
        let total = ids.len();
        self.progresso = Some(Progresso {
            titulo: "Instalando programas".into(), total,
            feitos: 0, ok: 0, falhas: 0, atual: "preparando…".into(),
        });
        let (tx, ctx, cancelar) = (self.tx.clone(), self.ctx.clone(), self.cancelar.clone());
        std::thread::spawn(move || {
            let mut prog = Progresso {
                titulo: "Instalando programas".into(), total,
                feitos: 0, ok: 0, falhas: 0, atual: String::new(),
            };
            for id in &ids {
                if cancelar.load(Ordering::SeqCst) {
                    enviar(&tx, &ctx, Msg::Term("FIM",
                        "instalação cancelada: programas seguintes não foram instalados".into()));
                    break;
                }
                prog.atual = id.to_string();
                enviar(&tx, &ctx, Msg::Progresso(prog.clone()));
                let comeco = Instant::now();
                let (tx2, ctx2) = (tx.clone(), ctx.clone());
                let mut cb = move |ev: Evento| {
                    let (tag, texto) = tag_evento(ev);
                    enviar(&tx2, &ctx2, Msg::Term(tag, texto));
                };
                // Falhar um não para os outros. O id diz o caminho:
                // winget no Windows, Flatpak ou distro no Linux.
                let resultado = if catalog::INSTALADORES.iter().any(|i| i.id == *id) {
                    engine::winget_instalar(id, &mut cb)
                } else if catalog::INSTALADORES_LINUX.iter().any(|i| i.id == *id) {
                    engine::flatpak_instalar(id, &mut cb)
                } else {
                    engine::distro_instalar(id, &mut cb)
                };
                match resultado {
                    Ok(m) => {
                        prog.ok += 1;
                        enviar(&tx, &ctx, Msg::Term("OK", format!(
                            "{m} em {:.0}s", comeco.elapsed().as_secs_f32())));
                    }
                    Err(e) => {
                        prog.falhas += 1;
                        enviar(&tx, &ctx, Msg::Term("ERRO", format!(
                            "{id} falhou: {e}. Próximo passo: tente de novo ou baixe do site oficial indicado no cartão.")));
                    }
                }
                prog.feitos += 1;
                enviar(&tx, &ctx, Msg::Progresso(prog.clone()));
            }
            enviar(&tx, &ctx, Msg::Term("FIM", format!(
                "instalação encerrada: {} ok, {} falha(s)", prog.ok, prog.falhas)));
            enviar(&tx, &ctx, Msg::Fim(
                format!("Instalação concluída: {} programa(s) ok, {} falha(s). Veja o terminal para o detalhe.",
                    prog.ok, prog.falhas),
                false, false));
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
                Msg::Admin(a) => self.eh_admin = Some(a),
                Msg::Simulacao(sim) => {
                    self.simulando = false;
                    self.log("SIM", "SIMULAÇÃO — nada foi alterado".into());
                    for (id, linhas) in &sim.linhas {
                        if let Some(item) = catalog::buscar(id) {
                            self.log("SIM", item.nome.to_string());
                        }
                        for linha in linhas {
                            self.log("SIM", format!("  {linha}"));
                        }
                    }
                    self.simulacao = Some(sim);
                }
                Msg::Term(tag, texto) => {
                    for linha in texto.lines() {
                        if !linha.trim().is_empty() {
                            self.log(tag, linha.to_string());
                        }
                    }
                }
                Msg::Progresso(p) => self.progresso = Some(p),
                Msg::Fim(m, recarregar_estados, recarregar_listas) => {
                    self.ocupado = false;
                    self.progresso = None;
                    self.resultado = Some(m);
                    // Seleção preservada; só recarrega o necessário.
                    self.backup_cache = backup::load();
                    if recarregar_estados {
                        self.carregar_estados();
                    }
                    if recarregar_listas {
                        self.inicializacao = None;
                        self.debloat = None;
                    }
                }
                Msg::Inicializacao(r) => {
                    self.inicializacao = Some(r);
                    self.carregando_inicializacao = false;
                }
                Msg::Debloat(r) => {
                    self.debloat = Some(r);
                    self.carregando_debloat = false;
                }
                Msg::Winget(disponivel, instalados) => {
                    self.winget = Some((disponivel, instalados));
                    self.winget_carregando = false;
                }
                Msg::Flatpak(disponivel, instalados) => {
                    self.flatpak = Some((disponivel, instalados));
                    self.flatpak_carregando = false;
                }
            }
        }
    }
}

// ---------- Tema e componentes ----------
fn aplicar_tema(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(16.0, 8.0);
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.handle_min_length = 36.0;
    // Microinteração curta e nomeada: resposta rápida, sem bounce.
    style.animation_time = 0.14;
    use egui::{FontFamily, FontId, TextStyle};
    style.text_styles.insert(TextStyle::Heading, FontId::new(22.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Body, FontId::new(14.5, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Button, FontId::new(14.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Small, FontId::new(11.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace));
    let v = &mut style.visuals;
    v.dark_mode = true;
    v.panel_fill = FUNDO;
    v.window_fill = SUPERFICIE;
    v.extreme_bg_color = TERM_FUNDO;
    v.faint_bg_color = SUPERFICIE;
    v.override_text_color = Some(TEXTO);
    v.hyperlink_color = INFO;
    v.selection.bg_fill = ACENTO_FUNDO;
    v.selection.stroke = Stroke::new(1.0_f32, ACENTO);
    v.widgets.noninteractive.bg_fill = SUPERFICIE;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDA);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXTO2);
    v.widgets.inactive.bg_fill = ELEVADO;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDA_FORTE);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXTO);
    v.widgets.hovered.bg_fill = ELEVADO;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACENTO);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXTO);
    v.widgets.active.bg_fill = ACENTO_FUNDO;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACENTO);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXTO);
    v.widgets.open.bg_fill = ELEVADO;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, BORDA_FORTE);
    for w in [
        &mut v.widgets.noninteractive, &mut v.widgets.inactive,
        &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open,
    ] {
        w.rounding = Rounding::same(RAIO_CONTROLE);
        w.expansion = 0.0;
    }
    v.window_rounding = Rounding::same(RAIO_JANELA);
    v.window_stroke = Stroke::new(1.0_f32, BORDA_FORTE);
    // Profundidade vem de superfície + hairline; sombra só separa a janela.
    v.window_shadow = egui::epaint::Shadow {
        offset: Vec2::new(0.0, 8.0),
        blur: 24.0,
        spread: 0.0,
        color: Color32::from_black_alpha(80),
    };
    v.popup_shadow = egui::epaint::Shadow {
        offset: Vec2::new(0.0, 4.0),
        blur: 16.0,
        spread: 0.0,
        color: Color32::from_black_alpha(70),
    };
    ctx.set_style(style);
}

/// Arco crescente geométrico: duas curvas concêntricas, sem rosto.
fn desenhar_arco(painter: &egui::Painter, centro: egui::Pos2, raio: f32, cor: Color32, giro: f32) {
    for (r, espessura) in [(raio, 2.5_f32), (raio * 0.68, 2.0_f32)] {
        let pontos: Vec<egui::Pos2> = (0..=28)
            .map(|i| {
                let t = i as f32 / 28.0;
                let ang = giro + std::f32::consts::PI * (0.12 + 1.05 * t);
                egui::pos2(centro.x + r * ang.cos(), centro.y + r * ang.sin())
            })
            .collect();
        painter.add(egui::Shape::line(pontos, Stroke::new(espessura, cor)));
    }
}

fn logo(ui: &mut egui::Ui, tamanho: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(tamanho), egui::Sense::hover());
    desenhar_arco(ui.painter(), rect.center() + Vec2::new(0.0, -tamanho * 0.08),
        tamanho * 0.42, ACENTO, 0.0);
}

/// Spinner = o arco girando (assinatura, não enfeite).
fn spinner_arco(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::hover());
    let giro = (ui.input(|i| i.time) * 2.4) as f32;
    desenhar_arco(ui.painter(), rect.center(), 8.0, ACENTO, giro);
    ui.ctx().request_repaint();
}

/// Cartão padrão: superfície quieta e hairline, sem sombra por cartão.
fn cartao(selecionado: bool) -> egui::Frame {
    egui::Frame::default()
        .fill(if selecionado { ACENTO_FUNDO } else { SUPERFICIE })
        .stroke(Stroke::new(
            1.0_f32,
            if selecionado { ACENTO } else { BORDA },
        ))
        .rounding(Rounding::same(RAIO_CARTAO))
        .inner_margin(egui::Margin::same(16.0))
}

/// Meta quieta: ponto de status + texto, sem pill brilhante.
fn etiqueta(ui: &mut egui::Ui, texto: &str, cor: Color32) {
    ui.label(RichText::new(format!("\u{2022} {texto}")).size(11.0).color(cor));
}

fn botao(ui: &mut egui::Ui, texto: &str, habilitado: bool, principal: bool) -> egui::Response {
    let (fundo, cor) = match (principal, habilitado) {
        (true, true) => (ACENTO, SOBRE_ACENTO),
        (true, false) => (ELEVADO, MUTED),
        (false, _) => (ELEVADO, TEXTO),
    };
    let mut b = egui::Button::new(RichText::new(texto).size(14.0).color(cor).strong())
        .fill(fundo)
        .rounding(Rounding::same(RAIO_CONTROLE))
        .min_size(Vec2::new(0.0, 40.0));
    if !principal {
        b = b.stroke(Stroke::new(1.0_f32, BORDA_FORTE));
    }
    ui.add_enabled(habilitado, b)
}

fn botao_principal(ui: &mut egui::Ui, texto: &str, habilitado: bool) -> egui::Response {
    botao(ui, texto, habilitado, true)
}

fn botao_secundario(ui: &mut egui::Ui, texto: &str, habilitado: bool) -> egui::Response {
    botao(ui, texto, habilitado, false)
}

/// Interruptor: ligado (amarelo) = selecionado; verde discreto = já aplicado.
fn interruptor(ui: &mut egui::Ui, id: &'static str, ligado: bool, ja_aplicado: bool, habilitado: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(50.0, 29.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool_with_time(
            egui::Id::new(("toggle", id)), ligado || ja_aplicado, 0.18);
        let trilho = if ligado {
            ACENTO
        } else if ja_aplicado {
            Color32::from_rgb(0x2E, 0x44, 0x36)
        } else {
            BORDA_FORTE
        };
        let painter = ui.painter();
        painter.rect(rect, Rounding::same(999.0), trilho,
            Stroke::new(1.0_f32, if ligado { ACENTO } else { BORDA_FORTE }));
        let x = rect.left() + 14.5 + t * (rect.width() - 29.0);
        let circulo = if ligado { SOBRE_ACENTO } else if ja_aplicado { SUCESSO } else { TEXTO };
        painter.circle_filled(
            egui::pos2(x, rect.center().y + 1.0),
            11.0,
            Color32::from_black_alpha(70),
        );
        painter.circle_filled(egui::pos2(x, rect.center().y), 11.0, circulo);
    }
    if habilitado {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// Grade que reflui: colunas pela largura disponível, nunca largura fixa
/// que estoura a janela.
fn grade<F: FnMut(&mut egui::Ui, usize, f32)>(ui: &mut egui::Ui, total: usize, largura_min: f32, mut f: F) {
    let disponivel = ui.available_width();
    let gap = 12.0;
    let colunas = (((disponivel + gap) / (largura_min + gap)).floor() as usize).max(1).min(total.max(1));
    let largura = (disponivel - gap * (colunas - 1) as f32) / colunas as f32;
    let mut i = 0;
    while i < total {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for _ in 0..colunas {
                if i >= total {
                    break;
                }
                ui.allocate_ui_with_layout(
                    Vec2::new(largura, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| f(ui, i, largura),
                );
                i += 1;
            }
        });
        ui.add_space(gap);
    }
}

fn cabecalho(ui: &mut egui::Ui, titulo: &str, subtitulo: &str) {
    ui.label(RichText::new(titulo).size(24.0).strong().color(TEXTO));
    ui.add_space(4.0);
    ui.label(RichText::new(subtitulo).size(14.5).color(TEXTO2));
    ui.add_space(16.0);
}

fn titulo_secao(ui: &mut egui::Ui, texto: &str) {
    ui.label(RichText::new(texto).size(16.0).strong().color(TEXTO));
}

impl App {
    fn estado(&self, id: &str) -> Option<bool> {
        self.estados.get(id).copied().flatten()
    }

    fn cartao_item(&mut self, ui: &mut egui::Ui, item: &'static Item, permitir_selecao: bool) {
        let selecionado = self.selecionados.contains(item.id);
        let estado = self.estado(item.id);
        let ja_aplicado = estado == Some(true);
        let habilitado = permitir_selecao && !self.ocupado && self.simulacao.is_none();
        cartao(selecionado).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    let mut marcado = selecionado;
                    if ui.add_enabled(habilitado, egui::Checkbox::new(&mut marcado, "")).changed() {
                        if marcado {
                            self.selecionados.insert(item.id);
                        } else {
                            self.selecionados.remove(item.id);
                        }
                        self.simulacao = None;
                    }
                    ui.vertical(|ui| {
                        ui.set_max_width((ui.available_width() - 112.0).max(120.0));
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(item.nome).size(15.0).strong().color(TEXTO));
                            match item.risco {
                                Risco::Seguro => etiqueta(ui, "risco baixo", SUCESSO),
                                Risco::Moderado => etiqueta(ui, "risco médio", AVISO),
                            }
                            if ja_aplicado {
                                etiqueta(ui, "já ativo", SUCESSO);
                            }
                            if item.admin {
                                etiqueta(ui, "administrador", AVISO);
                            }
                            if item.reiniciar {
                                etiqueta(ui, "pode pedir reiniciar", INFO);
                            }
                        });
                        ui.label(RichText::new(item.descricao).size(13.0).color(TEXTO2));
                        ui.label(RichText::new(format!(
                            "Ganho: {} • {}",
                            item.ganho,
                            if item.acao.tem_desfazer() { "pode desfazer" } else { "sem desfazer (com prévia)" }
                        )).size(11.0).color(MUTED));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        if interruptor(ui, item.id, selecionado, ja_aplicado, habilitado).clicked()
                            && habilitado
                        {
                            if selecionado {
                                self.selecionados.remove(item.id);
                            } else {
                                self.selecionados.insert(item.id);
                            }
                            self.simulacao = None;
                        }
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    let expandido = self.expandidos.contains(item.id);
                    if ui.small_button(if expandido { "Esconder aviso" } else { "Aviso e detalhes" }).clicked() {
                        if expandido {
                            self.expandidos.remove(item.id);
                        } else {
                            self.expandidos.insert(item.id);
                        }
                    }
                    if ja_aplicado && item.acao.tem_desfazer()
                        && ui.add_enabled(habilitado, egui::Button::new("Desfazer este item").small()).clicked()
                    {
                        self.desfazer_ids(vec![item.id], "Desfazendo item");
                    }
                    if !self.estados_prontos {
                        ui.label(RichText::new("verificando estado…").size(11.0).color(MUTED));
                    } else if estado.is_none() {
                        ui.label(RichText::new(if permitir_selecao {
                            "estado: ação pontual/não detectável"
                        } else {
                            "item do outro sistema: só leitura nesta aba"
                        }).size(11.0).color(MUTED));
                    }
                });
                if self.expandidos.contains(item.id) {
                    egui::Frame::default()
                        .fill(FUNDO)
                        .stroke(Stroke::new(1.0_f32, BORDA))
                        .rounding(Rounding::same(RAIO_CONTROLE))
                        .inner_margin(egui::Margin::same(10.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(format!("Aviso: {}", item.aviso)).size(13.0).color(TEXTO2));
                        });
                }
            });
        ui.add_space(8.0);
    }

    /// Lista de itens com marcação em massa por categoria.
    fn lista_itens(&mut self, ui: &mut egui::Ui, itens: Vec<&'static Item>, agrupar: bool, permitir_selecao: bool) {
        if itens.is_empty() {
            ui.label(RichText::new("Nada aqui para este sistema/busca.").size(14.0).color(TEXTO2));
            return;
        }
        let mut categoria_atual = "";
        let mut i = 0;
        while i < itens.len() {
            let item = itens[i];
            if agrupar && item.categoria != categoria_atual {
                categoria_atual = item.categoria;
                let da_categoria: Vec<&'static Item> = itens.iter()
                    .filter(|x| x.categoria == categoria_atual).copied().collect();
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let todos = da_categoria.iter().all(|x| self.selecionados.contains(x.id));
                    let mut marcado = todos;
                    if ui.add_enabled(permitir_selecao && !self.ocupado, egui::Checkbox::new(&mut marcado, "")).changed() {
                        for x in &da_categoria {
                            if marcado {
                                self.selecionados.insert(x.id);
                            } else {
                                self.selecionados.remove(x.id);
                            }
                        }
                        self.simulacao = None;
                    }
                    ui.label(RichText::new(categoria_atual).size(15.0).strong().color(TEXTO));
                    ui.label(RichText::new(if permitir_selecao {
                        format!("{} itens — caixa marca a categoria", da_categoria.len())
                    } else {
                        format!("{} itens — só leitura nesta aba", da_categoria.len())
                    }).size(11.0).color(MUTED));
                });
                ui.add_space(6.0);
            }
            self.cartao_item(ui, item, permitir_selecao);
            i += 1;
        }
    }

    fn tela_inicio(&mut self, ui: &mut egui::Ui) {
        if self.modo_simples {
            self.tela_inicio_simples(ui);
            return;
        }
        cabecalho(ui, "Seu PC, sem complicação",
            "Escolha um conjunto pronto ou monte suas alterações em Ajustes. Nada muda antes da simulação.");
        let (so, mem, disco, gpu) = self.info.clone()
            .unwrap_or_else(|| ("Detectando…".into(), "…".into(), "…".into(), "…".into()));
        let aplicadas = self.estados.values().filter(|v| **v == Some(true)).count();
        let stats: Vec<(&str, String)> = vec![
            ("Sistema", so),
            ("Memória", mem),
            ("Disco", disco),
            ("Placa de vídeo", gpu),
            ("Ajustes já ativos", if self.estados_prontos {
                format!("{aplicadas} de {} opções", self.compativeis.len())
            } else {
                "verificando…".into()
            }),
        ];
        grade(ui, stats.len(), 200.0, |ui, i, _| {
            let (rotulo, valor) = &stats[i];
            egui::Frame::default().fill(SUPERFICIE).stroke(Stroke::new(1.0_f32, BORDA))
                .rounding(Rounding::same(RAIO_CARTAO)).inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width() - 24.0);
                    ui.label(RichText::new(*rotulo).size(11.0).color(MUTED).strong());
                    ui.label(RichText::new(valor).size(15.0).strong().color(TEXTO));
                });
        });
        ui.add_space(8.0);
        titulo_secao(ui, "Conjuntos prontos");
        ui.label(RichText::new(
            "Núcleo só com risco baixo, pré-marcado na simulação. Extras de risco médio nunca vêm marcados: você opta um a um.")
            .size(13.0).color(TEXTO2));
        ui.add_space(8.0);
        // Coleta dados dos cartões antes da grade (borrow).
        struct Cartao {
            def: &'static catalog::Preset,
            total: usize,
            ativas: usize,
            extras: usize,
            admin: bool,
            relogar: bool,
        }
        let cartoes: Vec<Cartao> = catalog::PRESETS.iter().map(|def| {
            let nucleo: Vec<&Item> = def.nucleo.iter()
                .filter_map(|id| catalog::buscar(id))
                .filter(|i| engine::compativel(i)).collect();
            Cartao {
                def,
                total: nucleo.len(),
                ativas: nucleo.iter().filter(|i| self.estado(i.id) == Some(true)).count(),
                extras: def.extras.iter()
                    .filter_map(|id| catalog::buscar(id))
                    .filter(|i| engine::compativel(i)).count(),
                admin: nucleo.iter().any(|i| i.admin),
                relogar: nucleo.iter().any(|i| i.reiniciar),
            }
        }).collect();
        let mut abrir: Option<&'static catalog::Preset> = None;
        grade(ui, cartoes.len(), 280.0, |ui, i, _| {
            let c = &cartoes[i];
            egui::Frame::default().fill(SUPERFICIE).stroke(Stroke::new(1.0_f32, BORDA))
                .rounding(Rounding::same(RAIO_CARTAO)).inner_margin(egui::Margin::same(14.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width() - 28.0);
                    ui.label(RichText::new(c.def.nome).size(15.0).strong().color(TEXTO));
                    ui.label(RichText::new(c.def.promessa).size(13.0).color(TEXTO2));
                    ui.label(RichText::new(c.def.para_quem).size(11.0).color(MUTED));
                    ui.add_space(4.0);
                    let plural = if c.total == 1 { "alteração" } else { "alterações" };
                    ui.label(RichText::new(if c.total > 0 && c.ativas == c.total {
                        format!("tudo ativo neste sistema ({} {plural})", c.total)
                    } else {
                        format!("{} {plural} • {} já ativas • risco baixo{}", c.total, c.ativas,
                            if c.extras > 0 { format!(" • +{} extras opcionais", c.extras) } else { String::new() })
                    }).size(11.0).color(MUTED));
                    ui.horizontal_wrapped(|ui| {
                        if c.admin { etiqueta(ui, "pede administrador", AVISO); }
                        if c.relogar { etiqueta(ui, "pode pedir relogar", INFO); }
                    });
                    ui.add_space(6.0);
                    if botao_principal(ui, "Ver e simular", !self.ocupado && !self.simulando).clicked() {
                        abrir = Some(c.def);
                    }
                });
        });
        if let Some(def) = abrir {
            self.abrir_preset(def);
        }
        egui::Frame::default().fill(SUPERFICIE).stroke(Stroke::new(1.0_f32, BORDA))
            .rounding(Rounding::same(RAIO_CARTAO)).inner_margin(egui::Margin::same(14.0))
            .show(ui, |ui| {
                ui.label(RichText::new("Como ele trabalha").size(15.0).strong().color(TEXTO));
                ui.label(RichText::new(
                    "Tudo acontece no seu PC, sem conta e sem enviar dados. Antes de aplicar, \
                     o estado anterior de cada ajuste vai para o backup — e cada item pode ser desfeito. \
                     O terminal (botão no topo) mostra cada comando real que roda. \
                     Nada de desativar antivírus, limpar registro em massa ou prometer FPS milagroso.")
                    .size(13.0).color(TEXTO2));
            });
    }

    /// Início do modo simples: uma pergunta, três ações grandes, uma
    /// linha de contexto do PC e a porta para o avançado. Nada além.
    fn tela_inicio_simples(&mut self, ui: &mut egui::Ui) {
        cabecalho(ui, "O que você quer fazer?",
            "Escolha uma opção. Antes de mudar qualquer coisa, você vê o que vai acontecer e confirma.");
        // (título, explicação em linguagem comum, rodapé honesto, ação)
        // ação: 0 = limpar lixo, 1 = preset essencial, 2 = preset pc-fraco
        let acoes: [(&str, &str, &str, u8); 3] = [
            ("Limpar o lixo do PC",
             "Apaga arquivos temporários e caches que os programas recriam sozinhos. Não mexe nos seus documentos, fotos nem programas.",
             "Você confere o tamanho antes. Sem volta, mas é só lixo temporário.", 0),
            ("Otimização básica",
             if engine::sistema_atual() == Sistema::Windows {
                 "Tira anúncios, sugestões e ruído do sistema, sem mudar o jeito que você usa o PC."
             } else {
                 "Tira busca externa, rastro de recentes e liga o TRIM do SSD, sem mudar o jeito que você usa o PC."
             },
             "Dá para desfazer tudo depois, em \u{201c}Desfazer alterações\u{201d}.", 1),
            ("Meu PC está lento",
             if engine::sistema_atual() == Sistema::Windows {
                 "Deixa a tela mais leve e fecha processo desnecessário em segundo plano. Não transforma PC antigo em PC novo."
             } else {
                 "Deixa a tela mais leve e tira peso de segundo plano, como indexação de arquivos. Não transforma PC antigo em PC novo."
             },
             "Dá para desfazer tudo depois, em \u{201c}Desfazer alterações\u{201d}.", 2),
        ];
        let mut escolhida: Option<u8> = None;
        grade(ui, acoes.len(), 280.0, |ui, i, _| {
            let (titulo, texto, rodape, acao) = acoes[i];
            egui::Frame::default().fill(SUPERFICIE).stroke(Stroke::new(1.0_f32, BORDA))
                .rounding(Rounding::same(RAIO_CARTAO)).inner_margin(egui::Margin::same(18.0))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width() - 36.0);
                    ui.label(RichText::new(titulo).size(19.0).strong().color(TEXTO));
                    ui.add_space(6.0);
                    ui.label(RichText::new(texto).size(14.5).color(TEXTO2));
                    ui.add_space(8.0);
                    ui.label(RichText::new(rodape).size(12.0).color(MUTED));
                    ui.add_space(12.0);
                    if botao_principal(ui, "Ver o que vai acontecer",
                        !self.ocupado && !self.simulando).clicked() {
                        escolhida = Some(acao);
                    }
                });
        });
        match escolhida {
            Some(0) => self.limpar_lixo_simples(),
            Some(1) => { if let Some(def) = catalog::preset_def("essencial") { self.abrir_preset(def); } }
            Some(2) => { if let Some(def) = catalog::preset_def("pc-fraco") { self.abrir_preset(def); } }
            _ => {}
        }
        ui.add_space(14.0);
        if let Some((so, mem, disco, _gpu)) = &self.info {
            ui.label(RichText::new(format!("Este PC: {so} \u{b7} memória {mem} \u{b7} disco {disco}"))
                .size(12.5).color(MUTED));
            ui.add_space(10.0);
        }
        if botao_secundario(ui, "Quero ver todas as opções (modo avançado)", true).clicked() {
            self.modo_simples = false;
        }
        ui.add_space(6.0);
        ui.label(RichText::new(
            "Tudo acontece neste PC, sem conta e sem enviar seus dados.")
            .size(12.5).color(MUTED));
    }

    /// Abas Windows/Linux: cada sistema tem catálogo próprio, nas mesmas
    /// categorias. A aba do outro sistema é só leitura — selecionar e
    /// aplicar, só na aba do sistema que está rodando neste PC.
    fn seletor_sistema(ui: &mut egui::Ui, aba: Sistema) -> Option<Sistema> {
        let atual = engine::sistema_atual();
        let mut escolhida = None;
        ui.horizontal_wrapped(|ui| {
            for sistema in [Sistema::Windows, Sistema::Linux] {
                let rotulo = if sistema == atual {
                    format!("{} (neste PC)", sistema.rotulo())
                } else {
                    sistema.rotulo().to_string()
                };
                if ui.selectable_label(aba == sistema, rotulo).clicked() {
                    escolhida = Some(sistema);
                }
            }
        });
        escolhida
    }

    fn categorias_de(sistema: Sistema) -> Vec<&'static str> {
        const ORDEM: &[&str] = &[
            "Privacidade", "Jogos e desempenho", "Sistema e interface", "Rede",
            "Energia", "Limpeza e espaço", "Serviços", "Atualizações", "Correções",
        ];
        ORDEM.iter().copied()
            .filter(|cat| catalog::CATALOGO.iter()
                .any(|i| i.sistema == sistema && i.categoria == *cat))
            .collect()
    }

    fn tela_ajustes(&mut self, ui: &mut egui::Ui) {
        cabecalho(ui, "Ajustes",
            "Marque o que fizer sentido. A caixa/interruptor só seleciona; você confere tudo na simulação.");
        if let Some(sistema) = Self::seletor_sistema(ui, self.aba_ajustes) {
            self.aba_ajustes = sistema;
            self.categoria = None;
        }
        let neste_pc = self.aba_ajustes == engine::sistema_atual();
        let total_aba = catalog::CATALOGO.iter()
            .filter(|i| i.sistema == self.aba_ajustes).count();
        ui.add_space(6.0);
        if !neste_pc {
            egui::Frame::default().fill(SUPERFICIE).stroke(Stroke::new(1.0_f32, BORDA))
                .rounding(Rounding::same(RAIO_CARTAO)).inner_margin(egui::Margin::same(14.0))
                .show(ui, |ui| {
                    ui.label(RichText::new(format!(
                        "Você está vendo a aba {}. Neste PC roda {}: dá para ler tudo, \
                         mas selecionar e aplicar só na aba do seu sistema.",
                        self.aba_ajustes.rotulo(), engine::sistema_atual().rotulo()))
                        .size(13.0).color(TEXTO2));
                });
            ui.add_space(8.0);
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!(
                "{} opções de {} • {} selecionadas",
                total_aba, self.aba_ajustes.rotulo(), self.selecionados.len()))
                .size(13.0).color(MUTED));
            if botao_secundario(ui, "Marcar visíveis", neste_pc && !self.ocupado).clicked() {
                for item in self.itens_visiveis() {
                    self.selecionados.insert(item.id);
                }
                self.simulacao = None;
            }
            if botao_secundario(ui, "Limpar seleção", !self.ocupado).clicked() {
                self.selecionados.clear();
                self.simulacao = None;
            }
            if botao_principal(ui, "Simular alterações",
                neste_pc && !self.selecionados.is_empty() && !self.ocupado && !self.simulando).clicked() {
                self.simular_selecionados();
            }
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(self.categoria.is_none(), "Todas").clicked() {
                self.categoria = None;
            }
            for cat in Self::categorias_de(self.aba_ajustes) {
                if ui.selectable_label(self.categoria == Some(cat), cat).clicked() {
                    self.categoria = Some(cat);
                }
            }
        });
        ui.add_space(8.0);
        let itens = self.itens_visiveis();
        if itens.is_empty() {
            ui.label(RichText::new(format!(
                "Nada encontrado para “{}”. Tente “jogo”, “rede” ou “privacidade”.", self.busca))
                .size(14.0).color(TEXTO2));
        }
        self.lista_itens(ui, itens, true, neste_pc);
    }

    fn itens_visiveis(&self) -> Vec<&'static Item> {
        let busca = self.busca.to_lowercase();
        let ordem = Self::categorias_de(self.aba_ajustes);
        let mut itens: Vec<&'static Item> = catalog::CATALOGO.iter()
            .filter(|i| i.sistema == self.aba_ajustes)
            .filter(|i| self.categoria.map(|c| i.categoria == c).unwrap_or(true))
            .filter(|i| busca.is_empty()
                || self.busca_texto.get(i.id).map(|t| t.contains(&busca)).unwrap_or(false))
            .collect();
        itens.sort_by_key(|i| ordem.iter().position(|c| *c == i.categoria).unwrap_or(usize::MAX));
        itens
    }
}

impl App {
    fn tela_instaladores(&mut self, ui: &mut egui::Ui) {
        cabecalho(ui, "Instaladores — pós-formatação",
            "Programas essenciais pelo caminho oficial de cada sistema: winget no Windows, \
             Flatpak (Flathub) e gerenciador da distro no Linux. Nenhum instalador embutido, \
             nenhum download de site duvidoso.");
        if let Some(sistema) = Self::seletor_sistema(ui, self.aba_instaladores) {
            self.aba_instaladores = sistema;
        }
        ui.add_space(8.0);
        match self.aba_instaladores {
            Sistema::Windows => self.tela_instaladores_windows(ui),
            Sistema::Linux => self.tela_instaladores_linux(ui),
        }
    }

    fn nota_outro_sistema(ui: &mut egui::Ui, aba: Sistema) {
        egui::Frame::default().fill(SUPERFICIE).stroke(Stroke::new(1.0_f32, BORDA))
            .rounding(Rounding::same(RAIO_CARTAO)).inner_margin(egui::Margin::same(14.0))
            .show(ui, |ui| {
                ui.label(RichText::new(format!(
                    "Você está vendo a aba {}. Neste PC roda {}: a lista é só referência, \
                     instalar só na aba do seu sistema.",
                    aba.rotulo(), engine::sistema_atual().rotulo()))
                    .size(13.0).color(TEXTO2));
            });
        ui.add_space(10.0);
    }

    fn tela_instaladores_linux(&mut self, ui: &mut egui::Ui) {
        let neste_pc = engine::sistema_atual() == Sistema::Linux;
        let familia = engine::familia_distro();
        if !neste_pc {
            Self::nota_outro_sistema(ui, Sistema::Linux);
        } else {
            ui.label(RichText::new(format!(
                "Distro detectada: {}. App vai pelo Flatpak do usuário (sem sudo); \
                 ferramenta de sistema vai pelo gerenciador da distro, pedindo senha uma vez por programa.",
                familia.rotulo())).size(13.0).color(TEXTO2));
            ui.add_space(8.0);
            if self.flatpak.is_none() && !self.flatpak_carregando {
                self.flatpak_carregando = true;
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                std::thread::spawn(move || {
                    let disponivel = engine::flatpak_disponivel();
                    let instalados = if disponivel {
                        engine::flatpak_instalados()
                    } else {
                        HashSet::new()
                    };
                    enviar(&tx, &ctx, Msg::Flatpak(disponivel, instalados));
                });
            }
            match &self.flatpak {
                None => {
                    ui.horizontal(|ui| {
                        spinner_arco(ui);
                        ui.label(RichText::new("Verificando o Flatpak e o que já está instalado…")
                            .size(13.0).color(TEXTO2));
                    });
                }
                Some((false, _)) => {
                    egui::Frame::default().fill(ACENTO_FUNDO).stroke(Stroke::new(1.0_f32, AVISO))
                        .rounding(Rounding::same(RAIO_CARTAO)).inner_margin(egui::Margin::same(14.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new("Flatpak não encontrado neste PC")
                                .size(15.0).strong().color(AVISO));
                            ui.label(RichText::new(
                                "Marque o pacote Flatpak na seção 'Pela distro' aqui embaixo e instale \
                                 por ele — é o caminho oficial da sua distro. Depois reabra o BananaOptimizer.")
                                .size(13.0).color(TEXTO2));
                        });
                }
                Some((true, _)) => {}
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if botao_secundario(ui, "Conjunto Pós-formatação", !self.ocupado).clicked() {
                    self.inst_sel_linux = catalog::INSTALADORES_LINUX.iter()
                        .filter(|i| i.pos_formatacao).map(|i| i.id)
                        .chain(catalog::PACOTES_DISTRO.iter()
                            .filter(|p| p.pos_formatacao)
                            .filter(|p| engine::pacote_na_familia(p, familia).is_some())
                            .map(|p| p.id))
                        .collect();
                }
                if botao_secundario(ui, "Limpar", !self.ocupado).clicked() {
                    self.inst_sel_linux.clear();
                }
                if botao_principal(ui,
                    &format!("Conferir e instalar ({})", self.inst_sel_linux.len()),
                    !self.inst_sel_linux.is_empty() && !self.ocupado).clicked() {
                    let mut ids: Vec<&'static str> =
                        self.inst_sel_linux.iter().copied().collect();
                    ids.sort_unstable();
                    self.inst_confirmar = ids;
                    self.confirmar_instalar = true;
                }
            });
            ui.add_space(8.0);
        }
        let instalados: HashSet<String> = match &self.flatpak {
            Some((_, s)) => s.clone(),
            None => HashSet::new(),
        };
        // Flatpak (Flathub)
        titulo_secao(ui, "Aplicativos Flatpak (Flathub)");
        ui.label(RichText::new(
            "Instalação para o seu usuário, sem sudo, do repositório oficial Flathub.")
            .size(13.0).color(TEXTO2));
        ui.add_space(8.0);
        let mut grupo_atual = "";
        for inst in catalog::INSTALADORES_LINUX {
            if inst.grupo != grupo_atual {
                grupo_atual = inst.grupo;
                ui.add_space(8.0);
                ui.label(RichText::new(grupo_atual).size(15.0).strong().color(TEXTO));
                ui.add_space(4.0);
            }
            let ja = instalados.contains(inst.id);
            let selecionado = self.inst_sel_linux.contains(inst.id);
            cartao(selecionado)
                .inner_margin(egui::Margin::same(14.0))
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        let mut marcado = selecionado;
                        let pode = neste_pc && !self.ocupado;
                        if ui.add_enabled(pode, egui::Checkbox::new(&mut marcado, "")).changed() {
                            if marcado {
                                self.inst_sel_linux.insert(inst.id);
                            } else {
                                self.inst_sel_linux.remove(inst.id);
                            }
                        }
                        ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(inst.nome).size(15.0).strong().color(TEXTO));
                                if ja { etiqueta(ui, "já instalado", SUCESSO); }
                                if inst.pos_formatacao { etiqueta(ui, "pós-formatação", INFO); }
                            });
                            ui.label(RichText::new(inst.serve).size(13.0).color(TEXTO2));
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(format!("flatpak: {}", inst.id))
                                    .size(11.0).color(MUTED).monospace());
                                ui.hyperlink_to("site oficial", inst.fonte);
                            });
                        });
                    });
                });
            ui.add_space(6.0);
        }
        // Pela distro
        ui.add_space(14.0);
        titulo_secao(ui, "Pela distro (gerenciador oficial)");
        ui.label(RichText::new(if neste_pc {
            format!("Ferramenta de sistema pelo {}: pede senha de administrador (pkexec) \
                     e o comando exato aparece na conferência antes de instalar.",
                familia.rotulo())
        } else {
            "Ferramenta de sistema pelo gerenciador da distro (apt, dnf, pacman ou zypper), \
             com o nome do pacote de cada família.".to_string()
        }).size(13.0).color(TEXTO2));
        ui.add_space(8.0);
        for pacote in catalog::PACOTES_DISTRO {
            let nome_pacote = engine::pacote_na_familia(pacote, familia);
            let ja = neste_pc && engine::pacote_distro_ja_instalado(pacote.id);
            let selecionado = self.inst_sel_linux.contains(pacote.id);
            cartao(selecionado)
                .inner_margin(egui::Margin::same(14.0))
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        let mut marcado = selecionado;
                        let pode = neste_pc && nome_pacote.is_some() && !self.ocupado;
                        if ui.add_enabled(pode, egui::Checkbox::new(&mut marcado, "")).changed() {
                            if marcado {
                                self.inst_sel_linux.insert(pacote.id);
                            } else {
                                self.inst_sel_linux.remove(pacote.id);
                            }
                        }
                        ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(pacote.nome).size(15.0).strong().color(TEXTO));
                                if ja { etiqueta(ui, "já instalado", SUCESSO); }
                                if pacote.pos_formatacao { etiqueta(ui, "pós-formatação", INFO); }
                                etiqueta(ui, pacote.grupo, INFO);
                                if neste_pc && nome_pacote.is_none() {
                                    etiqueta(ui, "sem pacote nesta distro", AVISO);
                                }
                            });
                            ui.label(RichText::new(pacote.serve).size(13.0).color(TEXTO2));
                            ui.horizontal_wrapped(|ui| {
                                let detalhe = if neste_pc {
                                    match nome_pacote {
                                        Some(nome) => format!("pacote: {nome}"),
                                        None => "pacote: não oferecido nesta família".into(),
                                    }
                                } else {
                                    format!("pacotes: apt {} • dnf {} • pacman {} • zypper {}",
                                        pacote.debian.unwrap_or("—"), pacote.fedora.unwrap_or("—"),
                                        pacote.arch.unwrap_or("—"), pacote.suse.unwrap_or("—"))
                                };
                                ui.label(RichText::new(detalhe)
                                    .size(11.0).color(MUTED).monospace());
                                ui.hyperlink_to("site oficial", pacote.fonte);
                            });
                        });
                    });
                });
            ui.add_space(6.0);
        }
        // Drivers no Linux: kernel + distro, nunca atualizador genérico.
        ui.add_space(14.0);
        titulo_secao(ui, "Drivers");
        ui.label(RichText::new(
            "No Linux, driver vem do kernel e do repositório da distro — nunca de \
             \"atualizador de driver\" genérico. Placa NVIDIA: use o gerenciador de drivers \
             da sua distro (ex.: 'Drivers adicionais' no Ubuntu/Mint, akmod-nvidia no Fedora, \
             nvidia no Arch/CachyOS). AMD e Intel já vêm no kernel/Mesa.")
            .size(13.0).color(TEXTO2));
    }

    fn tela_instaladores_windows(&mut self, ui: &mut egui::Ui) {
        if engine::sistema_atual() != Sistema::Windows {
            egui::Frame::default().fill(SUPERFICIE).stroke(Stroke::new(1.0_f32, BORDA))
                .rounding(Rounding::same(RAIO_CARTAO)).inner_margin(egui::Margin::same(14.0))
                .show(ui, |ui| {
                    ui.label(RichText::new(
                        "Você está vendo a aba Windows. Neste PC roda Linux: a lista abaixo é só \
                         referência. Para instalar de verdade aqui, use a aba Linux — Flatpak \
                         (Flathub) e gerenciador da sua distro, o caminho oficial.")
                        .size(13.0).color(TEXTO2));
                });
            ui.add_space(10.0);
        } else {
            if self.winget.is_none() && !self.winget_carregando {
                self.winget_carregando = true;
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                std::thread::spawn(move || {
                    let disponivel = engine::winget_disponivel();
                    let instalados: HashSet<String> = if disponivel {
                        let saida = engine::winget_listar().unwrap_or_default();
                        catalog::INSTALADORES.iter()
                            .filter(|i| saida.split_whitespace().any(|t| t == i.id))
                            .map(|i| i.id.to_string())
                            .collect()
                    } else {
                        HashSet::new()
                    };
                    enviar(&tx, &ctx, Msg::Winget(disponivel, instalados));
                });
            }
            match &self.winget {
                None => {
                    ui.horizontal(|ui| {
                        spinner_arco(ui);
                        ui.label(RichText::new("Verificando o winget e o que já está instalado…")
                            .size(13.0).color(TEXTO2));
                    });
                }
                Some((false, _)) => {
                    egui::Frame::default().fill(ACENTO_FUNDO).stroke(Stroke::new(1.0_f32, AVISO))
                        .rounding(Rounding::same(RAIO_CARTAO)).inner_margin(egui::Margin::same(14.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new("winget não encontrado neste PC").size(15.0).strong().color(AVISO));
                            ui.label(RichText::new(
                                "Ele vem com o App Installer da Microsoft Store. Instale por lá (caminho oficial) \
                                 e reabra o BananaOptimizer. Não baixamos winget de site de terceiro.")
                                .size(13.0).color(TEXTO2));
                            ui.hyperlink_to("Abrir App Installer na Microsoft Store",
                                "https://apps.microsoft.com/detail/9nblggh4nns1");
                        });
                }
                Some((true, _)) => {}
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if botao_secundario(ui, "Conjunto Pós-formatação", !self.ocupado).clicked() {
                    self.inst_sel = catalog::INSTALADORES.iter()
                        .filter(|i| i.pos_formatacao).map(|i| i.id).collect();
                }
                if botao_secundario(ui, "Limpar", !self.ocupado).clicked() {
                    self.inst_sel.clear();
                }
                let winget_ok = matches!(&self.winget, Some((true, _)));
                if botao_principal(ui,
                    &format!("Conferir e instalar ({})", self.inst_sel.len()),
                    winget_ok && !self.inst_sel.is_empty() && !self.ocupado).clicked() {
                    let mut ids: Vec<&'static str> = self.inst_sel.iter().copied().collect();
                    ids.sort_unstable();
                    self.inst_confirmar = ids;
                    self.confirmar_instalar = true;
                }
            });
            ui.add_space(8.0);
        }
        let instalados: HashSet<String> = match &self.winget {
            Some((_, s)) => s.clone(),
            None => HashSet::new(),
        };
        let mut grupo_atual = "";
        for inst in catalog::INSTALADORES {
            if inst.grupo != grupo_atual {
                grupo_atual = inst.grupo;
                ui.add_space(8.0);
                ui.label(RichText::new(grupo_atual).size(15.0).strong().color(TEXTO));
                ui.add_space(4.0);
            }
            let ja = instalados.contains(inst.id);
            let selecionado = self.inst_sel.contains(inst.id);
            cartao(selecionado)
                .inner_margin(egui::Margin::same(14.0))
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        let mut marcado = selecionado;
                        let pode = engine::sistema_atual() == Sistema::Windows && !self.ocupado;
                        if ui.add_enabled(pode, egui::Checkbox::new(&mut marcado, "")).changed() {
                            if marcado {
                                self.inst_sel.insert(inst.id);
                            } else {
                                self.inst_sel.remove(inst.id);
                            }
                        }
                        ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(inst.nome).size(15.0).strong().color(TEXTO));
                                if ja { etiqueta(ui, "já instalado", SUCESSO); }
                                if inst.pos_formatacao { etiqueta(ui, "pós-formatação", INFO); }
                            });
                            ui.label(RichText::new(inst.serve).size(13.0).color(TEXTO2));
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(format!("winget: {}", inst.id))
                                    .size(11.0).color(MUTED).monospace());
                                ui.hyperlink_to("site oficial", inst.fonte);
                            });
                        });
                    });
                });
            ui.add_space(6.0);
        }
        // Drivers: só caminho oficial.
        ui.add_space(14.0);
        titulo_secao(ui, "Drivers");
        ui.label(RichText::new(
            "Driver se baixa do fabricante ou pelo Windows Update — nunca de \"atualizador de driver\" \
             genérico, que troca driver bom por errado e é porta de entrada de propaganda/malware. \
             Por isso aqui só há atalhos oficiais, sem download por dentro do programa.")
            .size(13.0).color(TEXTO2));
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to("Windows Update (Configurações)", "ms-settings:windowsupdate");
            ui.hyperlink_to("NVIDIA — drivers oficiais", "https://www.nvidia.com/en-us/drivers/");
            ui.hyperlink_to("AMD — drivers oficiais", "https://www.amd.com/en/support/download/drivers.html");
            ui.hyperlink_to("Intel — drivers oficiais", "https://www.intel.com/content/www/us/en/download-center/home.html");
        });
    }

    fn tela_configuracao(&mut self, ui: &mut egui::Ui) {
        cabecalho(ui, "Configuração",
            "Inicialização, serviços, energia, disco e apps pré-instalados.");
        titulo_secao(ui, "Programas que abrem ao ligar");
        ui.label(RichText::new(
            "Desligar aqui não desinstala nada. É o maior ganho real de tempo de boot.")
            .size(13.0).color(TEXTO2));
        ui.add_space(8.0);
        if self.inicializacao.is_none() {
            if !self.carregando_inicializacao {
                self.carregando_inicializacao = true;
                let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                std::thread::spawn(move || {
                    enviar(&tx, &ctx, Msg::Inicializacao(engine::inicializacao_listar()));
                });
            }
            ui.horizontal(|ui| {
                spinner_arco(ui);
                ui.label(RichText::new("Carregando…").color(TEXTO2));
            });
        } else {
            match self.inicializacao.clone().unwrap_or(Err("erro".into())) {
                Err(e) => {
                    ui.label(RichText::new(format!("Não consegui listar: {e}")).color(ERRO));
                }
                Ok(lista) if lista.is_empty() => {
                    ui.label(RichText::new("Nenhum programa na inicialização do usuário. Boot limpo.")
                        .size(14.0).color(TEXTO2));
                }
                Ok(lista) => {
                    for (nome, detalhe) in lista {
                        egui::Frame::default().fill(SUPERFICIE).stroke(Stroke::new(1.0_f32, BORDA))
                            .rounding(Rounding::same(RAIO_CARTAO)).inner_margin(egui::Margin::same(12.0))
                            .show(ui, |ui| {
                                ui.horizontal_top(|ui| {
                                    ui.vertical(|ui| {
                                        ui.set_max_width((ui.available_width() - 190.0).max(120.0));
                                        ui.label(RichText::new(&nome).size(14.0).strong().color(TEXTO));
                                        ui.label(RichText::new(&detalhe).size(11.0).color(MUTED).monospace());
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                                        if botao_secundario(ui, "Não iniciar com o PC", !self.ocupado).clicked() {
                                            self.ocupado = true;
                                            self.terminal_aberto = true;
                                            let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                                            std::thread::spawn(move || {
                                                let (tx2, ctx2) = (tx.clone(), ctx.clone());
                                                let mut cb = move |ev: Evento| {
                                                    let (tag, texto) = tag_evento(ev);
                                                    enviar(&tx2, &ctx2, Msg::Term(tag, texto));
                                                };
                                                let msg = engine::inicializacao_desativar_com_eventos(&nome, &mut cb)
                                                    .unwrap_or_else(|e| format!("Falhou: {e}"));
                                                enviar(&tx, &ctx, Msg::Term("OK", msg.clone()));
                                                enviar(&tx, &ctx, Msg::Fim(msg, false, true));
                                            });
                                        }
                                    });
                                });
                            });
                        ui.add_space(6.0);
                    }
                }
            }
            // Reativar pelo backup
            let guardados: Vec<String> = self.backup_cache.keys()
                .filter_map(|k| k.strip_prefix("startup:").map(|s| s.to_string()))
                .collect();
            if !guardados.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new("Desativados por aqui (dá para reativar)").size(13.0).strong().color(TEXTO));
                for nome in guardados {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&nome).size(13.0).color(TEXTO2));
                        if ui.add_enabled(!self.ocupado, egui::Button::new("Reativar").small()).clicked() {
                            self.ocupado = true;
                            let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                            std::thread::spawn(move || {
                                let msg = engine::inicializacao_ativar(&nome)
                                    .unwrap_or_else(|e| format!("Falhou: {e}"));
                                enviar(&tx, &ctx, Msg::Term("OK", msg.clone()));
                                enviar(&tx, &ctx, Msg::Fim(msg, false, true));
                            });
                        }
                    });
                }
            }
        }
        ui.add_space(16.0);
        titulo_secao(ui, "Serviços, energia e disco");
        ui.label(RichText::new(if engine::sistema_atual() == Sistema::Windows {
            "Serviço vai para Manual, nunca Desativado. SSD recebe só TRIM; HD, desfragmentação oficial."
        } else {
            "Indexador conhecido mascarado com backup, perfil de energia oficial e TRIM semanal do SSD. SSD nunca é desfragmentado aqui."
        }).size(13.0).color(TEXTO2));
        ui.add_space(8.0);
        let itens: Vec<&'static Item> = self.compativeis.iter()
            .filter(|i| i.categoria == "Serviços" || i.categoria == "Energia")
            .copied().collect();
        self.lista_itens(ui, itens, true, true);
        if engine::sistema_atual() == Sistema::Windows {
            ui.add_space(14.0);
            titulo_secao(ui, "Apps pré-instalados removíveis (debloat)");
            ui.label(RichText::new(
                "Remover é risco médio: para voltar, só reinstalando pela Microsoft Store. Um a um, sem lista cega.")
                .size(13.0).color(TEXTO2));
            ui.add_space(8.0);
            if self.debloat.is_none() {
                if !self.carregando_debloat {
                    self.carregando_debloat = true;
                    let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                    std::thread::spawn(move || {
                        enviar(&tx, &ctx, Msg::Debloat(engine::debloat_instalados()));
                    });
                }
                ui.horizontal(|ui| {
                    spinner_arco(ui);
                    ui.label(RichText::new("Procurando apps instalados…").color(TEXTO2));
                });
            } else {
                match self.debloat.clone().unwrap_or(Err("erro".into())) {
                    Err(e) => {
                        ui.label(RichText::new(format!("Não consegui listar: {e}")).color(ERRO));
                    }
                    Ok(lista) if lista.is_empty() => {
                        ui.label(RichText::new("Nenhum app da lista segura está instalado.")
                            .size(14.0).color(TEXTO2));
                    }
                    Ok(lista) => {
                        for (pacote, nome) in lista {
                            egui::Frame::default().fill(SUPERFICIE).stroke(Stroke::new(1.0_f32, BORDA))
                                .rounding(Rounding::same(RAIO_CARTAO)).inner_margin(egui::Margin::same(12.0))
                                .show(ui, |ui| {
                                    ui.horizontal_top(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(RichText::new(nome).size(14.0).strong().color(TEXTO));
                                            ui.label(RichText::new(pacote).size(11.0).color(MUTED).monospace());
                                        });
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                                            if self.confirmar_remover == Some(pacote) {
                                                if botao_principal(ui, "Remover de verdade", !self.ocupado).clicked() {
                                                    self.confirmar_remover = None;
                                                    self.ocupado = true;
                                                    self.terminal_aberto = true;
                                                    let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
                                                    std::thread::spawn(move || {
                                                        let (tx2, ctx2) = (tx.clone(), ctx.clone());
                                                        let mut cb = move |ev: Evento| {
                                                            let (tag, texto) = tag_evento(ev);
                                                            enviar(&tx2, &ctx2, Msg::Term(tag, texto));
                                                        };
                                                        let msg = engine::debloat_remover_com_eventos(pacote, &mut cb)
                                                            .unwrap_or_else(|e| format!("Falhou: {e}"));
                                                        enviar(&tx, &ctx, Msg::Term("OK", msg.clone()));
                                                        enviar(&tx, &ctx, Msg::Fim(msg, false, true));
                                                    });
                                                }
                                                if ui.small_button("Cancelar").clicked() {
                                                    self.confirmar_remover = None;
                                                }
                                            } else if botao_secundario(ui, "Remover", !self.ocupado).clicked() {
                                                self.confirmar_remover = Some(pacote);
                                            }
                                        });
                                    });
                                });
                            ui.add_space(6.0);
                        }
                    }
                }
            }
        }
    }

    fn tela_atualizacoes(&mut self, ui: &mut egui::Ui) {
        if engine::sistema_atual() == Sistema::Windows {
            cabecalho(ui, "Atualizações",
                "Pausar com prazo e política oficial — nunca matar serviço no escuro.");
            egui::Frame::default().fill(ACENTO_FUNDO).stroke(Stroke::new(1.0_f32, AVISO))
                .rounding(Rounding::same(RAIO_CARTAO)).inner_margin(egui::Margin::same(14.0))
                .show(ui, |ui| {
                    ui.label(RichText::new("Aviso importante").size(15.0).strong().color(AVISO));
                    ui.label(RichText::new(
                        "Pausar ou desativar atualização atrasa correção de segurança. A pausa aqui tem \
                         prazo (35 dias) e volta sozinha; o resto só use se você confere update manualmente. \
                         Nenhum destes itens entra em preset.")
                        .size(13.0).color(TEXTO2));
                    ui.hyperlink_to("Abrir Windows Update nas Configurações", "ms-settings:windowsupdate");
                });
            ui.add_space(12.0);
        } else {
            cabecalho(ui, "Atualizações",
                "Atualizar pelo caminho oficial da sua distro e do Flatpak — nada de pausar \
                 correção de segurança no escuro.");
            ui.label(RichText::new(format!(
                "Distro detectada: {}. O comando exato aparece na simulação, a saída roda \
                 ao vivo no terminal e atualização não se desfaz por aqui.",
                engine::familia_distro().rotulo()))
                .size(13.0).color(TEXTO2));
            ui.add_space(12.0);
        }
        let itens: Vec<&'static Item> = self.compativeis.iter()
            .filter(|i| i.categoria == "Atualizações").copied().collect();
        self.lista_itens(ui, itens, false, true);
    }

    fn tela_correcoes(&mut self, ui: &mut egui::Ui) {
        if engine::sistema_atual() == Sistema::Windows {
            cabecalho(ui, "Correções",
                "Reparos oficiais da Microsoft e faxina estreita de registro, com simulação e terminal.");
            ui.label(RichText::new(
                "Nada de script copiado de utilitário de terceiro: SFC, DISM, wsreset e netsh são \
                 ferramentas do próprio Windows. Registro aqui é só histórico/MRU e Run inválido, \
                 com backup exportado — ganho de desempenho praticamente nenhum, e dizemos isso.")
                .size(13.0).color(TEXTO2));
        } else {
            cabecalho(ui, "Correções",
                "Reparos oficiais do próprio Linux, com simulação e terminal.");
            ui.label(RichText::new(
                "Nada de script copiado de utilitário de terceiro: fc-cache e flatpak repair são \
                 ferramentas do próprio sistema. Correção aqui é cache e instalação quebrada, \
                 não tweak de desempenho — e dizemos isso.")
                .size(13.0).color(TEXTO2));
        }
        ui.add_space(10.0);
        let itens: Vec<&'static Item> = self.compativeis.iter()
            .filter(|i| i.categoria == "Correções" || i.id == "limpeza-update-cache")
            .copied().collect();
        self.lista_itens(ui, itens, false, true);
    }

    fn tela_backup(&mut self, ui: &mut egui::Ui) {
        cabecalho(ui, "Backup e desfazer",
            "Cada aplicação guarda o estado anterior antes de mudar qualquer coisa.");
        egui::Frame::default().fill(SUPERFICIE).stroke(Stroke::new(1.0_f32, BORDA))
            .rounding(Rounding::same(RAIO_CARTAO)).inner_margin(egui::Margin::same(14.0))
            .show(ui, |ui| {
                ui.label(RichText::new(format!("Arquivo: {}", backup::backup_path().display()))
                    .size(13.0).color(TEXTO2));
                ui.label(RichText::new(if self.backup_cache.is_empty() {
                    "Vazio: nenhuma alteração aplicada por este programa ainda.".to_string()
                } else {
                    format!("{} registro(s) guardado(s) para desfazer.", self.backup_cache.len())
                }).size(14.0).color(TEXTO));
            });
        ui.add_space(12.0);
        if !self.backup_cache.is_empty() {
            if self.confirmar_desfazer_tudo {
                ui.label(RichText::new("Voltar tudo ao estado anterior ao BananaOptimizer?")
                    .size(14.0).color(AVISO).strong());
                ui.horizontal(|ui| {
                    if botao_principal(ui, "Sim, desfazer tudo", !self.ocupado).clicked() {
                        self.confirmar_desfazer_tudo = false;
                        // tem_backup lê o arquivo uma vez por item aqui (clique, não frame).
                        let ids: Vec<&'static str> = self.compativeis.iter()
                            .filter(|i| engine::tem_backup(i)).map(|i| i.id).collect();
                        self.desfazer_ids(ids, "Desfazendo tudo");
                    }
                    if ui.small_button("Cancelar").clicked() {
                        self.confirmar_desfazer_tudo = false;
                    }
                });
            } else if botao_secundario(ui, "Desfazer tudo", !self.ocupado).clicked() {
                self.confirmar_desfazer_tudo = true;
            }
            ui.add_space(14.0);
            titulo_secao(ui, "Registros guardados");
            ui.add_space(6.0);
            for (chave, valor) in &self.backup_cache {
                ui.label(RichText::new(format!("{chave} = {valor}"))
                    .size(12.5).color(MUTED).monospace());
            }
        }
    }

    fn tela_sobre(&mut self, ui: &mut egui::Ui) {
        cabecalho(ui, "Sobre e limites",
            "O que o BananaOptimizer faz — e o que ele se recusa a fazer.");
        let n_windows = catalog::CATALOGO.iter()
            .filter(|i| i.sistema == Sistema::Windows).count();
        let n_linux = catalog::CATALOGO.iter()
            .filter(|i| i.sistema == Sistema::Linux).count();
        ui.label(RichText::new(format!(
            "Versão {} • leve, portátil, sem conta, sem telemetria. Catálogo com aba Windows              ({} opções) e aba Linux ({} opções), cada uma só com ajuste do seu sistema.",
            env!("CARGO_PKG_VERSION"), n_windows, n_linux))
            .size(14.0).color(TEXTO2));
        ui.add_space(12.0);
        titulo_secao(ui, "O que não fazemos, e por quê");
        ui.add_space(8.0);
        for (mito, motivo) in catalog::NAO_FAZ {
            egui::Frame::default().fill(SUPERFICIE).stroke(Stroke::new(1.0_f32, BORDA))
                .rounding(Rounding::same(RAIO_CARTAO)).inner_margin(egui::Margin::same(12.0))
                .show(ui, |ui| {
                    ui.label(RichText::new(*mito).size(14.0).strong().color(TEXTO));
                    ui.label(RichText::new(*motivo).size(13.0).color(TEXTO2));
                });
            ui.add_space(6.0);
        }
    }
}

impl App {
    fn painel_terminal(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            // Cabeçalho de janela de terminal, como no site: três pontos
            // discretos, título em fonte mono e nada de enfeite além disso.
            for cor in [
                Color32::from_rgb(0xE0, 0x6C, 0x5F),
                ACENTO,
                SUCESSO,
            ] {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::splat(11.0), egui::Sense::hover());
                ui.painter().circle_filled(rect.center(), 5.5, cor);
            }
            ui.add_space(4.0);
            logo(ui, 18.0);
            ui.label(RichText::new("Terminal ao vivo")
                .size(13.0).strong().color(TEXTO).monospace());
            ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                .size(11.0).color(MUTED).monospace());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Fechar").clicked() {
                    self.terminal_aberto = false;
                }
                if ui.small_button("Limpar vista").clicked() {
                    self.terminal.clear();
                }
                if ui.small_button("Copiar log").clicked() {
                    let texto: Vec<String> = self.terminal.iter()
                        .map(|l| format!("[{}] {} {}", l.tag, l.tempo, l.texto)).collect();
                    ui.ctx().copy_text(texto.join("\n"));
                }
            });
        });
        ui.add_space(4.0);
        egui::Frame::default().fill(TERM_FUNDO).stroke(Stroke::new(1.0_f32, BORDA))
            .rounding(Rounding::same(RAIO_CARTAO)).inner_margin(egui::Margin::same(16.0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(RichText::new("banana@optimizer")
                                .size(12.5).color(SUCESSO).monospace().strong());
                            ui.label(RichText::new("~ %")
                                .size(12.5).color(TERM_DIM).monospace());
                            ui.label(RichText::new(if self.terminal.is_empty() {
                                "aguardando simulação…"
                            } else {
                                "comandos reais executados"
                            }).size(12.5).color(TERM_TEXTO).monospace());
                        });
                        if self.terminal.is_empty() {
                            ui.label(RichText::new(
                                "Nada executado ainda. Simule ou aplique algo: cada comando aparece aqui.")
                                .size(12.5).color(TERM_DIM).monospace());
                        }
                        for linha in &self.terminal {
                            let cor_tag = match linha.tag {
                                "OK" => SUCESSO,
                                "ERRO" => ERRO,
                                "CMD" => ACENTO,
                                "SIM" => INFO,
                                _ => AVISO,
                            };
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                ui.label(RichText::new(format!("[{}]", linha.tag))
                                    .size(12.5).color(cor_tag).monospace().strong());
                                ui.label(RichText::new(&linha.tempo)
                                    .size(12.5).color(TERM_DIM).monospace());
                                ui.label(RichText::new(&linha.texto)
                                    .size(12.5).color(TERM_TEXTO).monospace());
                            });
                        }
                    });
            });
    }

    fn janela_simulacao(&mut self, ctx: &egui::Context) {
        let Some(sim) = &self.simulacao else { return };
        // Dados copiados para não segurar borrow durante os cliques.
        let ids = sim.ids.clone();
        let linhas = sim.linhas.clone();
        let preset_id = sim.preset;
        let ja_ativas = sim.ja_ativas.clone();
        let avisos = sim.avisos.clone();
        let mut fechar = false;
        let mut aplicar = false;
        let mut reabrir = false;
        // Itens que exigem elevação com o app aberto sem ela: avisar
        // ANTES, com o caminho certo, em vez de falhar um por um.
        let sem_elevacao = engine::sistema_atual() == Sistema::Windows
            && self.eh_admin == Some(false);
        let ids_admin: Vec<&'static str> = if sem_elevacao {
            ids.iter().copied()
                .filter(|id| catalog::buscar(id).map(|i| i.admin).unwrap_or(false))
                .collect()
        } else { Vec::new() };
        let ids_sem_admin: Vec<&'static str> = ids.iter().copied()
            .filter(|id| !ids_admin.contains(id)).collect();
        let mut alternar_extra: Option<&'static str> = None;
        let largura = (ctx.screen_rect().width() - 32.0).clamp(320.0, 760.0);
        egui::Window::new("Confira antes de aplicar")
            .collapsible(false)
            .resizable(true)
            .default_width(largura)
            .max_width(largura)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                etiqueta(ui, if self.modo_simples {
                    "PRÉVIA — nada foi alterado ainda"
                } else {
                    "SIMULAÇÃO — nada foi alterado"
                }, INFO);
                ui.add_space(6.0);
                ui.label(RichText::new(if self.modo_simples {
                    format!("{} coisa(s) vão acontecer, nesta lista. Só começa se você tocar em \u{201c}Fazer agora\u{201d}.", ids.len())
                } else {
                    format!("{} alteração(ões) congeladas nesta lista. O backup do estado anterior é criado antes de aplicar.", ids.len())
                }).size(13.0).color(TEXTO2));
                for aviso in &avisos {
                    ui.label(RichText::new(aviso).size(13.0).color(AVISO));
                }
                if !ja_ativas.is_empty() {
                    let nomes: Vec<&str> = ja_ativas.iter()
                        .filter_map(|id| catalog::buscar(id)).map(|i| i.nome).collect();
                    ui.label(RichText::new(if self.modo_simples {
                        format!("{} já estava(m) assim neste PC, então não precisa mexer.", nomes.len())
                    } else {
                        format!("Já ativas (fora da seleção): {}", nomes.join("; "))
                    }).size(12.0).color(MUTED));
                }
                ui.add_space(8.0);
                egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                    for (id, linhas_item) in &linhas {
                        if let Some(item) = catalog::buscar(id) {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(item.nome).size(14.0).strong().color(TEXTO));
                                if !self.modo_simples {
                                    etiqueta(ui, item.risco.rotulo(),
                                        if item.risco == Risco::Seguro { SUCESSO } else { AVISO });
                                    if item.admin { etiqueta(ui, "administrador", AVISO); }
                                }
                            });
                            if self.modo_simples
                                && !matches!(item.acao, catalog::Acao::Limpeza(_)) {
                                // Linguagem comum no lugar do comando técnico;
                                // o detalhe completo fica no modo avançado.
                                ui.label(RichText::new(item.descricao).size(13.0).color(TEXTO2));
                            } else {
                                for linha in linhas_item {
                                    let texto = RichText::new(linha).size(12.5).color(TEXTO2);
                                    ui.label(if self.modo_simples { texto } else { texto.monospace() });
                                }
                            }
                            ui.add_space(8.0);
                        }
                    }
                });
                if let Some(pid) = preset_id.filter(|_| !self.modo_simples) {
                    if let Some(def) = catalog::preset_def(pid) {
                        let extras: Vec<&'static Item> = def.extras.iter()
                            .filter_map(|id| catalog::buscar(id))
                            .filter(|i| engine::compativel(i)).collect();
                        if !extras.is_empty() {
                            ui.separator();
                            ui.label(RichText::new(
                                "Extras de risco médio (nunca pré-marcados — opte um a um)")
                                .size(13.0).strong().color(AVISO));
                            for item in extras {
                                let mut marcado = ids.contains(&item.id);
                                ui.horizontal_wrapped(|ui| {
                                    if ui.checkbox(&mut marcado, "").changed() {
                                        alternar_extra = Some(item.id);
                                    }
                                    ui.label(RichText::new(item.nome).size(13.0).color(TEXTO));
                                    etiqueta(ui, "risco médio", AVISO);
                                });
                                ui.label(RichText::new(format!("Aviso: {}", item.aviso))
                                    .size(11.0).color(MUTED));
                            }
                        }
                    }
                }
                if !ids_admin.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new(format!(
                        "{} item(ns) desta lista precisa(m) de administrador e o \
                         BananaOptimizer está aberto sem elevação — sem isso eles não \
                         aplicam. Reabra como administrador (o Windows confirma uma vez) \
                         ou aplique agora só os {} que não precisam.",
                        ids_admin.len(), ids_sem_admin.len()))
                        .size(13.0).color(AVISO));
                }
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if !ids_admin.is_empty() {
                        if botao_principal(ui, "Reabrir como administrador",
                            !self.ocupado).clicked() {
                            reabrir = true;
                        }
                        if botao_secundario(ui, &format!(
                            "Aplicar só os {} sem administrador", ids_sem_admin.len()),
                            !self.ocupado && !ids_sem_admin.is_empty()).clicked() {
                            aplicar = true;
                        }
                    } else if botao_principal(ui, if self.modo_simples { "Fazer agora" } else { "Aplicar agora" },
                        !self.ocupado).clicked() {
                        aplicar = true;
                    }
                    if botao_secundario(ui, if self.modo_simples { "Voltar" } else { "Voltar e ajustar" },
                        true).clicked() {
                        fechar = true;
                    }
                });
            });
        if let Some(extra) = alternar_extra {
            let mut novos = ids.clone();
            if novos.contains(&extra) {
                novos.retain(|id| *id != extra);
                self.selecionados.remove(extra);
            } else {
                novos.push(extra);
                self.selecionados.insert(extra);
            }
            self.simulacao = None;
            self.simular_ids(novos, preset_id, ja_ativas, avisos);
        } else if fechar {
            self.simulacao = None;
        } else if reabrir {
            self.reabrir_admin(ctx);
        } else if aplicar {
            // Com itens admin sem elevação, o botão secundário aplica
            // só os que não precisam; sem esse caso, ids inteiros.
            self.aplicar_ids(if ids_admin.is_empty() { ids } else { ids_sem_admin });
        }
    }

    fn janela_instalar(&mut self, ctx: &egui::Context) {
        if !self.confirmar_instalar {
            return;
        }
        let ids: Vec<&'static str> = self.inst_confirmar.clone();
        let mut fechar = false;
        let mut instalar = false;
        let largura = (ctx.screen_rect().width() - 32.0).clamp(320.0, 680.0);
        egui::Window::new("Confira antes de instalar")
            .collapsible(false)
            .resizable(true)
            .default_width(largura)
            .max_width(largura)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(RichText::new(format!(
                    "{} programa(s), um a um pelo caminho oficial de cada um. Falhar um não para os outros; dá para cancelar entre programas.",
                    ids.len())).size(13.0).color(TEXTO2));
                ui.add_space(8.0);
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    for id in &ids {
                        let (nome, comando) =
                            if let Some(inst) = catalog::INSTALADORES.iter().find(|i| i.id == *id) {
                                (inst.nome, format!(
                                    "winget install --id {} -e --silent --accept-package-agreements --accept-source-agreements",
                                    inst.id))
                            } else if let Some(inst) = catalog::INSTALADORES_LINUX.iter().find(|i| i.id == *id) {
                                (inst.nome, engine::comando_flatpak_texto(inst.id))
                            } else if let Some(pacote) = catalog::PACOTES_DISTRO.iter().find(|p| p.id == *id) {
                                (pacote.nome, engine::comando_distro_texto(pacote.id))
                            } else {
                                (*id, "fora do catálogo".to_string())
                            };
                        ui.label(RichText::new(nome).size(14.0).strong().color(TEXTO));
                        ui.label(RichText::new(comando).size(12.5).color(TEXTO2).monospace());
                    }
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if botao_principal(ui, "Instalar agora", !self.ocupado).clicked() {
                        instalar = true;
                    }
                    if botao_secundario(ui, "Voltar", true).clicked() {
                        fechar = true;
                    }
                });
            });
        if fechar {
            self.confirmar_instalar = false;
        } else if instalar {
            self.instalar_ids(ids);
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tratar_mensagens();
        if self.ocupado || self.simulando {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }
        let largura = ctx.screen_rect().width();
        let modal_aberto = self.simulacao.is_some() || self.confirmar_instalar;

        // Topo: assinatura + busca sempre visível + terminal
        egui::TopBottomPanel::top("topo")
            .frame(egui::Frame::default().fill(FUNDO)
                .inner_margin(egui::Margin::symmetric(14.0, 10.0)))
            .show(ctx, |ui| {
              egui::Frame::default().fill(LATERAL)
                .stroke(Stroke::new(1.0_f32, BORDA))
                .rounding(Rounding::same(RAIO_CARTAO))
                .inner_margin(egui::Margin::symmetric(16.0, 10.0))
                .show(ui, |ui| {
                ui.horizontal(|ui| {
                    logo(ui, 30.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.label(RichText::new("Banana").size(16.0).strong().color(TEXTO));
                        ui.label(RichText::new("Optimizer").size(16.0).color(MUTED));
                    });
                    if largura >= 820.0 {
                        ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                            .size(11.0).color(MUTED));
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if ui.selectable_label(self.modo_simples, "Simples").clicked()
                            && !self.modo_simples {
                            self.modo_simples = true;
                            self.terminal_aberto = false;
                            if !self.tela_visivel(self.tela) {
                                self.tela = Tela::Inicio;
                            }
                        }
                        if ui.selectable_label(!self.modo_simples, "Avançado").clicked() {
                            self.modo_simples = false;
                        }
                    });
                    if !self.modo_simples {
                        let busca_w = (largura * 0.32).clamp(100.0, 340.0);
                        let resp = ui.add(egui::TextEdit::singleline(&mut self.busca)
                            .hint_text("Buscar ajuste — jogo, rede, privacidade…")
                            .desired_width(busca_w));
                        if resp.changed() && !self.busca.is_empty() {
                            self.tela = Tela::Ajustes;
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !self.modo_simples {
                            let rotulo = if self.terminal_aberto { "Fechar terminal" } else { "Terminal" };
                            if botao_secundario(ui, rotulo, true).clicked() {
                                self.terminal_aberto = !self.terminal_aberto;
                            }
                        }
                        if !self.modo_simples && largura >= 820.0
                            && self.eh_admin == Some(true) {
                            etiqueta(ui, "administrador", ACENTO);
                        }
                        if engine::sistema_atual() == Sistema::Windows
                            && self.eh_admin == Some(false)
                            && botao_secundario(ui, "Reabrir como administrador", !self.ocupado).clicked() {
                            self.reabrir_admin(ctx);
                        }
                        if !self.modo_simples && largura >= 820.0
                            && !self.backup_cache.is_empty() {
                            etiqueta(ui, "backup ativo", SUCESSO);
                        }
                    });
                });
                });
            });

        // Janela estreita: navegação vira chips horizontais
        if largura < 680.0 {
            egui::TopBottomPanel::top("chips")
                .frame(egui::Frame::default().fill(FUNDO)
                    .inner_margin(egui::Margin::symmetric(14.0, 2.0)))
                .show(ctx, |ui| {
                    egui::ScrollArea::horizontal().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (tela, nome, _) in TELAS {
                                if !self.tela_visivel(tela) { continue; }
                                let nome = self.nome_tela(tela, nome);
                                if ui.add_enabled(!self.ocupado && !modal_aberto,
                                    egui::SelectableLabel::new(self.tela == tela, nome)).clicked() {
                                    self.tela = tela;
                                }
                            }
                        });
                    });
                });
        }

        // Rodapé contextual: progresso ou ações da seleção
        if self.progresso.is_some()
            || (!self.modo_simples && !self.selecionados.is_empty()) {
            egui::TopBottomPanel::bottom("rodape")
                .frame(egui::Frame::default().fill(FUNDO)
                    .inner_margin(egui::Margin::symmetric(14.0, 10.0)))
                .show(ctx, |ui| {
                  egui::Frame::default().fill(LATERAL)
                    .stroke(Stroke::new(1.0_f32, BORDA))
                    .rounding(Rounding::same(RAIO_CARTAO))
                    .inner_margin(egui::Margin::symmetric(16.0, 12.0))
                    .show(ui, |ui| {
                    if let Some(p) = self.progresso.clone() {
                        ui.horizontal(|ui| {
                            spinner_arco(ui);
                            ui.label(RichText::new(format!(
                                "{} — {}/{} • atual: {} • ✓ {} • ✗ {}",
                                p.titulo, p.feitos, p.total, p.atual, p.ok, p.falhas))
                                .size(13.0).color(TEXTO2));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if botao_secundario(ui, "Cancelar", true).clicked() {
                                    self.cancelar.store(true, Ordering::SeqCst);
                                    self.log("FIM",
                                        "cancelamento pedido: o item atual termina, os próximos não rodam".into());
                                }
                            });
                        });
                        let fracao = if p.total > 0 {
                            p.feitos as f32 / p.total as f32
                        } else {
                            0.0
                        };
                        ui.add(egui::ProgressBar::new(fracao).fill(ACENTO)
                            .text(format!("{}/{}", p.feitos, p.total)));
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            let reiniciar = self.selecionados.iter()
                                .filter(|id| catalog::buscar(id).map(|i| i.reiniciar).unwrap_or(false))
                                .count();
                            ui.label(RichText::new(format!(
                                "{} alteração(ões) selecionada(s){}",
                                self.selecionados.len(),
                                if reiniciar > 0 {
                                    format!(" • {reiniciar} pode(m) pedir reiniciar")
                                } else {
                                    String::new()
                                })).size(13.0).color(TEXTO2));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if botao_principal(ui, "Simular alterações",
                                    !self.ocupado && !self.simulando && !modal_aberto).clicked() {
                                    self.simular_selecionados();
                                }
                                if botao_secundario(ui, "Limpar seleção", !self.ocupado).clicked() {
                                    self.selecionados.clear();
                                    self.simulacao = None;
                                }
                            });
                        });
                    }
                    });
                });
        }

        // Terminal: direito em janela larga, inferior nas outras
        if self.terminal_aberto && largura >= 1500.0 {
            egui::SidePanel::right("terminal")
                .exact_width(420.0)
                .resizable(false)
                .frame(egui::Frame::default().fill(FUNDO)
                    .inner_margin(egui::Margin::same(12.0)))
                .show(ctx, |ui| self.painel_terminal(ui));
        } else if self.terminal_aberto {
            egui::TopBottomPanel::bottom("terminal")
                .exact_height(240.0)
                .frame(egui::Frame::default().fill(FUNDO)
                    .inner_margin(egui::Margin::symmetric(14.0, 10.0)))
                .show(ctx, |ui| self.painel_terminal(ui));
        }

        // Lateral responsiva: 216 → 184 → rail 56 com tooltip
        if largura >= 680.0 {
            let (largura_lateral, rail) = if largura >= 1024.0 {
                (216.0, false)
            } else if largura >= 820.0 {
                (184.0, false)
            } else {
                (56.0, true)
            };
            egui::SidePanel::left("lateral")
                .exact_width(largura_lateral)
                .resizable(false)
                .frame(egui::Frame::default().fill(FUNDO)
                    .inner_margin(egui::Margin::symmetric(12.0, 2.0)))
                .show(ctx, |ui| {
                  egui::Frame::default().fill(LATERAL)
                    .stroke(Stroke::new(1.0_f32, BORDA))
                    .rounding(Rounding::same(RAIO_JANELA))
                    .inner_margin(egui::Margin::same(10.0))
                    .show(ui, |ui| {
                    ui.set_min_height((ui.available_height() - 20.0).max(0.0));
                    if !rail {
                        ui.label(RichText::new("Menu").size(10.5).color(MUTED).strong());
                        ui.add_space(6.0);
                    }
                    for (tela, nome, sigla) in TELAS {
                        if !self.tela_visivel(tela) { continue; }
                        let nome = self.nome_tela(tela, nome);
                        let ativo = self.tela == tela;
                        let largura_item = (largura_lateral - 44.0).max(36.0);
                        let (rect, resp) = ui.allocate_exact_size(
                            Vec2::new(largura_item, 44.0),
                            egui::Sense::click(),
                        );
                        if ui.is_rect_visible(rect) {
                            let fundo = if ativo {
                                ACENTO_FUNDO
                            } else if resp.hovered() {
                                ELEVADO
                            } else {
                                Color32::TRANSPARENT
                            };
                            let painter = ui.painter();
                            painter.rect(
                                rect,
                                Rounding::same(12.0),
                                fundo,
                                if ativo {
                                    Stroke::new(1.0_f32, ACENTO)
                                } else {
                                    Stroke::NONE
                                },
                            );
                            // Azulejo do ícone: sigla em mono sobre superfície.
                            let tile = egui::Rect::from_center_size(
                                egui::pos2(rect.left() + 22.0, rect.center().y),
                                Vec2::splat(30.0),
                            );
                            painter.rect(
                                tile,
                                Rounding::same(9.0),
                                if ativo { ACENTO } else { ELEVADO },
                                Stroke::new(1.0_f32, BORDA),
                            );
                            painter.text(
                                tile.center(),
                                egui::Align2::CENTER_CENTER,
                                sigla,
                                egui::FontId::monospace(11.0),
                                if ativo { SOBRE_ACENTO } else { TEXTO2 },
                            );
                            if !rail {
                                painter.text(
                                    egui::pos2(rect.left() + 46.0, rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    nome,
                                    egui::FontId::proportional(14.0),
                                    if ativo { TEXTO } else { TEXTO2 },
                                );
                            }
                        }
                        let resp = resp
                            .on_hover_text(nome)
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        resp.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::SelectableLabel,
                                true,
                                ativo,
                                nome,
                            )
                        });
                        if resp.clicked() && !self.ocupado && !modal_aberto {
                            self.tela = tela;
                        }
                        ui.add_space(4.0);
                    }
                    if !rail && ui.available_height() > 170.0 {
                        ui.add_space(14.0);
                        cartao(false)
                            .inner_margin(egui::Margin::same(14.0))
                            .show(ui, |ui| {
                                ui.label(RichText::new("Tudo acontece no seu PC")
                                    .size(13.0).strong().color(TEXTO));
                                ui.label(RichText::new("Sem conta e sem enviar seus dados.")
                                    .size(11.5).color(MUTED));
                            });
                    }
                    });
                });
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(FUNDO)
                .inner_margin(egui::Margin::symmetric(26.0, 22.0)))
            .show(ctx, |ui| {
                ui.add_enabled_ui(!modal_aberto, |ui| {
                    let largura_conteudo = ui.available_width().min(1020.0);
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        ui.set_max_width(largura_conteudo);
                        match self.tela {
                            Tela::Inicio => self.tela_inicio(ui),
                            Tela::Instaladores => self.tela_instaladores(ui),
                            Tela::Ajustes => self.tela_ajustes(ui),
                            Tela::Configuracao => self.tela_configuracao(ui),
                            Tela::Atualizacoes => self.tela_atualizacoes(ui),
                            Tela::Correcoes => self.tela_correcoes(ui),
                            Tela::Backup => self.tela_backup(ui),
                            Tela::Sobre => self.tela_sobre(ui),
                        }
                    });
                });
            });

        self.janela_simulacao(ctx);
        self.janela_instalar(ctx);

        if let Some(resultado) = self.resultado.clone() {
            let mut fechar = false;
            let mut ver_backup = false;
            let largura_janela = (largura - 32.0).clamp(300.0, 560.0);
            egui::Window::new("Resultado")
                .collapsible(false)
                .resizable(false)
                .default_width(largura_janela)
                .max_width(largura_janela)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(RichText::new(&resultado).size(14.0).color(TEXTO));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if botao_principal(ui, "Concluir", true).clicked() {
                            fechar = true;
                        }
                        if botao_secundario(ui, "Ver backup e desfazer", true).clicked() {
                            ver_backup = true;
                        }
                    });
                });
            if ver_backup {
                self.tela = Tela::Backup;
                fechar = true;
            }
            if fechar {
                self.resultado = None;
            }
        }
    }
}

/// Ícone do programa: arco crescente banana sobre grafite, gerado em código
/// (sem arquivo externo). Usado na janela e na barra de tarefas; o .ico em
/// assets/ é a mesma arte para o executável/atalho no Windows.
fn icone_programa() -> egui::IconData {
    const N: u32 = 64;
    let mut rgba = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 / N as f32, y as f32 / N as f32);
            // fundo arredondado grafite
            let (cx, cy) = (fx - 0.5, fy - 0.5);
            let dentro = cx.abs() < 0.5 && cy.abs() < 0.5
                && (cx.abs() < 0.38 || cy.abs() < 0.38
                    || (cx.abs() - 0.38).powi(2) + (cy.abs() - 0.38).powi(2) < 0.12_f32.powi(2));
            // crescente: círculo grande menos círculo deslocado
            let d1 = ((fx - 0.46).powi(2) + (fy - 0.54).powi(2)).sqrt();
            let d2 = ((fx - 0.62).powi(2) + (fy - 0.38).powi(2)).sqrt();
            let px: [u8; 4] = if !dentro {
                [0, 0, 0, 0]
            } else if d1 < 0.34 && d2 > 0.30 {
                [0xEB, 0xC3, 0x3F, 255]
            } else {
                [0x16, 0x15, 0x13, 255]
            };
            rgba.extend_from_slice(&px);
        }
    }
    egui::IconData { rgba, width: N, height: N }
}

pub fn run() -> i32 {
    #[cfg(windows)]
    esconder_console();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1240.0, 800.0])
            .with_min_inner_size([640.0, 480.0])
            .with_title("BananaOptimizer")
            .with_icon(icone_programa()),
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
