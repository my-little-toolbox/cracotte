//! La zone qui a le clavier : document ou buffer du bas (`pane_focus`),
//! imposée aux champs à chaque image (`settle_focus`).

use super::*;

impl CracotteApp {
    /// Document et éditeur de la zone qui a le clavier : l'aide du buffer
    /// du bas, ou le document courant.
    pub(super) fn focused_editor(&mut self) -> (&Document, &mut EditorState) {
        if self.pane_focus
            && let Some(Pane::Help(help)) = &mut self.pane
        {
            return (&help.doc, &mut help.editor);
        }
        let buffer = &mut self.buffers[self.active];
        (&buffer.doc, &mut buffer.editor)
    }

    /// Le buffer du bas prend le clavier : les flèches le font défiler.
    pub(super) fn focus_pane(&mut self) {
        self.pane_focus = true;
        if let Some(Pane::Help(help)) = &mut self.pane {
            help.take_focus();
        }
    }

    /// Quelle zone a le clavier : `pane_focus` le décide (commandes, et clic
    /// dans l'une ou l'autre zone), puis est imposé aux champs. Déduire la
    /// zone du champ qui a le clavier ne marche pas : pendant l'image où il
    /// change de zone, les deux peuvent l'avoir.
    pub(super) fn settle_focus(&mut self, ctx: &egui::Context) {
        if self.pane.is_none() {
            self.pane_focus = false;
            return;
        }
        let click = ctx.input(|i| {
            i.pointer
                .primary_pressed()
                .then(|| i.pointer.interact_pos())
        });
        if let Some(Some(pos)) = click
            && !self.grip_rect.is_some_and(|r| r.contains(pos))
        {
            let in_pane = self.pane_rect.is_some_and(|r| r.contains(pos));
            if in_pane != self.pane_focus {
                self.pane_focus = in_pane;
                return;
            }
        }
        let document = &self.buffers[self.active].editor;
        if let Some(Pane::Form(form)) = &mut self.pane {
            if self.pane_focus && !form.has_focus && !document.focus_pending() {
                form.take_focus();
            } else if !self.pane_focus && form.has_focus && !document.focus_pending() {
                self.focus_document();
            }
            return;
        }
        if let Some(Pane::Help(help)) = &mut self.pane {
            let waiting = help.editor.focus_pending() || document.focus_pending();
            if self.pane_focus && !help.editor.has_focus && !waiting {
                help.take_focus();
            } else if !self.pane_focus && help.editor.has_focus && !waiting {
                self.focus_document();
            }
        }
    }

    /// Le clavier revient au document, là où était son curseur.
    pub(super) fn focus_document(&mut self) {
        self.pane_focus = false;
        let buffer = self.buffer_mut();
        if let Some(caret) = buffer.editor.current {
            buffer.editor.focus(caret);
        }
    }
}
