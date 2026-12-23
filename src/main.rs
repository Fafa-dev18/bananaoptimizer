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
        "lista" | "listar" => cmd_lista(resto.contains(&"--todos")),
        "ver" => resto.first().map(|id| cmd_ver(id)).unwrap_or_else(|| Err("uso: ver <id>".into())),
        "status" => cmd_status(resto.first().copied()),
        "simular" => resto.first().map(|alvo| cmd_simular(alvo)).unwrap_or_else(|| Err("uso: simular <id|preset>".into())),
        "aplicar" => resto.first()
            .map(|alvo| cmd_aplicar(alvo, resto.contains(&"--sim")))
            .unwrap_or_else(|| Err("uso: aplicar <id|preset>".into())),
        "desfazer" => resto.first().map(|id| cmd_desfazer(id)).unwrap_or_else(|| Err("uso: desfazer <id>".into())),
        "desfazer-tudo" => cmd_desfazer_tudo(),
        "limpeza" => cmd_limpeza(resto.contains(&"--aplicar")),
        "inicializacao" => cmd_inicializacao(&resto),
        "debloat" => cmd_debloat(&resto),
        "ponto" => engine::criar_ponto_restauracao().map(|m| println!("{m}")),
        "historico" => cmd_historico(),
        "nao-faz" => cmd_nao_faz(),
        "instaladores" => cmd_instaladores(),
        "instalar" => resto.first().map(|id| cmd_instalar(id, resto.contains(&"--sim")))
            .unwrap_or_else(|| Err("uso: instalar <id-winget>".into())),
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
    println!("  lista [--todos]        otimizações deste sistema (ou de todos)");
    println!("  ver <id>               explicação completa de um item");
    println!("  status [id]            o que já está aplicado");
    println!("  simular <id|preset>    mostra o que mudaria, sem aplicar");
    println!("  aplicar <id|preset>    aplica com confirmação e backup");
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
    println!("  instaladores           programas pós-formatação via winget (Windows)");
    println!("  instalar <id-winget>   instala um programa do catálogo pelo winget");
    let presets: Vec<&str> = catalog::PRESETS.iter().map(|p| p.id).collect();
    println!("\nPresets (núcleo só com itens seguros; extras moderados só na interface, um a um): {}",
        presets.join(", "));
    for def in catalog::PRESETS {
        println!("  {:14} {}", def.id, def.promessa);
    }
    println!("Exemplo: bananaoptimizer simular gamer");
}

fn selo(item: &Item) -> String {
    let estado = match engine::aplicado(item) {
        Some(true) => "aplicado",
        Some(false) => "não aplicado",
        None => "-",
    };
    format!("[{}|{}|{}]", item.risco.rotulo(), item.sistema.rotulo(), estado)
}

fn cmd_lista(todos: bool) -> Result<(), String> {
    let atual = engine::sistema_atual();
    println!("Otimizações{}:\n", if todos { "" } else { " deste sistema" });
    let mut categoria = "";
    for item in catalog::CATALOGO {
        if !todos && item.sistema != atual {
            continue;
        }
        if item.categoria != categoria {
            categoria = item.categoria;
            println!("{categoria}");
        }
        println!("  {:24} {} {}", item.id, item.nome, selo(item));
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
    for item in itens {
        let estado = match engine::aplicado(item) {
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

fn cmd_simular(alvo: &str) -> Result<(), String> {
    let itens = resolver_alvo(alvo)?;
    if itens.is_empty() {
        println!("Nada deste preset se aplica a este sistema.");
        return Ok(());
    }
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

fn cmd_aplicar(alvo: &str, ja_confirmado: bool) -> Result<(), String> {
    let itens = resolver_alvo(alvo)?;
    if itens.is_empty() {
        println!("Nada deste preset se aplica a este sistema.");
        return Ok(());
    }
    // Item moderado nunca entra em lote silencioso.
    let moderados: Vec<&&Item> = itens.iter().filter(|i| i.risco == Risco::Moderado).collect();
    cmd_simular(alvo)?;
    if !moderados.is_empty() {
        println!("\nAtenção: item(ns) moderado(s) acima. Leia o aviso com 'ver <id>' antes.");
    }
    if itens.iter().any(|i| i.admin) {
        println!("Algum item precisa de administrador; se falhar, abra o terminal como administrador.");
    }
    if !ja_confirmado && !confirmar("\nAplicar de verdade? O estado atual vai para o backup.") {
        println!("Cancelado. Nada foi alterado.");
        return Ok(());
    }
    // Ponto de restauração antes de mexer no Windows (best-effort honesto).
    if engine::sistema_atual() == catalog::Sistema::Windows {
        match engine::criar_ponto_restauracao() {
            Ok(m) => println!("{m}"),
            Err(e) => println!("Aviso: não criei ponto de restauração ({e}). O backup por item continua valendo."),
        }
    }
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
            Err(e) => println!("\n{}: FALHOU — {e}", item.nome),
        }
    }
    println!("\nBackup em {}. Desfazer: desfazer <id>", backup::backup_path().display());
    Ok(())
}

fn cmd_desfazer(id: &str) -> Result<(), String> {
    let item = catalog::buscar(id).ok_or_else(|| format!("item '{id}' não existe"))?;
    for linha in engine::desfazer(item)? {
        println!("{linha}");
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
    for item in catalog::CATALOGO.iter()
        .filter(|i| engine::compativel(i) && engine::tem_backup(i))
    {
        if let Ok(feito) = engine::desfazer(item) {
            for linha in feito {
                if !linha.contains("nada a desfazer") && !linha.contains("sem backup") {
                    println!("{}: {linha}", item.id);
                }
            }
        }
    }
    println!("Pronto. Itens de inicialização/debloat se desfazem pelos comandos próprios.");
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

fn cmd_instaladores() -> Result<(), String> {
    println!("Instaladores pós-formatação (winget oficial da Microsoft; Windows):\n");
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
    Ok(())
}

fn cmd_instalar(id: &str, ja_confirmado: bool) -> Result<(), String> {
    let inst = catalog::INSTALADORES.iter().find(|i| i.id == id)
        .ok_or_else(|| format!("'{id}' não está no catálogo; rode 'instaladores'"))?;
    if !engine::winget_disponivel() {
        return Err("winget não encontrado. Instale o App Installer pela Microsoft Store                     (https://apps.microsoft.com/detail/9nblggh4nns1) e tente de novo.".into());
    }
    println!("{} — {}", inst.nome, inst.serve);
    println!("[CMD] winget install --id {} -e --silent --accept-package-agreements --accept-source-agreements", inst.id);
    if !ja_confirmado && !confirmar("Instalar de verdade pelo winget?") {
        println!("Cancelado. Nada foi instalado.");
        return Ok(());
    }
    let mut cb = |ev: engine::Evento| match ev {
        engine::Evento::Comando { programa, args } => println!("[CMD] {} {}", programa, args.join(" ")),
        engine::Evento::Saida { texto, erro } => println!("[{}] {}", if erro { "ERRO" } else { "OK" }, texto),
        engine::Evento::Linha { texto } => println!("[OK] {texto}"),
    };
    println!("{}", engine::winget_instalar(id, &mut cb)?);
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
            "1" => cmd_lista(false),
            "2" => cmd_simular("gamer"),
            "3" => cmd_aplicar("essencial", false),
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
