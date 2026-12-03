//! Reconnaissance d'une ligne du format d'enregistrement (voir
//! `docs/format.md`). `serialize` échappe toute ligne de texte que ceci
//! prendrait pour autre chose.

/// Nature d'une ligne. Les positions sont des indices d'octets dans la ligne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line<'a> {
    Blank,
    /// `** Titre` : `text` sans les étoiles.
    Heading {
        level: usize,
        text: &'a str,
    },
    /// `  - [x] texte` : `marker` est la position du `[`.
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
    Some(Line::Heading {
        level,
        text: rest.trim(),
    })
}

fn item(line: &str) -> Option<Line<'_>> {
    let indent = line.bytes().take_while(|&b| b == b' ').count();
    let rest = line[indent..].strip_prefix("- [")?;
    let mut chars = rest.chars();
    let checked = match chars.next()? {
        ' ' => false,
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
