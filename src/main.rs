//! BananaOptimizer — otimizador leve e portável, sem tweak milagroso.
//! Executável único, zero dependências, backup antes de mexer,
//! simulação antes de aplicar e desfazer por item.

mod backup;
mod catalog;
mod engine;
mod gui;

use catalog::{Item, Risco};
use std::io::{BufRead, Write};

fn main() {
    // `bananaoptimizer lista | head` não pode virar panic de broken pipe.
    #[cfg(unix)]
    unsafe {
        extern "C" { fn signal(sinal: i32, handler: usize) -> usize; }
        signal(13, 0); // SIGPIPE -> SIG_DFL
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let codigo = executar(&args);
    std::process::exit(codigo);
}

fn executar(args: &[String]) -> i32 {
    if args.is_empty() {
        return gui::run();
    }
    let cmd = args[0].as_str();
    let resto: Vec<&str> = args[1..].iter().map(|s| s.as_str()).collect();
    let resultado: Result<(), String> = match cmd {
        "gui" | "interface" => return gui::run(),
        "menu" => return menu(),
        "lista" | "listar" => cmd_lista(&resto),
        "ver" => resto.first().map(|id| cmd_ver(id)).unwrap_or_else(|| Err("uso: ver <id>".into())),
        "status" => cmd_status(resto.first().copied()),
        "simular" => cmd_simular(&resto),
        "aplicar" => cmd_aplicar(&resto),
        "desfazer" => cmd_desfazer(&resto),
        "desfazer-tudo" => cmd_desfazer_tudo(),
        "limpeza" => cmd_limpeza(resto.contains(&"--aplicar")),
        "inicializacao" => cmd_inicializacao(&resto),
        "debloat" => cmd_debloat(&resto),
        "ponto" => engine::criar_ponto_restauracao().map(|m| println!("{m}")),
        "historico" => cmd_historico(),
        "nao-faz" => cmd_nao_faz(),
        "instaladores" => cmd_instaladores(&resto),
        "instalar" => resto.first().map(|id| cmd_instalar(id, resto.contains(&"--sim")))
            .unwrap_or_else(|| Err("uso: instalar <id>".into())),
        "ajuda" | "--help" | "-h" => {
            ajuda();
            Ok(())
        }
        outro => Err(format!("comando desconhecido: {outro}. Rode 'ajuda'.")),
    };
    match resultado {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("Erro: {e}");
            1
        }
    }
}

fn ajuda() {
    println!("BananaOptimizer {} — leve, portável, reversível. Sem tweak milagroso.\n", env!("CARGO_PKG_VERSION"));
    println!("Uso: bananaoptimizer <comando>");
    println!("  (sem comando)          abre a interface gráfica");
    println!("  menu                   menu interativo no terminal");
    println!("  lista [--windows|--linux|--todos]  otimizações da aba do sistema (padrão: este PC)");
    println!("  ver <id>               explicação completa de um item");
    println!("  status [id]            o que já está aplicado");
    println!("  simular <id|preset>... mostra o que mudaria, sem aplicar");
    println!("  aplicar <id|preset>... aplica com confirmação e backup");
    println!("  desfazer <id>          desfaz um item pelo backup");
    println!("  desfazer-tudo          desfaz tudo que tem backup");
    println!("  limpeza [--aplicar]    prévia de temporários; --aplicar apaga");
    println!("  inicializacao          programas que iniciam com o sistema");
    println!("  inicializacao desativar|ativar <nome>");
    println!("  debloat                apps pré-instalados removíveis (Windows)");
    println!("  debloat remover <pacote>");
    println!("  ponto                  cria ponto de restauração (Windows)");
    println!("  historico              backup atual (o que dá para desfazer)");
    println!("  nao-faz                mitos que o programa não faz, e por quê");
    println!("  instaladores [--windows|--linux]   pós-formatação: winget (Windows) ou Flatpak/distro (Linux)");
    println!("  instalar <id>          instala um programa do catálogo pelo caminho oficial do sistema");
    let presets: Vec<&str> = catalog::PRESETS.iter().map(|p| p.id).collect();
    println!("\nPresets (núcleo só com itens seguros; extras moderados só na interface, um a um): {}",
        presets.join(", "));
    for def in catalog::PRESETS {
        println!("  {:14} {}", def.id, def.promessa);
    }
    println!("Exemplo: bananaoptimizer simular gamer");
}

fn selo(item: &Item, estados: &std::collections::HashMap<&'static str, Option<bool>>) -> String {
    let estado = match estados.get(item.id).copied().unwrap_or(None) {
        Some(true) => "aplicado",
        Some(false) => "não aplicado",
        None => "-",
    };
    format!("[{}|{}|{}]", item.risco.rotulo(), item.sistema.rotulo(), estado)
}

fn aba_pedida(resto: &[&str]) -> Result<Option<catalog::Sistema>, String> {
    if resto.contains(&"--todos") {
        Ok(None)
    } else if resto.contains(&"--windows") {
        Ok(Some(catalog::Sistema::Windows))
    } else if resto.contains(&"--linux") {
        Ok(Some(catalog::Sistema::Linux))
    } else if resto.is_empty() {
        Ok(Some(engine::sistema_atual()))
    } else {
        Err(format!("opção desconhecida: {}. Use --windows, --linux ou --todos", resto.join(" ")))
    }
}

fn cmd_lista(resto: &[&str]) -> Result<(), String> {
    let aba = aba_pedida(resto)?;
    let visiveis: Vec<&'static Item> = catalog::CATALOGO.iter()
        .filter(|i| aba.map(|s| i.sistema == s).unwrap_or(true)).collect();
    let estados = engine::aplicados_lote(&visiveis);
    println!("Otimizações{}:\n", match aba {
        Some(s) if s == engine::sistema_atual() => " deste sistema".to_string(),
        Some(s) => format!(" da aba {} (só leitura neste PC)", s.rotulo()),
        None => " de todos os sistemas".to_string(),
    });
    let mut categoria = "";
    let mut sistema = None;
    for item in catalog::CATALOGO {
        if aba.map(|s| item.sistema != s).unwrap_or(false) {
            continue;
        }
        if sistema != Some(item.sistema) {
            sistema = Some(item.sistema);
            categoria = "";
            if aba.is_none() {
                println!("=== Aba {} ===", item.sistema.rotulo());
            }
        }
        if item.categoria != categoria {
            categoria = item.categoria;
            println!("{categoria}");
        }
        println!("  {:28} {} {}", item.id, item.nome, selo(item, &estados));
    }
    println!("\nDetalhes: ver <id>   Simular preset: simular gamer");
    Ok(())
}

fn cmd_ver(id: &str) -> Result<(), String> {
    let item = catalog::buscar(id).ok_or_else(|| format!("item '{id}' não existe. Rode 'lista'."))?;
    println!("{} ({})", item.nome, item.id);
    println!("Categoria: {} | Risco: {} | Sistema: {}", item.categoria, item.risco.rotulo(), item.sistema.rotulo());
    if item.admin {
        println!("Precisa abrir como administrador.");
    }
    if item.reiniciar {
        println!("Pode precisar reiniciar ou relogar para valer por completo.");
    }
    println!("\nO que faz: {}", item.descricao);
    println!("Ganho honesto: {}", item.ganho);
    println!("Aviso: {}", item.aviso);
    println!("\nSimulação (o que mudaria agora):");
    for linha in engine::simular(item) {
        println!("  {linha}");
    }
    Ok(())
}

fn cmd_status(id: Option<&str>) -> Result<(), String> {
    let itens: Vec<&Item> = match id {
        Some(id) => vec![catalog::buscar(id).ok_or_else(|| format!("item '{id}' não existe"))?],
        None => catalog::CATALOGO.iter().filter(|i| engine::compativel(i)).collect(),
    };
    let estados = engine::aplicados_lote(&itens);
    for item in itens {
        let estado = match estados.get(item.id).copied().unwrap_or(None) {
            Some(true) => "aplicado",
            Some(false) => "não aplicado",
            None => "não dá para detectar (limpeza/ação única)",
        };
        println!("{:24} {}", item.id, estado);
    }
    Ok(())
}

fn resolver_alvo(alvo: &str) -> Result<Vec<&'static Item>, String> {
    if let Some(itens) = catalog::preset(alvo) {
        return Ok(itens.into_iter().filter(|i| engine::compativel(i)).collect());
    }
    match catalog::buscar(alvo) {
        Some(item) => Ok(vec![item]),
        None => Err(format!("'{alvo}' não é item nem preset ({})",
            catalog::PRESETS.iter().map(|p| p.id).collect::<Vec<_>>().join(", "))),
    }
}

fn resolver_alvos(alvos: &[&str]) -> Result<Vec<&'static Item>, String> {
    if alvos.is_empty() {
        return Err("uso: <id|preset> [outro id...]".into());
    }
    let mut itens: Vec<&'static Item> = Vec::new();
    for alvo in alvos.iter().filter(|a| !a.starts_with("--")) {
        for item in resolver_alvo(alvo)? {
            if !itens.iter().any(|i| i.id == item.id) {
                itens.push(item);
            }
        }
    }
    Ok(itens)
}

fn cmd_simular(alvos: &[&str]) -> Result<(), String> {
    let itens = resolver_alvos(alvos)?;
    if itens.is_empty() {
        println!("Nada disso se aplica a este sistema.");
        return Ok(());
    }
    let alvo = alvos.join(" ");
    println!("Simulação de '{alvo}' — nada será alterado:\n");
    for item in itens {
        println!("{} [{}] — ganho: {}", item.nome, item.risco.rotulo(), item.ganho);
        for linha in engine::simular(item) {
            println!("  {linha}");
        }
    }
    println!("\nPara aplicar: aplicar {alvo}");
    Ok(())
}

fn confirmar(pergunta: &str) -> bool {
    print!("{pergunta} [s/N] ");
    let _ = std::io::stdout().flush();
    let mut linha = String::new();
    if std::io::stdin().lock().read_line(&mut linha).is_err() {
        return false;
    }
    matches!(linha.trim().to_lowercase().as_str(), "s" | "sim" | "y" | "yes")
}

fn cmd_aplicar(alvos: &[&str]) -> Result<(), String> {
    let ja_confirmado = alvos.contains(&"--sim");
    let itens = resolver_alvos(alvos)?;
    if itens.is_empty() {
        println!("Nada disso se aplica a este sistema.");
        return Ok(());
    }
    // Item moderado nunca entra em lote silencioso.
    let moderados: Vec<&&Item> = itens.iter().filter(|i| i.risco == Risco::Moderado).collect();
    cmd_simular(alvos)?;
    if !moderados.is_empty() {
        println!("\nAtenção: item(ns) moderado(s) acima. Leia o aviso com 'ver <id>' antes.");
    }
    if itens.iter().any(|i| i.admin) {
        println!("{}", if engine::sistema_atual() == catalog::Sistema::Linux {
            "Algum item pede senha de administrador pelo pkexec, uma vez por item."
        } else {
            "Algum item precisa de administrador; se falhar, abra o terminal como administrador."
        });
    }
    if !ja_confirmado && !confirmar("\nAplicar de verdade? O estado atual vai para o backup.") {
        println!("Cancelado. Nada foi alterado.");
        return Ok(());
    }
    // Ponto de restauração só quando o lote mexe no sistema (item admin):
    // para item só do usuário ele é lento e esbarra no limite do Windows.
    if engine::sistema_atual() == catalog::Sistema::Windows && itens.iter().any(|i| i.admin) {
        match engine::criar_ponto_restauracao() {
            Ok(m) => println!("{m}"),
            Err(e) => println!("Aviso: não criei ponto de restauração ({e}). O backup por item continua valendo."),
        }
    }
    let mut falhas = 0usize;
    for item in itens {
        let mut cb = |ev: engine::Evento| match ev {
            engine::Evento::Comando { programa, args } => {
                println!("  [CMD] {} {}", programa, args.join(" "));
            }
            engine::Evento::Saida { texto, erro } => {
                println!("  [{}] {}", if erro { "ERRO" } else { "OK" }, texto);
            }
            engine::Evento::Linha { texto } => println!("  [OK] {texto}"),
        };
        match engine::aplicar_com_eventos(item, &mut cb) {
            Ok(feito) => {
                println!("\n{}: aplicado", item.nome);
                for linha in feito {
                    println!("  {linha}");
                }
            }
            Err(e) => {
                falhas += 1;
                println!("\n{}: FALHOU — {e}", item.nome);
            }
        }
    }
    println!("\nBackup em {}. Desfazer: desfazer <id>", backup::backup_path().display());
    if falhas > 0 {
        return Err(format!("{falhas} item(ns) falharam; os demais foram aplicados e têm backup"));
    }
    Ok(())
}

fn cmd_desfazer(ids: &[&str]) -> Result<(), String> {
    if ids.is_empty() {
        return Err("uso: desfazer <id> [outro id...]".into());
    }
    let mut falhas = 0usize;
    for id in ids {
        let item = catalog::buscar(id).ok_or_else(|| format!("item '{id}' não existe"))?;
        match engine::desfazer(item) {
            Ok(linhas) => for linha in linhas { println!("{linha}"); },
            Err(e) => { falhas += 1; println!("{id}: FALHOU ao desfazer — {e}"); }
        }
    }
    if falhas > 0 {
        return Err(format!("{falhas} item(ns) não foram desfeitos"));
    }
    Ok(())
}

fn cmd_desfazer_tudo() -> Result<(), String> {
    let store = backup::load();
    if store.is_empty() {
        println!("Nada no backup: nada para desfazer.");
        return Ok(());
    }
    if !confirmar("Desfazer tudo que tem backup?") {
        println!("Cancelado.");
        return Ok(());
    }
    let mut falhas = 0usize;
    for item in catalog::CATALOGO.iter()
        .filter(|i| engine::compativel(i) && engine::tem_backup_em(i, &store))
    {
        match engine::desfazer(item) {
            Ok(feito) => {
                for linha in feito {
                    if !linha.contains("nada a desfazer") && !linha.contains("sem backup") {
                        println!("{}: {linha}", item.id);
                    }
                }
            }
            Err(e) => {
                falhas += 1;
                println!("{}: FALHOU ao desfazer — {e}", item.id);
            }
        }
    }
    println!("Pronto. Itens de inicialização/debloat se desfazem pelos comandos próprios.");
    if falhas > 0 {
        return Err(format!("{falhas} item(ns) não foram desfeitos; o backup deles continua guardado"));
    }
    Ok(())
}

fn cmd_limpeza(aplicar: bool) -> Result<(), String> {
    let id = if engine::sistema_atual() == catalog::Sistema::Windows {
        "limpeza-temporarios"
    } else {
        "linux-limpeza-cache"
    };
    let item = catalog::buscar(id).unwrap();
    for linha in engine::simular(item) {
        println!("Prévia: {linha}");
    }
    if !aplicar {
        println!("Nada apagado. Para apagar: limpeza --aplicar");
        return Ok(());
    }
    if !confirmar("Apagar de verdade? Não tem desfazer.") {
        println!("Cancelado.");
        return Ok(());
    }
    for linha in engine::aplicar(item)? {
        println!("{linha}");
    }
    Ok(())
}

fn cmd_inicializacao(resto: &[&str]) -> Result<(), String> {
    match resto {
        [] => {
            let lista = engine::inicializacao_listar()?;
            if lista.is_empty() {
                println!("Nenhum programa na inicialização do usuário.");
                return Ok(());
            }
            println!("Iniciam com o sistema (maior ganho real de boot é desligar o que não precisa):\n");
            for (nome, detalhe) in lista {
                println!("  {nome}\n    {detalhe}");
            }
            println!("\nDesativar: inicializacao desativar \"<nome>\"");
            Ok(())
        }
        ["desativar", nome] => engine::inicializacao_desativar(nome).map(|m| println!("{m}")),
        ["ativar", nome] => engine::inicializacao_ativar(nome).map(|m| println!("{m}")),
        _ => Err("uso: inicializacao [desativar|ativar <nome>]".into()),
    }
}

fn cmd_debloat(resto: &[&str]) -> Result<(), String> {
    match resto {
        [] => {
            let instalados = engine::debloat_instalados()?;
            if instalados.is_empty() {
                println!("Nenhum app da lista segura de debloat está instalado. PC já limpo nesse ponto.");
                return Ok(());
            }
            println!("Apps pré-instalados removíveis com segurança (remover é moderado: voltar é pela Store):\n");
            for (pacote, nome) in instalados {
                println!("  {pacote:45} {nome}");
            }
            println!("\nRemover um: debloat remover <pacote>");
            Ok(())
        }
        ["remover", pacote] => {
            if !confirmar(&format!("Remover {pacote}? Para voltar, só reinstalando pela Store.")) {
                println!("Cancelado.");
                return Ok(());
            }
            engine::debloat_remover(pacote).map(|m| println!("{m}"))
        }
        _ => Err("uso: debloat [remover <pacote>]".into()),
    }
}

fn cmd_historico() -> Result<(), String> {
    let store = backup::load();
    println!("Backup: {}", backup::backup_path().display());
    if store.is_empty() {
        println!("Vazio: nenhum item aplicado por este programa ainda.");
        return Ok(());
    }
    for (chave, valor) in &store {
        println!("  {chave} = {valor}");
    }
    Ok(())
}

fn cmd_nao_faz() -> Result<(), String> {
    println!("O que o BananaOptimizer propositalmente NÃO faz:\n");
    for (mito, motivo) in catalog::NAO_FAZ {
        println!("  {mito}\n    {motivo}");
    }
    Ok(())
}

fn cmd_instaladores(resto: &[&str]) -> Result<(), String> {
    let aba = aba_pedida(resto)?.unwrap_or_else(|| engine::sistema_atual());
    match aba {
        catalog::Sistema::Windows => {
            println!("Instaladores pós-formatação — aba Windows (winget oficial da Microsoft):\n");
            let mut grupo = "";
            for inst in catalog::INSTALADORES {
                if inst.grupo != grupo {
                    grupo = inst.grupo;
                    println!("{grupo}");
                }
                println!("  {:36} {} — {}{}", inst.id, inst.nome, inst.serve,
                    if inst.pos_formatacao { " [pós-formatação]" } else { "" });
                println!("  {:36} fonte oficial: {}", "", inst.fonte);
            }
            println!("\nInstalar: instalar <id-winget>   (driver: só fabricante/Windows Update, nunca atualizador genérico)");
        }
        catalog::Sistema::Linux => {
            let familia = engine::familia_distro();
            println!("Instaladores pós-formatação — aba Linux (Flatpak/Flathub e distro):");
            if engine::sistema_atual() == catalog::Sistema::Linux {
                println!("Distro detectada: {}\n", familia.rotulo());
            } else {
                println!("(só leitura neste PC Windows)\n");
            }
            println!("Aplicativos Flatpak (Flathub, instalação do usuário sem sudo)");
            let mut grupo = "";
            for inst in catalog::INSTALADORES_LINUX {
                if inst.grupo != grupo {
                    grupo = inst.grupo;
                    println!("{grupo}");
                }
                println!("  {:36} {} — {}{}", inst.id, inst.nome, inst.serve,
                    if inst.pos_formatacao { " [pós-formatação]" } else { "" });
                println!("  {:36} fonte oficial: {}", "", inst.fonte);
            }
            println!("\nPela distro (gerenciador oficial, pede senha pelo pkexec)");
            for pacote in catalog::PACOTES_DISTRO {
                let nome = if engine::sistema_atual() == catalog::Sistema::Linux {
                    engine::pacote_na_familia(pacote, familia)
                        .map(|n| format!("pacote: {n}"))
                        .unwrap_or_else(|| "sem pacote nesta família".into())
                } else {
                    format!("apt {} • dnf {} • pacman {} • zypper {}",
                        pacote.debian.unwrap_or("—"), pacote.fedora.unwrap_or("—"),
                        pacote.arch.unwrap_or("—"), pacote.suse.unwrap_or("—"))
                };
                println!("  {:36} {} — {}{}", pacote.id, pacote.nome, pacote.serve,
                    if pacote.pos_formatacao { " [pós-formatação]" } else { "" });
                println!("  {:36} {} • fonte oficial: {}", "", nome, pacote.fonte);
            }
            println!("\nInstalar: instalar <id>   (driver: kernel e repositório da distro, nunca atualizador genérico)");
        }
    }
    Ok(())
}

fn cmd_instalar(id: &str, ja_confirmado: bool) -> Result<(), String> {
    // O id diz o caminho: winget (Windows), Flatpak ou distro (Linux).
    let (nome, comando): (&str, String) =
        if let Some(inst) = catalog::INSTALADORES.iter().find(|i| i.id == id) {
            if engine::sistema_atual() != catalog::Sistema::Windows {
                return Err(format!(
                    "'{id}' é instalador da aba Windows (winget); neste PC Linux use 'instaladores --linux'"));
            }
            (inst.nome, format!(
                "winget install --id {} -e --silent --accept-package-agreements --accept-source-agreements",
                inst.id))
        } else if let Some(inst) = catalog::INSTALADORES_LINUX.iter().find(|i| i.id == id) {
            if engine::sistema_atual() != catalog::Sistema::Linux {
                return Err(format!(
                    "'{id}' é instalador da aba Linux (Flatpak); neste PC Windows use 'instaladores --windows'"));
            }
            (inst.nome, engine::comando_flatpak_texto(inst.id))
        } else if let Some(pacote) = catalog::PACOTES_DISTRO.iter().find(|p| p.id == id) {
            if engine::sistema_atual() != catalog::Sistema::Linux {
                return Err(format!(
                    "'{id}' é pacote da aba Linux (distro); neste PC Windows use 'instaladores --windows'"));
            }
            (pacote.nome, engine::comando_distro_texto(pacote.id))
        } else {
            return Err(format!("'{id}' não está no catálogo; rode 'instaladores'"));
        };
    println!("{nome}");
    println!("[CMD] {comando}");
    if !ja_confirmado && !confirmar("Instalar de verdade pelo caminho oficial?") {
        println!("Cancelado. Nada foi instalado.");
        return Ok(());
    }
    let mut cb = |ev: engine::Evento| match ev {
        engine::Evento::Comando { programa, args } => println!("[CMD] {} {}", programa, args.join(" ")),
        engine::Evento::Saida { texto, erro } => println!("[{}] {}", if erro { "ERRO" } else { "OK" }, texto),
        engine::Evento::Linha { texto } => println!("[OK] {texto}"),
    };
    let resultado = if catalog::INSTALADORES.iter().any(|i| i.id == id) {
        if !engine::winget_disponivel() {
            return Err("winget não encontrado. Instale o App Installer pela Microsoft Store \
                        (https://apps.microsoft.com/detail/9nblggh4nns1) e tente de novo.".into());
        }
        engine::winget_instalar(id, &mut cb)
    } else if catalog::INSTALADORES_LINUX.iter().any(|i| i.id == id) {
        engine::flatpak_instalar(id, &mut cb)
    } else {
        engine::distro_instalar(id, &mut cb)
    };
    println!("{}", resultado?);
    Ok(())
}

fn menu() -> i32 {
    println!("BananaOptimizer {} — leve, portável, reversível.", env!("CARGO_PKG_VERSION"));
    println!("Sem tweak milagroso: cada item explica o ganho honesto e tem desfazer.\n");
    loop {
        println!("1) Listar otimizações    2) Simular preset gamer   3) Aplicar preset essencial");
        println!("4) Status                5) Inicialização          6) Limpeza (prévia)");
        println!("7) O que ele NÃO faz     8) Ajuda completa         0) Sair");
        print!("> ");
        let _ = std::io::stdout().flush();
        let mut linha = String::new();
        if std::io::stdin().lock().read_line(&mut linha).is_err() {
            return 0;
        }
        let resultado = match linha.trim() {
            "1" => cmd_lista(&[]),
            "2" => cmd_simular(&["gamer"]),
            "3" => cmd_aplicar(&["essencial"]),
            "4" => cmd_status(None),
            "5" => cmd_inicializacao(&[]),
            "6" => cmd_limpeza(false),
            "7" => cmd_nao_faz(),
            "8" => {
                ajuda();
                Ok(())
            }
            "0" | "" => return 0,
            _ => Err("opção inválida".into()),
        };
        if let Err(e) = resultado {
            eprintln!("Erro: {e}");
        }
        println!();
    }
}
