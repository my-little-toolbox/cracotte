//! Instructions `@…` d'un document : lignes cachées du fichier qui disent
//! comment l'afficher ou le configurer (voir `docs/format/instructions.md`). Une
//! instruction est un bloc `Kind::Directive` : collée sous un bloc, elle le
//! concerne (`local`) ; en tête ou après une ligne vide, elle concerne le
//! document.
//!
//! Une instruction simple tient sur une ligne, `@nom valeur` ; une
//! instruction à clefs sur plusieurs lignes qui se suivent, `@api.url …`,
//! `@api.method …` : elle se modifie par un formulaire, une ligne par clef.
//!
//! L'état d'affichage (`fold`, `cursor`) est tenu par l'éditeur : repris à
//! l'ouverture (`read_view`) et réécrit dans le document avant
//! l'enregistrement (`sync_view`). Il ne rend pas le document modifié
//! (`serialize_content`).

use std::collections::BTreeSet;

use crate::document::{Block, BlockId, Document, Kind};
use crate::fold::Folds;
use crate::ops::Caret;

/// Repli d'un titre, sous lui : `@fold closed` (section repliée) ou
/// `@fold children` (sous-titres seulement). Rien pour une section dépliée.
pub(crate) const FOLD: &str = "fold";
/// Position du curseur, en tête du document : `@cursor 3:12`, douze
/// caractères dans le troisième bloc de texte.
pub(crate) const CURSOR: &str = "cursor";

const CLOSED: &str = "closed";
const CHILDREN: &str = "children";

/// Une instruction lue dans le texte d'un bloc `Kind::Directive`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Instruction {
    /// Nom, sans clef : `api` pour `@api.url`.
    pub name: String,
    /// Valeur de `@nom valeur` (`None` : seulement des clefs).
    pub value: Option<String>,
    /// Clefs de `@nom.clef valeur`, dans l'ordre du fichier.
    pub keys: Vec<(String, String)>,
}

/// `nom` et `valeur` d'une ligne `nom valeur`.
fn split(line: &str) -> (&str, &str) {
    let (name, value) = line.split_once(' ').unwrap_or((line, ""));
    (name, value.trim())
}

/// Nom sans clef de `nom.clef`.
fn base(name: &str) -> &str {
    name.split_once('.').map_or(name, |(base, _)| base)
}

impl Instruction {
    pub fn read(text: &str) -> Self {
        let mut out = Self::default();
        for (n, line) in text.lines().enumerate() {
            let (name, value) = split(line.trim());
            if n == 0 {
                out.name = base(name).to_owned();
            }
            match name.split_once('.') {
                Some((_, key)) => out.keys.push((key.to_owned(), value.to_owned())),
                None if out.value.is_none() => out.value = Some(value.to_owned()),
                None => {}
            }
        }
        out
    }

    /// Texte du bloc : une ligne pour la valeur, une par clef.
    pub fn write(&self) -> String {
        let line = |name: String, value: &str| {
            let value = value.replace('\n', " ");
            let value = value.trim();
            if value.is_empty() {
                name
            } else {
                format!("{name} {value}")
            }
        };
        let mut lines = Vec::new();
        if self.value.is_some() || self.keys.is_empty() {
            lines.push(line(self.name.clone(), self.value.as_deref().unwrap_or("")));
        }
        for (key, value) in &self.keys {
            lines.push(line(format!("{}.{key}", self.name), value));
        }
        lines.join("\n")
    }

    /// Instruction d'affichage, tenue par l'éditeur (pas de formulaire).
    pub fn is_view(&self) -> bool {
        is_view_name(&self.name)
    }
}

/// Texte affiché d'une instruction (Ctrl+D @) : ses lignes comme dans le
/// fichier, `@` compris.
pub fn display(text: &str) -> String {
    text.lines()
        .map(|line| format!("@{line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// L'instruction du texte `text` (première ligne) porte le nom de `name`
/// (clef comprise ou non) : une clef qui suit s'y ajoute.
pub(crate) fn same_instruction(text: &str, name: &str) -> bool {
    let first = text.lines().next().unwrap_or("");
    base(split(first).0) == base(name)
}

/// Nom (sans clef) de l'instruction du bloc ; `None` pour un autre bloc.
pub(crate) fn name_of(block: &Block) -> Option<&str> {
    if block.kind.is_text() {
        return None;
    }
    let first = block.text.lines().next().unwrap_or("");
    Some(base(split(first).0))
}

/// Instruction d'affichage (`fold`, `cursor`), qui ne rend pas le document
/// modifié.
pub fn is_view(block: &Block) -> bool {
    name_of(block).is_some_and(is_view_name)
}

/// `fold` et `cursor` : l'état d'affichage.
fn is_view_name(name: &str) -> bool {
    matches!(name, FOLD | CURSOR)
}

fn value_of(block: &Block) -> &str {
    split(block.text.lines().next().unwrap_or("").trim()).1
}

/// Repli voulu pour le titre `id` (`None` : déplié).
fn fold_value(folds: &Folds, id: BlockId) -> Option<&'static str> {
    if folds.sections.contains(&id) {
        Some(CLOSED)
    } else if folds.bodies.contains(&id) {
        Some(CHILDREN)
    } else {
        None
    }
}

/// `3:12` pour le curseur, `None` au début du document (rien à écrire) ou
/// hors d'un bloc de texte.
fn cursor_value(doc: &Document, caret: Caret) -> Option<Option<String>> {
    let number = doc
        .blocks
        .iter()
        .filter(|b| b.kind.is_text())
        .position(|b| b.id == caret.block)?
        + 1;
    let written = (number, caret.at) != (1, 0);
    Some(written.then(|| format!("{number}:{}", caret.at)))
}

/// Repli et curseur enregistrés dans le document (à l'ouverture).
pub fn read_view(doc: &Document) -> (Folds, Option<Caret>) {
    let mut folds = Folds::default();
    let mut caret = None;
    for (index, block) in doc.blocks.iter().enumerate() {
        match name_of(block) {
            Some(FOLD) => {
                let Some(owner) = doc.owner(index).filter(|&o| doc.section(o).is_some()) else {
                    continue;
                };
                let id = doc.blocks[owner].id;
                match value_of(block) {
                    CLOSED => {
                        folds.sections.insert(id);
                    }
                    CHILDREN => {
                        folds.bodies.insert(id);
                    }
                    _ => {}
                }
            }
            Some(CURSOR) if !block.kind.is_local() && caret.is_none() => {
                caret = read_cursor(doc, value_of(block));
            }
            _ => {}
        }
    }
    (folds, caret)
}

fn read_cursor(doc: &Document, value: &str) -> Option<Caret> {
    let (number, at) = value.split_once(':')?;
    let number: usize = number.trim().parse().ok()?;
    let at: usize = at.trim().parse().ok()?;
    let block = doc
        .blocks
        .iter()
        .filter(|b| b.kind.is_text())
        .nth(number.checked_sub(1)?)?;
    Some(Caret {
        block: block.id,
        at: at.min(block.text.chars().count()),
    })
}

/// Réécrit dans le document l'état d'affichage : `@fold` sous chaque titre
/// replié (et seulement eux), `@cursor` en tête. `caret` : `None` ou hors
/// d'un bloc de texte (sur une instruction affichée), le curseur enregistré
/// ne change pas. Les blocs déjà justes gardent leur identifiant. Vrai si
/// le document a changé.
pub fn sync_view(doc: &mut Document, folds: &Folds, caret: Option<Caret>) -> bool {
    let mut changed = false;
    // Titres dont l'instruction de repli est déjà la bonne.
    let mut kept: BTreeSet<BlockId> = BTreeSet::new();
    let mut index = 0;
    while index < doc.blocks.len() {
        if name_of(&doc.blocks[index]) == Some(FOLD) {
            let owner = doc
                .owner(index)
                .filter(|&o| doc.section(o).is_some())
                .map(|o| doc.blocks[o].id);
            let right = owner.is_some_and(|id| {
                fold_value(folds, id) == Some(value_of(&doc.blocks[index]))
                    && doc.blocks[index].text.lines().count() == 1
                    && kept.insert(id)
            });
            if !right {
                doc.blocks.remove(index);
                changed = true;
                continue;
            }
        }
        index += 1;
    }
    let mut index = 0;
    while index < doc.blocks.len() {
        let id = doc.blocks[index].id;
        if doc.section(index).is_some()
            && !kept.contains(&id)
            && let Some(value) = fold_value(folds, id)
        {
            let block = doc.new_block(Kind::Directive { local: true }, format!("{FOLD} {value}"));
            doc.blocks.insert(index + 1, block);
            changed = true;
        }
        index += 1;
    }

    let Some(wanted) = caret.and_then(|c| cursor_value(doc, c)) else {
        return changed;
    };
    let mut found = false;
    let mut index = 0;
    while index < doc.blocks.len() {
        let block = &doc.blocks[index];
        if name_of(block) == Some(CURSOR) && !block.kind.is_local() {
            match &wanted {
                Some(value) if !found => {
                    found = true;
                    let text = format!("{CURSOR} {value}");
                    if doc.blocks[index].text != text {
                        doc.blocks[index].text = text;
                        changed = true;
                    }
                }
                _ => {
                    doc.blocks.remove(index);
                    changed = true;
                    continue;
                }
            }
        }
        index += 1;
    }
    if let (Some(value), false) = (wanted, found) {
        let block = doc.new_block(
            Kind::Directive { local: false },
            format!("{CURSOR} {value}"),
        );
        doc.blocks.insert(0, block);
        changed = true;
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{parse, serialize};

    #[test]
    fn keys_of_one_instruction_are_read_together() {
        let doc = parse("@api.url https://exemple.fr\n@api.method GET\n@autre x\n");
        assert_eq!(
            doc.blocks[0].text,
            "api.url https://exemple.fr\napi.method GET"
        );
        assert_eq!(doc.blocks[1].text, "autre x");
        let api = Instruction::read(&doc.blocks[0].text);
        assert_eq!(api.name, "api");
        assert_eq!(api.value, None);
        assert_eq!(
            api.keys,
            [
                ("url".to_owned(), "https://exemple.fr".to_owned()),
                ("method".to_owned(), "GET".to_owned())
            ]
        );
        assert_eq!(api.write(), doc.blocks[0].text);
        let simple = Instruction::read("logo");
        assert_eq!(simple.value.as_deref(), Some(""));
        assert_eq!(simple.write(), "logo");
    }

    #[test]
    fn a_blank_line_decides_whether_an_instruction_is_local() {
        let doc = parse("@a 1\n@b 2\n\n* T\n@c 3\ntexte\n@d 4\n\n@e 5\n");
        let local: Vec<(&str, bool)> = doc
            .blocks
            .iter()
            .filter(|b| !b.kind.is_text())
            .map(|b| (b.text.as_str(), b.kind.is_local()))
            .collect();
        assert_eq!(
            local,
            [
                ("a 1", false),
                ("b 2", false),
                ("c 3", true),
                ("d 4", true),
                ("e 5", false)
            ]
        );
        assert_eq!(doc.owner(3), Some(2));
        assert_eq!(doc.owner(5), Some(4));
        assert_eq!(serialize(&parse(&serialize(&doc))), serialize(&doc));
        assert_eq!(parse(&serialize(&doc)), doc);
    }

    #[test]
    fn folds_and_cursor_are_written_and_read_back() {
        let mut doc = parse("@title T\n\n* A\ntexte\n** B\nplus\n* C\n- [ ] x\n");
        let (a, b, x) = (doc.blocks[0].id, doc.blocks[2].id, doc.blocks[5].id);
        let content = crate::parse::serialize_content(&doc);
        let folds = Folds {
            sections: [a].into(),
            bodies: [b].into(),
        };
        let caret = Caret { block: x, at: 1 };
        assert!(sync_view(&mut doc, &folds, Some(caret)));
        // Déjà à jour : rien ne change, les identifiants restent.
        let before = doc.clone();
        assert!(!sync_view(&mut doc, &folds, Some(caret)));
        assert_eq!(doc, before);
        let text = serialize(&doc);
        assert_eq!(
            text,
            "@title T\n@cursor 6:1\n\n* A\n@fold closed\ntexte\n\n** B\n@fold children\nplus\n\n* C\n- [ ] x\n"
        );
        // L'état d'affichage ne compte pas dans le contenu.
        assert_eq!(crate::parse::serialize_content(&doc), content);
        let read = parse(&text);
        let (read_folds, read_caret) = read_view(&read);
        assert_eq!(read_folds.sections.len(), 1);
        assert!(read_folds.sections.contains(&read.blocks[1].id));
        assert!(read_folds.bodies.contains(&read.blocks[4].id));
        let caret = read_caret.unwrap();
        assert_eq!(read.blocks[read.index_of(caret.block).unwrap()].text, "x");
        assert_eq!(caret.at, 1);
        // Tout déplié, curseur au début : plus rien d'écrit.
        let first = doc.blocks.iter().find(|b| b.kind.is_text()).unwrap().id;
        let start = Caret {
            block: first,
            at: 0,
        };
        assert!(sync_view(&mut doc, &Folds::default(), Some(start)));
        assert_eq!(serialize(&doc), content);
    }

    #[test]
    fn a_block_moves_and_splits_with_its_instructions() {
        let mut doc = parse("* A\n@fold closed\n* B\n@x 1\n");
        // B monte au-dessus de A, avec son instruction.
        crate::ops::apply(&mut doc, 2, 0, crate::ops::Op::Move(-1)).unwrap();
        assert_eq!(serialize(&doc), "* B\n@x 1\n* A\n@fold closed\n");
        // Entrée à la fin d'un titre : le nouveau bloc va après ses
        // instructions.
        crate::ops::split(&mut doc, 0, 1).unwrap();
        assert!(doc.blocks[1].kind.is_local());
        assert_eq!(doc.blocks[2].kind, Kind::Paragraph);
    }

    #[test]
    fn instructions_do_not_cut_a_list() {
        let doc = parse("- [ ] a\n@x 1\n  - [x] b\n");
        assert_eq!(doc.item_parent(2), Some(0));
        assert_eq!(doc.item_children(0), vec![2]);
    }
}
