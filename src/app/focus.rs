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
            (i.pointer.primary_pressed() || i.pointer.secondary_pressed())
                .then(|| i.pointer.interact_pos())
        });
        if let Some(Some(pos)) = click
            && !self.grip_rect.is_some_and(|r| r.contains(pos))
            && !self.window.contains(pos)
            // Un menu par-dessus l'autre zone ne lui donne pas le clavier.
            && !ctx
                .layer_id_at(pos)
                .is_some_and(|l| l.order == egui::Order::Foreground)
        {
            let in_pane = self.pane_rect.is_some_and(|r| r.contains(pos));
            if in_pane != self.pane_focus {
                self.pane_focus = in_pane;
                return;
            }
        }
        // Menu contextuel : l'entrée choisie rend elle-même le clavier au champ,
        // avec sa sélection.
        if self.context_menu.is_some() {
            return;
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

    /// Un clic sur la barre de menus prend le clavier au document : à la
    /// fermeture du menu, il y revient, là où était son curseur (dernier
    /// curseur connu, sinon celui de `@cursor`), sauf si la commande choisie
    /// l'a donné ailleurs (saisie, buffer du bas, autre bloc).
    pub(super) fn settle_menu_focus(&mut self, ctx: &egui::Context) {
        let open = egui::Popup::is_any_open(ctx);
        match (self.menu_open, open) {
            (None, true) => self.menu_open = Some(self.title_had_focus),
            (Some(in_title), false) => {
                self.menu_open = None;
                let taken = ctx.memory(|m| m.focused().is_some());
                let editor = &self.buffers[self.active].editor;
                if !self.pane_focus
                    && !self.welcome
                    && self.prompt.is_none()
                    && !taken
                    && !editor.focus_pending()
                {
                    self.restore_document_focus(in_title);
                }
            }
            _ => {}
        }
        if !open {
            self.title_had_focus = self.buffers[self.active].editor.in_title;
        }
    }

    fn restore_document_focus(&mut self, in_title: bool) {
        let buffer = self.buffer_mut();
        if in_title {
            buffer.editor.focus_title();
            return;
        }
        let caret = buffer
            .editor
            .current
            .filter(|c| buffer.doc.index_of(c.block).is_some())
            .or_else(|| cracotte::instruction::read_view(&buffer.doc).1);
        match caret {
            Some(caret) => buffer.editor.focus(caret),
            None => buffer.editor.focus_first(&buffer.doc),
        }
    }
}
