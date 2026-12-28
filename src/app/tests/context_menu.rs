//! Menu contextuel (clic droit), et images copiées d'un document à l'autre.

use cracotte::document::{Blob, Kind};
use cracotte::picture::{self, Picture, Source};

use super::*;

/// Un PNG de `width` × 20 pixels, à demi transparent.
fn png(width: u32) -> Vec<u8> {
    let mut data = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_fn(width, 20, |x, y| image::Rgba([x as u8, 90, y as u8, 130]))
        .write_to(&mut data, image::ImageFormat::Png)
        .unwrap();
    data.into_inner()
}

/// `a.crac`, une image intégrée dont la taille et le texte sont changés, et
/// `b.crac` ; `a.crac` affiché.
fn two_documents() -> Bench {
    let mut doc = cracotte::parse("avant\n");
    let name = doc.add_blob(Blob::new("image/png", png(40)));
    let text = format!("image.embed {name}\nimage.size 80x40\nimage.alt Un chat");
    doc.push(Kind::Image, text);
    let a = cracotte::serialize(&doc);
    // Le nom `img1` y est déjà pris, par une autre image.
    let mut doc = cracotte::parse("ici\n");
    let name = doc.add_blob(Blob::new("image/png", png(7)));
    doc.push(Kind::Image, format!("image.embed {name}"));
    let b = cracotte::serialize(&doc);
    let files = [("a.crac", a.as_str()), ("dossier/b.crac", b.as_str())];
    let mut bench = Bench::launch(&files, &["a.crac", "dossier/b.crac"]);
    bench.app.run(Command::SwitchTo(0));
    bench.settle();
    bench
}

fn show_b(bench: &mut Bench) {
    bench.app.run(Command::SwitchTo(1));
    bench.settle();
    bench.goto(0, 0);
}

/// La première image du document courant et ses données.
fn first_image(bench: &Bench) -> (String, Vec<u8>) {
    let doc = &bench.app.buffer().doc;
    let block = doc.blocks.iter().find(|b| b.kind == Kind::Image).unwrap();
    let data = match Picture::read(&block.text).source {
        Some(Source::Embedded(name)) => doc.blobs[&name].data.to_vec(),
        _ => Vec::new(),
    };
    (block.text.clone(), data)
}

#[track_caller]
fn closed(bench: &Bench) {
    assert!(bench.app.context_menu.is_none(), "menu resté ouvert");
    assert!(!bench.screen().contains("Coller"));
}

/// Au clavier : le fichier d'origine, la taille et les autres clefs suivent.
#[test]
fn an_embedded_image_goes_to_another_document() {
    let mut bench = two_documents();
    bench.goto(1, 0);
    bench.frame(vec![Event::Copy]);
    bench.says("Image copiée.");
    assert!(!bench.dirty());
    assert_eq!(bench.copied_image.as_ref().unwrap().size, [40, 20]);
    show_b(&mut bench);
    let pasted = bench.pasted().unwrap();
    bench.frame(vec![pasted]);
    bench.settle();
    let (text, data) = first_image(&bench);
    assert_eq!(
        text,
        "image.embed img2\nimage.size 80x40\nimage.alt Un chat"
    );
    assert_eq!(data, png(40), "fichier recompressé");
    assert_eq!(bench.app.buffer().doc.blobs.len(), 2);
    bench.chord("f s");
    bench.restart(&["dossier/b.crac"]);
    assert_eq!(first_image(&bench), (text, data));
}

/// Au menu : couper ici, coller là.
#[test]
fn an_image_is_cut_and_pasted_with_the_menu() {
    let mut bench = two_documents();
    let rect = *bench.images.last().expect("aucune image peinte");
    bench.right_click(rect.center());
    bench.click_on("Couper");
    bench.says("Image coupée.");
    closed(&bench);
    bench.is("avant\n");
    show_b(&mut bench);
    bench.right_click(bench.find("ici").center());
    bench.click_on("Coller");
    bench.says("Image collée");
    assert_eq!(first_image(&bench).1, png(40));
}

/// Un lien relatif se réécrit pour le dossier de l'autre document.
#[test]
fn a_linked_image_stays_linked() {
    let files = [("a.crac", "@image.file p.png\n"), ("dossier/b.crac", "b\n")];
    let mut bench = Bench::launch(&files, &["a.crac", "dossier/b.crac"]);
    std::fs::write(bench.path("p.png"), png(40)).unwrap();
    bench.app.run(Command::SwitchTo(0));
    bench.settle();
    bench.goto(0, 0);
    bench.frame(vec![Event::Copy]);
    show_b(&mut bench);
    let pasted = bench.pasted().unwrap();
    bench.frame(vec![pasted]);
    bench.says("liée");
    let link = picture::link_path(&bench.path("p.png"), Some(&bench.path("dossier")));
    assert_eq!(first_image(&bench).0, format!("image.file {link}"));
    assert_eq!(picture::resolve(&link, None), bench.path("p.png"));
}

/// Une autre image copiée entre-temps, ailleurs, est bien celle collée.
#[test]
fn an_image_copied_elsewhere_wins() {
    let mut bench = two_documents();
    bench.goto(1, 0);
    bench.frame(vec![Event::Copy]);
    show_b(&mut bench);
    let other = egui::ColorImage::filled([40, 20], egui::Color32::RED);
    bench.frame(vec![Event::PasteImage(std::sync::Arc::new(other))]);
    bench.settle();
    assert!(!first_image(&bench).0.contains("alt"));
}

/// Une image illisible n'est pas coupée : elle serait perdue.
#[test]
fn a_missing_image_is_not_cut() {
    let mut bench = Bench::with("a\n\n@image.file absente.png\n");
    bench.goto(1, 0);
    bench.frame(vec![Event::Cut]);
    bench.says("Image non copiée");
    bench.is("a\n\n@image.file absente.png\n");
}

/// Le clic droit dans la sélection la garde, même si la souris bouge.
#[test]
fn the_menu_acts_on_the_selection() {
    let mut bench = Bench::with("un mot\n\nfin\n");
    let rect = bench.find("un mot");
    bench.drag(rect.left_center(), rect.right_center() + vec2(20.0, 0.0));
    let (from, to) = (rect.center(), rect.center() + vec2(3.0, 0.0));
    bench.press(from, PointerButton::Secondary, true, Modifiers::NONE);
    bench.frame(vec![Event::PointerMoved(to)]);
    bench.press(to, PointerButton::Secondary, false, Modifiers::NONE);
    bench.settle();
    assert_eq!(bench.app.buffer().editor.selection, Some((0, 6)));
    bench.click_on("Couper");
    bench.settle();
    assert_eq!(bench.copied.as_deref(), Some("un mot"));
    closed(&bench);
    bench.right_click(bench.find("fin").right_center() + vec2(10.0, 0.0));
    bench.click_on("Coller");
    bench.settle();
    bench.write("!");
    assert!(bench.text().ends_with("finun mot!\n"), "{}", bench.text());
}

/// Sans sélection, rien à copier : l'entrée grisée ne fait rien. Échap
/// ferme le menu et rend le clavier.
#[test]
fn the_menu_closes_and_gives_the_keyboard_back() {
    let mut bench = Bench::with("un\n");
    bench.right_click(bench.find("un").right_center() + vec2(10.0, 0.0));
    bench.sees("Ctrl+V");
    bench.click_on("Copier");
    assert_eq!(bench.copied, None);
    bench.key(Key::Escape);
    closed(&bench);
    bench.write("X");
    bench.is("unX\n");
    // Un second clic droit déplace le menu, un clic ailleurs le ferme.
    bench.right_click(bench.find("unX").center());
    let first = bench.find("Coller");
    bench.right_click(egui::pos2(500.0, bench.find("unX").center().y));
    assert_ne!(bench.find("Coller"), first);
    bench.click(egui::pos2(500.0, 600.0));
    closed(&bench);
}

/// Titre du document, listes, code, citation, tableau : tout texte.
#[test]
fn every_text_has_the_menu() {
    let mut bench = Bench::with(
        "@title Entête\n\n* Section\ntexte\n\n- puce\n\n> cité\n\n@code\nrustine\n@end code\n\n| cellule | b |\n",
    );
    bench.copied = Some("ZZ".to_owned());
    for (index, text) in [
        "Entête", "Section", "texte", "puce", "cité", "rustine", "cellule",
    ]
    .into_iter()
    .enumerate()
    {
        bench.right_click(bench.find(text).left_center() + vec2(12.0, 0.0));
        bench.click_on("Coller");
        bench.settle();
        closed(&bench);
        assert_eq!(bench.text().matches("ZZ").count(), index + 1, "{text}");
    }
}

/// Menu d'un document par-dessus le buffer du bas : le clavier ne change
/// pas de zone. L'aide se copie, sans se modifier.
#[test]
fn the_help_is_copied_not_changed() {
    let mut bench = Bench::with("a\n");
    bench.chord("h h");
    let rect = bench.app.pane_rect.unwrap();
    let (text, place) = bench
        .painted
        .iter()
        .find(|(t, r)| rect.contains(r.center()) && t.len() > 20)
        .cloned()
        .unwrap();
    bench.drag(place.left_center(), place.right_center());
    bench.right_click(place.center());
    bench.click_on("Copier");
    bench.settle();
    let copied = bench.copied.clone().expect("rien de copié");
    assert!(text.contains(&copied) && copied.len() > 5, "{copied}");
    assert!(bench.app.pane_focus);
    bench.right_click(place.center());
    bench.click_on("Coller");
    bench.settle();
    bench.is("a\n");
}

/// Saisie de la barre d'état : elle reste ouverte, Échap ne ferme d'abord
/// que le menu.
#[test]
fn a_prompt_has_the_menu() {
    let mut bench = Bench::with("a\n");
    bench.copied = Some("trouvé".to_owned());
    bench.chord("d f");
    bench.write("abc");
    let pos = bench.find("abc").center();
    bench.right_click(pos);
    bench.key(Key::Escape);
    closed(&bench);
    assert!(bench.app.prompt.is_some(), "saisie fermée");
    bench.right_click(pos);
    bench.click_on("Coller");
    bench.settle();
    bench.sees("trouvé");
    bench.is("a\n");
}

#[test]
fn a_form_has_the_menu() {
    let mut bench = Bench::with("@note valeurs\n\na\n");
    bench.copied = Some("ZZ".to_owned());
    bench.chord("d @");
    let shown = bench.find("@note").center();
    bench.click(shown);
    bench.chord("d i");
    assert!(matches!(bench.app.pane, Some(Pane::Form(_))));
    let pane = bench.app.pane_rect.unwrap();
    let field = bench
        .painted
        .iter()
        .find(|(t, r)| t == "valeurs" && pane.contains(r.center()))
        .map(|(_, r)| r.right_center() + vec2(10.0, 0.0))
        .expect("pas de champ");
    bench.right_click(field);
    bench.click_on("Coller");
    bench.settle();
    bench.key(Key::Enter);
    assert!(bench.text().contains("@note valeursZZ"), "{}", bench.text());
}

/// Libellés du menu ouvert (sous-menus compris), et ceux qui sont grisés.
fn offered(bench: &Bench) -> (Vec<String>, Vec<String>) {
    use crate::app::context_actions::{self, Groups, Item};
    fn walk(groups: Groups, all: &mut Vec<String>, off: &mut Vec<String>) {
        for item in groups.into_iter().flatten() {
            match item {
                Item::Sub(title, groups) => {
                    all.push(format!("{title} ▸"));
                    walk(groups, all, off);
                }
                Item::Action(entry) => {
                    assert!(!entry.label.is_empty(), "{:?} sans libellé", entry.command);
                    if !entry.enabled {
                        off.push(entry.label.clone());
                    }
                    all.push(entry.label);
                }
            }
        }
    }
    let buffer = bench.app.buffer();
    let (mut all, mut off) = (Vec::new(), Vec::new());
    walk(
        context_actions::document(&buffer.doc, &buffer.editor),
        &mut all,
        &mut off,
    );
    (all, off)
}

/// Chaque sorte de bloc a ses actions, et pas celles des autres.
#[test]
fn each_kind_of_block_has_its_own_actions() {
    let mut bench = Bench::with(
        "un <2026-12-10 Thu> [lien](doc://index)\n\n* TODO Titre :a:\n\n- [ ] case\n- puce\n\n> cité\n\n@code rust\nfn\n@end code\n\n| a | b |\n\n@image.file absente.png\n",
    );
    let has = |bench: &mut Bench, index, at, yes: &[&str], no: &[&str]| {
        bench.goto(index, at);
        let (all, _) = offered(bench);
        for label in yes {
            assert!(
                all.iter().any(|l| l == label),
                "{index} : « {label} » manque : {all:?}"
            );
        }
        for label in no {
            assert!(
                !all.iter().any(|l| l == label),
                "{index} : « {label} » de trop : {all:?}"
            );
        }
    };
    let b = &mut bench;
    has(
        b,
        0,
        0,
        &["Mise en forme ▸", "Lien…", "Transformer en ▸"],
        &[
            "Texte",
            "texte",
            "Modifier le lien…",
            "Modifier la date…",
            "Tâche ▸",
            "Effacer la mise en forme",
        ],
    );
    has(b, 0, 5, &["Modifier la date…", "Jour suivant"], &["Date…"]);
    let link = b.block(0).chars().count() - 1;
    has(
        b,
        0,
        link,
        &["Ouvrir le lien", "Modifier le lien…", "Supprimer le lien"],
        &["Lien…"],
    );
    has(
        b,
        1,
        0,
        &["Monter la section", "Tâche ▸", "Supprimer une étiquette…"],
        &[
            "Monter le bloc",
            "Retirer la date prévue ou l'échéance…",
            "Titre 1",
            "Montrer les tâches à faire",
        ],
    );
    has(
        b,
        2,
        0,
        &["Cocher / décocher", "Imbriquer"],
        &["case", "Monter la section"],
    );
    has(
        b,
        3,
        0,
        &["Désimbriquer", "case"],
        &["Cocher / décocher", "liste à puces"],
    );
    has(b, 4, 0, &["Transformer en ▸"], &["citation"]);
    has(
        b,
        5,
        0,
        &["Changer de langage…"],
        &["Mise en forme ▸", "Transformer en ▸", "Date…"],
    );
    has(
        b,
        6,
        0,
        &["Rangée ▸", "Colonne ▸", "Cellule ▸"],
        &["Transformer en ▸", "Tableau…"],
    );
    has(
        b,
        7,
        0,
        &["Agrandir l'image", "Intégrer l'image"],
        &["Mise en forme ▸", "Lien…"],
    );
    // Grisé : ce qui n'est pas possible à cette place.
    bench.goto(0, 0);
    assert_eq!(offered(&bench).1, ["Monter le bloc"]);
    bench.goto(3, 0);
    assert_eq!(offered(&bench).1, ["Désimbriquer"]);
    bench.goto(7, 0);
    assert_eq!(offered(&bench).1, ["Descendre le bloc"]);
}

/// Un sous-menu s'ouvre, et agit sur la sélection gardée.
#[test]
fn a_selection_is_made_bold_from_the_menu() {
    let mut bench = Bench::with("un mot\n");
    let rect = bench.find("un mot");
    bench.drag(rect.left_center(), rect.right_center() + vec2(20.0, 0.0));
    bench.right_click(rect.center());
    bench.click_on("Mise en forme");
    bench.click_on("Gras");
    bench.settle();
    closed(&bench);
    bench.is("**un mot**\n");
}

#[test]
fn a_link_is_edited_opened_and_copied_from_the_menu() {
    let mut bench = Bench::with("[cible](doc://liste)\n");
    let pos = bench.find("cible").left_center() + vec2(12.0, 0.0);
    bench.right_click(pos);
    assert!(bench.app.pane.is_none(), "clic droit : lien suivi");
    bench.click_on("Copier l'adresse du lien");
    assert_eq!(bench.copied.as_deref(), Some("doc://liste"));
    bench.right_click(pos);
    bench.click_on("Modifier le lien…");
    assert!(matches!(bench.app.prompt, Some(Prompt::Link(_))));
    bench.key(Key::Escape);
    bench.right_click(pos);
    bench.click_on("Ouvrir le lien");
    assert!(matches!(bench.app.pane, Some(Pane::Help(_))));
    bench.is("[cible](doc://liste)\n");
}

/// Une section se déplace et change de niveau avec tout son contenu.
#[test]
fn a_section_moves_from_the_menu_and_the_keyboard() {
    let mut bench = Bench::with("* Un\na\n** Sous\n* Deux\nb\n");
    bench.right_click(bench.find("Deux").left_center() + vec2(12.0, 0.0));
    bench.click_on("Monter la section");
    bench.is("* Deux\nb\n\n* Un\na\n\n** Sous\n");
    bench.write("X");
    assert!(bench.block(0).contains('X'), "{}", bench.text());
    bench.goto(3, 0);
    bench.chord("b m");
    bench.chord("b →");
    assert!(
        bench.text().starts_with("** Un\na\n\n*** Sous\n"),
        "{}",
        bench.text()
    );
    bench.chord("b ←");
    bench.chord("b ←");
    bench.says("Niveau impossible");
    bench.chord("b d");
    bench.chord("b d");
    bench.says("Pas de section de même niveau en dessous");
}

/// La palette met en tête ce qui a un sens au curseur ; une frappe classe
/// d'abord par correspondance.
#[test]
fn the_palette_starts_with_the_actions_of_the_block() {
    let mut bench = Bench::with("* Avant\n* Titre\n\n| a | b |\n\n[cible](doc://liste)\n");
    let first = |bench: &mut Bench, index, typed: &str| {
        bench.goto(index, 1);
        bench.key_with(Key::Space, Modifiers::COMMAND);
        bench.write(typed);
        let Some(Pane::Actions(pane)) = &bench.app.pane else {
            panic!("pas de palette");
        };
        let (command, count) = (pane.command(0).unwrap(), pane.matches.len());
        bench.key(Key::Escape);
        (command, count)
    };
    let every = actions::all().len();
    assert_eq!(first(&mut bench, 1, ""), (Command::CycleSection, every));
    let row = Command::Table(cracotte::ops::TableOp::InsertRow(false));
    assert_eq!(first(&mut bench, 2, "").0, row);
    assert_eq!(first(&mut bench, 1, "monter").0, Command::SectionMove(-1));
    // Grisée dans le menu (première section) : pas mise en avant.
    assert_ne!(first(&mut bench, 0, "monter").0, Command::SectionMove(-1));
    assert_eq!(first(&mut bench, 1, "enreg").0, Command::Save);
    let (link, count) = first(&mut bench, 3, "");
    assert!(matches!(link, Command::FollowLink { .. }));
    assert_eq!(count, every + 2, "ouvrir le lien, copier son adresse");
    // Lancée d'ici, l'action agit bien au curseur.
    bench.goto(3, 1);
    bench.key_with(Key::Space, Modifiers::COMMAND);
    bench.key(Key::Enter);
    assert!(matches!(bench.app.pane, Some(Pane::Help(_))));
}
