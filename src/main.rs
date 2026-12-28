//! Cracotte : prise de notes à la manière du mode Org d'Emacs, habillée
//! façon CDE.

mod app;
mod icon;

use std::path::PathBuf;

use app::CracotteApp;

/// Identifiant de la fenêtre : doit être le nom du lanceur
/// `packaging/linux/cracotte.desktop` et de l'icône installée, pour que le
/// bureau les associe.
const APP_ID: &str = "cracotte";

fn main() -> eframe::Result {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    // `cracotte --version` : `0.2.0`, ou `0.2.0-dev+314c2c0`.
    if args.first().is_some_and(|a| a == "--version") {
        println!("cracotte {}", app::version_text());
        return Ok(());
    }
    // `cracotte --site dossier [sortie]` : publie le site, sans fenêtre.
    if args.first().is_some_and(|a| a == "--site") {
        std::process::exit(publish_site(&args[1..]));
    }
    // `cracotte --deploy dossier` : le met en ligne, sans fenêtre.
    if args.first().is_some_and(|a| a == "--deploy") {
        let [_, src] = args.as_slice() else {
            eprintln!("usage : cracotte --deploy dossier");
            std::process::exit(2);
        };
        std::process::exit(app::deploy_from_terminal(src));
    }
    // Documents à ouvrir : `cargo run -- a.crac b.crac` (créés s'ils
    // n'existent pas).
    let paths: Vec<PathBuf> = args.into_iter().map(PathBuf::from).collect();

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Cracotte")
            .with_app_id(APP_ID)
            // Le cadre de la fenêtre est celui de CDE (`app/window_frame.rs`).
            .with_decorations(false)
            .with_icon(icon::window_icon())
            .with_inner_size([1100.0, 700.0])
            .with_min_inner_size([520.0, 320.0]),
        ..Default::default()
    };

    app::clean_updates();
    let result = eframe::run_native(
        APP_ID,
        options,
        Box::new(|cc| Ok(Box::new(CracotteApp::new(cc, paths)))),
    );
    app::restart_if_asked();
    result
}

/// `--site dossier [sortie]` : site statique du dossier (`cracotte::site`),
/// dans `dossier/public` par défaut, aux couleurs du thème des préférences.
/// Code de sortie : 0 si tout s'est
/// publié, 1 avec des avertissements, 2 en cas d'échec.
fn publish_site(args: &[std::ffi::OsString]) -> i32 {
    let (src, out) = match args {
        [src] => (
            PathBuf::from(src),
            PathBuf::from(src).join(cracotte::site::OUTPUT),
        ),
        [src, out] => (PathBuf::from(src), PathBuf::from(out)),
        _ => {
            eprintln!("usage : cracotte --site dossier [sortie]");
            return 2;
        }
    };
    match cracotte::site::build(&src, &out, app::current_theme()) {
        Ok(report) => {
            for warning in &report.warnings {
                eprintln!("attention : {warning}");
            }
            println!(
                "{} pages publiées dans {} ({} fichiers écrits).",
                report.pages,
                report.out.display(),
                report.written
            );
            i32::from(!report.warnings.is_empty())
        }
        Err(e) => {
            eprintln!("cracotte : {e}");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::APP_ID;

    #[test]
    fn desktop_entry_matches_the_window_app_id() {
        let entry = include_str!("../packaging/linux/cracotte.desktop");
        let value = |key: &str| {
            entry
                .lines()
                .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
        };
        assert_eq!(value("StartupWMClass"), Some(APP_ID));
        assert_eq!(value("Icon"), Some(APP_ID));
        // install.sh remplace cette ligne : elle doit garder cette forme.
        assert_eq!(value("Exec"), Some("cracotte %F"));
        // Le type déclaré par le lanceur est celui que définit le paquet MIME,
        // pour l'extension des documents.
        let mime = include_str!("../packaging/linux/cracotte-mime.xml");
        assert_eq!(value("MimeType"), Some("application/x-cracotte;"));
        assert!(mime.contains(r#"<mime-type type="application/x-cracotte">"#));
        assert!(mime.contains(&format!(r#"<glob pattern="*.{}"/>"#, cracotte::EXTENSION)));
    }
}
