//! Préférences enregistrées dans `$XDG_CONFIG_HOME/cracotte/preferences.conf`
//! (par défaut sous `~/.config`), une ligne `clé=valeur` par réglage.
//!
//! La lecture est tolérante : une ligne inconnue ou invalide est ignorée et le
//! réglage garde sa valeur par défaut.
//!
//! Pour ajouter une préférence : un champ dans `Settings`, une ligne dans
//! `parse` et dans `serialize`, et son titre dans
//! `manual/configuration.crac`.

use std::io;
use std::path::{Path, PathBuf};

use cracotte::theme::Theme;

use super::pdf::Paper;

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Thème, enregistré par son identifiant (`cde/emacs`).
    pub theme: Theme,
    /// Hauteur du buffer du bas, en points (réglée en glissant la ligne de
    /// mode du document).
    pub pane_height: f32,
    /// Fichiers de l'agenda (`agenda=` une ligne par fichier, chemins
    /// absolus), en plus des documents ouverts.
    pub agenda_files: Vec<PathBuf>,
    /// Rappel d'un rendez-vous de la journée, tant de minutes avant son
    /// heure (0 : aucun rappel).
    pub reminder_minutes: u32,
    /// Format du papier de l'export en PDF (Ctrl+F p).
    pub pdf_paper: Paper,
    /// Chercher une nouvelle version de Cracotte à chaque démarrage
    /// (Ctrl+H v) ; sans demande, rien ne part sur le réseau.
    pub check_updates: bool,
    /// Proposer au démarrage d'ajouter l'AppImage au menu du bureau, tant
    /// qu'on n'a pas répondu (Ctrl+H i).
    pub offer_launcher: bool,
}

/// Hauteur la plus petite du buffer du bas.
pub const MIN_PANE_HEIGHT: f32 = 60.0;

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            pane_height: 220.0,
            agenda_files: Vec::new(),
            reminder_minutes: 10,
            pdf_paper: Paper::A4,
            check_updates: false,
            offer_launcher: true,
        }
    }
}

pub fn default_path() -> Option<PathBuf> {
    Some(super::conf::config_dir()?.join("preferences.conf"))
}

/// Sans fichier lisible : réglages par défaut.
pub fn load(path: &Path) -> Settings {
    std::fs::read_to_string(path)
        .map(|text| parse(&text))
        .unwrap_or_default()
}

/// Thème enregistré, pour ce qui se passe de fenêtre (`cracotte --site`).
pub fn current_theme() -> Theme {
    default_path().map(|p| load(&p).theme).unwrap_or_default()
}

pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    super::conf::write_config(path, serialize(settings))
}

fn parse(text: &str) -> Settings {
    let mut s = Settings::default();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "theme" => {
                if let Some(theme) = theme(value) {
                    s.theme = theme;
                }
            }
            "pane_height" => {
                if let Ok(height) = value.parse::<f32>()
                    && height.is_finite()
                {
                    s.pane_height = height.max(MIN_PANE_HEIGHT);
                }
            }
            "agenda" => {
                let path = PathBuf::from(value);
                if path.is_absolute() && !s.agenda_files.contains(&path) {
                    s.agenda_files.push(path);
                }
            }
            "reminder_minutes" => {
                if let Ok(minutes) = value.parse::<u32>() {
                    s.reminder_minutes = minutes.min(24 * 60);
                }
            }
            "pdf_paper" => {
                if let Some(paper) = Paper::parse(value) {
                    s.pdf_paper = paper;
                }
            }
            "check_updates" => s.check_updates = value == "yes",
            "offer_launcher" => s.offer_launcher = value != "no",
            _ => {}
        }
    }
    s
}

/// Thème lu ; `cde` et `emacs` sont ses premiers identifiants.
fn theme(value: &str) -> Option<Theme> {
    match value {
        "cde" => Some(Theme::Classic),
        "emacs" => Some(Theme::Emacs),
        id => Theme::from_id(id),
    }
}

fn serialize(s: &Settings) -> String {
    let mut out = format!(
        "# Préférences de Cracotte\ntheme={}\npane_height={}\nreminder_minutes={}\npdf_paper={}\ncheck_updates={}\noffer_launcher={}\n",
        s.theme.id(),
        s.pane_height.round(),
        s.reminder_minutes,
        s.pdf_paper.id(),
        if s.check_updates { "yes" } else { "no" },
        if s.offer_launcher { "yes" } else { "no" }
    );
    for path in &s.agenda_files {
        // Un saut de ligne ferait une autre ligne : un tel chemin n'est pas
        // gardé.
        if let Some(path) = path.to_str().filter(|p| !p.contains('\n')) {
            out.push_str(&format!("agenda={path}\n"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_reloads() {
        let dir = std::env::temp_dir().join(format!("cracotte-prefs-{}", std::process::id()));
        let path = dir.join("cracotte/preferences.conf");
        assert_eq!(load(&path), Settings::default());
        let settings = Settings {
            theme: Theme::Classic,
            pane_height: 340.0,
            agenda_files: vec!["/home/a/notes.crac".into(), "/home/a/b c.crac".into()],
            reminder_minutes: 0,
            pdf_paper: Paper::Letter,
            check_updates: true,
            offer_launcher: false,
        };
        save(&path, &settings).unwrap();
        assert_eq!(load(&path), settings);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ignores_invalid_lines() {
        let s = parse("# commentaire\ntheme=../fluo\nn'importe quoi\nfutur=1\n");
        assert_eq!(s, Settings::default());
        assert_eq!(parse(" theme = cde/classic ").theme, Theme::Classic);
        assert_eq!(parse("theme=cde").theme, Theme::Classic);
        assert_eq!(parse("theme=cde/solaris").theme, Theme::Solaris);
        // Thèmes retirés : celui par défaut.
        for old in ["egui-light", "egui-dark", "chicago/95", "cde/ocean"] {
            assert_eq!(parse(&format!("theme={old}")).theme, Theme::Emacs);
        }
        assert_eq!(parse("pane_height=5").pane_height, MIN_PANE_HEIGHT);
        assert!(parse("agenda=relatif.crac").agenda_files.is_empty());
        assert_eq!(parse("agenda=/a\nagenda=/a").agenda_files.len(), 1);
        assert_eq!(parse("reminder_minutes=-3").reminder_minutes, 10);
        assert_eq!(parse("pdf_paper=b5").pdf_paper, Paper::A4);
        assert_eq!(parse("pdf_paper=A5").pdf_paper, Paper::A5);
        assert_eq!(
            parse("pane_height=NaN").pane_height,
            Settings::default().pane_height
        );
    }
}
