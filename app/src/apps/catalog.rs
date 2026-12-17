use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WingetApp {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub category: &'static str,
    pub winget_id: &'static str,
}

pub const APPS_CATALOG: &[WingetApp] = &[
    WingetApp { id: "edge", name: "Microsoft Edge", description: "Navegador padrão do Windows", category: "Navegadores", winget_id: "Microsoft.Edge" },
    WingetApp { id: "chrome", name: "Google Chrome", description: "Navegador do Google", category: "Navegadores", winget_id: "Google.Chrome" },
    WingetApp { id: "firefox", name: "Mozilla Firefox", description: "Navegador open source", category: "Navegadores", winget_id: "Mozilla.Firefox" },
    WingetApp { id: "brave", name: "Brave Browser", description: "Focado em privacidade", category: "Navegadores", winget_id: "BraveSoftware.BraveBrowser" },
    WingetApp { id: "7zip", name: "7-Zip", description: "Compactador de arquivos", category: "Utilitários", winget_id: "7zip.7zip" },
    WingetApp { id: "vcredist", name: "Visual C++ Redistributables", description: "Runtimes C++ 2015-2022", category: "Utilitários", winget_id: "Microsoft.VCRedist.2015+.x64" },
    WingetApp { id: "dotnet", name: ".NET Desktop Runtime", description: "Runtime .NET 8", category: "Utilitários", winget_id: "Microsoft.DotNet.DesktopRuntime.8" },
    WingetApp { id: "nodejs", name: "Node.js LTS", description: "JavaScript runtime", category: "Utilitários", winget_id: "OpenJS.NodeJS.LTS" },
    WingetApp { id: "git", name: "Git", description: "Controle de versão", category: "Desenvolvimento", winget_id: "Git.Git" },
    WingetApp { id: "vscode", name: "Visual Studio Code", description: "Editor de código", category: "Desenvolvimento", winget_id: "Microsoft.VisualStudioCode" },
    WingetApp { id: "docker", name: "Docker Desktop", description: "Containers", category: "Desenvolvimento", winget_id: "Docker.DockerDesktop" },
    WingetApp { id: "terminal", name: "Windows Terminal", description: "Terminal moderno", category: "Desenvolvimento", winget_id: "Microsoft.WindowsTerminal" },
    WingetApp { id: "vlc", name: "VLC Media Player", description: "Player de vídeo universal", category: "Mídia", winget_id: "VideoLAN.VLC" },
    WingetApp { id: "spotify", name: "Spotify", description: "Streaming de música", category: "Mídia", winget_id: "Spotify.Spotify" },
    WingetApp { id: "discord", name: "Discord", description: "Chat/voz para gamers", category: "Jogos", winget_id: "Discord.Discord" },
    WingetApp { id: "steam", name: "Steam", description: "Plataforma de jogos", category: "Jogos", winget_id: "Valve.Steam" },
    WingetApp { id: "obs", name: "OBS Studio", description: "Gravação/streaming", category: "Mídia", winget_id: "OBSProject.OBSStudio" },
];

pub fn apps_by_category() -> Vec<(&'static str, Vec<&'static WingetApp>)> {
    let mut cats: Vec<(&'static str, Vec<&'static WingetApp>)> = Vec::new();
    for app in APPS_CATALOG {
        if let Some((_, vec)) = cats.iter_mut().find(|(c, _)| *c == app.category) {
            vec.push(app);
        } else {
            cats.push((app.category, vec![app]));
        }
    }
    cats
}