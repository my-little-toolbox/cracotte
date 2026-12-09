//! Publier le site (Ctrl+F w) : le dossier du site qui contient le document
//! courant (celui qui a un `site.crac`, en remontant) devient un site
//! statique dans son dossier `public` (`cracotte::site`). Le compte rendu
//! s'affiche dans le buffer du bas, avec un lien pour ouvrir le site.

use cracotte::document::{Kind, Link};
use cracotte::site::{self, Report};

use super::*;

impl CracotteApp {
    pub(super) fn publish_site(&mut self) {
        let buffer = self.buffer();
        let Some(dir) = buffer.path.as_ref().and_then(|p| p.parent()) else {
            self.message = "Enregistrez d'abord le document dans le dossier du site.".to_owned();
            return;
        };
        let Some(root) = site::find_root(dir) else {
            self.message = format!(
                "Pas de {} dans {} ni au-dessus : créez-le pour en faire un site.",
                site::SITE,
                dir.display()
            );
            return;
        };
        let dirty = buffer.is_dirty();
        match site::build(&root, &root.join(site::OUTPUT)) {
            Ok(report) => {
                self.message = format!(
                    "Site publié : {} pages dans {}{}.",
                    report.pages,
                    report.out.display(),
                    match report.warnings.len() {
                        0 => String::new(),
                        1 => ", un avertissement".to_owned(),
                        n => format!(", {n} avertissements"),
                    }
                );
                let doc = report_document(&report, dirty);
                self.pane = Some(Pane::Help(Box::new(HelpPane::document("*Site*", doc))));
                self.focus_pane();
                self.pane_scroll = Some(Scroll::Top);
            }
            Err(e) => self.message = format!("Publication impossible : {e}."),
        }
    }
}

/// Compte rendu d'une publication.
fn report_document(report: &Report, dirty: bool) -> Document {
    let mut doc = Document::empty();
    doc.title = "Site publié".to_owned();
    let paragraph = |doc: &mut Document, text: String, link: Option<(&str, String)>| {
        let mut block = doc.new_block(Kind::Paragraph, text);
        if let Some((words, target)) = link
            && let Some(at) = block.text.find(words)
        {
            let start = block.text[..at].chars().count();
            block.links.push(Link {
                start,
                end: start + words.chars().count(),
                target,
            });
        }
        doc.blocks.push(block);
    };
    paragraph(
        &mut doc,
        format!(
            "{} pages publiées dans {} ({} fichiers écrits, les autres n'avaient pas changé).",
            report.pages,
            report.out.display(),
            report.written
        ),
        None,
    );
    let index = report.out.join("index.html");
    if index.is_file() {
        paragraph(
            &mut doc,
            "Ouvrir le site dans le navigateur.".to_owned(),
            Some(("Ouvrir le site", format!("file://{}", index.display()))),
        );
    }
    if dirty {
        paragraph(
            &mut doc,
            "Le document courant a des modifications non enregistrées : le site vient de la version du disque (Ctrl+F s, puis Ctrl+F w).".to_owned(),
            None,
        );
    }
    if !report.warnings.is_empty() {
        doc.push(Kind::Heading(1), "Avertissements".to_owned());
        for warning in &report.warnings {
            paragraph(&mut doc, warning.clone(), None);
        }
    }
    paragraph(
        &mut doc,
        "Aide : publier un site.".to_owned(),
        Some(("publier un site", "doc://site".to_owned())),
    );
    doc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_links_to_the_site_and_lists_the_warnings() {
        let out = std::env::temp_dir().join(format!("cracotte-publish-{}", std::process::id()));
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("index.html"), "").unwrap();
        let report = Report {
            out: out.clone(),
            pages: 3,
            written: 1,
            warnings: vec!["a.crac : lien non reconnu : x".to_owned()],
        };
        let doc = report_document(&report, true);
        let open = doc
            .blocks
            .iter()
            .find(|b| b.text.starts_with("Ouvrir"))
            .unwrap();
        assert_eq!(
            open.links[0].target,
            format!("file://{}", out.join("index.html").display())
        );
        assert_eq!((open.links[0].start, open.links[0].end), (0, 14));
        assert!(
            doc.blocks
                .iter()
                .any(|b| b.text == "a.crac : lien non reconnu : x")
        );
        assert!(
            doc.blocks
                .iter()
                .any(|b| b.text.contains("non enregistrées"))
        );
        let _ = std::fs::remove_dir_all(&out);
    }
}
