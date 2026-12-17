use crate::engine::executor::{run_cmd, run_powershell};
use crate::logger::LOGGER;
use anyhow::Result;

pub fn winget_available() -> bool {
    run_cmd("winget.exe", &["--version"]).is_ok()
}

pub fn winget_search(id: &str) -> Result<bool> {
    let out = run_cmd("winget.exe", &["search", "--id", id, "--exact", "--source", "winget"])?;
    Ok(out.contains(id))
}

pub fn winget_install(ids: &[&str]) -> Result<()> {
    for id in ids {
        LOGGER.info(format!("Instalando via winget: {}", id));
        let _out = run_cmd("winget.exe", &["install", "--id", id, "--source", "winget", "--accept-source-agreements", "--accept-package-agreements", "--silent"])?;
        LOGGER.success(format!("Instalado: {}", id));
    }
    Ok(())
}

pub fn winget_upgrade_all() -> Result<()> {
    let _ = run_cmd("winget.exe", &["upgrade", "--all", "--accept-source-agreements", "--accept-package-agreements", "--silent"]);
    Ok(())
}