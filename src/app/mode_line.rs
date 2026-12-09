//! Lignes de mode et barre d'état, comme au bas des fenêtres Emacs :
//! `**  notes.crac   Top L12   (Cracotte Titre 2)---` sous le document,
//! `%%  *Aide Ctrl+K*   Top   (Aide)---` sous le buffer du bas (`%%` :
//! lecture seule). Chaque ligne de mode est en relief, comme la barre de
//! menus.

use cracotte::document::Kind;
use cracotte::theme::DocTheme;
use eframe::egui::{Align2, FontId, Label, RichText, Sense, TextWrapMode, Ui, vec2};

use super::agenda::{AgendaPane, View};
use super::buffers::Buffer;
use super::file_browser::{FileBrowser, Purpose};
use super::{cde, keymap};

/// Police des lignes de mode et de la barre d'état (saisies comprises).
pub fn font() -> FontId {
    FontId::monospace(13.0)
}

fn line(ui: &mut Ui, mut text: String, theme: &DocTheme, active: bool) {
    let (_, color) = theme.mode_line_colors(active);
    // Le reste de la ligne en tirets, comme dans Emacs.
    text.push_str(&"-".repeat(300));
    ui.add(
        Label::new(RichText::new(text).font(font()).color(color)).wrap_mode(TextWrapMode::Extend),
    );
    cde::mode_line_bevel(ui);
}

/// Position de la fenêtre dans son contenu, comme Emacs : `All` (tout est
/// visible), `Top`, `Bot`, ou la part du contenu au-dessus (`42%`).
pub fn position((offset, visible, content): (f32, f32, f32)) -> String {
    let hidden = content - visible;
    if hidden <= 1.0 {
        "All".to_owned()
    } else if offset <= 1.0 {
        "Top".to_owned()
    } else if offset >= hidden - 1.0 {
        "Bot".to_owned()
    } else {
        format!("{:.0}%", offset / content * 100.0)
    }
}

/// Ligne de mode du document courant :
/// `**  notes.crac   Top L12   (Cracotte Titre 2)`.
/// `--` : non modifié, `**` : modifié depuis le dernier enregistrement.
/// Le nom du document est un bouton (relief au survol) : vrai s'il a été
/// cliqué, pour ouvrir la liste des documents.
pub fn document(
    ui: &mut Ui,
    buffer: &Buffer,
    kind: Option<Kind>,
    theme: &DocTheme,
    active: bool,
) -> bool {
    let (_, color) = theme.mode_line_colors(active);
    let modified = if buffer.is_dirty() { "**" } else { "--" };
    let kind = if buffer.editor.in_title {
        "Titre du document"
    } else {
        kind.map_or("—", |k| k.label())
    };
    let line_number = buffer.line().map_or_else(String::new, |l| format!("L{l}"));
    let name = buffer.file_name();
    let sealed = if buffer.is_encrypted() {
        " [chiffré]"
    } else {
        ""
    };
    let clicked = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let text = |ui: &mut Ui, text: String| {
                ui.add(
                    Label::new(RichText::new(text).font(font()).color(color))
                        .wrap_mode(TextWrapMode::Extend)
                        .selectable(false),
                );
            };
            text(ui, format!("{modified} "));
            let clicked = name_button(ui, &name, color);
            // Le nom occupe 20 colonnes au moins, comme avant.
            let pad = 20usize.saturating_sub(name.chars().count()) + 1;
            text(
                ui,
                format!(
                    "{}{:<4} {line_number:<6} (Cracotte {kind}){sealed}{}",
                    " ".repeat(pad),
                    position(buffer.scroll),
                    "-".repeat(300)
                ),
            );
            clicked
        })
        .inner;
    cde::mode_line_bevel(ui);
    clicked
}

/// Nom du document, qui se comporte comme un bouton de CDE : en relief au
/// survol, enfoncé sous le clic.
fn name_button(ui: &mut Ui, name: &str, color: eframe::egui::Color32) -> bool {
    let galley = ui.painter().layout_no_wrap(name.to_owned(), font(), color);
    let padding = vec2(4.0, 1.0);
    let (rect, response) = ui.allocate_exact_size(galley.size() + padding * 2.0, Sense::click());
    ui.painter().galley(rect.min + padding, galley, color);
    if response.hovered() {
        ui.ctx()
            .set_cursor_icon(eframe::egui::CursorIcon::PointingHand);
        let pressed = response.is_pointer_button_down_on();
        cde::bevel(ui.painter(), rect, !pressed);
    }
    response.clicked()
}

/// Ligne de mode du buffer d'aide (`%%` : lecture seule).
pub fn help(
    ui: &mut Ui,
    name: &str,
    scroll: (f32, f32, f32),
    line_number: Option<usize>,
    theme: &DocTheme,
    active: bool,
) {
    let line_number = line_number.map_or_else(String::new, |l| format!("L{l}"));
    line(
        ui,
        format!(
            "%%  {name:<20} {:<4} {line_number:<6} (Aide)--Entrée : suivre le lien · Échap : fermer",
            position(scroll)
        ),
        theme,
        active,
    );
}

/// Ligne de mode du formulaire d'une instruction.
pub fn form(ui: &mut Ui, name: &str, theme: &DocTheme, active: bool) {
    line(
        ui,
        format!(
            "--  {:<20}             (Instruction)--Tab : champ suivant · Entrée : appliquer · Échap : renoncer",
            format!("*@{name}*")
        ),
        theme,
        active,
    );
}

/// Ligne de mode de la liste des documents (`%%` : lecture seule).
pub fn buffer_list(ui: &mut Ui, scroll: (f32, f32, f32), theme: &DocTheme, active: bool) {
    line(
        ui,
        format!(
            "%%  {:<20} {:<4}        (Liste)--↑ ↓ Entrée : ouvrir · Échap : fermer",
            "*Documents*",
            position(scroll)
        ),
        theme,
        active,
    );
}

/// Ligne de mode de la recherche d'actions (`%%` : lecture seule).
pub fn actions(ui: &mut Ui, scroll: (f32, f32, f32), theme: &DocTheme, active: bool) {
    line(
        ui,
        format!(
            "%%  {:<20} {:<4}        (Actions)--↑ ↓ Entrée : lancer · Échap : annuler",
            "*Actions*",
            position(scroll)
        ),
        theme,
        active,
    );
}

/// Ligne de mode du plan du document (`%%` : lecture seule).
pub fn outline(ui: &mut Ui, scroll: (f32, f32, f32), theme: &DocTheme, active: bool) {
    line(
        ui,
        format!(
            "%%  {:<20} {:<4}        (Plan)--Entrée : aller · Tab : replier · Alt+flèches : réorganiser",
            "*Plan*",
            position(scroll)
        ),
        theme,
        active,
    );
}

/// Ligne de mode du choix d'un fichier (`%%` : lecture seule).
pub fn file_browser(
    ui: &mut Ui,
    browser: &FileBrowser,
    scroll: (f32, f32, f32),
    theme: &DocTheme,
    active: bool,
) {
    let enter = match browser.purpose {
        Purpose::Open => "ouvrir",
        Purpose::SaveAs => "choisir",
        Purpose::Image => "insérer",
    };
    line(
        ui,
        format!(
            "%%  {:<20} {:<4}        (Fichiers)--↑ ↓ Entrée : {enter} · Retour arrière : dossier parent · Échap : fermer",
            browser.name(),
            position(scroll)
        ),
        theme,
        active,
    );
}

/// Ligne de mode de l'agenda (`%%` : lecture seule).
pub fn agenda(
    ui: &mut Ui,
    agenda: &AgendaPane,
    scroll: (f32, f32, f32),
    theme: &DocTheme,
    active: bool,
) {
    let keys = match agenda.view {
        View::Days { .. } => "↑ ↓ Entrée : aller à l'entrée · ← → : période",
        View::Month { .. } => "flèches : jour · Entrée : vue du jour · Ctrl+R → ← : mois",
        _ => "↑ ↓ Entrée : aller à l'entrée",
    };
    line(
        ui,
        format!(
            "%%  {:<20} {:<4}        ({})--{keys} · Échap : fermer",
            agenda.name(),
            position(scroll),
            agenda.mode()
        ),
        theme,
        active,
    );
}

/// Largeur du buffer de raccourcis, première zone de la barre d'état : neuf
/// caractères (`Ctrl+K -`, et un d'air).
fn shortcut_zone(ui: &Ui) -> f32 {
    ui.fonts_mut(|f| f.glyph_width(&font(), '0')) * 9.0
}

/// Buffer de raccourcis, première zone de la barre d'état : `chord` (vide
/// si rien n'attend), sur le fond de la sélection si un préfixe attend.
pub fn chord_zone(ui: &mut Ui, chord: &str, pending: bool, theme: &DocTheme) {
    let height = ui.text_style_height(&eframe::egui::TextStyle::Monospace) + 2.0;
    let (rect, _) = ui.allocate_exact_size(vec2(shortcut_zone(ui), height), Sense::hover());
    if pending {
        ui.painter().rect_filled(rect, 0.0, theme.selection);
    }
    ui.painter().text(
        rect.left_center() + vec2(4.0, 0.0),
        Align2::LEFT_CENTER,
        chord,
        font(),
        theme.text,
    );
    ui.add_space(6.0);
}

/// Barre d'état du bas. Première zone : le **buffer de raccourcis**, qui
/// montre le préfixe en attente (`Ctrl+K -`) ; puis le dernier message.
pub fn status(ui: &mut Ui, pending: Option<char>, message: &str, theme: &DocTheme) {
    ui.horizontal(|ui| {
        let text = match pending {
            Some(prefix) => {
                let chord = format!("{} -", keymap::prefix_text(prefix));
                chord_zone(ui, &chord, true, theme);
                format!("{} — h : aide", keymap::prefix_name(prefix))
            }
            None => {
                chord_zone(ui, "", false, theme);
                message.to_owned()
            }
        };
        ui.add(Label::new(RichText::new(text).font(font()).color(theme.text)).truncate());
    });
}

#[cfg(test)]
mod tests {
    use super::position;

    #[test]
    fn position_follows_emacs() {
        assert_eq!(position((0.0, 500.0, 300.0)), "All");
        assert_eq!(position((0.0, 500.0, 1000.0)), "Top");
        assert_eq!(position((500.0, 500.0, 1000.0)), "Bot");
        assert_eq!(position((250.0, 500.0, 1000.0)), "25%");
    }
}
