//! Parseo de argumentos y definicion de comandos.

use std::path::PathBuf;

use crate::domain::HistoryFilter;
use crate::output;
use rich_rust::prelude::*;

/// Acciones disponibles desde la CLI.
#[derive(Debug, PartialEq)]
pub enum Command {
    Delete {
        files: Vec<PathBuf>,
        permanent: bool,
        dry_run: bool,
        force: bool,
        no: bool,
    },
    Restore {
        index: Option<usize>,
        dry_run: bool,
        restore_to: Option<PathBuf>,
    },
    ShowHistory {
        dry_run: bool,
        filter: HistoryFilter,
    },
    ClearHistory {
        dry_run: bool,
        force: bool,
        no: bool,
    },
    Help,
    Version,
}

/// Convierte los argumentos en un comando ejecutable.
pub fn parse_args(console: &Console, args: &[String]) -> Command {
    if args.len() < 2 {
        output::print_usage(console);
        return Command::Help;
    }

    let mut permanent = false;
    let mut restore = false;
    let mut restore_index: Option<usize> = None;
    let mut show_history = false;
    let mut clear_history = false;
    let mut dry_run = false;
    let mut force = false;
    let mut no = false;
    let mut verbose = false;
    let mut quiet = false;
    let mut restore_to: Option<PathBuf> = None;
    let mut history_filter = HistoryFilter::default();
    let mut arg_error = false;
    let mut help = false;
    let mut version = false;
    let mut files: Vec<PathBuf> = Vec::new();

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-p" | "--permanent" => permanent = true,
            "-r" | "--restore" => {
                restore = true;
                if i + 1 < args.len() {
                    if let Ok(n) = args[i + 1].parse::<usize>() {
                        if n == 0 {
                            output::error(console, "El índice de restauración debe ser 1 o mayor");
                            arg_error = true;
                        } else {
                            restore_index = Some(n - 1);
                        }
                        i += 1;
                    } else if !args[i + 1].starts_with('-') {
                        output::warn(
                            console,
                            format!(
                                "'{}' no es un índice válido, se restaurará el último",
                                args[i + 1]
                            ),
                        );
                        i += 1;
                    }
                }
            }
            "--history" => show_history = true,
            "--clear-history" => clear_history = true,
            "--dry-run" => dry_run = true,
            "--force" | "--yes" => force = true,
            "--no" => no = true,
            "--verbose" => verbose = true,
            "--quiet" => quiet = true,
            "--restore-to" => {
                if let Some(value) = next_value(args, i) {
                    restore_to = Some(PathBuf::from(value));
                    i += 1;
                } else {
                    output::error(console, "--restore-to requiere una carpeta de destino");
                    arg_error = true;
                }
            }
            "--date" => {
                if let Some(value) = next_value(args, i) {
                    match normalize_history_date(value) {
                        Some(date) => history_filter.date = Some(date),
                        None => {
                            output::error(
                                console,
                                "Fecha inválida para --date, use YYYY-MM-DD o YYYYMMDD",
                            );
                            arg_error = true;
                        }
                    }
                    i += 1;
                } else {
                    output::error(console, "--date requiere una fecha");
                    arg_error = true;
                }
            }
            "--name" => {
                if let Some(value) = next_value(args, i) {
                    history_filter.name = Some(value.to_string());
                    i += 1;
                } else {
                    output::error(console, "--name requiere un texto de búsqueda");
                    arg_error = true;
                }
            }
            "--ext" | "--extension" => {
                if let Some(value) = next_value(args, i) {
                    let extension = value.trim().trim_start_matches('.');
                    if extension.is_empty() {
                        output::error(console, "--ext requiere una extensión válida");
                        arg_error = true;
                    } else {
                        history_filter.extension = Some(extension.to_lowercase());
                    }
                    i += 1;
                } else {
                    output::error(console, "--ext requiere una extensión");
                    arg_error = true;
                }
            }
            "--min-size" => {
                if let Some(value) = next_value(args, i) {
                    match parse_size_filter(value) {
                        Some(size) => history_filter.min_size = Some(size),
                        None => {
                            output::error(
                                console,
                                "Tamaño inválido para --min-size, use valores como 10KB, 2MB o 1GB",
                            );
                            arg_error = true;
                        }
                    }
                    i += 1;
                } else {
                    output::error(console, "--min-size requiere un tamaño");
                    arg_error = true;
                }
            }
            "--max-size" => {
                if let Some(value) = next_value(args, i) {
                    match parse_size_filter(value) {
                        Some(size) => history_filter.max_size = Some(size),
                        None => {
                            output::error(
                                console,
                                "Tamaño inválido para --max-size, use valores como 10KB, 2MB o 1GB",
                            );
                            arg_error = true;
                        }
                    }
                    i += 1;
                } else {
                    output::error(console, "--max-size requiere un tamaño");
                    arg_error = true;
                }
            }
            "--size" => {
                if let Some(value) = next_value(args, i) {
                    match parse_size_filter(value) {
                        Some(size) => {
                            history_filter.min_size = Some(size);
                            history_filter.max_size = Some(size);
                        }
                        None => {
                            output::error(
                                console,
                                "Tamaño inválido para --size, use valores como 10KB, 2MB o 1GB",
                            );
                            arg_error = true;
                        }
                    }
                    i += 1;
                } else {
                    output::error(console, "--size requiere un tamaño");
                    arg_error = true;
                }
            }
            "--version" | "-v" => version = true,
            "--help" | "-h" => help = true,
            arg if !arg.starts_with('-') => files.push(PathBuf::from(arg.to_string())),
            arg => {
                if let Some(s) = suggest_flag(arg) {
                    output::unknown_flag_with_suggestion(console, arg, s);
                } else {
                    output::unknown_flag(console, arg);
                }
                arg_error = true;
            }
        }
        i += 1;
    }

    output::set_verbosity(verbose, quiet);

    if arg_error {
        output::print_usage(console);
        return Command::Help;
    }

    if verbose && quiet {
        output::error(console, "No se pueden combinar --verbose y --quiet");
        output::print_usage(console);
        return Command::Help;
    }

    if force && no {
        output::error(console, "No se pueden combinar --yes/--force con --no");
        output::print_usage(console);
        return Command::Help;
    }

    if restore_to.is_some() && !restore {
        let is_undo = files.len() == 1 && files[0] == PathBuf::from("undo");
        if !is_undo {
            output::error(console, "--restore-to requiere --restore o undo");
            output::print_usage(console);
            return Command::Help;
        }
    }

    if !restore && !permanent && !show_history && !clear_history && files.len() == 1
        && files[0] == PathBuf::from("undo")
    {
        restore = true;
    }

    if restore && (permanent || show_history || clear_history) {
        output::error(
            console,
            "No se pueden combinar --restore/undo con --permanent, --history o --clear-history",
        );
        output::print_usage(console);
        return Command::Help;
    }

    if let (Some(min), Some(max)) = (history_filter.min_size, history_filter.max_size)
        && min > max
    {
        output::error(
            console,
            "El tamaño mínimo no puede ser mayor que el tamaño máximo",
        );
        output::print_usage(console);
        return Command::Help;
    }

    if history_filter.is_active() && !show_history {
        output::error(console, "Los filtros de historial requieren --history");
        output::print_usage(console);
        return Command::Help;
    }

    if version {
        return Command::Version;
    }

    if help {
        output::print_usage(console);
        return Command::Help;
    }

    if show_history {
        return Command::ShowHistory {
            dry_run,
            filter: history_filter,
        };
    }

    if clear_history {
        return Command::ClearHistory {
            dry_run,
            force,
            no,
        };
    }

    if restore {
        return Command::Restore {
            index: restore_index,
            dry_run,
            restore_to,
        };
    }

    if restore_to.is_some() {
        output::error(console, "--restore-to requiere --restore o undo");
        output::print_usage(console);
        return Command::Help;
    }

    if files.is_empty() {
        output::error(console, "Debe especificar al menos un archivo o carpeta");
        output::print_usage(console);
        return Command::Help;
    }

    Command::Delete {
        files,
        permanent,
        dry_run,
        force,
        no,
    }
}

/// Sugiere flags conocidos si el prefijo coincide lo suficiente.
fn suggest_flag(unknown: &str) -> Option<&'static str> {
    const KNOWN: &[&str] = &[
        "-p",
        "--permanent",
        "-r",
        "--restore",
        "--history",
        "--clear-history",
        "--dry-run",
        "--force",
        "--yes",
        "--no",
        "--verbose",
        "--quiet",
        "--restore-to",
        "--date",
        "--name",
        "--ext",
        "--extension",
        "--min-size",
        "--max-size",
        "--size",
        "--help",
        "-h",
        "--version",
        "-v",
    ];

    let mut best: Option<&'static str> = None;
    let mut best_score = 0usize;

    for &flag in KNOWN {
        let score = unknown
            .chars()
            .zip(flag.chars())
            .take_while(|(a, b)| a == b)
            .count();
        if score > best_score {
            best_score = score;
            best = Some(flag);
        }
    }

    if best_score >= 3 { best } else { None }
}

fn next_value(args: &[String], i: usize) -> Option<&str> {
    args.get(i + 1)
        .map(|value| value.as_str())
        .filter(|value| !value.starts_with('-'))
}

fn normalize_history_date(value: &str) -> Option<String> {
    let normalized: String = value.chars().filter(|ch| *ch != '-').collect();
    if normalized.len() == 8 && normalized.chars().all(|ch| ch.is_ascii_digit()) {
        Some(normalized)
    } else {
        None
    }
}

fn parse_size_filter(value: &str) -> Option<u64> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }

    let number_len = value
        .chars()
        .take_while(|ch| ch.is_ascii_digit() || *ch == '.')
        .map(char::len_utf8)
        .sum();
    if number_len == 0 {
        return None;
    }

    let (number_part, unit_part) = value.split_at(number_len);
    let number = number_part.parse::<f64>().ok()?;
    if !number.is_finite() || number < 0.0 {
        return None;
    }

    let unit = unit_part.trim().to_lowercase();
    let multiplier = match unit.as_str() {
        "" | "b" => 1.0,
        "k" | "kb" => 1_000.0,
        "m" | "mb" => 1_000_000.0,
        "g" | "gb" => 1_000_000_000.0,
        _ => return None,
    };

    let size = number * multiplier;
    if size > u64::MAX as f64 {
        return None;
    }

    Some(size.round() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_delete_single_file() {
        let console = Console::new();
        let args = vec!["del".to_string(), "file.txt".to_string()];
        match parse_args(&console, &args) {
            Command::Delete {
                files,
                permanent,
                dry_run,
                force,
                no,
            } => {
                assert_eq!(files, vec![PathBuf::from("file.txt")]);
                assert!(!permanent);
                assert!(!dry_run);
                assert!(!force);
                assert!(!no);
            }
            other => panic!("expected Command::Delete, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_permanent_delete() {
        let console = Console::new();
        let args = vec!["del".to_string(), "-p".to_string(), "file.txt".to_string()];
        match parse_args(&console, &args) {
            Command::Delete {
                files, permanent, ..
            } => {
                assert!(permanent);
                assert_eq!(files.len(), 1);
            }
            other => panic!("expected Command::Delete, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_restore_no_index() {
        let console = Console::new();
        let args = vec!["del".to_string(), "-r".to_string()];
        match parse_args(&console, &args) {
            Command::Restore {
                index,
                dry_run,
                restore_to,
            } => {
                assert_eq!(index, None);
                assert!(!dry_run);
                assert_eq!(restore_to, None);
            }
            other => panic!("expected Command::Restore, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_restore_with_index() {
        let console = Console::new();
        let args = vec!["del".to_string(), "-r".to_string(), "3".to_string()];
        match parse_args(&console, &args) {
            Command::Restore { index, .. } => assert_eq!(index, Some(2)),
            other => panic!("expected Command::Restore, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_restore_rejects_zero_index() {
        let console = Console::new();
        let args = vec!["del".to_string(), "-r".to_string(), "0".to_string()];
        assert_eq!(parse_args(&console, &args), Command::Help);
    }

    #[test]
    fn test_parse_show_history() {
        let console = Console::new();
        let args = vec!["del".to_string(), "--history".to_string()];
        assert_eq!(
            parse_args(&console, &args),
            Command::ShowHistory {
                dry_run: false,
                filter: HistoryFilter::default()
            }
        );
    }

    #[test]
    fn test_parse_clear_history() {
        let console = Console::new();
        let args = vec!["del".to_string(), "--clear-history".to_string()];
        assert_eq!(
            parse_args(&console, &args),
            Command::ClearHistory {
                dry_run: false,
                force: false,
                no: false
            }
        );
    }

    #[test]
    fn test_parse_help() {
        let console = Console::new();
        let args = vec!["del".to_string(), "--help".to_string()];
        assert_eq!(parse_args(&console, &args), Command::Help);
    }

    #[test]
    fn test_parse_version() {
        let console = Console::new();
        let args = vec!["del".to_string(), "--version".to_string()];
        assert_eq!(parse_args(&console, &args), Command::Version);
    }

    #[test]
    fn test_parse_version_short() {
        let console = Console::new();
        let args = vec!["del".to_string(), "-v".to_string()];
        assert_eq!(parse_args(&console, &args), Command::Version);
    }

    #[test]
    fn test_parse_multiple_files() {
        let console = Console::new();
        let args = vec!["del".to_string(), "a.txt".to_string(), "b.txt".to_string()];
        match parse_args(&console, &args) {
            Command::Delete { files, .. } => assert_eq!(files.len(), 2),
            other => panic!("expected Command::Delete, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_dry_run_delete() {
        let console = Console::new();
        let args = vec![
            "del".to_string(),
            "--dry-run".to_string(),
            "file.txt".to_string(),
        ];
        match parse_args(&console, &args) {
            Command::Delete { dry_run, .. } => assert!(dry_run),
            other => panic!("expected Command::Delete, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_dry_run_restore() {
        let console = Console::new();
        let args = vec!["del".to_string(), "--dry-run".to_string(), "-r".to_string()];
        match parse_args(&console, &args) {
            Command::Restore { dry_run, .. } => assert!(dry_run),
            other => panic!("expected Command::Restore, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_dry_run_clear_history() {
        let console = Console::new();
        let args = vec![
            "del".to_string(),
            "--dry-run".to_string(),
            "--clear-history".to_string(),
        ];
        assert_eq!(
            parse_args(&console, &args),
            Command::ClearHistory {
                dry_run: true,
                force: false,
                no: false
            }
        );
    }

    #[test]
    fn test_parse_force_permanent_delete() {
        let console = Console::new();
        let args = vec![
            "del".to_string(),
            "--force".to_string(),
            "--permanent".to_string(),
            "file.txt".to_string(),
        ];

        match parse_args(&console, &args) {
            Command::Delete {
                permanent, force, ..
            } => {
                assert!(permanent);
                assert!(force);
            }
            other => panic!("expected Command::Delete, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_force_clear_history() {
        let console = Console::new();
        let args = vec![
            "del".to_string(),
            "--force".to_string(),
            "--clear-history".to_string(),
        ];

        assert_eq!(
            parse_args(&console, &args),
            Command::ClearHistory {
                dry_run: false,
                force: true,
                no: false
            }
        );
    }

    #[test]
    fn test_parse_history_filters() {
        let console = Console::new();
        let args = vec![
            "del".to_string(),
            "--history".to_string(),
            "--date".to_string(),
            "2026-01-31".to_string(),
            "--name".to_string(),
            "report".to_string(),
            "--ext".to_string(),
            ".txt".to_string(),
            "--min-size".to_string(),
            "1KB".to_string(),
            "--max-size".to_string(),
            "2MB".to_string(),
        ];

        match parse_args(&console, &args) {
            Command::ShowHistory { dry_run, filter } => {
                assert!(!dry_run);
                assert_eq!(filter.date, Some("20260131".to_string()));
                assert_eq!(filter.name, Some("report".to_string()));
                assert_eq!(filter.extension, Some("txt".to_string()));
                assert_eq!(filter.min_size, Some(1_000));
                assert_eq!(filter.max_size, Some(2_000_000));
            }
            other => panic!("expected Command::ShowHistory, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_history_exact_size_filter() {
        let console = Console::new();
        let args = vec![
            "del".to_string(),
            "--history".to_string(),
            "--size".to_string(),
            "1.5KB".to_string(),
        ];

        match parse_args(&console, &args) {
            Command::ShowHistory { filter, .. } => {
                assert_eq!(filter.min_size, Some(1_500));
                assert_eq!(filter.max_size, Some(1_500));
            }
            other => panic!("expected Command::ShowHistory, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_history_filter_requires_history() {
        let console = Console::new();
        let args = vec![
            "del".to_string(),
            "--name".to_string(),
            "report".to_string(),
            "file.txt".to_string(),
        ];

        assert_eq!(parse_args(&console, &args), Command::Help);
    }

    #[test]
    fn test_parse_history_invalid_date() {
        let console = Console::new();
        let args = vec![
            "del".to_string(),
            "--history".to_string(),
            "--date".to_string(),
            "2026/01/31".to_string(),
        ];

        assert_eq!(parse_args(&console, &args), Command::Help);
    }

    #[test]
    fn test_parse_unknown_flag_stops_command() {
        let console = Console::new();
        let args = vec![
            "del".to_string(),
            "--permanen".to_string(),
            "file.txt".to_string(),
        ];

        assert_eq!(parse_args(&console, &args), Command::Help);
    }

    #[test]
    fn test_suggest_flag_exact_match() {
        assert_eq!(suggest_flag("--permanent"), Some("--permanent"));
    }

    #[test]
    fn test_suggest_flag_prefix() {
        assert_eq!(suggest_flag("--perm"), Some("--permanent"));
    }

    #[test]
    fn test_suggest_flag_dry_run() {
        assert_eq!(suggest_flag("--dry"), Some("--dry-run"));
    }

    #[test]
    fn test_parse_size_filter_units() {
        assert_eq!(parse_size_filter("42"), Some(42));
        assert_eq!(parse_size_filter("2KB"), Some(2_000));
        assert_eq!(parse_size_filter("1.5MB"), Some(1_500_000));
        assert_eq!(parse_size_filter("3 GB"), Some(3_000_000_000));
        assert_eq!(parse_size_filter("bad"), None);
    }

    #[test]
    fn test_suggest_flag_short() {
        assert_eq!(suggest_flag("--x"), None);
    }

    #[test]
    fn test_suggest_flag_no_match() {
        assert_eq!(suggest_flag("--xyz"), None);
    }

    #[test]
    fn test_parse_undo_is_restore_latest() {
        let console = Console::new();
        let args = vec!["del".to_string(), "undo".to_string()];
        match parse_args(&console, &args) {
            Command::Restore {
                index,
                dry_run,
                restore_to,
            } => {
                assert_eq!(index, None);
                assert!(!dry_run);
                assert_eq!(restore_to, None);
            }
            other => panic!("expected Command::Restore, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_restore_to_directory() {
        let console = Console::new();
        let args = vec![
            "del".to_string(),
            "-r".to_string(),
            "--restore-to".to_string(),
            "/tmp/dest".to_string(),
        ];
        match parse_args(&console, &args) {
            Command::Restore { restore_to, .. } => {
                assert_eq!(restore_to, Some(PathBuf::from("/tmp/dest")));
            }
            other => panic!("expected Command::Restore, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_restore_to_without_restore_fails() {
        let console = Console::new();
        let args = vec![
            "del".to_string(),
            "--restore-to".to_string(),
            "/tmp/dest".to_string(),
            "file.txt".to_string(),
        ];
        assert_eq!(parse_args(&console, &args), Command::Help);
    }

    #[test]
    fn test_parse_undo_with_restore_to() {
        let console = Console::new();
        let args = vec![
            "del".to_string(),
            "undo".to_string(),
            "--restore-to".to_string(),
            "/tmp/dest".to_string(),
        ];
        match parse_args(&console, &args) {
            Command::Restore { restore_to, .. } => {
                assert_eq!(restore_to, Some(PathBuf::from("/tmp/dest")));
            }
            other => panic!("expected Command::Restore, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_yes_and_no_conflict() {
        let console = Console::new();
        let args = vec![
            "del".to_string(),
            "--yes".to_string(),
            "--no".to_string(),
            "--clear-history".to_string(),
        ];
        assert_eq!(parse_args(&console, &args), Command::Help);
    }

    #[test]
    fn test_parse_no_flag_for_clear_history() {
        let console = Console::new();
        let args = vec![
            "del".to_string(),
            "--no".to_string(),
            "--clear-history".to_string(),
        ];
        assert_eq!(
            parse_args(&console, &args),
            Command::ClearHistory {
                dry_run: false,
                force: false,
                no: true
            }
        );
    }

    #[test]
    fn test_parse_verbose_and_quiet_conflict() {
        let console = Console::new();
        let args = vec![
            "del".to_string(),
            "--verbose".to_string(),
            "--quiet".to_string(),
            "--history".to_string(),
        ];
        assert_eq!(parse_args(&console, &args), Command::Help);
    }
}
