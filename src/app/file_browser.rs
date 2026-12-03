//! Choix d'un fichier dans le buffer du bas, comme `C-x C-f` et dired dans
//! Emacs, à la place d'une boîte de dialogue : `..` (sauf à la racine),
//! les dossiers, puis les documents `.crac`. Un clic, ou ↑ ↓ puis Entrée,
//! entre dans un dossier ou choisit un document ; Retour arrière remonte.
//! Pour « Enregistrer sous », la ligne « ./ » choisit le dossier affiché,
//! puis le nom se saisit dans la barre d'état.

use std::path::{Path, PathBuf};

use cracotte::style;
use cracotte::theme::DocTheme;
use eframe::egui::text::LayoutJob;
use eframe::egui::{FontId, Label, Sense, TextFormat, Ui, vec2};

/// Ce que l'on choisit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Open,
    SaveAs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// `..` : le dossier parent.
    Parent,
    /// `./` : enregistrer dans le dossier affiché (« Enregistrer sous »).
    Here,
    Dir(String),
    File(String),
}

impl Entry {
    fn label(&self) -> String {
        match self {
            Entry::Parent => "../".to_owned(),
            Entry::Here => "./".to_owned(),
            Entry::Dir(name) => format!("{name}/"),
            Entry::File(name) => name.clone(),
        }
    }
}

/// Ce que donne une ligne choisie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// On est entré dans un dossier : rien d'autre à faire.
    Moved,
    /// Document à ouvrir.
    Open(PathBuf),
    /// Saisir le nom du fichier à enregistrer dans ce dossier ; `name` :
    /// nom proposé (document existant choisi).
    Name { dir: PathBuf, name: String },
    /// Dossier illisible : message pour la barre d'état.
    Error(String),
}

pub struct FileBrowser {
    pub purpose: Purpose,
    pub dir: PathBuf,
    pub entries: Vec<Entry>,
    pub selected: usize,
}

impl FileBrowser {
    /// Ouvre `dir` ; s'il est illisible, le dossier personnel, puis la
    /// racine.
    pub fn new(purpose: Purpose, dir: PathBuf) -> Self {
        let mut browser = Self {
            purpose,
            dir: PathBuf::from("/"),
            entries: Vec::new(),
            selected: 0,
        };
        let fallbacks = [Some(dir), home(), Some(PathBuf::from("/"))];
        for dir in fallbacks.into_iter().flatten() {
            if browser.enter(dir, None).is_ok() {
                break;
            }
        }
        browser
    }

    /// Nom affiché dans la ligne de mode.
    pub fn name(&self) -> &'static str {
        match self.purpose {
            Purpose::Open => "*Ouvrir*",
            Purpose::SaveAs => "*Enregistrer*",
        }
    }

    /// Lit `dir` ; `from` : nom du dossier d'où l'on remonte, choisi dans la
    /// liste. Le dossier affiché ne change pas s'il est illisible.
    fn enter(&mut self, dir: PathBuf, from: Option<&str>) -> std::io::Result<()> {
        let dir = std::fs::canonicalize(&dir)?;
        let entries = list(&dir, self.purpose)?;
        self.selected = from
            .and_then(|from| {
                entries
                    .iter()
                    .position(|e| *e == Entry::Dir(from.to_owned()))
            })
            .unwrap_or(0);
        self.entries = entries;
        self.dir = dir;
        Ok(())
    }

    /// ↑ (`-1`) ou ↓ (`1`).
    pub fn move_by(&mut self, delta: i32) {
        let last = self.entries.len().saturating_sub(1) as i64;
        self.selected = (self.selected as i64 + i64::from(delta)).clamp(0, last) as usize;
    }

    /// Retour arrière : le dossier parent.
    pub fn up(&mut self) -> Choice {
        let Some(parent) = self.dir.parent().map(Path::to_path_buf) else {
            return Choice::Moved;
        };
        let from = self
            .dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned());
        self.go(parent, from.as_deref())
    }

    fn go(&mut self, dir: PathBuf, from: Option<&str>) -> Choice {
        match self.enter(dir.clone(), from) {
            Ok(()) => Choice::Moved,
            Err(e) => Choice::Error(format!("{} : {e}", dir.display())),
        }
    }

    /// Entrée sur la ligne choisie.
    pub fn activate(&mut self) -> Option<Choice> {
        let entry = self.entries.get(self.selected)?.clone();
        Some(match entry {
            Entry::Parent => self.up(),
            Entry::Dir(name) => self.go(self.dir.join(name), None),
            Entry::Here => Choice::Name {
                dir: self.dir.clone(),
                name: String::new(),
            },
            Entry::File(name) => match self.purpose {
                Purpose::Open => Choice::Open(self.dir.join(name)),
                Purpose::SaveAs => Choice::Name {
                    dir: self.dir.clone(),
                    name,
                },
            },
        })
    }
}

/// Dossier personnel (`$HOME`).
pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

/// Lignes d'un dossier : `..` (sauf à la racine), `./` pour enregistrer,
/// les dossiers, puis les documents `.crac`, chacun par ordre alphabétique.
/// Les fichiers cachés (`.nom`) n'apparaissent pas.
fn list(dir: &Path, purpose: Purpose) -> std::io::Result<Vec<Entry>> {
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    for item in std::fs::read_dir(dir)? {
        let Ok(item) = item else { continue };
        let name = item.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        // Un lien symbolique compte pour ce qu'il désigne.
        let path = item.path();
        if path.is_dir() {
            dirs.push(name);
        } else if path.extension().is_some_and(|e| e == cracotte::EXTENSION) && path.is_file() {
            files.push(name);
        }
    }
    let order = |a: &String, b: &String| a.to_lowercase().cmp(&b.to_lowercase()).then(a.cmp(b));
    dirs.sort_by(order);
    files.sort_by(order);
    let mut entries = Vec::new();
    if dir.parent().is_some() {
        entries.push(Entry::Parent);
    }
    if purpose == Purpose::SaveAs {
        entries.push(Entry::Here);
    }
    entries.extend(dirs.into_iter().map(Entry::Dir));
    entries.extend(files.into_iter().map(Entry::File));
    Ok(entries)
}

/// Chemin du fichier à enregistrer : `name` dans `dir`, extension `.crac`
/// ajoutée s'il n'en a pas. `None` pour un nom vide ou un dossier.
pub fn save_path(dir: &Path, name: &str) -> Option<PathBuf> {
    let name = name.trim();
    if name.is_empty() || name.ends_with('/') {
        return None;
    }
    let mut path = match (name.strip_prefix("~/"), home()) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => dir.join(name),
    };
    if path.extension().is_none() {
        path.set_extension(cracotte::EXTENSION);
    }
    Some(path)
}

/// Dessine la liste ; renvoie l'indice de la ligne cliquée. `follow` :
/// faire défiler jusqu'à la ligne choisie.
pub fn show(ui: &mut Ui, browser: &FileBrowser, follow: bool, theme: &DocTheme) -> Option<usize> {
    let heading = match browser.purpose {
        Purpose::Open => "Ouvrir un document",
        Purpose::SaveAs => "Enregistrer dans…",
    };
    ui.add(Label::new(LayoutJob::simple_singleline(
        heading.to_owned(),
        style::title_font(),
        theme.title,
    )));
    ui.add(Label::new(LayoutJob::simple_singleline(
        browser.dir.display().to_string(),
        FontId::proportional(style::TEXT_SIZE * 0.85),
        theme.done_text,
    )));
    ui.add_space(style::TEXT_SIZE * 0.6);

    let mut clicked = None;
    let font = FontId::proportional(style::TEXT_SIZE);
    for (index, entry) in browser.entries.iter().enumerate() {
        let mut job = LayoutJob::default();
        let color = match entry {
            Entry::File(_) => theme.text,
            _ => theme.level(1),
        };
        job.append(&entry.label(), 0.0, TextFormat::simple(font.clone(), color));
        let note = match entry {
            Entry::Parent => Some("dossier parent"),
            Entry::Here => Some("enregistrer dans ce dossier"),
            _ => None,
        };
        if let Some(note) = note {
            job.append(
                note,
                style::TEXT_SIZE * 1.5,
                TextFormat::simple(
                    FontId::proportional(style::TEXT_SIZE * 0.85),
                    theme.done_text,
                ),
            );
        }
        let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
        let height = galley.size().y + 6.0;
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
        if index == browser.selected {
            ui.painter().rect_filled(rect, 0.0, theme.selection);
            if follow {
                ui.scroll_to_rect(rect, None);
            }
        } else if response.hovered() {
            ui.painter()
                .rect_filled(rect, 0.0, theme.selection.gamma_multiply(0.35));
        }
        ui.painter()
            .galley(rect.left_top() + vec2(4.0, 3.0), galley, theme.text);
        if response.clicked() {
            clicked = Some(index);
        }
    }
    if browser
        .entries
        .iter()
        .all(|e| matches!(e, Entry::Parent | Entry::Here))
    {
        ui.add_space(style::TEXT_SIZE * 0.4);
        ui.label(
            eframe::egui::RichText::new("Ni dossier ni document .crac ici.").color(theme.done_text),
        );
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("cracotte-browser-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parent_first_then_folders_then_documents() {
        let dir = scratch("list");
        fs::create_dir(dir.join("zeta")).unwrap();
        fs::create_dir(dir.join("Alpha")).unwrap();
        fs::create_dir(dir.join(".cache")).unwrap();
        for file in ["b.crac", "A.crac", "notes.txt", ".cache.crac"] {
            fs::write(dir.join(file), "").unwrap();
        }
        let open = list(&dir, Purpose::Open).unwrap();
        assert_eq!(
            open,
            [
                Entry::Parent,
                Entry::Dir("Alpha".into()),
                Entry::Dir("zeta".into()),
                Entry::File("A.crac".into()),
                Entry::File("b.crac".into()),
            ]
        );
        let save = list(&dir, Purpose::SaveAs).unwrap();
        assert_eq!(&save[..2], [Entry::Parent, Entry::Here]);
        assert!(
            !list(Path::new("/"), Purpose::Open)
                .unwrap()
                .contains(&Entry::Parent)
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn folders_are_entered_and_left() {
        let dir = scratch("walk");
        fs::create_dir(dir.join("sous")).unwrap();
        fs::write(dir.join("sous/n.crac"), "").unwrap();
        let mut browser = FileBrowser::new(Purpose::Open, dir.clone());
        let dir = fs::canonicalize(&dir).unwrap();
        browser.selected = 1;
        assert_eq!(browser.activate(), Some(Choice::Moved));
        assert_eq!(browser.dir, dir.join("sous"));
        browser.selected = 1;
        assert_eq!(
            browser.activate(),
            Some(Choice::Open(dir.join("sous/n.crac")))
        );
        // En remontant, le dossier quitté est la ligne choisie.
        browser.selected = 0;
        assert_eq!(browser.activate(), Some(Choice::Moved));
        assert_eq!(browser.dir, dir);
        assert_eq!(browser.entries[browser.selected], Entry::Dir("sous".into()));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn saving_asks_for_a_name_in_the_chosen_folder() {
        let dir = scratch("save");
        fs::write(dir.join("old.crac"), "").unwrap();
        let mut browser = FileBrowser::new(Purpose::SaveAs, dir.clone());
        let dir = fs::canonicalize(&dir).unwrap();
        browser.selected = 1;
        assert_eq!(
            browser.activate(),
            Some(Choice::Name {
                dir: dir.clone(),
                name: String::new()
            })
        );
        browser.selected = 2;
        assert_eq!(
            browser.activate(),
            Some(Choice::Name {
                dir: dir.clone(),
                name: "old.crac".into()
            })
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn save_path_adds_the_extension_only_when_missing() {
        let dir = Path::new("/tmp");
        assert_eq!(
            save_path(dir, " notes "),
            Some(PathBuf::from("/tmp/notes.crac"))
        );
        assert_eq!(
            save_path(dir, "notes.txt"),
            Some(PathBuf::from("/tmp/notes.txt"))
        );
        assert_eq!(save_path(dir, "/srv/a"), Some(PathBuf::from("/srv/a.crac")));
        assert_eq!(save_path(dir, ""), None);
        assert_eq!(save_path(dir, "sous/"), None);
    }
}
