//! Exporter en PDF (Ctrl+F p) : le document courant seul, tel qu'il est à
//! l'écran, devient `notes.pdf` à côté de `notes.crac`. Mêmes règles que
//! l'export en HTML d'un document seul (`cracotte::export`), mais pleine
//! largeur, au format du papier des préférences (`pdf_paper`, A4 par
//! défaut).
//!
//! Tout se fait en Rust, sans programme externe : le document est traduit
//! en Typst (`markup`), mis en page et écrit en PDF par Typst, en mémoire
//! (`world` : polices de l'éditeur, images, rien du disque). Dans un fil à
//! part, pour que la fenêtre ne se fige pas sur un long document. Le PDF
//! ne contient pas de date : un document qui n'a pas changé donne le même
//! fichier, qui n'est pas réécrit.

mod markup;
mod world;

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use cracotte::export::Export;
use typst_layout::PagedDocument;

use super::*;

/// Format du papier d'un PDF (réglage `pdf_paper`, A4 par défaut).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Paper {
    A3,
    #[default]
    A4,
    A5,
    Letter,
    Legal,
}

impl Paper {
    pub const ALL: [Paper; 5] = [Paper::A3, Paper::A4, Paper::A5, Paper::Letter, Paper::Legal];

    /// Nom dans les préférences (`a4`, `letter`…).
    pub fn id(self) -> &'static str {
        match self {
            Paper::A3 => "a3",
            Paper::A4 => "a4",
            Paper::A5 => "a5",
            Paper::Letter => "letter",
            Paper::Legal => "legal",
        }
    }

    /// Nom pour l'utilisateur (`A4`, `Letter`).
    pub fn label(self) -> &'static str {
        match self {
            Paper::A3 => "A3",
            Paper::A4 => "A4",
            Paper::A5 => "A5",
            Paper::Letter => "Letter",
            Paper::Legal => "Legal",
        }
    }

    /// Nom du papier pour Typst.
    fn typst(self) -> &'static str {
        match self {
            Paper::A3 => "a3",
            Paper::A4 => "a4",
            Paper::A5 => "a5",
            Paper::Letter => "us-letter",
            Paper::Legal => "us-legal",
        }
    }

    /// `a4`, `A4`… ; `None` pour un format inconnu.
    pub fn parse(text: &str) -> Option<Paper> {
        let text = text.trim();
        Paper::ALL
            .into_iter()
            .find(|p| p.id().eq_ignore_ascii_case(text))
    }
}

/// Export en cours, dans son fil : le fichier a-t-il été écrit ?
pub(super) struct PdfJob {
    result: Receiver<Result<bool, String>>,
    export: Export,
    paper: Paper,
}

impl CracotteApp {
    pub(super) fn export_pdf(&mut self) {
        if self.pdf_job.is_some() {
            self.message = "Un export en PDF est déjà en cours.".to_owned();
            return;
        }
        let buffer = self.buffer();
        let Some(path) = buffer.path.clone() else {
            self.message =
                "Enregistrez d'abord le document : le PDF se place à côté de son fichier."
                    .to_owned();
            return;
        };
        // Le PDF serait en clair : un document chiffré ne s'exporte pas.
        if buffer.is_encrypted() {
            self.message =
                "Document chiffré : pas d'export en PDF, qui l'écrirait en clair.".to_owned();
            return;
        }
        let paper = self.settings.pdf_paper;
        let markup = markup::markup(&buffer.doc, &path, paper);
        let out = path.with_extension("pdf");
        let (send, result) = mpsc::channel();
        let target = out.clone();
        let (source, images) = (markup.source, markup.images);
        std::thread::spawn(move || {
            let written = render(source, images).and_then(|pdf| {
                cracotte::site::write_if_changed(&target, &pdf)
                    .map_err(|e| format!("{} : {e}", target.display()))
            });
            let _ = send.send(written);
        });
        self.pdf_job = Some(PdfJob {
            result,
            export: Export {
                out,
                written: false,
                warnings: markup.warnings,
            },
            paper,
        });
        self.message = format!("Export en PDF ({})…", paper.label());
    }

    /// À chaque image : l'export est-il fini ?
    pub(super) fn poll_pdf(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.pdf_job else {
            return;
        };
        let result = match job.result.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(100));
                return;
            }
            Err(TryRecvError::Disconnected) => Err("la mise en page s'est arrêtée".to_owned()),
        };
        let Some(mut job) = self.pdf_job.take() else {
            return;
        };
        match result {
            Ok(written) => {
                job.export.written = written;
                self.message = format!(
                    "Document exporté dans {}{}.",
                    job.export.out.display(),
                    super::publish::warning_count(job.export.warnings.len())
                );
                let doc = super::publish::pdf_document(&job.export, job.paper);
                self.show_report("*PDF*", doc);
            }
            Err(e) => self.message = format!("Export en PDF impossible : {e}."),
        }
        ctx.request_repaint();
    }
}

/// Met en page `source` (Typst) et en fait un PDF.
fn render(source: String, images: Vec<Vec<u8>>) -> Result<Vec<u8>, String> {
    let world = world::PdfWorld::new(source, images);
    let first = |errors: typst::ecow::EcoVec<typst::diag::SourceDiagnostic>| {
        errors
            .first()
            .map(|e| e.message.to_string())
            .unwrap_or_else(|| "erreur de mise en page".to_owned())
    };
    let document: PagedDocument = typst::compile(&world).output.map_err(first)?;
    typst_pdf::pdf(&document, &typst_pdf::PdfOptions::default()).map_err(first)
}

/// Le PDF de `doc` (enregistré en `source`), sans rien écrire.
#[cfg(test)]
fn pdf_of(doc: &Document, source: &std::path::Path, paper: Paper) -> (Vec<u8>, Vec<String>) {
    let markup = markup::markup(doc, source, paper);
    let pdf = render(markup.source.clone(), markup.images)
        .unwrap_or_else(|e| panic!("{e}\n{}", markup.source));
    (pdf, markup.warnings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn paper_names_are_read() {
        assert_eq!(Paper::parse("a4"), Some(Paper::A4));
        assert_eq!(Paper::parse(" Letter "), Some(Paper::Letter));
        assert_eq!(Paper::parse("b5"), None);
        for paper in Paper::ALL {
            assert_eq!(Paper::parse(paper.id()), Some(paper));
        }
    }

    /// Taille de la première page, en points.
    fn media_box(pdf: &[u8]) -> String {
        let text = String::from_utf8_lossy(pdf);
        let at = text.find("/MediaBox").expect("une page");
        text[at..].split(']').next().unwrap().to_owned()
    }

    #[test]
    fn every_kind_of_block_becomes_a_pdf() {
        let doc = cracotte::parse(
            "@title Essai # $ * _ ] \\ \"guillemets\"\n\
             @page.toc\n\
             * Titre #set text(red)\n\
             Voir [l'autre](crac://autre.crac) et [le web](https://exemple.org).\n\
             Deuxième ligne.\n\
             - [ ] À faire\n  - [X] Fait\n\
             @code rust\nfn main() {\n    let x = \"a\";\n}\n@end code\n\
             | Nom | Prix |\n|-----+------|\n| Pain | 1,20 |\n| Lait | 0,95 |\n",
        );
        let (pdf, warnings) = pdf_of(&doc, Path::new("/nulle/part/notes.crac"), Paper::A4);
        assert!(pdf.starts_with(b"%PDF"));
        assert!(
            media_box(&pdf).contains("595.27") || media_box(&pdf).contains("595.28"),
            "{}",
            media_box(&pdf)
        );
        let text = String::from_utf8_lossy(&pdf);
        assert!(
            text.contains("file:///nulle/part/autre.pdf"),
            "lien vers autre.pdf"
        );
        assert!(text.contains("https://exemple.org"));
        assert_eq!(
            warnings,
            vec!["lien vers un document absent : crac://autre.crac".to_owned()]
        );
        // Pas de date : le même document donne le même PDF.
        assert_eq!(
            pdf,
            pdf_of(&doc, Path::new("/nulle/part/notes.crac"), Paper::A4).0
        );
    }

    #[test]
    fn the_paper_size_follows_the_setting() {
        let doc = cracotte::parse("texte\n");
        let (pdf, _) = pdf_of(&doc, Path::new("/a/b.crac"), Paper::Letter);
        assert!(media_box(&pdf).contains("612"), "{}", media_box(&pdf));
    }

    #[test]
    fn a_missing_image_is_a_warning() {
        let doc = cracotte::parse("@image.file manque.png\n");
        let (pdf, warnings) = pdf_of(&doc, Path::new("/nulle/part/img.crac"), Paper::A4);
        assert!(pdf.starts_with(b"%PDF"));
        assert!(warnings[0].starts_with("image introuvable : manque.png"));
    }
}
