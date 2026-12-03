//! Habillage de la fenêtre, d'après le thème tartan choisi (famille CDE :
//! reliefs de deux pixels, menus de Motif sur la barre bleu canard…). Aucune
//! couleur ni marge n'est écrite ici : tout vient des composants du thème
//! (`tartan/themes/<famille>/style.css`). Sans thème tartan (« egui clair »,
//! « egui sombre »), le style d'egui, sans relief.
//!
//! `Chrome` réunit les composants dont l'habillage a besoin ; il est calculé
//! au changement de thème (`apply`) et rangé dans le contexte d'egui.

use std::sync::Arc;

use eframe::egui::{
    Color32, Context, CornerRadius, Frame, Id, Margin, Painter, Rect, Shadow, Stroke, Style, Theme,
    Ui, Visuals, pos2, vec2,
};
use tartan::ComponentStyle;

/// Composants de l'habillage, tels que le thème les décrit.
#[derive(Debug, Clone)]
pub struct Chrome {
    /// Un thème tartan est choisi (sinon : egui clair ou sombre).
    pub themed: bool,
    pub text: Color32,
    pub panel: Color32,
    pub button: ComponentStyle,
    pub button_active: ComponentStyle,
    pub status_bar: ComponentStyle,
    pub menu_bar: ComponentStyle,
    pub menu_bar_item: ComponentStyle,
    pub menu_bar_item_hover: ComponentStyle,
    pub menu: ComponentStyle,
    pub menu_item: ComponentStyle,
    pub menu_item_hover: ComponentStyle,
    pub separator: ComponentStyle,
    pub arrow: ComponentStyle,
    pub scrollbar: ComponentStyle,
    /// Partie du fond maintenue sous le pointeur.
    pub scrollbar_active: ComponentStyle,
    pub scrollbar_thumb: ComponentStyle,
    pub scrollbar_arrow: ComponentStyle,
    pub scrollbar_arrow_active: ComponentStyle,
    pub mode_line: ComponentStyle,
}

fn chrome_id() -> Id {
    Id::unique("cracotte-chrome")
}

impl Chrome {
    pub fn of(ctx: &Context) -> Arc<Chrome> {
        ctx.data(|d| d.get_temp(chrome_id()))
            .unwrap_or_else(|| Arc::new(Self::from_visuals(&ctx.global_style().visuals)))
    }

    fn from_theme(theme: &tartan::Theme) -> Self {
        let text = theme.style("window").color.unwrap_or(Color32::BLACK);
        Self {
            themed: true,
            text,
            panel: theme
                .style("panel")
                .background
                .unwrap_or(Color32::LIGHT_GRAY),
            button: theme.style("button"),
            button_active: theme.state("button", "active"),
            status_bar: theme.style("status-bar"),
            menu_bar: theme.style("menu-bar"),
            menu_bar_item: theme.style("menu-bar-item"),
            menu_bar_item_hover: theme.state("menu-bar-item", "hover"),
            menu: theme.style("menu"),
            menu_item: theme.style("menu-item"),
            menu_item_hover: theme.state("menu-item", "hover"),
            separator: theme.style("menu-separator"),
            arrow: theme.style("menu-arrow"),
            scrollbar: theme.style("scrollbar"),
            scrollbar_active: theme.state("scrollbar", "active"),
            scrollbar_thumb: theme.style("scrollbar-thumb"),
            scrollbar_arrow: theme.style("scrollbar-arrow"),
            scrollbar_arrow_active: theme.state("scrollbar-arrow", "active"),
            mode_line: theme.style("cracotte-mode-line"),
        }
    }

    /// Style d'egui : couleurs de ses visuels, aucun relief.
    fn from_visuals(v: &Visuals) -> Self {
        let plain = |background: Color32, padding: (f32, f32)| ComponentStyle {
            background: Some(background),
            color: Some(v.text_color()),
            padding: Some(tartan::Sides::symmetric(padding.0, padding.1)),
            ..ComponentStyle::default()
        };
        let hover = v.widgets.hovered.weak_bg_fill;
        Self {
            themed: false,
            text: v.text_color(),
            panel: v.panel_fill,
            button: plain(v.widgets.inactive.weak_bg_fill, (4.0, 1.0)),
            button_active: plain(v.widgets.active.weak_bg_fill, (4.0, 1.0)),
            status_bar: plain(v.panel_fill, (6.0, 3.0)),
            menu_bar: plain(v.panel_fill, (6.0, 3.0)),
            menu_bar_item: plain(v.panel_fill, (8.0, 3.0)),
            menu_bar_item_hover: plain(hover, (8.0, 3.0)),
            menu: plain(v.window_fill, (3.0, 3.0)),
            menu_item: plain(v.window_fill, (8.0, 3.0)),
            menu_item_hover: plain(hover, (8.0, 3.0)),
            separator: ComponentStyle::default(),
            arrow: plain(v.text_color(), (0.0, 0.0)),
            scrollbar: plain(v.extreme_bg_color, (0.0, 0.0)),
            scrollbar_active: plain(v.extreme_bg_color, (0.0, 0.0)),
            scrollbar_thumb: plain(v.widgets.inactive.weak_bg_fill, (0.0, 0.0)),
            scrollbar_arrow: plain(v.widgets.inactive.weak_bg_fill, (0.0, 0.0)),
            scrollbar_arrow_active: plain(v.widgets.active.weak_bg_fill, (0.0, 0.0)),
            mode_line: plain(v.widgets.inactive.weak_bg_fill, (6.0, 3.0)),
        }
    }
}

/// Fond d'un composant, ou `or`.
pub fn fill(style: &ComponentStyle, or: Color32) -> Color32 {
    style.background.unwrap_or(or)
}

/// Marges internes d'un composant, ou `or` (x, y).
pub fn padding(style: &ComponentStyle, or: (f32, f32)) -> eframe::egui::Vec2 {
    style
        .padding
        .map_or(vec2(or.0, or.1), |p| vec2(p.left, p.top))
}

/// Applique le thème : visuels d'egui et habillage. `None` : egui clair
/// (`dark` faux) ou sombre, sans retouche.
pub fn apply(ctx: &Context, theme: Option<&tartan::Theme>, dark: bool) {
    tartan::set_app_name(ctx, "Cracotte");
    let Some(theme) = theme else {
        tartan::install(ctx, None);
        let style = Style {
            visuals: if dark {
                Visuals::dark()
            } else {
                Visuals::light()
            },
            ..Style::default()
        };
        let chrome = Chrome::from_visuals(&style.visuals);
        let egui_theme = if dark { Theme::Dark } else { Theme::Light };
        ctx.set_style_of(egui_theme, style);
        ctx.set_theme(egui_theme);
        ctx.data_mut(|d| d.insert_temp(chrome_id(), Arc::new(chrome)));
        return;
    };
    tartan::install(ctx, Some(Arc::new(theme.clone())));
    let chrome = Chrome::from_theme(theme);
    ctx.set_theme(Theme::Light);
    ctx.all_styles_mut(|style| {
        style.visuals = visuals(theme, &chrome);
        style.spacing.button_padding = padding(&chrome.button, (10.0, 4.0));
        style.spacing.menu_margin = chrome.menu.padding.map_or(Margin::same(3), |p| p.margin());
        style.spacing.item_spacing = vec2(8.0, 4.0);
        // Barres de défilement de Motif (`scrollbar.rs`, dessinées par-dessus
        // celles d'egui) : toujours là, 16 points, collées au contenu.
        style.spacing.scroll = eframe::egui::style::ScrollStyle::solid();
        style.spacing.scroll.bar_width = 16.0;
        style.spacing.scroll.bar_inner_margin = 0.0;
        style.spacing.scroll.bar_outer_margin = 0.0;
        style.spacing.scroll.foreground_color = false;
        style.spacing.scroll.fade.strength = 0.0;
    });
    ctx.data_mut(|d| d.insert_temp(chrome_id(), Arc::new(chrome)));
}

/// Visuels d'egui d'après les composants `panel`, `field`, `button` (et ses
/// états), `list-item:selected`, `link`.
fn visuals(theme: &tartan::Theme, chrome: &Chrome) -> Visuals {
    let mut v = Visuals::light();
    let text = chrome.text;
    let border = |s: &ComponentStyle| s.border.map_or(Stroke::NONE, |(w, c)| Stroke::new(w, c));
    let button = &chrome.button;
    let window_stroke = border(button);
    v.panel_fill = chrome.panel;
    v.window_fill = chrome.panel;
    v.window_stroke = window_stroke;
    v.window_corner_radius = CornerRadius::ZERO;
    v.menu_corner_radius = CornerRadius::ZERO;
    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow::NONE;
    let field = theme
        .style("field")
        .background
        .unwrap_or(v.extreme_bg_color);
    v.extreme_bg_color = field;
    v.text_edit_bg_color = Some(field);
    v.faint_bg_color = fill(&chrome.button_active, v.faint_bg_color);
    let selected = theme.state("list-item", "selected");
    v.selection.bg_fill = selected.background.unwrap_or(v.selection.bg_fill);
    v.selection.stroke = Stroke::new(1.0, selected.color.unwrap_or(text));
    v.hyperlink_color = theme.style("link").color.unwrap_or(v.hyperlink_color);

    let states = [
        (&mut v.widgets.noninteractive, button.clone()),
        (&mut v.widgets.inactive, button.clone()),
        (&mut v.widgets.hovered, theme.state("button", "hover")),
        (&mut v.widgets.active, chrome.button_active.clone()),
        (&mut v.widgets.open, theme.state("button", "open")),
    ];
    for (state, style) in states {
        let background = fill(&style, chrome.panel);
        state.bg_fill = background;
        state.weak_bg_fill = background;
        state.bg_stroke = border(&style);
        state.fg_stroke = Stroke::new(1.0, style.color.unwrap_or(text));
        state.corner_radius = CornerRadius::ZERO;
        state.expansion = 0.0;
    }
    v
}

/// Relief d'un bouton : en saillie, ou enfoncé.
pub fn bevel(painter: &Painter, rect: Rect, raised: bool) {
    let chrome = Chrome::of(painter.ctx());
    let style = if raised {
        &chrome.button
    } else {
        &chrome.button_active
    };
    tartan::bevel(painter, rect, style.bevels());
}

/// Relief des menus : cadre du menu (`raised`), ou entrée choisie.
pub fn menu_bevel(painter: &Painter, rect: Rect, raised: bool) {
    let chrome = Chrome::of(painter.ctx());
    let style = if raised {
        &chrome.menu
    } else {
        &chrome.menu_item_hover
    };
    tartan::bevel(painter, rect, style.bevels());
}

/// Séparateur d'un menu : gravé (deux traits, haut-gauche puis bas-droite
/// du relief de `menu-separator`) ; sans relief, celui d'egui.
pub fn menu_separator(ui: &mut Ui) {
    let chrome = Chrome::of(ui.ctx());
    let Some(layer) = chrome.separator.bevels().first().copied() else {
        ui.separator();
        return;
    };
    // Pas de largeur propre : le trait suit la largeur finale du menu.
    let (rect, _) = ui.allocate_exact_size(vec2(0.0, 6.0), eframe::egui::Sense::hover());
    let (left, right) = (ui.max_rect().left(), ui.max_rect().right());
    let y = rect.center().y.round();
    let line = |y: f32, c| {
        ui.painter().rect_filled(
            Rect::from_min_max(pos2(left, y), pos2(right, y + 1.0)),
            0.0,
            c,
        );
    };
    line(y - 1.0, layer.top_left);
    line(y, layer.bottom_right);
}

/// Flèche de sous-menu, de la forme de `menu-arrow` (triangle en relief
/// de Motif).
pub fn menu_arrow(painter: &Painter, rect: Rect) {
    let chrome = Chrome::of(painter.ctx());
    tartan::arrow(
        painter,
        rect,
        tartan::Direction::Right,
        &chrome.arrow,
        chrome.panel,
        chrome.text,
    );
}

/// Barre (barre d'état, lignes de mode) : fond donné, marges de
/// `status-bar`.
pub fn bar(ctx: &Context, fill: Color32) -> Frame {
    let chrome = Chrome::of(ctx);
    Frame::new().fill(fill).inner_margin(
        chrome
            .status_bar
            .padding
            .map_or(Margin::symmetric(6, 3), |p| p.margin()),
    )
}

/// Ligne de mode : fond donné, marges de `cracotte-mode-line`.
pub fn mode_line_frame(ctx: &Context, fill: Color32) -> Frame {
    let chrome = Chrome::of(ctx);
    Frame::new().fill(fill).inner_margin(
        chrome
            .mode_line
            .padding
            .map_or(Margin::symmetric(6, 3), |p| p.margin()),
    )
}

/// Relief de la ligne de mode, sur toute la barre (marges comprises).
pub fn mode_line_bevel(ui: &Ui) {
    let chrome = Chrome::of(ui.ctx());
    let p = padding(&chrome.mode_line, (6.0, 3.0));
    tartan::bevel(
        ui.painter(),
        ui.max_rect().expand2(p),
        chrome.mode_line.bevels(),
    );
}

/// Barre de menus : fond et marges de `menu-bar`.
pub fn menu_bar_frame(ctx: &Context) -> Frame {
    let chrome = Chrome::of(ctx);
    Frame::new()
        .fill(fill(&chrome.menu_bar, chrome.panel))
        .inner_margin(
            chrome
                .menu_bar
                .padding
                .map_or(Margin::symmetric(6, 3), |p| p.margin()),
        )
}

/// Relief de la barre de menus, sur toute la barre (marges comprises).
pub fn menu_bar_bevel(ui: &Ui) {
    let chrome = Chrome::of(ui.ctx());
    let p = padding(&chrome.menu_bar, (6.0, 3.0));
    tartan::bevel(
        ui.painter(),
        ui.max_rect().expand2(p),
        chrome.menu_bar.bevels(),
    );
}

/// Bouton de boîte de dialogue en relief.
pub fn button(ui: &mut Ui, label: &str) -> eframe::egui::Response {
    let response = ui.add(
        eframe::egui::Button::new(label)
            .stroke(Stroke::NONE)
            .min_size(vec2(90.0, 0.0)),
    );
    let pressed = response.is_pointer_button_down_on();
    bevel(ui.painter(), response.rect, !pressed);
    response
}

#[cfg(test)]
mod tests {
    /// Le manuel décrit chaque composant propre à Cracotte : un titre pour
    /// ceux du document, une mention pour les boîtes de dialogue.
    #[test]
    fn the_manual_documents_every_component() {
        let page = super::super::manual::page("configuration").expect("manual/configuration.crac");
        let headings: Vec<String> = cracotte::parse(page)
            .blocks
            .into_iter()
            .filter(|b| matches!(b.kind, cracotte::document::Kind::Heading(_)))
            .map(|b| b.text)
            .collect();
        for (component, _) in tartan::COMPONENTS
            .iter()
            .filter(|(c, _)| c.starts_with("cracotte-"))
        {
            if component.starts_with("cracotte-modal-") {
                assert!(page.contains(component), "{component} absent du manuel");
            } else {
                assert!(
                    headings.iter().any(|h| h == component),
                    "{component} : pas de titre dans manual/configuration.crac"
                );
            }
        }
    }
}
