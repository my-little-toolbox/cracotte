//! Préférences et thème : lecture et écriture de `preferences.conf`,
//! choix du thème (egui ou tartan) et couleurs du document qui en
//! découlent.

use super::*;

/// Thèmes intégrés : le style d'egui, sans fichier.
pub(super) const EGUI_LIGHT: &str = "egui-light";
pub(super) const EGUI_DARK: &str = "egui-dark";

/// Les thèmes intégrés, en tête du menu Thème : identifiant, libellé.
pub(super) const BUILTIN_THEMES: [(&str, &str); 2] =
    [(EGUI_LIGHT, "egui clair"), (EGUI_DARK, "egui sombre")];

impl CracotteApp {
    /// Préférences lues au démarrage ; un thème disparu (non installé)
    /// laisse le thème par défaut. Les problèmes des thèmes s'affichent dans
    /// la barre d'état.
    pub(super) fn load_settings(&mut self) {
        if let Some(path) = &self.settings_path {
            self.settings = preferences::load(path);
        }
        if self.theme_label(&self.settings.theme).is_none() {
            let default = self.default_theme();
            self.message = format!(
                "Thème « {} » introuvable : {}.",
                self.settings.theme,
                self.theme_label(&default).unwrap_or_default()
            );
            self.settings.theme = default;
        }
        if let Some(problem) = self.catalog.problems().first() {
            self.message = problem.clone();
        }
    }

    /// CDE Emacs s'il est installé, sinon egui sombre.
    pub(super) fn default_theme(&self) -> String {
        let default = preferences::Settings::default().theme;
        if self.catalog.get(&default).is_some() {
            default
        } else {
            EGUI_DARK.to_owned()
        }
    }

    /// Thèmes proposés : egui clair et sombre (intégrés), puis ceux de
    /// tartan. (identifiant, nom affiché)
    pub(super) fn theme_choices(&self) -> Vec<(String, String)> {
        let mut choices: Vec<(String, String)> = BUILTIN_THEMES
            .iter()
            .map(|(id, label)| ((*id).to_owned(), (*label).to_owned()))
            .collect();
        choices.extend(
            self.catalog
                .themes()
                .iter()
                .map(|t| (t.id.clone(), t.label())),
        );
        choices
    }

    pub(super) fn theme_label(&self, id: &str) -> Option<String> {
        self.theme_choices()
            .into_iter()
            .find(|(i, _)| i == id)
            .map(|(_, label)| label)
    }

    /// Applique le thème choisi : habillage (egui, `cde.rs`) et couleurs du
    /// document.
    pub(super) fn apply_theme(&mut self, ctx: &egui::Context) {
        match self.settings.theme.as_str() {
            EGUI_LIGHT => {
                cde::apply(ctx, None, false);
                self.colors = DocTheme::egui_light();
            }
            EGUI_DARK => {
                cde::apply(ctx, None, true);
                self.colors = DocTheme::egui_dark();
            }
            id => match self.catalog.get(id) {
                Some(theme) => {
                    cde::apply(ctx, Some(&theme), false);
                    self.colors = DocTheme::from_theme(&theme, &DocTheme::egui_light());
                }
                None => {
                    cde::apply(ctx, None, true);
                    self.colors = DocTheme::egui_dark();
                }
            },
        }
    }

    /// Couleurs du document pour le thème choisi.
    pub(super) fn doc_theme(&self) -> DocTheme {
        self.colors.clone()
    }

    pub(super) fn set_theme(&mut self, id: String) {
        let Some(label) = self.theme_label(&id) else {
            return;
        };
        self.message = format!("Thème : {label}");
        self.settings.theme = id;
        self.restyle = true;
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
