//! Cracotte : documents à la manière du mode Org d'Emacs, édités en WYSIWYG.
//!
//! La bibliothèque ne dépend que d'egui (plus tartan pour les thèmes,
//! libc pour le fuseau local, image pour les images des documents, syntect
//! et two-face pour la coloration du code), jamais d'eframe, pour être
//! intégrée à une autre application egui
//! (Wasabi) : `render` affiche un document en lecture
//! seule, `editor` l'édite.
//!
//! ```ignore
//! let doc = cracotte::parse(&texte);
//! // Couleurs d'un thème tartan (`cde/emacs`…), ou d'egui sans thème.
//! let theme = match tartan::current(ctx) {
//!     Some(t) => cracotte::theme::DocTheme::from_theme(&t, &cracotte::theme::DocTheme::egui_dark()),
//!     None => cracotte::theme::DocTheme::egui_dark(),
//! };
//! // Texte plus petit (15 points par défaut) pour une zone étroite.
//! let theme = cracotte::theme::DocTheme { text_size: 11.0, ..theme };
//! cracotte::style::frame(&theme).show(ui, |ui| {
//!     cracotte::render::show(ui, &doc, &theme, &mut etat);
//! });
//! ```

pub mod agenda;
pub mod code;
pub mod date;
pub mod document;
pub mod editor;
pub mod export;
pub mod fold;
pub mod formula;
pub mod html;
pub(crate) mod inline;
pub mod instruction;
pub mod ops;
pub mod outline;
pub mod picture;
pub mod render;
pub mod search;
pub mod site;
pub mod style;
pub mod syntax;
pub mod table;
pub mod theme;

mod parse;

pub use document::Document;
pub use parse::{parse, serialize, serialize_content};

/// Extension des fichiers Cracotte.
pub const EXTENSION: &str = "crac";

/// Mot-clé de la première ligne d'un document chiffré (`docs/format/chiffrement.md`).
/// Son contenu ne se lit qu'avec le mot de passe, dans l'application ;
/// une autre application (Wasabi) le reconnaît par `is_encrypted` plutôt
/// que de l'afficher.
pub const ENCRYPTED: &str = "@encrypted";

/// Le texte est celui d'un document chiffré.
pub fn is_encrypted(text: &str) -> bool {
    text.lines()
        .next()
        .is_some_and(|line| line.split_whitespace().next() == Some(ENCRYPTED))
}
