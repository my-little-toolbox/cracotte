//! Liens et dates dans le texte d'un bloc. Dans le fichier, la syntaxe de
//! Markdown pour un lien, `[texte](cible)`, et celle d'Org pour une date,
//! `<2026-12-08 Tue>` ou `[2026-12-08 Tue]` ; dans le document, un texte
//! sans balisage, des `Link` et des `Stamp` (positions en caractères).
//!
//! Échappements du fichier : `\\` et `\[` partout, `\]` dans le texte d'un
//! lien, `\)` dans sa cible, `\:` devant des étiquettes écrites à la fin
//! du texte d'un titre (`parse::serialize`), `\<` devant un texte qui se
//! lirait comme une date, `\(` juste après une date inactive. Une autre
//! suite `\x` reste telle quelle.

use crate::date::Timestamp;
use crate::document::{Link, Span, Stamp};

/// Texte du fichier → texte sans balisage, liens et dates.
pub fn parse(raw: &str) -> (String, Vec<Link>, Vec<Stamp>) {
    let chars: Vec<char> = raw.chars().collect();
    // Position en octets de chaque caractère (et de la fin).
    let bytes: Vec<usize> = raw
        .char_indices()
        .map(|(i, _)| i)
        .chain([raw.len()])
        .collect();
    let mut text = String::new();
    let mut count = 0;
    let mut links = Vec::new();
    let mut stamps = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        // Une date, à la place d'un lien qui n'en est pas un.
        let stamp = || {
            let (time, len) = Timestamp::parse(&raw[bytes[i]..])?;
            Some((time, i + raw[bytes[i]..bytes[i] + len].chars().count()))
        };
        match chars[i] {
            '\\' if i + 1 < chars.len() && is_escapable(chars[i + 1]) => {
                text.push(chars[i + 1]);
                count += 1;
                i += 2;
            }
            '[' | '<' => {
                if let Some((label, target, next)) =
                    (chars[i] == '[').then(|| link(&chars, i)).flatten()
                {
                    let start = count;
                    count += label.chars().count();
                    text.push_str(&label);
                    links.push(Link {
                        start,
                        end: count,
                        target,
                    });
                    i = next;
                } else if let Some((time, next)) = stamp() {
                    let shown = time.display();
                    let start = count;
                    count += shown.chars().count();
                    text.push_str(&shown);
                    stamps.push(Stamp {
                        start,
                        end: count,
                        time,
                    });
                    i = next;
                } else {
                    text.push(chars[i]);
                    count += 1;
                    i += 1;
                }
            }
            c => {
                text.push(c);
                count += 1;
                i += 1;
            }
        }
    }
    (text, links, stamps)
}

fn is_escapable(c: char) -> bool {
    matches!(c, '\\' | '[' | ']' | '(' | ')' | ':' | '<')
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

/// Texte, liens et dates → texte du fichier.
pub fn write(text: &str, links: &[Link], stamps: &[Stamp]) -> String {
    let stamps = written_stamps(text, stamps);
    let links: Vec<&Link> = normalized(text, links)
        .into_iter()
        .filter(|l| stamps.iter().all(|s| s.end <= l.start || s.start >= l.end))
        .collect();
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut next = links.iter().peekable();
    let mut next_stamp = stamps.iter().peekable();
    let mut current: Option<&Link> = None;
    // Fin de la date en cours (ses caractères ne s'écrivent pas un à un),
    // et fin de la dernière date inactive.
    let mut skip_until = 0;
    let mut after_inactive = None;
    for (index, &c) in chars.iter().enumerate() {
        if let Some(stamp) = next_stamp.next_if(|s| s.start == index) {
            out.push_str(&stamp.time.write());
            skip_until = stamp.end;
            after_inactive = (!stamp.time.active).then_some(stamp.end);
        }
        if index < skip_until {
            continue;
        }
        if current.is_none()
            && let Some(link) = next.next_if(|l| l.start == index)
        {
            out.push('[');
            current = Some(link);
        }
        match c {
            '\\' | '[' => out.push('\\'),
            ']' if current.is_some() => out.push('\\'),
            // `[2026-12-08 Tue](x)` se lirait comme un lien.
            '(' if after_inactive == Some(index) => out.push('\\'),
            '<' if Timestamp::parse(&chars[index..].iter().collect::<String>()).is_some() => {
                out.push('\\')
            }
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
        let (text, links, _) = parse(r"Voir [la doc](doc://index) et \[pas un lien] ou [x]");
        assert_eq!(text, "Voir la doc et [pas un lien] ou [x]");
        assert_eq!(links, vec![link(5, 11, "doc://index")]);
        let (text, links, _) = parse(r"[a \] b](file:///tmp/a\)b) [vide]() [](x)");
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
        let raw = write(text, &links, &[]);
        assert_eq!(parse(&raw), (text.to_owned(), links, Vec::new()));
    }

    #[test]
    fn dates_are_read_shown_in_french_and_written_back() {
        let raw = "Rendez-vous <2026-12-08 Tue 10:00> puis [2026-12-09 Wed]\\(note) et \\<2026-12-10 Thu>";
        let (text, links, stamps) = parse(raw);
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
        assert_eq!(write(&text, &links, &stamps), raw);
        // Une date au milieu d'un lien : le lien n'est pas écrit.
        let link = vec![link(0, 20, "doc://index")];
        let raw = write(&text, &link, &stamps);
        assert!(raw.starts_with("Rendez-vous <2026"), "{raw}");
        // Lien et date côte à côte.
        let (text, links, stamps) = parse("[voir](doc://x) <2026-12-08 Tue>--<2026-12-09 Wed>");
        assert_eq!(text, "voir mar. 8 déc. 2026 → mer. 9 déc. 2026");
        assert_eq!((links.len(), stamps.len()), (1, 1));
        assert_eq!(
            write(&text, &links, &stamps),
            "[voir](doc://x) <2026-12-08 Tue>--<2026-12-09 Wed>"
        );
    }

    #[test]
    fn editing_a_date_turns_it_into_plain_text() {
        let (text, _, mut stamps) = parse("le <2026-12-08 Tue> ici");
        let typed = text.replace("8 déc.", "9 déc.");
        adjust(&text, &typed, &mut stamps);
        keep_stamps(&typed, &mut stamps);
        assert!(stamps.is_empty());
        // Écrire avant ou après la date la décale sans la défaire.
        let (mut text, _, mut stamps) = parse("le <2026-12-08 Tue> ici");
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
}
