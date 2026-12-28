//! Publier en HTML (Ctrl+F w). Dans un site (un `site.crac` dans le
//! dossier du document courant ou au-dessus), tout le site devient un site
//! statique dans son dossier `public` (`cracotte::site`) ; sinon le document
//! courant seul devient une page autonome à côté de son fichier
//! (`cracotte::export`). Le compte rendu s'affiche dans le buffer du bas,
//! avec un lien pour ouvrir le résultat.

use super::deploy::{self, Deployed};
use super::pdf::Paper;
use cracotte::document::{Kind, Link};
use cracotte::export::Export;
use cracotte::site::{self, Deployment, Report};
use std::path::Path;

use super::*;

impl CracotteApp {
    pub(super) fn publish(&mut self) {
        let buffer = self.buffer();
        let Some(path) = buffer.path.clone() else {
            self.message =
                "Enregistrez d'abord le document : la page HTML se place à côté de son fichier."
                    .to_owned();
            return;
        };
        let dir = path.parent().unwrap_or(Path::new("."));
        match site::find_root(dir) {
            Some(root) => self.publish_site(&root),
            None => self.export_document(&path),
        }
    }

    fn publish_site(&mut self, root: &Path) {
        let dirty = self.buffer().is_dirty();
        match site::build(root, &root.join(site::OUTPUT), self.settings.theme) {
            Ok(report) => {
                self.message = format!(
                    "Site publié : {} pages dans {}{}.",
                    report.pages,
                    report.out.display(),
                    warning_count(report.warnings.len())
                );
                let doc = report_document(&report, dirty);
                self.show_report("*Site*", doc);
            }
            Err(e) => self.message = format!("Publication impossible : {e}."),
        }
    }

    /// Le document courant seul, tel qu'il est à l'écran (même non
    /// enregistré), en page autonome.
    fn export_document(&mut self, path: &Path) {
        let buffer = self.buffer();
        // La page serait en clair : un document chiffré ne s'exporte pas.
        if buffer.is_encrypted() {
            self.message =
                "Document chiffré : pas d'export en HTML, qui l'écrirait en clair.".to_owned();
            return;
        }
        match cracotte::export::export(&buffer.doc, path, self.settings.theme) {
            Ok(export) => {
                self.message = format!(
                    "Document exporté dans {}{}.",
                    export.out.display(),
                    warning_count(export.warnings.len())
                );
                let doc = export_document(&export);
                self.show_report("*HTML*", doc);
            }
            Err(e) => self.message = format!("Export impossible : {e}."),
        }
    }

    pub(super) fn show_report(&mut self, name: &str, doc: Document) {
        self.pane = Some(Pane::Help(Box::new(HelpPane::document(name, doc))));
        self.focus_pane();
        self.pane_scroll = Some(Scroll::Top);
    }
}

pub(super) fn warning_count(n: usize) -> String {
    match n {
        0 => String::new(),
        1 => ", un avertissement".to_owned(),
        n => format!(", {n} avertissements"),
    }
}

/// Paragraphe du compte rendu, `link` : les mots liés et leur cible.
fn paragraph(doc: &mut Document, text: String, link: Option<(&str, String)>) {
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
}

/// Compte rendu de l'export d'un document seul.
fn export_document(export: &Export) -> Document {
    let mut doc = Document::empty();
    doc.title = "Document exporté".to_owned();
    paragraph(
        &mut doc,
        format!(
            "Page autonome (feuille de style et images comprises) : {}{}.",
            export.out.display(),
            if export.written {
                ""
            } else {
                ", déjà à jour"
            }
        ),
        None,
    );
    paragraph(
        &mut doc,
        "Ouvrir la page dans le navigateur.".to_owned(),
        Some(("Ouvrir la page", format!("file://{}", export.out.display()))),
    );
    paragraph(
        &mut doc,
        "Pas de site.crac dans le dossier ni au-dessus : seul ce document est exporté.".to_owned(),
        None,
    );
    if !export.warnings.is_empty() {
        doc.push(Kind::Heading(1), "Avertissements".to_owned());
        for warning in &export.warnings {
            paragraph(&mut doc, warning.clone(), None);
        }
    }
    paragraph(
        &mut doc,
        "Aide : publier en HTML.".to_owned(),
        Some(("publier en HTML", "doc://site".to_owned())),
    );
    doc
}

/// Compte rendu de l'export en PDF.
pub(super) fn pdf_document(export: &Export, paper: Paper) -> Document {
    let mut doc = Document::empty();
    doc.title = "Document exporté en PDF".to_owned();
    paragraph(
        &mut doc,
        format!(
            "PDF au format {}, pleine largeur : {}{}.",
            paper.label(),
            export.out.display(),
            if export.written {
                ""
            } else {
                ", déjà à jour"
            }
        ),
        None,
    );
    paragraph(
        &mut doc,
        "Ouvrir le PDF.".to_owned(),
        Some(("Ouvrir le PDF", format!("file://{}", export.out.display()))),
    );
    paragraph(
        &mut doc,
        "Le format du papier se règle dans les préférences : pdf_paper.".to_owned(),
        Some(("préférences", "doc://configuration".to_owned())),
    );
    if !export.warnings.is_empty() {
        doc.push(Kind::Heading(1), "Avertissements".to_owned());
        for warning in &export.warnings {
            paragraph(&mut doc, warning.clone(), None);
        }
    }
    paragraph(
        &mut doc,
        "Aide : exporter en PDF.".to_owned(),
        Some(("exporter en PDF", "doc://fichier".to_owned())),
    );
    doc
}

/// Compte rendu d'une mise en ligne.
pub(super) fn deploy_document(done: &Deployed, site: &Deployment, dirty: bool) -> Document {
    let mut doc = Document::empty();
    doc.title = "Site en ligne".to_owned();
    paragraph(
        &mut doc,
        if done.pushed {
            format!(
                "{} pages envoyées sur {}, branche {}.",
                done.report.pages,
                site.remote,
                deploy::BRANCH
            )
        } else {
            format!(
                "Rien à envoyer : la branche {} de {} a déjà ces {} pages.",
                deploy::BRANCH,
                site.remote,
                done.report.pages
            )
        },
        None,
    );
    if let Some(url) = site.url() {
        paragraph(
            &mut doc,
            format!(
                "Adresse du site : {url} (les changements y paraissent après une minute ou deux)."
            ),
            Some((&url, url.clone())),
        );
    }
    if done.first
        && let Some(settings) = site.pages_settings()
    {
        paragraph(
            &mut doc,
            format!(
                "Premier envoi : il reste à activer GitHub Pages, une fois pour toutes. Dans les réglages du dépôt, choisissez « Deploy from a branch », branche {}, dossier / (root).",
                deploy::BRANCH
            ),
            Some(("les réglages du dépôt", settings)),
        );
    }
    if dirty {
        paragraph(
            &mut doc,
            "Un document du site a des modifications non enregistrées : c'est la version du disque qui est en ligne (Ctrl+F s, puis Ctrl+F m).".to_owned(),
            None,
        );
    }
    if !done.report.warnings.is_empty() {
        doc.push(Kind::Heading(1), "Avertissements".to_owned());
        for warning in &done.report.warnings {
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

/// Compte rendu d'une publication.
fn report_document(report: &Report, dirty: bool) -> Document {
    let mut doc = Document::empty();
    doc.title = "Site publié".to_owned();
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
    fn the_export_report_links_to_the_page() {
        let export = Export {
            out: "/tmp/notes.html".into(),
            written: true,
            warnings: vec!["lien non reconnu : x".to_owned()],
        };
        let doc = export_document(&export);
        let open = doc
            .blocks
            .iter()
            .find(|b| b.text.starts_with("Ouvrir"))
            .unwrap();
        assert_eq!(open.links[0].target, "file:///tmp/notes.html");
        assert!(doc.blocks.iter().any(|b| b.text == "lien non reconnu : x"));
    }

    #[test]
    fn the_pdf_report_links_to_the_file() {
        let export = Export {
            out: "/tmp/notes.pdf".into(),
            written: true,
            warnings: Vec::new(),
        };
        let doc = pdf_document(&export, Paper::A4);
        assert!(doc.blocks[0].text.contains("format A4"));
        let open = doc
            .blocks
            .iter()
            .find(|b| b.text.starts_with("Ouvrir"))
            .unwrap();
        assert_eq!(open.links[0].target, "file:///tmp/notes.pdf");
        assert!(!doc.blocks.iter().any(|b| b.text == "Avertissements"));
    }

    #[test]
    fn the_first_deployment_says_how_to_turn_pages_on() {
        let site = Deployment {
            root: "/tmp/site".into(),
            remote: "git@github.com:moi/notes.git".to_owned(),
            domain: None,
        };
        let mut done = Deployed {
            report: Report {
                pages: 2,
                ..Default::default()
            },
            pushed: true,
            first: true,
        };
        let targets = |doc: Document| -> Vec<String> {
            doc.blocks
                .iter()
                .flat_map(|b| b.links.iter().map(|l| l.target.clone()))
                .collect()
        };
        assert_eq!(
            targets(deploy_document(&done, &site, false)),
            [
                "https://moi.github.io/notes/",
                "https://github.com/moi/notes/settings/pages",
                "doc://site"
            ]
        );
        done.first = false;
        assert_eq!(targets(deploy_document(&done, &site, false)).len(), 2);
    }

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
