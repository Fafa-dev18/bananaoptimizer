use crate::catalog::{self, APP_VERSION};
use crate::model::*;
use crate::storage;
use crate::win;
use std::collections::HashSet;

pub const BACKUP_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug)]
pub struct ApplyOptions {
    pub dry_run: bool,
    pub create_restore_point: bool,
}

impl Default for ApplyOptions {
    fn default() -> Self {
        Self {
            dry_run: false,
            create_restore_point: true,
        }
    }
}

#[derive(Clone, Debug)]
struct ExpandedFeature {
    feature: Feature,
    registry: Vec<RegOp>,
    services: Vec<String>,
    actions: Vec<Action>,
}

fn nagle_ops() -> Vec<RegOp> {
    let base = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces";
    let mut ops = Vec::new();
    for guid in win::enum_subkeys(RegHive::Hklm, base) {
        let path = format!(r"{base}\{guid}");
        for (name, value) in [
            ("TcpAckFrequency", 1u32),
            ("TCPNoDelay", 1u32),
            ("TcpDelAckTicks", 0u32),
        ] {
            ops.push(RegOp {
                hive: RegHive::Hklm,
                path: path.clone(),
                name: name.to_string(),
                data: RegData::Dword(value),
            });
        }
    }
    ops
}

fn expand(feature: &Feature) -> ExpandedFeature {
    let mut registry = feature.registry.clone();
    for action in &feature.actions {
        if *action == Action::DisableNagle {
            registry.extend(nagle_ops());
        }
    }
    ExpandedFeature {
        feature: feature.clone(),
        registry,
        services: feature.services.iter().map(|s| s.to_string()).collect(),
        actions: feature.actions.clone(),
    }
}

fn describe_action(action: Action) -> &'static str {
    match action {
        Action::DisableNagle => "Desativar Nagle nas interfaces de rede",
        Action::CleanupTemp => "Limpar arquivos temporários, D3DSCache e CrashDumps",
        Action::DebloatApps => "Remover 19 apps opcionais via PowerShell",
    }
}

fn log(lines: &mut Vec<String>, message: impl Into<String>) {
    lines.push(message.into());
}

pub fn apply(
    selected_ids: &[String],
    options: ApplyOptions,
    progress: &mut dyn FnMut(&str),
) -> ApplyReport {
    let mut report = ApplyReport {
        dry_run: options.dry_run,
        ..Default::default()
    };

    let (features, unknown) = catalog::find_features(selected_ids);
    for id in &unknown {
        report.errors += 1;
        log(
            &mut report.lines,
            format!("Otimização desconhecida: '{id}'. Use --list para ver os IDs."),
        );
    }
    if features.is_empty() {
        log(&mut report.lines, "Nenhuma otimização válida foi selecionada.");
        return report;
    }

    let needs_admin = features.iter().any(|f| f.admin_required);
    if needs_admin && !options.dry_run && !win::is_admin() {
        report.errors += 1;
        log(
            &mut report.lines,
            "ERRO: esta seleção modifica chaves do sistema e serviços. Execute o BananaOptimizer como administrador.",
        );
        storage::append_log(&report.lines);
        return report;
    }

    let expanded: Vec<ExpandedFeature> = features.iter().map(expand).collect();

    if options.dry_run {
        log(
            &mut report.lines,
            format!("SIMULAÇÃO — BananaOptimizer v{APP_VERSION} — nenhuma alteração será feita."),
        );
        for item in &expanded {
            log(
                &mut report.lines,
                format!("\n[{}] {} ({})", item.feature.id, item.feature.title, item.feature.category),
            );
            for op in &item.registry {
                log(
                    &mut report.lines,
                    format!("  registro: {} = {}", op.full_path(), op.data.describe()),
                );
            }
            for service in &item.services {
                log(
                    &mut report.lines,
                    format!("  serviço: desativar '{service}' (se existir)"),
                );
            }
            for action in &item.actions {
                log(
                    &mut report.lines,
                    format!("  ação: {}", describe_action(*action)),
                );
            }
        }
        log(&mut report.lines, "\nSimulação concluída. Nada foi alterado.");
        return report;
    }

    log(
        &mut report.lines,
        format!(
            "BananaOptimizer v{APP_VERSION} — início da otimização ({})",
            storage::now_readable()
        ),
    );
    log(
        &mut report.lines,
        format!(
            "Modo: {} | Dados: {}",
            if storage::is_portable() { "portable" } else { "instalado" },
            storage::data_dir().display()
        ),
    );

    if options.create_restore_point {
        progress("Criando ponto de restauração do sistema...");
        let created = win::create_restore_point();
        report.restore_point = Some(created);
        if created {
            log(&mut report.lines, "Ponto de restauração do Windows criado.");
        } else {
            log(
                &mut report.lines,
                "Aviso: não foi possível criar ponto de restauração (Proteção do Sistema desativada?). O backup interno será usado.",
            );
        }
    }

    // Collect backups before changing anything.
    let mut reg_backups: Vec<RegistryBackup> = Vec::new();
    let mut seen_reg: HashSet<String> = HashSet::new();
    let mut service_backups: Vec<ServiceBackup> = Vec::new();
    let mut seen_services: HashSet<String> = HashSet::new();

    for item in &expanded {
        for op in &item.registry {
            if seen_reg.insert(op.key_id()) {
                reg_backups.push(win::backup_reg(op));
            }
        }
        for service in &item.services {
            if seen_services.insert(service.to_lowercase()) {
                service_backups.push(win::backup_service(service));
            }
        }
    }

    if !reg_backups.is_empty() || !service_backups.is_empty() {
        let backup = BackupFile {
            version: BACKUP_VERSION,
            created_at: storage::now_readable(),
            app_version: APP_VERSION.to_string(),
            registry: reg_backups,
            services: service_backups,
            notes: expanded
                .iter()
                .map(|i| format!("{}: {}", i.feature.id, i.feature.title))
                .collect(),
        };
        match storage::save_backup(&backup) {
            Ok(path) => {
                report.backup_file = Some(path.to_string_lossy().to_string());
                log(
                    &mut report.lines,
                    format!("Backup criado: {}", path.display()),
                );
            }
            Err(error) => {
                report.errors += 1;
                log(
                    &mut report.lines,
                    format!("ERRO: não foi possível salvar o backup ({error}). Nada foi alterado."),
                );
                storage::append_log(&report.lines);
                return report;
            }
        }
    }

    for item in &expanded {
        progress(&format!("Aplicando: {}", item.feature.title));
        log(
            &mut report.lines,
            format!("\nAplicando: {} ({})", item.feature.title, item.feature.category),
        );

        for op in &item.registry {
            match win::write_reg(op) {
                Ok(_) => {
                    report.changed_registry += 1;
                }
                Err(error) => {
                    report.errors += 1;
                    log(&mut report.lines, format!("  ERRO: {error}"));
                }
            }
        }

        for service in &item.services {
            match win::disable_service(service) {
                Ok(true) => {
                    report.changed_services += 1;
                    log(&mut report.lines, format!("  serviço desativado: {service}"));
                }
                Ok(false) => {
                    log(
                        &mut report.lines,
                        format!("  serviço não encontrado, ignorado: {service}"),
                    );
                }
                Err(error) => {
                    report.errors += 1;
                    log(&mut report.lines, format!("  ERRO no serviço {service}: {error}"));
                }
            }
        }

        for action in &item.actions {
            match action {
                Action::DisableNagle => {
                    let count = item
                        .registry
                        .iter()
                        .filter(|op| op.path.contains("Tcpip\\Parameters\\Interfaces"))
                        .count()
                        / 3;
                    log(
                        &mut report.lines,
                        format!("  Nagle desativado em {count} interface(s) de rede."),
                    );
                }
                Action::CleanupTemp => {
                    progress("Limpando arquivos temporários...");
                    let (bytes, files) = win::cleanup_temp();
                    report.freed_bytes += bytes;
                    report.removed_files += files;
                    log(
                        &mut report.lines,
                        format!(
                            "  limpeza: {} arquivo(s) removido(s), {} liberados.",
                            files,
                            format_bytes(bytes)
                        ),
                    );
                }
                Action::DebloatApps => {
                    progress("Debloat: removendo apps pré-instalados (pode demorar)...");
                    match win::debloat_apps() {
                        Ok(count) => {
                            report.removed_apps += count;
                            log(
                                &mut report.lines,
                                format!("  debloat: {count} pacote(s) removido(s) do usuário atual."),
                            );
                        }
                        Err(error) => {
                            report.errors += 1;
                            log(&mut report.lines, format!("  ERRO no debloat: {error}"));
                        }
                    }
                }
            }
        }
    }

    log(
        &mut report.lines,
        format!(
            "\nResumo: {} valor(es) de registro alterado(s), {} serviço(s) desativado(s), {} liberado(s), {} app(s) removido(s), {} erro(s).",
            report.changed_registry,
            report.changed_services,
            format_bytes(report.freed_bytes),
            report.removed_apps,
            report.errors
        ),
    );
    if report.backup_file.is_some() {
        log(
            &mut report.lines,
            "Você pode reverter tudo pelo botão 'Reverter tudo' ou pelo comando --revert-all.",
        );
    }
    log(
        &mut report.lines,
        "Reinicie o computador para aplicar todas as alterações (especialmente rede e serviços).",
    );

    storage::append_log(&report.lines);
    progress("Concluído.");
    report
}

pub fn revert_all(progress: &mut dyn FnMut(&str)) -> RevertReport {
    let mut report = RevertReport::default();
    let files = storage::list_backups();

    if files.is_empty() {
        log(&mut report.lines, "Nenhum backup encontrado. Nada a reverter.");
        return report;
    }

    if !win::is_admin() {
        report.errors += 1;
        log(
            &mut report.lines,
            "ERRO: reverter alterações do sistema requer privilégios de administrador.",
        );
        storage::append_log(&report.lines);
        return report;
    }

    log(
        &mut report.lines,
        format!(
            "BananaOptimizer — reversão iniciada em {} ({} backup(s))",
            storage::now_readable(),
            files.len()
        ),
    );

    for path in files {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string());
        progress(&format!("Restaurando {name}..."));

        let backup = match storage::load_backup(&path) {
            Ok(backup) => backup,
            Err(error) => {
                report.errors += 1;
                report.failed_files += 1;
                log(
                    &mut report.lines,
                    format!("ERRO ao ler {name}: {error} (arquivo mantido)"),
                );
                continue;
            }
        };

        let mut file_errors = 0usize;
        log(&mut report.lines, format!("\nRestaurando {name}"));

        for registry in backup.registry.iter().rev() {
            match win::restore_registry_backup(registry) {
                Ok(_) => {
                    report.restored_registry += 1;
                }
                Err(error) => {
                    file_errors += 1;
                    report.errors += 1;
                    log(&mut report.lines, format!("  ERRO: {error}"));
                }
            }
        }

        for service in backup.services.iter().rev() {
            match win::restore_service(service) {
                Ok(_) => {
                    if service.existed {
                        report.restored_services += 1;
                        log(
                            &mut report.lines,
                            format!(
                                "  serviço restaurado: {} (start={})",
                                service.name,
                                service.start.unwrap_or(0)
                            ),
                        );
                    }
                }
                Err(error) => {
                    file_errors += 1;
                    report.errors += 1;
                    log(&mut report.lines, format!("  ERRO no serviço {}: {error}", service.name));
                }
            }
        }

        if file_errors == 0 {
            match storage::remove_backup(&path) {
                Ok(_) => log(&mut report.lines, format!("  backup {name} restaurado e removido.")),
                Err(error) => {
                    report.errors += 1;
                    log(
                        &mut report.lines,
                        format!("  aviso: não foi possível remover {name}: {error}"),
                    );
                }
            }
        } else {
            report.failed_files += 1;
            log(
                &mut report.lines,
                format!("  backup {name} mantido porque houve {file_errors} erro(s)."),
            );
        }
    }

    log(
        &mut report.lines,
        format!(
            "\nResumo da reversão: {} valor(es) de registro restaurado(s), {} serviço(s) restaurado(s), {} erro(s).",
            report.restored_registry, report.restored_services, report.errors
        ),
    );
    log(
        &mut report.lines,
        "Reinicie o computador para concluir a restauração dos serviços.",
    );
    storage::append_log(&report.lines);
    progress("Reversão concluída.");
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dry_run_selection_reports_operations_without_side_effects() {
        let ids = vec!["gaming".to_string(), "network".to_string()];
        let mut messages = Vec::new();
        let report = apply(
            &ids,
            ApplyOptions {
                dry_run: true,
                create_restore_point: false,
            },
            &mut |m| messages.push(m.to_string()),
        );
        assert!(report.dry_run);
        assert_eq!(report.errors, 0);
        assert!(report.backup_file.is_none());
        assert!(report.lines.iter().any(|l| l.contains("SIMULAÇÃO")));
        assert!(report.lines.iter().any(|l| l.contains("Win32PrioritySeparation")));
        assert!(report.lines.iter().any(|l| l.contains("Nagle")) || report.lines.iter().any(|l| l.contains("TcpAckFrequency")));
    }

    #[test]
    fn empty_selection_is_handled() {
        let report = apply(&[], ApplyOptions { dry_run: true, create_restore_point: false }, &mut |_| {});
        assert!(report.errors == 0 || report.errors == 1);
    }

    #[test]
    fn unknown_ids_produce_errors() {
        let ids = vec!["inexistente".to_string()];
        let report = apply(&ids, ApplyOptions { dry_run: true, create_restore_point: false }, &mut |_| {});
        assert_eq!(report.errors, 1);
    }
}
