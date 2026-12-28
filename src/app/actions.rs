//! Recherche d'actions (Ctrl+Espace), pour qui ne se souvient plus d'un
//! raccourci : la frappe, saisie dans la barre d'état, filtre toutes les
//! commandes de la table des raccourcis (`keymap::BINDINGS`, et l'aide de
//! chaque préfixe) ; le buffer du bas montre celles qui correspondent, leur
//! raccourci en face. ↑ et ↓ choisissent, Entrée ou un clic lance, Échap
//! renonce.
//!
//! Correspondance : chaque mot tapé doit se retrouver dans l'action, sans
//! égard aux majuscules ni aux accents — au début d'un mot du libellé
//! (le mieux), ailleurs dans le libellé, parmi son domaine et ses mots
//! clefs (`keymap::keywords` : « sauver » trouve « Enregistrer »), ou enfin
//! « en flou » : ses lettres dans l'ordre, des trous permis (« enrsous »
//! trouve « Enregistrer sous… »). Les meilleures d'abord ; à égalité, et
//! sans recherche, celles qui ont un sens là où est le curseur, les mêmes que
//! dans le menu contextuel (`context_actions::relevant`).

use cracotte::search::unaccent;
use cracotte::style;
use cracotte::theme::DocTheme;
use eframe::egui::text::LayoutJob;
use eframe::egui::{FontId, TextFormat, Ui};

use super::context_actions::Entry;
use super::keymap::{self, PREFIXES};
use super::{Command, list};

/// Une commande que l'on peut chercher.
#[derive(Debug, Clone)]
pub struct Action {
    pub label: String,
    /// Raccourci qui la lance (`Ctrl+F s`).
    pub chord: String,
    /// Domaine de son préfixe (`Fichier`).
    pub domain: &'static str,
    pub keywords: &'static str,
    pub command: Command,
}

/// Toutes les actions : la table des raccourcis, puis l'aide de chaque
/// préfixe. La recherche d'actions elle-même n'y est pas.
pub fn all() -> Vec<Action> {
    let mut actions: Vec<Action> = keymap::BINDINGS
        .iter()
        .filter(|b| b.command != Command::FindAction)
        .map(|b| Action {
            label: b.label.to_owned(),
            chord: keymap::chord_text(b),
            domain: keymap::prefix_name(b.prefix),
            keywords: keymap::keywords(b),
            command: b.command.clone(),
        })
        .collect();
    actions.extend(
        PREFIXES
            .iter()
            .filter(|p| p.key != keymap::HELP_KEY)
            .map(|p| Action {
                label: format!("Aide : {}", p.name),
                chord: format!("{} {}", keymap::prefix_text(p.key), keymap::HELP_KEY),
                domain: "Aide",
                keywords: "manuel documentation raccourcis",
                command: Command::Help(p.page),
            }),
    );
    actions
}

/// Toutes les actions, celles de `here` en tête, dans leur ordre ; une
/// action propre au menu contextuel (ouvrir le lien) s'y ajoute.
fn ranked(here: Vec<Entry>) -> Vec<Action> {
    let mut rest = all();
    let mut actions: Vec<Action> = here
        .into_iter()
        .filter_map(|entry| {
            if keymap::binding_of(&entry.command).is_some() {
                let at = rest.iter().position(|a| a.command == entry.command)?;
                return Some(rest.remove(at));
            }
            Some(Action {
                label: entry.label,
                chord: entry.keys,
                domain: "Lien",
                keywords: "url adresse",
                command: entry.command,
            })
        })
        .collect();
    actions.append(&mut rest);
    actions
}

/// Action retenue par la recherche : son rang dans `all()`, sa note, et
/// les caractères de son libellé qui correspondent (mis en évidence).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub action: usize,
    pub score: i32,
    pub hits: Vec<usize>,
}

/// Caractère comparé : minuscule sans accent (un caractère pour un, pour
/// garder les positions).
fn fold(c: char) -> char {
    let lower = c.to_lowercase().next().unwrap_or(c);
    match lower {
        '’' => '\'',
        c => unaccent(c),
    }
}

pub(super) fn folded(text: &str) -> Vec<char> {
    text.chars().map(fold).collect()
}

/// Débuts des mots de `text` (après tout ce qui n'est ni lettre ni chiffre).
fn word_starts(text: &[char]) -> Vec<usize> {
    (0..text.len())
        .filter(|&i| text[i].is_alphanumeric() && (i == 0 || !text[i - 1].is_alphanumeric()))
        .collect()
}

fn find(haystack: &[char], needle: &[char]) -> Option<usize> {
    (0..=haystack.len().checked_sub(needle.len())?).find(|&i| haystack[i..].starts_with(needle))
}

/// Ce que vaut le mot tapé `word` pour une action : note et caractères du
/// libellé trouvés ; `None` s'il n'y est pas.
pub(super) fn score_word(
    label: &[char],
    extra: &[char],
    word: &[char],
) -> Option<(i32, Vec<usize>)> {
    let starts = word_starts(label);
    let span = |at: usize| (at..at + word.len()).collect::<Vec<_>>();
    // Au début d'un mot du libellé ; mieux encore, du premier.
    if let Some(&at) = starts.iter().find(|&&s| label[s..].starts_with(word)) {
        let first = if at == starts[0] { 20 } else { 0 };
        return Some((100 + first, span(at)));
    }
    // Ailleurs dans le libellé.
    if let Some(at) = find(label, word) {
        return Some((60, span(at)));
    }
    // Domaine et mots clefs.
    if word_starts(extra)
        .iter()
        .any(|&s| extra[s..].starts_with(word))
    {
        return Some((50, Vec::new()));
    }
    if find(extra, word).is_some() {
        return Some((30, Vec::new()));
    }
    // En flou : les lettres dans l'ordre, chacune au plus tôt ; moins de
    // trous, et plus de débuts de mots, valent mieux.
    if word.len() < 2 {
        return None;
    }
    let mut hits = Vec::with_capacity(word.len());
    let mut from = 0;
    for &c in word {
        let at = (from..label.len()).find(|&i| label[i] == c)?;
        hits.push(at);
        from = at + 1;
    }
    let gaps = (hits[hits.len() - 1] - hits[0] + 1 - hits.len()) as i32;
    let at_starts = hits.iter().filter(|h| starts.contains(h)).count() as i32;
    Some(((25 - gaps).max(1) + 5 * at_starts, hits))
}

/// Les actions qui correspondent à `query`, les meilleures d'abord (à
/// égalité, dans l'ordre de la table) ; toutes, dans l'ordre, pour une
/// recherche vide.
pub fn filter(actions: &[Action], query: &str) -> Vec<Match> {
    let words: Vec<Vec<char>> = query.split_whitespace().map(folded).collect();
    let mut found: Vec<Match> = actions
        .iter()
        .enumerate()
        .filter_map(|(index, action)| {
            let label = folded(&action.label);
            let extra = folded(&format!("{} {}", action.domain, action.keywords));
            let mut score = 0;
            let mut hits = Vec::new();
            for word in &words {
                let (s, h) = score_word(&label, &extra, word)?;
                score += s;
                hits.extend(h);
            }
            hits.sort_unstable();
            hits.dedup();
            Some(Match {
                action: index,
                score,
                hits,
            })
        })
        .collect();
    found.sort_by(|a, b| b.score.cmp(&a.score).then(a.action.cmp(&b.action)));
    found
}

/// Buffer du bas de la recherche d'actions.
pub struct ActionPane {
    actions: Vec<Action>,
    /// Recherche dont `matches` est le résultat (`None` : pas encore faite).
    query: Option<String>,
    pub matches: Vec<Match>,
    pub selected: usize,
    /// Des actions du curseur sont en tête.
    here: bool,
}

impl ActionPane {
    /// `here` : les actions qui ont un sens là où est le curseur.
    pub fn new(here: Vec<Entry>) -> Self {
        let mut pane = Self {
            here: !here.is_empty(),
            actions: ranked(here),
            query: None,
            matches: Vec::new(),
            selected: 0,
        };
        pane.update("");
        pane
    }

    /// Nouvelle frappe : nouveau filtre, la première proposition choisie.
    /// Vrai si la liste a changé.
    pub fn update(&mut self, query: &str) -> bool {
        if self.query.as_deref() == Some(query) {
            return false;
        }
        self.matches = filter(&self.actions, query);
        self.query = Some(query.to_owned());
        self.selected = 0;
        true
    }

    pub fn move_by(&mut self, delta: i32) {
        self.selected = list::step(self.selected, delta, self.matches.len());
    }

    /// Commande de la proposition `index` (dans l'ordre affiché).
    pub fn command(&self, index: usize) -> Option<Command> {
        let found = self.matches.get(index)?;
        Some(self.actions[found.action].command.clone())
    }
}

/// Dessine les propositions : raccourci, libellé (caractères trouvés en
/// évidence), domaine. Renvoie le rang de la proposition cliquée.
pub fn show(ui: &mut Ui, pane: &ActionPane, follow: bool, theme: &DocTheme) -> Option<usize> {
    let subtitle = match pane.matches.len() {
        0 => "Aucune action ne correspond.".to_owned(),
        1 => "Une action — Entrée la lance.".to_owned(),
        n if n == pane.actions.len() => {
            let here = if pane.here {
                ", celles du curseur d'abord"
            } else {
                ""
            };
            format!("{n} actions{here} — tapez quelques lettres pour filtrer.")
        }
        n => format!("{n} actions sur {} — ↑ ↓ pour choisir.", pane.actions.len()),
    };
    list::heading(ui, "Rechercher une action", Some(&subtitle), theme);

    let font = FontId::proportional(style::TEXT_SIZE);
    let chord_font = FontId::monospace(style::TEXT_SIZE * 0.85);
    // Colonne des raccourcis : la largeur du plus long, et un peu d'air.
    let column = ui.fonts_mut(|f| f.glyph_width(&chord_font, '0')) * 10.0;
    let mut clicked = None;
    for (index, found) in pane.matches.iter().enumerate() {
        let action = &pane.actions[found.action];
        let chord = ui.ctx().fonts_mut(|f| {
            f.layout_job(LayoutJob::simple_singleline(
                action.chord.clone(),
                chord_font.clone(),
                theme.done_text,
            ))
        });
        let mut job = LayoutJob::default();
        let plain = TextFormat::simple(font.clone(), theme.text);
        let hit = TextFormat::simple(font.clone(), theme.link);
        for (i, c) in action.label.chars().enumerate() {
            let format = if found.hits.contains(&i) {
                &hit
            } else {
                &plain
            };
            job.append(c.encode_utf8(&mut [0; 4]), 0.0, format.clone());
        }
        job.append(
            action.domain,
            style::TEXT_SIZE,
            TextFormat::simple(list::small_font(), theme.done_text),
        );
        let label = ui.ctx().fonts_mut(|f| f.layout_job(job));
        let height = label.size().y.max(chord.size().y) + 2.0 * list::ROW_PADDING.y;
        let (rect, response) = list::row(ui, height, index == pane.selected, follow, theme);
        let top = rect.left_top() + list::ROW_PADDING;
        let chord_top = top + eframe::egui::vec2(0.0, (label.size().y - chord.size().y) / 2.0);
        ui.painter().galley(chord_top, chord, theme.text);
        ui.painter()
            .galley(top + eframe::egui::vec2(column, 0.0), label, theme.text);
        if response.clicked() {
            clicked = Some(index);
        }
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(query: &str) -> String {
        let actions = all();
        let found = filter(&actions, query);
        let best = found.first().unwrap_or_else(|| panic!("rien pour {query}"));
        actions[best.action].label.clone()
    }

    #[test]
    fn an_empty_search_lists_every_action_in_table_order() {
        let actions = all();
        let found = filter(&actions, "  ");
        assert_eq!(found.len(), actions.len());
        assert!(found.iter().enumerate().all(|(i, m)| m.action == i));
        assert!(actions.iter().all(|a| a.command != Command::FindAction));
    }

    #[test]
    fn the_start_of_a_word_wins_without_case_or_accents() {
        assert_eq!(first("enreg"), "Enregistrer");
        assert_eq!(first("ECHEANCE"), "Échéance…");
        assert_eq!(first("etiq"), "Ajouter une étiquette…");
    }

    #[test]
    fn every_typed_word_must_be_found() {
        assert_eq!(first("enreg sous"), "Enregistrer sous…");
        assert_eq!(first("sous enreg"), "Enregistrer sous…");
        let actions = all();
        assert!(filter(&actions, "enregistrer zzz").is_empty());
    }

    #[test]
    fn keywords_find_what_the_label_does_not_say() {
        assert_eq!(first("sauver"), "Enregistrer");
        assert_eq!(first("crypter"), "Chiffrer (mot de passe)…");
        assert_eq!(first("deadline"), "Échéance…");
    }

    #[test]
    fn letters_in_order_are_enough() {
        assert_eq!(first("enrsous"), "Enregistrer sous…");
        assert_eq!(first("chfr"), "Chiffrer (mot de passe)…");
    }

    #[test]
    fn found_characters_are_those_of_the_label() {
        let actions = all();
        let found = filter(&actions, "doc suiv");
        let best = &found[0];
        assert_eq!(actions[best.action].label, "Document suivant");
        assert_eq!(best.hits, vec![0, 1, 2, 9, 10, 11, 12]);
    }

    #[test]
    fn every_prefix_has_its_help_and_the_pane_moves_and_runs() {
        assert_eq!(first("aide fichier"), "Aide : Fichier");
        let mut pane = ActionPane::new(Vec::new());
        assert!(pane.update("quit"));
        assert!(!pane.update("quit"));
        assert_eq!(pane.command(0), Some(Command::Quit));
        pane.move_by(-1);
        assert_eq!(pane.selected, 0);
        pane.update("");
        pane.move_by(1);
        assert_eq!(pane.selected, 1);
        pane.update("zzzz");
        assert_eq!(pane.command(pane.selected), None);
    }
}
