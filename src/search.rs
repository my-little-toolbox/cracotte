//! Recherche dans un document (Ctrl+D f) : les occurrences d'un texte dans
//! les blocs, sans tenir compte des majuscules, positions en caractères.
//! L'éditeur les met en évidence (`EditorState::search`) ; l'occurrence
//! courante se déplace avec ↑ et ↓.

use std::collections::HashMap;
use std::ops::Range;

use crate::document::{BlockId, Document};
use crate::ops::Caret;

/// Une occurrence : les caractères `start..end` du bloc `block`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Match {
    pub block: BlockId,
    pub start: usize,
    pub end: usize,
}

/// Recherche en cours : le texte cherché, ses occurrences dans l'ordre du
/// document et celle qui est courante.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Search {
    pub query: String,
    pub matches: Vec<Match>,
    pub current: usize,
    /// Rangs dans `matches` des occurrences de chaque bloc, qui se suivent :
    /// l'éditeur les demande pour chaque bloc à chaque image.
    by_block: HashMap<BlockId, Range<usize>>,
}

impl Search {
    /// Occurrences de `query` dans `doc` ; la courante est la première au
    /// curseur `from` ou après (la première du document s'il n'y en a pas).
    pub fn new(doc: &Document, query: &str, from: Option<Caret>) -> Self {
        let matches = find(doc, query);
        let place = |m: &Match| (doc.index_of(m.block), m.start);
        let current = from
            .and_then(|c| {
                let caret = (doc.index_of(c.block), c.at);
                matches.iter().position(|m| place(m) >= caret)
            })
            .unwrap_or(0);
        let mut by_block: HashMap<BlockId, Range<usize>> = HashMap::new();
        for (i, m) in matches.iter().enumerate() {
            by_block.entry(m.block).or_insert(i..i).end = i + 1;
        }
        Self {
            query: query.to_owned(),
            matches,
            current,
            by_block,
        }
    }

    /// L'occurrence courante, s'il y en a une.
    pub fn current(&self) -> Option<Match> {
        self.matches.get(self.current).copied()
    }

    /// Occurrence suivante (`step` positif) ou précédente ; on repart de
    /// l'autre bout après la dernière (ou avant la première).
    pub fn step(&mut self, step: i32) {
        let len = self.matches.len() as i64;
        if len > 0 {
            self.current = (self.current as i64 + step as i64).rem_euclid(len) as usize;
        }
    }

    /// Occurrences du bloc `block` : début, fin, et vrai pour la courante.
    pub fn in_block(&self, block: BlockId) -> Vec<(usize, usize, bool)> {
        let Some(range) = self.by_block.get(&block) else {
            return Vec::new();
        };
        range
            .clone()
            .zip(&self.matches[range.clone()])
            .map(|(i, m)| (m.start, m.end, i == self.current))
            .collect()
    }
}

/// Minuscule accentuée du français, sans son accent (un caractère pour un).
pub fn unaccent(c: char) -> char {
    match c {
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'à' | 'â' | 'ä' => 'a',
        'î' | 'ï' => 'i',
        'ô' | 'ö' => 'o',
        'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        c => c,
    }
}

/// Caractère comparé : en minuscule (s'il en a une seule).
fn fold(c: char) -> char {
    let mut lower = c.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(l), None) => l,
        _ => c,
    }
}

/// Occurrences de `query` dans les blocs de texte de `doc`, dans l'ordre,
/// sans chevauchement, majuscules et minuscules confondues. Rien pour une
/// recherche vide.
pub fn find(doc: &Document, query: &str) -> Vec<Match> {
    let needle: Vec<char> = query.chars().map(fold).collect();
    if needle.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for block in doc.blocks.iter().filter(|b| b.kind.is_text()) {
        let text: Vec<char> = block.text.chars().map(fold).collect();
        let mut at = 0;
        while at + needle.len() <= text.len() {
            if text[at..at + needle.len()] == needle[..] {
                found.push(Match {
                    block: block.id,
                    start: at,
                    end: at + needle.len(),
                });
                at += needle.len();
            } else {
                at += 1;
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> Document {
        crate::parse("* Été\nUn été, puis l'ÉTÉ.\n@note été\n- [ ] étés\n")
    }

    #[test]
    fn occurrences_ignore_case_and_directives() {
        let doc = doc();
        let found = find(&doc, "été");
        let places: Vec<(usize, usize, usize)> = found
            .iter()
            .map(|m| (doc.index_of(m.block).unwrap(), m.start, m.end))
            .collect();
        let item = doc.blocks.len() - 1;
        assert_eq!(
            places,
            vec![(0, 0, 3), (1, 3, 6), (1, 15, 18), (item, 0, 3)]
        );
        assert!(find(&doc, "").is_empty());
        assert!(find(&doc, "hiver").is_empty());
    }

    #[test]
    fn occurrences_do_not_overlap() {
        let doc = crate::parse("aaaa\n");
        let found = find(&doc, "aa");
        assert_eq!(
            found.iter().map(|m| m.start).collect::<Vec<_>>(),
            vec![0, 2]
        );
    }

    #[test]
    fn the_current_occurrence_starts_at_the_caret_and_wraps() {
        let doc = doc();
        let second = doc.blocks[1].id;
        let mut search = Search::new(
            &doc,
            "été",
            Some(Caret {
                block: second,
                at: 4,
            }),
        );
        assert_eq!(search.current().map(|m| m.start), Some(15));
        search.step(1);
        search.step(1);
        assert_eq!(search.current, 0);
        search.step(-1);
        assert_eq!(search.current, 3);
        // Après la dernière occurrence : retour à la première.
        let last = doc.blocks.last().unwrap().id;
        let search = Search::new(&doc, "été", Some(Caret { block: last, at: 2 }));
        assert_eq!(search.current, 0);
        assert_eq!(
            search.in_block(second),
            vec![(3, 6, false), (15, 18, false)]
        );
        let mut none = Search::new(&doc, "hiver", None);
        none.step(1);
        assert_eq!(none.current(), None);
    }
}
