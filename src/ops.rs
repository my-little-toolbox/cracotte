//! Opérations de l'éditeur sur le document, sans affichage. Les positions
//! sont en caractères (comme les curseurs d'egui), pas en octets.

use crate::document::{BlockId, Document, Kind, Link, MAX_DEPTH, MAX_LEVEL};
use crate::inline;

/// Où placer le curseur après une opération.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caret {
    pub block: BlockId,
    /// Position en caractères dans le texte du bloc.
    pub at: usize,
}

/// Demandes des raccourcis et des menus sur le bloc
/// où se trouve le curseur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// Transformer le bloc : Texte, Titre n, Case à cocher.
    SetKind(Kind),
    /// Titre plus important (`-1` : Titre 2 → Titre 1) ou moins (`+1`).
    HeadingLevel(i32),
    /// Case plus imbriquée (`+1`) ou moins (`-1`).
    Nest(i32),
    /// Cocher ou décocher.
    Toggle,
    /// Déplacer le bloc d'un cran vers le haut (`-1`) ou le bas (`+1`).
    Move(i32),
    /// Nouveau bloc vide après le bloc courant.
    Insert(NewBlock),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewBlock {
    /// Au niveau du titre courant ou du dernier titre au-dessus (1 sinon).
    Heading,
    Paragraph,
    /// À l'imbrication de la case courante (0 sinon).
    Item,
}

fn byte_at(text: &str, at: usize) -> usize {
    text.char_indices().nth(at).map_or(text.len(), |(i, _)| i)
}

fn shift(value: usize, delta: i32, min: usize, max: usize) -> usize {
    (value as i64 + i64::from(delta)).clamp(min as i64, max as i64) as usize
}

/// Applique `op` au bloc `index`, dont le curseur est en `at`. Renvoie où
/// placer le curseur si le document a changé, `None` sinon.
pub fn apply(doc: &mut Document, index: usize, at: usize, op: Op) -> Option<Caret> {
    let block = doc.blocks.get_mut(index)?;
    if !block.kind.is_text() {
        return None;
    }
    let here = Caret {
        block: block.id,
        at,
    };
    let before = block.kind;
    match op {
        Op::SetKind(kind) => {
            block.kind = match (before, kind) {
                // Garder l'état et l'imbrication d'une case déjà case.
                (Kind::Item { .. }, Kind::Item { .. }) => before,
                _ => kind,
            };
            if block.kind != Kind::Paragraph {
                block.text = block.text.replace('\n', " ");
            }
        }
        Op::HeadingLevel(delta) => {
            if let Kind::Heading(level) = before {
                block.kind = Kind::Heading(shift(level, delta, 1, MAX_LEVEL));
            }
        }
        Op::Nest(delta) => {
            if let Kind::Item { checked, depth } = before {
                block.kind = Kind::Item {
                    checked,
                    depth: shift(depth, delta, 0, MAX_DEPTH),
                };
            }
        }
        Op::Toggle => {
            if let Kind::Item { checked, depth } = before {
                block.kind = Kind::Item {
                    checked: !checked,
                    depth,
                };
            }
        }
        Op::Move(delta) => {
            let target = index as i64 + i64::from(delta);
            if target < 0 || target as usize >= doc.blocks.len() {
                return None;
            }
            doc.blocks.swap(index, target as usize);
            return Some(here);
        }
        Op::Insert(new) => return Some(insert(doc, index, new)),
    }
    (doc.blocks[index].kind != before).then_some(here)
}

fn insert(doc: &mut Document, index: usize, new: NewBlock) -> Caret {
    let kind = match new {
        NewBlock::Paragraph => Kind::Paragraph,
        NewBlock::Heading => {
            let level = doc.blocks[..=index]
                .iter()
                .rev()
                .find_map(|b| match b.kind {
                    Kind::Heading(level) => Some(level),
                    _ => None,
                });
            Kind::Heading(level.unwrap_or(1))
        }
        NewBlock::Item => Kind::Item {
            checked: false,
            depth: match doc.blocks[index].kind {
                Kind::Item { depth, .. } => depth,
                _ => 0,
            },
        },
    };
    let block = doc.new_block(kind, String::new());
    let caret = Caret {
        block: block.id,
        at: 0,
    };
    doc.blocks.insert(index + 1, block);
    caret
}

/// Entrée : coupe le bloc au curseur ; la fin part dans un nouveau bloc.
/// Une case vide redevient du texte (on sort de la liste).
pub fn split(doc: &mut Document, index: usize, at: usize) -> Option<Caret> {
    let block = doc.blocks.get_mut(index)?;
    if let Kind::Item { .. } = block.kind
        && block.text.is_empty()
    {
        block.kind = Kind::Paragraph;
        return Some(Caret {
            block: block.id,
            at: 0,
        });
    }
    let byte = byte_at(&block.text, at);
    let rest = block.text.split_off(byte);
    // Les liens suivent leur texte ; un lien coupé l'est en deux.
    let mut moved = Vec::new();
    for link in &mut block.links {
        if link.end > at {
            moved.push(Link {
                start: link.start.max(at) - at,
                end: link.end - at,
                target: link.target.clone(),
            });
            link.end = link.end.min(at);
        }
    }
    block.links.retain(|l| l.start < l.end);
    let kind = match block.kind {
        Kind::Item { depth, .. } => Kind::Item {
            checked: false,
            depth,
        },
        _ => Kind::Paragraph,
    };
    let mut new = doc.new_block(kind, rest);
    new.links = moved;
    let caret = Caret {
        block: new.id,
        at: 0,
    };
    doc.blocks.insert(index + 1, new);
    Some(caret)
}

/// Retour arrière en début de bloc : un titre ou une case redevient du texte ;
/// un paragraphe rejoint le bloc de texte précédent.
pub fn join_previous(doc: &mut Document, index: usize) -> Option<Caret> {
    let block = doc.blocks.get_mut(index)?;
    if block.kind != Kind::Paragraph {
        block.kind = Kind::Paragraph;
        return Some(Caret {
            block: block.id,
            at: 0,
        });
    }
    let previous = index.checked_sub(1)?;
    if !doc.blocks[previous].kind.is_text() {
        return None;
    }
    let removed = doc.blocks.remove(index);
    Some(append(&mut doc.blocks[previous], removed))
}

/// Suppr en fin de bloc : le bloc de texte suivant rejoint celui-ci.
pub fn join_next(doc: &mut Document, index: usize) -> Option<Caret> {
    let next = index + 1;
    if !doc.blocks.get(next)?.kind.is_text() || !doc.blocks[index].kind.is_text() {
        return None;
    }
    let removed = doc.blocks.remove(next);
    Some(append(&mut doc.blocks[index], removed))
}

/// Ajoute le texte et les liens de `removed` à la fin de `target` ; le
/// curseur va à la jonction.
fn append(target: &mut crate::document::Block, removed: crate::document::Block) -> Caret {
    let at = target.text.chars().count();
    target.text.push_str(&joinable(target.kind, &removed.text));
    target.links.extend(removed.links.into_iter().map(|l| Link {
        start: l.start + at,
        end: l.end + at,
        target: l.target,
    }));
    Caret {
        block: target.id,
        at,
    }
}

/// Remplace les caractères `start..end` du bloc `index` par `text` et pose
/// sur ce texte un lien vers `target` (les liens qu'il recouvre
/// disparaissent). Sert à créer un lien (`start == end` : insertion au
/// curseur ; sinon sur la sélection) comme à le modifier. Le curseur va
/// après le lien.
pub fn set_link(
    doc: &mut Document,
    index: usize,
    (start, end): (usize, usize),
    text: &str,
    target: &str,
) -> Option<Caret> {
    let block = doc.blocks.get_mut(index)?;
    let target = target.trim();
    if !block.kind.is_text() || target.is_empty() || text.is_empty() || start > end {
        return None;
    }
    let text = if block.kind == Kind::Paragraph {
        text.to_owned()
    } else {
        text.replace('\n', " ")
    };
    let old = block.text.clone();
    let (from, to) = (byte_at(&old, start), byte_at(&old, end));
    block.text = format!("{}{text}{}", &old[..from], &old[to..]);
    inline::adjust(&old, &block.text, &mut block.links);
    let end = start + text.chars().count();
    inline::put(
        &mut block.links,
        Link {
            start,
            end,
            target: target.to_owned(),
        },
    );
    Some(Caret {
        block: block.id,
        at: end,
    })
}

/// Retire le lien sous le curseur `at` ; son texte reste.
pub fn remove_link(doc: &mut Document, index: usize, at: usize) -> bool {
    let Some(block) = doc.blocks.get_mut(index) else {
        return false;
    };
    match block.link_at(at) {
        Some(link) => {
            block.links.remove(link);
            true
        }
        None => false,
    }
}

/// Titres et cases tiennent sur une ligne.
fn joinable(kind: Kind, text: &str) -> String {
    if kind == Kind::Paragraph {
        text.to_owned()
    } else {
        text.replace('\n', " ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn texts(doc: &Document) -> Vec<(Kind, &str)> {
        doc.blocks
            .iter()
            .map(|b| (b.kind, b.text.as_str()))
            .collect()
    }

    #[test]
    fn enter_splits_at_the_caret_and_continues_a_list() {
        let mut doc = parse("* Titré\n- [x] pommes poires\n");
        let caret = split(&mut doc, 1, 7).unwrap();
        let item = Kind::Item {
            checked: false,
            depth: 0,
        };
        assert_eq!(texts(&doc)[2], (item, "poires"));
        assert_eq!(
            caret,
            Caret {
                block: doc.blocks[2].id,
                at: 0
            }
        );
        // Après un titre (coupé après « Tit », lettre accentuée comprise) : du texte.
        split(&mut doc, 0, 4).unwrap();
        assert_eq!(texts(&doc)[0], (Kind::Heading(1), "Titr"));
        assert_eq!(texts(&doc)[1], (Kind::Paragraph, "é"));
    }

    #[test]
    fn enter_on_an_empty_item_leaves_the_list() {
        let mut doc = parse("- [ ] un\n- [ ] \n");
        split(&mut doc, 1, 0).unwrap();
        assert_eq!(doc.blocks.len(), 2);
        assert_eq!(doc.blocks[1].kind, Kind::Paragraph);
    }

    #[test]
    fn backspace_first_turns_a_heading_into_text_then_joins() {
        let mut doc = parse("un\n\n* deux\n");
        let caret = join_previous(&mut doc, 1).unwrap();
        assert_eq!(texts(&doc)[1], (Kind::Paragraph, "deux"));
        assert_eq!(caret.at, 0);
        let caret = join_previous(&mut doc, 1).unwrap();
        assert_eq!(texts(&doc), vec![(Kind::Paragraph, "undeux")]);
        assert_eq!(
            caret,
            Caret {
                block: doc.blocks[0].id,
                at: 2
            }
        );
        assert_eq!(join_previous(&mut doc, 0), None);
    }

    #[test]
    fn a_paragraph_joined_to_a_heading_loses_its_line_breaks() {
        let mut doc = parse("* A\nb\nc\n");
        join_next(&mut doc, 0).unwrap();
        assert_eq!(texts(&doc), vec![(Kind::Heading(1), "Ab c")]);
    }

    #[test]
    fn levels_stay_within_bounds_and_moves_swap() {
        let mut doc = parse("** A\n- [x] b\n");
        assert!(apply(&mut doc, 0, 0, Op::HeadingLevel(-1)).is_some());
        assert_eq!(doc.blocks[0].kind, Kind::Heading(1));
        assert_eq!(apply(&mut doc, 0, 0, Op::HeadingLevel(-1)), None);
        // Un titre n'a pas d'imbrication, une case pas de niveau.
        assert_eq!(apply(&mut doc, 0, 0, Op::Nest(1)), None);
        assert_eq!(apply(&mut doc, 1, 0, Op::HeadingLevel(1)), None);
        apply(&mut doc, 1, 0, Op::Nest(1));
        apply(&mut doc, 1, 0, Op::Toggle);
        assert_eq!(
            doc.blocks[1].kind,
            Kind::Item {
                checked: false,
                depth: 1
            }
        );
        assert!(apply(&mut doc, 1, 0, Op::Move(-1)).is_some());
        assert_eq!(doc.blocks[0].text, "b");
        assert_eq!(apply(&mut doc, 0, 0, Op::Move(-1)), None);
    }

    #[test]
    fn inserted_blocks_follow_the_current_level() {
        let mut doc = parse("** A\ntexte\n  - [x] b\n");
        let caret = apply(&mut doc, 1, 0, Op::Insert(NewBlock::Heading)).unwrap();
        assert_eq!(doc.blocks[2].kind, Kind::Heading(2));
        assert_eq!(
            caret,
            Caret {
                block: doc.blocks[2].id,
                at: 0
            }
        );
        apply(&mut doc, 3, 0, Op::Insert(NewBlock::Item));
        assert_eq!(
            doc.blocks[4].kind,
            Kind::Item {
                checked: false,
                depth: 1
            }
        );
        apply(&mut doc, 4, 0, Op::Insert(NewBlock::Paragraph));
        assert_eq!(texts(&doc)[5], (Kind::Paragraph, ""));
    }

    #[test]
    fn links_follow_splits_and_joins() {
        let mut doc = parse("voir [la doc](doc://index) ici\n\nfin [x](crac://x.crac)\n");
        split(&mut doc, 0, 8).unwrap();
        assert_eq!(doc.blocks[0].text, "voir la ");
        assert_eq!(doc.blocks[0].links[0].end, 8);
        assert_eq!(doc.blocks[1].text, "doc ici");
        assert_eq!(
            (doc.blocks[1].links[0].start, doc.blocks[1].links[0].end),
            (0, 3)
        );
        join_previous(&mut doc, 2).unwrap();
        let joined = &doc.blocks[1];
        assert_eq!(joined.text, "doc icifin x");
        assert_eq!((joined.links[1].start, joined.links[1].end), (11, 12));
    }

    #[test]
    fn links_are_created_on_the_caret_or_the_selection_then_removed() {
        let mut doc = parse("Lire la notice.\n");
        // Au curseur : le texte du lien est inséré.
        let caret = set_link(&mut doc, 0, (5, 5), "vite ", "https://e.fr").unwrap();
        assert_eq!(doc.blocks[0].text, "Lire vite la notice.");
        assert_eq!(caret.at, 10);
        // Sur une sélection : « notice » devient un lien, le premier reste.
        set_link(&mut doc, 0, (13, 19), "notice", "doc://index").unwrap();
        assert_eq!(doc.blocks[0].links.len(), 2);
        assert_eq!(
            crate::serialize(&doc),
            "Lire [vite ](https://e.fr)la [notice](doc://index).\n"
        );
        // Modifier : texte et cible remplacés.
        set_link(&mut doc, 0, (13, 19), "mode d'emploi", "doc://aide").unwrap();
        assert_eq!(doc.blocks[0].text, "Lire vite la mode d'emploi.");
        assert!(remove_link(&mut doc, 0, 15));
        assert!(!remove_link(&mut doc, 0, 15));
        assert_eq!(doc.blocks[0].links.len(), 1);
        assert_eq!(set_link(&mut doc, 0, (0, 0), "x", "  "), None);
    }

    #[test]
    fn a_paragraph_made_a_heading_fits_on_one_line() {
        let mut doc = parse("a\nb\n");
        apply(&mut doc, 0, 0, Op::SetKind(Kind::Heading(2)));
        assert_eq!(texts(&doc), vec![(Kind::Heading(2), "a b")]);
    }
}
