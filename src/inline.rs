//! Liens dans le texte d'un bloc. Dans le fichier, la syntaxe de Markdown :
//! `[texte](cible)` ; dans le document, un texte sans balisage et des
//! `Link` (positions en caractères).
//!
//! Échappements du fichier : `\\` et `\[` partout, `\]` dans le texte d'un
//! lien, `\)` dans sa cible, `\:` devant des étiquettes écrites à la fin
//! du texte d'un titre (`parse::serialize`). Une autre suite `\x` reste
//! telle quelle.

use crate::document::Link;

/// Texte du fichier → texte sans balisage et liens.
pub fn parse(raw: &str) -> (String, Vec<Link>) {
    let chars: Vec<char> = raw.chars().collect();
    let mut text = String::new();
    let mut count = 0;
    let mut links = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' if i + 1 < chars.len() && is_escapable(chars[i + 1]) => {
                text.push(chars[i + 1]);
                count += 1;
                i += 2;
            }
            '[' => match link(&chars, i) {
                Some((label, target, next)) => {
                    let start = count;
                    count += label.chars().count();
                    text.push_str(&label);
                    links.push(Link {
                        start,
                        end: count,
                        target,
                    });
                    i = next;
                }
                None => {
                    text.push('[');
                    count += 1;
                    i += 1;
                }
            },
            c => {
                text.push(c);
                count += 1;
                i += 1;
            }
        }
    }
    (text, links)
}

fn is_escapable(c: char) -> bool {
    matches!(c, '\\' | '[' | ']' | '(' | ')' | ':')
}

/// `[texte](cible)` à partir de `chars[open]` : texte, cible, position après.
fn link(chars: &[char], open: usize) -> Option<(String, String, usize)> {
    let (label, close) = until(chars, open + 1, ']')?;
    if chars.get(close + 1) != Some(&'(') {
        return None;
    }
    let (target, end) = until(chars, close + 2, ')')?;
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
            // Pas de lien dans un lien.
            '[' if stop == ']' => return None,
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    None
}

/// Texte et liens → texte du fichier.
pub fn write(text: &str, links: &[Link]) -> String {
    let links = normalized(text, links);
    let mut out = String::with_capacity(text.len());
    let mut next = links.iter().peekable();
    let mut current: Option<&Link> = None;
    for (index, c) in text.chars().enumerate() {
        if current.is_none()
            && let Some(link) = next.next_if(|l| l.start == index)
        {
            out.push('[');
            current = Some(link);
        }
        match c {
            '\\' | '[' => out.push('\\'),
            ']' if current.is_some() => out.push('\\'),
            _ => {}
        }
        out.push(c);
        if let Some(link) = current.filter(|l| l.end == index + 1) {
            out.push_str("](");
            for t in link.target.chars() {
                if matches!(t, '\\' | ')') {
                    out.push('\\');
                }
                out.push(t);
            }
            out.push(')');
            current = None;
        }
    }
    out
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

/// Fait suivre les liens à une modification du texte (`old` → `new`), quelle
/// qu'elle soit : seule la partie qui diffère (entre le début et la fin
/// communs) a changé. Écrire au milieu d'un lien l'agrandit ; écrire juste
/// avant ou juste après ne l'étend pas. Un lien vidé disparaît, de même
/// qu'un lien coupé par un retour à la ligne est raccourci à sa première
/// ligne.
pub fn adjust(old: &str, new: &str, links: &mut Vec<Link>) {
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
        let start = if link.start < prefix || (link.start == prefix && old_end > prefix) {
            link.start
        } else if link.start >= old_end {
            shift(link.start)
        } else {
            new_end
        };
        let end = if link.end <= prefix {
            link.end
        } else if link.end >= old_end {
            shift(link.end)
        } else {
            prefix
        };
        link.start = start;
        link.end = end.max(start);
        if let Some(cut) = new[link.start..link.end].iter().position(|&c| c == '\n') {
            link.end = link.start + cut;
        }
    }
    links.retain(|l| l.start < l.end);
}

/// Pose `link` sur le texte : les liens qu'il recouvre disparaissent.
pub fn put(links: &mut Vec<Link>, link: Link) {
    links.retain(|l| l.end <= link.start || l.start >= link.end);
    let at = links.partition_point(|l| l.start < link.start);
    links.insert(at, link);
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
        let (text, links) = parse(r"Voir [la doc](doc://index) et \[pas un lien] ou [x]");
        assert_eq!(text, "Voir la doc et [pas un lien] ou [x]");
        assert_eq!(links, vec![link(5, 11, "doc://index")]);
        let (text, links) = parse(r"[a \] b](file:///tmp/a\)b) [vide]() [](x)");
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
        let raw = write(text, &links);
        assert_eq!(parse(&raw), (text.to_owned(), links));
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
}
