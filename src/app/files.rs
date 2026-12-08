//! Lecture et écriture des documents sur le disque.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Texte du document `path`.
pub fn read(path: &Path) -> io::Result<String> {
    fs::read_to_string(path)
}

/// Écrit `text` dans `path` sans jamais laisser un fichier à moitié écrit :
/// fichier temporaire caché dans le même dossier, puis renommage. Si `path`
/// est un lien symbolique, c'est le document qu'il désigne qui est écrit,
/// et le lien reste.
pub fn write(path: &Path, text: &str) -> io::Result<()> {
    let path = &link_target(path)?;
    let (temp, mut file) = super::conf::create_temporary(path)?;
    let result = (|| {
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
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

/// Fichier que désigne `path`, au bout de ses liens symboliques (même
/// vers un fichier qui n'existe pas encore) ; `path` s'il n'en est pas un.
fn link_target(path: &Path) -> io::Result<PathBuf> {
    let mut current = path.to_path_buf();
    // Au-delà, comme le noyau (ELOOP) : des liens qui tournent en rond.
    for _ in 0..40 {
        match fs::read_link(&current) {
            Ok(target) => {
                current = match current.parent() {
                    Some(dir) => dir.join(target),
                    None => target,
                };
            }
            Err(e) if e.kind() == io::ErrorKind::InvalidInput => return Ok(current),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(current),
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("trop de liens symboliques"))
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

    #[test]
    fn writing_through_a_symbolic_link_keeps_the_link() {
        let dir = std::env::temp_dir().join(format!("cracotte-test-lien-{}", std::process::id()));
        fs::create_dir_all(dir.join("vrai")).unwrap();
        let target = dir.join("vrai/notes.crac");
        fs::write(&target, "avant").unwrap();
        let link = dir.join("raccourci.crac");
        std::os::unix::fs::symlink("vrai/notes.crac", &link).unwrap();
        write(&link, "après").unwrap();
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(read(&target).unwrap(), "après");
        // Lien vers un document pas encore créé : il l'est, à sa place.
        let dangling = dir.join("futur.crac");
        std::os::unix::fs::symlink("vrai/futur.crac", &dangling).unwrap();
        write(&dangling, "neuf").unwrap();
        assert_eq!(read(&dir.join("vrai/futur.crac")).unwrap(), "neuf");
        // Liens qui tournent en rond : erreur, rien d'écrit.
        let a = dir.join("a.crac");
        std::os::unix::fs::symlink("b.crac", &a).unwrap();
        std::os::unix::fs::symlink("a.crac", dir.join("b.crac")).unwrap();
        assert!(write(&a, "x").is_err());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_forgotten_temporary_does_not_block_saving() {
        let dir = std::env::temp_dir().join(format!("cracotte-test-oubli-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("essai.crac");
        // Temporaires laissés par un plantage, sous les noms que l'on prendrait.
        for n in 0..4 {
            let name = format!(".essai.crac.tmp-{}-{n}", std::process::id());
            fs::write(dir.join(name), "vieux").unwrap();
        }
        write(&path, "neuf").unwrap();
        assert_eq!(read(&path).unwrap(), "neuf");
        fs::remove_dir_all(&dir).unwrap();
    }
}
