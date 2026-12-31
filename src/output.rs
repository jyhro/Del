use rich_rust::markup;
use rich_rust::prelude::*;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use crate::domain::{self, Error, Summary};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verbosity {
    Quiet,
    Normal,
    Verbose,
}

pub struct Output {
    console: Console,
    verbosity: Verbosity,
    lang: crate::i18n::Lang,
}

impl Output {
    pub fn new(verbosity: Verbosity) -> Self {
        Output {
            console: Console::new(),
            verbosity,
            lang: crate::i18n::Lang::from_env(),
        }
    }

    fn print(&self, text: &str) {
        self.console.print(&crate::i18n::translate(self.lang, text));
    }

    fn t(&self, text: &str) -> String {
        crate::i18n::translate(self.lang, text)
    }

    #[cfg(test)]
    pub fn verbosity(&self) -> Verbosity {
        self.verbosity
    }

    pub fn set_verbosity(&mut self, verbose: bool, quiet: bool) {
        self.verbosity = if quiet {
            Verbosity::Quiet
        } else if verbose {
            Verbosity::Verbose
        } else {
            Verbosity::Normal
        };
    }

    fn is_quiet(&self) -> bool {
        self.verbosity == Verbosity::Quiet
    }

    fn is_verbose(&self) -> bool {
        self.verbosity == Verbosity::Verbose
    }
}

pub fn verbose(out: &Output, msg: impl AsRef<str>) {
    if out.is_verbose() {
        out.print(&format!("[dim]{}[/]", msg.as_ref()));
    }
}

pub fn show_version(out: &Output) {
    out.print(&format!("[bold]del[/] v{}", env!("CARGO_PKG_VERSION")));
}

pub fn print_usage(out: &Output) {
    out.print("[bold]del[/] - Elimina archivos y carpetas de forma segura");
    out.print("");
    out.print("[bold]Uso[/]");
    out.print("  del [--] <archivo/carpeta> ...");
    out.print("  del --permanent <archivo/carpeta> ...");
    out.print("  del --restore <N>");
    out.print("  del undo");
    out.print("  del --history <filtros>");
    out.print("  del --history --export csv|json");
    out.print("  del --import <archivo>");
    out.print("  del stats");
    out.print("  del --clear-history");
    out.print("");
    out.print("[bold]Opciones[/]");
    out.print("  -p, --permanent     Elimina permanentemente con confirmación");
    out.print("  -r, --restore <N>   Restaura el último elemento o el índice N");
    out.print("      --restore-to DIR Restaura en una carpeta distinta a la original");
    out.print("      --history       Muestra el historial de eliminaciones");
    out.print("      --clear-history Limpia el historial de eliminaciones");
    out.print("      --dry-run       Simula la acción sin modificar archivos");
    out.print("      --force, --yes  Omite confirmaciones interactivas");
    out.print("      --no            Cancela sin preguntar (operaciones con confirmación)");
    out.print("      --verbose       Muestra detalles adicionales");
    out.print("      --quiet         Silencia la salida normal");
    out.print("      --date FECHA    Filtra historial por fecha YYYY-MM-DD o YYYYMMDD");
    out.print("      --name TEXTO    Filtra historial por nombre o ruta");
    out.print("      --ext EXT       Filtra historial por extensión");
    out.print("      --min-size TAM  Filtra historial por tamaño mínimo, ej. 10KB");
    out.print("      --max-size TAM  Filtra historial por tamaño máximo, ej. 2MB");
    out.print("      --size TAM      Filtra historial por tamaño exacto");
    out.print("      --exclude PAT   Excluye objetivos que coincidan con el patrón");
    out.print("      --max-trash-size TAM  Purga la papelera si supera este tamaño");
    out.print("      --verify        Verifica la pasada de ceros en borrado permanente");
    out.print("      --export FMT    Exporta el historial (csv o json)");
    out.print("      --import FILE   Importa un historial CSV o JSON");
    out.print("  -v, --version       Muestra la versión");
    out.print("  -h, --help          Muestra esta ayuda");
    out.print("");
    out.print("[yellow]Nota:[/] el borrado permanente sobrescribe archivos pero no garantiza eliminación forense en SSD, APFS/COW, snapshots o hard links; no cruza puntos de montaje.");
}

pub fn show_delete(out: &Output, dest: &Path) {
    if !out.is_quiet() {
        out.print(&format!(
            "[bold green]✓[/] Movido a la papelera: {}",
            dest.display()
        ));
    }
}

pub fn show_restore(out: &Output, dest: &Path) {
    if !out.is_quiet() {
        out.print(&format!(
            "[bold green]✓[/] Restaurado en: {}",
            dest.display()
        ));
    }
}

pub fn show_permanent_delete(out: &Output, path: &Path) {
    if !out.is_quiet() {
        out.print(&format!(
            "[bold green]✓[/] Eliminado permanentemente: {}",
            path.display()
        ));
    }
}

pub fn show_dry_run_delete(out: &Output, source: &Path, dest: &Path) {
    if !out.is_quiet() {
        out.print(&format!(
            "[bold cyan]Simulación[/] Se movería a la papelera: {} -> {}",
            source.display(),
            dest.display()
        ));
    }
}

pub fn show_dry_run_permanent(out: &Output, path: &Path) {
    if !out.is_quiet() {
        out.print(&format!(
            "[bold cyan]Simulación[/] Se eliminaría permanentemente: {}",
            path.display()
        ));
    }
}

pub fn show_dry_run_restore(out: &Output, source: &Path, dest: &Path) {
    if !out.is_quiet() {
        out.print(&format!(
            "[bold cyan]Simulación[/] Se restauraría: {} -> {}",
            source.display(),
            dest.display()
        ));
    }
}

pub fn show_dry_run_clear_history(out: &Output, count: usize) {
    if !out.is_quiet() {
        out.print(&format!(
            "[bold cyan]Simulación[/] Se limpiarían {} entradas del historial",
            count
        ));
    }
}

pub fn show_history(
    out: &Output,
    entries: &[domain::HistoryEntry],
    indices: &[usize],
    pruned: usize,
    dry_run: bool,
) {
    if entries.is_empty() {
        if pruned > 0 {
            if dry_run {
                warn(
                    out,
                    "No hay historial activo (entradas obsoletas detectadas; no se modificó el historial)",
                );
            } else {
                warn(
                    out,
                    "No hay historial de eliminaciones (entradas obsoletas eliminadas)",
                );
            }
        } else {
            show_no_history(out);
        }
        return;
    }

    let mut table = Table::new()
        .title(out.t("Historial de eliminaciones"))
        .with_column(Column::new("#"))
        .with_column(Column::new(out.t("Archivo")))
        .with_column(Column::new(out.t("Fecha")))
        .with_column(Column::new(out.t("Tamaño")).justify(JustifyMethod::Right));

    for (i, entry) in entries.iter().enumerate() {
        let ts = &entry.timestamp;
        let formatted_ts = if ts.len() == 15 {
            format!(
                "{}-{}-{} {}:{}:{}",
                &ts[0..4],
                &ts[4..6],
                &ts[6..8],
                &ts[9..11],
                &ts[11..13],
                &ts[13..15]
            )
        } else {
            ts.clone()
        };
        let size_str = domain::format_size(entry.size);
        let idx_str = (indices.get(i).copied().unwrap_or(i) + 1).to_string();
        table.add_row_cells([
            idx_str.as_str(),
            entry.original_path.as_str(),
            formatted_ts.as_str(),
            size_str.as_str(),
        ]);
    }

    out.console.print_renderable(&table);

    show_history_pruned_warning(out, pruned, dry_run);
}

pub fn show_no_history(out: &Output) {
    out.print("[yellow]⚠[/] No hay historial de eliminaciones");
}

pub fn show_no_history_matches(out: &Output) {
    out.print("[yellow]⚠[/] No hay entradas que coincidan con los filtros");
}

pub fn show_history_pruned_warning(out: &Output, pruned: usize, dry_run: bool) {
    if pruned == 0 {
        return;
    }

    if dry_run {
        warn(
            out,
            format!(
                "{} entradas obsoletas detectadas (no eliminadas por --dry-run)",
                pruned
            ),
        );
    } else {
        warn(
            out,
            format!("{} entradas obsoletas eliminadas del historial", pruned),
        );
    }
}

pub fn show_history_cleared(out: &Output) {
    if !out.is_quiet() {
        out.print("[bold green]✓[/] Historial eliminado");
    }
}

pub fn show_summary(out: &Output, summary: &Summary) {
    if out.is_quiet() || !summary.has_work() {
        return;
    }

    let mut lines: Vec<String> = Vec::new();

    if summary.trash_count > 0 {
        lines.push(format!(
            "[bold green]✓[/] Movidos a la papelera: {}",
            summary.trash_count
        ));
    }
    if summary.permanent_count > 0 {
        lines.push(format!(
            "[bold green]✓[/] Eliminados permanentemente: {}",
            summary.permanent_count
        ));
    }
    if summary.restore_count > 0 {
        lines.push(format!(
            "[bold green]✓[/] Restaurados: {}",
            summary.restore_count
        ));
    }
    if summary.fail_count > 0 {
        lines.push(format!("[bold red]✗[/] Fallos: {}", summary.fail_count));
    }
    if summary.cancel_count > 0 {
        lines.push(format!("[yellow]⚠[/] Cancelados: {}", summary.cancel_count));
    }
    if summary.dry_run_count > 0 {
        lines.push(format!(
            "[bold cyan]Simulación[/] Acciones simuladas: {}",
            summary.dry_run_count
        ));
    }

    let content = crate::i18n::translate(out.lang, &lines.join("\n"));
    let rich_content = markup::render_or_plain(&content);
    let panel =
        Panel::from_rich_text(&rich_content, usize::MAX).title(out.t("Resumen de acciones"));
    out.console.print_renderable(&panel);
}

pub fn show_stats(out: &Output, stats: &domain::UsageStats) {
    if stats.count == 0 {
        show_no_history(out);
        return;
    }
    out.print("[bold]Estadísticas del historial[/]");
    out.print(&format!("  Entradas: {}", stats.count));
    out.console.print(&format!(
        "  Espacio total: {}",
        domain::format_size(stats.total_size)
    ));
    if let (Some(first), Some(last)) = (&stats.first_timestamp, &stats.last_timestamp) {
        out.console
            .print(&format!("  Rango: {} -> {}", first, last));
    }
    if stats.by_month.len() > 1 {
        out.print("  Por mes:");
        for (month, count, size) in &stats.by_month {
            out.print(&format!(
                "    {}: {} entradas, {}",
                month,
                count,
                domain::format_size(*size)
            ));
        }
    }
}

pub fn show_purge(out: &Output, outcome: &crate::trash::PurgeOutcome) {
    if outcome.entries.is_empty() {
        return;
    }
    if !out.is_quiet() {
        out.print(&format!(
            "[yellow]⚠[/] Papelera purgada: {} entradas eliminadas, {} liberados",
            outcome.entries.len(),
            domain::format_size(outcome.freed)
        ));
        for entry in &outcome.entries {
            out.print(&format!("  - {}", entry.original_path));
        }
    }
}

pub fn show_dry_run_purge(out: &Output, outcome: &crate::trash::PurgeOutcome) {
    if outcome.entries.is_empty() || out.is_quiet() {
        return;
    }
    out.print(&format!(
        "[bold cyan]Simulación[/] Se purgarían {} entradas antiguas, {} liberados",
        outcome.entries.len(),
        domain::format_size(outcome.freed)
    ));
    for entry in &outcome.entries {
        out.print(&format!("  - {}", entry.original_path));
    }
}

pub fn print_export(_out: &Output, content: &str) {
    print!("{}", content);
    let _ = io::stdout().flush();
}

pub fn show_imported(out: &Output, count: usize) {
    if !out.is_quiet() {
        out.console.print(&format!(
            "[bold green]✓[/] Importadas {} entradas del historial",
            count
        ));
    }
}

pub fn show_no_archives(out: &Output) {
    out.print("[yellow]⚠[/] No hay archivos para restaurar");
}

pub fn show_permanent_warning(out: &Output, path: impl AsRef<Path>, last: Option<bool>) {
    warn(out, "Esta acción no se puede deshacer");
    print!(
        "¿Está seguro de que desea eliminar permanentemente '{}'? (s/n){}: ",
        path.as_ref().display(),
        last_choice_suffix(last)
    );
    let _ = io::stdout().flush();
}

pub fn show_clear_history_warning(out: &Output, last: Option<bool>) {
    warn(out, "Se eliminará todo el historial de eliminaciones");
    print!("¿Está seguro? (s/n){}: ", last_choice_suffix(last));
    let _ = io::stdout().flush();
}

fn last_choice_suffix(last: Option<bool>) -> &'static str {
    match last {
        Some(true) => " [última elección: s]",
        Some(false) => " [última elección: n]",
        None => "",
    }
}

pub fn read_last_choice(path: &Path) -> Option<bool> {
    fs::read_to_string(path)
        .ok()
        .map(|value| value.trim().eq_ignore_ascii_case("s"))
}

pub fn write_last_choice(path: &Path, choice: bool) {
    let _ = fs::write(path, if choice { "s\n" } else { "n\n" });
}

pub fn parse_restore_selection(input: &str, count: usize) -> Result<Option<usize>, ()> {
    let trimmed = input.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("c")
        || trimmed.eq_ignore_ascii_case("cancelar")
    {
        return Ok(None);
    }
    match trimmed.parse::<usize>() {
        Ok(n) if n >= 1 && n <= count => Ok(Some(n - 1)),
        _ => Err(()),
    }
}

pub fn prompt_restore_selector(
    out: &Output,
    entries: &[domain::HistoryEntry],
) -> Result<Option<usize>, Error> {
    out.print("[bold]Elige el elemento a restaurar[/]");
    for (i, entry) in entries.iter().enumerate() {
        out.print(&format!(
            "  {}. {} ({}, {})",
            i + 1,
            entry.file_name,
            entry.timestamp,
            domain::format_size(entry.size)
        ));
    }
    loop {
        print!("Número a restaurar (Enter/c para cancelar): ");
        let _ = io::stdout().flush();
        let mut input = String::new();
        let bytes = io::stdin().read_line(&mut input)?;
        if bytes == 0 {
            warn(out, "Operación cancelada");
            return Ok(None);
        }
        match parse_restore_selection(&input, entries.len()) {
            Ok(Some(index)) => return Ok(Some(index)),
            Ok(None) => {
                warn(out, "Operación cancelada");
                return Ok(None);
            }
            Err(()) => error(out, "Selección inválida"),
        }
    }
}

pub fn show_force_confirmation_skipped(out: &Output) {
    if !out.is_quiet() {
        warn(out, "Confirmación omitida por --force/--yes");
    }
}

pub fn show_no_flag_cancelled(out: &Output) {
    if !out.is_quiet() {
        warn(out, "Operación cancelada por --no");
    }
}

pub fn confirm(out: &Output) -> Result<bool, Error> {
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let confirm = input.trim().eq_ignore_ascii_case("s");
    if !confirm {
        warn(out, "Operación cancelada");
    }
    Ok(confirm)
}

pub fn error(out: &Output, msg: impl AsRef<str>) {
    out.print(&format!("[bold red]✗[/] {}", msg.as_ref()));
}

pub fn warn(out: &Output, msg: impl AsRef<str>) {
    if !out.is_quiet() {
        out.print(&format!("[yellow]⚠[/] {}", msg.as_ref()));
    }
}

pub fn unknown_flag_with_suggestion(out: &Output, unknown: &str, suggestion: &str) {
    out.print(&format!(
        "[bold red]✗[/] Opción desconocida: '{}'. ¿Quizás quiso decir '{}'?",
        unknown, suggestion
    ));
}

pub fn unknown_flag(out: &Output, flag: &str) {
    out.print(&format!("[bold red]✗[/] Opción desconocida: '{}'", flag));
}

pub struct Spinner {
    frames: [char; 4],
    idx: usize,
    last_width: usize,
}

impl Spinner {
    pub fn new() -> Self {
        Spinner {
            frames: ['|', '/', '-', '\\'],
            idx: 0,
            last_width: 0,
        }
    }

    pub fn tick(&mut self, current: usize, total: usize, path: &Path) {
        let ch = self.frames[self.idx];
        self.idx = (self.idx + 1) % self.frames.len();
        let line = format!("{} [{}/{}] {}", ch, current, total, path.display());
        self.last_width = line.chars().count();
        eprint!("\r{}", line);
        let _ = io::stderr().flush();
    }

    pub fn clear(&self) {
        eprint!("\r{:w$}\r", "", w = self.last_width.max(60));
        let _ = io::stderr().flush();
    }

    pub fn finish(self) {
        eprintln!();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_restore_selection() {
        assert_eq!(parse_restore_selection("1", 3), Ok(Some(0)));
        assert_eq!(parse_restore_selection("3", 3), Ok(Some(2)));
        assert_eq!(parse_restore_selection("0", 3), Err(()));
        assert_eq!(parse_restore_selection("4", 3), Err(()));
        assert_eq!(parse_restore_selection("abc", 3), Err(()));
        assert_eq!(parse_restore_selection("", 3), Ok(None));
        assert_eq!(parse_restore_selection("c", 3), Ok(None));
    }

    #[test]
    fn test_last_choice_roundtrip() {
        let path =
            std::env::temp_dir().join(format!("del_test_last_choice_{}", std::process::id()));
        let _ = fs::remove_file(&path);
        assert_eq!(read_last_choice(&path), None);

        write_last_choice(&path, true);
        assert_eq!(read_last_choice(&path), Some(true));

        write_last_choice(&path, false);
        assert_eq!(read_last_choice(&path), Some(false));

        let _ = fs::remove_file(&path);
    }
}
