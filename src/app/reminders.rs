//! Rappels de l'agenda, comme `appt` d'Emacs : un rendez-vous, une date
//! prévue ou une échéance d'aujourd'hui qui a une heure s'annonce
//! `reminder_minutes` avant (10 par défaut, 0 : jamais), dans la barre
//! d'état et par une notification du bureau (`notify-send`, s'il est
//! installé). Au démarrage, la barre d'état dit aussi combien d'échéances
//! tombent aujourd'hui ou sont dépassées, et l'agenda s'ouvre sur les
//! rappels du jour s'il y en a (`Tick::recall`).
//!
//! Les documents sont ceux de l'agenda (ouverts, puis fichiers de l'agenda),
//! relus à chaque vérification, toutes les 30 secondes.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use cracotte::Document;
use cracotte::date::{self, Date, Time};
use eframe::egui;

use super::agenda::AgendaFiles;
use super::buffers::Buffer;

/// Intervalle entre deux vérifications.
const PERIOD: Duration = Duration::from_secs(30);

/// Ce que donne une vérification.
#[derive(Default)]
pub struct Tick {
    /// Message pour la barre d'état.
    pub message: Option<String>,
    /// Première vérification, et il y a des rappels aujourd'hui : ouvrir
    /// l'agenda sur eux.
    pub recall: bool,
}

#[derive(Default)]
pub struct Reminders {
    next_check: Option<Instant>,
    files: AgendaFiles,
    /// Rappels déjà donnés : jour, heure et texte.
    given: HashSet<(Date, Time, String)>,
    /// Le bilan des échéances a été donné (au démarrage).
    announced: bool,
}

impl Reminders {
    /// À chaque image : vérifie, au plus toutes les 30 secondes, ce qui
    /// approche.
    pub fn tick(
        &mut self,
        ctx: &egui::Context,
        buffers: &[Buffer],
        files: &[PathBuf],
        minutes: u32,
    ) -> Tick {
        ctx.request_repaint_after(PERIOD);
        let now_instant = Instant::now();
        if self.next_check.is_some_and(|next| now_instant < next) {
            return Tick::default();
        }
        self.next_check = Some(now_instant + PERIOD);
        self.check(buffers, files, minutes, date::now())
    }

    /// Ce qui approche à l'instant `today`, `now`.
    fn check(
        &mut self,
        buffers: &[Buffer],
        files: &[PathBuf],
        minutes: u32,
        (today, now): (Date, Time),
    ) -> Tick {
        self.files.reload();
        self.files.sync(files, buffers);
        let sources = self.files.sources(buffers);
        let docs: Vec<&Document> = sources.iter().map(|s| s.doc).collect();
        let day = cracotte::agenda::days(&docs, today, 1, today).remove(0);

        let mut messages = Vec::new();
        let mut recall = false;
        if !std::mem::replace(&mut self.announced, true) {
            recall = day.to_recall(now).next().is_some();
            let (due, late) = day.deadlines();
            if due + late > 0 {
                messages.push(format!(
                    "Agenda : {} (Ctrl+R a).",
                    deadline_summary(due, late)
                ));
            }
        }
        if minutes > 0 {
            for entry in day.upcoming(now, minutes) {
                let Some(time) = entry.time else {
                    continue;
                };
                let doc = docs[entry.source];
                let index = entry.heading.unwrap_or(entry.block);
                let text = doc.blocks[index]
                    .text
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .to_owned();
                if !self.given.insert((today, time, text.clone())) {
                    continue;
                }
                let left = time.minutes() - now.minutes();
                let when = match left {
                    0 => "maintenant".to_owned(),
                    n => format!("dans {n} min"),
                };
                let line = format!("{time} {text} ({when})");
                notify(&line);
                messages.push(format!("Rappel : {line}"));
            }
        }
        // Les rappels des jours passés ne servent plus.
        self.given.retain(|(day, _, _)| *day == today);
        Tick {
            message: (!messages.is_empty()).then(|| messages.join(" · ")),
            recall,
        }
    }
}

/// `1 échéance aujourd'hui, 2 en retard`.
fn deadline_summary(due: usize, late: usize) -> String {
    let mut parts = Vec::new();
    match due {
        0 => {}
        1 => parts.push("1 échéance aujourd'hui".to_owned()),
        n => parts.push(format!("{n} échéances aujourd'hui")),
    }
    match late {
        0 => {}
        1 if due == 0 => parts.push("1 échéance dépassée".to_owned()),
        n if due == 0 => parts.push(format!("{n} échéances dépassées")),
        n => parts.push(format!("{n} en retard")),
    }
    parts.join(", ")
}

/// Notification du bureau, sans attendre ; sans `notify-send`, la barre
/// d'état suffit.
fn notify(text: &str) {
    // Les essais n'affichent rien sur le bureau.
    if cfg!(test) {
        return;
    }
    let text = text.to_owned();
    std::thread::spawn(move || {
        let _ = std::process::Command::new("notify-send")
            .arg("--app-name=Cracotte")
            .arg(format!("--icon={}", crate::APP_ID))
            .arg("Cracotte")
            .arg(text)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_counts_deadlines() {
        assert_eq!(deadline_summary(1, 0), "1 échéance aujourd'hui");
        assert_eq!(deadline_summary(0, 2), "2 échéances dépassées");
        assert_eq!(
            deadline_summary(2, 1),
            "2 échéances aujourd'hui, 1 en retard"
        );
    }

    #[test]
    fn a_meeting_is_announced_once_when_it_comes_near() {
        let dir = std::env::temp_dir().join(format!("cracotte-rappels-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("agenda.crac");
        std::fs::write(
            &file,
            "* TODO Réunion\nSCHEDULED: <2026-03-02 10:00>\n* TODO Rendre\nDEADLINE: <2026-03-01>\n",
        )
        .unwrap();
        let files = [file];
        let mut reminders = Reminders::default();
        let mut at = |hour, minute, minutes| {
            let now = (
                Date::new(2026, 3, 2).unwrap(),
                Time::new(hour, minute).unwrap(),
            );
            reminders.check(&[], &files, minutes, now)
        };
        // Au démarrage : le bilan des échéances, une seule fois.
        let first = at(9, 0, 10);
        assert_eq!(
            first.message.as_deref(),
            Some("Agenda : 1 échéance dépassée (Ctrl+R a).")
        );
        assert!(first.recall);
        assert_eq!(at(9, 49, 10).message, None);
        // Rappels coupés : rien, même à l'heure.
        assert_eq!(at(9, 55, 0).message, None);
        assert_eq!(
            at(9, 55, 10).message.as_deref(),
            Some("Rappel : 10:00 Réunion (dans 5 min)")
        );
        assert_eq!(at(10, 0, 10).message, None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
