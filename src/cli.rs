//! Parseo de argumentos y definicion de comandos.

use std::fs;
use std::path::{Path, PathBuf};

use crate::domain::HistoryFilter;
use crate::output;

/// Acciones disponibles desde la CLI.
#[derive(Debug, PartialEq)]
pub enum Command {
    Delete {
        files: Vec<PathBuf>,
        permanent: bool,
        dry_run: bool,
        force: bool,
        no: bool,
        exclude: Vec<String>,
        max_trash_size: Option<u64>,
        verify: bool,
    },
    Stats,
    ExportHistory {
        format: String,
    },
    ImportHistory {
        file: PathBuf,
    },
    Restore {
        index: Option<usize>,
        dry_run: bool,
        restore_to: Option<PathBuf>,
        from_undo: bool,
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
pub fn parse_args(out: &mut output::Output, args: &[String]) -> Command {
    if args.len() < 2 {
        output::print_usage(out);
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
    let mut from_undo = false;
    let mut exclude: Vec<String> = Vec::new();
    let mut max_trash_size: Option<u64> = None;
    let mut verify = false;
    let mut export_format: Option<String> = None;
    let mut import_file: Option<PathBuf> = None;
    let mut history_filter = HistoryFilter::default();
    let mut arg_error = false;
    let mut help = false;
    let mut version = false;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut end_of_options = false;
    let mut saw_double_dash = false;

    let mut i = 1;
    while i < args.len() {
        if end_of_options {
            files.push(PathBuf::from(args[i].clone()));
            i += 1;
            continue;
        }
        match args[i].as_str() {
            "--" => {
                end_of_options = true;
                saw_double_dash = true;
            }
            "-p" | "--permanent" => permanent = true,
            "-r" | "--restore" => {
                restore = true;
                if i + 1 < args.len() {
                    if let Ok(n) = args[i + 1].parse::<usize>() {
                        if n == 0 {
                            output::error(out, "El índice de restauración debe ser 1 o mayor");
                            arg_error = true;
                        } else {
                            restore_index = Some(n - 1);
                        }
                        i += 1;
                    } else if !args[i + 1].starts_with('-') {
                        output::warn(
                            out,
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
            "--verify" => verify = true,
            "--verbose" => verbose = true,
            "--quiet" => quiet = true,
            "--exclude" => {
                if let Some(value) = next_value(args, i) {
                    exclude.push(value.to_string());
                    i += 1;
                } else {
                    output::error(out, "--exclude requiere un patrón o ruta");
                    arg_error = true;
                }
            }
            "--max-trash-size" => {
                if let Some(value) = next_value(args, i) {
                    match parse_size_filter(value) {
                        Some(size) => max_trash_size = Some(size),
                        None => {
                            output::error(
                                out,
                                "Tamaño inválido para --max-trash-size, use valores como 10KB, 2MB o 1GB",
                            );
                            arg_error = true;
                        }
                    }
                    i += 1;
                } else {
                    output::error(out, "--max-trash-size requiere un tamaño");
                    arg_error = true;
                }
            }
            "--export" => {
                if let Some(value) = next_value(args, i) {
                    let fmt = value.to_lowercase();
                    if fmt == "csv" || fmt == "json" {
                        export_format = Some(fmt);
                    } else {
                        output::error(out, "--export acepta 'csv' o 'json'");
                        arg_error = true;
                    }
                    i += 1;
                } else {
                    output::error(out, "--export requiere csv o json");
                    arg_error = true;
                }
            }
            "--import" => {
                if let Some(value) = next_value(args, i) {
                    import_file = Some(PathBuf::from(value));
                    i += 1;
                } else {
                    output::error(out, "--import requiere un archivo");
                    arg_error = true;
                }
            }
            "--restore-to" => {
                if let Some(value) = next_value(args, i) {
                    restore_to = Some(PathBuf::from(value));
                    i += 1;
                } else {
                    output::error(out, "--restore-to requiere una carpeta de destino");
                    arg_error = true;
                }
            }
            "--date" => {
                if let Some(value) = next_value(args, i) {
                    match normalize_history_date(value) {
                        Some(date) => history_filter.date = Some(date),
                        None => {
                            output::error(
                                out,
                                "Fecha inválida para --date, use YYYY-MM-DD o YYYYMMDD",
                            );
                            arg_error = true;
                        }
                    }
                    i += 1;
                } else {
                    output::error(out, "--date requiere una fecha");
                    arg_error = true;
                }
            }
            "--name" => {
                if let Some(value) = next_value(args, i) {
                    history_filter.name = Some(value.to_string());
                    i += 1;
                } else {
                    output::error(out, "--name requiere un texto de búsqueda");
                    arg_error = true;
                }
            }
            "--ext" | "--extension" => {
                if let Some(value) = next_value(args, i) {
                    let extension = value.trim().trim_start_matches('.');
                    if extension.is_empty() {
                        output::error(out, "--ext requiere una extensión válida");
                        arg_error = true;
                    } else {
                        history_filter.extension = Some(extension.to_lowercase());
                    }
                    i += 1;
                } else {
                    output::error(out, "--ext requiere una extensión");
                    arg_error = true;
                }
            }
            "--min-size" => {
                if let Some(value) = next_value(args, i) {
                    match parse_size_filter(value) {
                        Some(size) => history_filter.min_size = Some(size),
                        None => {
                            output::error(
                                out,
                                "Tamaño inválido para --min-size, use valores como 10KB, 2MB o 1GB",
                            );
                            arg_error = true;
                        }
                    }
                    i += 1;
                } else {
                    output::error(out, "--min-size requiere un tamaño");
                    arg_error = true;
                }
            }
            "--max-size" => {
                if let Some(value) = next_value(args, i) {
                    match parse_size_filter(value) {
                        Some(size) => history_filter.max_size = Some(size),
                        None => {
                            output::error(
                                out,
                                "Tamaño inválido para --max-size, use valores como 10KB, 2MB o 1GB",
                            );
                            arg_error = true;
                        }
                    }
                    i += 1;
                } else {
                    output::error(out, "--max-size requiere un tamaño");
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
                                out,
                                "Tamaño inválido para --size, use valores como 10KB, 2MB o 1GB",
                            );
                            arg_error = true;
                        }
                    }
                    i += 1;
                } else {
                    output::error(out, "--size requiere un tamaño");
                    arg_error = true;
                }
            }
            "--version" | "-v" => version = true,
            "--help" | "-h" => help = true,
            arg if !arg.starts_with('-') => files.push(PathBuf::from(arg.to_string())),
            arg => {
                if let Some(s) = suggest_flag(arg) {
                    output::unknown_flag_with_suggestion(out, arg, s);
                } else {
                    output::unknown_flag(out, arg);
                }
                arg_error = true;
            }
        }
        i += 1;
    }

    out.set_verbosity(verbose, quiet);

    if arg_error {
        output::print_usage(out);
        return Command::Help;
    }

    if verbose && quiet {
        output::error(out, "No se pueden combinar --verbose y --quiet");
        output::print_usage(out);
        return Command::Help;
    }

    if force && no {
        output::error(out, "No se pueden combinar --yes/--force con --no");
        output::print_usage(out);
        return Command::Help;
    }

    if restore_to.is_some() && !restore {
        let is_undo = !saw_double_dash && files.len() == 1 && files[0] == *"undo";
        if !is_undo {
            output::error(out, "--restore-to requiere --restore o undo");
            output::print_usage(out);
            return Command::Help;
        }
    }

    if !saw_double_dash
        && !restore
        && !permanent
        && !show_history
        && !clear_history
        && files.len() == 1
        && files[0] == *"undo"
    {
        restore = true;
        from_undo = true;
    }

    if export_format.is_some() && import_file.is_some() {
        output::error(out, "No se pueden combinar --export e --import");
        output::print_usage(out);
        return Command::Help;
    }

    if export_format.is_some() && !show_history {
        output::error(out, "--export requiere --history");
        output::print_usage(out);
        return Command::Help;
    }

    if import_file.is_some() && (!files.is_empty() || permanent || restore || clear_history) {
        output::error(
            out,
            "--import no se puede combinar con archivos u otras acciones",
        );
        output::print_usage(out);
        return Command::Help;
    }

    if !saw_double_dash
        && !restore
        && !permanent
        && !show_history
        && !clear_history
        && files.len() == 1
        && files[0] == *"stats"
    {
        return Command::Stats;
    }

    if restore && (permanent || show_history || clear_history) {
        output::error(
            out,
            "No se pueden combinar --restore/undo con --permanent, --history o --clear-history",
        );
        output::print_usage(out);
        return Command::Help;
    }

    if let (Some(min), Some(max)) = (history_filter.min_size, history_filter.max_size)
        && min > max
    {
        output::error(
            out,
            "El tamaño mínimo no puede ser mayor que el tamaño máximo",
        );
        output::print_usage(out);
        return Command::Help;
    }

    if history_filter.is_active() && !show_history {
        output::error(out, "Los filtros de historial requieren --history");
        output::print_usage(out);
        return Command::Help;
    }

    if version {
        return Command::Version;
    }

    if help {
        output::print_usage(out);
        return Command::Help;
    }

    if let Some(format) = export_format {
        return Command::ExportHistory { format };
    }

    if let Some(file) = import_file {
        return Command::ImportHistory { file };
    }

    if show_history {
        return Command::ShowHistory {
            dry_run,
            filter: history_filter,
        };
    }

    if clear_history {
        return Command::ClearHistory { dry_run, force, no };
    }

    if restore {
        return Command::Restore {
            index: restore_index,
            dry_run,
            restore_to,
            from_undo,
        };
    }

    if restore_to.is_some() {
        output::error(out, "--restore-to requiere --restore o undo");
        output::print_usage(out);
        return Command::Help;
    }

    if files.is_empty() {
        output::error(out, "Debe especificar al menos un archivo o carpeta");
        output::print_usage(out);
        return Command::Help;
    }

    let mut targets: Vec<PathBuf> = Vec::new();
    for path in files {
        let raw = path.to_string_lossy().into_owned();
        if raw.contains('*') || raw.contains('?') {
            targets.extend(expand_glob(&raw));
        } else {
            targets.push(path);
        }
    }
    if !exclude.is_empty() {
        targets.retain(|target| {
            let raw = target.to_string_lossy();
            let name = target
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            !exclude
                .iter()
                .any(|pattern| glob_match(pattern, &raw) || glob_match(pattern, &name))
        });
    }
    if targets.is_empty() && (!exclude.is_empty() || files_were_patterns(args)) {
        output::error(
            out,
            "No hay archivos que coincidan con los patrones indicados",
        );
        return Command::Help;
    }

    Command::Delete {
        files: targets,
        permanent,
        dry_run,
        force,
        no,
        exclude,
        max_trash_size,
        verify,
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
        "--",
        "--verbose",
        "--quiet",
        "--restore-to",
        "--exclude",
        "--max-trash-size",
        "--verify",
        "--export",
        "--import",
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
    args.get(i + 1).map(|value| value.as_str())
}

fn normalize_history_date(value: &str) -> Option<String> {
    let normalized: String = value.chars().filter(|ch| *ch != '-').collect();
    if normalized.len() != 8 || !normalized.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    let year = normalized[0..4].parse::<u32>().ok()?;
    let month = normalized[4..6].parse::<u32>().ok()?;
    let day = normalized[6..8].parse::<u32>().ok()?;
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if day == 0 || day > max_day {
        return None;
    }
    Some(normalized)
}

fn files_were_patterns(args: &[String]) -> bool {
    args.iter()
        .any(|arg| arg.contains('*') || arg.contains('?'))
}

pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let mut dp = vec![vec![false; t.len() + 1]; p.len() + 1];
    dp[0][0] = true;
    for i in 0..=p.len() {
        for j in 0..=t.len() {
            if !dp[i][j] || i == p.len() {
                continue;
            }
            match p[i] {
                '*' => {
                    dp[i + 1][j] = true;
                    if j < t.len() {
                        dp[i][j + 1] = true;
                    }
                }
                '?' => {
                    if j < t.len() {
                        dp[i + 1][j + 1] = true;
                    }
                }
                ch => {
                    if j < t.len() && t[j] == ch {
                        dp[i + 1][j + 1] = true;
                    }
                }
            }
        }
    }
    dp[p.len()][t.len()]
}

fn expand_glob(pattern: &str) -> Vec<PathBuf> {
    let path = Path::new(pattern);
    let dir = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let file_pattern = match path.file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => return Vec::new(),
    };
    let mut matches = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if glob_match(&file_pattern, &name) {
                matches.push(entry.path());
            }
        }
    }
    matches.sort();
    matches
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
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec!["del".to_string(), "file.txt".to_string()];
        match parse_args(&mut out, &args) {
            Command::Delete {
                files,
                permanent,
                dry_run,
                force,
                no,
                ..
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
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec!["del".to_string(), "-p".to_string(), "file.txt".to_string()];
        match parse_args(&mut out, &args) {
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
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec!["del".to_string(), "-r".to_string()];
        match parse_args(&mut out, &args) {
            Command::Restore {
                index,
                dry_run,
                restore_to,
                from_undo,
            } => {
                assert_eq!(index, None);
                assert!(!dry_run);
                assert_eq!(restore_to, None);
                assert!(!from_undo);
            }
            other => panic!("expected Command::Restore, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_restore_with_index() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec!["del".to_string(), "-r".to_string(), "3".to_string()];
        match parse_args(&mut out, &args) {
            Command::Restore { index, .. } => assert_eq!(index, Some(2)),
            other => panic!("expected Command::Restore, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_restore_rejects_zero_index() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec!["del".to_string(), "-r".to_string(), "0".to_string()];
        assert_eq!(parse_args(&mut out, &args), Command::Help);
    }

    #[test]
    fn test_parse_show_history() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec!["del".to_string(), "--history".to_string()];
        assert_eq!(
            parse_args(&mut out, &args),
            Command::ShowHistory {
                dry_run: false,
                filter: HistoryFilter::default()
            }
        );
    }

    #[test]
    fn test_parse_clear_history() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec!["del".to_string(), "--clear-history".to_string()];
        assert_eq!(
            parse_args(&mut out, &args),
            Command::ClearHistory {
                dry_run: false,
                force: false,
                no: false
            }
        );
    }

    #[test]
    fn test_parse_help() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec!["del".to_string(), "--help".to_string()];
        assert_eq!(parse_args(&mut out, &args), Command::Help);
    }

    #[test]
    fn test_parse_version() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec!["del".to_string(), "--version".to_string()];
        assert_eq!(parse_args(&mut out, &args), Command::Version);
    }

    #[test]
    fn test_parse_version_short() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec!["del".to_string(), "-v".to_string()];
        assert_eq!(parse_args(&mut out, &args), Command::Version);
    }

    #[test]
    fn test_parse_multiple_files() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec!["del".to_string(), "a.txt".to_string(), "b.txt".to_string()];
        match parse_args(&mut out, &args) {
            Command::Delete { files, .. } => assert_eq!(files.len(), 2),
            other => panic!("expected Command::Delete, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_dry_run_delete() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--dry-run".to_string(),
            "file.txt".to_string(),
        ];
        match parse_args(&mut out, &args) {
            Command::Delete { dry_run, .. } => assert!(dry_run),
            other => panic!("expected Command::Delete, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_dry_run_restore() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec!["del".to_string(), "--dry-run".to_string(), "-r".to_string()];
        match parse_args(&mut out, &args) {
            Command::Restore { dry_run, .. } => assert!(dry_run),
            other => panic!("expected Command::Restore, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_dry_run_clear_history() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--dry-run".to_string(),
            "--clear-history".to_string(),
        ];
        assert_eq!(
            parse_args(&mut out, &args),
            Command::ClearHistory {
                dry_run: true,
                force: false,
                no: false
            }
        );
    }

    #[test]
    fn test_parse_force_permanent_delete() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--force".to_string(),
            "--permanent".to_string(),
            "file.txt".to_string(),
        ];

        match parse_args(&mut out, &args) {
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
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--force".to_string(),
            "--clear-history".to_string(),
        ];

        assert_eq!(
            parse_args(&mut out, &args),
            Command::ClearHistory {
                dry_run: false,
                force: true,
                no: false
            }
        );
    }

    #[test]
    fn test_parse_history_filters() {
        let mut out = output::Output::new(output::Verbosity::Normal);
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

        match parse_args(&mut out, &args) {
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
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--history".to_string(),
            "--size".to_string(),
            "1.5KB".to_string(),
        ];

        match parse_args(&mut out, &args) {
            Command::ShowHistory { filter, .. } => {
                assert_eq!(filter.min_size, Some(1_500));
                assert_eq!(filter.max_size, Some(1_500));
            }
            other => panic!("expected Command::ShowHistory, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_history_filter_requires_history() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--name".to_string(),
            "report".to_string(),
            "file.txt".to_string(),
        ];

        assert_eq!(parse_args(&mut out, &args), Command::Help);
    }

    #[test]
    fn test_normalize_history_date_validates_calendar() {
        assert_eq!(
            normalize_history_date("2026-02-28"),
            Some("20260228".to_string())
        );
        assert_eq!(
            normalize_history_date("2024-02-29"),
            Some("20240229".to_string())
        );
        assert_eq!(normalize_history_date("2026-02-29"), None);
        assert_eq!(normalize_history_date("2026-13-01"), None);
        assert_eq!(normalize_history_date("2026-04-31"), None);
    }

    #[test]
    fn test_parse_history_invalid_date() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--history".to_string(),
            "--date".to_string(),
            "2026/01/31".to_string(),
        ];

        assert_eq!(parse_args(&mut out, &args), Command::Help);
    }

    #[test]
    fn test_parse_unknown_flag_stops_command() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--permanen".to_string(),
            "file.txt".to_string(),
        ];

        assert_eq!(parse_args(&mut out, &args), Command::Help);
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
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec!["del".to_string(), "undo".to_string()];
        match parse_args(&mut out, &args) {
            Command::Restore {
                index,
                dry_run,
                restore_to,
                from_undo,
            } => {
                assert_eq!(index, None);
                assert!(!dry_run);
                assert_eq!(restore_to, None);
                assert!(from_undo);
            }
            other => panic!("expected Command::Restore, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_double_dash_targets_files() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--".to_string(),
            "-foo".to_string(),
            "undo".to_string(),
        ];
        match parse_args(&mut out, &args) {
            Command::Delete { files, .. } => {
                assert_eq!(files, vec![PathBuf::from("-foo"), PathBuf::from("undo")]);
            }
            other => panic!("expected Command::Delete, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_double_dash_undo_is_file() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec!["del".to_string(), "--".to_string(), "undo".to_string()];
        match parse_args(&mut out, &args) {
            Command::Delete { files, .. } => assert_eq!(files, vec![PathBuf::from("undo")]),
            other => panic!("expected Command::Delete, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_restore_to_accepts_value_starting_with_dash() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "-r".to_string(),
            "--restore-to".to_string(),
            "-carpeta".to_string(),
        ];
        match parse_args(&mut out, &args) {
            Command::Restore { restore_to, .. } => {
                assert_eq!(restore_to, Some(PathBuf::from("-carpeta")));
            }
            other => panic!("expected Command::Restore, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_restore_to_directory() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "-r".to_string(),
            "--restore-to".to_string(),
            "/tmp/dest".to_string(),
        ];
        match parse_args(&mut out, &args) {
            Command::Restore { restore_to, .. } => {
                assert_eq!(restore_to, Some(PathBuf::from("/tmp/dest")));
            }
            other => panic!("expected Command::Restore, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_restore_to_without_restore_fails() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--restore-to".to_string(),
            "/tmp/dest".to_string(),
            "file.txt".to_string(),
        ];
        assert_eq!(parse_args(&mut out, &args), Command::Help);
    }

    #[test]
    fn test_parse_undo_with_restore_to() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "undo".to_string(),
            "--restore-to".to_string(),
            "/tmp/dest".to_string(),
        ];
        match parse_args(&mut out, &args) {
            Command::Restore { restore_to, .. } => {
                assert_eq!(restore_to, Some(PathBuf::from("/tmp/dest")));
            }
            other => panic!("expected Command::Restore, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_yes_and_no_conflict() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--yes".to_string(),
            "--no".to_string(),
            "--clear-history".to_string(),
        ];
        assert_eq!(parse_args(&mut out, &args), Command::Help);
    }

    #[test]
    fn test_parse_no_flag_for_clear_history() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--no".to_string(),
            "--clear-history".to_string(),
        ];
        assert_eq!(
            parse_args(&mut out, &args),
            Command::ClearHistory {
                dry_run: false,
                force: false,
                no: true
            }
        );
    }

    #[test]
    fn test_parse_verbose_and_quiet_conflict() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--verbose".to_string(),
            "--quiet".to_string(),
            "--history".to_string(),
        ];
        assert_eq!(parse_args(&mut out, &args), Command::Help);
    }

    #[test]
    fn test_parse_verbosity_modes_are_independent() {
        let mut verbose_out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--verbose".to_string(),
            "a.txt".to_string(),
        ];
        let _ = parse_args(&mut verbose_out, &args);
        assert_eq!(verbose_out.verbosity(), output::Verbosity::Verbose);

        let mut quiet_out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--quiet".to_string(),
            "a.txt".to_string(),
        ];
        let _ = parse_args(&mut quiet_out, &args);
        assert_eq!(quiet_out.verbosity(), output::Verbosity::Quiet);
        assert_eq!(verbose_out.verbosity(), output::Verbosity::Verbose);
    }

    #[test]
    fn test_glob_match_basic_patterns() {
        assert!(glob_match("*.log", "app.log"));
        assert!(glob_match("app-?.txt", "app-1.txt"));
        assert!(!glob_match("*.log", "app.txt"));
        assert!(glob_match("*", "anything"));
    }

    #[test]
    fn test_parse_exclude_and_delete_flags() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--exclude".to_string(),
            "*.tmp".to_string(),
            "--max-trash-size".to_string(),
            "1MB".to_string(),
            "--verify".to_string(),
            "a.txt".to_string(),
        ];
        match parse_args(&mut out, &args) {
            Command::Delete {
                exclude,
                max_trash_size,
                verify,
                ..
            } => {
                assert_eq!(exclude, vec!["*.tmp".to_string()]);
                assert_eq!(max_trash_size, Some(1_000_000));
                assert!(verify);
            }
            other => panic!("expected Command::Delete, got {:?}", other),
        }
    }

    #[test]
    fn test_parse_glob_expansion_and_exclude() {
        let dir = std::env::temp_dir().join(format!("del_test_glob_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.log"), b"a").unwrap();
        fs::write(dir.join("b.log"), b"b").unwrap();
        fs::write(dir.join("c.txt"), b"c").unwrap();

        let mut out = output::Output::new(output::Verbosity::Normal);
        let pattern = dir.join("*.log").display().to_string();
        let args = vec![
            "del".to_string(),
            "--exclude".to_string(),
            "b.log".to_string(),
            pattern,
        ];
        match parse_args(&mut out, &args) {
            Command::Delete { files, .. } => {
                assert_eq!(files, vec![dir.join("a.log")]);
            }
            other => panic!("expected Command::Delete, got {:?}", other),
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_parse_stats_export_and_import() {
        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec!["del".to_string(), "stats".to_string()];
        assert_eq!(parse_args(&mut out, &args), Command::Stats);

        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--history".to_string(),
            "--export".to_string(),
            "json".to_string(),
        ];
        assert_eq!(
            parse_args(&mut out, &args),
            Command::ExportHistory {
                format: "json".to_string()
            }
        );

        let mut out = output::Output::new(output::Verbosity::Normal);
        let args = vec![
            "del".to_string(),
            "--import".to_string(),
            "backup.csv".to_string(),
        ];
        assert_eq!(
            parse_args(&mut out, &args),
            Command::ImportHistory {
                file: PathBuf::from("backup.csv")
            }
        );
    }
}
