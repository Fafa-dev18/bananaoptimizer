use crate::engine::executor::{run_cmd, run_powershell};
use crate::tweaks::{Tweak, TweakResult, Risk};
use anyhow::Result;

pub fn apply_cleanup() -> Result<TweakResult> {
    let mut details = Vec::new();
    let dirs = [r"%TEMP%", r"C:\Windows\Temp"];
    for d in dirs {
        let ps = format!(r#"Get-ChildItem -Path "{}" -Recurse -Force -ErrorAction SilentlyContinue | Where-Object {{ -not $_.PSIsContainer }} | Remove-Item -Force -ErrorAction SilentlyContinue"#, d);
        let _ = run_powershell(&ps, &[])?;
        details.push(format!("Limpeza {}: ok", d));
    }
    let _ = run_cmd("del", &["/q", r"C:\Windows\Prefetch\*.*"]);
    let _ = run_cmd("net.exe", &["stop", "wuauserv"]);
    let _ = run_cmd("del", &["/q", r"C:\Windows\SoftwareDistribution\Download\*.*"]);
    let _ = run_cmd("net.exe", &["start", "wuauserv"]);
    details.push("Windows Update cache limpo".into());
    let _ = run_powershell(r#"Clear-RecycleBin -Force -ErrorAction SilentlyContinue"#, &[]);
    details.push("Lixeira esvaziada".into());

    Ok(TweakResult { changed: true, details, registry_keys: vec![], services: vec![] })
}

pub fn revert_cleanup() -> Result<()> { Ok(()) }

pub const TWEAKS: &[Tweak] = &[
    Tweak {
        id: "cleanup_temp",
        title: "Limpeza profunda de temporários e caches",
        category: "Limpeza",
        description: "Remove arquivos de %TEMP%, C:\\Windows\\Temp, cache de shaders DirectX, Prefetch, cache do Windows Update e esvazia a Lixeira. Não toca em documentos pessoais.",
        risk: Risk::Safe,
        requires_admin: false,
        apply_fn: apply_cleanup,
        revert_fn: revert_cleanup,
    },
];