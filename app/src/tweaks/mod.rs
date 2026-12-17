use crate::engine::executor::{run_powershell, run_cmd};
use crate::engine::backup::{snapshot_registry, snapshot_services, save_backup, BackupEntry};
use crate::engine::restore_point::create_restore_point;
use crate::logger::LOGGER;
use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Risk { Safe, Moderate, Advanced }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tweak {
    pub id: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub risk: Risk,
    pub requires_admin: bool,
    pub apply_fn: fn() -> Result<TweakResult>,
    pub revert_fn: fn() -> Result<()>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TweakResult {
    pub changed: bool,
    pub details: Vec<String>,
    pub registry_keys: Vec<(String, String, String)>,
    pub services: Vec<String>,
}

impl Tweak {
    pub fn run_with_backup(&self, create_rp: bool) -> Result<TweakResult> {
        if create_rp { let _ = create_restore_point(&format!("BananaOptimizer: {}", self.title)); }
        let res = (self.apply_fn)()?;
        let reg_keys: Vec<(&str, &str, &str)> = res.registry_keys.iter().map(|(h,p,n)| (h.as_str(), p.as_str(), n.as_str())).collect();
        let reg_snap = snapshot_registry(&reg_keys);
        let svc_snap = snapshot_services(&res.services.iter().map(|s| s.as_str()).collect::<Vec<_>>());
        let entry = BackupEntry {
            timestamp: chrono::Local::now().to_rfc3339(),
            category: self.category.into(),
            description: self.title.into(),
            registry: reg_snap,
            services: svc_snap,
        };
        let _ = save_backup(entry);
        Ok(res)
    }
}

pub fn all_tweaks() -> Vec<&'static Tweak> {
    let mut v = Vec::new();
    v.extend(crate::tweaks::debloat::TWEAKS);
    v.extend(crate::tweaks::cleanup::TWEAKS);
    v.extend(crate::tweaks::network::TWEAKS);
    v.extend(crate::tweaks::gaming::TWEAKS);
    v.extend(crate::tweaks::registry::TWEAKS);
    v.extend(crate::tweaks::services::TWEAKS);
    v
}