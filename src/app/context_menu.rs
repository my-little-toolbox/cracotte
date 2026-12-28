//! Menu contextuel : un clic droit sur du texte ou une image (document,
//! aide, saisie de la barre d'état, formulaire) l'ouvre sous la souris. La
//! bibliothèque dit ce qui est cliqué (`cracotte::context`), et
//! `context_actions` ce que le menu propose ; ici, son ouverture et la
//! commande choisie.

use cracotte::context::ContextClick;
use eframe::egui::{self, ViewportCommand};

use super::context_actions::{self, Groups};
use super::{Command, CracotteApp, Pane, menu};

/// Copier, couper, coller : du menu, ils passent par la fenêtre, comme les
/// touches Ctrl+C, Ctrl+X et Ctrl+V.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clipboard {
    Cut,
    Copy,
    Paste,
}

impl Clipboard {
    pub fn request(self) -> ViewportCommand {
        match self {
            Self::Cut => ViewportCommand::RequestCut,
            Self::Copy => ViewportCommand::RequestCopy,
            Self::Paste => ViewportCommand::RequestPaste,
        }
    }
}

/// Zone de la fenêtre où l'on a cliqué.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    Document,
    /// Aide (buffer du bas).
    Help,
    /// Champ de saisie : barre d'état, formulaire.
    Field,
}

/// Le menu ouvert.
pub struct ContextMenu {
    click: ContextClick,
    zone: Zone,
    /// Un numéro par ouverture : un clic droit ailleurs ferme l'ancien menu
    /// et en ouvre un autre.
    serial: u64,
    /// Pas encore affiché.
    new: bool,
}

impl CracotteApp {
    /// Un clic droit : son menu s'ouvre à la fin de l'image.
    pub(super) fn open_context_menu(&mut self, click: ContextClick, zone: Zone) {
        let serial = self.context_menu.as_ref().map_or(0, |m| m.serial + 1);
        self.context_menu = Some(ContextMenu {
            click,
            zone,
            serial,
            new: true,
        });
    }

    fn context_groups(&self, click: &ContextClick, zone: Zone) -> Groups {
        let mut groups = vec![context_actions::clipboard(click)];
        groups.extend(match (zone, &self.pane) {
            (Zone::Document, _) => {
                let buffer = self.buffer();
                context_actions::document(&buffer.doc, &buffer.editor)
            }
            (Zone::Help, Some(Pane::Help(help))) => {
                context_actions::read_only(&help.doc, &help.editor)
            }
            _ => Groups::new(),
        });
        groups
    }

    /// Affiche le menu ouvert. L'entrée choisie s'exécute sur le champ
    /// cliqué, qui reprend le clavier avec sa sélection.
    pub(super) fn show_context_menu(&mut self, ctx: &egui::Context, commands: &mut Vec<Command>) {
        let Some(menu) = &mut self.context_menu else {
            return;
        };
        let id = egui::Id::unique(("cracotte-menu-contextuel", menu.serial));
        let new = std::mem::take(&mut menu.new);
        let (click, zone) = (menu.click, menu.zone);
        let groups = self.context_groups(&click, zone);
        let shown = menu::context(ctx, id, click.at, new, groups);
        let escaped = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if shown.chosen.is_some() || (shown.open && escaped) {
            click.give_focus(ctx);
        }
        commands.extend(shown.chosen);
        if !shown.open {
            self.context_menu = None;
        }
    }
}
