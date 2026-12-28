//! Mise à jour (Ctrl+H m), GitHub remplacé par le banc : rien ne sort de la
//! machine.

use std::sync::Arc;
use std::sync::atomic::AtomicU8;
use std::sync::mpsc::{self, Sender};

use super::*;
use crate::app::update::{Asked, Update};
use crate::app::version::{Latest, Newer, Package};

/// Une recherche en cours, dont l'essai donne la réponse.
fn checking(bench: &mut Bench, asked: Asked) -> Sender<Result<Latest, String>> {
    let (send, result) = mpsc::channel();
    bench.app.update = Update::Checking { result, asked };
    send
}

fn newer(package: bool) -> Result<Latest, String> {
    Ok(Latest::Newer(Newer {
        version: "9.0.0".to_owned(),
        page: "https://exemple.fr/v9.0.0".to_owned(),
        package: package.then(|| Package {
            url: String::new(),
            sha256: String::new(),
            size: 1,
        }),
    }))
}

#[test]
fn a_newer_version_is_offered() {
    let mut bench = Bench::with("Texte\n");
    let github = checking(&mut bench, Asked::Waiting);
    github.send(newer(true)).unwrap();
    bench.settle();
    bench.sees("Cracotte 9.0.0 est disponible. L'installer ?");
    bench.write("n");
    bench.says("Ouverture de https://exemple.fr/v9.0.0");

    let github = checking(&mut bench, Asked::Waiting);
    github.send(newer(true)).unwrap();
    bench.settle();
    bench.key(Key::Escape);
    bench.says("n'a pas été mis à jour");
    bench.is("Texte\n");
}

/// La question ne prend pas pour réponse ce qu'on tape dans le document.
#[test]
fn an_answer_never_interrupts_typing() {
    let mut bench = Bench::with("Texte\n");
    let github = checking(&mut bench, Asked::Waiting);
    bench.goto(0, 0);
    bench.write("i");
    github.send(newer(true)).unwrap();
    bench.settle();
    assert!(bench.app.prompt.is_none());
    bench.says("Ctrl+H m pour l'installer");
    bench.write("i");
    bench.is("iiTexte\n");
}

#[test]
fn the_check_at_start_only_speaks_of_a_newer_version() {
    let mut bench = Bench::empty();
    for quiet in [Ok(Latest::UpToDate), Ok(Latest::NoRelease), Err("x".into())] {
        let github = checking(&mut bench, Asked::AtStart);
        github.send(quiet).unwrap();
        bench.settle();
        assert_eq!(bench.app.message, "");
    }
    let github = checking(&mut bench, Asked::AtStart);
    github.send(newer(true)).unwrap();
    bench.settle();
    assert!(bench.app.prompt.is_none());
    bench.says("Cracotte 9.0.0 est disponible");
}

#[test]
fn every_other_answer_is_told() {
    let mut bench = Bench::empty();
    for (answer, message) in [
        (Ok(Latest::UpToDate), "est à jour"),
        (Ok(Latest::NoRelease), "Aucune version"),
        (Err("coupé".into()), "impossible : coupé."),
        // Pas une AppImage : la page de la version, dans le buffer du bas.
        (newer(false), "9.0.0 est disponible"),
    ] {
        let github = checking(&mut bench, Asked::Waiting);
        github.send(answer).unwrap();
        bench.settle();
        bench.says(message);
    }
    bench.sees("les nouveautés et les fichiers");
}

#[test]
fn a_failed_download_can_be_tried_again() {
    let mut bench = Bench::empty();
    let (send, result) = mpsc::channel();
    bench.app.update = Update::Installing {
        version: "9.0.0".to_owned(),
        percent: Arc::new(AtomicU8::new(42)),
        result,
    };
    bench.settle();
    bench.says("Téléchargement de Cracotte 9.0.0 : 42 %");
    send.send(Err("paquet abîmé".to_owned())).unwrap();
    bench.settle();
    bench.says("Mise à jour impossible : paquet abîmé.");
    assert!(matches!(bench.app.update, Update::Idle));
}

#[test]
fn restarting_asks_about_modified_documents_first() {
    let mut bench = Bench::with("Texte\n");
    let (send, result) = mpsc::channel();
    bench.app.update = Update::Installing {
        version: "9.0.0".to_owned(),
        percent: Arc::default(),
        result,
    };
    send.send(Ok(())).unwrap();
    bench.settle();
    bench.says("9.0.0 est installé : Ctrl+H m pour redémarrer");

    bench.chord("h m");
    bench.write("p");
    bench.says("au prochain démarrage");

    bench.goto(0, 0);
    bench.write("x");
    bench.chord("h m");
    bench.write("r");
    bench.sees("L'enregistrer avant de quitter ?");
    bench.write("o");
    assert!(!bench.app.restarting && !bench.closed());

    bench.chord("h m");
    bench.write("r");
    bench.write("e");
    assert!(bench.app.restarting && bench.closed());
    assert!(bench.file("doc.crac").contains("xTexte\n"));
}

#[test]
fn checking_at_start_is_a_setting_off_by_default() {
    let mut bench = Bench::empty();
    assert!(!bench.app.settings.check_updates);
    bench.chord("h v");
    assert!(
        bench
            .file("config/preferences.conf")
            .contains("check_updates=yes")
    );
    bench.restart(&[]);
    assert!(bench.app.settings.check_updates);
    bench.chord("h v");
    bench.says("Pas de recherche");
}
