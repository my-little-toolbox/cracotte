//! Derniers fichiers ouverts, proposés par la page d'accueil :
//! `$XDG_STATE_HOME/cracotte/recent-files`, un chemin absolu par ligne, le
//! plus récent d'abord.

use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

/// Nombre de fichiers retenus.
pub const MAX: usize = 5;

#[derive(Debug, Default)]
pub struct Recent {
    /// Fichier où la liste s'enregistre ; sans lui, elle ne dure que la session.
    path: Option<PathBuf>,
    files: Vec<PathBuf>,
}

impl Recent {
    /// Liste enregistrée ; les fichiers disparus depuis n'y sont plus.
    pub fn load() -> Self {
        Self::load_from(super::conf::state_dir().map(|dir| dir.join("recent-files")))
    }

    pub(super) fn load_from(path: Option<PathBuf>) -> Self {
        let files = path
            .as_deref()
            .and_then(|p| std::fs::read(p).ok())
            .map(|bytes| parse(&bytes))
            .unwrap_or_default()
            .into_iter()
            .filter(|f| f.is_file())
            .collect();
        Self { path, files }
    }

    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    /// `file` (absolu) vient d'être ouvert ou enregistré : il passe en tête.
    pub fn push(&mut self, file: &Path) -> io::Result<()> {
        if !add(&mut self.files, file) {
            return Ok(());
        }
        match &self.path {
            Some(path) => super::conf::write_config(path, serialize(&self.files)),
            None => Ok(()),
        }
    }
}

/// Met `file` en tête, sans doublon, `MAX` au plus. Faux si rien ne change.
fn add(files: &mut Vec<PathBuf>, file: &Path) -> bool {
    // Un saut de ligne dans le nom casserait le fichier : non retenu.
    if !file.is_absolute() || file.as_os_str().as_bytes().contains(&b'\n') {
        return false;
    }
    if files.first().is_some_and(|f| f == file) {
        return false;
    }
    files.retain(|f| f != file);
    files.insert(0, file.to_path_buf());
    files.truncate(MAX);
    true
}

fn parse(bytes: &[u8]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for line in bytes.split(|b| *b == b'\n') {
        let file = PathBuf::from(std::ffi::OsString::from_vec(line.to_vec()));
        if files.len() < MAX && file.is_absolute() && !files.contains(&file) {
            files.push(file);
        }
    }
    files
}

/// Octets du fichier : les noms qui ne sont pas en UTF-8 restent intacts.
fn serialize(files: &[PathBuf]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for file in files {
        bytes.extend_from_slice(file.as_os_str().as_bytes());
        bytes.push(b'\n');
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_opened_comes_first_without_duplicates() {
        let mut files = Vec::new();
        for name in ["/a", "/b", "/c", "/d", "/e", "/f", "/c"] {
            add(&mut files, Path::new(name));
        }
        let names: Vec<_> = files.iter().map(|f| f.to_str().unwrap()).collect();
        assert_eq!(names, ["/c", "/f", "/e", "/d", "/b"]);
        assert!(!add(&mut files, Path::new("/c")));
        assert!(!add(&mut files, Path::new("relatif")));
        assert!(!add(&mut files, Path::new("/a\nb")));
    }

    #[test]
    fn writing_then_reading_gives_the_same_list() {
        let files = vec![PathBuf::from("/x/é.crac"), PathBuf::from("/y z/b.crac")];
        assert_eq!(parse(&serialize(&files)), files);
        assert_eq!(parse(b"relatif\n/a\n/a\n\n"), [PathBuf::from("/a")]);
    }
}
