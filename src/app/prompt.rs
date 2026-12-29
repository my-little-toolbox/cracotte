//! Saisie dans la barre d'état, comme le minibuffer d'Emacs : l'invite et
//! la frappe s'affichent à la place des messages. Sert à créer et modifier
//! un lien (Ctrl+N n, Ctrl+N e) : d'abord son texte, puis sa cible ; s'il y
//! avait une sélection, son texte est déjà connu et l'on passe à la cible.
//! Sert aussi au nom du fichier à enregistrer, une fois son dossier choisi
//! dans le buffer du bas (Ctrl+F a), et aux étiquettes à poser sur un titre
//! (Ctrl+G n), et aux dates (Ctrl+J ., Ctrl+J p…), la date comprise
//! s'affichant à mesure de la frappe. Entrée valide une étape, Échap
//! abandonne. Pose aussi les questions auxquelles on répond d'une lettre
//! (`Question` : enregistrer avant de quitter ou de fermer, remplacer un
//! fichier, étiquette ou date à retirer), lettre en évidence entre
//! crochets ; Échap y renonce. Sert enfin à la recherche dans le document
//! (Ctrl+D f) : le nombre d'occurrences suit la frappe, ↑ et ↓ passent de
//! l'une à l'autre, Entrée y laisse le curseur ; et aux recherches de
//! l'agenda, par étiquettes (Ctrl+R g) ou par mots (Ctrl+R r) ; à la
//! recherche d'actions (Ctrl+Espace, `ActionPrompt`). Et au mot
//! de passe d'un document chiffré (`PasswordPrompt`), à son ouverture ou
//! pour le chiffrer (Ctrl+F c) : la frappe est masquée.

use std::path::PathBuf;

use cracotte::context::{self, ContextClick, Target};
use cracotte::date::{self, Date, Timestamp};
use cracotte::document::{BlockId, Plan};
use cracotte::site::Deployment;
use cracotte::table::Sort;
use cracotte::theme::DocTheme;
use eframe::egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use eframe::egui::text_edit::TextEditState;
use eframe::egui::{Align2, Frame, Id, Label, Margin, RichText, TextEdit, Ui};
use zeroize::Zeroizing;

use super::buffers::BufferId;
use super::mode_line;
use super::table::TablePrompt;
use super::version::Newer;

/// Ce que l'on saisit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Text,
    Target,
}

/// Saisie d'un lien en cours, sur les caractères `range` d'un bloc (vide :
/// au curseur).
#[derive(Debug, Clone)]
pub struct LinkPrompt {
    pub buffer: BufferId,
    pub block: BlockId,
    pub range: (usize, usize),
    pub step: Step,
    /// Texte du lien, une fois saisi.
    pub text: String,
    /// Cible proposée à l'étape suivante (celle du lien modifié).
    pub target: String,
    /// Frappe en cours.
    pub input: String,
    /// Raccourci qui a lancé la saisie, rappelé dans le buffer de raccourcis.
    pub chord: String,
    /// Le champ doit prendre le clavier (début de chaque étape).
    focus: bool,
}

impl LinkPrompt {
    /// `text` : texte connu (sélection : on passe directement à la cible ;
    /// lien modifié : proposé à la saisie). `target` : cible proposée.
    pub fn new(
        (buffer, block): (BufferId, BlockId),
        range: (usize, usize),
        text: Option<String>,
        target: String,
        chord: String,
        skip_text: bool,
    ) -> Self {
        let text = text.unwrap_or_default();
        let (step, input) = if skip_text {
            (Step::Target, target.clone())
        } else {
            (Step::Text, text.clone())
        };
        Self {
            buffer,
            block,
            range,
            step,
            text,
            target,
            input,
            chord,
            focus: true,
        }
    }

    /// Entrée : passe à l'étape suivante. Vrai quand la saisie est finie.
    pub fn submit(&mut self) -> bool {
        match self.step {
            Step::Text => {
                self.text = std::mem::take(&mut self.input);
                self.input = self.target.clone();
                self.step = Step::Target;
                self.focus = true;
                false
            }
            Step::Target => {
                self.target = std::mem::take(&mut self.input).trim().to_owned();
                // Sans texte saisi, le lien montre sa cible.
                if self.text.trim().is_empty() {
                    self.text = self.target.clone();
                }
                true
            }
        }
    }

    fn label(&self) -> &'static str {
        match self.step {
            Step::Text => "Texte du lien : ",
            Step::Target => "Lien (file://, http(s)://, crac://, doc://) : ",
        }
    }
}

/// Nom du fichier à enregistrer dans `dir`.
#[derive(Debug, Clone)]
pub struct FileNamePrompt {
    /// Document à enregistrer.
    pub buffer: BufferId,
    pub dir: PathBuf,
    pub input: String,
    pub chord: String,
    focus: bool,
}

impl FileNamePrompt {
    pub fn new(buffer: BufferId, dir: PathBuf, name: String, chord: String) -> Self {
        Self {
            buffer,
            dir,
            input: name,
            chord,
            focus: true,
        }
    }
}

/// Étiquettes à ajouter au titre `block` (Ctrl+G n).
#[derive(Debug, Clone)]
pub struct TagPrompt {
    pub buffer: BufferId,
    pub block: BlockId,
    pub input: String,
    pub chord: String,
    focus: bool,
}

impl TagPrompt {
    pub fn new((buffer, block): (BufferId, BlockId), chord: String) -> Self {
        Self {
            buffer,
            block,
            input: String::new(),
            chord,
            focus: true,
        }
    }
}

/// Instruction du document à ajouter ou changer (Ctrl+D n) : `site.lang fr`.
#[derive(Debug, Clone)]
pub struct DirectivePrompt {
    pub buffer: BufferId,
    pub input: String,
    pub chord: String,
    focus: bool,
}

impl DirectivePrompt {
    pub fn new(buffer: BufferId, chord: String) -> Self {
        Self {
            buffer,
            input: String::new(),
            chord,
            focus: true,
        }
    }
}

/// Langage d'un bloc de code à insérer, ou à changer (Ctrl+O c) : `rust`,
/// `py`… Le premier langage connu qui commence par la frappe est retenu ;
/// un nom inconnu est gardé tel quel (le code reste sans couleurs).
#[derive(Debug, Clone)]
pub struct CodePrompt {
    pub buffer: BufferId,
    pub block: BlockId,
    pub input: String,
    pub chord: String,
    focus: bool,
}

impl CodePrompt {
    /// `current` : langage du bloc de code du curseur (vide sinon).
    pub fn new((buffer, block): (BufferId, BlockId), current: &str, chord: String) -> Self {
        Self {
            buffer,
            block,
            input: current.to_owned(),
            chord,
            focus: true,
        }
    }

    /// Nom du langage retenu (`code::normalize`) ; vide : sans langage.
    pub fn language(&self) -> String {
        let input = self.input.trim();
        if input.is_empty() {
            return String::new();
        }
        match cracotte::code::complete(input).first() {
            Some(language) => language.name.to_owned(),
            None => cracotte::code::normalize(input),
        }
    }

    /// Langage retenu, et les autres qui commencent pareil.
    pub fn preview(&self) -> (String, bool) {
        let input = self.input.trim();
        let found = cracotte::code::complete(input);
        // Les premiers seulement : la barre d'état n'a qu'une ligne.
        let names = |list: &[&cracotte::code::Language]| {
            let mut names: Vec<&str> = list.iter().take(6).map(|l| l.name.as_str()).collect();
            if list.len() > 6 {
                names.push("…");
            }
            names.join(", ")
        };
        if input.is_empty() {
            return (
                format!(
                    "→ sans langage ({} langages : tapez le début d'un nom)",
                    found.len()
                ),
                true,
            );
        }
        match found.split_first() {
            Some((first, [])) => (format!("→ {}", first.label), true),
            Some((first, rest)) => (format!("→ {} (ou {})", first.label, names(rest)), true),
            None => (
                format!("→ « {} » : inconnu, sans couleurs", self.language()),
                false,
            ),
        }
    }
}

/// Ce que l'agenda demande (Ctrl+R g, Ctrl+R r).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgendaQuery {
    /// Étiquettes : `projet+urgent-maison|perso`.
    Tags,
    /// Mots cherchés dans les entrées.
    Search,
}

/// Saisie de l'agenda : étiquettes ou mots à chercher dans ses documents.
#[derive(Debug, Clone)]
pub struct AgendaPrompt {
    pub query: AgendaQuery,
    pub input: String,
    pub chord: String,
    focus: bool,
}

impl AgendaPrompt {
    pub fn new(query: AgendaQuery, input: String, chord: String) -> Self {
        Self {
            query,
            input,
            chord,
            focus: true,
        }
    }

    fn label(&self) -> &'static str {
        match self.query {
            AgendaQuery::Tags => "Étiquettes (a+b-c|d) : ",
            AgendaQuery::Search => "Rechercher les mots : ",
        }
    }

    /// Ce que la recherche par étiquettes comprend, montré à côté du champ.
    fn preview(&self) -> Option<(String, bool)> {
        if self.query != AgendaQuery::Tags {
            return None;
        }
        if self.input.trim().is_empty() {
            return Some((String::new(), true));
        }
        Some(match cracotte::agenda::TagMatch::parse(&self.input) {
            Ok(m) => (format!("→ {}", m.describe()), true),
            Err(bad) if bad.is_empty() => ("étiquette manquante".to_owned(), false),
            Err(bad) => (format!("« {bad} » : pas une étiquette"), false),
        })
    }
}

/// Texte cherché dans le document courant (Ctrl+D f) ; les occurrences
/// sont comptées et mises en évidence à chaque frappe.
#[derive(Debug, Clone)]
pub struct SearchPrompt {
    pub input: String,
    pub chord: String,
    /// Nombre d'occurrences du texte saisi, mis à jour par l'application.
    pub count: usize,
    focus: bool,
}

impl SearchPrompt {
    pub fn new(chord: String) -> Self {
        Self {
            input: String::new(),
            chord,
            count: 0,
            focus: true,
        }
    }

    /// `3 occurrences`, montré après le champ ; faux s'il n'y en a aucune.
    pub fn preview(&self) -> (String, bool) {
        match self.count {
            _ if self.input.is_empty() => (String::new(), true),
            0 => ("aucune occurrence".to_owned(), false),
            1 => ("1 occurrence".to_owned(), true),
            n => (format!("{n} occurrences"), true),
        }
    }
}

/// Recherche d'actions (Ctrl+Espace) : la frappe filtre les actions,
/// montrées dans le buffer du bas.
#[derive(Debug, Clone)]
pub struct ActionPrompt {
    pub input: String,
    pub chord: String,
    focus: bool,
}

impl ActionPrompt {
    pub fn new() -> Self {
        Self {
            input: String::new(),
            chord: "Ctrl+Esp".to_owned(),
            focus: true,
        }
    }
}

/// Plan du document (Ctrl+T t) : la frappe filtre les titres, montrés dans
/// le buffer du bas.
#[derive(Debug, Clone)]
pub struct OutlinePrompt {
    pub input: String,
    pub chord: String,
    /// Ce qu'une touche du plan n'a pas pu faire (déplacer une section…),
    /// montré après le champ : le message de la barre d'état est caché.
    pub note: String,
    focus: bool,
}

impl OutlinePrompt {
    pub fn new(chord: String) -> Self {
        Self {
            input: String::new(),
            chord,
            note: String::new(),
            focus: true,
        }
    }
}

/// Ce que devient la date saisie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateTarget {
    /// Dans le texte, sur les caractères `range` (vide : au curseur ; sinon
    /// la date modifiée).
    Stamp { range: (usize, usize), active: bool },
    /// Date prévue ou échéance du titre.
    Plan(Plan),
}

/// Date saisie dans la barre d'état (Ctrl+J ., Ctrl+J !, Ctrl+J p, Ctrl+J
/// e), pour le bloc `block` (le titre, pour `DateTarget::Plan`).
#[derive(Debug, Clone)]
pub struct DatePrompt {
    pub buffer: BufferId,
    pub block: BlockId,
    pub target: DateTarget,
    pub input: String,
    pub chord: String,
    /// Jour de départ des dates relatives (`demain`, `+3`).
    pub today: Date,
    focus: bool,
}

impl DatePrompt {
    /// `current` : la date modifiée, proposée à la saisie.
    pub fn new(
        (buffer, block): (BufferId, BlockId),
        target: DateTarget,
        current: Option<Timestamp>,
        chord: String,
        today: Date,
    ) -> Self {
        Self {
            buffer,
            block,
            target,
            input: current.map(|t| t.input_text()).unwrap_or_default(),
            chord,
            today,
            focus: true,
        }
    }

    /// La date saisie, ou le premier mot non compris.
    pub fn read(&self) -> Result<Timestamp, String> {
        let time = date::read_input(&self.input, self.today)?;
        Ok(match self.target {
            DateTarget::Stamp { active, .. } => Timestamp { active, ..time },
            DateTarget::Plan(_) => time,
        })
    }

    fn label(&self) -> &'static str {
        match self.target {
            DateTarget::Stamp { active: true, .. } => "Date : ",
            DateTarget::Stamp { active: false, .. } => "Date inactive : ",
            DateTarget::Plan(Plan::Scheduled) => "Prévu le : ",
            DateTarget::Plan(Plan::Deadline) => "Échéance le : ",
        }
    }

    /// Ce que la frappe donne, montré à côté du champ : `→ mar. 8 déc.
    /// 2026`, ou le mot non compris. Vrai si la date est comprise.
    pub fn preview(&self) -> (String, bool) {
        match self.read() {
            Ok(time) => (format!("→ {}", time.display()), true),
            Err(word) => (format!("« {word} » : pas compris"), false),
        }
    }
}

/// À quoi sert le mot de passe saisi.
#[derive(Debug, Clone)]
pub enum Secret {
    /// Ouvrir le document chiffré `path`, dont le fichier contient `sealed`.
    Unlock { path: PathBuf, sealed: String },
    /// Chiffrer le document `buffer` (ou changer son mot de passe) :
    /// saisi deux fois, `first` une fois la première saisie faite.
    Lock {
        buffer: BufferId,
        name: String,
        first: Option<Zeroizing<String>>,
    },
}

/// Mot de passe saisi dans la barre d'état, frappe masquée. La saisie est
/// effacée de la mémoire quand on la lâche.
#[derive(Debug, Clone)]
pub struct PasswordPrompt {
    pub secret: Secret,
    pub input: Zeroizing<String>,
    pub chord: String,
    /// Pourquoi l'on redemande (mot de passe incorrect…), rappelé devant
    /// l'invite : la barre d'état ne montre pas de message pendant la
    /// saisie.
    retry: Option<&'static str>,
    focus: bool,
}

impl PasswordPrompt {
    pub fn new(secret: Secret, chord: String) -> Self {
        Self {
            secret,
            input: Zeroizing::new(String::new()),
            chord,
            retry: None,
            focus: true,
        }
    }

    /// Nouvelle saisie : seconde saisie (`None`), ou saisie refusée, et
    /// pourquoi.
    pub fn restart(&mut self, retry: Option<&'static str>) {
        self.input = Zeroizing::new(String::new());
        self.retry = retry;
        self.focus = true;
    }

    fn label(&self) -> String {
        let label = self.ask();
        match self.retry {
            Some(why) => format!("{why} {label}"),
            None => label,
        }
    }

    fn ask(&self) -> String {
        match &self.secret {
            Secret::Unlock { path, .. } => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                format!("Mot de passe de « {name} » : ")
            }
            Secret::Lock {
                name, first: None, ..
            } => format!("Nouveau mot de passe de « {name} » : "),
            Secret::Lock { first: Some(_), .. } => "Confirmez le mot de passe : ".to_owned(),
        }
    }
}

/// Lettres des étiquettes à retirer, dans l'ordre (`o` reste à « oups »).
const TAG_LETTERS: &str = "123456789abcdefghijklmnpqrstuvwxyz";

/// Réponse d'une lettre à une question de la barre d'état.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Save,
    Discard,
    Replace,
    /// Retirer l'étiquette n° (à partir de 0) de la question.
    Untag(usize),
    /// Retirer la date prévue ou l'échéance.
    Unplan(Plan),
    /// Image choisie : la lier (le fichier reste à côté du document).
    LinkImage,
    /// Image choisie : l'intégrer au document.
    EmbedImage,
    /// Enregistrer le document en clair (déchiffré).
    Decrypt,
    /// Mettre le site en ligne.
    Deploy,
    /// Trier les rangées d'un tableau ainsi (`true` : à l'envers).
    Sort(cracotte::table::Sort, bool),
    /// Installer la nouvelle version de Cracotte.
    Install,
    /// Voir sa page sur GitHub.
    ShowRelease,
    /// Redémarrer sur la version installée.
    Restart,
    /// Ajouter Cracotte au menu du bureau.
    AddLauncher,
    /// L'en retirer.
    RemoveLauncher,
    /// Ne plus poser cette question au démarrage.
    NeverAsk,
    /// « Oups » (ou Échap) : on renonce à ce qui a posé la question.
    Cancel,
}

/// Question à laquelle on répond d'une lettre. Celle qui porte sur un
/// document est posée une fois ce document affiché.
#[derive(Debug, Clone)]
pub enum Question {
    /// En quittant : enregistrer ce document modifié ?
    Quit { buffer: BufferId, name: String },
    /// En fermant ce document modifié (Ctrl+F f).
    Close { buffer: BufferId, name: String },
    /// Enregistrer sous un fichier qui existe déjà.
    Overwrite { buffer: BufferId, path: PathBuf },
    /// Étiquette à retirer du titre `block` (Ctrl+G d).
    Untag {
        buffer: BufferId,
        block: BlockId,
        tags: Vec<String>,
    },
    /// Date à retirer du titre `block` (Ctrl+J r) : celles qu'il a.
    Unplan {
        buffer: BufferId,
        block: BlockId,
        plans: Vec<Plan>,
    },
    /// Image `path` à insérer après le bloc `block` (Ctrl+O i) : la lier
    /// ou l'intégrer ?
    Image {
        buffer: BufferId,
        block: BlockId,
        path: PathBuf,
    },
    /// Retirer le chiffrement du document (Ctrl+F d) ?
    Decrypt { buffer: BufferId, name: String },
    /// Mettre en ligne le site du document courant (Ctrl+F m) ?
    Deploy { deployment: Deployment },
    /// Comment trier les rangées du tableau `block` (Ctrl+L t) ?
    Sort { buffer: BufferId, block: BlockId },
    /// Installer cette nouvelle version de Cracotte (Ctrl+H m) ?
    Update { newer: Newer },
    /// Redémarrer sur la version installée ?
    Restart { version: String },
    /// Ajouter l'AppImage au menu du bureau (Ctrl+H i, ou au premier
    /// démarrage) ? `replace` : un autre lanceur de Cracotte y est.
    AddLauncher { replace: bool },
    /// L'en retirer ?
    RemoveLauncher,
}

/// Lettre, libellé qui commence par elle, réponse.
type Choice = (char, String, Answer);

const SAVE_OR_NOT: &[(char, &str, Answer)] = &[
    ('e', "enregistrer", Answer::Save),
    ('n', "ne pas enregistrer", Answer::Discard),
    ('o', "oups", Answer::Cancel),
];
const LINK_OR_EMBED: &[(char, &str, Answer)] = &[
    ('l', "lier", Answer::LinkImage),
    ('i', "intégrer", Answer::EmbedImage),
    ('o', "oups", Answer::Cancel),
];
const DECRYPT: &[(char, &str, Answer)] = &[
    ('e', "enregistrer en clair", Answer::Decrypt),
    ('o', "oups", Answer::Cancel),
];
const DEPLOY: &[(char, &str, Answer)] = &[
    ('p', "publier", Answer::Deploy),
    ('o', "oups", Answer::Cancel),
];
const SORT: &[(char, &str, Answer)] = &[
    ('a', "alphabétique", Answer::Sort(Sort::Alpha, false)),
    ('z', "z → a", Answer::Sort(Sort::Alpha, true)),
    ('n', "numérique", Answer::Sort(Sort::Numeric, false)),
    ('9', "9 → 1", Answer::Sort(Sort::Numeric, true)),
    ('d', "date", Answer::Sort(Sort::Time, false)),
    ('r', "récentes d'abord", Answer::Sort(Sort::Time, true)),
    ('o', "oups", Answer::Cancel),
];
const UPDATE: &[(char, &str, Answer)] = &[
    ('i', "installer", Answer::Install),
    ('n', "nouveautés", Answer::ShowRelease),
    ('o', "oups", Answer::Cancel),
];
const RESTART: &[(char, &str, Answer)] = &[
    ('r', "redémarrer", Answer::Restart),
    ('p', "plus tard", Answer::Cancel),
];
const ADD_LAUNCHER: &[(char, &str, Answer)] = &[
    ('a', "ajouter", Answer::AddLauncher),
    ('p', "plus tard", Answer::Cancel),
    ('n', "ne plus demander", Answer::NeverAsk),
];
const REPLACE_LAUNCHER: &[(char, &str, Answer)] = &[
    ('r', "remplacer", Answer::AddLauncher),
    ('p', "plus tard", Answer::Cancel),
    ('n', "ne plus demander", Answer::NeverAsk),
];
const REMOVE_LAUNCHER: &[(char, &str, Answer)] = &[
    ('r', "retirer", Answer::RemoveLauncher),
    ('o', "oups", Answer::Cancel),
];
const REPLACE: &[(char, &str, Answer)] = &[
    ('r', "remplacer", Answer::Replace),
    ('o', "oups", Answer::Cancel),
];

impl Question {
    pub fn choices(&self) -> Vec<Choice> {
        let fixed = |choices: &[(char, &str, Answer)]| {
            choices
                .iter()
                .map(|&(c, label, answer)| (c, label.to_owned(), answer))
                .collect()
        };
        match self {
            Question::Quit { .. } | Question::Close { .. } => fixed(SAVE_OR_NOT),
            Question::Overwrite { .. } => fixed(REPLACE),
            Question::Image { .. } => fixed(LINK_OR_EMBED),
            Question::Decrypt { .. } => fixed(DECRYPT),
            Question::Deploy { .. } => fixed(DEPLOY),
            Question::Sort { .. } => fixed(SORT),
            Question::Update { .. } => fixed(UPDATE),
            Question::Restart { .. } => fixed(RESTART),
            Question::AddLauncher { replace: false } => fixed(ADD_LAUNCHER),
            Question::AddLauncher { replace: true } => fixed(REPLACE_LAUNCHER),
            Question::RemoveLauncher => fixed(REMOVE_LAUNCHER),
            // `[1] projet, [2] urgent, [o]ups`.
            Question::Untag { tags, .. } => {
                let mut choices: Vec<Choice> = tags
                    .iter()
                    .zip(TAG_LETTERS.chars())
                    .enumerate()
                    .map(|(i, (tag, c))| (c, format!("{c} {tag}"), Answer::Untag(i)))
                    .collect();
                choices.extend(fixed(&REPLACE[1..]));
                choices
            }
            // `[p]révue, [é]chéance, [o]ups`.
            Question::Unplan { plans, .. } => {
                let mut choices: Vec<Choice> = plans
                    .iter()
                    .map(|&plan| match plan {
                        Plan::Scheduled => ('p', "prévue".to_owned(), Answer::Unplan(plan)),
                        Plan::Deadline => ('é', "échéance".to_owned(), Answer::Unplan(plan)),
                    })
                    .collect();
                choices.extend(fixed(&REPLACE[1..]));
                choices
            }
        }
    }

    /// Lettre tapée (majuscule ou minuscule, accent facultatif : `e` vaut
    /// `é`) : la réponse qu'elle donne.
    pub fn answer(&self, text: &str) -> Option<Answer> {
        let mut chars = text.chars().flat_map(char::to_lowercase);
        let (Some(c), None) = (chars.next(), chars.next()) else {
            return None;
        };
        let choices = self.choices();
        let find = |c: char| choices.iter().find(|(letter, _, _)| *letter == c);
        find(c)
            .or_else(|| find(without_accent(c)))
            .or_else(|| {
                choices
                    .iter()
                    .find(|(letter, _, _)| without_accent(*letter) == c)
            })
            .map(|&(_, _, answer)| answer)
    }

    fn text(&self) -> String {
        match self {
            Question::Quit { name, .. } => {
                format!("« {name} » a été modifié. L'enregistrer avant de quitter ? ")
            }
            Question::Close { name, .. } => {
                format!("« {name} » a été modifié. L'enregistrer avant de le fermer ? ")
            }
            Question::Overwrite { path, .. } => {
                format!("{} existe déjà. Le remplacer ? ", path.display())
            }
            Question::Untag { .. } => "Retirer quelle étiquette ? ".to_owned(),
            Question::Unplan { .. } => "Retirer quelle date ? ".to_owned(),
            Question::Image { path, .. } => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                format!("Image « {name} » : la lier (fichier à côté) ou l'intégrer au document ? ")
            }
            Question::Decrypt { name, .. } => {
                format!("Enregistrer « {name} » sans chiffrement, lisible par tous ? ")
            }
            Question::Deploy { deployment, .. } => format!(
                "Mettre le site en ligne sur {}, branche {} ? ",
                deployment.remote,
                super::deploy::BRANCH
            ),
            Question::Sort { .. } => "Trier sur cette colonne : ".to_owned(),
            Question::Update { newer } => {
                format!("Cracotte {} est disponible. L'installer ? ", newer.version)
            }
            Question::Restart { version } => {
                format!("Cracotte {version} est installé. Redémarrer maintenant ? ")
            }
            Question::AddLauncher { replace: false } => {
                "Ajouter Cracotte au menu du bureau ? ".to_owned()
            }
            Question::AddLauncher { replace: true } => {
                "Le menu du bureau a déjà un lanceur de Cracotte. Le remplacer ? ".to_owned()
            }
            Question::RemoveLauncher => "Retirer Cracotte du menu du bureau ? ".to_owned(),
        }
    }

    /// Les réponses, lettre en évidence entre crochets :
    /// `([e]nregistrer, [n]e pas enregistrer, [o]ups)`. Morceaux de texte,
    /// vrai pour une lettre.
    fn choice_parts(&self) -> Vec<(String, bool)> {
        let mut parts = vec![("(".to_owned(), false)];
        for (i, (letter, label, _)) in self.choices().iter().enumerate() {
            if i > 0 {
                parts.push((", ".to_owned(), false));
            }
            parts.push((format!("[{letter}]"), true));
            parts.push((label[letter.len_utf8()..].to_owned(), false));
        }
        parts.push((")".to_owned(), false));
        parts
    }
}

fn without_accent(c: char) -> char {
    match c {
        'é' | 'è' | 'ê' => 'e',
        'à' => 'a',
        c => c,
    }
}

/// Saisie en cours dans la barre d'état.
#[derive(Debug, Clone)]
pub enum Prompt {
    Link(LinkPrompt),
    FileName(FileNamePrompt),
    Tag(TagPrompt),
    Directive(DirectivePrompt),
    Code(CodePrompt),
    Table(TablePrompt),
    Date(DatePrompt),
    Agenda(AgendaPrompt),
    Search(SearchPrompt),
    Password(PasswordPrompt),
    Action(ActionPrompt),
    Outline(OutlinePrompt),
    Ask(Question),
}

impl Prompt {
    /// Raccourci, invite, frappe et demande de clavier ; rien pour une
    /// question à une lettre.
    fn parts(&mut self) -> Option<(&str, String, &mut String, &mut bool)> {
        Some(match self {
            Prompt::Link(p) => (&p.chord, p.label().to_owned(), &mut p.input, &mut p.focus),
            Prompt::FileName(p) => (
                &p.chord,
                format!("Nom du fichier (dans {}/) : ", p.dir.display()).replace("//", "/"),
                &mut p.input,
                &mut p.focus,
            ),
            Prompt::Tag(p) => (
                &p.chord,
                "Étiquettes à ajouter (séparées par des virgules) : ".to_owned(),
                &mut p.input,
                &mut p.focus,
            ),
            Prompt::Directive(p) => (
                &p.chord,
                "Instruction du document (nom.clef valeur) : @".to_owned(),
                &mut p.input,
                &mut p.focus,
            ),
            Prompt::Code(p) => (
                &p.chord,
                "Langage du code : ".to_owned(),
                &mut p.input,
                &mut p.focus,
            ),
            Prompt::Table(p) => (&p.chord, p.label.clone(), &mut p.input, &mut p.focus),
            Prompt::Date(p) => (&p.chord, p.label().to_owned(), &mut p.input, &mut p.focus),
            Prompt::Agenda(p) => (&p.chord, p.label().to_owned(), &mut p.input, &mut p.focus),
            Prompt::Search(p) => (
                &p.chord,
                "Rechercher : ".to_owned(),
                &mut p.input,
                &mut p.focus,
            ),
            Prompt::Password(p) => (&p.chord, p.label(), &mut *p.input, &mut p.focus),
            Prompt::Action(p) => (&p.chord, "Action : ".to_owned(), &mut p.input, &mut p.focus),
            Prompt::Outline(p) => (
                &p.chord,
                "Aller au titre : ".to_owned(),
                &mut p.input,
                &mut p.focus,
            ),
            Prompt::Ask(_) => return None,
        })
    }

    /// Ce que donne la frappe, à montrer après le champ (dates).
    fn preview(&self) -> Option<(String, bool)> {
        match self {
            Prompt::Date(p) => Some(p.preview()),
            Prompt::Code(p) => Some(p.preview()),
            Prompt::Table(p) => Some(p.preview()),
            Prompt::Agenda(p) => p.preview(),
            Prompt::Search(p) => Some(p.preview()),
            Prompt::Outline(p) if !p.note.is_empty() => Some((p.note.clone(), false)),
            _ => None,
        }
    }
}

/// Champ de la saisie (sauf mot de passe).
pub fn field_id() -> Id {
    Id::unique("cracotte-minibuffer")
}

impl Prompt {
    /// Frappe à ajouter à la fin de la saisie quand son champ n'a pas
    /// encore le clavier (il le prend à l'image qui suit son ouverture) :
    /// recherche d'actions et plan, où l'on tape tout de suite.
    pub fn early_input(&mut self) -> Option<&mut String> {
        match self {
            Prompt::Action(p) => Some(&mut p.input),
            Prompt::Outline(p) => Some(&mut p.input),
            _ => None,
        }
    }
}

/// Dessine la saisie dans la barre d'état : le raccourci à gauche (buffer de
/// raccourcis), l'invite, puis le champ (aucun pour une question à une
/// lettre, dont les touches sont lues dans `raw_input_hook`).
pub fn show(ui: &mut Ui, prompt: &mut Prompt, theme: &DocTheme) -> Option<ContextClick> {
    let font = mode_line::font();
    if let Prompt::Ask(question) = prompt {
        let format = |color| TextFormat::simple(font.clone(), color);
        let mut job = LayoutJob::default();
        job.append(&question.text(), 0.0, format(theme.title));
        for (part, letter) in question.choice_parts() {
            job.append(
                &part,
                0.0,
                format(if letter { theme.link } else { theme.text }),
            );
        }
        ui.horizontal(|ui| {
            mode_line::chord_zone(ui, "", false, theme);
            ui.add(Label::new(job));
        });
        return None;
    }
    let preview = prompt.preview();
    let hidden = matches!(prompt, Prompt::Password(_));
    let (chord, label, input, focus) = prompt.parts()?;
    ui.horizontal(|ui| {
        mode_line::chord_zone(ui, chord, false, theme);
        ui.add(Label::new(
            RichText::new(label).font(font.clone()).color(theme.title),
        ));
        ui.visuals_mut().selection.bg_fill = theme.selection;
        // Curseur plein, comme dans le document.
        let cursor = cracotte::style::BlockCursor::before(ui);
        // Avec un aperçu, le champ s'arrête pour lui laisser la place.
        let width = if preview.is_some() {
            ui.fonts_mut(|f| f.glyph_width(&font, '0')) * 28.0
        } else {
            f32::INFINITY
        };
        let id = if hidden {
            Id::unique("cracotte-minibuffer-secret")
        } else {
            field_id()
        };
        if *focus {
            // Saisie qui s'ouvre (déjà remplie, ou par une lettre tapée dans
            // une liste) : le curseur se place à la fin.
            let mut state = TextEditState::load(ui.ctx(), id).unwrap_or_default();
            let end = CCursor::new(input.chars().count());
            state.cursor.set_char_range(Some(CCursorRange::one(end)));
            state.store(ui.ctx(), id);
        }
        let mut output = TextEdit::singleline(input)
            .id(id)
            .password(hidden)
            .frame(Frame::new())
            .margin(Margin::ZERO)
            // Le thème donne au champ une hauteur minimale plus grande que
            // la ligne : le texte se centre, comme l'invite à côté.
            .align(Align2::LEFT_CENTER)
            .font(font.clone())
            .text_color(theme.text)
            .desired_width(width)
            .show(ui);
        cursor.paint(ui, &output, theme.cursor, theme.background);
        if hidden {
            // L'historique d'annulation d'egui garderait le mot de passe.
            let mut state = output.state.clone();
            state.clear_undoer();
            state.store(ui.ctx(), id);
        }
        if let Some((text, understood)) = preview {
            let color = if understood {
                theme.link
            } else {
                theme.todo_keyword
            };
            ui.add(Label::new(RichText::new(text).font(font).color(color)));
        }
        let click = context::field(ui, &mut output, true).map(|click| match click.target {
            // Un mot de passe ne se copie pas.
            Target::Text { .. } if hidden => ContextClick {
                target: Target::Text { selection: None },
                ..click
            },
            _ => click,
        });
        let response = output.response;
        // Le champ garde le clavier tant que la saisie dure.
        if std::mem::take(focus) || !response.has_focus() {
            response.request_focus();
        }
        click
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_letter_answers() {
        let quit = Question::Quit {
            buffer: 1,
            name: "a.crac".into(),
        };
        assert_eq!(quit.answer("e"), Some(Answer::Save));
        assert_eq!(quit.answer("N"), Some(Answer::Discard));
        assert_eq!(quit.answer("o"), Some(Answer::Cancel));
        assert_eq!(quit.answer("r"), None);
        assert_eq!(quit.answer("en"), None);
        let overwrite = Question::Overwrite {
            buffer: 1,
            path: "/tmp/a.crac".into(),
        };
        assert_eq!(overwrite.answer("r"), Some(Answer::Replace));
        assert_eq!(overwrite.answer("e"), None);
        let untag = Question::Untag {
            buffer: 1,
            block: 2,
            tags: vec!["projet".into(), "urgent".into()],
        };
        assert_eq!(untag.answer("2"), Some(Answer::Untag(1)));
        assert_eq!(untag.answer("o"), Some(Answer::Cancel));
        assert_eq!(untag.answer("3"), None);
        let shown: String = untag.choice_parts().into_iter().map(|(t, _)| t).collect();
        assert_eq!(shown, "([1] projet, [2] urgent, [o]ups)");
    }

    /// Même avec beaucoup d'étiquettes, chacune a sa lettre, et `o` reste
    /// à « oups ».
    #[test]
    fn every_tag_gets_its_own_letter() {
        let untag = Question::Untag {
            buffer: 1,
            block: 2,
            tags: (0..TAG_LETTERS.len()).map(|i| format!("t{i}")).collect(),
        };
        let letters: Vec<char> = untag.choices().iter().map(|(c, _, _)| *c).collect();
        let mut unique = letters.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), letters.len());
        assert_eq!(untag.answer("o"), Some(Answer::Cancel));
    }

    #[test]
    fn a_date_to_remove_is_chosen_by_its_letter_with_or_without_accent() {
        let unplan = Question::Unplan {
            buffer: 1,
            block: 2,
            plans: vec![Plan::Scheduled, Plan::Deadline],
        };
        assert_eq!(unplan.answer("p"), Some(Answer::Unplan(Plan::Scheduled)));
        assert_eq!(unplan.answer("é"), Some(Answer::Unplan(Plan::Deadline)));
        assert_eq!(unplan.answer("E"), Some(Answer::Unplan(Plan::Deadline)));
        assert_eq!(unplan.answer("o"), Some(Answer::Cancel));
        let shown: String = unplan.choice_parts().into_iter().map(|(t, _)| t).collect();
        assert_eq!(shown, "([p]révue, [é]chéance, [o]ups)");
        for (letter, label, _) in unplan.choices() {
            assert!(label.starts_with(letter), "{label}");
        }
    }

    #[test]
    fn the_typed_date_is_shown_as_it_is_understood() {
        let today = Date::new(2026, 12, 7).unwrap();
        let mut p = DatePrompt::new(
            (1, 2),
            DateTarget::Stamp {
                range: (0, 0),
                active: false,
            },
            None,
            String::new(),
            today,
        );
        p.input = "demain 10h".into();
        assert_eq!(p.preview(), ("→ mar. 8 déc. 2026 10:00".into(), true));
        assert!(!p.read().unwrap().active);
        p.input = "demain truc".into();
        assert_eq!(p.preview(), ("« truc » : pas compris".into(), false));
        // Une date modifiée est proposée telle quelle.
        let (current, _) = Timestamp::parse("<2026-12-11 Fri +1w>").unwrap();
        let p = DatePrompt::new(
            (1, 2),
            DateTarget::Plan(Plan::Deadline),
            Some(current),
            String::new(),
            today,
        );
        assert_eq!(p.input, "2026-12-11 +1w");
        assert_eq!(p.read(), Ok(current));
    }

    #[test]
    fn every_choice_shows_its_letter_in_brackets() {
        for question in [
            Question::Close {
                buffer: 1,
                name: "a.crac".into(),
            },
            Question::Overwrite {
                buffer: 1,
                path: "/tmp/a.crac".into(),
            },
            Question::Decrypt {
                buffer: 1,
                name: "a.crac".into(),
            },
        ] {
            for (letter, label, _) in question.choices() {
                assert!(label.starts_with(letter), "{label}");
            }
        }
        let close = Question::Close {
            buffer: 1,
            name: "a.crac".into(),
        };
        let shown: String = close.choice_parts().into_iter().map(|(t, _)| t).collect();
        assert_eq!(shown, "([e]nregistrer, [n]e pas enregistrer, [o]ups)");
    }

    #[test]
    fn the_number_of_occurrences_follows_the_search() {
        let mut p = SearchPrompt::new("Ctrl+D f".into());
        assert_eq!(p.preview(), (String::new(), true));
        p.input = "été".into();
        assert_eq!(p.preview(), ("aucune occurrence".into(), false));
        p.count = 1;
        assert_eq!(p.preview().0, "1 occurrence");
        p.count = 4;
        assert_eq!(p.preview(), ("4 occurrences".into(), true));
    }

    #[test]
    fn text_then_target() {
        let mut p = LinkPrompt::new(
            (1, 2),
            (3, 3),
            None,
            String::new(),
            "Ctrl+N n".into(),
            false,
        );
        assert_eq!(p.step, Step::Text);
        p.input = "la doc".into();
        assert!(!p.submit());
        assert_eq!(p.step, Step::Target);
        p.input = " doc://index ".into();
        assert!(p.submit());
        assert_eq!(
            (p.text.as_str(), p.target.as_str()),
            ("la doc", "doc://index")
        );
    }

    #[test]
    fn a_selection_skips_the_text_and_an_empty_text_shows_the_target() {
        let mut p = LinkPrompt::new(
            (1, 2),
            (0, 4),
            Some("Lire".into()),
            String::new(),
            "Ctrl+N n".into(),
            true,
        );
        assert_eq!(p.step, Step::Target);
        p.input = "https://e.fr".into();
        assert!(p.submit());
        assert_eq!(p.text, "Lire");
        let mut p = LinkPrompt::new((1, 2), (0, 0), None, String::new(), String::new(), false);
        p.submit();
        p.input = "https://e.fr".into();
        p.submit();
        assert_eq!(p.text, "https://e.fr");
    }

    #[test]
    fn editing_offers_the_current_text_and_target() {
        let mut p = LinkPrompt::new(
            (1, 2),
            (0, 4),
            Some("Lire".into()),
            "doc://aide".into(),
            String::new(),
            false,
        );
        assert_eq!(p.input, "Lire");
        p.submit();
        assert_eq!(p.input, "doc://aide");
    }
}
