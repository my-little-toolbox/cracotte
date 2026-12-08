//! L'agenda vu de l'application : l'ouvrir sur une vue, aller à une
//! entrée, gérer les fichiers de l'agenda, valider sa saisie (Ctrl+R).

use super::*;

impl CracotteApp {
    /// Ouvre l'agenda sur `view` dans le buffer du bas, qui prend le clavier ;
    /// les fichiers de l'agenda sont relus.
    pub(super) fn show_agenda(&mut self, view: View) {
        match &mut self.pane {
            Some(Pane::Agenda(agenda)) => {
                if agenda.view != view {
                    agenda.selected = 0;
                }
                agenda.view = view;
                agenda.files.reload();
            }
            _ => self.pane = Some(Pane::Agenda(Box::new(AgendaPane::new(view)))),
        }
        self.focus_pane();
        self.list_follow = true;
        self.pane_scroll = Some(Scroll::Top);
        self.message.clear();
    }

    /// Entrée ou clic sur une ligne de l'agenda : son document est affiché
    /// (ouvert s'il ne l'était pas), le curseur au début de l'entrée, déplié
    /// au besoin. L'agenda reste ouvert, le clavier va au document.
    pub(super) fn go_to_entry(&mut self, target: agenda::Target) {
        let index = match &target.origin {
            agenda::Origin::Buffer(id) => self.buffers.iter().position(|b| b.id == *id),
            agenda::Origin::File(path) => {
                self.open(path.clone());
                self.buffers
                    .iter()
                    .position(|b| b.path.as_ref() == Some(path))
            }
        };
        let Some(index) = index else {
            self.message = "Ce document n'est plus ouvert.".to_owned();
            return;
        };
        self.switch_to(index);
        let buffer = self.buffer_mut();
        let block = match target.spot {
            agenda::Spot::Id(id) => buffer.doc.index_of(id),
            agenda::Spot::Index(i) => (i < buffer.doc.blocks.len()).then_some(i),
            agenda::Spot::Start => None,
        };
        match block {
            Some(block) => editor::go_to(&buffer.doc, &mut buffer.editor, block),
            None if target.spot != agenda::Spot::Start => {
                self.message = "Cette entrée n'existe plus.".to_owned();
            }
            None => {}
        }
    }

    /// Ctrl+R + et Ctrl+R - : le document courant entre dans les fichiers de
    /// l'agenda, ou en sort (préférences).
    pub(super) fn agenda_file(&mut self, add: bool) {
        let Some(path) = self.buffer().path.clone() else {
            self.message = if add {
                "Enregistrez d'abord le document : l'agenda retient son fichier.".to_owned()
            } else {
                "Ce document n'est pas un fichier de l'agenda.".to_owned()
            };
            return;
        };
        let files = &mut self.settings.agenda_files;
        let present = files.contains(&path);
        self.message = match (add, present) {
            (true, true) => "Ce document est déjà dans l'agenda.".to_owned(),
            (false, false) => "Ce document n'est pas un fichier de l'agenda.".to_owned(),
            (true, false) => {
                files.push(path.clone());
                format!("Ajouté à l'agenda : {}", path.display())
            }
            (false, true) => {
                files.retain(|p| *p != path);
                format!("Retiré de l'agenda : {}", path.display())
            }
        };
        if add != present {
            self.save_settings();
        }
    }

    /// Entrée sur la saisie de l'agenda : étiquettes ou mots cherchés.
    pub(super) fn submit_agenda(&mut self) {
        let Some(Prompt::Agenda(prompt)) = &self.prompt else {
            return;
        };
        let input = prompt.input.trim().to_owned();
        let view = match prompt.query {
            AgendaQuery::Tags => match cracotte::agenda::TagMatch::parse(&input) {
                Ok(wanted) => View::Tags { input, wanted },
                // La saisie reste ouverte : l'aperçu dit ce qui ne va pas.
                Err(_) => return,
            },
            AgendaQuery::Search if input.is_empty() => return,
            AgendaQuery::Search => View::Search(input),
        };
        self.prompt = None;
        self.show_agenda(view);
    }
}
