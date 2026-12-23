//! Catálogo declarativo de otimizações.
//! Regra da casa: nenhum item entra sem desfazer, sem explicação em
//! português claro e sem ganho honesto declarado. Nada de tweak milagroso.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Risco {
    Seguro,
    Moderado,
}

impl Risco {
    pub fn rotulo(self) -> &'static str {
        match self {
            Risco::Seguro => "seguro",
            Risco::Moderado => "moderado",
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

/// Um valor de registro do Windows que o item grava ao aplicar.
pub struct RegVal {
    pub chave: &'static str,
    pub nome: &'static str,
    /// Valor gravado ao aplicar (REG_DWORD).
    pub valor: u32,
}

pub enum Acao {
    /// Grava valores REG_DWORD; o backup guarda o estado anterior de cada um.
    Registro(&'static [RegVal]),
    /// powercfg: plano Alto Desempenho (desfazer volta ao plano anterior).
    PlanoAltoDesempenho,
    /// Serviços para inicialização Manual (nunca Desativado).
    ServicosManual(&'static [&'static str]),
    /// powercfg /hibernate off (libera hiberfil.sys).
    HibernacaoOff,
    /// Limpeza de temporários do usuário, sempre com prévia.
    LimpezaTemporarios,
    /// gsettings: schema, chave, valor ao aplicar, valor ao desfazer.
    GSettings(&'static str, &'static str, &'static str, &'static str),
    /// Limpeza de ~/.cache, sempre com prévia.
    LimpezaCacheLinux,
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
    RegVal { chave, nome, valor }
}

static SEM_SUGESTOES: &[RegVal] = &[
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338387Enabled", 0),
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-338388Enabled", 0),
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-353694Enabled", 0),
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SubscribedContent-353696Enabled", 0),
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "SilentInstalledAppsEnabled", 0),
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_IrisRecommendations", 0),
];

static PRIVACIDADE: &[RegVal] = &[
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", "Enabled", 0),
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Privacy", "TailoredExperiencesWithDiagnosticDataEnabled", 0),
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Start_TrackProgs", 0),
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", "RotatingLockScreenEnabled", 0),
];

static TELEMETRIA: &[RegVal] = &[
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", 1),
];

static GAME_MODE: &[RegVal] = &[
    rv(r"HKCU\Software\Microsoft\GameBar", "AutoGameModeEnabled", 1),
    rv(r"HKCU\Software\Microsoft\GameBar", "AllowAutoGameMode", 1),
];

static MOUSE: &[RegVal] = &[
    rv(r"HKCU\Control Panel\Mouse", "MouseSpeed", 0),
    rv(r"HKCU\Control Panel\Mouse", "MouseThreshold1", 0),
    rv(r"HKCU\Control Panel\Mouse", "MouseThreshold2", 0),
];

static EXTENSOES: &[RegVal] = &[
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "HideFileExt", 0),
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "Hidden", 1),
];

static WIDGETS: &[RegVal] = &[
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarDa", 0),
    rv(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", "TaskbarMn", 0),
];

static DELIVERY_OPT: &[RegVal] = &[
    rv(r"HKLM\SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization", "DODownloadMode", 0),
];

static SERVICOS: &[&str] = &["Fax", "XblGameSave", "XboxNetApiSvc", "MapsBroker", "RetailDemo"];

pub static CATALOGO: &[Item] = &[
    Item {
        id: "sem-sugestoes",
        nome: "Desligar sugestões e anúncios do Windows",
        categoria: "Limpeza visual",
        risco: Risco::Seguro,
        sistema: Sistema::Windows,
        admin: false,
        reiniciar: false,
        descricao: "Desliga conteúdo sugerido no Iniciar, dicas, apps instalados em silêncio e recomendações. Não remove nenhum programa.",
        ganho: "menos ruído e notificação; FPS não muda",
        aviso: "Nenhum. Desfazer religa tudo.",
        acao: Acao::Registro(SEM_SUGESTOES),
    },
    Item {
        id: "privacidade-basica",
        nome: "Privacidade básica (ID de anúncio, experiências personalizadas)",
        categoria: "Privacidade",
        risco: Risco::Seguro,
        sistema: Sistema::Windows,
        admin: false,
        reiniciar: false,
        descricao: "Desliga o ID de publicidade, experiências personalizadas com dados de diagnóstico, rastreio de apps mais usados e tela de bloqueio rotativa com sugestões.",
        ganho: "privacidade real, sem quebrar função",
        aviso: "Nenhum.",
        acao: Acao::Registro(PRIVACIDADE),
    },
    Item {
        id: "telemetria-minima",
        nome: "Telemetria no mínimo suportado",
        categoria: "Privacidade",
        risco: Risco::Seguro,
        sistema: Sistema::Windows,
        admin: true,
        reiniciar: false,
        descricao: "Coloca a telemetria no nível básico (1), o mínimo que a edição aceita. Não prometemos 'zero': no Windows Home o sistema ignora valores abaixo do básico.",
        ganho: "menos dados enviados à Microsoft",
        aviso: "Precisa abrir como administrador.",
        acao: Acao::Registro(TELEMETRIA),
    },
    Item {
        id: "game-mode",
        nome: "Modo de Jogo ligado",
        categoria: "Jogos",
        risco: Risco::Seguro,
        sistema: Sistema::Windows,
        admin: false,
        reiniciar: false,
        descricao: "Liga o Modo de Jogo do Windows, que segura Windows Update e reinícios enquanto você joga. Desligar não deu FPS em testes sérios.",
        ganho: "menos interrupção durante o jogo",
        aviso: "Nenhum.",
        acao: Acao::Registro(GAME_MODE),
    },
    Item {
        id: "mouse-sem-aceleracao",
        nome: "Mouse sem aceleração (mira 1:1)",
        categoria: "Jogos",
        risco: Risco::Seguro,
        sistema: Sistema::Windows,
        admin: false,
        reiniciar: true,
        descricao: "Desliga 'Aprimorar precisão do ponteiro'. O cursor anda sempre a mesma distância para o mesmo movimento da mão. Vale para desktop e menus; jogo com raw input já ignora isso.",
        ganho: "mira consistente",
        aviso: "Pode precisar sair e entrar na conta para valer em tudo.",
        acao: Acao::Registro(MOUSE),
    },
    Item {
        id: "mostrar-extensoes",
        nome: "Mostrar extensões e arquivos ocultos",
        categoria: "Utilidade",
        risco: Risco::Seguro,
        sistema: Sistema::Windows,
        admin: false,
        reiniciar: false,
        descricao: "Mostra .exe, .pdf etc. no Explorer e arquivos ocultos. Ajuda a não abrir arquivo disfarçado (ex.: 'foto.jpg.exe').",
        ganho: "segurança e clareza no Explorer",
        aviso: "Nenhum.",
        acao: Acao::Registro(EXTENSOES),
    },
    Item {
        id: "sem-widgets",
        nome: "Tirar Widgets e Chat da barra de tarefas",
        categoria: "Limpeza visual",
        risco: Risco::Seguro,
        sistema: Sistema::Windows,
        admin: false,
        reiniciar: false,
        descricao: "Remove os botões de Widgets (notícias) e Chat da barra de tarefas do Windows 11. Não desinstala nada.",
        ganho: "barra limpa, um processo a menos chamando atenção",
        aviso: "No Windows 10 esse item não tem efeito.",
        acao: Acao::Registro(WIDGETS),
    },
    Item {
        id: "plano-alto-desempenho",
        nome: "Plano de energia Alto Desempenho",
        categoria: "Desempenho",
        risco: Risco::Seguro,
        sistema: Sistema::Windows,
        admin: false,
        reiniciar: false,
        descricao: "Troca o plano de energia para Alto Desempenho. A CPU reage mais rápido a picos; ajuda nos 1% lows, não é FPS milagroso. Em desktop ligado na tomada faz sentido.",
        ganho: "resposta mais rápida da CPU em picos",
        aviso: "Consome mais energia e esquenta um pouco mais no idle. Desfazer volta ao plano anterior.",
        acao: Acao::PlanoAltoDesempenho,
    },
    Item {
        id: "sem-p2p-update",
        nome: "Não compartilhar updates com outros PCs (Delivery Optimization)",
        categoria: "Rede",
        risco: Risco::Seguro,
        sistema: Sistema::Windows,
        admin: true,
        reiniciar: false,
        descricao: "Desliga o compartilhamento P2P de atualizações: seu PC para de usar sua banda para enviar update do Windows para outros computadores. Você continua recebendo updates normalmente.",
        ganho: "sua banda só para você",
        aviso: "Precisa abrir como administrador. Windows Update continua funcionando.",
        acao: Acao::Registro(DELIVERY_OPT),
    },
    Item {
        id: "limpeza-temporarios",
        nome: "Limpar arquivos temporários do usuário",
        categoria: "Espaço em disco",
        risco: Risco::Seguro,
        sistema: Sistema::Windows,
        admin: false,
        reiniciar: false,
        descricao: "Apaga o conteúdo da pasta TEMP do seu usuário: arquivos que programas criaram e esqueceram. Sempre mostra a prévia (quantos arquivos, quantos MB) antes. Nunca mexe em Downloads nem Documentos.",
        ganho: "espaço no SSD",
        aviso: "Não tem desfazer: por isso a prévia é obrigatória. Arquivo em uso é pulado.",
        acao: Acao::LimpezaTemporarios,
    },
    Item {
        id: "servicos-manuais",
        nome: "Serviços pouco usados em Manual (Fax, Xbox, Mapas, Demo)",
        categoria: "Serviços",
        risco: Risco::Moderado,
        sistema: Sistema::Windows,
        admin: true,
        reiniciar: false,
        descricao: "Coloca Fax, salvamento em nuvem do Xbox, rede Xbox, Mapas baixados e modo demonstração de loja em inicialização Manual: só sobem se algo pedir. Nunca 'Desativado', que é o que quebra função dias depois.",
        ganho: "pequeno: menos serviço residente",
        aviso: "Se você usa Xbox Game Pass no PC, o salvamento em nuvem pode demorar a sincronizar. Desfazer restaura o tipo original de cada serviço.",
        acao: Acao::ServicosManual(SERVICOS),
    },
    Item {
        id: "hibernacao-off",
        nome: "Desligar hibernação (libera espaço no SSD)",
        categoria: "Espaço em disco",
        risco: Risco::Moderado,
        sistema: Sistema::Windows,
        admin: true,
        reiniciar: false,
        descricao: "Desliga a hibernação e apaga o hiberfil.sys, que pode ocupar vários GB no SSD. Você perde hibernar e a Inicialização Rápida.",
        ganho: "vários GB livres no SSD",
        aviso: "Sem Inicialização Rápida o boot pode ficar um pouco mais lento. Desfazer religa.",
        acao: Acao::HibernacaoOff,
    },
    // ---- Linux: equivalente seguro, sem fingir paridade ----
    Item {
        id: "linux-sem-animacoes",
        nome: "Desligar animações do GNOME",
        categoria: "Desempenho",
        risco: Risco::Seguro,
        sistema: Sistema::Linux,
        admin: false,
        reiniciar: false,
        descricao: "Desliga as animações da interface do GNOME. Em hardware antigo a sensação de resposta melhora na hora.",
        ganho: "interface mais seca e rápida",
        aviso: "Só GNOME. Desfazer religa.",
        acao: Acao::GSettings("org.gnome.desktop.interface", "enable-animations", "false", "true"),
    },
    Item {
        id: "linux-mouse-flat",
        nome: "Mouse sem aceleração (perfil flat)",
        categoria: "Jogos",
        risco: Risco::Seguro,
        sistema: Sistema::Linux,
        admin: false,
        reiniciar: false,
        descricao: "Coloca o perfil de aceleração do mouse em 'flat': mira 1:1, igual ao item do Windows.",
        ganho: "mira consistente",
        aviso: "Só GNOME. Desfazer volta ao padrão.",
        acao: Acao::GSettings("org.gnome.desktop.peripherals.mouse", "accel-profile", "flat", "default"),
    },
    Item {
        id: "linux-limpeza-cache",
        nome: "Limpar cache do usuário (~/.cache)",
        categoria: "Espaço em disco",
        risco: Risco::Seguro,
        sistema: Sistema::Linux,
        admin: false,
        reiniciar: false,
        descricao: "Apaga o conteúdo de ~/.cache: miniaturas e caches que os programas recriam sozinhos. Prévia obrigatória com tamanho.",
        ganho: "espaço em disco",
        aviso: "Não tem desfazer. Alguns programas recriam cache no próximo uso e podem abrir um pouco mais devagar uma vez.",
        acao: Acao::LimpezaCacheLinux,
    },
];

pub fn buscar(id: &str) -> Option<&'static Item> {
    CATALOGO.iter().find(|i| i.id == id)
}

/// Presets: só itens seguros, revisáveis um a um na simulação.
pub fn preset(nome: &str) -> Option<Vec<&'static Item>> {
    let ids: &[&str] = match nome {
        "essencial" => &[
            "sem-sugestoes", "privacidade-basica", "mostrar-extensoes", "sem-widgets",
            "linux-sem-animacoes",
        ],
        "gamer" => &[
            "sem-sugestoes", "game-mode", "mouse-sem-aceleracao", "plano-alto-desempenho",
            "linux-mouse-flat", "linux-sem-animacoes",
        ],
        "privacidade" => &[
            "privacidade-basica", "telemetria-minima", "sem-sugestoes", "sem-p2p-update",
        ],
        _ => return None,
    };
    Some(ids.iter().filter_map(|id| buscar(id)).collect())
}

/// Apps pré-instalados removíveis com segurança (debloat identificável).
/// Remover é moderado: desfazer é reinstalar pela Microsoft Store.
pub static BLOAT: &[(&str, &str)] = &[
    ("Microsoft.549981C3F5F10", "Cortana"),
    ("Microsoft.BingNews", "Notícias (Bing)"),
    ("Microsoft.BingWeather", "Clima (Bing)"),
    ("Microsoft.Clipchamp", "Clipchamp"),
    ("Microsoft.GetHelp", "Obter Ajuda"),
    ("Microsoft.Getstarted", "Introdução / Dicas"),
    ("Microsoft.MicrosoftSolitaireCollection", "Paciência"),
    ("Microsoft.MicrosoftStickyNotes", "Notas Autoadesivas"),
    ("Microsoft.People", "Pessoas"),
    ("Microsoft.PowerAutomateDesktop", "Power Automate"),
    ("Microsoft.Todos", "Microsoft To Do"),
    ("Microsoft.WindowsFeedbackHub", "Hub de Comentários"),
    ("Microsoft.WindowsMaps", "Mapas"),
    ("Microsoft.XboxGamingOverlay", "Xbox Game Bar (overlay)"),
    ("Microsoft.YourPhone", "Vincular ao Celular"),
    ("MicrosoftTeams", "Teams (pessoal)"),
    ("Clipchamp.Clipchamp", "Clipchamp"),
];

/// Mitos que o programa propositalmente NÃO faz, com o motivo.
pub static NAO_FAZ: &[(&str, &str)] = &[
    ("Desativar o Defender", "sem proteção e ganho de FPS é folclore; quebra outro antivírus e anti-cheat pode reclamar."),
    ("Desativar Windows Update ou a Store", "para update de segurança e driver; a quebra aparece meses depois e o conserto é reinstalar."),
    ("Limpador de registro", "chave órfã custa kilobytes e nunca é lida; apagar a errada quebra programa e boot. Ganho medido: nenhum."),
    ("Limpador de RAM / 'otimizador de memória'", "o Windows usa RAM livre como cache de propósito; esvaziar à força faz reler do disco e gera stutter. Com 32 GB é placebo."),
    ("HPET off, useplatformclock, timer forçado", "o Windows moderno usa o TSC da CPU; essas flags são só para depuração segundo a Microsoft."),
    ("Desfragmentar SSD / apagar pagefile / limpar Prefetch", "SSD usa TRIM; pagefile apagado quebra crash dump; Prefetch ajuda a abrir programa."),
    ("Driver updater genérico e 'game booster' que mata serviço", "troca driver bom por errado e gera stutter no resto do sistema."),
    ("Botão 'otimizar tudo' sem lista", "é assim que a pessoa descobre a quebra 3 dias depois sem saber qual ajuste foi."),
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
    }

    #[test]
    fn presets_so_tem_item_seguro() {
        for nome in ["essencial", "gamer", "privacidade"] {
            for item in preset(nome).unwrap() {
                assert_eq!(item.risco, Risco::Seguro, "preset {nome} com item moderado {}", item.id);
            }
        }
    }
}
