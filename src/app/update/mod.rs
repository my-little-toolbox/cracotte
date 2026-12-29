//! Mettre Cracotte à jour (Ctrl+H m) : chercher la dernière version publiée
//! sur GitHub (`version`), l'installer à la place de l'AppImage (`install`),
//! puis redémarrer sur les mêmes documents. Compilé ou installé par
//! `install.sh`, Cracotte ne se remplace pas : il montre où est la version.
//!
//! Rien ne part sur le réseau sans demande : la recherche au démarrage
//! (Ctrl+H v) est un réglage, désactivé par défaut.

mod install;

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use super::publish::paragraph;
use super::version::{self, Latest, Newer, Package};
use super::*;

pub use install::clean as clean_updates;
pub(super) use install::running_appimage;

/// Où en est la mise à jour.
#[derive(Default)]
pub(super) enum Update {
    #[default]
    Idle,
    /// Recherche de la dernière version.
    Checking {
        result: Receiver<Result<Latest, String>>,
        asked: Asked,
    },
    /// Téléchargement ; `percent` : ce qui est reçu.
    Installing {
        version: String,
        percent: Arc<AtomicU8>,
        result: Receiver<Result<(), String>>,
    },
    /// La nouvelle version est en place : reste à redémarrer.
    Installed { version: String },
}

/// Qui a demandé la recherche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Asked {
    /// Le démarrage : on ne parle que d'une version plus récente.
    AtStart,
    /// Ctrl+H m, et rien n'a été tapé depuis : la question peut se poser.
    Waiting,
    /// Ctrl+H m, puis la frappe a repris : une question la prendrait pour
    /// une réponse.
    Typing,
}

impl CracotteApp {
    /// Ctrl+H m : chercher une nouvelle version, ou redémarrer sur celle qui
    /// vient d'être installée.
    pub(super) fn update(&mut self) {
        match &self.update {
            Update::Installed { version } => {
                let version = version.clone();
                self.start_prompt(Prompt::Ask(Question::Restart { version }));
            }
            Update::Installing { .. } => {}
            Update::Idle | Update::Checking { .. } => {
                self.message = "Recherche d'une nouvelle version…".to_owned();
                self.check_updates(Asked::Waiting);
            }
        }
    }

    pub(super) fn check_updates(&mut self, asked: Asked) {
        let replaced = install::running_appimage().is_some();
        let result =
            job::start(move || version::latest(|v| replaced.then(|| install::package_name(v))));
        self.update = Update::Checking { result, asked };
    }

    /// Une touche de texte : voir `Asked::Typing`.
    pub(super) fn typed_while_checking(&mut self) {
        if let Update::Checking { asked, .. } = &mut self.update
            && *asked == Asked::Waiting
        {
            *asked = Asked::Typing;
        }
    }

    /// Ctrl+H v : chercher une nouvelle version à chaque démarrage, ou non.
    pub(super) fn toggle_check_updates(&mut self) {
        self.settings.check_updates = !self.settings.check_updates;
        self.message = if self.settings.check_updates {
            "Une nouvelle version sera cherchée sur GitHub à chaque démarrage."
        } else {
            "Pas de recherche de nouvelle version au démarrage."
        }
        .to_owned();
        self.save_settings();
    }

    /// Réponse `i` : le téléchargement commence.
    pub(super) fn start_update(&mut self, version: String, package: Package) {
        let Some(program) = install::running_appimage() else {
            self.message = "Mise à jour impossible : Cracotte ne tourne pas d'une AppImage.".into();
            return;
        };
        let percent = Arc::new(AtomicU8::new(0));
        let shown = percent.clone();
        let result = job::start(move || {
            install::install(&program, &package, |p| shown.store(p, Ordering::Relaxed))
        });
        self.update = Update::Installing {
            version,
            percent,
            result,
        };
    }

    /// À chaque image : la recherche ou le téléchargement est-il fini ?
    pub(super) fn poll_update(&mut self, ctx: &egui::Context) {
        const STOPPED: &str = "la mise à jour s'est arrêtée";
        match &self.update {
            Update::Idle | Update::Installed { .. } => {}
            Update::Checking { result, asked } => {
                let asked = *asked;
                if let Some(result) = job::poll(result, ctx, STOPPED) {
                    self.update = Update::Idle;
                    self.show_latest(result, asked);
                    ctx.request_repaint();
                }
            }
            Update::Installing {
                version,
                percent,
                result,
            } => {
                let version = version.clone();
                match job::poll(result, ctx, STOPPED) {
                    None => {
                        let percent = percent.load(Ordering::Relaxed);
                        self.message =
                            format!("Téléchargement de Cracotte {version} : {percent} %");
                    }
                    Some(Ok(())) => {
                        self.message = format!(
                            "Cracotte {version} est installé : {} pour redémarrer.",
                            keymap::chord_of(&Command::Update)
                        );
                        self.update = Update::Installed { version };
                        ctx.request_repaint();
                    }
                    Some(Err(e)) => {
                        self.message = format!("Mise à jour impossible : {e}.");
                        self.update = Update::Idle;
                        ctx.request_repaint();
                    }
                }
            }
        }
    }

    fn show_latest(&mut self, result: Result<Latest, String>, asked: Asked) {
        let newer = match result {
            Ok(Latest::Newer(newer)) => newer,
            // Au démarrage, personne n'attend de réponse.
            _ if asked == Asked::AtStart => return,
            Ok(Latest::UpToDate) => {
                self.message = format!("Cracotte {} est à jour.", version::text());
                return;
            }
            Ok(Latest::NoRelease) => {
                self.message = "Aucune version de Cracotte n'est encore publiée.".to_owned();
                return;
            }
            Err(e) => {
                self.message = format!("Recherche d'une nouvelle version impossible : {e}.");
                return;
            }
        };
        if asked != Asked::Waiting || self.prompt.is_some() {
            self.message = format!(
                "Cracotte {} est disponible : {} pour l'installer.",
                newer.version,
                keymap::chord_of(&Command::Update)
            );
        } else if newer.package.is_some() {
            self.start_prompt(Prompt::Ask(Question::Update { newer }));
        } else {
            self.message = format!("Cracotte {} est disponible.", newer.version);
            self.show_report("*Mise à jour*", by_hand(&newer));
        }
    }
}

/// Nouvelle version que Cracotte ne peut pas installer lui-même.
fn by_hand(newer: &Newer) -> Document {
    let mut doc = Document::empty();
    doc.title = format!("Cracotte {} est disponible", newer.version);
    paragraph(
        &mut doc,
        format!(
            "Version actuelle : {}. Voir les nouveautés et les fichiers.",
            version::text()
        ),
        Some(("les nouveautés et les fichiers", newer.page.clone())),
    );
    paragraph(
        &mut doc,
        "Cracotte ne remplace que son AppImage. Compilé depuis les sources, il se met à jour par git pull puis packaging/linux/install.sh.".to_owned(),
        None,
    );
    paragraph(
        &mut doc,
        "Aide : mettre Cracotte à jour.".to_owned(),
        Some(("mettre Cracotte à jour", "doc://a-propos".to_owned())),
    );
    doc
}

/// Documents sur lesquels redémarrer, une fois la fenêtre fermée.
static RESTART: Mutex<Option<Vec<PathBuf>>> = Mutex::new(None);

/// Tout est enregistré et la fenêtre va se fermer : redémarrer ensuite.
pub(super) fn restart_at_exit(documents: Vec<PathBuf>) {
    if let Ok(mut restart) = RESTART.lock() {
        *restart = Some(documents);
    }
}

/// Fenêtre fermée : lance la nouvelle version si on l'a demandé.
pub fn restart_if_asked() {
    let documents = RESTART.lock().ok().and_then(|mut r| r.take());
    if let (Some(documents), Some(program)) = (documents, install::running_appimage())
        && let Err(e) = install::restart_command(&program, &documents).spawn()
    {
        eprintln!("cracotte : {} ne démarre pas : {e}", program.display());
    }
}
