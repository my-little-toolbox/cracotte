//! Saisies de la barre d'état sur le document : lien (Ctrl+N), étiquettes
//! (Ctrl+G), dates (Ctrl+J), recherche (Ctrl+D f), et ce que fait leur
//! validation.

use super::*;

impl CracotteApp {
    /// Bloc de texte où se trouve le curseur (indice) et position du curseur.
    pub(super) fn caret_block(&mut self) -> Option<(usize, usize)> {
        let buffer = self.buffer();
        let found = buffer
            .editor
            .current
            .filter(|_| !buffer.editor.in_title)
            .and_then(|c| Some((buffer.doc.index_of(c.block)?, c.at)))
            .filter(|(index, _)| buffer.doc.blocks[*index].kind.is_text());
        if found.is_none() {
            self.message = "Placez d'abord le curseur dans le texte.".to_owned();
        }
        found
    }

    /// Ctrl+M g, i, s, b, c (`style`) ou Ctrl+M e (`None`) : mise en forme
    /// de la sélection, ou du mot sous le curseur ; la sélection reste.
    pub(super) fn style_text(&mut self, style: Option<cracotte::document::Style>) {
        use cracotte::document::Kind;
        let Some((index, at)) = self.caret_block() else {
            return;
        };
        let buffer = self.buffer_mut();
        if buffer.doc.blocks[index].kind == Kind::Code {
            self.message = "Pas de mise en forme dans un bloc de code.".to_owned();
            return;
        }
        let selection = buffer.editor.selection;
        let range = selection.unwrap_or((at, at));
        let doc = &mut buffer.doc;
        let done = match style {
            Some(style) => cracotte::ops::toggle_style(doc, index, range, style),
            None => cracotte::ops::clear_styles(doc, index, range),
        };
        let Some((start, end)) = done else {
            self.message = match (style, selection) {
                (_, None) if range.0 == range.1 => {
                    "Pas de mot sous le curseur : sélectionnez un passage.".to_owned()
                }
                (None, _) => "Aucune mise en forme ici.".to_owned(),
                (Some(_), _) => "Rien à mettre en forme ici.".to_owned(),
            };
            return;
        };
        let block = &buffer.doc.blocks[index];
        let on = style.is_some_and(|s| {
            block
                .marks
                .iter()
                .any(|m| m.style == s && m.start < end && start < m.end)
        });
        let caret = cracotte::ops::Caret {
            block: block.id,
            at,
        };
        match selection {
            Some((a, b)) => buffer
                .editor
                .focus_range(caret, if at == a { b } else { a }),
            None => buffer.editor.focus(caret),
        }
        buffer.refresh_dirty();
        self.message = match style {
            Some(style) if on => format!("{} : posé.", style.label()),
            Some(style) => format!("{} : retiré.", style.label()),
            None => "Mise en forme retirée.".to_owned(),
        };
    }

    /// Ctrl+N n (`edit` faux) ou Ctrl+N e : saisie du texte puis de la cible
    /// dans la barre d'état.
    pub(super) fn start_link_prompt(&mut self, edit: bool) {
        let Some((index, at)) = self.caret_block() else {
            return;
        };
        let buffer = self.buffer();
        let block = &buffer.doc.blocks[index];
        let slice = |(a, b): (usize, usize)| block.text.chars().skip(a).take(b - a).collect();
        let chord = keymap::chord_of(if edit {
            &Command::LinkEdit
        } else {
            &Command::LinkCreate
        });
        let prompt = if edit {
            let Some(link) = block.link_at(at).map(|i| &block.links[i]) else {
                self.message = "Pas de lien sous le curseur.".to_owned();
                return;
            };
            let range = (link.start, link.end);
            LinkPrompt::new(
                (buffer.id, block.id),
                range,
                Some(slice(range)),
                link.target.clone(),
                chord,
                false,
            )
        } else {
            match buffer.editor.selection {
                // Une sélection donne le texte du lien : on passe à la cible.
                Some(range) => LinkPrompt::new(
                    (buffer.id, block.id),
                    range,
                    Some(slice(range)),
                    String::new(),
                    chord,
                    true,
                ),
                None => LinkPrompt::new(
                    (buffer.id, block.id),
                    (at, at),
                    None,
                    String::new(),
                    chord,
                    false,
                ),
            }
        };
        self.start_prompt(Prompt::Link(prompt));
    }

    /// Titre de l'entrée où se trouve le curseur (lui-même, ou le titre
    /// au-dessus d'un texte ou d'une case), sur lequel se posent les
    /// étiquettes.
    pub(super) fn caret_heading(&mut self) -> Option<usize> {
        let (index, _) = self.caret_block()?;
        let found = self.buffer().doc.entry_heading(index);
        if found.is_none() {
            self.message =
                "Aucun titre au-dessus du curseur : une étiquette se pose sur un titre.".to_owned();
        }
        found
    }

    /// Ctrl+G n : étiquettes à ajouter, saisies dans la barre d'état.
    pub(super) fn start_tag_prompt(&mut self) {
        let Some(index) = self.caret_heading() else {
            return;
        };
        let buffer = self.buffer();
        let chord = keymap::chord_of(&Command::TagAdd);
        let prompt = TagPrompt::new((buffer.id, buffer.doc.blocks[index].id), chord);
        self.start_prompt(Prompt::Tag(prompt));
    }

    /// Ctrl+G d : quelle étiquette retirer, d'une lettre.
    pub(super) fn ask_untag(&mut self) {
        let Some(index) = self.caret_heading() else {
            return;
        };
        let buffer = self.buffer();
        let block = &buffer.doc.blocks[index];
        if block.tags.is_empty() {
            self.message = if buffer.doc.inherited_tags(index).is_empty() {
                "Ce titre n'a pas d'étiquette.".to_owned()
            } else {
                "Ce titre n'a que des étiquettes héritées : retirez-les du titre qui les porte."
                    .to_owned()
            };
            return;
        }
        self.start_prompt(Prompt::Ask(Question::Untag {
            buffer: buffer.id,
            block: block.id,
            tags: block.tags.clone(),
        }));
    }

    /// Ctrl+J . ou Ctrl+J ! : date à poser au curseur, ou à mettre à la
    /// place de celle qui s'y trouve (gardant alors son activité).
    pub(super) fn start_stamp_prompt(&mut self, active: bool) {
        let Some((index, at)) = self.caret_block() else {
            return;
        };
        let buffer = self.buffer();
        let block = &buffer.doc.blocks[index];
        let (range, current) = match block.stamp_at(at).map(|i| &block.stamps[i]) {
            Some(stamp) => ((stamp.start, stamp.end), Some(stamp.time)),
            None => ((at, at), None),
        };
        let active = current.map_or(active, |t| t.active);
        let chord = keymap::chord_of(&Command::DateStamp(active));
        let prompt = DatePrompt::new(
            (buffer.id, block.id),
            DateTarget::Stamp { range, active },
            current,
            chord,
            cracotte::date::Date::today(),
        );
        self.start_prompt(Prompt::Date(prompt));
    }

    /// Ctrl+J p ou Ctrl+J e : date prévue ou échéance du titre de l'entrée.
    pub(super) fn start_plan_prompt(&mut self, plan: cracotte::document::Plan) {
        let Some((index, _)) = self.caret_block() else {
            return;
        };
        let Some(heading) = self.buffer().doc.entry_heading(index) else {
            self.message =
                "Aucun titre au-dessus du curseur : une date prévue ou une échéance se pose sur un titre."
                    .to_owned();
            return;
        };
        let buffer = self.buffer();
        let block = &buffer.doc.blocks[heading];
        let chord = keymap::chord_of(&Command::DatePlan(plan));
        let prompt = DatePrompt::new(
            (buffer.id, block.id),
            DateTarget::Plan(plan),
            plan.get(&block.planning),
            chord,
            cracotte::date::Date::today(),
        );
        self.start_prompt(Prompt::Date(prompt));
    }

    /// Ctrl+J r : quelle date du titre retirer, d'une lettre.
    pub(super) fn ask_unplan(&mut self) {
        let Some(index) = self.caret_heading() else {
            return;
        };
        let buffer = self.buffer();
        let block = &buffer.doc.blocks[index];
        let plans: Vec<_> = [
            cracotte::document::Plan::Scheduled,
            cracotte::document::Plan::Deadline,
        ]
        .into_iter()
        .filter(|plan| plan.get(&block.planning).is_some())
        .collect();
        if plans.is_empty() {
            self.message = "Ce titre n'a ni date prévue ni échéance.".to_owned();
            return;
        }
        self.start_prompt(Prompt::Ask(Question::Unplan {
            buffer: buffer.id,
            block: block.id,
            plans,
        }));
    }

    /// Entrée sur la date saisie : posée, si elle est comprise (sinon la
    /// saisie reste ouverte, l'aperçu dit ce qui ne va pas).
    pub(super) fn submit_date(&mut self) {
        let Some(Prompt::Date(prompt)) = &self.prompt else {
            return;
        };
        let Ok(time) = prompt.read() else {
            return;
        };
        let Some(Prompt::Date(prompt)) = self.prompt.take() else {
            return;
        };
        self.focus_document();
        let Some((buffer, index)) = buffers::locate(&mut self.buffers, prompt.buffer, prompt.block)
        else {
            return;
        };
        match prompt.target {
            DateTarget::Stamp { range, .. } => {
                if let Some(caret) = cracotte::ops::set_stamp(&mut buffer.doc, index, range, time) {
                    buffer.editor.focus(caret);
                    buffer.refresh_dirty();
                    self.message = format!("Date : {}", time.display());
                }
            }
            DateTarget::Plan(plan) => {
                cracotte::ops::set_plan(&mut buffer.doc, index, plan, Some(time));
                buffer.refresh_dirty();
                self.message = format!("{} : {}", plan.label(), time.display());
            }
        }
    }

    /// Réponse à « Retirer quelle date ? ».
    pub(super) fn unplan(
        &mut self,
        buffer: BufferId,
        block: BlockId,
        plan: cracotte::document::Plan,
    ) {
        let Some((buffer, index)) = buffers::locate(&mut self.buffers, buffer, block) else {
            return;
        };
        if cracotte::ops::set_plan(&mut buffer.doc, index, plan, None) {
            buffer.refresh_dirty();
            self.message = format!("{} retirée.", plan.label());
        }
    }

    /// Entrée sur les étiquettes saisies : ajoutées au titre.
    pub(super) fn submit_tags(&mut self) {
        let Some(Prompt::Tag(prompt)) = self.prompt.take() else {
            return;
        };
        self.focus_document();
        let tags = match cracotte::ops::read_tags(&prompt.input) {
            Ok(tags) if tags.is_empty() => {
                self.message = "Aucune étiquette saisie.".to_owned();
                return;
            }
            Ok(tags) => tags,
            Err(bad) => {
                self.message = format!(
                    "« {bad} » n'est pas une étiquette : lettres, chiffres, _ @ # % seulement."
                );
                return;
            }
        };
        let Some((buffer, index)) = buffers::locate(&mut self.buffers, prompt.buffer, prompt.block)
        else {
            return;
        };
        let added = cracotte::ops::add_tags(&mut buffer.doc, index, &tags);
        buffer.refresh_dirty();
        self.message = match added.len() {
            0 => "Le titre porte déjà ces étiquettes.".to_owned(),
            1 => format!("Étiquette ajoutée : {}", added[0]),
            _ => format!("Étiquettes ajoutées : {}", added.join(", ")),
        };
    }

    /// Réponse à « Retirer quelle étiquette ? ».
    pub(super) fn untag(&mut self, buffer: BufferId, block: BlockId, tag: &str) {
        let Some(buffer) = self.buffers.iter_mut().find(|b| b.id == buffer) else {
            return;
        };
        let removed = buffer
            .doc
            .index_of(block)
            .is_some_and(|index| cracotte::ops::remove_tag(&mut buffer.doc, index, tag));
        buffer.refresh_dirty();
        self.message = if removed {
            format!("Étiquette retirée : {tag}")
        } else {
            "Rien n'a changé.".to_owned()
        };
        self.focus_document();
    }

    /// Entrée dans la saisie : étape suivante, lien posé ou document
    /// enregistré.
    pub(super) fn submit_prompt(&mut self) {
        let prompt = match &mut self.prompt {
            Some(Prompt::Link(prompt)) => prompt,
            Some(Prompt::FileName(_)) => return self.submit_file_name(),
            Some(Prompt::Tag(_)) => return self.submit_tags(),
            Some(Prompt::Directive(_)) => return self.submit_directive(),
            Some(Prompt::Code(_)) => return self.submit_code(),
            Some(Prompt::Table(_)) => return self.submit_table(),
            Some(Prompt::Date(_)) => return self.submit_date(),
            Some(Prompt::Agenda(_)) => return self.submit_agenda(),
            Some(Prompt::Search(_)) => return self.submit_search(),
            Some(Prompt::Password(_)) => return self.submit_password(),
            Some(Prompt::Action(_)) => {
                let selected = match &self.pane {
                    Some(Pane::Actions(actions)) => actions.selected,
                    _ => 0,
                };
                return self.launch_action(selected);
            }
            Some(Prompt::Outline(_)) => return self.outline_jump(),
            Some(Prompt::Ask(_)) | None => return,
        };
        if !prompt.submit() {
            return;
        }
        let Some(Prompt::Link(prompt)) = self.prompt.take() else {
            return;
        };
        let placed = buffers::locate(&mut self.buffers, prompt.buffer, prompt.block).and_then(
            |(buffer, index)| {
                let caret = cracotte::ops::set_link(
                    &mut buffer.doc,
                    index,
                    prompt.range,
                    &prompt.text,
                    &prompt.target,
                )?;
                Some((buffer, caret))
            },
        );
        match placed {
            Some((buffer, caret)) => {
                buffer.refresh_dirty();
                buffer.editor.focus(caret);
                self.message = format!("Lien vers {}", prompt.target);
            }
            None => {
                self.message = "Lien vide : rien n'a changé.".to_owned();
                self.focus_document();
            }
        }
    }

    /// Entrée pendant la recherche : le curseur va sur l'occurrence
    /// courante.
    pub(super) fn submit_search(&mut self) {
        self.prompt = None;
        self.pane_focus = false;
        let buffer = &mut self.buffers[self.active];
        let found = buffer.editor.search.as_ref().map(|s| s.matches.len());
        editor::end_search(&buffer.doc, &mut buffer.editor, true);
        self.message = match found {
            Some(0) | None => "Aucune occurrence.".to_owned(),
            _ => String::new(),
        };
    }

    /// Le texte cherché a changé : nouvelles occurrences, comptées dans la
    /// barre d'état.
    pub(super) fn update_search(&mut self, ctx: &egui::Context) {
        let Some(Prompt::Search(prompt)) = &mut self.prompt else {
            return;
        };
        let buffer = &mut self.buffers[self.active];
        let editor = &mut buffer.editor;
        if editor
            .search
            .as_ref()
            .is_some_and(|s| s.query == prompt.input)
        {
            return;
        }
        editor::search(&buffer.doc, editor, &prompt.input);
        prompt.count = editor.search.as_ref().map_or(0, |s| s.matches.len());
        ctx.request_repaint();
    }

    /// La frappe de la recherche d'actions a changé : nouvelles
    /// propositions.
    pub(super) fn update_actions(&mut self) {
        let (Some(Prompt::Action(prompt)), Some(Pane::Actions(actions))) =
            (&self.prompt, &mut self.pane)
        else {
            return;
        };
        if actions.update(&prompt.input) {
            self.list_follow = true;
        }
    }

    /// Lance la proposition `index` de la recherche d'actions : la saisie
    /// et le buffer du bas se ferment, le clavier revient au document,
    /// puis la commande s'exécute comme depuis son raccourci.
    pub(super) fn launch_action(&mut self, index: usize) {
        // Les propositions suivent déjà la frappe de cette image
        // (`update_actions`, avant les commandes).
        let Some(Pane::Actions(actions)) = &self.pane else {
            return;
        };
        let Some(command) = actions.command(index) else {
            return; // Aucune action ne correspond : la saisie reste ouverte.
        };
        self.prompt = None;
        self.pane = None;
        self.focus_document();
        self.message.clear();
        self.run(command);
    }
}
