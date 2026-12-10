//! Liens, dates et mise en forme dans le texte d'un bloc. Dans le
//! fichier, la syntaxe de Markdown pour un lien, `[texte](cible)`, et pour
//! la mise en forme : `**gras**`, `*italique*` (ou `_italique_`),
//! `++souligné++`, `~~barré~~`, `` `code` `` ; celle d'Org pour une date,
//! `<2026-12-08 Tue>` ou `[2026-12-08 Tue]`. Dans le document, un texte
//! sans balisage, des `Link`, des `Stamp` et des `Mark` (positions en
//! caractères).
//!
//! Les délimiteurs se lisent à peu près comme en CommonMark (ouvrir devant
//! autre chose qu'un blanc, fermer après, règle de trois) : `2 * 3 * 4`
//! reste du texte. Le code est pris tel quel, entre
//! autant d'accents graves qu'il le faut (`` `` a`b `` ``).
//!
//! Échappements du fichier : `\\`, `\[`, `\*`, `\_`, `` \` ``, `\~`, `\+`
//! partout, `\]` dans le texte d'un lien, `\)` dans sa cible, `\:` devant
//! des étiquettes écrites à la fin du texte d'un titre (`parse::serialize`),
//! `\<` devant un texte qui se lirait comme une date, `\(` juste après une
//! date inactive. Une autre suite `\x` reste telle quelle.

use crate::date::Timestamp;
use crate::document::{Link, Mark, Span, Stamp, Style};

/// Texte sans balisage, liens, dates et mise en forme.
pub type Parsed = (String, Vec<Link>, Vec<Stamp>, Vec<Mark>);

/// Texte du fichier → texte sans balisage, liens, dates et mise en forme.
pub fn parse(raw: &str) -> Parsed {
    Reader::new(raw, true).read()
}

fn is_escapable(c: char) -> bool {
    matches!(
        c,
        '\\' | '[' | ']' | '(' | ')' | ':' | '<' | '*' | '_' | '`' | '~' | '+'
    )
}

/// Morceau du texte lu : caractère, suite de délimiteurs (indice dans
/// `Reader::delims`), ou passage d'un seul tenant (lien, date, code).
enum Tok {
    Char(char),
    Delim(usize),
    Atom(Atom),
}

struct Atom {
    text: String,
    kind: AtomKind,
    /// Mise en forme du texte d'un lien, relative à son début.
    marks: Vec<Mark>,
}

enum AtomKind {
    Link(String),
    Stamp(Timestamp),
    Code,
}

/// Suite de délimiteurs `*`, `_`, `~~` ou `++`.
struct Delim {
    ch: char,
    count: usize,
    left: usize,
    can_open: bool,
    can_close: bool,
    active: bool,
    /// Correspondances fermées ici (délimiteurs pris au début de la
    /// suite) et ouvertes ici (pris à la fin).
    closes: Vec<usize>,
    opens: Vec<usize>,
    used: usize,
}

struct Reader {
    chars: Vec<char>,
    /// Position en octets de chaque caractère (et de la fin).
    bytes: Vec<usize>,
    raw: String,
    /// Liens et dates reconnus (pas dans le texte d'un lien).
    spans: bool,
    toks: Vec<Tok>,
    delims: Vec<Delim>,
    /// Style, délimiteur ouvrant, délimiteur fermant.
    pairs: Vec<Style>,
}

impl Reader {
    fn new(raw: &str, spans: bool) -> Self {
        Self {
            chars: raw.chars().collect(),
            bytes: raw
                .char_indices()
                .map(|(i, _)| i)
                .chain([raw.len()])
                .collect(),
            raw: raw.to_owned(),
            spans,
            toks: Vec::new(),
            delims: Vec::new(),
            pairs: Vec::new(),
        }
    }

    fn read(mut self) -> Parsed {
        let chars = std::mem::take(&mut self.chars);
        let n = chars.len();
        let mut i = 0;
        while i < n {
            let c = chars[i];
            let run = chars[i..].iter().take_while(|&&x| x == c).count();
            match c {
                '\\' if i + 1 < n && is_escapable(chars[i + 1]) => {
                    self.toks.push(Tok::Char(chars[i + 1]));
                    i += 2;
                }
                '`' => {
                    if let Some(close) = code_close(&chars, i + run, run) {
                        let mut text: String = chars[i + run..close].iter().collect();
                        if text.len() >= 2
                            && text.starts_with(' ')
                            && text.ends_with(' ')
                            && text.trim() != ""
                        {
                            text = text[1..text.len() - 1].to_owned();
                        }
                        self.toks.push(Tok::Atom(Atom {
                            text,
                            kind: AtomKind::Code,
                            marks: Vec::new(),
                        }));
                        i = close + run;
                    } else {
                        self.toks.extend((0..run).map(|_| Tok::Char('`')));
                        i += run;
                    }
                }
                '*' | '_' => {
                    self.delim(&chars, c, i, run);
                    i += run;
                }
                '~' | '+' if run == 2 => {
                    self.delim(&chars, c, i, run);
                    i += run;
                }
                '~' | '+' => {
                    self.toks.extend((0..run).map(|_| Tok::Char(c)));
                    i += run;
                }
                '[' | '<' if self.spans => {
                    if let Some((label, target, next)) =
                        (c == '[').then(|| link(&chars, i)).flatten()
                    {
                        let (text, _, _, marks) = Reader::new(&label, false).read();
                        if text.is_empty() {
                            self.toks.push(Tok::Char(c));
                            i += 1;
                        } else {
                            self.toks.push(Tok::Atom(Atom {
                                text,
                                kind: AtomKind::Link(target),
                                marks,
                            }));
                            i = next;
                        }
                    } else if let Some((time, len)) = Timestamp::parse(&self.raw[self.bytes[i]..]) {
                        let next = i + self.raw[self.bytes[i]..self.bytes[i] + len].chars().count();
                        self.toks.push(Tok::Atom(Atom {
                            text: time.display(),
                            kind: AtomKind::Stamp(time),
                            marks: Vec::new(),
                        }));
                        i = next;
                    } else {
                        self.toks.push(Tok::Char(c));
                        i += 1;
                    }
                }
                c => {
                    self.toks.push(Tok::Char(c));
                    i += 1;
                }
            }
        }
        self.emphasis();
        self.finish()
    }

    /// Suite de `count` délimiteurs `ch` à partir de `chars[at]` : peut-elle
    /// ouvrir, fermer (règles de CommonMark) ?
    fn delim(&mut self, chars: &[char], ch: char, at: usize, count: usize) {
        let prev = at.checked_sub(1).map(|i| chars[i]);
        let next = chars.get(at + count).copied();
        // Plus simple que CommonMark (sans sa règle de ponctuation) : un
        // délimiteur ouvre devant autre chose qu'un blanc, ferme après ; `_`
        // jamais au milieu d'un mot (`snake_case`).
        let space = |c: Option<char>| c.is_none_or(char::is_whitespace);
        let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        let (left, right) = (!space(next), !space(prev));
        let (can_open, can_close) = if ch == '_' {
            (left && !word(prev), right && !word(next))
        } else {
            (left, right)
        };
        self.toks.push(Tok::Delim(self.delims.len()));
        self.delims.push(Delim {
            ch,
            count,
            left: count,
            can_open,
            can_close,
            active: true,
            closes: Vec::new(),
            opens: Vec::new(),
            used: 0,
        });
    }

    /// Appariement des délimiteurs (« process emphasis » de CommonMark).
    fn emphasis(&mut self) {
        let d = &mut self.delims;
        for c in 0..d.len() {
            if !d[c].can_close || !d[c].active {
                continue;
            }
            let ch = d[c].ch;
            let starry = matches!(ch, '*' | '_');
            while d[c].left > 0 {
                let opener = (0..c).rev().find(|&o| {
                    let (od, cd) = (&d[o], &d[c]);
                    od.active
                        && od.can_open
                        && od.left > 0
                        && od.ch == ch
                        && !(starry
                            && (od.can_close || cd.can_open)
                            && (od.left + cd.left) % 3 == 0
                            && !(od.left % 3 == 0 && cd.left % 3 == 0))
                });
                let Some(o) = opener else {
                    break;
                };
                let take = if !starry || (d[o].left >= 2 && d[c].left >= 2) {
                    2
                } else {
                    1
                };
                let style = match (ch, take) {
                    ('+', _) => Style::Underline,
                    ('~', _) => Style::Strike,
                    (_, 2) => Style::Bold,
                    _ => Style::Italic,
                };
                let pair = self.pairs.len();
                self.pairs.push(style);
                d[o].opens.push(pair);
                d[c].closes.push(pair);
                d[o].left -= take;
                d[c].left -= take;
                d[o].used += take;
                d[c].used += take;
                for between in &mut d[o + 1..c] {
                    between.active = false;
                }
                if d[o].left == 0 {
                    d[o].active = false;
                }
            }
        }
    }

    fn finish(self) -> Parsed {
        let mut text = String::new();
        let mut count = 0;
        let (mut links, mut stamps, mut marks) = (Vec::new(), Vec::new(), Vec::new());
        let mut starts = vec![0; self.pairs.len()];
        for tok in self.toks {
            match tok {
                Tok::Char(c) => {
                    text.push(c);
                    count += 1;
                }
                Tok::Atom(atom) => {
                    let start = count;
                    count += atom.text.chars().count();
                    text.push_str(&atom.text);
                    match atom.kind {
                        AtomKind::Link(target) => links.push(Link {
                            start,
                            end: count,
                            target,
                        }),
                        AtomKind::Stamp(time) => stamps.push(Stamp {
                            start,
                            end: count,
                            time,
                        }),
                        AtomKind::Code => marks.push(Mark {
                            start,
                            end: count,
                            style: Style::Code,
                        }),
                    }
                    marks.extend(atom.marks.into_iter().map(|m| Mark {
                        start: m.start + start,
                        end: m.end + start,
                        ..m
                    }));
                }
                Tok::Delim(i) => {
                    let d = &self.delims[i];
                    for &pair in &d.closes {
                        marks.push(Mark {
                            start: starts[pair],
                            end: count,
                            style: self.pairs[pair],
                        });
                    }
                    for _ in 0..d.count - d.used {
                        text.push(d.ch);
                        count += 1;
                    }
                    for &pair in &d.opens {
                        starts[pair] = count;
                    }
                }
            }
        }
        // Un délimiteur ouvert jamais fermé : ses caractères sont restés du
        // texte (`used` ne les compte pas), aucune marque ne le cite.
        normalize_marks(&text, &mut marks);
        (text, links, stamps, marks)
    }
}

/// Fin d'un code ouvert par `count` accents graves : la prochaine suite
/// d'exactement autant d'accents, sur la même ligne.
fn code_close(chars: &[char], from: usize, count: usize) -> Option<usize> {
    let mut j = from;
    while j < chars.len() {
        match chars[j] {
            '\n' => return None,
            '`' => {
                let run = chars[j..].iter().take_while(|&&c| c == '`').count();
                if run == count {
                    return Some(j);
                }
                j += run;
            }
            _ => j += 1,
        }
    }
    None
}

/// `[texte](cible)` à partir de `chars[open]` : texte tel qu'écrit (lu
/// ensuite, mise en forme comprise), cible, position après.
fn link(chars: &[char], open: usize) -> Option<(String, String, usize)> {
    let mut label = String::new();
    let mut i = open + 1;
    loop {
        match *chars.get(i)? {
            '\n' | '[' => return None,
            ']' => break,
            '\\' if chars.get(i + 1).is_some_and(|&c| is_escapable(c)) => {
                label.push('\\');
                label.push(chars[i + 1]);
                i += 2;
            }
            '`' => {
                let run = chars[i..].iter().take_while(|&&c| c == '`').count();
                let end = code_close(chars, i + run, run).map_or(i + run, |c| c + run);
                label.extend(&chars[i..end]);
                i = end;
            }
            c => {
                label.push(c);
                i += 1;
            }
        }
    }
    if chars.get(i + 1) != Some(&'(') {
        return None;
    }
    let (target, end) = until(chars, i + 2, ')')?;
    let target = target.trim().to_owned();
    (!label.is_empty() && !target.is_empty()).then_some((label, target, end + 1))
}

/// Texte déséchappé jusqu'au premier `stop` non échappé, sur une seule ligne.
fn until(chars: &[char], from: usize, stop: char) -> Option<(String, usize)> {
    let mut out = String::new();
    let mut i = from;
    while i < chars.len() {
        match chars[i] {
            '\n' => return None,
            '\\' if i + 1 < chars.len() && is_escapable(chars[i + 1]) => {
                out.push(chars[i + 1]);
                i += 2;
            }
            c if c == stop => return Some((out, i)),
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    None
}

/// Morceau d'un texte mis en forme, dans l'ordre : de quoi l'écrire dans
/// le fichier, en HTML ou en Typst. Les styles s'ouvrent et se ferment en
/// s'emboîtant ; les positions sont en caractères.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Open(Style),
    Close(Style),
    /// Début et fin d'un lien (sa cible).
    LinkStart(String),
    LinkEnd(String),
    Text(usize, usize),
    Stamp(Timestamp, usize, usize),
    /// Code dans le texte (tel quel).
    Code(usize, usize),
}

/// Styles qui s'écrivent par des délimiteurs, dans l'ordre où ils
/// s'ouvrent à une même position.
const NESTED: [Style; 4] = [Style::Bold, Style::Italic, Style::Underline, Style::Strike];

/// Le texte en morceaux (voir `Piece`). Liens, dates et marques doivent
/// être écrivables (`written`). `rows` : un retour à la ligne ferme tous
/// les styles (rangées d'un tableau). Un style ouvert reste ouvert tant
/// qu'il dure, les autres s'ouvrent et se ferment à l'intérieur (fermés
/// puis rouverts s'il le faut pour qu'ils s'emboîtent).
///
/// Un style ne s'ouvre jamais devant un blanc ni ne se ferme après : un
/// blanc ne garde que les styles qui continuent après lui.
pub fn pieces(
    text: &str,
    (links, stamps, marks): (&[Link], &[Stamp], &[Mark]),
    rows: bool,
) -> Vec<Piece> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut styles = vec![0u8; n];
    for m in marks.iter().filter(|m| m.style != Style::Code) {
        for s in &mut styles[m.start.min(n)..m.end.min(n)] {
            *s |= m.style.bit();
        }
    }
    // Passages d'un seul tenant : dates et code, aux styles de leur début.
    let mut atoms: Vec<(usize, usize, Option<Timestamp>)> = stamps
        .iter()
        .map(|s| (s.start, s.end, Some(s.time)))
        .chain(
            marks
                .iter()
                .filter(|m| m.style == Style::Code)
                .map(|m| (m.start, m.end, None)),
        )
        .filter(|(a, b, _)| a < b && *b <= n)
        .collect();
    atoms.sort_by_key(|a| a.0);
    for &(a, b, _) in &atoms {
        let first = styles[a];
        styles[a..b].fill(first);
    }
    // Styles autour d'un lien : ceux qui couvrent tout son texte.
    let outer: Vec<u8> = links
        .iter()
        .map(|l| styles[l.start..l.end].iter().fold(u8::MAX, |s, x| s & x))
        .collect();
    let atom_at = |i: usize| atoms.iter().find(|a| a.0 == i);
    let link_at = |i: usize| links.iter().position(|l| l.start == i);

    let mut out = Vec::new();
    let mut stack: Vec<Style> = Vec::new();
    let mut current: Option<usize> = None;
    let mut run: Option<usize> = None;
    let flush = |out: &mut Vec<Piece>, run: &mut Option<usize>, at: usize| {
        if let Some(start) = run.take() {
            out.push(Piece::Text(start, at));
        }
    };
    let set = |stack: &[Style]| stack.iter().fold(0u8, |s, x| s | x.bit());
    let transition = |out: &mut Vec<Piece>, stack: &mut Vec<Style>, wanted: u8, open: bool| {
        while stack.iter().any(|s| wanted & s.bit() == 0) {
            out.push(Piece::Close(stack.pop().unwrap()));
        }
        if open {
            for s in NESTED {
                if wanted & s.bit() != 0 && !stack.contains(&s) {
                    stack.push(s);
                    out.push(Piece::Open(s));
                }
            }
        }
    };
    // Styles du prochain caractère qui n'est pas un blanc (ceux d'autour
    // du lien à sa limite).
    let ahead = |from: usize, current: Option<usize>| -> u8 {
        let mut j = from;
        while j < n {
            if let Some(l) = current
                && links[l].end == j
            {
                return outer[l];
            }
            if current.is_none()
                && let Some(l) = link_at(j)
            {
                return outer[l];
            }
            if rows && chars[j] == '\n' {
                return 0;
            }
            if atom_at(j).is_some() || !chars[j].is_whitespace() {
                return styles[j];
            }
            j += 1;
        }
        0
    };
    let mut i = 0;
    while i < n {
        if current.is_none()
            && let Some(l) = link_at(i)
        {
            flush(&mut out, &mut run, i);
            transition(&mut out, &mut stack, outer[l], true);
            out.push(Piece::LinkStart(links[l].target.clone()));
            current = Some(l);
        }
        if let Some(&(a, b, stamp)) = atom_at(i) {
            let before = out.len();
            transition(&mut out, &mut stack, styles[a], true);
            if out.len() > before || run.is_some() {
                let pieces: Vec<Piece> = out.drain(before..).collect();
                flush(&mut out, &mut run, i);
                out.extend(pieces);
            }
            out.push(match stamp {
                Some(time) => Piece::Stamp(time, a, b),
                None => Piece::Code(a, b),
            });
            i = b;
        } else {
            let c = chars[i];
            let before = out.len();
            if rows && c == '\n' {
                transition(&mut out, &mut stack, 0, false);
            } else if c.is_whitespace() {
                let wanted = set(&stack) & styles[i] & ahead(i + 1, current);
                transition(&mut out, &mut stack, wanted, false);
            } else {
                transition(&mut out, &mut stack, styles[i], true);
            }
            if out.len() > before {
                let pieces: Vec<Piece> = out.drain(before..).collect();
                flush(&mut out, &mut run, i);
                out.extend(pieces);
            }
            run.get_or_insert(i);
            i += 1;
        }
        if let Some(l) = current
            && links[l].end <= i
        {
            flush(&mut out, &mut run, i);
            transition(&mut out, &mut stack, outer[l], false);
            out.push(Piece::LinkEnd(links[l].target.clone()));
            current = None;
        }
    }
    flush(&mut out, &mut run, n);
    transition(&mut out, &mut stack, 0, false);
    out
}

/// Liens, dates et marques tels qu'ils s'écrivent : dates dont le texte
/// est le leur, liens d'une ligne sans date dedans, code qui ne chevauche
/// ni date ni bord de lien.
pub fn written(
    text: &str,
    links: &[Link],
    stamps: &[Stamp],
    marks: &[Mark],
) -> (Vec<Link>, Vec<Stamp>, Vec<Mark>) {
    let stamps = written_stamps(text, stamps);
    let links: Vec<Link> = normalized(text, links)
        .into_iter()
        .filter(|l| stamps.iter().all(|s| s.end <= l.start || s.start >= l.end))
        .cloned()
        .collect();
    let mut marks = marks.to_vec();
    normalize_marks(text, &mut marks);
    marks.retain(|m| {
        m.style != Style::Code
            || (stamps.iter().all(|s| s.end <= m.start || s.start >= m.end)
                && links.iter().all(|l| {
                    m.end <= l.start || m.start >= l.end || (l.start <= m.start && m.end <= l.end)
                }))
    });
    (links, stamps, marks)
}

/// Texte, liens, dates et mise en forme → texte du fichier. Relire ce
/// texte redonne le même texte, les mêmes liens et dates, et la mise en
/// forme posée (`settle`).
pub fn write(text: &str, links: &[Link], stamps: &[Stamp], marks: &[Mark]) -> String {
    let (links, stamps, marks, escape_all) = plan(text, links, stamps, marks);
    emit(text, (&links, &stamps, &marks), escape_all)
}

fn emit(text: &str, spans: (&[Link], &[Stamp], &[Mark]), escape_all: bool) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut in_link = false;
    // Juste après une date inactive : `[2026-12-08 Tue](x)` se lirait
    // comme un lien.
    let mut after_inactive = false;
    for piece in pieces(text, spans, false) {
        let inactive = matches!(piece, Piece::Stamp(time, ..) if !time.active);
        match piece {
            Piece::Open(s) | Piece::Close(s) => out.push_str(s.delimiter()),
            Piece::LinkStart(_) => {
                out.push('[');
                in_link = true;
            }
            Piece::LinkEnd(target) => {
                out.push_str("](");
                for t in target.chars() {
                    if matches!(t, '\\' | ')') {
                        out.push('\\');
                    }
                    out.push(t);
                }
                out.push(')');
                in_link = false;
            }
            Piece::Stamp(time, ..) => out.push_str(&time.write()),
            Piece::Code(a, b) => {
                let code: String = chars[a..b].iter().collect();
                let longest = code.split(|c| c != '`').map(str::len).max().unwrap_or(0);
                let fence = "`".repeat(longest + 1);
                let pad = code.starts_with('`')
                    || code.ends_with('`')
                    || (code.len() >= 2
                        && code.starts_with(' ')
                        && code.ends_with(' ')
                        && code.trim() != "");
                let pad = if pad { " " } else { "" };
                out.push_str(&format!("{fence}{pad}{code}{pad}{fence}"));
            }
            Piece::Text(a, b) => {
                for (index, &c) in chars.iter().enumerate().take(b).skip(a) {
                    let escape = match c {
                        '\\' | '[' => true,
                        ']' => in_link,
                        '(' => after_inactive && index == a,
                        '<' => {
                            Timestamp::parse(&chars[index..].iter().collect::<String>()).is_some()
                        }
                        '*' | '_' | '`' | '~' | '+' => escape_all,
                        _ => false,
                    };
                    if escape {
                        out.push('\\');
                    }
                    out.push(c);
                }
            }
        }
        after_inactive = inactive;
    }
    out
}

/// Mise en forme telle que le fichier sait l'écrire (`write`) : rangée
/// (`normalize_marks`), et, là où deux styles se chevauchent sans
/// s'emboîter, sans ce que Markdown ne sait pas dire (un blanc au bord
/// d'un style, ou, en plein mot, un style qui s'ouvre où un autre se
/// ferme). Écrire puis relire la redonne telle quelle ; le texte, lui, ne
/// change jamais.
pub fn settle(text: &str, links: &[Link], stamps: &[Stamp], marks: &mut Vec<Mark>) {
    if marks.is_empty() {
        return;
    }
    *marks = plan(text, links, stamps, marks).2;
}

/// Ce que `write` écrit : liens, dates, marques (posées), et s'il faut
/// échapper tous les délimiteurs du texte.
fn plan(
    text: &str,
    links: &[Link],
    stamps: &[Stamp],
    marks: &[Mark],
) -> (Vec<Link>, Vec<Stamp>, Vec<Mark>, bool) {
    let (links, stamps, mut marks) = written(text, links, stamps, marks);
    // Sans mise en forme ni délimiteur dans le texte, rien à vérifier.
    if marks.is_empty() && !text.contains(['*', '_', '`', '~', '+']) {
        return (links, stamps, marks, false);
    }
    loop {
        spaced(text, &links, &stamps, &mut marks);
        let expected = (
            text.to_owned(),
            links.clone(),
            stamps.clone(),
            marks.clone(),
        );
        for escape_all in [false, true] {
            let spans = (&links[..], &stamps[..], &marks[..]);
            if parse(&emit(text, spans, escape_all)) == expected {
                return (links, stamps, marks, escape_all);
            }
        }
        // Indicible : le plus court des gras et italiques qui en touchent
        // un autre est abandonné (sinon le dernier style).
        let starry = |m: &Mark| matches!(m.style, Style::Bold | Style::Italic);
        let tangled = (0..marks.len())
            .filter(|&i| {
                starry(&marks[i])
                    && marks.iter().enumerate().any(|(j, o)| {
                        j != i && starry(o) && o.start <= marks[i].end && marks[i].start <= o.end
                    })
            })
            .min_by_key(|&i| marks[i].end - marks[i].start);
        match tangled.or(marks.len().checked_sub(1)) {
            Some(i) => {
                marks.remove(i);
            }
            None => return (links, stamps, marks, true),
        }
    }
}

/// Marques ramenées à ce que la mise en morceaux (`pieces`) écrit : un
/// blanc ne garde que les styles qui continuent après lui.
fn spaced(text: &str, links: &[Link], stamps: &[Stamp], marks: &mut Vec<Mark>) {
    let written = std::mem::take(marks);
    let n = text.chars().count();
    let mut styles = vec![0u8; n];
    let mut out: Vec<Mark> = Vec::new();
    let mut active = 0u8;
    for piece in pieces(text, (links, stamps, &written), false) {
        match piece {
            Piece::Open(s) => active |= s.bit(),
            Piece::Close(s) => active &= !s.bit(),
            Piece::Text(a, b) | Piece::Stamp(_, a, b) => styles[a..b].fill(active),
            Piece::Code(a, b) => {
                styles[a..b].fill(active);
                out.push(Mark {
                    start: a,
                    end: b,
                    style: Style::Code,
                });
            }
            Piece::LinkStart(_) | Piece::LinkEnd(_) => {}
        }
    }
    for style in NESTED {
        let mut i = 0;
        while i < n {
            if styles[i] & style.bit() == 0 {
                i += 1;
                continue;
            }
            let start = i;
            while i < n && styles[i] & style.bit() != 0 {
                i += 1;
            }
            out.push(Mark {
                start,
                end: i,
                style,
            });
        }
    }
    normalize_marks(text, &mut out);
    *marks = out;
}

/// Les caractères `from..to` du texte, et ce qui s'y trouve : liens et
/// marques coupés à ses bords, dates entières seulement.
pub fn slice(
    text: &str,
    (links, stamps, marks): (&[Link], &[Stamp], &[Mark]),
    (from, to): (usize, usize),
) -> Parsed {
    let clip = |a: usize, b: usize| {
        let (a, b) = (a.max(from), b.min(to));
        (a < b).then(|| (a - from, b - from))
    };
    let text: String = text
        .chars()
        .skip(from)
        .take(to.saturating_sub(from))
        .collect();
    let links = links
        .iter()
        .filter_map(|l| {
            let (start, end) = clip(l.start, l.end)?;
            Some(Link {
                start,
                end,
                target: l.target.clone(),
            })
        })
        .collect();
    let stamps = stamps
        .iter()
        .filter(|s| from <= s.start && s.end <= to)
        .map(|s| Stamp {
            start: s.start - from,
            end: s.end - from,
            time: s.time,
        })
        .collect();
    let marks = marks
        .iter()
        .filter_map(|m| {
            let (start, end) = clip(m.start, m.end)?;
            Some(Mark { start, end, ..*m })
        })
        .collect();
    (text, links, stamps, marks)
}

/// Mise en forme rangée : bornes dans le texte, par style puis par début,
/// passages d'un même style réunis s'ils se chevauchent ou se touchent,
/// sans blanc à leurs bords (un style ne s'ouvre ni ne se ferme sur un
/// blanc) ni tabulation dedans (cellules d'un tableau) ; le code est coupé
/// à chaque retour à la ligne, blancs compris.
pub fn normalize_marks(text: &str, marks: &mut Vec<Mark>) {
    if marks.is_empty() {
        return;
    }
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut out = Vec::with_capacity(marks.len());
    for style in Style::ALL {
        let mut on = vec![false; n];
        for m in marks.iter().filter(|m| m.style == style) {
            on[m.start.min(n)..m.end.min(n)].fill(true);
        }
        let cut = |c: char| {
            if style == Style::Code {
                c == '\n'
            } else {
                c == '\t'
            }
        };
        let mut i = 0;
        while i < n {
            if !on[i] || cut(chars[i]) {
                i += 1;
                continue;
            }
            let mut end = i;
            while end < n && on[end] && !cut(chars[end]) {
                end += 1;
            }
            let (mut a, mut b) = (i, end);
            if style != Style::Code {
                while a < b && chars[a].is_whitespace() {
                    a += 1;
                }
                while b > a && chars[b - 1].is_whitespace() {
                    b -= 1;
                }
            }
            if a < b {
                out.push(Mark {
                    start: a,
                    end: b,
                    style,
                });
            }
            i = end;
        }
    }
    *marks = out;
}

/// Pose (`on`) ou retire le style `style` sur les caractères `start..end`.
pub fn set_style(
    text: &str,
    marks: &mut Vec<Mark>,
    (start, end): (usize, usize),
    style: Style,
    on: bool,
) {
    let mut kept = Vec::with_capacity(marks.len() + 2);
    for &m in marks.iter() {
        if m.style != style || m.end <= start || m.start >= end {
            kept.push(m);
            continue;
        }
        if m.start < start {
            kept.push(Mark { end: start, ..m });
        }
        if m.end > end {
            kept.push(Mark { start: end, ..m });
        }
    }
    if on {
        kept.push(Mark { start, end, style });
    }
    *marks = kept;
    normalize_marks(text, marks);
}

/// Le passage `start..end` porte-t-il entièrement le style `style` (ses
/// blancs mis à part) ?
pub fn has_style(text: &str, marks: &[Mark], (start, end): (usize, usize), style: Style) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let mut any = false;
    for (at, c) in chars.iter().enumerate().take(end).skip(start) {
        if c.is_whitespace() && style != Style::Code {
            continue;
        }
        any = true;
        if !marks
            .iter()
            .any(|m| m.style == style && m.start <= at && at < m.end)
        {
            return false;
        }
    }
    any
}

/// Dates écrivables : leur texte est bien le leur (`keep_stamps`), triées,
/// sans chevauchement.
fn written_stamps(text: &str, stamps: &[Stamp]) -> Vec<Stamp> {
    let mut kept = stamps.to_vec();
    keep_stamps(text, &mut kept);
    kept
}

/// Garde les dates dont le texte est exactement celui qu'elles affichent,
/// triées, sans chevauchement : écrire dans une date la défait (son texte
/// reste du texte).
pub fn keep_stamps(text: &str, stamps: &mut Vec<Stamp>) {
    if stamps.is_empty() {
        return;
    }
    let chars: Vec<char> = text.chars().collect();
    stamps.retain(|s| {
        s.start < s.end
            && s.end <= chars.len()
            && chars[s.start..s.end]
                .iter()
                .copied()
                .eq(s.time.display().chars())
    });
    stamps.sort_by_key(|s| s.start);
    let mut last_end = 0;
    stamps.retain(|s| {
        let keep = s.start >= last_end;
        if keep {
            last_end = s.end;
        }
        keep
    });
}

/// Liens écrivables : dans le texte, non vides, sans retour à la ligne,
/// triés, sans chevauchement.
fn normalized<'a>(text: &str, links: &'a [Link]) -> Vec<&'a Link> {
    let chars: Vec<char> = text.chars().collect();
    let mut kept: Vec<&Link> = links
        .iter()
        .filter(|l| l.start < l.end && l.end <= chars.len())
        .filter(|l| !chars[l.start..l.end].contains(&'\n'))
        .filter(|l| !l.target.trim().is_empty())
        .collect();
    kept.sort_by_key(|l| l.start);
    let mut out: Vec<&Link> = Vec::new();
    for link in kept {
        if out.last().is_none_or(|last| last.end <= link.start) {
            out.push(link);
        }
    }
    out
}

/// Fait suivre les passages (liens, dates : tout `Span`) à une modification
/// du texte (`old` → `new`), quelle
/// qu'elle soit : seule la partie qui diffère (entre le début et la fin
/// communs) a changé. Écrire au milieu d'un lien l'agrandit ; écrire juste
/// avant ou juste après ne l'étend pas. Un lien vidé disparaît, de même
/// qu'un lien coupé par un retour à la ligne est raccourci à sa première
/// ligne.
pub fn adjust<S: Span>(old: &str, new: &str, links: &mut Vec<S>) {
    if old == new || links.is_empty() {
        return;
    }
    let old: Vec<char> = old.chars().collect();
    let new: Vec<char> = new.chars().collect();
    let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let max_suffix = old.len().min(new.len()) - prefix;
    let suffix = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take(max_suffix)
        .take_while(|(a, b)| a == b)
        .count();
    let old_end = old.len() - suffix;
    let new_end = new.len() - suffix;
    let shift = |pos: usize| pos + new_end - old_end;
    for link in links.iter_mut() {
        let (old_start, old_end_pos) = link.bounds();
        let start = if old_start < prefix || (old_start == prefix && old_end > prefix) {
            old_start
        } else if old_start >= old_end {
            shift(old_start)
        } else {
            new_end
        };
        let end = if old_end_pos <= prefix {
            old_end_pos
        } else if old_end_pos >= old_end {
            shift(old_end_pos)
        } else {
            prefix
        };
        let mut end = end.max(start);
        if let Some(cut) = new[start..end].iter().position(|&c| c == '\n') {
            end = start + cut;
        }
        link.set_bounds(start, end);
    }
    links.retain(|l| l.bounds().0 < l.bounds().1);
}

/// Pose `span` sur le texte : ceux qu'il recouvre disparaissent.
pub fn put<S: Span>(spans: &mut Vec<S>, span: S) {
    let (start, end) = span.bounds();
    clear(spans, (start, end));
    let at = spans.partition_point(|s| s.bounds().0 < start);
    spans.insert(at, span);
}

/// Retire les passages qui chevauchent `start..end`.
pub fn clear<S: Span>(spans: &mut Vec<S>, (start, end): (usize, usize)) {
    spans.retain(|s| s.bounds().1 <= start || s.bounds().0 >= end);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(start: usize, end: usize, target: &str) -> Link {
        Link {
            start,
            end,
            target: target.to_owned(),
        }
    }

    #[test]
    fn reads_links_and_escapes() {
        let (text, links, _, _) = parse(r"Voir [la doc](doc://index) et \[pas un lien] ou [x]");
        assert_eq!(text, "Voir la doc et [pas un lien] ou [x]");
        assert_eq!(links, vec![link(5, 11, "doc://index")]);
        let (text, links, _, _) = parse(r"[a \] b](file:///tmp/a\)b) [vide]() [](x)");
        assert_eq!(text, "a ] b [vide]() [](x)");
        assert_eq!(links, vec![link(0, 5, "file:///tmp/a)b")]);
    }

    #[test]
    fn writing_then_reading_gives_back_text_and_links() {
        let text = r"Un \ [lien] (é) et ] ) fin";
        let links = vec![
            link(5, 11, "https://exemple.fr/a_(b)"),
            link(15, 17, "crac://n.crac"),
        ];
        let raw = write(text, &links, &[], &[]);
        assert_eq!(
            parse(&raw),
            (text.to_owned(), links, Vec::new(), Vec::new())
        );
    }

    #[test]
    fn dates_are_read_shown_in_french_and_written_back() {
        let raw = "Rendez-vous <2026-12-08 Tue 10:00> puis [2026-12-09 Wed]\\(note) et \\<2026-12-10 Thu>";
        let (text, links, stamps, _) = parse(raw);
        assert_eq!(
            text,
            "Rendez-vous mar. 8 déc. 2026 10:00 puis mer. 9 déc. 2026(note) et <2026-12-10 Thu>"
        );
        assert!(links.is_empty());
        assert_eq!(
            stamps.iter().map(|s| (s.start, s.end)).collect::<Vec<_>>(),
            [(12, 34), (40, 56)]
        );
        assert!(stamps[0].time.active && !stamps[1].time.active);
        assert_eq!(write(&text, &links, &stamps, &[]), raw);
        // Une date au milieu d'un lien : le lien n'est pas écrit.
        let link = vec![link(0, 20, "doc://index")];
        let raw = write(&text, &link, &stamps, &[]);
        assert!(raw.starts_with("Rendez-vous <2026"), "{raw}");
        // Lien et date côte à côte.
        let (text, links, stamps, _) = parse("[voir](doc://x) <2026-12-08 Tue>--<2026-12-09 Wed>");
        assert_eq!(text, "voir mar. 8 déc. 2026 → mer. 9 déc. 2026");
        assert_eq!((links.len(), stamps.len()), (1, 1));
        assert_eq!(
            write(&text, &links, &stamps, &[]),
            "[voir](doc://x) <2026-12-08 Tue>--<2026-12-09 Wed>"
        );
    }

    #[test]
    fn editing_a_date_turns_it_into_plain_text() {
        let (text, _, mut stamps, _) = parse("le <2026-12-08 Tue> ici");
        let typed = text.replace("8 déc.", "9 déc.");
        adjust(&text, &typed, &mut stamps);
        keep_stamps(&typed, &mut stamps);
        assert!(stamps.is_empty());
        // Écrire avant ou après la date la décale sans la défaire.
        let (mut text, _, mut stamps, _) = parse("le <2026-12-08 Tue> ici");
        for typed in [format!("Alors {text}"), format!("Alors {text} !")] {
            let old = std::mem::replace(&mut text, typed);
            adjust(&old, &text, &mut stamps);
            keep_stamps(&text, &mut stamps);
        }
        assert_eq!((stamps[0].start, stamps[0].end), (9, 25));
    }

    #[test]
    fn typing_inside_a_link_extends_it_but_not_at_its_edges() {
        let mut links = vec![link(2, 5, "u")];
        adjust("abcdef", "abcXdef", &mut links);
        assert_eq!(links, vec![link(2, 6, "u")]);
        adjust("abcXdef", "abYcXdef", &mut links);
        assert_eq!(links, vec![link(3, 7, "u")], "juste avant : décalé");
        adjust("abYcXdef", "abYcXdeZf", &mut links);
        assert_eq!(links, vec![link(3, 7, "u")], "juste après : inchangé");
    }

    #[test]
    fn deleting_a_link_text_removes_it() {
        let mut links = vec![link(2, 4, "u"), link(6, 8, "v")];
        adjust("abcdefgh", "abefgh", &mut links);
        assert_eq!(links, vec![link(4, 6, "v")]);
        // « gh » : un retour à la ligne au milieu raccourcit le lien.
        adjust("abefgh", "abefg\nh", &mut links);
        assert_eq!(links, vec![link(4, 5, "v")]);
    }

    #[test]
    fn a_new_link_replaces_those_it_covers() {
        let mut links = vec![link(0, 2, "a"), link(3, 5, "b"), link(8, 9, "c")];
        put(&mut links, link(1, 6, "n"));
        assert_eq!(links, vec![link(1, 6, "n"), link(8, 9, "c")]);
    }

    fn mark(start: usize, end: usize, style: Style) -> Mark {
        Mark { start, end, style }
    }

    #[test]
    fn reads_markdown_emphasis_and_code() {
        let (text, _, _, marks) = parse(
            "Du **gras**, de l'*italique*, du _penché_, ++souligné++, ~~barré~~ et `du code`.",
        );
        assert_eq!(
            text,
            "Du gras, de l'italique, du penché, souligné, barré et du code."
        );
        let mut found: Vec<(&str, Style)> = marks
            .iter()
            .map(|m| {
                let start = text.char_indices().nth(m.start).unwrap().0;
                let end = text.char_indices().nth(m.end).map_or(text.len(), |c| c.0);
                (&text[start..end], m.style)
            })
            .collect();
        found.sort_by_key(|f| f.1);
        assert_eq!(
            found,
            [
                ("gras", Style::Bold),
                ("italique", Style::Italic),
                ("penché", Style::Italic),
                ("souligné", Style::Underline),
                ("barré", Style::Strike),
                ("du code", Style::Code),
            ]
        );
    }

    #[test]
    fn stray_delimiters_stay_text() {
        for raw in [
            "2 * 3 * 4",
            "snake_case_name et un_autre",
            "C++ et C++ ou C# ~ 3",
            "un ` seul et ``deux",
            "* pas une liste",
            "~~~ trois ~~~",
            "a ** b",
        ] {
            let (text, _, _, marks) = parse(raw);
            assert_eq!((text.as_str(), marks), (raw, Vec::new()), "{raw}");
            assert_eq!(write(raw, &[], &[], &[]), raw, "{raw}");
        }
    }

    #[test]
    fn code_is_taken_as_is() {
        let (text, links, _, marks) = parse("voir `[a](b) **c** \\x` et ``un ` dedans``");
        assert_eq!(text, "voir [a](b) **c** \\x et un ` dedans");
        assert!(links.is_empty());
        assert_eq!(
            marks,
            vec![mark(5, 20, Style::Code), mark(24, 35, Style::Code)]
        );
        for code in ["a`b", "`", " x ", "``", "a  "] {
            let marks = [mark(2, 2 + code.chars().count(), Style::Code)];
            let text = format!("> {code} <");
            let raw = write(&text, &[], &[], &marks);
            assert_eq!(
                parse(&raw),
                (text.clone(), vec![], vec![], marks.to_vec()),
                "{raw}"
            );
        }
    }

    #[test]
    fn styles_nest_and_overlap_and_come_back() {
        let text = "un deux trois quatre cinq";
        let cases: Vec<Vec<Mark>> = vec![
            vec![mark(0, 13, Style::Bold), mark(3, 7, Style::Italic)],
            vec![mark(0, 7, Style::Bold), mark(3, 13, Style::Italic)],
            vec![mark(3, 7, Style::Bold), mark(3, 7, Style::Italic)],
            vec![mark(3, 7, Style::Italic), mark(8, 13, Style::Bold)],
            vec![mark(0, 2, Style::Bold), mark(0, 25, Style::Underline)],
            vec![
                mark(0, 13, Style::Strike),
                mark(3, 20, Style::Underline),
                mark(8, 25, Style::Bold),
                mark(1, 6, Style::Italic),
            ],
            // Au milieu d'un mot.
            vec![mark(4, 6, Style::Bold), mark(5, 10, Style::Italic)],
        ];
        for marks in cases {
            let mut expected = marks.clone();
            settle(text, &[], &[], &mut expected);
            let raw = write(text, &[], &[], &marks);
            assert_eq!(
                parse(&raw),
                (text.to_owned(), vec![], vec![], expected),
                "{raw}"
            );
        }
    }

    #[test]
    fn links_and_styles_mix() {
        let raw = "**[gras](u)** et [*penché* ici](v) puis **a [b](w) c**";
        let (text, links, stamps, marks) = parse(raw);
        assert_eq!(text, "gras et penché ici puis a b c");
        assert_eq!(
            links,
            vec![link(0, 4, "u"), link(8, 18, "v"), link(26, 27, "w")]
        );
        assert_eq!(
            marks,
            vec![
                mark(0, 4, Style::Bold),
                mark(24, 29, Style::Bold),
                mark(8, 14, Style::Italic)
            ]
        );
        assert_eq!(write(&text, &links, &stamps, &marks), raw);
        // Un style à cheval sur le bord d'un lien : coupé, les blancs entre
        // deux liens le perdent.
        let mut marks = vec![mark(2, 10, Style::Bold)];
        let raw = write(&text, &links, &stamps, &marks);
        assert_eq!(
            raw,
            "[gr**as**](u) **et** [**pe**nché ici](v) puis a [b](w) c"
        );
        settle(&text, &links, &stamps, &mut marks);
        assert_eq!(parse(&raw), (text.clone(), links, vec![], marks));
    }

    #[test]
    fn whitespace_never_carries_a_style_edge() {
        let mut marks = vec![mark(0, 5, Style::Bold), mark(5, 9, Style::Bold)];
        normalize_marks(" mot  ab ", &mut marks);
        assert_eq!(marks, vec![mark(1, 8, Style::Bold)]);
        assert_eq!(write(" mot  ab ", &[], &[], &marks), " **mot  ab** ");
    }

    /// Textes et passages tirés au hasard (générateur fixe) : écrire puis
    /// relire redonne toujours le même texte, les mêmes liens, dates et
    /// marques.
    #[test]
    fn random_texts_survive_writing_and_reading() {
        let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
        let mut next = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        let alphabet: Vec<char> = "ab é*_`~+[]()\\<>:\n!'.".chars().collect();
        let styles = Style::ALL;
        for round in 0..4000 {
            let len = 1 + next(14);
            let text: String = (0..len).map(|_| alphabet[next(alphabet.len())]).collect();
            let mut marks = Vec::new();
            for _ in 0..next(4) {
                let a = next(len);
                let b = a + 1 + next(len - a);
                marks.push(mark(a, b, styles[next(styles.len())]));
            }
            let mut links = Vec::new();
            if next(3) == 0 {
                let a = next(len);
                let b = a + 1 + next(len - a);
                links.push(link(a, b, "x"));
            }
            let (links, stamps, mut marks) = written(&text, &links, &[], &marks);
            settle(&text, &links, &stamps, &mut marks);
            let raw = write(&text, &links, &stamps, &marks);
            assert_eq!(
                parse(&raw),
                (text.clone(), links.clone(), stamps, marks.clone()),
                "tour {round} : {text:?} {marks:?} {links:?} → {raw:?}"
            );
        }
    }
}
