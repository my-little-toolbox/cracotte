//! Formules des tableaux, à la manière du tableur d'Org (voir
//! `docs/format/tableaux.md`) : `$4=$2*$3` (formule de colonne),
//! `@>$2=vsum(@2..@-1)` (formule de cellule), références relatives, plages,
//! `vsum`, `vmean`, `vmin`, `vmax`, `vcount`, format `;%.2f`.
//!
//! Une formule est une instruction locale `@formula …` collée sous son
//! tableau. Les rangées se comptent à partir de 1 sans les traits, comme
//! dans Org ; `@I`, `@II`… désignent les traits. Les résultats s'écrivent
//! dans les cellules : le tableau reste lisible sans les formules.

use crate::table::{self, Table};

/// Nom de l'instruction qui porte une formule.
pub const FORMULA: &str = "formula";
/// Ce qu'écrit une formule qui ne se calcule pas.
pub const ERROR: &str = "#ERREUR";
/// Séparateur de plusieurs formules sur une ligne (comme `#+TBLFM` d'Org).
const SEPARATOR: &str = "::";
/// Passes de calcul au plus (une formule peut dépendre d'une autre).
const PASSES: usize = 10;

/// Rangée d'une référence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowRef {
    /// `@3` (à partir de 1).
    Abs(usize),
    /// `@-1`, `@+2`, `@0`.
    Rel(i64),
    /// `@<`, `@>` (`true`), avec un décalage (`@>-1`).
    End(bool, i64),
    /// `@I`, `@II`… (n° de trait à partir de 1), `@-I` (`Some(false)` :
    /// trait au-dessus), `@+I` (`Some(true)`), avec un décalage.
    Rule(Option<bool>, usize, i64),
}

/// Colonne d'une référence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColRef {
    Abs(usize),
    Rel(i64),
    End(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ref {
    row: Option<RowRef>,
    col: Option<ColRef>,
}

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Number(f64),
    Ref(Ref),
    Range(Ref, Ref),
    Neg(Box<Expr>),
    Binary(char, Box<Expr>, Box<Expr>),
    Call(Func, Box<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Func {
    Sum,
    Mean,
    Min,
    Max,
    Count,
}

impl Func {
    fn find(name: &str) -> Option<Self> {
        Some(match name {
            "vsum" => Func::Sum,
            "vmean" => Func::Mean,
            "vmin" => Func::Min,
            "vmax" => Func::Max,
            "vcount" => Func::Count,
            _ => return None,
        })
    }
}

/// Cellule que remplit une formule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// `$3` : toute la colonne, en-tête exclu (à partir de 1).
    Column(usize),
    /// `@2$3` : une cellule (à partir de 1).
    Field(usize, usize),
    /// `@>$3`, `@>$>`… : la dernière rangée (et la dernière colonne).
    LastRow(Option<usize>),
}

impl Target {
    /// `$3`, `@2$3`, `@>$3`.
    pub fn write(self) -> String {
        match self {
            Target::Column(c) => format!("${c}"),
            Target::Field(r, c) => format!("@{r}${c}"),
            Target::LastRow(Some(c)) => format!("@>${c}"),
            Target::LastRow(None) => "@>$>".to_owned(),
        }
    }

    /// Cellules remplies, dans `rows` rangées de `columns` colonnes, dont
    /// `header` d'en-tête.
    fn cells(self, rows: usize, columns: usize, header: usize) -> Vec<table::Cell> {
        let col = |c: usize| (1..=columns).contains(&c).then(|| c - 1);
        match self {
            Target::Column(c) => col(c)
                .map(|col| (header..rows).map(|row| table::Cell { row, col }).collect())
                .unwrap_or_default(),
            Target::Field(r, c) => match col(c) {
                Some(col) if (1..=rows).contains(&r) => vec![table::Cell { row: r - 1, col }],
                _ => Vec::new(),
            },
            Target::LastRow(c) => match c.map_or(Some(columns - 1), col) {
                Some(col) if rows > 0 => vec![table::Cell { row: rows - 1, col }],
                _ => Vec::new(),
            },
        }
    }
}

/// Une formule lue : `cible=expression;format`.
#[derive(Debug, Clone, PartialEq)]
pub struct Formula {
    pub target: Target,
    expr: Expr,
    /// `;%.2f` : nombre de décimales.
    decimals: Option<usize>,
}

impl Formula {
    /// `$4=$2*$3`, `@>$2=vsum(@2..@-1);%.2f`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let (target, rest) = text
            .split_once('=')
            .ok_or_else(|| format!("« {text} » : il manque `=`."))?;
        let target = parse_target(target.trim())
            .ok_or_else(|| format!("« {} » : cible inconnue ($3, @2$3, @>$3).", target.trim()))?;
        let (expr, decimals) = split_format(rest.trim())?;
        let expr = parse_expr(expr)?;
        Ok(Self {
            target,
            expr,
            decimals,
        })
    }
}

/// `expr;%.2f` → l'expression et le nombre de décimales.
fn split_format(text: &str) -> Result<(&str, Option<usize>), String> {
    let Some((expr, format)) = text.rsplit_once(';') else {
        return Ok((text, None));
    };
    let format = format.trim();
    let decimals = if format == "%d" {
        0
    } else {
        format
            .strip_prefix("%.")
            .and_then(|f| f.strip_suffix('f'))
            .and_then(|n| n.parse().ok())
            .filter(|&n: &usize| n <= 12)
            .ok_or_else(|| format!("« {format} » : format inconnu (%.2f, %d)."))?
    };
    Ok((expr.trim(), Some(decimals)))
}

fn parse_target(text: &str) -> Option<Target> {
    let mut p = Parser::new(text);
    let r = p.reference()?;
    if !p.done() {
        return None;
    }
    match (r.row, r.col) {
        (None, Some(ColRef::Abs(c))) if c > 0 => Some(Target::Column(c)),
        (Some(RowRef::Abs(r)), Some(ColRef::Abs(c))) if r > 0 && c > 0 => Some(Target::Field(r, c)),
        (Some(RowRef::End(true, 0)), Some(ColRef::Abs(c))) if c > 0 => {
            Some(Target::LastRow(Some(c)))
        }
        (Some(RowRef::End(true, 0)), Some(ColRef::End(true))) => Some(Target::LastRow(None)),
        _ => None,
    }
}

/// Longueur d'une expression, au plus : lue et calculée en descendant dans
/// ses opérations, une expression démesurée épuiserait la pile.
const MAX_LENGTH: usize = 1000;
/// Plus grand numéro de rangée ou de colonne, et plus grand décalage.
const MAX_NUMBER: usize = 1_000_000;

fn parse_expr(text: &str) -> Result<Expr, String> {
    if text.len() > MAX_LENGTH {
        return Err(format!(
            "Formule trop longue ({MAX_LENGTH} signes au plus)."
        ));
    }
    let mut p = Parser::new(text);
    let expr = p.sum();
    match expr {
        Some(expr) if p.done() => Ok(expr),
        _ => Err(format!(
            "« {text} » : formule illisible près de « {} ».",
            p.rest()
        )),
    }
}

struct Parser<'a> {
    chars: Vec<char>,
    at: usize,
    _text: &'a str,
}

impl<'a> Parser<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            chars: text.chars().collect(),
            at: 0,
            _text: text,
        }
    }

    fn rest(&self) -> String {
        self.chars[self.at.min(self.chars.len())..].iter().collect()
    }

    fn skip_spaces(&mut self) {
        while self.chars.get(self.at).is_some_and(|c| c.is_whitespace()) {
            self.at += 1;
        }
    }

    fn done(&mut self) -> bool {
        self.skip_spaces();
        self.at >= self.chars.len()
    }

    fn peek(&mut self) -> Option<char> {
        self.skip_spaces();
        self.chars.get(self.at).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn digits(&mut self) -> Option<usize> {
        let start = self.at;
        while self.chars.get(self.at).is_some_and(char::is_ascii_digit) {
            self.at += 1;
        }
        let text: String = self.chars[start..self.at].iter().collect();
        text.parse().ok().filter(|&n| n <= MAX_NUMBER)
    }

    /// `+2`, `-1` juste à cette place (sans espace).
    fn offset(&mut self) -> i64 {
        let sign = match self.chars.get(self.at) {
            Some('+') => 1,
            Some('-') => -1,
            _ => return 0,
        };
        let save = self.at;
        self.at += 1;
        match self.digits() {
            Some(n) => sign * n as i64,
            None => {
                self.at = save;
                0
            }
        }
    }

    fn rules(&mut self) -> usize {
        let start = self.at;
        while self.chars.get(self.at) == Some(&'I') {
            self.at += 1;
        }
        self.at - start
    }

    fn row(&mut self) -> Option<RowRef> {
        match self.chars.get(self.at)? {
            '<' | '>' => {
                let last = self.chars[self.at] == '>';
                self.at += 1;
                Some(RowRef::End(last, self.offset()))
            }
            'I' => {
                let n = self.rules();
                Some(RowRef::Rule(None, n, self.offset()))
            }
            '+' | '-' => {
                let below = self.chars[self.at] == '+';
                if self.chars.get(self.at + 1) == Some(&'I') {
                    self.at += 1;
                    let n = self.rules();
                    return Some(RowRef::Rule(Some(below), n, self.offset()));
                }
                self.at += 1;
                let n = self.digits()? as i64;
                Some(RowRef::Rel(if below { n } else { -n }))
            }
            _ => match self.digits()? {
                0 => Some(RowRef::Rel(0)),
                n => Some(RowRef::Abs(n)),
            },
        }
    }

    fn col(&mut self) -> Option<ColRef> {
        match self.chars.get(self.at)? {
            '<' => {
                self.at += 1;
                Some(ColRef::End(false))
            }
            '>' => {
                self.at += 1;
                Some(ColRef::End(true))
            }
            '+' | '-' => {
                let sign = if self.chars[self.at] == '+' { 1 } else { -1 };
                self.at += 1;
                Some(ColRef::Rel(sign * self.digits()? as i64))
            }
            _ => match self.digits()? {
                0 => Some(ColRef::Rel(0)),
                n => Some(ColRef::Abs(n)),
            },
        }
    }

    fn reference(&mut self) -> Option<Ref> {
        self.skip_spaces();
        let start = self.at;
        let row = if self.chars.get(self.at) == Some(&'@') {
            self.at += 1;
            Some(self.row()?)
        } else {
            None
        };
        let col = if self.chars.get(self.at) == Some(&'$') {
            self.at += 1;
            Some(self.col()?)
        } else {
            None
        };
        if row.is_none() && col.is_none() {
            self.at = start;
            return None;
        }
        Some(Ref { row, col })
    }

    fn sum(&mut self) -> Option<Expr> {
        let mut left = self.product()?;
        loop {
            let op = match self.peek() {
                Some(c @ ('+' | '-')) => c,
                _ => return Some(left),
            };
            self.at += 1;
            left = Expr::Binary(op, Box::new(left), Box::new(self.product()?));
        }
    }

    fn product(&mut self) -> Option<Expr> {
        let mut left = self.unary()?;
        loop {
            let op = match self.peek() {
                Some(c @ ('*' | '/')) => c,
                _ => return Some(left),
            };
            self.at += 1;
            left = Expr::Binary(op, Box::new(left), Box::new(self.unary()?));
        }
    }

    /// `-` s'applique après `^` : `-2^2` vaut `-4`.
    fn unary(&mut self) -> Option<Expr> {
        if self.eat('-') {
            return Some(Expr::Neg(Box::new(self.unary()?)));
        }
        self.power()
    }

    fn power(&mut self) -> Option<Expr> {
        let base = self.primary()?;
        if self.eat('^') {
            return Some(Expr::Binary('^', Box::new(base), Box::new(self.unary()?)));
        }
        Some(base)
    }

    fn primary(&mut self) -> Option<Expr> {
        match self.peek()? {
            '(' => {
                self.at += 1;
                let expr = self.sum()?;
                self.eat(')').then_some(expr)
            }
            '@' | '$' => {
                let from = self.reference()?;
                if self.chars.get(self.at..self.at + 2) == Some(&['.', '.']) {
                    self.at += 2;
                    let to = self.reference()?;
                    return Some(Expr::Range(from, to));
                }
                Some(Expr::Ref(from))
            }
            c if c.is_ascii_digit() || c == '.' => {
                let start = self.at;
                while self
                    .chars
                    .get(self.at)
                    .is_some_and(|c| c.is_ascii_digit() || *c == '.')
                {
                    self.at += 1;
                }
                if matches!(self.chars.get(self.at), Some('e' | 'E')) {
                    let save = self.at;
                    self.at += 1;
                    self.offset();
                    if !self.chars[save + 1..self.at]
                        .iter()
                        .any(char::is_ascii_digit)
                    {
                        self.digits();
                    }
                }
                let text: String = self.chars[start..self.at].iter().collect();
                text.parse().ok().map(Expr::Number)
            }
            c if c.is_alphabetic() => {
                let start = self.at;
                while self.chars.get(self.at).is_some_and(|c| c.is_alphanumeric()) {
                    self.at += 1;
                }
                let name: String = self.chars[start..self.at].iter().collect();
                let func = Func::find(&name)?;
                if !self.eat('(') {
                    return None;
                }
                let arg = self.sum()?;
                self.eat(')').then(|| Expr::Call(func, Box::new(arg)))
            }
            _ => None,
        }
    }
}

/// Valeur d'une expression : un nombre, une liste (plage), ou le texte
/// d'une cellule recopiée.
enum Value {
    Number(f64),
    List(Vec<f64>),
}

/// Ce qu'une formule voit du tableau.
struct Sheet<'a> {
    rows: &'a [Vec<String>],
    rules: &'a [usize],
    here: table::Cell,
}

impl Sheet<'_> {
    fn columns(&self) -> usize {
        table::columns(self.rows)
    }

    /// Rangée (indice) d'une référence ; `end` : fin d'une plage (un trait
    /// désigne alors la rangée au-dessus de lui).
    fn row(&self, r: Option<RowRef>, end: bool) -> Result<i64, String> {
        let here = self.here.row as i64;
        let last = self.rows.len() as i64 - 1;
        Ok(match r {
            None => here,
            Some(RowRef::Abs(n)) => n as i64 - 1,
            Some(RowRef::Rel(d)) => here + d,
            Some(RowRef::End(false, d)) => d,
            Some(RowRef::End(true, d)) => last + d,
            Some(RowRef::Rule(direction, n, d)) => {
                let rules: Vec<usize> = match direction {
                    None => self.rules.to_vec(),
                    Some(false) => self
                        .rules
                        .iter()
                        .rev()
                        .copied()
                        .filter(|&p| p as i64 <= here)
                        .collect(),
                    Some(true) => self
                        .rules
                        .iter()
                        .copied()
                        .filter(|&p| p as i64 > here)
                        .collect(),
                };
                let p = *rules
                    .get(n.saturating_sub(1))
                    .ok_or_else(|| "Trait introuvable.".to_owned())? as i64;
                (if end { p - 1 } else { p }) + d
            }
        })
    }

    fn col(&self, c: Option<ColRef>) -> i64 {
        let here = self.here.col as i64;
        match c {
            None => here,
            Some(ColRef::Abs(n)) => n as i64 - 1,
            Some(ColRef::Rel(d)) => here + d,
            Some(ColRef::End(false)) => 0,
            Some(ColRef::End(true)) => self.columns() as i64 - 1,
        }
    }

    fn cell(&self, row: i64, col: i64) -> Result<&str, String> {
        usize::try_from(row)
            .ok()
            .and_then(|r| self.rows.get(r))
            .and_then(|r| usize::try_from(col).ok().and_then(|c| r.get(c)))
            .map(|c| c.trim())
            .ok_or_else(|| format!("Référence hors du tableau (@{}${}).", row + 1, col + 1))
    }

    fn value(&self, r: Ref) -> Result<f64, String> {
        if matches!(r.row, Some(RowRef::Rule(None, _, 0))) {
            return Err("Un trait n'est pas une cellule.".to_owned());
        }
        let text = self.cell(self.row(r.row, false)?, self.col(r.col))?;
        if text.is_empty() {
            return Ok(0.0);
        }
        table::number(text).ok_or_else(|| format!("« {text} » n'est pas un nombre."))
    }

    fn range(&self, from: Ref, to: Ref) -> Result<Vec<f64>, String> {
        let (r1, r2) = (self.row(from.row, false)?, self.row(to.row, true)?);
        let (c1, c2) = (self.col(from.col), self.col(to.col.or(from.col)));
        let mut out = Vec::new();
        for row in r1.min(r2)..=r1.max(r2) {
            for col in c1.min(c2)..=c1.max(c2) {
                // Cellules vides ou sans nombre : ignorées, comme dans Org.
                if let Some(n) = table::number(self.cell(row, col)?) {
                    out.push(n);
                }
            }
        }
        Ok(out)
    }

    fn eval(&self, expr: &Expr) -> Result<Value, String> {
        let number = |v: Value| match v {
            Value::Number(n) => Ok(n),
            Value::List(_) => Err("Une plage ne s'emploie que dans vsum, vmean…".to_owned()),
        };
        Ok(Value::Number(match expr {
            Expr::Number(n) => *n,
            Expr::Ref(r) => self.value(*r)?,
            Expr::Range(a, b) => return Ok(Value::List(self.range(*a, *b)?)),
            Expr::Neg(e) => -number(self.eval(e)?)?,
            Expr::Binary(op, a, b) => {
                let (a, b) = (number(self.eval(a)?)?, number(self.eval(b)?)?);
                match op {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    '/' if b == 0.0 => return Err("Division par zéro.".to_owned()),
                    '/' => a / b,
                    _ => a.powf(b),
                }
            }
            Expr::Call(func, arg) => {
                let list = match self.eval(arg)? {
                    Value::Number(n) => vec![n],
                    Value::List(list) => list,
                };
                let n = list.len() as f64;
                match func {
                    Func::Sum => list.iter().sum(),
                    Func::Count => n,
                    Func::Mean if list.is_empty() => 0.0,
                    Func::Mean => list.iter().sum::<f64>() / n,
                    Func::Min => list.iter().copied().fold(f64::INFINITY, f64::min),
                    Func::Max => list.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                }
            }
        }))
    }
}

/// Résultat de `formula` dans la cellule `here` : un nombre écrit, ou le
/// texte de la cellule recopiée (`$2=$1`).
fn compute(
    formula: &Formula,
    rows: &[Vec<String>],
    rules: &[usize],
    here: table::Cell,
) -> Result<String, String> {
    let sheet = Sheet { rows, rules, here };
    // Une référence seule recopie la cellule, texte compris.
    if let (Expr::Ref(r), None) = (&formula.expr, formula.decimals) {
        let text = sheet.cell(sheet.row(r.row, false)?, sheet.col(r.col))?;
        if table::number(text).is_none() {
            return Ok(text.to_owned());
        }
    }
    let value = match sheet.eval(&formula.expr)? {
        Value::Number(n) => n,
        Value::List(_) => return Err("Une plage seule ne donne pas un nombre.".to_owned()),
    };
    if !value.is_finite() {
        return Err("Résultat infini.".to_owned());
    }
    Ok(match formula.decimals {
        Some(d) => format!("{value:.d$}"),
        None => table::format_number(value),
    })
}

/// Formules écrites dans le texte d'instructions `formula …` (plusieurs
/// par ligne, séparées par `::`). Celles qui ne se lisent pas sont
/// renvoyées à part, avec leur erreur.
pub fn read(lines: &[&str]) -> (Vec<Formula>, Vec<String>) {
    let mut formulas = Vec::new();
    let mut errors = Vec::new();
    for line in lines {
        for part in line
            .split(SEPARATOR)
            .map(str::trim)
            .filter(|p| !p.is_empty())
        {
            match Formula::parse(part) {
                Ok(f) => formulas.push(f),
                Err(e) => errors.push(e),
            }
        }
    }
    (formulas, errors)
}

/// Calcule les formules sur les cellules `rows` (texte tel qu'écrit dans
/// le fichier) : formules de colonne d'abord, puis de cellule, qui
/// l'emportent ; recommencé tant que quelque chose change (au plus
/// `PASSES` fois). Une formule qui ne se calcule pas écrit `ERROR`. Renvoie
/// les erreurs rencontrées, sans doublon.
pub fn recalculate(rows: &mut [Vec<String>], table: &Table, formulas: &[Formula]) -> Vec<String> {
    let mut errors: Vec<String> = Vec::new();
    if formulas.is_empty() || rows.is_empty() {
        return errors;
    }
    let columns = table::columns(rows);
    let header = table.header_rows(rows.len());
    let ordered = formulas
        .iter()
        .filter(|f| matches!(f.target, Target::Column(_)))
        .chain(
            formulas
                .iter()
                .filter(|f| !matches!(f.target, Target::Column(_))),
        );
    let ordered: Vec<&Formula> = ordered.collect();
    // Une cellule qui a sa formule n'est pas remplie par celle de sa
    // colonne.
    let fields: Vec<table::Cell> = ordered
        .iter()
        .filter(|f| !matches!(f.target, Target::Column(_)))
        .flat_map(|f| f.target.cells(rows.len(), columns, header))
        .collect();
    for _ in 0..PASSES {
        errors.clear();
        let mut changed = false;
        for formula in &ordered {
            let column = matches!(formula.target, Target::Column(_));
            for cell in formula.target.cells(rows.len(), columns, header) {
                if column && fields.contains(&cell) {
                    continue;
                }
                let result = compute(formula, rows, &table.rules, cell).unwrap_or_else(|e| {
                    if !errors.contains(&e) {
                        errors.push(e);
                    }
                    ERROR.to_owned()
                });
                let slot = &mut rows[cell.row][cell.col];
                if *slot != result {
                    *slot = result;
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    errors
}

/// Cible de la formule écrite `text` (`$3=…` → `$3`), pour la retrouver.
pub fn target_of(text: &str) -> Option<Target> {
    parse_target(text.split_once('=')?.0.trim())
}

/// Réécrit les références absolues d'une formule (`$3`, `@2`) quand des
/// colonnes ou des rangées bougent : `col` et `row` donnent le nouveau
/// numéro (à partir de 1) d'un ancien, `None` pour une colonne ou une rangée
/// retirée (la référence reste alors telle quelle).
pub fn renumber(
    text: &str,
    row: &dyn Fn(usize) -> Option<usize>,
    col: &dyn Fn(usize) -> Option<usize>,
) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        out.push(c);
        i += 1;
        if c != '@' && c != '$' {
            continue;
        }
        let start = i;
        while chars.get(i).is_some_and(char::is_ascii_digit) {
            i += 1;
        }
        if start == i {
            continue;
        }
        let n: usize = chars[start..i]
            .iter()
            .collect::<String>()
            .parse()
            .unwrap_or(0);
        let mapped = if n == 0 {
            None
        } else if c == '@' {
            row(n)
        } else {
            col(n)
        };
        out.push_str(&mapped.unwrap_or(n).to_string());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(text: &str) -> Vec<Vec<String>> {
        table::grid(text)
    }

    fn run(text: &str, rules: &[usize], formulas: &[&str]) -> (Vec<Vec<String>>, Vec<String>) {
        let mut grid = rows(text);
        let table = Table {
            rules: rules.to_vec(),
            align: Vec::new(),
        };
        let (formulas, errors) = read(formulas);
        assert!(errors.is_empty(), "{errors:?}");
        let errors = recalculate(&mut grid, &table, &formulas);
        (grid, errors)
    }

    #[test]
    fn column_formulas_skip_the_header() {
        let (grid, errors) = run(
            "Fruit\tPrix\tQté\tTotal\npomme\t2\t3\t\npoire\t1,5\t2\t",
            &[1],
            &["$4=$2*$3"],
        );
        assert!(errors.is_empty());
        assert_eq!(grid[0][3], "Total");
        assert_eq!(grid[1][3], "6");
        assert_eq!(grid[2][3], "3");
    }

    #[test]
    fn field_formulas_sum_between_rules() {
        let (grid, errors) = run(
            "Fruit\tTotal\npomme\t6\npoire\t3\nTotal\t",
            &[1, 3],
            &["@>$2=vsum(@I..@II)", "@1$1=@1$1"],
        );
        assert!(errors.is_empty());
        assert_eq!(grid[3][1], "9");
        assert_eq!(grid[0][0], "Fruit");
        let (grid, _) = run(
            "a\t1\nb\t2\nc\t3\nmoy\t",
            &[3],
            &["@>$2=vmean(@<..@-1);%.2f", "$1=$1"],
        );
        assert_eq!(grid[3][1], "2.00");
        assert_eq!(grid[3][0], "moy");
    }

    #[test]
    fn formulas_depend_on_each_other() {
        let (grid, _) = run(
            "1\t\t\n2\t\t",
            &[],
            &["$3=$2+1", "$2=$1*10", "@2$1=vmax(@1$2..@1$3)"],
        );
        // `$3` dépend de `$2`, lui de `$1`, et `@2$1` de la première
        // rangée : calculé jusqu'à ce que rien ne change.
        assert_eq!(grid[0], ["1", "10", "11"]);
        assert_eq!(grid[1], ["11", "110", "111"]);
    }

    #[test]
    fn arithmetic_and_errors() {
        let (grid, errors) = run(
            "2\t\t\t\t\t",
            &[],
            &[
                "$2=-$1^2+(3-1)*2",
                "$3=1/0",
                "$4=$1/4",
                "$5=vcount($1..$4)",
                "$6=$9",
            ],
        );
        assert_eq!(grid[0][1], "0");
        assert_eq!(grid[0][2], ERROR);
        assert_eq!(grid[0][3], "0.5");
        assert_eq!(grid[0][4], "3");
        assert_eq!(grid[0][5], ERROR);
        assert_eq!(errors.len(), 2);
        assert!(Formula::parse("$1=2+").is_err());
        assert!(Formula::parse("x=2").is_err());
        assert!(Formula::parse("$1=foo(2)").is_err());
        assert!(Formula::parse("$1=1;%z").is_err());
        assert_eq!(target_of("@>$3 = 1"), Some(Target::LastRow(Some(3))));
    }

    #[test]
    fn references_follow_moved_columns() {
        let swap = |n: usize| {
            Some(match n {
                1 => 2,
                2 => 1,
                n => n,
            })
        };
        let same = |n: usize| Some(n);
        assert_eq!(
            renumber("$3=$1*$2+$-1+@2$1", &same, &swap),
            "$3=$2*$1+$-1+@2$2"
        );
        assert_eq!(renumber("@2$1=@-1", &|_| Some(5), &same), "@5$1=@-1");
    }

    /// Bornes, plages et références de toutes sortes, sur un même tableau.
    #[test]
    fn every_kind_of_reference_is_computed() {
        let table = "a\tb\tc\n1\t2\t\n3\t4\t\n5\t6\t";
        for (formula, expected) in [
            ("@2$3=vmin(@I..@>$1)", "1"),
            ("@2$3=vmax($<..$2)", "2"),
            ("@2$3=vsum($-2..$-1)", "3"),
            ("@2$3=@+1$1", "3"),
            ("@3$3=@-1$-1", "2"),
            ("@3$3=@0$1", "3"),
            ("@3$3=@>-1$1", "3"),
            ("@2$3=@<+2$2", "4"),
            ("@4$3=vsum(@-I$1..@0$1)", "9"),
            ("@4$3=vmean(@-I$1..@0$1)", "3"),
            ("@>$>=vcount(@I$1..@>$2)", "6"),
            ("@2$3=2^3^2", "512"),
            ("@2$3=1.5e2+1e-1;%.1f", "150.1"),
            ("@2$3=7/2;%d", "4"),
            ("@2$3=vsum(4)", "4"),
            ("@2$3=vmean(@1$1..@1$2)", "0"),
            ("@2$3=@1$>", "c"),
            ("@2$3= ( 1 + 2 ) * 3 ", "9"),
        ] {
            let (grid, errors) = run(table, &[1], &[formula]);
            assert!(errors.is_empty(), "{formula} : {errors:?}");
            let cell = match target_of(formula).unwrap() {
                Target::Field(r, c) => &grid[r - 1][c - 1],
                _ => grid.last().unwrap().last().unwrap(),
            };
            assert_eq!(cell, expected, "{formula}");
        }
    }

    #[test]
    fn what_cannot_be_computed_says_why() {
        for (formula, why) in [
            ("$3=@I$1", "Un trait n'est pas une cellule."),
            ("$3=vsum(@IIII..@>)", "Trait introuvable."),
            ("$3=@1$1..@2$1", "Une plage seule"),
            ("$3=1+@1$1..@2$1", "Une plage ne s'emploie que"),
            ("$3=vmin(@1$1..@1$1)", "Résultat infini."),
            ("$3=@9$9", "hors du tableau"),
            ("$3=1+@1$1", "n'est pas un nombre"),
        ] {
            let (_, errors) = run("a\tb\tc\n1\t2\t", &[1], &[formula]);
            assert!(
                errors.iter().any(|e| e.contains(why)),
                "{formula} : {errors:?}"
            );
        }
        let (formulas, errors) = read(&["$1=2 :: $2 :: @0$1=3 :: $1=)"]);
        assert_eq!((formulas.len(), errors.len()), (1, 3), "{errors:?}");
        // Cible hors du tableau : rien à remplir, rien ne casse.
        for formula in ["$9=1", "@9$1=1", "@1$9=1", "@>$9=1"] {
            let (grid, _) = run("a", &[], &[formula]);
            assert_eq!(grid, [["a"]], "{formula}");
        }
    }

    /// Une formule vient d'un fichier : ni un nombre démesuré ni des
    /// milliers de parenthèses ne doivent arrêter l'application.
    #[test]
    fn hostile_formulas_are_refused() {
        for n in [
            "9223372036854775807",
            "9223372036854775808",
            "99999999999999999999",
        ] {
            for formula in [
                "@-N", "@+N", "$-N", "$+N", "@>+N", "@>-N", "@N$N", "@<..@>-N",
            ] {
                let formula = format!("$1=vsum({})", formula.replace('N', n));
                let (formulas, _) = read(&[&formula]);
                let _ = recalculate(&mut rows("1\t2"), &Table::default(), &formulas);
            }
        }
        for deep in ["(", "-", "2^", "vsum(", "1+", "1*"] {
            assert!(Formula::parse(&format!("$1={}1", deep.repeat(200_000))).is_err());
        }
        assert!(Formula::parse(&format!("$1={}1{}", "(".repeat(20), ")".repeat(20))).is_ok());
        // Une longue somme n'est pas une expression profonde pour autant.
        let long = format!("$1=1{}", "+1".repeat(400));
        assert_eq!(run("a", &[], &[&long]).0, [["401"]]);
    }

    /// N'importe quels signes : une erreur au pire, jamais un arrêt.
    #[test]
    fn random_formulas_never_break() {
        const SIGNS: [&str; 24] = [
            "$", "@", "1", "2", "0", ">", "<", "I", "+", "-", "*", "/", "^", "(", ")", "..",
            "vsum(", "vmin(", "=", ";%.2f", ".", "e", " ", "é",
        ];
        let mut r = crate::random_tests::Random::new(1);
        for _ in 0..20_000 {
            let body: String = (0..r.below(12)).map(|_| r.pick(&SIGNS)).collect();
            let (formulas, _) = read(&[&format!("$1={body}"), &body]);
            recalculate(&mut rows("1\t2\n\tx"), &Table::default(), &formulas);
            renumber(&body, &|n| Some(n + 1), &|_| None);
        }
    }
}
