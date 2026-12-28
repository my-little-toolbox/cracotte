//! Se déplacer dans un long document : le plan (Ctrl+T t, buffer du bas
//! filtré par la barre d'état), d'un titre à l'autre (Ctrl+↑, Ctrl+↓,
//! Ctrl+←, Ctrl+→), le retour à la position d'avant un saut (Ctrl+T p), et
//! la réorganisation des sections depuis le plan.

use cracotte::outline::Step;

use super::*;

/// Positions retenues pour Ctrl+T p, au plus.
const MAX_MARKS: usize = 50;

impl CracotteApp {
    /// Titre de la section où se trouve le curseur du document courant.
    pub(super) fn current_heading(&self) -> Option<BlockId> {
        let buffer = self.buffer();
        let caret = buffer.editor.current.filter(|_| !buffer.editor.in_title)?;
        let index = buffer
            .doc
            .entry_heading(buffer.doc.index_of(caret.block)?)?;
        Some(buffer.doc.blocks[index].id)
    }

    /// Ctrl+T t : le plan s'ouvre (ou se rouvre, gardant ses replis) sur le
    /// titre de la section du curseur ; la frappe le filtre.
    pub(super) fn show_outline(&mut self) {
        if self.prompt.is_some() || self.welcome {
            return;
        }
        let current = self.current_heading();
        let id = self.buffer().id;
        match &mut self.pane {
            Some(Pane::Outline(pane)) if pane.buffer == id => pane.choose(current),
            _ => {
                let pane = OutlinePane::new(id, &self.buffer().doc, current);
                self.pane = Some(Pane::Outline(Box::new(pane)));
            }
        }
        self.list_follow = true;
        let chord = keymap::chord_of(&Command::Outline);
        self.start_prompt(Prompt::Outline(OutlinePrompt::new(chord)));
    }

    /// Frappe dans le plan qui a le clavier (après un saut, ou un clic
    /// dedans) : le filtre s'ouvre dans la barre d'état, avec elle.
    pub(super) fn outline_type(&mut self, text: &str) {
        if !matches!(self.pane, Some(Pane::Outline(_))) {
            return;
        }
        if self.prompt.is_none() {
            self.show_outline();
        }
        if let Some(Prompt::Outline(prompt)) = &mut self.prompt {
            prompt.input.push_str(text);
        }
    }

    /// À chaque image : le plan suit le document courant et la frappe du
    /// filtre ; un nouveau titre choisi se montre dans le document.
    pub(super) fn update_outline(&mut self) {
        let Some(Pane::Outline(pane)) = &mut self.pane else {
            return;
        };
        let buffer = &self.buffers[self.active];
        if pane.buffer != buffer.id {
            // Autre document : son plan, sur le titre du curseur.
            let current = self.current_heading();
            let pane = OutlinePane::new(self.buffer().id, &self.buffer().doc, current);
            self.pane = Some(Pane::Outline(Box::new(pane)));
            self.list_follow = true;
            return;
        }
        let query = match &self.prompt {
            Some(Prompt::Outline(prompt)) => prompt.input.as_str(),
            _ => "",
        };
        let filtering = matches!(self.prompt, Some(Prompt::Outline(_)));
        // Sans saisie ni clavier, le plan suit le curseur du document.
        if !filtering && !self.pane_focus {
            let current = self.current_heading();
            let Some(Pane::Outline(pane)) = &mut self.pane else {
                return;
            };
            if pane.follow(current) {
                self.list_follow = true;
            }
        }
        let Some(Pane::Outline(pane)) = &mut self.pane else {
            return;
        };
        let buffer = &self.buffers[self.active];
        if pane.refresh(&buffer.doc, query) && filtering {
            self.list_follow = true;
            self.preview_outline();
        }
    }

    /// Titre choisi dans le plan : son indice dans le document courant.
    fn outline_choice(&self) -> Option<usize> {
        let Some(Pane::Outline(pane)) = &self.pane else {
            return None;
        };
        self.buffer().doc.index_of(pane.selected_id()?)
    }

    /// Le document montre le titre choisi dans le plan, sans que le curseur
    /// bouge.
    pub(super) fn preview_outline(&mut self) {
        if let Some(Prompt::Outline(prompt)) = &mut self.prompt {
            prompt.note.clear();
        }
        if let Some(index) = self.outline_choice() {
            let buffer = self.buffer_mut();
            editor::preview(&buffer.doc, &mut buffer.editor, index);
        }
    }

    /// Entrée ou clic dans le plan : le curseur va au titre choisi (déplié),
    /// la position quittée est retenue ; le plan reste ouvert, sans filtre,
    /// et le clavier revient au document.
    pub(super) fn outline_jump(&mut self) {
        let Some(index) = self.outline_choice() else {
            return self.outline_message("Aucun titre à atteindre.");
        };
        if matches!(self.prompt, Some(Prompt::Outline(_))) {
            self.prompt = None;
        }
        self.pane_focus = false;
        let buffer = self.buffer_mut();
        let target = buffer.doc.blocks[index].id;
        if let Some(caret) = buffer.editor.current.filter(|_| !buffer.editor.in_title)
            && caret.block != target
        {
            if buffer.marks.len() == MAX_MARKS {
                buffer.marks.remove(0);
            }
            buffer.marks.push(caret);
        }
        editor::go_to(&buffer.doc, &mut buffer.editor, index);
        self.message = format!(
            "{} : revenir où était le curseur.",
            keymap::chord_of(&Command::JumpBack)
        );
    }

    /// Ctrl+T p : le curseur revient à la dernière position quittée par un
    /// saut du plan (dépliée au besoin).
    pub(super) fn jump_back(&mut self) {
        let buffer = self.buffer_mut();
        while let Some(caret) = buffer.marks.pop() {
            let Some(index) = buffer.doc.index_of(caret.block) else {
                continue; // Bloc supprimé depuis.
            };
            editor::go_to(&buffer.doc, &mut buffer.editor, index);
            buffer.editor.current = Some(caret);
            buffer.editor.focus(caret);
            self.focus_document();
            self.message.clear();
            return;
        }
        self.message = "Aucune position où revenir.".to_owned();
    }

    /// Ctrl+↑, Ctrl+↓, Ctrl+←, Ctrl+→ dans la zone qui a le clavier
    /// (document, ou page de l'aide).
    pub(super) fn heading_step(&mut self, step: Step) {
        let (doc, editor) = self.focused_editor();
        if !editor::heading_step(doc, editor, step) {
            self.message = match step {
                Step::Next | Step::Forward => "Pas de titre plus bas.",
                Step::Previous | Step::Back => "Pas de titre plus haut.",
            }
            .to_owned();
        }
    }

    /// Message d'une touche du plan : après le champ si sa saisie est
    /// ouverte, sinon dans la barre d'état. Vide : efface le précédent.
    fn outline_message(&mut self, text: &str) {
        match &mut self.prompt {
            Some(Prompt::Outline(prompt)) => prompt.note = text.to_owned(),
            _ => self.message = text.to_owned(),
        }
    }

    /// Tab dans le plan.
    pub(super) fn outline_fold(&mut self) {
        let Some(Pane::Outline(pane)) = &mut self.pane else {
            return;
        };
        let note = if pane.filtered() {
            "Le plan filtré ne se replie pas : videz le filtre."
        } else if !pane.toggle() {
            "Ce titre n'a pas de sous-titre."
        } else {
            ""
        };
        self.list_follow = true;
        self.outline_message(note);
    }

    /// Maj+Tab dans le plan.
    pub(super) fn outline_depth(&mut self) {
        let doc = &self.buffers[self.active].doc;
        let Some(Pane::Outline(pane)) = &mut self.pane else {
            return;
        };
        if pane.filtered() {
            return self.outline_message("Le plan filtré ne se replie pas : videz le filtre.");
        }
        let note = match pane.cycle_depth(doc) {
            Some(1) => "Plan : titres de niveau 1.".to_owned(),
            Some(depth) => format!("Plan : titres jusqu'au niveau {depth}."),
            None => "Plan : tous les titres.".to_owned(),
        };
        self.list_follow = true;
        self.outline_message(&note);
    }

    /// Titre de la section du curseur.
    fn caret_section(&mut self) -> Option<usize> {
        let buffer = self.buffer();
        let found = buffer
            .editor
            .current
            .filter(|_| !buffer.editor.in_title)
            .and_then(|c| buffer.doc.index_of(c.block))
            .and_then(|index| buffer.doc.entry_heading(index));
        if found.is_none() {
            self.message = "Le curseur n'est dans aucune section.".to_owned();
        }
        found
    }

    /// Ctrl+B m ou Ctrl+B d : la section du curseur passe avant la
    /// précédente de même niveau, ou après la suivante. Le curseur la suit.
    pub(super) fn section_move(&mut self, delta: i32) {
        let Some(index) = self.caret_section() else {
            return;
        };
        let buffer = self.buffer_mut();
        if cracotte::ops::move_section(&mut buffer.doc, index, delta).is_some() {
            buffer.refresh_dirty();
            self.focus_document();
        } else {
            self.message = no_sibling(delta).to_owned();
        }
    }

    /// Ctrl+B ← ou Ctrl+B → : la section du curseur change de niveau.
    pub(super) fn section_level(&mut self, delta: i32) {
        let Some(index) = self.caret_section() else {
            return;
        };
        let buffer = self.buffer_mut();
        if cracotte::ops::shift_section(&mut buffer.doc, index, delta) {
            buffer.refresh_dirty();
        } else {
            self.message = no_level();
        }
    }

    /// Alt+↑ ou Alt+↓ dans le plan : la section choisie passe avant la
    /// précédente de même niveau, ou après la suivante.
    pub(super) fn outline_move(&mut self, delta: i32) {
        let Some(index) = self.outline_choice() else {
            return;
        };
        let buffer = self.buffer_mut();
        if cracotte::ops::move_section(&mut buffer.doc, index, delta).is_some() {
            buffer.refresh_dirty();
            self.list_follow = true;
            self.preview_outline();
            self.outline_message("");
        } else {
            self.outline_message(no_sibling(delta));
        }
    }

    /// Alt+← ou Alt+→ dans le plan : la section choisie monte (Titre 2 →
    /// Titre 1) ou descend d'un niveau, sous-titres compris.
    pub(super) fn outline_level(&mut self, delta: i32) {
        let Some(index) = self.outline_choice() else {
            return;
        };
        let buffer = self.buffer_mut();
        if cracotte::ops::shift_section(&mut buffer.doc, index, delta) {
            buffer.refresh_dirty();
            self.list_follow = true;
            self.outline_message("");
        } else {
            self.outline_message(&no_level());
        }
    }
}

fn no_sibling(delta: i32) -> &'static str {
    if delta < 0 {
        "Pas de section de même niveau au-dessus, dans la même section."
    } else {
        "Pas de section de même niveau en dessous, dans la même section."
    }
}

fn no_level() -> String {
    format!(
        "Niveau impossible : les titres vont du niveau 1 au niveau {}.",
        cracotte::document::MAX_LEVEL
    )
}
