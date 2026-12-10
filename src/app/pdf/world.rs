//! Ce que Typst voit du monde, réduit au minimum : la source du document
//! (`main.typ`), ses images en mémoire (`/img/N`) et les polices d'egui,
//! celles de l'éditeur. Aucun accès au disque ni au réseau : un nom de
//! fichier glissé dans le document ne mène nulle part.

use std::sync::LazyLock;

use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Duration};
use typst::syntax::{FileId, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};

/// Police du texte (Ubuntu Light, comme l'éditeur).
pub const TEXT_FONT: &str = "Ubuntu";
/// Police du code (Hack).
pub const CODE_FONT: &str = "Hack";

/// Lues une fois pour toutes, partagées par tous les exports : celles
/// d'egui (comme l'éditeur, sans police d'emoji).
static FONTS: LazyLock<(LazyHash<FontBook>, Vec<Font>)> = LazyLock::new(|| {
    let fonts: Vec<Font> = [
        epaint_default_fonts::UBUNTU_LIGHT,
        epaint_default_fonts::HACK_REGULAR,
    ]
    .into_iter()
    .flat_map(|data| Font::iter(Bytes::new(data)))
    .collect();
    (LazyHash::new(FontBook::from_fonts(&fonts)), fonts)
});

static LIBRARY: LazyLock<LazyHash<Library>> = LazyLock::new(|| LazyHash::new(Library::default()));

/// Chemin virtuel de la `n`-ième image du document.
pub fn image_path(n: usize) -> String {
    format!("/img/{n}")
}

pub struct PdfWorld {
    main: FileId,
    source: Source,
    images: Vec<(FileId, Bytes)>,
}

impl PdfWorld {
    /// `markup` : la source Typst ; `images` : les octets de chaque image,
    /// dans l'ordre de `image_path`.
    pub fn new(markup: String, images: Vec<Vec<u8>>) -> Self {
        let main = file_id("/main.typ");
        let images = images
            .into_iter()
            .enumerate()
            .map(|(n, data)| (file_id(&image_path(n)), Bytes::new(data)))
            .collect();
        Self {
            main,
            source: Source::new(main, markup),
            images,
        }
    }
}

fn file_id(path: &str) -> FileId {
    let vpath = VirtualPath::new(path).expect("chemin virtuel valide");
    RootedPath::new(VirtualRoot::Project, vpath).intern()
}

impl World for PdfWorld {
    fn library(&self) -> &LazyHash<Library> {
        &LIBRARY
    }

    fn book(&self) -> &LazyHash<FontBook> {
        &FONTS.0
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if id == self.main {
            Ok(self.source.clone())
        } else {
            Err(FileError::AccessDenied)
        }
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        self.images
            .iter()
            .find(|(file, _)| *file == id)
            .map(|(_, data)| data.clone())
            .ok_or(FileError::AccessDenied)
    }

    fn font(&self, index: usize) -> Option<Font> {
        FONTS.1.get(index).cloned()
    }

    /// Pas de date : le même document donne le même PDF.
    fn today(&self, _offset: Option<Duration>) -> Option<Datetime> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fonts_of_the_editor_are_known() {
        let families: Vec<&str> = FONTS.0.families().map(|(name, _)| name).collect();
        assert!(families.contains(&TEXT_FONT), "{families:?}");
        assert!(families.contains(&CODE_FONT), "{families:?}");
    }
}
