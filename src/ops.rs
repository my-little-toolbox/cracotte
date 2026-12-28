//! Opérations de l'éditeur sur le document, sans affichage. Les positions
//! sont en caractères (comme les curseurs d'egui), pas en octets.

use crate::date::{Date, Timestamp, Unit};
use crate::document::{
    Block, BlockId, Document, Kind, Link, MAX_DEPTH, MAX_LEVEL, Mark, Marker, Plan, Priority, Span,
    Stamp, Style, TodoState,
};
use crate::{inline, picture};

mod tables;
pub use tables::*;

/// Où placer le curseur après une opération.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caret {
    pub block: BlockId,
    /// Position en caractères dans le texte du bloc.
    pub at: usize,
}

impl Caret {
    /// À la fin du texte de `block`.
    pub fn end_of(block: &Block) -> Self {
        Self {
            block: block.id,
            at: block.text.chars().count(),
        }
    }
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
    /// Cocher ou décocher une case, avec les cases qui en dépendent ; les
    /// cases dont elle dépend sont cochées si toutes leurs cases le sont.
    Toggle,
    /// Titre : sans état → À FAIRE → FAIT → sans état.
    CycleTodo,
    /// Titre : poser ou retirer un état.
    SetTodo(Option<TodoState>),
    /// Titre : poser ou retirer une priorité.
    SetPriority(Option<Priority>),
    /// Titre : priorité plus haute (`-1`) ou plus basse (`+1`).
    ShiftPriority(i32),
    /// Titre : avancement en pourcentage ou en fraction.
    TogglePercent,
    /// Date sous le curseur, sinon date prévue ou échéance de l'entrée :
    /// un jour plus tard (`1`) ou plus tôt (`-1`).
    ShiftDate(i32),
    /// Date sous le curseur : active ↔ inactive.
    ToggleStampActive,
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
    // Une image se déplace et reçoit un bloc après elle, rien d'autre.
    let image_op = matches!(op, Op::Move(_) | Op::Insert(_));
    if !(block.kind.is_text() || block.kind == Kind::Image && image_op) {
        return None;
    }
    // Un tableau se déplace, reçoit un bloc après lui, et ses dates
    // changent ; il ne se transforme pas (ses cellules ne sont pas du
    // texte suivi).
    let stamp_op = matches!(op, Op::ShiftDate(_) | Op::ToggleStampActive);
    if block.kind == Kind::Table && !(image_op || stamp_op) {
        return None;
    }
    let here = Caret {
        block: block.id,
        at,
    };
    let before = (block.kind, block.task);
    let heading = matches!(block.kind, Kind::Heading(_));
    match op {
        Op::SetKind(kind) => {
            block.kind = match (before.0, kind) {
                // Garder l'imbrication d'un élément déjà de liste, et l'état
                // d'une case qui reste case.
                (
                    Kind::Item {
                        checked,
                        depth,
                        marker: old,
                    },
                    Kind::Item { marker, .. },
                ) => Kind::Item {
                    checked: checked && old == marker,
                    depth,
                    marker,
                },
                _ => kind,
            };
            // État, priorité et étiquettes n'existent que sur un titre.
            if !matches!(block.kind, Kind::Heading(_)) {
                block.clear_heading_data();
            }
            if !(block.kind == Kind::Paragraph || block.kind.is_quoted()) {
                block.text = block.text.replace('\n', " ");
                block.settle_marks();
            }
            if block.kind != Kind::Code {
                block.lang.clear();
            }
        }
        Op::HeadingLevel(delta) => {
            if let Kind::Heading(level) = before.0 {
                block.kind = Kind::Heading(shift(level, delta, 1, MAX_LEVEL));
            }
        }
        Op::Nest(delta) => {
            if let Kind::Item {
                checked,
                depth,
                marker,
            } = before.0
            {
                block.kind = Kind::Item {
                    checked,
                    depth: shift(depth, delta, 0, MAX_DEPTH),
                    marker,
                };
            }
        }
        Op::Toggle => return toggle_item(doc, index).then_some(here),
        Op::ShiftDate(delta) => {
            return shift_date(doc, index, at, delta).map(|at| Caret { at, ..here });
        }
        Op::ToggleStampActive => {
            let stamp = block.stamp_at(at)?;
            let mut time = block.stamps[stamp].time;
            time.active = !time.active;
            let range = (block.stamps[stamp].start, block.stamps[stamp].end);
            return set_stamp(doc, index, range, time).map(|c| Caret { at, ..c });
        }
        Op::CycleTodo if heading => block.task.state = TodoState::cycle(block.task.state),
        Op::SetTodo(state) if heading => block.task.state = state,
        Op::SetPriority(priority) if heading => block.task.priority = priority,
        Op::ShiftPriority(delta) if heading => {
            block.task.priority = Priority::shift(block.task.priority, delta);
        }
        Op::TogglePercent if heading => block.task.percent = !block.task.percent,
        Op::CycleTodo
        | Op::SetTodo(_)
        | Op::SetPriority(_)
        | Op::ShiftPriority(_)
        | Op::TogglePercent => return None,
        Op::Move(delta) => {
            // Le bloc passe par-dessus son voisin, chacun avec ses
            // instructions locales.
            let end = doc.attached_end(index);
            let (first, middle, last) = if delta < 0 {
                let mut start = index.checked_sub(1)?;
                while doc.blocks[start].kind.is_local() {
                    start = start.checked_sub(1)?;
                }
                (start, index, end)
            } else {
                if end >= doc.blocks.len() {
                    return None;
                }
                (index, end, doc.attached_end(end))
            };
            doc.blocks[first..last].rotate_left(middle - first);
            let moved = doc.index_of(here.block)?;
            refresh(doc, first);
            refresh(doc, moved);
            refresh(doc, last - 1);
            return Some(here);
        }
        Op::Insert(new) => {
            let caret = insert(doc, index, new);
            if let Some(inserted) = doc.index_of(caret.block) {
                refresh(doc, inserted);
            }
            return Some(caret);
        }
    }
    let block = &doc.blocks[index];
    let changed = (block.kind, block.task) != before;
    if changed {
        match op {
            Op::CycleTodo | Op::SetTodo(_) => {
                repeat_if_done(doc, index, Date::today());
                update_task_states(doc, index);
            }
            // Structure changée : listes et sections autour.
            Op::SetKind(_) | Op::HeadingLevel(_) | Op::Nest(_) => refresh(doc, index),
            _ => {}
        }
    }
    changed.then_some(here)
}

/// Après un changement de structure autour du bloc `index` (case ajoutée,
/// retirée, déplacée, imbriquée ; titre ajouté ou changé de niveau) : les
/// cases et les titres tâches au-dessus du bloc et de ses voisins suivent
/// ce qu'ils contiennent désormais, de niveau en niveau jusqu'en haut.
pub(crate) fn refresh(doc: &mut Document, index: usize) {
    for i in index.saturating_sub(1)..=index + 1 {
        if i < doc.blocks.len() {
            update_item_parents(doc, i);
            update_task_states(doc, i);
        }
    }
}

/// Chaque case au-dessus de la case `index` est cochée si toutes les
/// siennes le sont, décochée sinon, de proche en proche. Une puce ou un
/// numéro, ou une case sans case en dessous, ne change pas.
fn update_item_parents(doc: &mut Document, index: usize) {
    let mut child = index;
    while let Some(parent) = doc.item_parent(child) {
        let progress = doc.item_progress(parent);
        if progress.total > 0
            && let Kind::Item {
                checked,
                marker: Marker::Check,
                ..
            } = &mut doc.blocks[parent].kind
        {
            *checked = progress.is_complete();
        }
        child = parent;
    }
}

/// Titre dont la section contient directement le bloc `index` (le plus
/// proche au-dessus, de niveau inférieur s'il est lui-même un titre).
fn parent_heading(doc: &Document, index: usize) -> Option<usize> {
    let below = match doc.blocks.get(index)?.kind {
        Kind::Heading(level) => level,
        _ => MAX_LEVEL + 1,
    };
    (0..index)
        .rev()
        .find(|&i| matches!(doc.blocks[i].kind, Kind::Heading(level) if level < below))
}

/// Après un changement d'avancement au bloc `index` : chaque titre tâche
/// au-dessus passe à FAIT quand tout ce qu'il compte est fait, et repasse à
/// À FAIRE sinon (de proche en proche : un titre devenu FAIT compte dans
/// l'avancement de celui qui le contient). Les titres sans état, ou sans
/// rien à compter, ne changent pas.
pub(crate) fn update_task_states(doc: &mut Document, index: usize) {
    let mut child = index;
    while let Some(heading) = parent_heading(doc, child) {
        if doc.blocks[heading].task.state.is_some()
            && let Some(section) = doc.section(heading)
        {
            let progress = doc.progress(section);
            if progress.total > 0 {
                doc.blocks[heading].task.state = Some(if progress.is_complete() {
                    TodoState::Done
                } else {
                    TodoState::Todo
                });
            }
        }
        child = heading;
    }
}

/// Coche ou décoche la case `index` et les cases qui en dépendent ; chaque
/// case dont elle dépend est ensuite cochée si toutes les siennes le sont,
/// décochée sinon (comme les listes à cocher d'Org). Faux si `index` n'est
/// pas une case.
pub(crate) fn toggle_item(doc: &mut Document, index: usize) -> bool {
    let Some(Kind::Item {
        checked,
        depth,
        marker: Marker::Check,
    }) = doc.blocks.get(index).map(|b| b.kind)
    else {
        return false;
    };
    let value = !checked;
    for (offset, block) in doc.blocks[index..].iter_mut().enumerate() {
        match &mut block.kind {
            Kind::Item {
                checked,
                depth: d,
                marker,
            } if offset == 0 || *d > depth => {
                if *marker == Marker::Check {
                    *checked = value;
                }
            }
            Kind::Directive { local: true } => {}
            _ => break,
        }
    }
    update_item_parents(doc, index);
    update_task_states(doc, index);
    true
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
        // Un élément de même nature que celui du curseur, sinon une case.
        NewBlock::Item => match doc.blocks[index].kind {
            Kind::Item { depth, marker, .. } => Kind::Item {
                checked: false,
                depth,
                marker,
            },
            _ => Kind::Item {
                checked: false,
                depth: 0,
                marker: Marker::Check,
            },
        },
    };
    let block = doc.new_block(kind, String::new());
    let caret = Caret {
        block: block.id,
        at: 0,
    };
    // Après les instructions du bloc courant, qui restent les siennes.
    let at = doc.attached_end(index);
    doc.blocks.insert(at, block);
    caret
}

/// Insère l'image `text` (texte d'un bloc image, voir `picture`) après le
/// bloc `index` et ses instructions ; le curseur va sur elle. Un
/// paragraphe vide qui avait le curseur laisse sa place à l'image.
pub fn insert_image(doc: &mut Document, index: usize, text: String) -> Caret {
    let block = doc.new_block(Kind::Image, text);
    let caret = Caret {
        block: block.id,
        at: 0,
    };
    let empty = doc
        .blocks
        .get(index)
        .is_some_and(|b| b.kind == Kind::Paragraph && b.text.is_empty());
    if empty && doc.attached_end(index) == index + 1 {
        doc.blocks[index] = block;
    } else {
        let at = doc.attached_end(index).min(doc.blocks.len());
        doc.blocks.insert(at, block);
    }
    caret
}

/// Bloc de code en langage `lang` (`code::normalize`) : le bloc `index`
/// change de langage s'il est déjà du code, devient du code s'il est un
/// paragraphe vide, sinon un bloc de code vide s'insère après lui (et ses
/// instructions). Le curseur va dans le code ; vrai si le document a
/// changé.
pub fn set_code(doc: &mut Document, index: usize, lang: &str) -> Option<(Caret, bool)> {
    let block = doc.blocks.get_mut(index)?;
    let here = |block: &Block| Caret {
        block: block.id,
        at: 0,
    };
    if block.kind == Kind::Code {
        let changed = block.lang != lang;
        block.lang = lang.to_owned();
        return Some((here(block), changed));
    }
    if block.kind == Kind::Paragraph && block.text.is_empty() {
        block.kind = Kind::Code;
        block.lang = lang.to_owned();
        return Some((here(block), true));
    }
    let mut new = doc.new_block(Kind::Code, String::new());
    new.lang = lang.to_owned();
    let caret = here(&new);
    let at = doc.attached_end(index);
    doc.blocks.insert(at, new);
    Some((caret, true))
}

/// Paragraphe vide avant le bloc `index` (sortir par ↑ d'un bloc de code
/// en tête du document) ; le curseur y va.
pub fn insert_paragraph_before(doc: &mut Document, index: usize) -> Caret {
    let block = doc.new_block(Kind::Paragraph, String::new());
    let caret = Caret {
        block: block.id,
        at: 0,
    };
    doc.blocks.insert(index.min(doc.blocks.len()), block);
    caret
}

/// Début de la ligne du caractère `at` (en caractères) dans `chars`.
fn line_start(chars: &[char], at: usize) -> usize {
    chars[..at.min(chars.len())]
        .iter()
        .rposition(|&c| c == '\n')
        .map_or(0, |i| i + 1)
}

/// Entrée dans le bloc de code `index`, curseur en `at` : une ligne de plus,
/// indentée comme celle du curseur (d'un cran de plus après `{`, `(`, `[`
/// ou `:` en fin de ligne). On sort du bloc par les flèches, jamais par
/// Entrée : une ligne vide sépare deux groupes d'instructions.
pub fn code_enter(doc: &mut Document, index: usize, at: usize) -> Option<Caret> {
    let block = doc.blocks.get_mut(index).filter(|b| b.kind == Kind::Code)?;
    let chars: Vec<char> = block.text.chars().collect();
    let at = at.min(chars.len());
    let start = line_start(&chars, at);
    let line: String = chars[start..at].iter().collect();
    let mut indent: String = line
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    if line.trim_end().ends_with(['{', '(', '[', ':']) {
        indent.push_str(&crate::code::indent_unit(&block.text, &block.lang));
    }
    let insert = format!("\n{indent}");
    block.text.insert_str(byte_at(&block.text, at), &insert);
    Some(Caret {
        block: block.id,
        at: at + insert.chars().count(),
    })
}

/// Tab (`delta` 1) ou Maj+Tab (`-1`) dans le bloc de code `index`, sur la
/// sélection `start..end` (caractères ; vide : le curseur). Sans sélection,
/// Tab insère une indentation au curseur ; sinon chaque ligne touchée gagne
/// ou perd un cran (`code::indent_unit`). Renvoie la nouvelle sélection, si
/// le texte a changé.
pub fn code_indent(
    doc: &mut Document,
    index: usize,
    (start, end): (usize, usize),
    delta: i32,
) -> Option<(usize, usize)> {
    let block = doc.blocks.get_mut(index).filter(|b| b.kind == Kind::Code)?;
    let unit = &crate::code::indent_unit(&block.text, &block.lang);
    let width = unit.chars().count();
    let chars: Vec<char> = block.text.chars().collect();
    let (start, end) = (start.min(chars.len()), end.min(chars.len()));
    if start == end && delta > 0 {
        block.text.insert_str(byte_at(&block.text, start), unit);
        let at = start + width;
        return Some((at, at));
    }
    // Lignes touchées : de celle du début à celle de la fin ; une sélection
    // qui finit en début de ligne ne touche pas cette ligne.
    let first = line_start(&chars, start);
    let last = if end > start && line_start(&chars, end) == end {
        end - 1
    } else {
        end
    };
    let mut out = String::with_capacity(block.text.len() + width);
    // Déplacement du début et de la fin de la sélection.
    let mut moved = [0i64; 2];
    let mut changed = false;
    let mut begin = 0;
    for (i, line) in block.text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let touched = begin >= first && begin <= last;
        if touched && delta > 0 {
            out.push_str(unit);
            for (m, p) in moved.iter_mut().zip([start, end]) {
                if p >= begin {
                    *m += width as i64;
                }
            }
            changed = true;
            out.push_str(line);
        } else if touched {
            // Espaces et tabulation : un octet chacun.
            let removed = if line.starts_with('\t') {
                1
            } else {
                line.chars().take(width).take_while(|c| *c == ' ').count()
            };
            for (m, p) in moved.iter_mut().zip([start, end]) {
                if p >= begin {
                    *m -= (p - begin).min(removed) as i64;
                }
            }
            changed |= removed > 0;
            out.push_str(&line[removed..]);
        } else {
            out.push_str(line);
        }
        begin += line.chars().count() + 1;
    }
    if !changed {
        return None;
    }
    block.text = out;
    let place = |p: usize, m: i64| (p as i64 + m).max(0) as usize;
    Some((place(start, moved[0]), place(end, moved[1])))
}

/// Taille affichée de l'image `index` (`@image.size`). Vrai si elle a
/// changé.
pub fn set_image_size(doc: &mut Document, index: usize, size: [u32; 2]) -> bool {
    let Some(block) = doc.blocks.get_mut(index).filter(|b| b.kind == Kind::Image) else {
        return false;
    };
    let text = picture::with_key(&block.text, picture::SIZE, Some(&picture::write_size(size)));
    let changed = text != block.text;
    block.text = text;
    changed
}

/// L'image `index` change de source (liée ↔ intégrée). Vrai si elle a
/// changé.
pub fn set_image_source(doc: &mut Document, index: usize, source: &picture::Source) -> bool {
    let Some(block) = doc.blocks.get_mut(index).filter(|b| b.kind == Kind::Image) else {
        return false;
    };
    let text = picture::with_source(&block.text, source);
    let changed = text != block.text;
    block.text = text;
    changed
}

/// Ce qui tourne quand la section `heading` se déplace : début, milieu et
/// fin des deux sections voisines ; `None` si elle n'a pas de voisine de ce
/// côté.
pub fn section_span(doc: &Document, heading: usize, delta: i32) -> Option<(usize, usize, usize)> {
    let section = doc.section(heading)?;
    let Kind::Heading(level) = doc.blocks[heading].kind else {
        return None;
    };
    let sibling = |doc: &Document, i: usize| doc.blocks[i].kind == Kind::Heading(level);
    Some(if delta < 0 {
        let previous = (0..heading)
            .rev()
            .find(|&i| matches!(doc.blocks[i].kind, Kind::Heading(l) if l <= level))?;
        if !sibling(doc, previous) {
            return None;
        }
        (previous, heading, section.end)
    } else {
        let next = section.end;
        if next >= doc.blocks.len() || !sibling(doc, next) {
            return None;
        }
        (heading, next, doc.section(next)?.end)
    })
}

/// Plan du document : la section du titre `heading` (sous-sections
/// comprises) passe avant la section précédente de même niveau (`-1`) ou
/// après la suivante (`+1`), sans sortir de sa section parente. Renvoie
/// le nouvel indice du titre, `None` s'il n'a pas de voisin de ce côté.
pub fn move_section(doc: &mut Document, heading: usize, delta: i32) -> Option<usize> {
    let (first, middle, last) = section_span(doc, heading, delta)?;
    let id = doc.blocks[heading].id;
    doc.blocks[first..last].rotate_left(middle - first);
    let moved = doc.index_of(id)?;
    refresh(doc, first);
    refresh(doc, moved);
    refresh(doc, last - 1);
    Some(moved)
}

/// Le titre `heading` et ses sous-titres peuvent changer de niveau sans
/// sortir des niveaux 1 à `MAX_LEVEL`.
pub fn can_shift_section(doc: &Document, heading: usize, delta: i32) -> bool {
    delta != 0
        && doc.section(heading).is_some_and(|section| {
            doc.blocks[heading..section.end]
                .iter()
                .all(|b| match b.kind {
                    Kind::Heading(l) => {
                        (1..=MAX_LEVEL as i64).contains(&(l as i64 + i64::from(delta)))
                    }
                    _ => true,
                })
        })
}

/// Plan du document : le titre `heading` et tous ses sous-titres montent
/// (`-1`, Titre 2 → Titre 1) ou descendent d'un niveau. Faux si l'un d'eux
/// sortirait des niveaux 1 à `MAX_LEVEL`.
pub fn shift_section(doc: &mut Document, heading: usize, delta: i32) -> bool {
    if !can_shift_section(doc, heading, delta) {
        return false;
    }
    let Some(section) = doc.section(heading) else {
        return false;
    };
    for block in &mut doc.blocks[heading..section.end] {
        if let Kind::Heading(level) = &mut block.kind {
            *level = shift(*level, delta, 1, MAX_LEVEL);
        }
    }
    refresh(doc, heading);
    refresh(doc, section.end - 1);
    true
}

/// Retire le bloc `index` (une image) et ses instructions locales ; le
/// curseur va à la fin du bloc au-dessus, sinon au début de celui
/// d'en dessous.
pub fn remove_block(doc: &mut Document, index: usize) -> Option<Caret> {
    if index >= doc.blocks.len() {
        return None;
    }
    let end = doc.attached_end(index);
    doc.blocks.drain(index..end);
    doc.ensure_editable();
    let above = (0..index.min(doc.blocks.len()))
        .rev()
        .find(|&i| doc.blocks[i].kind.is_selectable());
    let caret = match above {
        Some(i) => Caret::end_of(&doc.blocks[i]),
        None => {
            let below = doc.blocks.iter().find(|b| b.kind.is_selectable())?;
            Caret {
                block: below.id,
                at: 0,
            }
        }
    };
    if let Some(i) = doc.index_of(caret.block) {
        refresh(doc, i);
    }
    Some(caret)
}

/// Entrée : coupe le bloc au curseur ; la fin part dans un nouveau bloc.
/// Un élément de liste vide remonte d'un niveau, ou redevient du texte au
/// premier (on sort de la liste). Sur une image :
/// un paragraphe vide après elle. Un tableau ne se coupe pas (Entrée y est
/// `table_enter`).
pub fn split(doc: &mut Document, index: usize, at: usize) -> Option<Caret> {
    if doc.blocks.get(index)?.kind == Kind::Image {
        return apply(doc, index, 0, Op::Insert(NewBlock::Paragraph));
    }
    let block = doc.blocks.get_mut(index)?;
    if block.kind == Kind::Table {
        return None;
    }
    if let Kind::Item { depth, .. } = &mut block.kind
        && block.text.is_empty()
    {
        // Un élément vide remonte d'un niveau ; au premier, on sort de la
        // liste.
        if *depth > 0 {
            *depth -= 1;
        } else {
            block.kind = Kind::Paragraph;
        }
        let caret = Caret {
            block: block.id,
            at: 0,
        };
        refresh(doc, index);
        return Some(caret);
    }
    let byte = byte_at(&block.text, at);
    let rest = block.text.split_off(byte);
    // Liens et dates suivent leur texte ; un lien coupé l'est en deux, une
    // date coupée redevient du texte.
    let moved = split_spans(&mut block.links, at);
    let mut moved_stamps = split_spans(&mut block.stamps, at);
    inline::keep_stamps(&block.text, &mut block.stamps);
    inline::keep_stamps(&rest, &mut moved_stamps);
    let moved_marks = split_spans(&mut block.marks, at);
    block.settle_marks();
    let kind = match block.kind {
        Kind::Item { depth, marker, .. } => Kind::Item {
            checked: false,
            depth,
            marker,
        },
        _ => Kind::Paragraph,
    };
    let mut new = doc.new_block(kind, rest);
    new.links = moved;
    new.stamps = moved_stamps;
    new.marks = moved_marks;
    new.settle_marks();
    let caret = Caret {
        block: new.id,
        at: 0,
    };
    let at = doc.attached_end(index);
    doc.blocks.insert(at, new);
    refresh(doc, at);
    Some(caret)
}

/// Retour arrière en début de bloc : un titre ou une case redevient du texte ;
/// un paragraphe rejoint le bloc de texte précédent. Le code ne se mélange
/// pas au texte : un bloc de code vide redevient un paragraphe, un
/// paragraphe vide sous du code disparaît (le curseur va à la fin du code),
/// rien sinon. Un tableau de même : vide (une cellule sans texte), il
/// redevient un paragraphe.
pub fn join_previous(doc: &mut Document, index: usize) -> Option<Caret> {
    let block = doc.blocks.get_mut(index)?;
    if block.kind == Kind::Code && !block.text.is_empty() {
        return None;
    }
    if block.kind == Kind::Table && !block.text.is_empty() {
        return None;
    }
    // Un élément imbriqué remonte d'abord d'un niveau.
    if let Kind::Item { depth, .. } = &mut block.kind
        && *depth > 0
    {
        *depth -= 1;
        let caret = Caret {
            block: block.id,
            at: 0,
        };
        refresh(doc, index);
        return Some(caret);
    }
    if block.kind != Kind::Paragraph {
        block.kind = Kind::Paragraph;
        block.lang.clear();
        block.table = crate::table::Table::default();
        block.clear_heading_data();
        let caret = Caret {
            block: block.id,
            at: 0,
        };
        refresh(doc, index);
        return Some(caret);
    }
    // Par-dessus les instructions du bloc précédent.
    let previous = doc.previous_text(index)?;
    if matches!(doc.blocks[previous].kind, Kind::Code | Kind::Table) {
        if !doc.blocks[index].text.is_empty() || doc.attached_end(index) != index + 1 {
            return None;
        }
        doc.blocks.remove(index);
        return Some(Caret::end_of(&doc.blocks[previous]));
    }
    let removed = doc.blocks.remove(index);
    let caret = append(&mut doc.blocks[previous], removed);
    refresh(doc, previous);
    Some(caret)
}

/// Suppr en fin de bloc : le bloc de texte suivant rejoint celui-ci.
pub fn join_next(doc: &mut Document, index: usize) -> Option<Caret> {
    // Par-dessus les instructions de ce bloc, qui restent les siennes.
    let next = doc.attached_end(index);
    let joinable = |kind: Kind| kind.is_text() && !matches!(kind, Kind::Code | Kind::Table);
    if !joinable(doc.blocks.get(next)?.kind) || !joinable(doc.blocks[index].kind) {
        return None;
    }
    let removed = doc.blocks.remove(next);
    let caret = append(&mut doc.blocks[index], removed);
    refresh(doc, index);
    Some(caret)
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
    target
        .stamps
        .extend(removed.stamps.into_iter().map(|s| Stamp {
            start: s.start + at,
            end: s.end + at,
            time: s.time,
        }));
    target.marks.extend(removed.marks.into_iter().map(|m| Mark {
        start: m.start + at,
        end: m.end + at,
        ..m
    }));
    target.settle_marks();
    Caret {
        block: target.id,
        at,
    }
}

/// Instructions que Cracotte tient elle-même, ou qui ont leur commande :
/// pas de saisie libre pour elles.
const RESERVED_DIRECTIVES: [(&str, &str); 6] = [
    (
        "title",
        "le titre du document se modifie dans la page (Ctrl+T d)",
    ),
    ("image", "une image s'insère par Ctrl+O i"),
    ("data", "@data est réservée aux images intégrées"),
    ("fold", "@fold est tenue par Cracotte (repli des sections)"),
    (
        "cursor",
        "@cursor est tenue par Cracotte (place du curseur)",
    ),
    (
        "encrypted",
        "@encrypted est réservée aux documents chiffrés (Ctrl+F c)",
    ),
];

/// Instruction saisie (`site.lang fr`, `@site.lang fr`) : son nom, clef
/// comprise, et sa valeur. `Err` : pourquoi elle n'est pas valable.
pub fn read_directive(input: &str) -> Result<(String, String), String> {
    let input = input.trim();
    let input = input.strip_prefix('@').unwrap_or(input);
    let (name, value) = input.split_once(char::is_whitespace).unwrap_or((input, ""));
    if name.is_empty() {
        return Err("Aucune instruction saisie.".to_owned());
    }
    if !crate::syntax::is_directive_name(name) {
        return Err(format!(
            "« {name} » n'est pas un nom d'instruction : lettres, chiffres, _ et -, une clef après un point (site.lang)."
        ));
    }
    let base = name.split('.').next().unwrap_or(name);
    if let Some((_, why)) = RESERVED_DIRECTIVES.iter().find(|(n, _)| *n == base) {
        return Err(format!("{why}."));
    }
    Ok((name.to_owned(), value.trim().to_owned()))
}

/// Donne la valeur `value` à l'instruction du document `name` (`site`,
/// `site.lang`) : une clef s'ajoute à l'instruction de ce nom qui existe
/// déjà en tête du document, ou y remplace sa valeur ; sinon une nouvelle
/// instruction s'écrit en tête, après les autres instructions du document.
/// Renvoie l'indice de son bloc et si le document a changé.
pub fn set_document_directive(doc: &mut Document, name: &str, value: &str) -> (usize, bool) {
    use crate::instruction::Instruction;
    let (base, key) = match name.split_once('.') {
        Some((base, key)) => (base, Some(key)),
        None => (name, None),
    };
    let is_document = |b: &Block| b.kind == Kind::Directive { local: false };
    let existing = doc
        .blocks
        .iter()
        .position(|b| is_document(b) && Instruction::read(&b.text).name == base);
    let mut instruction = match existing {
        Some(index) => Instruction::read(&doc.blocks[index].text),
        None => Instruction {
            name: base.to_owned(),
            ..Default::default()
        },
    };
    match key {
        Some(key) => match instruction.keys.iter_mut().find(|(k, _)| k == key) {
            Some((_, v)) => *v = value.to_owned(),
            None => instruction.keys.push((key.to_owned(), value.to_owned())),
        },
        None => instruction.value = Some(value.to_owned()),
    }
    let text = instruction.write();
    match existing {
        Some(index) => {
            let changed = doc.blocks[index].text != text;
            doc.blocks[index].text = text;
            (index, changed)
        }
        None => {
            let at = doc.blocks.iter().take_while(|b| is_document(b)).count();
            let block = doc.new_block(Kind::Directive { local: false }, text);
            doc.blocks.insert(at, block);
            (at, true)
        }
    }
}

/// Étiquettes d'une saisie, séparées par des virgules (`projet, bon à
/// savoir`), dans l'ordre, sans doublon ; espaces autour retirées, espaces
/// répétées réduites à une. `Err` : la première qui n'est pas valide (voir
/// `syntax::is_tag`).
pub fn read_tags(input: &str) -> Result<Vec<String>, String> {
    let mut tags: Vec<String> = Vec::new();
    for tag in input.split(',') {
        let tag = tag.split_whitespace().collect::<Vec<_>>().join(" ");
        if tag.is_empty() {
            continue;
        }
        if !crate::syntax::is_tag(&tag) {
            return Err(tag);
        }
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    Ok(tags)
}

/// Ajoute `tags` au titre `heading`, après les siennes ; renvoie celles qui
/// ne s'y trouvaient pas déjà (rien pour un bloc qui n'est pas un titre).
pub fn add_tags(doc: &mut Document, heading: usize, tags: &[String]) -> Vec<String> {
    let Some(block) = doc
        .blocks
        .get_mut(heading)
        .filter(|b| matches!(b.kind, Kind::Heading(_)))
    else {
        return Vec::new();
    };
    let mut added = Vec::new();
    for tag in tags {
        if crate::syntax::is_tag(tag) && !block.tags.contains(tag) {
            block.tags.push(tag.clone());
            added.push(tag.clone());
        }
    }
    added
}

/// Retire l'étiquette `tag` du titre `heading` ; faux s'il ne la portait
/// pas (une étiquette héritée se retire du titre qui la porte).
pub fn remove_tag(doc: &mut Document, heading: usize, tag: &str) -> bool {
    let Some(block) = doc.blocks.get_mut(heading) else {
        return false;
    };
    let before = block.tags.len();
    block.tags.retain(|t| t != tag);
    block.tags.len() != before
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
    let len = block.text.chars().count();
    if !block.kind.is_text() || target.is_empty() || text.is_empty() || start > end || end > len {
        return None;
    }
    let text = if block.kind == Kind::Paragraph {
        text.to_owned()
    } else {
        text.replace('\n', " ")
    };
    let end = replace_range(block, (start, end), &text);
    inline::clear(&mut block.stamps, (start, end));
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

/// Remplace les caractères `start..end` de `block` par `text`, liens et
/// dates suivant le texte ; renvoie la fin du texte posé.
fn replace_range(block: &mut Block, (start, end): (usize, usize), text: &str) -> usize {
    let old = block.text.clone();
    let (from, to) = (byte_at(&old, start), byte_at(&old, end));
    block.text = format!("{}{text}{}", &old[..from], &old[to..]);
    block.follow_text(&old);
    start + text.chars().count()
}

/// Mise en forme `style` sur les caractères `start..end` du bloc `index`
/// (sans sélection, `start == end` : le mot sous le curseur) : posée, ou
/// retirée si tout le passage l'a déjà. Renvoie le passage touché, `None`
/// si rien n'a changé (pas de mot sous le curseur, bloc sans texte mis en
/// forme : code, instruction, image).
pub fn toggle_style(
    doc: &mut Document,
    index: usize,
    range: (usize, usize),
    style: Style,
) -> Option<(usize, usize)> {
    let block = doc.blocks.get_mut(index).filter(|b| styled(b.kind))?;
    let (start, end) = styled_range(&block.text, range)?;
    let on = !inline::has_style(&block.text, &block.marks, (start, end), style);
    let before = block.marks.clone();
    inline::set_style(&block.text, &mut block.marks, (start, end), style, on);
    block.settle_marks();
    (block.marks != before).then_some((start, end))
}

/// Retire toute mise en forme des caractères `start..end` (sans sélection :
/// du mot sous le curseur). Renvoie le passage touché si quelque chose a
/// changé.
pub fn clear_styles(
    doc: &mut Document,
    index: usize,
    range: (usize, usize),
) -> Option<(usize, usize)> {
    let block = doc.blocks.get_mut(index).filter(|b| styled(b.kind))?;
    let (start, end) = styled_range(&block.text, range)?;
    let before = block.marks.clone();
    for style in Style::ALL {
        inline::set_style(&block.text, &mut block.marks, (start, end), style, false);
    }
    block.settle_marks();
    (block.marks != before).then_some((start, end))
}

/// Bloc dont le texte se met en forme : tout bloc de texte sauf le code.
fn styled(kind: Kind) -> bool {
    kind.is_text() && kind != Kind::Code
}

/// Passage à mettre en forme : la sélection, ou le mot sous le curseur
/// (lettres, chiffres, `_`, `-`, `'`), bornés au texte.
fn styled_range(text: &str, (start, end): (usize, usize)) -> Option<(usize, usize)> {
    let chars: Vec<char> = text.chars().collect();
    let (start, end) = (start.min(chars.len()), end.min(chars.len()));
    if start < end {
        return Some((start, end));
    }
    let word = |c: &char| c.is_alphanumeric() || matches!(c, '_' | '-' | '\'' | '’');
    let from = chars[..start].iter().rev().take_while(|c| word(c)).count();
    let to = chars[start..].iter().take_while(|c| word(c)).count();
    (from + to > 0).then_some((start - from, start + to))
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

/// Coupe les passages au caractère `at` : renvoie ce qui passe après,
/// compté depuis `at`.
fn split_spans<S: Span + Clone>(spans: &mut Vec<S>, at: usize) -> Vec<S> {
    let mut moved = Vec::new();
    for span in spans.iter_mut() {
        let (start, end) = span.bounds();
        if end > at {
            let mut after = span.clone();
            after.set_bounds(start.max(at) - at, end - at);
            moved.push(after);
            span.set_bounds(start, end.min(at));
        }
    }
    spans.retain(|s| s.bounds().0 < s.bounds().1);
    moved
}

/// Remplace les caractères `start..end` du bloc `index` par la date `time`
/// (son texte affiché, `Timestamp::display`) : insertion au curseur
/// (`start == end`) ou modification d'une date. Liens et dates recouverts
/// disparaissent. Le curseur va après la date.
pub fn set_stamp(
    doc: &mut Document,
    index: usize,
    (start, end): (usize, usize),
    time: Timestamp,
) -> Option<Caret> {
    let block = doc.blocks.get_mut(index)?;
    let len = block.text.chars().count();
    if !block.kind.is_text() || start > end || end > len {
        return None;
    }
    let end = replace_range(block, (start, end), &time.display());
    inline::clear(&mut block.links, (start, end));
    inline::put(&mut block.stamps, Stamp { start, end, time });
    Some(Caret {
        block: block.id,
        at: end,
    })
}

/// Pose (ou retire, `None`) la date prévue ou l'échéance du titre
/// `heading`. Faux si ce n'est pas un titre ou si rien ne change.
pub fn set_plan(doc: &mut Document, heading: usize, plan: Plan, time: Option<Timestamp>) -> bool {
    let Some(block) = doc
        .blocks
        .get_mut(heading)
        .filter(|b| matches!(b.kind, Kind::Heading(_)))
    else {
        return false;
    };
    // Prévu et échéance sont des dates actives.
    let time = time.map(|t| Timestamp { active: true, ..t });
    let slot = plan.slot(&mut block.planning);
    let changed = *slot != time;
    *slot = time;
    changed
}

/// Ctrl+J → / ← : la date sous le curseur, sinon la date prévue, sinon
/// l'échéance de l'entrée, d'un jour. Renvoie où placer le curseur.
fn shift_date(doc: &mut Document, index: usize, at: usize, delta: i32) -> Option<usize> {
    let block = &mut doc.blocks[index];
    if let Some(stamp) = block.stamp_at(at) {
        let mut time = block.stamps[stamp].time;
        time.shift(i64::from(delta), Unit::Day);
        let range = (block.stamps[stamp].start, block.stamps[stamp].end);
        // Le curseur reste au même endroit de la date (dans sa nouvelle
        // longueur).
        let offset = at - range.0;
        let caret = set_stamp(doc, index, range, time)?;
        return Some((range.0 + offset).min(caret.at));
    }
    let heading = doc.entry_heading(index)?;
    let planning = &mut doc.blocks[heading].planning;
    let time = [&mut planning.scheduled, &mut planning.deadline]
        .into_iter()
        .find_map(Option::as_mut)?;
    time.shift(i64::from(delta), Unit::Day);
    Some(at)
}

/// Titre `index` passé à FAIT avec une date répétée (prévue ou échéance,
/// `+1w`…) : comme dans Org, les dates passent à la suivante et la tâche
/// redevient À FAIRE. Vrai si c'est arrivé.
pub(crate) fn repeat_if_done(doc: &mut Document, index: usize, today: Date) -> bool {
    let block = &mut doc.blocks[index];
    if block.task.state != Some(TodoState::Done) {
        // Une tâche rouverte n'a plus de date de fin.
        block.planning.closed = None;
        return false;
    }
    let planning = &mut block.planning;
    let mut repeated = false;
    for time in [&mut planning.scheduled, &mut planning.deadline]
        .into_iter()
        .flatten()
    {
        repeated |= time.repeat(today);
    }
    if repeated {
        block.task.state = Some(TodoState::Todo);
        block.planning.closed = None;
    }
    repeated
}

/// Titres et cases tiennent sur une ligne.
fn joinable(kind: Kind, text: &str) -> String {
    if kind == Kind::Paragraph || kind.is_quoted() {
        text.to_owned()
    } else {
        text.replace('\n', " ")
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_typed_directive_is_checked() {
        assert_eq!(
            read_directive(" @site.lang  fr "),
            Ok(("site.lang".to_owned(), "fr".to_owned()))
        );
        assert_eq!(
            read_directive("page.toc"),
            Ok(("page.toc".to_owned(), String::new()))
        );
        assert!(read_directive("").is_err());
        assert!(read_directive("site lang fr").is_ok_and(|(n, v)| n == "site" && v == "lang fr"));
        assert!(read_directive("a.b.c x").is_err());
        for reserved in [
            "title Mon titre",
            "image.file a.png",
            "fold closed",
            "cursor 1:0",
        ] {
            assert!(read_directive(reserved).is_err(), "{reserved}");
        }
    }

    #[test]
    fn document_directives_go_on_top_and_gather_their_keys() {
        let mut doc = crate::parse("@title Mon site\n@cursor 1:0\n\nPied de page.");
        let (at, changed) = set_document_directive(&mut doc, "site.lang", "fr");
        assert_eq!((at, changed), (1, true));
        set_document_directive(&mut doc, "site.theme", "cde/emacs");
        let (_, changed) = set_document_directive(&mut doc, "site.lang", "en");
        assert!(changed);
        assert_eq!(
            set_document_directive(&mut doc, "site.lang", "en"),
            (1, false)
        );
        let text = crate::serialize(&doc);
        assert_eq!(
            text,
            "@title Mon site\n@cursor 1:0\n@site.lang en\n@site.theme cde/emacs\n\nPied de page.\n"
        );
        // Relu, c'est le même document.
        assert_eq!(crate::serialize(&crate::parse(&text)), text);
        // Une instruction locale du même nom n'est pas celle du document.
        let mut doc = crate::parse("* Titre\n@page.toc\n");
        let (at, _) = set_document_directive(&mut doc, "page.toc", "");
        assert_eq!(at, 0);
        assert!(crate::serialize(&doc).starts_with("@page.toc\n\n* Titre\n@page.toc\n"));
    }
    use super::*;
    use crate::document::Task;
    use crate::{parse, serialize};

    fn texts(doc: &Document) -> Vec<(Kind, &str)> {
        doc.blocks
            .iter()
            .map(|b| (b.kind, b.text.as_str()))
            .collect()
    }

    #[test]
    fn code_blocks_are_inserted_and_change_language() {
        let mut doc = crate::parse("texte\n\n");
        doc.push(Kind::Paragraph, String::new());
        // Après un paragraphe non vide : un bloc de plus.
        let (caret, changed) = set_code(&mut doc, 0, "rust").unwrap();
        assert!(changed);
        assert_eq!(doc.blocks[1].kind, Kind::Code);
        assert_eq!(doc.blocks[1].id, caret.block);
        assert_eq!(doc.blocks[1].lang, "rust");
        // Sur du code : son langage change.
        assert!(!set_code(&mut doc, 1, "rust").unwrap().1);
        assert!(set_code(&mut doc, 1, "python").unwrap().1);
        assert_eq!(doc.blocks[1].lang, "python");
        // Un paragraphe vide devient le bloc de code.
        set_code(&mut doc, 2, "").unwrap();
        assert_eq!(doc.blocks.len(), 3);
        assert_eq!(doc.blocks[2].kind, Kind::Code);
        // Redevenu texte, il perd son langage.
        apply(&mut doc, 1, 0, Op::SetKind(Kind::Paragraph));
        assert!(doc.blocks[1].lang.is_empty());
    }

    #[test]
    fn enter_in_code_keeps_the_indentation_and_never_leaves() {
        let mut doc = Document::empty();
        let mut code = doc.new_block(Kind::Code, "fn f() {\n    let a = 1;".to_owned());
        code.lang = "rust".into();
        doc.blocks.push(code);
        // Après `{` : un cran de plus.
        let caret = code_enter(&mut doc, 0, 8).unwrap();
        assert_eq!(doc.blocks[0].text, "fn f() {\n    \n    let a = 1;");
        assert_eq!(caret.at, 13);
        // Ailleurs : l'indentation de la ligne.
        let end = doc.blocks[0].text.chars().count();
        let caret = code_enter(&mut doc, 0, end).unwrap();
        assert!(doc.blocks[0].text.ends_with("let a = 1;\n    "));
        assert_eq!(caret.at, end + 5);
        // Entrée sur la dernière ligne vide : une ligne de plus, on reste
        // dans le code (une ligne vide entre deux groupes d'instructions).
        let caret = code_enter(&mut doc, 0, end + 5).unwrap();
        assert!(doc.blocks[0].text.ends_with("let a = 1;\n    \n    "));
        assert_eq!(caret.block, doc.blocks[0].id);
        assert_eq!(doc.blocks.len(), 1);
        // On en sort par les flèches : un paragraphe au-dessus du code.
        let caret = insert_paragraph_before(&mut doc, 0);
        assert_eq!(doc.blocks[0].id, caret.block);
        assert_eq!(doc.blocks[1].kind, Kind::Code);
        // Pas sur un autre bloc.
        assert!(code_enter(&mut doc, 0, 0).is_none());
    }

    #[test]
    fn tab_indents_the_cursor_or_the_selected_lines() {
        let mut doc = Document::empty();
        doc.push(Kind::Code, "a\n    b\nc".to_owned());
        // Sans sélection : au curseur.
        assert_eq!(code_indent(&mut doc, 0, (1, 1), 1), Some((5, 5)));
        assert_eq!(doc.blocks[0].text, "a    \n    b\nc");
        // Maj+Tab sans sélection : la ligne du curseur.
        assert_eq!(code_indent(&mut doc, 0, (10, 10), -1), Some((6, 6)));
        assert_eq!(doc.blocks[0].text, "a    \nb\nc");
        assert_eq!(code_indent(&mut doc, 0, (6, 6), -1), None);
        // Sélection des deux dernières lignes (de « b » à la fin).
        assert_eq!(code_indent(&mut doc, 0, (6, 9), 1), Some((10, 17)));
        assert_eq!(doc.blocks[0].text, "a    \n    b\n    c");
        assert_eq!(code_indent(&mut doc, 0, (10, 17), -1), Some((6, 9)));
        assert_eq!(doc.blocks[0].text, "a    \nb\nc");
        // Une sélection qui finit en début de ligne ne la touche pas.
        assert_eq!(code_indent(&mut doc, 0, (0, 6), 1), Some((4, 10)));
        assert_eq!(doc.blocks[0].text, "    a    \nb\nc");
    }

    #[test]
    fn code_does_not_merge_with_text() {
        let mut doc = Document::empty();
        doc.push(Kind::Code, "x = 1".to_owned());
        doc.push(Kind::Paragraph, "texte".to_owned());
        doc.push(Kind::Paragraph, String::new());
        doc.push(Kind::Code, String::new());
        assert!(join_previous(&mut doc, 1).is_none());
        assert!(join_next(&mut doc, 0).is_none());
        assert!(join_previous(&mut doc, 0).is_none(), "code non vide");
        // Un bloc de code vide redevient du texte.
        join_previous(&mut doc, 3).unwrap();
        assert_eq!(doc.blocks[3].kind, Kind::Paragraph);
        // Un paragraphe vide sous du code disparaît.
        doc.blocks[1].text.clear();
        let caret = join_previous(&mut doc, 1).unwrap();
        assert_eq!(caret.at, 5);
        assert_eq!(doc.blocks.len(), 3);
    }

    #[test]
    fn images_are_inserted_resized_and_removed() {
        use crate::parse::{parse, serialize};
        let mut doc = parse("* A\ntexte\n");
        let image = crate::picture::Picture::text(
            &crate::picture::Source::File("a.png".into()),
            Some([300, 200]),
        );
        let caret = insert_image(&mut doc, 1, image.clone());
        assert_eq!(doc.blocks[2].kind, Kind::Image);
        assert_eq!(caret.block, doc.blocks[2].id);
        assert!(set_image_size(&mut doc, 2, [150, 100]));
        assert!(!set_image_size(&mut doc, 2, [150, 100]));
        assert!(!set_image_size(&mut doc, 1, [1, 1]), "pas une image");
        assert_eq!(
            serialize(&doc),
            "* A\ntexte\n\n@image.file a.png\n@image.size 150x100\n"
        );
        // Une image ne change pas de nature, mais se déplace.
        assert_eq!(apply(&mut doc, 2, 0, Op::SetKind(Kind::Paragraph)), None);
        assert!(apply(&mut doc, 2, 0, Op::Move(-1)).is_some());
        assert_eq!(doc.blocks[1].kind, Kind::Image);
        // Entrée sur l'image : un paragraphe vide après elle.
        let caret = split(&mut doc, 1, 0).unwrap();
        assert_eq!(doc.blocks[2].id, caret.block);
        assert_eq!(doc.blocks[2].kind, Kind::Paragraph);
        // Retirée : le curseur va au bout du bloc au-dessus.
        let caret = remove_block(&mut doc, 1).unwrap();
        assert_eq!(caret, Caret::end_of(&doc.blocks[0]));
        assert!(doc.blocks.iter().all(|b| b.kind != Kind::Image));
        // Un paragraphe vide laisse sa place à l'image.
        let mut doc = Document::default();
        insert_image(&mut doc, 0, image);
        assert_eq!(doc.blocks.len(), 1);
        assert_eq!(doc.blocks[0].kind, Kind::Image);
        // La dernière image retirée, il reste un paragraphe où écrire.
        let caret = remove_block(&mut doc, 0).unwrap();
        assert_eq!(doc.blocks[0].kind, Kind::Paragraph);
        assert_eq!(caret.block, doc.blocks[0].id);
    }

    #[test]
    fn enter_splits_at_the_caret_and_continues_a_list() {
        let mut doc = parse("* Titré\n- [x] pommes poires\n");
        let caret = split(&mut doc, 1, 7).unwrap();
        let item = Kind::Item {
            marker: Marker::Check,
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
    fn enter_and_backspace_on_a_nested_item_go_up_a_level() {
        let mut doc = parse("1. un\n  - deux\n  - \n");
        split(&mut doc, 2, 0).unwrap();
        assert_eq!(doc.blocks.len(), 3);
        assert!(matches!(
            doc.blocks[2].kind,
            Kind::Item {
                depth: 0,
                marker: Marker::Bullet,
                ..
            }
        ));
        join_previous(&mut doc, 1).unwrap();
        assert!(matches!(doc.blocks[1].kind, Kind::Item { depth: 0, .. }));
        join_previous(&mut doc, 1).unwrap();
        assert_eq!(doc.blocks[1].kind, Kind::Paragraph);
    }

    #[test]
    fn enter_continues_a_list_with_the_same_marker() {
        let mut doc = parse("1. un\n  - deux\n");
        split(&mut doc, 0, 5).unwrap();
        split(&mut doc, 2, 4).unwrap();
        let markers: Vec<_> = doc
            .blocks
            .iter()
            .map(|b| match b.kind {
                Kind::Item { depth, marker, .. } => (depth, marker),
                _ => panic!(),
            })
            .collect();
        assert_eq!(
            markers,
            [
                (0, Marker::Number),
                (0, Marker::Number),
                (1, Marker::Bullet),
                (1, Marker::Bullet)
            ]
        );
        assert_eq!(doc.item_number(1), Some(2));
    }

    #[test]
    fn a_list_changes_marker_but_keeps_its_depth_and_its_boxes() {
        let mut doc = parse("- [x] case\n  - [x] sous\n  - puce\n");
        // Une puce ne se coche pas ; cocher la case ne la touche pas.
        assert_eq!(apply(&mut doc, 2, 0, Op::Toggle), None);
        apply(&mut doc, 0, 0, Op::Toggle).unwrap();
        assert!(matches!(
            doc.blocks[0].kind,
            Kind::Item { checked: false, .. }
        ));
        assert!(matches!(
            doc.blocks[1].kind,
            Kind::Item { checked: false, .. }
        ));
        // La case du dessus suit ses seules cases, pas la puce.
        apply(&mut doc, 1, 0, Op::Toggle).unwrap();
        assert!(matches!(
            doc.blocks[0].kind,
            Kind::Item { checked: true, .. }
        ));
        let number = Kind::Item {
            checked: false,
            depth: 0,
            marker: Marker::Number,
        };
        apply(&mut doc, 1, 0, Op::SetKind(number)).unwrap();
        assert_eq!(
            doc.blocks[1].kind,
            Kind::Item {
                checked: false,
                depth: 1,
                marker: Marker::Number
            }
        );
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
                marker: Marker::Check,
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
                marker: Marker::Check,
                checked: false,
                depth: 1
            }
        );
        apply(&mut doc, 4, 0, Op::Insert(NewBlock::Paragraph));
        assert_eq!(texts(&doc)[5], (Kind::Paragraph, ""));
    }

    #[test]
    fn tags_are_added_once_and_removed() {
        let mut doc = parse("* A :a:\ntexte\n");
        assert_eq!(
            read_tags(" bon   à savoir , c,, b,c "),
            Ok(vec!["bon à savoir".into(), "c".into(), "b".into()])
        );
        assert_eq!(read_tags("ok, pas-bon"), Err("pas-bon".into()));
        assert_eq!(read_tags("a:b"), Err("a:b".into()));
        let added = add_tags(&mut doc, 0, &read_tags("b, a, c").unwrap());
        assert_eq!(added, ["b", "c"]);
        assert_eq!(doc.blocks[0].tags, ["a", "b", "c"]);
        // Pas sur un paragraphe.
        assert!(add_tags(&mut doc, 1, &["x".into()]).is_empty());
        assert!(remove_tag(&mut doc, 0, "b"));
        assert!(!remove_tag(&mut doc, 0, "b"));
        assert_eq!(doc.blocks[0].tags, ["a", "c"]);
        // Un titre qui redevient du texte perd ses étiquettes.
        apply(&mut doc, 0, 0, Op::SetKind(Kind::Paragraph));
        assert!(doc.blocks[0].tags.is_empty());
        let mut doc = parse("* A :a:\n");
        join_previous(&mut doc, 0);
        assert!(doc.blocks[0].tags.is_empty());
    }

    #[test]
    fn dates_are_inserted_shifted_and_toggled() {
        let mut doc = parse("Voir \n");
        let time = crate::date::read_input("8/12 10h", Date::new(2026, 12, 7).unwrap()).unwrap();
        let caret = set_stamp(&mut doc, 0, (5, 5), time).unwrap();
        assert_eq!(doc.blocks[0].text, "Voir mar. 8 déc. 2026 10:00");
        assert_eq!(caret.at, 27);
        assert_eq!(serialize(&doc), "Voir <2026-12-08 Tue 10:00>\n");
        // Un jour plus tard, curseur dans la date.
        apply(&mut doc, 0, 10, Op::ShiftDate(1)).unwrap();
        assert_eq!(serialize(&doc), "Voir <2026-12-09 Wed 10:00>\n");
        apply(&mut doc, 0, 27, Op::ToggleStampActive).unwrap();
        assert_eq!(serialize(&doc), "Voir [2026-12-09 Wed 10:00]\n");
        // Hors d'une date, sans titre : rien.
        assert!(apply(&mut doc, 0, 2, Op::ShiftDate(1)).is_none());
        assert!(apply(&mut doc, 0, 2, Op::ToggleStampActive).is_none());
        // Modifier la date la remplace.
        let len = doc.blocks[0].text.chars().count();
        set_stamp(
            &mut doc,
            0,
            (5, len),
            Timestamp::on(Date::new(2027, 1, 1).unwrap()),
        );
        assert_eq!(serialize(&doc), "Voir <2027-01-01 Fri>\n");
        // Couper au milieu d'une date la défait ; à côté, elle suit.
        split(&mut doc, 0, 4);
        assert_eq!(doc.blocks[1].stamps[0].start, 1);
        join_previous(&mut doc, 1);
        assert_eq!(serialize(&doc), "Voir <2027-01-01 Fri>\n");
        split(&mut doc, 0, 10);
        assert!(doc.blocks[0].stamps.is_empty() && doc.blocks[1].stamps.is_empty());
    }

    #[test]
    fn planning_dates_are_set_shifted_and_repeated() {
        let today = Date::new(2026, 12, 7).unwrap();
        let mut doc = parse("* TODO Rapport\ntexte\n");
        let time = crate::date::read_input("ven +1s", today).unwrap();
        assert!(set_plan(&mut doc, 0, Plan::Scheduled, Some(time)));
        assert!(!set_plan(&mut doc, 0, Plan::Scheduled, Some(time)));
        // Pas sur un texte.
        assert!(!set_plan(&mut doc, 1, Plan::Deadline, Some(time)));
        let inactive = Timestamp {
            active: false,
            ..crate::date::read_input("15", today).unwrap()
        };
        assert!(set_plan(&mut doc, 0, Plan::Deadline, Some(inactive)));
        assert_eq!(
            serialize(&doc),
            "* TODO Rapport\nDEADLINE: <2026-12-15 Tue> SCHEDULED: <2026-12-11 Fri +1w>\ntexte\n"
        );
        // Depuis le texte de l'entrée : la date prévue bouge.
        apply(&mut doc, 1, 0, Op::ShiftDate(-1)).unwrap();
        assert_eq!(doc.blocks[0].planning.scheduled.unwrap().date.day, 10);
        // Faite : répétée, elle redevient à faire une semaine plus tard.
        doc.blocks[0].task.state = Some(TodoState::Done);
        assert!(repeat_if_done(&mut doc, 0, today));
        assert_eq!(doc.blocks[0].task.state, Some(TodoState::Todo));
        assert_eq!(doc.blocks[0].planning.scheduled.unwrap().date.day, 17);
        // L'échéance, sans répétition, ne bouge pas.
        assert_eq!(doc.blocks[0].planning.deadline.unwrap().date.day, 15);
        assert!(set_plan(&mut doc, 0, Plan::Scheduled, None));
        doc.blocks[0].task.state = Some(TodoState::Done);
        assert!(!repeat_if_done(&mut doc, 0, today));
        // Un titre redevenu texte perd ses dates.
        apply(&mut doc, 0, 0, Op::SetKind(Kind::Paragraph));
        assert!(doc.blocks[0].planning.is_empty());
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
        // Hors du texte : refusé, rien ne change.
        assert_eq!(set_link(&mut doc, 0, (40, 41), "x", "doc://index"), None);
        assert_eq!(doc.blocks[0].links.len(), 1);
    }

    #[test]
    fn toggling_an_item_checks_its_children_and_updates_its_parents() {
        let mut doc = parse("- [ ] a\n  - [ ] b\n    - [ ] c\n  - [x] d\n- [ ] e\n");
        let checked = |doc: &Document| {
            doc.blocks
                .iter()
                .map(|b| matches!(b.kind, Kind::Item { checked: true, .. }))
                .collect::<Vec<_>>()
        };
        // c coché : b n'a plus que des cases cochées, puis a.
        apply(&mut doc, 2, 0, Op::Toggle).unwrap();
        assert_eq!(checked(&doc), [true, true, true, true, false]);
        // b décoché : c aussi, et a.
        apply(&mut doc, 1, 0, Op::Toggle).unwrap();
        assert_eq!(checked(&doc), [false, false, false, true, false]);
        // a coché : tout ce qui en dépend.
        apply(&mut doc, 0, 0, Op::Toggle).unwrap();
        assert_eq!(checked(&doc), [true, true, true, true, false]);
        assert_eq!(apply(&mut doc, 0, 0, Op::CycleTodo), None);
    }

    #[test]
    fn a_task_is_done_when_everything_it_counts_is_done() {
        let mut doc = parse(
            "* TODO Projet\n** TODO Étape\n- [x] a\n- [ ] b\n** Notes\n*** DONE Lire\n* TODO Autre\n",
        );
        let states = |doc: &Document| {
            doc.blocks
                .iter()
                .filter(|b| matches!(b.kind, Kind::Heading(_)))
                .map(|b| b.task.state)
                .collect::<Vec<_>>()
        };
        let (todo, done) = (Some(TodoState::Todo), Some(TodoState::Done));
        // b cochée : Étape est faite, donc Projet (Lire l'est déjà) ; Notes
        // n'a pas d'état ; Autre n'est pas concerné.
        apply(&mut doc, 3, 0, Op::Toggle).unwrap();
        assert_eq!(states(&doc), [done, done, None, done, todo]);
        // b décochée : tout repasse à faire, sauf Lire.
        apply(&mut doc, 3, 0, Op::Toggle).unwrap();
        assert_eq!(states(&doc), [todo, todo, None, done, todo]);
        // Lire remis à faire à la main : rien à cocher dessous, il garde son
        // état ; Projet reste à faire.
        apply(&mut doc, 5, 0, Op::SetTodo(todo)).unwrap();
        assert_eq!(states(&doc), [todo, todo, None, todo, todo]);
        // Étape faite à la main (b pas cochée) : elle le reste ; Lire faite :
        // Projet passe à FAIT.
        apply(&mut doc, 1, 0, Op::SetTodo(done)).unwrap();
        apply(&mut doc, 5, 0, Op::SetTodo(done)).unwrap();
        assert_eq!(states(&doc), [done, done, None, done, todo]);
    }

    #[test]
    fn structural_changes_reach_every_level_above() {
        let checked = |doc: &Document, i: usize| {
            matches!(doc.blocks[i].kind, Kind::Item { checked: true, .. })
        };
        let state = |doc: &Document, i: usize| doc.blocks[i].task.state;
        let (todo, done) = (Some(TodoState::Todo), Some(TodoState::Done));
        // Tout est fait, sur trois niveaux.
        let mut doc = parse("* DONE Projet\n** DONE Étape\n- [x] a\n  - [x] a1\n* TODO Autre\n");
        // Nouvelle case vide sous a1 : a, Étape et Projet repassent à faire.
        apply(&mut doc, 3, 0, Op::Insert(NewBlock::Item)).unwrap();
        assert!(!checked(&doc, 2));
        assert_eq!((state(&doc, 0), state(&doc, 1)), (todo, todo));
        assert_eq!(state(&doc, 5), todo);
        // Remontée d'un niveau (Retour arrière) : a ne dépend plus d'elle.
        join_previous(&mut doc, 4).unwrap();
        assert!(checked(&doc, 2));
        assert_eq!(state(&doc, 1), todo);
        // Retirée (redevenue texte) : tout redevient fait.
        join_previous(&mut doc, 4).unwrap();
        assert_eq!((state(&doc, 0), state(&doc, 1)), (done, done));
        // Une case non cochée imbriquée sous a : a se décoche, et au-dessus.
        let mut doc = parse("* DONE P\n- [x] a\n- [ ] b\n");
        // (état lu du fichier, incohérent : b n'est pas cochée)
        apply(&mut doc, 2, 0, Op::Nest(1)).unwrap();
        assert!(!checked(&doc, 1));
        assert_eq!(state(&doc, 0), todo);
        // Cochée : a aussi, donc P est fait.
        apply(&mut doc, 2, 0, Op::Toggle).unwrap();
        assert!(checked(&doc, 1));
        assert_eq!(state(&doc, 0), done);
        // Désimbriquée : a, sans case dessous, garde son état ; P reste fait.
        apply(&mut doc, 2, 0, Op::Nest(-1)).unwrap();
        assert_eq!(state(&doc, 0), done);
        // Entrée sur une case : la nouvelle case vide défait le titre.
        split(&mut doc, 2, 1).unwrap();
        assert_eq!(state(&doc, 0), todo);
    }

    #[test]
    fn sections_move_among_their_siblings_with_their_content() {
        let mut doc = parse("* A\na\n** A1\n* B\nb\n@fold folded\n* C\n");
        let heads = |doc: &Document| {
            doc.blocks
                .iter()
                .map(|b| b.text.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        };
        // B (et son instruction locale) passe avant A et sa sous-section.
        assert_eq!(move_section(&mut doc, 3, -1), Some(0));
        assert_eq!(heads(&doc), "B b fold folded A a A1 C");
        assert_eq!(move_section(&mut doc, 0, -1), None);
        // A descend sous C.
        assert_eq!(move_section(&mut doc, 3, 1), Some(4));
        assert_eq!(heads(&doc), "B b fold folded C A a A1");
        assert_eq!(move_section(&mut doc, 4, 1), None);
        // A1 n'a pas de frère : il ne sort pas de A.
        assert_eq!(move_section(&mut doc, 6, -1), None);
        assert_eq!(move_section(&mut doc, 1, 1), None, "pas un titre");
    }

    #[test]
    fn a_section_changes_level_with_its_subsections() {
        let mut doc = parse("* A\n** A1\n*** A1x\n* B\n");
        let levels = |doc: &Document| {
            doc.blocks
                .iter()
                .map(|b| match b.kind {
                    Kind::Heading(l) => l,
                    _ => 0,
                })
                .collect::<Vec<_>>()
        };
        assert!(!shift_section(&mut doc, 0, -1), "déjà au niveau 1");
        assert!(shift_section(&mut doc, 1, 1));
        assert_eq!(levels(&doc), [1, 3, 4, 1]);
        assert!(shift_section(&mut doc, 1, -1));
        assert_eq!(levels(&doc), [1, 2, 3, 1]);
        for _ in 0..3 {
            assert!(shift_section(&mut doc, 0, 1));
        }
        assert_eq!(levels(&doc), [4, 5, 6, 1]);
        assert!(!shift_section(&mut doc, 0, 1), "A1x au niveau 6");
    }

    #[test]
    fn a_moved_item_updates_the_sections_it_leaves_and_joins() {
        let mut doc = parse("* TODO A\n- [x] a\n- [ ] b\n* TODO B\n- [x] c\n");
        let states = |doc: &Document| (doc.blocks[0].task.state, doc.blocks[2].task.state);
        let (todo, done) = (Some(TodoState::Todo), Some(TodoState::Done));
        // b descend sous B : A n'a plus que a (fait), B attend b.
        apply(&mut doc, 2, 0, Op::Move(1)).unwrap();
        assert_eq!(doc.blocks[2].text, "B");
        assert_eq!(states(&doc), (done, todo));
        // b remonte : retour à l'état de départ, B est fait.
        apply(&mut doc, 3, 0, Op::Move(-1)).unwrap();
        assert_eq!(doc.blocks[3].text, "B");
        assert_eq!(
            (doc.blocks[0].task.state, doc.blocks[3].task.state),
            (todo, done)
        );
    }

    #[test]
    fn states_and_priorities_live_on_headings_only() {
        let mut doc = parse("* A\ntexte\n");
        apply(&mut doc, 0, 0, Op::CycleTodo).unwrap();
        assert_eq!(doc.blocks[0].task.state, Some(TodoState::Todo));
        apply(&mut doc, 0, 0, Op::CycleTodo).unwrap();
        assert_eq!(doc.blocks[0].task.state, Some(TodoState::Done));
        apply(&mut doc, 0, 0, Op::ShiftPriority(-1)).unwrap();
        apply(&mut doc, 0, 0, Op::ShiftPriority(-1)).unwrap();
        assert_eq!(doc.blocks[0].task.priority, Some(Priority::B));
        apply(&mut doc, 0, 0, Op::TogglePercent).unwrap();
        assert_eq!(crate::serialize(&doc), "* DONE [#B] A [%]\ntexte\n");
        assert_eq!(
            apply(&mut doc, 0, 0, Op::SetPriority(Some(Priority::B))),
            None
        );
        assert_eq!(
            apply(&mut doc, 1, 0, Op::SetTodo(Some(TodoState::Todo))),
            None
        );
        // Redevenu texte, le titre perd son état.
        apply(&mut doc, 0, 0, Op::SetKind(Kind::Paragraph)).unwrap();
        assert_eq!(doc.blocks[0].task, Task::default());
        let mut doc = parse("* TODO A\n");
        join_previous(&mut doc, 0).unwrap();
        assert_eq!(doc.blocks[0].task, Task::default());
    }

    #[test]
    fn a_paragraph_made_a_heading_fits_on_one_line() {
        let mut doc = parse("a\nb\n");
        apply(&mut doc, 0, 0, Op::SetKind(Kind::Heading(2)));
        assert_eq!(texts(&doc), vec![(Kind::Heading(2), "a b")]);
    }
    #[test]
    fn a_style_is_set_on_the_word_or_selection_then_removed() {
        use crate::document::{Mark, Style};
        let mut doc = Document::empty();
        doc.push(Kind::Paragraph, "un mot ici".to_owned());
        // Sans sélection : le mot sous le curseur.
        assert_eq!(toggle_style(&mut doc, 0, (4, 4), Style::Bold), Some((3, 6)));
        let bold = Mark {
            start: 3,
            end: 6,
            style: Style::Bold,
        };
        assert_eq!(doc.blocks[0].marks, vec![bold]);
        assert_eq!(crate::serialize(&doc), "un **mot** ici\n");
        // Sur une sélection qui couvre le gras : posé sur toute la
        // sélection, puis retiré.
        assert!(toggle_style(&mut doc, 0, (0, 10), Style::Bold).is_some());
        assert_eq!(crate::serialize(&doc), "**un mot ici**\n");
        assert!(toggle_style(&mut doc, 0, (0, 10), Style::Bold).is_some());
        assert!(doc.blocks[0].marks.is_empty());
        // Entre deux mots, rien.
        assert_eq!(
            toggle_style(&mut doc, 0, (6, 6), Style::Italic),
            Some((3, 6))
        );
        assert_eq!(
            toggle_style(&mut doc, 0, (2, 2), Style::Italic),
            Some((0, 2))
        );
        assert_eq!(clear_styles(&mut doc, 0, (0, 10)), Some((0, 10)));
        assert!(doc.blocks[0].marks.is_empty());
        doc.blocks[0].text = "a  b".to_owned();
        assert_eq!(toggle_style(&mut doc, 0, (2, 2), Style::Italic), None);
        // Pas de mise en forme dans le code.
        doc.push(Kind::Code, "let x".to_owned());
        assert_eq!(toggle_style(&mut doc, 1, (0, 3), Style::Bold), None);
    }

    #[test]
    fn styles_follow_splits_and_joins() {
        use crate::document::{Mark, Style};
        let mut doc = Document::empty();
        doc.push(Kind::Paragraph, "abcdef".to_owned());
        doc.blocks[0].marks = vec![Mark {
            start: 1,
            end: 5,
            style: Style::Italic,
        }];
        split(&mut doc, 0, 3);
        assert_eq!(crate::serialize(&doc), "a*bc*\n\n*de*f\n");
        join_previous(&mut doc, 1);
        assert_eq!(crate::serialize(&doc), "a*bcde*f\n");
    }

    #[test]
    fn a_quote_keeps_its_lines() {
        use crate::document::Callout;
        let mut doc = Document::empty();
        doc.push(Kind::Paragraph, "une\ndeux".to_owned());
        apply(&mut doc, 0, 0, Op::SetKind(Kind::Quote));
        assert_eq!(crate::serialize(&doc), "> une\n> deux\n");
        apply(&mut doc, 0, 0, Op::SetKind(Kind::Callout(Callout::Danger)));
        assert_eq!(crate::serialize(&doc), "> [danger]\n> une\n> deux\n");
        // Retour arrière au début : du texte.
        join_previous(&mut doc, 0);
        assert_eq!(crate::serialize(&doc), "une\ndeux\n");
    }
}
