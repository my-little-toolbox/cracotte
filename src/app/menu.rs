//! Barre de menus, tirée de la table des raccourcis (`keymap::BINDINGS`) :
//! chaque raccourci y figure, son texte complet en face (`Ctrl+F o`).
//!
//! Menus déroulants de CDE (Motif), couleurs de `Chrome` : relief
//! autour du menu, entrée survolée ou sous-menu ouvert enfoncé, flèches de
//! sous-menu en relief, séparateurs
//! gravés, sous-menus collés au menu parent. Pas de titre de menu.

use eframe::egui::containers::menu::{MenuConfig, menu_style};
use eframe::egui::style::StyleModifier;
use eframe::egui::{Button, InnerResponse, Margin, MenuBar, Response, Stroke, Ui, vec2};

use super::cde::{self, Chrome};
use super::keymap::{self, Menu};
use super::{Command, CracotteApp};

/// Style des menus déroulants (et de leurs sous-menus, qui en héritent) :
/// composants `menu`, `menu-item` et `menu-item:hover` du thème.
fn config(chrome: &std::sync::Arc<Chrome>) -> MenuConfig {
    let chrome = chrome.clone();
    MenuConfig::new()
        .submenu_gap(0.0)
        .style(StyleModifier::new(move |style| {
            menu_style(style);
            let text = chrome.menu.color.unwrap_or(chrome.text);
            let hover = cde::fill(
                &chrome.menu_item_hover,
                style.visuals.widgets.hovered.weak_bg_fill,
            );
            let hover_text = chrome.menu_item_hover.color.unwrap_or(text);
            let v = &mut style.visuals;
            v.window_fill = cde::fill(&chrome.menu, v.window_fill);
            v.window_stroke = Stroke::NONE;
            // Couleur par état (`menu-item:hover { color }`), pas imposée.
            v.override_text_color = None;
            v.widgets.inactive.fg_stroke.color = text;
            v.widgets.noninteractive.fg_stroke.color = text;
            for state in [
                &mut v.widgets.hovered,
                &mut v.widgets.active,
                &mut v.widgets.open,
            ] {
                state.weak_bg_fill = hover;
                state.bg_fill = hover;
                state.bg_stroke = Stroke::NONE;
                state.fg_stroke = Stroke::new(1.0, hover_text);
            }
            style.spacing.menu_margin = chrome.menu.padding.map_or(Margin::same(3), |p| p.margin());
            style.spacing.button_padding = cde::padding(&chrome.menu_item, (8.0, 3.0));
            style.spacing.item_spacing = vec2(0.0, 0.0);
        }))
}

pub fn show(ui: &mut Ui, app: &CracotteApp, commands: &mut Vec<Command>) {
    let chrome = Chrome::of(ui.ctx());
    MenuBar::new().config(config(&chrome)).ui(ui, |ui| {
        // Les boutons de la barre se comportent comme les entrées des menus :
        // ni le survol sable du reste de l'application, ni contour.
        let text = chrome.menu_bar.color.unwrap_or(chrome.text);
        let hover_text = chrome.menu_bar_item_hover.color.unwrap_or(text);
        let v = ui.visuals_mut();
        v.override_text_color = None;
        for (state, color) in [
            (&mut v.widgets.inactive, text),
            (&mut v.widgets.hovered, hover_text),
            (&mut v.widgets.active, hover_text),
            (&mut v.widgets.open, hover_text),
        ] {
            state.weak_bg_fill = eframe::egui::Color32::TRANSPARENT;
            state.bg_fill = eframe::egui::Color32::TRANSPARENT;
            state.bg_stroke = Stroke::NONE;
            state.fg_stroke = Stroke::new(1.0, color);
            state.expansion = 0.0;
        }
        // Mêmes marges que les entrées des menus déroulants (`config`) ; les
        // entrées se touchent, comme dans un menu.
        ui.spacing_mut().button_padding = cde::padding(&chrome.menu_bar_item, (8.0, 3.0));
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
                // egui clair et sombre (intégrés), puis les thèmes tartan.
                for (index, (id, label)) in app.theme_choices().into_iter().enumerate() {
                    if index == super::themes::BUILTIN_THEMES.len() {
                        cde::menu_separator(ui);
                    }
                    let mark = if app.settings.theme == id {
                        "◆"
                    } else {
                        "◇"
                    };
                    if item(ui, Button::new(format!("{mark} {label}"))).clicked() {
                        commands.push(Command::SetTheme(id));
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

/// Menu de la barre, ou sous-menu : le contenu est entouré du relief des
/// menus ; le bouton qui l'ouvre, survolé ou ouvert, est enfoncé sur le bleu
/// canard foncé, à l'identique dans la barre et dans les menus ; dans un
/// menu, il porte une flèche en relief.
fn menu(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) -> InnerResponse<Option<()>> {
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
    let chrome = Chrome::of(ui.ctx());
    // Dans la barre : `menu-bar-item:hover` ; dans un menu : `menu-item:hover`.
    let hover = if in_menu {
        &chrome.menu_item_hover
    } else {
        &chrome.menu_bar_item_hover
    };
    if selected {
        if let Some(background) = hover.background {
            ui.painter().set(
                backdrop,
                eframe::egui::Shape::rect_filled(rect, 0.0, background),
            );
        }
        tartan::bevel(ui.painter(), rect, hover.bevels());
    }
    // Sans `menu-arrow` dans le thème, la flèche d'egui reste.
    if in_menu && chrome.arrow != tartan::ComponentStyle::default() {
        // La flèche d'egui est remplacée par celle de Motif, en relief.
        let size = 11.0;
        let arrow = eframe::egui::Rect::from_center_size(
            eframe::egui::pos2(rect.right() - 6.0 - size / 2.0, rect.center().y),
            vec2(size, size),
        );
        let fill = if selected {
            cde::fill(&chrome.menu_item_hover, chrome.panel)
        } else {
            cde::fill(&chrome.menu, chrome.panel)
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
    let margin = Chrome::of(ui.ctx()).menu.padding.map_or(3.0, |p| p.left);
    let rect = ui.min_rect().expand(margin);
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
