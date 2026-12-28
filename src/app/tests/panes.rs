//! Buffer du bas : aide, liste des documents, plan, comptes rendus.

use super::*;

#[test]
fn every_help_page_opens_and_closes() {
    let mut bench = Bench::with("a\n");
    for prefix in keymap::PREFIXES {
        bench.chord(&format!("{} h", prefix.key));
        let Some(Pane::Help(help)) = &bench.app.pane else {
            panic!("{} : pas d'aide", prefix.name);
        };
        assert!(!help.name.is_empty());
        assert!(bench.app.pane_focus);
        // On n'écrit pas dans l'aide, ni dans le document pendant ce temps.
        bench.write("x");
        bench.key(Key::Backspace);
        bench.is("a\n");
        bench.key(Key::PageDown);
        bench.key(Key::Escape);
        assert!(bench.app.pane.is_none() && !bench.app.pane_focus);
    }
    bench.write("b");
    bench.is("ba\n");
}

#[test]
fn the_other_pane_gets_the_keyboard_and_gives_it_back() {
    let mut bench = Bench::with("a\n");
    bench.chord("h h");
    bench.chord("d o");
    assert!(!bench.app.pane_focus);
    bench.write("b");
    bench.is("ba\n");
    bench.chord("d o");
    bench.write("c");
    bench.is("ba\n");
}

/// Dans l'aide, Entrée suit le lien sous le curseur.
#[test]
fn help_links_lead_to_other_pages() {
    let mut bench = Bench::with("a\n");
    bench.chord("k h");
    let name = |bench: &Bench| match &bench.app.pane {
        Some(Pane::Help(help)) => help.name.clone(),
        _ => String::new(),
    };
    assert_eq!(name(&bench), "*Aide liste*");
    // La page commence par un lien vers le sommaire.
    for _ in 0..40 {
        if name(&bench) == "*Aide*" {
            break;
        }
        bench.key(Key::Enter);
        bench.key(Key::ArrowRight);
    }
    assert_eq!(name(&bench), "*Aide*");
}

#[test]
fn the_document_list_switches_documents() {
    let mut bench = Bench::launch(
        &[("a.crac", "a\n"), ("b.crac", "b\n")],
        &["a.crac", "b.crac"],
    );
    bench.chord("f l");
    bench.key(Key::ArrowUp);
    bench.key(Key::Enter);
    assert_eq!(bench.app.buffer().file_name(), "a.crac");
    assert!(!bench.app.pane_focus);
    bench.click_on("b.crac");
    assert_eq!(bench.app.buffer().file_name(), "b.crac");
}

const LONG: &str = "* Un\nA\n** Dessous\nB\n* Deux\nC\n* Trois\nD\n";

#[test]
fn the_outline_filters_and_jumps() {
    let mut bench = Bench::with(LONG);
    bench.goto(1, 1);
    bench.chord("t t");
    bench.write("tro");
    bench.key(Key::Enter);
    assert_eq!(bench.block(bench.caret().0), "Trois");
    bench.chord("t p");
    assert_eq!(bench.caret(), (1, 1), "retour à la position quittée");
    bench.chord("t t");
    bench.write("rien de tel");
    bench.key(Key::Enter);
    assert!(bench.app.prompt.is_some());
    bench.key(Key::Tab);
    bench.sees("Le plan filtré ne se replie pas");
    bench.key(Key::Escape);
    assert!(bench.app.pane.is_none());
    assert_eq!(bench.caret(), (1, 1));
}

#[test]
fn the_outline_moves_whole_sections() {
    let mut bench = Bench::with(LONG);
    bench.chord("t t");
    bench.key_with(Key::ArrowDown, Modifiers::ALT);
    let text = bench.text().replace('\n', " ");
    assert_eq!(text, "* Deux C  * Un A  ** Dessous B  * Trois D ");
    bench.key_with(Key::ArrowUp, Modifiers::ALT);
    bench.key_with(Key::ArrowUp, Modifiers::ALT);
    bench.sees("Pas de section de même niveau au-dessus");
    bench.key_with(Key::ArrowRight, Modifiers::ALT);
    assert!(bench.text().starts_with("** Un\nA\n\n*** Dessous\n"));
    bench.key_with(Key::ArrowLeft, Modifiers::ALT);
    bench.key_with(Key::ArrowLeft, Modifiers::ALT);
    bench.sees("Niveau impossible");
    assert_eq!(bench.text(), cracotte::serialize(&cracotte::parse(LONG)));
    bench.key(Key::Tab);
    bench.key(Key::ArrowDown);
    bench.key(Key::Tab);
    bench.sees("n'a pas de sous-titre");
    bench.key_with(Key::Tab, Modifiers::SHIFT);
    bench.sees("Plan :");
}

/// Attend la fin d'un travail en arrière-plan.
fn wait(bench: &mut Bench, done: impl Fn(&Bench) -> bool) {
    for _ in 0..3000 {
        if done(bench) {
            bench.settle();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        bench.frame(Vec::new());
    }
    panic!("toujours en cours : {}", bench.app.message);
}

#[test]
fn a_document_is_exported_next_to_its_file() {
    let mut bench = Bench::with("@title Essai\n\n* Un\nTexte **gras**\n");
    bench.chord("f w");
    bench.says("Document exporté dans");
    bench.sees("Page autonome");
    assert!(bench.file("doc.html").contains("<strong>gras</strong>"));
    bench.chord("f p");
    bench.chord("f p");
    wait(&mut bench, |b| b.app.pdf_job.is_none());
    bench.says("Document exporté dans");
    let pdf = std::fs::read(bench.path("doc.pdf")).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    // Un document sans nom n'a pas d'à côté.
    bench.chord("f n");
    for chord in ["f w", "f p"] {
        bench.chord(chord);
        bench.says("Enregistrez d'abord");
    }
}

#[test]
fn a_site_is_built_from_any_of_its_documents() {
    let mut bench = Bench::launch(
        &[
            ("site.crac", "@site.title Mon site\n"),
            ("index.crac", "@title Accueil\n\nBonjour\n"),
            (
                "sous/page.crac",
                "@title Page\n\n[retour](crac://../index.crac)\n",
            ),
        ],
        &["sous/page.crac"],
    );
    bench.write("Z");
    bench.chord("f w");
    bench.says("Site publié : 2 pages");
    bench.sees("Site publié");
    assert!(bench.file("public/index.html").contains("Bonjour"));
    // Sans dépôt où l'envoyer, la mise en ligne ne demande rien.
    bench.chord("f m");
    bench.says("Mise en ligne impossible");
}

/// La mise en ligne montre l'adresse et attend un oui.
#[test]
fn going_online_is_confirmed_first() {
    let mut bench = Bench::launch(
        &[
            (
                "site.crac",
                "@site.title S\n@site.deploy git@github.com:x/y.git\n",
            ),
            ("index.crac", "a\n"),
        ],
        &["index.crac"],
    );
    bench.chord("f m");
    bench.sees("git@github.com:x/y.git");
    bench.write("o");
    bench.says("Rien n'a été mis en ligne.");
    assert!(bench.app.deploy_job.is_none());
}

/// Une mise en ligne qui aboutit montre son bilan ; une seconde ne part pas
/// pendant la première. Rien n'est envoyé ici : le résultat est donné.
#[test]
fn a_finished_deployment_is_reported() {
    use super::deploy::{DeployJob, Deployed};
    let mut bench = Bench::with("a\n");
    let (send, result) = std::sync::mpsc::channel();
    bench.app.deploy_job = Some(DeployJob {
        result,
        deployment: cracotte::site::Deployment {
            root: bench.dir.clone(),
            remote: "git@github.com:x/y.git".to_owned(),
            domain: None,
        },
        dirty: true,
    });
    bench.settle();
    bench.chord("f m");
    bench.says("Une mise en ligne est déjà en cours.");
    let report = cracotte::site::Report {
        pages: 3,
        ..Default::default()
    };
    send.send(Ok(Deployed {
        report,
        pushed: true,
        first: true,
    }))
    .unwrap();
    bench.settle();
    bench.says("Site mis en ligne : 3 pages");
    assert!(bench.app.deploy_job.is_none());
    assert!(matches!(bench.app.pane, Some(Pane::Help(_))));
}

/// Un dépôt qui n'est qu'un chemin local est refusé par git : l'erreur se
/// dit dans la barre d'état.
#[test]
fn a_failed_deployment_says_so() {
    let mut bench = Bench::launch(
        &[("site.crac", "@site.title S\n"), ("index.crac", "a\n")],
        &["index.crac"],
    );
    bench.app.start_deploy(cracotte::site::Deployment {
        root: bench.dir.clone(),
        remote: bench.path("nulle-part.git").display().to_string(),
        domain: None,
    });
    bench.says("Mise en ligne sur");
    for _ in 0..500 {
        if bench.app.deploy_job.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        bench.frame(Vec::new());
    }
    bench.says("Mise en ligne impossible");
}

/// Taper dans le plan, une fois son filtre quitté, le rouvre avec la lettre.
#[test]
fn typing_in_the_outline_filters_it_again() {
    let mut bench = Bench::with("* Un\n* Deux\n* Trois\n");
    bench.chord("t t");
    bench.write("tro");
    bench.key(Key::Enter);
    assert!(bench.app.prompt.is_none() && bench.app.pane.is_some());
    bench.app.pane_focus = true;
    bench.settle();
    bench.write("deu");
    assert!(matches!(bench.app.prompt, Some(Prompt::Outline(_))));
    bench.key(Key::Enter);
    assert_eq!(bench.caret(), (1, 0));
    bench.is("* Un\n* Deux\n* Trois\n");
}
