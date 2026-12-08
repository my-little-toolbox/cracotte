//! Images du document (Ctrl+O) : en insérer une choisie dans le buffer du
//! bas, liée ou intégrée (question à une lettre), en coller une (Ctrl+V),
//! intégrer une image liée, en changer la taille au clavier. Le
//! redimensionnement à la souris (poignées) est dans l'éditeur.

use std::path::{Path, PathBuf};

use cracotte::document::Kind;
use cracotte::picture::{self, Picture, Source};

use super::*;

/// Facteur d'agrandissement de Ctrl+O + (et de réduction, Ctrl+O -).
const STEP: f32 = 1.25;

impl CracotteApp {
    /// Ctrl+O i : choisir l'image dans le buffer du bas.
    pub(super) fn ask_image(&mut self) {
        self.browse(Purpose::Image);
    }

    /// Image choisie dans la liste : la lier ou l'intégrer ? La question
    /// porte sur le document courant, de nouveau affiché.
    pub(super) fn ask_link_or_embed(&mut self, path: PathBuf) {
        self.pane = None;
        self.focus_document();
        let Some(block) = self.anchor() else {
            self.message = "Aucun bloc où insérer l'image.".to_owned();
            return;
        };
        let buffer = self.buffer().id;
        self.start_prompt(Prompt::Ask(Question::Image {
            buffer,
            block,
            path,
        }));
    }

    /// Bloc après lequel insérer une image : celui du curseur, sinon le
    /// dernier bloc où se pose le curseur.
    fn anchor(&self) -> Option<BlockId> {
        let buffer = self.buffer();
        let doc = &buffer.doc;
        buffer
            .editor
            .current
            .filter(|c| !buffer.editor.in_title && doc.index_of(c.block).is_some())
            .map(|c| c.block)
            .or_else(|| {
                doc.blocks
                    .iter()
                    .rev()
                    .find(|b| b.kind.is_selectable())
                    .map(|b| b.id)
            })
    }

    /// Insère l'image du fichier `path` après le bloc `block` du document
    /// `buffer` : intégrée (`embed`) ou liée.
    pub(super) fn insert_image_file(
        &mut self,
        buffer: BufferId,
        block: BlockId,
        path: &Path,
        embed: bool,
    ) {
        let Some((buf, index)) = buffers::locate(&mut self.buffers, buffer, block) else {
            self.message = "Le document a changé : image non insérée.".to_owned();
            return;
        };
        let data = match std::fs::read(path) {
            Ok(data) => data,
            Err(e) => {
                self.message = format!("Erreur : {} : {e}", path.display());
                return;
            }
        };
        let bytes = data.len();
        let base = buf
            .path
            .as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf);
        let found = if embed {
            picture::embed(&mut buf.doc, data).map(|(name, size)| (Source::Embedded(name), size))
        } else {
            picture::probe(&data).map(|(_, size)| {
                (
                    Source::File(picture::link_path(path, base.as_deref())),
                    size,
                )
            })
        };
        let (source, natural) = match found {
            Ok(found) => found,
            Err(e) => {
                self.message = format!("{} : {e}", path.display());
                return;
            }
        };
        let note = match &source {
            Source::Embedded(_) => format!(
                "Image intégrée au document ({}).",
                picture::human_size(bytes)
            ),
            Source::File(link) => format!("Image liée : {link}"),
        };
        let text = Picture::text(&source, Some(picture::initial_size(natural)));
        insert(buf, index, text);
        self.message = note;
        self.focus_document();
    }

    /// Image collée (Ctrl+V) : compressée sans perte et intégrée au
    /// curseur.
    pub(super) fn paste_image(&mut self) {
        let Some(image) = self.pasted.take() else {
            return;
        };
        let Some(block) = self.anchor() else {
            return;
        };
        let (mime, data) = match picture::compress(&image) {
            Ok(found) => found,
            Err(e) => {
                self.message = format!("Image collée illisible : {e}");
                return;
            }
        };
        let bytes = data.len();
        let natural = [image.size[0] as u32, image.size[1] as u32];
        let buffer = self.buffer_mut();
        let Some(index) = buffer.doc.index_of(block) else {
            return;
        };
        let name = buffer
            .doc
            .add_blob(cracotte::document::Blob::new(mime, data));
        let text = Picture::text(
            &Source::Embedded(name),
            Some(picture::initial_size(natural)),
        );
        insert(buffer, index, text);
        let format = mime.trim_start_matches("image/").to_uppercase();
        self.message = format!(
            "Image collée, intégrée au document ({format}, {}).",
            picture::human_size(bytes)
        );
    }

    /// Image sous le curseur : indice de son bloc et ce qu'elle dit.
    fn current_image(&mut self) -> Option<(usize, Picture)> {
        let buffer = self.buffer();
        let found = buffer
            .editor
            .current
            .and_then(|c| buffer.doc.index_of(c.block))
            .filter(|&i| buffer.doc.blocks[i].kind == Kind::Image)
            .map(|i| (i, Picture::read(&buffer.doc.blocks[i].text)));
        if found.is_none() {
            self.message =
                "Pas d'image sous le curseur : un clic sur une image la sélectionne.".to_owned();
        }
        found
    }

    /// Ctrl+O e : l'image liée sous le curseur passe dans le document.
    pub(super) fn embed_image(&mut self) {
        let Some((index, picture)) = self.current_image() else {
            return;
        };
        let Some(Source::File(link)) = &picture.source else {
            self.message = "Cette image est déjà intégrée au document.".to_owned();
            return;
        };
        let buffer = self.buffer_mut();
        let base = buffer.path.as_deref().and_then(Path::parent);
        let path = picture::resolve(link, base);
        let embedded = std::fs::read(&path)
            .map_err(|e| format!("{} : {e}", path.display()))
            .and_then(|data| {
                let bytes = data.len();
                picture::embed(&mut buffer.doc, data).map(|(name, _)| (name, bytes))
            });
        match embedded {
            Ok((name, bytes)) => {
                cracotte::ops::set_image_source(&mut buffer.doc, index, &Source::Embedded(name));
                buffer.refresh_dirty();
                self.message = format!(
                    "Image intégrée au document ({}).",
                    picture::human_size(bytes)
                );
            }
            Err(e) => self.message = format!("Erreur : {e}"),
        }
    }

    /// Ctrl+O + / - / o : image sous le curseur plus grande, plus petite, à
    /// sa taille d'origine.
    pub(super) fn resize_image(&mut self, step: i32) {
        let Some((index, picture)) = self.current_image() else {
            return;
        };
        let buffer = self.buffer_mut();
        let base = buffer.path.as_deref().and_then(Path::parent);
        let size = match (step, picture.size) {
            (0, _) | (_, None) => match natural_size(&buffer.doc, &picture, base) {
                Ok(size) => size,
                Err(e) => {
                    self.message = format!("Image illisible : {e}");
                    return;
                }
            },
            (_, Some(size)) => size,
        };
        let size = match step {
            0 => size,
            s if s > 0 => picture::scaled(size, STEP),
            _ => picture::scaled(size, 1.0 / STEP),
        };
        if cracotte::ops::set_image_size(&mut buffer.doc, index, size) {
            buffer.refresh_dirty();
        }
        self.message = format!("Image : {}.", picture::write_size(size).replace('x', " × "));
    }
}

/// Insère l'image `text` après le bloc `index` ; le curseur va sur elle.
fn insert(buffer: &mut buffers::Buffer, index: usize, text: String) {
    let caret = cracotte::ops::insert_image(&mut buffer.doc, index, text);
    buffer.editor.current = Some(caret);
    buffer.editor.focus(caret);
    buffer.refresh_dirty();
}

/// Taille naturelle de l'image, en pixels.
fn natural_size(
    doc: &cracotte::Document,
    picture: &Picture,
    base: Option<&Path>,
) -> Result<[u32; 2], String> {
    let data: Vec<u8> = match &picture.source {
        Some(Source::Embedded(name)) => doc
            .blobs
            .get(name)
            .map(|b| b.data.to_vec())
            .ok_or_else(|| format!("données « {name} » absentes"))?,
        Some(Source::File(link)) => {
            let path = picture::resolve(link, base);
            std::fs::read(&path).map_err(|e| format!("{} : {e}", path.display()))?
        }
        None => return Err("image sans fichier".to_owned()),
    };
    picture::probe(&data).map(|(_, size)| size)
}
