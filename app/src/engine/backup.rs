use crate::engine::executor::{run_powershell, run_cmd};
use crate::logger::LOGGER;
use anyhow::Result;
use chrono::Local;
use dirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use winreg::enums::*;
use winreg::RegKey;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct BackupEntry {
    pub timestamp: String,
    pub category: String,
    pub description: String,
    pub registry: Vec<RegBackup>,
    pub services: Vec<ServiceBackup>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct RegBackup {
    pub hive: String,
    pub path: String,
    pub name: String,
    pub existed: bool,
    pub vtype: u32,
    pub data: Vec<u8>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ServiceBackup {
    pub name: String,
    pub existed: bool,
    pub start_type: Option<u32>,
}

#[derive(Serialize, Deserialize, Debug, Default)]
pub struct BackupFile {
    pub version: u32,
    pub created_at: String,
    pub entries: Vec<BackupEntry>,
}

const BACKUP_VERSION: u32 = 1;

fn backup_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| std::env::current_dir().unwrap())
        .join("BananaOptimizer")
        .join("backups")
}

fn read_reg_raw(hive: &str, path: &str, name: &str) -> Option<(bool, u32, Vec<u8>)> {
    let root = match hive {
        "HKLM" => RegKey::predef(HKEY_LOCAL_MACHINE),
        "HKCU" => RegKey::predef(HKEY_CURRENT_USER),
        _ => return None,
    };
    let key = root.open_subkey_with_flags(path, KEY_READ | KEY_WOW64_64KEY).ok()?;
    let val = key.get_raw_value(name).ok()?;
    Some((true, val.vtype, val.bytes))
}

pub fn snapshot_registry(keys: &[(&str, &str, &str)]) -> Vec<RegBackup> {
    keys.iter().filter_map(|(hive, path, name)| {
        read_reg_raw(hive, path, name).map(|(existed, vtype, data)| RegBackup {
            hive: hive.into(), path: path.into(), name: name.into(), existed, vtype, data,
        })
    }).collect()
}

pub fn snapshot_services(names: &[&str]) -> Vec<ServiceBackup> {
    names.iter().filter_map(|name| {
        let path = format!(r"SYSTEM\CurrentControlSet\Services\{}", name);
        let start = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(&path, KEY_READ | KEY_WOW64_64KEY)
            .ok()?
            .get_value::<u32, _>("Start").ok();
        Some(ServiceBackup { name: name.into(), existed: true, start_type: start })
    }).collect()
}

pub fn save_backup(entry: BackupEntry) -> Result<PathBuf> {
    let dir = backup_dir();
    fs::create_dir_all(&dir)?;
    let mut file = BackupFile { version: BACKUP_VERSION, created_at: Local::now().to_rfc3339(), entries: vec![] };
    let path = dir.join(format!("backup-{}.json", Local::now().format("%Y%m%d-%H%M%S")));
    if path.exists() {
        let txt = fs::read_to_string(&path)?;
        file = serde_json::from_str(&txt).unwrap_or(file);
    }
    file.entries.push(entry);
    fs::write(&path, serde_json::to_string_pretty(&file)?)?;
    LOGGER.success(format!("Backup salvo: {}", path.display()));
    Ok(path)
}

pub fn load_all_backups() -> Vec<(PathBuf, BackupFile)> {
    let dir = backup_dir();
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.path().extension().map(|x| x == "json").unwrap_or(false) {
                if let Ok(txt) = fs::read_to_string(e.path()) {
                    if let Ok(bf) = serde_json::from_str::<BackupFile>(&txt) {
                        out.push((e.path(), bf));
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out
}

pub fn restore_registry(entry: &RegBackup) -> Result<()> {
    let root = match entry.hive.as_str() {
        "HKLM" => RegKey::predef(HKEY_LOCAL_MACHINE),
        "HKCU" => RegKey::predef(HKEY_CURRENT_USER),
        _ => anyhow::bail!("hive inválido"),
    };
    let key = root.create_subkey_with_flags(&entry.path, KEY_SET_VALUE | KEY_WOW64_64KEY)?.0;
    if entry.existed {
        key.set_raw_value(&entry.name, &winreg::RegValue { bytes: entry.data.clone(), vtype: entry.vtype })?;
    } else {
        let _ = key.delete_value(&entry.name);
    }
    Ok(())
}

pub fn restore_service(entry: &ServiceBackup) -> Result<()> {
    if !entry.existed { return Ok(()); }
    let path = format!(r"SYSTEM\CurrentControlSet\Services\{}", entry.name);
    let key = RegKey::predef(HKEY_LOCAL_MACHINE).create_subkey_with_flags(&path, KEY_SET_VALUE | KEY_WOW64_64KEY)?.0;
    if let Some(start) = entry.start_type {
        key.set_value("Start", &start)?;
    }
    let mode = match entry.start_type.unwrap_or(3) {
        2 => "auto", 3 => "demand", 4 => "disabled", _ => "demand"
    };
    let _ = run_cmd("sc.exe", &["config", &entry.name, "start=", mode]);
    Ok(())
}

pub fn revert_backup_file(path: &PathBuf) -> Result<()> {
    let txt = fs::read_to_string(path)?;
    let bf: BackupFile = serde_json::from_str(&txt)?;
    for entry in bf.entries.iter().rev() {
        for reg in entry.registry.iter().rev() { let _ = restore_registry(reg); }
        for svc in entry.services.iter().rev() { let _ = restore_service(svc); }
    }
    LOGGER.success(format!("Reversão aplicada de {}", path.display()));
    Ok(())
}