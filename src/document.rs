//! Modèle d'un document Cracotte, sans affichage : une suite de blocs que
//! l'éditeur modifie directement (WYSIWYG). Le texte du fichier n'est qu'un
//! format d'enregistrement (`parse`, `serialize`).

use crate::date::Timestamp;

/// Identifiant d'un bloc, stable tant que le document est ouvert (repli des
/// titres, curseur, identifiants egui).
pub type BlockId = u64;

/// Niveau de titre le plus profond.
pub const MAX_LEVEL: usize = 6;
/// Imbrication la plus profonde d'une case.
pub const MAX_DEPTH: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// Titre du document (vide : sans titre).
    pub title: String,
    pub blocks: Vec<Block>,
    /// Données des images intégrées (`@image.embed nom`), par nom ;
    /// écrites en fin de fichier (`@data nom type`), seulement celles
    /// qu'une image affiche encore.
    pub blobs: std::collections::BTreeMap<String, Blob>,
    next_id: BlockId,
}

/// Contenu d'un fichier intégré au document (image), tel quel : un PNG,
/// un JPEG… gardent leur compression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blob {
    /// Type MIME : `image/png`, `image/webp`…
    pub mime: String,
    pub data: std::sync::Arc<[u8]>,
    /// Empreinte du contenu : reconnaît la même image (doublon, cache
    /// des textures).
    pub hash: u64,
}

impl Blob {
    pub fn new(mime: &str, data: Vec<u8>) -> Self {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        data.hash(&mut hasher);
        Self {
            mime: mime.to_owned(),
            data: data.into(),
            hash: hasher.finish(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub id: BlockId,
    pub kind: Kind,
    /// Texte du bloc, sans balisage ; un paragraphe peut contenir des retours
    /// à la ligne.
    pub text: String,
    /// Liens posés sur des passages du texte, triés, sans chevauchement.
    pub links: Vec<Link>,
    /// État, priorité et affichage de l'avancement d'un titre (vide pour
    /// les autres blocs).
    pub task: Task,
    /// Étiquettes d'un titre (`:projet:urgent:` en fin de ligne dans le
    /// fichier), dans l'ordre, sans doublon ; vide pour les autres blocs.
    /// Les sous-titres en héritent (`Document::inherited_tags`).
    pub tags: Vec<String>,
    /// Dates posées dans le texte, triées, sans chevauchement : leur texte
    /// est `Timestamp::display` (`<2026-12-08 Tue>` dans le fichier).
    pub stamps: Vec<Stamp>,
    /// Date prévue, échéance et date de fin d'un titre (ligne
    /// `SCHEDULED: … DEADLINE: …` sous lui dans le fichier) ; vide pour les
    /// autres blocs.
    pub planning: Planning,
    /// Langage d'un bloc de code (`rust`, voir `code`), vide sans langage
    /// et pour les autres blocs.
    pub lang: String,
    /// Traits et alignement d'un tableau (vide pour les autres blocs ; ses
    /// cellules sont dans `text`, voir `table`).
    pub table: crate::table::Table,
    /// Mise en forme posée sur des passages du texte (gras, italique…),
    /// triée par style puis par début ; deux passages d'un même style ne se
    /// chevauchent ni ne se touchent (`inline::normalize_marks`). Des
    /// styles différents se superposent librement.
    pub marks: Vec<Mark>,
}

/// Style d'un passage du texte. Dans le fichier, comme en Markdown :
/// `**gras**`, `*italique*` (ou `_italique_`), `++souligné++`,
/// `~~barré~~`, `` `code` ``.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Style {
    Bold,
    Italic,
    Underline,
    Strike,
    /// Code dans le texte : chasse fixe sur fond de code, pris tel quel
    /// dans le fichier (ni lien, ni date, ni autre style à l'intérieur).
    Code,
}

impl Style {
    pub const ALL: [Style; 5] = [
        Style::Bold,
        Style::Italic,
        Style::Underline,
        Style::Strike,
        Style::Code,
    ];

    /// Délimiteur du fichier.
    pub fn delimiter(self) -> &'static str {
        match self {
            Style::Bold => "**",
            Style::Italic => "*",
            Style::Underline => "++",
            Style::Strike => "~~",
            Style::Code => "`",
        }
    }

    /// Bit du style dans un ensemble (`u8`).
    pub fn bit(self) -> u8 {
        1 << self as u8
    }

    pub fn label(self) -> &'static str {
        match self {
            Style::Bold => "Gras",
            Style::Italic => "Italique",
            Style::Underline => "Souligné",
            Style::Strike => "Barré",
            Style::Code => "Code",
        }
    }
}

/// Style posé sur les caractères `start..end` du texte d'un bloc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    pub start: usize,
    pub end: usize,
    pub style: Style,
}

/// Ce qui précède un élément de liste : une case (`- [ ]`), une puce
/// (`-`), un numéro (`1.`), calculé d'après sa place (voir
/// `Document::item_number`), ou le tiret cadratin d'une réplique (`—`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Marker {
    #[default]
    Check,
    Bullet,
    Number,
    Dialogue,
}

/// Nature d'une boîte (`> [info]` dans le fichier).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Callout {
    Info,
    Warning,
    Danger,
}

impl Callout {
    pub const ALL: [Callout; 3] = [Callout::Info, Callout::Warning, Callout::Danger];

    /// Mot-clé du fichier (en anglais) : `> [info]`.
    pub fn keyword(self) -> &'static str {
        match self {
            Callout::Info => "info",
            Callout::Warning => "warning",
            Callout::Danger => "danger",
        }
    }

    pub fn from_keyword(word: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|c| c.keyword().eq_ignore_ascii_case(word))
    }

    /// Libellé affiché dans le coin de la boîte.
    pub fn label(self) -> &'static str {
        match self {
            Callout::Info => "Info",
            Callout::Warning => "Attention",
            Callout::Danger => "Danger",
        }
    }
}

/// Date posée sur les caractères `start..end` du texte d'un bloc, qui
/// l'affichent (`Timestamp::display`). Une modification de ce texte la
/// retire (le texte reste).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    pub start: usize,
    pub end: usize,
    pub time: Timestamp,
}

/// Dates d'une entrée, comme les lignes de planification d'Org.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Planning {
    /// `SCHEDULED:` : jour où l'on prévoit de s'y mettre.
    pub scheduled: Option<Timestamp>,
    /// `DEADLINE:` : date limite.
    pub deadline: Option<Timestamp>,
    /// `CLOSED:` : moment où la tâche a été faite (gardé, affiché).
    pub closed: Option<Timestamp>,
}

impl Planning {
    pub fn is_empty(&self) -> bool {
        self.scheduled.is_none() && self.deadline.is_none() && self.closed.is_none()
    }
}

/// Date prévue ou échéance d'une entrée.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plan {
    Scheduled,
    Deadline,
}

impl Plan {
    pub fn get(self, planning: &Planning) -> Option<Timestamp> {
        match self {
            Plan::Scheduled => planning.scheduled,
            Plan::Deadline => planning.deadline,
        }
    }

    pub fn slot(self, planning: &mut Planning) -> &mut Option<Timestamp> {
        match self {
            Plan::Scheduled => &mut planning.scheduled,
            Plan::Deadline => &mut planning.deadline,
        }
    }

    /// `Prévu`, `Échéance`.
    pub fn label(self) -> &'static str {
        match self {
            Plan::Scheduled => "Prévu",
            Plan::Deadline => "Échéance",
        }
    }
}

/// Passage du texte d'un bloc (lien, date), en caractères.
pub trait Span {
    fn bounds(&self) -> (usize, usize);
    fn set_bounds(&mut self, start: usize, end: usize);
}

impl Span for Link {
    fn bounds(&self) -> (usize, usize) {
        (self.start, self.end)
    }
    fn set_bounds(&mut self, start: usize, end: usize) {
        (self.start, self.end) = (start, end);
    }
}

impl Span for Mark {
    fn bounds(&self) -> (usize, usize) {
        (self.start, self.end)
    }
    fn set_bounds(&mut self, start: usize, end: usize) {
        (self.start, self.end) = (start, end);
    }
}

impl Span for Stamp {
    fn bounds(&self) -> (usize, usize) {
        (self.start, self.end)
    }
    fn set_bounds(&mut self, start: usize, end: usize) {
        (self.start, self.end) = (start, end);
    }
}

/// État d'une tâche, posé sur un titre : `* TODO …`, `* DONE …` dans le
/// fichier, « À FAIRE », « FAIT » dans la page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TodoState {
    Todo,
    Done,
}

impl TodoState {
    /// Mot-clé du fichier (en anglais, comme toute la syntaxe).
    pub fn keyword(self) -> &'static str {
        match self {
            TodoState::Todo => "TODO",
            TodoState::Done => "DONE",
        }
    }

    pub fn from_keyword(word: &str) -> Option<Self> {
        [TodoState::Todo, TodoState::Done]
            .into_iter()
            .find(|s| s.keyword() == word)
    }

    /// Libellé affiché devant le titre.
    pub fn label(self) -> &'static str {
        match self {
            TodoState::Todo => "À FAIRE",
            TodoState::Done => "FAIT",
        }
    }

    /// Sans état → À FAIRE → FAIT → sans état, comme `C-c C-t` dans Org.
    pub fn cycle(state: Option<Self>) -> Option<Self> {
        match state {
            None => Some(TodoState::Todo),
            Some(TodoState::Todo) => Some(TodoState::Done),
            Some(TodoState::Done) => None,
        }
    }
}

/// Priorité d'un titre : `[#A]` (la plus haute), `[#B]`, `[#C]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    A,
    B,
    C,
}

impl Priority {
    pub(crate) const ALL: [Priority; 3] = [Priority::A, Priority::B, Priority::C];

    pub fn letter(self) -> char {
        match self {
            Priority::A => 'A',
            Priority::B => 'B',
            Priority::C => 'C',
        }
    }

    pub fn from_letter(c: char) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.letter() == c)
    }

    /// Priorité plus haute (`delta < 0`) ou plus basse, sur l'échelle
    /// A, B, C, sans priorité : monter depuis « sans » donne C, descendre
    /// depuis C la retire.
    pub fn shift(priority: Option<Self>, delta: i32) -> Option<Self> {
        let rank = priority.map_or(3, |p| p as i32);
        let rank = (rank + delta).clamp(0, 3);
        Self::ALL.get(rank as usize).copied()
    }
}

/// Ce qu'un titre porte en plus de son texte.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Task {
    pub state: Option<TodoState>,
    pub priority: Option<Priority>,
    /// Avancement affiché en pourcentage (`[60%]`) plutôt qu'en fraction
    /// (`[3/5]`) ; `[%]` en fin de titre dans le fichier.
    pub percent: bool,
}

/// Lien sur les caractères `start..end` du texte d'un bloc (positions en
/// caractères). Dans le fichier : `[texte](cible)`. Cibles reconnues :
/// `file://`, `http://`, `https://`, `crac://`, `doc://`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub start: usize,
    pub end: usize,
    pub target: String,
}

impl Block {
    /// Lien sous un curseur placé en `at`, extrémités comprises (modifier,
    /// supprimer un lien).
    pub fn link_at(&self, at: usize) -> Option<usize> {
        self.links.iter().position(|l| l.start <= at && at <= l.end)
    }

    /// Lien qui contient le caractère `at` (ouvrir au clic ou par Entrée).
    pub fn link_under(&self, at: usize) -> Option<&Link> {
        self.links.iter().find(|l| l.start <= at && at < l.end)
    }

    /// Date sous un curseur placé en `at`, extrémités comprises.
    pub fn stamp_at(&self, at: usize) -> Option<usize> {
        self.stamps
            .iter()
            .position(|s| s.start <= at && at <= s.end)
    }

    /// Le texte a changé (`old` → `text`) : liens et dates le suivent ; une
    /// date dont le texte n'est plus le sien disparaît.
    pub fn follow_text(&mut self, old: &str) {
        crate::inline::adjust(old, &self.text, &mut self.links);
        crate::inline::adjust(old, &self.text, &mut self.stamps);
        crate::inline::keep_stamps(&self.text, &mut self.stamps);
        crate::inline::adjust(old, &self.text, &mut self.marks);
        self.settle_marks();
    }

    /// Mise en forme ramenée à ce que le fichier sait écrire
    /// (`inline::settle`).
    pub fn settle_marks(&mut self) {
        crate::inline::settle(&self.text, &self.links, &self.stamps, &mut self.marks);
    }

    /// Styles du caractère `at` (bits de `Style::bit`).
    pub fn styles_at(&self, at: usize) -> u8 {
        self.marks
            .iter()
            .filter(|m| m.start <= at && at < m.end)
            .fold(0, |set, m| set | m.style.bit())
    }

    /// Échéance d'un titre qui n'est pas FAIT, si elle est dépassée ou
    /// proche (dans les jours de son alerte, `-3d`, ou 14 par défaut) :
    /// jours qui restent, négatif si elle est passée. Même règle que
    /// l'agenda (`Timestamp::due_in`).
    pub fn deadline_due(&self, today: crate::date::Date) -> Option<i64> {
        if !matches!(self.kind, Kind::Heading(_)) || self.task.state == Some(TodoState::Done) {
            return None;
        }
        let todo = self.task.state == Some(TodoState::Todo);
        self.planning.deadline?.due_in(today, todo)
    }

    /// Titre seulement : état, priorité, étiquettes et dates d'entrée.
    pub fn clear_heading_data(&mut self) {
        self.task = Task::default();
        self.tags.clear();
        self.planning = Planning::default();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Paragraph,
    /// Niveau 1 à `MAX_LEVEL`.
    Heading(usize),
    /// Élément de liste : case à cocher, puce ou numéro (`marker`) ;
    /// `depth` : imbrication à partir de 0 ; `checked` ne vaut que pour une
    /// case (toujours faux sinon).
    Item {
        checked: bool,
        depth: usize,
        marker: Marker,
    },
    /// Instruction `@nom valeur` du fichier, cachée sauf à la demande
    /// (Ctrl+D @). `text` vaut `nom valeur` ; une instruction à clefs
    /// (`@api.url …`, `@api.method …`) a une ligne par clef, `api.url …`
    /// (voir `instruction`). `local` : collée sous un bloc dans le fichier,
    /// elle le concerne (repli d'un titre…) et le suit ; sinon (en tête ou
    /// après une ligne vide), elle concerne le document.
    Directive {
        local: bool,
    },
    /// Image, affichée dans la page à sa place : une instruction `@image`
    /// dans le fichier (`text` : `image.file chemin`, `image.size 320x200`,
    /// voir `picture`). Le curseur s'y pose (sélection), sans texte où
    /// écrire.
    Image,
    /// Bloc de code (`@code rust` … `@end code` dans le fichier) : texte
    /// tel quel, en chasse fixe, coloré selon `Block::lang`, sans lien ni
    /// date ; Entrée y passe à la ligne.
    Code,
    /// Citation (`> texte` dans le fichier, une ligne par ligne du texte) :
    /// texte en retrait derrière un trait ; Entrée y passe à la ligne,
    /// comme dans le code.
    Quote,
    /// Boîte d'information, d'avertissement ou de danger (`> [info]` puis
    /// ses lignes `> texte`) : texte sur un fond, comme le code ; Entrée y
    /// passe à la ligne.
    Callout(Callout),
    /// Tableau (`| a | b |` dans le fichier) : cellules dans `text`,
    /// séparées par des tabulations, rangées par des retours à la ligne
    /// (voir `table`) ; traits et alignement dans `Block::table`.
    Table,
}

impl Kind {
    /// Bloc de texte, où l'on écrit (ni instruction ni image).
    pub fn is_text(self) -> bool {
        !matches!(self, Kind::Directive { .. } | Kind::Image)
    }

    /// Bloc où se pose le curseur : texte ou image.
    pub fn is_selectable(self) -> bool {
        self.is_text() || self == Kind::Image
    }

    /// Instruction collée sous un bloc, qui le concerne.
    pub fn is_local(self) -> bool {
        matches!(self, Kind::Directive { local: true })
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Paragraph => "Texte",
            Kind::Heading(1) => "Titre 1",
            Kind::Heading(2) => "Titre 2",
            Kind::Heading(3) => "Titre 3",
            Kind::Heading(_) => "Titre",
            Kind::Item {
                marker: Marker::Check,
                ..
            } => "Case à cocher",
            Kind::Item {
                marker: Marker::Bullet,
                ..
            } => "Liste à puces",
            Kind::Item {
                marker: Marker::Number,
                ..
            } => "Liste numérotée",
            Kind::Item {
                marker: Marker::Dialogue,
                ..
            } => "Dialogue",
            Kind::Directive { .. } => "Instruction",
            Kind::Image => "Image",
            Kind::Code => "Code",
            Kind::Quote => "Citation",
            Kind::Callout(Callout::Info) => "Boîte d'information",
            Kind::Callout(Callout::Warning) => "Boîte d'avertissement",
            Kind::Callout(Callout::Danger) => "Boîte de danger",
            Kind::Table => "Tableau",
        }
    }

    /// Bloc de texte sur plusieurs lignes où Entrée passe à la ligne :
    /// code, citation, boîte. On en sort par les flèches.
    pub fn is_multiline(self) -> bool {
        matches!(self, Kind::Code | Kind::Quote | Kind::Callout(_))
    }

    /// Case à cocher (élément de liste dont la marque est une case).
    pub fn is_checkbox(self) -> bool {
        matches!(
            self,
            Kind::Item {
                marker: Marker::Check,
                ..
            }
        )
    }

    /// Citation ou boîte : `> …` dans le fichier.
    pub fn is_quoted(self) -> bool {
        matches!(self, Kind::Quote | Kind::Callout(_))
    }
}

/// Une section : un titre et les blocs qui le suivent jusqu'au prochain
/// titre de même niveau ou de niveau supérieur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Section {
    /// Indice du titre dans `Document::blocks`.
    pub heading: usize,
    /// Indice du premier bloc après la section (exclu).
    pub end: usize,
}

/// Avancement : tâches faites (cases cochées, titres FAIT) sur le total.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
}

impl Progress {
    pub fn is_complete(self) -> bool {
        self.total > 0 && self.done == self.total
    }

    /// Pourcentage fait, arrondi vers le bas (0 sans tâche).
    pub fn percent(self) -> usize {
        (self.done * 100).checked_div(self.total).unwrap_or(0)
    }

    fn count(&mut self, done: bool) {
        self.done += usize::from(done);
        self.total += 1;
    }
}

impl Default for Document {
    /// Document vide : un paragraphe où écrire.
    fn default() -> Self {
        let mut doc = Self::empty();
        doc.push(Kind::Paragraph, String::new());
        doc
    }
}

impl Document {
    /// Sans aucun bloc (avant lecture d'un fichier).
    pub fn empty() -> Self {
        Self {
            title: String::new(),
            blocks: Vec::new(),
            blobs: Default::default(),
            next_id: 1,
        }
    }

    /// Intègre `blob` au document ; renvoie son nom. La même image déjà
    /// intégrée n'est pas ajoutée deux fois.
    pub fn add_blob(&mut self, blob: Blob) -> String {
        if let Some((name, _)) = self
            .blobs
            .iter()
            .find(|(_, b)| b.hash == blob.hash && b.data == blob.data)
        {
            return name.clone();
        }
        let name = (1..)
            .map(|n| format!("img{n}"))
            .find(|name| !self.blobs.contains_key(name))
            .unwrap_or_default();
        self.blobs.insert(name.clone(), blob);
        name
    }

    pub fn new_block(&mut self, kind: Kind, text: String) -> Block {
        let id = self.next_id;
        self.next_id += 1;
        Block {
            id,
            kind,
            text,
            links: Vec::new(),
            task: Task::default(),
            tags: Vec::new(),
            stamps: Vec::new(),
            planning: Planning::default(),
            lang: String::new(),
            table: crate::table::Table::default(),
            marks: Vec::new(),
        }
    }

    pub fn push(&mut self, kind: Kind, text: String) {
        let block = self.new_block(kind, text);
        self.blocks.push(block);
    }

    pub fn index_of(&self, id: BlockId) -> Option<usize> {
        self.blocks.iter().position(|b| b.id == id)
    }

    /// Un document doit toujours avoir un bloc de texte où placer le curseur.
    pub fn ensure_editable(&mut self) {
        if !self.blocks.iter().any(|b| b.kind.is_text()) {
            self.push(Kind::Paragraph, String::new());
        }
    }

    /// Section ouverte par le titre d'indice `heading`.
    pub fn section(&self, heading: usize) -> Option<Section> {
        let Kind::Heading(level) = self.blocks.get(heading)?.kind else {
            return None;
        };
        let end = self.blocks[heading + 1..]
            .iter()
            .position(|b| matches!(b.kind, Kind::Heading(l) if l <= level))
            .map_or(self.blocks.len(), |offset| heading + 1 + offset);
        Some(Section { heading, end })
    }

    /// Avancement de la section : ses cases, sous-sections comprises, et
    /// ses sous-titres qui ont un état. Un sous-titre à faire ou fait compte
    /// pour une tâche, ce qu'il contient n'est pas recompté (son propre
    /// avancement le détaille) ; un sous-titre sans état est transparent.
    pub fn progress(&self, section: Section) -> Progress {
        let mut progress = Progress::default();
        let mut index = section.heading + 1;
        while index < section.end {
            let block = &self.blocks[index];
            match (block.kind, block.task.state) {
                (
                    Kind::Item {
                        checked,
                        marker: Marker::Check,
                        ..
                    },
                    _,
                ) => progress.count(checked),
                (Kind::Heading(_), Some(state)) => {
                    progress.count(state == TodoState::Done);
                    index = self.section(index).map_or(index + 1, |s| s.end);
                    continue;
                }
                _ => {}
            }
            index += 1;
        }
        progress
    }

    /// Case dont la case `index` dépend directement (la plus proche
    /// au-dessus, moins imbriquée, dans la même liste).
    pub fn item_parent(&self, index: usize) -> Option<usize> {
        let Kind::Item { depth, .. } = self.blocks.get(index)?.kind else {
            return None;
        };
        for i in (0..index).rev() {
            match self.blocks[i].kind {
                Kind::Item { depth: d, .. } if d < depth => return Some(i),
                // Les instructions d'une case ne coupent pas la liste.
                Kind::Item { .. } | Kind::Directive { local: true } => {}
                _ => return None,
            }
        }
        None
    }

    /// Cases qui dépendent directement de la case `index`.
    pub fn item_children(&self, index: usize) -> Vec<usize> {
        let Some(Kind::Item { depth, .. }) = self.blocks.get(index).map(|b| b.kind) else {
            return Vec::new();
        };
        let mut children = Vec::new();
        // Plus petite imbrication vue depuis `index` : une case n'en dépend
        // directement que si aucune case moins imbriquée ne la précède.
        let mut lowest = usize::MAX;
        for (i, block) in self.blocks.iter().enumerate().skip(index + 1) {
            match block.kind {
                Kind::Item { depth: d, .. } if d > depth => {
                    if d <= lowest {
                        children.push(i);
                        lowest = d;
                    }
                }
                Kind::Directive { local: true } => {}
                _ => break,
            }
        }
        children
    }

    /// Avancement des cases qui dépendent directement de l'élément
    /// `index` (les puces et numéros ne comptent pas).
    pub fn item_progress(&self, index: usize) -> Progress {
        let mut progress = Progress::default();
        for child in self.item_children(index) {
            if let Kind::Item {
                checked,
                marker: Marker::Check,
                ..
            } = self.blocks[child].kind
            {
                progress.count(checked);
            }
        }
        progress
    }

    /// Numéro de l'élément `index` d'une liste numérotée : sa place parmi
    /// les numéros qui le précèdent au même niveau, sans rien d'autre entre
    /// eux (les éléments plus imbriqués et les instructions ne coupent pas
    /// la liste). `None` si ce n'est pas un numéro.
    pub fn item_number(&self, index: usize) -> Option<usize> {
        let Kind::Item {
            depth,
            marker: Marker::Number,
            ..
        } = self.blocks.get(index)?.kind
        else {
            return None;
        };
        let mut number = 1;
        for block in self.blocks[..index].iter().rev() {
            match block.kind {
                Kind::Item {
                    depth: d,
                    marker: Marker::Number,
                    ..
                } if d == depth => number += 1,
                Kind::Item { depth: d, .. } if d > depth => {}
                Kind::Directive { local: true } => {}
                _ => break,
            }
        }
        Some(number)
    }

    /// Titres à replier pour ne montrer que les tâches à faire (comme
    /// `C-c / t` dans Org) : tous, sauf ceux dont la section contient un
    /// sous-titre À FAIRE.
    pub fn folds_for_open_tasks(&self) -> Vec<BlockId> {
        self.folds_except(|b| b.task.state == Some(TodoState::Todo))
    }

    /// Titres à replier pour ne montrer que les échéances proches ou
    /// dépassées (comme `C-c / d` dans Org) : tous, sauf ceux dont la
    /// section contient un sous-titre à échéance (`Block::deadline_due`).
    pub fn folds_for_deadlines(&self, today: crate::date::Date) -> Vec<BlockId> {
        self.folds_except(|b| b.deadline_due(today).is_some())
    }

    /// Tous les titres, sauf ceux dont la section contient un bloc qui
    /// répond à `keep`.
    fn folds_except(&self, keep: impl Fn(&Block) -> bool) -> Vec<BlockId> {
        (0..self.blocks.len())
            .filter_map(|index| {
                let section = self.section(index)?;
                let kept = self.blocks[index + 1..section.end].iter().any(&keep);
                (!kept).then_some(self.blocks[index].id)
            })
            .collect()
    }

    /// Échéances proches ou dépassées.
    pub fn due_count(&self, today: crate::date::Date) -> usize {
        self.blocks
            .iter()
            .filter(|b| b.deadline_due(today).is_some())
            .count()
    }

    /// Numéro de ligne (à partir de 1) du caractère `at` du bloc `block`,
    /// comme `L12` dans la ligne de mode d'Emacs : le titre du document, s'il
    /// y en a un, est la ligne 1 ; chaque bloc commence une ligne et chaque retour à la ligne
    /// d'un paragraphe en ajoute une. Les sections repliées comptent (elles
    /// sont dans le document), pas les directives (jamais affichées), ni les
    /// retours à la ligne automatiques.
    pub fn line_number(&self, block: BlockId, at: usize) -> Option<usize> {
        let mut line = usize::from(!self.title.is_empty());
        for b in self.blocks.iter().filter(|b| b.kind.is_selectable()) {
            line += 1;
            // Un tableau : une ligne par rangée, par trait, et pour
            // l'alignement imposé.
            let rules = |row: usize| {
                usize::from(b.table.align.iter().any(|a| a.letter().is_some()))
                    + b.table.rules.iter().filter(|&&r| r <= row).count()
            };
            let table = b.kind == Kind::Table;
            if b.id == block {
                let row = b.text.chars().take(at).filter(|&c| c == '\n').count();
                return Some(line + row + if table { rules(row) } else { 0 });
            }
            line += b.text.matches('\n').count();
            if table {
                line += rules(usize::MAX);
            }
        }
        None
    }

    /// Titre de l'entrée où se trouve le bloc `index` : lui-même s'il est
    /// un titre, sinon le titre le plus proche au-dessus (comme les
    /// commandes d'étiquettes d'Org, qui portent sur le titre de l'entrée).
    pub fn entry_heading(&self, index: usize) -> Option<usize> {
        (0..=index.min(self.blocks.len().checked_sub(1)?))
            .rev()
            .find(|&i| matches!(self.blocks[i].kind, Kind::Heading(_)))
    }

    /// Titres dont le titre `index` est une sous-section, du plus haut au
    /// plus proche.
    pub(crate) fn ancestors(&self, index: usize) -> Vec<usize> {
        let Some(Kind::Heading(mut level)) = self.blocks.get(index).map(|b| b.kind) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for i in (0..index).rev() {
            if let Kind::Heading(l) = self.blocks[i].kind
                && l < level
            {
                out.push(i);
                level = l;
            }
        }
        out.reverse();
        out
    }

    /// Étiquettes héritées par le titre `index` : celles des titres qui le
    /// contiennent, du plus haut au plus proche, sans doublon ni celles
    /// qu'il porte lui-même (héritage d'Org, `org-use-tag-inheritance`).
    pub fn inherited_tags(&self, index: usize) -> Vec<String> {
        let own = self.blocks.get(index).map_or(&[][..], |b| &b.tags[..]);
        let mut out: Vec<String> = Vec::new();
        for ancestor in self.ancestors(index) {
            for tag in &self.blocks[ancestor].tags {
                if !own.contains(tag) && !out.contains(tag) {
                    out.push(tag.clone());
                }
            }
        }
        out
    }

    /// Toutes les étiquettes du titre `index`, héritées puis les siennes
    /// (pour filtrer).
    pub fn tags(&self, index: usize) -> Vec<String> {
        let mut out = self.inherited_tags(index);
        if let Some(block) = self.blocks.get(index) {
            out.extend(block.tags.iter().cloned());
        }
        out
    }

    /// Fin du bloc `index` et de ses instructions locales (indice du bloc
    /// suivant) : un bloc se déplace avec elles, un bloc inséré après lui
    /// va après elles.
    pub fn attached_end(&self, index: usize) -> usize {
        let mut end = index + 1;
        while self.blocks.get(end).is_some_and(|b| b.kind.is_local()) {
            end += 1;
        }
        end
    }

    /// Bloc de texte juste au-dessus du bloc `index`, par-dessus ses
    /// instructions locales ; `None` s'il n'y en a pas (début, instruction
    /// du document).
    pub fn previous_text(&self, index: usize) -> Option<usize> {
        let mut i = index.checked_sub(1)?;
        while self.blocks[i].kind.is_local() {
            i = i.checked_sub(1)?;
        }
        self.blocks[i].kind.is_text().then_some(i)
    }

    /// Bloc que concerne l'instruction locale `index` (le bloc de texte
    /// au-dessus d'elle).
    pub fn owner(&self, index: usize) -> Option<usize> {
        if !self.blocks.get(index)?.kind.is_local() {
            return None;
        }
        self.previous_text(index)
    }

    /// Valeur de la première instruction `@nom` (sa ligne `@nom valeur`,
    /// sans les lignes de clefs qui la suivent).
    pub fn directive(&self, name: &str) -> Option<&str> {
        self.blocks
            .iter()
            .filter(|b| !b.kind.is_text())
            .find_map(|b| {
                let first = b.text.lines().next().unwrap_or("");
                let (n, value) = first.split_once(' ').unwrap_or((first, ""));
                (n == name).then_some(value.trim())
            })
    }
}

#[cfg(test)]
mod tests {
    use crate::parse;

    #[test]
    fn a_section_ends_at_the_next_heading_of_the_same_level() {
        let doc = parse("* A\ntexte\n** B\n- [x] un\n* C\n- [ ] deux\n");
        assert_eq!(doc.section(0).unwrap().end, 4);
        assert_eq!(doc.section(2).unwrap().end, 4);
        assert_eq!(doc.section(1), None);
    }

    #[test]
    fn line_numbers_count_blocks_and_line_breaks() {
        let doc = parse("@title T\n* A\nun\ndeux\ntrois\n@api x\n- [ ] b\n");
        // Titre : 1 ; « * A » : 2 ; paragraphe de trois lignes : 3 à 5.
        assert_eq!(doc.line_number(doc.blocks[0].id, 0), Some(2));
        let paragraph = doc.blocks[1].id;
        assert_eq!(doc.line_number(paragraph, 0), Some(3));
        assert_eq!(doc.line_number(paragraph, 5), Some(4));
        assert_eq!(doc.line_number(paragraph, 100), Some(5));
        // La directive ne compte pas.
        assert_eq!(doc.line_number(doc.blocks[3].id, 0), Some(6));
        assert_eq!(doc.line_number(999, 0), None);
        // Sans titre, le premier bloc est la ligne 1.
        let doc = parse("* A\n");
        assert_eq!(doc.line_number(doc.blocks[0].id, 0), Some(1));
    }

    #[test]
    fn a_subheading_with_a_state_counts_as_one_task() {
        let doc = parse(
            "* Projet\n- [x] a\n** TODO B\n- [x] b1\n- [ ] b2\n** DONE C\n** Notes\n- [ ] d\n*** DONE E\n",
        );
        let p = doc.progress(doc.section(0).unwrap());
        // a, B, C, d, E : B et C comptent sans leurs cases.
        assert_eq!((p.done, p.total), (3, 5));
        assert_eq!(p.percent(), 60);
        let b = doc.progress(doc.section(2).unwrap());
        assert_eq!((b.done, b.total), (1, 2));
    }

    #[test]
    fn items_know_their_parent_and_children() {
        let doc = parse("- [ ] a\n  - [x] b\n    - [ ] c\n  - [ ] d\n- [ ] e\ntexte\n  - [ ] f\n");
        assert_eq!(doc.item_children(0), vec![1, 3]);
        assert_eq!(doc.item_children(1), vec![2]);
        assert_eq!(doc.item_parent(2), Some(1));
        assert_eq!(doc.item_parent(3), Some(0));
        assert_eq!(doc.item_parent(4), None);
        // Un paragraphe coupe la liste.
        assert_eq!(doc.item_parent(6), None);
        let p = doc.item_progress(0);
        assert_eq!((p.done, p.total), (1, 2));
    }

    #[test]
    fn showing_open_tasks_folds_everything_else() {
        let doc = parse("* A\n** TODO B\ntexte\n** C\n* D\n** DONE E\n");
        let ids = |indices: &[usize]| {
            indices
                .iter()
                .map(|&i| doc.blocks[i].id)
                .collect::<Vec<_>>()
        };
        assert_eq!(doc.folds_for_open_tasks(), ids(&[1, 3, 4, 5]));
    }

    #[test]
    fn showing_deadlines_keeps_those_due_soon() {
        let today = crate::date::Date::new(2026, 12, 7).unwrap();
        let doc = parse(
            "* A\n** B\nDEADLINE: <2026-12-10 Thu>\n** C\nDEADLINE: <2027-01-30 Sat>\n* D\n** DONE E\nDEADLINE: <2026-12-01 Tue>\n** F\nDEADLINE: <2026-12-20 Sun -1w>\n** G\nDEADLINE: <2026-11-20 Fri>\n",
        );
        assert_eq!(doc.blocks[1].deadline_due(today), Some(3));
        assert_eq!(doc.blocks[2].deadline_due(today), None, "loin");
        assert_eq!(doc.blocks[4].deadline_due(today), None, "faite");
        assert_eq!(
            doc.blocks[5].deadline_due(today),
            None,
            "alerte d'une semaine"
        );
        assert_eq!(doc.blocks[6].deadline_due(today), Some(-17), "dépassée");
        let yearly = parse("* Anniversaire\nDEADLINE: <2020-12-10 Thu +1y>\n");
        assert_eq!(
            yearly.blocks[0].deadline_due(today),
            Some(3),
            "sans état, répétée : sa prochaine occurrence"
        );
        let task = parse("* TODO Loyer\nDEADLINE: <2026-12-01 Tue +1m>\n");
        assert_eq!(
            task.blocks[0].deadline_due(today),
            Some(-6),
            "tâche répétée en retard"
        );
        assert_eq!(doc.due_count(today), 2);
        let ids = |indices: &[usize]| {
            indices
                .iter()
                .map(|&i| doc.blocks[i].id)
                .collect::<Vec<_>>()
        };
        assert_eq!(doc.folds_for_deadlines(today), ids(&[1, 2, 4, 5, 6]));
    }

    #[test]
    fn priorities_and_states_cycle() {
        use super::{Priority, TodoState};
        assert_eq!(Priority::shift(None, -1), Some(Priority::C));
        assert_eq!(Priority::shift(Some(Priority::A), -1), Some(Priority::A));
        assert_eq!(Priority::shift(Some(Priority::C), 1), None);
        assert_eq!(TodoState::cycle(None), Some(TodoState::Todo));
        assert_eq!(TodoState::cycle(Some(TodoState::Done)), None);
    }

    #[test]
    fn subheadings_inherit_the_tags_of_their_ancestors() {
        let doc = parse("* A :projet:\n** B :urgent:projet:\ntexte\n*** C\n** D\n* E :autre:\n");
        assert_eq!(doc.blocks[0].tags, ["projet"]);
        assert!(doc.inherited_tags(0).is_empty());
        // B porte déjà « projet » : rien d'hérité en double.
        assert!(doc.inherited_tags(1).is_empty());
        assert_eq!(doc.inherited_tags(3), ["projet", "urgent"]);
        assert_eq!(doc.tags(3), ["projet", "urgent"]);
        assert_eq!(doc.inherited_tags(4), ["projet"]);
        assert!(doc.inherited_tags(5).is_empty());
        // Le texte n'est pas un titre : pas d'étiquettes.
        assert!(doc.inherited_tags(2).is_empty());
        assert_eq!(doc.entry_heading(2), Some(1));
        assert_eq!(doc.entry_heading(0), Some(0));
        assert_eq!(parse("texte\n* A\n").entry_heading(0), None);
    }

    #[test]
    fn progress_counts_the_items_of_subsections() {
        let doc = parse("* A\n- [x] un\n** B\n- [ ] deux\n  - [x] trois\n* C\n- [ ] quatre\n");
        let a = doc.progress(doc.section(0).unwrap());
        assert_eq!((a.done, a.total), (2, 3));
        let c = doc.progress(doc.section(5).unwrap());
        assert_eq!((c.done, c.total), (0, 1));
    }
}
