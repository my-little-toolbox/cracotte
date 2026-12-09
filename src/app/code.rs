//! Blocs de code : Ctrl+O c, langage saisi dans la barre d'état
//! (`prompt::CodePrompt`), puis bloc inséré ou langage changé
//! (`ops::set_code`).

use super::*;

impl CracotteApp {
    /// Ctrl+O c : langage du bloc de code à insérer après le curseur, ou du
    /// bloc de code où il se trouve (proposé dans la saisie).
    pub(super) fn start_code_prompt(&mut self) {
        let Some((index, _)) = self.caret_block() else {
            return;
        };
        let buffer = self.buffer();
        let block = &buffer.doc.blocks[index];
        let current = if block.kind == Kind::Code {
            block.lang.as_str()
        } else {
            ""
        };
        let chord = keymap::chord_of(&Command::AskCode);
        let prompt = CodePrompt::new((buffer.id, block.id), current, chord);
        self.start_prompt(Prompt::Code(prompt));
    }

    /// Entrée sur le langage saisi : bloc de code inséré (ou changé), le
    /// curseur dedans.
    pub(super) fn submit_code(&mut self) {
        let Some(Prompt::Code(prompt)) = self.prompt.take() else {
            return;
        };
        self.focus_document();
        let lang = prompt.language();
        let Some((buffer, index)) = buffers::locate(&mut self.buffers, prompt.buffer, prompt.block)
        else {
            return;
        };
        let Some((caret, changed)) = cracotte::ops::set_code(&mut buffer.doc, index, &lang) else {
            return;
        };
        buffer.editor.focus(caret);
        buffer.refresh_dirty();
        let label = cracotte::code::label(&lang);
        self.message = match (changed, cracotte::code::find(&lang).is_some()) {
            (false, _) => "Le bloc de code est déjà dans ce langage.".to_owned(),
            (true, _) if lang.is_empty() => "Bloc de code, sans langage.".to_owned(),
            (true, true) => format!("Bloc de code : {label}."),
            (true, false) => format!("Bloc de code : « {label} », langage inconnu, sans couleurs."),
        };
    }
}
