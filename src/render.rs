//! Rendu d'un document en lecture seule, même apparence que l'éditeur :
//! c'est la partie qu'une autre application egui (Wasabi) intègre pour un
//! aperçu. Seuls les titres (repli) et les liens réagissent : un clic sur
//! un lien renvoie sa cible, que l'appelant ouvre comme il l'entend.

use std::collections::BTreeSet;

use egui::{Label, Sense, Ui, Vec2, vec2};

use crate::document::{BlockId, Document, Kind, Progress};
use crate::style;
use crate::theme::DocTheme;

/// État visuel du rendu, à garder d'une image à l'autre.
#[derive(Debug, Clone, Default)]
pub struct ViewState {
    /// Titres repliés.
    pub folded: BTreeSet<BlockId>,
}

/// Une ligne affichée : bloc, avancement de sa section s'il est un titre,
/// et s'il est replié.
pub(crate) struct Visible {
    pub index: usize,
    pub progress: Option<Progress>,
    pub folded: bool,
}

/// Blocs visibles (sections repliées et directives exclues), dans l'ordre.
pub(crate) fn visible(doc: &Document, folded: &BTreeSet<BlockId>) -> Vec<Visible> {
    let mut out = Vec::new();
    let mut hidden_until = 0;
    for (index, block) in doc.blocks.iter().enumerate() {
        if index < hidden_until || !block.kind.is_text() {
            continue;
        }
        let section = doc.section(index);
        let is_folded = section.is_some() && folded.contains(&block.id);
        if let Some(section) = section.filter(|_| is_folded) {
            hidden_until = section.end;
        }
        out.push(Visible {
            index,
            progress: section.map(|s| doc.progress(s)),
            folded: is_folded,
        });
    }
    out
}

/// Dessine le document dans `ui` (sans défilement : à l'appelant de le
/// placer dans une zone qui défile, et dans `style::frame`). Renvoie la
/// cible du lien cliqué, s'il y en a un.
pub fn show(
    ui: &mut Ui,
    doc: &Document,
    theme: &DocTheme,
    state: &mut ViewState,
) -> Option<String> {
    let mut followed = None;
    ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
    if !doc.title.is_empty() {
        let job = egui::text::LayoutJob::simple_singleline(
            doc.title.clone(),
            style::title_font(),
            theme.title,
        );
        ui.add(Label::new(job).wrap());
        ui.add_space(style::TEXT_SIZE);
    }
    let mut previous = None;
    for line in visible(doc, &state.folded) {
        let block = &doc.blocks[line.index];
        ui.add_space(style::space_before(block.kind, previous));
        previous = Some(block.kind);
        ui.horizontal_top(|ui| {
            ui.add_space(style::indent(block.kind));
            let size = style::marker_size(block.kind);
            match block.kind {
                Kind::Heading(_) => {
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::splat(size), Sense::click());
                    let color = style::color(block.kind, theme);
                    style::fold_arrow(ui.painter(), rect, line.folded, color);
                    if response.clicked() {
                        toggle(&mut state.folded, block.id);
                    }
                }
                Kind::Item { checked, .. } => {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
                    style::checkbox(ui.painter(), rect, checked, false, theme);
                }
                _ => {}
            }
            // Mise en page faite ici, à la largeur restante : dans une rangée
            // horizontale, un `Label` ne revient pas à la ligne de lui-même.
            let progress = line
                .progress
                .and_then(|p| style::progress_job(p, block.kind, theme))
                .map(|job| ui.ctx().fonts_mut(|f| f.layout_job(job)));
            let reserved = progress.as_ref().map_or(0.0, |g| g.size().x + 8.0);
            let width = (ui.available_width() - reserved).max(40.0);
            let job = style::job(&block.text, block.kind, &block.links, theme, width);
            let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
            let response = ui.add(Label::new(galley.clone()).sense(Sense::click()));
            let hovered = response
                .hover_pos()
                .and_then(|pos| style::link_at(&galley, &block.links, pos - response.rect.min));
            if let Some(link) = hovered {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                if response.clicked() {
                    followed = Some(link.target.clone());
                }
            } else if matches!(block.kind, Kind::Heading(_)) && response.clicked() {
                toggle(&mut state.folded, block.id);
            }
            if let Some(galley) = progress {
                ui.add(Label::new(galley));
            }
        });
    }
    followed
}

pub(crate) fn toggle(folded: &mut BTreeSet<BlockId>, id: BlockId) {
    if !folded.remove(&id) {
        folded.insert(id);
    }
}
