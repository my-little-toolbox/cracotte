//! Clavier lu avant egui (`raw_input_hook`) : questions à une lettre,
//! saisies de la barre d'état, formulaire, Tab et Maj+Tab, listes du
//! buffer du bas, puis raccourcis composés (`keymap::Chords`).

use super::*;
use cracotte::outline::Step;

impl CracotteApp {
    /// Lit le clavier avant qu'egui ne distribue les touches, dans cet
    /// ordre : question à une lettre, saisie de la barre d'état, raccourcis
    /// composés (la seconde touche n'atteint jamais le texte), page
    /// d'accueil, formulaire, Tab et Maj+Tab, puis Échap et les touches du
    /// buffer du bas. Une touche traitée est retirée du flot d'entrée.
    pub(super) fn read_input(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        // Menu ouvert : Échap le ferme (egui), sans rien faire d'autre ; le
        // clavier revient ensuite au document (`settle_menu_focus`) ou au champ
        // du menu contextuel ; une saisie de la barre d'état reste ouverte.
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
            // Lettres tapées avant que le champ ait le clavier : elles ne
            // se perdent pas.
            let focused = ctx.memory(|m| m.has_focus(prompt::field_id()));
            if !focused && let Some(input) = self.prompt.as_mut().and_then(Prompt::early_input) {
                raw_input.events.retain(|event| match event {
                    egui::Event::Text(text) if text.chars().all(|c| !c.is_control()) => {
                        input.push_str(text);
                        false
                    }
                    _ => true,
                });
            }
            let searching = matches!(self.prompt, Some(Prompt::Search(_)));
            let outlining = matches!(self.prompt, Some(Prompt::Outline(_)));
            let acting = outlining || matches!(self.prompt, Some(Prompt::Action(_)));
            raw_input.events.retain(|event| {
                if outlining && let Some(command) = outline_key(event) {
                    self.queued.extend(command);
                    return false;
                }
                let command = match event {
                    egui::Event::Key {
                        key: key @ (egui::Key::ArrowUp | egui::Key::ArrowDown),
                        pressed: true,
                        modifiers,
                        ..
                    } if searching && modifiers.is_none() => {
                        Command::SearchMove(if *key == egui::Key::ArrowUp { -1 } else { 1 })
                    }
                    // Recherche d'actions et plan : ↑ ↓ choisissent la
                    // proposition, les pages en sautent dix.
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
        let had_prefix = self.chords.pending().is_some();
        for outcome in self.chords.filter(&mut raw_input.events) {
            match outcome {
                keymap::Outcome::Started => self.message.clear(),
                // Le plan s'ouvre à la fin de l'image : les lettres tapées
                // dans la même image vont à son filtre, pas au document.
                keymap::Outcome::Run(Command::Outline) => {
                    self.queued.push(Command::Outline);
                    raw_input.events.retain(|event| match event {
                        egui::Event::Text(text) => {
                            self.queued.push(Command::OutlineType(text.clone()));
                            false
                        }
                        _ => true,
                    });
                }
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
        // Ctrl+↑, Ctrl+↓, Ctrl+←, Ctrl+→ : d'un titre à l'autre, dans le
        // document ou l'aide (raccourcis directs, demandés : on les
        // enchaîne sans retaper de préfixe). Alt+← et Alt+→ gardent le
        // déplacement par mot d'egui.
        let headings =
            !self.welcome && (!self.pane_focus || matches!(self.pane, Some(Pane::Help(_)) | None));
        if headings {
            raw_input.events.retain(|event| match event {
                egui::Event::Key {
                    key,
                    pressed,
                    modifiers,
                    ..
                } if modifiers.matches_exact(egui::Modifiers::COMMAND) => {
                    let step = match key {
                        egui::Key::ArrowDown => Step::Next,
                        egui::Key::ArrowUp => Step::Previous,
                        egui::Key::ArrowRight => Step::Forward,
                        egui::Key::ArrowLeft => Step::Back,
                        _ => return true,
                    };
                    if *pressed {
                        self.queued.push(Command::HeadingStep(step));
                    }
                    false
                }
                _ => true,
            });
        }
        // Ctrl+C et Ctrl+X sur une image sélectionnée ; sur du texte, egui
        // s'en charge.
        let on_image = !self.pane_focus
            && !self.welcome
            && !self.buffer().editor.in_title
            && self.current_kind() == Some(Kind::Image);
        if on_image {
            raw_input.events.retain(|event| {
                let cut = match event {
                    egui::Event::Copy => false,
                    egui::Event::Cut => true,
                    _ => return true,
                };
                self.queued.push(Command::CopyImage(cut));
                false
            });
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
        // Le plan qui a le clavier les prend pour lui (Tab, Maj+Tab,
        // Alt+flèches).
        let outline = self.pane_focus && matches!(self.pane, Some(Pane::Outline(_)));
        // Dans un bloc de code, ils indentent.
        let code = !self.pane_focus && !self.welcome && {
            let buffer = self.buffer();
            buffer.editor.has_focus && editor::in_code(&buffer.doc, &buffer.editor)
        };
        // Dans un tableau, ils passent d'une cellule à l'autre.
        let table = !self.pane_focus && !self.welcome && {
            let buffer = self.buffer();
            buffer.editor.has_focus && editor::in_table(&buffer.doc, &buffer.editor)
        };
        // Dans une liste, ils imbriquent et désimbriquent.
        let list = !self.pane_focus && !self.welcome && {
            let buffer = self.buffer();
            buffer.editor.has_focus && editor::in_list(&buffer.doc, &buffer.editor)
        };
        raw_input.events.retain(|event| {
            if outline && let Some(command) = outline_key(event) {
                self.queued.extend(command);
                return false;
            }
            // Une lettre tapée dans le plan ouvre son filtre.
            if outline
                && let egui::Event::Text(text) = event
                && text.chars().all(|c| !c.is_control())
            {
                self.queued.push(Command::OutlineType(text.clone()));
                return false;
            }
            match event {
                egui::Event::Key {
                    key: egui::Key::Tab,
                    pressed,
                    modifiers,
                    ..
                } => {
                    let shift = modifiers.matches_exact(egui::Modifiers::SHIFT);
                    if *pressed && code && (shift || modifiers.is_none()) {
                        self.queued
                            .push(Command::CodeIndent(if shift { -1 } else { 1 }));
                    } else if *pressed && table && (shift || modifiers.is_none()) {
                        self.queued
                            .push(Command::TableCell(if shift { -1 } else { 1 }));
                    } else if *pressed && list && (shift || modifiers.is_none()) {
                        self.queued
                            .push(Command::Block(Op::Nest(if shift { -1 } else { 1 })));
                    } else if *pressed && modifiers.is_none() {
                        self.queued.push(Command::CycleSection);
                    } else if *pressed && shift {
                        self.queued.push(Command::CycleAll);
                    }
                    false
                }
                _ => true,
            }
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
                Some(Pane::Buffers { .. } | Pane::Files(_) | Pane::Agenda(_) | Pane::Outline(_))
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

/// Touches propres au plan (Ctrl+T t), qu'il ait le clavier ou que sa
/// saisie soit ouverte : Tab replie la branche choisie, Maj+Tab règle la
/// profondeur, Alt+↑ et Alt+↓ déplacent la section, Alt+← et Alt+→
/// changent son niveau. `Some(None)` : touche du plan sans commande (Tab
/// relâché), retirée quand même.
fn outline_key(event: &egui::Event) -> Option<Option<Command>> {
    let egui::Event::Key {
        key,
        pressed,
        modifiers,
        ..
    } = event
    else {
        return None;
    };
    let command = match key {
        egui::Key::Tab if modifiers.is_none() => Command::OutlineFold,
        egui::Key::Tab if modifiers.matches_exact(egui::Modifiers::SHIFT) => Command::OutlineDepth,
        egui::Key::ArrowUp if modifiers.matches_exact(egui::Modifiers::ALT) => {
            Command::OutlineMove(-1)
        }
        egui::Key::ArrowDown if modifiers.matches_exact(egui::Modifiers::ALT) => {
            Command::OutlineMove(1)
        }
        egui::Key::ArrowLeft if modifiers.matches_exact(egui::Modifiers::ALT) => {
            Command::OutlineLevel(-1)
        }
        egui::Key::ArrowRight if modifiers.matches_exact(egui::Modifiers::ALT) => {
            Command::OutlineLevel(1)
        }
        _ => return None,
    };
    Some(pressed.then_some(command))
}
