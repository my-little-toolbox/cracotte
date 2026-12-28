//! Préférences et thème : lecture et écriture de `preferences.conf`, choix
//! du thème (`Theme`), qui donne les couleurs du document et de l'habillage.

use super::*;

impl CracotteApp {
    /// Préférences lues au démarrage.
    pub(super) fn load_settings(&mut self) {
        if let Some(path) = &self.settings_path {
            self.settings = preferences::load(path);
        }
    }

    /// Couleurs du document pour le thème choisi.
    pub(super) fn doc_theme(&self) -> DocTheme {
        self.settings.theme.colors()
    }

    pub(super) fn set_theme(&mut self, theme: Theme) {
        self.message = format!("Thème : {}", theme.label());
        self.settings.theme = theme;
        self.save_settings();
    }

    /// Les préférences s'enregistrent dès qu'elles changent.
    pub(super) fn save_settings(&mut self) {
        let Some(path) = &self.settings_path else {
            return;
        };
        if let Err(e) = preferences::save(path, &self.settings) {
            self.message = format!("Préférences non enregistrées ({}) : {e}", path.display());
        }
    }
}
