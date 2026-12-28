//! Tableaux (Ctrl+L) : créer ou convertir (taille saisie dans la barre
//! d'état), modifier la structure (`ops::table_op`), trier (question d'une
//! lettre), sommer une colonne, poser une formule (saisie dans la barre
//! d'état, `ops::set_formula`).

use cracotte::formula::Target;
use cracotte::ops::TableOp;
use cracotte::table::{Sort, grid, locate, position};

use super::*;

impl CracotteApp {
    /// Tableau du curseur et position du curseur ; sinon, un message.
    fn caret_table(&mut self) -> Option<(usize, usize)> {
        let found = self.caret_block()?;
        if self.buffer().doc.blocks[found.0].kind == Kind::Table {
            return Some(found);
        }
        self.message =
            "Placez d'abord le curseur dans un tableau (Ctrl+L n en crée un).".to_owned();
        None
    }

    /// Ctrl+L n : le paragraphe du curseur devient un tableau s'il a du
    /// texte (une rangée par ligne) ; sinon la barre d'état demande la
    /// taille du tableau à insérer.
    pub(super) fn start_table(&mut self) {
        let Some((index, _)) = self.caret_block() else {
            return;
        };
        let buffer = self.buffer_mut();
        let block = &buffer.doc.blocks[index];
        if block.kind == Kind::Table {
            self.message = "Le curseur est déjà dans un tableau.".to_owned();
            return;
        }
        if block.kind == Kind::Paragraph && !block.text.trim().is_empty() {
            if let Some(caret) = cracotte::ops::table_from_paragraph(&mut buffer.doc, index) {
                buffer.editor.focus(caret);
                buffer.refresh_dirty();
                self.message = "Paragraphe changé en tableau, une rangée par ligne.".to_owned();
            }
            return;
        }
        let ask = TableAsk::Size;
        let prompt = TablePrompt::new(
            (buffer.id, block.id),
            ask,
            "Taille du tableau (colonnes x rangées) : ".to_owned(),
            "3x2",
            keymap::chord_of(&Command::AskTable),
        );
        self.start_prompt(Prompt::Table(prompt));
    }

    /// Ctrl+L f (`column`) ou Ctrl+L : : formule de la colonne ou de la
    /// cellule du curseur, l'actuelle proposée dans la saisie.
    pub(super) fn start_formula(&mut self, column: bool) {
        let Some((index, at)) = self.caret_table() else {
            return;
        };
        let buffer = self.buffer();
        let doc = &buffer.doc;
        let Some(target) = cracotte::ops::formula_target(doc, index, at, column) else {
            return;
        };
        let current = cracotte::ops::formula_of(doc, index, target).unwrap_or_default();
        let label = format!("Formule de {} = ", target.write());
        let command = Command::AskFormula(column);
        let prompt = TablePrompt::new(
            (buffer.id, doc.blocks[index].id),
            TableAsk::Formula(target),
            label,
            &current,
            keymap::chord_of(&command),
        );
        self.start_prompt(Prompt::Table(prompt));
    }

    /// Entrée sur la taille ou la formule saisie.
    pub(super) fn submit_table(&mut self) {
        let Some(Prompt::Table(prompt)) = &self.prompt else {
            return;
        };
        if let Err(error) = prompt.check() {
            // La saisie reste ouverte, l'aperçu dit ce qui ne va pas.
            self.message = error;
            return;
        }
        let Some(Prompt::Table(prompt)) = self.prompt.take() else {
            return;
        };
        self.focus_document();
        let Some((buffer, index)) = buffers::locate(&mut self.buffers, prompt.buffer, prompt.block)
        else {
            return;
        };
        match prompt.ask {
            TableAsk::Size => {
                let Ok((columns, rows)) = read_size(&prompt.input) else {
                    return;
                };
                if let Some(caret) =
                    cracotte::ops::insert_table(&mut buffer.doc, index, columns, rows)
                {
                    buffer.editor.focus(caret);
                    buffer.refresh_dirty();
                    self.message = format!(
                        "Tableau de {columns} × {rows}. Tab : cellule suivante, Entrée : rangée suivante."
                    );
                }
            }
            TableAsk::Formula(target) => {
                // Les cellules calculées changent de longueur : le curseur
                // reste dans la sienne.
                let caret = buffer.editor.current.filter(|c| c.block == prompt.block);
                let cell = caret.map(|c| locate(&buffer.doc.blocks[index].text, c.at));
                let result =
                    cracotte::ops::set_formula(&mut buffer.doc, index, target, &prompt.input);
                if let Some((cell, offset)) = cell {
                    let rows = grid(&buffer.doc.blocks[index].text);
                    buffer.editor.focus(cracotte::ops::Caret {
                        block: prompt.block,
                        at: position(&rows, cell, offset),
                    });
                }
                buffer.refresh_dirty();
                let name = target.write();
                self.message = match result {
                    Ok((_, errors)) if !errors.is_empty() => {
                        format!("Formule de {name} : {}", errors.join(" "))
                    }
                    Ok(_) if prompt.input.trim().is_empty() => {
                        format!("Formule de {name} retirée.")
                    }
                    Ok(_) => format!("Formule de {name} posée, tableau recalculé."),
                    Err(error) => error,
                };
            }
        }
    }

    /// Ctrl+L t : comment trier, d'une lettre.
    pub(super) fn ask_sort(&mut self) {
        let Some((index, _)) = self.caret_table() else {
            return;
        };
        let buffer = self.buffer();
        self.start_prompt(Prompt::Ask(Question::Sort {
            buffer: buffer.id,
            block: buffer.doc.blocks[index].id,
        }));
    }

    /// Réponse à la question du tri : les rangées de la zone du curseur
    /// sont triées sur sa colonne.
    pub(super) fn sort_table(
        &mut self,
        buffer: BufferId,
        block: BlockId,
        key: Sort,
        reverse: bool,
    ) {
        let Some(position) = self.position_of(buffer) else {
            return;
        };
        self.switch_to(position);
        self.focus_document();
        let buffer = self.buffer_mut();
        if buffer.editor.current.map(|c| c.block) != Some(block) {
            return;
        }
        let changed = editor::apply_table(
            &mut buffer.doc,
            &mut buffer.editor,
            TableOp::Sort(key, reverse),
        );
        if changed {
            buffer.refresh_dirty();
        }
        self.message = if changed {
            "Rangées triées (entre les traits qui entourent le curseur).".to_owned()
        } else {
            "Les rangées étaient déjà dans cet ordre.".to_owned()
        };
    }

    /// Ctrl+L + : somme de la colonne du curseur, entre les traits qui
    /// entourent sa rangée, affichée et copiée.
    pub(super) fn table_sum(&mut self) {
        let Some((index, at)) = self.caret_table() else {
            return;
        };
        let Some((sum, count)) = cracotte::ops::table_sum(&self.buffer().doc, index, at) else {
            return;
        };
        let sum = cracotte::table::format_number(sum);
        self.message = if count == 0 {
            "Aucun nombre dans cette colonne (entre les traits autour du curseur).".to_owned()
        } else {
            format!("Somme de {count} cellule(s) : {sum} (copiée).")
        };
        if count > 0 {
            self.clipboard = Some(egui::OutputCommand::CopyText(sum));
        }
    }

    /// Ctrl+L … : modifier la structure du tableau du curseur.
    pub(super) fn table_command(&mut self, op: TableOp) {
        if self.caret_table().is_none() {
            return;
        }
        let buffer = self.buffer_mut();
        if editor::apply_table(&mut buffer.doc, &mut buffer.editor, op) {
            buffer.refresh_dirty();
            if op == TableOp::CycleAlign {
                self.message = self.column_alignment();
            }
            return;
        }
        self.message = match op {
            TableOp::MoveRow(_) => "La rangée ne peut pas aller plus loin.",
            TableOp::MoveColumn(_) => "La colonne ne peut pas aller plus loin.",
            TableOp::DeleteColumn => "Un tableau garde au moins une colonne.",
            _ => "Rien à changer.",
        }
        .to_owned();
    }

    /// `Colonne 2 : à droite.`
    fn column_alignment(&self) -> String {
        let buffer = self.buffer();
        let Some((index, caret)) =
            editor::table_index(&buffer.doc, &buffer.editor).zip(buffer.editor.current)
        else {
            return String::new();
        };
        let block = &buffer.doc.blocks[index];
        let (cell, _) = cracotte::table::locate(&block.text, caret.at);
        let align = block.table.align_of(cell.col);
        let shown = cracotte::table::shown_align(
            &block.table,
            &cracotte::table::grid(&block.text),
            cell.col,
        );
        match align {
            cracotte::table::Align::Auto => format!(
                "Colonne {} : alignement automatique ({}).",
                cell.col + 1,
                shown.label()
            ),
            align => format!("Colonne {} : {}.", cell.col + 1, align.label()),
        }
    }
}

/// `3x2`, `3 x 2`, `3×2`, `3` (deux rangées) : colonnes et rangées.
pub(super) fn read_size(input: &str) -> Result<(usize, usize), String> {
    let input = input.trim().to_lowercase();
    let (columns, rows) = input
        .split_once(['x', '×', '*'])
        .map_or((input.as_str(), "2"), |(c, r)| (c, r));
    let number = |s: &str| {
        s.trim()
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=100).contains(n))
    };
    match (number(columns), number(rows)) {
        (Some(c), Some(r)) => Ok((c, r)),
        _ => Err("Taille attendue : colonnes x rangées, de 1 à 100 (3x2).".to_owned()),
    }
}

/// Ce que demande une saisie du tableau.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableAsk {
    /// Taille du tableau à insérer.
    Size,
    /// Expression de la formule de cette cible.
    Formula(Target),
}

/// Saisie dans la barre d'état pour un tableau : sa taille, ou une
/// formule.
#[derive(Debug, Clone)]
pub struct TablePrompt {
    pub buffer: BufferId,
    pub block: BlockId,
    pub ask: TableAsk,
    pub label: String,
    pub input: String,
    pub chord: String,
    pub focus: bool,
}

impl TablePrompt {
    pub fn new(
        (buffer, block): (BufferId, BlockId),
        ask: TableAsk,
        label: String,
        input: &str,
        chord: String,
    ) -> Self {
        Self {
            buffer,
            block,
            ask,
            label,
            input: input.to_owned(),
            chord,
            focus: true,
        }
    }

    /// La saisie est-elle valable ? Sinon, pourquoi.
    pub fn check(&self) -> Result<(), String> {
        match self.ask {
            TableAsk::Size => read_size(&self.input).map(|_| ()),
            TableAsk::Formula(_) if self.input.trim().is_empty() => Ok(()),
            TableAsk::Formula(target) => {
                let expr = self.input.trim();
                let expr = expr.strip_prefix('=').unwrap_or(expr);
                cracotte::formula::Formula::parse(&format!("{}={expr}", target.write())).map(|_| ())
            }
        }
    }

    /// Ce que donnera Entrée.
    pub fn preview(&self) -> (String, bool) {
        match (self.check(), self.ask) {
            (Err(error), _) => (format!("→ {error}"), false),
            (Ok(()), TableAsk::Size) => {
                let (c, r) = read_size(&self.input).unwrap_or((1, 1));
                (format!("→ {c} colonne(s), {r} rangée(s)"), true)
            }
            (Ok(()), TableAsk::Formula(_)) if self.input.trim().is_empty() => {
                ("→ sans formule (retirée)".to_owned(), true)
            }
            (Ok(()), TableAsk::Formula(_)) => (
                "→ $2 colonne, @3 rangée, @2$3 cellule, vsum(@2..@-1), ;%.2f".to_owned(),
                true,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_read_loosely() {
        assert_eq!(read_size("3x2"), Ok((3, 2)));
        assert_eq!(read_size(" 4 × 5 "), Ok((4, 5)));
        assert_eq!(read_size("2"), Ok((2, 2)));
        assert!(read_size("0x2").is_err());
        assert!(read_size("deux").is_err());
    }
}
