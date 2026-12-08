//! Formulaire d'une instruction `@…` (Ctrl+D i) : ouverture et
//! application au document.

use super::*;

impl CracotteApp {
    /// Ctrl+D i : formulaire de l'instruction où se trouve le curseur, ou
    /// de l'image sélectionnée (ses clefs `@image.…`).
    pub(super) fn edit_directive(&mut self) {
        let buffer = &self.buffers[self.active];
        let shown = buffer.editor.show_directives;
        let block = buffer
            .editor
            .current
            .filter(|_| !buffer.editor.in_title)
            .and_then(|c| buffer.doc.index_of(c.block))
            .map(|i| &buffer.doc.blocks[i])
            .filter(|b| b.kind == Kind::Image || shown && !b.kind.is_text());
        let Some(block) = block else {
            self.message = format!(
                "Pas d'instruction au curseur ({} affiche les instructions).",
                keymap::chord_of(&Command::ToggleDirectives)
            );
            return;
        };
        let instruction = cracotte::instruction::Instruction::read(&block.text);
        if instruction.is_view() {
            self.message = format!(
                "@{} est tenue par Cracotte : repliez ou déplacez le curseur.",
                instruction.name
            );
            return;
        }
        let form = FormPane::new(buffer.id, block.id, instruction);
        self.pane = Some(Pane::Form(Box::new(form)));
        self.focus_pane();
        self.pane_scroll = Some(Scroll::Top);
        self.message.clear();
    }

    /// Entrée dans le formulaire : l'instruction remplie remplace celle du
    /// document (modification ordinaire), le formulaire se ferme.
    pub(super) fn submit_form(&mut self) {
        let Some(Pane::Form(form)) = &self.pane else {
            return;
        };
        let instruction = match form.instruction() {
            Ok(instruction) => instruction,
            Err(message) => {
                self.message = message;
                return;
            }
        };
        let (buffer_id, block_id) = (form.buffer, form.block);
        let Some(index) = self.buffers.iter().position(|b| b.id == buffer_id) else {
            self.message = "Le document de cette instruction est fermé.".to_owned();
            return;
        };
        let buffer = &mut self.buffers[index];
        let Some(block) = buffer.doc.index_of(block_id) else {
            self.message = "Cette instruction n'existe plus.".to_owned();
            return;
        };
        let text = instruction.write();
        self.message = if buffer.doc.blocks[block].text == text {
            "Instruction inchangée.".to_owned()
        } else {
            buffer.doc.blocks[block].text = text;
            buffer.refresh_dirty();
            "Instruction modifiée.".to_owned()
        };
        self.pane = None;
        self.focus_document();
    }
}
