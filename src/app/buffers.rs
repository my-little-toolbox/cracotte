//! Documents ouverts, comme les tampons d'Emacs.

use std::path::{Path, PathBuf};

use cracotte::Document;
use cracotte::document::BlockId;
use cracotte::editor::EditorState;
use cracotte::instruction;
use cracotte::ops::Caret;

use super::crypt;

/// Identifiant stable d'un document ouvert (l'indice change à la fermeture).
pub type BufferId = u64;

pub struct Buffer {
    pub id: BufferId,
    pub path: Option<PathBuf>,
    pub doc: Document,
    /// Contenu du fichier à la dernière lecture ou écriture, sans l'état
    /// d'affichage : le document est modifié si son contenu en diffère.
    saved: String,
    /// Enregistrement complet (état d'affichage compris) à la dernière
    /// lecture ou écriture : à la fermeture, s'il a changé sans que le
    /// contenu change, le fichier est réécrit sans rien demander.
    saved_view: String,
    /// Texte du fichier tel que lu ou écrit : s'il a changé sur le disque
    /// depuis, l'état d'affichage n'y est pas réécrit.
    disk: Option<String>,
    dirty: bool,
    /// Clef du document chiffré (Ctrl+F c) : il est chiffré à chaque
    /// écriture.
    key: Option<crypt::Key>,
    /// Chiffré ou déchiffré depuis la dernière écriture : à enregistrer.
    key_changed: bool,
    pub editor: EditorState,
    /// Défilement de la page à la dernière image : décalage, hauteur
    /// visible, hauteur du contenu (position `Top`/`Bot`/`NN%`).
    pub scroll: (f32, f32, f32),
    /// Positions quittées par un saut du plan (Ctrl+T t), la plus récente
    /// en dernier : Ctrl+T p y revient.
    pub marks: Vec<Caret>,
}

/// Le document `buffer` parmi `buffers`, et l'indice de son bloc `block` :
/// `None` si l'un ou l'autre n'existe plus (document fermé, bloc retiré).
pub fn locate(
    buffers: &mut [Buffer],
    buffer: BufferId,
    block: BlockId,
) -> Option<(&mut Buffer, usize)> {
    let buffer = buffers.iter_mut().find(|b| b.id == buffer)?;
    let index = buffer.doc.index_of(block)?;
    Some((buffer, index))
}

impl Buffer {
    /// Le repli et le curseur enregistrés dans le document (`@fold`,
    /// `@cursor`) sont repris ; sinon, tout est déplié, curseur au début.
    /// `disk` : texte du fichier tel qu'il vient d'être lu.
    pub fn new(id: BufferId, path: Option<PathBuf>, doc: Document, disk: Option<String>) -> Self {
        let mut editor = EditorState::default();
        let (folds, caret) = instruction::read_view(&doc);
        let first = doc
            .blocks
            .iter()
            .find(|b| b.kind.is_text())
            .map(|b| Caret { block: b.id, at: 0 });
        if let Some(caret) = caret.or(first) {
            editor.focus(caret);
            // Le menu agit sur lui avant même la première image.
            editor.current = Some(caret);
        }
        // Un curseur dans une section repliée remonte sur son titre.
        cracotte::editor::set_folds(&doc, &mut editor, folds);
        Self {
            id,
            path,
            saved: cracotte::serialize_content(&doc),
            saved_view: cracotte::serialize(&doc),
            disk,
            doc,
            dirty: false,
            key: None,
            key_changed: false,
            editor,
            scroll: (0.0, 0.0, 0.0),
            marks: Vec::new(),
        }
    }

    /// Réécrit dans le document son état d'affichage (repli, curseur), sans
    /// le rendre modifié.
    pub fn sync_view(&mut self) {
        let caret = if self.editor.in_title {
            None
        } else {
            self.editor.current
        };
        instruction::sync_view(&mut self.doc, &self.editor.folded, caret);
    }

    /// Document chiffré ouvert avec sa clef : il le reste.
    pub fn keep_key(&mut self, key: crypt::Key) {
        self.key = Some(key);
    }

    pub fn is_encrypted(&self) -> bool {
        self.key.is_some()
    }

    /// Chiffre le document (nouvelle clef, ou nouveau mot de passe), ou le
    /// déchiffre (`None`) : il sera écrit ainsi au prochain enregistrement.
    pub fn set_key(&mut self, key: Option<crypt::Key>) {
        self.key = key;
        self.key_changed = true;
    }

    /// Texte du fichier pour le contenu `text` : chiffré si le document
    /// l'est.
    pub fn encode(&self, text: &str) -> String {
        match &self.key {
            Some(key) => key.seal(text),
            None => text.to_owned(),
        }
    }

    /// Texte à écrire à la fermeture pour garder l'état d'affichage : le
    /// document n'est pas modifié, a un fichier, son état a changé, et le
    /// fichier est encore tel qu'on l'a lu ou écrit.
    pub fn view_to_write(&mut self) -> Option<(PathBuf, String)> {
        if self.is_dirty() {
            return None;
        }
        let path = self.path.clone()?;
        self.sync_view();
        let text = cracotte::serialize(&self.doc);
        if text == self.saved_view {
            return None;
        }
        let on_disk = std::fs::read_to_string(&path).ok();
        (on_disk.is_some() && on_disk == self.disk).then_some((path, text))
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty || self.key_changed
    }

    /// À appeler après toute modification du document.
    pub fn refresh_dirty(&mut self) {
        self.dirty = cracotte::serialize_content(&self.doc) != self.saved;
    }

    /// Document vide et jamais enregistré : un fichier ouvert le remplace.
    pub fn is_blank(&self) -> bool {
        self.path.is_none() && !self.is_dirty() && self.saved.is_empty()
    }

    /// Ligne du curseur, comme `L12` dans Emacs.
    pub fn line(&self) -> Option<usize> {
        self.editor.line(&self.doc)
    }

    pub fn file_name(&self) -> String {
        self.path.as_deref().and_then(Path::file_name).map_or_else(
            || "*sans nom*".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        )
    }

    /// Texte à écrire, état d'affichage compris ; `mark_saved` une fois
    /// l'écriture réussie.
    pub fn text(&mut self) -> String {
        self.sync_view();
        cracotte::serialize(&self.doc)
    }

    /// `text` : contenu écrit ; `written` : texte du fichier (chiffré si le
    /// document l'est, `encode`).
    pub fn mark_saved(&mut self, path: PathBuf, text: String, written: String) {
        self.path = Some(path);
        self.saved = cracotte::serialize_content(&self.doc);
        self.saved_view = text;
        self.disk = Some(written);
        self.dirty = false;
        self.key_changed = false;
    }
}
