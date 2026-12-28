//! Couleurs (et marges) d'un document, dans l'éditeur comme dans le rendu.
//!
//! Cracotte a trois thèmes, de la famille CDE (`Theme`) : leurs couleurs sont
//! dans `CLASSIC`, `EMACS` et `SOLARIS`. Une application qui intègre le rendu peut
//! préférer les couleurs de sa propre interface (`DocTheme::from_visuals`,
//! employé par Wasabi). egui n'a alors ni vert « fait », ni couleurs de
//! priorité, ni coloration syntaxique : `VISUALS_DONE`, `VISUALS_PILLS` et
//! `VISUALS_SYNTAX` les complètent.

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
    /// Pastilles des priorités A, B, C (rouge, orange, jaune).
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

/// Couleur opaque `0xrrggbb`.
const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// Marges autour du document.
const PADDING: Margin = Margin::symmetric(22, 16);

/// Thème de Cracotte : il donne les couleurs du document, et celles de
/// l'habillage de la fenêtre (`app/cde.rs`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Theme {
    /// Le document sur le sable de CDE.
    Classic,
    /// Le document aux couleurs d'Emacs, sur fond `DarkSlateGray`.
    #[default]
    Emacs,
    /// CDE aux couleurs de Solaris : papier crème, gris-bleu et violet.
    Solaris,
}

impl Theme {
    /// Dans l'ordre du menu Affichage › Thème.
    pub const ALL: [Theme; 3] = [Theme::Classic, Theme::Emacs, Theme::Solaris];

    /// Identifiant, dans les préférences et `@site.theme`.
    pub fn id(self) -> &'static str {
        match self {
            Theme::Classic => "cde/classic",
            Theme::Emacs => "cde/emacs",
            Theme::Solaris => "cde/solaris",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.id() == id)
    }

    /// Nom affiché.
    pub fn label(self) -> &'static str {
        match self {
            Theme::Classic => "CDE Classic",
            Theme::Emacs => "CDE Emacs",
            Theme::Solaris => "CDE Solaris",
        }
    }

    /// Le thème suivant ; après le dernier, le premier.
    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    /// Couleurs du document.
    pub fn colors(self) -> DocTheme {
        match self {
            Theme::Classic => CLASSIC,
            Theme::Emacs => EMACS,
            Theme::Solaris => SOLARIS,
        }
    }
}

const CLASSIC: DocTheme = DocTheme {
    background: rgb(0xdcd0c6),
    text: rgb(0x000000),
    title: rgb(0x1e4e5e),
    levels: [rgb(0x1e5a6e), rgb(0x7a3e1a), rgb(0x2e6e4e), rgb(0x6e2e5a)],
    checkbox: rgb(0x000000),
    done: rgb(0x2e7d32),
    done_text: rgb(0x6e625a),
    todo: rgb(0xa0283c),
    todo_keyword: rgb(0xb01e1e),
    done_keyword: rgb(0x2e7d32),
    priority: rgb(0x6e2e8a),
    priorities: [
        pill(rgb(0xc62828), rgb(0xffffff)),
        pill(rgb(0xe67e22), rgb(0x000000)),
        pill(rgb(0xf2c94c), rgb(0x000000)),
    ],
    tag: rgb(0x5a4a1e),
    inherited_tag: rgb(0x8a7e74),
    directive: rgb(0x3e6e8a),
    cursor: rgb(0x000000),
    selection: rgb(0x78b0c0),
    link: rgb(0x1e4e8e),
    code_background: rgb(0xebe3dc),
    code_text: rgb(0x000000),
    syntax: [
        rgb(0x7a1e6e),
        rgb(0x6e4e00),
        rgb(0x2e6e2e),
        rgb(0x6e625a),
        rgb(0xa0402a),
        rgb(0x1e4e8e),
    ],
    mode_line: rgb(0x5496a8),
    mode_line_text: rgb(0x000000),
    mode_line_inactive: rgb(0xa89a90),
    mode_line_inactive_text: rgb(0x3a3a3a),
    padding: PADDING,
    text_size: crate::style::TEXT_SIZE,
};

/// Les couleurs sont celles des faces d'Emacs (`org-todo`, `font-lock-…`).
const EMACS: DocTheme = DocTheme {
    background: rgb(0x2f4f4f), // DarkSlateGray
    text: rgb(0xf5deb3),       // wheat
    title: rgb(0xafeeee),      // PaleTurquoise
    // LightSkyBlue, LightGoldenrod, Cyan, chocolate1.
    levels: [rgb(0x87cefa), rgb(0xeedd82), rgb(0x00ffff), rgb(0xff7f24)],
    checkbox: rgb(0xffffff),
    done: rgb(0x98fb98), // PaleGreen
    done_text: rgb(0x9fb0a8),
    todo: rgb(0xffc0cb), // Pink
    todo_keyword: rgb(0xffc0cb),
    done_keyword: rgb(0x98fb98),
    priority: rgb(0x00ffff),
    priorities: [
        pill(rgb(0xff4040), rgb(0x000000)),
        pill(rgb(0xff8c00), rgb(0x000000)),
        pill(rgb(0xffd700), rgb(0x000000)),
    ],
    tag: rgb(0xeedd82),
    inherited_tag: rgb(0x9fb0a8),
    directive: rgb(0x7fffd4), // Aquamarine
    cursor: rgb(0xda70d6),    // orchid
    selection: rgb(0x0000cd), // blue3
    link: rgb(0x00ffff),
    code_background: rgb(0x243d3d),
    code_text: rgb(0xf5deb3),
    syntax: [
        rgb(0x00ffff),
        rgb(0x98fb98),
        rgb(0xffa07a),
        rgb(0xff7f24),
        rgb(0x7fffd4),
        rgb(0x87cefa),
    ],
    mode_line: rgb(0xbfbfbf),
    mode_line_text: rgb(0x000000),
    mode_line_inactive: rgb(0x4d4d4d), // grey30
    mode_line_inactive_text: rgb(0xcccccc),
    padding: PADDING,
    text_size: crate::style::TEXT_SIZE,
};

/// Fond, lignes de mode et sélection sont relevés sur le CDE de Solaris
/// (éditeur de texte, boutons des espaces de travail) ; les autres couleurs
/// s'accordent à son violet et à son rose.
const SOLARIS: DocTheme = DocTheme {
    background: rgb(0xfff7ef),
    text: rgb(0x000000),
    title: rgb(0x29294a),
    levels: [rgb(0x524a8c), rgb(0xa03a6b), rgb(0x2e6e5a), rgb(0x7a4e1a)],
    checkbox: rgb(0x000000),
    done: rgb(0x2e7d32),
    done_text: rgb(0x5a636b),
    todo: rgb(0xa0283c),
    todo_keyword: rgb(0xb01e1e),
    done_keyword: rgb(0x2e7d32),
    priority: rgb(0x8a2e6e),
    priorities: [
        pill(rgb(0xc62828), rgb(0xffffff)),
        pill(rgb(0xe67e22), rgb(0x000000)),
        pill(rgb(0xf2c94c), rgb(0x000000)),
    ],
    tag: rgb(0x63639c),
    inherited_tag: rgb(0x7b8494),
    directive: rgb(0x4a6a8c),
    cursor: rgb(0xb54a7b), // rose du cadre de la fenêtre
    selection: rgb(0xb5b5d6),
    link: rgb(0x2a3fa0),
    code_background: rgb(0xe6e8ef),
    code_text: rgb(0x000000),
    syntax: [
        rgb(0x8a2e6e),
        rgb(0x6e4e00),
        rgb(0x2e6e2e),
        rgb(0x5a636b),
        rgb(0xa0402a),
        rgb(0x2a3fa0),
    ],
    mode_line: rgb(0x63639c),
    mode_line_text: rgb(0xffffff),
    mode_line_inactive: rgb(0xadb5c6),
    mode_line_inactive_text: rgb(0x000000),
    padding: PADDING,
    text_size: crate::style::TEXT_SIZE,
};

/// Vert des tâches faites, sur fond sombre puis clair.
const VISUALS_DONE: [Color32; 2] = [
    Color32::from_rgb(0x98, 0xfb, 0x98),
    Color32::from_rgb(0x2e, 0x7d, 0x32),
];

/// Pastilles des priorités A, B, C (rouge, orange, jaune), sur fond sombre
/// puis clair.
const VISUALS_PILLS: [[Pill; 3]; 2] = [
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
/// nombres, fonctions), sur fond sombre puis clair.
const VISUALS_SYNTAX: [[Color32; 6]; 2] = [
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
    /// Couleurs tirées du style d'egui, pour un document affiché dans une
    /// autre application.
    pub fn from_visuals(v: &Visuals) -> Self {
        let variant = usize::from(!v.dark_mode);
        let done = VISUALS_DONE[variant];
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
            priorities: VISUALS_PILLS[variant],
            tag: v.strong_text_color(),
            inherited_tag: v.weak_text_color(),
            directive: v.weak_text_color(),
            cursor: v.text_cursor.stroke.color,
            selection: v.selection.bg_fill,
            link: v.hyperlink_color,
            code_background: v.code_bg_color,
            code_text: v.text_color(),
            syntax: VISUALS_SYNTAX[variant],
            mode_line: v.widgets.inactive.weak_bg_fill,
            mode_line_text: v.text_color(),
            // Pas `faint_bg_color` : egui la définit additive (alpha nul),
            // ce qui donne du noir sur un fond vide.
            mode_line_inactive: v.panel_fill,
            mode_line_inactive_text: v.weak_text_color(),
            padding: PADDING,
            text_size: crate::style::TEXT_SIZE,
        }
    }

    /// Couleurs sur papier blanc : PDF.
    pub fn paper() -> Self {
        Self::from_visuals(&Visuals::light())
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

    /// Les lignes de mode sont opaques et se distinguent du texte, dans les
    /// thèmes comme aux couleurs d'une autre application.
    #[test]
    fn mode_lines_are_opaque() {
        let mut themes: Vec<DocTheme> = Theme::ALL.map(Theme::colors).into();
        themes.push(DocTheme::from_visuals(&Visuals::light()));
        themes.push(DocTheme::from_visuals(&Visuals::dark()));
        for theme in themes {
            for active in [true, false] {
                let (fill, text) = theme.mode_line_colors(active);
                assert_eq!(fill.a(), 255, "{fill:?}");
                assert_ne!(fill, text);
            }
            assert_ne!(theme.mode_line, theme.mode_line_inactive);
        }
    }

    #[test]
    fn themes_are_found_by_id_and_cycle() {
        for theme in Theme::ALL {
            assert_eq!(Theme::from_id(theme.id()), Some(theme));
            assert_ne!(theme.next(), theme);
        }
        assert_eq!(Theme::Solaris.next(), Theme::Classic);
        assert_eq!(Theme::from_id("chicago/95"), None);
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
                ..DocTheme::paper()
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
}
