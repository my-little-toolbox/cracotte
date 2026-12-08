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
    // La ligne précédente était un titre : une ligne de dates s'y rattache.
    let mut after_heading = false;
    // Vrai sous un bloc, sans ligne vide entre : une instruction y est
    // locale (elle concerne ce bloc). Une instruction ne le change pas.
    let mut glued = false;
    // La ligne précédente était une instruction : une clef de la même s'y
    // ajoute (`@api.url …` puis `@api.method …`).
    let mut after_directive = false;
    for line in source.lines() {
        let mut continues = false;
        let mut heading = false;
        let mut directive = false;
        let mut class = syntax::classify(line);
        if matches!(class, Line::Planning(_)) && !after_heading {
            class = Line::Text(line);
        }
        match class {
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
                text,
                ..
            } => {
                glued = true;
                doc.push(
                    Kind::Item {
                        checked,
                        depth: depth.min(crate::document::MAX_DEPTH),
                    },
                    text.to_owned(),
                );
            }
            Line::Directive {
                name: "title",
                value,
            } => doc.title = value.to_owned(),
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
    // Liens `[texte](cible)` et dates `<…>` : lus une fois les lignes réunies.
    for block in doc.blocks.iter_mut().filter(|b| b.kind.is_text()) {
        (block.text, block.links, block.stamps) = inline::parse(&block.text);
    }
    doc.ensure_editable();
    doc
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
    // Un paragraphe vide ne s'écrit pas : il ne se relirait pas.
    let blocks = doc.blocks.iter().filter(|b| {
        !(b.kind == Kind::Paragraph && b.text.is_empty())
            && !(without_view && crate::instruction::is_view(b))
    });
    for block in blocks {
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
            Kind::Paragraph => {
                for line in inline::write(&block.text, &block.links, &block.stamps).split('\n') {
                    out.push_str(&escape(line));
                    out.push('\n');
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
            Kind::Item { checked, depth } => {
                out.push_str(&" ".repeat(depth * syntax::INDENT));
                out.push_str(if checked { "- [x] " } else { "- [ ] " });
                out.push_str(&single_line(block));
                out.push('\n');
            }
            Kind::Directive { .. } => {
                for line in block.text.lines() {
                    out.push('@');
                    out.push_str(line.trim());
                    out.push('\n');
                }
            }
        }
        if block.kind.is_text() {
            previous_text = Some(block.kind);
        }
        previous = Some(block.kind);
    }
    out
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

/// Texte d'un titre ou d'une case, liens et dates compris, sur une ligne.
fn single_line(block: &Block) -> String {
    inline::write(&block.text.replace('\n', " "), &block.links, &block.stamps)
        .trim()
        .to_owned()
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
        let text = serialize(&doc);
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
        let back = parse(&text);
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

    /// La démonstration se relit telle quelle, dates comprises.
    #[test]
    fn the_demo_survives_writing_and_reading() {
        let doc = parse(include_str!("../exemples/demo.crac"));
        let dated = doc.blocks.iter().filter(|b| !b.planning.is_empty()).count();
        let stamps: usize = doc.blocks.iter().map(|b| b.stamps.len()).sum();
        assert_eq!((dated, stamps), (3, 3));
        let back = parse(&serialize(&doc));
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

    #[test]
    fn empty_paragraphs_are_not_written() {
        let mut doc = Document::default();
        doc.push(Kind::Paragraph, "texte".into());
        doc.push(Kind::Paragraph, String::new());
        assert_eq!(serialize(&doc), "texte\n");
    }
}
