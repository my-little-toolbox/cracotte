//! Écrire dans la page : frappe, Entrée, effacement, listes, code,
//! tableaux, mise en forme.

use super::*;

#[test]
fn enter_and_backspace_split_and_join() {
    let mut bench = Bench::with("* Titre\nun deux\n");
    bench.goto(1, 3);
    bench.key(Key::Enter);
    bench.is("* Titre\nun \n\ndeux\n");
    assert_eq!(bench.caret(), (2, 0));
    bench.key(Key::Backspace);
    bench.is("* Titre\nun deux\n");
    assert_eq!(bench.caret(), (1, 3));
    // Suppr en fin de titre y ramène le texte.
    bench.goto(0, 5);
    bench.key(Key::Delete);
    bench.is("* Titreun deux\n");
    // Retour arrière au début d'un titre le rend au texte.
    bench.goto(0, 0);
    bench.key(Key::Backspace);
    bench.is("Titreun deux\n");
}

#[test]
fn a_list_goes_on_and_ends_with_enter() {
    let mut bench = Bench::with("- [x] un\n");
    bench.key(Key::End);
    bench.key(Key::Enter);
    bench.write("deux");
    bench.key(Key::Tab);
    bench.is("- [ ] un\n  - [ ] deux\n");
    bench.key_with(Key::Tab, Modifiers::SHIFT);
    bench.is("- [ ] un\n- [ ] deux\n");
    bench.write("\n\nFin");
    bench.is("- [ ] un\n- [ ] deux\n\nFin\n");
}

#[test]
fn arrows_go_from_block_to_block() {
    let mut bench = Bench::with("@title T\n\nun\n\ndeux\n\n@image.file absente.png\n\ntrois\n");
    assert_eq!(bench.caret(), (0, 0));
    bench.keys(Key::ArrowDown, 2);
    assert_eq!(bench.caret().0, 2, "l'image se choisit");
    bench.key(Key::ArrowDown);
    assert_eq!(bench.caret().0, 3);
    bench.keys(Key::ArrowUp, 4);
    assert!(bench.app.buffer().editor.in_title);
    bench.write("Z");
    assert!(bench.text().contains('Z'), "{}", bench.text());
    assert!(bench.app.buffer().doc.title.contains('Z'));
}

#[test]
fn an_image_is_removed_by_two_backspaces() {
    let mut bench = Bench::with("un\n\n@image.file absente.png\n\ndeux\n");
    bench.goto(2, 0);
    bench.key(Key::Backspace);
    assert_eq!(bench.caret().0, 1, "elle se choisit d'abord");
    bench.key(Key::Backspace);
    bench.is("un\n\ndeux\n");
}

#[test]
fn code_is_typed_as_it_is() {
    let mut bench = Bench::with("a\n");
    bench.goto(0, 1);
    bench.ask("o c", "rus");
    bench.says("Bloc de code");
    bench.write("fn main() {");
    bench.key(Key::Enter);
    bench.key(Key::Tab);
    bench.write("*x*");
    let text = bench.text();
    assert!(text.contains("@code rust\nfn main() {\n"), "{text}");
    assert!(text.contains("*x*\n@end code\n"), "{text}");
    // Sans mise en forme.
    bench.chord("m g");
    bench.says("Pas de mise en forme dans un bloc de code.");
    bench.ask("o c", "");
    bench.says("déjà dans ce langage");
}

#[test]
fn an_unknown_language_is_kept() {
    let mut bench = Bench::with("a\n");
    bench.ask("o c", "klingon");
    bench.says("langage inconnu");
    assert!(bench.text().contains("@code klingon\n"));
}

#[test]
fn a_table_is_filled_with_the_keyboard() {
    let mut bench = Bench::empty();
    bench.key(Key::Escape);
    bench.chord("l n");
    bench.retype("deux");
    assert!(bench.app.prompt.is_some(), "taille refusée, saisie ouverte");
    bench.retype("2x1");
    bench.write("a");
    bench.key(Key::Tab);
    bench.write("b");
    bench.chord("l -");
    bench.key(Key::Tab);
    bench.write("3");
    bench.key(Key::Enter);
    bench.write("10");
    let rows = |bench: &Bench| bench.block(0).to_owned();
    assert_eq!(rows(&bench), "a\tb\n3\t\n10\t");
    bench.chord("l +");
    bench.says("Somme de 2 cellule(s) : 13");
    assert_eq!(bench.copied.as_deref(), Some("13"));
    // Trier, du plus grand au plus petit.
    bench.chord("l t");
    bench.write("9");
    bench.says("Rangées triées");
    assert!(rows(&bench).contains("10\t\n3\t"), "{}", rows(&bench));
    bench.chord("l t");
    bench.write("o");
    bench.says("Rien n'a été trié.");
    // Une formule, puis son retrait.
    bench.key(Key::Tab);
    bench.ask("l f", "$1*2");
    bench.says("posée");
    assert!(rows(&bench).contains("10\t20\n3\t6"), "{}", rows(&bench));
    bench.chord("l f");
    bench.retype("");
    bench.says("retirée");
    bench.chord("l a");
    bench.says("Colonne 2");
}

#[test]
fn a_table_is_changed_by_its_shortcuts() {
    let mut bench = Bench::with("| a | b |\n| c | d |\n");
    let mut then = |chord: &str, expected: &str| {
        bench.chord(chord);
        assert_eq!(bench.block(0), expected, "{chord}");
    };
    then("l →", "b\ta\nd\tc");
    then("l →", "b\ta\nd\tc");
    then("l ←", "a\tb\nc\td");
    then("l ↓", "c\td\na\tb");
    then("l ↑", "a\tb\nc\td");
    then("l s", "a\tb\n\t\nc\td");
    then("l d", "a\tb\nc\td");
    then("l c", "\ta\tb\n\tc\td");
    then("l x", "a\tb\nc\td");
    then("l v", "a\tb\n\td");
    bench.chord("l -");
    assert!(bench.text().contains("|---+---|"));
    bench.chord("l -");
    assert!(!bench.text().contains("|---+---|"));
}

#[test]
fn a_paragraph_becomes_a_table() {
    let mut bench = Bench::with("a;b\nc;d\n");
    bench.chord("l n");
    bench.says("Paragraphe changé en tableau");
    assert_eq!(bench.blocks()[0].kind, Kind::Table);
    bench.chord("l n");
    bench.says("déjà dans un tableau");
}

#[test]
fn a_word_or_a_selection_is_formatted() {
    let mut bench = Bench::with("un mot ici\n");
    bench.goto(0, 4);
    bench.chord("m g");
    bench.says("posé");
    bench.is("un **mot** ici\n");
    bench.chord("m g");
    bench.is("un mot ici\n");
    bench.key(Key::Home);
    for _ in 0..6 {
        bench.key_with(Key::ArrowRight, Modifiers::SHIFT);
    }
    bench.chord("m i");
    assert_eq!(bench.app.buffer().editor.selection, Some((0, 6)));
    bench.chord("m b");
    let marks = bench.blocks()[0].marks.len();
    assert_eq!(marks, 2, "{}", bench.text());
    bench.chord("m e");
    bench.is("un mot ici\n");
    bench.chord("m e");
    bench.says("Aucune mise en forme ici.");
    assert!(!bench.dirty());
}

/// Remplacer une sélection par une frappe garde les liens d'à côté.
#[test]
fn typing_moves_links_and_dates_along() {
    let mut bench = Bench::with("un [lien](doc://index) le <2026-12-08 Tue>\n");
    bench.write("Voici ");
    bench.is("Voici un [lien](doc://index) le <2026-12-08 Tue>\n");
    bench.key_with(Key::ArrowRight, Modifiers::SHIFT);
    bench.key_with(Key::ArrowRight, Modifiers::SHIFT);
    bench.write("X");
    bench.is("Voici X [lien](doc://index) le <2026-12-08 Tue>\n");
}

#[test]
fn undo_and_paste_work_in_a_block() {
    let mut bench = Bench::with("a\n");
    bench.key(Key::End);
    bench.frame(vec![Event::Paste(" collé".to_owned())]);
    bench.settle();
    bench.is("a collé\n");
    bench.frame(vec![Event::Paste("\nligne\nautre".to_owned())]);
    bench.settle();
    assert!(bench.text().contains("autre"));
    assert!(bench.reads_back());
}

#[test]
fn headings_fold_and_are_walked() {
    let mut bench = Bench::with("* Un\nTexte\n** Sous\nProfond\n* Deux\nFin\n");
    bench.key(Key::Tab);
    assert!(!bench.screen().contains("Texte") && !bench.screen().contains("Sous"));
    bench.key(Key::Tab);
    bench.sees("Sous");
    bench.key(Key::Tab);
    bench.sees("Profond");
    bench.key_with(Key::ArrowDown, Modifiers::COMMAND);
    assert_eq!(bench.caret().0, 2);
    bench.key_with(Key::ArrowLeft, Modifiers::COMMAND);
    assert_eq!(bench.caret().0, 0);
    bench.key_with(Key::ArrowRight, Modifiers::COMMAND);
    assert_eq!(bench.caret().0, 4);
    bench.key_with(Key::ArrowDown, Modifiers::COMMAND);
    bench.says("Pas de titre plus bas.");
    bench.chord("d r");
    assert!(!bench.screen().contains("Fin"));
    bench.chord("d d");
    bench.sees("Fin");
    bench.key_with(Key::Tab, Modifiers::SHIFT);
    assert!(!bench.screen().contains("Profond"));
    assert!(!bench.dirty(), "replier ne modifie pas");
}

#[test]
fn tasks_are_cycled_and_shown() {
    let mut bench = Bench::with("* Faire\nA\n\n* Rien\nB\n");
    bench.chord("e e");
    bench.is("* TODO Faire\nA\n\n* Rien\nB\n");
    bench.chord("e a");
    bench.is("* TODO [#A] Faire\nA\n\n* Rien\nB\n");
    bench.chord("e m");
    assert!(!bench.screen().contains('B'));
    bench.chord("e e");
    assert!(bench.text().starts_with("* DONE [#A] Faire\n"));
    bench.chord("e s");
    bench.chord("e p");
    bench.is("* Faire\nA\n\n* Rien\nB\n");
}

#[test]
fn a_pasted_image_enters_the_document() {
    let mut bench = Bench::with("a\n");
    let image = egui::ColorImage::filled([40, 30], egui::Color32::RED);
    bench.frame(vec![Event::PasteImage(std::sync::Arc::new(image))]);
    bench.settle();
    bench.says("Image collée");
    assert_eq!(bench.app.buffer().doc.blobs.len(), 1);
    let size = |bench: &Bench| {
        let text = bench.text();
        let at = text.find("@image.size ").unwrap();
        text[at + 12..].lines().next().unwrap().to_owned()
    };
    assert_eq!(size(&bench), "40x30");
    bench.chord("o +");
    assert_eq!(size(&bench), "50x38");
    bench.chord("o o");
    assert_eq!(size(&bench), "40x30");
    bench.chord("o e");
    bench.says("déjà intégrée");
    bench.chord("f s");
    bench.restart(&["doc.crac"]);
    assert_eq!(bench.app.buffer().doc.blobs.len(), 1);
}
