//! Motor: detectar estado, simular, aplicar e desfazer.
//! Windows via reg.exe / sc.exe / powercfg (ferramentas do próprio sistema).
//! Linux via gsettings. Sem dependência externa.

use crate::backup::{self, Store};
use crate::catalog::{Acao, Item, PastaLimpeza, Sistema, Valor};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub fn sistema_atual() -> Sistema {
    if cfg!(target_os = "windows") {
        Sistema::Windows
    } else {
        Sistema::Linux
    }
}

pub fn compativel(item: &Item) -> bool {
    item.sistema == sistema_atual()
}

/// Evento ao vivo para o terminal da interface. A string do comando é
/// montada dos MESMOS programa/args passados ao Command — nunca
/// reconstruída à mão, para o terminal mostrar o que realmente rodou.
pub enum Evento {
    Comando { programa: String, args: Vec<String> },
    Saida { texto: String, erro: bool },
    Linha { texto: String },
}

pub type Callback<'a> = &'a mut dyn FnMut(Evento);

/// No Windows, ferramenta do sistema é chamada pelo caminho absoluto:
/// nome nu é resolvido incluindo a pasta do executável, e um `reg.exe`
/// plantado ao lado do portátil rodaria elevado junto com o programa.
fn programa_resolvido(programa: &str) -> std::ffi::OsString {
    #[cfg(windows)]
    {
        let system_root = std::env::var("SystemRoot")
            .ok()
            .filter(|r| r.len() > 2 && r.as_bytes().get(1) == Some(&b':'))
            .unwrap_or_else(|| r"C:\Windows".into());
        let system32 = format!(r"{system_root}\System32");
        let caminho = match programa {
            "reg" => Some(format!(r"{system32}\reg.exe")),
            "sc" => Some(format!(r"{system32}\sc.exe")),
            "net" => Some(format!(r"{system32}\net.exe")),
            "powercfg" => Some(format!(r"{system32}\powercfg.exe")),
            "defrag" => Some(format!(r"{system32}\defrag.exe")),
            "powershell" => Some(format!(
                r"{system32}\WindowsPowerShell\v1.0\powershell.exe"
            )),
            "winget" => std::env::var("LOCALAPPDATA")
                .ok()
                .map(|d| format!(r"{d}\Microsoft\WindowsApps\winget.exe")),
            _ => None,
        };
        if let Some(c) = caminho {
            if std::path::Path::new(&c).exists() {
                return c.into();
            }
        }
    }
    programa.into()
}

fn rodar(programa: &str, args: &[&str]) -> Result<String, String> {
    let mut vazio = |_: Evento| {};
    rodar_ev(programa, args, &mut vazio, false)
}

/// mostrar=true só para comando de ESCRITA (aplicar/desfazer/instalar).
/// Leitura (reg query, sc qc, gsettings get) é ruído e não vai ao terminal.
///
/// A saída é transmitida linha a linha enquanto o comando roda (terminal
/// ao vivo de verdade: winget/defrag não ficam mudos até o fim) e leitura
/// tem limite de tempo — um `reg query` travado não congela a abertura.
/// Escrita não tem limite: instalar/desfragmentar pode demorar legitimamente.
fn rodar_ev(programa: &str, args: &[&str], cb: Callback, mostrar: bool) -> Result<String, String> {
    if mostrar {
        cb(Evento::Comando {
            programa: programa.to_string(),
            args: args.iter().map(|a| a.to_string()).collect(),
        });
    }
    let mut cmd = Command::new(programa_resolvido(programa));
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // Sem piscar janela de console a cada comando filho no Windows.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut filho = match cmd.spawn() {
        Ok(f) => f,
        Err(e) => {
            let msg = format!("não consegui executar {programa}: {e}");
            if mostrar {
                cb(Evento::Saida { texto: msg.clone(), erro: true });
            }
            return Err(msg);
        }
    };
    let (tx, rx) = mpsc::channel::<(bool, String)>();
    let mut leitores = Vec::new();
    if let Some(saida) = filho.stdout.take() {
        let tx = tx.clone();
        leitores.push(std::thread::spawn(move || ler_linhas(saida, false, tx)));
    }
    if let Some(erro) = filho.stderr.take() {
        let tx = tx.clone();
        leitores.push(std::thread::spawn(move || ler_linhas(erro, true, tx)));
    }
    drop(tx);
    let limite = if mostrar { None } else { Some(Duration::from_secs(30)) };
    let inicio = Instant::now();
    let mut stdout = String::new();
    let mut stderr = String::new();
    let mut estourou = false;
    loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok((eh_erro, linha)) => {
                if mostrar && !linha.trim().is_empty() {
                    cb(Evento::Saida { texto: linha.clone(), erro: eh_erro });
                }
                if eh_erro {
                    stderr.push_str(&linha);
                    stderr.push('\n');
                } else {
                    stdout.push_str(&linha);
                    stdout.push('\n');
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if limite.map(|l| inicio.elapsed() > l).unwrap_or(false) {
                    estourou = true;
                    let _ = filho.kill();
                    break;
                }
                if filho.try_wait().map(|s| s.is_some()).unwrap_or(true) && rx.try_recv().is_err() {
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    let status = filho.wait();
    for leitor in leitores {
        let _ = leitor.join();
    }
    // Linhas que chegaram entre o fim do laço e o join.
    while let Ok((eh_erro, linha)) = rx.try_recv() {
        if eh_erro {
            stderr.push_str(&linha);
            stderr.push('\n');
        } else {
            stdout.push_str(&linha);
            stdout.push('\n');
        }
    }
    if estourou {
        return Err(format!("{programa} não respondeu em 30s e foi encerrado"));
    }
    match status {
        Ok(s) if s.success() => Ok(stdout),
        Ok(_) => {
            let msg = if stderr.trim().is_empty() {
                stdout.trim().to_string()
            } else {
                stderr.trim().to_string()
            };
            Err(if msg.is_empty() {
                format!("{programa} falhou sem mensagem")
            } else {
                traduzir_erro(&msg)
            })
        }
        Err(e) => Err(format!("não consegui esperar {programa}: {e}")),
    }
}

/// Linhas com perda controlada: saída do Windows pode vir em página de
/// código antiga; byte inválido vira � em vez de matar a leitura.
fn ler_linhas<R: std::io::Read>(fonte: R, eh_erro: bool, tx: mpsc::Sender<(bool, String)>) {
    let mut leitor = BufReader::new(fonte);
    loop {
        let mut buf = Vec::new();
        match leitor.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let linha = String::from_utf8_lossy(&buf)
                    .trim_end_matches(['\n', '\r'])
                    .to_string();
                if tx.send((eh_erro, linha)).is_err() {
                    break;
                }
            }
        }
    }
}

// ---------- Registro do Windows ----------

/// Lê um valor do registro. None = não existe (padrão do Windows).
/// Devolve "dword:N" ou "texto:..." para backup e comparação.
pub fn reg_ler(chave: &str, nome: &str) -> Option<String> {
    let out = if nome == "@" {
        rodar("reg", &["query", chave, "/ve"]).ok()?
    } else {
        rodar("reg", &["query", chave, "/v", nome]).ok()?
    };
    for linha in out.lines() {
        if linha.contains("REG_DWORD") {
            let hex = linha.split_whitespace().last()?;
            let n = u32::from_str_radix(hex.trim_start_matches("0x"), 16).ok()?;
            return Some(format!("dword:{n}"));
        }
        if linha.contains("REG_BINARY") || linha.contains("REG_MULTI_SZ") || linha.contains("REG_QWORD") {
            return Some("outro:tipo nao suportado".into());
        }
        if linha.contains("REG_SZ") || linha.contains("REG_EXPAND_SZ") {
            let tipo = if linha.contains("REG_EXPAND_SZ") { "REG_EXPAND_SZ" } else { "REG_SZ" };
            let valor = linha.splitn(2, tipo).nth(1).unwrap_or("").trim();
            // Tipo preservado: restaurar EXPAND como SZ quebraria %VAR%.
            return Some(if tipo == "REG_EXPAND_SZ" {
                format!("expand:{valor}")
            } else {
                format!("texto:{valor}")
            });
        }
    }
    None
}

fn valor_backup(v: Valor) -> String {
    match v {
        Valor::Dword(n) => format!("dword:{n}"),
        Valor::Texto(t) => format!("texto:{t}"),
    }
}

fn reg_gravar(chave: &str, nome: &str, valor: Valor, cb: Callback) -> Result<(), String> {
    let (tipo, dado) = match valor {
        Valor::Dword(n) => ("REG_DWORD", n.to_string()),
        Valor::Texto(t) => ("REG_SZ", t.to_string()),
    };
    reg_gravar_texto(chave, nome, tipo, &dado, cb)
}

fn reg_gravar_texto(chave: &str, nome: &str, tipo: &str, dado: &str, cb: Callback) -> Result<(), String> {
    if nome == "@" {
        rodar_ev("reg", &["add", chave, "/ve", "/t", tipo, "/d", dado, "/f"], cb, true).map(|_| ())
    } else {
        rodar_ev("reg", &["add", chave, "/v", nome, "/t", tipo, "/d", dado, "/f"], cb, true).map(|_| ())
    }
}

fn reg_apagar(chave: &str, nome: &str, cb: Callback) -> Result<(), String> {
    if nome == "@" {
        rodar_ev("reg", &["delete", chave, "/ve", "/f"], cb, true).map(|_| ())
    } else {
        rodar_ev("reg", &["delete", chave, "/v", nome, "/f"], cb, true).map(|_| ())
    }
}

// ---------- Linux: ferramentas do próprio sistema ----------

/// O programa existe no PATH? Sem isso, item de ferramenta ausente
/// (flatpak, pkexec, powerprofilesctl) falha com mensagem clara em vez
/// de erro cru de execução.
pub fn programa_existe(nome: &str) -> bool {
    if nome.contains('/') {
        return Path::new(nome).exists();
    }
    std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).any(|dir| dir.join(nome).exists()))
        .unwrap_or(false)
}

fn home_dir() -> Option<PathBuf> {
    std::env::var("HOME").ok().filter(|h| !h.trim().is_empty()).map(PathBuf::from)
}

/// Normaliza a saída do `gsettings get`: tira aspas de string e o
/// prefixo de tipo de número ("uint32 30" -> "30"), para comparar com
/// o valor do catálogo sem falso "não aplicado".
fn normalizar_gsettings(saida: &str) -> String {
    let v = saida.trim().trim_matches('\'');
    for prefixo in ["uint32 ", "int32 ", "uint64 ", "int64 ", "double "] {
        if let Some(resto) = v.strip_prefix(prefixo) {
            return resto.trim().to_string();
        }
    }
    v.to_string()
}

fn gsettings_ler(schema: &str, chave: &str) -> Option<String> {
    rodar("gsettings", &["get", schema, chave]).ok().map(|s| normalizar_gsettings(&s))
}

fn gsettings_gravar(schema: &str, chave: &str, valor: &str, cb: Callback) -> Result<(), String> {
    rodar_ev("gsettings", &["set", schema, chave, valor], cb, true)?;
    if gsettings_ler(schema, chave).as_deref() != Some(valor) {
        return Err(format!("{schema} {chave} foi gravado mas a releitura não confirmou"));
    }
    Ok(())
}

/// Ferramentas de configuração do KDE: Plasma 6 primeiro, 5 depois.
fn ferramentas_kconfig() -> Option<(&'static str, &'static str)> {
    if programa_existe("kreadconfig6") && programa_existe("kwriteconfig6") {
        Some(("kreadconfig6", "kwriteconfig6"))
    } else if programa_existe("kreadconfig5") && programa_existe("kwriteconfig5") {
        Some(("kreadconfig5", "kwriteconfig5"))
    } else {
        None
    }
}

fn kconfig_ler(arquivo: &str, grupo: &str, chave: &str) -> Option<String> {
    let (ler, _) = ferramentas_kconfig()?;
    rodar(ler, &["--file", arquivo, "--group", grupo, "--key", chave])
        .ok()
        .map(|s| s.trim().to_string())
}

fn kconfig_gravar(arquivo: &str, grupo: &str, chave: &str, valor: Option<&str>, cb: Callback)
    -> Result<(), String>
{
    let (_, gravar) = ferramentas_kconfig()
        .ok_or_else(|| "kwriteconfig6/5 não encontrado (isto é item do KDE Plasma)".to_string())?;
    match valor {
        Some(v) => rodar_ev(gravar, &["--file", arquivo, "--group", grupo, "--key", chave, v], cb, true).map(|_| ()),
        None => rodar_ev(gravar, &["--file", arquivo, "--group", grupo, "--key", chave, "--delete"], cb, true).map(|_| ()),
    }
}

/// Primeira unidade candidata que existe de verdade neste sistema.
fn unidade_usuario_existente(candidatas: &[&str]) -> Option<String> {
    candidatas.iter()
        .find(|u| rodar("systemctl", &["--user", "cat", u]).is_ok())
        .map(|u| u.to_string())
}

fn servico_usuario_estado(unidade: &str) -> (String, String) {
    let habilitado = rodar("systemctl", &["--user", "is-enabled", unidade])
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "desconhecido".into());
    let ativo = rodar("systemctl", &["--user", "is-active", unidade])
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| "inactive".into());
    (habilitado, ativo)
}

fn perfil_energia_atual() -> Option<String> {
    if !programa_existe("powerprofilesctl") {
        return None;
    }
    rodar("powerprofilesctl", &["get"]).ok().map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Caminho relativo seguro dentro da home: sem absoluto, sem "..".
fn caminho_usuario_valido(relativo: &str) -> bool {
    !relativo.is_empty()
        && !relativo.starts_with('/')
        && !relativo.split('/').any(|p| p == ".." || p.is_empty())
}

fn arquivo_usuario_destino(relativo: &str) -> Option<PathBuf> {
    if !caminho_usuario_valido(relativo) {
        return None;
    }
    home_dir().map(|h| h.join(relativo))
}

/// Conteúdo do drop-in sysctl, gerado só dos pares do catálogo.
fn sysctl_conteudo(params: &[(&str, &str)]) -> String {
    let mut s = String::from("# BananaOptimizer (desfazer remove este arquivo)\n");
    for (chave, valor) in params {
        s.push_str(&format!("{chave} = {valor}\n"));
    }
    s
}

fn sysctl_arquivo(nome: &str) -> PathBuf {
    PathBuf::from(format!("/etc/sysctl.d/99-bananaoptimizer-{nome}.conf"))
}

fn sysctl_valor_execucao(chave: &str) -> Option<String> {
    let caminho = format!("/proc/sys/{}", chave.replace('.', "/"));
    std::fs::read_to_string(caminho).ok().map(|s| s.trim().to_string())
}

/// Nome/chave/valor de sysctl só com caractere seguro: o script que vai
/// para o pkexec é montado destes valores do catálogo, nunca de texto
/// digitado pela pessoa.
fn sysctl_seguro(nome: &str, params: &[(&str, &str)]) -> bool {
    let ok = |s: &str, extras: &str| {
        !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || extras.contains(c))
    };
    ok(nome, "-")
        && params.iter().all(|(k, v)| ok(k, "._") && ok(v, "-"))
}

/// Família da distro pelo /etc/os-release (ID + ID_LIKE). É o que decide
/// apt/dnf/pacman/zypper nos instaladores e nas atualizações do Linux.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FamiliaDistro {
    Debian,
    Fedora,
    Arch,
    Suse,
    Desconhecida,
}

impl FamiliaDistro {
    pub fn rotulo(self) -> &'static str {
        match self {
            FamiliaDistro::Debian => "Debian/Ubuntu (apt)",
            FamiliaDistro::Fedora => "Fedora (dnf)",
            FamiliaDistro::Arch => "Arch (pacman)",
            FamiliaDistro::Suse => "openSUSE (zypper)",
            FamiliaDistro::Desconhecida => "distro não reconhecida",
        }
    }
}

pub fn familia_de_os_release(texto: &str) -> FamiliaDistro {
    let mut ids: Vec<String> = Vec::new();
    for linha in texto.lines() {
        for chave in ["ID=", "ID_LIKE="] {
            if let Some(valor) = linha.strip_prefix(chave) {
                ids.extend(valor.trim().trim_matches('"').split_whitespace()
                    .map(|s| s.to_lowercase()));
            }
        }
    }
    let tem = |lista: &[&str]| ids.iter().any(|id| lista.contains(&id.as_str()));
    if tem(&["debian", "ubuntu", "linuxmint", "pop", "elementary", "zorin", "raspbian", "kali"]) {
        FamiliaDistro::Debian
    } else if tem(&["fedora", "rhel", "centos", "nobara", "rocky", "almalinux"]) {
        FamiliaDistro::Fedora
    } else if tem(&["arch", "cachyos", "manjaro", "endeavouros", "garuda", "artix"]) {
        FamiliaDistro::Arch
    } else if tem(&["opensuse", "opensuse-tumbleweed", "opensuse-leap", "sles", "suse"]) {
        FamiliaDistro::Suse
    } else {
        FamiliaDistro::Desconhecida
    }
}

pub fn familia_distro() -> FamiliaDistro {
    std::fs::read_to_string("/etc/os-release")
        .map(|t| familia_de_os_release(&t))
        .unwrap_or(FamiliaDistro::Desconhecida)
}

/// Comando exato (argv) para atualizar o sistema nesta família.
/// Uma chamada pkexec só: uma senha, saída ao vivo no terminal.
pub fn comando_atualizar_sistema(familia: FamiliaDistro) -> Option<Vec<String>> {
    let v: &[&str] = match familia {
        FamiliaDistro::Debian => &["pkexec", "sh", "-c",
            "apt-get update && DEBIAN_FRONTEND=noninteractive apt-get upgrade -y"],
        FamiliaDistro::Fedora => &["pkexec", "dnf", "upgrade", "-y", "--refresh"],
        FamiliaDistro::Arch => &["pkexec", "pacman", "-Syu", "--noconfirm"],
        FamiliaDistro::Suse => &["pkexec", "sh", "-c",
            "zypper refresh && zypper --non-interactive update"],
        FamiliaDistro::Desconhecida => return None,
    };
    Some(v.iter().map(|s| s.to_string()).collect())
}

/// Comando exato (argv) para limpar cache/órfãos nesta família.
pub fn comando_limpeza_pacotes(familia: FamiliaDistro) -> Option<Vec<String>> {
    let v: &[&str] = match familia {
        FamiliaDistro::Debian => &["pkexec", "sh", "-c",
            "apt-get autoremove -y && apt-get autoclean"],
        FamiliaDistro::Fedora => &["pkexec", "sh", "-c",
            "dnf autoremove -y && dnf clean packages"],
        // No Arch só cache: remover órfão no automático pode levar
        // dependência de pacote do AUR junto.
        FamiliaDistro::Arch => &["pkexec", "pacman", "-Sc", "--noconfirm"],
        FamiliaDistro::Suse => &["pkexec", "zypper", "clean"],
        FamiliaDistro::Desconhecida => return None,
    };
    Some(v.iter().map(|s| s.to_string()).collect())
}

fn rodar_argv(argv: &[String], cb: Callback) -> Result<String, String> {
    let args: Vec<&str> = argv[1..].iter().map(|s| s.as_str()).collect();
    rodar_ev(&argv[0], &args, cb, true)
}

fn exigir_pkexec(comando_manual: &str) -> Result<(), String> {
    if programa_existe("pkexec") {
        Ok(())
    } else {
        Err(format!(
            "pkexec não encontrado (sem ele não peço senha de administrador). \
             Rode manualmente no terminal: {comando_manual}"))
    }
}

// ---------- Estado / simulação ----------

/// Linhas legíveis do que mudaria, sem aplicar nada.
pub fn simular(item: &Item) -> Vec<String> {
    let mut linhas = Vec::new();
    if !compativel(item) {
        linhas.push(format!("item de {}; neste sistema ele não se aplica", item.sistema.rotulo()));
        return linhas;
    }
    match &item.acao {
        Acao::Registro(valores) => {
            for v in *valores {
                let atual = reg_ler(v.chave, v.nome)
                    .unwrap_or_else(|| "padrão (sem valor gravado)".into());
                linhas.push(format!("{} \\ {} : {} -> {}", v.chave, v.nome, atual, valor_backup(v.valor)));
            }
        }
        Acao::PlanoAltoDesempenho => {
            linhas.push(format!("plano de energia: {} -> Alto Desempenho", plano_atual()));
        }
        Acao::ServicosManual(servicos) => {
            for s in *servicos {
                linhas.push(format!("serviço {s}: inicialização {} -> Manual", servico_tipo(s)));
            }
        }
        Acao::HibernacaoOff => {
            linhas.push("hibernação: ligada -> desligada (apaga hiberfil.sys)".into());
        }
        Acao::Limpeza(pasta) => {
            for dir in pastas_limpeza(*pasta) {
                if let Some(motivo) = limpeza_recusada(&dir) {
                    linhas.push(motivo);
                } else {
                    let (n, bytes) = medir(&dir);
                    linhas.push(format!("apagaria {n} arquivos ({}) de {}", humano(bytes), dir.display()));
                }
            }
        }
        Acao::Comando { rotulo, desfazer, .. } => {
            linhas.push(format!("executaria: {rotulo}"));
            if desfazer.is_empty() {
                linhas.push("ação única, sem desfazer".into());
            }
        }
        Acao::PausarUpdate => {
            linhas.push(format!("pausaria o Windows Update até {} (35 dias); depois ele volta sozinho", data_iso(35)));
            linhas.push("ATENÇÃO: nesse período, atualização de segurança também fica esperando".into());
        }
        Acao::LimparHistoricos => {
            for chave in CHAVES_HISTORICO {
                let n = contar_valores(chave);
                linhas.push(format!("apagaria o histórico em {chave} ({n} valor(es)), exportando backup .reg antes"));
            }
            linhas.push("ganho de desempenho: praticamente nenhum; é organização/privacidade".into());
        }
        Acao::RunInvalido => {
            let mortos = run_invalidos();
            if mortos.is_empty() {
                linhas.push("nenhuma entrada da inicialização aponta para arquivo inexistente".into());
            }
            for (nome, comando) in mortos {
                linhas.push(format!("removeria da inicialização: {nome} -> {comando} (arquivo não existe)"));
            }
        }
        Acao::OtimizarDisco => {
            match tipo_disco_c() {
                Some(t) if t.eq_ignore_ascii_case("SSD") => {
                    linhas.push("disco C: detectado como SSD -> rodaria só TRIM: Optimize-Volume -DriveLetter C -ReTrim".into());
                    linhas.push("SSD nunca é desfragmentado aqui".into());
                }
                Some(t) if t.eq_ignore_ascii_case("HDD") => {
                    linhas.push("disco C: detectado como HD -> rodaria a desfragmentação oficial: defrag C: /U /V".into());
                }
                _ => linhas.push("não consegui detectar o tipo do disco C:; ao aplicar, nada roda sem detecção".into()),
            }
        }
        Acao::GSettings(schema, chave, valor, _) => {
            let atual = gsettings_ler(schema, chave)
                .unwrap_or_else(|| "desconhecido (GNOME ausente?)".into());
            linhas.push(format!("{schema} {chave}: {atual} -> {valor}"));
        }
        Acao::GSettingsVarios(chaves) => {
            for (schema, chave, valor) in *chaves {
                let atual = gsettings_ler(schema, chave)
                    .unwrap_or_else(|| "desconhecido (GNOME ausente?)".into());
                linhas.push(format!("{schema} {chave}: {atual} -> {valor}"));
            }
        }
        Acao::KConfig(arquivo, grupo, chave, valor) => {
            let atual = kconfig_ler(arquivo, grupo, chave)
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "padrão (sem valor gravado)".into());
            linhas.push(format!("{arquivo} [{grupo}] {chave}: {atual} -> {valor}"));
            if ferramentas_kconfig().is_none() {
                linhas.push("kwriteconfig6/5 não encontrado: isto é item do KDE Plasma".into());
            }
        }
        Acao::ServicoUsuarioMascarar(candidatas) => {
            match unidade_usuario_existente(candidatas) {
                Some(unidade) => {
                    let (habilitado, ativo) = servico_usuario_estado(&unidade);
                    linhas.push(format!(
                        "serviço do usuário {unidade}: {habilitado}/{ativo} -> mascarado e parado"));
                    linhas.push("desfazer restaura ativação e estado anteriores".into());
                }
                None => linhas.push(format!(
                    "nenhuma destas unidades existe aqui ({}); ao aplicar, nada muda",
                    candidatas.join(", "))),
            }
        }
        Acao::PerfilEnergia(perfil) => {
            let atual = perfil_energia_atual()
                .unwrap_or_else(|| "desconhecido (power-profiles-daemon ausente?)".into());
            linhas.push(format!("perfil de energia: {atual} -> {perfil}"));
        }
        Acao::ArquivoUsuario(relativo, conteudo) => {
            match arquivo_usuario_destino(relativo) {
                Some(destino) => {
                    let existe = destino.exists();
                    linhas.push(format!("{} {} com este conteúdo:",
                        if existe { "substituiria" } else { "criaria" }, destino.display()));
                    for linha in conteudo.lines() {
                        linhas.push(format!("  {linha}"));
                    }
                    if existe {
                        linhas.push("o conteúdo atual vai para o backup antes".into());
                    }
                }
                None => linhas.push("caminho de arquivo inválido; nada seria alterado".into()),
            }
        }
        Acao::Sysctl(nome, params) => {
            linhas.push(format!("gravaria {} (pede senha pelo pkexec, uma vez):",
                sysctl_arquivo(nome).display()));
            for linha in sysctl_conteudo(params).lines() {
                linhas.push(format!("  {linha}"));
            }
            for (chave, valor) in *params {
                let atual = sysctl_valor_execucao(chave)
                    .unwrap_or_else(|| "desconhecido".into());
                linhas.push(format!("e aplicaria na hora: {chave}: {atual} -> {valor}"));
            }
        }
        Acao::LimpezaPacotesLinux => {
            let familia = familia_distro();
            match comando_limpeza_pacotes(familia) {
                Some(argv) => {
                    linhas.push(format!("distro detectada: {}", familia.rotulo()));
                    linhas.push(format!("executaria: {}", argv.join(" ")));
                    linhas.push("ação única, sem desfazer".into());
                }
                None => linhas.push(
                    "distro não reconhecida pelo /etc/os-release; ao aplicar, nada roda".into()),
            }
        }
        Acao::AtualizarSistemaLinux => {
            let familia = familia_distro();
            match comando_atualizar_sistema(familia) {
                Some(argv) => {
                    linhas.push(format!("distro detectada: {}", familia.rotulo()));
                    linhas.push(format!("executaria: {}", argv.join(" ")));
                    linhas.push("ação única, sem desfazer; pode pedir reiniciar depois".into());
                }
                None => linhas.push(
                    "distro não reconhecida pelo /etc/os-release; ao aplicar, nada roda".into()),
            }
        }
    }
    linhas
}

/// Já está aplicado? None = não dá para saber neste sistema.
pub fn aplicado(item: &Item) -> Option<bool> {
    if !compativel(item) {
        return None;
    }
    match &item.acao {
        Acao::Registro(valores) => Some(
            valores.iter().all(|v| reg_ler(v.chave, v.nome) == Some(valor_backup(v.valor))),
        ),
        Acao::PlanoAltoDesempenho => plano_guid_atual().map(|guid| {
            guid.eq_ignore_ascii_case("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c")
        }),
        Acao::ServicosManual(servicos) => {
            // Serviço que não existe não prova nada: só conta como aplicado
            // se ao menos um existe e todos os existentes estão em Manual.
            let tipos: Vec<String> = servicos.iter().map(|s| servico_tipo(s)).collect();
            let existentes: Vec<&String> = tipos.iter().filter(|t| *t != "desconhecido").collect();
            if existentes.is_empty() {
                None
            } else {
                Some(existentes.iter().all(|t| t.contains("DEMAND")))
            }
        }
        Acao::HibernacaoOff => reg_ler(
            r"HKLM\SYSTEM\CurrentControlSet\Control\Power", "HibernateEnabled",
        ).map(|v| v == "dword:0"),
        Acao::PausarUpdate => {
            let fim = reg_ler(UPDATE_UX, "PauseUpdatesExpiryTime")
                .or_else(|| reg_ler(UPDATE_UX, "PauseFeatureUpdatesEndTime"));
            Some(match fim {
                // ISO UTC compara lexicograficamente; expirada = retomado.
                Some(v) => v.trim_start_matches("texto:") > data_iso(0).as_str(),
                None => false,
            })
        }
        Acao::LimparHistoricos | Acao::RunInvalido | Acao::OtimizarDisco => None,
        Acao::Limpeza(_) | Acao::Comando { .. }
        | Acao::LimpezaPacotesLinux | Acao::AtualizarSistemaLinux => None,
        Acao::GSettings(schema, chave, valor, _) => gsettings_ler(schema, chave)
            .map(|atual| atual == *valor),
        Acao::GSettingsVarios(chaves) => {
            let mut algum = false;
            let mut todos = true;
            for (schema, chave, valor) in *chaves {
                match gsettings_ler(schema, chave) {
                    Some(atual) => {
                        algum = true;
                        if atual != *valor {
                            todos = false;
                        }
                    }
                    None => return None,
                }
            }
            if algum { Some(todos) } else { None }
        }
        Acao::KConfig(arquivo, grupo, chave, valor) => {
            ferramentas_kconfig()?;
            kconfig_ler(arquivo, grupo, chave).map(|atual| atual == *valor)
        }
        Acao::ServicoUsuarioMascarar(candidatas) => {
            let unidade = unidade_usuario_existente(candidatas)?;
            Some(servico_usuario_estado(&unidade).0 == "masked")
        }
        Acao::PerfilEnergia(perfil) => perfil_energia_atual().map(|atual| atual == *perfil),
        Acao::ArquivoUsuario(relativo, conteudo) => {
            let destino = arquivo_usuario_destino(relativo)?;
            Some(std::fs::read_to_string(&destino)
                .map(|atual| atual == *conteudo)
                .unwrap_or(false))
        }
        Acao::Sysctl(nome, params) => {
            let arquivo_ok = std::fs::read_to_string(sysctl_arquivo(nome))
                .map(|atual| atual == sysctl_conteudo(params))
                .unwrap_or(false);
            Some(arquivo_ok)
        }
    }
}

/// Estados de muitos itens em paralelo (cada um é um subprocesso de
/// leitura: reg/sc/gsettings). Sequencial, abrir o programa no Windows
/// levava dezenas de chamadas uma atrás da outra; com poucos trabalhadores
/// o tempo cai para o do item mais lento, sem inundar a máquina.
pub fn aplicados_lote(itens: &[&'static Item]) -> std::collections::HashMap<&'static str, Option<bool>> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let proximo = AtomicUsize::new(0);
    let trabalhadores = itens.len().clamp(1, 8);
    let resultados: Vec<Vec<(&'static str, Option<bool>)>> = std::thread::scope(|escopo| {
        let mut handles = Vec::new();
        for _ in 0..trabalhadores {
            handles.push(escopo.spawn(|| {
                let mut locais = Vec::new();
                loop {
                    let i = proximo.fetch_add(1, Ordering::Relaxed);
                    if i >= itens.len() {
                        break;
                    }
                    locais.push((itens[i].id, aplicado(itens[i])));
                }
                locais
            }));
        }
        handles.into_iter().map(|h| h.join().unwrap_or_default()).collect()
    });
    resultados.into_iter().flatten().collect()
}

// ---------- Aplicar / desfazer ----------

pub fn aplicar(item: &Item) -> Result<Vec<String>, String> {
    let mut vazio = |_: Evento| {};
    aplicar_com_eventos(item, &mut vazio)
}

pub fn aplicar_com_eventos(item: &Item, cb: Callback) -> Result<Vec<String>, String> {
    if !compativel(item) {
        return Err(format!("{} é item de {}", item.nome, item.sistema.rotulo()));
    }
    exigir_elevacao(item)?;
    let mut store = backup::load();
    let mut feito = Vec::new();
    // Regra: o backup é gravado em disco ANTES da primeira mudança.
    // Se gravar falhar (pasta somente leitura), nada é alterado; se uma
    // mudança falhar no meio, o estado original já está guardado.
    match &item.acao {
        Acao::Registro(valores) => {
            // Uma leitura por valor (antes eram duas) e quem já está no
            // alvo não é regravado: reaplicar vira conferência rápida.
            let mut pendentes = Vec::new();
            for v in *valores {
                let atual = reg_ler(v.chave, v.nome);
                if let Some(a) = &atual {
                    if a.starts_with("outro:") {
                        return Err(format!(
                            "{} \\ {} tem tipo de registro que não sei guardar/restaurar; item não aplicado",
                            v.chave, v.nome));
                    }
                }
                let chave_backup = format!("reg:{}|{}", v.chave, v.nome);
                // Só grava o backup na primeira vez: reaplicar não pode
                // sobrescrever o estado original.
                store.entry(chave_backup)
                    .or_insert_with(|| atual.clone().unwrap_or_else(|| "ausente".into()));
                if atual.as_deref() == Some(valor_backup(v.valor).as_str()) {
                    feito.push(format!("{} \\ {} já estava como pedido", v.chave, v.nome));
                } else {
                    pendentes.push(v);
                }
            }
            backup::save(&store)?;
            for v in pendentes {
                reg_gravar(v.chave, v.nome, v.valor, cb)?;
                // Verificação honesta: relê e só declara aplicado se pegou.
                if reg_ler(v.chave, v.nome).as_deref() != Some(valor_backup(v.valor).as_str()) {
                    return Err(format!(
                        "{} \\ {} foi gravado mas a releitura não confirmou (política do Windows pode ter revertido)",
                        v.chave, v.nome));
                }
                feito.push(format!("{} \\ {} = {}", v.chave, v.nome, v.valor.mostrar()));
            }
        }
        Acao::PlanoAltoDesempenho => {
            let guid = plano_guid_atual().ok_or_else(|| {
                "não consegui identificar o plano de energia atual; nada foi alterado".to_string()
            })?;
            store.entry("powerplan".into()).or_insert(guid);
            backup::save(&store)?;
            // SCHEME_MIN = Alto Desempenho
            rodar_ev("powercfg", &["/setactive", "SCHEME_MIN"], cb, true)?;
            // Exit code 0 não basta: confere o plano realmente ativo
            // (GUID canônico do Alto Desempenho no Windows).
            let ativo = plano_guid_atual().unwrap_or_default();
            if !ativo.eq_ignore_ascii_case("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c") {
                return Err(format!(
                    "pedi o plano Alto Desempenho mas o ativo continua {ativo}"));
            }
            feito.push("plano Alto Desempenho ativado".into());
        }
        Acao::ServicosManual(servicos) => {
            let mut existentes = Vec::new();
            for s in *servicos {
                let tipo = servico_tipo(s);
                if tipo == "desconhecido" {
                    feito.push(format!("serviço {s}: não existe neste PC, pulado"));
                    continue;
                }
                store.entry(format!("svc:{s}")).or_insert_with(|| tipo.clone());
                if tipo.contains("DEMAND") {
                    feito.push(format!("serviço {s}: já estava Manual"));
                } else {
                    existentes.push(*s);
                }
            }
            backup::save(&store)?;
            for s in existentes {
                rodar_ev("sc", &["config", s, "start=", "demand"], cb, true)?;
                if !servico_tipo(s).contains("DEMAND") {
                    return Err(format!(
                        "serviço {s}: pedi Manual mas a conferência não confirmou"));
                }
                feito.push(format!("serviço {s} -> Manual"));
            }
        }
        Acao::HibernacaoOff => {
            let atual = reg_ler(r"HKLM\SYSTEM\CurrentControlSet\Control\Power", "HibernateEnabled");
            let ja_desligada = atual.as_deref() == Some("dword:0");
            store.entry("hibernacao".into()).or_insert_with(|| {
                if ja_desligada { "desligada".into() } else { "ligada".into() }
            });
            backup::save(&store)?;
            if ja_desligada {
                feito.push("hibernação já estava desligada".into());
            } else {
                rodar_ev("powercfg", &["/hibernate", "off"], cb, true)?;
                if reg_ler(r"HKLM\SYSTEM\CurrentControlSet\Control\Power",
                    "HibernateEnabled").as_deref() == Some("dword:1") {
                    return Err("pedi para desligar a hibernação mas ela continua ligada".into());
                }
                feito.push("hibernação desligada".into());
            }
        }
        Acao::Limpeza(pasta) => {
            // Só religa o wuauserv se ele estava rodando; serviço parado
            // de propósito continua parado.
            let wuauserv_rodando = *pasta == PastaLimpeza::CacheWindowsUpdate
                && rodar("sc", &["query", "wuauserv"])
                    .map(|o| o.contains("RUNNING"))
                    .unwrap_or(false);
            if wuauserv_rodando {
                if let Err(e) = rodar_ev("net", &["stop", "wuauserv"], cb, true) {
                    feito.push(format!("aviso: não parei o wuauserv ({e}); arquivo em uso será pulado"));
                }
            }
            for dir in pastas_limpeza(*pasta) {
                if let Some(motivo) = limpeza_recusada(&dir) {
                    feito.push(motivo);
                    continue;
                }
                cb(Evento::Linha { texto: format!("apagando temporários de {}", dir.display()) });
                let (n, bytes) = limpar(&dir);
                feito.push(format!("apagados {n} arquivos ({}) de {}", humano(bytes), dir.display()));
            }
            if wuauserv_rodando {
                if let Err(e) = rodar_ev("net", &["start", "wuauserv"], cb, true) {
                    feito.push(format!("ATENÇÃO: não consegui religar o wuauserv ({e}); inicie o serviço Windows Update manualmente"));
                }
            }
        }
        Acao::Comando { aplicar, desfazer, rotulo } => {
            if !desfazer.is_empty() {
                // Marca que foi aplicado por aqui: é o que autoriza o desfazer.
                store.entry(format!("cmd:{}", item.id)).or_insert_with(|| rotulo.to_string());
                backup::save(&store)?;
            }
            for cmd in *aplicar {
                rodar_ev(cmd[0], &cmd[1..], cb, true)?;
            }
            feito.push(format!("executado: {rotulo}"));
        }
        Acao::PausarUpdate => {
            for nome in PAUSA_VALORES {
                store.entry(format!("reg:{UPDATE_UX}|{nome}")).or_insert_with(|| {
                    reg_ler(UPDATE_UX, nome).unwrap_or_else(|| "ausente".into())
                });
            }
            backup::save(&store)?;
            let inicio = data_iso(0);
            let fim = data_iso(35);
            for (nome, valor) in [
                ("PauseFeatureUpdatesStartTime", inicio.as_str()),
                ("PauseQualityUpdatesStartTime", inicio.as_str()),
                ("PauseUpdatesStartTime", inicio.as_str()),
                ("PauseFeatureUpdatesEndTime", fim.as_str()),
                ("PauseQualityUpdatesEndTime", fim.as_str()),
                ("PauseUpdatesExpiryTime", fim.as_str()),
            ] {
                reg_gravar_texto(UPDATE_UX, nome, "REG_SZ", valor, cb)?;
                if reg_ler(UPDATE_UX, nome).as_deref()
                    != Some(format!("texto:{valor}").as_str()) {
                    return Err(format!(
                        "{nome} foi gravado mas a releitura não confirmou a pausa"));
                }
            }
            feito.push(format!("Windows Update pausado até {fim}; desfazer retoma na hora"));
        }
        Acao::LimparHistoricos => {
            let dir = pasta_backup_registro();
            std::fs::create_dir_all(&dir)
                .map_err(|e| format!("não consegui criar {}: {e}", dir.display()))?;
            for (i, chave) in CHAVES_HISTORICO.iter().enumerate() {
                if reg_ler(chave, "@").is_none() && contar_valores(chave) == 0 {
                    continue;
                }
                let arquivo = dir.join(format!("historico-{i}.reg"));
                // Backup exportado ANTES de apagar; se exportar falhar, para.
                // Reaplicar NÃO reexporta: sobrescreveria o original com o
                // histórico já limpo e o desfazer perderia o que importa.
                if !store.contains_key(&format!("histreg:{i}")) {
                    rodar_ev("reg", &["export", chave, &arquivo.to_string_lossy(), "/y"], cb, true)?;
                    store.insert(format!("histreg:{i}"), arquivo.to_string_lossy().to_string());
                }
            }
            backup::save(&store)?;
            for chave in CHAVES_HISTORICO {
                if contar_valores(chave) > 0 {
                    rodar_ev("reg", &["delete", chave, "/va", "/f"], cb, true)?;
                    feito.push(format!("histórico limpo: {chave}"));
                }
            }
            if feito.is_empty() {
                feito.push("nenhum histórico para limpar".into());
            }
        }
        Acao::RunInvalido => {
            let mortos = run_invalidos();
            for (nome, comando) in &mortos {
                store.entry(format!("runinvalido:{nome}")).or_insert_with(|| comando.clone());
            }
            backup::save(&store)?;
            for (nome, _) in &mortos {
                reg_apagar(RUN_KEY, nome, cb)?;
                feito.push(format!("removido da inicialização (arquivo não existia): {nome}"));
            }
            if feito.is_empty() {
                feito.push("nenhuma entrada morta na inicialização".into());
            }
        }
        Acao::OtimizarDisco => {
            match tipo_disco_c().as_deref() {
                Some(t) if t.eq_ignore_ascii_case("SSD") => {
                    rodar_ev("powershell", &["-NoProfile", "-Command",
                        "Optimize-Volume -DriveLetter C -ReTrim -Verbose"], cb, true)?;
                    feito.push("SSD: TRIM (retrim) executado no C:; desfragmentação não foi usada".into());
                }
                Some(t) if t.eq_ignore_ascii_case("HDD") => {
                    rodar_ev("defrag", &["C:", "/U", "/V"], cb, true)?;
                    feito.push("HD: desfragmentação oficial concluída no C:".into());
                }
                _ => return Err("não consegui detectar se o C: é SSD ou HD; nada foi executado".into()),
            }
        }
        Acao::GSettings(schema, chave, valor, _) => {
            // Sem ler o estado anterior não há desfazer honesto: não escreve.
            let atual = gsettings_ler(schema, chave).ok_or_else(|| {
                format!("não consegui ler {schema} {chave} antes de mexer (GNOME ausente?)")
            })?;
            store.entry(format!("gset:{schema}|{chave}")).or_insert_with(|| atual.clone());
            backup::save(&store)?;
            if atual == *valor {
                feito.push(format!("{schema} {chave} já estava como pedido"));
            } else {
                gsettings_gravar(schema, chave, valor, cb)?;
                if gsettings_ler(schema, chave).as_deref() != Some(*valor) {
                    return Err(format!(
                        "{schema} {chave} foi gravado mas a releitura não confirmou"));
                }
                feito.push(format!("{schema} {chave} = {valor}"));
            }
        }
        Acao::GSettingsVarios(chaves) => {
            // Lê tudo antes de escrever qualquer chave.
            let mut atuais = Vec::new();
            for (schema, chave, _) in *chaves {
                let atual = gsettings_ler(schema, chave).ok_or_else(|| {
                    format!("não consegui ler {schema} {chave} antes de mexer (GNOME ausente?)")
                })?;
                store.entry(format!("gset:{schema}|{chave}"))
                    .or_insert_with(|| atual.clone());
                atuais.push(atual);
            }
            backup::save(&store)?;
            for ((schema, chave, valor), atual) in chaves.iter().zip(atuais.iter()) {
                if atual == valor {
                    feito.push(format!("{schema} {chave} já estava como pedido"));
                } else {
                    gsettings_gravar(schema, chave, valor, cb)?;
                    if gsettings_ler(schema, chave).as_deref() != Some(*valor) {
                        return Err(format!(
                            "{schema} {chave} foi gravado mas a releitura não confirmou"));
                    }
                    feito.push(format!("{schema} {chave} = {valor}"));
                }
            }
        }
        Acao::KConfig(arquivo, grupo, chave, valor) => {
            if ferramentas_kconfig().is_none() {
                return Err("kwriteconfig6/5 não encontrado: isto é item do KDE Plasma, nada foi alterado".into());
            }
            let atual = kconfig_ler(arquivo, grupo, chave).unwrap_or_default();
            store.entry(format!("kcfg:{arquivo}|{grupo}|{chave}"))
                .or_insert_with(|| atual.clone());
            backup::save(&store)?;
            if atual == *valor {
                feito.push(format!("{arquivo} [{grupo}] {chave} já estava como pedido"));
            } else {
                kconfig_gravar(arquivo, grupo, chave, Some(valor), cb)?;
                if kconfig_ler(arquivo, grupo, chave).as_deref() != Some(*valor) {
                    return Err(format!("{arquivo} [{grupo}] {chave} foi gravado mas a releitura não confirmou"));
                }
                feito.push(format!("{arquivo} [{grupo}] {chave} = {valor}"));
            }
        }
        Acao::ServicoUsuarioMascarar(candidatas) => {
            let unidade = unidade_usuario_existente(candidatas).ok_or_else(|| {
                format!("nenhuma destas unidades existe aqui ({}); nada foi alterado",
                    candidatas.join(", "))
            })?;
            let (habilitado, ativo) = servico_usuario_estado(&unidade);
            store.entry(format!("svcuser:{unidade}"))
                .or_insert_with(|| format!("{habilitado}|{ativo}"));
            backup::save(&store)?;
            if habilitado == "masked" {
                feito.push(format!("serviço {unidade} já estava mascarado"));
            } else {
                // Para primeiro (mask --now nem sempre existe), depois mascara.
                let _ = rodar_ev("systemctl", &["--user", "stop", &unidade], cb, true);
                rodar_ev("systemctl", &["--user", "mask", &unidade], cb, true)?;
                if servico_usuario_estado(&unidade).0 != "masked" {
                    return Err(format!("serviço {unidade} foi mascarado mas a conferência não confirmou"));
                }
                feito.push(format!("serviço {unidade} mascarado e parado"));
            }
        }
        Acao::PerfilEnergia(perfil) => {
            let atual = perfil_energia_atual().ok_or_else(|| {
                "powerprofilesctl não encontrado ou sem resposta (power-profiles-daemon ausente?); nada foi alterado".to_string()
            })?;
            store.entry(format!("powerprofile:{}", item.id))
                .or_insert_with(|| atual.clone());
            backup::save(&store)?;
            if atual == *perfil {
                feito.push(format!("perfil de energia já estava em {perfil}"));
            } else {
                rodar_ev("powerprofilesctl", &["set", perfil], cb, true)?;
                if perfil_energia_atual().as_deref() != Some(*perfil) {
                    return Err(format!(
                        "perfil {perfil} foi pedido mas a conferência não confirmou (o hardware pode não suportar este perfil)"));
                }
                feito.push(format!("perfil de energia: {atual} -> {perfil}"));
            }
        }
        Acao::ArquivoUsuario(relativo, conteudo) => {
            let destino = arquivo_usuario_destino(relativo).ok_or_else(|| {
                format!("caminho de arquivo inválido ou home desconhecida: {relativo}")
            })?;
            let anterior = std::fs::read_to_string(&destino).ok();
            store.entry(format!("arquivo:{relativo}")).or_insert_with(|| {
                match &anterior {
                    Some(texto) => format!("conteudo:{texto}"),
                    None => "ausente".into(),
                }
            });
            backup::save(&store)?;
            if anterior.as_deref() == Some(*conteudo) {
                feito.push(format!("{} já estava como pedido", destino.display()));
            } else {
                if let Some(dir) = destino.parent() {
                    std::fs::create_dir_all(dir)
                        .map_err(|e| format!("não consegui criar {}: {e}", dir.display()))?;
                }
                cb(Evento::Linha { texto: format!("gravando {}", destino.display()) });
                std::fs::write(&destino, conteudo)
                    .map_err(|e| format!("não consegui gravar {}: {e}", destino.display()))?;
                if std::fs::read_to_string(&destino).ok().as_deref() != Some(*conteudo) {
                    return Err(format!("{} foi gravado mas a releitura não confirmou", destino.display()));
                }
                feito.push(format!("gravado: {}", destino.display()));
            }
        }
        Acao::Sysctl(nome, params) => {
            if !sysctl_seguro(nome, params) {
                return Err("parâmetro sysctl fora do padrão seguro; nada foi alterado".into());
            }
            exigir_pkexec(&format!(
                "crie {} com o conteúdo da simulação e rode sysctl --system",
                sysctl_arquivo(nome).display()))?;
            // Backup: valores de execução atuais + arquivo anterior.
            let mut runtime = Vec::new();
            for (chave, _) in *params {
                let atual = sysctl_valor_execucao(chave).ok_or_else(|| {
                    format!("não consegui ler o valor atual de {chave}; nada foi alterado")
                })?;
                runtime.push(format!("{chave}={atual}"));
            }
            store.entry(format!("sysctl:{nome}:runtime"))
                .or_insert_with(|| runtime.join(";"));
            let arquivo = sysctl_arquivo(nome);
            let anterior = std::fs::read_to_string(&arquivo).ok();
            store.entry(format!("sysctl:{nome}:arquivo")).or_insert_with(|| {
                match &anterior {
                    Some(texto) => format!("conteudo:{texto}"),
                    None => "ausente".into(),
                }
            });
            backup::save(&store)?;
            let conteudo = sysctl_conteudo(params);
            if anterior.as_deref() == Some(conteudo.as_str())
                && params.iter().all(|(k, v)| sysctl_valor_execucao(k).as_deref() == Some(*v))
            {
                feito.push(format!("{} já estava como pedido", arquivo.display()));
            } else {
                let tmp = std::env::temp_dir()
                    .join(format!("bananaoptimizer-sysctl-{nome}-{}.conf", std::process::id()));
                std::fs::write(&tmp, &conteudo)
                    .map_err(|e| format!("não consegui preparar {}: {e}", tmp.display()))?;
                let mut script = format!(
                    "install -m 0644 '{}' '{}'", tmp.display(), arquivo.display());
                for (chave, valor) in *params {
                    script.push_str(&format!(" && sysctl -w {chave}={valor}"));
                }
                let resultado = rodar_ev("pkexec", &["sh", "-c", &script], cb, true);
                let _ = std::fs::remove_file(&tmp);
                resultado?;
                // Conferência honesta: arquivo e valor em execução.
                if std::fs::read_to_string(&arquivo).ok().as_deref() != Some(conteudo.as_str()) {
                    return Err(format!("{} não confere depois de gravar", arquivo.display()));
                }
                for (chave, valor) in *params {
                    if sysctl_valor_execucao(chave).as_deref() != Some(*valor) {
                        return Err(format!(
                            "{chave} foi pedido como {valor} mas o kernel não confirmou (módulo ausente?)"));
                    }
                }
                feito.push(format!("gravado {} e aplicado na hora", arquivo.display()));
            }
        }
        Acao::LimpezaPacotesLinux => {
            let familia = familia_distro();
            let argv = comando_limpeza_pacotes(familia).ok_or_else(|| {
                "distro não reconhecida pelo /etc/os-release; nada foi executado".to_string()
            })?;
            exigir_pkexec(&argv[1..].join(" ").replace("sh -c ", ""))?;
            rodar_argv(&argv, cb)?;
            feito.push(format!("limpeza de pacotes concluída ({})", familia.rotulo()));
        }
        Acao::AtualizarSistemaLinux => {
            let familia = familia_distro();
            let argv = comando_atualizar_sistema(familia).ok_or_else(|| {
                "distro não reconhecida pelo /etc/os-release; nada foi executado".to_string()
            })?;
            exigir_pkexec(&argv[1..].join(" ").replace("sh -c ", ""))?;
            rodar_argv(&argv, cb)?;
            feito.push(format!("sistema atualizado ({})", familia.rotulo()));
        }
    }
    Ok(feito)
}

/// Este item foi aplicado por este programa (tem backup guardado)?
/// Desfazer sem backup mexia no sistema à toa: religava hibernação,
/// trocava o plano de energia e rodava o "desfazer" de comandos nunca
/// aplicados. Agora desfazer sem backup é um não-op honesto.
pub fn tem_backup(item: &Item) -> bool {
    tem_backup_em(item, &backup::load())
}

/// Mesma conferência com o backup já carregado: desfazer-tudo não relê
/// o arquivo uma vez por item do catálogo.
pub fn tem_backup_em(item: &Item, store: &Store) -> bool {
    match &item.acao {
        Acao::Registro(valores) => valores.iter()
            .any(|v| store.contains_key(&format!("reg:{}|{}", v.chave, v.nome))),
        Acao::PlanoAltoDesempenho => store.contains_key("powerplan"),
        Acao::ServicosManual(servicos) => servicos.iter()
            .any(|s| store.contains_key(&format!("svc:{s}"))),
        Acao::HibernacaoOff => store.contains_key("hibernacao"),
        Acao::Limpeza(_) => false,
        Acao::Comando { desfazer, .. } => !desfazer.is_empty()
            && store.contains_key(&format!("cmd:{}", item.id)),
        Acao::PausarUpdate => PAUSA_VALORES.iter()
            .any(|n| store.contains_key(&format!("reg:{UPDATE_UX}|{n}"))),
        Acao::LimparHistoricos => store.keys().any(|k| k.starts_with("histreg:")),
        Acao::RunInvalido => store.keys().any(|k| k.starts_with("runinvalido:") || k.starts_with("startup:")),
        Acao::OtimizarDisco => false,
        Acao::GSettings(schema, chave, _, _) =>
            store.contains_key(&format!("gset:{schema}|{chave}")),
        Acao::GSettingsVarios(chaves) => chaves.iter()
            .any(|(s, c, _)| store.contains_key(&format!("gset:{s}|{c}"))),
        Acao::KConfig(arquivo, grupo, chave, _) =>
            store.contains_key(&format!("kcfg:{arquivo}|{grupo}|{chave}")),
        Acao::ServicoUsuarioMascarar(candidatas) => candidatas.iter()
            .any(|u| store.contains_key(&format!("svcuser:{u}"))),
        Acao::PerfilEnergia(_) =>
            store.contains_key(&format!("powerprofile:{}", item.id)),
        Acao::ArquivoUsuario(relativo, _) =>
            store.contains_key(&format!("arquivo:{relativo}")),
        Acao::Sysctl(nome, _) =>
            store.contains_key(&format!("sysctl:{nome}:runtime")),
        Acao::LimpezaPacotesLinux | Acao::AtualizarSistemaLinux => false,
    }
}

pub fn desfazer(item: &Item) -> Result<Vec<String>, String> {
    let mut vazio = |_: Evento| {};
    desfazer_com_eventos(item, &mut vazio)
}

pub fn desfazer_com_eventos(item: &Item, cb: Callback) -> Result<Vec<String>, String> {
    if !compativel(item) {
        return Err(format!("{} é item de {}", item.nome, item.sistema.rotulo()));
    }
    exigir_elevacao(item)?;
    if !matches!(item.acao, Acao::Limpeza(_)) && !tem_backup(item) {
        return Ok(vec!["sem backup deste item, nada a desfazer".into()]);
    }
    let mut store = backup::load();
    let mut feito = Vec::new();
    match &item.acao {
        Acao::Registro(valores) => {
            // Backup inválido aborta antes da primeira escrita e fica guardado.
            for v in *valores {
                if let Some(b) = store.get(&format!("reg:{}|{}", v.chave, v.nome)) {
                    let valido = b == "ausente"
                        || b.strip_prefix("dword:").map(|n| n.parse::<u32>().is_ok()).unwrap_or(false)
                        || b.starts_with("texto:")
                        || b.starts_with("expand:");
                    if !valido {
                        return Err(format!(
                            "backup de {} \\ {} está inválido ({b}); nada foi desfeito",
                            v.chave, v.nome));
                    }
                }
            }
            for v in *valores {
                let chave_backup = format!("reg:{}|{}", v.chave, v.nome);
                match store.get(&chave_backup).map(|v| v.as_str()) {
                    Some("ausente") => {
                        if reg_ler(v.chave, v.nome).is_some() {
                            reg_apagar(v.chave, v.nome, cb)?;
                            if reg_ler(v.chave, v.nome).is_some() {
                                return Err(format!(
                                    "{} \\ {} continua no registro; backup mantido",
                                    v.chave, v.nome));
                            }
                        }
                        store.remove(&chave_backup);
                        feito.push(format!("{} \\ {} removido (volta ao padrão)", v.chave, v.nome));
                    }
                    Some(valor) => {
                        if let Some(n) = valor.strip_prefix("dword:") {
                            let n: u32 = n.parse().map_err(|_| {
                                format!("backup inválido em {} \\ {}", v.chave, v.nome)
                            })?;
                            reg_gravar(v.chave, v.nome, Valor::Dword(n), cb)?;
                        } else if let Some(t) = valor.strip_prefix("expand:") {
                            reg_gravar_texto(v.chave, v.nome, "REG_EXPAND_SZ", t, cb)?;
                        } else {
                            let t = valor.strip_prefix("texto:").unwrap_or(valor);
                            reg_gravar_texto(v.chave, v.nome, "REG_SZ", t, cb)?;
                        }
                        if reg_ler(v.chave, v.nome).as_deref() != Some(valor) {
                            return Err(format!(
                                "{} \\ {} não voltou ao original; backup mantido",
                                v.chave, v.nome));
                        }
                        store.remove(&chave_backup);
                        feito.push(format!("{} \\ {} restaurado (original)", v.chave, v.nome));
                    }
                    None => feito.push(format!("{} \\ {}: sem backup, nada a desfazer", v.chave, v.nome)),
                }
            }
        }
        Acao::PlanoAltoDesempenho => match store.get("powerplan").cloned() {
            Some(guid) => {
                rodar_ev("powercfg", &["/setactive", &guid], cb, true)?;
                if !plano_guid_atual().unwrap_or_default().eq_ignore_ascii_case(&guid) {
                    return Err("o plano original não voltou a ficar ativo; backup mantido".into());
                }
                store.remove("powerplan");
                feito.push("plano de energia original restaurado".into());
            }
            None => feito.push("sem backup, nada a desfazer".into()),
        },
        Acao::ServicosManual(servicos) => {
            for s in *servicos {
                if let Some(tipo) = store.get(&format!("svc:{s}")).cloned() {
                    let modo = if tipo.contains("DELAYED") {
                        "delayed-auto"
                    } else if tipo.contains("AUTO") {
                        "auto"
                    } else if tipo.contains("DISABLED") {
                        "disabled"
                    } else {
                        "demand"
                    };
                    rodar_ev("sc", &["config", s, "start=", modo], cb, true)?;
                    let esperado = match modo {
                        "auto" | "delayed-auto" => "AUTO",
                        "disabled" => "DISABLED",
                        _ => "DEMAND",
                    };
                    if !servico_tipo(s).contains(esperado) {
                        return Err(format!(
                            "serviço {s} não voltou ao modo original; backup mantido"));
                    }
                    store.remove(&format!("svc:{s}"));
                    feito.push(format!("serviço {s} -> {modo} (original)"));
                }
            }
            if feito.is_empty() {
                feito.push("sem backup de serviços, nada a desfazer".into());
            }
        }
        Acao::HibernacaoOff => {
            if store.get("hibernacao").map(|v| v.as_str()) == Some("desligada") {
                feito.push("hibernação já estava desligada antes; continua desligada".into());
            } else {
                rodar_ev("powercfg", &["/hibernate", "on"], cb, true)?;
                if reg_ler(r"HKLM\SYSTEM\CurrentControlSet\Control\Power",
                    "HibernateEnabled").as_deref() == Some("dword:0") {
                    return Err("pedi para religar a hibernação mas ela continua desligada; backup mantido".into());
                }
                feito.push("hibernação religada".into());
            }
            store.remove("hibernacao");
        }
        Acao::Limpeza(_) => {
            feito.push("limpeza não tem desfazer: os arquivos eram temporários e os programas recriam".into());
        }
        Acao::Comando { desfazer, rotulo, .. } => {
            if desfazer.is_empty() {
                feito.push(format!("'{rotulo}' é ação única, sem desfazer"));
            } else {
                for cmd in *desfazer {
                    rodar_ev(cmd[0], &cmd[1..], cb, true)?;
                }
                store.remove(&format!("cmd:{}", item.id));
                feito.push(format!("desfeito: {rotulo}"));
            }
        }
        Acao::PausarUpdate => {
            for nome in PAUSA_VALORES {
                let chave_backup = format!("reg:{UPDATE_UX}|{nome}");
                match store.get(&chave_backup).cloned() {
                    Some(v) if v != "ausente" => {
                        let t = v.strip_prefix("texto:").unwrap_or(&v).to_string();
                        reg_gravar_texto(UPDATE_UX, nome, "REG_SZ", &t, cb)?;
                    }
                    Some(_) => {
                        if reg_ler(UPDATE_UX, nome).is_some() {
                            reg_apagar(UPDATE_UX, nome, cb)?;
                        }
                    }
                    None => {}
                }
                store.remove(&chave_backup);
            }
            feito.push("pausa removida: Windows Update retomado".into());
        }
        Acao::LimparHistoricos => {
            let chaves: Vec<String> = store.keys()
                .filter(|k| k.starts_with("histreg:")).cloned().collect();
            for chave in chaves {
                if let Some(arquivo) = store.get(&chave).cloned() {
                    rodar_ev("reg", &["import", &arquivo], cb, true)?;
                    store.remove(&chave);
                    feito.push(format!("histórico restaurado de {arquivo}"));
                }
            }
            if feito.is_empty() {
                feito.push("sem backup de histórico, nada a desfazer".into());
            }
        }
        Acao::RunInvalido => {
            // Desfazer de verdade: regrava cada entrada removida por este
            // item e só apaga o backup depois de gravar.
            let chaves: Vec<String> = store.keys()
                .filter(|k| k.starts_with("runinvalido:")).cloned().collect();
            for chave in chaves {
                let nome = chave.trim_start_matches("runinvalido:").to_string();
                if let Some(comando) = store.get(&chave).cloned() {
                    rodar_ev("reg", &["add", RUN_KEY, "/v", &nome, "/t", "REG_SZ",
                        "/d", &comando, "/f"], cb, true)?;
                    store.remove(&chave);
                    feito.push(format!("entrada restaurada na inicialização: {nome}"));
                }
            }
            if feito.is_empty() {
                feito.push("entradas removidas por versão antiga ficam no backup; reative em Configuração".into());
            }
        }
        Acao::OtimizarDisco => {
            feito.push("otimização de disco é manutenção, sem desfazer".into());
        }
        Acao::GSettings(schema, chave, _, _padrao) => {
            match store.get(&format!("gset:{schema}|{chave}")).cloned() {
                Some(valor) => {
                    gsettings_gravar(schema, chave, &valor, cb)?;
                    if gsettings_ler(schema, chave).as_deref() != Some(valor.as_str()) {
                        return Err(format!(
                            "{schema} {chave} não voltou ao original; backup mantido"));
                    }
                    store.remove(&format!("gset:{schema}|{chave}"));
                    feito.push(format!("{schema} {chave} = {valor} (original)"));
                }
                None => feito.push("sem backup, nada a desfazer".into()),
            }
        }
        Acao::GSettingsVarios(chaves) => {
            for (schema, chave, _) in *chaves {
                match store.get(&format!("gset:{schema}|{chave}")).cloned() {
                    Some(valor) => {
                        gsettings_gravar(schema, chave, &valor, cb)?;
                        if gsettings_ler(schema, chave).as_deref() != Some(valor.as_str()) {
                            return Err(format!(
                                "{schema} {chave} não voltou ao original; backup mantido"));
                        }
                        store.remove(&format!("gset:{schema}|{chave}"));
                        feito.push(format!("{schema} {chave} = {valor} (original)"));
                    }
                    None => feito.push(format!("{schema} {chave}: sem backup, nada a desfazer")),
                }
            }
        }
        Acao::KConfig(arquivo, grupo, chave, _) => {
            match store.get(&format!("kcfg:{arquivo}|{grupo}|{chave}")).cloned() {
                Some(valor) if valor.is_empty() => {
                    // Antes não havia valor gravado: apagar volta ao padrão.
                    kconfig_gravar(arquivo, grupo, chave, None, cb)?;
                    store.remove(&format!("kcfg:{arquivo}|{grupo}|{chave}"));
                    feito.push(format!("{arquivo} [{grupo}] {chave} removido (volta ao padrão)"));
                }
                Some(valor) => {
                    kconfig_gravar(arquivo, grupo, chave, Some(&valor), cb)?;
                    store.remove(&format!("kcfg:{arquivo}|{grupo}|{chave}"));
                    feito.push(format!("{arquivo} [{grupo}] {chave} = {valor} (original)"));
                }
                None => feito.push("sem backup, nada a desfazer".into()),
            }
        }
        Acao::ServicoUsuarioMascarar(candidatas) => {
            let mut desfez = false;
            for unidade in *candidatas {
                if let Some(estado) = store.get(&format!("svcuser:{unidade}")).cloned() {
                    let (habilitado, ativo) = estado.split_once('|')
                        .unwrap_or(("disabled", "inactive"));
                    rodar_ev("systemctl", &["--user", "unmask", unidade], cb, true)?;
                    if habilitado == "enabled" {
                        rodar_ev("systemctl", &["--user", "enable", unidade], cb, true)?;
                    }
                    if ativo == "active" {
                        rodar_ev("systemctl", &["--user", "start", unidade], cb, true)?;
                    }
                    store.remove(&format!("svcuser:{unidade}"));
                    feito.push(format!(
                        "serviço {unidade} restaurado ({habilitado}/{ativo}, como estava)"));
                    desfez = true;
                }
            }
            if !desfez {
                feito.push("sem backup, nada a desfazer".into());
            }
        }
        Acao::PerfilEnergia(_) => {
            match store.get(&format!("powerprofile:{}", item.id)).cloned() {
                Some(perfil) => {
                    rodar_ev("powerprofilesctl", &["set", &perfil], cb, true)?;
                    if perfil_energia_atual().as_deref() != Some(perfil.as_str()) {
                        return Err(format!(
                            "perfil {perfil} não voltou a ficar ativo; backup mantido"));
                    }
                    store.remove(&format!("powerprofile:{}", item.id));
                    feito.push(format!("perfil de energia restaurado: {perfil} (original)"));
                }
                None => feito.push("sem backup, nada a desfazer".into()),
            }
        }
        Acao::ArquivoUsuario(relativo, _) => {
            let destino = arquivo_usuario_destino(relativo).ok_or_else(|| {
                format!("caminho de arquivo inválido ou home desconhecida: {relativo}")
            })?;
            match store.get(&format!("arquivo:{relativo}")).cloned() {
                Some(valor) if valor == "ausente" => {
                    if destino.exists() {
                        cb(Evento::Linha { texto: format!("removendo {}", destino.display()) });
                        std::fs::remove_file(&destino)
                            .map_err(|e| format!("não consegui remover {}: {e}", destino.display()))?;
                    }
                    store.remove(&format!("arquivo:{relativo}"));
                    feito.push(format!("{} removido (não existia antes)", destino.display()));
                }
                Some(valor) => {
                    let texto = valor.strip_prefix("conteudo:").unwrap_or(&valor);
                    if let Some(dir) = destino.parent() {
                        std::fs::create_dir_all(dir)
                            .map_err(|e| format!("não consegui criar {}: {e}", dir.display()))?;
                    }
                    cb(Evento::Linha { texto: format!("restaurando {}", destino.display()) });
                    std::fs::write(&destino, texto)
                        .map_err(|e| format!("não consegui gravar {}: {e}", destino.display()))?;
                    store.remove(&format!("arquivo:{relativo}"));
                    feito.push(format!("{} restaurado (original)", destino.display()));
                }
                None => feito.push("sem backup, nada a desfazer".into()),
            }
        }
        Acao::Sysctl(nome, params) => {
            if !sysctl_seguro(nome, params) {
                return Err("parâmetro sysctl fora do padrão seguro; nada foi desfeito".into());
            }
            let runtime = store.get(&format!("sysctl:{nome}:runtime")).cloned();
            let arquivo_anterior = store.get(&format!("sysctl:{nome}:arquivo")).cloned();
            match (runtime, arquivo_anterior) {
                (Some(runtime), Some(anterior)) => {
                    exigir_pkexec(&format!(
                        "remova {} e rode sysctl --system", sysctl_arquivo(nome).display()))?;
                    let arquivo = sysctl_arquivo(nome);
                    // Restaura o arquivo anterior ou remove o drop-in, e
                    // volta cada valor em execução ao original capturado.
                    let mut script = String::new();
                    let mut tmp_guardado: Option<PathBuf> = None;
                    if anterior == "ausente" {
                        script.push_str(&format!("rm -f '{}'", arquivo.display()));
                    } else {
                        let texto = anterior.strip_prefix("conteudo:").unwrap_or(&anterior);
                        let tmp = std::env::temp_dir().join(format!(
                            "bananaoptimizer-sysctl-{nome}-original-{}.conf",
                            std::process::id()));
                        std::fs::write(&tmp, texto)
                            .map_err(|e| format!("não consegui preparar {}: {e}", tmp.display()))?;
                        script.push_str(&format!(
                            "install -m 0644 '{}' '{}'", tmp.display(), arquivo.display()));
                        tmp_guardado = Some(tmp);
                    }
                    for par in runtime.split(';').filter(|s| !s.is_empty()) {
                        // Só valor capturado com caractere seguro volta
                        // para o script do pkexec.
                        let seguro = par.chars()
                            .all(|c| c.is_ascii_alphanumeric() || "._=-".contains(c));
                        if !seguro || !par.contains('=') {
                            return Err(format!(
                                "backup de sysctl inválido ({par}); nada foi desfeito"));
                        }
                        script.push_str(&format!(" && sysctl -w {par}"));
                    }
                    let resultado = rodar_ev("pkexec", &["sh", "-c", &script], cb, true);
                    if let Some(tmp) = tmp_guardado {
                        let _ = std::fs::remove_file(tmp);
                    }
                    resultado?;
                    store.remove(&format!("sysctl:{nome}:runtime"));
                    store.remove(&format!("sysctl:{nome}:arquivo"));
                    feito.push(format!(
                        "{} e valores em execução restaurados (original)", arquivo.display()));
                }
                _ => feito.push("sem backup, nada a desfazer".into()),
            }
        }
        Acao::LimpezaPacotesLinux | Acao::AtualizarSistemaLinux => {
            feito.push("ação única de atualização/limpeza, sem desfazer".into());
        }
    }
    backup::save(&store)?;
    Ok(feito)
}

// ---------- Energia / serviços ----------

fn plano_atual() -> String {
    rodar("powercfg", &["/getactivescheme"]).unwrap_or_else(|_| "desconhecido".into())
        .trim().to_string()
}

fn plano_guid_atual() -> Option<String> {
    let texto = plano_atual();
    texto.split_whitespace().find(|p| p.len() == 36 && p.matches('-').count() == 4)
        .map(|s| s.to_string())
}

fn servico_tipo(nome: &str) -> String {
    match rodar("sc", &["qc", nome]) {
        Ok(out) => {
            for linha in out.lines() {
                if linha.contains("START_TYPE") {
                    return linha.trim().to_string();
                }
            }
            "desconhecido".into()
        }
        Err(_) => "desconhecido".into(),
    }
}

// ---------- Limpeza ----------

pub fn pasta_temp() -> PathBuf {
    std::env::temp_dir()
}

pub fn pasta_cache_linux() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME") {
        if !xdg.trim().is_empty() {
            return Some(PathBuf::from(xdg));
        }
    }
    home_dir().map(|h| h.join(".cache"))
}

fn pasta_dados_linux() -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.trim().is_empty() {
            return Some(PathBuf::from(xdg));
        }
    }
    home_dir().map(|h| h.join(".local/share"))
}

fn env_path(var: &str, resto: &str) -> Option<PathBuf> {
    // Variável vazia/ausente NÃO pode virar caminho relativo ("Temp" na
    // pasta atual): sem base conhecida, a limpeza simplesmente não roda.
    let base = std::env::var(var).ok().filter(|b| !b.trim().is_empty())?;
    Some(Path::new(&base).join(resto))
}

/// Pastas reais de cada limpeza neste sistema.
pub fn pastas_limpeza(pasta: PastaLimpeza) -> Vec<PathBuf> {
    match pasta {
        PastaLimpeza::TempUsuario => vec![pasta_temp()],
        PastaLimpeza::TempWindows => env_path("SystemRoot", "Temp").into_iter().collect(),
        PastaLimpeza::Miniaturas => env_path("LOCALAPPDATA", r"Microsoft\Windows\Explorer").into_iter().collect(),
        PastaLimpeza::ShaderCache => [
            env_path("LOCALAPPDATA", "D3DSCache"),
            env_path("LOCALAPPDATA", r"NVIDIA\DXCache"),
            env_path("LOCALAPPDATA", r"AMD\DxCache"),
        ].into_iter().flatten().collect(),
        PastaLimpeza::CrashDumps => env_path("LOCALAPPDATA", "CrashDumps").into_iter().collect(),
        PastaLimpeza::CacheWindowsUpdate => {
            env_path("SystemRoot", r"SoftwareDistribution\Download").into_iter().collect()
        }
        PastaLimpeza::CacheLinux => pasta_cache_linux().into_iter().collect(),
        PastaLimpeza::MiniaturasLinux => pasta_cache_linux().map(|c| c.join("thumbnails")).into_iter().collect(),
        PastaLimpeza::LixeiraLinux => pasta_dados_linux()
            .map(|d| vec![d.join("Trash/files"), d.join("Trash/info")])
            .unwrap_or_default(),
        PastaLimpeza::ShaderLinux => pasta_cache_linux()
            .map(|c| vec![
                c.join("mesa_shader_cache"),
                c.join("mesa_shader_cache_db"),
                c.join("radv_builtin_shaders"),
                c.join("nvidia/GLCache"),
            ])
            .unwrap_or_default(),
    }
}

fn so_thumbcache(dir: &Path) -> bool {
    dir.ends_with(r"Microsoft\Windows\Explorer") || dir.ends_with("Microsoft/Windows/Explorer")
}

/// Raiz de limpeza precisa ser pasta de verdade e nunca a raiz do disco,
/// a home ou a pasta do Windows — variável de ambiente adulterada não
/// pode transformar "limpar cache" em apagar o PC.
pub fn limpeza_recusada(dir: &Path) -> Option<String> {
    let meta = std::fs::symlink_metadata(dir).ok()?;
    if meta.file_type().is_symlink() {
        return Some(format!("{} é um link; limpeza recusada", dir.display()));
    }
    if !meta.is_dir() {
        return Some(format!("{} não é uma pasta; limpeza recusada", dir.display()));
    }
    let canon = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    if canon.parent().is_none() {
        return Some(format!("{} é a raiz do disco; limpeza recusada", dir.display()));
    }
    for var in ["HOME", "USERPROFILE", "SystemRoot"] {
        if let Ok(base) = std::env::var(var) {
            if !base.trim().is_empty() {
                let base_canon = Path::new(&base).canonicalize()
                    .unwrap_or_else(|_| PathBuf::from(&base));
                if canon == base_canon {
                    return Some(format!(
                        "{} é a pasta principal ({var}); limpeza recusada", dir.display()));
                }
            }
        }
    }
    None
}

pub fn medir(dir: &Path) -> (u64, u64) {
    if limpeza_recusada(dir).is_some() {
        return (0, 0);
    }
    let mut arquivos = 0u64;
    let mut bytes = 0u64;
    if so_thumbcache(dir) {
        if let Ok(entradas) = std::fs::read_dir(dir) {
            for e in entradas.flatten() {
                if e.file_name().to_string_lossy().starts_with("thumbcache") {
                    arquivos += 1;
                    bytes += e.metadata().map(|m| m.len()).unwrap_or(0);
                }
            }
        }
        return (arquivos, bytes);
    }
    let mut pilha = vec![dir.to_path_buf()];
    while let Some(atual) = pilha.pop() {
        if let Ok(entradas) = std::fs::read_dir(&atual) {
            for entrada in entradas.flatten() {
                let caminho = entrada.path();
                // Symlink/junction não é seguido: limpar cache nunca pode
                // sair apagando a pasta apontada fora do cache.
                let eh_link = entrada.file_type().map(|t| t.is_symlink()).unwrap_or(false);
                if !eh_link && caminho.is_dir() {
                    pilha.push(caminho);
                } else if let Ok(meta) = entrada.metadata() {
                    arquivos += 1;
                    bytes += meta.len();
                }
            }
        }
    }
    (arquivos, bytes)
}

/// Apaga o conteúdo (não a pasta), nível a nível conferindo link em cada
/// um — nada de remove_dir_all descendo por junction aninhada.
/// Arquivo em uso é pulado; o resto continua.
pub fn limpar(dir: &Path) -> (u64, u64) {
    if limpeza_recusada(dir).is_some() {
        return (0, 0);
    }
    let mut arquivos = 0u64;
    let mut bytes = 0u64;
    if so_thumbcache(dir) {
        if let Ok(entradas) = std::fs::read_dir(dir) {
            for e in entradas.flatten() {
                if e.file_name().to_string_lossy().starts_with("thumbcache") {
                    let tamanho = e.metadata().map(|m| m.len()).unwrap_or(0);
                    if std::fs::remove_file(e.path()).is_ok() {
                        arquivos += 1;
                        bytes += tamanho;
                    }
                }
            }
        }
        return (arquivos, bytes);
    }
    fn apagar_conteudo(dir: &Path, arquivos: &mut u64, bytes: &mut u64) {
        let entradas = match std::fs::read_dir(dir) {
            Ok(e) => e,
            Err(_) => return,
        };
        for entrada in entradas.flatten() {
            let caminho = entrada.path();
            let eh_link = entrada.file_type().map(|t| t.is_symlink()).unwrap_or(false);
            if !eh_link && caminho.is_dir() {
                apagar_conteudo(&caminho, arquivos, bytes);
                let _ = std::fs::remove_dir(&caminho);
            } else {
                let tamanho = entrada.metadata().map(|m| m.len()).unwrap_or(0);
                // Link é removido como link, nunca o alvo dele.
                if std::fs::remove_file(&caminho).is_ok() {
                    *arquivos += 1;
                    *bytes += tamanho;
                }
            }
        }
    }
    apagar_conteudo(dir, &mut arquivos, &mut bytes);
    (arquivos, bytes)
}

pub fn humano(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.0} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.0} KB", bytes as f64 / KB as f64)
    } else {
        format!("{bytes} bytes")
    }
}

// ---------- Extras Windows: ponto de restauração, inicialização, debloat ----------

pub fn criar_ponto_restauracao() -> Result<String, String> {
    let mut vazio = |_: Evento| {};
    criar_ponto_restauracao_com_eventos(&mut vazio)
}

pub fn criar_ponto_restauracao_com_eventos(cb: Callback) -> Result<String, String> {
    if sistema_atual() != Sistema::Windows {
        return Err("ponto de restauração é recurso do Windows".into());
    }
    rodar_ev("powershell", &[
        "-NoProfile", "-Command",
        "Checkpoint-Computer -Description 'BananaOptimizer' -RestorePointType MODIFY_SETTINGS",
    ], cb, true)?;
    Ok("ponto de restauração 'BananaOptimizer' criado".into())
}

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

/// Programas que iniciam com o Windows (usuário atual).
pub fn inicializacao_listar() -> Result<Vec<(String, String)>, String> {
    if sistema_atual() == Sistema::Windows {
        let out = rodar("reg", &["query", RUN_KEY])?;
        let mut lista = Vec::new();
        for linha in out.lines() {
            let linha = linha.trim();
            if linha.contains("REG_SZ") || linha.contains("REG_EXPAND_SZ") {
                let partes: Vec<&str> = linha.splitn(2, "REG_").collect();
                if partes.len() == 2 {
                    let nome = partes[0].trim().to_string();
                    let comando = partes[1]
                        .splitn(2, char::is_whitespace)
                        .nth(1)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if !nome.is_empty() {
                        lista.push((nome, comando));
                    }
                }
            }
        }
        Ok(lista)
    } else {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let dir = Path::new(&home).join(".config/autostart");
        let mut lista = Vec::new();
        if let Ok(entradas) = std::fs::read_dir(&dir) {
            for entrada in entradas.flatten() {
                let nome = entrada.file_name().to_string_lossy().to_string();
                let conteudo = std::fs::read_to_string(entrada.path()).unwrap_or_default();
                let oculto = conteudo.contains("Hidden=true");
                lista.push((nome, if oculto { "desativado".into() } else { "ativado".into() }));
            }
        }
        Ok(lista)
    }
}

fn nome_autostart_valido(nome: &str) -> bool {
    !nome.is_empty() && !nome.contains('/') && !nome.contains('\\') && nome != ".."
}

pub fn inicializacao_desativar(nome: &str) -> Result<String, String> {
    let mut vazio = |_: Evento| {};
    inicializacao_desativar_com_eventos(nome, &mut vazio)
}

pub fn inicializacao_desativar_com_eventos(nome: &str, cb: Callback) -> Result<String, String> {
    if sistema_atual() != Sistema::Windows && !nome_autostart_valido(nome) {
        return Err(format!("nome inválido: {nome}"));
    }
    let mut store: Store = backup::load();
    if sistema_atual() == Sistema::Windows {
        let lista = inicializacao_listar()?;
        let (_, comando) = lista.iter().find(|(n, _)| n == nome)
            .ok_or_else(|| format!("'{nome}' não está na inicialização"))?;
        store.entry(format!("startup:{nome}")).or_insert_with(|| comando.clone());
        backup::save(&store)?;
        reg_apagar(RUN_KEY, nome, cb)?;
        Ok(format!("'{nome}' não inicia mais com o Windows (desfazer: inicializacao ativar \"{nome}\")"))
    } else {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let arquivo = Path::new(&home).join(".config/autostart").join(nome);
        let conteudo = std::fs::read_to_string(&arquivo)
            .map_err(|_| format!("'{nome}' não encontrado em ~/.config/autostart"))?;
        store.entry(format!("autostart:{nome}")).or_insert_with(|| conteudo.clone());
        backup::save(&store)?;
        let novo = if conteudo.contains("Hidden=") {
            conteudo.replace("Hidden=false", "Hidden=true")
        } else {
            format!("{}\nHidden=true\n", conteudo.trim_end())
        };
        std::fs::write(&arquivo, novo).map_err(|e| e.to_string())?;
        Ok(format!("'{nome}' desativado na inicialização"))
    }
}

pub fn inicializacao_ativar(nome: &str) -> Result<String, String> {
    if sistema_atual() != Sistema::Windows && !nome_autostart_valido(nome) {
        return Err(format!("nome inválido: {nome}"));
    }
    let mut store: Store = backup::load();
    if sistema_atual() == Sistema::Windows {
        let comando = store.remove(&format!("startup:{nome}"))
            .ok_or_else(|| format!("sem backup de '{nome}'"))?;
        rodar("reg", &["add", RUN_KEY, "/v", nome, "/t", "REG_SZ", "/d", &comando, "/f"])?;
        backup::save(&store)?;
        Ok(format!("'{nome}' volta a iniciar com o Windows"))
    } else {
        let conteudo = store.remove(&format!("autostart:{nome}"))
            .ok_or_else(|| format!("sem backup de '{nome}'"))?;
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let arquivo = Path::new(&home).join(".config/autostart").join(nome);
        std::fs::write(&arquivo, conteudo).map_err(|e| e.to_string())?;
        backup::save(&store)?;
        Ok(format!("'{nome}' reativado na inicialização"))
    }
}

/// Candidatos a debloat que estão instalados neste PC.
pub fn debloat_instalados() -> Result<Vec<(&'static str, &'static str)>, String> {
    if sistema_atual() != Sistema::Windows {
        return Err("debloat de AppX é recurso do Windows".into());
    }
    let out = rodar("powershell", &[
        "-NoProfile", "-Command",
        "Get-AppxPackage | Select-Object -ExpandProperty Name",
    ])?;
    let instalados: Vec<&str> = out.lines().map(|l| l.trim()).collect();
    Ok(crate::catalog::BLOAT.iter()
        .filter(|(pacote, _)| instalados.contains(pacote))
        .cloned()
        .collect())
}

pub fn debloat_remover(pacote: &str) -> Result<String, String> {
    let mut vazio = |_: Evento| {};
    debloat_remover_com_eventos(pacote, &mut vazio)
}

pub fn debloat_remover_com_eventos(pacote: &str, cb: Callback) -> Result<String, String> {
    if !crate::catalog::BLOAT.iter().any(|(p, _)| *p == pacote) {
        return Err(format!("'{pacote}' não está na lista segura de debloat; não removo fora dela"));
    }
    if !debloat_instalados()?.iter().any(|(p, _)| *p == pacote) {
        return Err(format!("{pacote} não está instalado; nada removido"));
    }
    rodar_ev("powershell", &[
        "-NoProfile", "-Command",
        &format!("Get-AppxPackage -Name '{pacote}' | Remove-AppxPackage"),
    ], cb, true)?;
    if debloat_instalados()?.iter().any(|(p, _)| *p == pacote) {
        return Err(format!("{pacote} continua instalado; a remoção não foi concluída"));
    }
    Ok(format!("{pacote} removido. Para voltar: Microsoft Store ou 'winget install {pacote}'"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn humano_legivel() {
        assert_eq!(humano(500), "500 bytes");
        assert_eq!(humano(2048), "2 KB");
        assert_eq!(humano(5 * 1024 * 1024), "5 MB");
        assert_eq!(humano(2 * 1024 * 1024 * 1024), "2.0 GB");
    }

    #[test]
    fn medir_e_limpar_pasta_temporaria() {
        let dir = std::env::temp_dir().join("banana-teste-limpeza");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.txt"), "12345").unwrap();
        std::fs::write(dir.join("sub/b.txt"), "123").unwrap();
        assert_eq!(medir(&dir), (2, 8));
        assert_eq!(limpar(&dir), (2, 8));
        assert_eq!(medir(&dir), (0, 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn limpeza_recusa_raiz_e_link() {
        assert!(limpeza_recusada(Path::new("/")).is_some());
        #[cfg(unix)]
        {
            let base = std::env::temp_dir().join("banana-teste-link");
            let _ = std::fs::remove_dir_all(&base);
            std::fs::create_dir_all(base.join("real")).unwrap();
            std::fs::write(base.join("real/sentinela.txt"), "não apaga").unwrap();
            std::os::unix::fs::symlink(base.join("real"), base.join("atalho")).unwrap();
            // Raiz link recusada; link aninhado removido sem tocar o alvo.
            assert!(limpeza_recusada(&base.join("atalho")).is_some());
            std::fs::create_dir_all(base.join("cache")).unwrap();
            std::os::unix::fs::symlink(base.join("real"), base.join("cache/atalho")).unwrap();
            limpar(&base.join("cache"));
            assert!(base.join("real/sentinela.txt").exists());
            let _ = std::fs::remove_dir_all(&base);
        }
    }

    #[test]
    fn familia_da_distro_pelo_os_release() {
        assert_eq!(familia_de_os_release("ID=ubuntu\nID_LIKE=debian\n"), FamiliaDistro::Debian);
        assert_eq!(familia_de_os_release("ID=pop\nID_LIKE=\"ubuntu debian\"\n"), FamiliaDistro::Debian);
        assert_eq!(familia_de_os_release("ID=linuxmint\nID_LIKE=ubuntu\n"), FamiliaDistro::Debian);
        assert_eq!(familia_de_os_release("ID=nobara\nID_LIKE=fedora\n"), FamiliaDistro::Fedora);
        assert_eq!(familia_de_os_release("ID=cachyos\nID_LIKE=arch\n"), FamiliaDistro::Arch);
        assert_eq!(familia_de_os_release("ID=manjaro\nID_LIKE=arch\n"), FamiliaDistro::Arch);
        assert_eq!(familia_de_os_release("ID=opensuse-tumbleweed\nID_LIKE=opensuse\n"), FamiliaDistro::Suse);
        assert_eq!(familia_de_os_release("ID=void\n"), FamiliaDistro::Desconhecida);
        assert_eq!(familia_de_os_release(""), FamiliaDistro::Desconhecida);
    }

    #[test]
    fn comandos_da_distro_exatos() {
        assert_eq!(comando_atualizar_sistema(FamiliaDistro::Arch).unwrap().join(" "),
            "pkexec pacman -Syu --noconfirm");
        assert!(comando_atualizar_sistema(FamiliaDistro::Debian).unwrap()
            .join(" ").contains("apt-get upgrade -y"));
        assert!(comando_limpeza_pacotes(FamiliaDistro::Fedora).unwrap()
            .join(" ").contains("dnf autoremove -y"));
        assert!(comando_atualizar_sistema(FamiliaDistro::Desconhecida).is_none());
        assert!(comando_limpeza_pacotes(FamiliaDistro::Desconhecida).is_none());
        // Pacote sem nome na família não vira comando chutado.
        let mangohud = crate::catalog::PACOTES_DISTRO.iter()
            .find(|p| p.id == "mangohud").unwrap();
        assert_eq!(pacote_na_familia(mangohud, FamiliaDistro::Arch), Some("mangohud"));
        assert_eq!(pacote_na_familia(mangohud, FamiliaDistro::Suse), None);
    }

    #[test]
    fn gsettings_normaliza_tipo_e_aspas() {
        assert_eq!(normalizar_gsettings("uint32 30\n"), "30");
        assert_eq!(normalizar_gsettings("'prefer-dark'\n"), "prefer-dark");
        assert_eq!(normalizar_gsettings("true\n"), "true");
    }

    #[test]
    fn arquivo_usuario_e_sysctl_seguros() {
        assert!(caminho_usuario_valido(".config/environment.d/90-x.conf"));
        assert!(!caminho_usuario_valido("../fora.conf"));
        assert!(!caminho_usuario_valido("/etc/passwd"));
        assert!(!caminho_usuario_valido(".config//x.conf"));
        assert!(sysctl_seguro("swappiness", &[("vm.swappiness", "10")]));
        assert!(!sysctl_seguro("x; rm -rf /", &[("vm.swappiness", "10")]));
        assert!(!sysctl_seguro("bbr", &[("net.ipv4.tcp_congestion_control", "bbr; reboot")]));
        assert!(sysctl_conteudo(&[("vm.swappiness", "10")]).contains("vm.swappiness = 10"));
    }

    #[test]
    fn erro_de_acesso_negado_vira_pt_br() {
        let t = traduzir_erro("ERROR: Access is denied.");
        assert!(t.contains("administrador"), "{t}");
        assert_eq!(traduzir_erro("outro erro"), "outro erro");
    }

    #[test]
    fn caminho_powershell_escapa_aspa_e_espaco() {
        assert_eq!(caminho_powershell(r"C:\Pasta com espaço\BananaOptimizer.exe"),
            r"'C:\Pasta com espaço\BananaOptimizer.exe'");
        assert_eq!(caminho_powershell(r"C:\d'Artagnan\app.exe"), r"'C:\d''Artagnan\app.exe'");
    }

    #[test]
    fn data_iso_formato_e_ordem() {
        let hoje = data_iso(0);
        let depois = data_iso(35);
        assert_eq!(hoje.len(), 20);
        assert!(hoje.ends_with('Z'));
        assert!(depois > hoje, "35 dias depois ordena depois: {hoje} < {depois}");
    }
}


/// Erro cru do Windows em inglês vira explicação em pt-BR. "Access is
/// denied" sozinho fazia parecer que o programa quebrou; na prática é
/// quase sempre falta de elevação (HKLM/serviço sem administrador).
pub fn traduzir_erro(msg: &str) -> String {
    let baixo = msg.to_lowercase();
    if baixo.contains("access is denied") || baixo.contains("acesso negado")
        || baixo.contains("access denied") || baixo.contains("requires elevation")
        || baixo.contains("requer eleva") {
        return format!("acesso negado pelo Windows — este ajuste precisa do             BananaOptimizer aberto como administrador (botão \u{201c}Reabrir como             administrador\u{201d}). Detalhe do sistema: {}", msg.trim());
    }
    msg.to_string()
}

/// Pré-voo de elevação: item de administrador no Windows sem elevação
/// falha ANTES de gravar backup ou mexer em qualquer coisa, com o
/// caminho certo — em vez de falhar um por um no meio do lote com
/// "Access is denied". No Linux, item admin pede senha via pkexec.
fn exigir_elevacao(item: &Item) -> Result<(), String> {
    if item.admin && sistema_atual() == Sistema::Windows && !eh_admin() {
        return Err(format!(
            "\u{201c}{}\u{201d} precisa de administrador e o BananaOptimizer está aberto              sem elevação — nada foi alterado neste item. Use o botão              \u{201c}Reabrir como administrador\u{201d} (o Windows pede confirmação uma vez)              e aplique de novo.", item.nome));
    }
    Ok(())
}

fn caminho_powershell(caminho: &str) -> String {
    // Aspas simples do PowerShell: dobra a aspa interna.
    format!("'{}'", caminho.replace('\'', "''"))
}

/// Reabre o próprio executável elevado (UAC uma vez). Quem chama deve
/// encerrar esta instância em seguida para não ficar duas janelas.
pub fn reabrir_como_admin() -> Result<(), String> {
    if sistema_atual() != Sistema::Windows {
        return Err("no Linux a senha é pedida item a item pelo pkexec".into());
    }
    if eh_admin() {
        return Err("já está aberto como administrador".into());
    }
    let exe = std::env::current_exe()
        .map_err(|e| format!("não achei o próprio executável: {e}"))?;
    let script = format!(
        "Start-Process -FilePath {} -Verb RunAs",
        caminho_powershell(&exe.to_string_lossy()));
    rodar("powershell", &["-NoProfile", "-Command", &script]).map(|_| ())
        .map_err(|_| "o Windows não elevou (confirmação recusada ou cancelada);                       continua sem administrador".to_string())
}

/// Está rodando como administrador? (Windows: net session; Linux: uid 0)
pub fn eh_admin() -> bool {
    // Cache: a conferência abre um PowerShell; sem cache, lote com
    // vários itens admin pagava isso um por um.
    static CACHE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CACHE.get_or_init(|| {
    if sistema_atual() == Sistema::Windows {
        // net session falha com o serviço Server desligado; o token do
        // processo é a fonte certa para "estou elevado?".
        rodar("powershell", &["-NoProfile", "-Command",
            "[bool]([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)"])
            .map(|s| s.trim().eq_ignore_ascii_case("true"))
            .unwrap_or(false)
    } else {
        // UID real do processo, não a variável USER (falsificável).
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|t| {
                t.lines().find(|l| l.starts_with("Uid:"))
                    .and_then(|l| l.split_whitespace().nth(1).map(|u| u == "0"))
            })
            .unwrap_or(false)
    }
    })
}

/// Resumo honesto do sistema para a tela inicial: (sistema, memória, disco).
pub fn info_sistema() -> (String, String, String, String) {
    if sistema_atual() == Sistema::Windows {
        // Um PowerShell só (antes eram três aberturas seguidas na tela
        // inicial): três linhas, sistema / RAM / disco.
        let saida = rodar("powershell", &["-NoProfile", "-Command",
            "(Get-CimInstance Win32_OperatingSystem).Caption; \
             [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory/1GB); \
             [math]::Round((Get-PSDrive C).Free/1GB)"])
            .unwrap_or_default();
        let mut linhas = saida.lines().map(|l| l.trim()).filter(|l| !l.is_empty());
        let so = linhas.next().unwrap_or("Windows").to_string();
        let mem = linhas.next().map(|n| format!("{n} GB de RAM"))
            .unwrap_or_else(|| "RAM desconhecida".into());
        let disco = linhas.next().map(|n| format!("{n} GB livres no C:"))
            .unwrap_or_else(|| "disco desconhecido".into());
        let gpu = linhas.next().map(|n| n.to_string())
            .unwrap_or_else(|| "placa de vídeo desconhecida".into());
        (so, mem, disco, gpu)
    } else {
        let so = std::fs::read_to_string("/etc/os-release").ok()
            .and_then(|t| t.lines().find(|l| l.starts_with("PRETTY_NAME="))
                .map(|l| l.trim_start_matches("PRETTY_NAME=").trim_matches('"').to_string()))
            .unwrap_or_else(|| "Linux".into());
        let mem = std::fs::read_to_string("/proc/meminfo").ok()
            .and_then(|t| t.lines().next().map(|l| l.to_string()))
            .and_then(|l| l.split_whitespace().nth(1).and_then(|n| n.parse::<u64>().ok()))
            .map(|kb| format!("{} GB de RAM", kb / 1024 / 1024))
            .unwrap_or_else(|| "RAM desconhecida".into());
        let disco = rodar("df", &["-h", "--output=avail", "/"])
            .map(|s| format!("{} livres no disco", s.lines().nth(1).unwrap_or("?").trim()))
            .unwrap_or_else(|_| "disco desconhecido".into());
        let gpu = rodar("lspci", &[]).ok()
            .and_then(|s| s.lines()
                .find(|l| l.contains("VGA compatible controller") || l.contains("3D controller"))
                .and_then(|l| l.split(": ").nth(1)).map(|n| n.trim().to_string()))
            .unwrap_or_else(|| "placa de vídeo desconhecida".into());
        (so, mem, disco, gpu)
    }
}


// ---------- Pausa do Update, históricos, Run inválido, disco ----------

const UPDATE_UX: &str = r"HKLM\SOFTWARE\Microsoft\WindowsUpdate\UX\Settings";
const PAUSA_VALORES: &[&str] = &[
    "PauseFeatureUpdatesStartTime", "PauseQualityUpdatesStartTime",
    "PauseUpdatesStartTime", "PauseFeatureUpdatesEndTime",
    "PauseQualityUpdatesEndTime", "PauseUpdatesExpiryTime",
];

/// Só históricos conhecidos e seguros. Nada estrutural, nada de CLSID.
const CHAVES_HISTORICO: &[&str] = &[
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\RecentDocs",
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\RunMRU",
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\TypedPaths",
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\WordWheelQuery",
];

fn pasta_backup_registro() -> PathBuf {
    backup::backup_path()
        .parent()
        .map(|d| d.join("banana-backup-registro"))
        .unwrap_or_else(|| PathBuf::from("banana-backup-registro"))
}

fn contar_valores(chave: &str) -> usize {
    match rodar("reg", &["query", chave]) {
        Ok(out) => out.lines()
            .filter(|l| l.contains("REG_"))
            .count(),
        Err(_) => 0,
    }
}

/// Entradas do Run do usuário cujo executável não existe mais.
/// Caminho com variável de ambiente ou sem caminho claro NÃO entra:
/// na dúvida, não remove.
pub fn run_invalidos() -> Vec<(String, String)> {
    let mut mortos = Vec::new();
    if sistema_atual() != Sistema::Windows {
        return mortos;
    }
    if let Ok(lista) = inicializacao_listar() {
        for (nome, comando) in lista {
            if let Some(exe) = extrair_exe(&comando) {
                if !exe.contains('%') && !Path::new(&exe).exists() {
                    mortos.push((nome, comando));
                }
            }
        }
    }
    mortos
}

fn extrair_exe(comando: &str) -> Option<String> {
    let c = comando.trim();
    if let Some(resto) = c.strip_prefix('"') {
        let fim = resto.find('"')?;
        return Some(resto[..fim].to_string());
    }
    // Sem aspas: só aceita caminho absoluto terminando em .exe/.bat/.cmd
    let minusculo = c.to_lowercase();
    for ext in [".exe", ".bat", ".cmd"] {
        if let Some(pos) = minusculo.find(ext) {
            let caminho = &c[..pos + ext.len()];
            if caminho.len() > 2 && caminho.as_bytes().get(1) == Some(&b':') {
                return Some(caminho.to_string());
            }
        }
    }
    None
}

/// Tipo do disco do volume C: pelo caminho oficial ("SSD"/"HDD"/outro).
pub fn tipo_disco_c() -> Option<String> {
    if sistema_atual() != Sistema::Windows {
        return None;
    }
    let out = rodar("powershell", &["-NoProfile", "-Command",
        "(Get-Partition -DriveLetter C | Get-Disk | Get-PhysicalDisk).MediaType"]).ok()?;
    let tipo = out.trim().lines().next()?.trim().to_string();
    if tipo.is_empty() { None } else { Some(tipo) }
}

/// Data UTC em ISO 8601 (formato que a pausa do Update grava), daqui a
/// `dias`. Sem dependência: dias desde a época -> data civil.
pub fn data_iso(dias: i64) -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + dias * 86_400;
    let (dias_epoca, resto) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (h, m, seg) = (resto / 3600, (resto % 3600) / 60, resto % 60);
    // Algoritmo civil de Howard Hinnant.
    let z = dias_epoca + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let ano = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let ano = if mes <= 2 { ano + 1 } else { ano };
    format!("{ano:04}-{mes:02}-{dia:02}T{h:02}:{m:02}:{seg:02}Z")
}

// ---------- Instaladores via winget (oficial Microsoft) ----------

pub fn winget_disponivel() -> bool {
    sistema_atual() == Sistema::Windows
        && rodar("winget", &["--version"]).is_ok()
}

/// Saída bruta de `winget list` para detectar já instalado por id.
pub fn winget_listar() -> Result<String, String> {
    rodar("winget", &["list", "--accept-source-agreements"])
}

pub fn winget_instalar(id: &str, cb: Callback) -> Result<String, String> {
    if !crate::catalog::INSTALADORES.iter().any(|i| i.id == id) {
        return Err(format!("'{id}' não está no catálogo de instaladores; não instalo fora dele"));
    }
    rodar_ev("winget", &[
        "install", "--id", id, "-e", "--silent", "--source", "winget",
        "--disable-interactivity",
        "--accept-package-agreements", "--accept-source-agreements",
    ], cb, true)?;
    // Exit code 0 do winget nem sempre é instalação de verdade
    // (pacote já presente, instalador que falhou em silêncio).
    let lista = winget_listar().unwrap_or_default();
    if !lista.split_whitespace().any(|t| t == id) {
        return Err(format!(
            "{id} não apareceu na lista do winget depois de instalar"));
    }
    Ok(format!("{id} instalado pelo winget"))
}

// ---------- Instaladores Linux: Flatpak (Flathub) e distro ----------

pub fn flatpak_disponivel() -> bool {
    sistema_atual() == Sistema::Linux && programa_existe("flatpak")
}

/// Ids Flatpak de aplicativo já instalados (usuário + sistema).
pub fn flatpak_instalados() -> std::collections::HashSet<String> {
    rodar("flatpak", &["list", "--app", "--columns=application"])
        .map(|s| s.lines().map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty()).collect())
        .unwrap_or_default()
}

/// Comando exato mostrado na conferência antes de instalar (Flatpak).
pub fn comando_flatpak_texto(id: &str) -> String {
    format!("flatpak install --user -y flathub {id}")
}

pub fn flatpak_instalar(id: &str, cb: Callback) -> Result<String, String> {
    if !crate::catalog::INSTALADORES_LINUX.iter().any(|i| i.id == id) {
        return Err(format!("'{id}' não está no catálogo Flatpak; não instalo fora dele"));
    }
    if !flatpak_disponivel() {
        return Err("flatpak não encontrado. Instale o pacote 'flatpak' pela sua distro \
                    (ele está na lista 'Pela distro' desta tela) e tente de novo.".into());
    }
    // Repositório oficial do Flathub, só para o usuário: sem sudo e sem
    // mexer na instalação do sistema.
    rodar_ev("flatpak", &[
        "remote-add", "--if-not-exists", "--user", "flathub",
        "https://dl.flathub.org/repo/flathub.flatpakrepo",
    ], cb, true)?;
    rodar_ev("flatpak", &["install", "--user", "-y", "flathub", id], cb, true)?;
    if !flatpak_instalados().contains(id) {
        return Err(format!("{id} não apareceu na lista do Flatpak depois de instalar"));
    }
    Ok(format!("{id} instalado pelo Flatpak (usuário)"))
}

/// Nome do pacote nesta família, ou None se não oferecemos nela.
pub fn pacote_na_familia(pacote: &crate::catalog::PacoteDistro, familia: FamiliaDistro)
    -> Option<&'static str>
{
    match familia {
        FamiliaDistro::Debian => pacote.debian,
        FamiliaDistro::Fedora => pacote.fedora,
        FamiliaDistro::Arch => pacote.arch,
        FamiliaDistro::Suse => pacote.suse,
        FamiliaDistro::Desconhecida => None,
    }
}

/// Comando exato (argv) para instalar um pacote da distro.
pub fn comando_distro_instalar(familia: FamiliaDistro, pacote: &str) -> Option<Vec<String>> {
    let v: Vec<String> = match familia {
        FamiliaDistro::Debian => vec!["pkexec".into(), "env".into(),
            "DEBIAN_FRONTEND=noninteractive".into(), "apt-get".into(),
            "install".into(), "-y".into(), pacote.into()],
        FamiliaDistro::Fedora => vec!["pkexec".into(), "dnf".into(),
            "install".into(), "-y".into(), pacote.into()],
        FamiliaDistro::Arch => vec!["pkexec".into(), "pacman".into(),
            "-S".into(), "--needed".into(), "--noconfirm".into(), pacote.into()],
        FamiliaDistro::Suse => vec!["pkexec".into(), "zypper".into(),
            "--non-interactive".into(), "install".into(), pacote.into()],
        FamiliaDistro::Desconhecida => return None,
    };
    Some(v)
}

/// Texto do comando para a conferência antes de instalar (distro).
pub fn comando_distro_texto(id: &str) -> String {
    let familia = familia_distro();
    match crate::catalog::PACOTES_DISTRO.iter().find(|p| p.id == id) {
        Some(pacote) => match pacote_na_familia(pacote, familia)
            .and_then(|nome| comando_distro_instalar(familia, nome))
        {
            Some(argv) => argv.join(" "),
            None => format!("sem pacote conhecido para {}", familia.rotulo()),
        },
        None => "pacote fora do catálogo".into(),
    }
}

fn pacote_distro_instalado(familia: FamiliaDistro, pacote: &str) -> bool {
    match familia {
        FamiliaDistro::Debian => rodar("dpkg", &["-s", pacote]).is_ok(),
        FamiliaDistro::Fedora | FamiliaDistro::Suse => rodar("rpm", &["-q", pacote]).is_ok(),
        FamiliaDistro::Arch => rodar("pacman", &["-Q", pacote]).is_ok(),
        FamiliaDistro::Desconhecida => false,
    }
}

pub fn distro_instalar(id: &str, cb: Callback) -> Result<String, String> {
    let pacote = crate::catalog::PACOTES_DISTRO.iter().find(|p| p.id == id)
        .ok_or_else(|| format!("'{id}' não está no catálogo da distro; não instalo fora dele"))?;
    let familia = familia_distro();
    let nome = pacote_na_familia(pacote, familia).ok_or_else(|| {
        format!("não conheço o pacote de {} para {}; nada foi instalado",
            pacote.nome, familia.rotulo())
    })?;
    let argv = comando_distro_instalar(familia, nome)
        .ok_or_else(|| "distro não reconhecida; nada foi instalado".to_string())?;
    exigir_pkexec(&argv[1..].join(" "))?;
    rodar_argv(&argv, cb)?;
    if !pacote_distro_instalado(familia, nome) {
        return Err(format!("pacote {nome} não apareceu como instalado depois do comando"));
    }
    Ok(format!("{} ({nome}) instalado pelo gerenciador da distro", pacote.nome))
}

/// Já está instalado? Para a etiqueta "já instalado" da tela Linux.
pub fn pacote_distro_ja_instalado(id: &str) -> bool {
    let familia = familia_distro();
    crate::catalog::PACOTES_DISTRO.iter().find(|p| p.id == id)
        .and_then(|p| pacote_na_familia(p, familia))
        .map(|nome| pacote_distro_instalado(familia, nome))
        .unwrap_or(false)
}
