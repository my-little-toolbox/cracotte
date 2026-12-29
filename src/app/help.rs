//! Aide : une page du manuel (`manual/*.crac`, intégré par `build.rs`)
//! affichée en texte riche, en lecture seule, dans le buffer du bas (comme
//! la fenêtre `*Help*` d'Emacs). Elle passe par l'éditeur en lecture seule :
//! un curseur s'y déplace au clavier et suit les liens (Entrée).

use cracotte::Document;
use cracotte::editor::EditorState;

use super::{manual, version};

pub struct HelpPane {
    /// Nom affiché dans sa ligne de mode (`*Aide*`, `*Aide case*`).
    pub name: String,
    pub doc: Document,
    pub editor: EditorState,
    /// La page demande le logo de l'application en tête (`@logo`).
    pub logo: bool,
}

impl HelpPane {
    /// Page `name` du manuel ; le sommaire si elle n'existe pas.
    pub fn page(name: &str) -> Self {
        let (name, text) = match manual::page(name) {
            Some(text) => (name, text),
            None => (
                manual::INDEX,
                manual::page(manual::INDEX).unwrap_or_default(),
            ),
        };
        // `{version}` : la version du programme, jamais à recopier à la main.
        let doc = cracotte::parse(&text.replace("{version}", &version::text()));
        let logo = doc.directive("logo").is_some();
        Self {
            name: if name == manual::INDEX {
                "*Aide*".to_owned()
            } else {
                format!("*Aide {name}*")
            },
            editor: EditorState::read_only(&doc),
            doc,
            logo,
        }
    }

    /// Texte riche produit par l'application (compte rendu), en lecture
    /// seule comme une page du manuel.
    pub fn document(name: &str, doc: Document) -> Self {
        Self {
            name: name.to_owned(),
            editor: EditorState::read_only(&doc),
            doc,
            logo: false,
        }
    }

    /// Ligne du curseur, comme `L12` dans Emacs.
    pub fn line(&self) -> Option<usize> {
        self.editor.line(&self.doc)
    }

    /// Le curseur reprend sa place (ou va au début) : l'aide prend le clavier.
    pub fn take_focus(&mut self) {
        match self.editor.current {
            Some(caret) => self.editor.focus(caret),
            None => self.editor.focus_first(&self.doc),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_about_page_shows_the_logo_and_the_version() {
        let about = HelpPane::page("a-propos");
        assert!(about.logo);
        let texts: Vec<&str> = about.doc.blocks.iter().map(|b| b.text.as_str()).collect();
        assert!(texts.contains(&version::text().as_str()), "{texts:?}");
        assert!(!texts.iter().any(|t| t.contains("{version}")));
        assert!(!HelpPane::page("index").logo);
    }
}
