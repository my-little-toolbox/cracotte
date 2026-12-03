//! Boîtes de dialogue modales, façon CDE : bandeau de titre bleu canard,
//! boutons en relief alignés en bas. Ouvrir et Enregistrer sous n'en sont
//! pas : le fichier se choisit dans le buffer du bas (`file_browser.rs`).

use std::path::PathBuf;

use eframe::egui::{self, Context, Key, Margin, RichText};

use super::cde;
use super::{Command, Pending};

pub enum Dialog {
    /// « Abandonner les modifications ? » avant `Pending`.
    Discard(Pending),
    /// « Remplacer ce fichier ? » avant « Enregistrer sous ».
    Overwrite(PathBuf),
    Error(String),
    /// Réponse donnée, à exécuter par l'application.
    Answered(Answer),
}

pub enum Answer {
    Discard(Pending),
    SaveThen(Pending),
    Overwrite(PathBuf),
}

/// Sélecteur, famille et titre de chaque boîte, pour le thème tartan
/// (`cracotte-modal-open { mode: system; }`…).
fn spec(dialog: &Dialog) -> Option<tartan::modal::Spec<'static>> {
    let (selector, family, title) = match dialog {
        Dialog::Discard(_) => (
            "cracotte-modal-discard",
            "modal-confirm",
            "Modifications non enregistrées",
        ),
        Dialog::Overwrite(_) => (
            "cracotte-modal-overwrite",
            "modal-confirm",
            "Fichier existant",
        ),
        Dialog::Error(_) => ("cracotte-modal-error", "modal-message", "Erreur"),
        Dialog::Answered(_) => return None,
    };
    Some(tartan::modal::Spec {
        selector,
        family,
        title,
        width: 440.0,
        default: tartan::ModalMode::Web,
    })
}

/// `can_save` : « Enregistrer » est proposé (tout document à enregistrer a
/// déjà un nom).
pub fn show(ctx: &Context, dialog: &mut Dialog, can_save: bool, commands: &mut Vec<Command>) {
    let Some(spec) = spec(dialog) else {
        return;
    };
    let shown = tartan::modal::show(ctx, spec, |ui| {
        let mut next = None;
        match dialog {
            Dialog::Discard(pending) => {
                let question = match pending {
                    Pending::Quit => {
                        "Des documents ont été modifiés. Quitter sans les enregistrer ?"
                    }
                    Pending::Close(_) => {
                        "Le document a été modifié. Le fermer sans l'enregistrer ?"
                    }
                };
                body(ui, question);
                buttons(ui, |ui| {
                    if can_save && cde::button(ui, "Enregistrer").clicked() {
                        next = Some(Answer::SaveThen(pending.clone()));
                    }
                    if cde::button(ui, "Abandonner").clicked() {
                        next = Some(Answer::Discard(pending.clone()));
                    }
                    if cde::button(ui, "Annuler").clicked() {
                        commands.push(Command::CloseDialog);
                    }
                });
            }
            Dialog::Overwrite(path) => {
                body(
                    ui,
                    &format!("{} existe déjà. Le remplacer ?", path.display()),
                );
                buttons(ui, |ui| {
                    if cde::button(ui, "Remplacer").clicked() {
                        next = Some(Answer::Overwrite(path.clone()));
                    }
                    if cde::button(ui, "Annuler").clicked() {
                        commands.push(Command::CloseDialog);
                    }
                });
            }
            Dialog::Error(message) => {
                body(ui, message);
                buttons(ui, |ui| {
                    if cde::button(ui, "OK").clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
                        commands.push(Command::CloseDialog);
                    }
                });
            }
            Dialog::Answered(_) => {}
        }
        next
    });
    if let Some(answer) = shown.inner {
        *dialog = Dialog::Answered(answer);
    } else if shown.close {
        commands.push(Command::CloseDialog);
    }
}

fn body(ui: &mut egui::Ui, text: &str) {
    ui.add_space(10.0);
    egui::Frame::new()
        .inner_margin(Margin::symmetric(12, 0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(cde::Chrome::of(ui.ctx()).text))
        });
}

fn buttons(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        add(ui);
    });
    ui.add_space(4.0);
}
