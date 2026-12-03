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
    // Documents à ouvrir : `cargo run -- a.crac b.crac` (créés s'ils
    // n'existent pas).
    let paths: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Cracotte")
            .with_app_id(APP_ID)
            .with_icon(icon::window_icon())
            .with_inner_size([1100.0, 700.0])
            .with_min_inner_size([520.0, 320.0]),
        ..Default::default()
    };

    eframe::run_native(
        APP_ID,
        options,
        Box::new(|cc| Ok(Box::new(CracotteApp::new(cc, paths)))),
    )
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
