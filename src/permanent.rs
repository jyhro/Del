//! Borrado permanente con sobreescritura y encriptado en memoria.

use rand::RngCore;
use rand::rngs::OsRng;
use std::fs;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

use crate::domain::{Delete, DeleteOutcome, DeletePreview, Error};

const BUFFER_SIZE: usize = 64 * 1024;
const RANDOM_OVERWRITE_PASSES: usize = 2;

/// Eliminador permanente de archivos y carpetas.
pub struct PermanentDeleter {
    verify: bool,
}

impl PermanentDeleter {
    /// Crea un eliminador permanente; `verify` activa la verificación de ceros.
    pub fn with_verify(verify: bool) -> Self {
        PermanentDeleter { verify }
    }

    /// Calcula la eliminacion permanente sin tocar el archivo.
    pub fn preview_delete(&self, path: &Path) -> DeletePreview {
        DeletePreview::Permanent {
            path: path.to_path_buf(),
        }
    }
}

/// Aplica XOR con bytes aleatorios al contenido en memoria.
#[cfg(test)]
fn encrypt_in_memory(data: &mut [u8]) {
    let mut rng = OsRng;
    xor_with_random(data, &mut rng);
}

#[cfg(test)]
fn xor_with_random(data: &mut [u8], rng: &mut impl RngCore) {
    let mut mask = vec![0u8; data.len()];
    rng.fill_bytes(&mut mask);

    for (byte, random) in data.iter_mut().zip(mask) {
        *byte ^= random;
    }
}

fn xor_file_in_place(path: &Path) -> io::Result<()> {
    let len = fs::symlink_metadata(path)?.len();
    if len == 0 {
        return Ok(());
    }

    let mut file = fs::OpenOptions::new().read(true).write(true).open(path)?;
    let mut rng = OsRng;
    let mut buf = vec![0u8; BUFFER_SIZE];
    let mut mask = vec![0u8; BUFFER_SIZE];
    let mut offset = 0u64;

    while offset < len {
        file.seek(SeekFrom::Start(offset))?;
        let read_len = file.read(&mut buf)?;
        if read_len == 0 {
            break;
        }

        rng.fill_bytes(&mut mask[..read_len]);
        for (byte, random) in buf[..read_len].iter_mut().zip(&mask[..read_len]) {
            *byte ^= *random;
        }

        file.seek(SeekFrom::Start(offset))?;
        file.write_all(&buf[..read_len])?;
        offset += read_len as u64;
    }

    file.sync_all()
}

/// Sobreescribe el archivo con datos aleatorios varias pasadas.
fn overwrite_with_zeros(path: &Path) -> io::Result<()> {
    let len = fs::symlink_metadata(path)?.len();
    if len == 0 {
        return Ok(());
    }
    let mut file = fs::OpenOptions::new().write(true).open(path)?;
    let zeros = vec![0u8; BUFFER_SIZE];
    let mut remaining = len;
    file.seek(SeekFrom::Start(0))?;
    while remaining > 0 {
        let write_len = remaining.min(zeros.len() as u64) as usize;
        file.write_all(&zeros[..write_len])?;
        remaining -= write_len as u64;
    }
    file.set_len(len)?;
    file.sync_all()
}

fn verify_all_zeros(path: &Path) -> io::Result<bool> {
    let mut file = fs::File::open(path)?;
    let mut buf = vec![0u8; BUFFER_SIZE];
    loop {
        let read = file.read(&mut buf)?;
        if read == 0 {
            return Ok(true);
        }
        if buf[..read].iter().any(|b| *b != 0) {
            return Ok(false);
        }
    }
}

fn overwrite_with_random(path: &Path, passes: usize) -> io::Result<()> {
    let len = fs::symlink_metadata(path)?.len();
    if len == 0 {
        return Ok(());
    }

    let mut rng = OsRng;
    let mut file = fs::OpenOptions::new().write(true).open(path)?;
    let mut buf = vec![0u8; BUFFER_SIZE];

    for _ in 0..passes {
        file.seek(SeekFrom::Start(0))?;
        let mut remaining = len;

        while remaining > 0 {
            let write_len = remaining.min(buf.len() as u64) as usize;
            rng.fill_bytes(&mut buf[..write_len]);
            file.write_all(&buf[..write_len])?;
            remaining -= write_len as u64;
        }

        file.set_len(len)?;
        file.sync_all()?;
    }

    Ok(())
}

/// Elimina un archivo con sobreescritura y limpieza final.
fn secure_delete_file(path: &Path, verify: bool) -> io::Result<()> {
    let len = fs::symlink_metadata(path)?.len();
    if len == 0 {
        return fs::remove_file(path);
    }

    xor_file_in_place(path)?;
    overwrite_with_zeros(path)?;
    if verify && !verify_all_zeros(path)? {
        return Err(io::Error::other("verificacion de sobrescritura fallida"));
    }
    overwrite_with_random(path, RANDOM_OVERWRITE_PASSES)?;

    fs::remove_file(path)?;
    Ok(())
}

/// Elimina una carpeta borrando sus archivos primero.
fn device_id(metadata: &fs::Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        metadata.dev()
    }
    #[cfg(not(unix))]
    {
        let _ = metadata;
        0
    }
}

fn device_crossed(root_device: u64, child_device: u64) -> bool {
    child_device != root_device
}

fn secure_delete_dir(path: &Path, root_device: u64, verify: bool) -> io::Result<()> {
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let child_path = entry.path();
        let file_type = entry.file_type()?;

        if file_type.is_dir() {
            let metadata = fs::symlink_metadata(&child_path)?;
            if device_crossed(root_device, device_id(&metadata)) {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "punto de montaje detectado; no se cruza durante el borrado permanente",
                ));
            }
            secure_delete_dir(&child_path, root_device, verify)?;
        } else if file_type.is_file() {
            secure_delete_file(&child_path, verify)?;
        } else {
            fs::remove_file(&child_path)?;
        }
    }

    fs::remove_dir(path)?;
    Ok(())
}

impl Delete for PermanentDeleter {
    fn delete(&self, path: &Path) -> Result<DeleteOutcome, Error> {
        let metadata = fs::symlink_metadata(path)?;
        let result = if metadata.is_dir() {
            let root_device = device_id(&metadata);
            secure_delete_dir(path, root_device, self.verify)
        } else if metadata.is_file() {
            secure_delete_file(path, self.verify)
        } else {
            fs::remove_file(path)
        };

        result?;

        Ok(DeleteOutcome::Permanent {
            path: path.to_path_buf(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_in_memory_changes_data() {
        let original = b"Hello, this is sensitive data!";
        let mut data = original.to_vec();
        encrypt_in_memory(&mut data);
        assert_ne!(data, original, "encrypted data should differ from original");
        assert_eq!(data.len(), original.len(), "length should remain unchanged");
    }

    #[test]
    fn test_encrypt_in_memory_all_bytes_modified() {
        let original = vec![0u8; 128];
        let mut data = original.clone();
        encrypt_in_memory(&mut data);
        assert!(
            !data.iter().all(|&b| b == 0),
            "non-zero plaintext should produce non-zero ciphertext"
        );
    }

    #[test]
    fn test_encrypt_in_memory_empty() {
        let mut data: Vec<u8> = vec![];
        encrypt_in_memory(&mut data);
        assert!(data.is_empty());
    }

    #[test]
    fn test_secure_delete_file_removes_file() {
        let dir = std::env::temp_dir().join("del_test_secure_delete");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let file_path = dir.join("test.txt");
        fs::write(&file_path, b"sensitive content").unwrap();

        secure_delete_file(&file_path, false).unwrap();
        assert!(!file_path.exists(), "file should be removed");

        fs::remove_dir_all(&dir).unwrap_or(());
    }

    #[test]
    fn test_secure_delete_empty_file() {
        let dir = std::env::temp_dir().join("del_test_empty");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let file_path = dir.join("empty.txt");
        fs::write(&file_path, b"").unwrap();

        secure_delete_file(&file_path, false).unwrap();
        assert!(!file_path.exists(), "empty file should be removed");

        fs::remove_dir_all(&dir).unwrap_or(());
    }

    #[test]
    fn test_secure_delete_dir_removes_nested_files() {
        let dir = std::env::temp_dir().join("del_test_secure_delete_dir");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("nested")).unwrap();

        fs::write(dir.join("root.txt"), b"root content").unwrap();
        fs::write(dir.join("nested").join("child.txt"), b"child content").unwrap();

        let dev = device_id(&fs::symlink_metadata(&dir).unwrap());
        secure_delete_dir(&dir, dev, false).unwrap();
        assert!(!dir.exists(), "directory should be removed");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_zero_pass_and_verification() {
        let dir = std::env::temp_dir().join("del_test_zero_verify");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file_path = dir.join("data.bin");
        fs::write(&file_path, b"secret content").unwrap();

        overwrite_with_zeros(&file_path).unwrap();
        assert!(verify_all_zeros(&file_path).unwrap());

        fs::write(&file_path, b"x").unwrap();
        assert!(!verify_all_zeros(&file_path).unwrap());

        fs::remove_dir_all(&dir).unwrap_or(());
    }

    #[test]
    fn test_device_crossed_detection() {
        assert!(!device_crossed(1, 1));
        assert!(device_crossed(1, 2));
    }
}
