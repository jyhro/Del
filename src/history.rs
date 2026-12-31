//! Persistencia del historial en archivo delimitado por '|'.

use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use crate::domain::{Error, HistoryEntry, HistoryRepository};

/// Implementacion de historial basada en archivo de texto.
pub struct FileHistoryRepository {
    pub history_file: PathBuf,
}

impl FileHistoryRepository {
    /// Crea un repositorio de historial usando la ruta indicada.
    pub fn new(history_file: PathBuf) -> Self {
        FileHistoryRepository { history_file }
    }

    fn lock_path(&self) -> PathBuf {
        let name = self
            .history_file
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| "del_history".to_string());
        self.history_file
            .with_file_name(format!(".{}.lock", name))
    }

    fn acquire_lock(&self) -> Result<fs::File, Error> {
        ensure_parent_dir(&self.history_file)?;
        let lock_path = self.lock_path();
        let mut options = fs::OpenOptions::new();
        options.create(true).read(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let lock_file = options.open(lock_path)?;
        lock_file.lock()?;
        Ok(lock_file)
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

fn ensure_parent_dir(path: &Path) -> Result<(), Error> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        create_dir_all_private(parent)?;
    }

    Ok(())
}

fn write_entry(file: &mut impl Write, entry: &HistoryEntry) -> Result<(), Error> {
    writeln!(file, "{}", entry.to_record())?;
    Ok(())
}

impl HistoryRepository for FileHistoryRepository {
    fn exists(&self) -> bool {
        self.history_file.exists()
    }

    fn read_all(&self) -> Result<Vec<HistoryEntry>, Error> {
        let _lock = self.acquire_lock()?;
        let content = match fs::read_to_string(&self.history_file) {
            Ok(c) => c,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(Error::Io(e)),
        };

        let entries: Vec<HistoryEntry> = content
            .lines()
            .filter(|line| !line.is_empty())
            .filter_map(HistoryEntry::from_record)
            .collect();

        Ok(entries)
    }

    fn append(&self, entry: &HistoryEntry) -> Result<(), Error> {
        let _lock = self.acquire_lock()?;
        let mut options = fs::OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&self.history_file)?;
        write_entry(&mut file, entry)?;
        file.flush()?;
        file.sync_all()?;
        Ok(())
    }

    fn replace_all(&self, entries: &[HistoryEntry]) -> Result<(), Error> {
        let _lock = self.acquire_lock()?;
        let name = self
            .history_file
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| "del_history".to_string());
        let temp_path = self.history_file.with_file_name(format!(
            ".{}.tmp.{}",
            name,
            std::process::id()
        ));

        let result = (|| -> Result<(), Error> {
            let mut options = fs::OpenOptions::new();
            options.create(true).write(true).truncate(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let file = options.open(&temp_path)?;
            let mut writer = BufWriter::new(file);
            for entry in entries {
                write_entry(&mut writer, entry)?;
            }
            writer.flush()?;
            writer.get_ref().sync_all()?;
            drop(writer);
            fs::rename(&temp_path, &self.history_file)?;
            Ok(())
        })();

        if result.is_err() {
            let _ = fs::remove_file(&temp_path);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_history_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("del_test_history_{}", name))
    }

    fn sample_entry() -> HistoryEntry {
        HistoryEntry {
            original_path: "/home/user/file.txt".to_string(),
            file_name: "file.txt".to_string(),
            trash_path: "/home/user/.local/share/Trash/file.txt_20260101_120000".to_string(),
            timestamp: "20260101_120000".to_string(),
            size: 4096,
        }
    }

    #[test]
    fn test_read_all_empty_file() {
        let path = temp_history_path("empty");
        let _ = fs::remove_file(&path);
        fs::write(&path, "").unwrap();

        let repo = FileHistoryRepository::new(path.clone());
        let entries = repo.read_all().unwrap();
        assert!(entries.is_empty());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_read_all_nonexistent_file() {
        let path = temp_history_path("nonexistent");
        let _ = fs::remove_file(&path);

        let repo = FileHistoryRepository::new(path);
        let entries = repo.read_all().unwrap();
        assert!(entries.is_empty());
    }

    #[test]
    fn test_append_and_read_all() {
        let path = temp_history_path("append");
        let _ = fs::remove_file(&path);

        let repo = FileHistoryRepository::new(path.clone());
        let entry = sample_entry();
        repo.append(&entry).unwrap();

        let entries = repo.read_all().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].original_path, "/home/user/file.txt");
        assert_eq!(entries[0].size, 4096);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_replace_all() {
        let path = temp_history_path("replace");
        let _ = fs::remove_file(&path);

        let repo = FileHistoryRepository::new(path.clone());
        let repo2 = FileHistoryRepository::new(path.clone());

        repo.append(&sample_entry()).unwrap();

        let entries = repo2.read_all().unwrap();
        assert_eq!(entries.len(), 1);

        repo2.replace_all(&[]).unwrap();

        let entries = repo2.read_all().unwrap();
        assert!(entries.is_empty());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_append_and_read_special_characters() {
        let path = temp_history_path("special");
        let _ = fs::remove_file(&path);

        let repo = FileHistoryRepository::new(path.clone());
        let entry = HistoryEntry {
            original_path: "/tmp/a|b\nc%25.txt".to_string(),
            file_name: "a|b\nc%25.txt".to_string(),
            trash_path: "/tmp/trash/a|b_20260101_120000".to_string(),
            timestamp: "20260101_120000".to_string(),
            size: 7,
        };
        repo.append(&entry).unwrap();

        let entries = repo.read_all().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].original_path, entry.original_path);
        assert_eq!(entries[0].file_name, entry.file_name);
        assert_eq!(entries[0].trash_path, entry.trash_path);

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn test_exists() {
        let path = temp_history_path("exists");
        let _ = fs::remove_file(&path);

        let repo = FileHistoryRepository::new(path.clone());
        assert!(!repo.exists());

        fs::write(&path, "").unwrap();
        assert!(repo.exists());

        let _ = fs::remove_file(&path);
    }
}
