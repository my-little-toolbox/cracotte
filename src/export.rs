//! Un document seul → une page HTML **autonome** (Ctrl+F w hors d'un site) :
//! `notes.crac` donne `notes.html`, à côté, feuille de style intégrée
//! (`<style>`) et images intégrées (`data:`), sans aucun fichier annexe.
//! Voir `docs/site.md`, « Exporter un document seul ».
//!
//! Le document exporté est celui qu'on lui donne (l'application passe
//! celui qu'on édite, même non enregistré) ; seule la page est écrite.

use std::fs;
use std::path::{Path, PathBuf};

use crate::document::Document;
use crate::html::{self, Img, Resolve};
use crate::picture::{self, Picture, Source};
use crate::site::{self, PageOptions};

/// Ce qu'a fait un export.
#[derive(Debug, Default)]
pub struct Export {
    /// La page écrite (`notes.html`).
    pub out: PathBuf,
    /// Le fichier a changé (sinon il était déjà à jour).
    pub written: bool,
    /// Lien vers un document absent, image introuvable…
    pub warnings: Vec<String>,
}

/// Exporte `doc`, enregistré en `source` (`notes.crac`), dans
/// `notes.html` au même endroit.
pub fn export(doc: &Document, source: &Path) -> Result<Export, String> {
    let out = source.with_extension("html");
    let mut warnings = Vec::new();
    let text = page(doc, source, &mut warnings);
    let written = site::write_if_changed(&out, text.as_bytes())
        .map_err(|e| format!("{} : {e}", out.display()))?;
    Ok(Export {
        out,
        written,
        warnings,
    })
}

/// La page HTML complète de `doc` (lu en `source`).
pub fn page(doc: &Document, source: &Path, warnings: &mut Vec<String>) -> String {
    let dir = source.parent().unwrap_or(Path::new("")).to_path_buf();
    let mut here = Alone {
        dir,
        warnings: Vec::new(),
    };
    let main = html::body(doc, PageOptions::read(doc).toc, &mut here);
    let title = if doc.title.is_empty() {
        source
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    } else {
        doc.title.clone()
    };
    let css = html::stylesheet(None);
    let text = html::page(&html::Page {
        lang: "fr",
        site_title: "",
        home: None,
        title: &title,
        css: html::Css::Inline(&css),
        nav: "",
        main: &main,
        footer: "",
    });
    let mut seen = std::collections::HashSet::new();
    warnings.extend(here.warnings.into_iter().filter(|w| seen.insert(w.clone())));
    text
}

/// Les cibles d'un document exporté seul : liens relatifs à son dossier,
/// images intégrées à la page.
struct Alone {
    dir: PathBuf,
    warnings: Vec<String>,
}

impl Resolve for Alone {
    fn link(&mut self, target: &str) -> Option<String> {
        let target = target.trim();
        if ["http://", "https://", "mailto:"]
            .iter()
            .any(|p| target.starts_with(p))
        {
            return Some(target.to_owned());
        }
        if target.starts_with("doc://") {
            return None;
        }
        if let Some(path) = target.strip_prefix("crac://") {
            // L'autre document, exporté à son tour, sera à côté de lui.
            let full = picture::resolve(path, Some(&self.dir));
            if !full.exists() {
                self.warnings
                    .push(format!("lien vers un document absent : {target}"));
            }
            let html = match path.strip_suffix(".crac") {
                Some(stem) => format!("{stem}.html"),
                None => path.to_owned(),
            };
            return Some(local(&html));
        }
        if let Some(path) = target.strip_prefix("file://") {
            if !picture::resolve(path, Some(&self.dir)).exists() {
                self.warnings
                    .push(format!("lien vers un fichier absent : {target}"));
            }
            return Some(local(path));
        }
        self.warnings.push(format!("lien non reconnu : {target}"));
        None
    }

    fn image(&mut self, doc: &Document, picture: &Picture) -> Option<Img> {
        let (mime, data) = match picture.source.as_ref()? {
            Source::Embedded(name) => {
                let Some(blob) = doc.blobs.get(name) else {
                    self.warnings
                        .push(format!("image intégrée sans données : {name}"));
                    return None;
                };
                (blob.mime.clone(), blob.data.to_vec())
            }
            Source::File(path) => match fs::read(picture::resolve(path, Some(&self.dir))) {
                Ok(data) => {
                    let mime = picture::probe(&data).map(|(m, _)| m).unwrap_or("");
                    (mime.to_owned(), data)
                }
                Err(e) => {
                    self.warnings
                        .push(format!("image introuvable : {path} ({e})"));
                    return None;
                }
            },
        };
        let size = picture
            .size
            .or_else(|| picture::probe(&data).ok().map(|(_, size)| size));
        Some(Img {
            src: format!(
                "data:{mime};base64,{}",
                picture::encode_base64(&data).concat()
            ),
            size,
        })
    }
}

/// `href` d'un chemin de fichier : relatif tel quel, `~/…` et absolu en
/// `file://` (le navigateur ne connaît pas `~`).
fn local(path: &str) -> String {
    if let Some(rest) = path.strip_prefix("~/")
        && let Some(home) = std::env::var_os("HOME")
    {
        return format!(
            "file://{}",
            site::url_path(&Path::new(&home).join(rest).to_string_lossy())
        );
    }
    if path.starts_with('/') {
        return format!("file://{}", site::url_path(path));
    }
    site::url_path(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_stands_alone() {
        let dir = std::env::temp_dir().join(format!("cracotte-export-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("autre.crac"), "texte\n").unwrap();
        let source = dir.join("notes.crac");
        let doc = crate::parse(
            "@title Mes notes\n\
             * Titre\n\
             Voir [l'autre](crac://autre.crac), [l'absent](crac://absent.crac), \
             [le web](https://exemple.org) et [l'aide](doc://index).\n",
        );
        let report = export(&doc, &source).unwrap();
        assert_eq!(report.out, dir.join("notes.html"));
        assert!(report.written);
        let html = fs::read_to_string(&report.out).unwrap();
        assert!(html.contains("<title>Mes notes</title>"));
        assert!(html.contains("<style>\n/* Feuille de style produite par Cracotte. */"));
        assert!(!html.contains("<link rel=\"stylesheet\""));
        assert!(!html.contains("<header>"));
        assert!(html.contains("<a href=\"autre.html\">l'autre</a>"));
        assert!(html.contains("<a href=\"https://exemple.org\">le web</a>"));
        assert!(!html.contains("doc://"));
        assert_eq!(
            report.warnings,
            vec!["lien vers un document absent : crac://absent.crac".to_owned()]
        );
        // Rien n'a changé : le fichier n'est pas réécrit.
        assert!(!export(&doc, &source).unwrap().written);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn images_are_inside_the_page() {
        let dir = std::env::temp_dir().join(format!("cracotte-export-img-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        // Le plus petit GIF : 1×1.
        let gif: &[u8] = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff!\xf9\x04\x01\x00\x00\x00\x00,\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02D\x01\x00;";
        fs::write(dir.join("point.gif"), gif).unwrap();
        let doc = crate::parse("@image.file point.gif\n@image.file manque.png\n");
        let mut warnings = Vec::new();
        let html = page(&doc, &dir.join("img.crac"), &mut warnings);
        let data = format!(
            "src=\"data:image/gif;base64,{}\"",
            picture::encode_base64(gif).concat()
        );
        assert!(html.contains(&data), "{html}");
        assert!(html.contains("<title>img</title>"));
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].starts_with("image introuvable : manque.png"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn local_paths_become_urls() {
        assert_eq!(local("docs/a b.pdf"), "docs/a%20b.pdf");
        assert_eq!(local("/tmp/x.pdf"), "file:///tmp/x.pdf");
    }
}
