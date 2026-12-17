use crate::engine::executor::run_powershell;
use crate::logger::LOGGER;
use anyhow::Result;

pub fn system_restore_enabled() -> Result<bool> {
    let out = run_powershell(
        r#"Get-ComputerRestorePoint | Where-Object {$_.Drive -eq "C:"} | Measure-Object | Select-Object -ExpandProperty Count"#,
        &[]
    )?;
    Ok(out.trim().parse::<i32>().unwrap_or(0) >= 0)
}

pub fn create_restore_point(description: &str) -> Result<bool> {
    let script = format!(
        "Checkpoint-Computer -Description '{}' -RestorePointType 'MODIFY_SETTINGS'",
        description.replace("'", "''")
    );
    match run_powershell(&script, &[]) {
        Ok(_) => {
            LOGGER.success(format!("Ponto de restauração criado: {}", description));
            Ok(true)
        }
        Err(e) => {
            LOGGER.warn(format!("Não foi possível criar ponto de restauração: {}", e));
            Ok(false)
        }
    }
}