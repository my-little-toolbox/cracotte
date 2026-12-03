//! Saisie dans la barre d'état, comme le minibuffer d'Emacs : l'invite et
//! la frappe s'affichent à la place des messages. Sert à créer et modifier
//! un lien (Ctrl+N n, Ctrl+N e) : d'abord son texte, puis sa cible ; s'il y
//! avait une sélection, son texte est déjà connu et l'on passe à la cible.
//! Sert aussi au nom du fichier à enregistrer, une fois son dossier choisi
//! dans le buffer du bas (Ctrl+F a). Entrée valide une étape, Échap
//! abandonne.

use std::path::PathBuf;

use cracotte::document::BlockId;
use cracotte::theme::DocTheme;
use eframe::egui::{Align2, FontId, Frame, Id, Label, Margin, RichText, Sense, TextEdit, Ui, vec2};

use super::buffers::BufferId;

/// Ce que l'on saisit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Text,
    Target,
}

/// Saisie d'un lien en cours, sur les caractères `range` d'un bloc (vide :
/// au curseur).
#[derive(Debug, Clone)]
pub struct LinkPrompt {
    pub buffer: BufferId,
    pub block: BlockId,
    pub range: (usize, usize),
    pub step: Step,
    /// Texte du lien, une fois saisi.
    pub text: String,
    /// Cible proposée à l'étape suivante (celle du lien modifié).
    pub target: String,
    /// Frappe en cours.
    pub input: String,
    /// Raccourci qui a lancé la saisie, rappelé dans le buffer de raccourcis.
    pub chord: String,
    /// Le champ doit prendre le clavier (début de chaque étape).
    focus: bool,
}

impl LinkPrompt {
    /// `text` : texte connu (sélection : on passe directement à la cible ;
    /// lien modifié : proposé à la saisie). `target` : cible proposée.
    pub fn new(
        (buffer, block): (BufferId, BlockId),
        range: (usize, usize),
        text: Option<String>,
        target: String,
        chord: String,
        skip_text: bool,
    ) -> Self {
        let text = text.unwrap_or_default();
        let (step, input) = if skip_text {
            (Step::Target, target.clone())
        } else {
            (Step::Text, text.clone())
        };
        Self {
            buffer,
            block,
            range,
            step,
            text,
            target,
            input,
            chord,
            focus: true,
        }
    }

    /// Entrée : passe à l'étape suivante. Vrai quand la saisie est finie.
    pub fn submit(&mut self) -> bool {
        match self.step {
            Step::Text => {
                self.text = std::mem::take(&mut self.input);
                self.input = self.target.clone();
                self.step = Step::Target;
                self.focus = true;
                false
            }
            Step::Target => {
                self.target = std::mem::take(&mut self.input).trim().to_owned();
                // Sans texte saisi, le lien montre sa cible.
                if self.text.trim().is_empty() {
                    self.text = self.target.clone();
                }
                true
            }
        }
    }

    fn label(&self) -> &'static str {
        match self.step {
            Step::Text => "Texte du lien : ",
            Step::Target => "Lien (file://, http(s)://, crac://, doc://) : ",
        }
    }
}

/// Nom du fichier à enregistrer dans `dir`.
#[derive(Debug, Clone)]
pub struct FileNamePrompt {
    /// Document à enregistrer.
    pub buffer: BufferId,
    pub dir: PathBuf,
    pub input: String,
    pub chord: String,
    focus: bool,
}

impl FileNamePrompt {
    pub fn new(buffer: BufferId, dir: PathBuf, name: String, chord: String) -> Self {
        Self {
            buffer,
            dir,
            input: name,
            chord,
            focus: true,
        }
    }
}

/// Saisie en cours dans la barre d'état.
#[derive(Debug, Clone)]
pub enum Prompt {
    Link(LinkPrompt),
    FileName(FileNamePrompt),
}

impl Prompt {
    /// Raccourci, invite, frappe et demande de clavier.
    fn parts(&mut self) -> (&str, String, &mut String, &mut bool) {
        match self {
            Prompt::Link(p) => (&p.chord, p.label().to_owned(), &mut p.input, &mut p.focus),
            Prompt::FileName(p) => (
                &p.chord,
                format!("Nom du fichier (dans {}/) : ", p.dir.display()).replace("//", "/"),
                &mut p.input,
                &mut p.focus,
            ),
        }
    }
}

/// Dessine la saisie dans la barre d'état : le raccourci à gauche (buffer de
/// raccourcis), l'invite, puis le champ.
pub fn show(ui: &mut Ui, prompt: &mut Prompt, theme: &DocTheme, zone_width: f32) {
    let (chord, label, input, focus) = prompt.parts();
    let font = FontId::monospace(13.0);
    ui.horizontal(|ui| {
        let height = ui.text_style_height(&eframe::egui::TextStyle::Monospace) + 2.0;
        let (rect, _) = ui.allocate_exact_size(vec2(zone_width, height), Sense::hover());
        ui.painter().text(
            rect.left_center() + vec2(4.0, 0.0),
            Align2::LEFT_CENTER,
            chord,
            font.clone(),
            theme.text,
        );
        ui.add_space(6.0);
        ui.add(Label::new(
            RichText::new(label).font(font.clone()).color(theme.title),
        ));
        ui.visuals_mut().selection.bg_fill = theme.selection;
        // Curseur plein, comme dans le document.
        let cursor = cracotte::style::BlockCursor::before(ui);
        let output = TextEdit::singleline(input)
            .id(Id::unique("cracotte-minibuffer"))
            .frame(Frame::new())
            .margin(Margin::ZERO)
            .font(font)
            .text_color(theme.text)
            .desired_width(f32::INFINITY)
            .show(ui);
        cursor.paint(ui, &output, theme.cursor, theme.background);
        let response = output.response;
        // Le champ garde le clavier tant que la saisie dure.
        if std::mem::take(focus) || !response.has_focus() {
            response.request_focus();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_then_target() {
        let mut p = LinkPrompt::new(
            (1, 2),
            (3, 3),
            None,
            String::new(),
            "Ctrl+N n".into(),
            false,
        );
        assert_eq!(p.step, Step::Text);
        p.input = "la doc".into();
        assert!(!p.submit());
        assert_eq!(p.step, Step::Target);
        p.input = " doc://index ".into();
        assert!(p.submit());
        assert_eq!(
            (p.text.as_str(), p.target.as_str()),
            ("la doc", "doc://index")
        );
    }

    #[test]
    fn a_selection_skips_the_text_and_an_empty_text_shows_the_target() {
        let mut p = LinkPrompt::new(
            (1, 2),
            (0, 4),
            Some("Lire".into()),
            String::new(),
            "Ctrl+N n".into(),
            true,
        );
        assert_eq!(p.step, Step::Target);
        p.input = "https://e.fr".into();
        assert!(p.submit());
        assert_eq!(p.text, "Lire");
        let mut p = LinkPrompt::new((1, 2), (0, 0), None, String::new(), String::new(), false);
        p.submit();
        p.input = "https://e.fr".into();
        p.submit();
        assert_eq!(p.text, "https://e.fr");
    }

    #[test]
    fn editing_offers_the_current_text_and_target() {
        let mut p = LinkPrompt::new(
            (1, 2),
            (0, 4),
            Some("Lire".into()),
            "doc://aide".into(),
            String::new(),
            false,
        );
        assert_eq!(p.input, "Lire");
        p.submit();
        assert_eq!(p.input, "doc://aide");
    }
}
