//! Exécution des commandes (`Command`) : ce que demandent les raccourcis,
//! les menus et les clics, à chaque image.

use super::*;
use cracotte::outline::Step;

/// Ce que l'utilisateur demande ; exécuté par `CracotteApp::run`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Nouveau document, vide.
    New,
    /// Choisir un fichier à ouvrir (buffer du bas).
    AskOpen,
    /// Enregistrer le document courant (sous un nom à choisir s'il n'en a
    /// pas).
    Save,
    /// Choisir le dossier puis le nom où enregistrer.
    AskSaveAs,
    /// Enregistrer le document courant dans ce fichier.
    SaveAs(PathBuf),
    /// Fermer le document courant.
    Close,
    /// Document suivant (`1`) ou précédent (`-1`) dans l'anneau.
    NextBuffer(i32),
    /// Passer au document de rang donné (liste des documents).
    SwitchTo(usize),
    /// Quitter, après les questions sur les documents modifiés.
    Quit,
    /// Sur le bloc où se trouve le curseur.
    Block(Op),
    /// Ajouter le titre du document, ou y aller.
    DocumentTitle,
    /// Tab : section du curseur à l'état suivant (repliée, sous-titres,
    /// dépliée), dans la zone qui a le clavier.
    CycleSection,
    /// Maj+Tab : tout le document à l'état suivant (vue d'ensemble, tous
    /// les titres, tout déplié), dans la zone qui a le clavier.
    CycleAll,
    FoldAll(bool),
    /// Replier tout ce qui ne mène pas à un titre À FAIRE.
    ShowOpenTasks,
    /// Rechercher dans le document courant (saisie dans la barre d'état).
    Search,
    /// Plan du document courant dans le buffer du bas, filtré par la
    /// saisie de la barre d'état.
    Outline,
    /// Ctrl+↑, Ctrl+↓, Ctrl+←, Ctrl+→ : d'un titre à l'autre.
    HeadingStep(Step),
    /// Revenir à la position quittée par le dernier saut du plan.
    JumpBack,
    /// Lettres tapées dans le plan qui a le clavier : sa saisie s'ouvre
    /// avec elles.
    OutlineType(String),
    /// Plan : Tab, replier ou déplier la branche choisie.
    OutlineFold,
    /// Plan : Maj+Tab, profondeur suivante.
    OutlineDepth,
    /// Plan : Alt+↑ (`-1`) ou Alt+↓ (`1`), déplacer la section choisie.
    OutlineMove(i32),
    /// Plan : Alt+← (`-1`) ou Alt+→ (`1`), niveau de la section choisie.
    OutlineLevel(i32),
    /// Pendant la recherche : occurrence suivante (`1`) ou précédente (`-1`).
    SearchMove(i32),
    /// Thème choisi (enregistré dans les préférences).
    SetTheme(Theme),
    CycleTheme,
    /// Page du manuel (`manual/<page>.crac`) dans le buffer du bas.
    Help(&'static str),
    /// Recherche d'actions (Ctrl+Espace) : saisie dans la barre d'état, les
    /// actions qui correspondent dans le buffer du bas.
    FindAction,
    /// Liste des documents ouverts dans le buffer du bas.
    ListBuffers,
    /// Dans la liste qui a le clavier : ligne suivante (`1`), précédente (`-1`).
    ListMove(i32),
    /// Clic sur une ligne de la liste des fichiers : la choisir.
    ListPick(usize),
    /// Retour arrière dans la liste des fichiers : dossier parent.
    ListUp,
    /// Faire défiler le buffer du bas qui a le clavier.
    PaneScroll(Scroll),
    /// Passer le clavier du document au buffer du bas, ou l'inverse.
    OtherWindow,
    /// Dans la liste qui a le clavier : basculer sur la ligne choisie.
    ListActivate,
    /// Fermer le buffer du bas.
    ClosePane,
    /// Créer un lien au curseur ou sur la sélection (saisie dans la barre d'état).
    LinkCreate,
    /// Modifier le lien sous le curseur.
    LinkEdit,
    /// Retirer le lien sous le curseur (son texte reste).
    LinkRemove,
    /// Ajouter des étiquettes au titre de l'entrée du curseur (saisie dans
    /// la barre d'état).
    TagAdd,
    /// Retirer une étiquette de ce titre (question à une lettre).
    TagRemove,
    /// Poser une date au curseur, ou modifier celle qui s'y trouve ; vrai :
    /// active (saisie dans la barre d'état).
    DateStamp(bool),
    /// Date prévue ou échéance du titre de l'entrée (saisie dans la barre
    /// d'état).
    DatePlan(cracotte::document::Plan),
    /// Retirer la date prévue ou l'échéance (question à une lettre).
    DateUnplan,
    /// Replier tout ce qui ne mène pas à une échéance proche ou dépassée.
    ShowDeadlines,
    /// Ouvrir la cible d'un lien ; `from_pane` : lien du buffer du bas (les
    /// chemins relatifs ne partent alors pas du dossier du document).
    FollowLink {
        target: String,
        from_pane: bool,
    },
    /// Entrée dans la barre d'état pendant une saisie.
    PromptSubmit,
    /// Échap pendant une saisie.
    PromptCancel,
    /// Page d'accueil : ouvrir le fichier récent n° `index` (à partir de 0).
    OpenRecent(usize),
    /// Lettre tapée en réponse à la question de la barre d'état.
    Answer(Answer),
    /// Agenda de la semaine ou du jour, dans le buffer du bas.
    AgendaDays(Span),
    /// Période suivante (`1`) ou précédente (`-1`) de l'agenda.
    AgendaShift(i32),
    /// L'agenda revient à la période d'aujourd'hui.
    AgendaToday,
    /// Liste des tâches à faire de l'agenda.
    AgendaTodo,
    /// Étiquettes ou mots à chercher dans l'agenda (saisie dans la barre
    /// d'état).
    AgendaAsk(AgendaQuery),
    /// Liste des fichiers de l'agenda.
    AgendaFiles,
    /// Ce qui fait l'objet d'un rappel aujourd'hui.
    AgendaReminders,
    /// Calendrier du mois.
    AgendaMonth,
    /// Dans le calendrier : jour précédent (`-1`) ou suivant.
    CalendarMove(i32),
    /// Ajouter le document courant aux fichiers de l'agenda (vrai), ou l'en
    /// retirer.
    AgendaFile(bool),
    /// Afficher ou cacher les instructions `@…` du document.
    ToggleDirectives,
    /// Formulaire de l'instruction sous le curseur, dans le buffer du bas.
    EditDirective,
    /// Ajouter (ou changer) une instruction du document, saisie dans la
    /// barre d'état : `site.lang fr`.
    AddDirective,
    /// Dans le formulaire : appliquer au document.
    FormSubmit,
    /// Choisir une image à insérer (buffer du bas), puis la lier ou
    /// l'intégrer (question à une lettre).
    AskImage,
    /// Poser ou retirer une mise en forme sur la sélection (ou le mot sous
    /// le curseur).
    Style(cracotte::document::Style),
    /// Retirer toute mise en forme de la sélection (ou du mot).
    ClearStyles,
    /// Bloc de code : insérer, ou changer le langage de celui du curseur
    /// (saisie du langage dans la barre d'état).
    AskCode,
    /// Tab (`1`) ou Maj+Tab (`-1`) dans un bloc de code : indenter.
    CodeIndent(i32),
    /// Tableau : convertir le paragraphe du curseur, ou en insérer un
    /// (taille saisie dans la barre d'état).
    AskTable,
    /// Tab (`1`) ou Maj+Tab (`-1`) dans un tableau : cellule suivante ou
    /// précédente.
    TableCell(i32),
    /// Modifier la structure du tableau du curseur.
    Table(cracotte::ops::TableOp),
    /// Trier les rangées du tableau (question d'une lettre).
    TableSort,
    /// Somme de la colonne du curseur.
    TableSum,
    /// Formule de la colonne (vrai) ou de la cellule du curseur, saisie
    /// dans la barre d'état.
    AskFormula(bool),
    /// Section du curseur, sous-titres et contenu compris : avant la
    /// précédente de même niveau (`-1`) ou après la suivante (`1`).
    SectionMove(i32),
    /// Section du curseur, sous-titres compris : un niveau plus haut
    /// (`-1`) ou plus bas (`1`).
    SectionLevel(i32),
    /// Copier ce texte (adresse d'un lien).
    CopyText(String),
    /// Couper, copier ou coller, du menu contextuel.
    Clipboard(context_menu::Clipboard),
    /// Copier l'image sous le curseur ; vrai : et la retirer (couper).
    CopyImage(bool),
    /// Image collée (Ctrl+V) : l'intégrer au curseur.
    PasteImage,
    /// Intégrer au document l'image liée sous le curseur.
    EmbedImage,
    /// Chiffrer le document courant par un mot de passe (ou en changer),
    /// puis l'enregistrer.
    Encrypt,
    /// Enregistrer le document courant sans chiffrement (après
    /// confirmation).
    Decrypt,
    /// Image sous le curseur : plus grande (`1`), plus petite (`-1`), ou à
    /// sa taille d'origine (`0`).
    ResizeImage(i32),
    /// Publier en HTML : le dossier du site qui contient le document
    /// courant (`site.crac`) dans son dossier `public` ; hors d'un site, le
    /// document seul, en page autonome à côté de son fichier.
    Publish,
    /// Mettre en ligne le site du document courant, par git (après
    /// confirmation).
    Deploy,
    /// Exporter le document courant en PDF, à côté de son fichier.
    ExportPdf,
    /// Chercher et installer une nouvelle version de Cracotte.
    Update,
    /// La chercher ou non à chaque démarrage.
    ToggleCheckUpdates,
    /// Ajouter l'AppImage au menu du bureau, ou l'en retirer.
    DesktopLauncher,
}

/// Défilement du buffer du bas au clavier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scroll {
    Pages(i32),
    Top,
    Bottom,
}

impl CracotteApp {
    pub(super) fn run(&mut self, command: Command) {
        match command {
            Command::New => {
                self.add_buffer(None, Document::default(), None);
                self.message = "Nouveau document.".to_owned();
            }
            Command::AskOpen => self.browse(Purpose::Open),
            Command::Save => match self.buffer().path.clone() {
                Some(path) => self.save_to(self.active, path),
                None => self.browse(Purpose::SaveAs),
            },
            Command::AskSaveAs => self.browse(Purpose::SaveAs),
            Command::Encrypt => self.ask_new_password(),
            Command::Decrypt => self.ask_decrypt(),
            Command::Publish => self.publish(),
            Command::Deploy => self.ask_deploy(),
            Command::ExportPdf => self.export_pdf(),
            Command::Update => self.update(),
            Command::ToggleCheckUpdates => self.toggle_check_updates(),
            Command::DesktopLauncher => self.ask_desktop(),
            Command::SaveAs(path) => {
                let path = absolute(path);
                if path.exists() && self.buffer().path.as_ref() != Some(&path) {
                    let buffer = self.buffer().id;
                    self.prompt = Some(Prompt::Ask(Question::Overwrite { buffer, path }));
                    self.message.clear();
                } else {
                    self.save_to(self.active, path);
                }
            }
            Command::Close => {
                let buffer = self.buffer();
                let id = buffer.id;
                if buffer.is_dirty() {
                    let name = buffer.file_name();
                    self.prompt = Some(Prompt::Ask(Question::Close { buffer: id, name }));
                    self.message.clear();
                } else {
                    self.close_buffer(id);
                }
            }
            Command::NextBuffer(delta) => {
                let count = self.buffers.len() as i64;
                self.switch_to((self.active as i64 + i64::from(delta)).rem_euclid(count) as usize);
            }
            Command::SwitchTo(index) => self.switch_to(index),
            Command::Quit => self.start_quit(false),
            Command::Block(op) => {
                let buffer = self.buffer_mut();
                if editor::apply(&mut buffer.doc, &mut buffer.editor, op) {
                    buffer.refresh_dirty();
                } else {
                    match op {
                        Op::ShiftDate(_) => {
                            self.message = "Pas de date sous le curseur, ni de date prévue ou d'échéance au titre de l'entrée.".to_owned();
                        }
                        Op::ToggleStampActive => {
                            self.message = "Pas de date sous le curseur.".to_owned();
                        }
                        _ => {}
                    }
                }
            }
            Command::DocumentTitle => self.buffer_mut().editor.focus_title(),
            Command::CycleSection => {
                let (doc, editor) = self.focused_editor();
                if let Some(cycle) = editor::cycle_section(doc, editor) {
                    self.message = cycle.label().to_owned();
                }
            }
            Command::CycleAll => {
                let (doc, editor) = self.focused_editor();
                self.message = editor::cycle_all(doc, editor).label().to_owned();
            }
            Command::FoldAll(fold) => {
                let buffer = self.buffer_mut();
                let folds = if fold {
                    Folds::overview(&buffer.doc)
                } else {
                    Folds::default()
                };
                editor::set_folds(&buffer.doc, &mut buffer.editor, folds);
            }
            Command::ShowOpenTasks => {
                let buffer = self.buffer_mut();
                let folds = Folds::only(buffer.doc.folds_for_open_tasks());
                editor::set_folds(&buffer.doc, &mut buffer.editor, folds);
            }
            Command::ShowDeadlines => {
                let today = cracotte::date::Date::today();
                let buffer = self.buffer_mut();
                let due = buffer.doc.due_count(today);
                let folds = Folds::only(buffer.doc.folds_for_deadlines(today));
                editor::set_folds(&buffer.doc, &mut buffer.editor, folds);
                self.message = match due {
                    0 => "Aucune échéance proche.".to_owned(),
                    1 => "Une échéance proche ou dépassée.".to_owned(),
                    n => format!("{n} échéances proches ou dépassées."),
                };
            }
            Command::SetTheme(theme) => self.set_theme(theme),
            Command::CycleTheme => self.set_theme(self.settings.theme.next()),
            Command::Help(page) => {
                self.pane = Some(Pane::Help(Box::new(HelpPane::page(page))));
                self.focus_pane();
                self.pane_scroll = Some(Scroll::Top);
            }
            Command::FindAction => {
                if self.prompt.is_some() {
                    return;
                }
                let here = if self.welcome {
                    Vec::new()
                } else {
                    let buffer = self.buffer();
                    context_actions::relevant(&buffer.doc, &buffer.editor)
                };
                self.pane = Some(Pane::Actions(Box::new(ActionPane::new(here))));
                self.pane_scroll = Some(Scroll::Top);
                self.start_prompt(Prompt::Action(ActionPrompt::new()));
            }
            Command::ListBuffers => {
                self.pane = Some(Pane::Buffers {
                    selected: self.active,
                });
                self.focus_pane();
                self.list_follow = true;
            }
            Command::ListMove(delta) => match &mut self.pane {
                Some(Pane::Buffers { selected }) => {
                    *selected = list::step(*selected, delta, self.buffers.len());
                    self.list_follow = true;
                }
                Some(Pane::Files(browser)) => {
                    browser.move_by(delta);
                    self.list_follow = true;
                }
                Some(Pane::Agenda(agenda)) => {
                    agenda.move_by(delta);
                    self.list_follow = true;
                }
                Some(Pane::Actions(actions)) => {
                    actions.move_by(delta);
                    self.list_follow = true;
                }
                Some(Pane::Outline(outline)) => {
                    outline.move_by(delta);
                    self.list_follow = true;
                    self.preview_outline();
                }
                _ => {}
            },
            Command::ListPick(index) => {
                // Pendant la saisie du nom, le dossier est déjà choisi.
                match &mut self.pane {
                    Some(Pane::Files(browser)) if self.prompt.is_none() => {
                        browser.selected = index;
                        self.pane_focus = true;
                        self.run(Command::ListActivate);
                    }
                    Some(Pane::Agenda(agenda)) => {
                        agenda.pick(index);
                        self.run(Command::ListActivate);
                    }
                    Some(Pane::Actions(_)) => self.launch_action(index),
                    Some(Pane::Outline(outline)) => {
                        outline.pick(index);
                        self.outline_jump();
                    }
                    _ => {}
                }
            }
            Command::ListUp => {
                if let Some(Pane::Files(browser)) = &mut self.pane {
                    let choice = browser.up();
                    self.chosen(choice);
                }
            }
            Command::PaneScroll(scroll) => self.pane_scroll = Some(scroll),
            Command::OtherWindow => {
                if self.pane.is_none() {
                    self.message = "Le buffer du bas est fermé.".to_owned();
                } else if self.pane_focus {
                    self.focus_document();
                } else {
                    self.focus_pane();
                }
            }
            Command::ListActivate => match &mut self.pane {
                Some(Pane::Buffers { selected }) => {
                    let selected = *selected;
                    self.switch_to(selected);
                }
                Some(Pane::Files(browser)) => {
                    if let Some(choice) = browser.activate() {
                        self.chosen(choice);
                    }
                }
                Some(Pane::Agenda(agenda)) => {
                    if agenda.open_day() {
                        agenda.files.reload();
                        self.pane_scroll = Some(Scroll::Top);
                        return;
                    }
                    match agenda.target() {
                        Some(target) => self.go_to_entry(target),
                        None => self.message = "Aucune ligne à ouvrir.".to_owned(),
                    }
                }
                Some(Pane::Outline(_)) => self.outline_jump(),
                _ => {}
            },
            Command::ToggleDirectives => {
                let buffer = self.buffer_mut();
                let show = !buffer.editor.show_directives;
                editor::set_show_directives(&buffer.doc, &mut buffer.editor, show);
                self.message = if show {
                    format!(
                        "Instructions affichées ({} : modifier celle du curseur).",
                        keymap::chord_of(&Command::EditDirective)
                    )
                } else {
                    "Instructions cachées.".to_owned()
                };
            }
            Command::EditDirective => self.edit_directive(),
            Command::AddDirective => self.ask_directive(),
            Command::FormSubmit => self.submit_form(),
            Command::ClosePane => {
                // Enregistrer sous abandonné : on ne quitte ni ne ferme plus.
                self.give_up();
                self.pane = None;
                self.focus_document();
            }
            Command::Style(style) => self.style_text(Some(style)),
            Command::ClearStyles => self.style_text(None),
            Command::LinkCreate => self.start_link_prompt(false),
            Command::LinkEdit => self.start_link_prompt(true),
            Command::LinkRemove => {
                let Some((index, at)) = self.caret_block() else {
                    return;
                };
                let buffer = self.buffer_mut();
                if cracotte::ops::remove_link(&mut buffer.doc, index, at) {
                    buffer.refresh_dirty();
                    self.message = "Lien supprimé.".to_owned();
                } else {
                    self.message = "Pas de lien sous le curseur.".to_owned();
                }
                self.focus_document();
            }
            Command::TagAdd => self.start_tag_prompt(),
            Command::TagRemove => self.ask_untag(),
            Command::DateStamp(active) => self.start_stamp_prompt(active),
            Command::DatePlan(plan) => self.start_plan_prompt(plan),
            Command::DateUnplan => self.ask_unplan(),
            Command::FollowLink { target, from_pane } => self.follow(&target, from_pane),
            Command::PromptSubmit => self.submit_prompt(),
            Command::Search => {
                self.start_prompt(Prompt::Search(SearchPrompt::new(keymap::chord_of(
                    &Command::Search,
                ))));
            }
            Command::Outline => self.show_outline(),
            Command::HeadingStep(step) => self.heading_step(step),
            Command::JumpBack => self.jump_back(),
            Command::OutlineType(text) => self.outline_type(&text),
            Command::OutlineFold => self.outline_fold(),
            Command::OutlineDepth => self.outline_depth(),
            Command::OutlineMove(delta) => self.outline_move(delta),
            Command::OutlineLevel(delta) => self.outline_level(delta),
            Command::SearchMove(step) => {
                let buffer = &mut self.buffers[self.active];
                editor::search_step(&buffer.doc, &mut buffer.editor, step);
            }
            Command::PromptCancel => {
                if matches!(self.prompt, Some(Prompt::Search(_))) {
                    let buffer = &mut self.buffers[self.active];
                    editor::end_search(&buffer.doc, &mut buffer.editor, false);
                }
                let naming = matches!(self.prompt, Some(Prompt::FileName(_)));
                // Recherche d'actions abandonnée : ses propositions partent
                // avec elle.
                if matches!(self.prompt, Some(Prompt::Action(_)))
                    && matches!(self.pane, Some(Pane::Actions(_)))
                {
                    self.pane = None;
                }
                // Plan abandonné : il se ferme, le document revient là où
                // était le curseur.
                if matches!(self.prompt, Some(Prompt::Outline(_)))
                    && matches!(self.pane, Some(Pane::Outline(_)))
                {
                    self.pane = None;
                }
                let unlocking = matches!(
                    &self.prompt,
                    Some(Prompt::Password(p)) if matches!(p.secret, Secret::Unlock { .. })
                );
                self.prompt = None;
                self.give_up();
                self.message = if unlocking {
                    "Document chiffré non ouvert."
                } else {
                    "Annulé."
                }
                .to_owned();
                if unlocking {
                    self.next_locked();
                }
                // Le nom abandonné, on peut choisir un autre dossier.
                if naming && matches!(self.pane, Some(Pane::Files(_)))
                    || matches!(self.pane, Some(Pane::Agenda(_)))
                {
                    self.focus_pane();
                } else {
                    self.focus_document();
                }
            }
            Command::OpenRecent(index) => {
                if let Some(path) = self.recent.files().get(index).cloned() {
                    self.open(path);
                }
            }
            Command::Answer(answer) => self.answer(answer),
            Command::AgendaDays(span) => {
                let today = cracotte::date::Date::today();
                // Depuis l'agenda : la nouvelle période garde le jour montré
                // (aujourd'hui, s'il est dans la période montrée).
                let anchor = match &self.pane {
                    Some(Pane::Agenda(agenda)) => match agenda.view {
                        View::Days { start, span: shown } if shown.start(today) != start => start,
                        View::Month { cursor } => cursor,
                        _ => today,
                    },
                    _ => today,
                };
                self.show_agenda(View::Days {
                    start: span.start(anchor),
                    span,
                });
            }
            Command::AgendaShift(n) => {
                let shifted = match &mut self.pane {
                    Some(Pane::Agenda(agenda)) => {
                        agenda.files.reload();
                        agenda.shift(i64::from(n))
                    }
                    _ => false,
                };
                if shifted {
                    self.pane_scroll = Some(Scroll::Top);
                } else {
                    self.message = format!(
                        "Pas de période à changer : ouvrez l'agenda ({}).",
                        keymap::chord_of(&Command::AgendaDays(Span::Week))
                    );
                }
            }
            Command::AgendaToday => {
                if let Some(Pane::Agenda(agenda)) = &self.pane
                    && matches!(agenda.view, View::Month { .. })
                {
                    let cursor = cracotte::date::Date::today();
                    return self.show_agenda(View::Month { cursor });
                }
                let span = match &self.pane {
                    Some(Pane::Agenda(agenda)) => match agenda.view {
                        View::Days { span, .. } => span,
                        _ => Span::Week,
                    },
                    _ => Span::Week,
                };
                let today = cracotte::date::Date::today();
                self.show_agenda(View::Days {
                    start: span.start(today),
                    span,
                });
            }
            Command::AgendaTodo => self.show_agenda(View::Todo),
            Command::AgendaFiles => self.show_agenda(View::Files),
            Command::AgendaReminders => self.show_agenda(View::Reminders),
            Command::AgendaMonth => {
                // Le mois du jour montré par l'agenda, sinon d'aujourd'hui.
                let cursor = match &self.pane {
                    Some(Pane::Agenda(agenda)) => match agenda.view {
                        View::Days { start, .. } => start,
                        View::Month { cursor } => cursor,
                        _ => cracotte::date::Date::today(),
                    },
                    _ => cracotte::date::Date::today(),
                };
                self.show_agenda(View::Month { cursor });
            }
            Command::CalendarMove(delta) => {
                if let Some(Pane::Agenda(agenda)) = &mut self.pane {
                    agenda.move_day(delta);
                    self.list_follow = true;
                }
            }
            Command::AgendaAsk(query) => {
                // Reprendre la dernière recherche de la même sorte.
                let input = match (&self.pane, query) {
                    (Some(Pane::Agenda(a)), AgendaQuery::Tags) => match &a.view {
                        View::Tags { input, .. } => input.clone(),
                        _ => String::new(),
                    },
                    (Some(Pane::Agenda(a)), AgendaQuery::Search) => match &a.view {
                        View::Search(words) => words.clone(),
                        _ => String::new(),
                    },
                    _ => String::new(),
                };
                let chord = keymap::chord_of(&Command::AgendaAsk(query));
                self.start_prompt(Prompt::Agenda(AgendaPrompt::new(query, input, chord)));
            }
            Command::AgendaFile(add) => self.agenda_file(add),
            Command::AskImage => self.ask_image(),
            Command::AskCode => self.start_code_prompt(),
            Command::AskTable => self.start_table(),
            Command::TableCell(delta) => {
                let buffer = self.buffer_mut();
                if editor::table_step(&mut buffer.doc, &mut buffer.editor, delta) {
                    buffer.refresh_dirty();
                }
            }
            Command::Table(op) => self.table_command(op),
            Command::TableSort => self.ask_sort(),
            Command::TableSum => self.table_sum(),
            Command::AskFormula(column) => self.start_formula(column),
            Command::CodeIndent(delta) => {
                let buffer = self.buffer_mut();
                if editor::indent_code(&mut buffer.doc, &mut buffer.editor, delta) {
                    buffer.refresh_dirty();
                }
            }
            Command::SectionMove(delta) => self.section_move(delta),
            Command::SectionLevel(delta) => self.section_level(delta),
            Command::CopyText(text) => {
                self.message = format!("Copié : {text}");
                self.clipboard = Some(egui::OutputCommand::CopyText(text));
            }
            Command::Clipboard(op) => self.clipboard_request = Some(op),
            Command::CopyImage(cut) => self.copy_image(cut),
            Command::PasteImage => self.paste_image(),
            Command::EmbedImage => self.embed_image(),
            Command::ResizeImage(step) => self.resize_image(step),
        }
    }
}
