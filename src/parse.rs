//! Format d'enregistrement ↔ `Document`. La lecture ne refuse rien : une
//! ligne non reconnue est du texte. L'écriture relue redonne le même
//! document (tests).

use crate::document::{Blob, Block, Document, Kind, Marker};
use crate::syntax::{self, Line};
use crate::{inline, picture};

pub fn parse(source: &str) -> Document {
    let mut doc = Document::empty();
    // Faux après une ligne vide ou un autre bloc : la ligne de texte suivante
    // ouvre alors un nouveau paragraphe au lieu de prolonger le dernier.
    let mut open = false;
    // La ligne précédente était un titre : une ligne de dates s'y rattache.
    let mut after_heading = false;
    // Vrai sous un bloc, sans ligne vide entre : une instruction y est
    // locale (elle concerne ce bloc). Une instruction ne le change pas.
    let mut glued = false;
    // La ligne précédente était une instruction : une clef de la même s'y
    // ajoute (`@api.url …` puis `@api.method …`).
    let mut after_directive = false;
    // Données d'une image intégrée en cours de lecture (`@data nom type`
    // puis ses lignes de base64, jusqu'à une ligne vide).
    let mut data: Option<(String, String, String)> = None;
    // Bloc de code en cours de lecture (`@code rust` puis ses lignes, telles
    // quelles, jusqu'à `@end code`) : son langage et ses lignes.
    let mut code: Option<(String, Vec<String>)> = None;
    // Tableau en cours de lecture : ses rangées (cellules telles
    // qu'écrites, liens compris), ses traits et son alignement.
    let mut table: Option<(Vec<Vec<String>>, crate::table::Table)> = None;
    // Citation ou boîte en cours de lecture (le dernier bloc) : vrai si
    // elle a déjà une ligne (une boîte n'a d'abord que son `> [info]`).
    let mut quote: Option<bool> = None;
    for line in source.lines() {
        if let Some((_, lines)) = &mut code {
            if line.trim_end_matches('\r') == syntax::CODE_END {
                end_code(&mut doc, code.take());
                open = false;
                after_heading = false;
                after_directive = false;
                glued = true;
            } else {
                lines.push(syntax::unescape_code_line(line).to_owned());
            }
            continue;
        }
        if let Some((_, _, text)) = &mut data {
            if !line.trim().is_empty() {
                text.push_str(line.trim());
                continue;
            }
            end_data(&mut doc, data.take());
        }
        let mut continues = false;
        let mut heading = false;
        let mut directive = false;
        let mut class = syntax::classify(line);
        if matches!(class, Line::Planning(_)) && !after_heading {
            class = Line::Text(line);
        }
        if !matches!(class, Line::TableRow(_) | Line::TableRule) {
            end_table(&mut doc, table.take());
        }
        if !matches!(class, Line::Quote(_)) {
            quote = None;
        }
        match class {
            Line::Quote(text) => {
                glued = true;
                match (quote, doc.blocks.last_mut()) {
                    (Some(started), Some(last)) => {
                        if started {
                            last.text.push('\n');
                        }
                        last.text.push_str(text);
                        quote = Some(true);
                    }
                    _ => match syntax::callout(text) {
                        Some(callout) => {
                            doc.push(Kind::Callout(callout), String::new());
                            quote = Some(false);
                        }
                        None => {
                            doc.push(Kind::Quote, text.to_owned());
                            quote = Some(true);
                        }
                    },
                }
            }
            Line::TableRow(row) => {
                glued = true;
                let (rows, meta) = table.get_or_insert_default();
                let cells = syntax::table_cells(row);
                match syntax::table_alignment(&cells) {
                    Some(align) if meta.align.is_empty() => meta.align = align,
                    _ => rows.push(cells),
                }
            }
            Line::TableRule => {
                glued = true;
                let (rows, meta) = table.get_or_insert_default();
                meta.rules.push(rows.len());
            }
            Line::Blank => glued = false,
            Line::Planning(planning) => {
                if let Some(last) = doc.blocks.last_mut() {
                    last.planning = planning;
                }
            }
            Line::Heading {
                level,
                task,
                tags,
                text,
            } => {
                let mut block = doc.new_block(
                    Kind::Heading(level.min(crate::document::MAX_LEVEL)),
                    text.to_owned(),
                );
                block.task = task;
                heading = true;
                glued = true;
                for tag in syntax::tag_names(tags) {
                    if !block.tags.iter().any(|t| t == tag) {
                        block.tags.push(tag.to_owned());
                    }
                }
                doc.blocks.push(block);
            }
            Line::Item {
                depth,
                checked,
                marker,
                text,
            } => {
                glued = true;
                doc.push(
                    Kind::Item {
                        checked,
                        depth: depth.min(crate::document::MAX_DEPTH),
                        marker,
                    },
                    text.to_owned(),
                );
            }
            Line::Directive {
                name: "title",
                value,
            } => doc.title = value.to_owned(),
            Line::Directive {
                name: syntax::CODE,
                value,
            } => code = Some((crate::code::normalize(value), Vec::new())),
            Line::Directive {
                name: picture::DATA,
                value,
            } => {
                let (name, mime) = value.split_once(' ').unwrap_or((value, ""));
                data = Some((name.to_owned(), mime.trim().to_owned(), String::new()));
            }
            Line::Directive { name, value } if is_image(name) => {
                directive = true;
                glued = true;
                let text = if value.is_empty() {
                    name.to_owned()
                } else {
                    format!("{name} {value}")
                };
                match doc.blocks.last_mut() {
                    // Une clef de plus de l'image juste au-dessus, à moins
                    // qu'elle ne l'ait déjà (une autre image commence).
                    Some(last)
                        if after_directive
                            && last.kind == Kind::Image
                            && name.contains('.')
                            && !last.text.lines().any(|l| l.split(' ').next() == Some(name)) =>
                    {
                        last.text.push('\n');
                        last.text.push_str(&text);
                    }
                    _ => doc.push(Kind::Image, text),
                }
            }
            Line::Directive { name, value } => {
                directive = true;
                let text = if value.is_empty() {
                    name.to_owned()
                } else {
                    format!("{name} {value}")
                };
                match doc.blocks.last_mut() {
                    Some(last)
                        if after_directive
                            && last.kind != Kind::Image
                            && name.contains('.')
                            && crate::instruction::same_instruction(&last.text, name) =>
                    {
                        last.text.push('\n');
                        last.text.push_str(&text);
                    }
                    _ => doc.push(Kind::Directive { local: glued }, text),
                }
            }
            Line::Text(text) => {
                continues = true;
                glued = true;
                match doc.blocks.last_mut() {
                    Some(last) if open && last.kind == Kind::Paragraph => {
                        last.text.push('\n');
                        last.text.push_str(text);
                    }
                    _ => doc.push(Kind::Paragraph, text.to_owned()),
                }
            }
        }
        open = continues;
        after_heading = heading;
        after_directive = directive;
    }
    end_data(&mut doc, data);
    end_code(&mut doc, code);
    end_table(&mut doc, table);
    // Liens `[texte](cible)` et dates `<…>` : lus une fois les lignes réunies
    // (pas dans le code, pris tel quel).
    for block in doc
        .blocks
        .iter_mut()
        .filter(|b| b.kind.is_text() && b.kind != Kind::Code)
    {
        (block.text, block.links, block.stamps, block.marks) = inline::parse(&block.text);
        block.settle_marks();
    }
    doc.ensure_editable();
    doc
}

/// `@image`, `@image.size`… : un bloc image.
fn is_image(name: &str) -> bool {
    name.split('.').next() == Some(picture::IMAGE)
}

/// Fin d'un bloc de code (`@end code`, ou la fin du fichier).
fn end_code(doc: &mut Document, code: Option<(String, Vec<String>)>) {
    let Some((lang, lines)) = code else {
        return;
    };
    let mut block = doc.new_block(Kind::Code, lines.join("\n"));
    block.lang = lang;
    doc.blocks.push(block);
}

/// Fin d'un tableau : rangées mises à la même largeur, cellules réunies
/// dans le texte du bloc (liens et dates lus ensuite, comme ailleurs).
fn end_table(doc: &mut Document, table: Option<(Vec<Vec<String>>, crate::table::Table)>) {
    let Some((mut rows, mut meta)) = table else {
        return;
    };
    let columns = crate::table::columns(&rows).max(meta.align.len());
    crate::table::square(&mut rows, columns);
    meta.fit(rows.len(), columns);
    let mut block = doc.new_block(Kind::Table, crate::table::join(&rows));
    block.table = meta;
    doc.blocks.push(block);
}

/// Fin des données d'une image intégrée : gardées si elles se lisent.
fn end_data(doc: &mut Document, data: Option<(String, String, String)>) {
    let Some((name, mime, text)) = data else {
        return;
    };
    if let Some(bytes) = picture::decode_base64(&text).filter(|b| !b.is_empty()) {
        doc.blobs.insert(name, Blob::new(&mime, bytes));
    }
}

/// Le document tel qu'il s'enregistre, état d'affichage compris (repli,
/// curseur : voir `instruction::sync_view`).
pub fn serialize(doc: &Document) -> String {
    write(doc, false)
}

/// Le document sans son état d'affichage : ce qui le dit modifié ou non
/// (replier une section ne demande pas d'enregistrer).
pub fn serialize_content(doc: &Document) -> String {
    write(doc, true)
}

fn write(doc: &Document, without_view: bool) -> String {
    let mut out = String::new();
    // Dernier bloc écrit ; le titre compte comme une instruction du
    // document (celles qui le suivent s'y collent).
    let mut previous: Option<Kind> = None;
    if !doc.title.trim().is_empty() {
        out.push_str("@title ");
        out.push_str(&one_line(&doc.title));
        out.push('\n');
        previous = Some(Kind::Directive { local: false });
    }
    // Dernier bloc de texte écrit : une ligne vide le sépare du suivant ou
    // non, par-dessus ses instructions.
    let mut previous_text: Option<Kind> = None;
    // Un paragraphe vide ne s'écrit pas, sauf s'il porte des instructions :
    // sans lui, elles passeraient au bloc précédent.
    let carries = |index: usize| {
        (doc.blocks[index + 1..doc.attached_end(index)].iter())
            .any(|b| !(without_view && crate::instruction::is_view(b)))
    };
    let blocks = doc.blocks.iter().enumerate().filter(|(index, b)| {
        (b.kind != Kind::Paragraph || !b.text.is_empty() || carries(*index))
            && !(without_view && crate::instruction::is_view(b))
    });
    for (index, block) in blocks {
        let tight = match (previous, block.kind) {
            (None, _) => true,
            // Une instruction locale se colle à son bloc ; celle du document
            // suit une ligne vide, sauf après une autre instruction du
            // document.
            (Some(_), Kind::Directive { local: true }) => true,
            (Some(Kind::Directive { local: false }), kind) => {
                kind == Kind::Directive { local: false }
            }
            (Some(_), Kind::Directive { local: false }) => false,
            // Une ligne vide entre deux blocs, sauf dans une liste et après
            // un titre.
            (Some(_), kind) => matches!(
                (previous_text, kind),
                (Some(Kind::Item { .. }), Kind::Item { .. }) | (Some(Kind::Heading(_)), _)
            ),
        };
        if !tight {
            out.push('\n');
        }
        match block.kind {
            Kind::Paragraph if block.text.is_empty() => out.push_str("\\\n"),
            Kind::Paragraph => {
                for line in written(block).split('\n') {
                    out.push_str(&escape(line));
                    out.push('\n');
                }
            }
            Kind::Quote | Kind::Callout(_) => {
                if let Kind::Callout(callout) = block.kind {
                    out.push_str(&format!("> [{}]\n", callout.keyword()));
                }
                if !(block.text.is_empty() && block.kind != Kind::Quote) {
                    for line in written(block).split('\n') {
                        out.push('>');
                        if !line.is_empty() {
                            out.push(' ');
                            out.push_str(line);
                        }
                        out.push('\n');
                    }
                }
            }
            Kind::Heading(level) => {
                out.push_str(&heading(level, block));
                out.push('\n');
                if let Some(line) = planning(&block.planning) {
                    out.push_str(&line);
                    out.push('\n');
                }
            }
            Kind::Item {
                checked,
                depth,
                marker,
            } => {
                let indent = " ".repeat(depth * syntax::INDENT);
                let mark = match marker {
                    Marker::Check if checked => "- [x]".to_owned(),
                    Marker::Check => "- [ ]".to_owned(),
                    Marker::Bullet => "-".to_owned(),
                    Marker::Dialogue => "—".to_owned(),
                    Marker::Number => format!("{}.", doc.item_number(index).unwrap_or(1)),
                };
                let text = single_line(block);
                let line = format!("{indent}{mark} {text}");
                // Une puce dont le texte commence par `[ ]` se relirait
                // case : le crochet s'échappe.
                let same = matches!(
                    syntax::classify(&line),
                    Line::Item { marker: m, text: t, .. } if m == marker && t == text
                );
                if same {
                    out.push_str(line.trim_end());
                } else {
                    out.push_str(&format!("{indent}{mark} \\{text}"));
                }
                out.push('\n');
            }
            Kind::Code => {
                out.push('@');
                out.push_str(syntax::CODE);
                if !block.lang.is_empty() {
                    out.push(' ');
                    out.push_str(&block.lang);
                }
                out.push('\n');
                if !block.text.is_empty() {
                    for line in block.text.split('\n') {
                        out.push_str(&syntax::escape_code_line(line));
                        out.push('\n');
                    }
                }
                out.push_str(syntax::CODE_END);
                out.push('\n');
            }
            Kind::Table => table(&mut out, block),
            Kind::Directive { .. } | Kind::Image => {
                for line in block.text.lines() {
                    out.push('@');
                    out.push_str(line.trim());
                    out.push('\n');
                }
            }
        }
        if block.kind.is_selectable() {
            previous_text = Some(block.kind);
        }
        previous = Some(block.kind);
    }
    // Données des images intégrées, en fin de fichier : seulement celles
    // qu'une image affiche encore. Pour savoir si le document a changé,
    // leur empreinte suffit (elles ne changent jamais sous un même nom).
    for name in picture::embedded_names(doc) {
        let Some(blob) = doc.blobs.get(&name) else {
            continue;
        };
        out.push_str(&format!("\n@{} {name} {}\n", picture::DATA, blob.mime));
        if without_view {
            out.push_str(&format!("{:016x}\n", blob.hash));
            continue;
        }
        for line in picture::encode_base64(&blob.data) {
            out.push_str(&line);
            out.push('\n');
        }
    }
    out
}

/// Un tableau comme dans Org, colonnes alignées : `| a | b |`,
/// `|---+---|`, et en tête `| <l> | <r> |` si un alignement est imposé.
fn table(out: &mut String, block: &Block) {
    use crate::table::{self, Align};
    let written = written(block);
    let mut rows: Vec<Vec<String>> = table::grid(&written)
        .iter()
        .map(|row| row.iter().map(|c| syntax::escape_cell(c.trim())).collect())
        .collect();
    let columns = table::columns(&rows).max(block.table.align.len());
    table::square(&mut rows, columns);
    let cookies: Option<Vec<String>> =
        block
            .table
            .align
            .iter()
            .any(|a| *a != Align::Auto)
            .then(|| {
                (0..columns)
                    .map(|c| {
                        block
                            .table
                            .align_of(c)
                            .letter()
                            .map_or(String::new(), |l| format!("<{l}>"))
                    })
                    .collect()
            });
    let widths: Vec<usize> = (0..columns)
        .map(|c| {
            rows.iter()
                .chain(&cookies)
                .map(|r| r[c].chars().count())
                .max()
                .unwrap_or(0)
        })
        .collect();
    let plain = table::grid(&block.text);
    let right: Vec<bool> = (0..columns)
        .map(|c| table::shown_align(&block.table, &plain, c) == Align::Right)
        .collect();
    let line = |cells: &[String], out: &mut String| {
        out.push('|');
        for (c, cell) in cells.iter().enumerate() {
            let pad = " ".repeat(widths[c] - cell.chars().count());
            if right[c] && cookies.as_ref().is_none_or(|k| k[c] != *cell) {
                out.push_str(&format!(" {pad}{cell} |"));
            } else {
                out.push_str(&format!(" {cell}{pad} |"));
            }
        }
        out.push('\n');
    };
    let rule = |out: &mut String| {
        let dashes: Vec<String> = widths.iter().map(|w| "-".repeat(w + 2)).collect();
        out.push_str(&format!("|{}|\n", dashes.join("+")));
    };
    if let Some(cookies) = &cookies {
        line(cookies, out);
    }
    for (r, row) in rows.iter().enumerate() {
        if block.table.rules.contains(&r) {
            rule(out);
        }
        line(row, out);
    }
    if block.table.rules.contains(&rows.len()) {
        rule(out);
    }
}

/// `** TODO [#A] texte [%] :a:b:`.
fn heading(level: usize, block: &Block) -> String {
    let task = block.task;
    let mut parts = vec!["*".repeat(level)];
    parts.extend(task.state.map(|s| s.keyword().to_owned()));
    parts.extend(task.priority.map(|p| format!("[#{}]", p.letter())));
    let mut text = single_line(block);
    // Un texte qui commence par un mot-clé d'état ne doit pas se relire
    // comme un état.
    if parts.len() == 1 && syntax::keyword(&text).is_some() {
        text.insert(0, '\\');
    }
    // Ni un texte qui finit comme des étiquettes.
    if let Some(start) = syntax::tags_start(&text) {
        text.insert(start, '\\');
    }
    if !text.is_empty() {
        parts.push(text);
    }
    if task.percent {
        parts.push(syntax::PERCENT_COOKIE.to_owned());
    }
    if !block.tags.is_empty() {
        parts.push(format!(":{}:", block.tags.join(":")));
    }
    // `* ` même sans texte : une étoile seule ne se relirait pas en titre.
    if parts.len() == 1 {
        parts.push(String::new());
    }
    parts.join(" ")
}

/// `CLOSED: […] DEADLINE: <…> SCHEDULED: <…>`, ou rien sans date.
fn planning(planning: &crate::document::Planning) -> Option<String> {
    let parts: Vec<String> = [
        (syntax::CLOSED, planning.closed),
        (syntax::DEADLINE, planning.deadline),
        (syntax::SCHEDULED, planning.scheduled),
    ]
    .into_iter()
    .filter_map(|(keyword, stamp)| Some(format!("{keyword} {}", stamp?.write())))
    .collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// Texte d'un titre ou d'une case, liens, dates et mise en forme compris,
/// sur une ligne.
fn single_line(block: &Block) -> String {
    let text = block.text.replace('\n', " ");
    inline::write(&text, &block.links, &block.stamps, &block.marks)
        .trim()
        .to_owned()
}

/// Texte d'un bloc tel qu'il s'écrit : liens, dates et mise en forme.
fn written(block: &Block) -> String {
    inline::write(&block.text, &block.links, &block.stamps, &block.marks)
}

/// Le titre du document (`@title`) tient sur une ligne.
fn one_line(text: &str) -> String {
    text.replace('\n', " ").trim().to_owned()
}

/// Une ligne de paragraphe que la lecture prendrait pour autre chose reçoit
/// un `\` en tête.
fn escape(line: &str) -> String {
    let plain = matches!(syntax::classify(line), Line::Text(t) if t == line);
    if plain && !line.starts_with('\\') {
        line.to_owned()
    } else {
        format!("\\{line}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Priority, Task, TodoState};

    fn kinds(doc: &Document) -> Vec<(Kind, &str)> {
        doc.blocks
            .iter()
            .map(|b| (b.kind, b.text.as_str()))
            .collect()
    }

    #[test]
    fn reads_a_small_document() {
        let doc = parse(
            "@title Courses\n\n* Marché\nDes fruits\net des légumes.\n- [ ] pommes\n  - [x] golden\n\nAutre\n@api https://exemple.fr\n",
        );
        assert_eq!(doc.title, "Courses");
        assert_eq!(
            kinds(&doc),
            vec![
                (Kind::Heading(1), "Marché"),
                (Kind::Paragraph, "Des fruits\net des légumes."),
                (
                    Kind::Item {
                        marker: Marker::Check,
                        checked: false,
                        depth: 0
                    },
                    "pommes"
                ),
                (
                    Kind::Item {
                        marker: Marker::Check,
                        checked: true,
                        depth: 1
                    },
                    "golden"
                ),
                (Kind::Paragraph, "Autre"),
                (Kind::Directive { local: true }, "api https://exemple.fr"),
            ]
        );
        assert_eq!(doc.directive("api"), Some("https://exemple.fr"));
    }

    #[test]
    fn a_directive_value_stops_before_its_keys() {
        let doc = parse("@api https://exemple.fr\n@api.method GET\n");
        assert_eq!(doc.directive("api"), Some("https://exemple.fr"));
        assert_eq!(doc.directive("api.method"), None);
    }

    #[test]
    fn a_blank_line_separates_two_paragraphs() {
        let doc = parse("un\n\ndeux\n- [ ] a\ntrois");
        assert_eq!(doc.blocks.len(), 4);
    }

    #[test]
    fn an_empty_file_gives_one_empty_paragraph() {
        assert_eq!(kinds(&parse("")), vec![(Kind::Paragraph, "")]);
    }

    #[test]
    fn numbers_are_recounted_when_written() {
        let doc = parse("7. a\n  1. sous\n  5. sous\n9. b\n- puce\n3. c\n");
        assert_eq!(
            serialize(&doc),
            "1. a\n  1. sous\n  2. sous\n2. b\n- puce\n1. c\n"
        );
    }

    #[test]
    fn writing_then_reading_gives_the_same_document() {
        let mut doc = Document::empty();
        doc.title = "Essai".into();
        for (kind, text) in [
            (Kind::Heading(2), "Titre"),
            (
                Kind::Paragraph,
                "* pas un titre\n- [ ] pas une case\n@pas une directive\n\\barre\n\n   \nfin",
            ),
            (Kind::Paragraph, "second"),
            (
                Kind::Item {
                    marker: Marker::Check,
                    checked: true,
                    depth: 0,
                },
                "fait",
            ),
            (
                Kind::Item {
                    marker: Marker::Check,
                    checked: false,
                    depth: 2,
                },
                "",
            ),
            (
                Kind::Item {
                    marker: Marker::Number,
                    checked: false,
                    depth: 0,
                },
                "premier",
            ),
            (
                Kind::Item {
                    marker: Marker::Bullet,
                    checked: false,
                    depth: 1,
                },
                "[ ] pas une case",
            ),
            (
                Kind::Item {
                    marker: Marker::Bullet,
                    checked: false,
                    depth: 1,
                },
                "",
            ),
            (
                Kind::Item {
                    marker: Marker::Number,
                    checked: false,
                    depth: 0,
                },
                "1. second",
            ),
            (
                Kind::Item {
                    marker: Marker::Dialogue,
                    checked: false,
                    depth: 0,
                },
                "— Qui va là ?",
            ),
            (
                Kind::Item {
                    marker: Marker::Dialogue,
                    checked: false,
                    depth: 0,
                },
                "",
            ),
            (
                Kind::Paragraph,
                "- pas une puce\n1. pas un numéro\n+ non plus\n— pas une réplique\n– ni ceci",
            ),
            (Kind::Heading(1), ""),
            (Kind::Heading(3), "TODO n'est pas un état"),
            (Kind::Heading(2), "[#A] n'est pas une priorité [%]"),
            (Kind::Heading(1), "Tâche"),
            (Kind::Heading(1), "DONE"),
            (Kind::Heading(4), ""),
            (Kind::Heading(2), "finit comme :des:étiquettes:"),
            (Kind::Heading(2), ":seul:"),
            (Kind::Heading(2), "barre \\:x:"),
            (Kind::Heading(2), "a :b: :c d:"),
            (Kind::Heading(1), "Étiqueté"),
            (Kind::Heading(1), ""),
            (Kind::Directive { local: true }, "api https://exemple.fr"),
        ] {
            doc.push(kind, text.to_owned());
        }
        let n = doc.blocks.len() - 6;
        doc.blocks[n + 3].tags = vec!["projet".into(), "bon à savoir".into()];
        doc.blocks[n + 3].task.percent = true;
        doc.blocks[n + 4].tags = vec!["seul".into()];
        doc.blocks[n - 4].task = Task {
            state: Some(TodoState::Todo),
            priority: Some(Priority::A),
            percent: true,
        };
        doc.blocks[n - 3].task.priority = Some(Priority::B);
        doc.blocks[n - 2].task = Task {
            state: Some(TodoState::Done),
            priority: None,
            percent: true,
        };
        // Dates : d'un titre (ligne sous lui) et dans le texte ; un texte qui
        // ressemble à une ligne de dates ou à une date reste du texte.
        let stamp = |t: &str| crate::date::Timestamp::parse(t).unwrap().0;
        let mut dated = doc.new_block(Kind::Heading(2), "Daté".to_owned());
        dated.planning = crate::document::Planning {
            scheduled: Some(stamp("<2026-12-08 Tue 10:00 +1w>")),
            deadline: Some(stamp("<2026-12-11 Fri -3d>")),
            closed: Some(stamp("[2026-12-07 Mon 18:00]")),
        };
        doc.blocks.push(dated);
        doc.push(
            Kind::Paragraph,
            "SCHEDULED: <2026-12-08 Tue>\n<2026-12-08 Tue> n'est pas une date".to_owned(),
        );
        // Instructions : du document (à clefs, après une ligne vide), locales
        // à une case et à un titre daté (sous sa ligne de dates), et un texte
        // qui ressemble à une clef d'instruction.
        doc.push(
            Kind::Directive { local: false },
            "api.url https://exemple.fr\napi.method GET".to_owned(),
        );
        doc.push(Kind::Directive { local: false }, "cursor 3:2".to_owned());
        doc.push(
            Kind::Item {
                marker: Marker::Check,
                checked: false,
                depth: 0,
            },
            "case".to_owned(),
        );
        doc.push(Kind::Directive { local: true }, "note x".to_owned());
        doc.push(Kind::Directive { local: true }, "api.url y".to_owned());
        let mut dated = doc.new_block(Kind::Heading(1), "Daté et replié".to_owned());
        dated.planning.deadline = Some(stamp("<2026-12-11 Fri>"));
        doc.blocks.push(dated);
        doc.push(Kind::Directive { local: true }, "fold closed".to_owned());
        doc.push(Kind::Paragraph, "@api.url pas une clef".to_owned());
        doc.push(Kind::Heading(2), "Sans date".to_owned());
        doc.push(Kind::Paragraph, "DEADLINE: <2026-12-08 Tue>".to_owned());
        let mut with_stamp = doc.new_block(Kind::Paragraph, "le mar. 8 déc. 2026".to_owned());
        with_stamp.stamps = vec![crate::document::Stamp {
            start: 3,
            end: 19,
            time: stamp("<2026-12-08 Tue>"),
        }];
        doc.blocks.push(with_stamp);
        // Code : tel quel (ni lien, ni date, ni échappement sauf la ligne
        // qui le fermerait), avec ou sans langage, une instruction locale,
        // et un texte qui ressemble à un bloc de code.
        doc.push(Kind::Heading(1), "Code".to_owned());
        let mut code = doc.new_block(
            Kind::Code,
            "fn main() {\n\tlet s = \"[x](y) <2026-12-08 Tue>\";\n}\n@end code\n\\@end code\n* pas un titre\n\n"
                .to_owned(),
        );
        code.lang = "rust".into();
        doc.blocks.push(code);
        doc.push(Kind::Directive { local: true }, "note x".to_owned());
        doc.push(Kind::Code, String::new());
        doc.push(Kind::Code, "  seul".to_owned());
        doc.push(Kind::Paragraph, "@code rust\n@end code".to_owned());
        // Tableaux : traits (en haut, au milieu, en bas), alignement imposé,
        // `|` dans une cellule, lien et date dans une cellule, cellules
        // vides, formule collée ; deux tableaux qui se suivent ; un texte
        // qui ressemble à un tableau.
        doc.push(Kind::Heading(1), "Tableaux".to_owned());
        let mut table = doc.new_block(
            Kind::Table,
            "Nom\tPrix\tNote\nlien\t2\ta | b\n\t\t\\|\nle mar. 8 déc. 2026\t-3,5\t".to_owned(),
        );
        table.table = crate::table::Table {
            rules: vec![0, 1, 3, 4],
            align: vec![crate::table::Align::Auto, crate::table::Align::Center],
        };
        table.links = vec![crate::document::Link {
            start: 14,
            end: 18,
            target: "https://exemple.fr/a|b".into(),
        }];
        table.stamps = vec![crate::document::Stamp {
            start: 35,
            end: 51,
            time: stamp("<2026-12-08 Tue>"),
        }];
        doc.blocks.push(table);
        doc.push(Kind::Directive { local: true }, "formula $2=$2".to_owned());
        doc.push(Kind::Table, String::new());
        doc.push(Kind::Table, "seul".to_owned());
        doc.push(Kind::Paragraph, "| pas un tableau |\n|---|".to_owned());
        // Mise en forme : dans un paragraphe sur deux lignes, un titre, une
        // case et un tableau ; des délimiteurs qui restent du texte.
        let mark = |start, end, style| crate::document::Mark { start, end, style };
        use crate::document::{Callout, Style};
        doc.push(Kind::Heading(1), "Mise en forme".to_owned());
        let mut styled = doc.new_block(
            Kind::Paragraph,
            "gras et penché
souligné, barré, code `x` et 2 * 3 * 4"
                .to_owned(),
        );
        styled.marks = vec![
            mark(0, 14, Style::Bold),
            mark(8, 23, Style::Italic),
            mark(15, 23, Style::Underline),
            mark(25, 30, Style::Strike),
            mark(32, 41, Style::Code),
        ];
        styled.settle_marks();
        doc.blocks.push(styled);
        let mut heading = doc.new_block(Kind::Heading(2), "Un titre important".to_owned());
        heading.marks = vec![mark(9, 18, Style::Bold)];
        doc.blocks.push(heading);
        let mut item = doc.new_block(
            Kind::Item {
                marker: Marker::Check,
                checked: false,
                depth: 0,
            },
            "**pas gras** mais ça oui".to_owned(),
        );
        item.marks = vec![mark(18, 20, Style::Italic)];
        doc.blocks.push(item);
        let mut cells = doc.new_block(
            Kind::Table,
            "a	gras
C++	`b`"
                .to_owned(),
        );
        cells.marks = vec![mark(2, 6, Style::Bold), mark(11, 14, Style::Code)];
        doc.blocks.push(cells);
        // Citations et boîtes : sur plusieurs lignes, une ligne vide
        // dedans, vides, deux qui se suivent, une citation dont la
        // première ligne ressemble à une boîte, et un texte qui ressemble à
        // une citation.
        doc.push(Kind::Heading(1), "Citations".to_owned());
        let mut quote = doc.new_block(
            Kind::Quote,
            "Une citation

  en **retrait**"
                .to_owned(),
        );
        quote.marks = vec![mark(16, 18, Style::Italic)];
        doc.blocks.push(quote);
        doc.push(Kind::Quote, "Une autre".to_owned());
        doc.push(Kind::Quote, String::new());
        doc.push(Kind::Quote, "[info]\npas une boîte".to_owned());
        doc.push(
            Kind::Callout(Callout::Info),
            "Une info\nsur deux lignes".to_owned(),
        );
        doc.push(Kind::Directive { local: true }, "note x".to_owned());
        doc.push(Kind::Callout(Callout::Warning), String::new());
        doc.push(Kind::Callout(Callout::Danger), "> danger".to_owned());
        doc.push(Kind::Paragraph, "> pas une citation\n>".to_owned());
        // Images : liée sous un titre, intégrée (deux fois la même, données
        // écrites une fois), une autre clef gardée, et un texte qui
        // ressemble à des données.
        doc.push(Kind::Heading(1), "Images".to_owned());
        doc.push(
            Kind::Image,
            "image.file photos/chat.png\nimage.size 320x200".to_owned(),
        );
        let blob = doc.add_blob(crate::document::Blob::new("image/png", vec![1, 2, 3, 250]));
        let embedded = format!("image.embed {blob}\nimage.size 16x16\nimage.alt Un point");
        doc.push(Kind::Image, embedded.clone());
        doc.push(Kind::Image, embedded);
        doc.push(Kind::Paragraph, "@data pas des données".to_owned());
        let text = serialize(&doc);
        assert!(
            text.contains(
                "**gras et *penché***\n*++souligné++*, ~~barré~~, ``code `x` ``et 2 * 3 * 4\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("- [ ] \\*\\*pas gras\\*\\* mais *ça* oui\n"),
            "{text}"
        );
        assert!(
            text.contains("> Une citation\n>\n>   *en* \\*\\*retrait\\*\\*\n\n> Une autre\n\n>\n\n> \\[info]\n> pas une boîte\n\n> [info]\n> Une info\n> sur deux lignes\n@note x\n\n> [warning]\n\n> [danger]\n> > danger\n\n\\> pas une citation\n\\>\n"),
            "{text}"
        );
        assert!(
            text.ends_with("\n\\@data pas des données\n\n@data img1 image/png\nAQID+g==\n"),
            "{text}"
        );
        assert!(
            text.contains(
                "* Images\n@image.file photos/chat.png\n@image.size 320x200\n\n@image.embed"
            ),
            "{text}"
        );
        assert!(
            text.contains(
                "** Daté\nCLOSED: [2026-12-07 Mon 18:00] DEADLINE: <2026-12-11 Fri -3d> SCHEDULED: <2026-12-08 Tue 10:00 +1w>\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("SCHEDULED: \\<2026-12-08 Tue>\n\\\\<2026-12-08 Tue> n'est"),
            "{text}"
        );
        assert!(text.contains("** Sans date\nDEADLINE: \\<"), "{text}");
        assert!(text.contains("\nle <2026-12-08 Tue>\n"), "{text}");
        assert!(text.contains("* TODO [#A] Tâche [%]\n"), "{text}");
        assert!(text.contains("* [#B] DONE\n"), "{text}");
        assert!(text.contains("**** DONE [%]\n"), "{text}");
        assert!(text.contains("*** \\TODO n'est"), "{text}");
        assert!(
            text.contains("** finit comme \\:des:étiquettes:\n"),
            "{text}"
        );
        assert!(
            text.contains("* Étiqueté [%] :projet:bon à savoir:\n"),
            "{text}"
        );
        assert!(text.contains("* :seul:\n"), "{text}");
        assert!(
            text.contains(
                "* Code\n@code rust\nfn main() {\n\tlet s = \"[x](y) <2026-12-08 Tue>\";\n}\n\\@end code\n\\\\@end code\n* pas un titre\n\n\n@end code\n@note x\n\n@code\n@end code\n\n@code\n  seul\n@end code\n\n\\@code rust\n\\@end code\n"
            ),
            "{text}"
        );
        let back = parse(&text);
        let langs = |d: &Document| d.blocks.iter().map(|b| b.lang.clone()).collect::<Vec<_>>();
        assert_eq!(langs(&back), langs(&doc), "{text}");
        assert_eq!(back.title, doc.title);
        assert_eq!(kinds(&back), kinds(&doc), "{text}");
        let tasks = |d: &Document| d.blocks.iter().map(|b| b.task).collect::<Vec<_>>();
        assert_eq!(tasks(&back), tasks(&doc), "{text}");
        let tags = |d: &Document| d.blocks.iter().map(|b| b.tags.clone()).collect::<Vec<_>>();
        assert_eq!(tags(&back), tags(&doc), "{text}");
        let dates = |d: &Document| {
            d.blocks
                .iter()
                .map(|b| (b.planning, b.stamps.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(dates(&back), dates(&doc), "{text}");
        let tables = |d: &Document| {
            d.blocks
                .iter()
                .map(|b| (b.table.clone(), b.links.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(tables(&back), tables(&doc), "{text}");
        assert!(
            text.contains(
                "* Tableaux
|                                 | <c>  |        |
|---------------------------------+------+--------|
| Nom                             | Prix | Note   |
|---------------------------------+------+--------|
| [lien](https://exemple.fr/a\\|b) | 2    | a \\| b |
|                                 |      | \\\\\\|   |
|---------------------------------+------+--------|
| le <2026-12-08 Tue>             | -3,5 |        |
|---------------------------------+------+--------|
@formula $2=$2

|  |

| seul |

\\| pas un tableau |
\\|---|
"
            ),
            "{text}"
        );
        assert_eq!(back.blobs, doc.blobs);
        assert_eq!(serialize(&back), text);
    }

    #[test]
    fn embedded_data_does_not_weigh_on_the_modified_check() {
        let mut doc = parse("* A\n");
        let blob = doc.add_blob(Blob::new("image/png", vec![7; 3000]));
        doc.push(Kind::Image, format!("image.embed {blob}"));
        // Le contenu ne porte que l'empreinte des données.
        let content = serialize_content(&doc);
        assert!(content.len() < 200, "{content}");
        assert!(serialize(&doc).len() > 4000);
        // Données qu'aucune image n'affiche plus : pas écrites.
        doc.blocks.pop();
        assert!(!serialize(&doc).contains("@data"));
        // Deux images qui se suivent sans ligne vide restent deux images.
        let doc = parse("@image.file a.png\n@image.size 1x1\n@image.file b.png\n");
        let images: Vec<&str> = doc
            .blocks
            .iter()
            .filter(|b| b.kind == Kind::Image)
            .map(|b| b.text.as_str())
            .collect();
        assert_eq!(
            images,
            ["image.file a.png\nimage.size 1x1", "image.file b.png"]
        );
    }

    #[test]
    fn links_survive_writing_and_reading_in_every_block() {
        use crate::document::Link;
        let link = |start, end, target: &str| Link {
            start,
            end,
            target: target.to_owned(),
        };
        let mut doc = Document::empty();
        let blocks = [
            (
                Kind::Heading(1),
                "Voir la doc",
                vec![link(5, 11, "doc://index")],
            ),
            (
                Kind::Paragraph,
                "[débute] par un crochet\net [x] un lien",
                vec![link(29, 33, "https://exemple.fr/a(b)")],
            ),
            (
                Kind::Item {
                    marker: Marker::Check,
                    checked: false,
                    depth: 1,
                },
                "notes",
                vec![link(0, 5, "crac://notes.crac")],
            ),
        ];
        for (kind, text, links) in blocks {
            let mut block = doc.new_block(kind, text.to_owned());
            block.links = links;
            doc.blocks.push(block);
        }
        let text = serialize(&doc);
        assert!(text.contains("* Voir [la doc](doc://index)"), "{text}");
        let back = parse(&text);
        for (a, b) in back.blocks.iter().zip(&doc.blocks) {
            assert_eq!(
                (a.kind, &a.text, &a.links),
                (b.kind, &b.text, &b.links),
                "{text}"
            );
        }
    }

    /// La démonstration se relit telle quelle, dates comprises.
    #[test]
    fn the_demo_survives_writing_and_reading() {
        let doc = parse(include_str!("../exemples/demo.crac"));
        let dated = doc.blocks.iter().filter(|b| !b.planning.is_empty()).count();
        let stamps: usize = doc.blocks.iter().map(|b| b.stamps.len()).sum();
        assert_eq!((dated, stamps), (4, 4));
        let images = doc.blocks.iter().filter(|b| b.kind == Kind::Image).count();
        assert_eq!((images, doc.blobs.len()), (2, 1));
        assert!(crate::picture::probe(&doc.blobs["img1"].data).is_ok());
        let back = parse(&serialize(&doc));
        assert_eq!(back.blobs, doc.blobs);
        let view = |d: &Document| {
            d.blocks
                .iter()
                .map(|b| {
                    (
                        b.kind,
                        b.text.clone(),
                        b.links.clone(),
                        b.stamps.clone(),
                        b.planning,
                        b.task,
                        b.tags.clone(),
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(view(&back), view(&doc));
    }

    /// Un paragraphe vidé garde ses instructions : elles ne passent pas au
    /// bloc d'avant.
    #[test]
    fn an_empty_paragraph_keeps_its_instructions() {
        let mut doc = Document::default();
        doc.push(Kind::Paragraph, "texte".into());
        doc.push(Kind::Paragraph, String::new());
        doc.push(Kind::Directive { local: true }, "note x".into());
        let text = serialize(&doc);
        assert_eq!(text, "texte\n\n\\\n@note x\n");
        let back = parse(&text);
        assert_eq!(back.blocks.len(), 3);
        assert_eq!(back.attached_end(1), 3);
    }

    #[test]
    fn empty_paragraphs_are_not_written() {
        let mut doc = Document::default();
        doc.push(Kind::Paragraph, "texte".into());
        doc.push(Kind::Paragraph, String::new());
        assert_eq!(serialize(&doc), "texte\n");
    }
}
