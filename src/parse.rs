//! Format d'enregistrement ↔ `Document`. La lecture ne refuse rien : une
//! ligne non reconnue est du texte. L'écriture relue redonne le même
//! document (tests).

use crate::document::{Block, Document, Kind};
use crate::inline;
use crate::syntax::{self, Line};

pub fn parse(source: &str) -> Document {
    let mut doc = Document::empty();
    // Faux après une ligne vide ou un autre bloc : la ligne de texte suivante
    // ouvre alors un nouveau paragraphe au lieu de prolonger le dernier.
    let mut open = false;
    for line in source.lines() {
        let mut continues = false;
        match syntax::classify(line) {
            Line::Blank => {}
            Line::Heading { level, text } => {
                doc.push(
                    Kind::Heading(level.min(crate::document::MAX_LEVEL)),
                    text.to_owned(),
                );
            }
            Line::Item {
                depth,
                checked,
                text,
                ..
            } => doc.push(
                Kind::Item {
                    checked,
                    depth: depth.min(crate::document::MAX_DEPTH),
                },
                text.to_owned(),
            ),
            Line::Directive {
                name: "title",
                value,
            } => doc.title = value.to_owned(),
            Line::Directive { name, value } => {
                let text = if value.is_empty() {
                    name.to_owned()
                } else {
                    format!("{name} {value}")
                };
                doc.push(Kind::Directive, text);
            }
            Line::Text(text) => {
                continues = true;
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
    }
    // Les liens `[texte](cible)` se lisent une fois les lignes réunies.
    for block in doc.blocks.iter_mut().filter(|b| b.kind.is_text()) {
        (block.text, block.links) = inline::parse(&block.text);
    }
    doc.ensure_editable();
    doc
}

pub fn serialize(doc: &Document) -> String {
    let mut out = String::new();
    if !doc.title.trim().is_empty() {
        out.push_str("@title ");
        out.push_str(&one_line(&doc.title));
        out.push_str("\n\n");
    }
    // Un paragraphe vide ne s'écrit pas : il ne se relirait pas.
    let blocks = doc
        .blocks
        .iter()
        .filter(|b| !(b.kind == Kind::Paragraph && b.text.is_empty()));
    let mut previous: Option<Kind> = None;
    for block in blocks {
        // Une ligne vide entre deux blocs, sauf dans une liste et après un titre.
        let tight = matches!(
            (previous, block.kind),
            (Some(Kind::Item { .. }), Kind::Item { .. }) | (Some(Kind::Heading(_)), _)
        );
        if previous.is_some() && !tight {
            out.push('\n');
        }
        match block.kind {
            Kind::Paragraph => {
                for line in inline::write(&block.text, &block.links).split('\n') {
                    out.push_str(&escape(line));
                    out.push('\n');
                }
            }
            Kind::Heading(level) => {
                out.push_str(&"*".repeat(level));
                out.push(' ');
                out.push_str(&single_line(block));
                out.push('\n');
            }
            Kind::Item { checked, depth } => {
                out.push_str(&" ".repeat(depth * syntax::INDENT));
                out.push_str(if checked { "- [x] " } else { "- [ ] " });
                out.push_str(&single_line(block));
                out.push('\n');
            }
            Kind::Directive => {
                out.push('@');
                out.push_str(&one_line(&block.text));
                out.push('\n');
            }
        }
        previous = Some(block.kind);
    }
    out
}

/// Texte d'un titre ou d'une case, liens compris, sur une ligne.
fn single_line(block: &Block) -> String {
    inline::write(&block.text.replace('\n', " "), &block.links)
        .trim()
        .to_owned()
}

/// Titres et cases tiennent sur une ligne.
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
                        checked: false,
                        depth: 0
                    },
                    "pommes"
                ),
                (
                    Kind::Item {
                        checked: true,
                        depth: 1
                    },
                    "golden"
                ),
                (Kind::Paragraph, "Autre"),
                (Kind::Directive, "api https://exemple.fr"),
            ]
        );
        assert_eq!(doc.directive("api"), Some("https://exemple.fr"));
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
                    checked: true,
                    depth: 0,
                },
                "fait",
            ),
            (
                Kind::Item {
                    checked: false,
                    depth: 2,
                },
                "",
            ),
            (Kind::Heading(1), ""),
            (Kind::Directive, "api https://exemple.fr"),
        ] {
            doc.push(kind, text.to_owned());
        }
        let text = serialize(&doc);
        let back = parse(&text);
        assert_eq!(back.title, doc.title);
        assert_eq!(kinds(&back), kinds(&doc), "{text}");
        assert_eq!(serialize(&back), text);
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

    #[test]
    fn empty_paragraphs_are_not_written() {
        let mut doc = Document::default();
        doc.push(Kind::Paragraph, "texte".into());
        doc.push(Kind::Paragraph, String::new());
        assert_eq!(serialize(&doc), "texte\n");
    }
}
