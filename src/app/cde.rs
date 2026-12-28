//! Habillage de la fenêtre, celui de CDE (Common Desktop Environment) :
//! reliefs de deux pixels, angles droits, menus de Motif dont l'entrée
//! choisie s'enfonce, cadre de fenêtre de dtwm (`window_frame.rs`). Formes
//! et marges sont les mêmes pour tous les thèmes ; les couleurs sont celles
//! d'une palette (`Palette`), comme dans le gestionnaire de styles de CDE :
//! celle par défaut de CDE (CDE Classic, CDE Emacs) ou celle de Solaris.
//!
//! Toutes les couleurs et marges de l'interface sont ici, et nulle part
//! ailleurs dans `src/app/`.

use cracotte::theme::Theme;
use eframe::egui::style::ScrollStyle;
use eframe::egui::{
    self, Color32, Context, CornerRadius, Frame, Id, Margin, Painter, Rect, Sense, Shadow, Stroke,
    Ui, Vec2, Visuals, pos2, vec2,
};

use super::bevel::{self, Bevel, Direction};

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// Une surface en relief : fond, arêtes éclairée et dans l'ombre, texte.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    pub fill: Color32,
    pub light: Color32,
    pub shadow: Color32,
    pub text: Color32,
}

impl Surface {
    /// Relief en saillie, de `width` pixels. Inversé : enfoncé.
    pub const fn raised(&self, width: u8) -> Bevel {
        Bevel {
            width,
            top_left: self.light,
            bottom_right: self.shadow,
        }
    }
}

/// Couleurs de l'habillage.
#[derive(Debug, PartialEq)]
pub struct Palette {
    /// Fond de la fenêtre, boutons, curseur des barres de défilement.
    pub face: Surface,
    /// Bouton survolé.
    face_hover: Color32,
    /// Bouton enfoncé, gouttière des barres de défilement.
    pub deep: Color32,
    /// Champ de saisie.
    field: Color32,
    /// Sélection dans un champ de saisie, et le texte dessus.
    selection: Color32,
    selection_text: Color32,
    link: Color32,
    /// Barre de menus et menus.
    pub menu: Surface,
    /// Entrée de menu choisie.
    pub menu_hover: Color32,
    /// Cadre de la fenêtre qui a le clavier, puis des autres.
    frame_active: Surface,
    frame_inactive: Surface,
}

impl Palette {
    fn of(theme: Theme) -> &'static Self {
        match theme {
            Theme::Classic | Theme::Emacs => &DEFAULT,
            Theme::Solaris => &SOLARIS,
        }
    }

    /// En saillie : bouton, barre de menus, ligne de mode, curseur et
    /// flèches des barres de défilement. Inversé : enfoncé, ou gouttière.
    pub const fn raised(&self) -> Bevel {
        self.face.raised(2)
    }

    /// Cadre de la fenêtre.
    pub fn frame(&self, active: bool) -> &Surface {
        if active {
            &self.frame_active
        } else {
            &self.frame_inactive
        }
    }
}

/// Palette par défaut de CDE : sable, menus bleu canard, cadre orangé.
static DEFAULT: Palette = Palette {
    face: Surface {
        fill: rgb(0xc4b4a8),
        light: rgb(0xece2da),
        shadow: rgb(0x6e625a),
        text: rgb(0x000000),
    },
    face_hover: rgb(0xd2c4ba),
    deep: rgb(0xa89a90),
    field: rgb(0xdcd0c6),
    selection: rgb(0x5496a8),
    selection_text: rgb(0x000000),
    link: rgb(0x1e4e8e),
    menu: Surface {
        fill: rgb(0x5496a8),
        light: rgb(0x9cc8d4),
        shadow: rgb(0x2a5561),
        text: rgb(0x000000),
    },
    menu_hover: rgb(0x488495),
    frame_active: Surface {
        fill: rgb(0xeda870),
        light: rgb(0xf7d8bf),
        shadow: rgb(0x6b4c32),
        text: rgb(0x000000),
    },
    frame_inactive: Surface {
        fill: rgb(0x99999b),
        light: rgb(0xd1d1d2),
        shadow: rgb(0x454546),
        text: rgb(0x000000),
    },
};

/// Gris-bleu du CDE de Solaris.
const SOLARIS_FACE: Surface = Surface {
    fill: rgb(0xadb5c6),
    light: rgb(0xdedee7),
    shadow: rgb(0x5a636b),
    text: rgb(0x000000),
};

/// Palette du CDE de Solaris, relevée sur une capture d'écran : tout est
/// gris-bleu, le cadre de la fenêtre active est rose.
static SOLARIS: Palette = Palette {
    face: SOLARIS_FACE,
    face_hover: rgb(0xbdc4d2),
    deep: rgb(0x9494a5),
    field: rgb(0xfff7ef),
    selection: rgb(0xb5b5d6),
    selection_text: rgb(0x000000),
    link: rgb(0x2a3fa0),
    menu: SOLARIS_FACE,
    menu_hover: rgb(0x9494a5),
    frame_active: Surface {
        fill: rgb(0xb54a7b),
        light: rgb(0xdeadc6),
        shadow: rgb(0x522139),
        text: rgb(0xffffff),
    },
    frame_inactive: SOLARIS_FACE,
};

const BUTTON_PADDING: Vec2 = vec2(10.0, 4.0);
/// Entrée de menu, dans la barre comme dans un menu.
pub const MENU_ITEM_PADDING: Vec2 = vec2(8.0, 3.0);
/// Entre le relief d'un menu et ses entrées.
pub const MENU_MARGIN: i8 = 3;
/// Barre de menus, lignes de mode, barre d'état.
const BAR_PADDING: Vec2 = vec2(6.0, 3.0);
/// Épaisseur des barres de défilement (`scrollbar.rs`).
const SCROLLBAR_WIDTH: f32 = 16.0;

/// Où la palette en cours est retenue, dans la mémoire d'egui.
fn palette_id() -> Id {
    Id::unique("cde-palette")
}

/// Palette en cours.
pub fn palette(ctx: &Context) -> &'static Palette {
    ctx.data(|d| d.get_temp(palette_id())).unwrap_or(&DEFAULT)
}

/// Applique l'habillage du thème au style d'egui, s'il a changé. À appeler
/// avant l'image : le style d'une image commencée est déjà pris.
pub fn apply(ctx: &Context, theme: Theme) {
    let palette = Palette::of(theme);
    let current: Option<&'static Palette> = ctx.data(|d| d.get_temp(palette_id()));
    if current == Some(palette) {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(palette_id(), palette));
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|style| {
        style.visuals = visuals(palette);
        style.spacing.button_padding = BUTTON_PADDING;
        style.spacing.menu_margin = Margin::same(MENU_MARGIN);
        style.spacing.item_spacing = vec2(8.0, 4.0);
        // Barres de défilement de Motif (`scrollbar.rs`, dessinées par-dessus
        // celles d'egui) : toujours là, collées au contenu.
        style.spacing.scroll = ScrollStyle::solid();
        style.spacing.scroll.bar_width = SCROLLBAR_WIDTH;
        style.spacing.scroll.bar_inner_margin = 0.0;
        style.spacing.scroll.bar_outer_margin = 0.0;
        style.spacing.scroll.foreground_color = false;
        style.spacing.scroll.fade.strength = 0.0;
    });
}

fn visuals(p: &Palette) -> Visuals {
    let mut v = Visuals::light();
    v.panel_fill = p.face.fill;
    v.window_fill = p.face.fill;
    v.window_stroke = Stroke::new(1.0, p.face.shadow);
    v.window_corner_radius = CornerRadius::ZERO;
    v.menu_corner_radius = CornerRadius::ZERO;
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow::NONE;
    v.extreme_bg_color = p.field;
    v.text_edit_bg_color = Some(p.field);
    v.faint_bg_color = p.deep;
    v.selection.bg_fill = p.selection;
    v.selection.stroke = Stroke::new(1.0, p.selection_text);
    v.hyperlink_color = p.link;
    for (state, background, border) in [
        (&mut v.widgets.noninteractive, p.face.fill, p.face.shadow),
        (&mut v.widgets.inactive, p.face.fill, p.face.shadow),
        (&mut v.widgets.hovered, p.face_hover, p.face.shadow),
        (&mut v.widgets.active, p.deep, p.face.text),
        (&mut v.widgets.open, p.deep, p.face.shadow),
    ] {
        state.bg_fill = background;
        state.weak_bg_fill = background;
        state.bg_stroke = Stroke::new(1.0, border);
        state.fg_stroke = Stroke::new(1.0, p.face.text);
        state.corner_radius = CornerRadius::ZERO;
        state.expansion = 0.0;
    }
    v
}

/// Relief d'un bouton : en saillie, ou enfoncé.
pub fn bevel(painter: &Painter, rect: Rect, raised: bool) {
    let relief = palette(painter.ctx()).raised();
    bevel::paint(painter, rect, pressed(relief, !raised));
}

/// Relief des menus : cadre du menu (`raised`), ou entrée choisie.
pub fn menu_bevel(painter: &Painter, rect: Rect, raised: bool) {
    let relief = palette(painter.ctx()).menu.raised(2);
    bevel::paint(painter, rect, pressed(relief, !raised));
}

/// Un relief, en creux si `down`.
pub fn pressed(bevel: Bevel, down: bool) -> Bevel {
    if down { bevel.inverted() } else { bevel }
}

/// Séparateur d'un menu, gravé : un trait sombre sur un trait clair.
pub fn menu_separator(ui: &mut Ui) {
    // Pas de largeur propre : le trait suit la largeur finale du menu.
    let (rect, _) = ui.allocate_exact_size(vec2(0.0, 6.0), Sense::hover());
    let (left, right) = (ui.max_rect().left(), ui.max_rect().right());
    let y = rect.center().y.round();
    let line = |y: f32, c| {
        ui.painter().rect_filled(
            Rect::from_min_max(pos2(left, y), pos2(right, y + 1.0)),
            0.0,
            c,
        );
    };
    let menu = &palette(ui.ctx()).menu;
    line(y - 1.0, menu.shadow);
    line(y, menu.light);
}

/// Flèche de sous-menu : triangle en relief, de la couleur du menu.
pub fn menu_arrow(painter: &Painter, rect: Rect) {
    let menu = &palette(painter.ctx()).menu;
    bevel::arrow(painter, rect, Direction::Right, menu.fill, menu.raised(1));
}

/// Barre (barre d'état, lignes de mode) de fond `fill`.
pub fn bar(fill: Color32) -> Frame {
    Frame::new()
        .fill(fill)
        .inner_margin(Margin::symmetric(BAR_PADDING.x as i8, BAR_PADDING.y as i8))
}

/// Barre de menus.
pub fn menu_bar_frame(ctx: &Context) -> Frame {
    bar(palette(ctx).menu.fill)
}

/// Relief d'une barre de menus ou d'une ligne de mode, sur toute la barre
/// (marges comprises).
pub fn bar_bevel(ui: &Ui) {
    let relief = palette(ui.ctx()).raised();
    bevel::paint(ui.painter(), ui.max_rect().expand2(BAR_PADDING), relief);
}
