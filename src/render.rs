//! Rendu d'un document en lecture seule, même apparence que l'éditeur :
//! c'est la partie qu'une autre application egui (Wasabi) intègre pour un
//! aperçu. Seuls les titres (repli) et les liens réagissent : un clic sur
//! un lien renvoie sa cible, que l'appelant ouvre comme il l'entend. États
//! (À FAIRE, FAIT), priorités, avancements, étiquettes (badges) et dates
//! s'affichent comme dans l'éditeur.

use egui::{Label, Sense, Ui, Vec2};

use crate::document::{Document, Kind, Marker, Progress};
use crate::fold::{self, Folds};
use crate::picture::{self, Picture};
use crate::style;
use crate::theme::DocTheme;

/// État visuel du rendu, à garder d'une image à l'autre.
#[derive(Debug, Clone, Default)]
pub struct ViewState {
    /// Ce qui est replié.
    pub folded: Folds,
    /// Dossier du document : une image liée par un chemin relatif part de
    /// là.
    pub base_dir: Option<std::path::PathBuf>,
}

/// Une ligne affichée : bloc, avancement (de sa section s'il est un titre,
/// des cases qui en dépendent s'il est une case), s'il est replié, et pour
/// une case, si elle est en partie faite.
pub(crate) struct Visible {
    pub index: usize,
    pub progress: Option<Progress>,
    pub folded: bool,
    pub partial: bool,
    /// Niveau du titre dont la section contient le bloc (retrait).
    pub section: Option<usize>,
}

impl Visible {
    /// `[2/5]` ou `[40%]` après le bloc, mis en page.
    pub fn progress_galley(
        &self,
        ui: &Ui,
        doc: &Document,
        theme: &DocTheme,
    ) -> Option<std::sync::Arc<egui::Galley>> {
        let block = &doc.blocks[self.index];
        let job = style::progress_job(self.progress?, block.task.percent, block.kind, theme)?;
        Some(ui.ctx().fonts_mut(|f| f.layout_job(job)))
    }

    /// Étiquettes d'un titre, héritées comprises, en badges.
    pub fn badges(&self, ui: &Ui, doc: &Document, theme: &DocTheme) -> style::Badges {
        let block = &doc.blocks[self.index];
        let inherited = if matches!(block.kind, Kind::Heading(_)) {
            doc.inherited_tags(self.index)
        } else {
            Vec::new()
        };
        style::Badges::new(ui, &inherited, &block.tags, block.kind, theme)
    }

    /// Dates d'un titre (prévu, échéance), mises en page pour la ligne
    /// sous lui.
    pub fn planning_galley(
        &self,
        ui: &Ui,
        doc: &Document,
        today: crate::date::Date,
        theme: &DocTheme,
    ) -> Option<std::sync::Arc<egui::Galley>> {
        let job = style::planning_job(&doc.blocks[self.index], today, theme)?;
        Some(ui.ctx().fonts_mut(|f| f.layout_job(job)))
    }

    /// État et priorité (en pastille) devant un titre, mis en page.
    pub fn task_label(
        &self,
        ui: &Ui,
        doc: &Document,
        theme: &DocTheme,
    ) -> Option<style::TaskLabel> {
        let block = &doc.blocks[self.index];
        style::TaskLabel::new(ui, block.task, block.kind, theme)
    }
}

/// Blocs visibles (sections repliées, texte caché des titres exclus), dans
/// l'ordre. Les instructions (`@…`) n'en sont que si `directives` (Ctrl+D
/// @) : celles d'un titre replié restent sous lui.
pub(crate) fn visible(doc: &Document, folded: &Folds, directives: bool) -> Vec<Visible> {
    let mut out = Vec::new();
    // Blocs cachés par un repli : `début..fin`.
    let mut hidden = 0..0;
    // Niveau du dernier titre rencontré, caché ou non.
    let mut level = None;
    for (index, block) in doc.blocks.iter().enumerate() {
        let section_level = level;
        if let Kind::Heading(l) = block.kind {
            level = Some(l);
        }
        if hidden.contains(&index) {
            continue;
        }
        if !block.kind.is_selectable() {
            if directives {
                out.push(Visible {
                    index,
                    progress: None,
                    folded: false,
                    partial: false,
                    section: section_level,
                });
            }
            continue;
        }
        let section = doc.section(index);
        let is_folded = section.is_some() && folded.sections.contains(&block.id);
        // Les instructions du titre restent visibles sous lui.
        let start = if directives {
            doc.attached_end(index)
        } else {
            index + 1
        };
        if let Some(section) = section.filter(|_| is_folded) {
            hidden = start..section.end;
        } else if section.is_some() && folded.bodies.contains(&block.id) {
            hidden = start..fold::body_end(doc, index);
        }
        let (progress, partial) = match block.kind {
            Kind::Item { checked, depth, .. } => {
                // Une case qui en dépend, même plus bas, est cochée.
                let below = doc.blocks[index + 1..]
                    .iter()
                    .filter(|b| !b.kind.is_local())
                    .map_while(|b| match b.kind {
                        Kind::Item {
                            checked, depth: d, ..
                        } if d > depth => Some(checked),
                        _ => None,
                    })
                    .any(|c| c);
                (Some(doc.item_progress(index)), !checked && below)
            }
            _ => (section.map(|s| doc.progress(s)), false),
        };
        out.push(Visible {
            index,
            progress,
            folded: is_folded,
            partial,
            section: section_level,
        });
    }
    out
}

/// Une image, à sa taille (réduite à la largeur de la page).
fn image(ui: &mut Ui, doc: &Document, line: &Visible, theme: &DocTheme, state: &ViewState) {
    let picture = Picture::read(&doc.blocks[line.index].text);
    let loaded = picture::load(ui.ctx(), doc, &picture, state.base_dir.as_deref());
    ui.horizontal_top(|ui| {
        ui.add_space(style::indent(
            Kind::Image,
            line.section,
            ui.spacing().item_spacing.x,
            theme,
        ));
        let max_width = ui.available_width();
        match loaded {
            Ok(loaded) => {
                let size = picture.size.unwrap_or(loaded.size);
                let shown = style::image_size(size, theme, max_width);
                ui.add(egui::Image::new(&loaded.texture).fit_to_exact_size(shown));
            }
            Err(message) => {
                let shown = style::missing_image_size(theme, max_width);
                let (rect, _) = ui.allocate_exact_size(shown, Sense::hover());
                style::missing_image(ui.painter(), rect, &message, theme);
            }
        }
    });
}

/// Un bloc de code, coloré, sur son fond, sur toute la largeur.
fn code(ui: &mut Ui, block: &crate::document::Block, line: &Visible, theme: &DocTheme) {
    ui.horizontal_top(|ui| {
        ui.add_space(style::indent(
            Kind::Code,
            line.section,
            ui.spacing().item_spacing.x,
            theme,
        ));
        let width = (ui.available_width() - style::code_margin(theme)).max(style::MIN_TEXT_WIDTH);
        let frame = style::code_frame(theme).show(ui, |ui| {
            let job = style::code_job(&block.text, &block.lang, theme, width);
            let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(width, galley.size().y), Sense::hover());
            ui.painter().galley(rect.min, galley, theme.code_text);
        });
        style::code_label(ui.painter(), frame.response.rect, &block.lang, theme);
    });
}

/// Un tableau, en colonnes sur sa trame, comme dans l'éditeur. Renvoie la
/// cible du lien cliqué.
fn table(
    ui: &mut Ui,
    block: &crate::document::Block,
    line: &Visible,
    theme: &DocTheme,
) -> Option<String> {
    let mut followed = None;
    ui.horizontal_top(|ui| {
        ui.add_space(style::indent(
            Kind::Table,
            line.section,
            ui.spacing().item_spacing.x,
            theme,
        ));
        let job = style::job(
            &block.text,
            Kind::Table,
            Default::default(),
            (&block.links, &block.stamps, &block.marks),
            theme,
            f32::INFINITY,
        );
        let (job, layout) = style::table_job(ui.ctx(), &block.table, job, theme);
        let bold = style::bold_galley(ui.ctx(), &job, &block.marks);
        let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
        let size = egui::vec2(layout.width(), galley.size().y);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let painter = ui.painter();
        painter.extend(style::table_grid(
            &galley,
            rect.min,
            &layout,
            (&block.table, &block.links),
            theme,
        ));
        painter.galley(rect.min, galley.clone(), theme.text);
        if let Some(bold) = bold {
            painter.galley(rect.min + style::bold_offset(theme), bold, theme.text);
        }
        let hovered = response
            .hover_pos()
            .and_then(|pos| style::link_at(&galley, &block.links, pos - rect.min));
        if let Some(link) = hovered {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if response.clicked() {
                followed = Some(link.target.clone());
            }
        }
    });
    followed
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
    let today = crate::date::Date::today();
    ui.spacing_mut().item_spacing = style::ITEM_SPACING;
    if !doc.title.is_empty() {
        let job = egui::text::LayoutJob::simple_singleline(
            doc.title.clone(),
            style::title_font(theme),
            theme.title,
        );
        ui.add(Label::new(job).wrap());
        ui.add_space(theme.text_size);
    }
    let mut previous = None;
    for line in visible(doc, &state.folded, false) {
        let block = &doc.blocks[line.index];
        ui.add_space(style::space_before(block.kind, previous, theme));
        previous = Some(block.kind);
        if block.kind == Kind::Image {
            image(ui, doc, &line, theme, state);
            continue;
        }
        if block.kind == Kind::Code {
            code(ui, block, &line, theme);
            continue;
        }
        if block.kind == Kind::Table {
            if let Some(target) = table(ui, block, &line, theme) {
                followed = Some(target);
            }
            continue;
        }
        ui.horizontal_top(|ui| {
            ui.add_space(style::indent(
                block.kind,
                line.section,
                ui.spacing().item_spacing.x,
                theme,
            ));
            let size = style::marker_size(block.kind, theme);
            match block.kind {
                Kind::Heading(_) => {
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::splat(size), Sense::click());
                    let color = style::color(block.kind, theme);
                    style::fold_arrow(ui.painter(), rect, line.folded, color);
                    if response.clicked() {
                        state.folded.toggle(block.id);
                    }
                }
                Kind::Item {
                    marker: Marker::Bullet | Marker::Number | Marker::Dialogue,
                    ..
                } => {
                    let number = doc.item_number(line.index);
                    if let Some(mark) = style::ListMark::new(ui, block.kind, number, theme) {
                        let (rect, _) = ui.allocate_exact_size(mark.size(theme), Sense::hover());
                        mark.paint(ui.painter(), rect, theme);
                    }
                }
                Kind::Item { checked, .. } => {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
                    style::checkbox(ui.painter(), rect, (checked, line.partial), false, theme);
                }
                _ => {}
            }
            if let Some(label) = line.task_label(ui, doc, theme) {
                let (rect, _) = ui.allocate_exact_size(label.size(), Sense::hover());
                label.paint(ui.painter(), rect);
            }
            // Mise en page faite ici, à la largeur restante : dans une rangée
            // horizontale, un `Label` ne revient pas à la ligne de lui-même.
            let progress = line.progress_galley(ui, doc, theme);
            let badges = line.badges(ui, doc, theme);
            let mut width = style::text_width(ui, progress.as_ref(), &badges);
            if block.kind.is_quoted() {
                width = (width - style::quote_margin(block.kind, theme)).max(style::MIN_TEXT_WIDTH);
            }
            let job = style::job(
                &block.text,
                block.kind,
                block.task,
                (&block.links, &block.stamps, &block.marks),
                theme,
                width,
            );
            let bold = style::bold_galley(ui.ctx(), &job, &block.marks);
            let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
            let label = |ui: &mut Ui| {
                let response = ui.add(Label::new(galley.clone()).sense(Sense::click()));
                if let Some(bold) = bold {
                    let at = response.rect.min + style::bold_offset(theme);
                    ui.painter().galley(at, bold, theme.text);
                }
                response
            };
            let response = if block.kind.is_quoted() {
                let frame = style::quote_frame(block.kind, theme).show(ui, |ui| {
                    ui.set_min_width(width);
                    label(ui)
                });
                style::quote_decor(ui.painter(), frame.response.rect, block.kind, theme);
                frame.inner
            } else {
                label(ui)
            };
            let hovered = response
                .hover_pos()
                .and_then(|pos| style::link_at(&galley, &block.links, pos - response.rect.min));
            if let Some(link) = hovered {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                if response.clicked() {
                    followed = Some(link.target.clone());
                }
            } else if matches!(block.kind, Kind::Heading(_)) && response.clicked() {
                state.folded.toggle(block.id);
            }
            // Étiquettes, puis l'avancement, comme dans l'éditeur.
            badges.show(ui, theme);
            if let Some(galley) = progress {
                ui.add(Label::new(galley));
            }
        });
        // Dates du titre, sur la ligne suivante, alignées sur son texte.
        if let Some(galley) = line.planning_galley(ui, doc, today, theme) {
            ui.horizontal_top(|ui| {
                ui.add_space(style::planning_indent(
                    block.kind,
                    ui.spacing().item_spacing.x,
                    theme,
                ));
                ui.add(Label::new(galley));
            });
        }
    }
    followed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;

    /// Aperçu sans fenêtre : ce qu'une application comme Wasabi en montre.
    struct Preview {
        ctx: egui::Context,
        doc: Document,
        theme: DocTheme,
        state: ViewState,
        painted: Vec<(String, egui::Rect)>,
        followed: Option<String>,
        time: f64,
    }

    impl Preview {
        fn new(text: &str, theme: DocTheme) -> Self {
            let mut preview = Self {
                ctx: egui::Context::default(),
                doc: crate::parse(text),
                theme,
                state: ViewState::default(),
                painted: Vec::new(),
                followed: None,
                time: 0.0,
            };
            preview.frame(Vec::new());
            preview.frame(Vec::new());
            preview
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            self.time += 0.1;
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(500.0, 1600.0),
                )),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let mut followed = None;
            let mut output = self.ctx.run_ui(input, |ui| {
                followed = show(ui, &self.doc, &self.theme, &mut self.state).or(followed.take());
            });
            output.textures_delta.clear();
            self.followed = followed.or(self.followed.take());
            self.painted.clear();
            for clipped in &output.shapes {
                texts(&clipped.shape, &mut self.painted);
            }
        }

        fn sees(&self, text: &str) -> bool {
            self.painted.iter().any(|(t, _)| t.contains(text))
        }

        fn click(&mut self, text: &str) {
            let (_, rect) = (self.painted.iter())
                .find(|(t, _)| t.contains(text))
                .unwrap_or_else(|| panic!("« {text} » n'est pas affiché"));
            let pos = rect.left_center() + egui::vec2(4.0, 0.0);
            for pressed in [true, false] {
                self.frame(vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ]);
            }
            self.frame(Vec::new());
        }
    }

    fn texts(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| texts(s, out)),
            egui::Shape::Text(t) => {
                let rect = t.galley.rect.translate(t.pos.to_vec2());
                out.push((t.galley.text().to_owned(), rect));
            }
            _ => {}
        }
    }

    /// Chaque sorte de bloc se montre, dans chaque thème, à la taille de
    /// l'éditeur comme en réduit, même dans une zone très étroite.
    #[test]
    fn the_demo_is_shown_in_every_theme_and_size() {
        let demo = include_str!("../exemples/demo.crac");
        let themes = Theme::ALL
            .into_iter()
            .map(Theme::colors)
            .chain([DocTheme::from_visuals(&egui::Visuals::light())])
            .chain([DocTheme::from_visuals(&egui::Visuals::dark())]);
        for theme in themes {
            for text_size in [theme.text_size, 9.0] {
                let preview = Preview::new(demo, DocTheme { text_size, ..theme });
                let title = preview.doc.title.clone();
                assert!(preview.sees(&title));
                let first = |kind: fn(Kind) -> bool| {
                    let block = preview.doc.blocks.iter().find(|b| kind(b.kind)).unwrap();
                    block.text.lines().next().unwrap().to_owned()
                };
                for text in [
                    first(|k| matches!(k, Kind::Heading(_))),
                    first(|k| matches!(k, Kind::Item { .. })),
                    first(|k| k == Kind::Code),
                    first(|k| k == Kind::Quote),
                ] {
                    assert!(preview.sees(&text), "« {text} »");
                }
            }
        }
    }

    #[test]
    fn a_click_on_a_heading_folds_it() {
        let mut preview = Preview::new("* Un\nDessous\n* Deux\nFin\n", Theme::Classic.colors());
        preview.click("Un");
        assert!(!preview.sees("Dessous") && preview.sees("Fin"));
        preview.click("Un");
        assert!(preview.sees("Dessous"));
        assert_eq!(preview.followed, None);
    }

    #[test]
    fn a_click_on_a_link_gives_its_target() {
        let text = "[ici](doc://a)\n\n| [cellule](doc://b) | x |\n\n> [cité](doc://c)\n";
        for (link, target) in [
            ("ici", "doc://a"),
            ("cellule", "doc://b"),
            ("cité", "doc://c"),
        ] {
            let mut preview = Preview::new(text, Theme::Emacs.colors());
            preview.click(link);
            assert_eq!(preview.followed.as_deref(), Some(target));
        }
    }
}
