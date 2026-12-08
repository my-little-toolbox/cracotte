//! Manuel intégré : les pages `manual/*.crac`, incluses par `build.rs`.

mod embedded {
    include!(concat!(env!("OUT_DIR"), "/manual.rs"));
}

/// Page d'accueil et sommaire (Ctrl+H h).
pub const INDEX: &str = "index";

/// Nom intégré et texte d'une page, par son nom de fichier sans extension.
fn entry(name: &str) -> Option<&'static (&'static str, &'static str)> {
    embedded::PAGES.iter().find(|(n, _)| *n == name)
}

/// Texte d'une page, par son nom de fichier sans extension.
pub fn page(name: &str) -> Option<&'static str> {
    entry(name).map(|(_, text)| *text)
}

/// Nom intégré (`&'static str`) d'une page, si elle existe.
pub fn name(page: &str) -> Option<&'static str> {
    entry(page).map(|(n, _)| *n)
}

#[cfg(test)]
pub fn names() -> impl Iterator<Item = &'static str> {
    embedded::PAGES.iter().map(|(name, _)| *name)
}
