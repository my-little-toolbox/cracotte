//! Banc d'essai de l'application : la vraie application, image par image,
//! sans fenêtre. On y tape, on y clique, on lit ce qui est écrit à l'écran
//! et ce qui arrive dans les fichiers.
//!
//! Chaque essai a son dossier temporaire : documents, préférences et
//! fichiers récents ; ceux de l'utilisateur ne sont jamais lus ni écrits,
//! et rien ne s'ouvre sur le bureau.

mod agenda;
mod context_menu;
mod desktop;
mod documents;
mod editing;
mod everything;
mod mouse;
mod panes;
mod prompts;
mod update;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use eframe::egui::{
    self, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, ViewportCommand, vec2,
};

use super::*;

/// Fenêtre des essais.
const SIZE: egui::Vec2 = vec2(1100.0, 800.0);

struct Bench {
    app: CracotteApp,
    ctx: egui::Context,
    dir: PathBuf,
    time: f64,
    /// Textes peints à la dernière image, et leur place.
    painted: Vec<(String, Rect)>,
    /// Images peintes à la dernière image.
    images: Vec<Rect>,
    /// Barres de défilement peintes à la dernière image.
    bars: Vec<Rect>,
    /// Ce que l'application a demandé à la fenêtre, depuis le début.
    window: Vec<ViewportCommand>,
    /// Dernier texte copié dans le presse-papiers.
    copied: Option<String>,
    /// Dernière image copiée ; un texte copié la remplace.
    copied_image: Option<egui::ColorImage>,
    /// Ce que la fenêtre rend à l'image suivante (copier, coller du menu).
    returned: Vec<Event>,
    /// La fenêtre demande à se fermer (croix du bureau).
    closing: bool,
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Bench {
    /// Lancé sans fichier : la page d'accueil.
    fn empty() -> Self {
        Self::launch(&[], &[])
    }

    /// Lancé sur `doc.crac`, de contenu `text`.
    fn with(text: &str) -> Self {
        Self::launch(&[("doc.crac", text)], &["doc.crac"])
    }

    /// `files` existent dans le dossier de l'essai ; `open` : ceux donnés au
    /// lancement.
    fn launch(files: &[(&str, &str)], open: &[&str]) -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cracotte-banc-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        for (name, text) in files {
            let path = dir.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let ctx = egui::Context::default();
        let app = Self::start(&ctx, &dir, open);
        let mut bench = Self {
            app,
            ctx,
            dir,
            time: 0.0,
            painted: Vec::new(),
            images: Vec::new(),
            bars: Vec::new(),
            window: Vec::new(),
            copied: None,
            copied_image: None,
            returned: Vec::new(),
            closing: false,
        };
        bench.settle();
        bench
    }

    fn start(ctx: &egui::Context, dir: &Path, open: &[&str]) -> CracotteApp {
        let places = Places {
            settings: Some(dir.join("config/preferences.conf")),
            recent: recent::Recent::load_from(Some(dir.join("state/recent-files"))),
            start_dir: dir.to_owned(),
            desktop: None,
        };
        let paths = open.iter().map(|name| dir.join(name)).collect();
        CracotteApp::with_places(ctx, places, paths)
    }

    /// Quitte sans rien demander et relance sur `open`, dans le même dossier.
    fn restart(&mut self, open: &[&str]) {
        self.ctx = egui::Context::default();
        self.app = Self::start(&self.ctx, &self.dir, open);
        self.window.clear();
        self.settle();
    }

    /// Une image, avec ces événements.
    fn frame(&mut self, mut events: Vec<Event>) {
        events.splice(0..0, std::mem::take(&mut self.returned));
        self.time += 1.0 / 60.0;
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)),
            time: Some(self.time),
            events,
            focused: true,
            ..Default::default()
        };
        if self.closing
            && let Some(viewport) = input.viewports.get_mut(&input.viewport_id)
        {
            viewport.events.push(egui::ViewportEvent::Close);
        }
        self.app.before_frame(&self.ctx, &mut input);
        let app = &mut self.app;
        let mut output = self.ctx.run_ui(input, |ui| app.frame(ui));
        output.textures_delta.clear();
        for viewport in output.viewport_output.into_values() {
            for command in &viewport.commands {
                match command {
                    ViewportCommand::RequestCopy => self.returned.push(Event::Copy),
                    ViewportCommand::RequestCut => self.returned.push(Event::Cut),
                    ViewportCommand::RequestPaste => self.returned.extend(self.pasted()),
                    _ => {}
                }
            }
            self.window.extend(viewport.commands);
        }
        for command in output.platform_output.commands {
            match command {
                egui::OutputCommand::CopyText(text) => {
                    self.copied = Some(text);
                    self.copied_image = None;
                }
                egui::OutputCommand::CopyImage(image) => {
                    self.copied = None;
                    self.copied_image = Some(image);
                }
                _ => {}
            }
        }
        self.painted.clear();
        self.images.clear();
        self.bars.clear();
        let trough = cde::palette(&self.ctx).deep;
        let thickness = self.ctx.global_style().spacing.scroll.bar_width;
        for clipped in &output.shapes {
            match &clipped.shape {
                Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() => {
                    self.images.push(mesh.calc_bounds());
                }
                Shape::Rect(shape) if shape.brush.is_some() => self.images.push(shape.rect),
                Shape::Rect(shape) if shape.fill == trough && shape.rect.width() == thickness => {
                    self.bars.push(shape.rect);
                }
                _ => {}
            }
            texts(&clipped.shape, clipped.clip_rect, &mut self.painted);
        }
    }

    /// Ce que rend Ctrl+V : le presse-papiers.
    fn pasted(&self) -> Option<Event> {
        let image = self.copied_image.clone().map(std::sync::Arc::new);
        let text = self.copied.clone().map(Event::Paste);
        text.or(image.map(Event::PasteImage))
    }

    /// Quelques images sans rien faire : ce qui est demandé s'applique.
    fn settle(&mut self) {
        for _ in 0..2 {
            self.frame(Vec::new());
        }
    }

    fn key(&mut self, key: Key) {
        self.key_with(key, Modifiers::NONE);
    }

    fn key_with(&mut self, key: Key, modifiers: Modifiers) {
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        self.frame(vec![Event::ModifiersChanged(modifiers), event(true)]);
        self.frame(vec![event(false), Event::ModifiersChanged(Modifiers::NONE)]);
        self.settle();
    }

    fn keys(&mut self, key: Key, times: usize) {
        for _ in 0..times {
            self.key(key);
        }
    }

    /// Tape du texte, lettre par lettre (`\n` : la touche Entrée).
    fn write(&mut self, text: &str) {
        for c in text.chars() {
            match c {
                '\n' => self.key(Key::Enter),
                c => self.frame(vec![Event::Text(c.to_string())]),
            }
        }
        self.settle();
    }

    /// Raccourci composé : `"k k"`, `"d @"`, `"t ↓"`.
    fn chord(&mut self, chord: &str) {
        let (prefix, key) = chord.split_once(' ').unwrap();
        let prefix = Key::from_name(&prefix.to_uppercase()).unwrap();
        self.frame(vec![Event::Key {
            key: prefix,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::COMMAND | Modifiers::CTRL,
        }]);
        let arrow = match key {
            "↑" => Some(Key::ArrowUp),
            "↓" => Some(Key::ArrowDown),
            "←" => Some(Key::ArrowLeft),
            "→" => Some(Key::ArrowRight),
            _ => None,
        };
        match arrow {
            Some(arrow) => self.key(arrow),
            None => self.write(key),
        }
    }

    /// Raccourci, puis saisie dans la barre d'état et Entrée.
    fn ask(&mut self, chord: &str, typed: &str) {
        self.chord(chord);
        assert!(self.app.prompt.is_some(), "{chord} : pas de saisie");
        self.write(typed);
        self.key(Key::Enter);
    }

    fn click(&mut self, pos: Pos2) {
        self.button(pos, true, Modifiers::NONE);
        self.button(pos, false, Modifiers::NONE);
        self.settle();
    }

    /// Clic droit.
    fn right_click(&mut self, pos: Pos2) {
        for pressed in [true, false] {
            self.press(pos, PointerButton::Secondary, pressed, Modifiers::NONE);
        }
        self.settle();
    }

    fn button(&mut self, pos: Pos2, pressed: bool, modifiers: Modifiers) {
        self.press(pos, PointerButton::Primary, pressed, modifiers);
    }

    fn press(&mut self, pos: Pos2, button: PointerButton, pressed: bool, modifiers: Modifiers) {
        self.frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers,
            },
        ]);
    }

    /// Glisse de `from` à `to`, bouton enfoncé.
    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.button(from, true, Modifiers::NONE);
        for step in 1..=8 {
            let pos = from.lerp(to, step as f32 / 8.0);
            self.frame(vec![Event::PointerMoved(pos)]);
        }
        self.button(to, false, Modifiers::NONE);
        self.settle();
    }

    /// Place du premier texte peint qui contient `text`.
    #[track_caller]
    fn find(&self, text: &str) -> Rect {
        match self.painted.iter().find(|(t, _)| t.contains(text)) {
            Some((_, rect)) => *rect,
            None => panic!("« {text} » n'est pas à l'écran :\n{}", self.screen()),
        }
    }

    #[track_caller]
    fn click_on(&mut self, text: &str) {
        self.click(self.find(text).center());
    }

    /// Tout ce qui est écrit à l'écran.
    fn screen(&self) -> String {
        let texts: Vec<&str> = self.painted.iter().map(|(t, _)| t.as_str()).collect();
        texts.join("\n")
    }

    #[track_caller]
    fn sees(&self, text: &str) {
        self.find(text);
    }

    #[track_caller]
    fn says(&self, message: &str) {
        let said = &self.app.message;
        assert!(said.contains(message), "« {said} », et non « {message} »");
    }

    /// Le document courant tel qu'il s'enregistre, sans l'état d'affichage.
    fn text(&self) -> String {
        cracotte::serialize_content(&self.app.buffer().doc)
    }

    #[track_caller]
    fn is(&self, text: &str) {
        assert_eq!(self.text(), text);
    }

    /// Ce qui s'enregistre se relit sans changer (un paragraphe vide, qui ne
    /// s'écrit pas, peut réunir deux listes à la première lecture).
    fn reads_back(&self) -> bool {
        let read = cracotte::serialize_content(&cracotte::parse(&self.text()));
        cracotte::serialize_content(&cracotte::parse(&read)) == read
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    fn file(&self, name: &str) -> String {
        std::fs::read_to_string(self.path(name)).unwrap()
    }

    /// Les blocs où se pose le curseur (textes et images) : les autres,
    /// comme `@cursor`, vont et viennent.
    fn blocks(&self) -> Vec<&cracotte::document::Block> {
        let blocks = &self.app.buffer().doc.blocks;
        blocks.iter().filter(|b| b.kind.is_selectable()).collect()
    }

    /// Texte du bloc `index` (parmi `blocks`).
    fn block(&self, index: usize) -> &str {
        &self.blocks()[index].text
    }

    /// Place du curseur : indice du bloc (parmi `blocks`), position en
    /// caractères.
    fn caret(&self) -> (usize, usize) {
        let caret = self.app.buffer().editor.current.expect("pas de curseur");
        let mut blocks = self.blocks().into_iter();
        (blocks.position(|b| b.id == caret.block).unwrap(), caret.at)
    }

    /// Met le curseur dans le bloc `index` (parmi `blocks`), en `at`.
    fn goto(&mut self, index: usize, at: usize) {
        let block = self.blocks()[index].id;
        let buffer = self.app.buffer_mut();
        buffer.editor.focus(cracotte::ops::Caret { block, at });
        self.settle();
        assert_eq!(self.caret(), (index, at));
    }

    /// Dans la liste des fichiers d'« Enregistrer sous » : le dossier
    /// montré, puis ce nom.
    fn name(&mut self, name: &str) {
        self.key(Key::ArrowDown);
        self.key(Key::Enter);
        assert!(matches!(self.app.prompt, Some(Prompt::FileName(_))));
        self.retype(name);
    }

    /// Remplace ce que propose la saisie, puis Entrée.
    fn retype(&mut self, text: &str) {
        self.key_with(Key::A, Modifiers::COMMAND);
        match text {
            "" => self.key(Key::Backspace),
            text => self.write(text),
        }
        self.key(Key::Enter);
    }

    fn dirty(&self) -> bool {
        self.app.buffer().is_dirty()
    }

    /// L'application a-t-elle demandé à fermer la fenêtre ?
    fn closed(&self) -> bool {
        self.window.contains(&ViewportCommand::Close)
    }
}

/// Textes d'une forme peinte, s'ils sont dans la partie visible.
fn texts(shape: &Shape, clip: Rect, out: &mut Vec<(String, Rect)>) {
    match shape {
        Shape::Vec(shapes) => shapes.iter().for_each(|s| texts(s, clip, out)),
        Shape::Text(text) => {
            let rect = text.galley.rect.translate(text.pos.to_vec2());
            if clip.intersects(rect) && !text.galley.text().is_empty() {
                out.push((text.galley.text().to_owned(), rect.intersect(clip)));
            }
        }
        _ => {}
    }
}
