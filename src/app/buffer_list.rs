//! Liste des documents ouverts, dans le buffer du bas (comme `C-x C-b`
//! dans Emacs) : texte riche en lecture seule. Un clic sur un document, ou
//! ↑/↓ puis Entrée, bascule dessus. Ouverte par Ctrl+F l.

use cracotte::style;
use cracotte::theme::DocTheme;
use eframe::egui::text::LayoutJob;
use eframe::egui::{FontId, TextFormat, Ui};

use super::buffers::Buffer;
use super::list;

/// Dessine la liste ; renvoie l'indice du document cliqué. `follow` : faire
/// défiler jusqu'à la ligne choisie (elle vient de changer au clavier).
pub fn show(
    ui: &mut Ui,
    buffers: &[Buffer],
    active: usize,
    selected: usize,
    follow: bool,
    theme: &DocTheme,
) -> Option<usize> {
    list::heading(ui, "Documents ouverts", None, theme);

    let mut clicked = None;
    let font = FontId::proportional(style::TEXT_SIZE);
    for (index, buffer) in buffers.iter().enumerate() {
        let mut job = LayoutJob::default();
        let current = index == active;
        let marker = if current { "» " } else { "   " };
        let name_color = if current { theme.level(1) } else { theme.text };
        job.append(marker, 0.0, TextFormat::simple(font.clone(), name_color));
        if buffer.is_dirty() {
            job.append("*", 0.0, TextFormat::simple(font.clone(), theme.todo));
        }
        job.append(
            &buffer.file_name(),
            0.0,
            TextFormat::simple(font.clone(), name_color),
        );
        let place = buffer
            .path
            .as_deref()
            .and_then(|p| p.parent())
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "jamais enregistré".to_owned());
        job.append(
            &place,
            style::TEXT_SIZE * 1.5,
            TextFormat::simple(list::small_font(), theme.done_text),
        );
        let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
        let height = galley.size().y + 2.0 * list::ROW_PADDING.y;
        let (rect, response) = list::row(ui, height, index == selected, follow, theme);
        ui.painter()
            .galley(rect.left_top() + list::ROW_PADDING, galley, theme.text);
        if response.clicked() {
            clicked = Some(index);
        }
    }
    clicked
}
