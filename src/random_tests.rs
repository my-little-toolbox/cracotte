//! Essais au hasard, reproductibles (graines fixes) : le format relit ce
//! qu'il écrit quel que soit le fichier ou le texte tapé, et aucune suite
//! d'opérations n'abîme un document. Un échec donne sa graine : la mettre
//! en test à part, dans le module en cause, une fois l'erreur comprise.

use crate::document::{Block, Callout, Document, Kind, Marker, Plan, Priority, Style, TodoState};
use crate::ops::{self, NewBlock, Op, TableOp};
use crate::{date, parse, serialize, table};

/// Générateur xorshift : la même graine donne la même suite.
pub(crate) struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Self((seed + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15))
    }

    /// Un entier de `0..n`.
    pub fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % n.max(1)
    }

    pub fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }
}

/// Morceaux de texte qui ressemblent à du balisage, ou le cassent.
const PIECES: &[&str] = &[
    "mot",
    "été",
    "🦄",
    "e\u{301}",
    " ",
    "  ",
    "*",
    "**",
    "_",
    "+",
    "~",
    "=",
    "`",
    "/",
    "\\",
    "[",
    "]",
    "(",
    ")",
    "[a](https://b.fr)",
    "[x",
    "](",
    "<2026-12-08 mar.>",
    "<2026-12-08",
    "[2026-12-08]",
    "<2026-12-08 10:00-11:30 +1w>",
    "|",
    "\\|",
    ":",
    ":a:b:",
    "TODO",
    "DONE",
    "[#A]",
    "[%]",
    "- ",
    "- [ ] ",
    "1. ",
    "— ",
    "> ",
    "[info]",
    "@",
    "@end code",
    "#",
    "\t",
    "*gras*",
    "/it/",
    "~code~",
    "_s_",
    "+b+",
    "\u{a0}",
    "'",
    "\"",
    "0",
    "12",
    "-",
];

/// Lignes de fichier, bien formées ou non.
const LINES: &[&str] = &[
    "",
    "",
    "* Titre",
    "** TODO [#B] Sous-titre [%] :a:b:",
    "******* trop profond",
    "*",
    "* ",
    "* DONE",
    "SCHEDULED: <2026-12-08>",
    "CLOSED: [2026-12-08 10:00] DEADLINE: <2026-12-09 +1w -3d>",
    "- puce",
    "- [ ] case",
    "- [x] faite",
    "  - [ ] dessous",
    "                      - profond",
    "1. un",
    "7. sept",
    "— dialogue",
    "-",
    "- [ ]",
    "> cité",
    ">",
    "> [info]",
    "> [danger]",
    "> [autre]",
    "| a | b |",
    "|---+---|",
    "| <r> | <c> |",
    "| 1 |",
    "|",
    "||",
    "| a \\| b | [l](https://x.fr) |",
    "@table.formula $3=$1*$2",
    "@code rust",
    "@code",
    "@end code",
    "\\@end code",
    "fn main() {}",
    "\tindenté",
    "@title Titre du document",
    "@title",
    "@api.url https://x.fr",
    "@api.method GET",
    "@fold closed",
    "@fold children",
    "@cursor 2:3",
    "@cursor x",
    "@",
    "@@",
    "@image a.png",
    "@image.file a.png",
    "@image.size 3x4",
    "@data img1 image/png",
    "QUJD",
    "@data",
    "\\",
    "\\\\a",
    "\\* pas un titre",
    "texte",
    "  texte en retrait",
    "fin de ligne  ",
    "\r",
    "texte\r",
    "*gras* /it/ [l](doc://index)",
    "<2026-12-08 mar. 10:00>",
    "*a /b* c/",
    "~<2026-12-08>~",
    "\u{feff}* bom",
];

fn text(r: &mut Random, pieces: usize) -> String {
    (0..r.below(pieces + 1)).map(|_| r.pick(PIECES)).collect()
}

fn source(r: &mut Random) -> String {
    let mut out = String::new();
    for _ in 0..r.below(14) {
        if r.below(4) == 0 {
            out.push_str(&text(r, 6));
        } else {
            out.push_str(r.pick(LINES));
        }
        out.push('\n');
    }
    out
}

/// Tout ce qui s'enregistre d'un document : ni ses identifiants, ni ses
/// paragraphes vides (sauf s'ils portent des instructions) ; les
/// instructions qui se suivent se réunissent.
fn content(doc: &Document) -> (String, Vec<Block>) {
    let mut out: Vec<Block> = Vec::new();
    for (index, block) in doc.blocks.iter().enumerate() {
        let carries = doc.attached_end(index) > index + 1;
        if block.kind == Kind::Paragraph && block.text.is_empty() && !carries {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.kind == block.kind && !block.kind.is_selectable() => {
                last.text.push('\n');
                last.text.push_str(&block.text);
            }
            _ => out.push(Block {
                id: 0,
                ..block.clone()
            }),
        }
    }
    (doc.title.clone(), out)
}

/// Le document écrit se relit pareil, et se réécrit pareil.
fn check_round_trip(doc: &Document, what: &dyn Fn() -> String) {
    let written = serialize(doc);
    let back = parse(&written);
    assert_eq!(
        content(&back),
        content(doc),
        "{}\nécrit : {written:?}",
        what()
    );
    assert_eq!(serialize(&back), written, "{}", what());
}

/// Passages dans le texte, identifiants tous différents, un bloc de texte
/// au moins, numéros d'ordre et tableaux d'aplomb.
fn check_sound(doc: &Document, what: &dyn Fn() -> String) {
    let mut ids: Vec<_> = doc.blocks.iter().map(|b| b.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(
        ids.len(),
        doc.blocks.len(),
        "identifiants en double : {}",
        what()
    );
    assert!(doc.blocks.iter().any(|b| b.kind.is_text()), "{}", what());
    for block in &doc.blocks {
        let len = block.text.chars().count();
        let spans = (block.links.iter().map(|l| (l.start, l.end)))
            .chain(block.stamps.iter().map(|s| (s.start, s.end)))
            .chain(block.marks.iter().map(|m| (m.start, m.end)));
        for (start, end) in spans {
            assert!(
                start < end && end <= len,
                "{start}..{end} sur {len} : {}",
                what()
            );
        }
        if block.kind == Kind::Table {
            let rows = table::grid(&block.text);
            let columns = table::columns(&rows);
            assert!(rows.iter().all(|row| row.len() == columns), "{}", what());
            assert!(
                block.table.rules.iter().all(|&r| r <= rows.len()),
                "{}",
                what()
            );
        }
    }
}

#[test]
fn any_file_is_read_and_written_back_the_same() {
    for seed in 0..6_000 {
        let source = source(&mut Random::new(seed));
        let what = || format!("graine {seed}, fichier {source:?}");
        let doc = parse(&source);
        check_sound(&doc, &what);
        check_round_trip(&doc, &what);
    }
}

fn kind(r: &mut Random) -> Kind {
    let marker = r.pick(&[
        Marker::Check,
        Marker::Bullet,
        Marker::Number,
        Marker::Dialogue,
    ]);
    r.pick(&[
        Kind::Paragraph,
        Kind::Heading(1),
        Kind::Heading(3),
        Kind::Item {
            checked: false,
            depth: 0,
            marker,
        },
        Kind::Item {
            checked: marker == Marker::Check,
            depth: 2,
            marker,
        },
        Kind::Code,
        Kind::Quote,
        Kind::Callout(Callout::Info),
        Kind::Callout(Callout::Danger),
    ])
}

/// Du texte tapé tel quel, qui ressemble à du balisage, reste ce texte.
#[test]
fn any_typed_text_is_kept() {
    for seed in 0..6_000 {
        let r = &mut Random::new(seed);
        let mut doc = Document::empty();
        for _ in 0..1 + r.below(4) {
            let kind = kind(r);
            let mut typed = text(r, 6);
            if kind.is_multiline() || kind == Kind::Paragraph {
                typed.push('\n');
                typed.push_str(&text(r, 4));
            }
            doc.push(kind, typed);
        }
        let written = serialize(&doc);
        let shown = |doc: &Document| -> Vec<(Kind, String)> {
            (doc.blocks.iter())
                // Titres et listes tiennent sur une ligne, sans espace autour ;
                // un paragraphe vide ne s'écrit pas.
                .map(|b| match b.kind {
                    Kind::Heading(_) | Kind::Item { .. } => (b.kind, b.text.trim().to_owned()),
                    _ => (b.kind, b.text.clone()),
                })
                .filter(|(kind, text)| *kind != Kind::Paragraph || !text.is_empty())
                .collect()
        };
        assert_eq!(
            shown(&parse(&written)),
            shown(&doc),
            "graine {seed}, écrit : {written:?}"
        );
    }
}

/// Une modification au hasard, comme les raccourcis et la frappe en font.
fn step(r: &mut Random, doc: &mut Document) -> String {
    let index = r.below(doc.blocks.len());
    let len = doc.blocks[index].text.chars().count();
    let (at, other) = (r.below(len + 1), r.below(len + 1));
    let range = (at.min(other), at.max(other));
    let delta = r.pick(&[-1, 1]);
    let heading = doc.entry_heading(index);
    let time = date::read_input("8/12 10:00 +1w", date::Date::new(2026, 12, 1).unwrap()).unwrap();
    // Une instruction et une image ne se modifient pas comme un texte.
    if !doc.blocks[index].kind.is_text() {
        ops::apply(doc, index, 0, Op::Move(delta));
        return format!("déplacement de {index}");
    }
    let choice = r.below(29);
    match choice {
        0..=9 => {
            let kind = kind(r);
            let op = r.pick(&[
                Op::SetKind(kind),
                Op::HeadingLevel(delta),
                Op::Nest(delta),
                Op::Toggle,
                Op::CycleTodo,
                Op::SetTodo(Some(TodoState::Done)),
                Op::SetPriority(Some(Priority::B)),
                Op::ShiftPriority(delta),
                Op::TogglePercent,
                Op::ShiftDate(delta),
                Op::ToggleStampActive,
                Op::Move(delta),
                Op::Insert(NewBlock::Heading),
                Op::Insert(NewBlock::Paragraph),
                Op::Insert(NewBlock::Item),
            ]);
            ops::apply(doc, index, at, op);
            return format!("{op:?} sur {index} en {at}");
        }
        10 | 11 => drop(ops::split(doc, index, at)),
        12 => drop(ops::join_previous(doc, index)),
        13 => drop(ops::join_next(doc, index)),
        14 => drop(ops::remove_block(doc, index)),
        15 => drop(ops::move_section(doc, index, delta)),
        16 => drop(ops::shift_section(doc, index, delta)),
        17 => drop(ops::toggle_style(doc, index, range, r.pick(&Style::ALL))),
        18 => drop(ops::clear_styles(doc, index, range)),
        19 => drop(ops::set_code(doc, index, r.pick(&["rust", "", "sh"]))),
        20 => drop(ops::code_enter(doc, index, at)),
        21 => drop(ops::code_indent(doc, index, range, delta)),
        22 => drop(ops::table_from_paragraph(doc, index)),
        23 => {
            let op = r.pick(&[
                TableOp::InsertRow(true),
                TableOp::DeleteRow,
                TableOp::MoveRow(delta),
                TableOp::InsertColumn,
                TableOp::DeleteColumn,
                TableOp::MoveColumn(delta),
                TableOp::ToggleRule,
                TableOp::CycleAlign,
                TableOp::ClearCell,
                TableOp::Sort(table::Sort::Alpha, delta < 0),
            ]);
            if doc.blocks[index].kind == Kind::Table {
                ops::table_op(doc, index, at, op);
            }
            return format!("{op:?} sur {index} en {at}");
        }
        24 => {
            if let Some(heading) = heading {
                ops::add_tags(doc, heading, &["a".to_owned(), "b".to_owned()]);
                ops::set_plan(doc, heading, Plan::Deadline, Some(time));
            }
        }
        // La frappe : du texte entre dans le bloc, ses passages suivent.
        25..=27 => {
            let typed = text(r, 3).replace('\t', " ");
            let block = &mut doc.blocks[index];
            let before = block.text.clone();
            let chars: Vec<char> = before.chars().collect();
            block.text = (chars[..range.0].iter().copied())
                .chain(typed.chars())
                .chain(chars[range.1..].iter().copied())
                .collect();
            block.follow_text(&before);
            if block.kind == Kind::Table {
                ops::table_edited(doc, index, at);
            }
            return format!("frappe de {typed:?} sur {index} en {range:?}");
        }
        _ => drop(ops::insert_table(doc, index, 2, 2)),
    }
    format!("opération {choice} sur {index} en {range:?}")
}

#[test]
fn no_series_of_changes_damages_a_document() {
    for seed in 0..1_000 {
        let r = &mut Random::new(seed);
        let source = source(r);
        let mut doc = parse(&source);
        let mut done = Vec::new();
        for _ in 0..25 {
            done.push(step(r, &mut doc));
            let what = || format!("graine {seed}, fichier {source:?}, puis {done:#?}");
            check_sound(&doc, &what);
            // Ce qui s'enregistre à tout moment se relit sans changer.
            // (Un paragraphe vide, qui ne s'écrit pas, sépare deux listes.)
            let mut kept = doc.clone();
            for index in (0..doc.blocks.len()).rev() {
                let block = &doc.blocks[index];
                let alone = doc.attached_end(index) == index + 1;
                if block.kind == Kind::Paragraph && block.text.is_empty() && alone {
                    kept.blocks.remove(index);
                }
            }
            let written = serialize(&kept);
            assert_eq!(serialize(&parse(&written)), written, "{}", what());
        }
    }
}

/// Des lignes démesurées ou malveillantes : lues sans épuiser la pile, et
/// réécrites telles quelles.
#[test]
fn endless_lines_are_read_and_kept() {
    for piece in [
        "*",
        "**",
        "`",
        "~~",
        "[",
        "](",
        "[a](",
        "[[",
        "(",
        "<",
        "<2026-12-08",
        "\\",
        "_",
        "++",
        "*a ",
        "**a ",
        "| ",
        "|\n",
        "> ",
        "- ",
        "* ",
        "@",
        "@code\n",
        "@data a b\n",
        "🦄",
        ":a",
        "::",
        "*a **b ",
        "[*a",
        "@a.b c\n",
        "\\\n",
    ] {
        for source in [piece.repeat(2_000), format!("* {}", piece.repeat(1_000))] {
            let doc = parse(&source);
            let written = serialize(&doc);
            assert_eq!(serialize(&parse(&written)), written, "{piece:?}");
        }
    }
}
