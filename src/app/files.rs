//! Lecture et écriture des documents sur le disque.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

pub fn read(path: &Path) -> io::Result<String> {
    fs::read_to_string(path)
}

/// Écrit `text` dans `path` sans jamais laisser un fichier à moitié écrit :
/// fichier temporaire caché dans le même dossier, puis renommage.
pub fn write(path: &Path, text: &str) -> io::Result<()> {
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "chemin sans nom de fichier"))?;
    let temp = path.with_file_name(format!(
        ".{}.{}.tmp",
        name.to_string_lossy(),
        std::process::id()
    ));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        if let Ok(meta) = fs::metadata(path) {
            fs::set_permissions(&temp, meta.permissions())?;
        }
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_replaces_the_file_and_leaves_no_temporary() {
        let dir = std::env::temp_dir().join(format!("cracotte-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("essai.crac");
        write(&path, "un").unwrap();
        write(&path, "deux").unwrap();
        assert_eq!(read(&path).unwrap(), "deux");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(&dir).unwrap();
    }
}
