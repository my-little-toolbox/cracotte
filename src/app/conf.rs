//! Fichiers de configuration, selon la norme freedesktop (XDG Base
//! Directory) : `$XDG_CONFIG_HOME/cracotte/`, par défaut `~/.config/cracotte/`.
//! Ce que Cracotte retient d'une session à l'autre sans être un réglage
//! (fichiers récents) va dans `$XDG_STATE_HOME/cracotte/`, par défaut
//! `~/.local/state/cracotte/`.
//! Lecture d'un fichier peut-être absent, écriture atomique.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Dossier de configuration de Cracotte.
pub fn config_dir() -> Option<PathBuf> {
    config_dir_from(
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from),
        std::env::var_os("HOME").map(PathBuf::from),
    )
}

/// Dossier d'état de Cracotte (fichiers récents).
pub fn state_dir() -> Option<PathBuf> {
    base_dir(
        std::env::var_os("XDG_STATE_HOME").map(PathBuf::from),
        std::env::var_os("HOME").map(PathBuf::from),
        ".local/state",
    )
}

/// `$XDG_CONFIG_HOME` s'il est absolu (une valeur vide ou relative est
/// ignorée, comme le veut la norme), sinon `~/.config`.
fn config_dir_from(xdg: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    base_dir(xdg, home, ".config")
}

/// Données de l'utilisateur, communes aux applications : lanceurs, icônes,
/// types MIME (`$XDG_DATA_HOME`, par défaut `~/.local/share`).
pub fn data_home() -> Option<PathBuf> {
    xdg_home(
        std::env::var_os("XDG_DATA_HOME").map(PathBuf::from),
        std::env::var_os("HOME").map(PathBuf::from),
        ".local/share",
    )
}

/// `xdg_home`, puis `cracotte`.
fn base_dir(xdg: Option<PathBuf>, home: Option<PathBuf>, default: &str) -> Option<PathBuf> {
    Some(xdg_home(xdg, home, default)?.join("cracotte"))
}

/// Variable XDG si elle est absolue, sinon `~/<default>`.
fn xdg_home(xdg: Option<PathBuf>, home: Option<PathBuf>, default: &str) -> Option<PathBuf> {
    xdg.filter(|p| p.is_absolute())
        .or_else(|| Some(home.filter(|p| p.is_absolute())?.join(default)))
}

/// Écrit un fichier de configuration : son dossier est créé au besoin, le
/// fichier n'est jamais à moitié écrit.
pub fn write_config(path: &Path, text: impl AsRef<[u8]>) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let (temporary, mut file) = create_temporary(path)?;
    file.write_all(text.as_ref())
        .and_then(|()| file.sync_all())
        .and_then(|()| {
            drop(file);
            std::fs::rename(&temporary, path)
        })
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&temporary);
        })
}

/// Distingue les temporaires d'un même processus.
static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Temporaire neuf du même dossier (`O_CREAT | O_EXCL`) : un lien
/// symbolique placé à l'avance sous son nom n'est jamais suivi, et un
/// temporaire oublié par un plantage ne bloque pas l'écriture (un autre nom
/// est essayé). Sert aussi aux documents (`files::write`).
pub fn create_temporary(path: &Path) -> io::Result<(PathBuf, File)> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("chemin sans dossier"))?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::other("chemin sans nom"))?;
    let mut attempts = 0;
    loop {
        let mut temporary_name = std::ffi::OsString::from(".");
        temporary_name.push(name);
        temporary_name.push(format!(
            ".tmp-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        let temporary = dir.join(temporary_name);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o666)
            .open(&temporary)
        {
            Ok(file) => return Ok((temporary, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && attempts < 16 => {
                attempts += 1;
            }
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_xdg_rules() {
        let home = Some(PathBuf::from("/home/moi"));
        assert_eq!(
            config_dir_from(None, home.clone()),
            Some(PathBuf::from("/home/moi/.config/cracotte"))
        );
        assert_eq!(
            config_dir_from(Some("/etc/xdg".into()), home.clone()),
            Some(PathBuf::from("/etc/xdg/cracotte"))
        );
        // Vide ou relatif : ignoré.
        assert_eq!(
            config_dir_from(Some("relatif".into()), home.clone()),
            Some(PathBuf::from("/home/moi/.config/cracotte"))
        );
        assert_eq!(config_dir_from(Some("".into()), None), None);
        assert_eq!(
            base_dir(None, home, ".local/state"),
            Some(PathBuf::from("/home/moi/.local/state/cracotte"))
        );
    }

    #[test]
    fn writes_creating_the_folder_without_leftovers() {
        let dir = std::env::temp_dir().join(format!("cracotte-conf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("cracotte/preferences.conf");
        write_config(&path, "a=1\n").unwrap();
        write_config(&path, "a=2\n").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "a=2\n");
        assert_eq!(
            std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
            1
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn never_follows_a_planted_symlink() {
        let dir = std::env::temp_dir().join(format!("cracotte-lien-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let victim = dir.join("victime");
        std::fs::write(&victim, "intact").unwrap();
        let start = COUNTER.load(Ordering::Relaxed);
        for n in start..start + 64 {
            let planted = dir.join(format!(".preferences.conf.tmp-{}-{n}", std::process::id()));
            std::os::unix::fs::symlink(&victim, planted).unwrap();
        }
        let _ = write_config(&dir.join("preferences.conf"), "theme=cde\n");
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "intact");
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Une écriture qui échoue laisse l'ancien contenu, et rien à côté.
    #[test]
    fn a_failed_write_changes_nothing() {
        let dir = std::env::temp_dir().join(format!("cracotte-conf-echec-{}", std::process::id()));
        // Un dossier porte le nom du fichier : le renommage est refusé.
        std::fs::create_dir_all(dir.join("prefs/dedans")).unwrap();
        assert!(write_config(&dir.join("prefs"), "x").is_err());
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
        assert_eq!(left.len(), 1, "{left:?}");
        assert!(write_config(Path::new("/"), "x").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
