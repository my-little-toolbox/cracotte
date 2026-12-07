//! Repli des sections, à la manière du mode Org (`org-cycle`) :
//!
//! - Tab sur un titre fait passer sa section par trois états : **repliée**
//!   (le titre seul), **sous-titres** (le titre et ses sous-titres directs,
//!   repliés, sans son texte), **dépliée** (tout) ; une section sans
//!   sous-titre passe directement de repliée à dépliée ;
//! - Maj+Tab fait passer tout le document par **vue d'ensemble** (les
//!   titres de premier niveau), **tous les titres** (sans le texte) et
//!   **tout déplié**.
//!
//! L'état ne dépend que de ce qui est replié, pas des touches pressées
//! avant : il se lit sur la page.

use std::collections::BTreeSet;

use crate::document::{BlockId, Document, Kind};

/// Ce qui est replié dans un document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folds {
    /// Titres dont toute la section est cachée.
    pub sections: BTreeSet<BlockId>,
    /// Titres dont le texte est caché, pas les sous-titres.
    pub bodies: BTreeSet<BlockId>,
}

/// État d'une section après Tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cycle {
    Folded,
    Children,
    Subtree,
}

/// État du document après Maj+Tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Global {
    Overview,
    Contents,
    ShowAll,
}

impl Cycle {
    pub fn label(self) -> &'static str {
        match self {
            Cycle::Folded => "Section repliée.",
            Cycle::Children => "Sous-titres de la section.",
            Cycle::Subtree => "Section dépliée.",
        }
    }
}

impl Global {
    pub fn label(self) -> &'static str {
        match self {
            Global::Overview => "Vue d'ensemble.",
            Global::Contents => "Tous les titres.",
            Global::ShowAll => "Tout est déplié.",
        }
    }
}

impl Folds {
    /// Les titres de premier niveau seulement (Org : OVERVIEW).
    pub fn overview(doc: &Document) -> Self {
        Self {
            sections: headings(doc).collect(),
            bodies: BTreeSet::new(),
        }
    }

    /// Tous les titres, sans leur texte (Org : CONTENTS).
    pub fn contents(doc: &Document) -> Self {
        Self {
            sections: BTreeSet::new(),
            bodies: headings(doc).collect(),
        }
    }

    /// Ces titres repliés, rien d'autre.
    pub fn only(sections: impl IntoIterator<Item = BlockId>) -> Self {
        Self {
            sections: sections.into_iter().collect(),
            bodies: BTreeSet::new(),
        }
    }

    /// Clic sur la flèche d'un titre : replie ou déplie sa section (dépliée,
    /// son texte se montre).
    pub fn toggle(&mut self, id: BlockId) {
        if !self.sections.remove(&id) {
            self.sections.insert(id);
        }
        self.bodies.remove(&id);
    }

    /// Tab sur le titre `heading` (indice) : état suivant de sa section.
    /// `None` si ce n'est pas un titre.
    pub fn cycle(&mut self, doc: &Document, heading: usize) -> Option<Cycle> {
        doc.section(heading)?;
        let id = doc.blocks[heading].id;
        if self.sections.remove(&id) {
            let children = children(doc, heading);
            if children.is_empty() {
                self.show_subtree(doc, heading);
                return Some(Cycle::Subtree);
            }
            self.bodies.insert(id);
            for child in children {
                self.sections.insert(doc.blocks[child].id);
            }
            return Some(Cycle::Children);
        }
        // Texte caché (sous-titres, ou tous les titres) : on montre tout.
        if self.bodies.contains(&id) {
            self.show_subtree(doc, heading);
            return Some(Cycle::Subtree);
        }
        self.sections.insert(id);
        Some(Cycle::Folded)
    }

    /// Maj+Tab : vue d'ensemble, tous les titres, tout déplié, puis de
    /// nouveau vue d'ensemble.
    pub fn cycle_all(&mut self, doc: &Document) -> Global {
        let overview = Self::overview(doc);
        let contents = Self::contents(doc);
        let (next, global) = if overview.sections.is_empty() || *self == contents {
            (Self::default(), Global::ShowAll)
        } else if *self == overview {
            (contents, Global::Contents)
        } else {
            (overview, Global::Overview)
        };
        *self = next;
        global
    }

    /// Déplie ce qui cache le bloc `index` : les titres qui le contiennent
    /// (aller à une entrée depuis l'agenda).
    pub fn reveal(&mut self, doc: &Document, index: usize) {
        for (heading, block) in doc.blocks[..index.min(doc.blocks.len())].iter().enumerate() {
            if doc.section(heading).is_some_and(|s| s.end > index) {
                self.sections.remove(&block.id);
                self.bodies.remove(&block.id);
            }
        }
    }

    /// Le titre `heading` et tout ce qu'il contient, dépliés.
    fn show_subtree(&mut self, doc: &Document, heading: usize) {
        let Some(section) = doc.section(heading) else {
            return;
        };
        for block in &doc.blocks[heading..section.end] {
            self.sections.remove(&block.id);
            self.bodies.remove(&block.id);
        }
    }
}

fn headings(doc: &Document) -> impl Iterator<Item = BlockId> + '_ {
    doc.blocks
        .iter()
        .filter(|b| matches!(b.kind, Kind::Heading(_)))
        .map(|b| b.id)
}

/// Sous-titres directs du titre `heading` (indices).
fn children(doc: &Document, heading: usize) -> Vec<usize> {
    let Some(section) = doc.section(heading) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut index = heading + 1;
    while index < section.end {
        match doc.section(index) {
            Some(child) => {
                out.push(index);
                index = child.end;
            }
            None => index += 1,
        }
    }
    out
}

/// Fin du texte propre au titre `heading` : son premier sous-titre, ou la
/// fin de sa section.
pub(crate) fn body_end(doc: &Document, heading: usize) -> usize {
    doc.blocks[heading + 1..]
        .iter()
        .position(|b| matches!(b.kind, Kind::Heading(_)))
        .map_or(doc.blocks.len(), |offset| heading + 1 + offset)
}

#[cfg(test)]
mod tests {
    use super::{Cycle, Folds, Global};
    use crate::parse;
    use crate::render::visible;

    /// Texte des blocs visibles.
    fn shown(doc: &crate::Document, folds: &Folds) -> Vec<String> {
        visible(doc, folds, false)
            .iter()
            .map(|l| doc.blocks[l.index].text.clone())
            .collect()
    }

    const DOC: &str = "intro\n* A\na\n** B\nb\n*** C\nc\n** D\n* E\ne\n";

    #[test]
    fn tab_cycles_folded_children_subtree() {
        let doc = parse(DOC);
        let mut folds = Folds::default();
        assert_eq!(folds.cycle(&doc, 1), Some(Cycle::Folded));
        assert_eq!(shown(&doc, &folds), ["intro", "A", "E", "e"]);
        assert_eq!(folds.cycle(&doc, 1), Some(Cycle::Children));
        assert_eq!(shown(&doc, &folds), ["intro", "A", "B", "D", "E", "e"]);
        assert_eq!(folds.cycle(&doc, 1), Some(Cycle::Subtree));
        assert_eq!(
            shown(&doc, &folds),
            ["intro", "A", "a", "B", "b", "C", "c", "D", "E", "e"]
        );
        assert_eq!(folds, Folds::default());
        assert_eq!(folds.cycle(&doc, 1), Some(Cycle::Folded));
    }

    #[test]
    fn a_section_without_subheading_skips_the_children_state() {
        let doc = parse(DOC);
        let mut folds = Folds::default();
        assert_eq!(folds.cycle(&doc, 8), Some(Cycle::Folded));
        assert_eq!(folds.cycle(&doc, 8), Some(Cycle::Subtree));
        assert_eq!(folds.cycle(&doc, 0), None);
    }

    #[test]
    fn shift_tab_cycles_overview_contents_show_all() {
        let doc = parse(DOC);
        let mut folds = Folds::default();
        assert_eq!(folds.cycle_all(&doc), Global::Overview);
        assert_eq!(shown(&doc, &folds), ["intro", "A", "E"]);
        assert_eq!(folds.cycle_all(&doc), Global::Contents);
        assert_eq!(shown(&doc, &folds), ["intro", "A", "B", "C", "D", "E"]);
        assert_eq!(folds.cycle_all(&doc), Global::ShowAll);
        assert_eq!(folds, Folds::default());
        // Un repli quelconque repart de la vue d'ensemble.
        folds.cycle(&doc, 3);
        assert_eq!(folds.cycle_all(&doc), Global::Overview);
    }

    #[test]
    fn tab_after_contents_shows_the_whole_section() {
        let doc = parse(DOC);
        let mut folds = Folds::contents(&doc);
        assert_eq!(folds.cycle(&doc, 3), Some(Cycle::Subtree));
        assert_eq!(
            shown(&doc, &folds),
            ["intro", "A", "B", "b", "C", "c", "D", "E"]
        );
    }

    #[test]
    fn reveal_unfolds_the_headings_above_a_block() {
        let doc = parse(DOC);
        let mut folds = Folds::overview(&doc);
        folds.bodies.insert(doc.blocks[8].id);
        folds.reveal(&doc, 6);
        assert_eq!(
            shown(&doc, &folds),
            ["intro", "A", "a", "B", "b", "C", "c", "D", "E"]
        );
    }

    #[test]
    fn without_headings_shift_tab_shows_everything() {
        let doc = parse("texte\n- [ ] case\n");
        let mut folds = Folds::default();
        assert_eq!(folds.cycle_all(&doc), Global::ShowAll);
    }
}
