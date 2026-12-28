//! L'exécutable lancé dans un terminal, sans fenêtre : `--site` et
//! `--deploy`. Préférences et état isolés, rien n'est envoyé.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Dossier temporaire d'un essai, supprimé à la fin.
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("cracotte-cli-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn write(&self, name: &str, text: &str) {
        std::fs::write(self.0.join(name), text).unwrap();
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn cracotte(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cracotte"))
        .args(args)
        .current_dir(dir)
        .env("HOME", dir)
        .env("XDG_CONFIG_HOME", dir.join(".config"))
        .env("XDG_STATE_HOME", dir.join(".state"))
        // Pas de bureau : une fenêtre ouverte par erreur échouerait.
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .output()
        .unwrap()
}

#[test]
fn a_site_is_published_from_the_terminal() {
    let temp = Temp::new("site");
    temp.write("site.crac", "@site.title Essai\n");
    temp.write("index.crac", "Bonjour.\n");
    let done = cracotte(&temp.0, &["--site", "."]);
    assert_eq!(done.status.code(), Some(0), "{done:?}");
    assert!(String::from_utf8_lossy(&done.stdout).contains("1 pages publiées"));
    let page = std::fs::read_to_string(temp.0.join("public/index.html")).unwrap();
    assert!(page.contains("Bonjour."));

    // Lien cassé : publié, mais signalé.
    temp.write("index.crac", "[là](absent.crac)\n");
    let done = cracotte(&temp.0, &["--site", ".", "ailleurs"]);
    assert_eq!(done.status.code(), Some(1), "{done:?}");
    assert!(String::from_utf8_lossy(&done.stderr).contains("attention"));
    assert!(temp.0.join("ailleurs/index.html").exists());
}

#[test]
fn mistakes_end_with_an_error_code() {
    let temp = Temp::new("erreurs");
    for args in [
        &["--site"][..],
        &["--site", "a", "b", "c"],
        &["--site", "absent"],
        &["--deploy"],
        &["--deploy", "absent"],
    ] {
        let done = cracotte(&temp.0, args);
        assert_eq!(done.status.code(), Some(2), "{args:?} : {done:?}");
        assert!(!done.stderr.is_empty(), "{args:?}");
    }
}

/// Ce que vérifie `packaging/linux/appimage/package.sh` sur l'AppImage.
#[test]
fn the_version_is_printed_without_a_window() {
    let temp = Temp::new("version");
    let output = cracotte(&temp.0, &["--version"]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    let expected = concat!("cracotte ", env!("CARGO_PKG_VERSION"));
    assert!(text.starts_with(expected), "{text}");
}
