//! Boîtes de dialogue modales, façon CDE : bandeau de titre bleu canard,
//! boutons en relief alignés en bas.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Context, Key, Margin, RichText, TextEdit};

use super::cde;
use super::{Command, Pending};

pub enum Dialog {
    Open(String),
    SaveAs(String),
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

impl Dialog {
    pub fn open(current: Option<&Path>) -> Self {
        Dialog::Open(draft(current))
    }

    pub fn save_as(current: Option<&Path>) -> Self {
        Dialog::SaveAs(draft(current))
    }
}

/// Texte de départ du champ : le fichier courant, sinon le dossier courant.
fn draft(current: Option<&Path>) -> String {
    match current {
        Some(path) => path.display().to_string(),
        None => std::env::current_dir()
            .map(|d| format!("{}/", d.display()))
            .unwrap_or_default(),
    }
}

/// `~/` développé ; extension `.crac` ajoutée à un nom qui n'en a pas.
fn path_from(text: &str, add_extension: bool) -> Option<PathBuf> {
    let text = text.trim();
    if text.is_empty() || text.ends_with('/') {
        return None;
    }
    let mut path = match (text.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => PathBuf::from(text),
    };
    if add_extension && path.extension().is_none() {
        path.set_extension(cracotte::EXTENSION);
    }
    Some(path)
}

/// Sélecteur, famille et titre de chaque boîte, pour le thème tartan
/// (`cracotte-modal-open { mode: system; }`…).
fn spec(dialog: &Dialog) -> Option<tartan::modal::Spec<'static>> {
    let (selector, family, title) = match dialog {
        Dialog::Open(_) => ("cracotte-modal-open", "modal-prompt", "Ouvrir un document"),
        Dialog::SaveAs(_) => ("cracotte-modal-save-as", "modal-prompt", "Enregistrer sous"),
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
            Dialog::Open(text) => path_prompt(ui, text, false, commands, Command::Open),
            Dialog::SaveAs(text) => path_prompt(ui, text, true, commands, Command::SaveAs),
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

fn path_prompt(
    ui: &mut egui::Ui,
    text: &mut String,
    add_extension: bool,
    commands: &mut Vec<Command>,
    command: fn(PathBuf) -> Command,
) {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        ui.label("Fichier :");
        let field = ui.add(TextEdit::singleline(text).desired_width(ui.available_width() - 8.0));
        if !field.has_focus() && !field.lost_focus() {
            field.request_focus();
        }
    });
    let enter = ui.input(|i| i.key_pressed(Key::Enter));
    buttons(ui, |ui| {
        let ok = cde::button(ui, "OK").clicked() || enter;
        if ok && let Some(path) = path_from(text, add_extension) {
            commands.push(Command::CloseDialog);
            commands.push(command(path));
        }
        if cde::button(ui, "Annuler").clicked() {
            commands.push(Command::CloseDialog);
        }
    });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_as_adds_the_extension_only_when_missing() {
        assert_eq!(
            path_from(" /tmp/notes ", true),
            Some(PathBuf::from("/tmp/notes.crac"))
        );
        assert_eq!(
            path_from("/tmp/notes.txt", true),
            Some(PathBuf::from("/tmp/notes.txt"))
        );
        assert_eq!(
            path_from("/tmp/notes", false),
            Some(PathBuf::from("/tmp/notes"))
        );
        assert_eq!(path_from("/tmp/", true), None);
    }
}
