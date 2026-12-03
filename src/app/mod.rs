//! Application de bureau. De haut en bas : menus, document courant édité
//! en WYSIWYG et sa ligne de mode, buffer du bas (aide ou liste des
//! documents ouverts, ou choix d'un fichier à ouvrir ou enregistrer : texte
//! riche en lecture seule, redimensionnable, fermable) et sa ligne de mode, barre d'état (buffer de raccourcis,
//! messages). Pas d'onglets : on change de document par Ctrl+F → / ← (en
//! anneau) ou par la liste (Ctrl+F l).

mod buffer_list;
mod buffers;
mod cde;
mod conf;
mod dialogs;
mod file_browser;
mod files;
mod help;
mod keymap;
mod links;
mod manual;
mod menu;
mod mode_line;
mod preferences;
mod prompt;
mod recent;
mod scrollbar;
mod welcome;

use std::path::PathBuf;

use cracotte::document::Kind;
use cracotte::editor;
use cracotte::ops::Op;
use cracotte::theme::DocTheme;
use cracotte::{Document, style};
use eframe::egui::{self, CentralPanel, Frame, Panel, ScrollArea, ViewportCommand};

use buffers::{Buffer, BufferId};
use dialogs::Dialog;
use file_browser::{Choice, FileBrowser, Purpose};
use help::HelpPane;
use prompt::{FileNamePrompt, LinkPrompt, Prompt};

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
    /// Replier ou déplier la section du curseur.
    FoldSection,
    FoldAll(bool),
    /// Replier tout ce qui ne mène pas à un titre À FAIRE.
    ShowOpenTasks,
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
    CloseDialog,
    /// Page d'accueil : ouvrir le fichier récent n° `index` (à partir de 0).
    OpenRecent(usize),
}

/// Action qui abandonnerait des modifications : demandée d'abord.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pending {
    Close(BufferId),
    Quit,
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
    dialog: Option<Dialog>,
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
            dialog: None,
            prompt: None,
            start_dir: start_dir(),
            chords: keymap::Chords::default(),
            queued: Vec::new(),
            message: String::new(),
            allow_close: false,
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
                    self.dialog = Some(Dialog::Overwrite(path));
                } else {
                    self.save_to(self.active, path);
                }
            }
            Command::Close => {
                let id = self.buffer().id;
                self.guard(Pending::Close(id), self.buffer().is_dirty());
            }
            Command::NextBuffer(delta) => {
                let count = self.buffers.len() as i64;
                self.switch_to((self.active as i64 + i64::from(delta)).rem_euclid(count) as usize);
            }
            Command::SwitchTo(index) => self.switch_to(index),
            Command::Quit => self.guard(Pending::Quit, self.any_dirty()),
            Command::Block(op) => {
                let buffer = self.buffer_mut();
                if editor::apply(&mut buffer.doc, &mut buffer.editor, op) {
                    buffer.refresh_dirty();
                }
            }
            Command::DocumentTitle => self.buffer_mut().editor.focus_title(),
            Command::FoldSection => {
                let buffer = self.buffer_mut();
                editor::toggle_section(&buffer.doc, &mut buffer.editor);
            }
            Command::FoldAll(fold) => {
                let buffer = self.buffer_mut();
                buffer.editor.folded.clear();
                if fold {
                    let headings = buffer
                        .doc
                        .blocks
                        .iter()
                        .filter(|b| matches!(b.kind, Kind::Heading(_)))
                        .map(|b| b.id);
                    buffer.editor.folded.extend(headings);
                }
            }
            Command::ShowOpenTasks => {
                let buffer = self.buffer_mut();
                buffer.editor.folded = buffer.doc.folds_for_open_tasks().into_iter().collect();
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
                _ => {}
            },
            Command::ListPick(index) => {
                // Pendant la saisie du nom, le dossier est déjà choisi.
                if self.prompt.is_none()
                    && let Some(Pane::Files(browser)) = &mut self.pane
                {
                    browser.selected = index;
                    self.pane_focus = true;
                    self.run(Command::ListActivate);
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
                _ => {}
            },
            Command::ClosePane => {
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
            Command::FollowLink { target, from_pane } => self.follow(&target, from_pane),
            Command::PromptSubmit => self.submit_prompt(),
            Command::PromptCancel => {
                let naming = matches!(self.prompt, Some(Prompt::FileName(_)));
                self.prompt = None;
                self.message = "Annulé.".to_owned();
                // Le nom abandonné, on peut choisir un autre dossier.
                if naming && matches!(self.pane, Some(Pane::Files(_))) {
                    self.focus_pane();
                } else {
                    self.focus_document();
                }
            }
            Command::CloseDialog => self.dialog = None,
            Command::OpenRecent(index) => {
                if let Some(path) = self.recent.files().get(index).cloned() {
                    self.open(path);
                }
            }
        }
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
            None => return,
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

    /// Exécute `pending` tout de suite, ou demande d'abord s'il faut
    /// abandonner les modifications.
    fn guard(&mut self, pending: Pending, dirty: bool) {
        if dirty {
            self.dialog = Some(Dialog::Discard(pending));
        } else {
            self.perform(pending);
        }
    }

    fn perform(&mut self, pending: Pending) {
        self.dialog = None;
        match pending {
            Pending::Close(id) => {
                if let Some(index) = self.buffers.iter().position(|b| b.id == id) {
                    self.buffers.remove(index);
                    if self.buffers.is_empty() {
                        self.add_buffer(None, Document::default());
                    }
                    self.switch_to(self.active.min(self.buffers.len() - 1));
                }
            }
            Pending::Quit => self.allow_close = true,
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
        let doc = match files::read(&path) {
            Ok(text) => {
                self.message = format!("Lu {}", path.display());
                self.remember(&path);
                cracotte::parse(&text)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.message = format!("(Nouveau fichier) {}", path.display());
                Document::default()
            }
            Err(e) => {
                self.dialog = Some(Dialog::Error(format!("{} : {e}", path.display())));
                return;
            }
        };
        if self.buffer().is_blank() {
            self.buffers.remove(self.active);
        }
        self.add_buffer(Some(path), doc);
    }

    /// `path` passe en tête des fichiers récents.
    fn remember(&mut self, path: &std::path::Path) {
        if let Err(e) = self.recent.push(path) {
            self.message = format!("Fichiers récents non enregistrés : {e}");
        }
    }

    fn save_to(&mut self, index: usize, path: PathBuf) {
        self.dialog = None;
        let text = self.buffers[index].text();
        match files::write(&path, &text) {
            Ok(()) => {
                self.message = format!("Écrit {}", path.display());
                self.remember(&path);
                self.buffers[index].mark_saved(path, text);
            }
            Err(e) => self.dialog = Some(Dialog::Error(format!("{} : {e}", path.display()))),
        }
    }

    /// « Enregistrer » dans la boîte « Abandonner les modifications ? ».
    fn save_then(&mut self, pending: Pending) {
        let targets: Vec<usize> = match &pending {
            Pending::Close(id) => self
                .buffers
                .iter()
                .position(|b| b.id == *id)
                .into_iter()
                .collect(),
            Pending::Quit => (0..self.buffers.len())
                .filter(|&i| self.buffers[i].is_dirty())
                .collect(),
        };
        for index in targets {
            if let Some(path) = self.buffers[index].path.clone() {
                self.save_to(index, path);
            }
        }
        let still_dirty = match &pending {
            Pending::Close(id) => self.buffers.iter().any(|b| b.id == *id && b.is_dirty()),
            Pending::Quit => self.any_dirty(),
        };
        if !still_dirty {
            self.perform(pending);
        }
    }

    /// « Enregistrer » possible sans demander de nom.
    fn can_save(&self, pending: &Pending) -> bool {
        self.buffers.iter().all(|b| {
            let concerned = match pending {
                Pending::Close(id) => b.id == *id,
                Pending::Quit => b.is_dirty(),
            };
            !concerned || b.path.is_some()
        })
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
        if ctx.input(|i| i.viewport().close_requested()) && self.any_dirty() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.dialog = Some(Dialog::Discard(Pending::Quit));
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
}

impl eframe::App for CracotteApp {
    /// Les raccourcis composés sont lus ici, avant qu'egui ne distribue les
    /// touches : la seconde touche d'un raccourci n'atteint jamais le texte.
    /// Échap, sans préfixe en attente, ferme le buffer d'aide.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        // Saisie dans la barre d'état : Entrée et Échap lui reviennent, aucun
        // raccourci composé ne s'ouvre ; le reste va au champ.
        if self.prompt.is_some() && self.dialog.is_none() {
            raw_input.events.retain(|event| {
                let command = match event {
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
        let enabled = self.dialog.is_none();
        let had_prefix = self.chords.pending().is_some();
        for outcome in self.chords.filter(&mut raw_input.events, enabled) {
            match outcome {
                keymap::Outcome::Started => self.message.clear(),
                keymap::Outcome::Run(command) => self.queued.push(command),
                keymap::Outcome::Cancelled => self.message = "Annulé.".to_owned(),
                keymap::Outcome::Unknown(message) => self.message = message,
            }
        }
        if !enabled || had_prefix || self.chords.pending().is_some() {
            return;
        }
        if self.welcome && !self.pane_focus {
            self.welcome_keys(raw_input);
        }
        if self.pane.is_none() {
            return;
        }
        // Échap ferme le buffer du bas. Quand il a le clavier, il prend les
        // flèches, les pages, Début et Fin (et Entrée dans une liste, Retour
        // arrière dans celle des fichiers).
        // Dans l'aide, les flèches, Début et Fin déplacent son curseur
        // (champ en lecture seule) : seules les pages font défiler.
        let focused = self.pane_focus;
        let list = focused && matches!(self.pane, Some(Pane::Buffers { .. } | Pane::Files(_)));
        let files = focused && matches!(self.pane, Some(Pane::Files(_)));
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
        if self.pane_focus && matches!(self.pane, Some(Pane::Buffers { .. } | Pane::Files(_))) {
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

        if let Some(dialog) = &mut self.dialog {
            let can_save = match dialog {
                Dialog::Discard(pending) => {
                    let pending = pending.clone();
                    self.can_save(&pending)
                }
                _ => false,
            };
            if let Some(dialog) = &mut self.dialog {
                dialogs::show(&ctx, dialog, can_save, &mut commands);
            }
        }
        // Réponses aux boîtes « Abandonner les modifications ? » et « Remplacer ? ».
        if matches!(self.dialog, Some(Dialog::Answered(_)))
            && let Some(Dialog::Answered(answer)) = self.dialog.take()
        {
            match answer {
                dialogs::Answer::Discard(pending) => self.perform(pending),
                dialogs::Answer::SaveThen(pending) => self.save_then(pending),
                dialogs::Answer::Overwrite(path) => self.save_to(self.active, path),
            }
        }

        for command in commands {
            self.run(command);
        }
        self.handle_close(&ctx);
        self.update_title(&ctx);
    }
}
