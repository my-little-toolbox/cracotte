//! Agenda : vues, déplacements, fichiers, rappels du lancement.

use super::*;
use cracotte::date::Date;

/// Une entrée prévue aujourd'hui, une échéance dépassée.
fn notes() -> String {
    let today = Date::today();
    let stamp = |d: Date| format!("<{:04}-{:02}-{:02}>", d.year, d.month, d.day);
    format!(
        "* TODO Appeler :tel:\nSCHEDULED: {}\nDétail\n* TODO Payer :argent:\nDEADLINE: {}\n",
        stamp(today),
        stamp(today.add_days(-3)),
    )
}

fn view(bench: &Bench) -> &View {
    match &bench.app.pane {
        Some(Pane::Agenda(agenda)) => &agenda.view,
        _ => panic!("pas d'agenda"),
    }
}

/// Au lancement, ce qui tombe aujourd'hui se montre tout seul.
#[test]
fn launching_recalls_what_is_due() {
    let mut bench = Bench::with(&notes());
    bench.says("dépassée");
    assert_eq!(*view(&bench), View::Reminders);
    bench.sees("Appeler");
    bench.key(Key::Escape);
    bench.write("X");
    assert!(bench.text().contains("XAppeler"));
    // Rien à rappeler : l'agenda reste fermé.
    assert!(Bench::with("* Rien\n").app.pane.is_none());
}

#[test]
fn every_view_opens_and_leads_to_its_entries() {
    let mut bench = Bench::with(&notes());
    for (chord, entry, block) in [
        ("r a", "À FAIRE Appeler", 0),
        ("r j", "À FAIRE Appeler", 0),
        ("r t", "À FAIRE Appeler", 0),
        ("r p", "À FAIRE Payer", 2),
    ] {
        bench.chord(chord);
        bench.click_on(entry);
        assert_eq!(bench.caret(), (block, 0), "{chord}");
        assert!(!bench.app.pane_focus);
    }
    bench.ask("r g", "argent");
    bench.sees("Payer");
    bench.ask("r r", "detail");
    bench.sees("Appeler");
    bench.chord("r g");
    bench.write("a+");
    bench.key(Key::Enter);
    assert!(bench.app.prompt.is_some(), "étiquette manquante");
    bench.key(Key::Escape);
    assert!(!bench.dirty());
}

#[test]
fn periods_are_walked_with_the_arrows() {
    let mut bench = Bench::with("a\n");
    bench.chord("r j");
    let start = |bench: &Bench| match view(bench) {
        View::Days { start, .. } => *start,
        View::Month { cursor } => *cursor,
        _ => panic!(),
    };
    let today = Date::today();
    assert_eq!(start(&bench), today);
    bench.keys(Key::ArrowRight, 2);
    assert_eq!(start(&bench), today.add_days(2));
    bench.chord("r ←");
    assert_eq!(start(&bench), today.add_days(1));
    bench.chord("r .");
    assert_eq!(start(&bench), today);
    // Le calendrier : jours, semaines, puis le jour choisi s'ouvre.
    bench.chord("r m");
    bench.key(Key::ArrowRight);
    bench.key(Key::ArrowDown);
    assert_eq!(start(&bench), today.add_days(8));
    bench.key(Key::ArrowLeft);
    bench.key(Key::ArrowUp);
    assert_eq!(start(&bench), today);
    bench.chord("r →");
    assert_ne!(start(&bench).month, today.month);
    bench.chord("r .");
    bench.key(Key::Enter);
    assert!(matches!(view(&bench), View::Days { .. }));
}

/// Un fichier de l'agenda compte même fermé, et s'ouvre par son entrée.
#[test]
fn agenda_files_are_kept_in_the_preferences() {
    let mut bench = Bench::launch(
        &[("notes.crac", &notes()), ("autre.crac", "a\n")],
        &["notes.crac"],
    );
    bench.chord("r +");
    bench.says("Ajouté à l'agenda");
    bench.chord("r +");
    bench.says("déjà dans l'agenda");
    bench.restart(&["autre.crac"]);
    bench.chord("r t");
    bench.click_on("Payer");
    assert_eq!(bench.app.buffer().file_name(), "notes.crac");
    assert_eq!(bench.block(bench.caret().0), "Payer");
    bench.chord("r l");
    bench.sees("notes.crac");
    bench.chord("r -");
    bench.says("Retiré de l'agenda");
    bench.chord("f n");
    bench.chord("r +");
    bench.says("Enregistrez d'abord");
}
