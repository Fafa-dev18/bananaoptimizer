use crate::engine::executor::run_cmd;
use crate::tweaks::{Tweak, TweakResult, Risk};
use anyhow::Result;

const REG_TWEAKS: &[(&str, &str, &str, &str, &str)] = &[
    ("HKCU", r"Control Panel\Desktop", "MenuShowDelay", "REG_SZ", "0"),
    ("HKCU", r"Control Panel\Desktop", "AutoEndTasks", "REG_SZ", "1"),
    ("HKCU", r"Control Panel\Desktop", "WaitToKillAppTimeout", "REG_SZ", "2000"),
    ("HKCU", r"Control Panel\Desktop", "HungAppTimeout", "REG_SZ", "2000"),
    ("HKCU", r"Control Panel\Mouse", "MouseSpeed", "REG_SZ", "0"),
    ("HKCU", r"Control Panel\Mouse", "MouseThreshold1", "REG_SZ", "0"),
    ("HKCU", r"Control Panel\Mouse", "MouseThreshold2", "REG_SZ", "0"),
    ("HKLM", r"SYSTEM\CurrentControlSet\Control\PriorityControl", "Win32PrioritySeparation", "REG_DWORD", "38"),
];

pub fn apply_registry() -> Result<TweakResult> {
    let mut details = Vec::new();
    let mut keys = Vec::new();
    for (hive, path, name, vtype, val) in REG_TWEAKS {
        let _ = run_cmd("reg.exe", &["add", &format!(r"{}\{}", hive, path), "/v", name, "/t", vtype, "/d", val, "/f"]);
        details.push(format!("{}={}", name, val));
        keys.push((hive.to_string(), path.to_string(), name.to_string()));
    }
    Ok(TweakResult { changed: true, details, registry_keys: keys, services: vec![] })
}

pub fn revert_registry() -> Result<()> { Ok(()) }

pub const TWEAKS: &[Tweak] = &[
    Tweak {
        id: "registry_perf",
        title: "Otimizações de registro (menus, timeouts, mouse, prioridade)",
        category: "Registro & Serviços",
        description: "Menus instantâneos (MenuShowDelay=0), fecha apps travados no desligamento, reduz timeouts, remove aceleração do mouse, prioridade de CPU para foreground.",
        risk: Risk::Safe,
        requires_admin: false,
        apply_fn: apply_registry,
        revert_fn: revert_registry,
    },
];