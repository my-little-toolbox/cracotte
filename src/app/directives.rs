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

    /// Ctrl+D n : saisie d'une instruction du document dans la barre d'état.
    pub(super) fn ask_directive(&mut self) {
        let chord = keymap::chord_of(&Command::AddDirective);
        let prompt = DirectivePrompt::new(self.buffer().id, chord);
        self.start_prompt(Prompt::Directive(prompt));
    }

    /// Entrée sur l'instruction saisie : écrite en tête du document (une
    /// clef rejoint l'instruction de même nom), puis affichée avec les
    /// autres, le curseur dessus (Ctrl+D i la modifie).
    pub(super) fn submit_directive(&mut self) {
        let Some(Prompt::Directive(prompt)) = self.prompt.take() else {
            return;
        };
        self.focus_document();
        let (name, value) = match cracotte::ops::read_directive(&prompt.input) {
            Ok(read) => read,
            Err(message) => {
                self.message = message;
                return;
            }
        };
        let Some(index) = self.buffers.iter().position(|b| b.id == prompt.buffer) else {
            self.message = "Le document de cette instruction est fermé.".to_owned();
            return;
        };
        self.switch_to(index);
        let buffer = &mut self.buffers[index];
        let (at, changed) = cracotte::ops::set_document_directive(&mut buffer.doc, &name, &value);
        buffer.refresh_dirty();
        editor::set_show_directives(&buffer.doc, &mut buffer.editor, true);
        let id = buffer.doc.blocks[at].id;
        buffer
            .editor
            .focus(cracotte::ops::Caret { block: id, at: 0 });
        let line = if value.is_empty() {
            format!("@{name}")
        } else {
            format!("@{name} {value}")
        };
        self.message = if changed {
            format!(
                "{line} : écrite en tête du document ({} la modifie, {} cache les instructions).",
                keymap::chord_of(&Command::EditDirective),
                keymap::chord_of(&Command::ToggleDirectives)
            )
        } else {
            format!("{line} : le document l'avait déjà.")
        };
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
