//! Catálogo declarativo de otimizações (v3).
//! Regra da casa: nenhum item entra sem explicação em português claro,
//! ganho honesto declarado, risco e desfazer (ou aviso claro de que é
//! limpeza sem desfazer, sempre com prévia). Nada de tweak milagroso:
//! sem desativar Defender/Update, sem limpador de registro/RAM.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Risco {
    Seguro,
    Moderado,
}

impl Risco {
    pub fn rotulo(self) -> &'static str {
        match self {
            Risco::Seguro => "risco baixo",
            Risco::Moderado => "risco médio",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sistema {
    Windows,
    Linux,
}

impl Sistema {
    pub fn rotulo(self) -> &'static str {
        match self {
            Sistema::Windows => "Windows",
            Sistema::Linux => "Linux",
        }
    }
}

/// Valor gravado no registro do Windows ao aplicar.
#[derive(Clone, Copy)]
pub enum Valor {
    Dword(u32),
    Texto(&'static str),
}

impl Valor {
    pub fn mostrar(self) -> String {
        match self {
            Valor::Dword(n) => n.to_string(),
            Valor::Texto(s) => format!("\"{s}\""),
        }
    }
}

pub struct RegVal {
    pub chave: &'static str,
    /// Nome do valor; "@" significa o valor padrão da chave (/ve).
    pub nome: &'static str,
    pub valor: Valor,
}

/// Pastas de limpeza com prévia obrigatória.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PastaLimpeza {
    TempUsuario,
    TempWindows,
    Miniaturas,
    ShaderCache,
    CrashDumps,
    CacheWindowsUpdate,
    CacheLinux,
    MiniaturasLinux,
}

pub enum Acao {
    /// Grava valores no registro; backup guarda o estado anterior de cada um.
    Registro(&'static [RegVal]),
    PlanoAltoDesempenho,
    /// Serviços para inicialização Manual (nunca Desativado).
    ServicosManual(&'static [&'static str]),
    HibernacaoOff,
    Limpeza(PastaLimpeza),
    /// gsettings: schema, chave, valor ao aplicar, valor ao desfazer.
    GSettings(&'static str, &'static str, &'static str, &'static str),
    /// Pausa o Windows Update por prazo (valores de pausa suportados em
    /// HKLM\...\WindowsUpdate\UX\Settings). Desfazer retoma na hora.
    PausarUpdate,
    /// Limpeza estreita de históricos/MRU conhecidos, com exportação .reg
    /// de backup antes e restauração no desfazer. Não é "limpador de
    /// registro" genérico: só chaves de histórico listadas no motor.
    LimparHistoricos,
    /// Remove da inicialização (Run do usuário) só entradas cujo arquivo
    /// não existe mais, com backup do comando original.
    RunInvalido,
    /// Otimização oficial do disco C:: SSD recebe só TRIM (retrim),
    /// HD recebe desfragmentação. Tipo desconhecido = não roda.
    OtimizarDisco,
    /// Comandos do próprio sistema. Desfazer vazio = ação única sem desfazer.
    Comando {
        aplicar: &'static [&'static [&'static str]],
        desfazer: &'static [&'static [&'static str]],
        rotulo: &'static str,
    },
}

impl Acao {
    pub fn tem_desfazer(&self) -> bool {
        match self {
            Acao::Limpeza(_) | Acao::OtimizarDisco => false,
            Acao::Comando { desfazer, .. } => !desfazer.is_empty(),
            _ => true,
        }
    }
}

pub struct Item {
    pub id: &'static str,
    pub nome: &'static str,
    pub categoria: &'static str,
    pub risco: Risco,
    pub sistema: Sistema,
    pub admin: bool,
    pub reiniciar: bool,
    pub descricao: &'static str,
    pub ganho: &'static str,
    pub aviso: &'static str,
    pub acao: Acao,
}

const fn rv(chave: &'static str, nome: &'static str, valor: u32) -> RegVal {
    RegVal { chave, nome, valor: Valor::Dword(valor) }
}
const fn rt(chave: &'static str, nome: &'static str, valor: &'static str) -> RegVal {
    RegVal { chave, nome, valor: Valor::Texto(valor) }
}

const ADV: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const CDM: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";

// ---------- Privacidade ----------
static SEM_SUGESTOES: &[RegVal] = &[
    rv(CDM, "SubscribedContent-338387Enabled", 0),
    rv(CDM, "SubscribedContent-338388Enabled", 0),
    rv(CDM, "SubscribedContent-353694Enabled", 0),
    rv(CDM, "SubscribedContent-353696Enabled", 0),
    rv(CDM, "SubscribedContent-310093Enabled", 0),
    rv(CDM, "SilentInstalledAppsEnabled", 0),
    rv(CDM, "ContentDeliveryAllowed", 0),
    rv(ADV, "Start_IrisRecommendations", 0),
];
static PRIVACIDADE: &[RegVal] = &[
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", 0),
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", 0),
    rv(ADV, "Start_TrackProgs", 0),
    rv(CDM, "RotatingLockScreenEnabled", 0),
    rv(CDM, "RotatingLockScreenOverlayEnabled", 0),
];
static TELEMETRIA: &[RegVal] = &[
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", 1),
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection", "MaxTelemetryAllowed", 1),
];
static HISTORICO_ATIVIDADE: &[RegVal] = &[
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\Windows\System", "PublishUserActivities", 0),
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\Windows\System", "UploadUserActivities", 0),
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\Windows\System", "EnableActivityFeed", 0),
];
static DIGITACAO: &[RegVal] = &[
    rv(r"HKCU\Software\Microsoft\Input\TIPC", "Enabled", 0),
    rv(r"HKCU\Software\Microsoft\InputPersonalization", "RestrictImplicitTextCollection", 1),
    rv(r"HKCU\Software\Microsoft\InputPersonalization", "RestrictImplicitInkCollection", 1),
    rv(r"HKCU\Software\Microsoft\InputPersonalization\TrainedDataStore", "HarvestContacts", 0),
];
static FEEDBACK: &[RegVal] = &[
    rv(r"HKCU\Software\Microsoft\Siuf\Rules", "NumberOfSIUFInPeriod", 0),
];
static IDIOMA_WEB: &[RegVal] = &[
    rv(r"HKCU\Control Panel\International\User Profile", "HttpAcceptLanguageOptOut", 1),
];
static COPILOT: &[RegVal] = &[
    rv(r"HKCU\Software\Policies\Microsoft\Windows\WindowsCopilot", "TurnOffWindowsCopilot", 1),
    rv(ADV, "ShowCopilotButton", 0),
];
static CORTANA_WEB: &[RegVal] = &[
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\Windows\Windows Search", "AllowCortana", 0),
    rv(r"HKCU\Software\Policies\Microsoft\Windows\Explorer", "DisableSearchBoxSuggestions", 1),
];
static DESTAQUES_BUSCA: &[RegVal] = &[
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\SearchSettings", "IsDynamicSearchBoxEnabled", 0),
];

// ---------- Jogos e desempenho ----------
static GAME_MODE: &[RegVal] = &[
    rv(r"HKCU\Software\Microsoft\GameBar", "AutoGameModeEnabled", 1),
    rv(r"HKCU\Software\Microsoft\GameBar", "AllowAutoGameMode", 1),
];
static GAME_DVR: &[RegVal] = &[
    rv(r"HKCU\System\GameConfigStore", "GameDVR_Enabled", 0),
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled", 0),
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\GameDVR", "HistoricalCaptureEnabled", 0),
];
static FSE: &[RegVal] = &[
    rv(r"HKCU\System\GameConfigStore", "GameDVR_FSEBehaviorMode", 2),
    rv(r"HKCU\System\GameConfigStore", "GameDVR_HonorUserFSEBehaviorMode", 1),
    rv(r"HKCU\System\GameConfigStore", "GameDVR_DXGIHonorFSEWindowsCompatible", 1),
];
static HAGS: &[RegVal] = &[
    rv(r"HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode", 2),
];
static POWER_THROTTLING: &[RegVal] = &[
    rv(r"HKLM\SYSTEM\CurrentControlSet\Control\Power\PowerThrottling", "PowerThrottlingOff", 1),
];
static MOUSE: &[RegVal] = &[
    rt(r"HKCU\Control Panel\Mouse", "MouseSpeed", "0"),
    rt(r"HKCU\Control Panel\Mouse", "MouseThreshold1", "0"),
    rt(r"HKCU\Control Panel\Mouse", "MouseThreshold2", "0"),
];
static EFEITOS_VISUAIS: &[RegVal] = &[
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects", "VisualFXSetting", 2),
    rv(ADV, "TaskbarAnimations", 0),
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency", 0),
    rt(r"HKCU\Control Panel\Desktop\WindowMetrics", "MinAnimate", "0"),
];
static TRANSPARENCIA: &[RegVal] = &[
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "EnableTransparency", 0),
];
static MENUS_RAPIDOS: &[RegVal] = &[
    rt(r"HKCU\Control Panel\Desktop", "MenuShowDelay", "0"),
    rt(r"HKCU\Control Panel\Mouse", "MouseHoverTime", "0"),
];
static ATRASO_INICIALIZACAO: &[RegVal] = &[
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize", "StartupDelayInMSec", 0),
];
static APPS_SEGUNDO_PLANO: &[RegVal] = &[
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications", "GlobalUserDisabled", 1),
];

// ---------- Sistema e interface ----------
static EXTENSOES: &[RegVal] = &[rv(ADV, "HideFileExt", 0), rv(ADV, "Hidden", 1)];
static WIDGETS: &[RegVal] = &[rv(ADV, "TaskbarDa", 0), rv(ADV, "TaskbarMn", 0)];
static BUSCA_BARRA: &[RegVal] = &[rv(ADV, "SearchboxTaskbarMode", 0)];
static VISAO_TAREFAS: &[RegVal] = &[rv(ADV, "ShowTaskViewButton", 0)];
static MODO_ESCURO: &[RegVal] = &[
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme", 0),
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "SystemUsesLightTheme", 0),
];
static BARRA_ESQUERDA: &[RegVal] = &[rv(ADV, "TaskbarAl", 0)];
static RELOGIO_SEGUNDOS: &[RegVal] = &[rv(ADV, "ShowSecondsInSystemClock", 1)];
static FINALIZAR_TAREFA: &[RegVal] = &[
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings", "TaskbarEndTask", 1),
];
static MENU_CLASSICO: &[RegVal] = &[
    rt(r"HKCU\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32", "@", ""),
];
static EXPLORER_ESTE_PC: &[RegVal] = &[rv(ADV, "LaunchTo", 1)];
static RECENTES: &[RegVal] = &[
    rv(ADV, "Start_TrackDocs", 0),
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer", "ShowRecent", 0),
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer", "ShowFrequent", 0),
];
static NOTIF_SYNC: &[RegVal] = &[rv(ADV, "ShowSyncProviderNotifications", 0)];
static AREA_TRANSFERENCIA: &[RegVal] = &[
    rv(r"HKCU\Software\Microsoft\Clipboard", "EnableClipboardHistory", 1),
];
static CAMINHOS_LONGOS: &[RegVal] = &[
    rv(r"HKLM\SYSTEM\CurrentControlSet\Control\FileSystem", "LongPathsEnabled", 1),
];
static STATUS_DETALHADO: &[RegVal] = &[
    rv(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System", "VerboseStatus", 1),
];
static NUMLOCK: &[RegVal] = &[
    rt(r"HKCU\Control Panel\Keyboard", "InitialKeyboardIndicators", "2"),
];
static TECLAS_ADESIVAS: &[RegVal] = &[
    rt(r"HKCU\Control Panel\Accessibility\StickyKeys", "Flags", "506"),
];

// ---------- Rede ----------
static DELIVERY_OPT: &[RegVal] = &[
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization", "DODownloadMode", 0),
];
static LLMNR: &[RegVal] = &[
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\Windows NT\DNSClient", "EnableMulticast", 0),
];
static RECALL: &[RegVal] = &[
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsAI", "AllowRecallEnablement", 0),
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsAI", "DisableAIDataAnalysis", 1),
];
static LOCALIZACAO: &[RegVal] = &[
    rt(r"HKCU\Software\Microsoft\Windows\CurrentVersion\DeviceAccess\Global\{BFA794E4-F964-4FDB-90F6-51056BFE4B44}", "Value", "Deny"),
];
static CONSUMER_FEATURES: &[RegVal] = &[
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\Windows\CloudContent", "DisableWindowsConsumerFeatures", 1),
    rv(CDM, "SilentInstalledAppsEnabled", 0),
];
static EDGE_SEGUNDO_PLANO: &[RegVal] = &[
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\Edge", "StartupBoostEnabled", 0),
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\Edge", "BackgroundModeEnabled", 0),
];

static UPDATE_AUTO_OFF: &[RegVal] = &[
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU", "NoAutoUpdate", 1),
];
static LOJA_PAUSAR: &[RegVal] = &[
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\WindowsStore", "AutoDownload", 2),
];
static LOJA_DESATIVAR: &[RegVal] = &[
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\WindowsStore", "RemoveWindowsStore", 1),
];
static DOSVC: &[&str] = &["DoSvc"];

macro_rules! item {
    ($id:expr, $nome:expr, $cat:expr, $risco:expr, $admin:expr, $reiniciar:expr,
     $desc:expr, $ganho:expr, $aviso:expr, $acao:expr) => {
        Item {
            id: $id, nome: $nome, categoria: $cat, risco: $risco,
            sistema: Sistema::Windows, admin: $admin, reiniciar: $reiniciar,
            descricao: $desc, ganho: $ganho, aviso: $aviso, acao: $acao,
        }
    };
}
macro_rules! item_linux {
    ($id:expr, $nome:expr, $cat:expr, $risco:expr,
     $desc:expr, $ganho:expr, $aviso:expr, $acao:expr) => {
        Item {
            id: $id, nome: $nome, categoria: $cat, risco: $risco,
            sistema: Sistema::Linux, admin: false, reiniciar: false,
            descricao: $desc, ganho: $ganho, aviso: $aviso, acao: $acao,
        }
    };
}
use Risco::{Moderado, Seguro};

pub static CATALOGO: &[Item] = &[
    // ================= Privacidade =================
    item!("sem-sugestoes", "Desligar sugestões, anúncios e apps silenciosos", "Privacidade", Seguro, false, false,
        "Desliga conteúdo sugerido no Iniciar e na tela de bloqueio, dicas do Windows e apps que a Microsoft instala em silêncio. Não remove nenhum programa.",
        "menos ruído, notificação e app surpresa", "Nenhum. Desfazer religa tudo.",
        Acao::Registro(SEM_SUGESTOES)),
    item!("privacidade-basica", "Privacidade básica (anúncio, experiências, rastreio)", "Privacidade", Seguro, false, false,
        "Desliga o ID de publicidade, experiências personalizadas com dados de diagnóstico, rastreio de apps mais usados e tela de bloqueio rotativa com sugestões.",
        "privacidade real, sem quebrar função", "Nenhum.",
        Acao::Registro(PRIVACIDADE)),
    item!("telemetria-minima", "Telemetria no mínimo suportado", "Privacidade", Seguro, true, false,
        "Coloca a coleta de dados de diagnóstico no nível básico, o mínimo que a edição aceita. Não prometemos 'zero': no Windows Home o sistema ignora valores abaixo do básico.",
        "menos dados enviados à Microsoft", "Precisa abrir como administrador.",
        Acao::Registro(TELEMETRIA)),
    item!("historico-atividade", "Desligar histórico de atividades", "Privacidade", Seguro, true, false,
        "Para de registrar e enviar a linha do tempo do que você abre (apps e arquivos recentes na nuvem).",
        "menos rastro do seu uso", "Precisa abrir como administrador. A linha do tempo do Win+Tab fica vazia.",
        Acao::Registro(HISTORICO_ATIVIDADE)),
    item!("digitacao-privacidade", "Não coletar digitação e escrita à mão", "Privacidade", Seguro, false, false,
        "Desliga insights de digitação e a coleta de texto/escrita para 'melhorar' sugestões. Seu teclado continua igual.",
        "o que você digita fica no seu PC", "Nenhum.",
        Acao::Registro(DIGITACAO)),
    item!("sem-feedback", "Parar pedidos de feedback da Microsoft", "Privacidade", Seguro, false, false,
        "Desliga as pesquisas de satisfação que aparecem de tempos em tempos.",
        "menos interrupção", "Nenhum.",
        Acao::Registro(FEEDBACK)),
    item!("idioma-sites", "Não compartilhar lista de idiomas com sites", "Privacidade", Seguro, false, false,
        "Impede que o Windows entregue sua lista de idiomas para sites identificarem você melhor.",
        "menos impressão digital no navegador", "Nenhum.",
        Acao::Registro(IDIOMA_WEB)),
    item!("sem-copilot", "Desligar Copilot e tirar o botão da barra", "Privacidade", Seguro, false, false,
        "Desativa o Copilot do Windows e remove o botão da barra de tarefas. Não afeta o Edge nem outros programas.",
        "menos IA empurrada e barra limpa", "Se um dia quiser o Copilot, desfazer religa.",
        Acao::Registro(COPILOT)),
    item!("busca-sem-web", "Busca do Iniciar sem resultados da web/Cortana", "Privacidade", Seguro, true, false,
        "A busca do menu Iniciar passa a procurar só no seu PC: sem Bing, sem Cortana, resultado mais rápido e limpo.",
        "busca local rápida e sem anúncio", "Precisa abrir como administrador.",
        Acao::Registro(CORTANA_WEB)),
    item!("sem-destaques-busca", "Tirar destaques e desenhos da caixa de busca", "Privacidade", Seguro, false, false,
        "Remove as ilustrações e 'destaques do dia' que a Microsoft coloca na caixa de pesquisa da barra de tarefas.",
        "barra limpa", "Nenhum.",
        Acao::Registro(DESTAQUES_BUSCA)),
    // ================= Jogos e desempenho =================
    item!("game-mode", "Modo de Jogo ligado", "Jogos e desempenho", Seguro, false, false,
        "Liga o Modo de Jogo do Windows, que segura Windows Update e reinícios enquanto você joga.",
        "menos interrupção durante a partida", "Nenhum.",
        Acao::Registro(GAME_MODE)),
    item!("sem-game-dvr", "Desligar gravação em segundo plano (Game DVR)", "Jogos e desempenho", Seguro, false, false,
        "Para a captura contínua de vídeo da Game Bar. Em PC fraco isso devolve desempenho; você perde o 'gravar os últimos 30 segundos'.",
        "menos CPU/GPU gasta gravando sem você pedir", "Win+Alt+R para de gravar replay. Desfazer religa.",
        Acao::Registro(GAME_DVR)),
    item!("mouse-sem-aceleracao", "Mouse sem aceleração (mira 1:1)", "Jogos e desempenho", Seguro, false, true,
        "Desliga 'Aprimorar precisão do ponteiro'. O cursor anda sempre a mesma distância para o mesmo movimento da mão.",
        "mira consistente", "Pode precisar sair e entrar na conta para valer em tudo.",
        Acao::Registro(MOUSE)),
    item!("plano-alto-desempenho", "Plano de energia Alto Desempenho", "Jogos e desempenho", Seguro, false, false,
        "Troca o plano de energia para Alto Desempenho. A CPU reage mais rápido a picos; ajuda nos 1% lows, não é FPS mágico. Em desktop na tomada faz sentido.",
        "resposta mais rápida da CPU em picos", "Consome mais energia e esquenta um pouco mais parado. Desfazer volta ao plano anterior.",
        Acao::PlanoAltoDesempenho),
    item!("tela-cheia-classica", "Otimizações de tela cheia desligadas (global)", "Jogos e desempenho", Moderado, false, false,
        "Volta ao comportamento clássico de tela cheia exclusiva em jogos antigos, o que em alguns títulos tira stutter e atraso de entrada. Em jogo moderno pode não mudar nada.",
        "pode tirar stutter em jogo antigo", "Moderado: teste nos seus jogos; se piorar, desfaça.",
        Acao::Registro(FSE)),
    item!("hags", "Agendamento de GPU por hardware (HAGS)", "Jogos e desempenho", Moderado, true, true,
        "Deixa a placa de vídeo agendar o próprio trabalho, o que pode reduzir atraso. Só funciona se a GPU e o driver suportarem — na RX 580 o suporte é limitado e o item pode não ter efeito.",
        "possível redução de atraso em GPU suportada", "Moderado: precisa administrador e reiniciar. Se der tela preta/stutter, desfaça.",
        Acao::Registro(HAGS)),
    item!("power-throttling-off", "Não economizar energia em segundo plano (Power Throttling off)", "Jogos e desempenho", Moderado, true, true,
        "Impede o Windows de reduzir a CPU de tarefas em segundo plano. Faz mais sentido em desktop ligado na tomada.",
        "segundo plano sem freio de energia", "Moderado: mais consumo e calor. Precisa administrador e reiniciar.",
        Acao::Registro(POWER_THROTTLING)),
    item!("efeitos-visuais", "Efeitos visuais no modo desempenho", "Jogos e desempenho", Seguro, false, false,
        "Desliga animações de janela, transparência e efeitos decorativos. Em hardware antigo a sensação de resposta melhora na hora; o visual fica mais seco.",
        "interface mais seca e rápida", "O Windows fica menos bonito. Desfazer volta.",
        Acao::Registro(EFEITOS_VISUAIS)),
    item!("sem-transparencia", "Desligar transparência da interface", "Jogos e desempenho", Seguro, false, false,
        "Tira o efeito translúcido de barra, menu e janelas, que custa GPU em placa fraca.",
        "menos trabalho para a GPU no desktop", "Visual mais chapado. Desfazer religa.",
        Acao::Registro(TRANSPARENCIA)),
    item!("menus-rapidos", "Menus e dicas sem atraso", "Jogos e desempenho", Seguro, false, true,
        "Zera o atraso artificial para abrir menus e mostrar dicas ao passar o mouse.",
        "resposta imediata ao mouse", "Pode precisar relogar para valer em tudo.",
        Acao::Registro(MENUS_RAPIDOS)),
    item!("sem-atraso-inicializacao", "Tirar atraso dos programas de inicialização", "Jogos e desempenho", Seguro, false, false,
        "O Windows espera ~10 segundos antes de abrir os programas de inicialização. Este item zera essa espera.",
        "desktop pronto mais cedo após ligar", "Em disco lento, tudo abrindo junto pode travar por instantes.",
        Acao::Registro(ATRASO_INICIALIZACAO)),
    item!("apps-segundo-plano", "Apps da Store sem rodar em segundo plano", "Jogos e desempenho", Moderado, false, false,
        "Impede apps da Microsoft Store de ficarem ativos sem você abrir. Economiza RAM/CPU em PC fraco.",
        "menos processo residente", "Moderado: notificações de app da Store podem atrasar.",
        Acao::Registro(APPS_SEGUNDO_PLANO)),
    // ================= Sistema e interface =================
    item!("mostrar-extensoes", "Mostrar extensões e arquivos ocultos", "Sistema e interface", Seguro, false, false,
        "Mostra .exe, .pdf etc. no Explorer e arquivos ocultos. Ajuda a não abrir arquivo disfarçado (ex.: 'foto.jpg.exe').",
        "segurança e clareza no Explorer", "Nenhum.",
        Acao::Registro(EXTENSOES)),
    item!("sem-widgets", "Tirar Widgets e Chat da barra de tarefas", "Sistema e interface", Seguro, false, false,
        "Remove os botões de Widgets (notícias) e Chat da barra do Windows 11. Não desinstala nada.",
        "barra limpa", "No Windows 10 esse item não tem efeito.",
        Acao::Registro(WIDGETS)),
    item!("sem-busca-barra", "Esconder caixa de busca da barra", "Sistema e interface", Seguro, false, false,
        "Some com a caixa de pesquisa da barra de tarefas. A busca continua no menu Iniciar e no Win+S.",
        "barra limpa", "Nenhum.",
        Acao::Registro(BUSCA_BARRA)),
    item!("sem-visao-tarefas", "Tirar botão Visão de Tarefas da barra", "Sistema e interface", Seguro, false, false,
        "Remove o botão de áreas de trabalho virtuais da barra. Win+Tab continua funcionando.",
        "barra limpa", "Nenhum.",
        Acao::Registro(VISAO_TAREFAS)),
    item!("modo-escuro", "Modo escuro no sistema e nos apps", "Sistema e interface", Seguro, false, false,
        "Coloca Windows e aplicativos compatíveis no tema escuro.",
        "menos brilho à noite", "Nenhum.",
        Acao::Registro(MODO_ESCURO)),
    item!("barra-esquerda", "Ícones da barra alinhados à esquerda", "Sistema e interface", Seguro, false, false,
        "Volta os ícones da barra de tarefas para a esquerda, como no Windows 10.",
        "memória muscular de quem veio do Win10", "Só Windows 11.",
        Acao::Registro(BARRA_ESQUERDA)),
    item!("relogio-segundos", "Mostrar segundos no relógio da barra", "Sistema e interface", Seguro, false, false,
        "O relógio da bandeja passa a mostrar os segundos.",
        "precisão para quem gosta", "Só Windows 11 recente.",
        Acao::Registro(RELOGIO_SEGUNDOS)),
    item!("finalizar-tarefa-barra", "Botão direito na barra: Finalizar tarefa", "Sistema e interface", Seguro, false, false,
        "Adiciona 'Finalizar tarefa' ao clicar com o botão direito num programa da barra de tarefas. Mata programa travado sem abrir o Gerenciador.",
        "fechar programa travado em 2 cliques", "Só Windows 11 recente.",
        Acao::Registro(FINALIZAR_TAREFA)),
    item!("menu-classico", "Menu de contexto clássico (botão direito completo)", "Sistema e interface", Moderado, false, true,
        "Volta o menu do botão direito do Windows 10, completo de uma vez, sem 'Mostrar mais opções'.",
        "menu completo sem clique extra", "Moderado: precisa reiniciar o Explorer ou relogar. Só Windows 11.",
        Acao::Registro(MENU_CLASSICO)),
    item!("explorer-este-pc", "Explorer abre em 'Este Computador'", "Sistema e interface", Seguro, false, false,
        "Ao abrir o Explorador de Arquivos, ele mostra os discos em vez da pasta inicial com recentes.",
        "chega nos discos direto", "Nenhum.",
        Acao::Registro(EXPLORER_ESTE_PC)),
    item!("sem-recentes", "Não mostrar arquivos recentes/frequentes", "Sistema e interface", Seguro, false, false,
        "Some com listas de arquivos recentes e pastas frequentes no Explorer e no Iniciar. Privacidade para PC compartilhado.",
        "ninguém vê o que você abriu", "Você perde o atalho dos recentes.",
        Acao::Registro(RECENTES)),
    item!("sem-notif-sync", "Desligar propagandas do OneDrive no Explorer", "Sistema e interface", Seguro, false, false,
        "Para as notificações de 'sincronização' que na prática são propaganda do OneDrive dentro do Explorer.",
        "Explorer sem propaganda", "Nenhum.",
        Acao::Registro(NOTIF_SYNC)),
    item!("area-transferencia", "Histórico da área de transferência (Win+V)", "Sistema e interface", Seguro, false, false,
        "Liga o histórico de copiar/colar: Win+V mostra o que você copiou antes.",
        "colar de novo sem recopiar", "Nenhum.",
        Acao::Registro(AREA_TRANSFERENCIA)),
    item!("caminhos-longos", "Permitir caminhos de arquivo longos", "Sistema e interface", Seguro, true, true,
        "Remove o limite antigo de 260 caracteres em caminhos, que quebra projeto de programação e pasta profunda.",
        "menos erro estranho em projeto/pasta profunda", "Precisa administrador e reiniciar.",
        Acao::Registro(CAMINHOS_LONGOS)),
    item!("status-detalhado", "Status detalhado ao ligar/desligar", "Sistema e interface", Seguro, true, false,
        "Mostra o que o Windows está fazendo ao entrar e sair ('Aguardando serviço X'), em vez de só 'Aguarde'. Ajuda a diagnosticar boot lento.",
        "enxergar onde o boot trava", "Precisa abrir como administrador.",
        Acao::Registro(STATUS_DETALHADO)),
    item!("numlock", "Num Lock ligado ao entrar", "Sistema e interface", Seguro, false, true,
        "O teclado numérico já nasce ligado na tela de login e na conta.",
        "digitar número sem apertar Num Lock", "Vale após relogar.",
        Acao::Registro(NUMLOCK)),
    item!("sem-teclas-adesivas", "Desligar atalho das Teclas de Aderência", "Sistema e interface", Seguro, false, false,
        "Apertar Shift 5 vezes não abre mais o aviso de Teclas de Aderência no meio do jogo.",
        "sem popup no meio da partida", "Nenhum.",
        Acao::Registro(TECLAS_ADESIVAS)),
    // ================= Rede =================
    item!("sem-p2p-update", "Não compartilhar updates com outros PCs", "Rede", Seguro, true, false,
        "Desliga o compartilhamento P2P de atualizações: seu PC para de usar sua banda para enviar update do Windows para outros computadores. Você continua recebendo updates normalmente.",
        "sua banda só para você", "Precisa administrador. Windows Update continua funcionando.",
        Acao::Registro(DELIVERY_OPT)),
    item!("limpar-dns", "Limpar cache de DNS (endereços da internet)", "Rede", Seguro, false, false,
        "Esquece os endereços guardados e resolve tudo de novo. Ajuda quando um site 'não abre' só no seu PC após troca de rede/roteador.",
        "corrige site que não resolve", "Ação única, sem desfazer (o cache se refaz sozinho).",
        Acao::Comando { aplicar: &[&["ipconfig", "/flushdns"]], desfazer: &[], rotulo: "ipconfig /flushdns" }),
    item!("sem-llmnr", "Desligar LLMNR (resolução de nome antiga)", "Rede", Moderado, true, false,
        "Desliga um protocolo antigo de resolução de nomes na rede local que pode ser abusado para roubar credencial em rede corporativa. Em casa, quase nada usa.",
        "menos superfície de ataque na rede local", "Moderado: impressora/dispositivo antigo que depende dele pode sumir pelo nome. Precisa administrador.",
        Acao::Registro(LLMNR)),
    // ================= Energia =================
    item!("hibernacao-off", "Desligar hibernação (libera espaço no SSD)", "Energia", Moderado, true, false,
        "Desliga a hibernação e apaga o hiberfil.sys, que pode ocupar vários GB no SSD. Você perde hibernar e a Inicialização Rápida.",
        "vários GB livres no SSD", "Moderado: sem Inicialização Rápida o boot pode ficar um pouco mais lento. Precisa administrador.",
        Acao::HibernacaoOff),
    item!("usb-sem-suspensao", "USB sem suspensão seletiva", "Energia", Moderado, false, false,
        "Impede o Windows de 'dormir' dispositivos USB para economizar energia. Corrige mouse/teclado/controle que desconecta sozinho.",
        "periférico para de cair", "Moderado: um pouco mais de consumo. Vale no plano atual.",
        Acao::Comando {
            aplicar: &[
                &["powercfg", "/setacvalueindex", "SCHEME_CURRENT", "2a737441-1930-4402-8d77-b2bebba308a3", "48e6b7a6-50f5-4782-a5d4-53bb8f07e226", "0"],
                &["powercfg", "/setactive", "SCHEME_CURRENT"],
            ],
            desfazer: &[
                &["powercfg", "/setacvalueindex", "SCHEME_CURRENT", "2a737441-1930-4402-8d77-b2bebba308a3", "48e6b7a6-50f5-4782-a5d4-53bb8f07e226", "1"],
                &["powercfg", "/setactive", "SCHEME_CURRENT"],
            ],
            rotulo: "powercfg suspensão seletiva USB = desligada",
        }),
    item!("pcie-sem-economia", "PCI Express sem economia de energia (ASPM off)", "Energia", Moderado, false, false,
        "Impede o barramento da placa de vídeo/SSD NVMe de entrar em economia agressiva, que em alguns PCs causa micro-travada e queda de link.",
        "pode tirar micro-stutter em PC problemático", "Moderado: mais consumo. Só faz sentido se você tem o sintoma.",
        Acao::Comando {
            aplicar: &[
                &["powercfg", "/setacvalueindex", "SCHEME_CURRENT", "501a4d13-42af-4429-9fd1-a8218c268e20", "ee12f906-d277-404b-b6da-e5fa1a576df5", "0"],
                &["powercfg", "/setactive", "SCHEME_CURRENT"],
            ],
            desfazer: &[
                &["powercfg", "/setacvalueindex", "SCHEME_CURRENT", "501a4d13-42af-4429-9fd1-a8218c268e20", "ee12f906-d277-404b-b6da-e5fa1a576df5", "2"],
                &["powercfg", "/setactive", "SCHEME_CURRENT"],
            ],
            rotulo: "powercfg ASPM PCIe = desligado",
        }),
    // ================= Limpeza e espaço =================
    item!("limpeza-temporarios", "Limpar arquivos temporários do usuário", "Limpeza e espaço", Seguro, false, false,
        "Apaga o conteúdo da pasta TEMP do seu usuário: arquivos que programas criaram e esqueceram. Sempre mostra a prévia antes. Nunca mexe em Downloads nem Documentos.",
        "espaço no SSD", "Sem desfazer: por isso a prévia é obrigatória. Arquivo em uso é pulado.",
        Acao::Limpeza(PastaLimpeza::TempUsuario)),
    item!("limpeza-temp-windows", "Limpar temporários do Windows (C:\\Windows\\Temp)", "Limpeza e espaço", Moderado, true, false,
        "Apaga a pasta temporária do sistema. Costuma acumular instalador e log esquecido.",
        "espaço no SSD", "Moderado: precisa administrador. Sem desfazer, com prévia.",
        Acao::Limpeza(PastaLimpeza::TempWindows)),
    item!("limpeza-miniaturas", "Limpar cache de miniaturas", "Limpeza e espaço", Seguro, false, false,
        "Apaga as miniaturas guardadas do Explorer. Elas são recriadas sozinhas; ajuda quando miniatura aparece errada ou o cache inchou.",
        "espaço e miniatura refeita", "Sem desfazer. Pastas de foto podem demorar a mostrar miniatura uma vez.",
        Acao::Limpeza(PastaLimpeza::Miniaturas)),
    item!("limpeza-shader", "Limpar cache de shaders (DirectX/GPU)", "Limpeza e espaço", Seguro, false, false,
        "Apaga o cache de shaders compilados. Útil após trocar driver de vídeo quando jogo começa a travar; o jogo recompila na próxima abertura.",
        "corrige stutter pós-driver", "Sem desfazer. Primeira abertura do jogo pode demorar mais.",
        Acao::Limpeza(PastaLimpeza::ShaderCache)),
    item!("limpeza-crashdumps", "Limpar relatórios de travamento (CrashDumps)", "Limpeza e espaço", Seguro, false, false,
        "Apaga os despejos de memória de programas que travaram. Podem passar de GB sem você saber.",
        "espaço no SSD", "Sem desfazer. Você perde o diagnóstico de travamento antigo.",
        Acao::Limpeza(PastaLimpeza::CrashDumps)),
    item!("limpeza-update-cache", "Limpar cache do Windows Update", "Limpeza e espaço", Moderado, true, false,
        "Apaga os arquivos de update já baixados/instalados guardados em SoftwareDistribution. Corrige update travado e libera espaço.",
        "espaço e destrava update preso", "Moderado: precisa administrador, para o serviço de update por instantes. Sem desfazer.",
        Acao::Limpeza(PastaLimpeza::CacheWindowsUpdate)),
    item!("esvaziar-lixeira", "Esvaziar a Lixeira", "Limpeza e espaço", Moderado, false, false,
        "Apaga de vez tudo que está na Lixeira de todos os discos.",
        "espaço imediato", "Moderado: sem desfazer. Confira a Lixeira antes.",
        Acao::Comando {
            aplicar: &[&["powershell", "-NoProfile", "-Command", "Clear-RecycleBin -Force -ErrorAction SilentlyContinue"]],
            desfazer: &[], rotulo: "Clear-RecycleBin",
        }),
    // ================= Serviços =================
    item!("servicos-xbox-fax-mapas", "Serviços pouco usados em Manual (Fax, Xbox, Mapas, Demo)", "Serviços", Moderado, true, false,
        "Coloca Fax, salvamento em nuvem do Xbox, rede Xbox, Mapas baixados e modo demonstração de loja em Manual: só sobem se algo pedir. Nunca 'Desativado', que é o que quebra função dias depois.",
        "pequeno: menos serviço residente", "Moderado: precisa administrador. Xbox Game Pass pode demorar a sincronizar save.",
        Acao::ServicosManual(&["Fax", "XblGameSave", "XboxNetApiSvc", "MapsBroker", "RetailDemo"])),
    item!("servico-sysmain", "SysMain (Superfetch) em Manual", "Serviços", Moderado, true, false,
        "O SysMain pré-carrega programas na RAM. Em SSD ele ajuda pouco e às vezes causa pico de disco/CPU. Manual = só sobe se pedirem.",
        "pode tirar pico de disco em SSD", "Moderado: precisa administrador. Em HD mecânico pode piorar abertura de programa.",
        Acao::ServicosManual(&["SysMain"])),
    item!("servico-busca", "Windows Search (indexação) em Manual", "Serviços", Moderado, true, false,
        "Para a indexação contínua de arquivos. A busca continua funcionando, só fica mais lenta para achar conteúdo dentro de arquivo.",
        "menos CPU/disco indexando", "Moderado: precisa administrador. Busca no Outlook/arquivos fica mais lenta.",
        Acao::ServicosManual(&["WSearch"])),
    item!("servico-telemetria", "Serviços de telemetria em Manual", "Serviços", Moderado, true, false,
        "Coloca DiagTrack e o serviço de mensagens de diagnóstico em Manual, reduzindo coleta em segundo plano sem desativar nada à força.",
        "menos coleta rodando", "Moderado: precisa administrador.",
        Acao::ServicosManual(&["DiagTrack", "dmwappushservice"])),
    item!("servico-impressora", "Spooler de impressão em Manual (sem impressora)", "Serviços", Moderado, true, false,
        "Se você não tem impressora, o serviço de impressão não precisa ficar ligado o tempo todo.",
        "um serviço a menos", "Moderado: precisa administrador. Com impressora, não use.",
        Acao::ServicosManual(&["Spooler"])),
    item!("servico-bluetooth", "Bluetooth em Manual (sem uso)", "Serviços", Moderado, true, false,
        "Serviço de suporte a Bluetooth em Manual para quem não usa nenhum dispositivo Bluetooth no PC.",
        "um serviço a menos", "Moderado: precisa administrador. Controle/fone Bluetooth pode não conectar de primeira.",
        Acao::ServicosManual(&["bthserv"])),
    item!("servico-remoto", "Registro Remoto e Erro do Windows em Manual", "Serviços", Moderado, true, false,
        "Registro Remoto não precisa ficar acessível; relatório de erros sobe só quando algo trava.",
        "menos superfície e processo", "Moderado: precisa administrador.",
        Acao::ServicosManual(&["RemoteRegistry", "WerSvc"])),

    item!("sem-recall", "Bloquear Recall (captura de tela por IA)", "Privacidade", Seguro, true, false,
        "Impede a ativação do Recall, que fotografa a tela periodicamente para busca por IA. No seu Xeon sem NPU ele nem roda hoje; é trava preventiva.",
        "privacidade preventiva", "Precisa abrir como administrador.",
        Acao::Registro(RECALL)),
    item!("sem-localizacao", "Desligar localização do sistema", "Privacidade", Moderado, false, false,
        "Nenhum app acessa a localização pelo sensor do Windows.",
        "privacidade", "Moderado: quebra 'encontrar meu dispositivo' e fuso horário automático.",
        Acao::Registro(LOCALIZACAO)),
    item!("sem-apps-promovidos", "Impedir instalação automática de apps promovidos", "Privacidade", Seguro, true, false,
        "O Windows para de instalar Candy Crush e afins sozinho, de forma permanente por política.",
        "sistema limpo para sempre", "Precisa abrir como administrador.",
        Acao::Registro(CONSUMER_FEATURES)),
    item!("edge-sem-segundo-plano", "Edge sem ficar residente em segundo plano", "Sistema e interface", Seguro, true, false,
        "O Edge para de pré-carregar ao ligar e de ficar aberto sem janela. Não remove o Edge.",
        "RAM e processo a menos", "Precisa abrir como administrador.",
        Acao::Registro(EDGE_SEGUNDO_PLANO)),
    item!("tarefas-telemetria", "Desligar tarefas agendadas de telemetria/compatibilidade", "Privacidade", Moderado, true, false,
        "Desliga Consolidator, UsbCeip e Compatibility Appraiser, que causam pico de disco/CPU do nada.",
        "menos pico aleatório", "Moderado: precisa administrador. O Appraiser é usado na checagem de upgrade do Windows.",
        Acao::Comando {
            aplicar: &[
                &["powershell", "-NoProfile", "-Command", "Disable-ScheduledTask -TaskPath '\\Microsoft\\Windows\\Customer Experience Improvement Program\\' -TaskName 'Consolidator' -ErrorAction SilentlyContinue | Out-Null; Disable-ScheduledTask -TaskPath '\\Microsoft\\Windows\\Customer Experience Improvement Program\\' -TaskName 'UsbCeip' -ErrorAction SilentlyContinue | Out-Null; Disable-ScheduledTask -TaskPath '\\Microsoft\\Windows\\Application Experience\\' -TaskName 'Microsoft Compatibility Appraiser' -ErrorAction SilentlyContinue | Out-Null; $restantes = @((Get-ScheduledTask -TaskPath '\\Microsoft\\Windows\\Customer Experience Improvement Program\\' -TaskName 'Consolidator' -ErrorAction SilentlyContinue), (Get-ScheduledTask -TaskPath '\\Microsoft\\Windows\\Customer Experience Improvement Program\\' -TaskName 'UsbCeip' -ErrorAction SilentlyContinue), (Get-ScheduledTask -TaskPath '\\Microsoft\\Windows\\Application Experience\\' -TaskName 'Microsoft Compatibility Appraiser' -ErrorAction SilentlyContinue)) | Where-Object { $_ -and $_.State -ne 'Disabled' }; if ($restantes.Count -gt 0) { Write-Error 'alguma tarefa continuou ativa (precisa administrador?)'; exit 1 }"],
            ],
            desfazer: &[
                &["powershell", "-NoProfile", "-Command", "Enable-ScheduledTask -TaskPath '\\Microsoft\\Windows\\Customer Experience Improvement Program\\' -TaskName 'Consolidator' -ErrorAction SilentlyContinue | Out-Null; Enable-ScheduledTask -TaskPath '\\Microsoft\\Windows\\Customer Experience Improvement Program\\' -TaskName 'UsbCeip' -ErrorAction SilentlyContinue | Out-Null; Enable-ScheduledTask -TaskPath '\\Microsoft\\Windows\\Application Experience\\' -TaskName 'Microsoft Compatibility Appraiser' -ErrorAction SilentlyContinue | Out-Null"],
            ],
            rotulo: "Disable-ScheduledTask (telemetria/compatibilidade)",
        }),
    item!("limpeza-componentes", "Limpeza oficial de componentes do Windows (DISM)", "Limpeza e espaço", Moderado, true, false,
        "Remove versões antigas de componentes do WinSxS pelo caminho oficial da Microsoft, sem o /ResetBase que impede desinstalar update. Pode demorar minutos.",
        "alguns GB no SSD", "Moderado: precisa administrador e demora. Sem desfazer.",
        Acao::Comando {
            aplicar: &[&["DISM", "/Online", "/Cleanup-Image", "/StartComponentCleanup"]],
            desfazer: &[], rotulo: "DISM /StartComponentCleanup",
        }),

    // ================= Atualizações (pausar, não quebrar) =================
    item!("pausar-windows-update", "Pausar o Windows Update por 35 dias", "Atualizações", Moderado, true, false,
        "Usa a pausa suportada do próprio Windows Update (os mesmos valores que a tela de Configurações grava) com prazo de 35 dias. Depois do prazo o Windows volta a atualizar sozinho. Desfazer retoma na hora.",
        "controle sobre quando atualizar, sem quebrar o Update", "ATENÇÃO: pausar atrasa atualização de segurança. Não deixe pausado por tempo indeterminado: se pausar, anote para retomar. Precisa administrador. Fora de todos os presets de propósito.",
        Acao::PausarUpdate),
    item!("desativar-windows-update", "Desativar a atualização automática do Windows Update", "Atualizações", Moderado, true, false,
        "Política oficial NoAutoUpdate: o Windows para de baixar e instalar atualização sozinho. A busca manual em Configurações continua existindo e o serviço não é desativado à força.",
        "nenhuma atualização automática surpresa", "ATENÇÃO GRANDE: sem atualização automática, correções de segurança não chegam até você buscar manualmente. Use só se você realmente confere updates por conta própria. Precisa administrador. Fora de todos os presets.",
        Acao::Registro(UPDATE_AUTO_OFF)),
    item!("pausar-loja", "Pausar atualizações automáticas da Microsoft Store", "Atualizações", Moderado, true, false,
        "Política oficial da Loja (AutoDownload desligado): apps instalados continuam funcionando e a Loja continua abrindo; só para o download/instalação automática de atualização de app.",
        "app não atualiza sozinho no meio do uso", "Apps da Loja param de receber correção até você atualizar manualmente ou desfazer. Precisa administrador. Fora de todos os presets.",
        Acao::Registro(LOJA_PAUSAR)),
    item!("desativar-loja", "Desativar a Microsoft Store (política oficial)", "Atualizações", Moderado, true, false,
        "Política RemoveWindowsStore: a Loja para de abrir. Nenhum app é removido e aplicativo instalado continua funcionando; o que para é instalar/atualizar pela Loja.",
        "Loja fora do caminho", "Sem Loja, app que veio dela não atualiza por ela e instalar app novo da Loja fica impossível até desfazer. Precisa administrador. Fora de todos os presets.",
        Acao::Registro(LOJA_DESATIVAR)),
    // ================= Registro: só o estreito e seguro =================
    item!("registro-historicos", "Limpar históricos do Explorer (MRU), com backup", "Correções", Seguro, false, false,
        "Apaga só históricos conhecidos e seguros: documentos recentes (RecentDocs), comandos do Executar (RunMRU), caminhos digitados (TypedPaths) e buscas recentes. Antes de apagar, exporta cada chave para arquivo .reg de backup ao lado do programa; desfazer importa de volta.",
        "organização e privacidade. Ganho de desempenho: praticamente nenhum — quem promete acelerar o PC limpando registro está vendendo mito", "Você perde os atalhos de recentes/executar até usar de novo. Não apaga chave de programa, não mexe em CLSID nem em nada estrutural.",
        Acao::LimparHistoricos),
    item!("registro-run-invalido", "Remover inicialização apontando para arquivo que não existe", "Correções", Seguro, false, false,
        "Confere cada programa da inicialização do usuário (chave Run) e remove só a entrada cujo arquivo não existe mais no disco — resto de programa desinstalado. O comando original vai para o backup e desfazer restaura.",
        "inicialização sem entrada morta. Desempenho: quase nenhum, é faxina honesta", "Se o arquivo estiver num disco removível desligado agora, ele parece inexistente: confira a simulação antes de aplicar.",
        Acao::RunInvalido),
    // ================= Disco =================
    item!("disco-otimizar", "Otimizar o disco C: do jeito certo (SSD = TRIM, HD = desfragmentar)", "Energia", Moderado, true, false,
        "Detecta o tipo do disco pelo caminho oficial. SSD recebe só TRIM/retrim (Optimize-Volume -ReTrim): SSD nunca é desfragmentado aqui. HD recebe a desfragmentação oficial do Windows (defrag). Se o tipo não for detectado, nada roda.",
        "manutenção oficial adequada ao tipo de disco", "Moderado: precisa administrador e pode demorar em HD cheio. Sem desfazer (é manutenção, não ajuste). Feche programas pesados antes.",
        Acao::OtimizarDisco),
    // ================= Serviços/tarefas pesados =================
    item!("servico-dosvc", "Entrega de atualizações (DoSvc) em Manual", "Serviços", Moderado, true, false,
        "O serviço de Otimização de Entrega em Manual: só sobe quando o Windows Update ou a Loja pedirem, em vez de ficar residente.",
        "um serviço residente a menos", "Moderado: precisa administrador. Download de update continua funcionando; pode demorar um instante a mais para começar.",
        Acao::ServicosManual(DOSVC)),
    item!("tarefas-pesadas", "Desligar tarefas agendadas pesadas de diagnóstico", "Serviços", Moderado, true, false,
        "Desliga três tarefas que causam pico de disco/CPU do nada: relatório de erros agendado (QueueReporting), coletor de diagnóstico de disco e diagnóstico de eficiência de energia (AnalyzeSystem). Desfazer religa as três.",
        "menos pico aleatório de disco/CPU", "Moderado: precisa administrador. Você perde esses relatórios automáticos de diagnóstico.",
        Acao::Comando {
            aplicar: &[
                &["powershell", "-NoProfile", "-Command", "Disable-ScheduledTask -TaskPath '\\Microsoft\\Windows\\Windows Error Reporting\\' -TaskName 'QueueReporting' -ErrorAction SilentlyContinue | Out-Null; Disable-ScheduledTask -TaskPath '\\Microsoft\\Windows\\DiskDiagnostic\\' -TaskName 'Microsoft-Windows-DiskDiagnosticDataCollector' -ErrorAction SilentlyContinue | Out-Null; Disable-ScheduledTask -TaskPath '\\Microsoft\\Windows\\Power Efficiency Diagnostics\\' -TaskName 'AnalyzeSystem' -ErrorAction SilentlyContinue | Out-Null; $restantes = @((Get-ScheduledTask -TaskPath '\\Microsoft\\Windows\\Windows Error Reporting\\' -TaskName 'QueueReporting' -ErrorAction SilentlyContinue), (Get-ScheduledTask -TaskPath '\\Microsoft\\Windows\\DiskDiagnostic\\' -TaskName 'Microsoft-Windows-DiskDiagnosticDataCollector' -ErrorAction SilentlyContinue), (Get-ScheduledTask -TaskPath '\\Microsoft\\Windows\\Power Efficiency Diagnostics\\' -TaskName 'AnalyzeSystem' -ErrorAction SilentlyContinue)) | Where-Object { $_ -and $_.State -ne 'Disabled' }; if ($restantes.Count -gt 0) { Write-Error 'alguma tarefa continuou ativa (precisa administrador?)'; exit 1 }"],
            ],
            desfazer: &[
                &["powershell", "-NoProfile", "-Command", "Enable-ScheduledTask -TaskPath '\\Microsoft\\Windows\\Windows Error Reporting\\' -TaskName 'QueueReporting' -ErrorAction SilentlyContinue | Out-Null; Enable-ScheduledTask -TaskPath '\\Microsoft\\Windows\\DiskDiagnostic\\' -TaskName 'Microsoft-Windows-DiskDiagnosticDataCollector' -ErrorAction SilentlyContinue | Out-Null; Enable-ScheduledTask -TaskPath '\\Microsoft\\Windows\\Power Efficiency Diagnostics\\' -TaskName 'AnalyzeSystem' -ErrorAction SilentlyContinue | Out-Null"],
            ],
            rotulo: "Disable-ScheduledTask (diagnóstico pesado)",
        }),
    // ================= Correções oficiais =================
    item!("correcao-sfc", "Verificar arquivos do sistema (SFC oficial)", "Correções", Moderado, true, false,
        "Roda o System File Checker da Microsoft (sfc /scannow), que confere e repara arquivo protegido do Windows corrompido. É o reparo oficial, sem script de terceiro.",
        "corrige arquivo de sistema corrompido", "Moderado: precisa administrador e pode demorar vários minutos. Sem desfazer (reparo).",
        Acao::Comando {
            aplicar: &[&["sfc", "/scannow"]],
            desfazer: &[], rotulo: "sfc /scannow",
        }),
    item!("correcao-dism", "Reparar imagem do Windows (DISM oficial)", "Correções", Moderado, true, false,
        "Roda DISM /Online /Cleanup-Image /RestoreHealth, o reparo oficial da imagem do Windows. Use quando o SFC não resolve ou o Update falha por componente corrompido.",
        "repara a base que o SFC e o Update usam", "Moderado: precisa administrador, pode baixar arquivo da Microsoft e demorar. Sem desfazer (reparo).",
        Acao::Comando {
            aplicar: &[&["DISM", "/Online", "/Cleanup-Image", "/RestoreHealth"]],
            desfazer: &[], rotulo: "DISM /RestoreHealth",
        }),
    item!("correcao-loja", "Redefinir cache da Microsoft Store (wsreset oficial)", "Correções", Seguro, false, false,
        "Roda o wsreset.exe da Microsoft: limpa o cache da Loja sem remover nenhum app instalado. Corrige Loja que não abre ou não baixa.",
        "Loja volta a abrir/baixar", "A Loja abre sozinha ao terminar. Sem desfazer (só cache).",
        Acao::Comando {
            aplicar: &[&["wsreset.exe"]],
            desfazer: &[], rotulo: "wsreset.exe",
        }),
    item!("correcao-rede", "Redefinir pilha de rede (Winsock/IP oficiais)", "Correções", Moderado, true, true,
        "Roda netsh winsock reset e netsh int ip reset, os comandos oficiais para rede quebrada após VPN/antivírus/malware. Só use se a rede está com problema de verdade.",
        "corrige rede quebrada por filtro antigo", "Moderado: precisa administrador e REINICIAR. VPN e filtro de rede podem precisar reinstalar. Sem desfazer.",
        Acao::Comando {
            aplicar: &[&["netsh", "winsock", "reset"], &["netsh", "int", "ip", "reset"]],
            desfazer: &[], rotulo: "netsh winsock reset + netsh int ip reset",
        }),
    // ================= Linux =================
    item_linux!("linux-sem-animacoes", "Desligar animações do GNOME", "Linux", Seguro,
        "Desliga as animações da interface do GNOME. Em hardware antigo a sensação de resposta melhora na hora.",
        "interface mais seca e rápida", "Só GNOME. Desfazer religa.",
        Acao::GSettings("org.gnome.desktop.interface", "enable-animations", "false", "true")),
    item_linux!("linux-mouse-flat", "Mouse sem aceleração (perfil flat)", "Linux", Seguro,
        "Coloca o perfil de aceleração do mouse em 'flat': mira 1:1, igual ao item do Windows.",
        "mira consistente", "Só GNOME. Desfazer volta ao padrão.",
        Acao::GSettings("org.gnome.desktop.peripherals.mouse", "accel-profile", "flat", "default")),
    item_linux!("linux-modo-escuro", "Modo escuro do GNOME", "Linux", Seguro,
        "Coloca a interface e os apps compatíveis no tema escuro.",
        "menos brilho à noite", "Só GNOME. Desfazer volta ao claro.",
        Acao::GSettings("org.gnome.desktop.interface", "color-scheme", "prefer-dark", "default")),
    item_linux!("linux-sem-busca-externa", "Busca do GNOME sem provedores externos", "Linux", Seguro,
        "A busca de atividades para de consultar provedores externos; procura só no seu sistema.",
        "busca local e privada", "Só GNOME.",
        Acao::GSettings("org.gnome.desktop.search-providers", "disable-external", "true", "false")),
    item_linux!("linux-limpeza-cache", "Limpar cache do usuário (~/.cache)", "Linux", Seguro,
        "Apaga o conteúdo de ~/.cache: miniaturas e caches que os programas recriam sozinhos. Prévia obrigatória com tamanho.",
        "espaço em disco", "Sem desfazer. Programa pode abrir um pouco mais devagar uma vez.",
        Acao::Limpeza(PastaLimpeza::CacheLinux)),
    item_linux!("linux-limpeza-miniaturas", "Limpar miniaturas (~/.cache/thumbnails)", "Linux", Seguro,
        "Apaga só o cache de miniaturas do gerenciador de arquivos.",
        "espaço e miniatura refeita", "Sem desfazer.",
        Acao::Limpeza(PastaLimpeza::MiniaturasLinux)),
    item_linux!("linux-journal", "Enxugar logs do sistema (journal, 7 dias)", "Linux", Moderado,
        "Mantém só os últimos 7 dias de log do systemd-journal. Em instalação antiga isso libera bastante espaço.",
        "espaço em disco", "Moderado: log antigo some para sempre.",
        Acao::Comando {
            aplicar: &[&["journalctl", "--vacuum-time=7d"]],
            desfazer: &[], rotulo: "journalctl --vacuum-time=7d",
        }),
    item_linux!("linux-flatpak-limpeza", "Remover runtimes Flatpak sem uso", "Linux", Moderado,
        "Remove runtimes e extensões Flatpak que nenhum app usa mais.",
        "espaço em disco", "Moderado: se voltar a instalar o app, baixa de novo.",
        Acao::Comando {
            aplicar: &[&["flatpak", "uninstall", "--unused", "-y"]],
            desfazer: &[], rotulo: "flatpak uninstall --unused",
        }),

    item_linux!("linux-fstrim", "TRIM semanal do SSD (fstrim.timer)", "Linux", Seguro,
        "Ativa a manutenção semanal do SSD pelo caminho oficial do systemd. Mantém o SSD saudável e consistente.",
        "longevidade do SSD", "Pode pedir senha de administrador ao aplicar.",
        Acao::Comando {
            aplicar: &[&["systemctl", "enable", "--now", "fstrim.timer"]],
            desfazer: &[&["systemctl", "disable", "--now", "fstrim.timer"]],
            rotulo: "systemctl enable --now fstrim.timer",
        }),
];

pub fn buscar(id: &str) -> Option<&'static Item> {
    CATALOGO.iter().find(|i| i.id == id)
}

/// Preset em duas camadas: núcleo só com item Seguro (pré-marcado na
/// simulação) e extras Moderado que NUNCA vêm pré-marcados — entram um a
/// um, com aviso, só se a pessoa quiser. Limpeza (sem desfazer), debloat,
/// ação única, item de gosto e pausar/desativar Update/Loja ficam fora.
pub struct Preset {
    pub id: &'static str,
    pub nome: &'static str,
    pub promessa: &'static str,
    pub para_quem: &'static str,
    pub nucleo: &'static [&'static str],
    pub extras: &'static [&'static str],
}

pub static PRESETS: &[Preset] = &[
    Preset {
        id: "essencial", nome: "Essencial",
        promessa: "Menos anúncio, menos ruído e barra limpa, sem mudar como você usa o PC.",
        para_quem: "Para qualquer PC Windows ou Linux, logo depois de instalar.",
        nucleo: &["sem-sugestoes", "sem-copilot", "sem-destaques-busca", "sem-widgets",
            "sem-notif-sync", "sem-feedback", "privacidade-basica", "mostrar-extensoes",
            "area-transferencia", "sem-apps-promovidos", "edge-sem-segundo-plano",
            "linux-fstrim", "linux-sem-busca-externa"],
        extras: &[],
    },
    Preset {
        id: "pc-fraco", nome: "PC fraco",
        promessa: "Interface mais seca e menos processo residente. Não transforma PC fraco em PC novo.",
        para_quem: "Para hardware antigo, pouca RAM ou disco lento.",
        nucleo: &["efeitos-visuais", "menus-rapidos", "sem-widgets", "sem-destaques-busca",
            "sem-sugestoes", "sem-copilot", "sem-notif-sync", "edge-sem-segundo-plano",
            "sem-apps-promovidos", "busca-sem-web", "sem-game-dvr", "game-mode",
            "mostrar-extensoes", "linux-sem-animacoes", "linux-fstrim"],
        extras: &["apps-segundo-plano", "servico-sysmain", "servico-busca",
            "servicos-xbox-fax-mapas", "hibernacao-off"],
    },
    Preset {
        id: "gamer", nome: "Gamer",
        promessa: "Menos interrupção e menos gravação em segundo plano durante a partida. Não promete FPS.",
        para_quem: "Para quem joga neste PC e quer mira consistente.",
        nucleo: &["game-mode", "sem-game-dvr", "mouse-sem-aceleracao", "plano-alto-desempenho",
            "sem-teclas-adesivas", "menus-rapidos", "sem-atraso-inicializacao",
            "finalizar-tarefa-barra", "sem-sugestoes", "sem-copilot", "sem-widgets",
            "edge-sem-segundo-plano", "linux-mouse-flat", "linux-sem-animacoes"],
        extras: &["tela-cheia-classica", "hags", "power-throttling-off", "apps-segundo-plano"],
    },
    Preset {
        id: "trabalho", nome: "Trabalho",
        promessa: "Foco e atalho funcionando, sem quebrar reunião, e-mail nem busca.",
        para_quem: "Para PC de trabalho/estudo usado o dia todo.",
        // edge-sem-segundo-plano é Seguro: fica no núcleo, não nos extras.
        nucleo: &["sem-sugestoes", "sem-destaques-busca", "sem-widgets", "sem-notif-sync",
            "busca-sem-web", "area-transferencia", "explorer-este-pc", "finalizar-tarefa-barra",
            "mostrar-extensoes", "numlock", "caminhos-longos", "privacidade-basica",
            "edge-sem-segundo-plano", "linux-sem-busca-externa", "linux-fstrim"],
        extras: &["menu-classico"],
    },
    Preset {
        id: "notebook", nome: "Notebook",
        promessa: "Menos processo e ruído acordando a máquina. Não promete horas a mais de bateria.",
        para_quem: "Para notebook usado fora da tomada. Sem plano de alto desempenho, de propósito.",
        nucleo: &["sem-sugestoes", "sem-copilot", "sem-widgets", "sem-destaques-busca",
            "sem-notif-sync", "sem-feedback", "edge-sem-segundo-plano", "sem-apps-promovidos",
            "sem-transparencia", "sem-game-dvr", "sem-p2p-update", "privacidade-basica",
            "mostrar-extensoes", "area-transferencia", "linux-sem-animacoes", "linux-fstrim"],
        // efeitos-visuais ficou fora: é Seguro (não pode ser extra) e
        // conflita com sem-transparencia do núcleo.
        extras: &["apps-segundo-plano"],
    },
    Preset {
        id: "privacidade", nome: "Privacidade máxima",
        promessa: "O mínimo de coleta que o Windows permite, sem prometer anonimato.",
        para_quem: "Para quem quer reduzir rastreio ao máximo suportado.",
        nucleo: &["privacidade-basica", "telemetria-minima", "historico-atividade",
            "digitacao-privacidade", "idioma-sites", "sem-feedback", "sem-sugestoes",
            "sem-apps-promovidos", "sem-copilot", "sem-recall", "sem-destaques-busca",
            "busca-sem-web", "sem-recentes", "sem-p2p-update", "linux-sem-busca-externa"],
        extras: &["servico-telemetria", "tarefas-telemetria", "sem-llmnr", "sem-localizacao"],
    },
];

pub fn preset_def(nome: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == nome)
}

/// Núcleo do preset (compatível com a CLI: aplicar preset nunca inclui
/// extra moderado sem a pessoa escolher um a um na interface).
pub fn preset(nome: &str) -> Option<Vec<&'static Item>> {
    let def = preset_def(nome)?;
    Some(def.nucleo.iter().filter_map(|id| buscar(id)).collect())
}

/// Instaladores pós-formatação: só pacote oficial do winget (gerenciador
/// da Microsoft) e fonte oficial declarada. Nenhum executável embutido,
/// nenhum download de site duvidoso, nenhum driver genérico.
pub struct Instalador {
    /// Id oficial do pacote no winget.
    pub id: &'static str,
    pub nome: &'static str,
    pub grupo: &'static str,
    pub serve: &'static str,
    /// Site oficial do programa (não é link de download direto).
    pub fonte: &'static str,
    pub pos_formatacao: bool,
}

pub static INSTALADORES: &[Instalador] = &[
    Instalador { id: "Google.Chrome", nome: "Google Chrome", grupo: "Navegadores",
        serve: "Navegador do Google.", fonte: "https://www.google.com/chrome/", pos_formatacao: false },
    Instalador { id: "Mozilla.Firefox", nome: "Mozilla Firefox", grupo: "Navegadores",
        serve: "Navegador livre da Mozilla.", fonte: "https://www.mozilla.org/firefox/", pos_formatacao: true },
    Instalador { id: "Brave.Brave", nome: "Brave", grupo: "Navegadores",
        serve: "Navegador com bloqueio de rastreio embutido.", fonte: "https://brave.com/", pos_formatacao: false },
    Instalador { id: "Discord.Discord", nome: "Discord", grupo: "Comunicação",
        serve: "Voz e texto para jogar e conversar.", fonte: "https://discord.com/", pos_formatacao: false },
    Instalador { id: "Telegram.TelegramDesktop", nome: "Telegram", grupo: "Comunicação",
        serve: "Mensagens no PC sincronizadas com o celular.", fonte: "https://telegram.org/", pos_formatacao: false },
    Instalador { id: "Zoom.Zoom", nome: "Zoom", grupo: "Comunicação",
        serve: "Reunião por vídeo.", fonte: "https://zoom.us/", pos_formatacao: false },
    Instalador { id: "VideoLAN.VLC", nome: "VLC", grupo: "Mídia",
        serve: "Toca praticamente qualquer vídeo e áudio.", fonte: "https://www.videolan.org/vlc/", pos_formatacao: true },
    Instalador { id: "Spotify.Spotify", nome: "Spotify", grupo: "Mídia",
        serve: "Música por streaming.", fonte: "https://www.spotify.com/", pos_formatacao: false },
    Instalador { id: "OBSProject.OBSStudio", nome: "OBS Studio", grupo: "Mídia",
        serve: "Gravar tela e fazer live.", fonte: "https://obsproject.com/", pos_formatacao: false },
    Instalador { id: "TheDocumentFoundation.LibreOffice", nome: "LibreOffice", grupo: "Documentos",
        serve: "Texto, planilha e apresentação livres, compatíveis com Office.", fonte: "https://www.libreoffice.org/", pos_formatacao: true },
    Instalador { id: "SumatraPDF.SumatraPDF", nome: "SumatraPDF", grupo: "Documentos",
        serve: "Leitor de PDF leve e rápido.", fonte: "https://www.sumatrapdfreader.org/", pos_formatacao: true },
    Instalador { id: "7zip.7zip", nome: "7-Zip", grupo: "Ferramentas",
        serve: "Abrir e criar .zip, .rar, .7z.", fonte: "https://www.7-zip.org/", pos_formatacao: true },
    Instalador { id: "Notepad++.Notepad++", nome: "Notepad++", grupo: "Ferramentas",
        serve: "Editor de texto leve para código e anotação.", fonte: "https://notepad-plus-plus.org/", pos_formatacao: true },
    Instalador { id: "Microsoft.VisualStudioCode", nome: "Visual Studio Code", grupo: "Ferramentas",
        serve: "Editor de código da Microsoft.", fonte: "https://code.visualstudio.com/", pos_formatacao: false },
    Instalador { id: "Git.Git", nome: "Git", grupo: "Ferramentas",
        serve: "Controle de versão para programar.", fonte: "https://git-scm.com/", pos_formatacao: false },
    Instalador { id: "Microsoft.PowerToys", nome: "Microsoft PowerToys", grupo: "Ferramentas",
        serve: "Utilitários oficiais da Microsoft para o Windows.", fonte: "https://learn.microsoft.com/windows/powertoys/", pos_formatacao: false },
    Instalador { id: "qBittorrent.qBittorrent", nome: "qBittorrent", grupo: "Ferramentas",
        serve: "Cliente de torrent livre, sem propaganda.", fonte: "https://www.qbittorrent.org/", pos_formatacao: false },
    Instalador { id: "Valve.Steam", nome: "Steam", grupo: "Jogos",
        serve: "Loja e biblioteca de jogos da Valve.", fonte: "https://store.steampowered.com/", pos_formatacao: false },
    Instalador { id: "EpicGames.EpicGamesLauncher", nome: "Epic Games", grupo: "Jogos",
        serve: "Loja e biblioteca de jogos da Epic.", fonte: "https://store.epicgames.com/", pos_formatacao: false },
];

/// Apps pré-instalados removíveis com segurança (debloat identificável).
/// Remover é moderado: desfazer é reinstalar pela Microsoft Store.
pub static BLOAT: &[(&str, &str)] = &[
    ("Microsoft.549981C3F5F10", "Cortana"),
    ("Microsoft.BingNews", "Notícias (Bing)"),
    ("Microsoft.BingWeather", "Clima (Bing)"),
    ("Microsoft.BingSearch", "Busca do Bing"),
    ("Microsoft.Clipchamp", "Clipchamp"),
    ("Clipchamp.Clipchamp", "Clipchamp"),
    ("Microsoft.GetHelp", "Obter Ajuda"),
    ("Microsoft.Getstarted", "Introdução / Dicas"),
    ("Microsoft.MicrosoftOfficeHub", "Hub do Office (propaganda)"),
    ("Microsoft.MicrosoftSolitaireCollection", "Paciência"),
    ("Microsoft.MicrosoftStickyNotes", "Notas Autoadesivas"),
    ("Microsoft.People", "Pessoas"),
    ("Microsoft.PowerAutomateDesktop", "Power Automate"),
    ("Microsoft.Todos", "Microsoft To Do"),
    ("Microsoft.WindowsFeedbackHub", "Hub de Comentários"),
    ("Microsoft.WindowsMaps", "Mapas"),
    ("Microsoft.WindowsSoundRecorder", "Gravador de Voz"),
    ("Microsoft.XboxGamingOverlay", "Xbox Game Bar (overlay)"),
    ("Microsoft.XboxSpeechToTextOverlay", "Xbox fala para texto"),
    ("Microsoft.YourPhone", "Vincular ao Celular"),
    ("MicrosoftTeams", "Teams (pessoal)"),
    ("MSTeams", "Teams (novo, pessoal)"),
    ("MicrosoftCorporationII.QuickAssist", "Assistência Rápida"),
    ("Microsoft.MixedReality.Portal", "Portal de Realidade Mista"),
    ("SpotifyAB.SpotifyMusic", "Spotify (pré-instalado)"),
    ("Disney.37853FC22B2CE", "Disney+ (pré-instalado)"),
    ("king.com.CandyCrushSaga", "Candy Crush Saga"),
    ("king.com.CandyCrushSodaSaga", "Candy Crush Soda"),
];

/// Mitos que o programa propositalmente NÃO faz, com o motivo.
pub static NAO_FAZ: &[(&str, &str)] = &[
    ("Desativar o Defender", "sem proteção e ganho de FPS é folclore; quebra outro antivírus e anti-cheat pode reclamar."),
    ("Matar o serviço do Windows Update/Store à força", "quebra update de segurança e driver meses depois. Aqui existe pausar com prazo e política oficial, com aviso grande — nunca desativar serviço no escuro."),
    ("Limpador de registro estilo CCleaner", "apagar chave em massa não acelera nada e apagar a errada quebra programa e boot. Aqui só histórico/MRU conhecido e Run inválido, com backup exportado — e o ganho declarado é organização, não desempenho."),
    ("Limpador de RAM / 'otimizador de memória'", "o Windows usa RAM livre como cache de propósito; esvaziar à força faz reler do disco e gera stutter. Com 32 GB é placebo."),
    ("HPET off, useplatformclock, timer forçado", "o Windows moderno usa o TSC da CPU; essas flags são só para depuração segundo a Microsoft."),
    ("Desfragmentar SSD / apagar pagefile / limpar Prefetch", "SSD usa TRIM; pagefile apagado quebra crash dump; Prefetch ajuda a abrir programa."),
    ("Driver updater genérico e 'game booster' que mata serviço", "troca driver bom por errado e gera stutter no resto do sistema."),
    ("Botão 'otimizar tudo' sem lista", "é assim que a pessoa descobre a quebra 3 dias depois sem saber qual ajuste foi."),
    ("Desativar serviço (em vez de Manual)", "serviço desativado quebra função dias depois sem pista do motivo. Aqui serviço vai para Manual, nunca Desativado."),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_unicos_e_completos() {
        let mut vistos = HashSet::new();
        for item in CATALOGO {
            assert!(vistos.insert(item.id), "id duplicado: {}", item.id);
            assert!(!item.descricao.is_empty() && !item.ganho.is_empty() && !item.aviso.is_empty(),
                "item {} sem explicação completa", item.id);
        }
        assert!(CATALOGO.len() >= 50, "catálogo pequeno demais: {}", CATALOGO.len());
    }

    #[test]
    fn presets_completos_sem_id_errado() {
        // filter_map esconderia id digitado errado: o tamanho tem que bater.
        assert_eq!(preset("essencial").unwrap().len(), 13);
        assert_eq!(preset("pc-fraco").unwrap().len(), 15);
        assert_eq!(preset("gamer").unwrap().len(), 14);
        assert_eq!(preset("trabalho").unwrap().len(), 15);
        assert_eq!(preset("notebook").unwrap().len(), 16);
        assert_eq!(preset("privacidade").unwrap().len(), 15);
        assert_eq!(PRESETS.len(), 6);
        assert_eq!(CATALOGO.len(), 87);
    }

    #[test]
    fn presets_duas_camadas_sem_mistura() {
        const GOSTO: &[&str] = &["modo-escuro", "barra-esquerda", "relogio-segundos",
            "linux-modo-escuro", "pausar-windows-update", "desativar-windows-update",
            "pausar-loja", "desativar-loja", "hibernacao-off"];
        for def in PRESETS {
            let mut vistos = HashSet::new();
            for id in def.nucleo {
                let item = buscar(id).unwrap_or_else(|| panic!("preset {} id inexistente {id}", def.id));
                assert_eq!(item.risco, Risco::Seguro, "núcleo {} com moderado {id}", def.id);
                assert!(vistos.insert(*id), "duplicado em {}", def.id);
                assert!(!matches!(item.acao, Acao::Limpeza(_)), "limpeza em preset {}", def.id);
                assert!(item.acao.tem_desfazer(), "ação única em preset {}: {id}", def.id);
                assert!(!GOSTO.contains(id) || def.id == "pc-fraco" && *id == "hibernacao-off",
                    "item fora de preset entrou em {}: {id}", def.id);
            }
            for id in def.extras {
                let item = buscar(id).unwrap_or_else(|| panic!("preset {} extra inexistente {id}", def.id));
                assert_eq!(item.risco, Risco::Moderado, "extra {} não-moderado {id}", def.id);
                assert!(vistos.insert(*id), "duplicado em {}", def.id);
                assert!(!matches!(item.acao, Acao::Limpeza(_)), "limpeza em preset {}", def.id);
            }
        }
        // Conflitos proibidos.
        let notebook = preset_def("notebook").unwrap();
        assert!(!notebook.nucleo.contains(&"plano-alto-desempenho"));
        assert!(!notebook.extras.contains(&"plano-alto-desempenho"));
        assert!(!notebook.nucleo.contains(&"hibernacao-off"));
        for def in PRESETS {
            assert!(!(def.nucleo.contains(&"efeitos-visuais")
                && def.nucleo.contains(&"sem-transparencia")),
                "conflito efeitos/transparência em {}", def.id);
        }
    }

    #[test]
    fn instaladores_oficiais_sem_download_direto() {
        let mut vistos = HashSet::new();
        for inst in INSTALADORES {
            assert!(vistos.insert(inst.id), "instalador duplicado {}", inst.id);
            assert!(inst.fonte.starts_with("https://"), "fonte não oficial {}", inst.id);
            assert!(!inst.fonte.ends_with(".exe") && !inst.fonte.ends_with(".msi"),
                "download direto de executável {}", inst.id);
            assert!(!inst.serve.is_empty() && !inst.grupo.is_empty());
        }
        assert!(INSTALADORES.iter().any(|i| i.pos_formatacao));
    }

}
