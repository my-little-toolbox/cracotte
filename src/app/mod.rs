//! Application de bureau. Dans le cadre de fenêtre de CDE
//! (`window_frame`), de haut en bas : menus, document courant édité
//! en WYSIWYG et sa ligne de mode, buffer du bas (`Pane` : aide, liste des
//! documents ouverts, choix d'un fichier à ouvrir ou enregistrer, agenda ou
//! formulaire d'une instruction, actions trouvées par Ctrl+Espace, ou plan
//! du document ;
//! redimensionnable, fermable) et sa ligne
//! de mode, barre d'état (buffer de raccourcis, messages, saisies). Pas
//! d'onglets : on change de document par Ctrl+F → / ← (en anneau) ou par
//! la liste (Ctrl+F l).
//!
//! Ici : l'état (`CracotteApp`), le buffer du bas (`Pane`) et l'image
//! (`eframe::App`). Les méthodes de `CracotteApp` sont réparties par sujet :
//! `command` (exécution des commandes), `input` (clavier lu avant egui),
//! `layout` (mise en page), `focus` (zone qui a le clavier), `session`
//! (ouvrir, enregistrer, fermer, quitter), `prompts` (saisies sur le
//! document), `directives` (formulaire d'une instruction),
//! `context_menu` et `context_actions` (clic droit), `agenda_actions` (agenda), `images` (images du document), `publish`,
//! `pdf` et `deploy` (exports et mise en ligne, dans leur fil : `job`),
//! `navigation`
//! (plan du document, d'un titre à l'autre), `themes` (préférences et
//! thème), `update` (mise à jour du programme) et `desktop` (lanceur du menu
//! du bureau).

mod actions;
mod agenda;
mod agenda_actions;
mod bevel;
mod buffer_list;
mod buffers;
mod cde;
mod code;
mod command;
mod conf;
mod context_actions;
mod context_menu;
mod crypt;
mod deploy;
mod desktop;
mod directives;
mod file_browser;
mod files;
mod focus;
mod form;
mod help;
mod images;
mod input;
mod job;
mod keymap;
mod layout;
mod links;
mod list;
mod manual;
mod menu;
mod mode_line;
mod navigation;
mod outline;
mod pdf;
mod preferences;
mod prompt;
mod prompts;
mod publish;
mod recent;
mod reminders;
mod scrollbar;
mod session;
mod table;
#[cfg(test)]
mod tests;
mod themes;
mod update;
mod version;
mod welcome;
mod window_frame;

pub use command::{Command, Scroll};
pub use deploy::deploy_from_terminal;

use std::path::PathBuf;

use cracotte::document::{BlockId, Kind};
use cracotte::editor::{self, EditorState};
use cracotte::fold::Folds;
use cracotte::ops::Op;
use cracotte::theme::{DocTheme, Theme};
use cracotte::{Document, style};
use eframe::egui::{self, CentralPanel, Frame, Panel, ScrollArea, ViewportCommand};
pub use preferences::current_theme;
pub use update::{clean_updates, restart_if_asked};
pub use version::text as version_text;

use actions::ActionPane;
use agenda::{AgendaPane, Span, View};
use buffers::{Buffer, BufferId};
use file_browser::{Choice, FileBrowser, Purpose};
use form::FormPane;
use help::HelpPane;
use outline::OutlinePane;
use prompt::{
    ActionPrompt, AgendaPrompt, AgendaQuery, Answer, CodePrompt, DatePrompt, DateTarget,
    DirectivePrompt, FileNamePrompt, LinkPrompt, OutlinePrompt, PasswordPrompt, Prompt, Question,
    SearchPrompt, Secret, TagPrompt,
};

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
    /// À copier dans le presse-papiers (somme d'une colonne, Ctrl+L + ;
    /// image, Ctrl+C).
    clipboard: Option<egui::OutputCommand>,
    /// Copier, couper ou coller choisi dans le menu contextuel : la fenêtre
    /// le rend en évènement, comme la touche.
    clipboard_request: Option<context_menu::Clipboard>,
    /// Dernière image copiée dans un document : collée, elle garde son
    /// fichier et sa taille.
    copied_image: Option<images::CopiedImage>,
    /// Menu contextuel ouvert.
    context_menu: Option<context_menu::ContextMenu>,
    /// Barre d'état : dernier message.
    message: String,
    allow_close: bool,
    /// Sortie en cours : documents modifiés qu'on a choisi de ne pas
    /// enregistrer. `None` : on ne quitte pas.
    quitting: Option<Vec<BufferId>>,
    /// La sortie en cours est un redémarrage (mise à jour installée).
    restarting: bool,
    /// Document à fermer une fois enregistré (Ctrl+F f, réponse `e`).
    closing: Option<BufferId>,
    /// Rappels des rendez-vous et bilan des échéances.
    reminders: reminders::Reminders,
    /// Un menu (ou un autre menu surgissant) est ouvert ; le titre du
    /// document avait le clavier juste avant (`None` : aucun menu ouvert).
    menu_open: Option<bool>,
    /// Le titre du document avait le clavier à l'image précédente.
    title_had_focus: bool,
    title: String,
    /// Image collée (Ctrl+V), en attente d'être intégrée au document.
    pasted: Option<std::sync::Arc<egui::ColorImage>>,
    /// Documents chiffrés à ouvrir, dont le mot de passe attend son tour :
    /// chemin, texte du fichier.
    locked: Vec<(PathBuf, String)>,
    /// Export en PDF en cours (Ctrl+F p).
    pdf_job: Option<pdf::PdfJob>,
    /// Mise en ligne du site en cours (Ctrl+F m).
    deploy_job: Option<deploy::DeployJob>,
    /// Mise à jour du programme (Ctrl+H m).
    update: update::Update,
    /// L'AppImage et le menu du bureau (Ctrl+H i) ; `None` hors d'une
    /// AppImage.
    desktop: Option<desktop::Desktop>,
    /// Cadre de la fenêtre, dessiné par Cracotte.
    window: window_frame::WindowFrame,
}

/// Ce que l'application lit et écrit en dehors des documents : ses essais
/// lui donnent un dossier à eux, jamais les fichiers de l'utilisateur.
struct Places {
    /// Préférences (`~/.config/cracotte/preferences.conf`).
    settings: Option<PathBuf>,
    recent: recent::Recent,
    /// Dossier de départ du choix d'un fichier.
    start_dir: PathBuf,
    /// Où s'ajoute le lanceur de l'AppImage (`~/.local/share`).
    desktop: Option<desktop::Desktop>,
}

impl CracotteApp {
    pub fn new(cc: &eframe::CreationContext<'_>, paths: Vec<PathBuf>) -> Self {
        let places = Places {
            settings: preferences::default_path(),
            recent: recent::Recent::load(),
            start_dir: start_dir(),
            desktop: desktop::Desktop::current(),
        };
        let mut app = Self::with_places(&cc.egui_ctx, places, paths);
        app.check_desktop();
        if app.settings.check_updates {
            app.check_updates(update::Asked::AtStart);
        }
        app
    }

    fn with_places(ctx: &egui::Context, places: Places, paths: Vec<PathBuf>) -> Self {
        let mut app = Self {
            buffers: Vec::new(),
            active: 0,
            next_buffer_id: 1,
            pane: None,
            pane_focus: false,
            menu_open: None,
            title_had_focus: false,
            pane_scroll: None,
            list_follow: false,
            pane_metrics: (0.0, 0.0, 0.0),
            pane_rect: None,
            logo: None,
            welcome: paths.is_empty(),
            recent: places.recent,
            grip_rect: None,
            settings: preferences::Settings::default(),
            settings_path: places.settings,
            prompt: None,
            start_dir: places.start_dir,
            chords: keymap::Chords::default(),
            queued: Vec::new(),
            clipboard: None,
            clipboard_request: None,
            copied_image: None,
            context_menu: None,
            message: String::new(),
            allow_close: false,
            quitting: None,
            restarting: false,
            closing: None,
            reminders: reminders::Reminders::default(),
            title: String::new(),
            pasted: None,
            locked: Vec::new(),
            pdf_job: None,
            deploy_job: None,
            update: update::Update::default(),
            desktop: places.desktop,
            window: window_frame::WindowFrame::default(),
        };
        app.load_settings();
        cde::apply(ctx, app.settings.theme);
        app.add_buffer(None, Document::default(), None);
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

    /// Rang du document `id` ; `None` s'il est fermé.
    fn position_of(&self, id: BufferId) -> Option<usize> {
        self.buffers.iter().position(|b| b.id == id)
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

    /// Ouvre une saisie dans la barre d'état : elle prend le clavier, le
    /// message en cours s'efface.
    fn start_prompt(&mut self, prompt: Prompt) {
        self.prompt = Some(prompt);
        self.pane_focus = false;
        self.message.clear();
    }

    /// Ajoute un document ouvert et le rend courant.
    /// `disk` : texte du fichier tel qu'il vient d'être lu.
    fn add_buffer(&mut self, path: Option<PathBuf>, doc: Document, disk: Option<String>) {
        let id = self.next_buffer_id;
        self.next_buffer_id += 1;
        self.buffers.push(Buffer::new(id, path, doc, disk));
        self.active = self.buffers.len() - 1;
    }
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
    /// Actions qui correspondent à la recherche (Ctrl+Espace).
    Actions(Box<ActionPane>),
    /// Plan du document (Ctrl+T t).
    Outline(Box<OutlinePane>),
}

impl eframe::App for CracotteApp {
    /// Clavier lu avant egui : voir `read_input` (input.rs).
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.before_frame(ctx, raw_input);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frame(ui);
    }
}

impl CracotteApp {
    fn before_frame(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        cde::apply(ctx, self.settings.theme);
        self.window.release_pointer(ctx, raw_input);
        let typed = |event: &egui::Event| {
            matches!(
                event,
                egui::Event::Text(_) | egui::Event::Key { pressed: true, .. }
            )
        };
        if raw_input.events.iter().any(typed) {
            self.typed_while_checking();
        }
        self.read_input(ctx, raw_input);
    }

    /// Une image : le cadre de la fenêtre et ce qu'il entoure.
    fn frame(&mut self, ui: &mut egui::Ui) {
        let (inside, close) = self.window.show(ui, &self.title);
        if close {
            self.queued.push(Command::Quit);
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(inside), |ui| {
            ui.shrink_clip_rect(inside);
            self.contents(ui);
        });
        self.window.settle_focus(ui.ctx());
    }

    /// Tout ce que le cadre de la fenêtre entoure.
    fn contents(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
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
        self.poll_pdf(&ctx);
        self.poll_deploy(&ctx);
        self.poll_update(&ctx);

        Panel::top("menu_bar")
            .frame(cde::menu_bar_frame(&ctx))
            .show_separator_line(false)
            .show(ui, |ui| {
                menu::show(ui, self, &mut commands);
                cde::bar_bevel(ui);
            });
        let click = Panel::bottom("status_bar")
            .frame(cde::bar(theme.background))
            .show_separator_line(false)
            .show(ui, |ui| match &mut self.prompt {
                Some(prompt) => prompt::show(ui, prompt, &theme),
                None => {
                    mode_line::status(ui, self.chords.pending(), &self.message, &theme);
                    None
                }
            })
            .inner;
        if let Some(click) = click {
            self.open_context_menu(click, context_menu::Zone::Field);
        }
        self.update_search(&ctx);
        self.update_actions();
        self.update_outline();
        if self.pane_focus
            && matches!(
                self.pane,
                Some(Pane::Buffers { .. } | Pane::Files(_) | Pane::Agenda(_) | Pane::Outline(_))
            )
        {
            // La liste a le clavier : aucun champ du document ne le garde.
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
        let window_height = ui.max_rect().height();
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
            .frame(cde::bar(theme.mode_line_colors(document_active).0))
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
                let max = (window_height - 160.0).max(preferences::MIN_PANE_HEIGHT);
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
        self.show_context_menu(&ctx, &mut commands);

        for command in commands {
            self.run(command);
        }
        if let Some(copied) = self.clipboard.take() {
            ctx.send_cmd(copied);
        }
        if let Some(request) = self.clipboard_request.take() {
            ctx.send_viewport_cmd(request.request());
        }
        self.settle_menu_focus(&ctx);
        self.handle_close(&ctx);
        self.update_title(&ctx);
    }
}
