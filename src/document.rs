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

/// Avancement : cases cochées sur le total.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
}

impl Progress {
    pub fn is_complete(self) -> bool {
        self.total > 0 && self.done == self.total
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

    /// Avancement des cases de la section, sous-sections comprises.
    pub fn progress(&self, section: Section) -> Progress {
        self.blocks[section.heading + 1..section.end]
            .iter()
            .filter_map(|b| match b.kind {
                Kind::Item { checked, .. } => Some(checked),
                _ => None,
            })
            .fold(Progress::default(), |p, checked| Progress {
                done: p.done + usize::from(checked),
                total: p.total + 1,
            })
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
    fn progress_counts_the_items_of_subsections() {
        let doc = parse("* A\n- [x] un\n** B\n- [ ] deux\n  - [x] trois\n* C\n- [ ] quatre\n");
        let a = doc.progress(doc.section(0).unwrap());
        assert_eq!((a.done, a.total), (2, 3));
        let c = doc.progress(doc.section(5).unwrap());
        assert_eq!((c.done, c.total), (0, 1));
    }
}
