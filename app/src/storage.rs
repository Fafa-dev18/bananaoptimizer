use crate::model::BackupFile;
use chrono::Local;
use std::fs;
use std::path::{Path, PathBuf};

pub fn is_portable() -> bool {
    if let Ok(value) = std::env::var("BANANA_PORTABLE") {
        let v = value.trim().to_lowercase();
        if v == "1" || v == "true" || v == "yes" {
            return true;
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|p| p.join("portable.txt").exists()))
        .unwrap_or(false)
}

pub fn data_dir() -> PathBuf {
    if is_portable() {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                return dir.join("data");
            }
        }
    }
    dirs::data_dir()
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("BananaOptimizer")
}

pub fn backup_dir() -> PathBuf {
    data_dir().join("backups")
}

pub fn logs_dir() -> PathBuf {
    data_dir().join("logs")
}

pub fn ensure_dirs() {
    let _ = fs::create_dir_all(backup_dir());
    let _ = fs::create_dir_all(logs_dir());
}

pub fn now_stamp() -> String {
    Local::now().format("%Y%m%d-%H%M%S-%3f").to_string()
}

pub fn now_readable() -> String {
    Local::now().format("%d/%m/%Y %H:%M:%S").to_string()
}

pub fn save_backup(backup: &BackupFile) -> Result<PathBuf, String> {
    ensure_dirs();
    let dir = backup_dir();
    let base = format!("backup-{}", now_stamp());
    let mut path = dir.join(format!("{base}.json"));
    let mut counter = 1;
    while path.exists() {
        path = dir.join(format!("{base}-{counter}.json"));
        counter += 1;
    }
    let json = serde_json::to_string_pretty(backup).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn list_backups() -> Vec<PathBuf> {
    let dir = backup_dir();
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .map(|e| e.eq_ignore_ascii_case("json"))
                .unwrap_or(false)
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("backup-"))
                    .unwrap_or(false)
        })
        .collect();
    files.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    files
}

pub fn load_backup(path: &Path) -> Result<BackupFile, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

pub fn remove_backup(path: &Path) -> Result<(), String> {
    fs::remove_file(path).map_err(|e| e.to_string())
}

pub fn append_log(lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    ensure_dirs();
    let path = logs_dir().join("optimizer.log");
    let mut content = String::new();
    let stamp = now_readable();
    for line in lines {
        content.push_str(&format!("[{stamp}] {line}\n"));
    }
    use std::io::Write;
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(content.as_bytes());
    }
}

pub fn read_recent_log(max_lines: usize) -> Vec<String> {
    let path = logs_dir().join("optimizer.log");
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
    if lines.len() > max_lines {
        lines = lines.split_off(lines.len() - max_lines);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_files_roundtrip_and_sort() {
        let backup = BackupFile {
            version: 1,
            created_at: "teste".into(),
            app_version: "1.0.0".into(),
            registry: vec![],
            services: vec![],
            notes: vec!["teste".into()],
        };
        let path = save_backup(&backup).expect("salvar backup");
        let loaded = load_backup(&path).expect("carregar backup");
        assert_eq!(loaded.notes, vec!["teste".to_string()]);
        let listed = list_backups();
        assert!(listed.iter().any(|p| p == &path));
        remove_backup(&path).expect("remover backup");
    }
}
