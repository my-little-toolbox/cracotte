//! Saisies et questions de la barre d'état : liens, étiquettes, dates,
//! instructions, recherche, images, actions.

use super::*;

#[test]
fn a_link_is_created_changed_and_removed() {
    let mut bench = Bench::with("Voir la page.\n");
    bench.goto(0, 8);
    bench.ask("n n", "doc");
    bench.write("doc://index\n");
    bench.says("Lien vers doc://index");
    bench.is("Voir la [doc](doc://index)page.\n");
    bench.goto(0, 9);
    bench.chord("n e");
    bench.retype("l'aide");
    bench.retype("doc://liste");
    bench.is("Voir la [l'aide](doc://liste)page.\n");
    bench.goto(0, 9);
    bench.chord("n d");
    bench.says("Lien supprimé.");
    bench.is("Voir la l'aidepage.\n");
    for chord in ["n d", "n e"] {
        bench.chord(chord);
        bench.says("Pas de lien sous le curseur.");
    }
    // Abandonné : rien ne change.
    bench.chord("n n");
    bench.write("x");
    bench.key(Key::Escape);
    bench.says("Annulé.");
    bench.is("Voir la l'aidepage.\n");
}

/// Ce qui est tapé dans la barre d'état n'atteint pas le document, et le
/// clavier y revient ensuite.
#[test]
fn a_prompt_takes_the_keyboard_then_gives_it_back() {
    let mut bench = Bench::with("a\n");
    bench.chord("n n");
    bench.write("texte");
    bench.is("a\n");
    bench.key(Key::Escape);
    bench.write("b");
    bench.is("ba\n");
}

#[test]
fn a_link_is_followed_with_enter() {
    let mut bench = Bench::launch(
        &[
            (
                "doc.crac",
                "[aide](doc://index) [voisin](crac://voisin.crac) [web](https://exemple.fr) [f](file://voisin.crac) [perdu](file://absent) [x](zut://y)\n",
            ),
            ("voisin.crac", "voisin\n"),
        ],
        &["doc.crac"],
    );
    bench.goto(0, 1);
    bench.key(Key::Enter);
    assert!(matches!(bench.app.pane, Some(Pane::Help(_))));
    bench.key(Key::Escape);
    bench.goto(0, 7);
    bench.key(Key::Enter);
    bench.is("voisin\n");
    bench.chord("f ←");
    for (at, said) in [
        (13, "Ouverture de https://exemple.fr"),
        (16, "Ouverture de"),
        (20, "Fichier introuvable"),
        (24, "Lien non reconnu"),
    ] {
        bench.goto(0, at);
        bench.key(Key::Enter);
        bench.says(said);
    }
    assert_eq!(bench.app.buffers.len(), 2);
    assert!(!bench.dirty());
}

#[test]
fn tags_are_added_and_removed() {
    let mut bench = Bench::with("* Titre\nTexte\n");
    bench.goto(1, 0);
    bench.ask("g n", "projet, urgent");
    bench.says("Étiquettes ajoutées : projet, urgent");
    bench.is("* Titre :projet:urgent:\nTexte\n");
    bench.ask("g n", "projet");
    bench.says("porte déjà");
    bench.ask("g n", "deux mots!");
    bench.says("n'est pas une étiquette");
    bench.ask("g n", "");
    bench.says("Aucune étiquette saisie.");
    bench.chord("g d");
    bench.sees("Retirer quelle étiquette ?");
    bench.write("o");
    bench.says("Aucune étiquette retirée.");
    bench.chord("g d");
    bench.write("1");
    bench.says("Étiquette retirée : projet");
    bench.is("* Titre :urgent:\nTexte\n");
    bench.chord("g d");
    bench.write("1");
    bench.chord("g d");
    bench.says("n'a pas d'étiquette");
}

#[test]
fn tags_need_a_heading() {
    let mut bench = Bench::with("Texte\n\n* Un :a:\n** Deux\n");
    for chord in ["g n", "g d", "j p", "j e", "j r"] {
        bench.chord(chord);
        bench.says("Aucun titre au-dessus du curseur");
    }
    bench.goto(2, 0);
    bench.chord("g d");
    bench.says("étiquettes héritées");
}

#[test]
fn a_date_is_typed_and_changed() {
    let mut bench = Bench::with("Le \n");
    bench.key(Key::End);
    bench.chord("j .");
    bench.write("8/12/2026 10h");
    bench.sees("→ mar. 8 déc. 2026 10:00");
    bench.key(Key::Enter);
    let date = |day: &str| format!("Le {day}\n");
    let text = bench.text();
    assert!(text.contains("<2026-12-08 Tue 10:00>"), "{text}");
    bench.goto(0, 5);
    bench.chord("j →");
    assert!(bench.text().contains("<2026-12-09 Wed 10:00>"));
    bench.chord("j ←");
    bench.chord("j a");
    assert!(bench.text().contains("[2026-12-08 Tue 10:00]"));
    // Une date non comprise laisse la saisie ouverte.
    bench.goto(0, 5);
    bench.chord("j .");
    bench.retype("nawak");
    bench.sees("pas compris");
    assert!(bench.app.prompt.is_some());
    bench.retype("9/12/2026");
    assert!(bench.text().starts_with(&date("[2026-12-09 Wed]")[..8]));
    // Hors d'une date.
    bench.goto(0, 0);
    bench.chord("j →");
    bench.says("Pas de date sous le curseur");
    bench.chord("j a");
    bench.says("Pas de date sous le curseur.");
}

#[test]
fn a_heading_is_scheduled_and_unscheduled() {
    let mut bench = Bench::with("* Titre\n");
    bench.ask("j p", "8/12/2026");
    bench.ask("j e", "9/12/2026");
    bench.is("* Titre\nDEADLINE: <2026-12-09 Wed> SCHEDULED: <2026-12-08 Tue>\n");
    bench.chord("j r");
    bench.write("p");
    bench.is("* Titre\nDEADLINE: <2026-12-09 Wed>\n");
    bench.chord("j r");
    bench.write("o");
    bench.says("Aucune date retirée.");
    bench.chord("j r");
    bench.write("é");
    bench.is("* Titre\n");
    bench.chord("j r");
    bench.says("ni date prévue ni échéance");
}

#[test]
fn the_search_walks_the_matches() {
    let mut bench = Bench::with("été\n\n* Un\nUn été\n");
    bench.chord("t r");
    bench.goto(0, 0);
    bench.chord("d f");
    bench.write("ÉTÉ");
    bench.sees("2 occurrences");
    bench.key(Key::ArrowDown);
    bench.key(Key::Enter);
    assert_eq!(bench.caret().0, 2);
    bench.is("été\n\n* Un\nUn été\n");
    // Échap revient où l'on était.
    bench.goto(0, 1);
    bench.chord("d f");
    bench.write("un");
    bench.key(Key::Escape);
    assert_eq!(bench.caret(), (0, 1));
    bench.ask("d f", "absent");
    bench.says("Aucune occurrence.");
}

#[test]
fn an_action_is_found_by_its_words() {
    let mut bench = Bench::with("a\n");
    bench.key_with(Key::Space, Modifiers::COMMAND);
    assert!(matches!(bench.app.prompt, Some(Prompt::Action(_))));
    bench.write("deplier");
    bench.sees("déplier");
    bench.key(Key::Escape);
    assert!(bench.app.pane.is_none());
    bench.key_with(Key::Space, Modifiers::COMMAND);
    bench.write("nouveau titre");
    bench.key(Key::Enter);
    assert!(bench.blocks()[1].kind == Kind::Heading(1));
    // Rien ne correspond : la saisie reste ouverte.
    bench.key_with(Key::Space, Modifiers::COMMAND);
    bench.write("xyzxyz");
    bench.key(Key::Enter);
    assert!(bench.app.prompt.is_some());
}

#[test]
fn an_instruction_is_written_then_edited_in_its_form() {
    let mut bench = Bench::with("a\n");
    bench.ask("d n", "api.url https://a.fr");
    bench.says("écrite en tête du document");
    assert!(bench.text().starts_with("@api.url https://a.fr\n"));
    bench.sees("@api.url https://a.fr");
    bench.chord("d i");
    assert!(matches!(bench.app.pane, Some(Pane::Form(_))));
    // Une clef ajoutée : Tab va de champ en champ.
    bench.key(Key::Tab);
    bench.write("a.b");
    bench.key(Key::Enter);
    bench.says("Clef « a.b »");
    bench.retype("method");
    bench.key(Key::Tab);
    let form_open = bench.app.pane.is_some();
    if form_open {
        bench.write("GET");
        bench.key(Key::Enter);
    }
    bench.says("Instruction modifiée.");
    assert!(
        bench.text().contains("@api.url https://a.fr\n@api.method"),
        "{}",
        bench.text()
    );
    for bad in ["title x", "fold x", "a/b x", ""] {
        let before = bench.text();
        bench.ask("d n", bad);
        assert!(!bench.app.message.is_empty(), "« {bad} »");
        assert_eq!(bench.text(), before, "« {bad} »");
    }
    bench.chord("d @");
    bench.says("Instructions cachées.");
    assert!(!bench.screen().contains("@api.url"));
}

#[test]
fn an_image_is_linked_or_embedded() {
    let mut bench = Bench::launch(&[("doc.crac", "a\n")], &["doc.crac"]);
    let (_, data) =
        cracotte::picture::compress(&egui::ColorImage::filled([40, 30], egui::Color32::BLUE))
            .unwrap();
    std::fs::write(bench.path("bleu.png"), &data).unwrap();
    std::fs::write(bench.path("faux.png"), "pas une image").unwrap();
    let choose = |bench: &mut Bench, name: &str| {
        bench.chord("o i");
        bench.click_on(name);
        bench.sees("la lier (fichier à côté) ou l'intégrer");
    };
    choose(&mut bench, "bleu.png");
    bench.write("o");
    bench.says("Aucune image insérée.");
    choose(&mut bench, "bleu.png");
    bench.write("l");
    bench.says("Image liée : bleu.png");
    assert!(bench.text().contains("@image.file bleu.png\n"));
    bench.chord("o e");
    bench.says("Image intégrée");
    assert_eq!(bench.app.buffer().doc.blobs.len(), 1);
    choose(&mut bench, "faux.png");
    bench.write("i");
    bench.says("faux.png");
    assert_eq!(bench.app.buffer().doc.blobs.len(), 1);
    assert_eq!(bench.blocks().len(), 2);
}

/// Sans curseur dans le texte, une commande le dit au lieu d'agir.
#[test]
fn commands_say_what_they_need() {
    let mut bench = Bench::with("@title T\n\na\n");
    bench.chord("t d");
    assert!(bench.app.buffer().editor.in_title);
    for chord in ["m g", "n n", "g n", "j .", "l n", "o c"] {
        bench.chord(chord);
        bench.says("Placez d'abord le curseur dans le texte.");
    }
    bench.goto(0, 0);
    for (chord, said) in [
        ("l t", "dans un tableau"),
        ("l r", "dans un tableau"),
        ("l f", "dans un tableau"),
        ("o +", "Pas d'image sous le curseur"),
        ("d i", "Pas d'instruction au curseur"),
        ("t p", "Aucune position où revenir."),
        ("d o", "Le buffer du bas est fermé."),
        ("r →", "Pas de période à changer"),
        ("r -", "n'est pas un fichier de l'agenda"),
        ("f m", "Pas de site ici"),
        ("k z", "raccourci inconnu"),
    ] {
        bench.chord(chord);
        bench.says(said);
    }
    assert!(!bench.dirty());
}
