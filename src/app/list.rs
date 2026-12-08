//! Ce que partagent les listes du buffer du bas (documents ouverts, choix
//! d'un fichier, agenda) : leur titre, la ligne choisie (fond de la
//! sélection, survol éteint, défilement jusqu'à elle) et le déplacement
//! borné au clavier.

use cracotte::style;
use cracotte::theme::DocTheme;
use eframe::egui::text::LayoutJob;
use eframe::egui::{FontId, Label, Rect, Response, Sense, Ui, Vec2, vec2};

/// Marge du texte dans une ligne : à gauche, en haut.
pub const ROW_PADDING: Vec2 = Vec2::new(4.0, 3.0);

/// Police des notes d'une ligne (dossier, catégorie) et des sous-titres.
pub fn small_font() -> FontId {
    FontId::proportional(style::TEXT_SIZE * 0.85)
}

/// Titre de la liste, puis son sous-titre éventuel (le dossier affiché).
pub fn heading(ui: &mut Ui, title: &str, subtitle: Option<&str>, theme: &DocTheme) {
    ui.add(Label::new(LayoutJob::simple_singleline(
        title.to_owned(),
        style::title_font(theme),
        theme.title,
    )));
    if let Some(subtitle) = subtitle {
        ui.add(Label::new(LayoutJob::simple_singleline(
            subtitle.to_owned(),
            small_font(),
            theme.done_text,
        )));
    }
    ui.add_space(style::TEXT_SIZE * 0.6);
}

/// Ligne de toute la largeur, de `height` (marges comprises), qui se
/// choisit d'un clic : voir `paint_choice`.
pub fn row(
    ui: &mut Ui,
    height: f32,
    selected: bool,
    follow: bool,
    theme: &DocTheme,
) -> (Rect, Response) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    paint_choice(ui, rect, &response, selected, follow, theme);
    (rect, response)
}

/// Fond d'un élément que l'on choisit (ligne, jour du calendrier) : celui
/// de la sélection s'il est choisi (et la vue le suit, `follow`), éteint
/// sous le pointeur.
pub fn paint_choice(
    ui: &Ui,
    rect: Rect,
    response: &Response,
    selected: bool,
    follow: bool,
    theme: &DocTheme,
) {
    if selected {
        ui.painter().rect_filled(rect, 0.0, theme.selection);
        if follow {
            ui.scroll_to_rect(rect, None);
        }
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, 0.0, theme.selection.gamma_multiply(0.35));
    }
}

/// ↑ (`-1`) ou ↓ (`1`) dans une liste de `len` lignes, sans en sortir.
pub fn step(selected: usize, delta: i32, len: usize) -> usize {
    let last = len.saturating_sub(1) as i64;
    (selected as i64 + i64::from(delta)).clamp(0, last) as usize
}

#[cfg(test)]
mod tests {
    use super::step;

    #[test]
    fn stepping_stays_in_the_list() {
        assert_eq!(step(0, -1, 3), 0);
        assert_eq!(step(1, 1, 3), 2);
        assert_eq!(step(2, 1, 3), 2);
        assert_eq!(step(0, 1, 0), 0);
    }
}
