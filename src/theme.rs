//! Couleurs (et marges) d'un document, dans l'éditeur comme dans le rendu.
//!
//! Elles viennent d'un thème tartan (composants `cracotte-*` : voir la
//! famille CDE, `tartan/themes/cde/`), ou, pour les thèmes « egui clair »
//! et « egui sombre », du style d'egui (`from_visuals`). Seule exception :
//! egui n'a ni vert « fait », ni couleurs de priorité, ni coloration
//! syntaxique ; celles des thèmes egui sont nommées ici (`EGUI_DONE`,
//! `EGUI_PILLS`, `EGUI_SYNTAX`), et nulle part ailleurs.

use egui::ecolor::Hsva;
use egui::{Color32, Margin, Rgba, Visuals};

/// Fond et lettre d'une pastille (priorité d'un titre).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pill {
    pub background: Color32,
    pub text: Color32,
}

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
    /// Couleur d'accent : dates actives, dates d'un titre (prévu,
    /// échéance), priorité dans l'agenda, numéros de la page d'accueil.
    pub priority: Color32,
    /// Pastilles des priorités A, B, C (rouge, orange, jaune pour les
    /// thèmes egui ; un thème tartan choisit les siennes).
    pub priorities: [Pill; 3],
    /// Fond des badges des étiquettes d'un titre.
    pub tag: Color32,
    /// Contour et texte des badges des étiquettes héritées.
    pub inherited_tag: Color32,
    pub directive: Color32,
    pub cursor: Color32,
    pub selection: Color32,
    /// Lien (souligné de sa couleur).
    pub link: Color32,
    /// Fond et texte d'un bloc de code.
    pub code_background: Color32,
    pub code_text: Color32,
    /// Coloration syntaxique du code, dans l'ordre de `code::Token::ALL` :
    /// mots-clés, types, chaînes, commentaires, nombres, fonctions.
    pub syntax: [Color32; 6],
    /// Ligne de mode (barre d'état façon Emacs).
    pub mode_line: Color32,
    pub mode_line_text: Color32,
    /// Ligne de mode de la zone qui n'a pas le clavier.
    pub mode_line_inactive: Color32,
    pub mode_line_inactive_text: Color32,
    /// Marges autour du document.
    pub padding: Margin,
    /// Taille du texte courant (`style::TEXT_SIZE` par défaut) ; titres,
    /// retraits, espacements, flèches, cases et badges en sont
    /// proportionnels. Une application qui intègre le rendu la réduit pour
    /// un aperçu dans une zone étroite (Wasabi, zone d'informations).
    pub text_size: f32,
}

const fn pill(background: Color32, text: Color32) -> Pill {
    Pill { background, text }
}

/// Vert des tâches faites, sur egui sombre puis clair.
const EGUI_DONE: [Color32; 2] = [
    Color32::from_rgb(0x98, 0xfb, 0x98),
    Color32::from_rgb(0x2e, 0x7d, 0x32),
];

/// Pastilles des priorités A, B, C (rouge, orange, jaune), sur egui sombre
/// puis clair.
const EGUI_PILLS: [[Pill; 3]; 2] = [
    [
        pill(Color32::from_rgb(0xef, 0x53, 0x50), Color32::BLACK),
        pill(Color32::from_rgb(0xff, 0xa7, 0x26), Color32::BLACK),
        pill(Color32::from_rgb(0xff, 0xd5, 0x4f), Color32::BLACK),
    ],
    [
        pill(Color32::from_rgb(0xd3, 0x2f, 0x2f), Color32::WHITE),
        pill(Color32::from_rgb(0xf5, 0x7c, 0x00), Color32::BLACK),
        pill(Color32::from_rgb(0xfb, 0xc0, 0x2d), Color32::BLACK),
    ],
];

/// Coloration syntaxique (mots-clés, types, chaînes, commentaires,
/// nombres, fonctions), sur egui sombre puis clair.
const EGUI_SYNTAX: [[Color32; 6]; 2] = [
    [
        Color32::from_rgb(0xc6, 0x78, 0xdd),
        Color32::from_rgb(0xe5, 0xc0, 0x7b),
        Color32::from_rgb(0x98, 0xc3, 0x79),
        Color32::from_rgb(0x8b, 0x91, 0x9a),
        Color32::from_rgb(0xd1, 0x9a, 0x66),
        Color32::from_rgb(0x61, 0xaf, 0xef),
    ],
    [
        Color32::from_rgb(0xa6, 0x26, 0xa4),
        Color32::from_rgb(0x98, 0x68, 0x01),
        Color32::from_rgb(0x2e, 0x7d, 0x32),
        Color32::from_rgb(0x70, 0x72, 0x78),
        Color32::from_rgb(0xb7, 0x50, 0x0f),
        Color32::from_rgb(0x40, 0x5e, 0xc8),
    ],
];

impl DocTheme {
    /// Couleurs tirées du style d'egui.
    pub fn from_visuals(v: &Visuals) -> Self {
        let variant = usize::from(!v.dark_mode);
        let done = EGUI_DONE[variant];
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
            priorities: EGUI_PILLS[variant],
            tag: v.strong_text_color(),
            inherited_tag: v.weak_text_color(),
            directive: v.weak_text_color(),
            cursor: v.text_cursor.stroke.color,
            selection: v.selection.bg_fill,
            link: v.hyperlink_color,
            code_background: v.code_bg_color,
            code_text: v.text_color(),
            syntax: EGUI_SYNTAX[variant],
            mode_line: v.widgets.inactive.weak_bg_fill,
            mode_line_text: v.text_color(),
            // Pas `faint_bg_color` : egui la définit additive (alpha nul),
            // ce qui donne du noir sur un fond vide.
            mode_line_inactive: v.panel_fill,
            mode_line_inactive_text: v.weak_text_color(),
            padding: Margin::symmetric(22, 16),
            text_size: crate::style::TEXT_SIZE,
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
            priorities: [0, 1, 2].map(|i| {
                let style = theme.style(&format!("cracotte-priority-{}", ["a", "b", "c"][i]));
                pill(
                    style.background.unwrap_or(f.priorities[i].background),
                    style.color.unwrap_or(f.priorities[i].text),
                )
            }),
            tag: color("cracotte-tag").unwrap_or(f.tag),
            inherited_tag: state("cracotte-tag", "inactive")
                .color
                .unwrap_or(f.inherited_tag),
            directive: color("cracotte-directive").unwrap_or(f.directive),
            cursor: background("cracotte-cursor").unwrap_or(f.cursor),
            selection: background("cracotte-selection").unwrap_or(f.selection),
            link: color("cracotte-link").unwrap_or(f.link),
            code_background: background("cracotte-code").unwrap_or(f.code_background),
            code_text: color("cracotte-code").unwrap_or(f.code_text),
            syntax: {
                let mut syntax = f.syntax;
                for (slot, token) in syntax.iter_mut().zip(crate::code::Token::ALL) {
                    if let Some(c) = color(&format!("cracotte-code-{}", token.component())) {
                        *slot = c;
                    }
                }
                syntax
            },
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
            text_size: f.text_size,
        }
    }

    /// Couleur d'un passage de code.
    pub fn token(&self, token: crate::code::Token) -> Color32 {
        self.syntax[token as usize]
    }

    /// Pastille d'une priorité.
    pub fn pill(&self, priority: crate::document::Priority) -> Pill {
        self.priorities[priority as usize]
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

    /// `count` couleurs de l'arc-en-ciel, du rouge au violet, lisibles sur
    /// le fond du document : chaque teinte est assombrie (fond clair) ou
    /// éclaircie (fond sombre) jusqu'à un contraste de `RAINBOW_CONTRAST`.
    /// Rien n'est tiré du thème : seul le fond compte, quel qu'il soit.
    pub fn rainbow(&self, count: usize) -> Vec<Color32> {
        let background = self.background;
        let toward = if contrast(Color32::BLACK, background) > contrast(Color32::WHITE, background)
        {
            Color32::BLACK
        } else {
            Color32::WHITE
        };
        (0..count)
            .map(|i| {
                // Du rouge (0) au violet (0,8) : le tour complet reviendrait au rouge.
                let hue = 0.8 * i as f32 / count.saturating_sub(1).max(1) as f32;
                let pure = Color32::from(Hsva::new(hue, 0.8, 1.0, 1.0));
                (0..=20)
                    .map(|step| pure.lerp_to_gamma(toward, step as f32 / 20.0))
                    .find(|c| contrast(*c, background) >= RAINBOW_CONTRAST)
                    .unwrap_or(toward)
            })
            .collect()
    }
}

/// Contraste minimal des lettres de l'arc-en-ciel (WCAG, grand texte : 3).
pub(crate) const RAINBOW_CONTRAST: f32 = 3.5;

/// Rapport de contraste WCAG entre deux couleurs opaques (1 à 21).
pub(crate) fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Luminance relative (WCAG) : `Rgba` est déjà en couleurs linéaires.
fn luminance(c: Color32) -> f32 {
    let c = Rgba::from(c);
    0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b()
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

    /// Les lettres de l'arc-en-ciel se lisent sur tout fond, et restent
    /// toutes différentes.
    #[test]
    fn the_rainbow_is_readable_on_any_background() {
        for background in [
            Color32::WHITE,
            Color32::BLACK,
            Color32::from_rgb(0xae, 0xb2, 0xc3),
            Color32::from_rgb(0x2f, 0x4f, 0x4f),
            Color32::from_gray(0x80),
        ] {
            let theme = DocTheme {
                background,
                ..DocTheme::egui_light()
            };
            let colors = theme.rainbow(8);
            assert_eq!(colors.len(), 8);
            for c in &colors {
                assert!(
                    contrast(*c, background) >= RAINBOW_CONTRAST,
                    "{c:?} sur {background:?}"
                );
            }
            for pair in colors.windows(2) {
                assert_ne!(pair[0], pair[1]);
            }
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
