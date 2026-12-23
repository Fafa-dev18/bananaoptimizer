//! Motor: detectar estado, simular, aplicar e desfazer.
//! Windows via reg.exe / sc.exe / powercfg (ferramentas do próprio sistema).
//! Linux via gsettings. Sem dependência externa.

use crate::backup::{self, Store};
use crate::catalog::{Acao, Item, PastaLimpeza, Sistema, Valor};
use std::path::{Path, PathBuf};
use std::process::Command;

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

fn rodar(programa: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(programa)
        .args(args)
        .output()
        .map_err(|e| format!("não consegui executar {programa}: {e}"))?;
    let texto = String::from_utf8_lossy(&out.stdout).to_string();
    if out.status.success() {
        Ok(texto)
    } else {
        let erro = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if erro.is_empty() { texto.trim().to_string() } else { erro })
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
            return Some(format!("texto:{valor}"));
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

fn reg_gravar(chave: &str, nome: &str, valor: Valor) -> Result<(), String> {
    let (tipo, dado) = match valor {
        Valor::Dword(n) => ("REG_DWORD", n.to_string()),
        Valor::Texto(t) => ("REG_SZ", t.to_string()),
    };
    if nome == "@" {
        rodar("reg", &["add", chave, "/ve", "/t", tipo, "/d", &dado, "/f"]).map(|_| ())
    } else {
        rodar("reg", &["add", chave, "/v", nome, "/t", tipo, "/d", &dado, "/f"]).map(|_| ())
    }
}

fn reg_apagar(chave: &str, nome: &str) -> Result<(), String> {
    if nome == "@" {
        rodar("reg", &["delete", chave, "/ve", "/f"]).map(|_| ())
    } else {
        rodar("reg", &["delete", chave, "/v", nome, "/f"]).map(|_| ())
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
                let (n, bytes) = medir(&dir);
                linhas.push(format!("apagaria {n} arquivos ({}) de {}", humano(bytes), dir.display()));
            }
        }
        Acao::Comando { rotulo, desfazer, .. } => {
            linhas.push(format!("executaria: {rotulo}"));
            if desfazer.is_empty() {
                linhas.push("ação única, sem desfazer".into());
            }
        }
        Acao::GSettings(schema, chave, valor, _) => {
            let atual = rodar("gsettings", &["get", schema, chave])
                .unwrap_or_else(|_| "desconhecido".into());
            linhas.push(format!("{schema} {chave}: {} -> {valor}", atual.trim()));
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
        Acao::PlanoAltoDesempenho => Some(plano_atual().to_lowercase().contains("alto desempenho")
            || plano_atual().to_lowercase().contains("high performance")),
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
        Acao::HibernacaoOff => None,
        Acao::Limpeza(_) | Acao::Comando { .. } => None,
        Acao::GSettings(schema, chave, valor, _) => rodar("gsettings", &["get", schema, chave])
            .ok()
            .map(|atual| atual.trim().trim_matches('\'') == *valor),
    }
}

// ---------- Aplicar / desfazer ----------

pub fn aplicar(item: &Item) -> Result<Vec<String>, String> {
    if !compativel(item) {
        return Err(format!("{} é item de {}", item.nome, item.sistema.rotulo()));
    }
    let mut store = backup::load();
    let mut feito = Vec::new();
    // Regra: o backup é gravado em disco ANTES da primeira mudança.
    // Se gravar falhar (pasta somente leitura), nada é alterado; se uma
    // mudança falhar no meio, o estado original já está guardado.
    match &item.acao {
        Acao::Registro(valores) => {
            for v in *valores {
                if let Some(atual) = reg_ler(v.chave, v.nome) {
                    if atual.starts_with("outro:") {
                        return Err(format!(
                            "{} \\ {} tem tipo de registro que não sei guardar/restaurar; item não aplicado",
                            v.chave, v.nome));
                    }
                }
                let chave_backup = format!("reg:{}|{}", v.chave, v.nome);
                // Só grava o backup na primeira vez: reaplicar não pode
                // sobrescrever o estado original.
                store.entry(chave_backup).or_insert_with(|| {
                    reg_ler(v.chave, v.nome).unwrap_or_else(|| "ausente".into())
                });
            }
            backup::save(&store)?;
            for v in *valores {
                reg_gravar(v.chave, v.nome, v.valor)?;
                feito.push(format!("{} \\ {} = {}", v.chave, v.nome, v.valor.mostrar()));
            }
        }
        Acao::PlanoAltoDesempenho => {
            if let Some(guid) = plano_guid_atual() {
                store.entry("powerplan".into()).or_insert(guid);
            }
            backup::save(&store)?;
            // SCHEME_MIN = Alto Desempenho
            rodar("powercfg", &["/setactive", "SCHEME_MIN"])?;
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
                store.entry(format!("svc:{s}")).or_insert(tipo);
                existentes.push(*s);
            }
            backup::save(&store)?;
            for s in existentes {
                rodar("sc", &["config", s, "start=", "demand"])?;
                feito.push(format!("serviço {s} -> Manual"));
            }
        }
        Acao::HibernacaoOff => {
            store.entry("hibernacao".into()).or_insert("ligada".into());
            backup::save(&store)?;
            rodar("powercfg", &["/hibernate", "off"])?;
            feito.push("hibernação desligada".into());
        }
        Acao::Limpeza(pasta) => {
            if *pasta == PastaLimpeza::CacheWindowsUpdate {
                let _ = rodar("net", &["stop", "wuauserv"]);
            }
            for dir in pastas_limpeza(*pasta) {
                let (n, bytes) = limpar(&dir);
                feito.push(format!("apagados {n} arquivos ({}) de {}", humano(bytes), dir.display()));
            }
            if *pasta == PastaLimpeza::CacheWindowsUpdate {
                let _ = rodar("net", &["start", "wuauserv"]);
            }
        }
        Acao::Comando { aplicar, desfazer, rotulo } => {
            if !desfazer.is_empty() {
                // Marca que foi aplicado por aqui: é o que autoriza o desfazer.
                store.entry(format!("cmd:{}", item.id)).or_insert_with(|| rotulo.to_string());
                backup::save(&store)?;
            }
            for cmd in *aplicar {
                rodar(cmd[0], &cmd[1..])?;
            }
            feito.push(format!("executado: {rotulo}"));
        }
        Acao::GSettings(schema, chave, valor, _) => {
            if let Ok(atual) = rodar("gsettings", &["get", schema, chave]) {
                store
                    .entry(format!("gset:{schema}|{chave}"))
                    .or_insert_with(|| atual.trim().trim_matches('\'').to_string());
            }
            backup::save(&store)?;
            rodar("gsettings", &["set", schema, chave, valor])?;
            feito.push(format!("{schema} {chave} = {valor}"));
        }
    }
    Ok(feito)
}

/// Este item foi aplicado por este programa (tem backup guardado)?
/// Desfazer sem backup mexia no sistema à toa: religava hibernação,
/// trocava o plano de energia e rodava o "desfazer" de comandos nunca
/// aplicados. Agora desfazer sem backup é um não-op honesto.
pub fn tem_backup(item: &Item) -> bool {
    let store = backup::load();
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
        Acao::GSettings(schema, chave, _, _) =>
            store.contains_key(&format!("gset:{schema}|{chave}")),
    }
}

pub fn desfazer(item: &Item) -> Result<Vec<String>, String> {
    if !compativel(item) {
        return Err(format!("{} é item de {}", item.nome, item.sistema.rotulo()));
    }
    if !matches!(item.acao, Acao::Limpeza(_)) && !tem_backup(item) {
        return Ok(vec!["sem backup deste item, nada a desfazer".into()]);
    }
    let mut store = backup::load();
    let mut feito = Vec::new();
    match &item.acao {
        Acao::Registro(valores) => {
            for v in *valores {
                let chave_backup = format!("reg:{}|{}", v.chave, v.nome);
                match store.get(&chave_backup).map(|v| v.as_str()) {
                    Some("ausente") => {
                        if reg_ler(v.chave, v.nome).is_some() {
                            reg_apagar(v.chave, v.nome)?;
                        }
                        store.remove(&chave_backup);
                        feito.push(format!("{} \\ {} removido (volta ao padrão)", v.chave, v.nome));
                    }
                    Some(valor) => {
                        if let Some(n) = valor.strip_prefix("dword:") {
                            let n: u32 = n.parse().unwrap_or(0);
                            reg_gravar(v.chave, v.nome, Valor::Dword(n))?;
                        } else {
                            let t = valor.strip_prefix("texto:").unwrap_or(valor);
                            // Texto original guardado no backup: vaza para 'static
                            // de propósito, é um valor só por desfazer.
                            let t: &'static str = Box::leak(t.to_string().into_boxed_str());
                            reg_gravar(v.chave, v.nome, Valor::Texto(t))?;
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
                rodar("powercfg", &["/setactive", &guid])?;
                store.remove("powerplan");
                feito.push("plano de energia original restaurado".into());
            }
            None => feito.push("sem backup, nada a desfazer".into()),
        },
        Acao::ServicosManual(servicos) => {
            for s in *servicos {
                if let Some(tipo) = store.get(&format!("svc:{s}")).cloned() {
                    let modo = if tipo.contains("AUTO") {
                        "auto"
                    } else if tipo.contains("DISABLED") {
                        "disabled"
                    } else {
                        "demand"
                    };
                    rodar("sc", &["config", s, "start=", modo])?;
                    store.remove(&format!("svc:{s}"));
                    feito.push(format!("serviço {s} -> {modo} (original)"));
                }
            }
            if feito.is_empty() {
                feito.push("sem backup de serviços, nada a desfazer".into());
            }
        }
        Acao::HibernacaoOff => {
            rodar("powercfg", &["/hibernate", "on"])?;
            store.remove("hibernacao");
            feito.push("hibernação religada".into());
        }
        Acao::Limpeza(_) => {
            feito.push("limpeza não tem desfazer: os arquivos eram temporários e os programas recriam".into());
        }
        Acao::Comando { desfazer, rotulo, .. } => {
            if desfazer.is_empty() {
                feito.push(format!("'{rotulo}' é ação única, sem desfazer"));
            } else {
                for cmd in *desfazer {
                    rodar(cmd[0], &cmd[1..])?;
                }
                store.remove(&format!("cmd:{}", item.id));
                feito.push(format!("desfeito: {rotulo}"));
            }
        }
        Acao::GSettings(schema, chave, _, _padrao) => {
            match store.get(&format!("gset:{schema}|{chave}")).cloned() {
                Some(valor) => {
                    rodar("gsettings", &["set", schema, chave, &valor])?;
                    store.remove(&format!("gset:{schema}|{chave}"));
                    feito.push(format!("{schema} {chave} = {valor} (original)"));
                }
                None => feito.push("sem backup, nada a desfazer".into()),
            }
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
    let home = std::env::var("HOME").ok().filter(|h| !h.trim().is_empty())?;
    Some(Path::new(&home).join(".cache"))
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
    }
}

fn so_thumbcache(dir: &Path) -> bool {
    dir.ends_with(r"Microsoft\Windows\Explorer") || dir.ends_with("Microsoft/Windows/Explorer")
}

pub fn medir(dir: &Path) -> (u64, u64) {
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

/// Apaga o conteúdo (não a pasta). Arquivo em uso é pulado em silêncio.
pub fn limpar(dir: &Path) -> (u64, u64) {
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
    if let Ok(entradas) = std::fs::read_dir(dir) {
        for entrada in entradas.flatten() {
            let caminho = entrada.path();
            let eh_link = entrada.file_type().map(|t| t.is_symlink()).unwrap_or(false);
            let eh_dir = !eh_link && caminho.is_dir();
            let (n, b) = if eh_dir { medir(&caminho) } else { (1, entrada.metadata().map(|m| m.len()).unwrap_or(0)) };
            let ok = if eh_dir {
                std::fs::remove_dir_all(&caminho).is_ok()
            } else {
                std::fs::remove_file(&caminho).is_ok()
            };
            if ok {
                arquivos += n;
                bytes += b;
            }
        }
    }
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
    if sistema_atual() != Sistema::Windows {
        return Err("ponto de restauração é recurso do Windows".into());
    }
    rodar("powershell", &[
        "-NoProfile", "-Command",
        "Checkpoint-Computer -Description 'BananaOptimizer' -RestorePointType MODIFY_SETTINGS",
    ])?;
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
    if sistema_atual() != Sistema::Windows && !nome_autostart_valido(nome) {
        return Err(format!("nome inválido: {nome}"));
    }
    let mut store: Store = backup::load();
    if sistema_atual() == Sistema::Windows {
        let lista = inicializacao_listar()?;
        let (_, comando) = lista.iter().find(|(n, _)| n == nome)
            .ok_or_else(|| format!("'{nome}' não está na inicialização"))?;
        store.insert(format!("startup:{nome}"), comando.clone());
        backup::save(&store)?;
        reg_apagar(RUN_KEY, nome)?;
        Ok(format!("'{nome}' não inicia mais com o Windows (desfazer: inicializacao ativar \"{nome}\")"))
    } else {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let arquivo = Path::new(&home).join(".config/autostart").join(nome);
        let conteudo = std::fs::read_to_string(&arquivo)
            .map_err(|_| format!("'{nome}' não encontrado em ~/.config/autostart"))?;
        store.insert(format!("autostart:{nome}"), conteudo.clone());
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
    if !crate::catalog::BLOAT.iter().any(|(p, _)| *p == pacote) {
        return Err(format!("'{pacote}' não está na lista segura de debloat; não removo fora dela"));
    }
    if !debloat_instalados()?.iter().any(|(p, _)| *p == pacote) {
        return Err(format!("{pacote} não está instalado; nada removido"));
    }
    rodar("powershell", &[
        "-NoProfile", "-Command",
        &format!("Get-AppxPackage -Name '{pacote}' | Remove-AppxPackage"),
    ])?;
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
}

/// Está rodando como administrador? (Windows: net session; Linux: uid 0)
pub fn eh_admin() -> bool {
    if sistema_atual() == Sistema::Windows {
        rodar("net", &["session"]).is_ok()
    } else {
        std::env::var("USER").map(|u| u == "root").unwrap_or(false)
    }
}

/// Resumo honesto do sistema para a tela inicial: (sistema, memória, disco).
pub fn info_sistema() -> (String, String, String) {
    if sistema_atual() == Sistema::Windows {
        let so = rodar("powershell", &["-NoProfile", "-Command",
            "(Get-CimInstance Win32_OperatingSystem).Caption"])
            .map(|s| s.trim().to_string()).unwrap_or_else(|_| "Windows".into());
        let mem = rodar("powershell", &["-NoProfile", "-Command",
            "[math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory/1GB)"])
            .map(|s| format!("{} GB de RAM", s.trim())).unwrap_or_else(|_| "RAM desconhecida".into());
        let disco = rodar("powershell", &["-NoProfile", "-Command",
            "[math]::Round((Get-PSDrive C).Free/1GB)"])
            .map(|s| format!("{} GB livres no C:", s.trim())).unwrap_or_else(|_| "disco desconhecido".into());
        (so, mem, disco)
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
        (so, mem, disco)
    }
}
