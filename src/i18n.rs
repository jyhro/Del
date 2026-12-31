//! Capa minima de localizacion. Espanol es el idioma por defecto.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Es,
    En,
}

impl Lang {
    pub fn from_env() -> Self {
        match std::env::var("DEL_LANG")
            .unwrap_or_default()
            .to_ascii_lowercase()
        {
            value if value.starts_with("en") => Lang::En,
            _ => Lang::Es,
        }
    }
}

const EN_PHRASES: &[(&str, &str)] = &[
    (
        "Elimina archivos y carpetas de forma segura",
        "Safely delete files and folders",
    ),
    ("Uso", "Usage"),
    ("Opciones", "Options"),
    (
        "Elimina permanentemente con confirmación",
        "Delete permanently with confirmation",
    ),
    (
        "Restaura el último elemento o el índice N",
        "Restore the last item or index N",
    ),
    (
        "Restaura en una carpeta distinta a la original",
        "Restore into a different folder",
    ),
    (
        "Muestra el historial de eliminaciones",
        "Show deletion history",
    ),
    (
        "Limpia el historial de eliminaciones",
        "Clear deletion history",
    ),
    (
        "Simula la acción sin modificar archivos",
        "Simulate without modifying files",
    ),
    (
        "Omite confirmaciones interactivas",
        "Skip interactive confirmations",
    ),
    (
        "Cancela sin preguntar (operaciones con confirmación)",
        "Cancel without asking (confirmed operations)",
    ),
    ("Muestra detalles adicionales", "Show additional details"),
    ("Silencia la salida normal", "Silence normal output"),
    (
        "Filtra historial por fecha YYYY-MM-DD o YYYYMMDD",
        "Filter history by date YYYY-MM-DD or YYYYMMDD",
    ),
    (
        "Filtra historial por nombre o ruta",
        "Filter history by name or path",
    ),
    (
        "Filtra historial por extensión",
        "Filter history by extension",
    ),
    (
        "Filtra historial por tamaño mínimo, ej. 10KB",
        "Filter history by minimum size, e.g. 10KB",
    ),
    (
        "Filtra historial por tamaño máximo, ej. 2MB",
        "Filter history by maximum size, e.g. 2MB",
    ),
    (
        "Filtra historial por tamaño exacto",
        "Filter history by exact size",
    ),
    (
        "Excluye objetivos que coincidan con el patrón",
        "Exclude targets matching the pattern",
    ),
    (
        "Purga la papelera si supera este tamaño",
        "Purge trash when it exceeds this size",
    ),
    (
        "Verifica la pasada de ceros en borrado permanente",
        "Verify the zero pass during permanent deletion",
    ),
    (
        "Exporta el historial (csv o json)",
        "Export history (csv or json)",
    ),
    (
        "Importa un historial CSV o JSON",
        "Import a CSV or JSON history",
    ),
    ("Muestra la versión", "Show version"),
    ("Muestra esta ayuda", "Show this help"),
    ("Historial de eliminaciones", "Deletion history"),
    ("Archivo", "File"),
    ("Fecha", "Date"),
    ("Tamaño", "Size"),
    ("No hay historial de eliminaciones", "No deletion history"),
    (
        "No hay entradas que coincidan con los filtros",
        "No entries match the filters",
    ),
    ("No hay archivos para restaurar", "No files to restore"),
    ("Movido a la papelera:", "Moved to trash:"),
    ("Restaurado en:", "Restored to:"),
    ("Eliminado permanentemente:", "Permanently deleted:"),
    ("Simulación", "Dry run"),
    ("Se movería a la papelera:", "Would move to trash:"),
    (
        "Se eliminaría permanentemente:",
        "Would permanently delete:",
    ),
    ("Se restauraría:", "Would restore:"),
    ("Se limpiarían", "Would clear"),
    ("entradas del historial", "history entries"),
    ("Historial eliminado", "History cleared"),
    ("Resumen de acciones", "Action summary"),
    ("Acciones simuladas:", "Simulated actions:"),
    ("Fallos:", "Failures:"),
    ("Cancelados:", "Cancelled:"),
    ("Restaurados:", "Restored:"),
    ("Eliminados permanentemente:", "Permanently deleted:"),
    ("Movidos a la papelera:", "Moved to trash:"),
    ("Operación cancelada", "Operation cancelled"),
    (
        "Confirmación omitida por --force/--yes",
        "Confirmation skipped by --force/--yes",
    ),
    (
        "Operación cancelada por --no",
        "Operation cancelled by --no",
    ),
    (
        "Entrada obsoleta eliminada del historial",
        "Stale history entry removed",
    ),
    ("Estadísticas del historial", "History statistics"),
    ("Entradas:", "Entries:"),
    ("Espacio total:", "Total size:"),
    ("Rango:", "Range:"),
    ("Por mes:", "By month:"),
    ("Papelera purgada:", "Trash purged:"),
    ("entradas eliminadas", "entries deleted"),
    ("liberados", "freed"),
    ("Se purgarían", "Would purge"),
    ("entradas antiguas", "old entries"),
    ("Importadas", "Imported"),
    (
        "Elige el elemento a restaurar",
        "Choose the item to restore",
    ),
    (
        "Número a restaurar (Enter/c para cancelar):",
        "Number to restore (Enter/c to cancel):",
    ),
    ("Selección inválida", "Invalid selection"),
    (
        "Esta acción no se puede deshacer",
        "This action cannot be undone",
    ),
    (
        "Se eliminará todo el historial de eliminaciones",
        "The entire deletion history will be removed",
    ),
    (
        "¿Está seguro de que desea eliminar permanentemente",
        "Are you sure you want to permanently delete",
    ),
    ("¿Está seguro?", "Are you sure?"),
    ("última elección: s", "last choice: s"),
    ("última elección: n", "last choice: n"),
    ("No existe", "Does not exist"),
    (
        "el borrado permanente sobrescribe archivos pero no garantiza eliminación forense en SSD, APFS/COW, snapshots o hard links; no cruza puntos de montaje.",
        "permanent deletion overwrites files but does not guarantee forensic erasure on SSD, APFS/COW, snapshots or hard links; it does not cross mount points.",
    ),
];

pub fn translate(lang: Lang, text: &str) -> String {
    match lang {
        Lang::Es => text.to_string(),
        Lang::En => {
            let mut result = text.to_string();
            for (es, en) in EN_PHRASES {
                if result.contains(es) {
                    result = result.replace(es, en);
                }
            }
            result
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spanish_is_default_and_unchanged() {
        assert_eq!(translate(Lang::Es, "Opciones"), "Opciones");
    }

    #[test]
    fn test_english_translation() {
        assert_eq!(translate(Lang::En, "Opciones"), "Options");
        assert!(translate(Lang::En, "Movido a la papelera: /tmp/a").starts_with("Moved to trash:"));
    }
}
