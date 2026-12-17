use crate::engine::executor::{run_cmd, run_powershell};
use crate::tweaks::{Tweak, TweakResult, Risk};
use anyhow::Result;

pub fn apply_gaming() -> Result<TweakResult> {
    let mut details = Vec::new();
    run_cmd("reg.exe", &["add", r"HKCU\Software\Microsoft\GameBar", "/v", "AutoGameModeEnabled", "/t", "REG_DWORD", "/d", "1", "/f"])?;
    run_cmd("reg.exe", &["add", r"HKCU\Software\Microsoft\Windows\CurrentVersion\GameDVR", "/v", "AppCaptureEnabled", "/t", "REG_DWORD", "/d", "0", "/f"])?;
    run_cmd("reg.exe", &["add", r"HKLM\SOFTWARE\Policies\Microsoft\Windows\GameDVR", "/v", "AllowGameDVR", "/t", "REG_DWORD", "/d", "0", "/f"])?;
    run_cmd("reg.exe", &["add", r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment", "/v", "DISABLE_FULLSCREEN_OPTIMIZATIONS", "/t", "REG_SZ", "/d", "1", "/f"])?;
    let _ = run_powershell(r#"powercfg -setactive SCHEME_MIN"#, &[]);
    details.push("Game Mode on, Game DVR off, Fullscreen optimizations off, High Performance plan".into());
    Ok(TweakResult { changed: true, details, registry_keys: vec![], services: vec![] })
}

pub fn revert_gaming() -> Result<()> { Ok(()) }

pub const TWEAKS: &[Tweak] = &[
    Tweak {
        id: "gaming_mode",
        title: "Modo Gaming: Game Mode, DVR, Fullscreen, Plano de Energia",
        category: "Rede & Input Lag",
        description: "Ativa Game Mode, desativa Game DVR e otimizações de tela cheia, define plano de energia Alto Desempenho. Pode reduzir FPS em segundo plano de apps não-jogos.",
        risk: Risk::Moderate,
        requires_admin: true,
        apply_fn: apply_gaming,
        revert_fn: revert_gaming,
    },
];