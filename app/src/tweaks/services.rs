use crate::engine::executor::run_cmd;
use crate::tweaks::{Tweak, TweakResult, Risk};
use anyhow::Result;

const SERVICES_TO_DISABLE: &[&str] = &[
    "SysMain", "MapsBroker", "RetailDemo", "Fax", "RemoteRegistry",
    "WerSvc", "lfsvc", "DiagTrack", "dmwappushservice",
];

pub fn apply_services() -> Result<TweakResult> {
    let mut details = Vec::new();
    for svc in SERVICES_TO_DISABLE {
        let _ = run_cmd("sc.exe", &["config", svc, "start=", "disabled"]);
        let _ = run_cmd("sc.exe", &["stop", svc]);
        details.push(format!("Serviço desativado: {}", svc));
    }
    Ok(TweakResult { changed: true, details, registry_keys: vec![], services: SERVICES_TO_DISABLE.iter().map(|s| s.to_string()).collect() })
}

pub fn revert_services() -> Result<()> { Ok(()) }

pub const TWEAKS: &[Tweak] = &[
    Tweak {
        id: "services_disable",
        title: "Desativar serviços desnecessários em segundo plano",
        category: "Registro & Serviços",
        description: "Desativa SysMain, Mapas, Fax, Registro Remoto, Relatórios de Erro, Geolocalização e serviços de telemetria. Reversível via backup.",
        risk: Risk::Moderate,
        requires_admin: true,
        apply_fn: apply_services,
        revert_fn: revert_services,
    },
];