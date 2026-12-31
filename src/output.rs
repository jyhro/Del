use rich_rust::markup;
use rich_rust::prelude::*;
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::domain::{self, Error, Summary};

const QUIET: u8 = 0;
const NORMAL: u8 = 1;
const VERBOSE: u8 = 2;
static VERBOSITY: AtomicU8 = AtomicU8::new(NORMAL);

pub fn set_verbosity(verbose: bool, quiet: bool) {
    let level = if quiet {
        QUIET
    } else if verbose {
        VERBOSE
    } else {
        NORMAL
    };
    VERBOSITY.store(level, Ordering::Relaxed);
}

fn is_quiet() -> bool {
    VERBOSITY.load(Ordering::Relaxed) == QUIET
}

fn is_verbose() -> bool {
    VERBOSITY.load(Ordering::Relaxed) == VERBOSE
}

pub fn verbose(console: &Console, msg: impl AsRef<str>) {
    if is_verbose() {
        console.print(&format!("[dim]{}[/]", msg.as_ref()));
    }
}

pub fn show_version(console: &Console) {
    console.print(&format!("[bold]del[/] v{}", env!("CARGO_PKG_VERSION")));
}

pub fn print_usage(console: &Console) {
    console.print("[bold]del[/] - Elimina archivos y carpetas de forma segura");
    console.print("");
    console.print("[bold]Uso[/]");
    console.print("  del <archivo/carpeta> ...");
    console.print("  del --permanent <archivo/carpeta> ...");
    console.print("  del --restore <N>");
    console.print("  del undo");
    console.print("  del --history <filtros>");
    console.print("  del --clear-history");
    console.print("");
    console.print("[bold]Opciones[/]");
    console.print("  -p, --permanent     Elimina permanentemente con confirmación");
    console.print("  -r, --restore <N>   Restaura el último elemento o el índice N");
    console.print("      --restore-to DIR Restaura en una carpeta distinta a la original");
    console.print("      --history       Muestra el historial de eliminaciones");
    console.print("      --clear-history Limpia el historial de eliminaciones");
    console.print("      --dry-run       Simula la acción sin modificar archivos");
    console.print("      --force, --yes  Omite confirmaciones interactivas");
    console.print("      --no            Cancela sin preguntar (operaciones con confirmación)");
    console.print("      --verbose       Muestra detalles adicionales");
    console.print("      --quiet         Silencia la salida normal");
    console.print("      --date FECHA    Filtra historial por fecha YYYY-MM-DD o YYYYMMDD");
    console.print("      --name TEXTO    Filtra historial por nombre o ruta");
    console.print("      --ext EXT       Filtra historial por extensión");
    console.print("      --min-size TAM  Filtra historial por tamaño mínimo, ej. 10KB");
    console.print("      --max-size TAM  Filtra historial por tamaño máximo, ej. 2MB");
    console.print("      --size TAM      Filtra historial por tamaño exacto");
    console.print("  -v, --version       Muestra la versión");
    console.print("  -h, --help          Muestra esta ayuda");
}

pub fn show_delete(console: &Console, dest: &Path) {
    if !is_quiet() {
        console.print(&format!(
            "[bold green]✓[/] Movido a la papelera: {}",
            dest.display()
        ));
    }
}

pub fn show_restore(console: &Console, dest: &Path) {
    if !is_quiet() {
        console.print(&format!(
            "[bold green]✓[/] Restaurado en: {}",
            dest.display()
        ));
    }
}

pub fn show_permanent_delete(console: &Console, path: &Path) {
    if !is_quiet() {
        console.print(&format!(
            "[bold green]✓[/] Eliminado permanentemente: {}",
            path.display()
        ));
    }
}

pub fn show_dry_run_delete(console: &Console, source: &Path, dest: &Path) {
    if !is_quiet() {
        console.print(&format!(
            "[bold cyan]Simulación[/] Se movería a la papelera: {} -> {}",
            source.display(),
            dest.display()
        ));
    }
}

pub fn show_dry_run_permanent(console: &Console, path: &Path) {
    if !is_quiet() {
        console.print(&format!(
            "[bold cyan]Simulación[/] Se eliminaría permanentemente: {}",
            path.display()
        ));
    }
}

pub fn show_dry_run_restore(console: &Console, source: &Path, dest: &Path) {
    if !is_quiet() {
        console.print(&format!(
            "[bold cyan]Simulación[/] Se restauraría: {} -> {}",
            source.display(),
            dest.display()
        ));
    }
}

pub fn show_dry_run_clear_history(console: &Console, count: usize) {
    if !is_quiet() {
        console.print(&format!(
            "[bold cyan]Simulación[/] Se limpiarían {} entradas del historial",
            count
        ));
    }
}

pub fn show_history(
    console: &Console,
    entries: &[domain::HistoryEntry],
    pruned: usize,
    dry_run: bool,
) {
    if entries.is_empty() {
        if pruned > 0 {
            if dry_run {
                warn(
                    console,
                    "No hay historial activo (entradas obsoletas detectadas; no se modificó el historial)",
                );
            } else {
                warn(
                    console,
                    "No hay historial de eliminaciones (entradas obsoletas eliminadas)",
                );
            }
        } else {
            show_no_history(console);
        }
        return;
    }

    let mut table = Table::new()
        .title("Historial de eliminaciones")
        .with_column(Column::new("#"))
        .with_column(Column::new("Archivo"))
        .with_column(Column::new("Fecha"))
        .with_column(Column::new("Tamaño").justify(JustifyMethod::Right));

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
        let idx_str = (i + 1).to_string();
        table.add_row_cells([
            idx_str.as_str(),
            entry.original_path.as_str(),
            formatted_ts.as_str(),
            size_str.as_str(),
        ]);
    }

    console.print_renderable(&table);

    show_history_pruned_warning(console, pruned, dry_run);
}

pub fn show_no_history(console: &Console) {
    console.print("[yellow]⚠[/] No hay historial de eliminaciones");
}

pub fn show_no_history_matches(console: &Console) {
    console.print("[yellow]⚠[/] No hay entradas que coincidan con los filtros");
}

pub fn show_history_pruned_warning(console: &Console, pruned: usize, dry_run: bool) {
    if pruned == 0 {
        return;
    }

    if dry_run {
        warn(
            console,
            format!(
                "{} entradas obsoletas detectadas (no eliminadas por --dry-run)",
                pruned
            ),
        );
    } else {
        warn(
            console,
            format!("{} entradas obsoletas eliminadas del historial", pruned),
        );
    }
}

pub fn show_history_cleared(console: &Console) {
    if !is_quiet() {
        console.print("[bold green]✓[/] Historial eliminado");
    }
}

pub fn show_summary(console: &Console, summary: &Summary) {
    if is_quiet() || !summary.has_work() {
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

    let content = lines.join("\n");
    let rich_content = markup::render_or_plain(&content);
    let panel = Panel::from_rich_text(&rich_content, usize::MAX).title("Resumen de acciones");
    console.print_renderable(&panel);
}

pub fn show_no_archives(console: &Console) {
    console.print("[yellow]⚠[/] No hay archivos para restaurar");
}

pub fn show_permanent_warning(console: &Console, path: impl AsRef<Path>) {
    warn(console, "Esta acción no se puede deshacer");
    print!(
        "¿Está seguro de que desea eliminar permanentemente '{}'? (s/n): ",
        path.as_ref().display()
    );
    let _ = io::stdout().flush();
}

pub fn show_clear_history_warning(console: &Console) {
    warn(console, "Se eliminará todo el historial de eliminaciones");
    print!("¿Está seguro? (s/n): ");
    let _ = io::stdout().flush();
}

pub fn show_force_confirmation_skipped(console: &Console) {
    if !is_quiet() {
        warn(console, "Confirmación omitida por --force/--yes");
    }
}

pub fn show_no_flag_cancelled(console: &Console) {
    if !is_quiet() {
        warn(console, "Operación cancelada por --no");
    }
}

pub fn confirm(console: &Console) -> Result<bool, Error> {
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let confirm = input.trim().eq_ignore_ascii_case("s");
    if !confirm {
        warn(console, "Operación cancelada");
    }
    Ok(confirm)
}

pub fn error(console: &Console, msg: impl AsRef<str>) {
    console.print(&format!("[bold red]✗[/] {}", msg.as_ref()));
}

pub fn warn(console: &Console, msg: impl AsRef<str>) {
    if !is_quiet() {
        console.print(&format!("[yellow]⚠[/] {}", msg.as_ref()));
    }
}

pub fn unknown_flag_with_suggestion(console: &Console, unknown: &str, suggestion: &str) {
    console.print(&format!(
        "[bold red]✗[/] Opción desconocida: '{}'. ¿Quizás quiso decir '{}'?",
        unknown, suggestion
    ));
}

pub fn unknown_flag(console: &Console, flag: &str) {
    console.print(&format!("[bold red]✗[/] Opción desconocida: '{}'", flag));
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
