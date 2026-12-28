//! Clic droit : ce qu'il a touché (`ContextClick`), que l'application
//! reçoit pour ouvrir son menu contextuel. Tout champ de texte passe par
//! `field`, après `TextEdit::show` ; une image donne son propre clic.
//!
//! egui traite un clic droit comme un clic : il pose le curseur et perd la
//! sélection. Ici, un clic droit dans la sélection la garde (le menu agit
//! sur elle) ; ailleurs, il pose le curseur.

use egui::text::CCursorRange;
use egui::text_edit::{TextEditOutput, TextEditState};
use egui::{Context, Id, PointerButton, Pos2, Ui};

/// Un clic droit sur du texte ou sur une image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContextClick {
    /// Champ cliqué : lui rendre le clavier avant d'agir sur lui.
    pub field: Id,
    pub at: Pos2,
    pub target: Target,
    /// Son contenu se modifie.
    pub editable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    /// Du texte, et ce qui en est sélectionné.
    Text {
        selection: Option<CCursorRange>,
    },
    Image,
}

impl ContextClick {
    /// Rend le clavier au champ cliqué, avec sa sélection : egui l'oublie
    /// dès que le champ perd le clavier (clic dans le menu).
    pub fn give_focus(&self, ctx: &Context) {
        if let Target::Text {
            selection: Some(range),
        } = self.target
        {
            let mut state = TextEditState::load(ctx, self.field).unwrap_or_default();
            state.cursor.set_char_range(Some(range));
            state.store(ctx, self.field);
        }
        ctx.memory_mut(|m| m.request_focus(self.field));
    }
}

/// Clic droit dans le champ qui vient de s'afficher : rétablit la sélection
/// (dans `output` aussi) s'il est dedans, et dit ce qui est cliqué. À
/// appeler à chaque image.
pub fn field(ui: &Ui, output: &mut TextEditOutput, editable: bool) -> Option<ContextClick> {
    let id = output.response.id;
    // Sélection de l'image précédente, avant qu'egui ne la perde.
    let key = id.with("clic droit");
    let kept: Option<CCursorRange> = ui.data(|d| d.get_temp(key));
    let (pressed, down) = ui.input(|i| (i.pointer.secondary_pressed(), i.pointer.secondary_down()));
    let response = &output.response;
    let clicked = response.secondary_clicked();
    let held = clicked
        || (down && response.is_pointer_button_down_on())
        || response.drag_stopped_by(PointerButton::Secondary);
    if held {
        let range = match response.interact_pointer_pos() {
            Some(pos) if pressed => {
                let at = output.galley.cursor_from_pos(pos - output.galley_pos);
                kept.filter(|r| {
                    let (a, b) = (r.primary.index, r.secondary.index);
                    a != b && (a.min(b)..=a.max(b)).contains(&at.index)
                })
                .or(Some(CCursorRange::one(at)))
            }
            // Bouton maintenu : rien ne change, même si la souris bouge.
            _ => kept,
        };
        if let Some(range) = range {
            output.state.cursor.set_char_range(Some(range));
            output.state.clone().store(ui.ctx(), id);
            output.cursor_range = Some(range);
        }
    }
    match output.cursor_range.filter(|_| response.has_focus()) {
        Some(range) => {
            ui.data_mut(|d| d.insert_temp(key, range));
        }
        None => ui.data_mut(|d| d.remove::<CCursorRange>(key)),
    }
    if !clicked {
        return None;
    }
    Some(ContextClick {
        field: id,
        at: response.interact_pointer_pos()?,
        target: Target::Text {
            selection: output.cursor_range.filter(|r| !r.is_empty()),
        },
        editable,
    })
}
