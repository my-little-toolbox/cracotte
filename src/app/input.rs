//! Clavier lu avant egui (`raw_input_hook`) : questions à une lettre,
//! saisies de la barre d'état, formulaire, Tab et Maj+Tab, listes du
//! buffer du bas, puis raccourcis composés (`keymap::Chords`).

use super::*;

impl CracotteApp {
    /// Lit le clavier avant qu'egui ne distribue les touches, dans cet
    /// ordre : question à une lettre, saisie de la barre d'état, raccourcis
    /// composés (la seconde touche n'atteint jamais le texte), page
    /// d'accueil, formulaire, Tab et Maj+Tab, puis Échap et les touches du
    /// buffer du bas. Une touche traitée est retirée du flot d'entrée.
    pub(super) fn read_input(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        // Question à une lettre : toute frappe lui revient, rien n'atteint
        // le document.
        if let Some(Prompt::Ask(question)) = &self.prompt {
            raw_input.events.retain(|event| match event {
                egui::Event::Text(text) => {
                    if let Some(answer) = question.answer(text) {
                        self.queued.push(Command::Answer(answer));
                    }
                    false
                }
                egui::Event::Key {
                    key: egui::Key::Escape,
                    pressed: true,
                    ..
                } => {
                    self.queued.push(Command::Answer(Answer::Cancel));
                    false
                }
                egui::Event::Key { .. }
                | egui::Event::Copy
                | egui::Event::Cut
                | egui::Event::Paste(_) => false,
                _ => true,
            });
            return;
        }
        // Saisie dans la barre d'état : Entrée et Échap lui reviennent, aucun
        // raccourci composé ne s'ouvre ; le reste va au champ.
        if self.prompt.is_some() {
            let searching = matches!(self.prompt, Some(Prompt::Search(_)));
            let acting = matches!(self.prompt, Some(Prompt::Action(_)));
            raw_input.events.retain(|event| {
                let command = match event {
                    egui::Event::Key {
                        key: key @ (egui::Key::ArrowUp | egui::Key::ArrowDown),
                        pressed: true,
                        modifiers,
                        ..
                    } if searching && modifiers.is_none() => {
                        Command::SearchMove(if *key == egui::Key::ArrowUp { -1 } else { 1 })
                    }
                    // Recherche d'actions : ↑ ↓ choisissent la proposition,
                    // les pages en sautent dix.
                    egui::Event::Key {
                        key:
                            key @ (egui::Key::ArrowUp
                            | egui::Key::ArrowDown
                            | egui::Key::PageUp
                            | egui::Key::PageDown),
                        pressed: true,
                        modifiers,
                        ..
                    } if acting && modifiers.is_none() => Command::ListMove(match key {
                        egui::Key::ArrowUp => -1,
                        egui::Key::ArrowDown => 1,
                        egui::Key::PageUp => -10,
                        _ => 10,
                    }),
                    egui::Event::Key {
                        key: egui::Key::Enter,
                        pressed: true,
                        modifiers,
                        ..
                    } if modifiers.is_none() => Command::PromptSubmit,
                    egui::Event::Key {
                        key: egui::Key::Escape,
                        pressed: true,
                        ..
                    } => Command::PromptCancel,
                    _ => return true,
                };
                self.queued.push(command);
                false
            });
            return;
        }
        // Menu ouvert : Échap le ferme (egui), sans rien faire d'autre ; le
        // clavier revient ensuite au document (`settle_menu_focus`).
        if egui::Popup::is_any_open(ctx)
            && raw_input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::Key {
                        key: egui::Key::Escape,
                        pressed: true,
                        ..
                    }
                )
            })
        {
            return;
        }
        let had_prefix = self.chords.pending().is_some();
        for outcome in self.chords.filter(&mut raw_input.events) {
            match outcome {
                keymap::Outcome::Started => self.message.clear(),
                keymap::Outcome::Run(command) => self.queued.push(command),
                keymap::Outcome::Cancelled => self.message = "Annulé.".to_owned(),
                keymap::Outcome::Unknown(message) => self.message = message,
            }
        }
        if had_prefix || self.chords.pending().is_some() {
            return;
        }
        // Ctrl+Espace : recherche d'actions (seul raccourci direct, demandé).
        let mut action = false;
        raw_input.events.retain(|event| match event {
            egui::Event::Key {
                key: egui::Key::Space,
                pressed,
                modifiers,
                ..
            } if modifiers.matches_exact(egui::Modifiers::COMMAND) => {
                action |= *pressed;
                false
            }
            egui::Event::Text(text) if action && text == " " => false,
            _ => true,
        });
        if action {
            self.queued.push(Command::FindAction);
            return;
        }
        // Ctrl+V avec une image dans le presse-papiers (pas de texte) : elle
        // va au document, au curseur.
        raw_input.events.retain(|event| {
            let egui::Event::PasteImage(image) = event else {
                return true;
            };
            if self.pane_focus || self.welcome {
                self.message = "Une image se colle dans le document.".to_owned();
            } else {
                self.pasted = Some(image.clone());
                self.queued.push(Command::PasteImage);
            }
            false
        });
        if self.welcome && !self.pane_focus {
            self.welcome_keys(raw_input);
        }
        // Formulaire qui a le clavier : Tab, Maj+Tab, ↑ et ↓ changent de
        // champ, Entrée applique (Échap, plus bas, renonce).
        if self.pane_focus
            && let Some(Pane::Form(form)) = &mut self.pane
        {
            // Le changement de champ se fait tout de suite : la frappe qui
            // suit Tab va au nouveau champ dès cette image.
            let mut moves = Vec::new();
            let queued = &mut self.queued;
            raw_input.events.retain(|event| {
                let egui::Event::Key {
                    key,
                    pressed,
                    modifiers,
                    ..
                } = event
                else {
                    return true;
                };
                let shift = modifiers.matches_exact(egui::Modifiers::SHIFT);
                let delta = match key {
                    egui::Key::Tab if !*pressed => return false,
                    egui::Key::Tab if shift => -1,
                    egui::Key::Tab if modifiers.is_none() => 1,
                    egui::Key::ArrowUp if *pressed && modifiers.is_none() => -1,
                    egui::Key::ArrowDown if *pressed && modifiers.is_none() => 1,
                    egui::Key::Enter if *pressed && modifiers.is_none() => {
                        queued.push(Command::FormSubmit);
                        return false;
                    }
                    _ => return true,
                };
                moves.push(delta);
                false
            });
            for delta in moves {
                form.step(delta);
                let id = form.field_id(form.field);
                ctx.memory_mut(|m| m.request_focus(id));
            }
        }
        // Tab et Maj+Tab replient et déplient (comme dans Org), dans le
        // document comme dans l'aide ; egui ne s'en sert jamais pour passer
        // d'un champ à l'autre.
        raw_input.events.retain(|event| match event {
            egui::Event::Key {
                key: egui::Key::Tab,
                pressed,
                modifiers,
                ..
            } => {
                if *pressed && modifiers.is_none() {
                    self.queued.push(Command::CycleSection);
                } else if *pressed && modifiers.matches_exact(egui::Modifiers::SHIFT) {
                    self.queued.push(Command::CycleAll);
                }
                false
            }
            _ => true,
        });
        // Échap ne sert qu'à fermer le buffer du bas (et au préfixe en
        // attente, traité plus haut) : sans buffer, elle est ignorée, sans
        // quoi egui retirerait le clavier au champ du document.
        if self.pane.is_none() {
            raw_input.events.retain(|event| {
                !matches!(
                    event,
                    egui::Event::Key {
                        key: egui::Key::Escape,
                        ..
                    }
                )
            });
            return;
        }
        // Échap ferme le buffer du bas, qu'il ait le clavier ou non. Quand il
        // a le clavier, il prend les flèches, les pages, Début et Fin (et
        // Entrée dans une liste, Retour arrière dans celle des fichiers).
        // Dans l'aide, les flèches, Début et Fin déplacent son curseur
        // (champ en lecture seule) : seules les pages font défiler.
        let focused = self.pane_focus;
        let list = focused
            && matches!(
                self.pane,
                Some(Pane::Buffers { .. } | Pane::Files(_) | Pane::Agenda(_))
            );
        let files = focused && matches!(self.pane, Some(Pane::Files(_)));
        let days = focused
            && matches!(&self.pane, Some(Pane::Agenda(a)) if matches!(a.view, View::Days { .. }));
        let calendar = focused
            && matches!(&self.pane, Some(Pane::Agenda(a)) if matches!(a.view, View::Month { .. }));
        raw_input.events.retain(|event| {
            let egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } = event
            else {
                return true;
            };
            if !modifiers.is_none() {
                return true;
            }
            let command = match key {
                egui::Key::Escape => Command::ClosePane,
                egui::Key::ArrowUp if list => Command::ListMove(-1),
                egui::Key::ArrowDown if list => Command::ListMove(1),
                egui::Key::Enter if list => Command::ListActivate,
                egui::Key::Backspace if files => Command::ListUp,
                egui::Key::ArrowLeft if calendar => Command::CalendarMove(-1),
                egui::Key::ArrowRight if calendar => Command::CalendarMove(1),
                egui::Key::ArrowLeft if days => Command::AgendaShift(-1),
                egui::Key::ArrowRight if days => Command::AgendaShift(1),

                egui::Key::PageUp if focused => Command::PaneScroll(Scroll::Pages(-1)),
                egui::Key::PageDown if focused => Command::PaneScroll(Scroll::Pages(1)),
                egui::Key::Home if list => Command::PaneScroll(Scroll::Top),
                egui::Key::End if list => Command::PaneScroll(Scroll::Bottom),
                _ => return true,
            };
            self.queued.push(command);
            false
        });
    }
}
