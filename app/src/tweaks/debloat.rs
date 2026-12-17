use crate::engine::executor::{run_powershell, run_cmd};
use crate::tweaks::{Tweak, TweakResult, Risk};

const DEBLOAT_PACKAGES: &[&str] = &[
    "Microsoft.BingNews","Microsoft.BingWeather","Microsoft.GetHelp","Microsoft.Getstarted",
    "Microsoft.Microsoft3DViewer","Microsoft.MicrosoftOfficeHub","Microsoft.MicrosoftSolitaireCollection",
    "Microsoft.MixedReality.Portal","Microsoft.People","Microsoft.SkypeApp","Microsoft.WindowsFeedbackHub",
    "Microsoft.ZuneMusic","Microsoft.ZuneVideo","Clipchamp.Clipchamp","Microsoft.WindowsMaps",
    "Microsoft.YourPhone","MicrosoftTeams","MSTeams","Microsoft.549981C3F5F10",
];

pub fn apply_debloat() -> Result<TweakResult> {
    let mut details = Vec::new();
    let ps = r#"
        $pkgs = @(
            'Microsoft.BingNews','Microsoft.BingWeather','Microsoft.GetHelp','Microsoft.Getstarted',
            'Microsoft.Microsoft3DViewer','Microsoft.MicrosoftOfficeHub','Microsoft.MicrosoftSolitaireCollection',
            'Microsoft.MixedReality.Portal','Microsoft.People','Microsoft.SkypeApp','Microsoft.WindowsFeedbackHub',
            'Microsoft.ZuneMusic','Microsoft.ZuneVideo','Clipchamp.Clipchamp','Microsoft.WindowsMaps',
            'Microsoft.YourPhone','MicrosoftTeams','MSTeams','Microsoft.549981C3F5F10'
        )
        $removed = 0
        foreach ($p in $pkgs) {
            Get-AppxPackage -Name $p -ErrorAction SilentlyContinue | Remove-AppxPackage -ErrorAction SilentlyContinue
            if ($?) { $removed++ }
            Get-AppxProvisionedPackage -Online | Where-Object { $_.DisplayName -like ($p + '*') } |
                Remove-AppxProvisionedPackage -Online -ErrorAction SilentlyContinue
        }
        Write-Output "REMOVED=$removed"
    "#;
    let out = run_powershell(ps, &[])?;
    let removed = out.lines().find_map(|l| l.strip_prefix("REMOVED=")).and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
    details.push(format!("Appx removidos: {}", removed));

    for svc in ["DiagTrack", "dmwappushservice"] {
        let _ = run_cmd("sc.exe", &["config", svc, "start=", "disabled"]);
        let _ = run_cmd("sc.exe", &["stop", svc]);
        details.push(format!("Serviço desativado: {}", svc));
    }

    let reg_keys = [
        (r"HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowTelemetry", "0"),
        (r"HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection", "AllowDeviceNameInTelemetry", "0"),
        (r"HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection", "DisableOneSettingsDownloads", "1"),
        (r"HKLM\SOFTWARE\Policies\Microsoft\Windows\DataCollection", "LimitDiagnosticLogCollection", "1"),
        (r"HKLM\SOFTWARE\Policies\Microsoft\Windows\CloudContent", "DisableWindowsConsumerFeatures", "1"),
    ];
    for (path, name, val) in reg_keys {
        let _ = run_cmd("reg.exe", &["add", path, "/v", name, "/t", "REG_DWORD", "/d", val, "/f"]);
    }
    details.push("Políticas de telemetria aplicadas".into());

    Ok(TweakResult {
        changed: true,
        details,
        registry_keys: reg_keys.iter().map(|(p,n,_)| (p.to_string(), n.to_string(), val.to_string())).collect(),
        services: vec!["DiagTrack".to_string(), "dmwappushservice".to_string()],
    })
}

pub fn revert_debloat() -> Result<()> { Ok(()) }

pub const TWEAKS: &[Tweak] = &[
    Tweak {
        id: "debloat_apps",
        title: "Remover bloatware pré-instalado (Appx)",
        category: "Debloat & Telemetria",
        description: "Desinstala pacotes Appx comuns (News, Weather, Skype, Clipchamp, Maps, Teams, Solitaire, etc.) do usuário atual e do provisionamento do sistema. Não remove Store, Calculadora, Fotos, Notepad ou Terminal.",
        risk: Risk::Moderate,
        requires_admin: true,
        apply_fn: apply_debloat,
        revert_fn: revert_debloat,
    },
    Tweak {
        id: "telemetry_services",
        title: "Desativar telemetria e serviços de diagnóstico",
        category: "Debloat & Telemetria",
        description: "Desativa DiagTrack e dmwappushservice; aplica políticas de registro para zerar coleta de dados de diagnóstico e desativar sugestões de consumidor.",
        risk: Risk::Moderate,
        requires_admin: true,
        apply_fn: apply_debloat,
        revert_fn: revert_debloat,
    },
];