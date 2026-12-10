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

use super::pdf::Paper;
use tartan::catalog::is_valid_id;

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Identifiant du thème : `egui-light`, `egui-dark` (intégrés) ou
    /// `famille/variante` d'un thème tartan (`cde/emacs`).
    pub theme: String,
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
}

/// Hauteur la plus petite du buffer du bas.
pub const MIN_PANE_HEIGHT: f32 = 60.0;

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "cde/emacs".to_owned(),
            pane_height: 220.0,
            agenda_files: Vec::new(),
            reminder_minutes: 10,
            pdf_paper: Paper::A4,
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
                if let Some(theme) = theme_id(value) {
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
            _ => {}
        }
    }
    s
}

/// Identifiant de thème lu : `egui-light`, `egui-dark` ou `famille/variante`
/// (tartan). Les identifiants d'avant tartan sont repris.
fn theme_id(value: &str) -> Option<String> {
    match value {
        "emacs" => return Some("cde/emacs".to_owned()),
        "cde" => return Some("cde/classic".to_owned()),
        "egui-light" | "egui-dark" => return Some(value.to_owned()),
        _ => {}
    }
    let (family, variant) = value.split_once('/')?;
    (is_valid_id(family) && is_valid_id(variant)).then(|| value.to_owned())
}

fn serialize(s: &Settings) -> String {
    let mut out = format!(
        "# Préférences de Cracotte\ntheme={}\npane_height={}\nreminder_minutes={}\npdf_paper={}\n",
        s.theme,
        s.pane_height.round(),
        s.reminder_minutes,
        s.pdf_paper.id()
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
            theme: "cde/ocean".to_owned(),
            pane_height: 340.0,
            agenda_files: vec!["/home/a/notes.crac".into(), "/home/a/b c.crac".into()],
            reminder_minutes: 0,
            pdf_paper: Paper::Letter,
        };
        save(&path, &settings).unwrap();
        assert_eq!(load(&path), settings);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn ignores_invalid_lines() {
        let s = parse("# commentaire\ntheme=../fluo\nn'importe quoi\nfutur=1\n");
        assert_eq!(s, Settings::default());
        // Identifiants d'avant tartan.
        assert_eq!(parse(" theme = cde ").theme, "cde/classic");
        assert_eq!(parse("theme=emacs").theme, "cde/emacs");
        assert_eq!(parse("theme=egui-light").theme, "egui-light");
        assert_eq!(parse("theme=chicago/95").theme, "chicago/95");
        assert_eq!(parse("theme=a/b/c").theme, Settings::default().theme);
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
