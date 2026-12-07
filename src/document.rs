//! Modèle d'un document Cracotte, sans affichage : une suite de blocs que
//! l'éditeur modifie directement (WYSIWYG). Le texte du fichier n'est qu'un
//! format d'enregistrement (`parse`, `serialize`).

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
    next_id: BlockId,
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
    pub const ALL: [Priority; 3] = [Priority::A, Priority::B, Priority::C];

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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Paragraph,
    /// Niveau 1 à `MAX_LEVEL`.
    Heading(usize),
    /// Case à cocher ; `depth` : imbrication à partir de 0.
    Item {
        checked: bool,
        depth: usize,
    },
    /// `@nom valeur` du fichier, gardée sans être affichée (réservée aux
    /// blocs à venir : données lues par une API…). `text` vaut `nom valeur`.
    Directive,
}

impl Kind {
    pub fn is_text(self) -> bool {
        !matches!(self, Kind::Directive)
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Paragraph => "Texte",
            Kind::Heading(1) => "Titre 1",
            Kind::Heading(2) => "Titre 2",
            Kind::Heading(3) => "Titre 3",
            Kind::Heading(_) => "Titre",
            Kind::Item { .. } => "Case à cocher",
            Kind::Directive => "Directive",
        }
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
            next_id: 1,
        }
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
                (Kind::Item { checked, .. }, _) => progress.count(checked),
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
                Kind::Item { .. } => {}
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
                _ => break,
            }
        }
        children
    }

    /// Avancement des cases qui dépendent directement de la case `index`.
    pub fn item_progress(&self, index: usize) -> Progress {
        let mut progress = Progress::default();
        for child in self.item_children(index) {
            if let Kind::Item { checked, .. } = self.blocks[child].kind {
                progress.count(checked);
            }
        }
        progress
    }

    /// Titres à replier pour ne montrer que les tâches à faire (comme
    /// `C-c / t` dans Org) : tous, sauf ceux dont la section contient un
    /// sous-titre À FAIRE.
    pub fn folds_for_open_tasks(&self) -> Vec<BlockId> {
        (0..self.blocks.len())
            .filter_map(|index| {
                let section = self.section(index)?;
                let open = self.blocks[index + 1..section.end]
                    .iter()
                    .any(|b| b.task.state == Some(TodoState::Todo));
                (!open).then_some(self.blocks[index].id)
            })
            .collect()
    }

    /// Numéro de ligne (à partir de 1) du caractère `at` du bloc `block`,
    /// comme `L12` dans la ligne de mode d'Emacs : le titre du document, s'il
    /// y en a un, est la ligne 1 ; chaque bloc commence une ligne et chaque retour à la ligne
    /// d'un paragraphe en ajoute une. Les sections repliées comptent (elles
    /// sont dans le document), pas les directives (jamais affichées), ni les
    /// retours à la ligne automatiques.
    pub fn line_number(&self, block: BlockId, at: usize) -> Option<usize> {
        let mut line = usize::from(!self.title.is_empty());
        for b in self.blocks.iter().filter(|b| b.kind.is_text()) {
            line += 1;
            if b.id == block {
                return Some(line + b.text.chars().take(at).filter(|&c| c == '\n').count());
            }
            line += b.text.matches('\n').count();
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
    pub fn ancestors(&self, index: usize) -> Vec<usize> {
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

    /// Valeur de la première directive `@nom`.
    pub fn directive(&self, name: &str) -> Option<&str> {
        self.blocks
            .iter()
            .filter(|b| b.kind == Kind::Directive)
            .find_map(|b| {
                let (n, value) = b.text.split_once(' ').unwrap_or((&b.text, ""));
                (n == name).then_some(value)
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
