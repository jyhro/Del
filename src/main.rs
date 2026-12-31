mod cli;
mod domain;
mod history;
mod output;
mod permanent;
mod trash;

use std::env;
use std::fs;
use std::path::PathBuf;

use cli::Command;
use domain::{Delete, Error, Restore, Summary};
use history::FileHistoryRepository;
use permanent::PermanentDeleter;
use rich_rust::prelude::*;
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

#[cfg(not(target_os = "windows"))]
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
    let console = Console::new();
    let (trash_dir, history_file) = get_trash_and_history();
    let args: Vec<String> = env::args().collect();
    let command = cli::parse_args(&console, &args);
    output::verbose(&console, format!("Comando: {:?}", command));
    output::verbose(&console, format!("Papelera: {}", trash_dir.display()));
    output::verbose(&console, format!("Historial: {}", history_file.display()));

    match command {
        Command::Help => {}
        Command::Version => output::show_version(&console),

        Command::ShowHistory { dry_run, filter } => {
            if !history_file.exists() {
                output::show_no_history(&console);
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
                        output::show_no_history_matches(&console);
                        output::show_history_pruned_warning(&console, list.pruned, dry_run);
                    } else {
                        output::show_history(&console, &list.entries, list.pruned, dry_run);
                    }
                }
                Err(e) => output::error(&console, e.to_string()),
            }
        }

        Command::ClearHistory { dry_run, force, no } => {
            if !history_file.exists() {
                output::show_no_history(&console);
                return;
            }
            if dry_run {
                let mgr = make_mgr(trash_dir, history_file);
                match mgr.preview_clear_history() {
                    Ok(count) => {
                        let mut summary = Summary::new();
                        output::show_dry_run_clear_history(&console, count);
                        summary.record_dry_run();
                        output::show_summary(&console, &summary);
                    }
                    Err(e) => output::error(&console, e.to_string()),
                }
                return;
            }
            let confirmed = if no {
                output::show_no_flag_cancelled(&console);
                Ok(false)
            } else if force {
                output::show_force_confirmation_skipped(&console);
                Ok(true)
            } else {
                output::show_clear_history_warning(&console);
                output::confirm(&console)
            };
            match confirmed {
                Ok(true) => {
                    let mgr = make_mgr(trash_dir, history_file);
                    match mgr.clear_history() {
                        Ok(()) => output::show_history_cleared(&console),
                        Err(e) => output::error(&console, e.to_string()),
                    }
                }
                Ok(false) => {}
                Err(e) => output::error(&console, e.to_string()),
            }
        }

        Command::Restore {
            index,
            dry_run,
            restore_to,
        } => {
            let mgr = make_mgr(trash_dir, history_file);
            if dry_run {
                let preview = match restore_to {
                    Some(ref dir) => mgr.preview_restore_to(index, dir),
                    None => mgr.preview_restore(index),
                };
                match preview {
                    Ok(preview) => {
                        let mut summary = Summary::new();
                        output::show_dry_run_restore(&console, &preview.source, &preview.dest);
                        summary.record_dry_run();
                        output::show_summary(&console, &summary);
                    }
                    Err(Error::NoHistory) => output::show_no_archives(&console),
                    Err(e) => output::error(&console, e.to_string()),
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
                            output::show_restore(&console, dest);
                        }
                        domain::RestoreOutcome::StaleEntryRemoved => {
                            output::warn(&console, "Entrada obsoleta eliminada del historial");
                        }
                    }
                    summary.record_restore(&outcome);
                }
                Err(Error::NoHistory) => output::show_no_archives(&console),
                Err(e) => output::error(&console, e.to_string()),
            }
            output::show_summary(&console, &summary);
        }

        Command::Delete {
            files,
            permanent,
            dry_run,
            force,
            no,
        } => {
            let permanent_deleter = PermanentDeleter::new();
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
                    output::error(&console, format!("'{}' no existe", path.display()));
                    summary.record_fail();
                    continue;
                }

                if dry_run {
                    if permanent {
                        match permanent_deleter.preview_delete(path) {
                            domain::DeletePreview::Permanent { path } => {
                                output::show_dry_run_permanent(&console, &path);
                            }
                            domain::DeletePreview::Trash { source, dest } => {
                                output::show_dry_run_delete(&console, &source, &dest);
                            }
                        }
                    } else {
                        match mgr.preview_delete(path) {
                            Ok(domain::DeletePreview::Trash { source, dest }) => {
                                output::show_dry_run_delete(&console, &source, &dest);
                            }
                            Ok(domain::DeletePreview::Permanent { path }) => {
                                output::show_dry_run_permanent(&console, &path);
                            }
                            Err(e) => {
                                output::error(
                                    &console,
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
                        output::show_no_flag_cancelled(&console);
                        Ok(false)
                    } else if force {
                        output::show_force_confirmation_skipped(&console);
                        Ok(true)
                    } else {
                        output::show_permanent_warning(&console, path);
                        output::confirm(&console)
                    };
                    match confirmed {
                        Ok(true) => match permanent_deleter.delete(path) {
                            Ok(outcome) => {
                                if let Some(ref s) = spinner {
                                    s.clear();
                                }
                                if let domain::DeleteOutcome::Permanent { path } = &outcome {
                                    output::show_permanent_delete(&console, path);
                                }
                                summary.record_delete(&outcome);
                            }
                            Err(e) => {
                                if let Some(ref s) = spinner {
                                    s.clear();
                                }
                                output::error(
                                    &console,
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
                            output::error(&console, e.to_string());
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
                                output::show_delete(&console, dest);
                                if let Some(warning) = history_warning {
                                    output::warn(&console, warning);
                                }
                            }
                            summary.record_delete(&outcome);
                        }
                        Err(e) => {
                            if let Some(ref s) = spinner {
                                s.clear();
                            }
                            output::error(
                                &console,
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

            output::show_summary(&console, &summary);
        }
    }
}
