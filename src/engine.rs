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

/// Evento ao vivo para o terminal da interface. A string do comando é
/// montada dos MESMOS programa/args passados ao Command — nunca
/// reconstruída à mão, para o terminal mostrar o que realmente rodou.
pub enum Evento {
    Comando { programa: String, args: Vec<String> },
    Saida { texto: String, erro: bool },
    Linha { texto: String },
}

pub type Callback<'a> = &'a mut dyn FnMut(Evento);

fn rodar(programa: &str, args: &[&str]) -> Result<String, String> {
    let mut vazio = |_: Evento| {};
    rodar_ev(programa, args, &mut vazio, false)
}

/// mostrar=true só para comando de ESCRITA (aplicar/desfazer/instalar).
/// Leitura (reg query, sc qc, gsettings get) é ruído e não vai ao terminal.
fn rodar_ev(programa: &str, args: &[&str], cb: Callback, mostrar: bool) -> Result<String, String> {
    if mostrar {
        cb(Evento::Comando {
            programa: programa.to_string(),
            args: args.iter().map(|a| a.to_string()).collect(),
        });
    }
    let out = match Command::new(programa).args(args).output() {
        Ok(o) => o,
        Err(e) => {
            let msg = format!("não consegui executar {programa}: {e}");
            if mostrar {
                cb(Evento::Saida { texto: msg.clone(), erro: true });
            }
            return Err(msg);
        }
    };
    let texto = String::from_utf8_lossy(&out.stdout).to_string();
    if out.status.success() {
        if mostrar && !texto.trim().is_empty() {
            cb(Evento::Saida { texto: texto.trim().to_string(), erro: false });
        }
        Ok(texto)
    } else {
        let erro = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let msg = if erro.is_empty() { texto.trim().to_string() } else { erro };
        if mostrar && !msg.is_empty() {
            cb(Evento::Saida { texto: msg.clone(), erro: true });
        }
        Err(msg)
    }
}

/// Roda um comando mostrando no terminal (uso de quem chama o motor).
#[allow(dead_code)]
pub fn rodar_com_eventos(programa: &str, args: &[&str], cb: Callback) -> Result<String, String> {
    rodar_ev(programa, args, cb, true)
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

fn reg_gravar(chave: &str, nome: &str, valor: Valor, cb: Callback) -> Result<(), String> {
    let (tipo, dado) = match valor {
        Valor::Dword(n) => ("REG_DWORD", n.to_string()),
        Valor::Texto(t) => ("REG_SZ", t.to_string()),
    };
    if nome == "@" {
        rodar_ev("reg", &["add", chave, "/ve", "/t", tipo, "/d", &dado, "/f"], cb, true).map(|_| ())
    } else {
        rodar_ev("reg", &["add", chave, "/v", nome, "/t", tipo, "/d", &dado, "/f"], cb, true).map(|_| ())
    }
}

fn reg_apagar(chave: &str, nome: &str, cb: Callback) -> Result<(), String> {
    if nome == "@" {
        rodar_ev("reg", &["delete", chave, "/ve", "/f"], cb, true).map(|_| ())
    } else {
        rodar_ev("reg", &["delete", chave, "/v", nome, "/f"], cb, true).map(|_| ())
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
        Acao::PausarUpdate => Some(
            reg_ler(UPDATE_UX, "PauseUpdatesExpiryTime").is_some()
                || reg_ler(UPDATE_UX, "PauseFeatureUpdatesEndTime").is_some()),
        Acao::LimparHistoricos | Acao::RunInvalido | Acao::OtimizarDisco => None,
        Acao::Limpeza(_) | Acao::Comando { .. } => None,
        Acao::GSettings(schema, chave, valor, _) => rodar("gsettings", &["get", schema, chave])
            .ok()
            .map(|atual| atual.trim().trim_matches('\'') == *valor),
    }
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
                reg_gravar(v.chave, v.nome, v.valor, cb)?;
                feito.push(format!("{} \\ {} = {}", v.chave, v.nome, v.valor.mostrar()));
            }
        }
        Acao::PlanoAltoDesempenho => {
            if let Some(guid) = plano_guid_atual() {
                store.entry("powerplan".into()).or_insert(guid);
            }
            backup::save(&store)?;
            // SCHEME_MIN = Alto Desempenho
            rodar_ev("powercfg", &["/setactive", "SCHEME_MIN"], cb, true)?;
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
                rodar_ev("sc", &["config", s, "start=", "demand"], cb, true)?;
                feito.push(format!("serviço {s} -> Manual"));
            }
        }
        Acao::HibernacaoOff => {
            store.entry("hibernacao".into()).or_insert("ligada".into());
            backup::save(&store)?;
            rodar_ev("powercfg", &["/hibernate", "off"], cb, true)?;
            feito.push("hibernação desligada".into());
        }
        Acao::Limpeza(pasta) => {
            if *pasta == PastaLimpeza::CacheWindowsUpdate {
                let _ = rodar_ev("net", &["stop", "wuauserv"], cb, true);
            }
            for dir in pastas_limpeza(*pasta) {
                cb(Evento::Linha { texto: format!("apagando temporários de {}", dir.display()) });
                let (n, bytes) = limpar(&dir);
                feito.push(format!("apagados {n} arquivos ({}) de {}", humano(bytes), dir.display()));
            }
            if *pasta == PastaLimpeza::CacheWindowsUpdate {
                let _ = rodar_ev("net", &["start", "wuauserv"], cb, true);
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
                let v: &'static str = Box::leak(valor.to_string().into_boxed_str());
                reg_gravar(UPDATE_UX, nome, Valor::Texto(v), cb)?;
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
                rodar_ev("reg", &["export", chave, &arquivo.to_string_lossy(), "/y"], cb, true)?;
                store.entry(format!("histreg:{i}"))
                    .or_insert_with(|| arquivo.to_string_lossy().to_string());
            }
            backup::save(&store)?;
            for chave in CHAVES_HISTORICO {
                if contar_valores(chave) > 0 {
                    let _ = rodar_ev("reg", &["delete", chave, "/va", "/f"], cb, true);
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
                store.entry(format!("startup:{nome}")).or_insert_with(|| comando.clone());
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
            if let Ok(atual) = rodar("gsettings", &["get", schema, chave]) {
                store
                    .entry(format!("gset:{schema}|{chave}"))
                    .or_insert_with(|| atual.trim().trim_matches('\'').to_string());
            }
            backup::save(&store)?;
            rodar_ev("gsettings", &["set", schema, chave, valor], cb, true)?;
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
        Acao::PausarUpdate => PAUSA_VALORES.iter()
            .any(|n| store.contains_key(&format!("reg:{UPDATE_UX}|{n}"))),
        Acao::LimparHistoricos => store.keys().any(|k| k.starts_with("histreg:")),
        Acao::RunInvalido => store.keys().any(|k| k.starts_with("startup:")),
        Acao::OtimizarDisco => false,
        Acao::GSettings(schema, chave, _, _) =>
            store.contains_key(&format!("gset:{schema}|{chave}")),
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
                            reg_apagar(v.chave, v.nome, cb)?;
                        }
                        store.remove(&chave_backup);
                        feito.push(format!("{} \\ {} removido (volta ao padrão)", v.chave, v.nome));
                    }
                    Some(valor) => {
                        if let Some(n) = valor.strip_prefix("dword:") {
                            let n: u32 = n.parse().unwrap_or(0);
                            reg_gravar(v.chave, v.nome, Valor::Dword(n), cb)?;
                        } else {
                            let t = valor.strip_prefix("texto:").unwrap_or(valor);
                            // Texto original guardado no backup: vaza para 'static
                            // de propósito, é um valor só por desfazer.
                            let t: &'static str = Box::leak(t.to_string().into_boxed_str());
                            reg_gravar(v.chave, v.nome, Valor::Texto(t), cb)?;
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
                    rodar_ev("sc", &["config", s, "start=", modo], cb, true)?;
                    store.remove(&format!("svc:{s}"));
                    feito.push(format!("serviço {s} -> {modo} (original)"));
                }
            }
            if feito.is_empty() {
                feito.push("sem backup de serviços, nada a desfazer".into());
            }
        }
        Acao::HibernacaoOff => {
            rodar_ev("powercfg", &["/hibernate", "on"], cb, true)?;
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
                        let t: &'static str = Box::leak(t.into_boxed_str());
                        reg_gravar(UPDATE_UX, nome, Valor::Texto(t), cb)?;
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
            feito.push("entradas removidas ficam no backup; reative em Configuração ou com 'inicializacao ativar <nome>'".into());
        }
        Acao::OtimizarDisco => {
            feito.push("otimização de disco é manutenção, sem desfazer".into());
        }
        Acao::GSettings(schema, chave, _, _padrao) => {
            match store.get(&format!("gset:{schema}|{chave}")).cloned() {
                Some(valor) => {
                    rodar_ev("gsettings", &["set", schema, chave, &valor], cb, true)?;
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
        store.insert(format!("startup:{nome}"), comando.clone());
        backup::save(&store)?;
        reg_apagar(RUN_KEY, nome, cb)?;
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
        "install", "--id", id, "-e", "--silent",
        "--accept-package-agreements", "--accept-source-agreements",
    ], cb, true)?;
    Ok(format!("{id} instalado pelo winget"))
}
