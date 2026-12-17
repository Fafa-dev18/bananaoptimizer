use crate::engine::executor::{run_cmd, run_powershell};
use crate::tweaks::{Tweak, TweakResult, Risk};
use anyhow::Result;

pub fn apply_network() -> Result<TweakResult> {
    let mut details = Vec::new();
    run_cmd("ipconfig.exe", &["/flushdns"])?;
    details.push("DNS flush".into());
    run_cmd("netsh.exe", &["int", "tcp", "set", "global", "autotuninglevel=normal"])?;
    run_cmd("netsh.exe", &["int", "tcp", "set", "global", "ecncapability=enabled"])?;
    run_cmd("netsh.exe", &["int", "tcp", "set", "heurstics", "disabled"])?;
    details.push("TCP autotuning/ECN/heuristics".into());
    let ps = r#"
        Get-NetAdapter | Where-Object { $_.Status -eq "Up" } | ForEach-Object {
            $name = $_.Name
            powercfg -devicequery wake_from_any | Where-Object { $_ -like "*$name*" } | ForEach-Object {
                powercfg -devicedisablewake $_
            }
        }
    "#;
    let _ = run_powershell(ps, &[]);
    details.push("Power management NICs ajustado".into());
    Ok(TweakResult { changed: true, details, registry_keys: vec![], services: vec![] })
}

pub fn revert_network() -> Result<()> { Ok(()) }

pub const TWEAKS: &[Tweak] = &[
    Tweak {
        id: "network_tweaks",
        title: "Otimizações de rede (DNS, TCP, power NIC)",
        category: "Rede & Input Lag",
        description: "Flush DNS, ajusta autotuning/ECN TCP, desativa heurísticas e desliga economia de energia em adaptadores ativos para reduzir latência.",
        risk: Risk::Moderate,
        requires_admin: true,
        apply_fn: apply_network,
        revert_fn: revert_network,
    },
];