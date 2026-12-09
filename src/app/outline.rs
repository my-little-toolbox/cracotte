//! Plan du document (Ctrl+T t), dans le buffer du bas : ses titres en
//! retrait selon leur niveau, numérotés, celui de la section du curseur
//! marqué `»`. La frappe, saisie dans la barre d'état, filtre les titres
//! (comme la recherche d'actions : début de mot, sans majuscules ni
//! accents, puis en flou) ; les titres qui contiennent un titre trouvé
//! restent affichés, en retrait, pour le contexte. ↑ ↓ choisissent (le
//! document montre le titre choisi), Entrée ou un clic y place le
//! curseur, en dépliant ce qui le cache. Tab replie la branche choisie,
//! Maj+Tab règle la profondeur (niveau 1, 2, tout). Alt+↑ et Alt+↓
//! déplacent la section choisie parmi ses voisines, Alt+← et Alt+→
//! changent son niveau, sous-titres compris.

use std::collections::BTreeSet;

use cracotte::Document;
use cracotte::document::{BlockId, Kind, TodoState};
use cracotte::outline::{self, Entry};
use cracotte::style;
use cracotte::theme::DocTheme;
use eframe::egui::text::LayoutJob;
use eframe::egui::{FontId, Rect, TextFormat, Ui, vec2};

use super::actions::{folded, score_word};
use super::buffers::BufferId;
use super::list;

/// Une ligne du plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub entry: Entry,
    /// Caractères du titre trouvés par le filtre (mis en évidence).
    pub hits: Vec<usize>,
    /// Montré pour le contexte : il contient un titre trouvé, sans
    /// correspondre lui-même.
    pub context: bool,
    /// Ses sous-titres sont cachés (Tab, profondeur).
    pub folded: bool,
}

/// Buffer du bas du plan.
pub struct OutlinePane {
    /// Document dont c'est le plan.
    pub buffer: BufferId,
    /// Filtre dont `rows` est le résultat (`None` : pas encore calculé).
    query: Option<String>,
    pub rows: Vec<Row>,
    pub selected: usize,
    /// Titre choisi : il reste choisi quand le plan change (réorganisation,
    /// frappe dans le document).
    selected_id: Option<BlockId>,
    /// Titres dont les sous-titres sont cachés.
    collapsed: BTreeSet<BlockId>,
    /// Profondeur réglée par Maj+Tab (`None` : tout).
    pub depth: Option<usize>,
    /// Titre du curseur à la dernière image où le plan l'a suivi.
    followed: Option<BlockId>,
}

/// Note d'un titre pour le filtre : tous les mots tapés doivent s'y
/// retrouver (titre, puis étiquettes et état).
fn score(doc: &Document, entry: &Entry, words: &[Vec<char>]) -> Option<(i32, Vec<usize>)> {
    let block = &doc.blocks[entry.index];
    let label = folded(&block.text);
    let mut extra = block.tags.join(" ");
    if let Some(state) = block.task.state {
        extra.push(' ');
        extra.push_str(state.label());
    }
    let extra = folded(&extra);
    let mut total = 0;
    let mut hits = Vec::new();
    for word in words {
        let (s, h) = score_word(&label, &extra, word)?;
        total += s;
        hits.extend(h);
    }
    hits.sort_unstable();
    hits.dedup();
    Some((total, hits))
}

impl OutlinePane {
    /// Plan de `doc`, le titre `current` (celui de la section du curseur)
    /// choisi.
    pub fn new(buffer: BufferId, doc: &Document, current: Option<BlockId>) -> Self {
        let mut pane = Self {
            buffer,
            query: None,
            rows: Vec::new(),
            selected: 0,
            selected_id: current,
            collapsed: BTreeSet::new(),
            depth: None,
            followed: current,
        };
        pane.refresh(doc, "");
        pane
    }

    /// Recalcule les lignes (le document a pu changer). Un nouveau filtre
    /// choisit le titre qui correspond le mieux ; sinon le titre choisi le
    /// reste, ou à défaut le plus proche au-dessus. Vrai si le titre choisi
    /// a changé.
    pub fn refresh(&mut self, doc: &Document, query: &str) -> bool {
        let entries = outline::entries(doc);
        let new_query = self.query.as_deref() != Some(query);
        let before = self.selected_id;
        let old_index = self
            .rows
            .get(self.selected)
            .map(|r| r.entry.index)
            .or_else(|| before.and_then(|id| doc.index_of(id)));
        let words: Vec<Vec<char>> = query.split_whitespace().map(folded).collect();
        let mut best: Option<(i32, BlockId)> = None;
        self.rows = if words.is_empty() {
            self.unfiltered(entries)
        } else {
            let found: Vec<Option<(i32, Vec<usize>)>> =
                entries.iter().map(|e| score(doc, e, &words)).collect();
            // Un titre trouvé garde les titres qui le contiennent.
            let mut keep = vec![false; entries.len()];
            for (i, f) in found.iter().enumerate() {
                if f.is_none() {
                    continue;
                }
                keep[i] = true;
                let mut level = entries[i].level;
                for j in (0..i).rev() {
                    if entries[j].level < level {
                        keep[j] = true;
                        level = entries[j].level;
                    }
                }
            }
            entries
                .into_iter()
                .zip(found)
                .zip(keep)
                .filter(|(_, keep)| *keep)
                .map(|((entry, found), _)| {
                    if let Some((s, _)) = &found
                        && best.is_none_or(|(b, _)| *s > b)
                    {
                        best = Some((*s, entry.id));
                    }
                    Row {
                        context: found.is_none(),
                        hits: found.map(|(_, h)| h).unwrap_or_default(),
                        folded: false,
                        entry,
                    }
                })
                .collect()
        };
        self.query = Some(query.to_owned());
        let wanted = if new_query && !words.is_empty() {
            best.map(|(_, id)| id)
        } else {
            self.selected_id
        };
        self.selected = match wanted.and_then(|id| self.rows.iter().position(|r| r.entry.id == id))
        {
            Some(at) => at,
            // Disparu (replié, filtré) : le plus proche au-dessus.
            None => old_index
                .and_then(|old| self.rows.iter().rposition(|r| r.entry.index <= old))
                .unwrap_or(0),
        };
        self.selected_id = self.rows.get(self.selected).map(|r| r.entry.id);
        self.selected_id != before
    }

    /// Sans filtre : tous les titres, sauf ceux d'une branche repliée.
    fn unfiltered(&self, entries: Vec<Entry>) -> Vec<Row> {
        let mut rows = Vec::new();
        let mut hiding: Option<usize> = None;
        for entry in entries {
            if let Some(level) = hiding {
                if entry.level > level {
                    continue;
                }
                hiding = None;
            }
            let folded = entry.parent && self.collapsed.contains(&entry.id);
            if folded {
                hiding = Some(entry.level);
            }
            rows.push(Row {
                entry,
                hits: Vec::new(),
                context: false,
                folded,
            });
        }
        rows
    }

    /// Le plan est filtré : Tab et Maj+Tab n'y font rien.
    pub fn filtered(&self) -> bool {
        self.query.as_deref().is_some_and(|q| !q.trim().is_empty())
    }

    /// Titre choisi : son indice dans le document (au dernier calcul).
    #[cfg(test)]
    pub fn selected_index(&self) -> Option<usize> {
        self.rows.get(self.selected).map(|r| r.entry.index)
    }

    /// Titre choisi.
    pub fn selected_id(&self) -> Option<BlockId> {
        self.rows.get(self.selected).map(|r| r.entry.id)
    }

    /// Le curseur du document est passé dans la section de `current` : il
    /// devient le titre choisi. Vrai s'il a changé.
    pub fn follow(&mut self, current: Option<BlockId>) -> bool {
        if current.is_none() || current == self.followed {
            return false;
        }
        self.followed = current;
        self.choose(current);
        true
    }

    /// Plan rouvert : le titre `id` sera choisi (s'il est affiché).
    pub fn choose(&mut self, id: Option<BlockId>) {
        if id.is_some() {
            self.selected_id = id;
            self.query = None;
        }
    }

    pub fn move_by(&mut self, delta: i32) {
        self.selected = list::step(self.selected, delta, self.rows.len());
        self.selected_id = self.rows.get(self.selected).map(|r| r.entry.id);
    }

    /// Choisit la ligne `index` (clic).
    pub fn pick(&mut self, index: usize) {
        if index < self.rows.len() {
            self.selected = index;
            self.selected_id = Some(self.rows[index].entry.id);
        }
    }

    /// Tab : replie ou déplie la branche choisie. Faux si elle n'a pas de
    /// sous-titre.
    pub fn toggle(&mut self) -> bool {
        let Some(row) = self.rows.get(self.selected) else {
            return false;
        };
        if !row.entry.parent {
            return false;
        }
        let id = row.entry.id;
        if !self.collapsed.remove(&id) {
            self.collapsed.insert(id);
        }
        self.query = None; // à recalculer
        true
    }

    /// Maj+Tab : profondeur suivante, niveau 1, niveau 2, tout. Les titres
    /// à cette profondeur sont repliés (Tab les déplie un à un).
    pub fn cycle_depth(&mut self, doc: &Document) -> Option<usize> {
        let entries = outline::entries(doc);
        let deepest = entries.iter().map(|e| e.level).max().unwrap_or(1);
        self.depth = match self.depth {
            None if deepest > 1 => Some(1),
            Some(1) if deepest > 2 => Some(2),
            _ => None,
        };
        self.collapsed = match self.depth {
            Some(depth) => entries
                .iter()
                .filter(|e| e.parent && e.level >= depth)
                .map(|e| e.id)
                .collect(),
            None => BTreeSet::new(),
        };
        self.query = None;
        self.depth
    }
}

/// Dessine le plan. `current` : titre de la section du curseur. Renvoie la
/// ligne cliquée.
pub fn show(
    ui: &mut Ui,
    pane: &OutlinePane,
    doc: &Document,
    name: &str,
    current: Option<BlockId>,
    (follow, typing): (bool, bool),
    theme: &DocTheme,
) -> Option<usize> {
    let total = doc
        .blocks
        .iter()
        .filter(|b| matches!(b.kind, Kind::Heading(_)))
        .count();
    let subtitle = match (total, pane.filtered()) {
        (0, _) => "Ce document n'a pas de titre.".to_owned(),
        (_, true) => {
            let found = pane.rows.iter().filter(|r| !r.context).count();
            match found {
                0 => "Aucun titre ne correspond.".to_owned(),
                1 => "Un titre — Entrée y va.".to_owned(),
                n => format!("{n} titres sur {total} — ↑ ↓ pour choisir."),
            }
        }
        (n, false) => {
            let count = if n == 1 {
                "Un titre".to_owned()
            } else {
                format!("{n} titres")
            };
            // La frappe filtre si le plan ou sa saisie a le clavier ; sinon
            // elle va au document.
            if typing {
                format!("{count} — tapez quelques lettres pour filtrer.")
            } else {
                format!(
                    "{count} — {} pour filtrer.",
                    super::keymap::chord_of(&super::Command::Outline)
                )
            }
        }
    };
    let title = if doc.title.is_empty() {
        format!("Plan — {name}")
    } else {
        format!("Plan — {}", doc.title)
    };
    list::heading(ui, &title, Some(&subtitle), theme);

    let font = FontId::proportional(style::TEXT_SIZE);
    let small = list::small_font();
    let indent = style::TEXT_SIZE * 1.5;
    let mut clicked = None;
    for (index, row) in pane.rows.iter().enumerate() {
        let block = &doc.blocks[row.entry.index];
        let level = row.entry.level;
        let color = if row.context {
            theme.done_text
        } else {
            theme.level(level)
        };
        let mut job = LayoutJob::default();
        job.append(
            &row.entry.number,
            0.0,
            TextFormat::simple(small.clone(), theme.done_text),
        );
        if let Some(state) = block.task.state {
            let keyword = match state {
                TodoState::Todo => theme.todo_keyword,
                TodoState::Done => theme.done_keyword,
            };
            job.append(
                state.label(),
                style::TEXT_SIZE * 0.5,
                TextFormat::simple(font.clone(), keyword),
            );
        }
        let plain = TextFormat::simple(font.clone(), color);
        let hit = TextFormat::simple(font.clone(), theme.link);
        let gap = style::TEXT_SIZE * 0.5;
        if block.text.is_empty() {
            job.append(
                "(sans titre)",
                gap,
                TextFormat::simple(font.clone(), theme.done_text),
            );
        }
        for (i, c) in block.text.chars().enumerate() {
            let format = if row.hits.contains(&i) { &hit } else { &plain };
            job.append(
                c.encode_utf8(&mut [0; 4]),
                if i == 0 { gap } else { 0.0 },
                format.clone(),
            );
        }
        let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
        let height = galley.size().y + 2.0 * list::ROW_PADDING.y;
        let (rect, response) = list::row(ui, height, index == pane.selected, follow, theme);
        let top = rect.left_top() + list::ROW_PADDING;
        // Colonne du curseur (»), puis retrait du niveau et triangle.
        let marker = style::TEXT_SIZE;
        if current == Some(row.entry.id) {
            let galley = ui.ctx().fonts_mut(|f| {
                f.layout_job(LayoutJob::simple_singleline(
                    "»".to_owned(),
                    font.clone(),
                    theme.title,
                ))
            });
            ui.painter().galley(top, galley, theme.title);
        }
        let x = top.x + marker + indent * (level - 1) as f32;
        if row.entry.parent && !pane.filtered() {
            let size = style::TEXT_SIZE * 0.8;
            let arrow = Rect::from_min_size(
                eframe::egui::pos2(x, top.y + (galley.size().y - size) / 2.0),
                vec2(size, size),
            );
            style::fold_arrow(ui.painter(), arrow, row.folded, theme.done_text);
        }
        ui.painter().galley(
            eframe::egui::pos2(x + style::TEXT_SIZE, top.y),
            galley,
            theme.text,
        );
        if response.clicked() {
            clicked = Some(index);
        }
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str =
        "* Installation\n** Linux\n** Configuration\n* TODO Écrire l'API :dev:\n** Réseau\n* Fin\n";

    fn shown(pane: &OutlinePane, doc: &Document) -> Vec<String> {
        pane.rows
            .iter()
            .map(|r| {
                let mark = if r.context { "~" } else { "" };
                format!("{mark}{}", doc.blocks[r.entry.index].text)
            })
            .collect()
    }

    fn selected(pane: &OutlinePane, doc: &Document) -> String {
        doc.blocks[pane.selected_index().unwrap()].text.clone()
    }

    #[test]
    fn the_current_heading_is_chosen_at_opening() {
        let doc = cracotte::parse(DOC);
        let pane = OutlinePane::new(1, &doc, Some(doc.blocks[2].id));
        assert_eq!(shown(&pane, &doc).len(), 6);
        assert_eq!(selected(&pane, &doc), "Configuration");
    }

    #[test]
    fn typing_filters_and_keeps_the_parents() {
        let doc = cracotte::parse(DOC);
        let mut pane = OutlinePane::new(1, &doc, None);
        assert!(pane.refresh(&doc, "conf"));
        assert_eq!(shown(&pane, &doc), ["~Installation", "Configuration"]);
        assert_eq!(selected(&pane, &doc), "Configuration");
        // Sans accents ; étiquettes et état comptent aussi.
        pane.refresh(&doc, "ecrire");
        assert_eq!(selected(&pane, &doc), "Écrire l'API");
        pane.refresh(&doc, "dev");
        assert_eq!(shown(&pane, &doc), ["Écrire l'API"]);
        pane.refresh(&doc, "zzz");
        assert!(pane.rows.is_empty());
        assert_eq!(pane.selected_index(), None);
        pane.refresh(&doc, "");
        assert_eq!(shown(&pane, &doc).len(), 6);
    }

    #[test]
    fn tab_folds_a_branch_and_shift_tab_sets_the_depth() {
        let doc = cracotte::parse(DOC);
        let mut pane = OutlinePane::new(1, &doc, Some(doc.blocks[0].id));
        assert!(pane.toggle());
        pane.refresh(&doc, "");
        assert_eq!(
            shown(&pane, &doc),
            ["Installation", "Écrire l'API", "Réseau", "Fin"]
        );
        pane.move_by(3);
        assert!(!pane.toggle(), "Fin n'a pas de sous-titre");
        assert_eq!(pane.cycle_depth(&doc), Some(1));
        pane.refresh(&doc, "");
        assert_eq!(shown(&pane, &doc), ["Installation", "Écrire l'API", "Fin"]);
        assert_eq!(pane.cycle_depth(&doc), None, "deux niveaux seulement");
        pane.refresh(&doc, "");
        assert_eq!(shown(&pane, &doc).len(), 6);
    }

    #[test]
    fn a_hidden_choice_falls_back_to_the_closest_above() {
        let doc = cracotte::parse(DOC);
        let mut pane = OutlinePane::new(1, &doc, Some(doc.blocks[4].id));
        assert_eq!(selected(&pane, &doc), "Réseau");
        pane.cycle_depth(&doc);
        pane.refresh(&doc, "");
        assert_eq!(selected(&pane, &doc), "Écrire l'API");
    }
}
