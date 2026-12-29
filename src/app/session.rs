//! Documents ouverts : ouvrir, choisir un fichier, enregistrer, fermer,
//! quitter (avec les questions sur les documents modifiés), suivre un lien.

use super::*;

impl CracotteApp {
    /// Ctrl+F o, Ctrl+F a (ou Ctrl+F s sans nom) : choix du fichier dans le
    /// buffer du bas, depuis le dossier du document courant, sinon
    /// `start_dir`.
    pub(super) fn browse(&mut self, purpose: Purpose) {
        let dir = self
            .buffer()
            .path
            .as_deref()
            .and_then(|p| p.parent())
            .map_or_else(|| self.start_dir.clone(), PathBuf::from);
        self.pane = Some(Pane::Files(FileBrowser::new(purpose, dir)));
        self.prompt = None;
        self.focus_pane();
        self.list_follow = true;
        self.pane_scroll = Some(Scroll::Top);
        self.message.clear();
    }

    /// Suite d'une ligne choisie dans la liste des fichiers.
    pub(super) fn chosen(&mut self, choice: Choice) {
        match choice {
            Choice::Moved => {
                self.list_follow = true;
                self.pane_scroll = Some(Scroll::Top);
            }
            Choice::Open(path) => {
                self.pane = None;
                self.focus_document();
                self.open(path);
            }
            Choice::Name { dir, name } => {
                let chord = keymap::chord_of(&Command::AskSaveAs);
                let prompt = FileNamePrompt::new(self.buffer().id, dir, name, chord);
                self.start_prompt(Prompt::FileName(prompt));
            }
            Choice::Image(path) => self.ask_link_or_embed(path),
            Choice::Error(message) => self.message = message,
        }
    }

    /// Entrée sur le nom du fichier : enregistrement dans le dossier choisi
    /// (« Remplacer ? » si le fichier existe).
    pub(super) fn submit_file_name(&mut self) {
        let Some(Prompt::FileName(prompt)) = &self.prompt else {
            return;
        };
        let Some(path) = file_browser::save_path(&prompt.dir, &prompt.input) else {
            self.message = "Donnez un nom de fichier.".to_owned();
            return;
        };
        let Some(index) = self.position_of(prompt.buffer) else {
            self.prompt = None;
            return;
        };
        self.prompt = None;
        self.pane = None;
        self.active = index;
        self.focus_document();
        self.run(Command::SaveAs(path));
    }

    /// Ouvre la cible d'un lien (clic ou Entrée).
    pub(super) fn follow(&mut self, target: &str, from_pane: bool) {
        let base = if from_pane {
            None
        } else {
            self.buffer()
                .path
                .as_deref()
                .and_then(|p| p.parent())
                .map(PathBuf::from)
        };
        match links::resolve(target, base.as_deref()) {
            Ok(links::Target::Web(url)) => self.system_open(url.as_ref(), &url),
            Ok(links::Target::File(path)) => {
                self.system_open(path.as_os_str(), &path.display().to_string());
            }
            Ok(links::Target::Crac(path)) => self.open(path),
            Ok(links::Target::Doc(page)) => self.run(Command::Help(page)),
            Err(message) => self.message = message,
        }
    }

    pub(super) fn system_open(&mut self, what: &std::ffi::OsStr, shown: &str) {
        self.message = match links::xdg_open(what) {
            Ok(()) => format!("Ouverture de {shown}"),
            Err(e) => format!("xdg-open : {e}"),
        };
    }

    pub(super) fn switch_to(&mut self, index: usize) {
        if index < self.buffers.len() {
            self.active = index;
            if let Some(Pane::Buffers { selected }) = &mut self.pane {
                *selected = index;
            }
            self.focus_document();
        }
    }

    pub(super) fn close_buffer(&mut self, id: BufferId) {
        if let Some(index) = self.position_of(id) {
            // Un document abandonné reste modifié : rien n'est écrit.
            self.save_view(index);
            self.buffers.remove(index);
            if self.buffers.is_empty() {
                self.add_buffer(None, Document::default(), None);
            }
            // Un autre document que le courant peut se fermer (question
            // restée ouverte pendant qu'on en change à la souris).
            let active = self.active - usize::from(index < self.active);
            self.switch_to(active.min(self.buffers.len() - 1));
        }
    }

    /// On renonce à quitter ou à fermer un document.
    pub(super) fn give_up(&mut self) {
        self.quitting = None;
        self.restarting = false;
        self.closing = None;
    }

    /// Quitter : chaque document modifié est affiché puis proposé à
    /// l'enregistrement, un à un, dans la barre d'état (`e` enregistrer, `n`
    /// ne pas enregistrer, `o` oups). `restart` : Cracotte se relance
    /// ensuite sur les mêmes documents.
    pub(super) fn start_quit(&mut self, restart: bool) {
        self.restarting = restart;
        self.quitting = Some(Vec::new());
        self.continue_quit();
    }

    /// Question pour le document modifié suivant, ou sortie s'il n'en reste
    /// pas.
    pub(super) fn continue_quit(&mut self) {
        let Some(skipped) = &self.quitting else {
            return;
        };
        match next_to_ask(&self.buffers, skipped) {
            Some(index) => {
                self.pane = None;
                self.switch_to(index);
                let buffer = &self.buffers[index];
                self.prompt = Some(Prompt::Ask(Question::Quit {
                    buffer: buffer.id,
                    name: buffer.file_name(),
                }));
                self.message.clear();
            }
            None => {
                self.prompt = None;
                self.save_views();
                self.allow_close = true;
                if self.restarting {
                    let paths = self.buffers.iter().filter_map(|b| b.path.clone());
                    update::restart_at_exit(paths.collect());
                }
            }
        }
    }

    /// Lettre tapée en réponse à la question de la barre d'état.
    pub(super) fn answer(&mut self, answer: Answer) {
        let Some(Prompt::Ask(question)) = self.prompt.take() else {
            return;
        };
        if answer == Answer::Cancel {
            self.message = match question {
                Question::Quit { .. } => "Sortie annulée.",
                Question::Close { .. } => "Fermeture annulée.",
                Question::Overwrite { .. } => "Rien n'a été enregistré.",
                Question::Untag { .. } => "Aucune étiquette retirée.",
                Question::Unplan { .. } => "Aucune date retirée.",
                Question::Image { .. } => "Aucune image insérée.",
                Question::Decrypt { .. } => "Le document reste chiffré.",
                Question::Deploy { .. } => "Rien n'a été mis en ligne.",
                Question::Sort { .. } => "Rien n'a été trié.",
                Question::Update { .. } => "Cracotte n'a pas été mis à jour.",
                Question::Restart { .. } => "La nouvelle version servira au prochain démarrage.",
                Question::AddLauncher { .. } | Question::RemoveLauncher => {
                    "Le menu du bureau n'a pas changé."
                }
            }
            .to_owned();
            return self.give_up();
        }
        match (question, answer) {
            (
                Question::Untag {
                    buffer,
                    block,
                    tags,
                },
                Answer::Untag(i),
            ) => {
                if let Some(tag) = tags.get(i) {
                    self.untag(buffer, block, tag);
                }
            }
            (Question::Sort { buffer, block }, Answer::Sort(key, reverse)) => {
                self.sort_table(buffer, block, key, reverse);
            }
            (Question::Unplan { buffer, block, .. }, Answer::Unplan(plan)) => {
                self.unplan(buffer, block, plan);
            }
            (Question::Deploy { deployment }, Answer::Deploy) => {
                self.start_deploy(deployment);
            }
            (Question::Update { newer }, Answer::Install) => {
                if let Some(package) = newer.package {
                    self.start_update(newer.version, package);
                }
            }
            (Question::Update { newer }, Answer::ShowRelease) => {
                self.system_open(newer.page.as_ref(), &newer.page);
            }
            (Question::Restart { .. }, Answer::Restart) => self.start_quit(true),
            (Question::AddLauncher { .. }, Answer::AddLauncher) => self.add_launcher(),
            (Question::AddLauncher { .. }, Answer::NeverAsk) => {
                self.message = format!(
                    "Le menu du bureau n'a pas changé ; {} pour y ajouter Cracotte.",
                    keymap::chord_of(&Command::DesktopLauncher)
                );
                self.stop_offering_launcher();
            }
            (Question::RemoveLauncher, Answer::RemoveLauncher) => self.remove_launcher(),
            (
                Question::Image {
                    buffer,
                    block,
                    path,
                },
                Answer::LinkImage | Answer::EmbedImage,
            ) => {
                let embed = answer == Answer::EmbedImage;
                self.insert_image_file(buffer, block, &path, embed);
            }
            (Question::Quit { buffer, .. }, Answer::Save) => self.save_before_leaving(buffer),
            (Question::Close { buffer, .. }, Answer::Save) => {
                self.closing = Some(buffer);
                self.save_before_leaving(buffer);
            }
            (Question::Quit { buffer, .. }, Answer::Discard) => {
                if let Some(skipped) = &mut self.quitting {
                    skipped.push(buffer);
                }
                self.continue_quit();
            }
            (Question::Close { buffer, .. }, Answer::Discard) => {
                self.close_buffer(buffer);
                self.message = "Document fermé sans être enregistré.".to_owned();
            }
            (Question::Overwrite { buffer, path }, Answer::Replace) => {
                match self.position_of(buffer) {
                    Some(index) => self.save_to(index, path),
                    None => self.continue_quit(),
                }
            }
            (Question::Decrypt { buffer, .. }, Answer::Decrypt) => {
                if let Some(index) = self.position_of(buffer) {
                    self.buffers[index].set_key(None);
                    self.switch_to(index);
                    self.run(Command::Save);
                }
            }
            _ => {}
        }
    }

    /// Enregistre le document `buffer` avant de le fermer ou de quitter :
    /// `save_to` le ferme ou passe au suivant ; sans nom, on le choisit
    /// d'abord dans le buffer du bas.
    fn save_before_leaving(&mut self, buffer: BufferId) {
        let Some(index) = self.position_of(buffer) else {
            return self.continue_quit();
        };
        match self.buffers[index].path.clone() {
            Some(path) => self.save_to(index, path),
            None => {
                self.browse(Purpose::SaveAs);
                self.message = "Enregistrer d'abord : choisissez où.".to_owned();
            }
        }
    }

    /// Ouvre `path` : revient à son document s'il est déjà ouvert, remplace le
    /// document vide de départ s'il n'a pas servi, en ajoute un sinon. Comme
    /// `find-file`, un chemin qui n'existe pas encore donne un document vide,
    /// créé au premier enregistrement.
    pub(super) fn open(&mut self, path: PathBuf) {
        let path = absolute(path);
        if let Some(index) = self
            .buffers
            .iter()
            .position(|b| b.path.as_ref() == Some(&path))
        {
            self.switch_to(index);
            return;
        }
        let (doc, disk) = match files::read(&path) {
            Ok(text) if cracotte::is_encrypted(&text) => return self.ask_password(path, text),
            Ok(text) => {
                self.message = format!("Lu {}", path.display());
                self.remember(&path);
                (cracotte::parse(&text), Some(text))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.message = format!("(Nouveau fichier) {}", path.display());
                (Document::default(), None)
            }
            Err(e) => {
                self.message = format!("Erreur : {} : {e}", path.display());
                return;
            }
        };
        self.install(path, doc, disk);
    }

    /// Document lu : il remplace le document vide de départ s'il n'a pas
    /// servi.
    fn install(&mut self, path: PathBuf, doc: Document, disk: Option<String>) {
        if self.buffer().is_blank() {
            self.buffers.remove(self.active);
        }
        self.add_buffer(Some(path), doc, disk);
    }

    /// Document chiffré à ouvrir : son mot de passe se saisit dans la barre
    /// d'état. S'il y en a déjà un à saisir (plusieurs fichiers donnés au
    /// lancement), il attend son tour.
    fn ask_password(&mut self, path: PathBuf, sealed: String) {
        let busy = match &self.prompt {
            Some(Prompt::Password(p)) => match &p.secret {
                Secret::Unlock { path: asked, .. } if *asked == path => return,
                Secret::Unlock { .. } => true,
                Secret::Lock { .. } => false,
            },
            _ => false,
        };
        if busy {
            if !self.locked.iter().any(|(p, _)| *p == path) {
                self.locked.push((path, sealed));
            }
            return;
        }
        // Pas de raccourci rappelé : on ouvre aussi par un lien, un fichier
        // récent ou au lancement.
        self.start_prompt(Prompt::Password(PasswordPrompt::new(
            Secret::Unlock { path, sealed },
            String::new(),
        )));
    }

    /// Mot de passe du document chiffré suivant à ouvrir, s'il y en a.
    pub(super) fn next_locked(&mut self) {
        if !self.locked.is_empty() {
            let (path, sealed) = self.locked.remove(0);
            self.ask_password(path, sealed);
        }
    }

    /// Ctrl+F c : nouveau mot de passe du document courant, saisi deux fois.
    pub(super) fn ask_new_password(&mut self) {
        let buffer = self.buffer();
        let secret = Secret::Lock {
            buffer: buffer.id,
            name: buffer.file_name(),
            first: None,
        };
        let chord = keymap::chord_of(&Command::Encrypt);
        self.start_prompt(Prompt::Password(PasswordPrompt::new(secret, chord)));
    }

    /// Ctrl+F d : enregistrer le document courant sans chiffrement, après
    /// confirmation.
    pub(super) fn ask_decrypt(&mut self) {
        let buffer = self.buffer();
        if !buffer.is_encrypted() {
            self.message = format!("« {} » n'est pas chiffré.", buffer.file_name());
            return;
        }
        self.prompt = Some(Prompt::Ask(Question::Decrypt {
            buffer: buffer.id,
            name: buffer.file_name(),
        }));
        self.message.clear();
    }

    /// Entrée sur le mot de passe.
    pub(super) fn submit_password(&mut self) {
        let Some(Prompt::Password(prompt)) = &mut self.prompt else {
            return;
        };
        if prompt.input.is_empty() {
            return prompt.restart(Some("Mot de passe vide."));
        }
        match &mut prompt.secret {
            Secret::Unlock { path, sealed } => match crypt::open(&prompt.input, sealed) {
                Ok((plain, key)) => {
                    let (path, sealed) = (path.clone(), std::mem::take(sealed));
                    self.prompt = None;
                    self.remember(&path);
                    self.message = format!("Lu {} (chiffré)", path.display());
                    self.install(path, cracotte::parse(&plain), Some(sealed));
                    self.buffer_mut().keep_key(key);
                    self.focus_document();
                    self.next_locked();
                }
                Err(crypt::Error::WrongPassword) => {
                    prompt.restart(Some("Mot de passe incorrect."));
                }
                Err(e) => {
                    let path = path.display().to_string();
                    self.prompt = None;
                    self.message = format!("Erreur : {path} : {e}");
                    self.next_locked();
                }
            },
            Secret::Lock { buffer, first, .. } => {
                let Some(first) = first.take() else {
                    *first = Some(std::mem::take(&mut prompt.input));
                    return prompt.restart(None);
                };
                if *first != *prompt.input {
                    return prompt.restart(Some("Les deux saisies diffèrent : recommencez."));
                }
                let buffer = *buffer;
                let key = crypt::Key::new(&prompt.input);
                self.prompt = None;
                let Some(index) = self.position_of(buffer) else {
                    return;
                };
                self.buffers[index].set_key(Some(key));
                self.switch_to(index);
                self.run(Command::Save);
            }
        }
    }

    /// Réécrit sans rien demander le fichier du document `index` si seul
    /// son état d'affichage (repli, curseur) a changé.
    pub(super) fn save_view(&mut self, index: usize) {
        let Some((path, text)) = self.buffers[index].view_to_write() else {
            return;
        };
        let written = self.buffers[index].encode(&text);
        match files::write(&path, &written) {
            Ok(()) => self.buffers[index].mark_saved(path, text, written),
            Err(e) => self.message = format!("Erreur : {} : {e}", path.display()),
        }
    }

    /// Avant de quitter : l'état d'affichage de chaque document non modifié.
    pub(super) fn save_views(&mut self) {
        for index in 0..self.buffers.len() {
            self.save_view(index);
        }
    }

    /// `path` passe en tête des fichiers récents.
    pub(super) fn remember(&mut self, path: &std::path::Path) {
        if let Err(e) = self.recent.push(path) {
            self.message = format!("Fichiers récents non enregistrés : {e}");
        }
    }

    pub(super) fn save_to(&mut self, index: usize, path: PathBuf) {
        let text = self.buffers[index].text();
        let written = self.buffers[index].encode(&text);
        match files::write(&path, &written) {
            Ok(()) => {
                let how = if self.buffers[index].is_encrypted() {
                    " (chiffré)"
                } else {
                    ""
                };
                self.message = format!("Écrit {}{how}", path.display());
                self.remember(&path);
                self.buffers[index].mark_saved(path, text, written);
                // Enregistré (directement ou par Enregistrer sous) avant de
                // le fermer ou de quitter.
                let id = self.buffers[index].id;
                if self.closing.take_if(|c| *c == id).is_some() {
                    self.close_buffer(id);
                }
                self.continue_quit();
            }
            Err(e) => {
                self.give_up();
                self.message = format!("Erreur : {} : {e}", path.display());
            }
        }
    }

    pub(super) fn update_title(&mut self, ctx: &egui::Context) {
        let buffer = self.buffer();
        let title = format!(
            "{}{} — Cracotte",
            if buffer.is_dirty() { "*" } else { "" },
            buffer.file_name()
        );
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    /// Fermeture de la fenêtre : demander avant de perdre des modifications.
    pub(super) fn handle_close(&mut self, ctx: &egui::Context) {
        if self.allow_close {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.any_dirty() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if self.quitting.is_none() {
                self.start_quit(false);
            }
        } else {
            self.save_views();
        }
    }
}

/// Premier document modifié, dans l'ordre d'ouverture, qu'on n'a pas
/// choisi d'abandonner.
fn next_to_ask(buffers: &[Buffer], skipped: &[BufferId]) -> Option<usize> {
    buffers
        .iter()
        .position(|b| b.is_dirty() && !skipped.contains(&b.id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buffer(id: BufferId, text: Option<&str>) -> Buffer {
        let mut buffer = Buffer::new(id, None, Document::default(), None);
        if let Some(text) = text {
            buffer.doc = cracotte::parse(text);
            buffer.refresh_dirty();
        }
        buffer
    }

    #[test]
    fn quitting_asks_each_modified_document_in_turn() {
        let buffers = vec![
            buffer(1, None),
            buffer(2, Some("Modifié\n")),
            buffer(3, None),
            buffer(4, Some("Aussi\n")),
        ];
        assert_eq!(next_to_ask(&buffers, &[]), Some(1));
        assert_eq!(next_to_ask(&buffers, &[2]), Some(3));
        assert_eq!(next_to_ask(&buffers, &[2, 4]), None);
    }
}
