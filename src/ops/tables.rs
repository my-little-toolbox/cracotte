//! Opérations sur les tableaux (`Kind::Table`, voir `table`), comme
//! l'éditeur de tableaux d'Org : passer d'une cellule à l'autre, ajouter,
//! retirer, déplacer rangées et colonnes, traits, alignement, tri, formules.
//!
//! Chaque opération travaille sur les cellules telles qu'elles s'écrivent
//! (liens et dates compris, `inline::write`) puis les relit : liens et
//! dates suivent ainsi leur cellule. Le curseur garde sa cellule (rangée,
//! colonne, position dans la cellule). Après tout changement, les formules
//! du tableau sont recalculées.

use super::{Caret, NewBlock, Op};
use crate::document::{Document, Kind};
use crate::formula::{self, Formula, Target};
use crate::inline;
use crate::table::{self, Align, Cell, Table};

/// Demandes des raccourcis du tableau (Ctrl+L …) sur la cellule du curseur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableOp {
    /// Rangée vide au-dessus (`false`) ou au-dessous (`true`) de celle du
    /// curseur.
    InsertRow(bool),
    DeleteRow,
    /// Rangée vers le haut (`-1`) ou le bas (`1`) ; elle passe un trait
    /// avant de passer une rangée, comme dans Org.
    MoveRow(i32),
    /// Colonne vide à gauche de celle du curseur.
    InsertColumn,
    DeleteColumn,
    /// Colonne vers la gauche (`-1`) ou la droite (`1`).
    MoveColumn(i32),
    /// Trait sous la rangée du curseur : posé, ou retiré s'il y en a un.
    ToggleRule,
    /// Alignement de la colonne : automatique, à gauche, au centre, à
    /// droite.
    CycleAlign,
    /// Vider la cellule.
    ClearCell,
    /// Trier les rangées de la zone du curseur (entre deux traits) sur sa
    /// colonne ; `true` : ordre inverse.
    Sort(table::Sort, bool),
}

/// Cellules du tableau `index` telles qu'elles s'écrivent (liens compris).
fn written(doc: &Document, index: usize) -> Vec<Vec<String>> {
    let block = &doc.blocks[index];
    table::grid(&inline::write(
        &block.text,
        &block.links,
        &block.stamps,
        &block.marks,
    ))
}

/// Remplace les cellules du tableau `index` (telles qu'elles s'écrivent) et
/// ses traits ; vrai si quelque chose a changé.
fn store(doc: &mut Document, index: usize, mut rows: Vec<Vec<String>>, mut meta: Table) -> bool {
    let columns = table::columns(&rows);
    table::square(&mut rows, columns);
    meta.fit(rows.len(), columns);
    let (text, links, stamps, marks) = inline::parse(&table::join(&rows));
    let block = &mut doc.blocks[index];
    let changed = block.text != text
        || block.links != links
        || block.stamps != stamps
        || block.marks != marks
        || block.table != meta;
    (
        block.text,
        block.links,
        block.stamps,
        block.marks,
        block.table,
    ) = (text, links, stamps, marks, meta);
    changed
}

/// Curseur dans la cellule `cell` du tableau `index`, à `offset`
/// caractères de son début (ramené à sa longueur).
fn caret_in(doc: &Document, index: usize, cell: Cell, offset: usize) -> Caret {
    let block = &doc.blocks[index];
    let rows = table::grid(&block.text);
    let last = rows.len().saturating_sub(1);
    let row = cell.row.min(last);
    let col = cell.col.min(rows[row].len().saturating_sub(1));
    Caret {
        block: block.id,
        at: table::position(&rows, Cell { row, col }, offset),
    }
}

fn table_at(doc: &Document, index: usize) -> Option<&crate::document::Block> {
    doc.blocks.get(index).filter(|b| b.kind == Kind::Table)
}

/// Instructions `@formula` collées sous le tableau `index` : indice du
/// bloc et formules qu'il porte.
fn formula_blocks(doc: &Document, index: usize) -> Vec<(usize, String)> {
    (index + 1..doc.attached_end(index))
        .filter_map(|i| {
            let text = doc.blocks[i].text.trim();
            let value = text.strip_prefix(formula::FORMULA)?;
            value
                .starts_with(char::is_whitespace)
                .then(|| (i, value.trim().to_owned()))
        })
        .collect()
}

/// Formules du tableau `index` (celles qui se lisent) et erreurs de
/// lecture.
pub fn table_formulas(doc: &Document, index: usize) -> (Vec<Formula>, Vec<String>) {
    let blocks = formula_blocks(doc, index);
    let lines: Vec<&str> = blocks.iter().map(|(_, f)| f.as_str()).collect();
    formula::read(&lines)
}

/// Recalcule les formules du tableau `index`. Renvoie si des cellules ont
/// changé, et les erreurs (de lecture comme de calcul).
pub fn recalculate(doc: &mut Document, index: usize) -> (bool, Vec<String>) {
    if table_at(doc, index).is_none() {
        return (false, Vec::new());
    }
    let (formulas, mut errors) = table_formulas(doc, index);
    if formulas.is_empty() {
        return (false, errors);
    }
    let mut rows = written(doc, index);
    let meta = doc.blocks[index].table.clone();
    errors.extend(formula::recalculate(&mut rows, &meta, &formulas));
    (store(doc, index, rows, meta), errors)
}

/// Réécrit les références absolues des formules du tableau `index` après
/// un déplacement de rangées ou de colonnes (voir `formula::renumber`).
fn renumber(
    doc: &mut Document,
    index: usize,
    row: &dyn Fn(usize) -> Option<usize>,
    col: &dyn Fn(usize) -> Option<usize>,
) {
    for (i, value) in formula_blocks(doc, index) {
        let value = formula::renumber(&value, row, col);
        doc.blocks[i].text = format!("{} {value}", formula::FORMULA);
    }
}

/// Après une modification du texte du tableau `index` dans le champ
/// (frappe, collage), curseur en `at` : rangées remises à la même largeur,
/// traits ramenés aux rangées, formules recalculées. Renvoie le curseur
/// (même cellule, même position) si le texte a changé.
pub fn table_edited(doc: &mut Document, index: usize, at: usize) -> Option<Caret> {
    let block = table_at(doc, index)?;
    let (cell, offset) = table::locate(&block.text, at);
    let meta = block.table.clone();
    let rows = written(doc, index);
    let mut changed = store(doc, index, rows, meta);
    changed |= recalculate(doc, index).0;
    changed.then(|| caret_in(doc, index, cell, offset))
}

/// Tab (`1`) ou Maj+Tab (`-1`) : début de la cellule suivante ou
/// précédente. Tab dans la dernière cellule ajoute une rangée. Renvoie le
/// curseur et si le document a changé.
pub fn table_step(
    doc: &mut Document,
    index: usize,
    at: usize,
    delta: i32,
) -> Option<(Caret, bool)> {
    let block = table_at(doc, index)?;
    let (cell, _) = table::locate(&block.text, at);
    let rows = table::grid(&block.text);
    let columns = table::columns(&rows);
    let flat = cell.row * columns + cell.col;
    if delta > 0 && flat + 1 >= rows.len() * columns {
        let mut written = written(doc, index);
        written.push(vec![String::new(); columns]);
        let meta = doc.blocks[index].table.clone();
        store(doc, index, written, meta);
        recalculate(doc, index);
        let row = cell.row + 1;
        return Some((caret_in(doc, index, Cell { row, col: 0 }, 0), true));
    }
    let flat = if delta > 0 {
        flat + 1
    } else {
        flat.checked_sub(1)?
    };
    let cell = Cell {
        row: flat / columns,
        col: flat % columns,
    };
    Some((caret_in(doc, index, cell, 0), false))
}

/// Entrée : même colonne, rangée suivante ; sous la dernière, une rangée
/// s'ajoute. Entrée dans une dernière rangée vide (pas la seule) la retire
/// et sort du tableau : un paragraphe s'ouvre sous lui. Renvoie le curseur
/// et si le document a changé.
pub fn table_enter(doc: &mut Document, index: usize, at: usize) -> Option<(Caret, bool)> {
    let block = table_at(doc, index)?;
    let (cell, _) = table::locate(&block.text, at);
    let rows = table::grid(&block.text);
    let columns = table::columns(&rows);
    if cell.row + 1 < rows.len() {
        let below = Cell {
            row: cell.row + 1,
            ..cell
        };
        return Some((caret_in(doc, index, below, 0), false));
    }
    let empty = rows[cell.row].iter().all(|c| c.trim().is_empty());
    let mut written = written(doc, index);
    let meta = doc.blocks[index].table.clone();
    if empty && rows.len() > 1 {
        written.pop();
        store(doc, index, written, meta);
        recalculate(doc, index);
        let caret = super::apply(doc, index, 0, Op::Insert(NewBlock::Paragraph))?;
        return Some((caret, true));
    }
    written.push(vec![String::new(); columns]);
    store(doc, index, written, meta);
    recalculate(doc, index);
    let below = Cell {
        row: cell.row + 1,
        ..cell
    };
    Some((caret_in(doc, index, below, 0), true))
}

/// Applique `op` au tableau `index`, curseur en `at`. Renvoie le curseur
/// si le document a changé.
pub fn table_op(doc: &mut Document, index: usize, at: usize, op: TableOp) -> Option<Caret> {
    let block = table_at(doc, index)?;
    let (cell, offset) = table::locate(&block.text, at);
    let mut meta = block.table.clone();
    let mut rows = written(doc, index);
    let count = rows.len();
    let columns = table::columns(&rows);
    let (Cell { row, col }, mut target) = (cell, cell);
    let mut offset = offset;
    // Nouveau numéro (à partir de 1) d'une ancienne rangée, d'une
    // ancienne colonne, pour les formules.
    let mut row_map: Option<Box<dyn Fn(usize) -> Option<usize>>> = None;
    let mut col_map: Option<Box<dyn Fn(usize) -> Option<usize>>> = None;
    match op {
        TableOp::InsertRow(below) => {
            let at = row + usize::from(below);
            rows.insert(at, vec![String::new(); columns]);
            // Un trait au-dessus de la rangée du curseur reste au-dessus
            // de la nouvelle quand elle s'insère au-dessus (comme Org).
            for r in &mut meta.rules {
                if *r > at || (*r == at && below) {
                    *r += 1;
                }
            }
            target = Cell { row: at, col };
            offset = 0;
            row_map = Some(Box::new(move |n| Some(if n > at { n + 1 } else { n })));
        }
        TableOp::DeleteRow => {
            if count == 1 {
                rows[0] = vec![String::new(); columns];
            } else {
                rows.remove(row);
                for r in &mut meta.rules {
                    if *r > row {
                        *r -= 1;
                    }
                }
                row_map = Some(Box::new(move |n| match n.cmp(&(row + 1)) {
                    std::cmp::Ordering::Less => Some(n),
                    std::cmp::Ordering::Equal => None,
                    std::cmp::Ordering::Greater => Some(n - 1),
                }));
            }
            target = Cell {
                row: row.min(rows.len() - 1),
                col,
            };
            offset = 0;
        }
        TableOp::MoveRow(delta) => {
            // Le trait collé à la rangée, du côté où elle va, passe de
            // l'autre côté ; sinon elle échange sa place avec la voisine.
            let edge = if delta < 0 { row } else { row + 1 };
            if let Some(i) = meta.rules.iter().position(|&r| r == edge) {
                if (delta < 0 && row == 0) || (delta > 0 && row + 1 == count) {
                    return None;
                }
                meta.rules[i] = if delta < 0 { row + 1 } else { row };
            } else {
                let other = if delta < 0 {
                    row.checked_sub(1)?
                } else {
                    row + 1
                };
                if other >= count {
                    return None;
                }
                rows.swap(row, other);
                target = Cell { row: other, col };
                let (a, b) = (row + 1, other + 1);
                row_map = Some(Box::new(move |n| {
                    Some(if n == a {
                        b
                    } else if n == b {
                        a
                    } else {
                        n
                    })
                }));
            }
        }
        TableOp::InsertColumn => {
            for r in &mut rows {
                r.insert(col, String::new());
            }
            if col < meta.align.len() {
                meta.align.insert(col, Align::Auto);
            }
            offset = 0;
            col_map = Some(Box::new(move |n| Some(if n > col { n + 1 } else { n })));
        }
        TableOp::DeleteColumn => {
            if columns == 1 {
                return None;
            }
            for r in &mut rows {
                r.remove(col);
            }
            if col < meta.align.len() {
                meta.align.remove(col);
            }
            target = Cell {
                row,
                col: col.min(columns - 2),
            };
            offset = 0;
            col_map = Some(Box::new(move |n| match n.cmp(&(col + 1)) {
                std::cmp::Ordering::Less => Some(n),
                std::cmp::Ordering::Equal => None,
                std::cmp::Ordering::Greater => Some(n - 1),
            }));
        }
        TableOp::MoveColumn(delta) => {
            let other = if delta < 0 {
                col.checked_sub(1)?
            } else {
                col + 1
            };
            if other >= columns {
                return None;
            }
            for r in &mut rows {
                r.swap(col, other);
            }
            meta.align.resize(columns, Align::Auto);
            meta.align.swap(col, other);
            target = Cell { row, col: other };
            let (a, b) = (col + 1, other + 1);
            col_map = Some(Box::new(move |n| {
                Some(if n == a {
                    b
                } else if n == b {
                    a
                } else {
                    n
                })
            }));
        }
        TableOp::ToggleRule => {
            let below = row + 1;
            match meta.rules.iter().position(|&r| r == below) {
                Some(i) => {
                    meta.rules.remove(i);
                }
                None => meta.rules.push(below),
            }
        }
        TableOp::CycleAlign => {
            meta.align.resize(columns, Align::Auto);
            meta.align[col] = meta.align[col].next();
        }
        TableOp::ClearCell => {
            rows[row][col].clear();
            offset = 0;
        }
        TableOp::Sort(key, reverse) => {
            let region = table::region(&meta, count, row);
            if !table::sort(&mut rows, region, col, key, reverse) {
                return None;
            }
            // Le curseur reste à sa place dans le tableau : la zone triée
            // est ce qu'on regarde.
        }
    }
    let changed = store(doc, index, rows, meta);
    if row_map.is_some() || col_map.is_some() {
        let same = |n: usize| Some(n);
        let row: &dyn Fn(usize) -> Option<usize> = row_map.as_deref().unwrap_or(&same);
        let col: &dyn Fn(usize) -> Option<usize> = col_map.as_deref().unwrap_or(&same);
        renumber(doc, index, row, col);
    }
    let recalculated = recalculate(doc, index).0;
    (changed || recalculated).then(|| caret_in(doc, index, target, offset))
}

/// Cellule du caractère `at` du tableau `index`, comme l'écrivent les
/// formules : `@2$3`.
pub fn cell_name(doc: &Document, index: usize, at: usize) -> Option<String> {
    let block = table_at(doc, index)?;
    let (cell, _) = table::locate(&block.text, at);
    Some(format!("@{}${}", cell.row + 1, cell.col + 1))
}

/// Somme des nombres de la colonne du curseur, entre les traits qui
/// entourent sa rangée (comme `C-c +` d'Org) : la somme et le nombre de
/// cellules comptées.
pub fn table_sum(doc: &Document, index: usize, at: usize) -> Option<(f64, usize)> {
    let block = table_at(doc, index)?;
    let (cell, _) = table::locate(&block.text, at);
    let rows = table::grid(&block.text);
    let region = table::region(&block.table, rows.len(), cell.row);
    Some(table::sum(&rows, region, cell.col))
}

/// Tableau vide de `columns` colonnes et `rows` rangées, un trait sous la
/// première s'il y en a plusieurs (l'en-tête, comme `C-c |` d'Org) : il
/// prend la place du bloc `index` si c'est un paragraphe vide, sinon
/// s'insère après lui. Le curseur va dans sa première cellule.
pub fn insert_table(
    doc: &mut Document,
    index: usize,
    columns: usize,
    rows: usize,
) -> Option<Caret> {
    doc.blocks.get(index)?;
    let (columns, rows) = (columns.clamp(1, 100), rows.clamp(1, 1000));
    let cells = vec![vec![String::new(); columns]; rows];
    let meta = Table {
        rules: if rows > 1 { vec![1] } else { Vec::new() },
        align: Vec::new(),
    };
    Some(place_table(doc, index, cells, meta))
}

/// Le paragraphe `index` devient un tableau, une rangée par ligne (voir
/// `table::from_text` : `|`, tabulations, `;`, `,` ou espaces). `None` si
/// ce n'est pas un paragraphe avec du texte.
pub fn table_from_paragraph(doc: &mut Document, index: usize) -> Option<Caret> {
    let block = doc
        .blocks
        .get(index)
        .filter(|b| b.kind == Kind::Paragraph && !b.text.trim().is_empty())?;
    let source = inline::write(&block.text, &block.links, &block.stamps, &block.marks);
    let (rows, rules) = table::from_text(&source);
    let block = &mut doc.blocks[index];
    block.kind = Kind::Table;
    let meta = Table {
        rules,
        align: Vec::new(),
    };
    store(doc, index, rows, meta);
    Some(caret_in(doc, index, Cell { row: 0, col: 0 }, 0))
}

fn place_table(doc: &mut Document, index: usize, rows: Vec<Vec<String>>, meta: Table) -> Caret {
    let empty = doc.blocks[index].kind == Kind::Paragraph && doc.blocks[index].text.is_empty();
    let at = if empty {
        doc.blocks[index].kind = Kind::Table;
        index
    } else {
        let block = doc.new_block(Kind::Table, String::new());
        let at = doc.attached_end(index);
        doc.blocks.insert(at, block);
        at
    };
    store(doc, at, rows, meta);
    caret_in(doc, at, Cell { row: 0, col: 0 }, 0)
}

/// Expression de la formule qui remplit `target` dans le tableau `index`
/// (`$2*$3` pour `$4=$2*$3`), s'il y en a une.
pub fn formula_of(doc: &Document, index: usize, target: Target) -> Option<String> {
    formula_blocks(doc, index)
        .into_iter()
        .find_map(|(_, line)| {
            line.split("::").map(str::trim).find_map(|part| {
                (formula::target_of(part) == Some(target))
                    .then(|| part.split_once('=').map(|(_, e)| e.trim().to_owned()))
                    .flatten()
            })
        })
}

/// Cible d'une formule pour la cellule du caractère `at` du tableau
/// `index` : sa colonne (`column`), ou elle seule. La dernière rangée,
/// sous un trait, s'écrit `@>` (elle le reste quand on ajoute des
/// rangées), comme les totaux d'Org.
pub fn formula_target(doc: &Document, index: usize, at: usize, column: bool) -> Option<Target> {
    let block = table_at(doc, index)?;
    let (cell, _) = table::locate(&block.text, at);
    let rows = table::grid(&block.text).len();
    let last = cell.row + 1 == rows && block.table.rules.contains(&cell.row) && rows > 1;
    Some(if column {
        Target::Column(cell.col + 1)
    } else if last {
        Target::LastRow(Some(cell.col + 1))
    } else {
        Target::Field(cell.row + 1, cell.col + 1)
    })
}

/// Pose (ou retire, `expr` vide) la formule de `target` du tableau
/// `index` : une instruction `@formula cible=expression` collée sous lui,
/// qui remplace celle de la même cible. Puis tout est recalculé. `Err` :
/// formule illisible (rien n'a changé). Renvoie si le document a changé et
/// les erreurs de calcul.
pub fn set_formula(
    doc: &mut Document,
    index: usize,
    target: Target,
    expr: &str,
) -> Result<(bool, Vec<String>), String> {
    table_at(doc, index).ok_or_else(|| "Pas de tableau ici.".to_owned())?;
    let expr = expr.trim();
    let expr = expr.strip_prefix('=').unwrap_or(expr).trim();
    let written = format!("{}={expr}", target.write());
    if !expr.is_empty() {
        Formula::parse(&written)?;
    }
    let mut changed = false;
    // Retirer l'ancienne formule de cette cible (blocs vidés retirés,
    // du dernier au premier pour garder les indices).
    for (i, line) in formula_blocks(doc, index).into_iter().rev() {
        let parts: Vec<&str> = line.split("::").map(str::trim).collect();
        let kept: Vec<&str> = parts
            .iter()
            .copied()
            .filter(|p| !p.is_empty() && formula::target_of(p) != Some(target))
            .collect();
        if kept.len() == parts.len() {
            continue;
        }
        changed = true;
        if kept.is_empty() {
            doc.blocks.remove(i);
        } else {
            doc.blocks[i].text = format!("{} {}", formula::FORMULA, kept.join(" :: "));
        }
    }
    if !expr.is_empty() {
        let block = doc.new_block(
            Kind::Directive { local: true },
            format!("{} {written}", formula::FORMULA),
        );
        let at = doc.attached_end(index);
        doc.blocks.insert(at, block);
        changed = true;
    }
    let (recalculated, errors) = recalculate(doc, index);
    Ok((changed || recalculated, errors))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn cells(doc: &Document, index: usize) -> String {
        doc.blocks[index].text.clone()
    }

    #[test]
    fn tab_and_enter_walk_and_grow_the_table() {
        let mut doc = parse::parse("| a | b |\n| c | d |\n");
        // Tab : cellule suivante ; dans la dernière, une rangée de plus.
        assert_eq!(table_step(&mut doc, 0, 0, 1).unwrap().0.at, 2);
        assert_eq!(table_step(&mut doc, 0, 3, 1).unwrap().0.at, 4);
        assert_eq!(table_step(&mut doc, 0, 0, -1), None);
        let (caret, changed) = table_step(&mut doc, 0, 7, 1).unwrap();
        assert!(changed);
        assert_eq!(cells(&doc, 0), "a\tb\nc\td\n\t");
        assert_eq!(caret.at, 8);
        // Entrée dans la dernière rangée vide : elle part, on sort.
        let (caret, changed) = table_enter(&mut doc, 0, 9).unwrap();
        assert!(changed);
        assert_eq!(cells(&doc, 0), "a\tb\nc\td");
        assert_eq!(doc.blocks[1].kind, Kind::Paragraph);
        assert_eq!(caret.block, doc.blocks[1].id);
        // Entrée ailleurs : même colonne, rangée suivante.
        assert_eq!(
            table_enter(&mut doc, 0, 3).unwrap(),
            (
                Caret {
                    block: doc.blocks[0].id,
                    at: 6
                },
                false
            )
        );
    }

    #[test]
    fn rows_and_columns_move_with_their_links() {
        let mut doc = parse::parse("| [x](https://a.fr) | 1 |\n|---+---|\n| y | 2 |\n");
        let caret = table_op(&mut doc, 0, 0, TableOp::MoveColumn(1)).unwrap();
        assert_eq!(cells(&doc, 0), "1\tx\n2\ty");
        assert_eq!(doc.blocks[0].links[0].start, 2);
        assert_eq!(caret.at, 2);
        // La rangée passe d'abord le trait, puis la rangée.
        table_op(&mut doc, 0, 4, TableOp::MoveRow(-1)).unwrap();
        assert_eq!(doc.blocks[0].table.rules, [2]);
        assert_eq!(cells(&doc, 0), "1\tx\n2\ty");
        table_op(&mut doc, 0, 4, TableOp::MoveRow(-1)).unwrap();
        assert_eq!(cells(&doc, 0), "2\ty\n1\tx");
        assert_eq!(doc.blocks[0].links[0].start, 6);
        assert_eq!(table_op(&mut doc, 0, 0, TableOp::MoveRow(-1)), None);
    }

    #[test]
    fn inserting_and_deleting_keeps_rules_and_alignment() {
        let mut doc = parse::parse("| <r> |   |\n| a   | b |\n|-----+---|\n| c   | d |\n");
        assert_eq!(doc.blocks[0].table.align, [Align::Right]);
        table_op(&mut doc, 0, 0, TableOp::InsertColumn).unwrap();
        assert_eq!(cells(&doc, 0), "\ta\tb\n\tc\td");
        assert_eq!(doc.blocks[0].table.align, [Align::Auto, Align::Right]);
        table_op(&mut doc, 0, 0, TableOp::InsertRow(true)).unwrap();
        assert_eq!(doc.blocks[0].table.rules, [2]);
        table_op(&mut doc, 0, 0, TableOp::InsertRow(false)).unwrap();
        assert_eq!(doc.blocks[0].table.rules, [3]);
        table_op(&mut doc, 0, 0, TableOp::DeleteRow).unwrap();
        assert_eq!(cells(&doc, 0), "\ta\tb\n\t\t\n\tc\td");
        table_op(&mut doc, 0, 5, TableOp::DeleteRow).unwrap();
        table_op(&mut doc, 0, 0, TableOp::DeleteColumn).unwrap();
        assert_eq!(cells(&doc, 0), "a\tb\nc\td");
        assert_eq!(doc.blocks[0].table.rules, [1]);
        table_op(&mut doc, 0, 0, TableOp::ToggleRule).unwrap();
        assert!(doc.blocks[0].table.rules.is_empty());
        table_op(&mut doc, 0, 2, TableOp::CycleAlign).unwrap();
        assert_eq!(doc.blocks[0].table.align, [Align::Right, Align::Left]);
    }

    #[test]
    fn formulas_are_set_recalculated_and_renumbered() {
        let mut doc = parse::parse(
            "| Prix | Qté | Total |\n|---+---+---|\n| 2 | 3 | |\n| 4 | 5 | |\n|---+---+---|\n| | | |\n",
        );
        let target = formula_target(&doc, 0, 9, true).unwrap();
        assert_eq!(target, Target::Column(3));
        let (changed, errors) = set_formula(&mut doc, 0, target, "$1*$2").unwrap();
        assert!(changed && errors.is_empty());
        let last = doc.blocks[0].text.chars().count();
        let total = formula_target(&doc, 0, last, false).unwrap();
        assert_eq!(total, Target::LastRow(Some(3)));
        set_formula(&mut doc, 0, total, "vsum(@I..@II)").unwrap();
        assert_eq!(
            cells(&doc, 0),
            "Prix\tQté\tTotal\n2\t3\t6\n4\t5\t20\n\t\t26"
        );
        assert_eq!(formula_of(&doc, 0, target).as_deref(), Some("$1*$2"));
        assert!(set_formula(&mut doc, 0, target, "$1*").is_err());
        // Une valeur changée : tout suit.
        doc.blocks[0].text = doc.blocks[0].text.replacen('2', "7", 1);
        table_edited(&mut doc, 0, 0);
        assert_eq!(
            cells(&doc, 0),
            "Prix\tQté\tTotal\n7\t3\t21\n4\t5\t20\n\t\t41"
        );
        // Colonnes déplacées : les références suivent.
        table_op(&mut doc, 0, 0, TableOp::MoveColumn(1)).unwrap();
        assert_eq!(doc.blocks[1].text, "formula $3=$2*$1");
        let text = parse::serialize(&doc);
        assert!(
            text.contains("@formula $3=$2*$1\n@formula @>$3=vsum(@I..@II)\n"),
            "{text}"
        );
        // Formule retirée.
        set_formula(&mut doc, 0, total, "").unwrap();
        assert_eq!(formula_blocks(&doc, 0).len(), 1);
    }

    #[test]
    fn tables_are_created_or_converted() {
        let mut doc = parse::parse("Nom;Âge\nAlice;30\n");
        let caret = table_from_paragraph(&mut doc, 0).unwrap();
        assert_eq!(doc.blocks[0].kind, Kind::Table);
        assert_eq!(cells(&doc, 0), "Nom\tÂge\nAlice\t30");
        assert_eq!(caret.at, 0);
        let caret = insert_table(&mut doc, 0, 3, 2).unwrap();
        assert_eq!(doc.blocks[1].text, "\t\t\n\t\t");
        assert_eq!(doc.blocks[1].table.rules, [1]);
        assert_eq!(caret.block, doc.blocks[1].id);
        assert_eq!(table_sum(&doc, 0, 14), Some((30.0, 1)));
        assert_eq!(cell_name(&doc, 0, 14).as_deref(), Some("@2$2"));
    }

    #[test]
    fn sorting_the_rows_of_the_region() {
        let mut doc = parse::parse("| n |\n|---|\n| b |\n| a |\n|---|\n| z |\n");
        table_op(&mut doc, 0, 2, TableOp::Sort(table::Sort::Alpha, false)).unwrap();
        assert_eq!(cells(&doc, 0), "n\na\nb\nz");
        assert_eq!(
            table_op(&mut doc, 0, 2, TableOp::Sort(table::Sort::Alpha, false)),
            None
        );
    }
}
