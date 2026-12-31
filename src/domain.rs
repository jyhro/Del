//! Tipos de dominio y utilidades compartidas.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Entrada persistida del historial de eliminaciones.
#[derive(Clone, Debug)]
pub struct HistoryEntry {
    pub original_path: String,
    pub file_name: String,
    pub trash_path: String,
    pub timestamp: String,
    pub size: u64,
}

const RECORD_PREFIX: &str = "v2|";

fn encode_field(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '%' => encoded.push_str("%25"),
            '|' => encoded.push_str("%7C"),
            '\n' => encoded.push_str("%0A"),
            '\r' => encoded.push_str("%0D"),
            other => encoded.push(other),
        }
    }
    encoded
}

fn decode_field(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(byte) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                decoded.push(byte);
                i += 3;
                continue;
            }
        }
        decoded.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

impl HistoryEntry {
    pub fn from_record(line: &str) -> Option<Self> {
        if let Some(rest) = line.strip_prefix(RECORD_PREFIX) {
            let parts: Vec<&str> = rest.split('|').collect();
            if parts.len() != 5 {
                return None;
            }
            return Some(HistoryEntry {
                original_path: decode_field(parts[0]),
                file_name: decode_field(parts[1]),
                trash_path: decode_field(parts[2]),
                timestamp: decode_field(parts[3]),
                size: parts[4].parse().unwrap_or(0),
            });
        }

        let parts: Vec<&str> = line.split('|').collect();
        if parts.len() != 5 {
            return None;
        }

        Some(HistoryEntry {
            original_path: parts[0].to_string(),
            file_name: parts[1].to_string(),
            trash_path: parts[2].to_string(),
            timestamp: parts[3].to_string(),
            size: parts[4].parse().unwrap_or(0),
        })
    }

    pub fn to_record(&self) -> String {
        format!(
            "{}{}|{}|{}|{}|{}",
            RECORD_PREFIX,
            encode_field(&self.original_path),
            encode_field(&self.file_name),
            encode_field(&self.trash_path),
            encode_field(&self.timestamp),
            self.size
        )
    }
}

/// Filtros para listar y buscar en el historial.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HistoryFilter {
    pub date: Option<String>,
    pub name: Option<String>,
    pub extension: Option<String>,
    pub min_size: Option<u64>,
    pub max_size: Option<u64>,
}

impl HistoryFilter {
    pub fn is_active(&self) -> bool {
        self.date.is_some()
            || self.name.is_some()
            || self.extension.is_some()
            || self.min_size.is_some()
            || self.max_size.is_some()
    }

    pub fn matches(&self, entry: &HistoryEntry) -> bool {
        if let Some(date) = &self.date
            && !entry.timestamp.starts_with(date)
        {
            return false;
        }

        if let Some(name) = &self.name {
            let needle = name.to_lowercase();
            let file_name = entry.file_name.to_lowercase();
            let original_path = entry.original_path.to_lowercase();
            if !file_name.contains(&needle) && !original_path.contains(&needle) {
                return false;
            }
        }

        if let Some(extension) = &self.extension
            && !entry_matches_extension(entry, extension)
        {
            return false;
        }

        if let Some(min_size) = self.min_size
            && entry.size < min_size
        {
            return false;
        }

        if let Some(max_size) = self.max_size
            && entry.size > max_size
        {
            return false;
        }

        true
    }
}

/// Resultado de listar historial, incluyendo informacion de filtros.
pub struct HistoryList {
    pub entries: Vec<HistoryEntry>,
    pub indices: Vec<usize>,
    pub pruned: usize,
    pub total_count: usize,
}

impl HistoryList {
    pub fn unfiltered(entries: Vec<HistoryEntry>, pruned: usize) -> Self {
        let total_count = entries.len();
        let indices = (0..total_count).collect();
        HistoryList {
            entries,
            indices,
            pruned,
            total_count,
        }
    }
}

/// Errores de negocio y de IO expuestos por el dominio.
#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    InvalidIndex { given: usize, count: usize },
    NoHistory,
    NoFileName(PathBuf),
    InvalidFormat(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{}", e),
            Error::InvalidIndex { given, count } => {
                write!(
                    f,
                    "Índice inválido: solo hay {} entradas (recibido {})",
                    count, given
                )
            }
            Error::NoHistory => write!(f, "No hay historial de eliminaciones"),
            Error::NoFileName(p) => write!(
                f,
                "La ruta '{}' no tiene un nombre de archivo válido",
                p.display()
            ),
            Error::InvalidFormat(m) => write!(f, "Formato inválido: {}", m),
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

impl std::error::Error for Error {}

fn entry_matches_extension(entry: &HistoryEntry, extension: &str) -> bool {
    let expected = extension.trim_start_matches('.').to_lowercase();
    let candidates = [&entry.file_name, &entry.original_path];

    candidates.iter().any(|path| {
        Path::new(path)
            .extension()
            .map(|ext| ext.to_string_lossy().to_lowercase() == expected)
            .unwrap_or(false)
    })
}

/// Capacidad de eliminar un archivo o carpeta.
pub trait Delete {
    fn delete(&self, path: &Path) -> Result<DeleteOutcome, Error>;
}

/// Capacidad de restaurar desde el historial.
pub trait Restore {
    fn restore(&self) -> Result<RestoreOutcome, Error>;
    fn restore_by_index(&self, index: usize) -> Result<RestoreOutcome, Error>;
}

/// Abstraccion para persistir historial (DIP).
pub trait HistoryRepository {
    fn read_all(&self) -> Result<Vec<HistoryEntry>, Error>;
    fn append(&self, entry: &HistoryEntry) -> Result<(), Error>;
    fn replace_all(&self, entries: &[HistoryEntry]) -> Result<(), Error>;
    fn exists(&self) -> bool;
}

/// Resultado de una eliminacion.
#[derive(Debug)]
pub enum DeleteOutcome {
    Trash {
        dest: PathBuf,
        history_warning: Option<String>,
    },
    Permanent {
        path: PathBuf,
    },
}

/// Resultado previsto de una eliminacion en modo simulacion.
#[derive(Debug)]
pub enum DeletePreview {
    Trash { source: PathBuf, dest: PathBuf },
    Permanent { path: PathBuf },
}

/// Resultado de una restauracion.
#[derive(Debug)]
pub enum RestoreOutcome {
    Restored { dest: PathBuf },
    StaleEntryRemoved,
}

/// Resultado previsto de una restauracion en modo simulacion.
#[derive(Debug)]
pub struct RestorePreview {
    pub source: PathBuf,
    pub dest: PathBuf,
}

/// Contador de resultados para el resumen final.
pub struct Summary {
    pub trash_count: usize,
    pub permanent_count: usize,
    pub restore_count: usize,
    pub fail_count: usize,
    pub cancel_count: usize,
    pub dry_run_count: usize,
}

impl Summary {
    pub fn new() -> Self {
        Summary {
            trash_count: 0,
            permanent_count: 0,
            restore_count: 0,
            fail_count: 0,
            cancel_count: 0,
            dry_run_count: 0,
        }
    }

    pub fn record_delete(&mut self, outcome: &DeleteOutcome) {
        match outcome {
            DeleteOutcome::Trash { .. } => self.trash_count += 1,
            DeleteOutcome::Permanent { .. } => self.permanent_count += 1,
        }
    }

    pub fn record_restore(&mut self, outcome: &RestoreOutcome) {
        if let RestoreOutcome::Restored { .. } = outcome {
            self.restore_count += 1;
        }
    }

    pub fn record_fail(&mut self) {
        self.fail_count += 1;
    }

    pub fn record_cancel(&mut self) {
        self.cancel_count += 1;
    }

    pub fn record_dry_run(&mut self) {
        self.dry_run_count += 1;
    }

    pub fn has_work(&self) -> bool {
        self.trash_count > 0
            || self.permanent_count > 0
            || self.restore_count > 0
            || self.fail_count > 0
            || self.cancel_count > 0
            || self.dry_run_count > 0
    }
}

/// Formatea un tamano en unidades legibles.
pub fn format_size(size: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = size as f64;
    let mut unit = 0usize;
    while value >= 1_000.0 && unit < UNITS.len() - 1 {
        value /= 1_000.0;
        unit += 1;
    }
    if format!("{:.1}", value) == "1000.0" && unit < UNITS.len() - 1 {
        value /= 1_000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} B", size)
    } else {
        format!("{:.1} {}", value, UNITS[unit])
    }
}

/// Devuelve un timestamp UTC compacto compatible con los filtros YYYYMMDD.
pub fn current_timestamp() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0);

    format_unix_timestamp(seconds)
}

fn format_unix_timestamp(seconds: u64) -> String {
    let days = (seconds / 86_400) as i64;
    let seconds_of_day = seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    let hour = seconds_of_day / 3_600;
    let minute = (seconds_of_day % 3_600) / 60;
    let second = seconds_of_day % 60;

    format!("{year:04}{month:02}{day:02}_{hour:02}{minute:02}{second:02}")
}

fn civil_from_days(days_since_unix_epoch: i64) -> (i32, u32, u32) {
    let z = days_since_unix_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe as i32 + era as i32 * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };

    if month <= 2 {
        year += 1;
    }

    (year, month, day)
}

/// Estadisticas agregadas del historial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageStats {
    pub count: usize,
    pub total_size: u64,
    pub first_timestamp: Option<String>,
    pub last_timestamp: Option<String>,
    pub by_month: Vec<(String, usize, u64)>,
}

pub fn compute_stats(entries: &[HistoryEntry]) -> UsageStats {
    let total_size = entries.iter().map(|e| e.size).sum();
    let mut timestamps: Vec<&str> = entries.iter().map(|e| e.timestamp.as_str()).collect();
    timestamps.sort_unstable();
    let first_timestamp = timestamps.first().map(|s| s.to_string());
    let last_timestamp = timestamps.last().map(|s| s.to_string());

    let mut months: std::collections::BTreeMap<String, (usize, u64)> =
        std::collections::BTreeMap::new();
    for entry in entries {
        let month = entry
            .timestamp
            .get(0..6)
            .unwrap_or("desconocido")
            .to_string();
        let slot = months.entry(month).or_insert((0, 0));
        slot.0 += 1;
        slot.1 += entry.size;
    }
    let by_month = months
        .into_iter()
        .map(|(month, (count, size))| (month, count, size))
        .collect();

    UsageStats {
        count: entries.len(),
        total_size,
        first_timestamp,
        last_timestamp,
        by_month,
    }
}

/// Cuenta cuantas entradas del historial ya no existen en trash.
pub fn prune_stale_entries(entries: &[HistoryEntry]) -> usize {
    let before = entries.len();
    let after = entries
        .iter()
        .filter(|e| std::fs::symlink_metadata(&e.trash_path).is_ok())
        .count();
    before - after
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_history_entry() -> HistoryEntry {
        HistoryEntry {
            original_path: "/home/user/report.TXT".to_string(),
            file_name: "report.TXT".to_string(),
            trash_path: "/home/user/.local/share/Trash/report.TXT_20260523_143022".to_string(),
            timestamp: "20260523_143022".to_string(),
            size: 1_500,
        }
    }

    #[test]
    fn test_format_size_bytes() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1), "1 B");
        assert_eq!(format_size(999), "999 B");
    }

    #[test]
    fn test_format_size_kb() {
        assert_eq!(format_size(1_000), "1.0 KB");
        assert_eq!(format_size(1_500), "1.5 KB");
        assert_eq!(format_size(999_999), "1.0 MB");
    }

    #[test]
    fn test_format_size_mb() {
        assert_eq!(format_size(1_000_000), "1.0 MB");
        assert_eq!(format_size(2_500_000), "2.5 MB");
        assert_eq!(format_size(999_999_999), "1.0 GB");
    }

    #[test]
    fn test_format_size_gb() {
        assert_eq!(format_size(1_000_000_000), "1.0 GB");
        assert_eq!(format_size(3_700_000_000), "3.7 GB");
    }

    #[test]
    fn test_format_unix_timestamp_epoch() {
        assert_eq!(format_unix_timestamp(0), "19700101_000000");
    }

    #[test]
    fn test_format_unix_timestamp_known_date() {
        assert_eq!(format_unix_timestamp(946_684_799), "19991231_235959");
        assert_eq!(format_unix_timestamp(946_684_800), "20000101_000000");
    }

    #[test]
    fn test_prune_stale_entries_all_stale() {
        let entries = vec![HistoryEntry {
            original_path: "/tmp/test.txt".to_string(),
            file_name: "test.txt".to_string(),
            trash_path: "/nonexistent/path.txt".to_string(),
            timestamp: "20260523_143022".to_string(),
            size: 100,
        }];
        let pruned = prune_stale_entries(&entries);
        assert_eq!(pruned, 1);
    }

    #[test]
    fn test_prune_stale_entries_none_stale() {
        let trash_dir = std::env::temp_dir().join("del_test_prune");
        let _ = std::fs::remove_dir_all(&trash_dir);
        std::fs::create_dir_all(&trash_dir).unwrap();

        let file_path = trash_dir.join("existing.txt");
        std::fs::write(&file_path, b"hello").unwrap();

        let entries = vec![HistoryEntry {
            original_path: "/tmp/test.txt".to_string(),
            file_name: "test.txt".to_string(),
            trash_path: file_path.display().to_string(),
            timestamp: "20260523_143022".to_string(),
            size: 5,
        }];
        let pruned = prune_stale_entries(&entries);
        assert_eq!(pruned, 0);

        std::fs::remove_dir_all(&trash_dir).unwrap_or(());
    }

    #[test]
    fn test_error_display() {
        let err = Error::InvalidIndex { given: 5, count: 3 };
        assert_eq!(
            err.to_string(),
            "Índice inválido: solo hay 3 entradas (recibido 5)"
        );
    }

    #[test]
    fn test_error_from_io() {
        let io_err = io::Error::new(io::ErrorKind::NotFound, "file not found");
        let err: Error = io_err.into();
        assert!(matches!(err, Error::Io(_)));
    }

    #[test]
    fn test_history_filter_empty_matches_all() {
        let filter = HistoryFilter::default();
        assert!(filter.matches(&sample_history_entry()));
        assert!(!filter.is_active());
    }

    #[test]
    fn test_history_filter_matches_date() {
        let entry = sample_history_entry();
        let filter = HistoryFilter {
            date: Some("20260523".to_string()),
            ..HistoryFilter::default()
        };
        assert!(filter.matches(&entry));

        let filter = HistoryFilter {
            date: Some("20260524".to_string()),
            ..HistoryFilter::default()
        };
        assert!(!filter.matches(&entry));
    }

    #[test]
    fn test_history_filter_matches_name_case_insensitive() {
        let entry = sample_history_entry();
        let filter = HistoryFilter {
            name: Some("REPORT".to_string()),
            ..HistoryFilter::default()
        };
        assert!(filter.matches(&entry));

        let filter = HistoryFilter {
            name: Some("invoice".to_string()),
            ..HistoryFilter::default()
        };
        assert!(!filter.matches(&entry));
    }

    #[test]
    fn test_history_filter_matches_extension_without_dot() {
        let entry = sample_history_entry();
        let filter = HistoryFilter {
            extension: Some("txt".to_string()),
            ..HistoryFilter::default()
        };
        assert!(filter.matches(&entry));

        let filter = HistoryFilter {
            extension: Some("pdf".to_string()),
            ..HistoryFilter::default()
        };
        assert!(!filter.matches(&entry));
    }

    #[test]
    fn test_history_filter_matches_size_range() {
        let entry = sample_history_entry();
        let filter = HistoryFilter {
            min_size: Some(1_000),
            max_size: Some(2_000),
            ..HistoryFilter::default()
        };
        assert!(filter.matches(&entry));

        let filter = HistoryFilter {
            min_size: Some(2_000),
            ..HistoryFilter::default()
        };
        assert!(!filter.matches(&entry));
    }

    #[test]
    fn test_summary_records_dry_run() {
        let mut summary = Summary::new();
        assert!(!summary.has_work());

        summary.record_dry_run();

        assert_eq!(summary.dry_run_count, 1);
        assert!(summary.has_work());
    }

    #[test]
    fn test_history_entry_roundtrip() {
        let entry = HistoryEntry {
            original_path: "/home/user/file.txt".to_string(),
            file_name: "file.txt".to_string(),
            trash_path: "/home/user/.local/share/Trash/file.txt_20260523_143022".to_string(),
            timestamp: "20260523_143022".to_string(),
            size: 12345,
        };

        let serialized = entry.to_record();

        let parts: Vec<&str> = serialized.split('|').collect();
        assert_eq!(parts.len(), 6);
        assert_eq!(parts[0], "v2");
        assert_eq!(parts[1], "/home/user/file.txt");
        assert_eq!(parts[2], "file.txt");
        assert_eq!(parts[4], "20260523_143022");
        assert_eq!(parts[5], "12345");

        let deserialized = HistoryEntry::from_record(&serialized).unwrap();

        assert_eq!(entry.original_path, deserialized.original_path);
        assert_eq!(entry.file_name, deserialized.file_name);
        assert_eq!(entry.trash_path, deserialized.trash_path);
        assert_eq!(entry.timestamp, deserialized.timestamp);
        assert_eq!(entry.size, deserialized.size);
    }

    #[test]
    fn test_history_entry_escapes_delimiters_and_newlines() {
        let entry = HistoryEntry {
            original_path: "/tmp/a|b\nc%d.txt".to_string(),
            file_name: "a|b\nc%d.txt".to_string(),
            trash_path: "/tmp/trash/a|b_20260101_120000".to_string(),
            timestamp: "20260101_120000".to_string(),
            size: 99,
        };

        let serialized = entry.to_record();
        assert!(serialized.starts_with("v2|"));
        assert_eq!(serialized.matches('|').count(), 5);

        let deserialized = HistoryEntry::from_record(&serialized).unwrap();
        assert_eq!(entry.original_path, deserialized.original_path);
        assert_eq!(entry.file_name, deserialized.file_name);
        assert_eq!(entry.trash_path, deserialized.trash_path);
        assert_eq!(entry.size, deserialized.size);
    }

    #[test]
    fn test_compute_stats_summarizes_history() {
        let entries = vec![
            HistoryEntry {
                original_path: "/tmp/a".to_string(),
                file_name: "a".to_string(),
                trash_path: "/tmp/t/a".to_string(),
                timestamp: "20260101_120000".to_string(),
                size: 100,
            },
            HistoryEntry {
                original_path: "/tmp/b".to_string(),
                file_name: "b".to_string(),
                trash_path: "/tmp/t/b".to_string(),
                timestamp: "20260201_120000".to_string(),
                size: 250,
            },
        ];
        let stats = compute_stats(&entries);
        assert_eq!(stats.count, 2);
        assert_eq!(stats.total_size, 350);
        assert_eq!(stats.first_timestamp.as_deref(), Some("20260101_120000"));
        assert_eq!(stats.last_timestamp.as_deref(), Some("20260201_120000"));
        assert_eq!(stats.by_month.len(), 2);
        assert_eq!(stats.by_month[0], ("202601".to_string(), 1, 100));
    }

    #[test]
    fn test_history_entry_reads_legacy_record() {
        let legacy =
            "/home/user/file.txt|file.txt|/trash/file.txt_20260101_120000|20260101_120000|42";
        let entry = HistoryEntry::from_record(legacy).unwrap();
        assert_eq!(entry.original_path, "/home/user/file.txt");
        assert_eq!(entry.file_name, "file.txt");
        assert_eq!(entry.trash_path, "/trash/file.txt_20260101_120000");
        assert_eq!(entry.timestamp, "20260101_120000");
        assert_eq!(entry.size, 42);
    }
}
