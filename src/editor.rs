//! Éditeur WYSIWYG : chaque bloc est un champ de saisie sans cadre, dessiné
//! comme dans le rendu. Le clavier passe d'un bloc à l'autre comme dans un
//! traitement de texte :
//!
//! - Entrée coupe le bloc au curseur (Maj+Entrée : retour à la ligne dans un
//!   paragraphe) ; sur une case vide, sort de la liste ;
//! - Retour arrière en début de bloc : un titre ou une case redevient du
//!   texte, un paragraphe rejoint le bloc précédent ; Suppr en fin de bloc
//!   rattache le suivant ;
//! - ↑ sur la première ligne, ↓ sur la dernière : bloc précédent, suivant ;
//! - dans un tableau, Entrée passe à la rangée suivante (et en ajoute une
//!   sous la dernière), Tab et Maj+Tab d'une cellule à l'autre
//!   (`table_step`, appelé par l'application) ;
//! - un clic sur un lien, ou Entrée quand le curseur est sur un lien, le
//!   « suit » : sa cible est déposée dans `EditorState::followed`, que
//!   l'application ouvre.
//!
//! En lecture seule (`EditorState::read_only`, l'aide), le curseur se
//! déplace et suit les liens de la même façon, mais rien ne se modifie.
//!
//! Le reste (style, niveau, cases, déplacement, insertion) passe par `apply`,
//! appelé par les raccourcis composés et les menus de l'application.

use std::sync::Arc;

use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{
    Event, Frame, Galley, Id, Key, KeyboardShortcut, Margin, Modifiers, RichText, Sense,
    TextBuffer, TextEdit, Ui, Vec2, vec2,
};

use crate::context::{self, ContextClick, Target};
use crate::date::Date;
use crate::document::{BlockId, Document, Kind, Marker};
use crate::fold::{Cycle, Folds, Global};
use crate::ops::{self, Caret, Op};
use crate::outline;
use crate::picture::{self, Picture};
use crate::render::{self, Visible};
use crate::search::Search;
use crate::style;
use crate::theme::DocTheme;

#[derive(Debug, Clone, Default)]
pub struct EditorState {
    pub folded: Folds,
    /// Dernier bloc qui a eu le clavier, et son curseur : un menu
    /// agit sur lui même quand il a pris le clavier.
    pub current: Option<Caret>,
    /// Le titre du document a le clavier.
    pub in_title: bool,
    /// Donner le clavier à ce bloc à la prochaine image.
    focus_request: Option<Caret>,
    /// Avec `focus_request` : l'autre bout de la sélection à rétablir.
    focus_anchor: Option<usize>,
    title_focus_request: bool,
    /// Champ du titre affiché alors que le titre est vide (il vient d'être
    /// demandé) ; vide et quitté, il disparaît.
    title_open: bool,
    /// Lignes affichées du bloc qui a le clavier, et ligne du curseur.
    rows: (usize, usize),
    /// Sélection dans le bloc courant (caractères, début < fin), s'il y en a
    /// une : un lien créé la prend pour texte.
    pub selection: Option<(usize, usize)>,
    /// Cible du lien que l'utilisateur vient de suivre (clic, Entrée), à
    /// ouvrir par l'application.
    pub followed: Option<String>,
    /// Clic droit à l'instant : l'application ouvre son menu contextuel.
    pub context: Option<ContextClick>,
    /// Lecture seule : curseur, sélection, liens et repli, sans modification.
    pub read_only: bool,
    /// Un champ de ce document a le clavier (mis à jour à chaque image).
    pub has_focus: bool,
    /// Recherche en cours (Ctrl+D f) : ses occurrences sont mises en
    /// évidence.
    pub search: Option<Search>,
    /// Faire défiler jusqu'à cet endroit à la prochaine image, sans donner
    /// le clavier au bloc (occurrence courante d'une recherche).
    reveal: Option<Caret>,
    /// Le bloc demandé (`focus_request` ou `reveal`) vient d'un saut de
    /// titre en titre ou du plan : hors de la vue, il s'affiche en haut.
    align_top: bool,
    /// Les instructions `@…` sont affichées (Ctrl+D @), en lecture seule :
    /// le curseur s'y pose, un formulaire les modifie.
    pub show_directives: bool,
    /// Dossier du document : une image liée par un chemin relatif part de
    /// là (`None` : document sans fichier).
    pub base_dir: Option<std::path::PathBuf>,
}

impl EditorState {
    /// État d'un document en lecture seule, curseur au début.
    pub fn read_only(doc: &Document) -> Self {
        let mut state = Self {
            read_only: true,
            ..Self::default()
        };
        state.focus_first(doc);
        state
    }

    /// Une demande de clavier (`focus`, `focus_title`) attend l'image
    /// suivante.
    pub fn focus_pending(&self) -> bool {
        self.focus_request.is_some() || self.title_focus_request
    }

    /// Curseur au début du premier bloc de texte.
    pub fn focus_first(&mut self, doc: &Document) {
        if let Some(first) = doc.blocks.iter().find(|b| b.kind.is_text()) {
            self.focus(Caret {
                block: first.id,
                at: 0,
            });
        }
    }

    /// Ligne du curseur dans `doc`, comme `L12` dans Emacs
    /// (`Document::line_number` ; le titre du document est la ligne 1).
    pub fn line(&self, doc: &Document) -> Option<usize> {
        if self.in_title {
            return Some(1);
        }
        let caret = self.current?;
        doc.line_number(caret.block, caret.at)
    }

    /// Place le curseur dans `block` à la prochaine image.
    pub fn focus(&mut self, caret: Caret) {
        self.focus_request = Some(caret);
        self.focus_anchor = None;
    }

    /// Sélectionne `anchor..caret.at` dans `caret.block` à la prochaine
    /// image (le curseur en `caret.at`).
    pub fn focus_range(&mut self, caret: Caret, anchor: usize) {
        self.focus_request = Some(caret);
        self.focus_anchor = Some(anchor);
    }

    /// Curseur dans le titre du document, qu'il ait déjà un titre ou non
    /// (le champ apparaît alors, vide).
    pub fn focus_title(&mut self) {
        self.title_open = true;
        self.title_focus_request = true;
    }
}

/// Ce que le clavier demande sur le bloc qui l'a.
enum Action {
    Split(usize),
    JoinPrevious,
    JoinNext,
    FocusPrevious,
    FocusNext,
    /// Entrée sur un lien.
    Follow(String),
    /// Retour arrière ou Suppr sur une image : la retirer.
    Remove,
    /// Entrée dans un bloc de code, curseur en `at`.
    CodeEnter(usize),
    /// Entrée dans un tableau, curseur en `at` : rangée suivante.
    TableEnter(usize),
    /// Touche prise sans effet (Retour arrière au début d'une cellule).
    Stay,
}

/// Applique `op` au bloc courant (raccourcis, menus). Vrai si le document a
/// changé. Le curseur revient dans le bloc (ou va dans le bloc inséré).
pub fn apply(doc: &mut Document, state: &mut EditorState, op: Op) -> bool {
    let Some(caret) = state.current else {
        return false;
    };
    let Some(index) = doc.index_of(caret.block) else {
        return false;
    };
    let result = ops::apply(doc, index, caret.at, op);
    state.focus(result.unwrap_or(caret));
    result.is_some()
}

/// Bloc où se trouve le curseur ; `None` dans le titre du document.
fn current_index(doc: &Document, state: &EditorState) -> Option<usize> {
    let caret = state.current.filter(|_| !state.in_title)?;
    doc.index_of(caret.block)
}

/// Le curseur est dans un bloc de code modifiable : Tab et Maj+Tab
/// l'indentent au lieu de replier.
pub fn in_code(doc: &Document, state: &EditorState) -> bool {
    !state.read_only && current_index(doc, state).is_some_and(|i| doc.blocks[i].kind == Kind::Code)
}

/// Tab (`1`) ou Maj+Tab (`-1`) dans un bloc de code : indentation au
/// curseur ou des lignes sélectionnées, sélection gardée. Vrai si le
/// document a changé.
pub fn indent_code(doc: &mut Document, state: &mut EditorState, delta: i32) -> bool {
    let Some(caret) = state.current else {
        return false;
    };
    let Some(index) = doc.index_of(caret.block) else {
        return false;
    };
    let (start, end) = state.selection.unwrap_or((caret.at, caret.at));
    // Le curseur reste du côté où il était.
    let at_start = state.selection.is_some() && caret.at == start;
    let Some((start, end)) = ops::code_indent(doc, index, (start, end), delta) else {
        return false;
    };
    let (at, anchor) = if at_start { (start, end) } else { (end, start) };
    let caret = Caret { at, ..caret };
    state.current = Some(caret);
    if start == end {
        state.focus(caret);
    } else {
        state.focus_range(caret, anchor);
    }
    true
}

/// Le curseur est dans un élément de liste modifiable : Tab et Maj+Tab
/// l'imbriquent et le désimbriquent au lieu de replier.
pub fn in_list(doc: &Document, state: &EditorState) -> bool {
    !state.read_only
        && current_index(doc, state)
            .is_some_and(|i| matches!(doc.blocks[i].kind, Kind::Item { .. }))
}

/// Le curseur est dans un tableau modifiable : Tab et Maj+Tab passent
/// d'une cellule à l'autre au lieu de replier.
pub fn in_table(doc: &Document, state: &EditorState) -> bool {
    !state.read_only && table_index(doc, state).is_some()
}

/// Bloc du tableau où se trouve le curseur.
pub fn table_index(doc: &Document, state: &EditorState) -> Option<usize> {
    let index = current_index(doc, state)?;
    (doc.blocks[index].kind == Kind::Table).then_some(index)
}

/// Tab (`1`) ou Maj+Tab (`-1`) dans un tableau : cellule suivante ou
/// précédente (Tab dans la dernière ajoute une rangée). Vrai si le
/// document a changé.
pub fn table_step(doc: &mut Document, state: &mut EditorState, delta: i32) -> bool {
    let (Some(index), Some(caret)) = (table_index(doc, state), state.current) else {
        return false;
    };
    let Some((caret, changed)) = ops::table_step(doc, index, caret.at, delta) else {
        return false;
    };
    state.current = Some(caret);
    state.focus(caret);
    changed
}

/// Applique `op` au tableau du curseur (Ctrl+L …). Vrai si le document a
/// changé ; le curseur garde sa cellule.
pub fn apply_table(doc: &mut Document, state: &mut EditorState, op: ops::TableOp) -> bool {
    let (Some(index), Some(caret)) = (table_index(doc, state), state.current) else {
        return false;
    };
    let result = ops::table_op(doc, index, caret.at, op);
    let caret = result.unwrap_or(caret);
    state.current = Some(caret);
    state.focus(caret);
    result.is_some()
}

/// Tab : la section du bloc courant (son titre, ou le titre au-dessus)
/// passe à l'état suivant (repliée, sous-titres, dépliée). Le curseur va
/// sur le titre.
pub fn cycle_section(doc: &Document, state: &mut EditorState) -> Option<Cycle> {
    let index = state.current.and_then(|c| doc.index_of(c.block))?;
    let heading = (0..=index)
        .rev()
        .find(|&i| matches!(doc.blocks[i].kind, Kind::Heading(_)))?;
    let cycle = state.folded.cycle(doc, heading)?;
    let block = &doc.blocks[heading];
    let at = if block.id == state.current?.block {
        state.current?.at
    } else {
        block.text.chars().count()
    };
    state.focus(Caret {
        block: block.id,
        at,
    });
    Some(cycle)
}

/// Maj+Tab : tout le document passe à l'état suivant (vue d'ensemble, tous
/// les titres, tout déplié).
pub fn cycle_all(doc: &Document, state: &mut EditorState) -> Global {
    let global = state.folded.cycle_all(doc);
    reveal_caret(doc, state);
    global
}

/// Affiche ou cache les instructions `@…` (Ctrl+D @). Cachées, le curseur
/// qui était sur l'une d'elles revient au bloc de texte au-dessus.
pub fn set_show_directives(doc: &Document, state: &mut EditorState, show: bool) {
    state.show_directives = show;
    let Some(index) = state.current.and_then(|c| doc.index_of(c.block)) else {
        return;
    };
    if show || doc.blocks[index].kind.is_selectable() {
        return;
    }
    let target = (0..index)
        .rev()
        .find(|&i| doc.blocks[i].kind.is_text())
        .or_else(|| doc.blocks.iter().position(|b| b.kind.is_text()));
    if let Some(target) = target {
        let block = &doc.blocks[target];
        let caret = Caret::end_of(block);
        state.current = Some(caret);
        state.focus(caret);
        reveal_caret(doc, state);
    }
}

/// Remplace ce qui est replié, le curseur restant visible.
pub fn set_folds(doc: &Document, state: &mut EditorState, folds: Folds) {
    state.folded = folds;
    reveal_caret(doc, state);
}

/// Curseur au début du bloc `index`, déplié s'il était caché (aller à une
/// entrée de l'agenda).
pub fn go_to(doc: &Document, state: &mut EditorState, index: usize) {
    let Some(block) = doc.blocks.get(index) else {
        return;
    };
    state.folded.reveal(doc, index);
    let caret = Caret {
        block: block.id,
        at: 0,
    };
    state.current = Some(caret);
    state.focus(caret);
    state.align_top = true;
}

/// Titres visibles (pas cachés par un repli) : indices.
fn visible_headings(doc: &Document, state: &EditorState) -> Vec<usize> {
    render::visible(doc, &state.folded, state.show_directives)
        .into_iter()
        .map(|l| l.index)
        .filter(|&i| matches!(doc.blocks[i].kind, Kind::Heading(_)))
        .collect()
}

/// Ctrl+↑, Ctrl+↓, Ctrl+←, Ctrl+→ : le curseur va au début du titre où
/// mène `step` (titres visibles seulement), montré en haut s'il était hors
/// de la vue. Faux s'il n'y en a pas.
pub fn heading_step(doc: &Document, state: &mut EditorState, step: outline::Step) -> bool {
    let from = current_index(doc, state);
    let visible = visible_headings(doc, state);
    let Some(target) = outline::step(doc, from, step, |i| visible.binary_search(&i).is_ok()) else {
        return false;
    };
    let caret = Caret {
        block: doc.blocks[target].id,
        at: 0,
    };
    state.current = Some(caret);
    state.focus(caret);
    state.align_top = true;
    true
}

/// Plan du document : montre le titre `index` (en haut de la vue s'il en
/// était hors), sans y mettre le curseur ni rien déplier. Rien s'il est
/// caché par un repli.
pub fn preview(doc: &Document, state: &mut EditorState, index: usize) {
    if !visible_headings(doc, state).contains(&index) {
        return;
    }
    state.reveal = Some(Caret {
        block: doc.blocks[index].id,
        at: 0,
    });
    state.align_top = true;
}

/// Recherche `query` dans le document (Ctrl+D f, à chaque frappe) : la
/// première occurrence au curseur ou après devient la courante, dépliée et
/// montrée. Le curseur ne bouge pas tant que la recherche n'est pas finie.
pub fn search(doc: &Document, state: &mut EditorState, query: &str) {
    state.search = Some(Search::new(doc, query, state.current));
    show_found(doc, state);
}

/// ↑ (`-1`) ou ↓ (`1`) pendant la recherche : occurrence précédente ou
/// suivante.
pub fn search_step(doc: &Document, state: &mut EditorState, step: i32) {
    if let Some(search) = &mut state.search {
        search.step(step);
    }
    show_found(doc, state);
}

/// Fin de la recherche : `keep` (Entrée), le curseur va sur l'occurrence
/// courante ; sinon (Échap), il reste où il était. Plus rien n'est mis en
/// évidence.
pub fn end_search(doc: &Document, state: &mut EditorState, keep: bool) {
    let found = state.search.take().and_then(|s| s.current());
    state.reveal = None;
    let caret = match found {
        Some(m) if keep => Caret {
            block: m.block,
            at: m.start,
        },
        _ => match state.current {
            Some(caret) => caret,
            None => return state.focus_first(doc),
        },
    };
    if let Some(index) = doc.index_of(caret.block) {
        state.folded.reveal(doc, index);
    }
    state.current = Some(caret);
    state.focus(caret);
}

/// Occurrence courante dépliée et amenée à l'écran.
fn show_found(doc: &Document, state: &mut EditorState) {
    let Some(found) = state.search.as_ref().and_then(Search::current) else {
        return;
    };
    if let Some(index) = doc.index_of(found.block) {
        state.folded.reveal(doc, index);
    }
    state.reveal = Some(Caret {
        block: found.block,
        at: found.start,
    });
}

/// Bloc courant caché par un repli : le curseur remonte au bloc visible
/// au-dessus (le titre qui le cache).
fn reveal_caret(doc: &Document, state: &mut EditorState) {
    let Some(index) = state.current.and_then(|c| doc.index_of(c.block)) else {
        return;
    };
    let lines = render::visible(doc, &state.folded, state.show_directives);
    if lines.iter().any(|l| l.index == index) {
        return;
    }
    let above = lines
        .iter()
        .rev()
        .find(|l| l.index < index)
        .or(lines.first());
    if let Some(line) = above {
        let block = &doc.blocks[line.index];
        state.focus(Caret::end_of(block));
    }
}

/// Dessine et édite le document. Vrai si le document a changé.
pub fn show(ui: &mut Ui, doc: &mut Document, theme: &DocTheme, state: &mut EditorState) -> bool {
    // Le curseur est un pavé plein (`style::BlockCursor`), pas une barre.
    let visuals = ui.visuals_mut();
    visuals.selection.bg_fill = theme.selection;
    visuals.selection.stroke = egui::Stroke::new(1.0, theme.text);
    ui.spacing_mut().item_spacing = style::ITEM_SPACING;

    let base = ui.scope_id();
    let block_id = |id: BlockId| base.with(("cracotte-bloc", id));
    state.has_focus = false;
    // Le titre est facultatif : son champ n'existe que s'il y a un titre ou
    // qu'il vient d'être demandé.
    let mut changed = false;
    if !doc.title.is_empty() || state.title_open {
        changed = title(ui, doc, theme, state, base);
    } else {
        state.in_title = false;
    }

    let lines = render::visible(doc, &state.folded, state.show_directives);
    let mut action: Option<(usize, Action)> = None;
    // Clic sur une case ou sur l'état d'un titre : appliqué après l'image.
    let mut clicked: Option<(usize, Op)> = None;
    let mut previous = None;
    let today = Date::today();
    for (position, line) in lines.iter().enumerate() {
        let id = block_id(doc.blocks[line.index].id);
        let focused = ui.memory(|m| m.has_focus(id));
        if focused && action.is_none() {
            let block = &doc.blocks[line.index];
            action = if block.kind == Kind::Image {
                image_keyboard(ui, state.read_only)
            } else {
                // Une instruction ne se modifie que par son formulaire.
                let read_only = state.read_only || !block.kind.is_text();
                keyboard(ui, id, block, state.rows, read_only)
            }
            .map(|a| (position, a));
        }
        let kind = doc.blocks[line.index].kind;
        ui.add_space(style::space_before(kind, previous, theme));
        previous = Some(kind);
        changed |= block(ui, doc, line, id, (theme, today), state, &mut clicked);
    }
    if let Some((index, op)) = clicked {
        changed |= ops::apply(doc, index, 0, op).is_some();
    }

    // Un clic sous le dernier bloc place le curseur à la fin du document.
    let rest = ui
        .available_size_before_wrap()
        .max(vec2(0.0, style::TEXT_SIZE * 3.0));
    let (_, below) = ui.allocate_exact_size(vec2(ui.available_width(), rest.y), Sense::click());
    if below.clicked()
        && let Some(last) = lines.last()
    {
        let block = &doc.blocks[last.index];
        state.focus(Caret::end_of(block));
    }

    if let Some((position, action)) = action {
        changed |= run(doc, state, &lines, position, action);
    }
    changed
}

/// Titre du document, en tête ; Entrée passe au premier bloc.
fn title(
    ui: &mut Ui,
    doc: &mut Document,
    theme: &DocTheme,
    state: &mut EditorState,
    base: Id,
) -> bool {
    let id = base.with("cracotte-titre");
    let mut go_down = false;
    if ui.memory(|m| m.has_focus(id)) {
        go_down = take_key(ui, Key::Enter, Modifiers::NONE)
            || take_key(ui, Key::ArrowDown, Modifiers::NONE)
            // Retour arrière dans un titre vide : le titre disparaît.
            || (doc.title.is_empty() && take_key(ui, Key::Backspace, Modifiers::NONE));
    }
    let font = style::title_font(theme);
    let cursor = style::BlockCursor::before(ui);
    // En lecture seule, le champ porte sur un `&str` : curseur sans frappe.
    let copy = doc.title.clone();
    let mut fixed: &str = &copy;
    let text: &mut dyn TextBuffer = if state.read_only {
        &mut fixed
    } else {
        &mut doc.title
    };
    let mut output = (TextEdit::singleline(text)
        .id(id)
        .frame(Frame::new())
        .margin(Margin::ZERO)
        .font(font.clone())
        .text_color(theme.title)
        .desired_width(f32::INFINITY)
        .hint_text(
            RichText::new("Titre du document")
                .font(font)
                .color(theme.done_text),
        ))
    .show(ui);
    cursor.paint(ui, &output, theme.cursor, theme.background);
    let click = context::field(ui, &mut output, !state.read_only);
    state.context = click.or(state.context);
    let response = output.response;
    if std::mem::take(&mut state.title_focus_request) {
        response.request_focus();
        ui.scroll_to_rect(response.rect, None);
    }
    state.in_title = response.has_focus();
    state.has_focus |= state.in_title;
    if response.lost_focus() || (go_down && doc.title.is_empty()) {
        state.title_open = false;
    }
    if go_down && let Some(first) = doc.blocks.iter().find(|b| b.kind.is_text()) {
        state.focus(Caret {
            block: first.id,
            at: 0,
        });
    }
    ui.add_space(theme.text_size);
    response.changed()
}

/// Une ligne : marge (flèche de repli ou case), état et priorité d'un
/// titre, champ de saisie, avancement et étiquettes.
fn block(
    ui: &mut Ui,
    doc: &mut Document,
    line: &Visible,
    id: Id,
    (theme, today): (&DocTheme, Date),
    state: &mut EditorState,
    clicked: &mut Option<(usize, Op)>,
) -> bool {
    if doc.blocks[line.index].kind == Kind::Image {
        return image(ui, doc, line, id, theme, state);
    }
    let mut changed = false;
    let task = line.task_label(ui, doc, theme);
    let progress = line.progress_galley(ui, doc, theme);
    let badges = line.badges(ui, doc, theme);
    let planning = line.planning_galley(ui, doc, today, theme);
    let number = doc.item_number(line.index);
    let block = &mut doc.blocks[line.index];
    let block_task = block.task;
    let kind = block.kind;
    let request = state.focus_request.filter(|c| c.block == block.id);
    let reveal = state.reveal.filter(|c| c.block == block.id);
    let found = state
        .search
        .as_ref()
        .map(|s| s.in_block(block.id))
        .unwrap_or_default();
    if let Some(caret) = request {
        place_cursor(ui, id, caret, state.focus_anchor.take(), &block.text);
    }
    if kind == Kind::Code {
        return code(ui, doc, line, id, theme, state, (request, reveal, &found));
    }
    if kind == Kind::Table {
        return table(ui, doc, line, id, theme, state, (request, reveal, &found));
    }

    ui.horizontal_top(|ui| {
        ui.add_space(style::indent(
            kind,
            line.section,
            ui.spacing().item_spacing.x,
            theme,
        ));
        let size = style::marker_size(kind, theme);
        match kind {
            Kind::Heading(_) => {
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
                style::fold_arrow(ui.painter(), rect, line.folded, style::color(kind, theme));
                if response.clicked() {
                    state.folded.toggle(block.id);
                }
            }
            Kind::Item {
                marker: Marker::Bullet | Marker::Number | Marker::Dialogue,
                ..
            } => {
                if let Some(mark) = style::ListMark::new(ui, kind, number, theme) {
                    let (rect, _) = ui.allocate_exact_size(mark.size(theme), Sense::hover());
                    mark.paint(ui.painter(), rect, theme);
                }
            }
            Kind::Item { checked, .. } => {
                let sense = if state.read_only {
                    Sense::hover()
                } else {
                    Sense::click()
                };
                let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), sense);
                let hovered = response.hovered() && !state.read_only;
                style::checkbox(ui.painter(), rect, (checked, line.partial), hovered, theme);
                if response.clicked() {
                    *clicked = Some((line.index, Op::Toggle));
                }
            }
            _ => {}
        }
        // État et priorité : un clic fait passer à l'état suivant.
        if let Some(label) = task {
            let sense = if state.read_only || block_task.state.is_none() {
                Sense::hover()
            } else {
                Sense::click()
            };
            let (rect, response) = ui.allocate_exact_size(label.size(), sense);
            label.paint(ui.painter(), rect);
            if response.clicked() {
                *clicked = Some((line.index, Op::CycleTodo));
            }
            if sense == Sense::click() && response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }

        let mut width = style::text_width(ui, progress.as_ref(), &badges);
        if kind.is_quoted() {
            width = (width - style::quote_margin(kind, theme)).max(style::MIN_TEXT_WIDTH);
        }
        let before =
            (!block.links.is_empty() || !block.stamps.is_empty() || !block.marks.is_empty())
                .then(|| block.text.clone());
        let marks = block.marks.clone();
        let spans = (&block.links[..], &block.stamps[..], &marks[..]);
        // Repasse du gras, mise en page avec le texte (voir `style::bold_galley`).
        let bold = std::cell::Cell::new(None);
        let mut layouter = |ui: &Ui, text: &dyn TextBuffer, wrap_width: f32| -> Arc<Galley> {
            let mut job = style::job(text.as_str(), kind, block_task, spans, theme, wrap_width);
            style::highlight(&mut job, &found, theme);
            bold.set(style::bold_galley(ui.ctx(), &job, spans.2));
            ui.ctx().fonts_mut(|f| f.layout_job(job))
        };
        // Entrée passe à la ligne dans une citation ou une boîte, Maj+Entrée
        // dans un paragraphe.
        let newline = if kind.is_quoted() {
            Some(KeyboardShortcut::new(Modifiers::NONE, Key::Enter))
        } else {
            (kind == Kind::Paragraph).then(|| KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
        };
        let under = if matches!(kind, Kind::Callout(_)) {
            theme.code_background
        } else {
            theme.background
        };
        // En lecture seule, le champ porte sur un `&str` : curseur sans
        // frappe. Une instruction s'affiche comme dans le fichier, `@`
        // compris, et ne se modifie que par son formulaire (Ctrl+D i).
        let fixed_text = state.read_only || !kind.is_text();
        let copy = if !kind.is_text() {
            crate::instruction::display(&block.text)
        } else if state.read_only {
            block.text.clone()
        } else {
            String::new()
        };
        let mut fixed: &str = &copy;
        let text: &mut dyn TextBuffer = if fixed_text {
            &mut fixed
        } else {
            &mut block.text
        };
        let mut field = |ui: &mut Ui| {
            let cursor = style::BlockCursor::before(ui).with_bold(&marks, theme);
            let output = TextEdit::multiline(text)
                .id(id)
                .frame(Frame::new())
                .margin(Margin::ZERO)
                .desired_width(width)
                .desired_rows(1)
                .return_key(newline)
                .hint_text(if fixed_text {
                    RichText::new("")
                } else {
                    hint(kind, theme)
                })
                .layouter(&mut layouter)
                .show(ui);
            if let Some(bold) = bold.take() {
                let at = output.galley_pos + style::bold_offset(theme);
                ui.painter().galley(at, bold, theme.text);
            }
            cursor.paint(ui, &output, theme.cursor, under);
            output
        };
        let mut output = if kind.is_quoted() {
            let frame = style::quote_frame(kind, theme).show(ui, |ui| field(ui));
            style::quote_decor(ui.painter(), frame.response.rect, kind, theme);
            frame.inner
        } else {
            field(ui)
        };
        // Étiquettes, puis l'avancement, toujours au bord droit.
        badges.show(ui, theme);
        if let Some(galley) = progress {
            let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
            ui.painter().galley(rect.min, galley, theme.text);
        }
        changed |= output.response.changed();
        // Liens et dates suivent le texte modifié.
        if let Some(before) = before
            && output.response.changed()
        {
            block.follow_text(&before);
        }
        // Lien sous la souris : main ; cliqué : suivi.
        let pointed = output
            .response
            .hover_pos()
            .and_then(|pos| style::link_at(&output.galley, &block.links, pos - output.galley_pos));
        if let Some(link) = pointed {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if output.response.clicked() {
                state.followed = Some(link.target.clone());
            }
        }

        let click = context::field(ui, &mut output, !fixed_text);
        state.context = click.or(state.context);
        track(ui, &output, block.id, (request, reveal), theme, state);
    });
    // Dates du titre (Ctrl+J p, Ctrl+J e), sur la ligne suivante, alignées
    // sur son texte ; elles ne se modifient que par les raccourcis.
    if let Some(galley) = planning {
        ui.horizontal_top(|ui| {
            ui.add_space(style::planning_indent(
                kind,
                ui.spacing().item_spacing.x,
                theme,
            ));
            let (rect, _) = ui.allocate_exact_size(galley.size(), Sense::hover());
            ui.painter().galley(rect.min, galley, theme.text);
        });
    }
    changed
}

/// Curseur (et sélection depuis `anchor`) du champ `id` placé avant qu'il
/// ne s'affiche.
fn place_cursor(ui: &Ui, id: Id, caret: Caret, anchor: Option<usize>, text: &str) {
    let mut edit = TextEditState::load(ui.ctx(), id).unwrap_or_default();
    let len = text.chars().count();
    let at = CCursor::new(caret.at.min(len));
    let range = match anchor {
        Some(anchor) => CCursorRange::two(CCursor::new(anchor.min(len)), at),
        None => CCursorRange::one(at),
    };
    edit.cursor.set_char_range(Some(range));
    edit.store(ui.ctx(), id);
}

/// Après l'affichage d'un champ : la zone qui défile suit le curseur
/// demandé (`request`, ou `reveal` sans donner le clavier), et l'état garde
/// le bloc courant, son curseur, sa sélection et ses lignes.
fn track(
    ui: &Ui,
    output: &egui::text_edit::TextEditOutput,
    block: BlockId,
    (request, reveal): (Option<Caret>, Option<Caret>),
    theme: &DocTheme,
    state: &mut EditorState,
) {
    if let Some(caret) = request.or(reveal) {
        if request.is_some() {
            output.response.request_focus();
            state.focus_request = None;
        } else {
            state.reveal = None;
        }
        // La zone qui défile suit le curseur d'un bloc à l'autre.
        let at = CCursor::new(caret.at.min(output.galley.text().chars().count()));
        let rect = output
            .galley
            .pos_from_cursor(at)
            .translate(output.galley_pos.to_vec2());
        let rect = rect.expand(theme.text_size);
        let top = std::mem::take(&mut state.align_top) && !ui.clip_rect().contains_rect(rect);
        ui.scroll_to_rect(rect, top.then_some(egui::Align::TOP));
    }
    state.has_focus |= output.response.has_focus();
    if output.response.has_focus()
        && let Some(range) = output.cursor_range
    {
        let row = output.galley.layout_from_cursor(range.primary).row;
        state.rows = (output.galley.rows.len(), row);
        state.current = Some(Caret {
            block,
            at: range.primary.index.0,
        });
        let (a, b) = (range.primary.index.0, range.secondary.index.0);
        state.selection = (a != b).then(|| (a.min(b), a.max(b)));
    }
}

/// Curseur demandé, place à montrer, et occurrences d'une recherche dans
/// le bloc (début, fin, courante).
type Wanted<'a> = (Option<Caret>, Option<Caret>, &'a [(usize, usize, bool)]);

/// Un bloc de code : champ en chasse fixe, coloré selon son langage, sur
/// son fond, sur toute la largeur ; le langage en petit dans le coin. Vrai
/// si le document a changé.
fn code(
    ui: &mut Ui,
    doc: &mut Document,
    line: &Visible,
    id: Id,
    theme: &DocTheme,
    state: &mut EditorState,
    (request, reveal, found): Wanted,
) -> bool {
    let block = &mut doc.blocks[line.index];
    let block_id = block.id;
    let mut changed = false;
    ui.horizontal_top(|ui| {
        ui.add_space(style::indent(
            Kind::Code,
            line.section,
            ui.spacing().item_spacing.x,
            theme,
        ));
        let width = (ui.available_width() - style::code_margin(theme)).max(style::MIN_TEXT_WIDTH);
        let frame = style::code_frame(theme).show(ui, |ui| {
            let lang = block.lang.clone();
            let mut layouter = |ui: &Ui, text: &dyn TextBuffer, wrap_width: f32| -> Arc<Galley> {
                let mut job = style::code_job(text.as_str(), &lang, theme, wrap_width);
                style::highlight(&mut job, found, theme);
                ui.ctx().fonts_mut(|f| f.layout_job(job))
            };
            let cursor = style::BlockCursor::before(ui);
            let copy = if state.read_only {
                block.text.clone()
            } else {
                String::new()
            };
            let mut fixed: &str = &copy;
            let text: &mut dyn TextBuffer = if state.read_only {
                &mut fixed
            } else {
                &mut block.text
            };
            let output = TextEdit::multiline(text)
                .id(id)
                .frame(Frame::new())
                .margin(Margin::ZERO)
                .desired_width(width)
                .desired_rows(1)
                .return_key(Some(KeyboardShortcut::new(Modifiers::NONE, Key::Enter)))
                .hint_text(
                    RichText::new(if state.read_only { "" } else { "Code" })
                        .font(style::code_font(theme))
                        .color(theme.done_text),
                )
                .layouter(&mut layouter)
                .show(ui);
            cursor.paint(ui, &output, theme.cursor, theme.code_background);
            output
        });
        style::code_label(ui.painter(), frame.response.rect, &block.lang, theme);
        let mut output = frame.inner;
        changed |= output.response.changed();
        let click = context::field(ui, &mut output, !state.read_only);
        state.context = click.or(state.context);
        track(ui, &output, block_id, (request, reveal), theme, state);
    });
    changed
}

/// Un tableau : un seul champ dont le texte (cellules séparées par des
/// tabulations, rangées par des retours à la ligne) est mis en colonnes
/// par `style::table_job`, sur sa trame (`style::table_grid`). Une frappe
/// remet le tableau d'aplomb et recalcule ses formules
/// (`ops::table_edited`). Vrai si le document a changé.
fn table(
    ui: &mut Ui,
    doc: &mut Document,
    line: &Visible,
    id: Id,
    theme: &DocTheme,
    state: &mut EditorState,
    (request, reveal, found): Wanted,
) -> bool {
    let index = line.index;
    let block = &mut doc.blocks[index];
    let block_id = block.id;
    let mut changed = false;
    let mut edited_at = None;
    ui.horizontal_top(|ui| {
        ui.add_space(style::indent(
            Kind::Table,
            line.section,
            ui.spacing().item_spacing.x,
            theme,
        ));
        let meta = block.table.clone();
        let marks = block.marks.clone();
        let spans = (&block.links[..], &block.stamps[..], &marks[..]);
        let mut geometry = style::TableLayout::default();
        let mut bold = None;
        let mut layouter = |ui: &Ui, text: &dyn TextBuffer, _wrap_width: f32| -> Arc<Galley> {
            let mut job = style::job(
                text.as_str(),
                Kind::Table,
                Default::default(),
                spans,
                theme,
                f32::INFINITY,
            );
            style::highlight(&mut job, found, theme);
            let (job, layout) = style::table_job(ui.ctx(), &meta, job, theme);
            geometry = layout;
            bold = style::bold_galley(ui.ctx(), &job, spans.2);
            ui.ctx().fonts_mut(|f| f.layout_job(job))
        };
        let before = block.text.clone();
        // Trame sous le texte : sa place est réservée avant le champ.
        let grid = ui.painter().add(egui::Shape::Noop);
        let cursor = style::BlockCursor::before(ui).with_bold(&marks, theme);
        let mut fixed: &str = &before;
        let text: &mut dyn TextBuffer = if state.read_only {
            &mut fixed
        } else {
            &mut block.text
        };
        let mut output = TextEdit::multiline(text)
            .id(id)
            .frame(Frame::new())
            .margin(Margin::ZERO)
            .desired_width(ui.available_width())
            .desired_rows(1)
            .return_key(None)
            .layouter(&mut layouter)
            .show(ui);
        if let Some(bold) = bold.take() {
            let at = output.galley_pos + style::bold_offset(theme);
            ui.painter().galley(at, bold, theme.text);
        }
        cursor.paint(ui, &output, theme.cursor, theme.background);
        ui.painter().set(
            grid,
            egui::Shape::Vec(style::table_grid(
                &output.galley,
                output.galley_pos,
                &geometry,
                (&block.table, &block.links),
                theme,
            )),
        );
        if output.response.changed() {
            changed = true;
            block.follow_text(&before);
            edited_at = output.cursor_range.map(|r| r.primary.index.0);
        }
        let click = context::field(ui, &mut output, !state.read_only);
        state.context = click.or(state.context);
        // Un clic (droit aussi, hors de la sélection) dans une cellule y met le curseur : egui le mettrait
        // parfois dans la suivante (la tabulation qui les sépare, invisible,
        // occupe la droite d'une cellule courte).
        let placed = output.response.clicked()
            || click.is_some_and(|c| c.target == Target::Text { selection: None });
        if placed
            && let (Some(pos), Some(range)) =
                (output.response.interact_pointer_pos(), output.cursor_range)
            && let Some((cell, left)) =
                clicked_cell(&output.galley, &geometry, pos - output.galley_pos)
            && crate::table::locate(&block.text, range.primary.index.0).0 != cell
        {
            let grid = crate::table::grid(&block.text);
            let offset = if left { 0 } else { usize::MAX };
            if cell.row < grid.len() && cell.col < grid[cell.row].len() {
                let at = crate::table::position(&grid, cell, offset);
                state.focus(Caret {
                    block: block_id,
                    at,
                });
            }
        }
        let pointed = output
            .response
            .hover_pos()
            .and_then(|pos| style::link_at(&output.galley, &block.links, pos - output.galley_pos));
        if let Some(link) = pointed {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            if output.response.clicked() {
                state.followed = Some(link.target.clone());
            }
        }
        track(ui, &output, block_id, (request, reveal), theme, state);
    });
    // Tableau remis d'aplomb (collage de plusieurs lignes…), formules
    // recalculées : le curseur garde sa cellule.
    if let Some(at) = edited_at
        && let Some(caret) = ops::table_edited(doc, index, at)
    {
        state.current = Some(caret);
        state.focus(caret);
    }
    changed
}

/// Cellule sous le point `at` (relatif au texte du tableau) : sa rangée
/// et sa colonne, et si le point est dans sa moitié gauche.
fn clicked_cell(
    galley: &Galley,
    layout: &style::TableLayout,
    at: Vec2,
) -> Option<(crate::table::Cell, bool)> {
    let last = galley.rows.len().checked_sub(1)?;
    let row = galley
        .rows
        .iter()
        .position(|r| at.y < r.max_y())
        .unwrap_or(last);
    let edges = &layout.edges;
    let col = edges
        .windows(2)
        .position(|w| at.x < w[1])
        .unwrap_or(edges.len().checked_sub(2)?);
    let middle = (edges[col] + edges[col + 1]) * 0.5;
    Some((crate::table::Cell { row, col }, at.x < middle))
}

/// Une image : dessinée à sa taille, sélectionnée d'un clic (le curseur
/// est dessus), redimensionnée par ses poignées (bord droit, bord bas, coin
/// bas droit). La taille ne s'écrit dans le document qu'une fois la
/// poignée lâchée. Vrai si le document a changé.
fn image(
    ui: &mut Ui,
    doc: &mut Document,
    line: &Visible,
    id: Id,
    theme: &DocTheme,
    state: &mut EditorState,
) -> bool {
    let block = &doc.blocks[line.index];
    let block_id = block.id;
    let picture = Picture::read(&block.text);
    let loaded = picture::load(ui.ctx(), doc, &picture, state.base_dir.as_deref());
    let request = state.focus_request.filter(|c| c.block == block_id);
    let reveal = state.reveal.filter(|c| c.block == block_id);
    let mut resized = None;
    ui.horizontal_top(|ui| {
        ui.add_space(style::indent(
            Kind::Image,
            line.section,
            ui.spacing().item_spacing.x,
            theme,
        ));
        let max_width = ui.available_width();
        // Taille pendant qu'une poignée est tirée (affichée, pas encore
        // écrite).
        let live_id = id.with("taille");
        let live: Option<Vec2> = ui.data(|d| d.get_temp(live_id));
        let stored = picture.size.or(loaded.as_ref().ok().map(|l| l.size));
        let shown = live.unwrap_or_else(|| match (&loaded, stored) {
            (Ok(_), Some(size)) => style::image_size(size, theme, max_width),
            _ => style::missing_image_size(theme, max_width),
        });
        let (rect, _) = ui.allocate_exact_size(shown, Sense::hover());
        let response = ui.interact(rect, id, Sense::click());
        match &loaded {
            Ok(loaded) => {
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter()
                    .image(loaded.texture.id(), rect, uv, egui::Color32::WHITE);
            }
            Err(message) => style::missing_image(ui.painter(), rect, message, theme),
        }
        if response.secondary_clicked()
            && let Some(at) = response.interact_pointer_pos()
        {
            state.context = Some(ContextClick {
                field: id,
                at,
                target: Target::Image,
                editable: !state.read_only,
            });
        }
        if response.clicked() || response.secondary_clicked() || request.is_some() {
            response.request_focus();
            state.focus_request = None;
        }
        if request.or(reveal).is_some() {
            state.reveal = None;
            ui.scroll_to_rect(rect.expand(theme.text_size), None);
        }
        let selected = response.has_focus();
        if selected {
            // Les flèches restent à l'éditeur : egui ne s'en sert pas pour
            // passer d'un élément à l'autre.
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    id,
                    egui::EventFilter {
                        tab: true,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: false,
                    },
                );
            });
            state.has_focus = true;
            state.rows = (1, 0);
            state.selection = None;
            state.current = Some(Caret {
                block: block_id,
                at: 0,
            });
        }
        let editable = !state.read_only && loaded.is_ok();
        if selected || live.is_some() {
            style::image_selection(ui.painter(), rect, editable, theme);
        }
        if !editable || !(selected || live.is_some() || response.hovered()) {
            return;
        }
        for handle in style::Handle::ALL {
            let grip = ui.interact(
                handle.rect(rect, theme),
                id.with(("poignée", handle as u8)),
                Sense::drag(),
            );
            if grip.hovered() || grip.dragged() {
                ui.ctx().set_cursor_icon(handle.cursor());
            }
            if grip.drag_started() {
                response.request_focus();
            }
            if grip.dragged() {
                let start: Vec2 = ui
                    .data(|d| d.get_temp(id.with("départ")))
                    .unwrap_or(rect.size());
                ui.data_mut(|d| d.insert_temp(id.with("départ"), start));
                let total = ui
                    .data(|d| d.get_temp::<Vec2>(id.with("tiré")))
                    .unwrap_or_default()
                    + grip.drag_delta();
                ui.data_mut(|d| d.insert_temp(id.with("tiré"), total));
                let min = picture::MIN_SIDE as f32 * style::image_scale(theme);
                let size = handle.resize(start, total, min, max_width);
                ui.data_mut(|d| d.insert_temp(live_id, size));
            }
            if grip.drag_stopped() {
                if let Some(size) = ui.data(|d| d.get_temp::<Vec2>(live_id)) {
                    let scale = style::image_scale(theme);
                    resized = Some([
                        (size.x / scale).round().max(1.0) as u32,
                        (size.y / scale).round().max(1.0) as u32,
                    ]);
                }
                ui.data_mut(|d| {
                    d.remove::<Vec2>(live_id);
                    d.remove::<Vec2>(id.with("départ"));
                    d.remove::<Vec2>(id.with("tiré"));
                });
            }
        }
    });
    match resized {
        Some(size) => ops::set_image_size(doc, line.index, size),
        None => false,
    }
}

/// Touches sur une image sélectionnée : ↑ ← bloc précédent, ↓ → suivant,
/// Entrée un paragraphe après elle, Retour arrière ou Suppr la retirent.
fn image_keyboard(ui: &Ui, read_only: bool) -> Option<Action> {
    if !read_only {
        if take_key(ui, Key::Enter, Modifiers::NONE) {
            return Some(Action::Split(0));
        }
        if take_key(ui, Key::Backspace, Modifiers::NONE)
            || take_key(ui, Key::Delete, Modifiers::NONE)
        {
            return Some(Action::Remove);
        }
    }
    if take_key(ui, Key::ArrowUp, Modifiers::NONE) || take_key(ui, Key::ArrowLeft, Modifiers::NONE)
    {
        return Some(Action::FocusPrevious);
    }
    if take_key(ui, Key::ArrowDown, Modifiers::NONE)
        || take_key(ui, Key::ArrowRight, Modifiers::NONE)
    {
        return Some(Action::FocusNext);
    }
    None
}

fn hint(kind: Kind, theme: &DocTheme) -> RichText {
    let text = match kind {
        Kind::Heading(_) => "Titre",
        Kind::Item {
            marker: Marker::Check,
            ..
        } => "À faire",
        Kind::Item {
            marker: Marker::Dialogue,
            ..
        } => "Réplique",
        Kind::Item { .. } => "Élément",
        Kind::Quote => "Citation",
        Kind::Callout(_) => "Texte de la boîte",
        _ => "",
    };
    RichText::new(text)
        .font(style::font(kind, theme))
        .color(theme.done_text)
}

/// Touches qui agissent sur la structure, lues avant que le champ ne les
/// voie (elles sont alors retirées).
fn keyboard(
    ui: &Ui,
    id: Id,
    block: &crate::document::Block,
    (rows, row): (usize, usize),
    read_only: bool,
) -> Option<Action> {
    let range = TextEditState::load(ui.ctx(), id).and_then(|s| s.cursor.char_range());
    let (at, collapsed) = range.map_or((0, true), |r| {
        (r.primary.index.0, r.primary.index == r.secondary.index)
    });
    let len = block.text.chars().count();
    // Entrée sur un lien (curseur avant l'un de ses caractères) le suit.
    if collapsed
        && let Some(link) = block.link_under(at)
        && take_key(ui, Key::Enter, Modifiers::NONE)
    {
        return Some(Action::Follow(link.target.clone()));
    }
    if !read_only && block.kind == Kind::Table {
        // Entrée : rangée suivante. Retour arrière au début d'une cellule
        // et Suppr à sa fin ne mangent pas le séparateur (un tableau
        // vide redevient un paragraphe).
        let chars: Vec<char> = block.text.chars().collect();
        let separator = |c: Option<&char>| c.is_none_or(|c| matches!(c, '\t' | '\n'));
        if take_key(ui, Key::Enter, Modifiers::NONE) {
            return Some(Action::TableEnter(at));
        }
        if collapsed
            && separator(at.checked_sub(1).and_then(|i| chars.get(i)))
            && take_key(ui, Key::Backspace, Modifiers::NONE)
        {
            return Some(if chars.is_empty() {
                Action::JoinPrevious
            } else {
                Action::Stay
            });
        }
        if collapsed && separator(chars.get(at)) && take_key(ui, Key::Delete, Modifiers::NONE) {
            return Some(Action::Stay);
        }
    } else if !read_only {
        // Dans le code, Entrée passe à la ligne (le champ s'en charge s'il
        // y a une sélection à remplacer).
        if block.kind.is_multiline() {
            if block.kind == Kind::Code && collapsed && take_key(ui, Key::Enter, Modifiers::NONE) {
                return Some(Action::CodeEnter(at));
            }
        } else if take_key(ui, Key::Enter, Modifiers::NONE) {
            return Some(Action::Split(at));
        }
        if collapsed && at == 0 && take_key(ui, Key::Backspace, Modifiers::NONE) {
            return Some(Action::JoinPrevious);
        }
        if collapsed && at == len && take_key(ui, Key::Delete, Modifiers::NONE) {
            return Some(Action::JoinNext);
        }
    }
    if row == 0 && take_key(ui, Key::ArrowUp, Modifiers::NONE) {
        return Some(Action::FocusPrevious);
    }
    if row + 1 >= rows && take_key(ui, Key::ArrowDown, Modifiers::NONE) {
        return Some(Action::FocusNext);
    }
    None
}

fn run(
    doc: &mut Document,
    state: &mut EditorState,
    lines: &[Visible],
    position: usize,
    action: Action,
) -> bool {
    let index = lines[position].index;
    // Retour arrière au début d'un paragraphe sous une image, ou Suppr à la
    // fin d'un bloc au-dessus d'elle : l'image est sélectionnée (une
    // seconde frappe la retire).
    let neighbour = match action {
        Action::JoinPrevious if doc.blocks[index].kind == Kind::Paragraph => {
            position.checked_sub(1).map(|p| lines[p].index)
        }
        Action::JoinNext => lines.get(position + 1).map(|l| l.index),
        _ => None,
    };
    if let Some(image) = neighbour.filter(|&i| doc.blocks[i].kind == Kind::Image) {
        state.focus(Caret {
            block: doc.blocks[image].id,
            at: 0,
        });
        return false;
    }
    let caret = match action {
        Action::Stay => return false,
        Action::TableEnter(at) => {
            let Some((caret, changed)) = ops::table_enter(doc, index, at) else {
                return false;
            };
            state.focus(caret);
            return changed;
        }
        Action::Split(at) => ops::split(doc, index, at),
        Action::CodeEnter(at) => ops::code_enter(doc, index, at),
        Action::Remove => ops::remove_block(doc, index),
        Action::JoinPrevious => {
            // Le bloc précédent dans le document peut être replié : on ne
            // fusionne qu'avec le bloc visible juste au-dessus.
            // (par-dessus ses instructions, cachées ou non).
            let above = lines[..position]
                .iter()
                .rev()
                .map(|l| l.index)
                .find(|&i| doc.blocks[i].kind.is_text());
            let adjacent = above.is_some() && above == doc.previous_text(index);
            if doc.blocks[index].kind == Kind::Paragraph && !adjacent {
                None
            } else {
                ops::join_previous(doc, index)
            }
        }
        Action::JoinNext => {
            let next = doc.attached_end(index);
            let adjacent = lines[position + 1..]
                .iter()
                .find(|l| doc.blocks[l.index].kind.is_text())
                .is_some_and(|l| l.index == next);
            if adjacent {
                ops::join_next(doc, index)
            } else {
                None
            }
        }
        // ↑ en tête d'un bloc de code, d'une citation, d'une boîte (ou d'un
        // tableau) tout en haut, ↓ au bas d'un tel bloc tout en bas : un
        // paragraphe vide s'ouvre au-dessus ou au-dessous (on en sort par
        // les flèches, jamais par Entrée).
        Action::FocusPrevious if position == 0 && enclosed(doc.blocks[index].kind) => {
            Some(ops::insert_paragraph_before(doc, index))
        }
        Action::FocusNext if position + 1 == lines.len() && enclosed(doc.blocks[index].kind) => {
            ops::apply(doc, index, 0, Op::Insert(ops::NewBlock::Paragraph))
        }
        Action::FocusPrevious => {
            if position == 0 {
                // Monter dans le titre seulement s'il y en a un.
                if !doc.title.is_empty() {
                    state.focus_title();
                }
                return false;
            }
            let block = &doc.blocks[lines[position - 1].index];
            state.focus(Caret::end_of(block));
            return false;
        }
        Action::Follow(target) => {
            state.followed = Some(target);
            return false;
        }
        Action::FocusNext => {
            if let Some(next) = lines.get(position + 1) {
                state.focus(Caret {
                    block: doc.blocks[next.index].id,
                    at: 0,
                });
            }
            return false;
        }
    };
    match caret {
        Some(caret) => {
            state.focus(caret);
            true
        }
        None => false,
    }
}

/// Bloc dont on ne sort que par les flèches : code, citation, boîte,
/// tableau.
fn enclosed(kind: Kind) -> bool {
    kind.is_multiline() || kind == Kind::Table
}

/// Retire du flot d'entrée un appui sur `key` avec exactement `modifiers`.
fn take_key(ui: &Ui, key: Key, modifiers: Modifiers) -> bool {
    ui.input_mut(|input| {
        let found = input.events.iter().position(|event| {
            matches!(event, Event::Key { key: k, pressed: true, modifiers: m, .. }
                if *k == key && m.matches_exact(modifiers))
        });
        found.map(|i| input.events.remove(i)).is_some()
    })
}
