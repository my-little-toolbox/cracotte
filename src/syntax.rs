//! Reconnaissance d'une ligne du format d'enregistrement (voir
//! `docs/format.md`). `serialize` échappe toute ligne de texte que ceci
//! prendrait pour autre chose.

use crate::document::{Priority, Task, TodoState};

/// Nature d'une ligne. Les positions sont des indices d'octets dans la ligne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line<'a> {
    Blank,
    /// `** TODO [#A] Titre [%]` : `text` sans les étoiles, l'état, la
    /// priorité ni le marqueur d'avancement (voir `task`).
    Heading {
        level: usize,
        task: Task,
        text: &'a str,
    },
    /// `  - [x] texte` (`[-]`, case en partie faite, se lit comme `[ ]`) :
    /// `marker` est la position du `[`.
    Item {
        depth: usize,
        checked: bool,
        marker: usize,
        text: &'a str,
    },
    /// `@nom valeur`.
    Directive {
        name: &'a str,
        value: &'a str,
    },
    /// Texte ordinaire ; `\` en tête est retiré (pour commencer une ligne de
    /// texte par `*`, `- [`, `@` ou `\`).
    Text(&'a str),
}

/// Largeur d'un niveau d'imbrication des listes.
pub const INDENT: usize = 2;

pub fn classify(line: &str) -> Line<'_> {
    let line = line.trim_end_matches(['\r', '\n']);
    if line.trim().is_empty() {
        return Line::Blank;
    }
    if let Some(rest) = line.strip_prefix('\\') {
        return Line::Text(rest);
    }
    if let Some(heading) = heading(line) {
        return heading;
    }
    if let Some(item) = item(line) {
        return item;
    }
    if let Some(rest) = line.strip_prefix('@') {
        let (name, value) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        if !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
        {
            return Line::Directive {
                name,
                value: value.trim(),
            };
        }
    }
    Line::Text(line)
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
    let (task, text) = task(rest.trim());
    Some(Line::Heading { level, task, text })
}

/// Marqueur d'avancement en pourcentage, en fin de titre.
pub const PERCENT_COOKIE: &str = "[%]";
/// Marqueur d'avancement en fraction : la valeur par défaut, lue mais
/// jamais écrite.
const FRACTION_COOKIE: &str = "[/]";

/// Mot-clé d'état en tête de `text` (suivi d'une espace ou de rien), et ce
/// qui le suit.
pub fn keyword(text: &str) -> Option<(TodoState, &str)> {
    let (word, rest) = text.split_once(' ').unwrap_or((text, ""));
    TodoState::from_keyword(word).map(|state| (state, rest))
}

/// Texte d'un titre → état, priorité, marqueur d'avancement, et le texte
/// qui reste (avec ses liens, encore à lire). `\TODO` en tête : le mot est
/// du texte (l'enregistrement ajoute ce `\` de lui-même). Une priorité ou
/// un marqueur écrits dans le texte ont leur `[` échappé (`inline::write`) :
/// ils ne se relisent pas comme tels.
pub fn task(text: &str) -> (Task, &str) {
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
    let rest = line[indent..].strip_prefix("- [")?;
    let mut chars = rest.chars();
    let checked = match chars.next()? {
        ' ' | '-' => false,
        'x' | 'X' => true,
        _ => return None,
    };
    let after = chars.as_str().strip_prefix(']')?;
    if !(after.is_empty() || after.starts_with(' ')) {
        return None;
    }
    Some(Line::Item {
        depth: indent / INDENT,
        checked,
        marker: indent + 2,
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
                text: "Titre"
            }
        );
        assert_eq!(
            classify("  - [X] fait"),
            Line::Item {
                depth: 1,
                checked: true,
                marker: 4,
                text: "fait"
            }
        );
        assert_eq!(
            classify("@title Mon document"),
            Line::Directive {
                name: "title",
                value: "Mon document"
            }
        );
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
    fn near_misses_are_plain_text() {
        assert_eq!(classify("*gras*"), Line::Text("*gras*"));
        assert_eq!(classify("- [?] non"), Line::Text("- [?] non"));
        assert_eq!(classify("- [x]collé"), Line::Text("- [x]collé"));
        assert_eq!(classify("# titre ?"), Line::Text("# titre ?"));
        assert_eq!(classify("nom@exemple.fr"), Line::Text("nom@exemple.fr"));
        assert_eq!(classify("@ seul"), Line::Text("@ seul"));
    }
}
