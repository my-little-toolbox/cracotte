//! Page d'accueil, comme celle de Vim : affichée à la place du document
//! quand Cracotte démarre sans fichier, jusqu'à Échap, qui laisse place au
//! nouveau document. Au centre de la zone de texte : le logo, le nom de
//! l'application aux couleurs de l'arc-en-ciel, sa version, les derniers
//! fichiers ouverts (numérotés : leur chiffre ou un clic les ouvre), et
//! l'invitation à appuyer sur Échap.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use cracotte::style;
use cracotte::theme::DocTheme;
use eframe::egui::{
    self, Align2, FontId, Galley, Rect, Vec2, pos2,
    text::{LayoutJob, TextFormat},
};

/// Nom affiché sous le logo, en majuscules.
const NAME: &str = "CRACOTTE";

/// Dessine la page dans toute la place de `ui` ; rend le fichier récent
/// cliqué (son indice dans `recent`).
pub fn show(
    ui: &mut egui::Ui,
    logo: Option<&egui::TextureHandle>,
    theme: &DocTheme,
    recent: &[PathBuf],
) -> Option<usize> {
    let area = ui.max_rect();
    ui.painter().rect_filled(area, 0.0, theme.background);
    ui.advance_cursor_after_rect(area);

    // Le logo suit la taille de la fenêtre, sans dépasser sa résolution.
    let side = (area.height().min(area.width()) * 0.26).clamp(56.0, 192.0);
    let logo_side = if logo.is_some() { side } else { 0.0 };
    let size = (side * 0.3).clamp(style::TEXT_SIZE * 1.6, style::TEXT_SIZE * 3.6);
    let layout = |job: LayoutJob| ui.painter().layout_job(job);
    let plain = |text: &str, color| {
        LayoutJob::simple_singleline(
            text.to_owned(),
            FontId::proportional(style::TEXT_SIZE),
            color,
        )
    };

    let name = layout(name_job(theme, size));
    let version = layout(plain(
        &format!("version {}", env!("CARGO_PKG_VERSION")),
        theme.directive,
    ));
    let heading = layout(LayoutJob::simple_singleline(
        "Fichiers récents".to_owned(),
        style::font(cracotte::document::Kind::Heading(3), theme),
        theme.level(1),
    ));
    let rows: Vec<Arc<Galley>> = recent
        .iter()
        .enumerate()
        .map(|(i, file)| layout(row_job(i + 1, file, theme)))
        .collect();
    let hint = layout(plain(
        "Appuyez sur Échap pour éditer un nouveau document.",
        theme.directive,
    ));

    let line = style::TEXT_SIZE * 1.7;
    let gap = style::TEXT_SIZE * 1.6;
    let list_height = if rows.is_empty() {
        0.0
    } else {
        heading.size().y + style::TEXT_SIZE * 0.5 + rows.len() as f32 * line + gap
    };
    let height = logo_side
        + size * 0.4
        + name.size().y
        + version.size().y
        + gap
        + list_height
        + hint.size().y;

    let center = area.center().x;
    let mut y = (area.center().y - height / 2.0).max(area.top() + style::TEXT_SIZE);
    if let Some(logo) = logo {
        let rect = Rect::from_center_size(pos2(center, y + side / 2.0), Vec2::splat(side));
        egui::Image::new(logo).paint_at(ui, rect);
        y += side + size * 0.4;
    }
    let centered = |galley: Arc<Galley>, y: &mut f32| {
        let at = Align2::CENTER_TOP.anchor_size(pos2(center, *y), galley.size());
        *y += galley.size().y;
        ui.painter().galley(at.min, galley, theme.text);
    };
    centered(name, &mut y);
    centered(version, &mut y);
    y += gap;

    let mut clicked = None;
    if !rows.is_empty() {
        centered(heading, &mut y);
        y += style::TEXT_SIZE * 0.5;
        // Les lignes s'alignent à gauche dans une colonne centrée.
        let width = rows.iter().map(|g| g.size().x).fold(0.0, f32::max);
        let left = center - width / 2.0;
        for (i, row) in rows.into_iter().enumerate() {
            let rect = Rect::from_min_size(pos2(left, y), Vec2::new(width, line))
                .expand2(Vec2::new(style::TEXT_SIZE * 0.6, 0.0));
            let response = ui.interact(
                rect,
                ui.scope_id().with(("récent", i)),
                egui::Sense::click(),
            );
            if response.hovered() {
                ui.painter().rect_filled(rect, 2.0, theme.selection);
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if response.clicked() {
                clicked = Some(i);
            }
            let top = y + (line - row.size().y) / 2.0;
            ui.painter().galley(pos2(left, top), row, theme.text);
            y += line;
        }
        y += gap;
    }
    centered(hint, &mut y);
    clicked
}

/// Le nom, une couleur par lettre, un peu espacé.
fn name_job(theme: &DocTheme, size: f32) -> LayoutJob {
    let colors = theme.rainbow(NAME.chars().count());
    let mut job = LayoutJob::default();
    for (letter, color) in NAME.chars().zip(colors) {
        let format = TextFormat {
            font_id: FontId::proportional(size),
            color,
            extra_letter_spacing: size * 0.12,
            ..Default::default()
        };
        job.append(&letter.to_string(), 0.0, format);
    }
    job
}

/// « 1  notes.crac   ~/dev/notes » : le chiffre à taper, le nom, le dossier.
fn row_job(number: usize, file: &Path, theme: &DocTheme) -> LayoutJob {
    let font = FontId::proportional(style::TEXT_SIZE);
    let format = |color| TextFormat::simple(font.clone(), color);
    let name = file
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let dir = file.parent().map_or_else(String::new, shown_dir);
    let mut job = LayoutJob::default();
    job.append(&number.to_string(), 0.0, format(theme.priority));
    job.append(&name, style::TEXT_SIZE * 1.2, format(theme.link));
    job.append(&dir, style::TEXT_SIZE * 1.6, format(theme.directive));
    job
}

/// Dossier, `~` pour le dossier personnel.
fn shown_dir(dir: &Path) -> String {
    if let Some(home) = super::file_browser::home()
        && let Ok(rest) = dir.strip_prefix(&home)
    {
        return if rest.as_os_str().is_empty() {
            "~".to_owned()
        } else {
            format!("~/{}", rest.display())
        };
    }
    dir.display().to_string()
}
