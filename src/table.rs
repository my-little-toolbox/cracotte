//! Tableaux, comme ceux d'Org (`| a | b |` dans le fichier, voir
//! `docs/format/tableaux.md`), sans affichage.
//!
//! Le texte d'un bloc `Kind::Table` contient ses cellules : une tabulation
//! (`CELL`) entre deux cellules, un retour à la ligne (`ROW`) entre deux
//! rangées, toutes de même largeur. Curseur, sélection, recherche, liens et
//! dates s'y posent comme dans un paragraphe ; la mise en page en colonnes
//! est celle de `style::table_job`. Ce qui n'est pas du texte (traits
//! horizontaux, alignement imposé) est dans `Table`.

/// Séparateur de deux cellules d'une rangée, dans `Block::text`.
pub const CELL: char = '\t';
/// Séparateur de deux rangées, dans `Block::text`.
pub const ROW: char = '\n';

/// Ce qu'un tableau porte en plus de ses cellules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Table {
    /// Traits horizontaux (`|---+---|` dans le fichier) : `r` est un trait
    /// au-dessus de la rangée `r` (`0` : en haut, le nombre de rangées :
    /// en bas). Triés, sans doublon.
    pub rules: Vec<usize>,
    /// Alignement imposé, par colonne (`| <r> | <c> |` dans le fichier) ;
    /// une colonne absente est `Align::Auto`.
    pub align: Vec<Align>,
}

impl Table {
    /// Alignement imposé à la colonne `col`.
    pub fn align_of(&self, col: usize) -> Align {
        self.align.get(col).copied().unwrap_or_default()
    }

    /// Rangées d'en-tête : celles au-dessus du premier trait, s'il en a
    /// au-dessus et au-dessous de lui (sinon aucune).
    pub fn header_rows(&self, rows: usize) -> usize {
        self.rules
            .iter()
            .copied()
            .find(|&r| r > 0)
            .filter(|&r| r < rows)
            .unwrap_or(0)
    }

    /// Ramène les traits à `rows` rangées : triés, sans doublon, aucun
    /// au-delà du bas ; retire l'alignement des colonnes au-delà de
    /// `columns` et celui qui ne dit rien.
    pub fn fit(&mut self, rows: usize, columns: usize) {
        for rule in &mut self.rules {
            *rule = (*rule).min(rows);
        }
        self.rules.sort_unstable();
        self.rules.dedup();
        self.align.truncate(columns);
        while self.align.last() == Some(&Align::Auto) {
            self.align.pop();
        }
    }
}

/// Alignement d'une colonne.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Align {
    /// À droite si la colonne contient surtout des nombres, à gauche sinon
    /// (comme Org).
    #[default]
    Auto,
    Left,
    Center,
    Right,
}

impl Align {
    /// Lettre du fichier (`<l>`, `<c>`, `<r>`) ; aucune pour `Auto`.
    pub fn letter(self) -> Option<char> {
        match self {
            Align::Auto => None,
            Align::Left => Some('l'),
            Align::Center => Some('c'),
            Align::Right => Some('r'),
        }
    }

    pub fn from_letter(c: char) -> Option<Self> {
        [Align::Left, Align::Center, Align::Right]
            .into_iter()
            .find(|a| a.letter() == Some(c))
    }

    /// Auto → gauche → centre → droite → auto.
    pub fn next(self) -> Self {
        match self {
            Align::Auto => Align::Left,
            Align::Left => Align::Center,
            Align::Center => Align::Right,
            Align::Right => Align::Auto,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Align::Auto => "automatique",
            Align::Left => "à gauche",
            Align::Center => "au centre",
            Align::Right => "à droite",
        }
    }
}

/// Une cellule désignée par sa rangée et sa colonne (à partir de 0).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub row: usize,
    pub col: usize,
}

/// Les cellules de `text`, rangée par rangée.
pub fn grid(text: &str) -> Vec<Vec<String>> {
    text.split(ROW)
        .map(|row| row.split(CELL).map(str::to_owned).collect())
        .collect()
}

/// Le texte d'un tableau à partir de ses cellules.
pub fn join(rows: &[Vec<String>]) -> String {
    rows.iter()
        .map(|row| row.join(&CELL.to_string()))
        .collect::<Vec<_>>()
        .join(&ROW.to_string())
}

/// Nombre de colonnes (la rangée la plus large).
pub fn columns(rows: &[Vec<String>]) -> usize {
    rows.iter().map(Vec::len).max().unwrap_or(1).max(1)
}

/// Toutes les rangées à la même largeur, `columns` au moins, une cellule
/// sans tabulation ni retour à la ligne (devenus des espaces).
pub fn square(rows: &mut Vec<Vec<String>>, columns: usize) {
    if rows.is_empty() {
        rows.push(Vec::new());
    }
    for row in rows.iter_mut() {
        row.resize(columns.max(1), String::new());
        for cell in row.iter_mut() {
            if cell.contains([CELL, ROW, '\r']) {
                *cell = cell.replace([CELL, ROW, '\r'], " ");
            }
        }
    }
}

/// Cellule du caractère `at` de `text`, et position dans la cellule.
pub fn locate(text: &str, at: usize) -> (Cell, usize) {
    let (mut row, mut col, mut offset) = (0, 0, 0);
    for c in text.chars().take(at) {
        match c {
            ROW => (row, col, offset) = (row + 1, 0, 0),
            CELL => (col, offset) = (col + 1, 0),
            _ => offset += 1,
        }
    }
    (Cell { row, col }, offset)
}

/// Position (en caractères) du début de la cellule `cell` dans les
/// rangées `rows`, plus `offset` (ramené à la longueur de la cellule).
pub fn position(rows: &[Vec<String>], cell: Cell, offset: usize) -> usize {
    let mut at = 0;
    for row in &rows[..cell.row.min(rows.len())] {
        at += row.iter().map(|c| c.chars().count() + 1).sum::<usize>();
    }
    let Some(row) = rows.get(cell.row) else {
        return at.saturating_sub(1);
    };
    for c in &row[..cell.col.min(row.len())] {
        at += c.chars().count() + 1;
    }
    let len = row.get(cell.col).map_or(0, |c| c.chars().count());
    at + offset.min(len)
}

/// Nombre écrit dans une cellule : `12`, `-3.5`, `3,5`, `1e3`, `1 000`
/// (espaces ignorées) ; `None` sinon.
pub fn number(cell: &str) -> Option<f64> {
    let cell: String = cell
        .trim()
        .chars()
        .filter(|c| !matches!(c, ' ' | '\u{a0}' | '\u{202f}'))
        .collect();
    if cell.is_empty()
        || cell
            .chars()
            .any(|c| c.is_alphabetic() && c != 'e' && c != 'E')
    {
        return None;
    }
    cell.replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
}

/// Alignement d'une colonne tel qu'il s'affiche : l'imposé, sinon à
/// droite si au moins la moitié de ses cellules non vides (hors en-tête)
/// sont des nombres.
pub fn shown_align(table: &Table, rows: &[Vec<String>], col: usize) -> Align {
    match table.align_of(col) {
        Align::Auto => {
            let header = table.header_rows(rows.len());
            let cells: Vec<&str> = rows[header..]
                .iter()
                .filter_map(|r| r.get(col))
                .map(|c| c.trim())
                .filter(|c| !c.is_empty())
                .collect();
            let numbers = cells.iter().filter(|c| number(c).is_some()).count();
            if !cells.is_empty() && numbers * 2 >= cells.len() {
                Align::Right
            } else {
                Align::Left
            }
        }
        align => align,
    }
}

/// Rangées de la zone de la rangée `row`, entre le trait au-dessus d'elle
/// et celui au-dessous (comme le tri et la somme d'Org) : début, fin
/// (exclue).
pub fn region(table: &Table, rows: usize, row: usize) -> (usize, usize) {
    let start = table
        .rules
        .iter()
        .copied()
        .filter(|&r| r <= row)
        .max()
        .unwrap_or(0);
    let end = table
        .rules
        .iter()
        .copied()
        .find(|&r| r > row)
        .unwrap_or(rows)
        .min(rows);
    (start, end)
}

/// Façon de trier les rangées (Ctrl+L t).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    /// Ordre alphabétique, sans tenir compte des majuscules ni des accents.
    Alpha,
    /// Nombres croissants (une cellule sans nombre va à la fin).
    Numeric,
    /// Dates, la plus ancienne d'abord (une cellule sans date va à la fin).
    Time,
}

/// Clef de tri d'une cellule : lettres sans accent ni majuscule.
fn alpha_key(cell: &str) -> String {
    cell.trim()
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            'ç' => 'c',
            'ÿ' => 'y',
            c => c,
        })
        .collect()
}

/// Trie les rangées `start..end` sur la colonne `col` (`reverse` : dans
/// l'ordre inverse). Les rangées égales gardent leur ordre. Vrai si l'ordre
/// a changé.
pub fn sort(
    rows: &mut [Vec<String>],
    (start, end): (usize, usize),
    col: usize,
    key: Sort,
    reverse: bool,
) -> bool {
    let end = end.min(rows.len());
    if start >= end {
        return false;
    }
    let cell = |row: &Vec<String>| row.get(col).cloned().unwrap_or_default();
    let before = rows[start..end].to_vec();
    let slice = &mut rows[start..end];
    match key {
        Sort::Alpha => {
            slice.sort_by_cached_key(|r| alpha_key(&cell(r)));
            if reverse {
                slice.reverse();
                // Les égales gardent leur ordre, même à l'envers.
                slice.sort_by_cached_key(|r| std::cmp::Reverse(alpha_key(&cell(r))));
            }
        }
        Sort::Numeric | Sort::Time => {
            let value = |row: &Vec<String>| -> Option<f64> {
                let text = cell(row);
                match key {
                    Sort::Numeric => number(&text),
                    _ => time_key(&text),
                }
            };
            // Sans valeur : à la fin, dans les deux sens.
            slice.sort_by(|a, b| {
                let (a, b) = (value(a), value(b));
                match (a, b) {
                    (Some(a), Some(b)) if reverse => b.total_cmp(&a),
                    (Some(a), Some(b)) => a.total_cmp(&b),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (None, None) => std::cmp::Ordering::Equal,
                }
            });
        }
    }
    rows[start..end] != before[..]
}

/// Première date d'une cellule (`2026-12-08 mar.`, `<2026-12-08 Tue>`…),
/// en minutes, pour trier.
fn time_key(cell: &str) -> Option<f64> {
    let chars: Vec<(usize, char)> = cell.char_indices().collect();
    chars.iter().find_map(|&(i, _)| {
        let rest = &cell[i..];
        let rest = rest.strip_prefix(['<', '[']).unwrap_or(rest);
        let date = iso_date(rest.get(..10)?)?;
        let minutes = rest
            .get(10..)
            .and_then(|r| r.split_whitespace().find_map(hour_minutes))
            .unwrap_or(0);
        Some(date.days() as f64 * 1440.0 + minutes as f64)
    })
}

/// `2026-12-08`.
fn iso_date(text: &str) -> Option<crate::date::Date> {
    let mut parts = text.split('-');
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    if y.len() != 4 || m.len() != 2 || d.len() != 2 {
        return None;
    }
    crate::date::Date::new(y.parse().ok()?, m.parse().ok()?, d.parse().ok()?)
}

/// `14:30` → minutes depuis minuit.
fn hour_minutes(word: &str) -> Option<i64> {
    let word = word.trim_end_matches(['>', ']']);
    let (h, m) = word.split_once(':')?;
    let (h, m): (i64, i64) = (h.parse().ok()?, m.get(..2)?.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Somme des nombres de la colonne `col` dans les rangées `start..end`, et
/// combien de cellules en contenaient un.
pub fn sum(rows: &[Vec<String>], (start, end): (usize, usize), col: usize) -> (f64, usize) {
    rows[start.min(rows.len())..end.min(rows.len())]
        .iter()
        .filter_map(|r| r.get(col).and_then(|c| number(c)))
        .fold((0.0, 0), |(total, n), x| (total + x, n + 1))
}

/// Nombre tel qu'il s'écrit dans une cellule : entier sans décimale, sinon
/// au plus dix décimales, sans zéro final.
pub fn format_number(x: f64) -> String {
    if x == x.trunc() && x.abs() < 1e15 {
        return format!("{}", x as i64);
    }
    let text = format!("{x:.10}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

/// Cellules tirées d'un paragraphe, une rangée par ligne : coupées aux
/// `|` (un tableau d'Org ou de Markdown collé ; ses lignes `|---` sont des
/// traits), sinon aux tabulations, aux `;`, aux `,`, ou aux suites d'au
/// moins deux espaces — le premier séparateur que le texte contient. Renvoie
/// les rangées et les traits.
pub fn from_text(text: &str) -> (Vec<Vec<String>>, Vec<usize>) {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let mut rows = Vec::new();
    let mut rules = Vec::new();
    if lines.iter().any(|l| l.trim_start().starts_with('|')) {
        for line in &lines {
            let line = line.trim();
            if is_rule_line(line) {
                rules.push(rows.len());
                continue;
            }
            let line = line.strip_prefix('|').unwrap_or(line);
            let line = line.strip_suffix('|').unwrap_or(line);
            rows.push(line.split('|').map(|c| c.trim().to_owned()).collect());
        }
    } else {
        let split: fn(&str) -> Vec<String> = if text.contains(CELL) {
            |l| l.split(CELL).map(|c| c.trim().to_owned()).collect()
        } else if text.contains(';') {
            |l| l.split(';').map(|c| c.trim().to_owned()).collect()
        } else if text.contains(',') {
            |l| l.split(',').map(|c| c.trim().to_owned()).collect()
        } else {
            |l| {
                l.trim()
                    .split("  ")
                    .map(str::trim)
                    .filter(|c| !c.is_empty())
                    .map(str::to_owned)
                    .collect()
            }
        };
        rows = lines.iter().map(|l| split(l)).collect();
    }
    let columns = columns(&rows);
    square(&mut rows, columns);
    let mut table = Table {
        rules,
        align: Vec::new(),
    };
    table.fit(rows.len(), columns);
    (rows, table.rules)
}

/// `|---+---|`, `|-----|`, `|:--|--:|` (Markdown) : un trait.
pub fn is_rule_line(line: &str) -> bool {
    let line = line.trim();
    line.starts_with("|-") || line.starts_with("|:-") && line.chars().all(|c| "|:-+ ".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(text: &str) -> Vec<Vec<String>> {
        grid(text)
    }

    #[test]
    fn cells_are_located_by_their_characters() {
        let text = "ab\tc\nd\tef";
        assert_eq!(locate(text, 0), (Cell { row: 0, col: 0 }, 0));
        assert_eq!(locate(text, 2), (Cell { row: 0, col: 0 }, 2));
        assert_eq!(locate(text, 3), (Cell { row: 0, col: 1 }, 0));
        assert_eq!(locate(text, 5), (Cell { row: 1, col: 0 }, 0));
        assert_eq!(locate(text, 9), (Cell { row: 1, col: 1 }, 2));
        let grid = rows(text);
        for at in 0..=text.chars().count() {
            let (cell, offset) = locate(text, at);
            assert_eq!(position(&grid, cell, offset), at);
        }
        assert_eq!(join(&grid), text);
    }

    #[test]
    fn numbers_are_read_loosely() {
        assert_eq!(number(" 12 "), Some(12.0));
        assert_eq!(number("3,5"), Some(3.5));
        assert_eq!(number("1 000"), Some(1000.0));
        assert_eq!(number("-2e3"), Some(-2000.0));
        assert_eq!(number("abc"), None);
        assert_eq!(number(""), None);
        assert_eq!(number("12 pommes"), None);
        assert_eq!(format_number(3.0), "3");
        assert_eq!(format_number(2.5), "2.5");
        assert_eq!(format_number(1.0 / 3.0), "0.3333333333");
    }

    #[test]
    fn number_columns_are_aligned_right() {
        let table = Table {
            rules: vec![1],
            align: vec![Align::Auto, Align::Center],
        };
        let grid = rows("Nom\tPrix\tQté\npomme\t2\t3\npoire\t1,5\t");
        assert_eq!(shown_align(&table, &grid, 0), Align::Left);
        assert_eq!(shown_align(&table, &grid, 1), Align::Center);
        assert_eq!(shown_align(&table, &grid, 2), Align::Right);
        assert_eq!(table.header_rows(3), 1);
        assert_eq!(Table::default().header_rows(3), 0);
    }

    #[test]
    fn sorting_stays_between_rules() {
        let table = Table {
            rules: vec![1, 4],
            align: Vec::new(),
        };
        let mut grid = rows("Nom\tN\nÉric\t10\nalice\t9\nbob\t\nTotal\t19");
        assert_eq!(region(&table, 5, 2), (1, 4));
        assert_eq!(region(&table, 5, 0), (0, 1));
        assert!(sort(&mut grid, (1, 4), 0, Sort::Alpha, false));
        let names: Vec<&str> = grid.iter().map(|r| r[0].as_str()).collect();
        assert_eq!(names, ["Nom", "alice", "bob", "Éric", "Total"]);
        assert!(sort(&mut grid, (1, 4), 1, Sort::Numeric, true));
        let names: Vec<&str> = grid.iter().map(|r| r[0].as_str()).collect();
        assert_eq!(names, ["Nom", "Éric", "alice", "bob", "Total"]);
        assert_eq!(sum(&grid, (1, 4), 1), (19.0, 2));
        let mut dates = rows("<2026-12-08 Tue>\n2025-01-01\nrien");
        assert!(sort(&mut dates, (0, 3), 0, Sort::Time, false));
        assert_eq!(dates[0][0], "2025-01-01");
    }

    #[test]
    fn text_becomes_cells() {
        let (grid, rules) = from_text("| a | b |\n|---+---|\n| 1 | 2 |\n");
        assert_eq!(grid, rows("a\tb\n1\t2"));
        assert_eq!(rules, [1]);
        let (grid, _) = from_text("nom;âge\nAlice;30;x");
        assert_eq!(grid, rows("nom\tâge\t\nAlice\t30\tx"));
        let (grid, _) = from_text("un  deux   trois");
        assert_eq!(grid, rows("un\tdeux\ttrois"));
    }
}
