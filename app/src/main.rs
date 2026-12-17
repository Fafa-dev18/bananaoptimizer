use banana_optimizer::catalog::{self, APP_VERSION};
use banana_optimizer::engine::{self, ApplyOptions};
use banana_optimizer::model::format_bytes;
use banana_optimizer::storage;
use banana_optimizer::win;
use banana_optimizer::gui;

fn print_help() {
    println!(
        r#"BananaOptimizer v{APP_VERSION}
Otimizador de Windows gratuito, open source e feito em Rust.

USO:
  BananaOptimizer.exe                         Abre a interface gráfica
  BananaOptimizer.exe --list                  Lista todas as otimizações
  BananaOptimizer.exe --system-info           Mostra informações do sistema
  BananaOptimizer.exe --status                Mostra admin, modo e backups
  BananaOptimizer.exe --dry-run [IDS|default|all]  Simula sem alterar nada
  BananaOptimizer.exe --apply [IDS|default|all] [--no-restore-point]
  BananaOptimizer.exe --revert-all            Restaura todos os backups
  BananaOptimizer.exe --portable              Força o modo portable
  BananaOptimizer.exe --version               Mostra a versão
  BananaOptimizer.exe --help                  Mostra esta ajuda

OPÇÕES:
  IDS pode ser uma lista separada por vírgula: gaming,network,telemetry
  default = otimizações recomendadas | all = todas (inclui debloat)
  --apply exige execução como Administrador.
"#
    );
}

fn print_list() {
    println!("BananaOptimizer v{APP_VERSION} — catálogo de otimizações\n");
    for feature in catalog::features() {
        let tags = [
            if feature.recommended { "recomendado" } else { "" },
            if feature.admin_required { "admin" } else { "usuário" },
            if feature.reversible { "reversível" } else { "não reversível" },
            match feature.risk {
                banana_optimizer::model::Risk::Safe => "seguro",
                banana_optimizer::model::Risk::Advanced => "avançado",
            },
        ]
        .into_iter()
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
        println!("  {:<14} {:<24} [{}]", feature.id, feature.title, tags);
        println!("                 {}", feature.description);
    }
    println!("\nPadrão (recomendadas): {}", catalog::recommended_ids().join(","));
    println!("Todas: {}", catalog::all_ids().join(","));
}

fn print_system_info() {
    let info = win::system_info();
    println!("Sistema : {}", info.os);
    println!("CPU     : {}", info.cpu);
    println!("Memória : {:.1} GB", info.ram_gb);
    println!("Admin   : {}", if info.admin { "sim" } else { "não" });
    println!("Portable: {}", if info.portable { "sim" } else { "não" });
    println!("Dados   : {}", info.data_dir);
}

fn print_status() {
    let info = win::system_info();
    let backups = storage::list_backups();
    println!("BananaOptimizer v{APP_VERSION}");
    println!("Administrador : {}", if info.admin { "sim" } else { "não" });
    println!("Modo          : {}", if info.portable { "portable" } else { "instalado" });
    println!("Pasta de dados: {}", info.data_dir);
    println!("Backups       : {}", backups.len());
    for backup in backups.iter().take(10) {
        println!(
            "  - {}",
            backup.file_name().unwrap_or_default().to_string_lossy()
        );
    }
}

fn target_argument(args: &[String], flag_index: usize) -> String {
    args.get(flag_index + 1)
        .filter(|a| !a.starts_with("--"))
        .cloned()
        .unwrap_or_else(|| "default".to_string())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut no_restore_point = false;
    let mut cli_mode = false;
    let mut portable = false;

    for arg in &args {
        match arg.as_str() {
            "--help" | "-h" | "--version" | "-V" | "--list" | "--system-info" | "--status"
            | "--dry-run" | "--apply" | "--revert-all" => cli_mode = true,
            "--no-restore-point" => no_restore_point = true,
            "--portable" => portable = true,
            _ => {}
        }
    }

    if portable {
        std::env::set_var("BANANA_PORTABLE", "1");
    }

    if cli_mode {
        for (index, arg) in args.iter().enumerate() {
            match arg.as_str() {
                "--help" | "-h" => {
                    print_help();
                    return;
                }
                "--version" | "-V" => {
                    println!("BananaOptimizer v{APP_VERSION}");
                    return;
                }
                "--list" => {
                    print_list();
                    return;
                }
                "--system-info" => {
                    print_system_info();
                    return;
                }
                "--status" => {
                    print_status();
                    return;
                }
                "--dry-run" => {
                    let ids = catalog::selected_ids(&target_argument(&args, index));
                    let report = engine::apply(
                        &ids,
                        ApplyOptions {
                            dry_run: true,
                            create_restore_point: false,
                        },
                        &mut |_| {},
                    );
                    for line in &report.lines {
                        println!("{line}");
                    }
                    if report.errors > 0 {
                        std::process::exit(1);
                    }
                    return;
                }
                "--apply" => {
                    let ids = catalog::selected_ids(&target_argument(&args, index));
                    let report = engine::apply(
                        &ids,
                        ApplyOptions {
                            dry_run: false,
                            create_restore_point: !no_restore_point,
                        },
                        &mut |message| println!(">> {message}"),
                    );
                    for line in &report.lines {
                        println!("{line}");
                    }
                    if report.freed_bytes > 0 {
                        println!("Espaço liberado: {}", format_bytes(report.freed_bytes));
                    }
                    if report.errors > 0 {
                        std::process::exit(1);
                    }
                    return;
                }
                "--revert-all" => {
                    let report = engine::revert_all(&mut |message| println!(">> {message}"));
                    for line in &report.lines {
                        println!("{line}");
                    }
                    if report.errors > 0 {
                        std::process::exit(1);
                    }
                    return;
                }
                _ => {}
            }
        }
    }

    // GUI mode
    gui::run();
}
