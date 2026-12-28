//! Cibles des liens : `file://` (ouvert par `xdg-open`), `http://` et
//! `https://` (navigateur du système, par `xdg-open`), `crac://` (ouvert dans
//! Cracotte), `doc://` (page du manuel intégré, dans le buffer du bas).
//! Un chemin relatif part du dossier du document qui contient le lien.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::manual;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Fichier à ouvrir avec l'application du système.
    File(PathBuf),
    /// Page web, pour le navigateur du système.
    Web(String),
    /// Document Cracotte, à ouvrir dans l'éditeur.
    Crac(PathBuf),
    /// Page du manuel intégré (nom sans extension).
    Doc(&'static str),
}

/// Ce que désigne `link`, ou pourquoi il ne mène nulle part.
pub fn resolve(link: &str, base: Option<&Path>) -> Result<Target, String> {
    let link = link.trim();
    if link.starts_with("http://") || link.starts_with("https://") {
        return Ok(Target::Web(link.to_owned()));
    }
    if let Some(path) = link.strip_prefix("file://") {
        let path = place(path, base);
        return if path.exists() {
            Ok(Target::File(path))
        } else {
            Err(format!("Fichier introuvable : {}", path.display()))
        };
    }
    if let Some(path) = link.strip_prefix("crac://") {
        // Comme Ctrl+F o : un fichier qui n'existe pas encore s'ouvre vide
        // et sera créé au premier enregistrement.
        return Ok(Target::Crac(place(path, base)));
    }
    if let Some(page) = link.strip_prefix("doc://") {
        let page = page.trim_end_matches(".crac");
        return manual::name(page)
            .map(Target::Doc)
            .ok_or_else(|| format!("Page d'aide introuvable : {page}"));
    }
    Err(format!("Lien non reconnu : {link}"))
}

/// Chemin du lien : `~/` développé, relatif au dossier du document.
fn place(path: &str, base: Option<&Path>) -> PathBuf {
    let path = match (path.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => PathBuf::from(path),
    };
    match base {
        Some(base) if path.is_relative() => base.join(path),
        _ => path,
    }
}

/// Ouvre `what` (fichier ou adresse) avec l'application du système, sans
/// attendre qu'elle se ferme.
pub fn xdg_open(what: &std::ffi::OsStr) -> std::io::Result<()> {
    // Les essais n'ouvrent rien sur le bureau.
    if cfg!(test) {
        return Ok(());
    }
    let mut child = Command::new("xdg-open")
        .arg(what)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Recueillir sa fin pour ne pas laisser de processus zombie.
    std::thread::spawn(move || child.wait());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_link_is_recognised() {
        let dir = std::env::temp_dir();
        assert_eq!(
            resolve("https://exemple.fr", None),
            Ok(Target::Web("https://exemple.fr".into()))
        );
        assert_eq!(
            resolve("crac://notes.crac", Some(&dir)),
            Ok(Target::Crac(dir.join("notes.crac")))
        );
        assert_eq!(resolve("doc://index", None), Ok(Target::Doc("index")));
        assert_eq!(resolve("doc://liste.crac", None), Ok(Target::Doc("liste")));
        assert!(resolve("doc://absente", None).is_err());
        assert!(resolve("file:///n/existe/pas", None).is_err());
        assert_eq!(
            resolve(&format!("file://{}", dir.display()), None),
            Ok(Target::File(dir.clone()))
        );
        assert!(resolve("ftp://x", None).is_err());
    }

    /// Chaque page du manuel, sauf le sommaire, commence et finit par un lien
    /// vers le sommaire.
    #[test]
    fn every_manual_page_links_back_to_the_index() {
        let to_index = |block: &cracotte::document::Block| {
            block.links.iter().any(|l| l.target == "doc://index")
        };
        for name in manual::names().filter(|n| *n != manual::INDEX) {
            let doc = cracotte::parse(manual::page(name).unwrap());
            let mut text = doc.blocks.iter().filter(|b| b.kind.is_text());
            assert!(
                text.next().is_some_and(to_index),
                "manual/{name}.crac : pas de lien en haut"
            );
            assert!(
                text.next_back().is_some_and(to_index),
                "manual/{name}.crac : pas de lien en bas"
            );
        }
    }

    /// Les liens `doc://` du manuel mènent à des pages intégrées.
    #[test]
    fn every_doc_link_of_the_manual_exists() {
        for name in manual::names() {
            let doc = cracotte::parse(manual::page(name).unwrap());
            for link in doc.blocks.iter().flat_map(|b| &b.links) {
                if link.target.starts_with("doc://") {
                    assert!(
                        resolve(&link.target, None).is_ok(),
                        "manual/{name}.crac : {} ne mène nulle part",
                        link.target
                    );
                }
            }
        }
    }
}
