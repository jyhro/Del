mod backup;
mod cli;
mod domain;
mod history;
mod i18n;
mod output;
mod permanent;
mod trash;

use std::env;
use std::fs;
use std::io::IsTerminal;
use std::path::PathBuf;

use cli::Command;
use domain::{Delete, Error, HistoryRepository, Restore, Summary};
use history::FileHistoryRepository;
use permanent::PermanentDeleter;
use trash::TrashManager;

fn env_path(name: &str, error: &str) -> PathBuf {
    env::var_os(name).map(PathBuf::from).expect(error)
}

#[cfg(target_os = "windows")]
fn get_trash_and_history() -> (PathBuf, PathBuf) {
    let local = env_path("USERPROFILE", "No se pudo obtener USERPROFILE")
        .join("AppData")
        .join("Local");
    let trash = local.join("Temp").join("Trash");
    let history = local.join("del_history");
    (trash, history)
}

#[cfg(target_os = "macos")]
fn get_trash_and_history() -> (PathBuf, PathBuf) {
    let home = env_path("HOME", "No se pudo obtener el directorio home");
    let trash = home.join(".Trash");
    let history = home.join(".local/share/del_history");
    (trash, history)
}

#[cfg(target_os = "linux")]
fn get_trash_and_history() -> (PathBuf, PathBuf) {
    let home = env_path("HOME", "No se pudo obtener el directorio home");
    let data_home = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"));
    let trash = data_home.join("Trash").join("files");
    let history = data_home.join("del_history");
    (trash, history)
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "linux"))))]
fn get_trash_and_history() -> (PathBuf, PathBuf) {
    let home = env_path("HOME", "No se pudo obtener el directorio home");
    let trash = home.join(".local/share/Trash");
    let history = home.join(".local/share/del_history");
    (trash, history)
}

fn make_mgr(trash_dir: PathBuf, history_file: PathBuf) -> TrashManager {
    let repo = Box::new(FileHistoryRepository::new(history_file));
    TrashManager::new(trash_dir, repo)
}

fn main() {
    let mut out = output::Output::new(output::Verbosity::Normal);
    let (trash_dir, history_file) = get_trash_and_history();
    let last_choice_file = history_file.with_file_name("del_last_choice");
    let args: Vec<String> = env::args().collect();
    let command = cli::parse_args(&mut out, &args);
    output::verbose(&out, format!("Comando: {:?}", command));
    output::verbose(&out, format!("Papelera: {}", trash_dir.display()));
    output::verbose(&out, format!("Historial: {}", history_file.display()));

    match command {
        Command::Help => {}
        Command::Version => output::show_version(&out),

        Command::ShowHistory { dry_run, filter } => {
            if !history_file.exists() {
                output::show_no_history(&out);
                return;
            }
            let mgr = make_mgr(trash_dir, history_file);
            let result = if filter.is_active() {
                if dry_run {
                    mgr.preview_history_filtered(&filter)
                } else {
                    mgr.list_history_filtered(&filter)
                }
            } else if dry_run {
                mgr.preview_history()
                    .map(|(entries, pruned)| domain::HistoryList::unfiltered(entries, pruned))
            } else {
                mgr.list_history()
                    .map(|(entries, pruned)| domain::HistoryList::unfiltered(entries, pruned))
            };
            match result {
                Ok(list) => {
                    if filter.is_active() && list.entries.is_empty() && list.total_count > 0 {
                        output::show_no_history_matches(&out);
                        output::show_history_pruned_warning(&out, list.pruned, dry_run);
                    } else {
                        output::show_history(
                            &out,
                            &list.entries,
                            &list.indices,
                            list.pruned,
                            dry_run,
                        );
                    }
                }
                Err(e) => output::error(&out, e.to_string()),
            }
        }

        Command::ClearHistory { dry_run, force, no } => {
            if !history_file.exists() {
                output::show_no_history(&out);
                return;
            }
            if dry_run {
                let mgr = make_mgr(trash_dir, history_file);
                match mgr.preview_clear_history() {
                    Ok(count) => {
                        let mut summary = Summary::new();
                        output::show_dry_run_clear_history(&out, count);
                        summary.record_dry_run();
                        output::show_summary(&out, &summary);
                    }
                    Err(e) => output::error(&out, e.to_string()),
                }
                return;
            }
            let confirmed = if no {
                output::show_no_flag_cancelled(&out);
                Ok(false)
            } else if force {
                output::show_force_confirmation_skipped(&out);
                Ok(true)
            } else {
                let last = output::read_last_choice(&last_choice_file);
                output::show_clear_history_warning(&out, last);
                let result = output::confirm(&out);
                if let Ok(choice) = result {
                    output::write_last_choice(&last_choice_file, choice);
                }
                result
            };
            match confirmed {
                Ok(true) => {
                    let mgr = make_mgr(trash_dir, history_file);
                    match mgr.clear_history() {
                        Ok(()) => output::show_history_cleared(&out),
                        Err(e) => output::error(&out, e.to_string()),
                    }
                }
                Ok(false) => {}
                Err(e) => output::error(&out, e.to_string()),
            }
        }

        Command::Restore {
            index,
            dry_run,
            restore_to,
            from_undo,
        } => {
            let mgr = make_mgr(trash_dir, history_file);
            let mut index = index;
            if index.is_none() && !from_undo && std::io::stdin().is_terminal() {
                match mgr.list_history() {
                    Ok((entries, _)) if !entries.is_empty() => {
                        match output::prompt_restore_selector(&out, &entries) {
                            Ok(Some(selected)) => index = Some(selected),
                            Ok(None) => {
                                let mut summary = Summary::new();
                                summary.record_cancel();
                                output::show_summary(&out, &summary);
                                return;
                            }
                            Err(e) => {
                                output::error(&out, e.to_string());
                                return;
                            }
                        }
                    }
                    Ok(_) => {
                        output::show_no_archives(&out);
                        return;
                    }
                    Err(e) => {
                        output::error(&out, e.to_string());
                        return;
                    }
                }
            }
            if dry_run {
                let preview = match restore_to {
                    Some(ref dir) => mgr.preview_restore_to(index, dir),
                    None => mgr.preview_restore(index),
                };
                match preview {
                    Ok(preview) => {
                        let mut summary = Summary::new();
                        output::show_dry_run_restore(&out, &preview.source, &preview.dest);
                        summary.record_dry_run();
                        output::show_summary(&out, &summary);
                    }
                    Err(Error::NoHistory) => output::show_no_archives(&out),
                    Err(e) => output::error(&out, e.to_string()),
                }
                return;
            }
            let result = match restore_to {
                Some(ref dir) => mgr.restore_to(index, dir),
                None => {
                    if let Some(idx) = index {
                        mgr.restore_by_index(idx)
                    } else {
                        mgr.restore()
                    }
                }
            };
            let mut summary = Summary::new();
            match result {
                Ok(outcome) => {
                    match &outcome {
                        domain::RestoreOutcome::Restored { dest } => {
                            output::show_restore(&out, dest);
                        }
                        domain::RestoreOutcome::StaleEntryRemoved => {
                            output::warn(&out, "Entrada obsoleta eliminada del historial");
                        }
                    }
                    summary.record_restore(&outcome);
                }
                Err(Error::NoHistory) => output::show_no_archives(&out),
                Err(e) => output::error(&out, e.to_string()),
            }
            output::show_summary(&out, &summary);
        }

        Command::Stats => {
            let mgr = make_mgr(trash_dir, history_file);
            match mgr.preview_history() {
                Ok((entries, _)) => {
                    let stats = domain::compute_stats(&entries);
                    output::show_stats(&out, &stats);
                }
                Err(e) => output::error(&out, e.to_string()),
            }
        }

        Command::ExportHistory { format } => {
            let repo = FileHistoryRepository::new(history_file);
            match repo.read_all() {
                Ok(entries) => {
                    let content = if format == "json" {
                        backup::export_json(&entries)
                    } else {
                        backup::export_csv(&entries)
                    };
                    output::print_export(&out, &content);
                }
                Err(e) => output::error(&out, e.to_string()),
            }
        }

        Command::ImportHistory { file } => {
            let content = match fs::read_to_string(&file) {
                Ok(content) => content,
                Err(e) => {
                    output::error(&out, format!("No se pudo leer '{}': {}", file.display(), e));
                    return;
                }
            };
            let imported = match backup::parse_auto(&content) {
                Ok(entries) => entries,
                Err(e) => {
                    output::error(&out, e.to_string());
                    return;
                }
            };
            let repo = FileHistoryRepository::new(history_file);
            let result = (|| -> Result<usize, Error> {
                let mut existing = repo.read_all()?;
                let count = imported.len();
                existing.extend(imported);
                repo.replace_all(&existing)?;
                Ok(count)
            })();
            match result {
                Ok(count) => output::show_imported(&out, count),
                Err(e) => output::error(&out, e.to_string()),
            }
        }

        Command::Delete {
            files,
            permanent,
            dry_run,
            force,
            no,
            exclude: _,
            max_trash_size,
            verify,
        } => {
            let permanent_deleter = PermanentDeleter::with_verify(verify);
            let mgr = make_mgr(trash_dir, history_file);
            let show_spinner = !dry_run && !permanent && files.len() > 1;
            let mut spinner = if show_spinner {
                Some(output::Spinner::new())
            } else {
                None
            };
            let mut summary = Summary::new();

            for (i, path) in files.iter().enumerate() {
                if let Some(ref mut s) = spinner {
                    s.tick(i + 1, files.len(), path);
                }

                if fs::symlink_metadata(path).is_err() {
                    if let Some(ref s) = spinner {
                        s.clear();
                    }
                    output::error(&out, format!("'{}' no existe", path.display()));
                    summary.record_fail();
                    continue;
                }

                if dry_run {
                    if permanent {
                        match permanent_deleter.preview_delete(path) {
                            domain::DeletePreview::Permanent { path } => {
                                output::show_dry_run_permanent(&out, &path);
                            }
                            domain::DeletePreview::Trash { source, dest } => {
                                output::show_dry_run_delete(&out, &source, &dest);
                            }
                        }
                    } else {
                        match mgr.preview_delete(path) {
                            Ok(domain::DeletePreview::Trash { source, dest }) => {
                                output::show_dry_run_delete(&out, &source, &dest);
                            }
                            Ok(domain::DeletePreview::Permanent { path }) => {
                                output::show_dry_run_permanent(&out, &path);
                            }
                            Err(e) => {
                                output::error(
                                    &out,
                                    format!(
                                        "Error al simular envío a la papelera '{}': {}",
                                        path.display(),
                                        e
                                    ),
                                );
                                summary.record_fail();
                                continue;
                            }
                        }
                    }
                    summary.record_dry_run();
                    continue;
                }

                if permanent {
                    if let Some(ref s) = spinner {
                        s.clear();
                    }
                    let confirmed = if no {
                        output::show_no_flag_cancelled(&out);
                        Ok(false)
                    } else if force {
                        output::show_force_confirmation_skipped(&out);
                        Ok(true)
                    } else {
                        let last = output::read_last_choice(&last_choice_file);
                        output::show_permanent_warning(&out, path, last);
                        let result = output::confirm(&out);
                        if let Ok(choice) = result {
                            output::write_last_choice(&last_choice_file, choice);
                        }
                        result
                    };
                    match confirmed {
                        Ok(true) => match permanent_deleter.delete(path) {
                            Ok(outcome) => {
                                if let Some(ref s) = spinner {
                                    s.clear();
                                }
                                if let domain::DeleteOutcome::Permanent { path } = &outcome {
                                    output::show_permanent_delete(&out, path);
                                }
                                summary.record_delete(&outcome);
                            }
                            Err(e) => {
                                if let Some(ref s) = spinner {
                                    s.clear();
                                }
                                output::error(
                                    &out,
                                    format!("Error al eliminar '{}': {}", path.display(), e),
                                );
                                summary.record_fail();
                            }
                        },
                        Ok(false) => {
                            summary.record_cancel();
                        }
                        Err(e) => {
                            if let Some(ref s) = spinner {
                                s.clear();
                            }
                            output::error(&out, e.to_string());
                            summary.record_fail();
                        }
                    }
                } else {
                    match mgr.delete(path) {
                        Ok(outcome) => {
                            if let Some(ref s) = spinner {
                                s.clear();
                            }
                            if let domain::DeleteOutcome::Trash {
                                dest,
                                history_warning,
                            } = &outcome
                            {
                                output::show_delete(&out, dest);
                                if let Some(warning) = history_warning {
                                    output::warn(&out, warning);
                                }
                            }
                            summary.record_delete(&outcome);
                        }
                        Err(e) => {
                            if let Some(ref s) = spinner {
                                s.clear();
                            }
                            output::error(
                                &out,
                                format!("Error al mover a la papelera '{}': {}", path.display(), e),
                            );
                            summary.record_fail();
                        }
                    }
                }
            }

            if let Some(s) = spinner {
                s.finish();
            }

            if let Some(limit) = max_trash_size {
                let purge = if dry_run {
                    mgr.preview_purge_to_limit(limit)
                        .map(|outcome| output::show_dry_run_purge(&out, &outcome))
                        .map_err(|e| output::error(&out, e.to_string()))
                } else {
                    mgr.purge_to_limit(limit)
                        .map(|outcome| output::show_purge(&out, &outcome))
                        .map_err(|e| output::error(&out, e.to_string()))
                };
                let _ = purge;
            }

            output::show_summary(&out, &summary);
        }
    }
}
