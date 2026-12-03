//! Couleurs (et marges) d'un document, dans l'éditeur comme dans le rendu.
//!
//! Elles viennent d'un thème tartan (composants `cracotte-*` : voir la
//! famille CDE, `tartan/themes/cde/`), ou, pour les thèmes « egui clair »
//! et « egui sombre », du style d'egui (`from_visuals`). Aucune couleur de
//! thème n'est écrite ici : leur seule source est le thème.

use egui::{Color32, Margin, Visuals};

#[derive(Debug, Clone, PartialEq)]
pub struct DocTheme {
    pub background: Color32,
    pub text: Color32,
    /// Titre du document (`@title`).
    pub title: Color32,
    /// Titres de niveau 1, 2, 3, 4 ; au-delà, on recommence.
    pub levels: [Color32; 4],
    /// Contour des cases.
    pub checkbox: Color32,
    /// Case cochée, avancement complet.
    pub done: Color32,
    /// Texte d'un élément coché, d'un titre FAIT.
    pub done_text: Color32,
    /// Avancement incomplet `[1/3]`.
    pub todo: Color32,
    /// État « À FAIRE » d'un titre.
    pub todo_keyword: Color32,
    /// État « FAIT » d'un titre.
    pub done_keyword: Color32,
    /// Priorité d'un titre, `[#A]`.
    pub priority: Color32,
    pub directive: Color32,
    pub cursor: Color32,
    pub selection: Color32,
    /// Lien (souligné de sa couleur).
    pub link: Color32,
    /// Ligne de mode (barre d'état façon Emacs).
    pub mode_line: Color32,
    pub mode_line_text: Color32,
    /// Ligne de mode de la zone qui n'a pas le clavier.
    pub mode_line_inactive: Color32,
    pub mode_line_inactive_text: Color32,
    /// Marges autour du document.
    pub padding: Margin,
}

impl DocTheme {
    /// Couleurs tirées du style d'egui.
    pub fn from_visuals(v: &Visuals) -> Self {
        let done = if v.dark_mode {
            Color32::from_rgb(0x98, 0xfb, 0x98)
        } else {
            Color32::from_rgb(0x2e, 0x7d, 0x32)
        };
        Self {
            background: v.panel_fill,
            text: v.text_color(),
            title: v.strong_text_color(),
            levels: [
                v.hyperlink_color,
                v.warn_fg_color,
                v.strong_text_color(),
                v.text_color(),
            ],
            checkbox: v.text_color(),
            done,
            done_text: v.weak_text_color(),
            todo: v.error_fg_color,
            todo_keyword: v.error_fg_color,
            done_keyword: done,
            priority: v.strong_text_color(),
            directive: v.weak_text_color(),
            cursor: v.text_cursor.stroke.color,
            selection: v.selection.bg_fill,
            link: v.hyperlink_color,
            mode_line: v.widgets.inactive.weak_bg_fill,
            mode_line_text: v.text_color(),
            // Pas `faint_bg_color` : egui la définit additive (alpha nul),
            // ce qui donne du noir sur un fond vide.
            mode_line_inactive: v.panel_fill,
            mode_line_inactive_text: v.weak_text_color(),
            padding: Margin::symmetric(22, 16),
        }
    }

    pub fn egui_light() -> Self {
        Self::from_visuals(&Visuals::light())
    }

    pub fn egui_dark() -> Self {
        Self::from_visuals(&Visuals::dark())
    }

    /// Couleurs d'un thème tartan ; ce qu'il ne décrit pas vient de
    /// `fallback`.
    pub fn from_theme(theme: &tartan::Theme, fallback: &Self) -> Self {
        let color = |c: &str| theme.style(c).color;
        let background = |c: &str| theme.style(c).background;
        let state = |c: &str, s: &str| theme.state(c, s);
        let heading = |level: usize, or: Color32| {
            color(&format!("cracotte-heading-{}", level + 1)).unwrap_or(or)
        };
        let f = fallback;
        Self {
            background: background("cracotte-document").unwrap_or(f.background),
            text: color("cracotte-document").unwrap_or(f.text),
            title: color("cracotte-title").unwrap_or(f.title),
            levels: [
                heading(0, f.levels[0]),
                heading(1, f.levels[1]),
                heading(2, f.levels[2]),
                heading(3, f.levels[3]),
            ],
            checkbox: color("cracotte-checkbox").unwrap_or(f.checkbox),
            done: state("cracotte-checkbox", "selected")
                .color
                .unwrap_or(f.done),
            done_text: state("cracotte-item", "selected")
                .color
                .unwrap_or(f.done_text),
            todo: color("cracotte-progress-count").unwrap_or(f.todo),
            todo_keyword: color("cracotte-todo-keyword").unwrap_or(f.todo_keyword),
            done_keyword: state("cracotte-todo-keyword", "selected")
                .color
                .unwrap_or(f.done_keyword),
            priority: color("cracotte-priority").unwrap_or(f.priority),
            directive: color("cracotte-directive").unwrap_or(f.directive),
            cursor: background("cracotte-cursor").unwrap_or(f.cursor),
            selection: background("cracotte-selection").unwrap_or(f.selection),
            link: color("cracotte-link").unwrap_or(f.link),
            mode_line: background("cracotte-mode-line").unwrap_or(f.mode_line),
            mode_line_text: color("cracotte-mode-line").unwrap_or(f.mode_line_text),
            mode_line_inactive: state("cracotte-mode-line", "inactive")
                .background
                .unwrap_or(f.mode_line_inactive),
            mode_line_inactive_text: state("cracotte-mode-line", "inactive")
                .color
                .unwrap_or(f.mode_line_inactive_text),
            padding: theme
                .style("cracotte-document")
                .padding
                .map_or(f.padding, tartan::Sides::margin),
        }
    }

    /// Fond et texte de la ligne de mode d'une zone, selon qu'elle a le
    /// clavier (comme `mode-line` / `mode-line-inactive` dans Emacs).
    pub fn mode_line_colors(&self, active: bool) -> (Color32, Color32) {
        if active {
            (self.mode_line, self.mode_line_text)
        } else {
            (self.mode_line_inactive, self.mode_line_inactive_text)
        }
    }

    pub fn level(&self, level: usize) -> Color32 {
        self.levels[level.saturating_sub(1) % self.levels.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les lignes de mode d'egui sont opaques et se distinguent du texte.
    #[test]
    fn egui_mode_lines_are_opaque() {
        for theme in [DocTheme::egui_light(), DocTheme::egui_dark()] {
            for active in [true, false] {
                let (fill, text) = theme.mode_line_colors(active);
                assert_eq!(fill.a(), 255, "{fill:?}");
                assert_ne!(fill, text);
            }
            assert_ne!(theme.mode_line, theme.mode_line_inactive);
        }
    }

    #[test]
    fn a_theme_overrides_only_what_it_describes() {
        let sheet = tartan::css::parse(
            "cracotte-document { background: #2f4f4f; padding: 16px 22px; }\n\
             cracotte-mode-line:inactive { background: #4d4d4d; }",
            "t.css",
        );
        let theme = tartan::Theme::from_sheets("t/t", &[sheet]);
        let fallback = DocTheme::egui_light();
        let doc = DocTheme::from_theme(&theme, &fallback);
        assert_eq!(doc.background, Color32::from_rgb(0x2f, 0x4f, 0x4f));
        assert_eq!(doc.mode_line_inactive, Color32::from_rgb(0x4d, 0x4d, 0x4d));
        assert_eq!(doc.text, fallback.text);
        assert_eq!(doc.padding, Margin::symmetric(22, 16));
    }
}
