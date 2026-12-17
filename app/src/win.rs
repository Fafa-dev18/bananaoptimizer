use crate::model::*;
use std::collections::HashSet;
use std::fs;
use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use winreg::enums::*;
use winreg::{RegKey, RegValue};
use windows_sys::Win32::System::Console::GetConsoleWindow;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOWNORMAL};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const REG_VIEW: u32 = KEY_WOW64_64KEY;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn hide_console_window() {
    unsafe {
        let hwnd = GetConsoleWindow();
        if !hwnd.is_null() {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

pub fn is_admin() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

pub fn relaunch_as_admin() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let verb = wide("runas");
    let file = wide(&exe.to_string_lossy());
    let params = wide("--elevated");
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    (result as isize) > 32
}

pub fn shell_open(target: &str) -> bool {
    let verb = wide("open");
    let file = wide(target);
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    (result as isize) > 32
}

fn run_hidden(program: &str, args: &[&str]) -> io::Result<Output> {
    Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
}

fn reg_type_to_u32(t: RegType) -> u32 {
    match t {
        REG_NONE => 0,
        REG_SZ => 1,
        REG_EXPAND_SZ => 2,
        REG_BINARY => 3,
        REG_DWORD => 4,
        REG_DWORD_BIG_ENDIAN => 5,
        REG_LINK => 6,
        REG_MULTI_SZ => 7,
        REG_RESOURCE_LIST => 8,
        REG_FULL_RESOURCE_DESCRIPTOR => 9,
        REG_RESOURCE_REQUIREMENTS_LIST => 10,
        REG_QWORD => 11,
    }
}

fn u32_to_reg_type(v: u32) -> RegType {
    match v {
        0 => REG_NONE,
        1 => REG_SZ,
        2 => REG_EXPAND_SZ,
        3 => REG_BINARY,
        4 => REG_DWORD,
        5 => REG_DWORD_BIG_ENDIAN,
        6 => REG_LINK,
        7 => REG_MULTI_SZ,
        8 => REG_RESOURCE_LIST,
        9 => REG_FULL_RESOURCE_DESCRIPTOR,
        10 => REG_RESOURCE_REQUIREMENTS_LIST,
        11 => REG_QWORD,
        _ => REG_BINARY,
    }
}

fn root_key(hive: RegHive) -> RegKey {
    match hive {
        RegHive::Hklm => RegKey::predef(HKEY_LOCAL_MACHINE),
        RegHive::Hkcu => RegKey::predef(HKEY_CURRENT_USER),
    }
}

fn open_read(hive: RegHive, path: &str) -> io::Result<RegKey> {
    root_key(hive).open_subkey_with_flags(path, KEY_READ | REG_VIEW)
}

fn create_write(hive: RegHive, path: &str) -> io::Result<RegKey> {
    root_key(hive)
        .create_subkey_with_flags(path, KEY_READ | KEY_WRITE | REG_VIEW)
        .map(|(key, _)| key)
}

fn encode_sz(s: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(s.len() * 2 + 2);
    for unit in s.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    bytes.extend_from_slice(&[0, 0]);
    bytes
}

fn data_to_raw(data: &RegData) -> RegValue {
    match data {
        RegData::Dword(v) => RegValue {
            bytes: v.to_le_bytes().to_vec(),
            vtype: REG_DWORD,
        },
        RegData::Qword(v) => RegValue {
            bytes: v.to_le_bytes().to_vec(),
            vtype: REG_QWORD,
        },
        RegData::Sz(v) => RegValue {
            bytes: encode_sz(v),
            vtype: REG_SZ,
        },
        RegData::ExpandSz(v) => RegValue {
            bytes: encode_sz(v),
            vtype: REG_EXPAND_SZ,
        },
    }
}

pub fn backup_reg(op: &RegOp) -> RegistryBackup {
    let mut backup = RegistryBackup {
        hive: op.hive,
        path: op.path.clone(),
        name: op.name.clone(),
        existed: false,
        vtype: None,
        bytes: None,
    };
    if let Ok(key) = open_read(op.hive, &op.path) {
        if let Ok(value) = key.get_raw_value(&op.name) {
            backup.existed = true;
            backup.vtype = Some(reg_type_to_u32(value.vtype));
            backup.bytes = Some(value.bytes);
        }
    }
    backup
}

pub fn write_reg(op: &RegOp) -> Result<(), String> {
    let key = create_write(op.hive, &op.path)
        .map_err(|e| format!("Não foi possível abrir/criar {}: {e}", op.full_path()))?;
    let raw = data_to_raw(&op.data);
    key.set_raw_value(&op.name, &raw)
        .map_err(|e| format!("Não foi possível gravar {}: {e}", op.full_path()))
}

pub fn restore_registry_backup(backup: &RegistryBackup) -> Result<(), String> {
    if backup.existed {
        let key = create_write(backup.hive, &backup.path).map_err(|e| {
            format!(
                "Não foi possível abrir {} para restauração: {e}",
                backup.path
            )
        })?;
        let raw = RegValue {
            bytes: backup.bytes.clone().unwrap_or_default(),
            vtype: u32_to_reg_type(backup.vtype.unwrap_or(1)),
        };
        key.set_raw_value(&backup.name, &raw).map_err(|e| {
            format!(
                "Não foi possível restaurar {}\\{}: {e}",
                backup.path, backup.name
            )
        })
    } else {
        let key = match root_key(backup.hive)
            .open_subkey_with_flags(&backup.path, KEY_SET_VALUE | REG_VIEW)
        {
            Ok(key) => key,
            Err(_) => return Ok(()),
        };
        match key.delete_value(&backup.name) {
            Ok(_) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!(
                "Não foi possível remover {}\\{}: {e}",
                backup.path, backup.name
            )),
        }
    }
}

pub fn enum_subkeys(hive: RegHive, path: &str) -> Vec<String> {
    match open_read(hive, path) {
        Ok(key) => key.enum_keys().filter_map(Result::ok).collect(),
        Err(_) => Vec::new(),
    }
}

fn read_string(hive: RegHive, path: &str, name: &str) -> Option<String> {
    open_read(hive, path)
        .ok()
        .and_then(|key| key.get_value::<String, _>(name).ok())
}

fn read_dword(hive: RegHive, path: &str, name: &str) -> Option<u32> {
    open_read(hive, path)
        .ok()
        .and_then(|key| key.get_value::<u32, _>(name).ok())
}

fn service_path(name: &str) -> String {
    format!(r"SYSTEM\CurrentControlSet\Services\{name}")
}

pub fn backup_service(name: &str) -> ServiceBackup {
    match read_dword(RegHive::Hklm, &service_path(name), "Start") {
        Some(start) => ServiceBackup {
            name: name.to_string(),
            existed: true,
            start: Some(start),
        },
        None => ServiceBackup {
            name: name.to_string(),
            existed: false,
            start: None,
        },
    }
}

pub fn disable_service(name: &str) -> Result<bool, String> {
    let backup = backup_service(name);
    if !backup.existed {
        return Ok(false);
    }
    let op = RegOp {
        hive: RegHive::Hklm,
        path: service_path(name),
        name: "Start".to_string(),
        data: RegData::Dword(4),
    };
    write_reg(&op)?;
    let _ = run_hidden("sc.exe", &["config", name, "start=", "disabled"]);
    let _ = run_hidden("sc.exe", &["stop", name]);
    Ok(true)
}

pub fn restore_service(backup: &ServiceBackup) -> Result<(), String> {
    if !backup.existed {
        return Ok(());
    }
    let Some(start) = backup.start else {
        return Ok(());
    };
    let op = RegOp {
        hive: RegHive::Hklm,
        path: service_path(&backup.name),
        name: "Start".to_string(),
        data: RegData::Dword(start),
    };
    write_reg(&op)?;
    let mode = match start {
        2 => "auto",
        3 => "demand",
        4 => "disabled",
        _ => "demand",
    };
    let _ = run_hidden("sc.exe", &["config", &backup.name, "start=", mode]);
    Ok(())
}

fn clean_dir_contents(dir: &Path) -> (u64, usize) {
    let mut bytes = 0u64;
    let mut files = 0usize;
    let Ok(entries) = fs::read_dir(dir) else {
        return (0, 0);
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            let (child_bytes, child_files) = clean_dir_contents(&path);
            bytes += child_bytes;
            files += child_files;
            let _ = fs::remove_dir(&path);
        } else if file_type.is_file() {
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if fs::remove_file(&path).is_ok() {
                bytes += size;
                files += 1;
            }
        }
    }
    (bytes, files)
}

pub fn cleanup_dirs_in(dirs: &[PathBuf]) -> (u64, usize) {
    let mut seen = HashSet::new();
    let mut total_bytes = 0u64;
    let mut total_files = 0usize;
    for dir in dirs {
        let key = dir.to_string_lossy().to_lowercase();
        if !seen.insert(key) || !dir.is_dir() {
            continue;
        }
        let (bytes, files) = clean_dir_contents(dir);
        total_bytes += bytes;
        total_files += files;
    }
    (total_bytes, total_files)
}

pub fn default_cleanup_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![std::env::temp_dir(), PathBuf::from(r"C:\Windows\Temp")];
    if let Some(local) = dirs::cache_dir().or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from)) {
        dirs.push(local.join("D3DSCache"));
        dirs.push(local.join("CrashDumps"));
    }
    dirs
}

pub fn cleanup_temp() -> (u64, usize) {
    cleanup_dirs_in(&default_cleanup_dirs())
}

pub const DEBLOAT_SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
$apps = @(
  'Microsoft.BingNews',
  'Microsoft.BingWeather',
  'Microsoft.GetHelp',
  'Microsoft.Getstarted',
  'Microsoft.Microsoft3DViewer',
  'Microsoft.MicrosoftOfficeHub',
  'Microsoft.MicrosoftSolitaireCollection',
  'Microsoft.MixedReality.Portal',
  'Microsoft.People',
  'Microsoft.SkypeApp',
  'Microsoft.WindowsFeedbackHub',
  'Microsoft.ZuneMusic',
  'Microsoft.ZuneVideo',
  'Clipchamp.Clipchamp',
  'Microsoft.WindowsMaps',
  'Microsoft.YourPhone',
  'MicrosoftTeams',
  'MSTeams',
  'Microsoft.549981C3F5F10'
)
$removed = 0
foreach ($app in $apps) {
  Get-AppxPackage -Name $app | ForEach-Object {
    Remove-AppxPackage -Package $_.PackageFullName
    $script:removed = $script:removed + 1
  }
  Get-AppxProvisionedPackage -Online | Where-Object { $_.DisplayName -like ($app + '*') } | ForEach-Object {
    Remove-AppxProvisionedPackage -Online -PackageName $_.PackageName
  }
}
Write-Output ('BANANA_REMOVED=' + $script:removed)
"#;

pub fn debloat_apps() -> Result<usize, String> {
    let output = run_hidden(
        "powershell.exe",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            DEBLOAT_SCRIPT,
        ],
    )
    .map_err(|e| format!("Falha ao executar PowerShell: {e}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let removed = stdout
        .lines()
        .find_map(|line| line.trim().strip_prefix("BANANA_REMOVED="))
        .and_then(|n| n.trim().parse::<usize>().ok())
        .unwrap_or(0);

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let tail: String = stderr.chars().rev().take(300).collect::<String>().chars().rev().collect();
        return Err(format!("Debloat retornou erro: {}", tail.trim()));
    }
    Ok(removed)
}

pub fn create_restore_point() -> bool {
    let script = "Checkpoint-Computer -Description 'BananaOptimizer' -RestorePointType 'MODIFY_SETTINGS' -ErrorAction Stop";
    match run_hidden(
        "powershell.exe",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ],
    ) {
        Ok(output) => output.status.success(),
        Err(_) => false,
    }
}

pub fn system_info() -> SystemInfo {
    let nt = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let product = read_string(RegHive::Hklm, nt, "ProductName").unwrap_or_else(|| "Windows".into());
    let display = read_string(RegHive::Hklm, nt, "DisplayVersion").unwrap_or_default();
    let build = read_string(RegHive::Hklm, nt, "CurrentBuildNumber").unwrap_or_default();
    let build_num = build.parse::<u32>().unwrap_or(0);
    let product = if build_num >= 22000 {
        product.replace("Windows 10", "Windows 11")
    } else {
        product
    };
    let os = if display.is_empty() {
        format!("{product} (build {build})")
    } else {
        format!("{product} {display} (build {build})")
    };

    let cpu = read_string(
        RegHive::Hklm,
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    )
    .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
    .unwrap_or_else(|| "CPU desconhecida".into());

    let mut mem: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    mem.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    let ok = unsafe { GlobalMemoryStatusEx(&mut mem) };
    let ram_gb = if ok != 0 {
        mem.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0)
    } else {
        0.0
    };

    SystemInfo {
        os,
        cpu,
        ram_gb,
        admin: is_admin(),
        portable: crate::storage::is_portable(),
        data_dir: crate::storage::data_dir().to_string_lossy().to_string(),
    }
}

/// Used by the GUI so a URL can be opened without pulling in another dependency.
pub fn open_url(url: &str) -> bool {
    shell_open(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_key_path(label: &str) -> String {
        format!(
            r"Software\BananaOptimizerTest\{}_{}",
            label,
            std::process::id()
        )
    }

    fn cleanup_key(path: &str) {
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(path);
    }

    #[test]
    fn registry_backup_restores_existing_value() {
        let path = test_key_path("existing");
        cleanup_key(&path);
        let op = RegOp {
            hive: RegHive::Hkcu,
            path: path.clone(),
            name: "TestValue".into(),
            data: RegData::Dword(10),
        };
        write_reg(&op).unwrap();
        let backup = backup_reg(&op);
        assert!(backup.existed);
        let changed = RegOp {
            data: RegData::Dword(99),
            ..op.clone()
        };
        write_reg(&changed).unwrap();
        assert_eq!(read_dword(RegHive::Hkcu, &path, "TestValue"), Some(99));
        restore_registry_backup(&backup).unwrap();
        assert_eq!(read_dword(RegHive::Hkcu, &path, "TestValue"), Some(10));
        cleanup_key(&path);
    }

    #[test]
    fn registry_backup_removes_new_value() {
        let path = test_key_path("new");
        cleanup_key(&path);
        let op = RegOp {
            hive: RegHive::Hkcu,
            path: path.clone(),
            name: "BrandNew".into(),
            data: RegData::Sz("abc".into()),
        };
        let backup = backup_reg(&op);
        assert!(!backup.existed);
        write_reg(&op).unwrap();
        assert_eq!(
            read_string(RegHive::Hkcu, &path, "BrandNew"),
            Some("abc".to_string())
        );
        restore_registry_backup(&backup).unwrap();
        assert_eq!(read_string(RegHive::Hkcu, &path, "BrandNew"), None);
        cleanup_key(&path);
    }

    #[test]
    fn cleanup_removes_nested_temp_files() {
        let root = std::env::temp_dir().join(format!("banana-cleanup-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("nested")).unwrap();
        fs::write(root.join("a.tmp"), vec![0u8; 1000]).unwrap();
        fs::write(root.join("nested").join("b.tmp"), vec![0u8; 2000]).unwrap();
        let (bytes, files) = cleanup_dirs_in(&[root.clone()]);
        assert_eq!(files, 2);
        assert_eq!(bytes, 3000);
        assert!(fs::read_dir(&root).unwrap().next().is_none());
        let _ = fs::remove_dir_all(&root);
    }
}
