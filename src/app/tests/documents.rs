//! Ouvrir, enregistrer, fermer, quitter, chiffrer : aucune perte de données.

use super::*;

#[test]
fn typing_then_saving_writes_the_file() {
    let mut bench = Bench::with("Bonjour\n");
    assert!(!bench.dirty());
    bench.key(Key::End);
    bench.write(" à tous");
    assert!(bench.dirty());
    assert_eq!(bench.file("doc.crac"), "Bonjour\n", "rien sans demande");
    bench.chord("f s");
    bench.says("Écrit");
    assert!(!bench.dirty());
    assert!(bench.file("doc.crac").contains("Bonjour à tous\n"));
}

#[test]
fn the_title_bar_marks_a_modified_document() {
    let mut bench = Bench::with("a\n");
    assert_eq!(bench.app.title, "doc.crac — Cracotte");
    bench.write("b");
    assert_eq!(bench.app.title, "*doc.crac — Cracotte");
    // Revenir au texte enregistré : plus rien à enregistrer.
    bench.key(Key::Backspace);
    assert_eq!(bench.app.title, "doc.crac — Cracotte");
}

#[test]
fn a_new_document_is_named_when_it_is_saved() {
    let mut bench = Bench::empty();
    bench.key(Key::Escape);
    bench.write("Première note");
    bench.chord("f s");
    assert!(matches!(bench.app.pane, Some(Pane::Files(_))));
    bench.name("note");
    bench.says("Écrit");
    assert!(bench.file("note.crac").contains("Première note\n"));
    assert!(bench.app.pane.is_none() && !bench.dirty());
}

/// Donne un nom au document, dans le dossier de l'essai.
fn save_as(bench: &mut Bench, name: &str) {
    bench.chord("f a");
    bench.name(name);
}

#[test]
fn an_existing_file_is_replaced_only_if_confirmed() {
    let mut bench = Bench::launch(
        &[("doc.crac", "moi\n"), ("autre.crac", "précieux\n")],
        &["doc.crac"],
    );
    save_as(&mut bench, "autre");
    bench.sees("existe déjà");
    bench.write("o");
    bench.says("Rien n'a été enregistré.");
    assert_eq!(bench.file("autre.crac"), "précieux\n");
    save_as(&mut bench, "autre");
    bench.write("r");
    assert!(bench.file("autre.crac").contains("moi\n"));
    assert_eq!(bench.app.buffer().file_name(), "autre.crac");
}

#[test]
fn an_empty_name_is_refused_and_escape_returns_to_the_folders() {
    let mut bench = Bench::with("a\n");
    save_as(&mut bench, " ");
    bench.says("Donnez un nom de fichier.");
    bench.key(Key::Escape);
    assert!(bench.app.prompt.is_none() && bench.app.pane_focus);
    bench.key(Key::Escape);
    assert!(bench.app.pane.is_none());
}

#[test]
fn a_file_that_cannot_be_written_stays_modified() {
    let mut bench = Bench::with("a\n");
    bench.write("b");
    std::fs::remove_file(bench.path("doc.crac")).unwrap();
    std::fs::create_dir(bench.path("doc.crac")).unwrap();
    bench.chord("f s");
    bench.says("Erreur");
    assert!(bench.dirty());
    // Quitter en enregistrant échoue aussi : on ne quitte pas.
    bench.chord("f q");
    bench.write("e");
    bench.says("Erreur");
    assert!(!bench.closed() && bench.app.quitting.is_none());
    bench.is("ba\n");
}

#[test]
fn closing_asks_about_changes() {
    let mut bench = Bench::with("a\n");
    bench.write("b");
    bench.chord("f f");
    bench.sees("L'enregistrer avant de le fermer ?");
    bench.write("o");
    bench.says("Fermeture annulée.");
    bench.is("ba\n");
    // Une lettre qui n'est pas une réponse ne fait rien.
    bench.chord("f f");
    bench.write("x");
    assert!(bench.app.prompt.is_some());
    bench.is("ba\n");
    bench.write("e");
    assert_eq!(bench.app.buffer().path, None, "fermé");
    assert!(bench.file("doc.crac").contains("ba\n"));
}

#[test]
fn a_closed_document_can_be_abandoned() {
    let mut bench = Bench::with("a\n");
    bench.write("b");
    bench.chord("f f");
    bench.write("n");
    bench.says("sans être enregistré");
    assert_eq!(bench.file("doc.crac"), "a\n");
}

#[test]
fn quitting_goes_through_every_modified_document() {
    let mut bench = Bench::launch(
        &[("a.crac", "a\n"), ("b.crac", "b\n"), ("c.crac", "c\n")],
        &["a.crac", "b.crac", "c.crac"],
    );
    bench.write("1");
    bench.chord("f →");
    assert_eq!(bench.app.buffer().file_name(), "a.crac");
    bench.write("2");
    bench.chord("f q");
    bench.sees("« a.crac » a été modifié.");
    bench.write("n");
    bench.sees("« c.crac » a été modifié.");
    assert!(!bench.closed());
    bench.write("e");
    bench.settle();
    assert!(bench.closed());
    assert_eq!(bench.file("a.crac"), "a\n", "abandonné");
    assert!(bench.file("c.crac").contains("1c\n"));
}

#[test]
fn quitting_can_be_given_up() {
    let mut bench = Bench::with("a\n");
    bench.write("b");
    bench.chord("f q");
    bench.key(Key::Escape);
    bench.says("Sortie annulée.");
    bench.settle();
    assert!(!bench.closed());
    bench.is("ba\n");
}

/// Quitter avec un document sans nom : on le nomme, puis la sortie reprend.
#[test]
fn quitting_names_a_new_document_first() {
    let mut bench = Bench::empty();
    bench.key(Key::Escape);
    bench.write("note");
    bench.chord("f q");
    bench.write("e");
    bench.says("choisissez où");
    bench.name("n");
    bench.settle();
    assert!(bench.file("n.crac").contains("note\n"));
    assert!(bench.closed());
}

#[test]
fn the_window_cross_asks_like_quit() {
    let mut bench = Bench::with("a\n");
    bench.write("b");
    bench.closing = true;
    bench.frame(Vec::new());
    bench.closing = false;
    bench.settle();
    assert!(bench.window.contains(&ViewportCommand::CancelClose));
    bench.sees("L'enregistrer avant de quitter ?");
    bench.write("e");
    bench.settle();
    assert!(bench.closed());
    assert!(bench.file("doc.crac").contains("ba\n"));
}

/// Le repli et le curseur se retrouvent, sans avoir rien demandé.
#[test]
fn the_view_is_kept_from_one_launch_to_the_next() {
    let mut bench = Bench::with("* Un\nDessous\n* Deux\nFin\n");
    bench.chord("t r");
    bench.key(Key::ArrowDown);
    assert_eq!(bench.caret().0, 2, "Dessous est replié");
    assert!(!bench.dirty());
    bench.chord("f q");
    assert!(bench.closed());
    bench.restart(&["doc.crac"]);
    assert_eq!(bench.caret().0, 2);
    assert!(!bench.screen().contains("Dessous"));
}

/// Un fichier changé par un autre programme n'est pas écrasé par le seul
/// état d'affichage.
#[test]
fn a_file_changed_elsewhere_is_not_overwritten_when_quitting() {
    let mut bench = Bench::with("* Un\nDessous\n");
    bench.chord("t r");
    std::fs::write(bench.path("doc.crac"), "changé ailleurs\n").unwrap();
    bench.chord("f q");
    assert!(bench.closed());
    assert_eq!(bench.file("doc.crac"), "changé ailleurs\n");
}

#[test]
fn documents_are_walked_in_a_ring() {
    let mut bench = Bench::launch(
        &[("a.crac", "a\n"), ("b.crac", "b\n"), ("c.crac", "c\n")],
        &["a.crac", "b.crac", "c.crac"],
    );
    let mut names = Vec::new();
    for chord in ["f →", "f →", "f ←", "f ←", "f ←"] {
        bench.chord(chord);
        names.push(bench.app.buffer().file_name());
    }
    assert_eq!(names, ["a.crac", "b.crac", "a.crac", "c.crac", "b.crac"]);
    // Fermer un autre document que le courant laisse le courant en place.
    let first = bench.app.buffers[0].id;
    bench.app.close_buffer(first);
    assert_eq!(bench.app.buffer().file_name(), "b.crac");
}

#[test]
fn a_file_is_opened_once() {
    let mut bench = Bench::launch(
        &[("a.crac", "a\n"), ("b.crac", "b\n")],
        &["a.crac", "b.crac", "a.crac"],
    );
    assert_eq!(bench.app.buffers.len(), 2);
    assert_eq!(bench.app.buffer().file_name(), "a.crac");
    // Un fichier absent s'ouvre vide, et n'existe pas tant qu'on n'écrit pas.
    let path = bench.path("neuf.crac");
    bench.app.open(path.clone());
    bench.says("(Nouveau fichier)");
    assert!(!path.exists());
    // Un dossier ne s'ouvre pas.
    let dir = bench.dir.clone();
    bench.app.open(dir);
    bench.says("Erreur");
    assert_eq!(bench.app.buffers.len(), 3);
}

#[test]
fn the_welcome_page_offers_recent_files() {
    let mut bench = Bench::launch(
        &[("a.crac", "a\n"), ("b.crac", "b\n")],
        &["a.crac", "b.crac"],
    );
    bench.restart(&[]);
    bench.sees("CRACOTTE");
    bench.sees("Fichiers récents");
    // Le plus récent d'abord ; son chiffre l'ouvre.
    bench.write("2");
    assert_eq!(bench.app.buffer().file_name(), "a.crac");
    bench.restart(&[]);
    bench.click_on("b.crac");
    assert_eq!(bench.app.buffer().file_name(), "b.crac");
    // Échap laisse un document vide.
    bench.restart(&[]);
    bench.key(Key::Escape);
    assert!(!bench.screen().contains("CRACOTTE"));
    assert!(bench.app.buffer().is_blank());
    bench.write("x");
    bench.is("x\n");
}

#[test]
fn a_file_is_chosen_in_the_list() {
    let mut bench = Bench::launch(
        &[("doc.crac", "a\n"), ("sous/voisin.crac", "voisin\n")],
        &["doc.crac"],
    );
    bench.chord("f o");
    bench.sees("doc.crac");
    bench.click_on("sous");
    bench.click_on("voisin.crac");
    bench.is("voisin\n");
    assert!(bench.app.pane.is_none());
    // Retour arrière remonte d'un dossier.
    bench.chord("f o");
    bench.sees("voisin.crac");
    bench.key(Key::Backspace);
    bench.sees("doc.crac");
}

/// Chiffré, le fichier ne montre rien ; le bon mot de passe le rouvre.
#[test]
fn a_document_is_encrypted_then_opened_with_its_password() {
    let mut bench = Bench::with("Très secret\n");
    bench.chord("f c");
    bench.write("sésame");
    assert!(!bench.screen().contains("sésame"), "la frappe est masquée");
    bench.key(Key::Enter);
    bench.sees("Confirmez le mot de passe");
    // Une faute de frappe : tout est à refaire, rien n'est écrit.
    bench.write("sesame");
    bench.key(Key::Enter);
    bench.sees("Les deux saisies diffèrent");
    assert_eq!(bench.file("doc.crac"), "Très secret\n");
    for _ in 0..2 {
        bench.write("sésame");
        bench.key(Key::Enter);
    }
    bench.says("(chiffré)");
    let sealed = bench.file("doc.crac");
    assert!(cracotte::is_encrypted(&sealed) && !sealed.contains("secret"));

    // Chaque écriture le garde chiffré, celle de l'affichage comprise.
    bench.write("X");
    bench.chord("f s");
    assert!(cracotte::is_encrypted(&bench.file("doc.crac")));
    bench.key(Key::End);
    bench.chord("f q");
    assert!(bench.closed());
    assert!(cracotte::is_encrypted(&bench.file("doc.crac")));

    bench.restart(&["doc.crac"]);
    bench.sees("Mot de passe de « doc.crac »");
    bench.key(Key::Enter);
    bench.sees("Mot de passe vide.");
    bench.write("faux");
    bench.key(Key::Enter);
    bench.sees("Mot de passe incorrect.");
    bench.write("sésame");
    bench.key(Key::Enter);
    bench.is("XTrès secret\n");

    // Rien ne le publie en clair à son insu.
    for chord in ["f w", "f p"] {
        bench.chord(chord);
        bench.says("Document chiffré");
    }
    bench.chord("f d");
    bench.write("o");
    bench.says("reste chiffré");
    bench.chord("f d");
    bench.write("e");
    assert!(bench.file("doc.crac").contains("XTrès secret\n"));
    bench.chord("f d");
    bench.says("n'est pas chiffré");
}

#[test]
fn encrypted_documents_ask_their_passwords_in_turn() {
    let mut bench = Bench::empty();
    for name in ["a.crac", "b.crac", "casse.crac"] {
        let sealed = crypt::Key::new(name).seal(&format!("Dans {name}\n"));
        let sealed = match name {
            "casse.crac" => sealed[..sealed.len() / 2].to_owned(),
            _ => sealed,
        };
        std::fs::write(bench.path(name), sealed).unwrap();
    }
    bench.restart(&["a.crac", "casse.crac", "b.crac"]);
    bench.sees("« a.crac »");
    bench.key(Key::Escape);
    bench.sees("« casse.crac »");
    bench.write("casse.crac");
    bench.key(Key::Enter);
    bench.sees("« b.crac »");
    bench.write("b.crac");
    bench.key(Key::Enter);
    bench.is("Dans b.crac\n");
    assert_eq!(bench.app.buffers.len(), 1);
}
