//! Formulaire d'une instruction `@…` dans le buffer du bas (Ctrl+D i, le
//! curseur sur une instruction affichée par Ctrl+D @). Une instruction
//! simple, `@nom valeur`, n'a qu'un champ ; une instruction à clefs,
//! `@nom.clef valeur`, une ligne par clef, et une dernière pour en ajouter
//! une. Tab (ou ↓) passe au champ suivant, Maj+Tab (ou ↑) au précédent,
//! Entrée applique au document, Échap renonce. Pas de bouton.

use cracotte::context::{self, ContextClick};
use cracotte::document::BlockId;
use cracotte::instruction::Instruction;
use cracotte::style::{self, BlockCursor};
use cracotte::syntax;
use cracotte::theme::DocTheme;
use eframe::egui::{self, FontId, Frame, Grid, Id, Label, Margin, RichText, TextEdit, Ui};

use super::buffers::BufferId;

pub struct FormPane {
    /// Document et bloc de l'instruction.
    pub buffer: BufferId,
    pub block: BlockId,
    pub name: String,
    /// Champ de `@nom valeur` ; `None` : seulement des clefs.
    pub value: Option<String>,
    /// Clefs existantes et leurs valeurs (une valeur vidée retire la clef).
    pub keys: Vec<(String, String)>,
    /// Instruction à clefs : nom et valeur d'une clef à ajouter.
    pub new_key: Option<(String, String)>,
    /// Champ qui a le clavier (dans l'ordre d'affichage).
    pub field: usize,
    focus_request: bool,
    /// Un champ du formulaire a le clavier (mis à jour à chaque image).
    pub has_focus: bool,
}

impl FormPane {
    pub fn new(buffer: BufferId, block: BlockId, instruction: Instruction) -> Self {
        let keyed = !instruction.keys.is_empty();
        Self {
            buffer,
            block,
            value: instruction.value.or_else(|| (!keyed).then(String::new)),
            keys: instruction.keys,
            new_key: keyed.then(Default::default),
            name: instruction.name,
            field: 0,
            focus_request: true,
            has_focus: false,
        }
    }

    fn field_count(&self) -> usize {
        usize::from(self.value.is_some())
            + self.keys.len()
            + 2 * usize::from(self.new_key.is_some())
    }

    /// Champ suivant (`1`) ou précédent (`-1`), en boucle.
    pub fn step(&mut self, delta: i32) {
        let count = self.field_count() as i64;
        if count > 0 {
            self.field = (self.field as i64 + i64::from(delta)).rem_euclid(count) as usize;
        }
        self.focus_request = true;
    }

    /// Identifiant egui du champ `index`, fixe : le clavier peut lui être
    /// donné avant que la page ne soit dessinée (Tab, dans `raw_input_hook`,
    /// pour que la frappe qui suit aille au nouveau champ).
    pub fn field_id(&self, index: usize) -> Id {
        Id::unique(("cracotte-formulaire", self.block, index))
    }

    /// Le clavier revient au champ courant.
    pub fn take_focus(&mut self) {
        self.focus_request = true;
    }

    /// L'instruction telle que remplie ; `Err` : nom de clef invalide.
    pub fn instruction(&self) -> Result<Instruction, String> {
        let mut keys: Vec<(String, String)> = self
            .keys
            .iter()
            .filter(|(_, value)| !value.trim().is_empty())
            .cloned()
            .collect();
        if let Some((key, value)) = &self.new_key {
            let key = key.trim();
            if !key.is_empty() || !value.trim().is_empty() {
                if !syntax::is_directive_name(key) || key.contains('.') {
                    return Err(format!(
                        "Clef « {key} » : lettres, chiffres, _ et - seulement."
                    ));
                }
                match keys.iter_mut().find(|(k, _)| k == key) {
                    Some(existing) => existing.1 = value.clone(),
                    None => keys.push((key.to_owned(), value.clone())),
                }
            }
        }
        Ok(Instruction {
            name: self.name.clone(),
            // Une instruction à clefs sans clef garde au moins sa ligne.
            value: self
                .value
                .clone()
                .or_else(|| keys.is_empty().then(String::new)),
            keys,
        })
    }
}

/// Dessine le formulaire ; rend le clic droit dans l'un de ses champs.
pub fn show(ui: &mut Ui, form: &mut FormPane, theme: &DocTheme) -> Option<ContextClick> {
    super::list::heading(ui, &format!("@{}", form.name), None, theme);
    ui.visuals_mut().selection.bg_fill = theme.selection;
    let font = FontId::monospace(style::TEXT_SIZE);
    let label = |ui: &mut Ui, text: &str| {
        ui.add(Label::new(
            RichText::new(text)
                .font(font.clone())
                .color(theme.directive),
        ));
    };
    let mut index = 0;
    let mut focused = None;
    let mut click = None;
    let request = std::mem::take(&mut form.focus_request).then_some(form.field);
    let ids: Vec<Id> = (0..form.field_count()).map(|i| form.field_id(i)).collect();
    let mut field = |ui: &mut Ui, text: &mut String, hint: &str, index: &mut usize| {
        let id = ids[*index];
        let cursor = BlockCursor::before(ui);
        let mut output = TextEdit::singleline(text)
            .id(id)
            .frame(Frame::new())
            .margin(Margin::ZERO)
            .font(font.clone())
            .text_color(theme.text)
            .desired_width(ui.available_width().max(120.0))
            .hint_text(
                RichText::new(hint)
                    .font(font.clone())
                    .color(theme.done_text),
            )
            .show(ui);
        cursor.paint(ui, &output, theme.cursor, theme.background);
        click = context::field(ui, &mut output, true).or(click);
        if request == Some(*index) {
            output.response.request_focus();
            ui.scroll_to_rect(output.response.rect, None);
        }
        if output.response.has_focus() {
            focused = Some(*index);
        }
        *index += 1;
    };
    Grid::new(("cracotte-formulaire-grille", form.block))
        .num_columns(2)
        .spacing(egui::vec2(style::TEXT_SIZE, style::TEXT_SIZE * 0.4))
        .show(ui, |ui| {
            if let Some(value) = &mut form.value {
                label(ui, "valeur");
                field(ui, value, "", &mut index);
                ui.end_row();
            }
            for (key, value) in &mut form.keys {
                label(ui, key);
                field(ui, value, "(vide : clef retirée)", &mut index);
                ui.end_row();
            }
            if let Some((key, value)) = &mut form.new_key {
                field(ui, key, "nouvelle clef", &mut index);
                field(ui, value, "sa valeur", &mut index);
                ui.end_row();
            }
        });
    form.has_focus = focused.is_some();
    if let Some(focused) = focused {
        form.field = focused;
    }
    ui.add_space(style::TEXT_SIZE);
    ui.add(Label::new(
        RichText::new("Tab : champ suivant · Entrée : appliquer · Échap : renoncer")
            .font(super::list::small_font())
            .color(theme.done_text),
    ));
    click
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_simple_instruction_has_one_field() {
        let form = FormPane::new(1, 2, Instruction::read("logo grand"));
        assert_eq!(form.field_count(), 1);
        assert_eq!(form.instruction().unwrap().write(), "logo grand");
    }

    #[test]
    fn keys_are_edited_removed_and_added() {
        let mut form = FormPane::new(1, 2, Instruction::read("api.url a\napi.method GET"));
        assert_eq!(form.field_count(), 4);
        form.keys[0].1 = "b".into();
        form.keys[1].1 = " ".into();
        form.new_key = Some(("timeout".into(), "30".into()));
        assert_eq!(
            form.instruction().unwrap().write(),
            "api.url b\napi.timeout 30"
        );
        form.new_key = Some(("a.b".into(), "x".into()));
        assert!(form.instruction().is_err());
        form.step(-1);
        assert_eq!(form.field, 3);
    }
}
