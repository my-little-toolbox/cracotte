//! Ce que propose le menu contextuel (`context_menu`) : le presse-papiers,
//! puis les actions du lien, de la date et du bloc cliqués. Seul ce qui a
//! un sens à cet endroit figure ; ce qui n'est impossible que pour
//! l'instant (monter le premier bloc) est grisé.
//!
//! La recherche d'actions (Ctrl+Espace) met les mêmes en tête (`relevant`).
//!
//! Libellé et raccourci viennent de `keymap::BINDINGS` (`action`,
//! `submenu`) ; un libellé propre au menu passe par `named`.

use cracotte::Document;
use cracotte::context::{ContextClick, Target};
use cracotte::document::{Block, Kind, Link, MAX_DEPTH, Marker};
use cracotte::editor::EditorState;
use cracotte::ops::{self, Op, TableOp};
use cracotte::picture::{Picture, Source};

use super::Command;
use super::context_menu::Clipboard;
use super::keymap::{self, Binding, Menu};

/// Lignes du menu, en groupes séparés par un trait.
pub type Groups = Vec<Vec<Item>>;

pub enum Item {
    Action(Entry),
    Sub(&'static str, Groups),
}

/// Une action ; grisée si elle n'est pas `enabled`.
pub struct Entry {
    pub label: String,
    /// Raccourci, en face.
    pub keys: String,
    pub enabled: bool,
    pub command: Command,
}

fn named(label: &str, keys: String, command: Command) -> Item {
    enabled(label, keys, true, command)
}

fn enabled(label: &str, keys: String, enabled: bool, command: Command) -> Item {
    Item::Action(Entry {
        label: label.to_owned(),
        keys,
        enabled,
        command,
    })
}

/// La commande telle que dans la barre de menus.
fn action(command: Command) -> Item {
    action_if(true, command)
}

fn action_if(possible: bool, command: Command) -> Item {
    let label = keymap::binding_of(&command).map_or("", |b| b.label);
    enabled(label, keymap::chord_of(&command), possible, command)
}

fn op(op: Op) -> Item {
    action(Command::Block(op))
}

/// Un menu de la barre, en sous-menu, réduit aux entrées que `keep` garde.
fn submenu(title: &'static str, menu: Menu, keep: impl Fn(&Command) -> bool) -> Item {
    let items = keymap::in_menu(menu)
        .filter(|b| keep(&b.command))
        .map(|b: &Binding| action(b.command.clone()))
        .collect();
    Item::Sub(title, vec![items])
}

/// Couper, copier, coller : premier groupe, partout.
pub fn clipboard(click: &ContextClick) -> Vec<Item> {
    let content = !matches!(click.target, Target::Text { selection: None });
    let entry = |label, keys: &str, possible, op| {
        enabled(label, keys.to_owned(), possible, Command::Clipboard(op))
    };
    let cut = content && click.editable;
    vec![
        entry("Couper", "Ctrl+X", cut, Clipboard::Cut),
        entry("Copier", "Ctrl+C", content, Clipboard::Copy),
        entry("Coller", "Ctrl+V", click.editable, Clipboard::Paste),
    ]
}

/// Bloc du curseur et sa place ; `None` dans le titre du document.
fn clicked<'a>(doc: &'a Document, editor: &EditorState) -> Option<(usize, &'a Block, usize)> {
    let caret = editor.current.filter(|_| !editor.in_title)?;
    let index = doc.index_of(caret.block)?;
    Some((index, &doc.blocks[index], caret.at))
}

/// Ouvrir un lien, copier son adresse ; `from_pane` : lien de l'aide.
fn follow(link: &Link, from_pane: bool) -> [Item; 2] {
    let target = link.target.clone();
    let open = Command::FollowLink {
        target: target.clone(),
        from_pane,
    };
    [
        named("Ouvrir le lien", "Entrée".to_owned(), open),
        named(
            "Copier l'adresse du lien",
            String::new(),
            Command::CopyText(target),
        ),
    ]
}

/// Dans l'aide, qui ne se modifie pas : le lien cliqué.
pub fn read_only(doc: &Document, editor: &EditorState) -> Groups {
    clicked(doc, editor)
        .and_then(|(_, block, at)| block.link_under(at))
        .map(|link| follow(link, true).into())
        .into_iter()
        .collect()
}

/// Ce qui a un sens dans le document, là où est le curseur.
#[derive(Default)]
struct Parts {
    /// Le lien, la date sous le curseur.
    spot: Groups,
    /// Mise en forme et lien à créer.
    text: Groups,
    /// Les actions propres à la sorte du bloc.
    kind: Groups,
    /// Celles de tout bloc : déplacer, transformer, insérer.
    block: Groups,
}

/// Dans le document : le passage cliqué, puis son bloc.
pub fn document(doc: &Document, editor: &EditorState) -> Groups {
    let parts = parts(doc, editor);
    [parts.spot, parts.text, parts.kind, parts.block]
        .into_iter()
        .flatten()
        .collect()
}

/// Les mêmes, à plat et sans les grisées, pour la recherche d'actions : les
/// plus propres à l'endroit d'abord ; dans chaque partie, les lignes du menu
/// avant celles de ses sous-menus.
pub fn relevant(doc: &Document, editor: &EditorState) -> Vec<Entry> {
    let parts = parts(doc, editor);
    let mut found = Vec::new();
    for groups in [parts.spot, parts.kind, parts.text, parts.block] {
        let mut nested = Vec::new();
        for item in groups.into_iter().flatten() {
            match item {
                Item::Action(entry) => found.push(entry),
                Item::Sub(_, groups) => flatten(groups, &mut nested),
            }
        }
        found.append(&mut nested);
    }
    found.retain(|entry| entry.enabled);
    found
}

fn parts(doc: &Document, editor: &EditorState) -> Parts {
    let Some((index, block, at)) = clicked(doc, editor) else {
        return Parts::default();
    };
    if let Kind::Directive { .. } = block.kind {
        return Parts {
            kind: vec![directive(block)],
            ..Parts::default()
        };
    }
    let mut last = Vec::new();
    // La section d'un titre se déplace avec lui : voir `heading`.
    if !matches!(block.kind, Kind::Heading(_)) {
        last.extend(moves(doc, index));
    }
    if !matches!(block.kind, Kind::Image | Kind::Table | Kind::Code) {
        last.push(transform(block.kind));
    }
    last.push(insert(block, at));
    // Ni lien, ni date, ni mise en forme dans le code.
    let prose = !matches!(block.kind, Kind::Image | Kind::Code);
    Parts {
        spot: if prose { spot(block, at) } else { Vec::new() },
        text: if prose { text(block, at) } else { Vec::new() },
        kind: of_kind(doc, index, block),
        block: vec![last],
    }
}

fn directive(block: &Block) -> Vec<Item> {
    let mut items = Vec::new();
    if !cracotte::instruction::is_view(block) {
        items.push(action(Command::EditDirective));
    }
    items.push(named(
        "Cacher les instructions",
        keymap::chord_of(&Command::ToggleDirectives),
        Command::ToggleDirectives,
    ));
    items
}

fn flatten(groups: Groups, out: &mut Vec<Entry>) {
    for item in groups.into_iter().flatten() {
        match item {
            Item::Action(entry) => out.push(entry),
            Item::Sub(_, groups) => flatten(groups, out),
        }
    }
}

/// Le lien et la date à l'endroit cliqué.
fn spot(block: &Block, at: usize) -> Groups {
    let mut groups = Groups::new();
    if let Some(link) = block.link_at(at) {
        let [open, copy] = follow(&block.links[link], false);
        groups.push(vec![
            open,
            action(Command::LinkEdit),
            copy,
            action(Command::LinkRemove),
        ]);
    }
    if let Some(stamp) = block.stamp_at(at) {
        let edit = Command::DateStamp(block.stamps[stamp].time.active);
        groups.push(vec![
            named("Modifier la date…", keymap::chord_of(&edit), edit),
            op(Op::ShiftDate(1)),
            op(Op::ShiftDate(-1)),
            op(Op::ToggleStampActive),
        ]);
    }
    groups
}

/// Mise en forme, et lien à créer.
fn text(block: &Block, at: usize) -> Groups {
    let mut items = Vec::new();
    if !block.text.trim().is_empty() {
        let marked = !block.marks.is_empty();
        items.push(submenu("Mise en forme", Menu::Format, |c| {
            marked || *c != Command::ClearStyles
        }));
    }
    if block.link_at(at).is_none() {
        items.push(action(Command::LinkCreate));
    }
    vec![items]
}

/// Les actions propres à la sorte du bloc.
fn of_kind(doc: &Document, index: usize, block: &Block) -> Groups {
    match block.kind {
        Kind::Heading(_) => heading(doc, index, block),
        Kind::Item { depth, marker, .. } => {
            let mut items = Vec::new();
            if marker == Marker::Check {
                items.push(op(Op::Toggle));
            }
            items.push(action_if(depth < MAX_DEPTH, Command::Block(Op::Nest(1))));
            items.push(action_if(depth > 0, Command::Block(Op::Nest(-1))));
            vec![items]
        }
        Kind::Code => vec![vec![named(
            "Changer de langage…",
            keymap::chord_of(&Command::AskCode),
            Command::AskCode,
        )]],
        Kind::Table => vec![table()],
        Kind::Image => {
            let mut items = vec![
                action(Command::ResizeImage(1)),
                action(Command::ResizeImage(-1)),
                action(Command::ResizeImage(0)),
            ];
            if let Some(Source::File(_)) = Picture::read(&block.text).source {
                items.push(action(Command::EmbedImage));
            }
            items.push(named(
                "Propriétés de l'image…",
                keymap::chord_of(&Command::EditDirective),
                Command::EditDirective,
            ));
            vec![items]
        }
        Kind::Paragraph | Kind::Quote | Kind::Callout(_) | Kind::Directive { .. } => Vec::new(),
    }
}

fn heading(doc: &Document, index: usize, block: &Block) -> Groups {
    let movable = |delta| {
        let possible = ops::section_span(doc, index, delta).is_some();
        action_if(possible, Command::SectionMove(delta))
    };
    let shiftable = |delta| {
        let possible = ops::can_shift_section(doc, index, delta);
        action_if(possible, Command::SectionLevel(delta))
    };
    let planned = block.planning.scheduled.is_some() || block.planning.deadline.is_some();
    let mut dates = vec![
        action(Command::DatePlan(cracotte::document::Plan::Scheduled)),
        action(Command::DatePlan(cracotte::document::Plan::Deadline)),
    ];
    if planned {
        dates.push(action(Command::DateUnplan));
    }
    let mut tags = vec![action(Command::TagAdd)];
    if !block.tags.is_empty() {
        tags.push(action(Command::TagRemove));
    }
    vec![
        vec![
            action(Command::CycleSection),
            movable(-1),
            movable(1),
            shiftable(-1),
            shiftable(1),
        ],
        vec![
            submenu("Tâche", Menu::Task, |c| *c != Command::ShowOpenTasks),
            Item::Sub("Dates", vec![dates]),
            Item::Sub("Étiquettes", vec![tags]),
        ],
    ]
}

fn table() -> Vec<Item> {
    let of = |op| action(Command::Table(op));
    vec![
        Item::Sub(
            "Rangée",
            vec![
                vec![of(TableOp::InsertRow(false)), of(TableOp::InsertRow(true))],
                vec![of(TableOp::MoveRow(-1)), of(TableOp::MoveRow(1))],
                vec![of(TableOp::ToggleRule), action(Command::TableSort)],
                vec![of(TableOp::DeleteRow)],
            ],
        ),
        Item::Sub(
            "Colonne",
            vec![
                vec![of(TableOp::InsertColumn)],
                vec![of(TableOp::MoveColumn(-1)), of(TableOp::MoveColumn(1))],
                vec![
                    of(TableOp::CycleAlign),
                    action(Command::TableSum),
                    action(Command::AskFormula(true)),
                ],
                vec![of(TableOp::DeleteColumn)],
            ],
        ),
        Item::Sub(
            "Cellule",
            vec![vec![
                action(Command::AskFormula(false)),
                of(TableOp::ClearCell),
            ]],
        ),
    ]
}

/// Monter, descendre le bloc : grisé quand rien de visible n'est à passer.
fn moves(doc: &Document, index: usize) -> [Item; 2] {
    let other = |blocks: &[Block]| blocks.iter().any(|b| b.kind.is_selectable());
    let up = other(&doc.blocks[..index]);
    let down = other(&doc.blocks[index + 1..]);
    [
        action_if(up, Command::Block(Op::Move(-1))),
        action_if(down, Command::Block(Op::Move(1))),
    ]
}

/// Les autres sortes de blocs que celui-ci peut devenir.
fn transform(kind: Kind) -> Item {
    let same = |to: Kind| match (kind, to) {
        (Kind::Item { marker: a, .. }, Kind::Item { marker: b, .. }) => a == b,
        _ => kind == to,
    };
    let of = |menu| {
        keymap::in_menu(menu)
            .filter(|b| matches!(b.command, Command::Block(Op::SetKind(to)) if !same(to)))
            .map(|b| {
                // « Transformer en citation » : le sous-menu le dit déjà.
                let label = b.label.strip_prefix("Transformer en ").unwrap_or(b.label);
                named(label, keymap::chord_text(b), b.command.clone())
            })
            .collect::<Vec<_>>()
    };
    let menus = [Menu::Title, Menu::List, Menu::Paragraph];
    Item::Sub("Transformer en", menus.into_iter().map(of).collect())
}

/// Ce qui s'insère ici (le titre du document et le lien ont leur place
/// ailleurs).
fn insert(block: &Block, at: usize) -> Item {
    let no_date = matches!(block.kind, Kind::Code | Kind::Image) || block.stamp_at(at).is_some();
    submenu("Insérer", Menu::Insert, |c| match c {
        Command::DocumentTitle | Command::LinkCreate => false,
        Command::DateStamp(_) => !no_date,
        Command::AskCode => block.kind != Kind::Code,
        Command::AskTable => block.kind != Kind::Table,
        _ => true,
    })
}
