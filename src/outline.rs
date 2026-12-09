//! Plan du document : ses titres dans l'ordre, avec leur niveau et leur
//! numéro (`2.1`), et le déplacement d'un titre à l'autre (Ctrl+↑, Ctrl+↓,
//! Ctrl+←, Ctrl+→). Fonctions pures, positions en indices de blocs.

use crate::document::{BlockId, Document, Kind};

/// Un titre du plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Indice du titre dans `Document::blocks`.
    pub index: usize,
    pub id: BlockId,
    pub level: usize,
    /// Numéro hiérarchique, `2.1` ; `0` pour un niveau sauté (`1.0.1`).
    pub number: String,
    /// Le titre a des sous-titres.
    pub parent: bool,
}

fn level(doc: &Document, index: usize) -> Option<usize> {
    match doc.blocks.get(index)?.kind {
        Kind::Heading(level) => Some(level),
        _ => None,
    }
}

/// Les titres du document, dans l'ordre.
pub fn entries(doc: &Document) -> Vec<Entry> {
    let mut counters: Vec<usize> = Vec::new();
    let mut out: Vec<Entry> = Vec::new();
    for (index, block) in doc.blocks.iter().enumerate() {
        let Kind::Heading(level) = block.kind else {
            continue;
        };
        counters.resize(level, 0);
        counters[level - 1] += 1;
        if let Some(previous) = out.last_mut() {
            previous.parent |= level > previous.level;
        }
        out.push(Entry {
            index,
            id: block.id,
            level,
            number: counters
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join("."),
            parent: false,
        });
    }
    out
}

/// Titre de la section où se trouve le bloc `index` : lui-même s'il en est
/// un, sinon le dernier titre au-dessus.
pub fn heading_of(doc: &Document, index: usize) -> Option<usize> {
    (0..=index.min(doc.blocks.len().checked_sub(1)?))
        .rev()
        .find(|&i| level(doc, i).is_some())
}

/// Titres qui contiennent le titre `index`, du plus proche au plus loin.
pub fn ancestors(doc: &Document, index: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let Some(mut current) = level(doc, index) else {
        return out;
    };
    for i in (0..index).rev() {
        if let Some(l) = level(doc, i)
            && l < current
        {
            out.push(i);
            current = l;
        }
    }
    out
}

/// D'un titre à l'autre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Ctrl+↓ : titre suivant, quel que soit son niveau.
    Next,
    /// Ctrl+↑ : titre précédent ; dans le texte d'une section, son titre.
    Previous,
    /// Ctrl+→ : titre suivant de même niveau, ou de niveau supérieur
    /// (la section et ses sous-sections sont sautées).
    Forward,
    /// Ctrl+← : titre précédent de même niveau, ou le titre parent ; dans
    /// le texte d'une section, son titre.
    Back,
}

/// Titre où mène `step` depuis le bloc `from` (`None` : avant le premier
/// bloc, titre du document). Seuls comptent les titres `visible` (pas
/// cachés par un repli). `None` s'il n'y en a pas.
pub fn step(
    doc: &Document,
    from: Option<usize>,
    step: Step,
    visible: impl Fn(usize) -> bool,
) -> Option<usize> {
    let heading = |i: usize| level(doc, i).filter(|_| visible(i));
    let after = from.map_or(0, |f| f + 1);
    let len = doc.blocks.len();
    match step {
        Step::Next => (after..len).find(|&i| heading(i).is_some()),
        Step::Previous => (0..from?).rev().find(|&i| heading(i).is_some()),
        Step::Forward => {
            let Some(own) = from.and_then(|f| heading_of(doc, f)) else {
                return (after..len).find(|&i| heading(i).is_some());
            };
            let top = level(doc, own)?;
            (after..len).find(|&i| heading(i).is_some_and(|l| l <= top))
        }
        Step::Back => {
            let from = from?;
            let own = heading_of(doc, from)?;
            if own != from {
                return (0..from).rev().find(|&i| heading(i).is_some());
            }
            let top = level(doc, own)?;
            (0..own)
                .rev()
                .find(|&i| heading(i).is_some_and(|l| l <= top))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    const DOC: &str =
        "préambule\n\n* A\ntexte a\n** A1\n*** A1x\n** A2\ntexte a2\n* B\n*** B0\n* C\n";

    fn texts(doc: &Document, indices: &[usize]) -> Vec<String> {
        indices
            .iter()
            .map(|&i| doc.blocks[i].text.clone())
            .collect()
    }

    fn index(doc: &Document, text: &str) -> usize {
        doc.blocks.iter().position(|b| b.text == text).unwrap()
    }

    #[test]
    fn entries_are_numbered_and_know_their_children() {
        let doc = parse(DOC);
        let all = entries(&doc);
        let shown: Vec<(&str, &str, bool)> = all
            .iter()
            .map(|e| {
                (
                    doc.blocks[e.index].text.as_str(),
                    e.number.as_str(),
                    e.parent,
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("A", "1", true),
                ("A1", "1.1", true),
                ("A1x", "1.1.1", false),
                ("A2", "1.2", false),
                ("B", "2", true),
                ("B0", "2.0.1", false),
                ("C", "3", false),
            ]
        );
        assert_eq!(
            texts(&doc, &ancestors(&doc, index(&doc, "A1x"))),
            ["A1", "A"]
        );
        assert_eq!(
            heading_of(&doc, index(&doc, "texte a2")),
            Some(index(&doc, "A2"))
        );
        assert_eq!(heading_of(&doc, 0), None);
    }

    fn walk(doc: &Document, from: &str, steps: &[Step]) -> Vec<String> {
        let mut at = (!from.is_empty()).then(|| index(doc, from));
        let mut out = Vec::new();
        for &s in steps {
            at = step(doc, at, s, |_| true);
            out.push(at.map_or("—".to_owned(), |i| doc.blocks[i].text.clone()));
        }
        out
    }

    #[test]
    fn next_and_previous_visit_every_heading() {
        let doc = parse(DOC);
        use Step::*;
        assert_eq!(
            walk(&doc, "", &[Next, Next, Next, Next, Next, Next, Next, Next]),
            ["A", "A1", "A1x", "A2", "B", "B0", "C", "—"]
        );
        assert_eq!(walk(&doc, "texte a2", &[Previous, Previous]), ["A2", "A1x"]);
        assert_eq!(walk(&doc, "préambule", &[Previous]), ["—"]);
    }

    #[test]
    fn forward_and_back_skip_subsections() {
        let doc = parse(DOC);
        use Step::*;
        assert_eq!(
            walk(&doc, "A", &[Forward, Forward, Forward]),
            ["B", "C", "—"]
        );
        assert_eq!(walk(&doc, "A1x", &[Forward, Forward]), ["A2", "B"]);
        assert_eq!(walk(&doc, "texte a", &[Forward]), ["B"]);
        assert_eq!(walk(&doc, "préambule", &[Forward]), ["A"]);
        // Arrière : frère précédent, sinon le parent.
        assert_eq!(walk(&doc, "A2", &[Back, Back, Back]), ["A1", "A", "—"]);
        assert_eq!(walk(&doc, "C", &[Back]), ["B"]);
        // Dans le texte : d'abord le titre de la section.
        assert_eq!(walk(&doc, "texte a2", &[Back, Back]), ["A2", "A1"]);
    }

    #[test]
    fn hidden_headings_are_skipped() {
        let doc = parse(DOC);
        let hidden = [index(&doc, "A1"), index(&doc, "A1x"), index(&doc, "A2")];
        let visible = |i: usize| !hidden.contains(&i);
        let a = index(&doc, "A");
        assert_eq!(
            step(&doc, Some(a), Step::Next, visible),
            Some(index(&doc, "B"))
        );
        let b = index(&doc, "B");
        assert_eq!(step(&doc, Some(b), Step::Previous, visible), Some(a));
    }
}
