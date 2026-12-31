//! Gestion de mover a la papelera y restaurar desde historial.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::domain::{
    Delete, DeleteOutcome, DeletePreview, Error, HistoryEntry, HistoryFilter, HistoryList,
    HistoryRepository, Restore, RestoreOutcome, RestorePreview, current_timestamp,
};

struct TrashDestination {
    file_name: OsString,
    timestamp: String,
    path: PathBuf,
}

/// Orquesta el movimiento a trash y el historial asociado.
pub struct TrashManager {
    pub trash_dir: PathBuf,
    pub history: Box<dyn HistoryRepository>,
}

impl TrashManager {
    /// Crea un gestor de papelera con su repositorio de historial.
    pub fn new(trash_dir: PathBuf, history: Box<dyn HistoryRepository>) -> Self {
        TrashManager { trash_dir, history }
    }

    /// Lee el historial y elimina entradas obsoletas si es necesario.
    fn read_history(&self, persist_pruned: bool) -> Result<(Vec<HistoryEntry>, usize), Error> {
        let entries = self.history.read_all()?;

        let pruned = crate::domain::prune_stale_entries(&entries);

        if pruned > 0 {
            let active: Vec<HistoryEntry> = entries
                .into_iter()
                .filter(|e| path_exists(Path::new(&e.trash_path)))
                .collect();
            if persist_pruned {
                self.history.replace_all(&active)?;
            }
            Ok((active, pruned))
        } else {
            Ok((entries, 0))
        }
    }

    fn list_history_with_pruning(
        &self,
        persist_pruned: bool,
    ) -> Result<(Vec<HistoryEntry>, usize), Error> {
        let list = self.list_history_with_filter(persist_pruned, &HistoryFilter::default())?;
        Ok((list.entries, list.pruned))
    }

    fn list_history_with_filter(
        &self,
        persist_pruned: bool,
        filter: &HistoryFilter,
    ) -> Result<HistoryList, Error> {
        let (mut entries, pruned) = self.read_history(persist_pruned)?;
        for entry in &mut entries {
            if entry.size == 0 {
                entry.size = calculate_item_size(Path::new(&entry.trash_path));
            }
        }

        let total_count = entries.len();
        if filter.is_active() {
            entries.retain(|entry| filter.matches(entry));
        }

        Ok(HistoryList {
            entries,
            pruned,
            total_count,
        })
    }

    /// Devuelve historial y cantidad de entradas obsoletas eliminadas.
    pub fn list_history(&self) -> Result<(Vec<HistoryEntry>, usize), Error> {
        self.list_history_with_pruning(true)
    }

    /// Devuelve historial filtrado y cantidad de entradas obsoletas eliminadas.
    pub fn list_history_filtered(&self, filter: &HistoryFilter) -> Result<HistoryList, Error> {
        self.list_history_with_filter(true, filter)
    }

    /// Devuelve historial sin persistir la limpieza de entradas obsoletas.
    pub fn preview_history(&self) -> Result<(Vec<HistoryEntry>, usize), Error> {
        self.list_history_with_pruning(false)
    }

    /// Devuelve historial filtrado sin persistir la limpieza de entradas obsoletas.
    pub fn preview_history_filtered(&self, filter: &HistoryFilter) -> Result<HistoryList, Error> {
        self.list_history_with_filter(false, filter)
    }

    /// Vacía el historial si existe.
    pub fn clear_history(&self) -> Result<(), Error> {
        if !self.history.exists() {
            return Err(Error::NoHistory);
        }
        self.history.replace_all(&[])?;
        Ok(())
    }

    /// Devuelve cuantas entradas se limpiarian del historial.
    pub fn preview_clear_history(&self) -> Result<usize, Error> {
        if !self.history.exists() {
            return Err(Error::NoHistory);
        }
        Ok(self.history.read_all()?.len())
    }

    /// Calcula el destino de papelera sin crear carpetas ni mover archivos.
    pub fn preview_delete(&self, path: &Path) -> Result<DeletePreview, Error> {
        let trash = self.build_trash_destination(path)?;

        Ok(DeletePreview::Trash {
            source: path.to_path_buf(),
            dest: trash.path,
        })
    }

    /// Calcula que entrada se restauraria y su destino sin mover archivos.
    pub fn preview_restore(&self, index: Option<usize>) -> Result<RestorePreview, Error> {
        self.preview_restore_with_target(index, None)
    }

    /// Como `preview_restore`, pero calculando el destino dentro de `target_dir`.
    pub fn preview_restore_to(
        &self,
        index: Option<usize>,
        target_dir: &Path,
    ) -> Result<RestorePreview, Error> {
        self.preview_restore_with_target(index, Some(target_dir))
    }

    fn preview_restore_with_target(
        &self,
        index: Option<usize>,
        target_dir: Option<&Path>,
    ) -> Result<RestorePreview, Error> {
        let (entries, _) = self.read_history(false)?;
        if entries.is_empty() {
            return Err(Error::NoHistory);
        }

        let index = index.unwrap_or(entries.len() - 1);
        if index >= entries.len() {
            return Err(Error::InvalidIndex {
                given: index + 1,
                count: entries.len(),
            });
        }

        let entry = &entries[index];
        let orig_path = Path::new(&entry.original_path);
        let trash_path = Path::new(&entry.trash_path);
        let dest = restore_destination_in(orig_path, target_dir)?;

        Ok(RestorePreview {
            source: trash_path.to_path_buf(),
            dest,
        })
    }

    fn build_trash_destination(&self, path: &Path) -> Result<TrashDestination, Error> {
        let file_name = path
            .file_name()
            .ok_or_else(|| Error::NoFileName(path.to_path_buf()))?
            .to_os_string();
        let timestamp = current_timestamp();
        let mut counter = 0usize;

        loop {
            let mut trash_name = file_name.clone();
            if counter == 0 {
                trash_name.push(format!("_{}", timestamp));
            } else {
                trash_name.push(format!("_{}_{}", timestamp, counter));
            }

            let trash_path = self.trash_dir.join(&trash_name);
            if !path_exists(&trash_path) {
                return Ok(TrashDestination {
                    file_name,
                    timestamp,
                    path: trash_path,
                });
            }

            counter += 1;
        }
    }
}

fn create_dir_all_private(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)
    }
    #[cfg(not(unix))]
    {
        fs::create_dir_all(path)
    }
}

fn copy_symlink(source: &Path, dest: &Path) -> io::Result<()> {
    let target = fs::read_link(source)?;
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, dest)
    }
    #[cfg(windows)]
    {
        if fs::metadata(source).map(|m| m.is_dir()).unwrap_or(false) {
            std::os::windows::fs::symlink_dir(target, dest)
        } else {
            std::os::windows::fs::symlink_file(target, dest)
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (target, dest);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "symlinks no soportados en esta plataforma",
        ))
    }
}

fn copy_recursive(source: &Path, dest: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(source)?;
    let file_type = metadata.file_type();

    if file_type.is_symlink() {
        return copy_symlink(source, dest);
    }

    if file_type.is_dir() {
        fs::create_dir(dest)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            copy_recursive(&entry.path(), &dest.join(entry.file_name()))?;
        }
        let _ = fs::set_permissions(dest, metadata.permissions());
        Ok(())
    } else if file_type.is_file() {
        fs::copy(source, dest)?;
        let _ = fs::set_permissions(dest, metadata.permissions());
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "tipo de archivo no soportado",
        ))
    }
}

fn remove_any(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_dir() && !metadata.file_type().is_symlink() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

/// Mueve un archivo o carpeta, con fallback de copia+borrado entre dispositivos.
fn move_path(source: &Path, dest: &Path) -> io::Result<()> {
    match fs::rename(source, dest) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            copy_recursive(source, dest)?;
            if let Err(e) = remove_any(source) {
                let _ = remove_any(dest);
                return Err(e);
            }
            Ok(())
        }
        Err(e) => Err(e),
    }
}

/// Calcula el tamano total de un archivo o carpeta.
fn calculate_item_size(path: &Path) -> u64 {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(_) => return 0,
    };

    if metadata.is_file() {
        return metadata.len();
    }

    if !metadata.is_dir() {
        return 0;
    }

    let entries = match fs::read_dir(path) {
        Ok(entries) => entries,
        Err(_) => return 0,
    };

    entries
        .filter_map(Result::ok)
        .map(|entry| calculate_item_size(&entry.path()))
        .sum()
}

fn path_exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

fn restore_destination_in(original: &Path, target_dir: Option<&Path>) -> Result<PathBuf, Error> {
    if let Some(dir) = target_dir {
        let file_name = original
            .file_name()
            .ok_or_else(|| Error::NoFileName(original.to_path_buf()))?;
        restore_destination(&dir.join(file_name))
    } else {
        restore_destination(original)
    }
}

fn restore_destination(original: &Path) -> Result<PathBuf, Error> {
    if !path_exists(original) {
        return Ok(original.to_path_buf());
    }

    let file_name = original
        .file_name()
        .ok_or_else(|| Error::NoFileName(original.to_path_buf()))?;
    let stem = original
        .file_stem()
        .map(|value| value.to_string_lossy())
        .unwrap_or_else(|| file_name.to_string_lossy());
    let extension = original.extension().map(|value| value.to_string_lossy());

    for counter in 0usize.. {
        let suffix = if counter == 0 {
            "_restaurado".to_string()
        } else {
            format!("_restaurado_{}", counter)
        };
        let candidate_name = match &extension {
            Some(ext) => format!("{}{}.{}", stem, suffix, ext),
            None => format!("{}{}", file_name.to_string_lossy(), suffix),
        };
        let candidate = original.with_file_name(candidate_name);

        if !path_exists(&candidate) {
            return Ok(candidate);
        }
    }

    unreachable!("el contador usize siempre produce candidatos");
}

impl Delete for TrashManager {
    fn delete(&self, path: &Path) -> Result<DeleteOutcome, Error> {
        if !self.trash_dir.exists() {
            create_dir_all_private(&self.trash_dir)?;
        }
        let trash = self.build_trash_destination(path)?;
        let size = calculate_item_size(path);

        move_path(path, &trash.path)?;

        let entry = HistoryEntry {
            original_path: path.display().to_string(),
            file_name: trash.file_name.to_string_lossy().to_string(),
            trash_path: trash.path.display().to_string(),
            timestamp: trash.timestamp,
            size,
        };

        let history_warning = match self.history.append(&entry) {
            Ok(()) => None,
            Err(e) => Some(format!(
                "Archivo movido a la papelera, pero no se pudo registrar en el historial: {}",
                e
            )),
        };

        Ok(DeleteOutcome::Trash {
            dest: trash.path,
            history_warning,
        })
    }
}

impl Restore for TrashManager {
    fn restore(&self) -> Result<RestoreOutcome, Error> {
        self.restore_with_target(None, None)
    }

    fn restore_by_index(&self, index: usize) -> Result<RestoreOutcome, Error> {
        self.restore_with_target(Some(index), None)
    }
}

impl TrashManager {
    /// Restaura el ultimo elemento o el indicado dentro de `target_dir`.
    pub fn restore_to(
        &self,
        index: Option<usize>,
        target_dir: &Path,
    ) -> Result<RestoreOutcome, Error> {
        self.restore_with_target(index, Some(target_dir))
    }

    fn restore_with_target(
        &self,
        index: Option<usize>,
        target_dir: Option<&Path>,
    ) -> Result<RestoreOutcome, Error> {
        let (entries, _) = self.read_history(true)?;
        if entries.is_empty() {
            return Err(Error::NoHistory);
        }
        let index = index.unwrap_or(entries.len() - 1);
        self.restore_from_entries(index, entries, target_dir)
    }

    fn restore_from_entries(
        &self,
        index: usize,
        mut entries: Vec<HistoryEntry>,
        target_dir: Option<&Path>,
    ) -> Result<RestoreOutcome, Error> {
        if index >= entries.len() {
            return Err(Error::InvalidIndex {
                given: index + 1,
                count: entries.len(),
            });
        }
        let entry = entries[index].clone();
        let orig_path = Path::new(&entry.original_path);
        let trash_path = Path::new(&entry.trash_path);

        if !path_exists(trash_path) {
            entries.remove(index);
            self.history.replace_all(&entries)?;
            return Ok(RestoreOutcome::StaleEntryRemoved);
        }

        if let Some(dir) = target_dir {
            fs::create_dir_all(dir)?;
        }
        let dest = restore_destination_in(orig_path, target_dir)?;

        move_path(trash_path, &dest)?;

        entries.remove(index);
        self.history.replace_all(&entries)?;

        Ok(RestoreOutcome::Restored { dest })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::FileHistoryRepository;

    fn temp_dir(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("del_test_trash_{}", name))
    }

    #[test]
    fn test_calculate_item_size_file() {
        let dir = std::env::temp_dir().join("del_test_size");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let file_path = dir.join("test.bin");
        let content = vec![0u8; 4096];
        fs::write(&file_path, &content).unwrap();

        let size = calculate_item_size(&file_path);
        assert_eq!(size, 4096);

        fs::remove_dir_all(&dir).unwrap_or(());
    }

    #[test]
    fn test_preview_delete_does_not_move_or_write_history() {
        let dir = temp_dir("preview_delete");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let file_path = dir.join("test.txt");
        let trash_dir = dir.join("trash");
        let history_path = dir.join("history");
        fs::write(&file_path, b"content").unwrap();

        let mgr = TrashManager::new(
            trash_dir.clone(),
            Box::new(FileHistoryRepository::new(history_path.clone())),
        );
        let preview = mgr.preview_delete(&file_path).unwrap();

        match preview {
            DeletePreview::Trash { source, dest } => {
                assert_eq!(source, file_path);
                assert!(dest.starts_with(&trash_dir));
            }
            other => panic!("expected trash preview, got {:?}", other),
        }
        assert!(file_path.exists());
        assert!(!trash_dir.exists());
        assert!(!history_path.exists());

        fs::remove_dir_all(&dir).unwrap_or(());
    }

    #[test]
    fn test_preview_history_does_not_prune_history_file() {
        let dir = temp_dir("preview_history");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let history_path = dir.join("history");
        let stale_entry = HistoryEntry {
            original_path: dir.join("original.txt").display().to_string(),
            file_name: "original.txt".to_string(),
            trash_path: dir.join("missing-trash.txt").display().to_string(),
            timestamp: "20260101_120000".to_string(),
            size: 10,
        };
        let repo = FileHistoryRepository::new(history_path.clone());
        repo.append(&stale_entry).unwrap();

        let mgr = TrashManager::new(dir.join("trash"), Box::new(repo));
        let (entries, pruned) = mgr.preview_history().unwrap();

        assert!(entries.is_empty());
        assert_eq!(pruned, 1);
        assert!(
            fs::read_to_string(&history_path)
                .unwrap()
                .contains("original.txt")
        );

        fs::remove_dir_all(&dir).unwrap_or(());
    }

    #[test]
    fn test_list_history_filtered_keeps_total_count() {
        let dir = temp_dir("filtered_history");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let txt_trash_path = dir.join("report.txt_20260101_120000");
        let log_trash_path = dir.join("system.log_20260102_120000");
        let history_path = dir.join("history");
        fs::write(&txt_trash_path, b"content").unwrap();
        fs::write(&log_trash_path, b"more content").unwrap();

        let repo = FileHistoryRepository::new(history_path.clone());
        repo.append(&HistoryEntry {
            original_path: dir.join("report.txt").display().to_string(),
            file_name: "report.txt".to_string(),
            trash_path: txt_trash_path.display().to_string(),
            timestamp: "20260101_120000".to_string(),
            size: 7,
        })
        .unwrap();
        repo.append(&HistoryEntry {
            original_path: dir.join("system.log").display().to_string(),
            file_name: "system.log".to_string(),
            trash_path: log_trash_path.display().to_string(),
            timestamp: "20260102_120000".to_string(),
            size: 12,
        })
        .unwrap();

        let mgr = TrashManager::new(dir.join("trash"), Box::new(repo));
        let (unfiltered_entries, unfiltered_pruned) = mgr.list_history().unwrap();
        assert_eq!(unfiltered_entries.len(), 2);
        assert_eq!(unfiltered_pruned, 0);

        let filter = HistoryFilter {
            extension: Some("txt".to_string()),
            ..HistoryFilter::default()
        };
        let list = mgr.list_history_filtered(&filter).unwrap();

        assert_eq!(list.total_count, 2);
        assert_eq!(list.entries.len(), 1);
        assert_eq!(list.entries[0].file_name, "report.txt");

        fs::remove_dir_all(&dir).unwrap_or(());
    }

    #[test]
    fn test_restore_destination_preserves_extension_and_avoids_collision() {
        let dir = temp_dir("restore_destination_collision");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let original_path = dir.join("report.txt");
        let first_collision = dir.join("report_restaurado.txt");
        fs::write(&original_path, b"current").unwrap();

        let first = restore_destination(&original_path).unwrap();
        assert_eq!(first, first_collision);

        fs::write(&first_collision, b"existing restore").unwrap();
        let second = restore_destination(&original_path).unwrap();
        assert_eq!(second, dir.join("report_restaurado_1.txt"));

        fs::remove_dir_all(&dir).unwrap_or(());
    }

    #[test]
    fn test_preview_restore_does_not_move_or_update_history() {
        let dir = temp_dir("preview_restore");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let trash_path = dir.join("trashed.txt_20260101_120000");
        let original_path = dir.join("restored.txt");
        let history_path = dir.join("history");
        fs::write(&trash_path, b"content").unwrap();

        let entry = HistoryEntry {
            original_path: original_path.display().to_string(),
            file_name: "restored.txt".to_string(),
            trash_path: trash_path.display().to_string(),
            timestamp: "20260101_120000".to_string(),
            size: 7,
        };
        let repo = FileHistoryRepository::new(history_path.clone());
        repo.append(&entry).unwrap();

        let mgr = TrashManager::new(dir.join("trash"), Box::new(repo));
        let preview = mgr.preview_restore(None).unwrap();

        assert_eq!(preview.source, trash_path);
        assert_eq!(preview.dest, original_path);
        assert!(preview.source.exists());
        assert!(
            fs::read_to_string(&history_path)
                .unwrap()
                .contains("restored.txt")
        );

        fs::remove_dir_all(&dir).unwrap_or(());
    }

    #[test]
    fn test_restore_to_different_directory() {
        let dir = temp_dir("restore_to");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let trash_path = dir.join("trashed.txt_20260101_120000");
        let target_dir = dir.join("dest");
        let history_path = dir.join("history");
        fs::write(&trash_path, b"content").unwrap();

        let repo = FileHistoryRepository::new(history_path.clone());
        repo.append(&HistoryEntry {
            original_path: dir.join("original.txt").display().to_string(),
            file_name: "original.txt".to_string(),
            trash_path: trash_path.display().to_string(),
            timestamp: "20260101_120000".to_string(),
            size: 7,
        })
        .unwrap();

        let mgr = TrashManager::new(dir.join("trash"), Box::new(repo));
        let preview = mgr.preview_restore_to(None, &target_dir).unwrap();
        assert_eq!(preview.dest, target_dir.join("original.txt"));

        let outcome = mgr.restore_to(None, &target_dir).unwrap();
        match outcome {
            RestoreOutcome::Restored { dest } => {
                assert_eq!(dest, target_dir.join("original.txt"));
                assert_eq!(fs::read(&dest).unwrap(), b"content");
            }
            other => panic!("expected restore, got {:?}", other),
        }
        assert!(!trash_path.exists());
        assert!(!history_path.exists() || fs::read_to_string(&history_path).unwrap().trim().is_empty());

        fs::remove_dir_all(&dir).unwrap_or(());
    }

    #[test]
    fn test_restore_to_avoids_collision() {
        let dir = temp_dir("restore_to_collision");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let trash_path = dir.join("trashed.txt_20260101_120000");
        let target_dir = dir.join("dest");
        let history_path = dir.join("history");
        fs::create_dir_all(&target_dir).unwrap();
        fs::write(&trash_path, b"new").unwrap();
        fs::write(target_dir.join("original.txt"), b"existing").unwrap();

        let repo = FileHistoryRepository::new(history_path.clone());
        repo.append(&HistoryEntry {
            original_path: dir.join("original.txt").display().to_string(),
            file_name: "original.txt".to_string(),
            trash_path: trash_path.display().to_string(),
            timestamp: "20260101_120000".to_string(),
            size: 3,
        })
        .unwrap();

        let mgr = TrashManager::new(dir.join("trash"), Box::new(repo));
        let outcome = mgr.restore_to(None, &target_dir).unwrap();
        match outcome {
            RestoreOutcome::Restored { dest } => {
                assert_eq!(dest, target_dir.join("original_restaurado.txt"));
                assert_eq!(fs::read(&dest).unwrap(), b"new");
            }
            other => panic!("expected restore, got {:?}", other),
        }

        fs::remove_dir_all(&dir).unwrap_or(());
    }

    #[test]
    fn test_delete_long_path_roundtrip() {
        use crate::domain::Delete;

        let dir = temp_dir("long_path");
        let _ = fs::remove_dir_all(&dir);
        let deep = dir
            .join("a".repeat(80))
            .join("b".repeat(80))
            .join("c".repeat(80));
        fs::create_dir_all(&deep).unwrap();
        let file_path = deep.join("d".repeat(80) + ".txt");
        fs::write(&file_path, b"long path").unwrap();

        let history_path = dir.join("history");
        let mgr = TrashManager::new(
            dir.join("trash"),
            Box::new(FileHistoryRepository::new(history_path)),
        );
        mgr.delete(&file_path).unwrap();
        assert!(!file_path.exists());

        match mgr.restore().unwrap() {
            RestoreOutcome::Restored { dest } => {
                assert_eq!(dest, file_path);
                assert_eq!(fs::read(&dest).unwrap(), b"long path");
            }
            other => panic!("expected restore, got {:?}", other),
        }

        fs::remove_dir_all(&dir).unwrap_or(());
    }

    #[cfg(unix)]
    #[test]
    fn test_delete_symlink_moves_link_not_target() {
        use crate::domain::Delete;
        use std::os::unix::fs::symlink;

        let dir = temp_dir("symlink");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let target = dir.join("target.txt");
        let link = dir.join("link.txt");
        fs::write(&target, b"keep me").unwrap();
        symlink(&target, &link).unwrap();

        let history_path = dir.join("history");
        let mgr = TrashManager::new(
            dir.join("trash"),
            Box::new(FileHistoryRepository::new(history_path)),
        );
        let outcome = mgr.delete(&link).unwrap();

        match outcome {
            DeleteOutcome::Trash { dest, .. } => {
                assert!(fs::symlink_metadata(&dest).unwrap().file_type().is_symlink());
            }
            other => panic!("expected trash outcome, got {:?}", other),
        }
        assert!(!link.exists());
        assert_eq!(fs::read(&target).unwrap(), b"keep me");

        fs::remove_dir_all(&dir).unwrap_or(());
    }

    #[cfg(unix)]
    #[test]
    fn test_delete_broken_symlink() {
        use crate::domain::Delete;
        use std::os::unix::fs::symlink;

        let dir = temp_dir("broken_symlink");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let link = dir.join("broken.txt");
        symlink(dir.join("does-not-exist"), &link).unwrap();

        let mgr = TrashManager::new(
            dir.join("trash"),
            Box::new(FileHistoryRepository::new(dir.join("history"))),
        );
        let outcome = mgr.delete(&link).unwrap();
        assert!(matches!(outcome, DeleteOutcome::Trash { .. }));
        assert!(fs::symlink_metadata(&link).is_err());

        let (entries, pruned) = mgr.list_history().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(pruned, 0);

        match mgr.restore().unwrap() {
            RestoreOutcome::Restored { dest } => {
                assert!(fs::symlink_metadata(&dest).unwrap().file_type().is_symlink());
            }
            other => panic!("expected restore, got {:?}", other),
        }

        fs::remove_dir_all(&dir).unwrap_or(());
    }

    #[test]
    fn test_move_path_moves_directory_with_nested_entries() {
        let dir = temp_dir("move_path");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("source").join("nested")).unwrap();
        fs::write(dir.join("source").join("root.txt"), b"root").unwrap();
        fs::write(dir.join("source").join("nested").join("child.txt"), b"child").unwrap();

        let dest = dir.join("dest");
        move_path(&dir.join("source"), &dest).unwrap();

        assert!(!dir.join("source").exists());
        assert_eq!(fs::read(dest.join("root.txt")).unwrap(), b"root");
        assert_eq!(fs::read(dest.join("nested").join("child.txt")).unwrap(), b"child");

        fs::remove_dir_all(&dir).unwrap_or(());
    }

    #[cfg(unix)]
    #[test]
    fn test_delete_permission_denied_keeps_file() {
        use crate::domain::Delete;
        use std::os::unix::fs::PermissionsExt;

        let dir = temp_dir("permission_denied");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file_path = dir.join("locked.txt");
        fs::write(&file_path, b"data").unwrap();

        fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
        let mgr = TrashManager::new(
            dir.join("trash"),
            Box::new(FileHistoryRepository::new(dir.join("history"))),
        );
        let result = mgr.delete(&file_path);
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();

        assert!(result.is_err());
        assert!(file_path.exists());

        fs::remove_dir_all(&dir).unwrap_or(());
    }
}
