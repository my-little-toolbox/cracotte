//! Souris : placer le curseur, cocher, menus, cadre de la fenêtre.

use super::*;

#[test]
fn a_click_puts_the_caret_in_the_text() {
    let mut bench = Bench::with("un\n\ndeux\n");
    let rect = bench.find("deux");
    bench.click(rect.right_center() + vec2(30.0, 0.0));
    assert_eq!(bench.caret(), (1, 4));
    bench.write("!");
    bench.is("un\n\ndeux!\n");
}

/// Un clic dans le vide sous le texte ne perd pas le clavier.
#[test]
fn a_click_below_the_text_keeps_the_keyboard() {
    let mut bench = Bench::with("un\n");
    bench.click(egui::pos2(500.0, 600.0));
    bench.write("X");
    assert!(bench.text().contains('X'), "{}", bench.text());
}

#[test]
fn a_drag_selects_text() {
    let mut bench = Bench::with("un mot\n");
    let rect = bench.find("un mot");
    bench.drag(rect.left_center(), rect.right_center() + vec2(20.0, 0.0));
    assert_eq!(bench.app.buffer().editor.selection, Some((0, 6)));
    bench.frame(vec![Event::Copy]);
    assert_eq!(bench.copied.as_deref(), Some("un mot"));
    bench.write("z");
    bench.is("z\n");
}

#[test]
fn a_checkbox_is_ticked_with_the_mouse() {
    let mut bench = Bench::with("- [ ] faire\n");
    let rect = bench.find("faire");
    let mut x = rect.left();
    while !bench.dirty() && x > 0.0 {
        x -= 4.0;
        bench.click(egui::pos2(x, rect.center().y));
    }
    bench.is("- [x] faire\n");
}

#[test]
fn a_link_is_followed_with_a_click() {
    let mut bench = Bench::with("[aide](doc://liste)\n");
    let pos = bench.find("aide").center();
    bench.frame(vec![Event::ModifiersChanged(Modifiers::COMMAND)]);
    bench.button(pos, true, Modifiers::COMMAND);
    bench.button(pos, false, Modifiers::COMMAND);
    bench.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
    bench.settle();
    assert!(matches!(bench.app.pane, Some(Pane::Help(_))));
    assert!(!bench.dirty());
}

/// Chaque menu s'ouvre et montre ses raccourcis ; Échap rend le clavier.
#[test]
fn every_menu_opens() {
    let mut bench = Bench::with("a\n");
    for (menu, entry) in [
        ("Fichier", "Enregistrer sous…"),
        ("Édition", "Mise en forme"),
        ("Insertion", "Nouveau titre"),
        ("Aller", "Plan du document…"),
        ("Affichage", "Tout replier"),
        ("Agenda", "Agenda de la semaine"),
        ("Aide", "À propos de Cracotte"),
    ] {
        bench.click_on(menu);
        bench.sees(entry);
        bench.key(Key::Escape);
        assert!(!bench.screen().contains(entry), "{menu} resté ouvert");
    }
    bench.write("b");
    bench.is("ba\n");
}

#[test]
fn a_menu_entry_runs_its_command() {
    let mut bench = Bench::with("a\n");
    bench.click_on("Insertion");
    bench.click_on("Nouveau titre");
    bench.write("T");
    bench.is("a\n\n* T\n");
}

#[test]
fn the_pane_is_resized_by_its_bar() {
    let mut bench = Bench::with("a\n");
    bench.chord("h h");
    let grip = bench.app.grip_rect.unwrap();
    let from = grip.right_center() - vec2(20.0, 0.0);
    let height = bench.app.settings.pane_height;
    bench.drag(from, from - vec2(0.0, 80.0));
    let grown = bench.app.settings.pane_height;
    assert!(grown > height + 40.0, "{height} → {grown}");
    assert!(
        bench
            .file("config/preferences.conf")
            .contains("pane_height")
    );
    // La limite : le document garde sa place.
    let from = bench.app.grip_rect.unwrap().right_center() - vec2(20.0, 0.0);
    bench.drag(from, egui::pos2(from.x, 5.0));
    assert!(bench.app.settings.pane_height < SIZE.y - 100.0);
}

#[test]
fn the_wheel_scrolls_a_long_document() {
    let text: String = (0..200).map(|i| format!("ligne {i}\n\n")).collect();
    let mut bench = Bench::with(&text);
    bench.sees("ligne 0");
    let pos = bench.find("ligne 3").center();
    for _ in 0..20 {
        bench.frame(vec![
            Event::PointerMoved(pos),
            Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, -100.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Modifiers::NONE,
            },
        ]);
    }
    for _ in 0..20 {
        bench.settle();
    }
    assert!(bench.app.buffer().scroll.0 > 100.0);
    assert!(!bench.painted.iter().any(|(t, _)| t == "ligne 0"));
    // Le curseur qui bouge ramène la page à lui.
    bench.key(Key::ArrowDown);
    for _ in 0..20 {
        bench.settle();
    }
    bench.sees("ligne 1");
}

#[test]
fn the_window_buttons_ask_the_desktop() {
    let mut bench = Bench::with("a\n");
    let bar = bench.find("doc.crac — Cracotte").center().y;
    bench.click(egui::pos2(SIZE.x - 40.0, bar));
    let asked =
        |bench: &Bench, wanted: fn(&ViewportCommand) -> bool| bench.window.iter().any(wanted);
    assert!(asked(&bench, |c| matches!(
        c,
        ViewportCommand::Minimized(true)
    )));
    bench.click(egui::pos2(SIZE.x - 18.0, bar));
    assert!(asked(&bench, |c| matches!(
        c,
        ViewportCommand::Maximized(true)
    )));
    // Le clavier reste au document.
    bench.write("b");
    bench.is("ba\n");
    // Saisir la barre déplace la fenêtre, un bord la redimensionne.
    bench.button(egui::pos2(400.0, bar), true, Modifiers::NONE);
    bench.frame(vec![Event::PointerMoved(egui::pos2(440.0, bar))]);
    bench.button(egui::pos2(440.0, bar), false, Modifiers::NONE);
    assert!(asked(&bench, |c| matches!(c, ViewportCommand::StartDrag)));
    bench.settle();
    bench.button(egui::pos2(1.0, 400.0), true, Modifiers::NONE);
    bench.frame(vec![Event::PointerMoved(egui::pos2(12.0, 400.0))]);
    bench.button(egui::pos2(12.0, 400.0), false, Modifiers::NONE);
    assert!(asked(&bench, |c| matches!(
        c,
        ViewportCommand::BeginResize(_)
    )));
}

/// Un clic dans une cellule courte y reste : egui viserait la suivante.
#[test]
fn a_click_in_a_table_stays_in_its_cell() {
    let mut bench = Bench::with("| une cellule assez large | b |\n| x | y |\n");
    let rect = bench.find("cellule assez large");
    // Dans la première colonne, loin à droite de « x ».
    let row = rect.height() / 2.0;
    bench.click(egui::pos2(
        rect.left() + rect.width() * 0.6,
        rect.bottom() - row / 2.0,
    ));
    bench.write("Z");
    let text = bench.text();
    let last = text.lines().last().unwrap();
    let first = last.split('|').nth(1).unwrap();
    assert!(first.contains('Z') && first.contains('x'), "{text}");
}

#[test]
fn a_link_in_a_table_is_followed() {
    let mut bench = Bench::with("| [aide](doc://liste) | b |\n");
    let rect = bench.find("aide");
    bench.click(rect.left_center() + vec2(12.0, 0.0));
    assert!(matches!(bench.app.pane, Some(Pane::Help(_))));
    assert!(!bench.dirty());
}

/// Une poignée tirée change la taille écrite, en gardant les proportions.
#[test]
fn an_image_is_resized_by_its_corner() {
    let mut bench = Bench::with("un\n");
    let image = egui::ColorImage::filled([200, 100], egui::Color32::RED);
    bench.frame(vec![Event::PasteImage(std::sync::Arc::new(image))]);
    for _ in 0..5 {
        bench.settle();
    }
    let picture = |bench: &Bench| {
        let blocks = bench.blocks();
        let image = blocks
            .iter()
            .find(|b| b.kind == cracotte::document::Kind::Image);
        cracotte::picture::Picture::read(&image.expect("pas d'image").text).size
    };
    let before = picture(&bench);
    // L'image, sélectionnée : la forme peinte avec sa texture.
    let index = bench
        .blocks()
        .iter()
        .position(|b| b.kind == cracotte::document::Kind::Image)
        .unwrap();
    bench.goto(index, 0);
    let rect = *bench.images.last().expect("aucune image peinte");
    bench.drag(rect.right_bottom(), rect.right_bottom() + vec2(100.0, 50.0));
    let after = picture(&bench).expect("taille non écrite");
    assert_ne!(before, Some(after));
    assert!(after[0] > 200, "{after:?}");
    let ratio = after[0] as f32 / after[1] as f32;
    assert!((ratio - 2.0).abs() < 0.05, "{after:?}");
    assert!(bench.dirty(), "pas modifié");
    let written = cracotte::serialize(&bench.app.buffer().doc);
    assert_eq!(cracotte::serialize(&cracotte::parse(&written)), written);
}

/// La barre de défilement : boutons, fond, curseur.
#[test]
fn the_scrollbar_moves_the_page() {
    let text: String = (0..200).map(|i| format!("ligne {i}\n\n")).collect();
    let mut bench = Bench::with(&text);
    let area = *bench.bars.first().expect("pas de barre");
    let x = area.center().x;
    let at = |bench: &Bench| bench.app.buffer().scroll.0;
    // Fond sous le curseur : une page.
    bench.click(egui::pos2(x, area.bottom() - 60.0));
    bench.settle();
    let page = at(&bench);
    assert!(page > 300.0, "{page}");
    // Bouton du bas, puis du haut : une ligne.
    bench.click(egui::pos2(x, area.bottom() - 8.0));
    bench.settle();
    let line = at(&bench);
    assert!(line > page && line < page + 100.0, "{page} → {line}");
    bench.click(egui::pos2(x, area.top() + 8.0));
    bench.settle();
    assert!((at(&bench) - page).abs() < 1.0);
    // Maintenu, il recommence.
    let down = egui::pos2(x, area.bottom() - 8.0);
    bench.button(down, true, Modifiers::NONE);
    for _ in 0..90 {
        bench.frame(Vec::new());
    }
    bench.button(down, false, Modifiers::NONE);
    bench.settle();
    assert!(at(&bench) > page + 3.0 * (line - page), "{}", at(&bench));
    // Fond au-dessus du curseur : une page en arrière ; puis le curseur
    // tiré jusqu'en bas montre la fin.
    for _ in 0..10 {
        bench.click(egui::pos2(x, area.top() + 24.0));
    }
    bench.settle();
    assert!(at(&bench) < page);
    bench.drag(
        egui::pos2(x, area.top() + 24.0),
        egui::pos2(x, area.bottom()),
    );
    bench.settle();
    bench.sees("ligne 199");
    assert!(!bench.dirty());
}

/// Le bouton de menu du cadre : réduire, puis fermer, qui demande d'abord
/// pour un document modifié.
#[test]
fn the_window_menu_minimizes_and_closes() {
    let mut bench = Bench::with("a\n");
    bench.write("b");
    let button = egui::pos2(16.0, bench.find("doc.crac").center().y);
    bench.click(button);
    bench.sees("Restaurer");
    bench.click_on("Réduire");
    assert!(bench.window.contains(&ViewportCommand::Minimized(true)));
    bench.click(button);
    bench.click_on("Fermer");
    assert!(!bench.closed());
    assert!(bench.app.prompt.is_some(), "rien n'est demandé");
    bench.key(Key::Escape);
    bench.is("ba\n");
}

#[test]
fn a_theme_is_chosen_in_the_menu() {
    let mut bench = Bench::with("a\n");
    bench.click_on("Affichage");
    bench.click_on("Thème");
    bench.click_on("CDE Solaris");
    assert_eq!(bench.app.settings.theme, cracotte::theme::Theme::Solaris);
    assert!(
        bench
            .file("config/preferences.conf")
            .contains("cde/solaris")
    );
}
