//! Liste des documents ouverts, dans le buffer du bas (comme `C-x C-b`
//! dans Emacs) : texte riche en lecture seule. Un clic sur un document, ou
//! ↑/↓ puis Entrée, bascule dessus. Ouverte par Ctrl+F l.

use cracotte::style;
use cracotte::theme::DocTheme;
use eframe::egui::text::LayoutJob;
use eframe::egui::{FontId, Label, Sense, TextFormat, Ui, vec2};

use super::buffers::Buffer;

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
    ui.add(Label::new(LayoutJob::simple_singleline(
        "Documents ouverts".to_owned(),
        style::title_font(),
        theme.title,
    )));
    ui.add_space(style::TEXT_SIZE * 0.6);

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
            TextFormat::simple(
                FontId::proportional(style::TEXT_SIZE * 0.85),
                theme.done_text,
            ),
        );
        let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
        let height = galley.size().y + 6.0;
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
        if index == selected {
            ui.painter().rect_filled(rect, 0.0, theme.selection);
            if follow {
                ui.scroll_to_rect(rect, None);
            }
        } else if response.hovered() {
            ui.painter()
                .rect_filled(rect, 0.0, theme.selection.gamma_multiply(0.35));
        }
        ui.painter()
            .galley(rect.left_top() + vec2(4.0, 3.0), galley, theme.text);
        if response.clicked() {
            clicked = Some(index);
        }
    }
    clicked
}
