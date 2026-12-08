//! Agenda, à la manière de celui d'Org (`C-c a`) : ce qui tombe chaque jour
//! dans plusieurs documents (rendez-vous, dates prévues, échéances), et des
//! listes de titres tirées de ces documents (tâches à faire, titres qui
//! portent des étiquettes, recherche de mots).
//!
//! Tout est calculé ici, sans affichage : l'application dessine le résultat
//! dans le buffer du bas.
//!
//! Règles, comme dans Org :
//!
//! - une date **active** du texte est un rendez-vous, montré le jour où elle
//!   tombe (et chaque jour d'une plage, et à chaque répétition) ; une date
//!   inactive n'y figure pas ;
//! - la **date prévue** d'un titre se montre son jour ; une tâche À FAIRE
//!   dont la date prévue est passée revient chaque jour à aujourd'hui
//!   (« prévu depuis 3 j ») ;
//! - l'**échéance** se montre son jour, et aujourd'hui dès qu'elle approche
//!   (14 jours avant, ou selon son alerte `-3d`) ; dépassée, elle revient
//!   chaque jour à aujourd'hui (« en retard de 2 j »), sauf l'échéance
//!   répétée d'un titre sans état, qui passe à sa prochaine occurrence ;
//! - une tâche FAITE n'a plus ni date prévue ni échéance dans l'agenda ; ses
//!   rendez-vous restent.

use crate::date::{Date, Time};
use crate::document::{Document, Kind, Priority, TodoState};

/// Ce qui place une entrée dans un jour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// Date active du texte ; jour `day` d'une plage de `of` jours (1 sur 1
    /// pour une date d'un seul jour).
    Appointment { day: u32, of: u32 },
    /// Date prévue ; `late` : jours qu'elle a passés (tâche reportée à
    /// aujourd'hui), 0 le jour même.
    Scheduled { late: i64 },
    /// Échéance ; `days` : jours qui restent (négatif : dépassée), 0 le jour
    /// même.
    Deadline { days: i64 },
}

/// Une ligne d'un jour de l'agenda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Document (indice dans ceux donnés à `days`).
    pub source: usize,
    /// Bloc qui porte la date (le titre, pour une date prévue ou une
    /// échéance).
    pub block: usize,
    /// Titre de l'entrée : le bloc lui-même, ou le titre au-dessus de lui.
    pub heading: Option<usize>,
    pub when: When,
    pub time: Option<Time>,
    pub end_time: Option<Time>,
}

/// Un jour de l'agenda et ses entrées, dans l'ordre où les montrer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Day {
    pub date: Date,
    pub entries: Vec<Entry>,
}

/// Un titre trouvé (liste des tâches, étiquettes, recherche).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub source: usize,
    pub block: usize,
}

impl When {
    /// Ordre des entrées sans heure : échéances du jour ou dépassées, dates
    /// prévues reportées, puis du jour, rendez-vous, échéances qui
    /// approchent.
    fn rank(self) -> u8 {
        match self {
            When::Deadline { days } if days <= 0 => 0,
            When::Scheduled { late } if late > 0 => 1,
            When::Scheduled { .. } => 2,
            When::Appointment { .. } => 3,
            When::Deadline { .. } => 4,
        }
    }
}

fn priority_rank(priority: Option<Priority>) -> u8 {
    match priority {
        Some(Priority::A) => 0,
        Some(Priority::B) => 1,
        None => 2,
        Some(Priority::C) => 3,
    }
}

/// Les jours `start`, `start + 1`… (`count` jours) ; `today` reçoit les
/// tâches reportées et les échéances qui approchent.
pub fn days(docs: &[&Document], start: Date, count: usize, today: Date) -> Vec<Day> {
    (0..count as i64)
        .map(|n| {
            let date = start.add_days(n);
            let mut entries: Vec<Entry> = docs
                .iter()
                .enumerate()
                .flat_map(|(source, doc)| day_entries(doc, source, date, today))
                .collect();
            entries.sort_by_key(|e| {
                let doc = docs[e.source];
                let priority = e.heading.and_then(|h| doc.blocks[h].task.priority);
                (
                    e.time.is_none(),
                    e.time,
                    e.when.rank(),
                    priority_rank(priority),
                    e.source,
                    e.block,
                )
            });
            Day { date, entries }
        })
        .collect()
}

/// Entrées du document `doc` le jour `date`.
fn day_entries(doc: &Document, source: usize, date: Date, today: Date) -> Vec<Entry> {
    let mut out = Vec::new();
    for (index, block) in doc.blocks.iter().enumerate() {
        if !block.kind.is_text() {
            continue;
        }
        let heading = doc.entry_heading(index);
        let entry = |when, time: Option<Time>, end_time| Entry {
            source,
            block: index,
            heading,
            when,
            time,
            end_time,
        };
        for stamp in block.stamps.iter().map(|s| s.time).filter(|t| t.active) {
            if let Some((day, of)) = stamp.occurs_on(date) {
                // L'heure, le premier jour seulement.
                let (time, end) = if day == 1 {
                    (stamp.time, stamp.end_time)
                } else {
                    (None, None)
                };
                out.push(entry(When::Appointment { day, of }, time, end));
            }
        }
        if !matches!(block.kind, Kind::Heading(_)) {
            continue;
        }
        let state = block.task.state;
        if state == Some(TodoState::Done) {
            continue;
        }
        let todo = state == Some(TodoState::Todo);
        if let Some(scheduled) = block.planning.scheduled {
            let late = today.days() - scheduled.date.days();
            if date == today && todo && late > 0 {
                out.push(entry(When::Scheduled { late }, None, None));
            } else if scheduled.occurs_on(date).is_some_and(|(day, _)| day == 1) {
                out.push(entry(
                    When::Scheduled { late: 0 },
                    scheduled.time,
                    scheduled.end_time,
                ));
            }
        }
        if let Some(deadline) = block.planning.deadline {
            let overdue = deadline.overdue(today, todo);
            let due = if date != today {
                deadline
                    .occurs_on(date)
                    .filter(|&(day, _)| day == 1 && !(overdue && date > today))
                    .map(|_| 0)
            } else {
                deadline.due_in(today, todo)
            };
            if let Some(days) = due {
                let (time, end) = if days == 0 {
                    (deadline.time, deadline.end_time)
                } else {
                    (None, None)
                };
                out.push(entry(When::Deadline { days }, time, end));
            }
        }
    }
    out
}

impl Day {
    /// Entrées à l'heure qui commencent dans les `minutes` à venir à partir
    /// de `now` (rappels, comme `appt` d'Emacs) : rendez-vous, dates
    /// prévues et échéances du jour avec une heure.
    pub fn upcoming(&self, now: Time, minutes: u32) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |e| {
            let on_time = matches!(
                e.when,
                When::Appointment { day: 1, .. }
                    | When::Scheduled { late: 0 }
                    | When::Deadline { days: 0 }
            );
            e.time.is_some_and(|t| {
                on_time && t.minutes() >= now.minutes() && t.minutes() <= now.minutes() + minutes
            })
        })
    }

    /// Ce qui fait l'objet d'un rappel dans ce jour (aujourd'hui) à
    /// l'heure `now` : échéances dépassées, du jour ou qui approchent,
    /// dates prévues en retard, et tout ce qui a une heure encore à venir.
    pub fn to_recall(&self, now: Time) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |e| {
            matches!(
                e.when,
                When::Deadline { .. } | When::Scheduled { late: 1.. }
            ) || e.time.is_some_and(|t| t >= now)
        })
    }

    /// Échéances du jour et dépassées, dans ce jour (aujourd'hui).
    pub fn deadlines(&self) -> (usize, usize) {
        let count = |keep: fn(i64) -> bool| {
            self.entries
                .iter()
                .filter(|e| matches!(e.when, When::Deadline { days } if keep(days)))
                .count()
        };
        (count(|d| d == 0), count(|d| d < 0))
    }
}

/// Titres À FAIRE de tous les documents, par priorité puis dans l'ordre des
/// documents (Org : `C-c a t`).
pub fn todos(docs: &[&Document]) -> Vec<Found> {
    let mut found = headings(docs, |doc, index| {
        doc.blocks[index].task.state == Some(TodoState::Todo)
    });
    found.sort_by_key(|f| priority_rank(docs[f.source].blocks[f.block].task.priority));
    found
}

/// Titres dont les étiquettes (héritées comprises) répondent à `wanted`
/// (Org : `C-c a m`).
pub fn tagged(docs: &[&Document], wanted: &TagMatch) -> Vec<Found> {
    headings(docs, |doc, index| wanted.matches(&doc.tags(index)))
}

/// Titres dont l'entrée (le titre, ses étiquettes et son texte jusqu'au
/// titre suivant) contient tous les mots de `query`, sans tenir compte des
/// majuscules ni des accents (Org : `C-c a s`).
pub fn search(docs: &[&Document], query: &str) -> Vec<Found> {
    let words: Vec<String> = query.split_whitespace().map(normalize).collect();
    if words.is_empty() {
        return Vec::new();
    }
    headings(docs, |doc, index| {
        let end = crate::fold::body_end(doc, index);
        let mut text = doc.tags(index).join(" ");
        for block in &doc.blocks[index..end] {
            text.push(' ');
            text.push_str(&block.text);
        }
        let text = normalize(&text);
        words.iter().all(|w| text.contains(w.as_str()))
    })
}

/// Titres de tous les documents qui répondent à `keep`, dans l'ordre.
fn headings(docs: &[&Document], keep: impl Fn(&Document, usize) -> bool) -> Vec<Found> {
    docs.iter()
        .enumerate()
        .flat_map(|(source, doc)| {
            let keep = &keep;
            (0..doc.blocks.len())
                .filter(move |&i| matches!(doc.blocks[i].kind, Kind::Heading(_)) && keep(doc, i))
                .map(move |block| Found { source, block })
        })
        .collect()
}

/// Minuscules sans accents, pour comparer.
fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'à' | 'â' | 'ä' => out.push('a'),
            'î' | 'ï' => out.push('i'),
            'ô' | 'ö' => out.push('o'),
            'ù' | 'û' | 'ü' => out.push('u'),
            'ç' => out.push('c'),
            'œ' => out.push_str("oe"),
            'æ' => out.push_str("ae"),
            c => out.push(c),
        }
    }
    out
}

/// Recherche par étiquettes, comme celle d'Org : `projet` (les titres qui
/// la portent), `projet+urgent` (les deux), `projet-maison` (l'une sans
/// l'autre), `-maison` (sans elle), `projet|perso` (l'une ou l'autre ; `|`
/// lie moins que `+` et `-`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagMatch {
    /// L'une de ces conditions ; chacune : (voulue, étiquette), toutes
    /// vraies.
    alternatives: Vec<Vec<(bool, String)>>,
}

impl TagMatch {
    /// `Err` : le morceau qui n'est pas une étiquette.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut alternatives = Vec::new();
        for alternative in text.split('|') {
            let mut terms = Vec::new();
            let mut wanted = true;
            let mut name = String::new();
            let mut push = |wanted: bool, name: &mut String| -> Result<(), String> {
                let tag = name.split_whitespace().collect::<Vec<_>>().join(" ");
                name.clear();
                if !crate::syntax::is_tag(&tag) {
                    return Err(tag);
                }
                terms.push((wanted, tag));
                Ok(())
            };
            let mut started = false;
            for c in alternative.chars() {
                if c == '+' || c == '-' {
                    if started || !name.trim().is_empty() {
                        push(wanted, &mut name)?;
                    }
                    wanted = c == '+';
                    started = true;
                } else {
                    name.push(c);
                }
            }
            push(wanted, &mut name)?;
            alternatives.push(terms);
        }
        Ok(Self { alternatives })
    }

    pub fn matches(&self, tags: &[String]) -> bool {
        self.alternatives.iter().any(|terms| {
            terms
                .iter()
                .all(|(wanted, tag)| tags.contains(tag) == *wanted)
        })
    }

    /// En mots : `projet et urgent, sans maison ; ou perso`.
    pub fn describe(&self) -> String {
        self.alternatives
            .iter()
            .map(|terms| {
                let mut with = Vec::new();
                let mut without = Vec::new();
                for (wanted, tag) in terms {
                    if *wanted { &mut with } else { &mut without }.push(tag.as_str());
                }
                let mut out = with.join(" et ");
                if !without.is_empty() {
                    if !out.is_empty() {
                        out.push_str(", ");
                    }
                    out.push_str("sans ");
                    out.push_str(&without.join(" ni "));
                }
                out
            })
            .collect::<Vec<_>>()
            .join(" ; ou ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    #[test]
    fn folding_keeps_both_letters_of_ligatures() {
        assert_eq!(normalize("Cœur Été"), "coeur ete");
        assert_eq!(normalize("Cæsar"), "caesar");
    }

    /// Lundi 7 décembre 2026.
    const TODAY: Date = Date {
        year: 2026,
        month: 12,
        day: 7,
    };

    const DOC: &str = "\
* Projet :projet:
** TODO [#B] Rapport
DEADLINE: <2026-12-10 Thu -5d> SCHEDULED: <2026-12-03 Thu>
** TODO [#A] Appel
SCHEDULED: <2026-12-07 Mon 14:00>
** DONE Fini
DEADLINE: <2026-12-01 Tue>
** Réunion
Le <2026-12-07 Mon 09:30-10:00> et [2026-12-07 Mon] (inactive).
* Perso :maison:
** TODO Facture
DEADLINE: <2026-12-04 Fri>
** Anniversaire
DEADLINE: <2020-12-20 Sun +1y>
** Vacances
<2026-12-08 Tue>--<2026-12-10 Thu>
** Lointain
DEADLINE: <2027-03-01 Mon>
";

    fn text(doc: &Document, entry: &Entry) -> String {
        doc.blocks[entry.heading.unwrap()].text.clone()
    }

    #[test]
    fn a_past_deadline_without_state_is_late_too() {
        let doc = parse(
            "* Dossier\nDEADLINE: <2026-12-05 Sat>\n* DONE Rendu\nDEADLINE: <2026-12-05 Sat>\n",
        );
        let days = days(&[&doc], TODAY, 1, TODAY);
        let shown: Vec<(String, When)> = days[0]
            .entries
            .iter()
            .map(|e| (text(&doc, e), e.when))
            .collect();
        assert_eq!(shown, [("Dossier".into(), When::Deadline { days: -2 })]);
    }

    #[test]
    fn today_gathers_appointments_plans_and_warnings() {
        let doc = parse(DOC);
        let days = days(&[&doc], TODAY, 1, TODAY);
        let shown: Vec<(String, When)> = days[0]
            .entries
            .iter()
            .map(|e| (text(&doc, e), e.when))
            .collect();
        assert_eq!(
            shown,
            [
                // Avec l'heure d'abord.
                ("Réunion".into(), When::Appointment { day: 1, of: 1 }),
                ("Appel".into(), When::Scheduled { late: 0 }),
                // Puis l'échéance dépassée, la date prévue reportée, les
                // échéances qui approchent.
                ("Facture".into(), When::Deadline { days: -3 }),
                ("Rapport".into(), When::Scheduled { late: 4 }),
                ("Rapport".into(), When::Deadline { days: 3 }),
                // Sans état : la répétition de cette année, 13 jours avant.
                ("Anniversaire".into(), When::Deadline { days: 13 }),
            ]
        );
        assert_eq!(
            days[0].entries[0].time,
            Some(Time {
                hour: 9,
                minute: 30
            })
        );
    }

    #[test]
    fn reminders_pick_the_next_timed_entries() {
        let doc = parse(DOC);
        let today = &days(&[&doc], TODAY, 1, TODAY)[0];
        let at = |h, m| Time::new(h, m).unwrap();
        let names = |now: Time, minutes| -> Vec<String> {
            today
                .upcoming(now, minutes)
                .map(|e| text(&doc, e))
                .collect()
        };
        assert_eq!(names(at(9, 20), 10), ["Réunion"]);
        assert_eq!(names(at(9, 30), 10), ["Réunion"]);
        assert!(names(at(9, 31), 10).is_empty());
        assert_eq!(names(at(13, 55), 10), ["Appel"]);
        assert!(names(at(13, 55), 0).is_empty());
        assert_eq!(today.deadlines(), (0, 1));
        let recall = |now| -> Vec<String> { today.to_recall(now).map(|e| text(&doc, e)).collect() };
        assert_eq!(
            recall(at(12, 0)),
            ["Appel", "Facture", "Rapport", "Rapport", "Anniversaire"]
        );
        assert_eq!(recall(at(9, 0))[0], "Réunion");
    }

    #[test]
    fn other_days_show_only_what_falls_on_them() {
        let doc = parse(DOC);
        let week = days(&[&doc], TODAY, 7, TODAY);
        let on = |n: usize| -> Vec<(String, When)> {
            week[n]
                .entries
                .iter()
                .map(|e| (text(&doc, e), e.when))
                .collect()
        };
        assert_eq!(
            on(1),
            [("Vacances".into(), When::Appointment { day: 1, of: 3 })]
        );
        assert_eq!(
            on(3),
            [
                ("Rapport".into(), When::Deadline { days: 0 }),
                ("Vacances".into(), When::Appointment { day: 3, of: 3 }),
            ]
        );
        assert!(on(5).is_empty());
        // Les jours passés montrent leurs dates, sans report.
        let past = days(&[&doc], Date::new(2026, 12, 4).unwrap(), 1, TODAY);
        assert_eq!(
            past[0].entries.iter().map(|e| e.when).collect::<Vec<_>>(),
            [When::Deadline { days: 0 }]
        );
    }

    #[test]
    fn lists_of_headings() {
        let doc = parse(DOC);
        let other = parse("* TODO Ailleurs :maison:urgent:\ntexte du devis\n");
        let docs = [&doc, &other];
        let names = |found: Vec<Found>| -> Vec<String> {
            found
                .iter()
                .map(|f| docs[f.source].blocks[f.block].text.clone())
                .collect()
        };
        assert_eq!(
            names(todos(&docs)),
            ["Appel", "Rapport", "Facture", "Ailleurs"]
        );
        let m = TagMatch::parse("maison-urgent").unwrap();
        assert_eq!(
            names(tagged(&docs, &m)),
            ["Perso", "Facture", "Anniversaire", "Vacances", "Lointain"]
        );
        let m = TagMatch::parse("projet+maison|urgent").unwrap();
        assert_eq!(names(tagged(&docs, &m)), ["Ailleurs"]);
        assert_eq!(names(search(&docs, "DEVIS")), ["Ailleurs"]);
        assert_eq!(names(search(&docs, "reunion inactive")), ["Réunion"]);
        assert!(search(&docs, " ").is_empty());
    }

    #[test]
    fn tag_matches_are_read_and_described() {
        let m = TagMatch::parse(" projet + bon à  savoir -maison | perso").unwrap();
        assert_eq!(
            m.describe(),
            "projet et bon à savoir, sans maison ; ou perso"
        );
        let tags = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(m.matches(&tags(&["projet", "bon à savoir"])));
        assert!(!m.matches(&tags(&["projet", "bon à savoir", "maison"])));
        assert!(m.matches(&tags(&["perso"])));
        let without = TagMatch::parse("-maison").unwrap();
        assert!(without.matches(&[]));
        assert_eq!(without.describe(), "sans maison");
        assert_eq!(TagMatch::parse("projet+"), Err(String::new()));
        assert_eq!(TagMatch::parse("a:b"), Err("a:b".into()));
    }
}
