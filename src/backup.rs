//! Backup do estado anterior, em JSON simples ao lado do executável.
//! Formato: objeto plano { "chave": "valor" }. Sem dependências.

use std::collections::BTreeMap;
use std::path::PathBuf;

pub type Store = BTreeMap<String, String>;

pub fn backup_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.join("banana-backup.json");
        }
    }
    PathBuf::from("banana-backup.json")
}

pub fn load() -> Store {
    let path = backup_path();
    match std::fs::read_to_string(&path) {
        Ok(text) => parse(&text).unwrap_or_default(),
        Err(_) => Store::new(),
    }
}

pub fn save(store: &Store) -> Result<(), String> {
    let path = backup_path();
    // Backup existente ilegível nunca é sobrescrito em silêncio: guarda
    // uma cópia .corrompido para recuperação manual.
    if let Ok(texto) = std::fs::read_to_string(&path) {
        if parse(&texto).is_err() {
            let _ = std::fs::copy(&path, path.with_extension("json.corrompido"));
        }
    }
    std::fs::write(&path, render(store))
        .map_err(|e| format!("não consegui gravar {}: {e}", path.display()))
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
        }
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
}
