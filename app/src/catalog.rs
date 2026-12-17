use crate::model::{Action, Feature, RegData, RegHive, RegOp, Risk};

fn dword(path: &str, name: &str, value: u32) -> RegOp {
    RegOp {
        hive: RegHive::Hklm,
        path: path.to_string(),
        name: name.to_string(),
        data: RegData::Dword(value),
    }
}

fn hkcu_dword(path: &str, name: &str, value: u32) -> RegOp {
    RegOp {
        hive: RegHive::Hkcu,
        path: path.to_string(),
        name: name.to_string(),
        data: RegData::Dword(value),
    }
}

fn hkcu_sz(path: &str, name: &str, value: &str) -> RegOp {
    RegOp {
        hive: RegHive::Hkcu,
        path: path.to_string(),
        name: name.to_string(),
        data: RegData::Sz(value.to_string()),
    }
}

fn hklm_sz(path: &str, name: &str, value: &str) -> RegOp {
    RegOp {
        hive: RegHive::Hklm,
        path: path.to_string(),
        name: name.to_string(),
        data: RegData::Sz(value.to_string()),
    }
}

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn features() -> Vec<Feature> {
    let data_collection = r"SOFTWARE\Policies\Microsoft\Windows\DataCollection";
    let cloud_content = r"SOFTWARE\Policies\Microsoft\Windows\CloudContent";
    let desktop = r"Control Panel\Desktop";
    let mouse = r"Control Panel\Mouse";
    let game_config = r"System\GameConfigStore";
    let game_bar = r"Software\Microsoft\GameBar";
    let game_dvr = r"SOFTWARE\Policies\Microsoft\Windows\GameDVR";
    let priority = r"SYSTEM\CurrentControlSet\Control\PriorityControl";
    let multimedia = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile";
    let games_task = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games";

    vec![
        Feature {
            id: "telemetry",
            title: "Desativar telemetria",
            category: "Privacidade",
            description: "Bloqueia a coleta de dados de diagnóstico da Microsoft e desativa os serviços de telemetria do Windows.",
            details: &[
                "AllowTelemetry = 0 (política de diagnóstico desativada)",
                "Desativa o envio do nome do dispositivo e downloads de configuração",
                "Desliga os serviços DiagTrack e dmwappushservice",
                "Impede sugestões e apps promovidos pela Microsoft",
            ],
            admin_required: true,
            recommended: true,
            reversible: true,
            risk: Risk::Safe,
            registry: vec![
                dword(data_collection, "AllowTelemetry", 0),
                dword(data_collection, "AllowDeviceNameInTelemetry", 0),
                dword(data_collection, "DisableOneSettingsDownloads", 1),
                dword(data_collection, "LimitDiagnosticLogCollection", 1),
                dword(cloud_content, "DisableWindowsConsumerFeatures", 1),
            ],
            services: vec!["DiagTrack", "dmwappushservice"],
            actions: vec![],
        },
        Feature {
            id: "temp_cleanup",
            title: "Limpeza de temporários",
            category: "Limpeza",
            description: "Remove arquivos temporários, cache de shaders DirectX, crash dumps e o lixo acumulado do Windows.",
            details: &[
                "Limpa %TEMP% e C:\\Windows\\Temp",
                "Remove cache de shaders em %LOCALAPPDATA%\\D3DSCache",
                "Remove crash dumps antigos",
                "Ignora arquivos em uso e nunca toca em documentos pessoais",
            ],
            admin_required: false,
            recommended: true,
            reversible: false,
            risk: Risk::Safe,
            registry: vec![],
            services: vec![],
            actions: vec![Action::CleanupTemp],
        },
        Feature {
            id: "registry_perf",
            title: "Otimização de registro",
            category: "Desempenho",
            description: "Reduz atrasos da interface e acelera o encerramento de aplicativos travados com ajustes seguros no registro.",
            details: &[
                "MenuShowDelay = 0 (menus abrem instantaneamente)",
                "AutoEndTasks = 1 (encerra apps travados no logoff)",
                "WaitToKillAppTimeout e HungAppTimeout = 2000 ms",
                "Backup automático de cada valor antes de alterar",
            ],
            admin_required: false,
            recommended: true,
            reversible: true,
            risk: Risk::Safe,
            registry: vec![
                hkcu_sz(desktop, "MenuShowDelay", "0"),
                hkcu_sz(desktop, "AutoEndTasks", "1"),
                hkcu_sz(desktop, "WaitToKillAppTimeout", "2000"),
                hkcu_sz(desktop, "HungAppTimeout", "2000"),
            ],
            services: vec![],
            actions: vec![],
        },
        Feature {
            id: "gaming",
            title: "Modo gaming e input lag",
            category: "Gaming",
            description: "Desativa Game DVR e aceleração do mouse, prioriza jogos em primeiro plano e ativa o Modo Jogo.",
            details: &[
                "Game DVR desligado (menos overhead em segundo plano)",
                "Aceleração do mouse desativada (input mais previsível)",
                "Prioridade de CPU para o jogo em primeiro plano",
                "AutoGameMode ativado e painel inicial do Xbox desativado",
            ],
            admin_required: true,
            recommended: true,
            reversible: true,
            risk: Risk::Safe,
            registry: vec![
                hkcu_sz(mouse, "MouseSpeed", "0"),
                hkcu_sz(mouse, "MouseThreshold1", "0"),
                hkcu_sz(mouse, "MouseThreshold2", "0"),
                hkcu_dword(game_config, "GameDVR_Enabled", 0),
                hkcu_dword(game_config, "GameDVR_FSEBehaviorMode", 2),
                dword(game_dvr, "AllowGameDVR", 0),
                hkcu_dword(game_bar, "AutoGameModeEnabled", 1),
                hkcu_dword(game_bar, "ShowStartupPanel", 0),
                hkcu_dword(game_bar, "UseNexusForGameBarEnabled", 0),
                dword(priority, "Win32PrioritySeparation", 38),
            ],
            services: vec![],
            actions: vec![],
        },
        Feature {
            id: "network",
            title: "Tweaks de rede e latência",
            category: "Rede",
            description: "Reduz o throttling de rede, prioriza tráfego de jogos e desativa o algoritmo de Nagle em todas as interfaces.",
            details: &[
                "NetworkThrottlingIndex desativado e SystemResponsiveness = 10",
                "Perfil de tarefas de jogos com prioridade alta de rede/GPU",
                "Nagle desativado (TcpAckFrequency=1, TCPNoDelay=1)",
                "Aplicado apenas nas interfaces de rede existentes",
            ],
            admin_required: true,
            recommended: true,
            reversible: true,
            risk: Risk::Safe,
            registry: vec![
                dword(multimedia, "NetworkThrottlingIndex", 0xFFFF_FFFF),
                dword(multimedia, "SystemResponsiveness", 10),
                dword(games_task, "GPU Priority", 8),
                dword(games_task, "Priority", 6),
                hklm_sz(games_task, "Scheduling Category", "High"),
                hklm_sz(games_task, "SFIO Priority", "High"),
            ],
            services: vec![],
            actions: vec![Action::DisableNagle],
        },
        Feature {
            id: "services",
            title: "Serviços desnecessários",
            category: "Sistema",
            description: "Desativa serviços que consomem RAM, disco e rede sem necessidade para a maioria dos usuários.",
            details: &[
                "SysMain (Superfetch), Mapas, Fax e Registro Remoto",
                "Relatórios de Erro do Windows e Localização (lfsvc)",
                "DiagTrack e dmwappushservice (telemetria)",
                "Totalmente reversível: reinicie o PC após reverter",
            ],
            admin_required: true,
            recommended: true,
            reversible: true,
            risk: Risk::Safe,
            registry: vec![],
            services: vec![
                "SysMain",
                "MapsBroker",
                "RetailDemo",
                "Fax",
                "RemoteRegistry",
                "WerSvc",
                "lfsvc",
                "DiagTrack",
                "dmwappushservice",
            ],
            actions: vec![],
        },
        Feature {
            id: "debloat",
            title: "Debloat do Windows",
            category: "Avançado",
            description: "Remove apps pré-instalados que a maioria nunca usa, como Bing News, Weather, Skype, Cortana e Clipchamp.",
            details: &[
                "Remove 19 apps opcionais do usuário atual",
                "Remove os mesmos apps do provisionamento (novas contas)",
                "Não remove Store, Calculadora, Fotos, Câmera, Notepad ou Terminal",
                "Não reversível automaticamente — reinstale pela Microsoft Store se precisar",
            ],
            admin_required: true,
            recommended: false,
            reversible: false,
            risk: Risk::Advanced,
            registry: vec![],
            services: vec![],
            actions: vec![Action::DebloatApps],
        },
    ]
}

pub fn selected_ids(mode: &str) -> Vec<String> {
    let all = features();
    match mode {
        "all" => all.iter().map(|f| f.id.to_string()).collect(),
        "default" | "recommended" => all
            .iter()
            .filter(|f| f.recommended)
            .map(|f| f.id.to_string())
            .collect(),
        other => other
            .split(',')
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect(),
    }
}

pub fn recommended_ids() -> Vec<String> {
    selected_ids("recommended")
}

pub fn all_ids() -> Vec<String> {
    selected_ids("all")
}

pub fn find_features(ids: &[String]) -> (Vec<Feature>, Vec<String>) {
    let all = features();
    let mut found = Vec::new();
    let mut unknown = Vec::new();
    for id in ids {
        let id = id.to_lowercase();
        if let Some(feature) = all.iter().find(|f| f.id == id) {
            if !found.iter().any(|f: &Feature| f.id == feature.id) {
                found.push(feature.clone());
            }
        } else {
            unknown.push(id);
        }
    }
    (found, unknown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_are_unique_and_defaults_are_valid() {
        let all = features();
        let ids: HashSet<&str> = all.iter().map(|f| f.id).collect();
        assert_eq!(ids.len(), all.len());
        assert!(all.len() >= 7);
        let recommended = recommended_ids();
        assert!(!recommended.is_empty());
        assert!(!recommended.contains(&"debloat".to_string()));
        assert!(recommended.iter().all(|id| ids.contains(id.as_str())));
    }

    #[test]
    fn unknown_ids_are_reported() {
        let (found, unknown) = find_features(&["gaming".into(), "nao_existe".into()]);
        assert_eq!(found.len(), 1);
        assert_eq!(unknown, vec!["nao_existe".to_string()]);
    }
}
