//! Documents ouverts, comme les tampons d'Emacs.

use std::path::{Path, PathBuf};

use cracotte::Document;
use cracotte::editor::EditorState;
use cracotte::ops::Caret;

/// Identifiant stable d'un document ouvert (l'indice change à la fermeture).
pub type BufferId = u64;

pub struct Buffer {
    pub id: BufferId,
    pub path: Option<PathBuf>,
    pub doc: Document,
    /// Texte du fichier à la dernière lecture ou écriture : le document est
    /// modifié si son enregistrement en diffère.
    saved: String,
    dirty: bool,
    pub editor: EditorState,
    /// Défilement de la page à la dernière image : décalage, hauteur
    /// visible, hauteur du contenu (position `Top`/`Bot`/`NN%`).
    pub scroll: (f32, f32, f32),
}

impl Buffer {
    pub fn new(id: BufferId, path: Option<PathBuf>, doc: Document) -> Self {
        let mut editor = EditorState::default();
        if let Some(first) = doc.blocks.iter().find(|b| b.kind.is_text()) {
            editor.focus(Caret {
                block: first.id,
                at: 0,
            });
        }
        Self {
            id,
            path,
            saved: cracotte::serialize(&doc),
            doc,
            dirty: false,
            editor,
            scroll: (0.0, 0.0, 0.0),
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// À appeler après toute modification du document.
    pub fn refresh_dirty(&mut self) {
        self.dirty = cracotte::serialize(&self.doc) != self.saved;
    }

    /// Document vide et jamais enregistré : un fichier ouvert le remplace.
    pub fn is_blank(&self) -> bool {
        self.path.is_none() && !self.dirty && self.saved.is_empty()
    }

    /// Ligne du curseur, comme `L12` dans Emacs.
    pub fn line(&self) -> Option<usize> {
        if self.editor.in_title {
            return Some(1);
        }
        let caret = self.editor.current?;
        self.doc.line_number(caret.block, caret.at)
    }

    pub fn file_name(&self) -> String {
        self.path.as_deref().and_then(Path::file_name).map_or_else(
            || "*sans nom*".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        )
    }

    /// Texte à écrire ; `mark_saved` une fois l'écriture réussie.
    pub fn text(&self) -> String {
        cracotte::serialize(&self.doc)
    }

    pub fn mark_saved(&mut self, path: PathBuf, text: String) {
        self.path = Some(path);
        self.saved = text;
        self.dirty = false;
    }
}
