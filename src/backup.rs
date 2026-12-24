//! Backup do estado anterior, em JSON simples ao lado do executável.
//! Formato: objeto plano { "chave": "valor" }. Sem dependências.

use std::collections::BTreeMap;
use std::path::PathBuf;

pub type Store = BTreeMap<String, String>;

/// Candidatos em ordem: ao lado do executável (portátil, o combinado) e,
/// se essa pasta for protegida (ex.: Arquivos de Programas), a pasta de
/// dados do usuário. Nunca exige escrita em pasta protegida.
fn candidatos() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            v.push(dir.join("banana-backup.json"));
        }
    }
    if v.is_empty() {
        v.push(PathBuf::from("banana-backup.json"));
    }
    let dados = if cfg!(target_os = "windows") {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| {
            std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share"))
        })
    };
    if let Some(d) = dados {
        let p = d.join("BananaOptimizer").join("banana-backup.json");
        if !v.contains(&p) {
            v.push(p);
        }
    }
    v
}

/// Onde o backup está (ou ficaria): primeiro candidato que já existe;
/// senão, o portátil ao lado do executável.
pub fn backup_path() -> PathBuf {
    let cs = candidatos();
    cs.iter().find(|p| p.exists()).cloned().unwrap_or_else(|| cs[0].clone())
}

pub fn load() -> Store {
    // Primeiro candidato legível vence; corrompido não vira "vazio"
    // silencioso se houver cópia boa no outro lugar.
    for path in candidatos() {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(store) = parse(&text) {
                return store;
            }
        }
    }
    Store::new()
}

fn gravar_atomico(path: &std::path::Path, conteudo: &str) -> Result<(), String> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("não consegui criar {}: {e}", dir.display()))?;
        }
    }
    // Temporário no mesmo diretório + rename: queda de energia no meio
    // nunca deixa o backup truncado (o antigo continua íntegro).
    let tmp = path.with_extension(format!("json.tmp{}", std::process::id()));
    let gravar = |tmp: &std::path::Path| -> Result<(), String> {
        let mut f = std::fs::File::create(tmp)
            .map_err(|e| format!("não consegui gravar {}: {e}", path.display()))?;
        f.write_all(conteudo.as_bytes())
            .and_then(|_| f.sync_all())
            .map_err(|e| format!("não consegui gravar {}: {e}", path.display()))
    };
    if let Err(e) = gravar(&tmp) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    // Windows: rename não sobrescreve; remove o destino só depois do
    // temporário pronto e sincronizado.
    #[cfg(windows)]
    let _ = std::fs::remove_file(path);
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("não consegui gravar {}: {e}", path.display())
    })
}

pub fn save(store: &Store) -> Result<(), String> {
    let conteudo = render(store);
    let mut ultimo_erro = String::new();
    for path in candidatos() {
        // Backup existente ilegível nunca é sobrescrito em silêncio:
        // só grava por cima depois da cópia .corrompido confirmada.
        if let Ok(texto) = std::fs::read_to_string(&path) {
            if parse(&texto).is_err()
                && std::fs::copy(&path, path.with_extension("json.corrompido")).is_err()
            {
                ultimo_erro = format!(
                    "{} está corrompido e não consegui guardar a cópia; nada foi sobrescrito",
                    path.display()
                );
                continue;
            }
        }
        match gravar_atomico(&path, &conteudo) {
            Ok(()) => return Ok(()),
            Err(e) => ultimo_erro = e,
        }
    }
    Err(ultimo_erro)
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

pub fn render(store: &Store) -> String {
    let mut out = String::from("{\n");
    let n = store.len();
    for (i, (k, v)) in store.iter().enumerate() {
        out.push_str(&format!("  \"{}\": \"{}\"", escape(k), escape(v)));
        if i + 1 < n {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("}\n");
    out
}

/// Parser mínimo para objeto JSON plano de strings.
pub fn parse(text: &str) -> Result<Store, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    let mut store = Store::new();
    let skip = |i: &mut usize| {
        while *i < chars.len() && chars[*i].is_whitespace() {
            *i += 1;
        }
    };
    let read_string = |i: &mut usize| -> Result<String, String> {
        if *i >= chars.len() || chars[*i] != '"' {
            return Err("esperava string".into());
        }
        *i += 1;
        let mut s = String::new();
        while *i < chars.len() {
            let c = chars[*i];
            *i += 1;
            match c {
                '"' => return Ok(s),
                '\\' => {
                    if *i >= chars.len() {
                        break;
                    }
                    let e = chars[*i];
                    *i += 1;
                    match e {
                        'n' => s.push('\n'),
                        'r' => s.push('\r'),
                        't' => s.push('\t'),
                        '"' => s.push('"'),
                        '\\' => s.push('\\'),
                        '/' => s.push('/'),
                        'u' => {
                            let hex: String = chars.iter().skip(*i).take(4).collect();
                            *i += 4;
                            let code = u32::from_str_radix(&hex, 16).unwrap_or(0xfffd);
                            s.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                        }
                        _ => s.push(e),
                    }
                }
                c => s.push(c),
            }
        }
        Err("string sem fechamento".into())
    };
    skip(&mut i);
    if i >= chars.len() || chars[i] != '{' {
        return Err("esperava {".into());
    }
    i += 1;
    loop {
        skip(&mut i);
        if i < chars.len() && chars[i] == '}' {
            i += 1;
            break;
        }
        let key = read_string(&mut i)?;
        skip(&mut i);
        if i >= chars.len() || chars[i] != ':' {
            return Err("esperava :".into());
        }
        i += 1;
        skip(&mut i);
        let value = read_string(&mut i)?;
        store.insert(key, value);
        skip(&mut i);
        if i < chars.len() && chars[i] == ',' {
            i += 1;
        } else if i < chars.len() && chars[i] == '}' {
            i += 1;
            break;
        } else {
            return Err("esperava , ou }".into());
        }
    }
    skip(&mut i);
    if i != chars.len() {
        return Err("conteúdo depois do objeto".into());
    }
    Ok(store)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_com_acentos_e_aspas() {
        let mut s = Store::new();
        s.insert("reg:HKCU\\Software|X".into(), "dword:1".into());
        s.insert("startup:App \"teste\"".into(), "C:\\Program Files\\a.exe --flag".into());
        s.insert("vazio".into(), "".into());
        let back = parse(&render(&s)).unwrap();
        assert_eq!(s, back);
    }

    #[test]
    fn objeto_vazio() {
        assert!(parse("{}\n").unwrap().is_empty());
    }

    #[test]
    fn parser_recusa_lixo_e_truncado() {
        assert!(parse("{\"a\": \"1\"} lixo").is_err());
        assert!(parse("{\"a\": \"1\"").is_err());
        assert!(parse("{\"a\": \"1\" \"b\": \"2\"}").is_err());
        assert!(parse("").is_err());
    }

    #[test]
    fn gravacao_atomica_substitui_sem_residuo() {
        let dir = std::env::temp_dir().join("banana-teste-atomico");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("banana-backup.json");
        gravar_atomico(&path, "{\"a\": \"1\"}\n").unwrap();
        gravar_atomico(&path, "{\"a\": \"2\"}\n").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"a\": \"2\"}\n");
        let residuos = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(residuos, 1, "temporário não pode sobrar");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
