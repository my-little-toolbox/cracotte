//! Raccourcis composés, à la manière d'Emacs : Ctrl+<préfixe> puis une
//! touche. Le préfixe est mnémonique (f : fichier, t : titre, k : case,
//! « checK », e : état d'une tâche, g : étiquette, « taG », j : date,
//! « Jour », r : agenda, « Rendez-vous », o : objet (image), l : tableau,
//! « tabLeau », m : mise en forme, h : aide…). Ctrl+C, Ctrl+V, Ctrl+X restent copier, coller,
//! couper. Échap annule un préfixe en attente ; `h` après n'importe quel
//! préfixe ouvre sa page du manuel (`manual/*.crac`) dans le buffer du bas.
//!
//! La table `BINDINGS` est la seule source des menus : tout raccourci y
//! figure, avec son texte exact. Seules exceptions, les touches de frappe
//! de l'éditeur, Tab / Maj+Tab (repli, comme dans Org), Ctrl+Espace
//! (recherche d'actions, demandée) et Ctrl+flèches (d'un titre à l'autre,
//! demandé : on les enchaîne sans retaper de préfixe), lus dans
//! `raw_input_hook` ; `Ctrl+T r`, `Ctrl+D c`, `Ctrl+H r` et `Ctrl+T` suivi
//! d'une flèche en sont les entrées de menu. Le manuel décrit chaque raccourci ; un
//! test vérifie qu'aucun n'y manque.
//!
//! L'automate (`Chords::filter`) agit sur les évènements bruts, avant
//! qu'egui ne les distribue : la touche qui suit un préfixe n'atteint
//! jamais le texte (et Ctrl+K, Ctrl+H, qui effacent du texte dans egui, ne
//! lui parviennent pas).

use cracotte::document::{Callout, Kind, Marker, Plan, Priority, Style, TodoState};
use cracotte::ops::{NewBlock, Op, TableOp};
use cracotte::outline::Step;
use eframe::egui::{Event, Key, Modifiers};

use super::agenda::Span;
use super::prompt::AgendaQuery;
use super::{Command, manual};

/// Menu où apparaît un raccourci.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    File,
    Insert,
    Title,
    List,
    Task,
    Paragraph,
    Format,
    Block,
    Link,
    Object,
    Table,
    Tag,
    Date,
    View,
    Go,
    Agenda,
    Help,
}

/// Un préfixe : lettre après Ctrl, domaine, et page du manuel qui le
/// décrit (`manual/<page>.crac`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Prefix {
    pub key: char,
    pub name: &'static str,
    pub page: &'static str,
}

const fn prefix(key: char, name: &'static str, page: &'static str) -> Prefix {
    Prefix { key, name, page }
}

/// Les préfixes, dans l'ordre des menus et de l'aide.
pub const PREFIXES: [Prefix; 15] = [
    prefix('f', "Fichier", "fichier"),
    prefix('t', "Titre", "titre"),
    prefix('k', "Liste", "liste"),
    prefix('e', "Tâche", "tache"),
    prefix('p', "Paragraphe", "paragraphe"),
    prefix('m', "Mise en forme", "mise-en-forme"),
    prefix('b', "Bloc", "bloc"),
    prefix('n', "Lien", "liens"),
    prefix('o', "Objet", "objets"),
    prefix('l', "Tableau", "tableau"),
    prefix('g', "Étiquette", "etiquettes"),
    prefix('j', "Date", "dates"),
    prefix('r', "Agenda", "agenda"),
    prefix('d', "Document", "document"),
    prefix('h', "Aide", "aide"),
];

/// Touche qui, après n'importe quel préfixe, affiche l'aide de ce préfixe.
pub const HELP_KEY: char = 'h';

pub struct Binding {
    pub prefix: char,
    pub key: char,
    /// Libellé du menu.
    pub label: &'static str,
    pub menu: Menu,
    pub command: Command,
}

const fn bind(
    (prefix, key): (char, char),
    label: &'static str,
    menu: Menu,
    command: Command,
) -> Binding {
    Binding {
        prefix,
        key,
        label,
        menu,
        command,
    }
}

const fn op(op: Op) -> Command {
    Command::Block(op)
}

const fn table(op: TableOp) -> Command {
    Command::Table(op)
}

const fn item(marker: Marker) -> Command {
    op(Op::SetKind(Kind::Item {
        checked: false,
        depth: 0,
        marker,
    }))
}

pub const BINDINGS: &[Binding] = &[
    // Fichier
    bind(('f', 'n'), "Nouveau", Menu::File, Command::New),
    bind(('f', 'o'), "Ouvrir…", Menu::File, Command::AskOpen),
    bind(('f', 's'), "Enregistrer", Menu::File, Command::Save),
    bind(
        ('f', 'a'),
        "Enregistrer sous…",
        Menu::File,
        Command::AskSaveAs,
    ),
    bind(
        ('f', 'c'),
        "Chiffrer (mot de passe)…",
        Menu::File,
        Command::Encrypt,
    ),
    bind(
        ('f', 'd'),
        "Retirer le chiffrement",
        Menu::File,
        Command::Decrypt,
    ),
    bind(
        ('f', 'w'),
        "Publier en HTML (site ou document)",
        Menu::File,
        Command::Publish,
    ),
    bind(
        ('f', 'm'),
        "Mettre le site en ligne…",
        Menu::File,
        Command::Deploy,
    ),
    bind(
        ('f', 'p'),
        "Exporter en PDF",
        Menu::File,
        Command::ExportPdf,
    ),
    bind(('f', 'f'), "Fermer le document", Menu::File, Command::Close),
    bind(
        ('f', '→'),
        "Document suivant",
        Menu::File,
        Command::NextBuffer(1),
    ),
    bind(
        ('f', '←'),
        "Document précédent",
        Menu::File,
        Command::NextBuffer(-1),
    ),
    bind(
        ('f', 'l'),
        "Liste des documents",
        Menu::File,
        Command::ListBuffers,
    ),
    bind(('f', 'q'), "Quitter", Menu::File, Command::Quit),
    // Insertion
    bind(
        ('t', 'n'),
        "Nouveau titre",
        Menu::Insert,
        op(Op::Insert(NewBlock::Heading)),
    ),
    bind(
        ('t', 'd'),
        "Titre du document",
        Menu::Insert,
        Command::DocumentTitle,
    ),
    bind(
        ('p', 'n'),
        "Nouveau paragraphe",
        Menu::Insert,
        op(Op::Insert(NewBlock::Paragraph)),
    ),
    bind(
        ('k', 'n'),
        "Nouvel élément de liste",
        Menu::Insert,
        op(Op::Insert(NewBlock::Item)),
    ),
    // Titre
    bind(
        ('t', '1'),
        "Titre 1",
        Menu::Title,
        op(Op::SetKind(Kind::Heading(1))),
    ),
    bind(
        ('t', '2'),
        "Titre 2",
        Menu::Title,
        op(Op::SetKind(Kind::Heading(2))),
    ),
    bind(
        ('t', '3'),
        "Titre 3",
        Menu::Title,
        op(Op::SetKind(Kind::Heading(3))),
    ),
    bind(
        ('t', '+'),
        "Monter le titre d'un cran",
        Menu::Title,
        op(Op::HeadingLevel(-1)),
    ),
    bind(
        ('t', '-'),
        "Descendre le titre d'un cran",
        Menu::Title,
        op(Op::HeadingLevel(1)),
    ),
    bind(
        ('t', 'r'),
        "Replier / déplier la section (Tab)",
        Menu::Title,
        Command::CycleSection,
    ),
    // Aller : se déplacer dans le document
    bind(('t', 't'), "Plan du document…", Menu::Go, Command::Outline),
    bind(
        ('t', '↓'),
        "Titre suivant (Ctrl+↓)",
        Menu::Go,
        Command::HeadingStep(Step::Next),
    ),
    bind(
        ('t', '↑'),
        "Titre précédent (Ctrl+↑)",
        Menu::Go,
        Command::HeadingStep(Step::Previous),
    ),
    bind(
        ('t', '→'),
        "Section suivante de même niveau (Ctrl+→)",
        Menu::Go,
        Command::HeadingStep(Step::Forward),
    ),
    bind(
        ('t', '←'),
        "Section précédente ou parente (Ctrl+←)",
        Menu::Go,
        Command::HeadingStep(Step::Back),
    ),
    bind(
        ('t', 'p'),
        "Revenir à la position d'avant le saut",
        Menu::Go,
        Command::JumpBack,
    ),
    // Liste : cases, puces, numéros
    bind(('k', 'k'), "Cocher / décocher", Menu::List, op(Op::Toggle)),
    bind(
        ('k', 't'),
        "Transformer en case",
        Menu::List,
        item(Marker::Check),
    ),
    bind(
        ('k', 'p'),
        "Transformer en liste à puces",
        Menu::List,
        item(Marker::Bullet),
    ),
    bind(
        ('k', 'o'),
        "Transformer en liste numérotée",
        Menu::List,
        item(Marker::Number),
    ),
    bind(
        ('k', 'd'),
        "Transformer en dialogue",
        Menu::List,
        item(Marker::Dialogue),
    ),
    bind(('k', '+'), "Imbriquer", Menu::List, op(Op::Nest(1))),
    bind(('k', '-'), "Désimbriquer", Menu::List, op(Op::Nest(-1))),
    // Tâche : état, priorité et avancement d'un titre
    bind(('e', 'e'), "Changer d'état", Menu::Task, op(Op::CycleTodo)),
    bind(
        ('e', 't'),
        "À faire",
        Menu::Task,
        op(Op::SetTodo(Some(TodoState::Todo))),
    ),
    bind(
        ('e', 'f'),
        "Fait",
        Menu::Task,
        op(Op::SetTodo(Some(TodoState::Done))),
    ),
    bind(('e', 's'), "Sans état", Menu::Task, op(Op::SetTodo(None))),
    bind(
        ('e', 'a'),
        "Priorité A",
        Menu::Task,
        op(Op::SetPriority(Some(Priority::A))),
    ),
    bind(
        ('e', 'b'),
        "Priorité B",
        Menu::Task,
        op(Op::SetPriority(Some(Priority::B))),
    ),
    bind(
        ('e', 'c'),
        "Priorité C",
        Menu::Task,
        op(Op::SetPriority(Some(Priority::C))),
    ),
    bind(
        ('e', '+'),
        "Monter la priorité",
        Menu::Task,
        op(Op::ShiftPriority(-1)),
    ),
    bind(
        ('e', '-'),
        "Baisser la priorité",
        Menu::Task,
        op(Op::ShiftPriority(1)),
    ),
    bind(
        ('e', 'p'),
        "Sans priorité",
        Menu::Task,
        op(Op::SetPriority(None)),
    ),
    bind(
        ('e', '%'),
        "Avancement en pourcentage / fraction",
        Menu::Task,
        op(Op::TogglePercent),
    ),
    bind(
        ('e', 'm'),
        "Montrer les tâches à faire",
        Menu::Task,
        Command::ShowOpenTasks,
    ),
    // Paragraphe
    bind(
        ('p', 't'),
        "Transformer en texte",
        Menu::Paragraph,
        op(Op::SetKind(Kind::Paragraph)),
    ),
    bind(
        ('p', 'c'),
        "Transformer en citation",
        Menu::Paragraph,
        op(Op::SetKind(Kind::Quote)),
    ),
    bind(
        ('p', 'i'),
        "Transformer en boîte d'information",
        Menu::Paragraph,
        op(Op::SetKind(Kind::Callout(Callout::Info))),
    ),
    bind(
        ('p', 'a'),
        "Transformer en boîte d'avertissement",
        Menu::Paragraph,
        op(Op::SetKind(Kind::Callout(Callout::Warning))),
    ),
    bind(
        ('p', 'd'),
        "Transformer en boîte de danger",
        Menu::Paragraph,
        op(Op::SetKind(Kind::Callout(Callout::Danger))),
    ),
    // Mise en forme
    bind(
        ('m', 'g'),
        "Gras",
        Menu::Format,
        Command::Style(Style::Bold),
    ),
    bind(
        ('m', 'i'),
        "Italique",
        Menu::Format,
        Command::Style(Style::Italic),
    ),
    bind(
        ('m', 's'),
        "Souligné",
        Menu::Format,
        Command::Style(Style::Underline),
    ),
    bind(
        ('m', 'b'),
        "Barré",
        Menu::Format,
        Command::Style(Style::Strike),
    ),
    bind(
        ('m', 'c'),
        "Code dans le texte",
        Menu::Format,
        Command::Style(Style::Code),
    ),
    bind(
        ('m', 'e'),
        "Effacer la mise en forme",
        Menu::Format,
        Command::ClearStyles,
    ),
    // Bloc
    bind(('b', '↑'), "Monter le bloc", Menu::Block, op(Op::Move(-1))),
    bind(
        ('b', '↓'),
        "Descendre le bloc",
        Menu::Block,
        op(Op::Move(1)),
    ),
    bind(
        ('b', 'm'),
        "Monter la section",
        Menu::Block,
        Command::SectionMove(-1),
    ),
    bind(
        ('b', 'd'),
        "Descendre la section",
        Menu::Block,
        Command::SectionMove(1),
    ),
    bind(
        ('b', '←'),
        "Section un niveau plus haut",
        Menu::Block,
        Command::SectionLevel(-1),
    ),
    bind(
        ('b', '→'),
        "Section un niveau plus bas",
        Menu::Block,
        Command::SectionLevel(1),
    ),
    // Document
    bind(('d', 'f'), "Rechercher…", Menu::View, Command::Search),
    bind(('d', 'o'), "Autre zone", Menu::View, Command::OtherWindow),
    bind(
        ('d', 'r'),
        "Tout replier",
        Menu::View,
        Command::FoldAll(true),
    ),
    bind(
        ('d', 'd'),
        "Tout déplier",
        Menu::View,
        Command::FoldAll(false),
    ),
    bind(
        ('d', 'c'),
        "Vue d'ensemble, titres, tout (Maj+Tab)",
        Menu::View,
        Command::CycleAll,
    ),
    bind(('d', 't'), "Thème suivant", Menu::View, Command::CycleTheme),
    bind(
        ('d', '@'),
        "Afficher ou cacher les instructions",
        Menu::View,
        Command::ToggleDirectives,
    ),
    bind(
        ('d', 'i'),
        "Modifier l'instruction…",
        Menu::View,
        Command::EditDirective,
    ),
    bind(
        ('d', 'n'),
        "Nouvelle instruction du document…",
        Menu::View,
        Command::AddDirective,
    ),
    // Lien
    bind(('n', 'n'), "Lien…", Menu::Insert, Command::LinkCreate),
    bind(
        ('n', 'e'),
        "Modifier le lien…",
        Menu::Link,
        Command::LinkEdit,
    ),
    bind(
        ('n', 'd'),
        "Supprimer le lien",
        Menu::Link,
        Command::LinkRemove,
    ),
    // Tableau (« tabLeau »)
    bind(('l', 'n'), "Tableau…", Menu::Insert, Command::AskTable),
    bind(
        ('l', 'r'),
        "Insérer une rangée au-dessus",
        Menu::Table,
        table(TableOp::InsertRow(false)),
    ),
    bind(
        ('l', 's'),
        "Insérer une rangée au-dessous",
        Menu::Table,
        table(TableOp::InsertRow(true)),
    ),
    bind(
        ('l', 'c'),
        "Insérer une colonne à gauche",
        Menu::Table,
        table(TableOp::InsertColumn),
    ),
    bind(
        ('l', 'd'),
        "Supprimer la rangée",
        Menu::Table,
        table(TableOp::DeleteRow),
    ),
    bind(
        ('l', 'x'),
        "Supprimer la colonne",
        Menu::Table,
        table(TableOp::DeleteColumn),
    ),
    bind(
        ('l', '↑'),
        "Monter la rangée",
        Menu::Table,
        table(TableOp::MoveRow(-1)),
    ),
    bind(
        ('l', '↓'),
        "Descendre la rangée",
        Menu::Table,
        table(TableOp::MoveRow(1)),
    ),
    bind(
        ('l', '←'),
        "Déplacer la colonne à gauche",
        Menu::Table,
        table(TableOp::MoveColumn(-1)),
    ),
    bind(
        ('l', '→'),
        "Déplacer la colonne à droite",
        Menu::Table,
        table(TableOp::MoveColumn(1)),
    ),
    bind(
        ('l', '-'),
        "Trait sous la rangée (poser / retirer)",
        Menu::Table,
        table(TableOp::ToggleRule),
    ),
    bind(
        ('l', 'a'),
        "Alignement de la colonne",
        Menu::Table,
        table(TableOp::CycleAlign),
    ),
    bind(
        ('l', 'v'),
        "Vider la cellule",
        Menu::Table,
        table(TableOp::ClearCell),
    ),
    bind(
        ('l', 't'),
        "Trier les rangées…",
        Menu::Table,
        Command::TableSort,
    ),
    bind(
        ('l', '+'),
        "Somme de la colonne",
        Menu::Table,
        Command::TableSum,
    ),
    bind(
        ('l', 'f'),
        "Formule de la colonne…",
        Menu::Table,
        Command::AskFormula(true),
    ),
    bind(
        ('l', ':'),
        "Formule de la cellule…",
        Menu::Table,
        Command::AskFormula(false),
    ),
    // Étiquettes (« taG »)
    bind(
        ('g', 'n'),
        "Ajouter une étiquette…",
        Menu::Tag,
        Command::TagAdd,
    ),
    bind(
        ('g', 'd'),
        "Supprimer une étiquette…",
        Menu::Tag,
        Command::TagRemove,
    ),
    // Dates (« Jour »)
    bind(('j', '.'), "Date…", Menu::Insert, Command::DateStamp(true)),
    bind(
        ('j', '!'),
        "Date inactive…",
        Menu::Insert,
        Command::DateStamp(false),
    ),
    bind(
        ('j', 'p'),
        "Prévoir…",
        Menu::Date,
        Command::DatePlan(Plan::Scheduled),
    ),
    bind(
        ('j', 'e'),
        "Échéance…",
        Menu::Date,
        Command::DatePlan(Plan::Deadline),
    ),
    bind(
        ('j', 'r'),
        "Retirer la date prévue ou l'échéance…",
        Menu::Date,
        Command::DateUnplan,
    ),
    bind(('j', '→'), "Jour suivant", Menu::Date, op(Op::ShiftDate(1))),
    bind(
        ('j', '←'),
        "Jour précédent",
        Menu::Date,
        op(Op::ShiftDate(-1)),
    ),
    bind(
        ('j', 'a'),
        "Date active / inactive",
        Menu::Date,
        op(Op::ToggleStampActive),
    ),
    bind(
        ('j', 'm'),
        "Montrer les échéances proches",
        Menu::Date,
        Command::ShowDeadlines,
    ),
    // Agenda (« Rendez-vous »)
    bind(
        ('r', 'a'),
        "Agenda de la semaine",
        Menu::Agenda,
        Command::AgendaDays(Span::Week),
    ),
    bind(
        ('r', 'j'),
        "Agenda du jour",
        Menu::Agenda,
        Command::AgendaDays(Span::Day),
    ),
    bind(
        ('r', 'm'),
        "Calendrier du mois",
        Menu::Agenda,
        Command::AgendaMonth,
    ),
    bind(
        ('r', '→'),
        "Période suivante",
        Menu::Agenda,
        Command::AgendaShift(1),
    ),
    bind(
        ('r', '←'),
        "Période précédente",
        Menu::Agenda,
        Command::AgendaShift(-1),
    ),
    bind(
        ('r', '.'),
        "Aujourd'hui",
        Menu::Agenda,
        Command::AgendaToday,
    ),
    bind(
        ('r', 'p'),
        "Rappels du jour",
        Menu::Agenda,
        Command::AgendaReminders,
    ),
    bind(
        ('r', 't'),
        "Tâches à faire",
        Menu::Agenda,
        Command::AgendaTodo,
    ),
    bind(
        ('r', 'g'),
        "Titres par étiquettes…",
        Menu::Agenda,
        Command::AgendaAsk(AgendaQuery::Tags),
    ),
    bind(
        ('r', 'r'),
        "Rechercher…",
        Menu::Agenda,
        Command::AgendaAsk(AgendaQuery::Search),
    ),
    bind(
        ('r', '+'),
        "Ajouter le document à l'agenda",
        Menu::Agenda,
        Command::AgendaFile(true),
    ),
    bind(
        ('r', '-'),
        "Retirer le document de l'agenda",
        Menu::Agenda,
        Command::AgendaFile(false),
    ),
    bind(
        ('r', 'l'),
        "Fichiers de l'agenda",
        Menu::Agenda,
        Command::AgendaFiles,
    ),
    // Objets (images)
    bind(('o', 'i'), "Image…", Menu::Insert, Command::AskImage),
    bind(('o', 'c'), "Bloc de code…", Menu::Insert, Command::AskCode),
    bind(
        ('o', 'e'),
        "Intégrer l'image",
        Menu::Object,
        Command::EmbedImage,
    ),
    bind(
        ('o', '+'),
        "Agrandir l'image",
        Menu::Object,
        Command::ResizeImage(1),
    ),
    bind(
        ('o', '-'),
        "Réduire l'image",
        Menu::Object,
        Command::ResizeImage(-1),
    ),
    bind(
        ('o', 'o'),
        "Taille d'origine",
        Menu::Object,
        Command::ResizeImage(0),
    ),
    // Aide
    bind(
        ('h', 'h'),
        "Sommaire de l'aide",
        Menu::Help,
        Command::Help(manual::INDEX),
    ),
    bind(
        ('h', 'a'),
        "À propos de Cracotte",
        Menu::Help,
        Command::Help("a-propos"),
    ),
    bind(
        ('h', 'e'),
        "Écrire dans la page",
        Menu::Help,
        Command::Help("ecrire"),
    ),
    bind(
        ('h', 'z'),
        "Les zones de la fenêtre",
        Menu::Help,
        Command::Help("fenetre"),
    ),
    bind(
        ('h', 'c'),
        "Configuration et thèmes",
        Menu::Help,
        Command::Help("configuration"),
    ),
    bind(
        ('h', 's'),
        "Publier un site",
        Menu::Help,
        Command::Help("site"),
    ),
    bind(
        ('h', 'f'),
        "Fermer le buffer du bas",
        Menu::Help,
        Command::ClosePane,
    ),
    bind(
        ('h', 'r'),
        "Rechercher une action… (Ctrl+Espace)",
        Menu::Help,
        Command::FindAction,
    ),
    bind(
        ('h', 'm'),
        "Mettre Cracotte à jour…",
        Menu::Help,
        Command::Update,
    ),
    bind(
        ('h', 'v'),
        "Chercher ou non une version au démarrage",
        Menu::Help,
        Command::ToggleCheckUpdates,
    ),
    bind(
        ('h', 'i'),
        "Ajouter ou retirer du menu du bureau…",
        Menu::Help,
        Command::DesktopLauncher,
    ),
];

/// Mots clefs de la recherche d'actions (Ctrl+Espace), en plus du libellé
/// et du domaine : synonymes, mots qu'on chercherait sans connaître le
/// libellé. Par accord ; un test vérifie que chacun existe.
const KEYWORDS: &[((char, char), &str)] = &[
    (('f', 'n'), "créer vide fichier"),
    (('f', 'o'), "charger lire fichier"),
    (('f', 's'), "sauver sauvegarder écrire disque"),
    (('f', 'a'), "sauver sauvegarder copie renommer"),
    (
        ('f', 'c'),
        "mot de passe crypter secret verrouiller sécurité",
    ),
    (('f', 'd'), "déchiffrer décrypter clair mot de passe"),
    (('f', 'f'), "buffer"),
    (('f', '→'), "changer basculer buffer anneau"),
    (('f', '←'), "changer basculer buffer anneau"),
    (('f', 'l'), "buffers changer basculer ouverts"),
    (('f', 'q'), "sortir fermer application"),
    (('t', 'n'), "section chapitre insérer"),
    (('t', 'd'), "nom entête"),
    (('p', 'n'), "texte insérer"),
    (('k', 'n'), "liste checkbox puce numéro insérer élément"),
    (('t', '1'), "niveau section"),
    (('t', '2'), "niveau section"),
    (('t', '3'), "niveau section"),
    (('t', '+'), "niveau promouvoir"),
    (('t', '-'), "niveau rétrograder"),
    (('t', 'r'), "plier déplier cacher montrer"),
    (
        ('t', 't'),
        "toc table des matières sommaire structure titres aller sauter naviguer",
    ),
    (('t', '↓'), "aller naviguer sauter suivant"),
    (('t', '↑'), "aller naviguer sauter précédent"),
    (('t', '→'), "aller naviguer sauter frère"),
    (('t', '←'), "aller naviguer sauter frère parent remonter"),
    (('t', 'p'), "retour arrière marque position précédente"),
    (('k', 'k'), "fait coché checkbox"),
    (('k', 't'), "liste checkbox"),
    (('k', 'p'), "puces tirets bullet ul"),
    (('k', 'o'), "numéros numérotation ordonnée ol énumération"),
    (
        ('k', 'd'),
        "dialogue réplique tiret cadratin quadratin conversation",
    ),
    (('k', '+'), "indenter retrait niveau"),
    (('k', '-'), "désindenter retrait niveau"),
    (('e', 'e'), "todo fait"),
    (('e', 't'), "todo"),
    (('e', 'f'), "done terminé"),
    (('e', 's'), "todo aucun"),
    (('e', 'a'), "importance urgent"),
    (('e', 'b'), "importance"),
    (('e', 'c'), "importance"),
    (('e', '+'), "importance urgent"),
    (('e', '-'), "importance"),
    (('e', 'p'), "importance aucune"),
    (('e', '%'), "progression compteur statistiques"),
    (('e', 'm'), "todo filtrer ouvertes"),
    (('p', 't'), "normal"),
    (('p', 'c'), "quote blockquote citer guillemets"),
    (('p', 'i'), "info note encadré callout admonition"),
    (
        ('p', 'a'),
        "warning attention avertissement encadré callout admonition",
    ),
    (
        ('p', 'd'),
        "danger erreur alerte encadré callout admonition",
    ),
    (('m', 'g'), "bold fort style format"),
    (('m', 'i'), "italic penché emphase style format"),
    (('m', 's'), "underline style format"),
    (('m', 'b'), "strike rayé style format"),
    (
        ('m', 'c'),
        "code monospace verbatim chasse fixe style format",
    ),
    (('m', 'e'), "style format effacer nettoyer normal"),
    (('b', '↑'), "déplacer bouger"),
    (('b', '↓'), "déplacer bouger"),
    (('d', 'f'), "chercher trouver"),
    (('d', 'o'), "fenêtre basculer focus"),
    (('d', 'r'), "plier cacher sections"),
    (('d', 'd'), "montrer sections"),
    (('d', 'c'), "plier déplier sections"),
    (('d', 't'), "couleurs apparence sombre clair"),
    (('d', '@'), "directives"),
    (('d', 'i'), "directive formulaire"),
    (('d', 'n'), "directive ajouter réglage site"),
    (('n', 'n'), "url adresse web hyperlien insérer"),
    (('n', 'e'), "url adresse web hyperlien"),
    (('n', 'd'), "url adresse web hyperlien retirer"),
    (('g', 'n'), "tag mot-clé"),
    (('g', 'd'), "tag mot-clé retirer"),
    (('j', '.'), "horodatage jour heure aujourd'hui insérer"),
    (('j', '!'), "horodatage jour heure insérer"),
    (('j', 'p'), "planifier programmer scheduled jour"),
    (('j', 'e'), "deadline limite jour"),
    (('j', 'r'), "supprimer"),
    (('j', '→'), "demain décaler"),
    (('j', '←'), "hier décaler"),
    (('r', 'a'), "calendrier planning"),
    (('r', 'j'), "calendrier planning aujourd'hui"),
    (('r', 'm'), "agenda"),
    (('r', 't'), "todo"),
    (('r', 'g'), "tags"),
    (('r', 'r'), "chercher trouver"),
    (('o', 'i'), "photo picture insérer"),
    (
        ('o', 'c'),
        "source programme langage coloration syntaxique insérer",
    ),
    (('b', 'm'), "déplacer chapitre haut"),
    (('b', 'd'), "déplacer chapitre bas"),
    (('b', '←'), "promouvoir désindenter chapitre niveau"),
    (('b', '→'), "rétrograder indenter chapitre niveau"),
    (('o', 'e'), "photo picture embarquer"),
    (('l', 'n'), "table grille tableur insérer convertir csv"),
    (('l', 'r'), "ligne table ajouter"),
    (('l', 's'), "ligne table ajouter"),
    (('l', 'c'), "table ajouter"),
    (('l', 'd'), "ligne table effacer retirer"),
    (('l', 'x'), "table effacer retirer"),
    (('l', '-'), "ligne horizontale séparateur hline table"),
    (('l', 'a'), "aligner droite gauche centre table"),
    (('l', 't'), "classer ordre table"),
    (('l', '+'), "total additionner table"),
    (('l', 'f'), "calcul tableur table"),
    (('l', ':'), "calcul tableur table"),
    (('o', '+'), "photo taille grossir"),
    (('o', '-'), "photo taille"),
    (('h', 'h'), "manuel documentation sommaire"),
    (('h', 'a'), "version"),
    (('h', 'e'), "manuel touches clavier"),
    (('h', 'c'), "préférences réglages couleurs"),
    (('h', 's'), "web html statique"),
    (('f', 'w'), "web html statique exporter export site page"),
    (
        ('f', 'm'),
        "web github pages git pousser déployer envoyer publier internet",
    ),
    (('f', 'p'), "pdf imprimer impression export papier a4"),
    (('h', 'r'), "commande palette"),
    (
        ('h', 'm'),
        "update version nouvelle télécharger installer github",
    ),
    (
        ('h', 'v'),
        "update nouvelle automatique lancement vérifier github",
    ),
    (
        ('h', 'i'),
        "installer enregistrer lanceur icône application appimage extension raccourci",
    ),
];

/// Mots clefs de recherche d'un raccourci (voir `KEYWORDS`).
pub fn keywords(binding: &Binding) -> &'static str {
    KEYWORDS
        .iter()
        .find(|(chord, _)| *chord == (binding.prefix, binding.key))
        .map_or("", |(_, words)| words)
}

/// `Ctrl+K`.
pub fn prefix_text(prefix: char) -> String {
    format!("Ctrl+{}", prefix.to_ascii_uppercase())
}

/// Le préfixe de lettre `key`.
fn find_prefix(key: char) -> Option<&'static Prefix> {
    PREFIXES.iter().find(|p| p.key == key)
}

/// Domaine d'un préfixe (`Fichier`).
pub fn prefix_name(prefix: char) -> &'static str {
    find_prefix(prefix).map_or("", |p| p.name)
}

/// Page du manuel d'un préfixe.
pub fn prefix_page(prefix: char) -> &'static str {
    find_prefix(prefix).map_or(manual::INDEX, |p| p.page)
}

/// Accord de la commande `command`, tiré de `BINDINGS` (`Ctrl+D f`) : un
/// texte affiché ne répète jamais une liaison. Vide si aucune ne la porte.
pub fn chord_of(command: &Command) -> String {
    binding_of(command).map(chord_text).unwrap_or_default()
}

/// Ligne de `BINDINGS` de la commande `command`.
pub fn binding_of(command: &Command) -> Option<&'static Binding> {
    BINDINGS.iter().find(|b| b.command == *command)
}

/// `Ctrl+K k`.
pub fn chord_text(binding: &Binding) -> String {
    format!("{} {}", prefix_text(binding.prefix), binding.key)
}

pub fn in_menu(menu: Menu) -> impl Iterator<Item = &'static Binding> {
    BINDINGS.iter().filter(move |b| b.menu == menu)
}

/// Commande de `prefix` puis `key` : la table, ou l'aide du préfixe.
fn resolve(prefix: char, key: char) -> Option<Command> {
    BINDINGS
        .iter()
        .find(|b| b.prefix == prefix && b.key == key)
        .map(|b| b.command.clone())
        .or_else(|| (key == HELP_KEY).then(|| Command::Help(prefix_page(prefix))))
}

/// Ce que l'automate a reconnu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Started,
    Run(Command),
    Cancelled,
    Unknown(String),
}

#[derive(Debug, Default)]
pub struct Chords {
    pending: Option<char>,
}

impl Chords {
    /// Préfixe en attente de sa seconde touche.
    pub fn pending(&self) -> Option<char> {
        self.pending
    }

    /// Retire de `events` ce qui appartient à un raccourci composé et dit ce
    /// qui a été reconnu. `enabled` faux : rien
    /// n'est intercepté, un préfixe en attente est oublié.
    pub fn filter(&mut self, events: &mut Vec<Event>) -> Vec<Outcome> {
        let mut outcomes = Vec::new();
        let input = std::mem::take(events);
        let mut input = input.into_iter().peekable();
        while let Some(event) = input.next() {
            let Some(prefix) = self.pending else {
                let started = match &event {
                    Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } if modifiers.matches_exact(Modifiers::COMMAND) => prefix_of(*key),
                    _ => None,
                };
                if let Some(prefix) = started {
                    self.pending = Some(prefix);
                    outcomes.push(Outcome::Started);
                } else {
                    events.push(event);
                }
                continue;
            };
            let typed = match event {
                Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    ..
                } => {
                    self.pending = None;
                    outcomes.push(Outcome::Cancelled);
                    continue;
                }
                Event::Key {
                    key, pressed: true, ..
                } => {
                    // Le caractère produit (AZERTY : « + » vient avec Maj)
                    // passe avant le nom de la touche.
                    let text = match input.peek() {
                        Some(Event::Text(text)) => {
                            let c = text.chars().next();
                            input.next();
                            c
                        }
                        _ => None,
                    };
                    text.or_else(|| key_char(key))
                }
                Event::Text(text) => text.chars().next(),
                // Relâchements, souris, copier-coller… : pas une seconde touche.
                other => {
                    events.push(other);
                    continue;
                }
            };
            let Some(typed) = typed.map(normalize) else {
                continue;
            };
            self.pending = None;
            outcomes.push(match resolve(prefix, typed) {
                Some(command) => Outcome::Run(command),
                None => Outcome::Unknown(format!(
                    "{} {typed} : raccourci inconnu",
                    prefix_text(prefix)
                )),
            });
        }
        outcomes
    }
}

fn prefix_of(key: Key) -> Option<char> {
    find_prefix(key_char(key)?).map(|p| p.key)
}

fn key_char(key: Key) -> Option<char> {
    match key {
        Key::ArrowUp => Some('↑'),
        Key::ArrowDown => Some('↓'),
        Key::ArrowLeft => Some('←'),
        Key::ArrowRight => Some('→'),
        Key::Plus | Key::Equals => Some('+'),
        Key::Minus => Some('-'),
        _ => {
            let mut chars = key.name().chars();
            let c = chars.next()?;
            chars.next().is_none().then(|| c.to_ascii_lowercase())
        }
    }
}

/// Variantes d'une même touche : majuscules, chiffres de la rangée AZERTY
/// sans Maj, signe moins typographique.
fn normalize(c: char) -> char {
    match c {
        '&' => '1',
        'é' => '2',
        '"' => '3',
        '=' => '+',
        '−' | '_' => '-',
        c => c.to_lowercase().next().unwrap_or(c),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Les accords affichés par les saisies et les messages viennent de la
    /// table : chacun de ces commandes en a un.
    #[test]
    fn displayed_chords_come_from_the_table() {
        assert_eq!(chord_of(&Command::Search), "Ctrl+D f");
        for command in [
            Command::AgendaAsk(AgendaQuery::Tags),
            Command::AgendaAsk(AgendaQuery::Search),
            Command::LinkCreate,
            Command::LinkEdit,
            Command::TagAdd,
            Command::DateStamp(true),
            Command::DateStamp(false),
            Command::DatePlan(Plan::Scheduled),
            Command::DatePlan(Plan::Deadline),
            Command::AskSaveAs,
            Command::EditDirective,
            Command::AgendaDays(Span::Week),
            Command::ToggleDirectives,
        ] {
            assert!(!chord_of(&command).is_empty(), "{command:?} sans raccourci");
        }
    }

    fn key(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn text(t: &str) -> Event {
        Event::Text(t.to_owned())
    }

    #[test]
    fn every_keyword_entry_names_a_shortcut() {
        let mut seen = HashSet::new();
        for (chord, _) in KEYWORDS {
            assert!(seen.insert(*chord), "{chord:?} en double dans KEYWORDS");
            assert!(
                BINDINGS.iter().any(|b| (b.prefix, b.key) == *chord),
                "{chord:?} : aucun raccourci"
            );
        }
    }

    #[test]
    fn every_chord_is_unique_and_uses_a_known_prefix() {
        let mut seen = HashSet::new();
        for b in BINDINGS {
            assert!(
                seen.insert((b.prefix, b.key)),
                "{} en double",
                chord_text(b)
            );
            assert!(PREFIXES.iter().any(|p| p.key == b.prefix));
            assert_eq!(
                normalize(b.key),
                b.key,
                "{} : touche non normalisée",
                chord_text(b)
            );
        }
    }

    #[test]
    fn ctrl_k_then_k_toggles_and_types_nothing() {
        let mut chords = Chords::default();
        let mut events = vec![key(Key::K, Modifiers::COMMAND)];
        assert_eq!(chords.filter(&mut events), vec![Outcome::Started]);
        assert_eq!(chords.pending(), Some('k'));
        assert!(events.is_empty());
        let mut events = vec![key(Key::K, Modifiers::NONE), text("k")];
        assert_eq!(
            chords.filter(&mut events),
            vec![Outcome::Run(Command::Block(Op::Toggle))]
        );
        assert!(events.is_empty());
        assert_eq!(chords.pending(), None);
    }

    #[test]
    fn the_character_typed_wins_over_the_key_name() {
        // AZERTY : « + » est Maj+=.
        let mut chords = Chords::default();
        let mut events = vec![
            key(Key::T, Modifiers::COMMAND),
            key(Key::Equals, Modifiers::SHIFT),
            text("+"),
        ];
        let outcomes = chords.filter(&mut events);
        assert_eq!(
            outcomes[1],
            Outcome::Run(Command::Block(Op::HeadingLevel(-1)))
        );
        // Rangée des chiffres sans Maj : « & » vaut 1.
        let mut events = vec![
            key(Key::T, Modifiers::COMMAND),
            key(Key::Num1, Modifiers::NONE),
            text("&"),
        ];
        let outcomes = chords.filter(&mut events);
        assert_eq!(
            outcomes[1],
            Outcome::Run(Command::Block(Op::SetKind(Kind::Heading(1))))
        );
    }

    #[test]
    fn escape_cancels_and_unknown_keys_are_reported() {
        let mut chords = Chords::default();
        let mut events = vec![
            key(Key::F, Modifiers::COMMAND),
            key(Key::Escape, Modifiers::NONE),
        ];
        assert_eq!(
            chords.filter(&mut events),
            vec![Outcome::Started, Outcome::Cancelled]
        );
        let mut events = vec![
            key(Key::F, Modifiers::COMMAND),
            key(Key::Z, Modifiers::NONE),
            text("z"),
        ];
        assert!(matches!(chords.filter(&mut events)[1], Outcome::Unknown(_)));
        assert_eq!(chords.pending(), None);
    }

    #[test]
    fn ctrl_e_then_percent_switches_the_progress_display() {
        let mut chords = Chords::default();
        // AZERTY : « % » est Maj+ù.
        let mut events = vec![
            key(Key::E, Modifiers::COMMAND),
            key(Key::Quote, Modifiers::SHIFT),
            text("%"),
        ];
        assert_eq!(
            chords.filter(&mut events)[1],
            Outcome::Run(Command::Block(Op::TogglePercent))
        );
        assert!(events.is_empty());
    }

    #[test]
    fn other_keys_and_the_clipboard_pass_through() {
        let mut chords = Chords::default();
        let mut events = vec![
            key(Key::A, Modifiers::COMMAND),
            text("x"),
            Event::Copy,
            Event::Cut,
        ];
        assert!(chords.filter(&mut events).is_empty());
        assert_eq!(events.len(), 4);
    }

    #[test]
    fn h_after_any_prefix_opens_its_help() {
        for Prefix {
            key: prefix, page, ..
        } in PREFIXES
        {
            let expected = if prefix == HELP_KEY {
                Command::Help(manual::INDEX)
            } else {
                Command::Help(page)
            };
            assert_eq!(resolve(prefix, HELP_KEY), Some(expected));
        }
        assert!(
            BINDINGS
                .iter()
                .all(|b| b.prefix == 'h' || b.key != HELP_KEY)
        );
    }

    /// Le manuel suit le code : chaque raccourci a son entrée (un titre qui
    /// commence par `Ctrl+K k`) dans la page de son préfixe, chaque préfixe
    /// sa page avec son `h`, et chaque page demandée existe.
    #[test]
    fn the_manual_documents_every_shortcut() {
        let headings = |page: &str| -> Vec<String> {
            let text = manual::page(page).unwrap_or_else(|| panic!("page {page} absente"));
            cracotte::parse(text)
                .blocks
                .into_iter()
                .filter(|b| matches!(b.kind, Kind::Heading(_)))
                .map(|b| b.text)
                .collect()
        };
        for binding in BINDINGS {
            let chord = chord_text(binding);
            let page = prefix_page(binding.prefix);
            assert!(
                headings(page)
                    .iter()
                    .any(|h| h.starts_with(&format!("{chord} — "))),
                "{chord} n'est pas décrit dans manual/{page}.crac"
            );
            if let Command::Help(target) = binding.command {
                assert!(
                    manual::page(target).is_some(),
                    "manual/{target}.crac absent"
                );
            }
        }
        for Prefix {
            key: prefix, page, ..
        } in PREFIXES
        {
            if prefix != HELP_KEY {
                let chord = format!("{} {HELP_KEY} — ", prefix_text(prefix));
                assert!(
                    headings(page).iter().any(|h| h.starts_with(&chord)),
                    "{chord} absent de manual/{page}.crac"
                );
            }
        }
        // Toute page est accessible par un raccourci, et le sommaire mène à
        // toutes (un lien `doc://page`).
        let index = headings(manual::INDEX);
        let summary = manual::page(manual::INDEX).expect("manual/index.crac");
        for name in manual::names().filter(|n| *n != manual::INDEX) {
            assert!(
                summary.contains(&format!("(doc://{name})")),
                "manual/{name}.crac absente du sommaire (index.crac)"
            );
            let reached = PREFIXES.iter().any(|p| p.page == name)
                || BINDINGS.iter().any(|b| b.command == Command::Help(name));
            assert!(
                reached,
                "manual/{name}.crac n'est accessible par aucun raccourci"
            );
        }
        assert!(!index.is_empty());
    }
}
