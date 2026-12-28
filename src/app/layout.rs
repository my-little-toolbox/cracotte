//! Mise en page : le document (ou la page d'accueil) et le buffer du bas,
//! chacun avec sa ligne de mode.

use super::context_menu::Zone;
use super::*;
use cracotte::context::Target;

impl CracotteApp {
    /// Le document courant, édité en place, collé aux bords de la fenêtre.
    pub(super) fn page(&mut self, ui: &mut egui::Ui) {
        let theme = self.doc_theme();
        if self.welcome {
            let logo = self.logo_texture(ui.ctx());
            if let Some(index) = welcome::show(ui, logo.as_ref(), &theme, self.recent.files()) {
                self.queued.push(Command::OpenRecent(index));
            }
            return;
        }
        let buffer = &mut self.buffers[self.active];
        // Lignes `@fold` et `@cursor` à jour, affichées ou non.
        buffer.sync_view();
        // Les images liées partent du dossier du document.
        buffer.editor.base_dir = buffer
            .path
            .as_deref()
            .and_then(std::path::Path::parent)
            .map(PathBuf::from);
        let salt = format!("page-{}", buffer.id);
        let mut click = None;
        let area = ScrollArea::vertical().auto_shrink(false);
        let output = scrollbar::show(ui, &salt, [false, true].into(), area, |area, ui| {
            area.show(ui, |ui| {
                style::frame(&theme).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    // Chaque document a ses propres identifiants de blocs.
                    ui.push_id(buffer.id, |ui| {
                        if editor::show(ui, &mut buffer.doc, &theme, &mut buffer.editor) {
                            buffer.refresh_dirty();
                        }
                    });
                    if let Some(target) = buffer.editor.followed.take() {
                        self.queued.push(Command::FollowLink {
                            target,
                            from_pane: false,
                        });
                    }
                    click = buffer.editor.context.take();
                });
            })
        });
        buffer.scroll = (
            output.state.clamped_offset().y,
            output.inner_rect.height(),
            output.content_size.y,
        );
        // Une saisie de la barre d'état garde le clavier.
        if let Some(click) = click
            && self.prompt.is_none()
        {
            self.open_context_menu(click, Zone::Document);
        }
    }

    /// Buffer du bas : texte riche en lecture seule (le formulaire d'une
    /// instruction excepté), sa ligne de mode dessous.
    pub(super) fn bottom_pane(&mut self, ui: &mut egui::Ui, commands: &mut Vec<Command>) {
        let theme = self.doc_theme();
        let active = self.pane_focus;
        let current_heading = self.current_heading();
        let typing = active || matches!(self.prompt, Some(Prompt::Outline(_)));
        let logo = match &self.pane {
            Some(Pane::Help(help)) if help.logo => self.logo_texture(ui.ctx()),
            _ => None,
        };
        let Some(pane) = &mut self.pane else {
            return;
        };
        let (fill, _) = theme.mode_line_colors(active);
        Panel::bottom("pane_mode_line")
            .frame(cde::bar(fill))
            .show_separator_line(false)
            .show(ui, |ui| match pane {
                Pane::Help(help) => {
                    let line = help.line();
                    mode_line::help(ui, &help.name, self.pane_metrics, line, &theme, active);
                }
                Pane::Buffers { .. } => {
                    mode_line::buffer_list(ui, self.pane_metrics, &theme, active);
                }
                Pane::Files(browser) => {
                    mode_line::file_browser(ui, browser, self.pane_metrics, &theme, active);
                }
                Pane::Agenda(agenda) => {
                    mode_line::agenda(ui, agenda, self.pane_metrics, &theme, active);
                }
                Pane::Form(form) => mode_line::form(ui, &form.name, &theme, active),
                Pane::Actions(_) => mode_line::actions(ui, self.pane_metrics, &theme, active),
                Pane::Outline(_) => mode_line::outline(ui, self.pane_metrics, &theme, active),
            });
        let (offset, visible, content) = self.pane_metrics;
        let target = self.pane_scroll.take().map(|scroll| {
            let max = (content - visible).max(0.0);
            let wanted = match scroll {
                Scroll::Pages(n) => offset + n as f32 * visible * 0.9,
                Scroll::Top => 0.0,
                Scroll::Bottom => max,
            };
            wanted.clamp(0.0, max)
        });
        let follow = std::mem::take(&mut self.list_follow);
        let buffers = &self.buffers;
        let agenda_files = &self.settings.agenda_files;
        if let Pane::Agenda(agenda) = pane {
            agenda.files.sync(agenda_files, buffers);
        }
        let current = self.active;
        let mut click = None;
        let panel = CentralPanel::default()
            .frame(Frame::new().fill(theme.background))
            .show(ui, |ui| {
                let mut area = ScrollArea::vertical().auto_shrink(false);
                if let Some(target) = target {
                    area = area.vertical_scroll_offset(target);
                }
                scrollbar::show(ui, "pane", [false, true].into(), area, |area, ui| {
                    area.show(ui, |ui| {
                        style::frame(&theme).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            match pane {
                                Pane::Help(help) => {
                                    // `@logo` : le logo de l'application, en tête.
                                    if let Some(logo) = &logo {
                                        ui.add(
                                            egui::Image::new(logo)
                                                .fit_to_exact_size(egui::Vec2::splat(96.0)),
                                        );
                                        ui.add_space(style::TEXT_SIZE * 0.5);
                                    }
                                    ui.push_id("aide", |ui| {
                                        editor::show(ui, &mut help.doc, &theme, &mut help.editor);
                                    });
                                    if let Some(target) = help.editor.followed.take() {
                                        commands.push(Command::FollowLink {
                                            target,
                                            from_pane: true,
                                        });
                                    }
                                    // Une image de l'aide ne se copie pas.
                                    click = help
                                        .editor
                                        .context
                                        .take()
                                        .filter(|c| c.target != Target::Image);
                                }
                                Pane::Buffers { selected } => {
                                    let clicked = buffer_list::show(
                                        ui, buffers, current, *selected, follow, &theme,
                                    );
                                    if let Some(index) = clicked {
                                        commands.push(Command::SwitchTo(index));
                                    }
                                }
                                Pane::Files(browser) => {
                                    let clicked = file_browser::show(ui, browser, follow, &theme);
                                    if let Some(index) = clicked {
                                        commands.push(Command::ListPick(index));
                                    }
                                }
                                Pane::Form(form) => click = form::show(ui, form, &theme),
                                Pane::Actions(pane) => {
                                    if let Some(index) = actions::show(ui, pane, follow, &theme) {
                                        commands.push(Command::ListPick(index));
                                    }
                                }
                                Pane::Outline(pane) => {
                                    let buffer = &buffers[current];
                                    let clicked = outline::show(
                                        ui,
                                        pane,
                                        &buffer.doc,
                                        &buffer.file_name(),
                                        current_heading,
                                        (follow, typing),
                                        &theme,
                                    );
                                    if let Some(index) = clicked {
                                        commands.push(Command::ListPick(index));
                                    }
                                }
                                Pane::Agenda(agenda) => {
                                    let clicked = agenda::show(
                                        ui,
                                        agenda,
                                        buffers,
                                        agenda_files,
                                        follow,
                                        &theme,
                                    );
                                    if let Some(index) = clicked {
                                        commands.push(Command::ListPick(index));
                                    }
                                }
                            }
                        });
                    })
                })
            });
        self.pane_rect = Some(panel.response.rect);
        let output = panel.inner;
        self.pane_metrics = (
            output.state.clamped_offset().y,
            output.inner_rect.height(),
            output.content_size.y,
        );
        if let Some(click) = click
            && self.prompt.is_none()
        {
            let zone = match self.pane {
                Some(Pane::Help(_)) => Zone::Help,
                _ => Zone::Field,
            };
            self.open_context_menu(click, zone);
        }
    }

    /// Touches de la page d'accueil, qui a le clavier : un chiffre ouvre le
    /// fichier récent de ce numéro, Échap (buffer du bas fermé) laisse place
    /// au nouveau document. Les autres touches de frappe ne font rien : le
    /// document caché ne les reçoit pas. Les raccourcis composés sont déjà
    /// passés.
    pub(super) fn welcome_keys(&mut self, raw_input: &mut egui::RawInput) {
        let pane_open = self.pane.is_some();
        raw_input.events.retain(|event| match event {
            egui::Event::Key {
                key: egui::Key::Escape,
                pressed: true,
                modifiers,
                ..
            } if modifiers.is_none() => {
                if pane_open {
                    return true; // Échap ferme d'abord le buffer du bas.
                }
                self.welcome = false;
                false
            }
            egui::Event::Key { modifiers, .. } => {
                modifiers.ctrl || modifiers.alt || modifiers.command
            }
            // Le chiffre tel que tapé : sur un clavier français, il prend Maj.
            egui::Event::Text(text) => {
                if let Some(n) = text
                    .parse::<usize>()
                    .ok()
                    .filter(|n| (1..=recent::MAX).contains(n))
                {
                    self.queued.push(Command::OpenRecent(n - 1));
                }
                false
            }
            egui::Event::Paste(_) | egui::Event::Ime(_) => false,
            _ => true,
        });
    }

    /// Texture du logo (rendu du SVG de l'application, une seule fois).
    pub(super) fn logo_texture(&mut self, ctx: &egui::Context) -> Option<egui::TextureHandle> {
        if self.logo.is_none() {
            let image = crate::icon::logo(256)?;
            self.logo = Some(ctx.load_texture("cracotte-logo", image, Default::default()));
        }
        self.logo.clone()
    }
}
