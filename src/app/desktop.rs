//! Enregistrer l'AppImage dans le bureau (Ctrl+H i) : lanceur du menu,
//! icônes et type des documents `.crac`, dans `$XDG_DATA_HOME`
//! (`~/.local/share`). Ce que fait `packaging/linux/install.sh` pour un
//! programme compilé, sans déplacer l'AppImage.
//!
//! Le lanceur écrit ici porte l'AppImage qu'il lance (`MARK`). Au démarrage,
//! il suit celle-ci si elle a été déplacée, et ses fichiers se mettent à jour
//! avec elle. Un lanceur sans cette marque (`install.sh`, un paquet,
//! l'utilisateur) n'est remplacé qu'après une question.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command as Program, Stdio};
use std::time::SystemTime;

use super::prompt::{Prompt, Question};
use super::{CracotteApp, conf, update};

const LAUNCHER: &str = "applications/cracotte.desktop";
/// Clef du lanceur : l'AppImage qui l'a écrit.
const MARK: &str = "X-Cracotte-AppImage";

/// Les autres fichiers, aux mêmes places qu'avec `install.sh`.
const FILES: &[(&str, &str)] = &[
    (
        "icons/hicolor/scalable/apps/cracotte.svg",
        include_str!("../../assets/icons/app.svg"),
    ),
    (
        "icons/hicolor/scalable/mimetypes/application-x-cracotte.svg",
        include_str!("../../assets/icons/document.svg"),
    ),
    (
        "mime/packages/cracotte.xml",
        include_str!("../../packaging/linux/cracotte-mime.xml"),
    ),
];

/// L'AppImage qui tourne, et où le bureau cherche ses lanceurs.
#[derive(Debug, Clone)]
pub(super) struct Desktop {
    appimage: PathBuf,
    /// `$XDG_DATA_HOME`.
    data: PathBuf,
}

/// Lanceur trouvé dans le menu de l'utilisateur.
#[derive(Debug, PartialEq, Eq)]
enum Launcher {
    Missing,
    /// Écrit par Cracotte, pour cette AppImage.
    Ours(PathBuf),
    /// Écrit par `install.sh` ou par l'utilisateur.
    Foreign,
}

impl Desktop {
    pub(super) fn new(appimage: PathBuf, data: PathBuf) -> Self {
        Self { appimage, data }
    }

    /// `None` si Cracotte ne tourne pas d'une AppImage.
    pub(super) fn current() -> Option<Self> {
        Some(Self::new(update::running_appimage()?, conf::data_home()?))
    }

    fn launcher(&self) -> Launcher {
        let path = self.data.join(LAUNCHER);
        match fs::read(&path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes)
                .lines()
                .find_map(|line| line.strip_prefix(MARK)?.strip_prefix('='))
                .map_or(Launcher::Foreign, |p| Launcher::Ours(p.into())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Launcher::Missing,
            // Illisible : ce n'est pas à nous d'y toucher.
            Err(_) => Launcher::Foreign,
        }
    }

    /// Texte du lanceur : celui de `packaging/linux/cracotte.desktop`, qui
    /// lance l'AppImage par son chemin complet.
    fn entry(&self) -> Result<String, String> {
        // Comme `install.sh` : ces caractères demanderaient un échappement
        // dans Exec=.
        let path = self
            .appimage
            .to_str()
            .filter(|p| !p.contains(['"', '`', '$', '\\', '%']) && !p.contains(char::is_control))
            .ok_or_else(|| {
                format!(
                    "caractère non pris en charge dans {}",
                    self.appimage.display()
                )
            })?;
        let mut entry = String::new();
        for line in include_str!("../../packaging/linux/cracotte.desktop").lines() {
            if line.starts_with('#') {
                continue;
            }
            if line.starts_with("TryExec=") {
                // L'AppImage supprimée, le bureau cache le lanceur.
                entry.push_str(&format!("TryExec={path}"));
            } else if line.starts_with("Exec=") {
                entry.push_str(&format!("Exec=\"{path}\" %F"));
            } else {
                entry.push_str(line);
            }
            entry.push('\n');
        }
        entry.push_str(&format!("{MARK}={path}\n"));
        Ok(entry)
    }

    /// Écrit ce qui manque ou a changé.
    fn install(&self) -> Result<(), String> {
        let entry = self.entry()?;
        let mut changed = false;
        // Le lanceur en dernier : il ne s'affiche qu'avec son icône.
        for (name, text) in FILES.iter().copied().chain([(LAUNCHER, entry.as_str())]) {
            let path = self.data.join(name);
            if fs::read(&path).is_ok_and(|old| old == text.as_bytes()) {
                continue;
            }
            conf::write_config(&path, text)
                .map_err(|e| format!("{} ne peut pas être écrit ({e})", path.display()))?;
            changed = true;
        }
        if changed {
            self.refresh_caches();
        }
        Ok(())
    }

    fn uninstall(&self) -> Result<(), String> {
        for name in FILES.iter().map(|(name, _)| *name).chain([LAUNCHER]) {
            let path = self.data.join(name);
            match fs::remove_file(&path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => {
                    return Err(format!("{} ne peut pas être retiré ({e})", path.display()));
                }
                _ => {}
            }
        }
        self.refresh_caches();
        Ok(())
    }

    /// Au démarrage : le lanceur de cette AppImage est tenu à jour, et celui
    /// d'une AppImage disparue (déplacée, renommée) suit celle-ci. Celui
    /// d'une autre AppImage qui existe toujours reste à elle.
    fn keep_up(&self) -> Result<(), String> {
        match self.launcher() {
            Launcher::Ours(path) if path == self.appimage || !path.exists() => self.install(),
            _ => Ok(()),
        }
    }

    /// Prévient le bureau, dans un fil, comme `install.sh` ; sans ces outils,
    /// il verra les changements plus tard.
    fn refresh_caches(&self) {
        // Les essais ne lancent aucun programme.
        if cfg!(test) {
            return;
        }
        let data = self.data.clone();
        std::thread::spawn(move || {
            run("update-mime-database", &[], &data.join("mime"));
            run(
                "update-desktop-database",
                &["-q"],
                &data.join("applications"),
            );
            // Un cache d'icônes existant masque celles qu'il ne connaît pas.
            let icons = data.join("icons/hicolor");
            if icons.join("icon-theme.cache").exists() || icons.join("index.theme").exists() {
                run("gtk-update-icon-cache", &["-q", "-f", "-t"], &icons);
                // GTK juge le cache d'après la date du dossier.
                let _ = fs::File::open(&icons).and_then(|d| d.set_modified(SystemTime::now()));
            }
        });
    }
}

fn run(program: &str, args: &[&str], dir: &Path) {
    let _ = Program::new(program)
        .args(args)
        .arg(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

impl CracotteApp {
    /// Au démarrage : tient le lanceur à jour ou, tant qu'on n'a pas répondu,
    /// propose de l'ajouter. Seulement sur la page d'accueil : dans un
    /// document, la frappe passerait pour une réponse.
    pub(super) fn check_desktop(&mut self) {
        let Some(desktop) = &self.desktop else {
            return;
        };
        if let Err(e) = desktop.keep_up() {
            self.message = format!("Le lanceur du menu n'a pas été mis à jour : {e}.");
            return;
        }
        let launcher = desktop.launcher();
        if self.settings.offer_launcher
            && self.welcome
            && self.prompt.is_none()
            && !matches!(launcher, Launcher::Ours(_))
            && desktop.entry().is_ok()
        {
            let replace = launcher == Launcher::Foreign;
            self.start_prompt(Prompt::Ask(Question::AddLauncher { replace }));
        }
    }

    /// Ctrl+H i : ajouter Cracotte au menu du bureau, ou l'en retirer.
    pub(super) fn ask_desktop(&mut self) {
        let Some(desktop) = &self.desktop else {
            self.message =
                "Seule l'AppImage s'ajoute au menu ; sinon, packaging/linux/install.sh.".to_owned();
            return;
        };
        let question = match desktop.launcher() {
            Launcher::Ours(path) if path == desktop.appimage => Question::RemoveLauncher,
            Launcher::Missing => Question::AddLauncher { replace: false },
            _ => Question::AddLauncher { replace: true },
        };
        self.start_prompt(Prompt::Ask(question));
    }

    pub(super) fn add_launcher(&mut self) {
        self.change_desktop(Desktop::install, "Cracotte est dans le menu du bureau.");
    }

    pub(super) fn remove_launcher(&mut self) {
        self.change_desktop(
            Desktop::uninstall,
            "Cracotte n'est plus dans le menu du bureau.",
        );
    }

    fn change_desktop(&mut self, change: fn(&Desktop) -> Result<(), String>, done: &str) {
        let Some(desktop) = &self.desktop else {
            return;
        };
        match change(desktop) {
            Ok(()) => {
                self.message = done.to_owned();
                self.stop_offering_launcher();
            }
            Err(e) => self.message = format!("Le menu du bureau n'a pas changé : {e}."),
        }
    }

    /// Réponse donnée : la question ne se pose plus d'elle-même.
    pub(super) fn stop_offering_launcher(&mut self) {
        if self.settings.offer_launcher {
            self.settings.offer_launcher = false;
            self.save_settings();
        }
    }
}
