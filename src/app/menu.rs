//! Barre de menus, tirée de la table des raccourcis (`keymap::BINDINGS`) :
//! chaque raccourci y figure, son texte complet en face (`Ctrl+F o`).
//!
//! Menus déroulants de CDE (Motif), couleurs de `cde.rs` : relief
//! autour du menu, entrée survolée ou sous-menu ouvert enfoncé, flèches de
//! sous-menu en relief, séparateurs
//! gravés, sous-menus collés au menu parent. Pas de titre de menu.

use cracotte::theme::Theme;
use eframe::egui::containers::menu::{MenuConfig, menu_style};
use eframe::egui::style::StyleModifier;
use eframe::egui::{
    Align, Button, Context, Id, InnerResponse, LayerId, Layout, Margin, MenuBar, Popup, PopupKind,
    Pos2, Response, SetOpenCommand, Stroke, Ui, vec2,
};

use super::cde;
use super::context_actions::{Groups, Item};
use super::keymap::{self, Menu};
use super::window_frame::Action;
use super::{Command, CracotteApp};

/// Style des menus déroulants (et de leurs sous-menus, qui en héritent).
fn config(ctx: &Context) -> MenuConfig {
    MenuConfig::new().submenu_gap(0.0).style(look(ctx))
}

fn look(ctx: &Context) -> StyleModifier {
    let palette = cde::palette(ctx);
    StyleModifier::new(move |style| {
        menu_style(style);
        let v = &mut style.visuals;
        v.window_fill = palette.menu.fill;
        v.window_stroke = Stroke::NONE;
        v.override_text_color = None;
        v.widgets.inactive.fg_stroke.color = palette.menu.text;
        v.widgets.noninteractive.fg_stroke.color = palette.menu.text;
        for state in [
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            state.weak_bg_fill = palette.menu_hover;
            state.bg_fill = palette.menu_hover;
            state.bg_stroke = Stroke::NONE;
            state.fg_stroke = Stroke::new(1.0, palette.menu.text);
        }
        style.spacing.menu_margin = Margin::same(cde::MENU_MARGIN);
        style.spacing.button_padding = cde::MENU_ITEM_PADDING;
        style.spacing.item_spacing = vec2(0.0, 0.0);
    })
}

pub fn show(ui: &mut Ui, app: &CracotteApp, commands: &mut Vec<Command>) {
    let palette = cde::palette(ui.ctx());
    MenuBar::new().config(config(ui.ctx())).ui(ui, |ui| {
        // Les boutons de la barre se comportent comme les entrées des menus :
        // ni le survol sable du reste de l'application, ni contour.
        let v = ui.visuals_mut();
        v.override_text_color = None;
        for state in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            state.weak_bg_fill = eframe::egui::Color32::TRANSPARENT;
            state.bg_fill = eframe::egui::Color32::TRANSPARENT;
            state.bg_stroke = Stroke::NONE;
            state.fg_stroke = Stroke::new(1.0, palette.menu.text);
            state.expansion = 0.0;
        }
        // Mêmes marges que les entrées des menus déroulants (`config`) ; les
        // entrées se touchent, comme dans un menu.
        ui.spacing_mut().button_padding = cde::MENU_ITEM_PADDING;
        ui.spacing_mut().item_spacing.x = 0.0;
        menu(ui, "Fichier", |ui| entries(ui, Menu::File, commands));
        menu(ui, "Édition", |ui| {
            menu(ui, "Titre", |ui| entries(ui, Menu::Title, commands));
            menu(ui, "Liste", |ui| entries(ui, Menu::List, commands));
            menu(ui, "Tâche", |ui| entries(ui, Menu::Task, commands));
            menu(ui, "Paragraphe", |ui| {
                entries(ui, Menu::Paragraph, commands)
            });
            menu(ui, "Mise en forme", |ui| {
                entries(ui, Menu::Format, commands)
            });
            menu(ui, "Bloc", |ui| entries(ui, Menu::Block, commands));
            menu(ui, "Lien", |ui| entries(ui, Menu::Link, commands));
            menu(ui, "Image", |ui| entries(ui, Menu::Object, commands));
            menu(ui, "Étiquette", |ui| entries(ui, Menu::Tag, commands));
            menu(ui, "Date", |ui| entries(ui, Menu::Date, commands));
            menu(ui, "Tableau", |ui| entries(ui, Menu::Table, commands));
            cde::menu_separator(ui);
            // Rappel : le presse-papiers garde ses raccourcis habituels.
            for (label, keys) in [
                ("Couper", "Ctrl+X"),
                ("Copier", "Ctrl+C"),
                ("Coller", "Ctrl+V"),
            ] {
                ui.add_enabled(false, Button::new(label).shortcut_text(keys));
            }
        });
        menu(ui, "Insertion", |ui| entries(ui, Menu::Insert, commands));
        menu(ui, "Aller", |ui| entries(ui, Menu::Go, commands));
        menu(ui, "Affichage", |ui| {
            entries(ui, Menu::View, commands);
            cde::menu_separator(ui);
            menu(ui, "Thème", |ui| {
                for theme in Theme::ALL {
                    let mark = if app.settings.theme == theme {
                        "◆"
                    } else {
                        "◇"
                    };
                    if item(ui, Button::new(format!("{mark} {}", theme.label()))).clicked() {
                        commands.push(Command::SetTheme(theme));
                        ui.close();
                    }
                }
            });
        });
        menu(ui, "Agenda", |ui| entries(ui, Menu::Agenda, commands));
        menu(ui, "Aide", |ui| {
            entries(ui, Menu::Help, commands);
            cde::menu_separator(ui);
            for keymap::Prefix {
                key: prefix,
                name,
                page,
            } in keymap::PREFIXES
            {
                if prefix == keymap::HELP_KEY {
                    continue;
                }
                let button = Button::new(format!("Raccourcis : {name}")).shortcut_text(format!(
                    "{} {}",
                    keymap::prefix_text(prefix),
                    keymap::HELP_KEY
                ));
                if item(ui, button).clicked() {
                    commands.push(Command::Help(page));
                    ui.close();
                }
            }
        });
    });
}

/// Menu de la fenêtre (`window_frame.rs`), sous son bouton `button` ; rend
/// l'action choisie.
pub fn window(button: &Response, maximized: bool) -> Option<Action> {
    let mut chosen = None;
    Popup::menu(button)
        .gap(0.0)
        .style(look(&button.ctx))
        .show(|ui| {
            let mut entry = |ui: &mut Ui, label: &str, keys: String, enabled, action| {
                let button = Button::new(label).shortcut_text(keys);
                let response = ui.add_enabled_ui(enabled, |ui| item(ui, button)).inner;
                if response.clicked() {
                    chosen = Some(action);
                    ui.close();
                }
            };
            let none = String::new;
            entry(ui, "Restaurer", none(), maximized, Action::ToggleMaximized);
            entry(ui, "Réduire", none(), true, Action::Minimize);
            entry(ui, "Agrandir", none(), !maximized, Action::ToggleMaximized);
            cde::menu_separator(ui);
            let quit = keymap::in_menu(Menu::File)
                .find(|b| b.command == Command::Quit)
                .map_or_else(none, keymap::chord_text);
            entry(ui, "Fermer", quit, true, Action::Close);
            frame_bevel(ui);
        });
    chosen
}

/// Ce qu'est devenu le menu contextuel à cette image.
pub struct Shown {
    pub open: bool,
    pub chosen: Option<Command>,
}

/// Menu contextuel `id`, au point `at` ; `new` : il s'ouvre.
pub fn context(ctx: &Context, id: Id, at: Pos2, new: bool, groups: Groups) -> Shown {
    let mut chosen = None;
    let shown = Popup::new(id, ctx.clone(), at, LayerId::background())
        .kind(PopupKind::Menu)
        .layout(Layout::top_down_justified(Align::Min))
        .open_memory(new.then_some(SetOpenCommand::Bool(true)))
        .style(look(ctx))
        .show(|ui| {
            context_groups(ui, groups, &mut chosen);
            frame_bevel(ui);
        });
    Shown {
        open: shown.is_some(),
        chosen,
    }
}

fn context_groups(ui: &mut Ui, groups: Groups, chosen: &mut Option<Command>) {
    let groups = groups.into_iter().filter(|g| !g.is_empty());
    for (index, group) in groups.enumerate() {
        if index > 0 {
            cde::menu_separator(ui);
        }
        for line in group {
            match line {
                Item::Sub(title, groups) => {
                    menu(ui, title, |ui| context_groups(ui, groups, chosen));
                }
                Item::Action(entry) => {
                    let button = Button::new(entry.label).shortcut_text(entry.keys);
                    let response = ui.add_enabled_ui(entry.enabled, |ui| item(ui, button));
                    if response.inner.clicked() {
                        *chosen = Some(entry.command);
                        ui.close();
                    }
                }
            }
        }
    }
}

/// Menu de la barre, ou sous-menu : le contenu est entouré du relief des
/// menus ; le bouton qui l'ouvre, survolé ou ouvert, est enfoncé sur un fond
/// plus foncé, à l'identique dans la barre et dans les menus ; dans un
/// menu, il porte une flèche en relief.
fn menu(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) -> InnerResponse<Option<()>> {
    let palette = cde::palette(ui.ctx());
    let in_menu = eframe::egui::containers::menu::is_in_menu(ui);
    // Place réservée sous le libellé pour le fond de l'entrée choisie.
    let backdrop = ui.painter().add(eframe::egui::Shape::Noop);
    let shown = ui.menu_button(label, |ui| {
        add(ui);
        frame_bevel(ui);
    });
    let open = shown.inner.is_some();
    let rect = shown.response.rect;
    let selected = open || shown.response.hovered();
    if selected {
        ui.painter().set(
            backdrop,
            eframe::egui::Shape::rect_filled(rect, 0.0, palette.menu_hover),
        );
        cde::menu_bevel(ui.painter(), rect, false);
    }
    if in_menu {
        // La flèche d'egui est remplacée par celle de Motif, en relief.
        let size = 11.0;
        let arrow = eframe::egui::Rect::from_center_size(
            eframe::egui::pos2(rect.right() - 6.0 - size / 2.0, rect.center().y),
            vec2(size, size),
        );
        let fill = if selected {
            palette.menu_hover
        } else {
            palette.menu.fill
        };
        ui.painter().rect_filled(arrow.expand(2.0), 0.0, fill);
        cde::menu_arrow(ui.painter(), arrow);
    }
    shown
}

/// Entrée de menu : enfoncée au survol.
fn item(ui: &mut Ui, button: Button<'_>) -> Response {
    let response = ui.add(button);
    if response.hovered() && response.enabled() {
        cde::menu_bevel(ui.painter(), response.rect, false);
    }
    response
}

/// Relief autour du menu déroulant, marges comprises.
fn frame_bevel(ui: &Ui) {
    let rect = ui.min_rect().expand(f32::from(cde::MENU_MARGIN));
    cde::menu_bevel(&ui.ctx().layer_painter(ui.layer_id()), rect, true);
}

fn entries(ui: &mut Ui, menu: Menu, commands: &mut Vec<Command>) {
    for binding in keymap::in_menu(menu) {
        let button = Button::new(binding.label).shortcut_text(keymap::chord_text(binding));
        if item(ui, button).clicked() {
            commands.push(binding.command.clone());
            ui.close();
        }
    }
}
