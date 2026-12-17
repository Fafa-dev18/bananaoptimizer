use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RegHive {
    Hklm,
    Hkcu,
}

impl RegHive {
    pub fn prefix(&self) -> &'static str {
        match self {
            RegHive::Hklm => "HKLM",
            RegHive::Hkcu => "HKCU",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value")]
pub enum RegData {
    Dword(u32),
    Sz(String),
    ExpandSz(String),
    Qword(u64),
}

impl RegData {
    pub fn describe(&self) -> String {
        match self {
            RegData::Dword(v) => format!("DWORD 0x{v:08X} ({v})"),
            RegData::Sz(v) => format!("SZ \"{v}\""),
            RegData::ExpandSz(v) => format!("EXPAND_SZ \"{v}\""),
            RegData::Qword(v) => format!("QWORD {v}"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RegOp {
    pub hive: RegHive,
    pub path: String,
    pub name: String,
    pub data: RegData,
}

impl RegOp {
    pub fn key_id(&self) -> String {
        format!(
            "{}|{}|{}",
            self.hive.prefix(),
            self.path.to_lowercase(),
            self.name.to_lowercase()
        )
    }

    pub fn full_path(&self) -> String {
        format!("{}\\{}\\{}", self.hive.prefix(), self.path, self.name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    DisableNagle,
    CleanupTemp,
    DebloatApps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Risk {
    Safe,
    Advanced,
}

#[derive(Clone, Debug)]
pub struct Feature {
    pub id: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub details: &'static [&'static str],
    pub admin_required: bool,
    pub recommended: bool,
    pub reversible: bool,
    pub risk: Risk,
    pub registry: Vec<RegOp>,
    pub services: Vec<&'static str>,
    pub actions: Vec<Action>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct FeatureSummary {
    pub id: String,
    pub title: String,
    pub count_registry: usize,
    pub count_services: usize,
    pub count_actions: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RegistryBackup {
    pub hive: RegHive,
    pub path: String,
    pub name: String,
    pub existed: bool,
    pub vtype: Option<u32>,
    pub bytes: Option<Vec<u8>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ServiceBackup {
    pub name: String,
    pub existed: bool,
    pub start: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackupFile {
    pub version: u32,
    pub created_at: String,
    pub app_version: String,
    pub registry: Vec<RegistryBackup>,
    pub services: Vec<ServiceBackup>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct ApplyReport {
    pub backup_file: Option<String>,
    pub changed_registry: usize,
    pub changed_services: usize,
    pub freed_bytes: u64,
    pub removed_files: usize,
    pub removed_apps: usize,
    pub restore_point: Option<bool>,
    pub errors: usize,
    pub lines: Vec<String>,
    pub dry_run: bool,
}

#[derive(Clone, Debug, Default)]
pub struct RevertReport {
    pub restored_registry: usize,
    pub restored_services: usize,
    pub restored_files: usize,
    pub failed_files: usize,
    pub errors: usize,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct SystemInfo {
    pub os: String,
    pub cpu: String,
    pub ram_gb: f64,
    pub admin: bool,
    pub portable: bool,
    pub data_dir: String,
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}
