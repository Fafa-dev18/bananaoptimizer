use crate::logger::LOGGER;
use anyhow::{Context, Result};
use std::process::{Command, Stdio};
use std::os::windows::process::CommandExt;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn run_powershell(script: &str, args: &[&str]) -> Result<String> {
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass"])
        .args(args)
        .arg(script)
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    LOGGER.cmd(format!("PS> {}", script));
    let out = cmd.output().context("falha ao executar powershell")?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    if !stdout.trim().is_empty() { LOGGER.info(stdout.trim()); }
    if !stderr.trim().is_empty() { LOGGER.warn(stderr.trim()); }
    if !out.status.success() {
        anyhow::bail!("PowerShell falhou (exit {}): {}", out.status.code().unwrap_or(-1), stderr);
    }
    Ok(stdout)
}

pub fn run_cmd(program: &str, args: &[&str]) -> Result<String> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    LOGGER.cmd(format!("CMD> {} {}", program, args.join(" ")));
    let out = cmd.output().context(format!("falha ao executar {}", program))?;
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    if !stdout.trim().is_empty() { LOGGER.info(stdout.trim()); }
    if !stderr.trim().is_empty() { LOGGER.warn(stderr.trim()); }
    if !out.status.success() {
        anyhow::bail!("{} falhou (exit {}): {}", program, out.status.code().unwrap_or(-1), stderr);
    }
    Ok(stdout)
}

pub fn ensure_admin_or_relaunch() -> Result<bool> {
    use windows::Win32::UI::Shell::IsUserAnAdmin;
    unsafe {
        if IsUserAnAdmin().as_bool() { return Ok(true); }
    }
    let exe = std::env::current_exe()?;
    let exe_str = exe.to_string_lossy();
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    let verb: Vec<u16> = OsStr::new("runas").encode_wide().chain([0]).collect();
    let file: Vec<u16> = OsStr::new(&*exe_str).encode_wide().chain([0]).collect();
    let params: Vec<u16> = OsStr::new("--elevated").encode_wide().chain([0]).collect();
    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if (res as isize) > 32 {
        std::process::exit(0);
    }
    anyhow::bail!("UAC elevation failed (code {:?})", res);
}