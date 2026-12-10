//! Reconnaissance d'une ligne du format d'enregistrement (voir
//! `docs/format/README.md`). `serialize` échappe toute ligne de texte que ceci
//! prendrait pour autre chose.

use crate::date::Timestamp;
use crate::document::{Marker, Planning, Priority, Task, TodoState};

/// Nature d'une ligne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line<'a> {
    Blank,
    /// `** TODO [#A] Titre [%] :projet:urgent:` : `text` sans les étoiles,
    /// l'état, la priorité, le marqueur d'avancement (voir `task`) ni les
    /// étiquettes ; `tags` : `projet:urgent` (voir `tag_names`).
    Heading {
        level: usize,
        task: Task,
        tags: &'a str,
        text: &'a str,
    },
    /// Élément de liste : `  - [x] texte` (case ; `[-]`, case en partie
    /// faite, se lit comme `[ ]`), `- texte` ou `+ texte` (puce), `1. texte`
    /// ou `1) texte` (numéro, recalculé à l'écriture), `— texte` ou
    /// `– texte` (réplique d'un dialogue, s'écrit toujours `—`).
    Item {
        depth: usize,
        checked: bool,
        marker: Marker,
        text: &'a str,
    },
    /// `SCHEDULED: <…> DEADLINE: <…> CLOSED: […]`, dans n'importe quel
    /// ordre : les dates du titre juste au-dessus (sinon, du texte).
    Planning(Planning),
    /// `@nom valeur`, ou `@nom.clef valeur` (une clef d'une instruction à
    /// plusieurs clefs) : `name` comprend la clef.
    Directive {
        name: &'a str,
        value: &'a str,
    },
    /// `| a | b |` : rangée d'un tableau, ses cellules (`\|` : un `|` dans
    /// une cellule ; voir `table_cells`).
    TableRow(&'a str),
    /// `|---+---|` : trait d'un tableau.
    TableRule,
    /// `> texte` : ligne d'une citation ou d'une boîte (`> [info]` en
    /// tête, voir `callout`) ; le texte sans `>` ni l'espace qui le suit.
    Quote(&'a str),
    /// Texte ordinaire ; `\` en tête est retiré (pour commencer une ligne de
    /// texte par `*`, `- [`, `@` ou `\`).
    Text(&'a str),
}

/// Largeur d'un niveau d'imbrication des listes.
pub const INDENT: usize = 2;

/// Instruction qui ouvre un bloc de code (`@code rust`) ; ses lignes sont
/// prises telles quelles jusqu'à `CODE_END`.
pub const CODE: &str = "code";
/// Ligne qui ferme un bloc de code.
pub const CODE_END: &str = "@end code";

/// Ligne d'un bloc de code telle qu'elle s'écrit : une ligne qui le
/// fermerait (`@end code`, précédée ou non de `\`) reçoit un `\` de plus.
pub fn escape_code_line(line: &str) -> String {
    if line.trim_start_matches('\\') == CODE_END {
        format!("\\{line}")
    } else {
        line.to_owned()
    }
}

/// Ligne lue dans un bloc de code : l'inverse de `escape_code_line`.
pub fn unescape_code_line(line: &str) -> &str {
    match line.strip_prefix('\\') {
        Some(rest) if rest.trim_start_matches('\\') == CODE_END => rest,
        _ => line,
    }
}

/// `[info]`, `[warning]`, `[danger]` : première ligne d'une boîte.
pub fn callout(line: &str) -> Option<crate::document::Callout> {
    let word = line.trim().strip_prefix('[')?.strip_suffix(']')?;
    crate::document::Callout::from_keyword(word)
}

/// Cellules d'une rangée de tableau `| a | b \| c |` : `a`, `b | c`
/// (sans les espaces autour). Le `|` final est facultatif.
pub fn table_cells(row: &str) -> Vec<String> {
    let row = row.trim();
    let row = row.strip_prefix('|').unwrap_or(row);
    let mut cells = vec![String::new()];
    let mut chars = row.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                cells.last_mut().unwrap().push('|');
            }
            '|' => cells.push(String::new()),
            c => cells.last_mut().unwrap().push(c),
        }
    }
    // `| a | b |` : rien après le dernier `|`.
    if cells.len() > 1 && cells.last().is_some_and(|c| c.trim().is_empty()) {
        cells.pop();
    }
    cells.iter().map(|c| c.trim().to_owned()).collect()
}

/// Une cellule telle qu'elle s'écrit dans une rangée : `|` devient `\|`.
pub fn escape_cell(cell: &str) -> String {
    cell.replace('|', "\\|")
}

/// `| <l> | | <r> |` : alignement imposé des colonnes d'un tableau (au
/// moins une lettre, rien d'autre que `<l>`, `<c>`, `<r>` ou du vide).
pub fn table_alignment(cells: &[String]) -> Option<Vec<crate::table::Align>> {
    let mut out = Vec::new();
    for cell in cells {
        out.push(if cell.is_empty() {
            crate::table::Align::Auto
        } else {
            let letter = cell.strip_prefix('<')?.strip_suffix('>')?;
            let mut chars = letter.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => crate::table::Align::from_letter(c)?,
                _ => return None,
            }
        });
    }
    out.iter()
        .any(|a| *a != crate::table::Align::Auto)
        .then_some(out)
}

pub fn classify(line: &str) -> Line<'_> {
    let line = line.trim_end_matches(['\r', '\n']);
    if line.trim().is_empty() {
        return Line::Blank;
    }
    if let Some(rest) = line.strip_prefix('\\') {
        return Line::Text(rest);
    }
    if let Some(rest) = line.strip_prefix('>') {
        return Line::Quote(rest.strip_prefix(' ').unwrap_or(rest));
    }
    if let Some(heading) = heading(line) {
        return heading;
    }
    if let Some(item) = item(line) {
        return item;
    }
    if let Some(rest) = line.trim_start().strip_prefix('|') {
        return if rest.starts_with('-') {
            Line::TableRule
        } else {
            Line::TableRow(line.trim())
        };
    }
    if let Some(planning) = planning(line) {
        return Line::Planning(planning);
    }
    if let Some(rest) = line.strip_prefix('@') {
        let (name, value) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        if is_directive_name(name) {
            return Line::Directive {
                name,
                value: value.trim(),
            };
        }
    }
    Line::Text(line)
}

/// `nom` ou `nom.clef` : lettres, chiffres, `_` et `-`, un seul point
/// entre deux mots.
pub fn is_directive_name(name: &str) -> bool {
    let word = |w: &str| {
        !w.is_empty()
            && w.chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
    };
    match name.split_once('.') {
        Some((base, key)) => word(base) && word(key),
        None => word(name),
    }
}

fn heading(line: &str) -> Option<Line<'_>> {
    let level = line.bytes().take_while(|&b| b == b'*').count();
    if level == 0 {
        return None;
    }
    let rest = &line[level..];
    if !(rest.is_empty() || rest.starts_with(' ')) {
        return None;
    }
    let (tags, rest) = split_tags(rest.trim());
    let (task, text) = task(rest);
    Some(Line::Heading {
        level,
        task,
        tags,
        text,
    })
}

/// Mots-clés d'une ligne de dates, dans l'ordre où ils s'écrivent.
pub const CLOSED: &str = "CLOSED:";
pub const DEADLINE: &str = "DEADLINE:";
pub const SCHEDULED: &str = "SCHEDULED:";

/// `SCHEDULED: <2026-12-08 Tue> DEADLINE: <…>` : chaque mot-clé au plus
/// une fois, suivi d'une date, et rien d'autre.
fn planning(line: &str) -> Option<Planning> {
    let mut planning = Planning::default();
    let mut rest = line.trim();
    while !rest.is_empty() {
        let (slot, after) = [
            (SCHEDULED, &mut planning.scheduled),
            (DEADLINE, &mut planning.deadline),
            (CLOSED, &mut planning.closed),
        ]
        .into_iter()
        .find_map(|(keyword, slot)| Some((slot, rest.strip_prefix(keyword)?)))?;
        let after = after.trim_start();
        let (stamp, len) = Timestamp::parse(after)?;
        if slot.replace(stamp).is_some() {
            return None;
        }
        rest = after[len..].trim_start();
        if !(rest.is_empty() || after[len..].starts_with(' ')) {
            return None;
        }
    }
    (!planning.is_empty()).then_some(planning)
}

/// Caractère permis dans une étiquette (comme dans Org : lettres, chiffres,
/// `_`, `@`, `#`, `%` ; et l'espace, entre deux mots).
pub(crate) fn is_tag_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '@' | '#' | '%' | ' ')
}

/// Une étiquette valide : des caractères permis, des mots séparés d'une
/// seule espace (`bon à savoir`), ni en tête ni en fin.
pub fn is_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.chars().all(is_tag_char)
        && !tag.starts_with(' ')
        && !tag.ends_with(' ')
        && !tag.contains("  ")
}

/// Étiquettes d'un groupe `projet:bon à savoir` (sans les `:` qui
/// l'entourent).
pub(crate) fn tag_names(group: &str) -> impl Iterator<Item = &str> {
    group.split(':').filter(|t| !t.is_empty())
}

/// Position (en octets) du groupe d'étiquettes `:a:b c:` qui termine
/// `text`, en tête ou précédé d'une espace ; `None` s'il n'y en a pas. Une
/// étiquette pouvant contenir des espaces, le groupe commence au premier
/// ` :` d'où la fin de `text` est un groupe valide.
pub fn tags_start(text: &str) -> Option<usize> {
    if !text.ends_with(':') {
        return None;
    }
    text.char_indices()
        .filter(|&(i, c)| c == ':' && (i == 0 || text[..i].ends_with(char::is_whitespace)))
        .map(|(i, _)| i)
        .find(|&i| valid_group(&text[i..]))
}

/// `:a:b c:` : des étiquettes valides entre des `:`, sans `::`.
fn valid_group(group: &str) -> bool {
    group.len() > 2
        && group.starts_with(':')
        && group.ends_with(':')
        && group[1..group.len() - 1].split(':').all(is_tag)
}

/// Texte d'un titre → groupe d'étiquettes (sans ses `:` extérieurs) et le
/// reste. Un groupe écrit dans le texte est échappé (`\:a:`, ajouté par
/// l'enregistrement) : il reste du texte.
pub(crate) fn split_tags(text: &str) -> (&str, &str) {
    match tags_start(text) {
        Some(start) => (&text[start + 1..text.len() - 1], text[..start].trim_end()),
        None => ("", text),
    }
}

/// Marqueur d'avancement en pourcentage, en fin de titre.
pub const PERCENT_COOKIE: &str = "[%]";
/// Marqueur d'avancement en fraction : la valeur par défaut, lue mais
/// jamais écrite.
const FRACTION_COOKIE: &str = "[/]";

/// Mot-clé d'état en tête de `text` (suivi d'une espace ou de rien), et ce
/// qui le suit.
pub(crate) fn keyword(text: &str) -> Option<(TodoState, &str)> {
    let (word, rest) = text.split_once(' ').unwrap_or((text, ""));
    TodoState::from_keyword(word).map(|state| (state, rest))
}

/// Texte d'un titre → état, priorité, marqueur d'avancement, et le texte
/// qui reste (avec ses liens, encore à lire). `\TODO` en tête : le mot est
/// du texte (l'enregistrement ajoute ce `\` de lui-même). Une priorité ou
/// un marqueur écrits dans le texte ont leur `[` échappé (`inline::write`) :
/// ils ne se relisent pas comme tels.
pub(crate) fn task(text: &str) -> (Task, &str) {
    let mut task = Task::default();
    let mut rest = text;
    if let Some(after) = rest.strip_prefix('\\')
        && keyword(after).is_some()
    {
        rest = after;
    } else {
        if let Some((state, after)) = keyword(rest) {
            task.state = Some(state);
            rest = after.trim_start();
        }
        let mut chars = rest.chars();
        if let (Some('['), Some('#'), Some(letter), Some(']')) =
            (chars.next(), chars.next(), chars.next(), chars.next())
            && let Some(priority) = Priority::from_letter(letter)
            && (chars.as_str().is_empty() || chars.as_str().starts_with(' '))
        {
            task.priority = Some(priority);
            rest = chars.as_str().trim_start();
        }
    }
    for (cookie, percent) in [(PERCENT_COOKIE, true), (FRACTION_COOKIE, false)] {
        if let Some(before) = rest.strip_suffix(cookie)
            && (before.is_empty() || before.ends_with(' '))
        {
            task.percent = percent;
            rest = before.trim_end();
            break;
        }
    }
    (task, rest)
}

fn item(line: &str) -> Option<Line<'_>> {
    let indent = line.bytes().take_while(|&b| b == b' ').count();
    let rest = &line[indent..];
    let depth = indent / INDENT;
    // Après la marque : une espace, ou rien (élément vide).
    let after_marker = |after: &'_ str| after.is_empty() || after.starts_with(' ');
    if let Some(rest) = rest.strip_prefix("- [") {
        let mut chars = rest.chars();
        let checked = match chars.next()? {
            ' ' | '-' => Some(false),
            'x' | 'X' => Some(true),
            _ => None,
        };
        if let Some(checked) = checked
            && let Some(after) = chars.as_str().strip_prefix(']')
            && after_marker(after)
        {
            return Some(Line::Item {
                depth,
                checked,
                marker: Marker::Check,
                text: after.trim(),
            });
        }
    }
    let (marker, after) = if let Some(after) = rest.strip_prefix(['-', '+']) {
        (Marker::Bullet, after)
    } else if let Some(after) = rest.strip_prefix(['—', '–']) {
        (Marker::Dialogue, after)
    } else {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 || digits > 9 {
            return None;
        }
        (Marker::Number, rest[digits..].strip_prefix(['.', ')'])?)
    };
    after_marker(after).then(|| Line::Item {
        depth,
        checked: false,
        marker,
        text: after.trim(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_every_kind_of_line() {
        assert_eq!(classify("   "), Line::Blank);
        assert_eq!(
            classify("** Titre "),
            Line::Heading {
                level: 2,
                task: Task::default(),
                tags: "",
                text: "Titre"
            }
        );
        assert_eq!(
            classify("  - [X] fait"),
            Line::Item {
                depth: 1,
                checked: true,
                marker: Marker::Check,
                text: "fait"
            }
        );
        assert_eq!(
            classify("    - puce"),
            Line::Item {
                depth: 2,
                checked: false,
                marker: Marker::Bullet,
                text: "puce"
            }
        );
        assert_eq!(
            classify("12. douzième"),
            Line::Item {
                depth: 0,
                checked: false,
                marker: Marker::Number,
                text: "douzième"
            }
        );
        assert!(matches!(
            classify("  1)"),
            Line::Item {
                marker: Marker::Number,
                text: "",
                ..
            }
        ));
        assert!(matches!(
            classify("- [y] crochets"),
            Line::Item {
                marker: Marker::Bullet,
                text: "[y] crochets",
                ..
            }
        ));
        assert_eq!(
            classify("  – Bonjour !"),
            Line::Item {
                depth: 1,
                checked: false,
                marker: Marker::Dialogue,
                text: "Bonjour !"
            }
        );
        for text in [
            "-moins",
            "—collé",
            "3.14",
            "+1",
            "1.5 kg",
            "---",
            "1234567890. long",
        ] {
            assert!(!matches!(classify(text), Line::Item { .. }), "{text}");
        }
        assert_eq!(
            classify("@title Mon document"),
            Line::Directive {
                name: "title",
                value: "Mon document"
            }
        );
        assert_eq!(
            classify("@api.url https://exemple.fr"),
            Line::Directive {
                name: "api.url",
                value: "https://exemple.fr"
            }
        );
        for text in ["@api.", "@.url x", "@a.b.c x", "@a b.c"] {
            let line = classify(text);
            assert!(
                matches!(line, Line::Text(_)) || matches!(line, Line::Directive { name: "a", .. }),
                "{text}"
            );
        }
        assert_eq!(classify("\\* pas un titre"), Line::Text("* pas un titre"));
        assert!(matches!(
            classify("- [-] en partie"),
            Line::Item { checked: false, .. }
        ));
    }

    #[test]
    fn a_heading_carries_its_state_priority_and_cookie() {
        let full = Task {
            state: Some(TodoState::Todo),
            priority: Some(Priority::A),
            percent: true,
        };
        assert_eq!(task("TODO [#A] Écrire [%]"), (full, "Écrire"));
        assert_eq!(
            task("DONE"),
            (
                Task {
                    state: Some(TodoState::Done),
                    ..Task::default()
                },
                ""
            )
        );
        assert_eq!(
            task("[#C] seul [/]"),
            (
                Task {
                    priority: Some(Priority::C),
                    ..Task::default()
                },
                "seul"
            )
        );
        // Presque : du texte.
        for text in ["TODOS", "todo x", "[#D] x", "[#A]x", "x[%]", "x \\[%]"] {
            assert_eq!(task(text), (Task::default(), text), "{text}");
        }
        // Échappé : le mot-clé est du texte.
        assert_eq!(task("\\TODO x"), (Task::default(), "TODO x"));
    }

    #[test]
    fn a_heading_ends_with_its_tags() {
        let Line::Heading {
            task, tags, text, ..
        } = classify("* TODO Écrire [%] :projet:été_2026:")
        else {
            panic!()
        };
        assert_eq!((tags, text), ("projet:été_2026", "Écrire"));
        assert!(task.percent && task.state.is_some());
        assert_eq!(tag_names(tags).collect::<Vec<_>>(), ["projet", "été_2026"]);
        assert_eq!(split_tags(":seul:"), ("seul", ""));
        // Presque : du texte.
        for text in [
            "x:a:", "x :a", "x ::", "x :a::b:", "x :a  b:", "x : a:", "x \\:a:", "x :a-b:",
        ] {
            assert_eq!(split_tags(text), ("", text), "{text}");
        }
        assert!(is_tag("@maison") && is_tag("#1") && is_tag("bon à savoir"));
        assert!(!is_tag("") && !is_tag(" a") && !is_tag("a ") && !is_tag("a  b"));
        // Des espaces dans une étiquette ; le groupe commence au premier
        // ` :` qui en donne un valide.
        assert_eq!(
            split_tags("Réunion :bon à savoir:x:"),
            ("bon à savoir:x", "Réunion")
        );
        assert_eq!(split_tags("a :b: :c:"), ("c", "a :b:"));
        assert_eq!(
            split_tags("Note : point :important:"),
            ("important", "Note : point")
        );
    }

    #[test]
    fn a_planning_line_holds_the_dates_of_a_heading() {
        let Line::Planning(p) =
            classify("  DEADLINE: <2026-12-11 Fri -3d> SCHEDULED: <2026-12-08 Tue>")
        else {
            panic!()
        };
        assert_eq!(p.scheduled.unwrap().date.day, 8);
        assert_eq!(p.deadline.unwrap().warning.unwrap().value, 3);
        assert!(p.closed.is_none());
        assert!(matches!(
            classify("CLOSED: [2026-12-07 Mon 18:00]"),
            Line::Planning(_)
        ));
        for text in [
            "SCHEDULED: <2026-12-08 Tue> et puis",
            "SCHEDULED: <2026-12-08 Tue> SCHEDULED: <2026-12-09 Wed>",
            "SCHEDULED:",
            "SCHEDULED: demain",
            "SCHEDULED:<2026-12-08 Tue>DEADLINE: <2026-12-09 Wed>",
        ] {
            assert!(matches!(classify(text), Line::Text(_)), "{text}");
        }
    }

    #[test]
    fn near_misses_are_plain_text() {
        assert_eq!(classify("*gras*"), Line::Text("*gras*"));
        // Pas une case : une puce, crochets compris.
        for (line, text) in [("- [?] non", "[?] non"), ("- [x]collé", "[x]collé")] {
            assert!(matches!(
                classify(line),
                Line::Item { marker: Marker::Bullet, text: t, .. } if t == text
            ));
        }
        assert_eq!(classify("-tiret"), Line::Text("-tiret"));
        assert_eq!(classify("# titre ?"), Line::Text("# titre ?"));
        assert_eq!(classify("nom@exemple.fr"), Line::Text("nom@exemple.fr"));
        assert_eq!(classify("@ seul"), Line::Text("@ seul"));
    }
}
