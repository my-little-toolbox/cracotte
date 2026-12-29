//! L'AppImage dans le menu du bureau (Ctrl+H i) : tout s'écrit dans le
//! dossier de l'essai.

use super::*;
use crate::app::desktop::Desktop;

const LAUNCHER: &str = "share/applications/cracotte.desktop";
const FILES: [&str; 4] = [
    LAUNCHER,
    "share/icons/hicolor/scalable/apps/cracotte.svg",
    "share/icons/hicolor/scalable/mimetypes/application-x-cracotte.svg",
    "share/mime/packages/cracotte.xml",
];

/// Démarre comme depuis l'AppImage `name` du dossier de l'essai.
fn run_from(bench: &mut Bench, name: &str, open: &[&str]) {
    std::fs::write(bench.path(name), "").unwrap();
    bench.restart(open);
    bench.app.desktop = Some(Desktop::new(bench.path(name), bench.path("share")));
    bench.app.check_desktop();
    bench.settle();
}

fn exec(bench: &Bench, name: &str) -> String {
    format!("Exec=\"{}\" %F\n", bench.path(name).display())
}

#[test]
fn the_first_start_offers_the_launcher() {
    let mut bench = Bench::empty();
    run_from(&mut bench, "a b.AppImage", &[]);
    bench.sees("Ajouter Cracotte au menu du bureau ?");
    bench.write("a");
    bench.says("est dans le menu du bureau");
    for file in FILES {
        assert!(bench.path(file).is_file(), "{file}");
    }
    let launcher = bench.file(LAUNCHER);
    assert!(launcher.contains(&exec(&bench, "a b.AppImage")));
    let program = bench.path("a b.AppImage");
    assert!(launcher.contains(&format!("\nTryExec={}\n", program.display())));
    assert!(launcher.contains("\nMimeType=application/x-cracotte;\n"));
    // Plus de question ensuite.
    run_from(&mut bench, "a b.AppImage", &[]);
    assert!(bench.app.prompt.is_none());

    bench.chord("h i");
    bench.sees("Retirer Cracotte du menu du bureau ?");
    bench.write("r");
    for file in FILES {
        assert!(!bench.path(file).exists(), "{file}");
    }
    run_from(&mut bench, "a b.AppImage", &[]);
    assert!(bench.app.prompt.is_none());
}

#[test]
fn later_asks_again_and_never_does_not() {
    let mut bench = Bench::empty();
    run_from(&mut bench, "a.AppImage", &[]);
    bench.key(Key::Escape);
    bench.says("n'a pas changé");
    run_from(&mut bench, "a.AppImage", &[]);
    assert!(bench.app.prompt.is_some());
    bench.write("n");
    bench.says("Ctrl+H i pour y ajouter");
    run_from(&mut bench, "a.AppImage", &[]);
    assert!(bench.app.prompt.is_none());
    assert!(!bench.path("share").exists());
}

/// La question ne prend pas pour réponse ce qu'on tape dans un document.
#[test]
fn nothing_is_asked_over_a_document() {
    let mut bench = Bench::with("Texte\n");
    run_from(&mut bench, "a.AppImage", &["doc.crac"]);
    assert!(bench.app.prompt.is_none());
}

#[test]
fn the_launcher_follows_a_moved_appimage_only() {
    let mut bench = Bench::empty();
    run_from(&mut bench, "a.AppImage", &[]);
    bench.write("a");
    // Une autre AppImage, qu'on essaie : le menu reste à la première.
    run_from(&mut bench, "b.AppImage", &[]);
    assert!(bench.app.prompt.is_none());
    assert!(bench.file(LAUNCHER).contains(&exec(&bench, "a.AppImage")));
    // La première a été déplacée.
    std::fs::remove_file(bench.path("a.AppImage")).unwrap();
    std::fs::write(bench.path(FILES[1]), "ancienne icône").unwrap();
    run_from(&mut bench, "b.AppImage", &[]);
    assert!(bench.file(LAUNCHER).contains(&exec(&bench, "b.AppImage")));
    assert!(bench.file(FILES[1]).contains("<svg"));
}

#[test]
fn a_launcher_from_elsewhere_is_replaced_only_when_asked() {
    let mut bench = Bench::empty();
    let foreign = "[Desktop Entry]\nExec=\"/home/moi/.local/bin/cracotte\" %F\n";
    std::fs::create_dir_all(bench.path("share/applications")).unwrap();
    std::fs::write(bench.path(LAUNCHER), foreign).unwrap();
    run_from(&mut bench, "a.AppImage", &[]);
    bench.sees("a déjà un lanceur de Cracotte");
    bench.write("p");
    assert_eq!(bench.file(LAUNCHER), foreign);
    bench.chord("h i");
    bench.write("r");
    assert!(bench.file(LAUNCHER).contains(&exec(&bench, "a.AppImage")));
}

#[test]
fn what_prevents_it_is_told() {
    let mut bench = Bench::empty();
    bench.chord("h i");
    bench.says("Seule l'AppImage");
    // Un nom qui casserait Exec= : rien n'est proposé ni écrit.
    run_from(&mut bench, "50%.AppImage", &[]);
    assert!(bench.app.prompt.is_none());
    bench.chord("h i");
    bench.write("a");
    bench.says("caractère non pris en charge");
    assert!(!bench.path("share").exists());
    // Le dossier ne peut pas être créé.
    std::fs::write(bench.path("share"), "").unwrap();
    run_from(&mut bench, "a.AppImage", &[]);
    bench.chord("h i");
    bench.write("r");
    bench.says("ne peut pas être écrit");
}
