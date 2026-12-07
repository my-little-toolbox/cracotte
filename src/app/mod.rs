//! Application de bureau. De haut en bas : menus, document courant édité
//! en WYSIWYG et sa ligne de mode, buffer du bas (aide ou liste des
//! documents ouverts, ou choix d'un fichier à ouvrir ou enregistrer : texte
//! riche en lecture seule, redimensionnable, fermable) et sa ligne de mode, barre d'état (buffer de raccourcis,
//! messages). Pas d'onglets : on change de document par Ctrl+F → / ← (en
//! anneau) ou par la liste (Ctrl+F l).

mod agenda;
mod buffer_list;
mod buffers;
mod cde;
mod conf;
mod file_browser;
mod files;
mod form;
mod help;
mod keymap;
mod links;
mod manual;
mod menu;
mod mode_line;
mod preferences;
mod prompt;
mod recent;
mod reminders;
mod scrollbar;
mod welcome;

use std::path::PathBuf;

use cracotte::document::{BlockId, Kind};
use cracotte::editor::{self, EditorState};
use cracotte::fold::Folds;
use cracotte::ops::Op;
use cracotte::theme::DocTheme;
use cracotte::{Document, style};
use eframe::egui::{self, CentralPanel, Frame, Panel, ScrollArea, ViewportCommand};

use agenda::{AgendaPane, Span, View};
use buffers::{Buffer, BufferId};
use file_browser::{Choice, FileBrowser, Purpose};
use form::FormPane;
use help::HelpPane;
use prompt::{
    AgendaPrompt, AgendaQuery, Answer, DatePrompt, DateTarget, FileNamePrompt, LinkPrompt, Prompt,
    Question, SearchPrompt, TagPrompt,
};

/// Ce que l'utilisateur demande ; exécuté par `CracotteApp::run`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    New,
    AskOpen,
    Save,
    AskSaveAs,
    SaveAs(PathBuf),
    /// Fermer le document courant.
    Close,
    /// Onglet suivant (`1`) ou précédent (`-1`).
    NextBuffer(i32),
    SwitchTo(usize),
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
    /// Pendant la recherche : occurrence suivante (`1`) ou précédente (`-1`).
    SearchMove(i32),
    /// Thème choisi, par son identifiant (enregistré dans les préférences).
    SetTheme(String),
    CycleTheme,
    /// Page du manuel (`manual/<page>.crac`) dans le buffer du bas.
    Help(&'static str),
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
    /// Dans le formulaire : appliquer au document.
    FormSubmit,
}

pub struct CracotteApp {
    /// Documents ouverts, dans l'ordre d'ouverture (anneau de Ctrl+F → / ←) ; jamais vide.
    buffers: Vec<Buffer>,
    active: usize,
    next_buffer_id: BufferId,
    /// Buffer du bas, s'il est ouvert.
    pane: Option<Pane>,
    /// Le buffer du bas a le clavier (↑, ↓, pages, Entrée dans la liste).
    pane_focus: bool,
    /// Défilement demandé au clavier, appliqué à l'image suivante.
    pane_scroll: Option<Scroll>,
    /// Faire défiler la liste jusqu'à la ligne choisie.
    list_follow: bool,
    /// Dernières mesures du buffer du bas : décalage, hauteur visible, contenu.
    pane_metrics: (f32, f32, f32),
    /// Place du buffer du bas à la dernière image : un clic dedans lui donne
    /// le clavier.
    pane_rect: Option<egui::Rect>,
    /// Logo de l'application, chargé à la première page qui le demande.
    logo: Option<egui::TextureHandle>,
    /// Page d'accueil affichée à la place du document (démarrage sans
    /// fichier), jusqu'à Échap ou l'ouverture d'un document.
    welcome: bool,
    /// Derniers fichiers ouverts (`$XDG_STATE_HOME/cracotte/recent-files`).
    recent: recent::Recent,
    /// Ligne de mode du document quand elle sert de poignée : la saisir ne
    /// change pas la zone qui a le clavier.
    grip_rect: Option<egui::Rect>,
    /// Thèmes tartan installés (`~/.local/share/tartan/`, puis le système).
    catalog: tartan::Catalog,
    /// Couleurs du document pour le thème choisi.
    colors: DocTheme,
    /// Le thème a changé : à appliquer au début de l'image suivante.
    restyle: bool,
    /// Préférences (`~/.config/cracotte/preferences.conf`).
    settings: preferences::Settings,
    settings_path: Option<PathBuf>,
    /// Saisie en cours dans la barre d'état (texte et cible d'un lien, nom
    /// du fichier à enregistrer).
    prompt: Option<Prompt>,
    /// Dossier de départ du choix d'un fichier quand le document courant n'en
    /// a pas : celui du lancement depuis un terminal, sinon le dossier
    /// personnel (lancement depuis le bureau).
    start_dir: PathBuf,
    /// Raccourcis composés : préfixe en attente.
    chords: keymap::Chords,
    /// Commandes reconnues par `raw_input_hook`, exécutées à l'image.
    queued: Vec<Command>,
    /// Barre d'état : dernier message.
    message: String,
    allow_close: bool,
    /// Sortie en cours : documents modifiés qu'on a choisi de ne pas
    /// enregistrer. `None` : on ne quitte pas.
    quitting: Option<Vec<BufferId>>,
    /// Document à fermer une fois enregistré (Ctrl+F f, réponse `e`).
    closing: Option<BufferId>,
    /// Rappels des rendez-vous et bilan des échéances.
    reminders: reminders::Reminders,
    title: String,
}

impl CracotteApp {
    pub fn new(cc: &eframe::CreationContext<'_>, paths: Vec<PathBuf>) -> Self {
        let mut app = Self {
            buffers: Vec::new(),
            active: 0,
            next_buffer_id: 1,
            pane: None,
            pane_focus: false,
            pane_scroll: None,
            list_follow: false,
            pane_metrics: (0.0, 0.0, 0.0),
            pane_rect: None,
            logo: None,
            welcome: paths.is_empty(),
            recent: recent::Recent::load(),
            grip_rect: None,
            catalog: tartan::Catalog::discover(),
            colors: DocTheme::egui_dark(),
            restyle: false,
            settings: preferences::Settings::default(),
            settings_path: preferences::default_path(),
            prompt: None,
            start_dir: start_dir(),
            chords: keymap::Chords::default(),
            queued: Vec::new(),
            message: String::new(),
            allow_close: false,
            quitting: None,
            closing: None,
            reminders: reminders::Reminders::default(),
            title: String::new(),
        };
        app.load_settings();
        app.apply_theme(&cc.egui_ctx);
        app.add_buffer(None, Document::default());
        // Fichiers donnés en arguments (le lanceur en passe plusieurs) : le
        // premier remplace le document vide de départ, le dernier est
        // affiché.
        for path in paths {
            app.open(path);
        }
        app
    }

    fn buffer(&self) -> &Buffer {
        &self.buffers[self.active]
    }

    fn buffer_mut(&mut self) -> &mut Buffer {
        &mut self.buffers[self.active]
    }

    fn any_dirty(&self) -> bool {
        self.buffers.iter().any(Buffer::is_dirty)
    }

    /// Style du bloc où se trouve le curseur.
    fn current_kind(&self) -> Option<Kind> {
        let buffer = self.buffer();
        let caret = buffer.editor.current?;
        Some(buffer.doc.blocks[buffer.doc.index_of(caret.block)?].kind)
    }

    /// Ajoute un document ouvert et le rend courant.
    fn add_buffer(&mut self, path: Option<PathBuf>, doc: Document) {
        let id = self.next_buffer_id;
        self.next_buffer_id += 1;
        self.buffers.push(Buffer::new(id, path, doc));
        self.active = self.buffers.len() - 1;
    }

    fn run(&mut self, command: Command) {
        match command {
            Command::New => {
                self.add_buffer(None, Document::default());
                self.message = "Nouveau document.".to_owned();
            }
            Command::AskOpen => self.browse(Purpose::Open),
            Command::Save => match self.buffer().path.clone() {
                Some(path) => self.save_to(self.active, path),
                None => self.browse(Purpose::SaveAs),
            },
            Command::AskSaveAs => self.browse(Purpose::SaveAs),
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
            Command::Quit => self.start_quit(),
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
            Command::SetTheme(id) => self.set_theme(id),
            Command::CycleTheme => {
                let all = self.theme_choices();
                let next = all
                    .iter()
                    .position(|(id, _)| *id == self.settings.theme)
                    .map_or(0, |i| i + 1);
                let id = all[next % all.len()].0.clone();
                self.set_theme(id);
            }
            Command::Help(page) => {
                self.pane = Some(Pane::Help(Box::new(HelpPane::page(page))));
                self.focus_pane();
                self.pane_scroll = Some(Scroll::Top);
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
                    let count = self.buffers.len() as i64;
                    *selected = (*selected as i64 + i64::from(delta)).clamp(0, count - 1) as usize;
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
                _ => {}
            },
            Command::ToggleDirectives => {
                let buffer = self.buffer_mut();
                let show = !buffer.editor.show_directives;
                editor::set_show_directives(&buffer.doc, &mut buffer.editor, show);
                self.message = if show {
                    "Instructions affichées (Ctrl+D i : modifier celle du curseur).".to_owned()
                } else {
                    "Instructions cachées.".to_owned()
                };
            }
            Command::EditDirective => self.edit_directive(),
            Command::FormSubmit => self.submit_form(),
            Command::ClosePane => {
                // Enregistrer sous abandonné : on ne quitte ni ne ferme plus.
                self.give_up();
                self.pane = None;
                self.focus_document();
            }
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
                self.prompt = Some(Prompt::Search(SearchPrompt::new(format!(
                    "{} f",
                    keymap::prefix_text('d')
                ))));
                self.pane_focus = false;
                self.message.clear();
            }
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
                self.prompt = None;
                self.give_up();
                self.message = "Annulé.".to_owned();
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
                    self.message =
                        "Pas de période à changer : ouvrez l'agenda (Ctrl+R a).".to_owned();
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
                let key = match query {
                    AgendaQuery::Tags => 'g',
                    AgendaQuery::Search => 'r',
                };
                let chord = format!("{} {key}", keymap::prefix_text('r'));
                self.prompt = Some(Prompt::Agenda(AgendaPrompt::new(query, input, chord)));
                self.pane_focus = false;
                self.message.clear();
            }
            Command::AgendaFile(add) => self.agenda_file(add),
        }
    }

    /// Ouvre l'agenda sur `view` dans le buffer du bas, qui prend le clavier ;
    /// les fichiers de l'agenda sont relus.
    fn show_agenda(&mut self, view: View) {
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
    fn go_to_entry(&mut self, target: agenda::Target) {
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
    fn agenda_file(&mut self, add: bool) {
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
    fn submit_agenda(&mut self) {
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

    /// Préférences lues au démarrage ; un thème disparu (non installé)
    /// laisse le thème par défaut. Les problèmes des thèmes s'affichent dans
    /// la barre d'état.
    fn load_settings(&mut self) {
        if let Some(path) = &self.settings_path {
            self.settings = preferences::load(path);
        }
        if self.theme_label(&self.settings.theme).is_none() {
            let default = self.default_theme();
            self.message = format!(
                "Thème « {} » introuvable : {}.",
                self.settings.theme,
                self.theme_label(&default).unwrap_or_default()
            );
            self.settings.theme = default;
        }
        if let Some(problem) = self.catalog.problems().first() {
            self.message = problem.clone();
        }
    }

    /// CDE Emacs s'il est installé, sinon egui sombre.
    fn default_theme(&self) -> String {
        let default = preferences::Settings::default().theme;
        if self.catalog.get(&default).is_some() {
            default
        } else {
            EGUI_DARK.to_owned()
        }
    }

    /// Thèmes proposés : egui clair et sombre (intégrés), puis ceux de
    /// tartan. (identifiant, nom affiché)
    fn theme_choices(&self) -> Vec<(String, String)> {
        let mut choices = vec![
            (EGUI_LIGHT.to_owned(), "egui clair".to_owned()),
            (EGUI_DARK.to_owned(), "egui sombre".to_owned()),
        ];
        choices.extend(
            self.catalog
                .themes()
                .iter()
                .map(|t| (t.id.clone(), t.label())),
        );
        choices
    }

    fn theme_label(&self, id: &str) -> Option<String> {
        self.theme_choices()
            .into_iter()
            .find(|(i, _)| i == id)
            .map(|(_, label)| label)
    }

    /// Applique le thème choisi : habillage (egui, `cde.rs`) et couleurs du
    /// document.
    fn apply_theme(&mut self, ctx: &egui::Context) {
        match self.settings.theme.as_str() {
            EGUI_LIGHT => {
                cde::apply(ctx, None, false);
                self.colors = DocTheme::egui_light();
            }
            EGUI_DARK => {
                cde::apply(ctx, None, true);
                self.colors = DocTheme::egui_dark();
            }
            id => match self.catalog.get(id) {
                Some(theme) => {
                    cde::apply(ctx, Some(&theme), false);
                    self.colors = DocTheme::from_theme(&theme, &DocTheme::egui_light());
                }
                None => {
                    cde::apply(ctx, None, true);
                    self.colors = DocTheme::egui_dark();
                }
            },
        }
    }

    /// Couleurs du document pour le thème choisi.
    fn doc_theme(&self) -> DocTheme {
        self.colors.clone()
    }

    fn set_theme(&mut self, id: String) {
        let Some(label) = self.theme_label(&id) else {
            return;
        };
        self.message = format!("Thème : {label}");
        self.settings.theme = id;
        self.restyle = true;
        self.save_settings();
    }

    /// Les préférences s'enregistrent dès qu'elles changent.
    fn save_settings(&mut self) {
        let Some(path) = &self.settings_path else {
            return;
        };
        if let Err(e) = preferences::save(path, &self.settings) {
            self.message = format!("Préférences non enregistrées ({}) : {e}", path.display());
        }
    }

    /// Bloc de texte où se trouve le curseur (indice) et position du curseur.
    fn caret_block(&mut self) -> Option<(usize, usize)> {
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

    /// Ctrl+N n (`edit` faux) ou Ctrl+N e : saisie du texte puis de la cible
    /// dans la barre d'état.
    fn start_link_prompt(&mut self, edit: bool) {
        let Some((index, at)) = self.caret_block() else {
            return;
        };
        let buffer = self.buffer();
        let block = &buffer.doc.blocks[index];
        let slice = |(a, b): (usize, usize)| block.text.chars().skip(a).take(b - a).collect();
        let chord = format!(
            "{} {}",
            keymap::prefix_text('n'),
            if edit { 'e' } else { 'n' }
        );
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
        self.prompt = Some(Prompt::Link(prompt));
        self.pane_focus = false;
        self.message.clear();
    }

    /// Titre de l'entrée où se trouve le curseur (lui-même, ou le titre
    /// au-dessus d'un texte ou d'une case), sur lequel se posent les
    /// étiquettes.
    fn caret_heading(&mut self) -> Option<usize> {
        let (index, _) = self.caret_block()?;
        let found = self.buffer().doc.entry_heading(index);
        if found.is_none() {
            self.message =
                "Aucun titre au-dessus du curseur : une étiquette se pose sur un titre.".to_owned();
        }
        found
    }

    /// Ctrl+G n : étiquettes à ajouter, saisies dans la barre d'état.
    fn start_tag_prompt(&mut self) {
        let Some(index) = self.caret_heading() else {
            return;
        };
        let buffer = self.buffer();
        let chord = format!("{} n", keymap::prefix_text('g'));
        let prompt = TagPrompt::new((buffer.id, buffer.doc.blocks[index].id), chord);
        self.prompt = Some(Prompt::Tag(prompt));
        self.pane_focus = false;
        self.message.clear();
    }

    /// Ctrl+G d : quelle étiquette retirer, d'une lettre.
    fn ask_untag(&mut self) {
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
        self.prompt = Some(Prompt::Ask(Question::Untag {
            buffer: buffer.id,
            block: block.id,
            tags: block.tags.clone(),
        }));
        self.pane_focus = false;
        self.message.clear();
    }

    /// Ctrl+J . ou Ctrl+J ! : date à poser au curseur, ou à mettre à la
    /// place de celle qui s'y trouve (gardant alors son activité).
    fn start_stamp_prompt(&mut self, active: bool) {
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
        let key = if active { '.' } else { '!' };
        let chord = format!("{} {key}", keymap::prefix_text('j'));
        let prompt = DatePrompt::new(
            (buffer.id, block.id),
            DateTarget::Stamp { range, active },
            current,
            chord,
            cracotte::date::Date::today(),
        );
        self.prompt = Some(Prompt::Date(prompt));
        self.pane_focus = false;
        self.message.clear();
    }

    /// Ctrl+J p ou Ctrl+J e : date prévue ou échéance du titre de l'entrée.
    fn start_plan_prompt(&mut self, plan: cracotte::document::Plan) {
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
        let key = match plan {
            cracotte::document::Plan::Scheduled => 'p',
            cracotte::document::Plan::Deadline => 'e',
        };
        let chord = format!("{} {key}", keymap::prefix_text('j'));
        let prompt = DatePrompt::new(
            (buffer.id, block.id),
            DateTarget::Plan(plan),
            plan.get(&block.planning),
            chord,
            cracotte::date::Date::today(),
        );
        self.prompt = Some(Prompt::Date(prompt));
        self.pane_focus = false;
        self.message.clear();
    }

    /// Ctrl+J r : quelle date du titre retirer, d'une lettre.
    fn ask_unplan(&mut self) {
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
        self.prompt = Some(Prompt::Ask(Question::Unplan {
            buffer: buffer.id,
            block: block.id,
            plans,
        }));
        self.pane_focus = false;
        self.message.clear();
    }

    /// Entrée sur la date saisie : posée, si elle est comprise (sinon la
    /// saisie reste ouverte, l'aperçu dit ce qui ne va pas).
    fn submit_date(&mut self) {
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
        let Some(buffer) = self.buffers.iter_mut().find(|b| b.id == prompt.buffer) else {
            return;
        };
        let Some(index) = buffer.doc.index_of(prompt.block) else {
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
    fn unplan(&mut self, buffer: BufferId, block: BlockId, plan: cracotte::document::Plan) {
        let Some(buffer) = self.buffers.iter_mut().find(|b| b.id == buffer) else {
            return;
        };
        if let Some(index) = buffer.doc.index_of(block)
            && cracotte::ops::set_plan(&mut buffer.doc, index, plan, None)
        {
            buffer.refresh_dirty();
            self.message = format!("{} retirée.", plan.label());
        }
    }

    /// Entrée sur les étiquettes saisies : ajoutées au titre.
    fn submit_tags(&mut self) {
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
        let Some(buffer) = self.buffers.iter_mut().find(|b| b.id == prompt.buffer) else {
            return;
        };
        let Some(index) = buffer.doc.index_of(prompt.block) else {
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
    fn untag(&mut self, buffer: BufferId, block: BlockId, tag: &str) {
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

    /// Ctrl+F o, Ctrl+F a (ou Ctrl+F s sans nom) : choix du fichier dans le
    /// buffer du bas, depuis le dossier du document courant, sinon
    /// `start_dir`.
    fn browse(&mut self, purpose: Purpose) {
        let dir = self
            .buffer()
            .path
            .as_deref()
            .and_then(|p| p.parent())
            .map_or_else(|| self.start_dir.clone(), PathBuf::from);
        self.pane = Some(Pane::Files(FileBrowser::new(purpose, dir)));
        self.prompt = None;
        self.focus_pane();
        self.list_follow = true;
        self.pane_scroll = Some(Scroll::Top);
        self.message.clear();
    }

    /// Suite d'une ligne choisie dans la liste des fichiers.
    fn chosen(&mut self, choice: Choice) {
        match choice {
            Choice::Moved => {
                self.list_follow = true;
                self.pane_scroll = Some(Scroll::Top);
            }
            Choice::Open(path) => {
                self.pane = None;
                self.focus_document();
                self.open(path);
            }
            Choice::Name { dir, name } => {
                let chord = format!("{} a", keymap::prefix_text('f'));
                let prompt = FileNamePrompt::new(self.buffer().id, dir, name, chord);
                self.prompt = Some(Prompt::FileName(prompt));
                self.pane_focus = false;
                self.message.clear();
            }
            Choice::Error(message) => self.message = message,
        }
    }

    /// Entrée dans la saisie : étape suivante, lien posé ou document
    /// enregistré.
    fn submit_prompt(&mut self) {
        let prompt = match &mut self.prompt {
            Some(Prompt::Link(prompt)) => prompt,
            Some(Prompt::FileName(_)) => return self.submit_file_name(),
            Some(Prompt::Tag(_)) => return self.submit_tags(),
            Some(Prompt::Date(_)) => return self.submit_date(),
            Some(Prompt::Agenda(_)) => return self.submit_agenda(),
            Some(Prompt::Search(_)) => return self.submit_search(),
            Some(Prompt::Ask(_)) | None => return,
        };
        if !prompt.submit() {
            return;
        }
        let Some(Prompt::Link(prompt)) = self.prompt.take() else {
            return;
        };
        let Some(buffer) = self.buffers.iter_mut().find(|b| b.id == prompt.buffer) else {
            return;
        };
        let placed = buffer.doc.index_of(prompt.block).and_then(|index| {
            cracotte::ops::set_link(
                &mut buffer.doc,
                index,
                prompt.range,
                &prompt.text,
                &prompt.target,
            )
        });
        match placed {
            Some(caret) => {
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

    /// Entrée sur le nom du fichier : enregistrement dans le dossier choisi
    /// (« Remplacer ? » si le fichier existe).
    /// Entrée pendant la recherche : le curseur va sur l'occurrence
    /// courante.
    fn submit_search(&mut self) {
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
    fn update_search(&mut self, ctx: &egui::Context) {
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

    fn submit_file_name(&mut self) {
        let Some(Prompt::FileName(prompt)) = &self.prompt else {
            return;
        };
        let Some(path) = file_browser::save_path(&prompt.dir, &prompt.input) else {
            self.message = "Donnez un nom de fichier.".to_owned();
            return;
        };
        let Some(index) = self.buffers.iter().position(|b| b.id == prompt.buffer) else {
            self.prompt = None;
            return;
        };
        self.prompt = None;
        self.pane = None;
        self.active = index;
        self.focus_document();
        self.run(Command::SaveAs(path));
    }

    /// Ouvre la cible d'un lien (clic ou Entrée).
    fn follow(&mut self, target: &str, from_pane: bool) {
        let base = if from_pane {
            None
        } else {
            self.buffer()
                .path
                .as_deref()
                .and_then(|p| p.parent())
                .map(PathBuf::from)
        };
        match links::resolve(target, base.as_deref()) {
            Ok(links::Target::Web(url)) => self.system_open(url.as_ref(), &url),
            Ok(links::Target::File(path)) => {
                self.system_open(path.as_os_str(), &path.display().to_string());
            }
            Ok(links::Target::Crac(path)) => self.open(path),
            Ok(links::Target::Doc(page)) => self.run(Command::Help(page)),
            Err(message) => self.message = message,
        }
    }

    fn system_open(&mut self, what: &std::ffi::OsStr, shown: &str) {
        self.message = match links::xdg_open(what) {
            Ok(()) => format!("Ouverture de {shown}"),
            Err(e) => format!("xdg-open : {e}"),
        };
    }

    fn switch_to(&mut self, index: usize) {
        if index < self.buffers.len() {
            self.active = index;
            if let Some(Pane::Buffers { selected }) = &mut self.pane {
                *selected = index;
            }
            self.focus_document();
        }
    }

    /// Document et éditeur de la zone qui a le clavier : l'aide du buffer
    /// du bas, ou le document courant.
    fn focused_editor(&mut self) -> (&Document, &mut EditorState) {
        if self.pane_focus
            && let Some(Pane::Help(help)) = &mut self.pane
        {
            return (&help.doc, &mut help.editor);
        }
        let buffer = &mut self.buffers[self.active];
        (&buffer.doc, &mut buffer.editor)
    }

    /// Le buffer du bas prend le clavier : les flèches le font défiler.
    fn focus_pane(&mut self) {
        self.pane_focus = true;
        if let Some(Pane::Help(help)) = &mut self.pane {
            help.take_focus();
        }
    }

    /// Quelle zone a le clavier : `pane_focus` le décide (commandes, et clic
    /// dans l'une ou l'autre zone), puis est imposé aux champs. Déduire la
    /// zone du champ qui a le clavier ne marche pas : pendant l'image où il
    /// change de zone, les deux peuvent l'avoir.
    fn settle_focus(&mut self, ctx: &egui::Context) {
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
    fn focus_document(&mut self) {
        self.pane_focus = false;
        let buffer = self.buffer_mut();
        if let Some(caret) = buffer.editor.current {
            buffer.editor.focus(caret);
        }
    }

    fn close_buffer(&mut self, id: BufferId) {
        if let Some(index) = self.buffers.iter().position(|b| b.id == id) {
            // Un document abandonné reste modifié : rien n'est écrit.
            self.save_view(index);
            self.buffers.remove(index);
            if self.buffers.is_empty() {
                self.add_buffer(None, Document::default());
            }
            self.switch_to(self.active.min(self.buffers.len() - 1));
        }
    }

    /// On renonce à quitter ou à fermer un document.
    fn give_up(&mut self) {
        self.quitting = None;
        self.closing = None;
    }

    /// Quitter : chaque document modifié est affiché puis proposé à
    /// l'enregistrement, un à un, dans la barre d'état (`e` enregistrer, `n`
    /// ne pas enregistrer, `o` oups).
    fn start_quit(&mut self) {
        self.quitting = Some(Vec::new());
        self.continue_quit();
    }

    /// Question pour le document modifié suivant, ou sortie s'il n'en reste
    /// pas.
    fn continue_quit(&mut self) {
        let Some(skipped) = &self.quitting else {
            return;
        };
        match next_to_ask(&self.buffers, skipped) {
            Some(index) => {
                self.pane = None;
                self.switch_to(index);
                let buffer = &self.buffers[index];
                self.prompt = Some(Prompt::Ask(Question::Quit {
                    buffer: buffer.id,
                    name: buffer.file_name(),
                }));
                self.message.clear();
            }
            None => {
                self.prompt = None;
                self.save_views();
                self.allow_close = true;
            }
        }
    }

    /// Lettre tapée en réponse à la question de la barre d'état.
    fn answer(&mut self, answer: Answer) {
        let Some(Prompt::Ask(question)) = self.prompt.take() else {
            return;
        };
        if answer == Answer::Cancel {
            self.message = match question {
                Question::Quit { .. } => "Sortie annulée.",
                Question::Close { .. } => "Fermeture annulée.",
                Question::Overwrite { .. } => "Rien n'a été enregistré.",
                Question::Untag { .. } => "Aucune étiquette retirée.",
                Question::Unplan { .. } => "Aucune date retirée.",
            }
            .to_owned();
            return self.give_up();
        }
        if let Question::Untag {
            buffer,
            block,
            tags,
        } = &question
        {
            if let Answer::Untag(i) = answer
                && let Some(tag) = tags.get(i)
            {
                self.untag(*buffer, *block, tag);
            }
            return;
        }
        if let Question::Unplan { buffer, block, .. } = &question {
            if let Answer::Unplan(plan) = answer {
                self.unplan(*buffer, *block, plan);
            }
            return;
        }
        let (Question::Quit { buffer, .. }
        | Question::Close { buffer, .. }
        | Question::Overwrite { buffer, .. }
        | Question::Untag { buffer, .. }
        | Question::Unplan { buffer, .. }) = question;
        let Some(index) = self.buffers.iter().position(|b| b.id == buffer) else {
            return self.continue_quit();
        };
        let closing = matches!(question, Question::Close { .. });
        match (question, answer) {
            // `save_to` ferme le document ou passe au suivant ; sans nom, on
            // le choisit d'abord dans le buffer du bas.
            (Question::Quit { .. } | Question::Close { .. }, Answer::Save) => {
                if closing {
                    self.closing = Some(buffer);
                }
                match self.buffers[index].path.clone() {
                    Some(path) => self.save_to(index, path),
                    None => {
                        self.browse(Purpose::SaveAs);
                        self.message = "Enregistrer d'abord : choisissez où.".to_owned();
                    }
                }
            }
            (Question::Quit { .. }, Answer::Discard) => {
                if let Some(skipped) = &mut self.quitting {
                    skipped.push(buffer);
                }
                self.continue_quit();
            }
            (Question::Close { .. }, Answer::Discard) => {
                self.close_buffer(buffer);
                self.message = "Document fermé sans être enregistré.".to_owned();
            }
            (Question::Overwrite { path, .. }, Answer::Replace) => self.save_to(index, path),
            _ => {}
        }
    }

    /// Ouvre `path` : revient à son document s'il est déjà ouvert, remplace le
    /// document vide de départ s'il n'a pas servi, en ajoute un sinon. Comme
    /// `find-file`, un chemin qui n'existe pas encore donne un document vide,
    /// créé au premier enregistrement.
    fn open(&mut self, path: PathBuf) {
        let path = absolute(path);
        if let Some(index) = self
            .buffers
            .iter()
            .position(|b| b.path.as_ref() == Some(&path))
        {
            self.switch_to(index);
            return;
        }
        let (doc, disk) = match files::read(&path) {
            Ok(text) => {
                self.message = format!("Lu {}", path.display());
                self.remember(&path);
                (cracotte::parse(&text), Some(text))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.message = format!("(Nouveau fichier) {}", path.display());
                (Document::default(), None)
            }
            Err(e) => {
                self.message = format!("Erreur : {} : {e}", path.display());
                return;
            }
        };
        if self.buffer().is_blank() {
            self.buffers.remove(self.active);
        }
        self.add_buffer(Some(path), doc);
        if let Some(text) = disk {
            self.buffer_mut().set_disk(text);
        }
    }

    /// Ctrl+D i : formulaire de l'instruction où se trouve le curseur.
    fn edit_directive(&mut self) {
        let buffer = &self.buffers[self.active];
        let block = buffer
            .editor
            .current
            .filter(|_| buffer.editor.show_directives && !buffer.editor.in_title)
            .and_then(|c| buffer.doc.index_of(c.block))
            .map(|i| &buffer.doc.blocks[i])
            .filter(|b| !b.kind.is_text());
        let Some(block) = block else {
            self.message =
                "Pas d'instruction au curseur (Ctrl+D @ affiche les instructions).".to_owned();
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

    /// Entrée dans le formulaire : l'instruction remplie remplace celle du
    /// document (modification ordinaire), le formulaire se ferme.
    fn submit_form(&mut self) {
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

    /// Réécrit sans rien demander le fichier du document `index` si seul
    /// son état d'affichage (repli, curseur) a changé.
    fn save_view(&mut self, index: usize) {
        let Some((path, text)) = self.buffers[index].view_to_write() else {
            return;
        };
        match files::write(&path, &text) {
            Ok(()) => self.buffers[index].mark_saved(path, text),
            Err(e) => self.message = format!("Erreur : {} : {e}", path.display()),
        }
    }

    /// Avant de quitter : l'état d'affichage de chaque document non modifié.
    fn save_views(&mut self) {
        for index in 0..self.buffers.len() {
            self.save_view(index);
        }
    }

    /// `path` passe en tête des fichiers récents.
    fn remember(&mut self, path: &std::path::Path) {
        if let Err(e) = self.recent.push(path) {
            self.message = format!("Fichiers récents non enregistrés : {e}");
        }
    }

    fn save_to(&mut self, index: usize, path: PathBuf) {
        let text = self.buffers[index].text();
        match files::write(&path, &text) {
            Ok(()) => {
                self.message = format!("Écrit {}", path.display());
                self.remember(&path);
                self.buffers[index].mark_saved(path, text);
                // Enregistré (directement ou par Enregistrer sous) avant de
                // le fermer ou de quitter.
                let id = self.buffers[index].id;
                if self.closing.take_if(|c| *c == id).is_some() {
                    self.close_buffer(id);
                }
                self.continue_quit();
            }
            Err(e) => {
                self.give_up();
                self.message = format!("Erreur : {} : {e}", path.display());
            }
        }
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let buffer = self.buffer();
        let title = format!(
            "{}{} — Cracotte",
            if buffer.is_dirty() { "*" } else { "" },
            buffer.file_name()
        );
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    /// Fermeture de la fenêtre : demander avant de perdre des modifications.
    fn handle_close(&mut self, ctx: &egui::Context) {
        if self.allow_close {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.any_dirty() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if self.quitting.is_none() {
                self.start_quit();
            }
        } else {
            self.save_views();
        }
    }

    /// Le document courant, édité en place, collé aux bords de la fenêtre.
    fn page(&mut self, ui: &mut egui::Ui) {
        let theme = self.doc_theme();
        if self.welcome {
            let logo = self.logo_texture(ui.ctx());
            if let Some(index) = welcome::show(ui, logo.as_ref(), &theme, self.recent.files()) {
                self.queued.push(Command::OpenRecent(index));
            }
            return;
        }
        let buffer = &mut self.buffers[self.active];
        // Lignes `@fold` et `@cursor` à jour, affichées ou non.
        buffer.sync_view();
        let salt = format!("page-{}", buffer.id);
        let area = ScrollArea::vertical().auto_shrink(false);
        let output = scrollbar::show(ui, &salt, [false, true].into(), area, |area, ui| {
            area.show(ui, |ui| {
                style::frame(&theme).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    // Chaque document a ses propres identifiants de blocs.
                    ui.push_id(buffer.id, |ui| {
                        if editor::show(ui, &mut buffer.doc, &theme, &mut buffer.editor) {
                            buffer.refresh_dirty();
                        }
                    });
                    if let Some(target) = buffer.editor.followed.take() {
                        self.queued.push(Command::FollowLink {
                            target,
                            from_pane: false,
                        });
                    }
                });
            })
        });
        buffer.scroll = (
            output.state.clamped_offset().y,
            output.inner_rect.height(),
            output.content_size.y,
        );
    }

    /// Buffer du bas : texte riche en lecture seule, sa ligne de mode dessous.
    fn bottom_pane(&mut self, ui: &mut egui::Ui, commands: &mut Vec<Command>) {
        let theme = self.doc_theme();
        let active = self.pane_focus;
        let logo = match &self.pane {
            Some(Pane::Help(help)) if help.logo => self.logo_texture(ui.ctx()),
            _ => None,
        };
        let Some(pane) = &mut self.pane else {
            return;
        };
        let (fill, _) = theme.mode_line_colors(active);
        Panel::bottom("pane_mode_line")
            .frame(cde::mode_line_frame(ui.ctx(), fill))
            .show_separator_line(false)
            .show(ui, |ui| match pane {
                Pane::Help(help) => {
                    let line = help.line();
                    mode_line::help(ui, &help.name, self.pane_metrics, line, &theme, active);
                }
                Pane::Buffers { .. } => {
                    mode_line::buffer_list(ui, self.pane_metrics, &theme, active);
                }
                Pane::Files(browser) => {
                    mode_line::file_browser(ui, browser, self.pane_metrics, &theme, active);
                }
                Pane::Agenda(agenda) => {
                    mode_line::agenda(ui, agenda, self.pane_metrics, &theme, active);
                }
                Pane::Form(form) => mode_line::form(ui, &form.name, &theme, active),
            });
        let (offset, visible, content) = self.pane_metrics;
        let target = self.pane_scroll.take().map(|scroll| {
            let max = (content - visible).max(0.0);
            let wanted = match scroll {
                Scroll::Pages(n) => offset + n as f32 * visible * 0.9,
                Scroll::Top => 0.0,
                Scroll::Bottom => max,
            };
            wanted.clamp(0.0, max)
        });
        let follow = std::mem::take(&mut self.list_follow);
        let buffers = &self.buffers;
        let agenda_files = &self.settings.agenda_files;
        if let Pane::Agenda(agenda) = pane {
            agenda.files.sync(agenda_files, buffers);
        }
        let current = self.active;
        let panel = CentralPanel::default()
            .frame(Frame::new().fill(theme.background))
            .show(ui, |ui| {
                let mut area = ScrollArea::vertical().auto_shrink(false);
                if let Some(target) = target {
                    area = area.vertical_scroll_offset(target);
                }
                scrollbar::show(ui, "pane", [false, true].into(), area, |area, ui| {
                    area.show(ui, |ui| {
                        style::frame(&theme).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            match pane {
                                Pane::Help(help) => {
                                    // `@logo` : le logo de l'application, en tête.
                                    if let Some(logo) = &logo {
                                        ui.add(
                                            egui::Image::new(logo)
                                                .fit_to_exact_size(egui::Vec2::splat(96.0)),
                                        );
                                        ui.add_space(style::TEXT_SIZE * 0.5);
                                    }
                                    ui.push_id("aide", |ui| {
                                        editor::show(ui, &mut help.doc, &theme, &mut help.editor);
                                    });
                                    if let Some(target) = help.editor.followed.take() {
                                        commands.push(Command::FollowLink {
                                            target,
                                            from_pane: true,
                                        });
                                    }
                                }
                                Pane::Buffers { selected } => {
                                    let clicked = buffer_list::show(
                                        ui, buffers, current, *selected, follow, &theme,
                                    );
                                    if let Some(index) = clicked {
                                        commands.push(Command::SwitchTo(index));
                                    }
                                }
                                Pane::Files(browser) => {
                                    let clicked = file_browser::show(ui, browser, follow, &theme);
                                    if let Some(index) = clicked {
                                        commands.push(Command::ListPick(index));
                                    }
                                }
                                Pane::Form(form) => form::show(ui, form, &theme),
                                Pane::Agenda(agenda) => {
                                    let clicked = agenda::show(
                                        ui,
                                        agenda,
                                        buffers,
                                        agenda_files,
                                        follow,
                                        &theme,
                                    );
                                    if let Some(index) = clicked {
                                        commands.push(Command::ListPick(index));
                                    }
                                }
                            }
                        });
                    })
                })
            });
        self.pane_rect = Some(panel.response.rect);
        let output = panel.inner;
        self.pane_metrics = (
            output.state.clamped_offset().y,
            output.inner_rect.height(),
            output.content_size.y,
        );
    }
}

impl CracotteApp {
    /// Touches de la page d'accueil, qui a le clavier : un chiffre ouvre le
    /// fichier récent de ce numéro, Échap (buffer du bas fermé) laisse place
    /// au nouveau document. Les autres touches de frappe ne font rien : le
    /// document caché ne les reçoit pas. Les raccourcis composés sont déjà
    /// passés.
    fn welcome_keys(&mut self, raw_input: &mut egui::RawInput) {
        let pane_open = self.pane.is_some();
        raw_input.events.retain(|event| match event {
            egui::Event::Key {
                key: egui::Key::Escape,
                pressed: true,
                modifiers,
                ..
            } if modifiers.is_none() => {
                if pane_open {
                    return true; // Échap ferme d'abord le buffer du bas.
                }
                self.welcome = false;
                false
            }
            egui::Event::Key { modifiers, .. } => {
                modifiers.ctrl || modifiers.alt || modifiers.command
            }
            // Le chiffre tel que tapé : sur un clavier français, il prend Maj.
            egui::Event::Text(text) => {
                if let Some(n) = text
                    .parse::<usize>()
                    .ok()
                    .filter(|n| (1..=recent::MAX).contains(n))
                {
                    self.queued.push(Command::OpenRecent(n - 1));
                }
                false
            }
            egui::Event::Paste(_) | egui::Event::Ime(_) => false,
            _ => true,
        });
    }

    /// Texture du logo (rendu du SVG de l'application, une seule fois).
    fn logo_texture(&mut self, ctx: &egui::Context) -> Option<egui::TextureHandle> {
        if self.logo.is_none() {
            let image = crate::icon::logo(256)?;
            self.logo = Some(ctx.load_texture("cracotte-logo", image, Default::default()));
        }
        self.logo.clone()
    }
}

/// Thèmes intégrés : le style d'egui, sans fichier.
const EGUI_LIGHT: &str = "egui-light";
const EGUI_DARK: &str = "egui-dark";

/// Défilement du buffer du bas au clavier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scroll {
    Pages(i32),
    Top,
    Bottom,
}

/// Dossier de départ du choix d'un fichier : celui où l'on a lancé
/// Cracotte depuis un terminal ; lancé depuis le bureau (pas de terminal),
/// le dossier personnel.
fn start_dir() -> PathBuf {
    use std::io::IsTerminal;
    let here = std::env::current_dir().ok();
    let chosen = if std::io::stdin().is_terminal() {
        here.clone()
    } else {
        None
    };
    chosen
        .or_else(file_browser::home)
        .or(here)
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// Chemin absolu : un même fichier ouvert deux fois est reconnu, et la liste
/// des documents montre son dossier.
fn absolute(path: PathBuf) -> PathBuf {
    std::path::absolute(&path).unwrap_or(path)
}

/// Contenu du buffer du bas.
enum Pane {
    Help(Box<HelpPane>),
    /// Liste des documents ouverts ; `selected` : ligne choisie.
    Buffers {
        selected: usize,
    },
    /// Choix d'un fichier à ouvrir, ou du dossier où enregistrer.
    Files(FileBrowser),
    /// Agenda : jours, tâches, étiquettes, recherche, fichiers.
    Agenda(Box<AgendaPane>),
    /// Formulaire d'une instruction `@…` (Ctrl+D i).
    Form(Box<FormPane>),
}

impl eframe::App for CracotteApp {
    /// Les raccourcis composés sont lus ici, avant qu'egui ne distribue les
    /// touches : la seconde touche d'un raccourci n'atteint jamais le texte.
    /// Échap, sans préfixe en attente, ferme le buffer d'aide.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        // Saisie dans la barre d'état : Entrée et Échap lui reviennent, aucun
        // raccourci composé ne s'ouvre ; le reste va au champ.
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
        if self.prompt.is_some() {
            let searching = matches!(self.prompt, Some(Prompt::Search(_)));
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
        for outcome in self.chords.filter(&mut raw_input.events, true) {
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

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if std::mem::take(&mut self.restyle) {
            self.apply_theme(&ctx);
        }
        let mut commands = std::mem::take(&mut self.queued);
        let theme = self.doc_theme();
        let tick = self.reminders.tick(
            &ctx,
            &self.buffers,
            &self.settings.agenda_files,
            self.settings.reminder_minutes,
        );
        // Au lancement, l'agenda s'ouvre sur les rappels du jour (sans
        // remplacer un buffer du bas déjà ouvert).
        if tick.recall && self.pane.is_none() {
            self.show_agenda(View::Reminders);
        }
        if let Some(message) = tick.message {
            self.message = message;
        }

        Panel::top("menu_bar")
            .frame(cde::menu_bar_frame(&ctx))
            .show_separator_line(false)
            .show(ui, |ui| {
                menu::show(ui, self, &mut commands);
                cde::menu_bar_bevel(ui);
            });
        Panel::bottom("status_bar")
            .frame(cde::bar(&ctx, theme.background))
            .show_separator_line(false)
            .show(ui, |ui| match &mut self.prompt {
                Some(prompt) => prompt::show(ui, prompt, &theme, mode_line::SHORTCUT_ZONE),
                None => mode_line::status(ui, self.chords.pending(), &self.message, &theme),
            });
        self.update_search(&ctx);
        if self.pane_focus
            && matches!(
                self.pane,
                Some(Pane::Buffers { .. } | Pane::Files(_) | Pane::Agenda(_))
            )
        {
            // La liste a le clavier : aucun champ du document ne le garde.
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
        if self.pane.is_some() {
            // Hauteur choisie en glissant la ligne de mode du document ; le
            // document garde toujours un peu de place.
            let max = (ui.available_height() - 120.0).max(preferences::MIN_PANE_HEIGHT);
            let height = self
                .settings
                .pane_height
                .clamp(preferences::MIN_PANE_HEIGHT, max);
            Panel::bottom("bottom_pane")
                .resizable(false)
                .exact_size(height)
                .frame(Frame::new())
                .show(ui, |ui| self.bottom_pane(ui, &mut commands));
        }
        let document_active = !self.pane_focus;
        let pane_open = self.pane.is_some();
        let grip = Panel::bottom("mode_line")
            .frame(cde::mode_line_frame(
                &ctx,
                theme.mode_line_colors(document_active).0,
            ))
            .show_separator_line(false)
            .show(ui, |ui| {
                // Comme dans Emacs, la ligne de mode se saisit pour régler
                // la hauteur du buffer du bas. Déclarée avant le nom du
                // document, qui reste cliquable par-dessus.
                let grip = pane_open.then(|| {
                    let rect = ui.max_rect().expand2(egui::vec2(6.0, 3.0));
                    ui.interact(rect, ui.scope_id().with("poignée"), egui::Sense::drag())
                });
                let kind = self.current_kind();
                if mode_line::document(ui, self.buffer(), kind, &theme, document_active) {
                    commands.push(Command::ListBuffers);
                }
                grip
            })
            .inner;
        self.grip_rect = grip.as_ref().map(|g| g.rect);
        if let Some(grip) = grip {
            if grip.hovered() || grip.dragged() {
                ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
            }
            if grip.dragged() {
                // Vers le haut (décalage négatif) : le buffer grandit.
                let max = (ctx.content_rect().height() - 160.0).max(preferences::MIN_PANE_HEIGHT);
                self.settings.pane_height = (self.settings.pane_height - grip.drag_delta().y)
                    .clamp(preferences::MIN_PANE_HEIGHT, max);
            }
            if grip.drag_stopped() {
                self.save_settings();
            }
        }
        // Un document ouvert ou créé autrement (menus) efface aussi l'accueil.
        if self.welcome && (self.buffers.len() != 1 || !self.buffer().is_blank()) {
            self.welcome = false;
        }
        CentralPanel::default()
            .frame(Frame::new().fill(theme.background))
            .show(ui, |ui| self.page(ui));
        self.settle_focus(&ctx);

        for command in commands {
            self.run(command);
        }
        self.handle_close(&ctx);
        self.update_title(&ctx);
    }
}

/// Premier document modifié, dans l'ordre d'ouverture, qu'on n'a pas
/// choisi d'abandonner.
fn next_to_ask(buffers: &[Buffer], skipped: &[BufferId]) -> Option<usize> {
    buffers
        .iter()
        .position(|b| b.is_dirty() && !skipped.contains(&b.id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buffer(id: BufferId, text: Option<&str>) -> Buffer {
        let mut buffer = Buffer::new(id, None, Document::default());
        if let Some(text) = text {
            buffer.doc = cracotte::parse(text);
            buffer.refresh_dirty();
        }
        buffer
    }

    #[test]
    fn quitting_asks_each_modified_document_in_turn() {
        let buffers = vec![
            buffer(1, None),
            buffer(2, Some("Modifié\n")),
            buffer(3, None),
            buffer(4, Some("Aussi\n")),
        ];
        assert_eq!(next_to_ask(&buffers, &[]), Some(1));
        assert_eq!(next_to_ask(&buffers, &[2]), Some(3));
        assert_eq!(next_to_ask(&buffers, &[2, 4]), None);
    }
}
