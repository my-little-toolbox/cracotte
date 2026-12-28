//! Apparence commune à l'éditeur et au rendu en lecture : un bloc a la même
//! allure qu'on l'édite ou non (WYSIWYG).

use std::sync::Arc;

use egui::text::{ByteIndex, CCursor, LayoutJob, TextFormat};
use egui::{
    Color32, CornerRadius, FontId, Frame, Galley, Painter, Rect, Shape, Stroke, StrokeKind, Ui,
    Vec2, pos2,
};

use crate::date::{self, Date, Timestamp};
use crate::document::{
    Block, Callout, Kind, Link, Mark, Marker, Planning, Progress, Stamp, Style, Task, TodoState,
};
use crate::theme::DocTheme;

/// Taille du texte courant ; les titres en sont proportionnels.
pub const TEXT_SIZE: f32 = 15.0;

/// Espacement des éléments d'une ligne (marge, état, texte, badges) ;
/// aucun entre deux lignes.
pub const ITEM_SPACING: Vec2 = Vec2::new(6.0, 0.0);

/// Écart entre le texte et l'avancement `[2/5]`.
const PROGRESS_GAP: f32 = 8.0;

/// Largeur la plus petite du texte d'un bloc, quand avancement et badges
/// prennent la place.
pub const MIN_TEXT_WIDTH: f32 = 40.0;

/// Largeur du texte d'un bloc : ce qui reste de la ligne une fois réservées
/// la place de l'avancement (`progress`) et celle des badges.
pub fn text_width(ui: &Ui, progress: Option<&Arc<Galley>>, badges: &Badges) -> f32 {
    let reserved = progress.map_or(0.0, |g| g.size().x + PROGRESS_GAP) + badges.width(ui);
    (ui.available_width() - reserved).max(MIN_TEXT_WIDTH)
}

/// Cadre autour d'un document : fond du thème et marges.
pub fn frame(theme: &DocTheme) -> Frame {
    Frame::new()
        .fill(theme.background)
        .inner_margin(theme.padding)
}

pub fn font(kind: Kind, theme: &DocTheme) -> FontId {
    let size = theme.text_size;
    // Instructions affichées (Ctrl+D @) : petites, en chasse fixe, comme
    // dans le fichier.
    if let Kind::Directive { .. } = kind {
        return FontId::monospace(size * 0.85);
    }
    if kind == Kind::Code {
        return code_font(theme);
    }
    let scale = match kind {
        Kind::Heading(1) => 1.5,
        Kind::Heading(2) => 1.3,
        Kind::Heading(_) => 1.12,
        _ => 1.0,
    };
    FontId::proportional(size * scale)
}

pub fn title_font(theme: &DocTheme) -> FontId {
    FontId::proportional(theme.text_size * 1.9)
}

pub fn color(kind: Kind, theme: &DocTheme) -> Color32 {
    match kind {
        Kind::Heading(level) => theme.level(level),
        Kind::Item { checked: true, .. } => theme.done_text,
        Kind::Directive { .. } => theme.directive,
        Kind::Code => theme.code_text,
        _ => theme.text,
    }
}

/// Police d'un bloc de code : chasse fixe, un peu plus petite que le texte.
pub fn code_font(theme: &DocTheme) -> FontId {
    FontId::monospace(theme.text_size * 0.9)
}

/// Mise en page d'un bloc de code, coloré selon son langage (`lang`, voir
/// `code`).
pub fn code_job(text: &str, lang: &str, theme: &DocTheme, wrap_width: f32) -> LayoutJob {
    let plain = TextFormat::simple(code_font(theme), theme.code_text);
    let mut job = LayoutJob::default();
    let mut written = 0;
    for (range, token) in crate::code::highlight(text, lang).iter() {
        job.append(&text[written..range.start], 0.0, plain.clone());
        let mut format = plain.clone();
        format.color = theme.token(*token);
        job.append(&text[range.clone()], 0.0, format);
        written = range.end;
    }
    job.append(&text[written..], 0.0, plain);
    job.wrap.max_width = wrap_width;
    job
}

/// Cadre d'un bloc de code : fond à part et marges, sur toute la largeur.
pub fn code_frame(theme: &DocTheme) -> Frame {
    let side = |f: f32| (theme.text_size * f).round().clamp(0.0, 127.0) as i8;
    Frame::new()
        .fill(theme.code_background)
        .inner_margin(egui::Margin::symmetric(side(0.6), side(0.4)))
}

/// Largeur des marges intérieures d'un bloc de code (à retirer de celle du
/// texte).
pub fn code_margin(theme: &DocTheme) -> f32 {
    code_frame(theme).inner_margin.sum().x
}

/// Langage d'un bloc de code (`Rust`), en petit dans le coin haut droit de
/// son cadre `rect`.
pub fn code_label(painter: &Painter, rect: Rect, lang: &str, theme: &DocTheme) {
    let label = crate::code::label(lang);
    if label.is_empty() {
        return;
    }
    let font = FontId::proportional(theme.text_size * 0.7);
    let galley = painter
        .ctx()
        .fonts_mut(|f| f.layout_no_wrap(label, font, theme.done_text));
    let gap = theme.text_size * 0.25;
    let at = pos2(rect.right() - galley.size().x - gap, rect.top() + gap * 0.5);
    painter.galley(at, galley, theme.done_text);
}

/// Géométrie d'un tableau mis en page (`table_job`) : bords des colonnes
/// (abscisses depuis la gauche du texte, une de plus que de colonnes) et
/// rangées d'en-tête.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TableLayout {
    pub edges: Vec<f32>,
    pub header: usize,
}

impl TableLayout {
    pub fn width(&self) -> f32 {
        self.edges.last().copied().unwrap_or_default()
    }
}

/// Marge d'une cellule, de chaque côté de son texte.
fn cell_padding(theme: &DocTheme) -> f32 {
    (theme.text_size * 0.5).round()
}

/// Hauteur d'une rangée de tableau : celle du texte, et de l'air.
fn table_row_height(ctx: &egui::Context, theme: &DocTheme) -> f32 {
    let font = font(Kind::Table, theme);
    ctx.fonts_mut(|f| f.row_height(&font)) + (theme.text_size * 0.5).round()
}

/// Mise en page d'un tableau : `job` (le texte du bloc, mis en forme par
/// `job` et `highlight`) découpé en cellules, chacune placée dans sa
/// colonne par l'espace qui la précède (le texte ne change pas : curseur,
/// sélection et liens restent ceux du bloc). Colonnes à la largeur de leur
/// plus large cellule, alignées (`table::shown_align`) ; en-tête dans la
/// couleur des titres.
pub fn table_job(
    ctx: &egui::Context,
    table: &crate::table::Table,
    mut job: LayoutJob,
    theme: &DocTheme,
) -> (LayoutJob, TableLayout) {
    use crate::table::{self, Align};
    let text = job.text.clone();
    let grid = table::grid(&text);
    let columns = table::columns(&grid);
    let header = table.header_rows(grid.len());
    // Cellules : rangée, colonne, octets (début, fin) ; séparateur après.
    let mut cells: Vec<(usize, usize, usize, usize)> = Vec::new();
    let (mut row, mut col, mut start) = (0, 0, 0);
    for (i, c) in text.char_indices() {
        if c == table::CELL || c == table::ROW {
            cells.push((row, col, start, i));
            start = i + c.len_utf8();
            if c == table::ROW {
                (row, col) = (row + 1, 0);
            } else {
                col += 1;
            }
        }
    }
    cells.push((row, col, start, text.len()));
    // Sections coupées aux bornes des cellules ; l'en-tête change de
    // couleur.
    let mut cuts: Vec<usize> = cells.iter().flat_map(|c| [c.2, c.3]).collect();
    cuts.sort_unstable();
    let mut pieces: Vec<egui::text::LayoutSection> = Vec::new();
    for section in std::mem::take(&mut job.sections) {
        let (a, b) = (section.byte_range.start.0, section.byte_range.end.0);
        let mut bounds: Vec<usize> = cuts.iter().copied().filter(|&c| c > a && c < b).collect();
        bounds.insert(0, a);
        bounds.push(b);
        for pair in bounds.windows(2) {
            if pair[0] == pair[1] {
                continue;
            }
            let mut piece = section.clone();
            piece.byte_range = ByteIndex(pair[0])..ByteIndex(pair[1]);
            piece.leading_space = 0.0;
            pieces.push(piece);
        }
    }
    let header_end = cells
        .iter()
        .find(|c| c.0 == header)
        .map_or(text.len(), |c| c.2);
    let row_height = table_row_height(ctx, theme);
    for piece in &mut pieces {
        if piece.byte_range.start.0 < header_end && header > 0 {
            piece.format.color = theme.level(1);
        }
        piece.format.line_height = Some(row_height);
        piece.format.valign = egui::Align::Center;
        // Avec une rangée plus haute que le texte, egui soulignerait sous
        // la rangée : `table_grid` souligne les liens lui-même.
        piece.format.underline = Stroke::NONE;
    }
    // Largeur de chaque cellule, mesurée avec ses mises en forme.
    let measure = |range: (usize, usize)| -> f32 {
        if range.0 == range.1 {
            return 0.0;
        }
        let mut mini = LayoutJob {
            text: text[range.0..range.1].to_owned(),
            ..Default::default()
        };
        for piece in pieces
            .iter()
            .filter(|p| p.byte_range.start.0 >= range.0 && p.byte_range.end.0 <= range.1)
        {
            let mut piece = piece.clone();
            piece.byte_range = ByteIndex(piece.byte_range.start.0 - range.0)
                ..ByteIndex(piece.byte_range.end.0 - range.0);
            mini.sections.push(piece);
        }
        ctx.fonts_mut(|f| f.layout_job(mini)).size().x
    };
    let widths: Vec<f32> = cells.iter().map(|c| measure((c.2, c.3))).collect();
    let plain = TextFormat {
        line_height: Some(row_height),
        valign: egui::Align::Center,
        ..TextFormat::simple(font(Kind::Table, theme), theme.text)
    };
    let tab = ctx
        .fonts_mut(|f| f.layout_no_wrap("\t".to_owned(), plain.font_id.clone(), theme.text))
        .size()
        .x;
    let pad = cell_padding(theme);
    let min = theme.text_size * 1.5;
    let mut column_widths = vec![min; columns];
    for (cell, width) in cells.iter().zip(&widths) {
        column_widths[cell.1] = column_widths[cell.1].max(*width);
    }
    let mut edges = vec![0.0];
    for width in &column_widths {
        edges.push(edges.last().unwrap() + width + 2.0 * pad);
    }
    let aligns: Vec<Align> = (0..columns)
        .map(|c| table::shown_align(table, &grid, c))
        .collect();
    // Chaque cellule commence à sa place : l'espace qui la précède compte
    // ce qu'a déjà avancé la rangée (texte et tabulation d'avant).
    let mut sections = Vec::with_capacity(pieces.len() + cells.len());
    let mut pieces = pieces.into_iter().peekable();
    let mut x = 0.0;
    for (i, &(_, col, start, end)) in cells.iter().enumerate() {
        let free = column_widths[col] - widths[i];
        let shift = match aligns[col] {
            Align::Right => free,
            Align::Center => (free * 0.5).round(),
            _ => 0.0,
        };
        let target = edges[col] + pad + shift;
        let mut first = true;
        while let Some(piece) = pieces.next_if(|p| p.byte_range.end.0 <= end) {
            let mut piece = piece;
            if first {
                piece.leading_space = target - x;
                first = false;
            }
            sections.push(piece);
        }
        // Cellule vide : l'espace va au séparateur qui la suit (egui
        // rattache celui d'une section vide en début de rangée à la rangée
        // d'avant) ; à défaut, à une section vide.
        let separator = pieces.next_if(|p| p.byte_range.start.0 == end);
        if first && separator.is_none() {
            sections.push(egui::text::LayoutSection {
                leading_space: target - x,
                byte_range: ByteIndex(start)..ByteIndex(start),
                format: plain.clone(),
            });
        }
        let leading = if first { target - x } else { 0.0 };
        x = target + widths[i];
        // Le séparateur qui suit (tabulation, retour à la ligne).
        if let Some(mut separator) = separator {
            separator.leading_space = leading;
            let newline = text[end..].starts_with(table::ROW);
            x = if newline { 0.0 } else { x + tab };
            sections.push(separator);
        }
    }
    sections.extend(pieces);
    job.sections = sections;
    job.wrap.max_width = f32::INFINITY;
    (job, TableLayout { edges, header })
}

/// Trame d'un tableau mis en page (`galley`, posé en `origin`) : fond de
/// l'en-tête, filets entre les cellules, traits (`Table::rules`) plus
/// marqués, soulignement des liens (`links`). À peindre sous le texte.
pub fn table_grid(
    galley: &Galley,
    origin: egui::Pos2,
    layout: &TableLayout,
    (table, links): (&crate::table::Table, &[Link]),
    theme: &DocTheme,
) -> Vec<Shape> {
    let mut shapes = Vec::new();
    // Liens soulignés sous leurs caractères (positions en caractères :
    // chaque rangée compte son retour à la ligne).
    let mut at = 0;
    for row in &galley.rows {
        for glyph in &row.row.glyphs {
            if links.iter().any(|l| l.start <= at && at < l.end) {
                let y = origin.y + row.pos.y + glyph.pos.y - glyph.font_ascent + glyph.font_height;
                let x = origin.x + row.pos.x + glyph.pos.x;
                shapes.push(Shape::line_segment(
                    [pos2(x, y), pos2(x + glyph.advance_width, y)],
                    Stroke::new(1.0, theme.link),
                ));
            }
            at += 1;
        }
        at += usize::from(row.ends_with_newline);
    }
    let rows: Vec<Rect> = galley
        .rows
        .iter()
        .map(|r| r.rect().translate(origin.to_vec2()))
        .collect();
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        return shapes;
    };
    let (left, right) = (origin.x, origin.x + layout.width());
    let (top, bottom) = (first.top(), last.bottom());
    if layout.header > 0 {
        let end = rows[layout.header.min(rows.len()) - 1].bottom();
        shapes.push(Shape::rect_filled(
            Rect::from_min_max(pos2(left, top), pos2(right, end)),
            0.0,
            theme.code_background,
        ));
    }
    let thin = Stroke::new(1.0, theme.done_text.gamma_multiply(0.6));
    let strong = Stroke::new(1.5, theme.text);
    // Bords entre les rangées : 0 (haut) … le nombre de rangées (bas).
    let ys: Vec<f32> = std::iter::once(top)
        .chain(rows.iter().map(|r| r.bottom()))
        .collect();
    for (r, &y) in ys.iter().enumerate() {
        let stroke = if table.rules.contains(&r) {
            strong
        } else {
            thin
        };
        shapes.push(Shape::line_segment([pos2(left, y), pos2(right, y)], stroke));
    }
    for &edge in &layout.edges {
        let x = origin.x + edge;
        shapes.push(Shape::line_segment([pos2(x, top), pos2(x, bottom)], thin));
    }
    shapes
}

pub(crate) fn format(kind: Kind, theme: &DocTheme) -> TextFormat {
    let mut format = TextFormat::simple(font(kind, theme), color(kind, theme));
    if let Kind::Item { checked: true, .. } = kind {
        format.strikethrough = Stroke::new(1.0, theme.done_text);
    }
    format
}

/// Couleur d'une date dans le texte : active, comme une priorité ;
/// inactive, éteinte comme un texte fait.
pub fn stamp_color(active: bool, theme: &DocTheme) -> Color32 {
    if active {
        theme.priority
    } else {
        theme.done_text
    }
}

/// Mise en page d'un bloc ; les liens sont soulignés, couleur `link`, les
/// dates en couleur (`stamp_color`), la mise en forme appliquée : italique,
/// souligné, barré, code en chasse fixe sur le fond du code. Le gras, qu'egui
/// ne sait pas dessiner, est repassé par `bold_galley`. Un titre FAIT est
/// éteint, comme une case cochée.
pub fn job(
    text: &str,
    kind: Kind,
    task: Task,
    (links, stamps, marks): (&[Link], &[Stamp], &[Mark]),
    theme: &DocTheme,
    wrap_width: f32,
) -> LayoutJob {
    let mut plain = format(kind, theme);
    let done = task.state == Some(TodoState::Done);
    if done {
        plain.color = theme.done_text;
    }
    // Pendant la frappe, le texte peut avoir changé avant que les passages
    // ne suivent : bornes ramenées au texte.
    let len = text.chars().count();
    let mut cuts: Vec<usize> = links
        .iter()
        .map(|l| (l.start, l.end))
        .chain(stamps.iter().map(|s| (s.start, s.end)))
        .chain(marks.iter().map(|m| (m.start, m.end)))
        .flat_map(|(a, b)| [a.min(len), b.min(len)])
        .chain([0, len])
        .collect();
    cuts.sort_unstable();
    cuts.dedup();
    let byte = char_to_byte(text);
    let mut job = LayoutJob::default();
    for pair in cuts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a >= b {
            continue;
        }
        let covers = |start: usize, end: usize| start <= a && a < end;
        let styles = marks
            .iter()
            .filter(|m| covers(m.start, m.end))
            .fold(0u8, |set, m| set | m.style.bit());
        let has = |style: Style| styles & style.bit() != 0;
        let mut format = plain.clone();
        if has(Style::Code) {
            format.font_id = FontId::monospace(plain.font_id.size * 0.9);
            format.background = theme.code_background;
            if !done {
                format.color = theme.code_text;
            }
        }
        if let Some(stamp) = stamps.iter().find(|s| covers(s.start, s.end))
            && !done
        {
            format.color = stamp_color(stamp.time.active, theme);
        }
        if links.iter().any(|l| covers(l.start, l.end)) {
            format.color = theme.link;
            format.underline = Stroke::new(1.0, theme.link);
        }
        if has(Style::Italic) {
            format.italics = true;
        }
        if has(Style::Underline) {
            format.underline = Stroke::new(1.0, format.color);
        }
        if has(Style::Strike) {
            format.strikethrough = Stroke::new(1.0, format.color);
        }
        // Pas `append` : il réunirait deux passages de même format, et le
        // gras doit rester une section à part (`bold_galley`).
        let start = job.text.len();
        job.text.push_str(&text[byte(a)..byte(b)]);
        job.sections.push(egui::text::LayoutSection {
            leading_space: 0.0,
            byte_range: ByteIndex(start)..ByteIndex(job.text.len()),
            format,
        });
    }
    // Texte vide : une section vide donne quand même sa hauteur à la ligne,
    // sans quoi le curseur (`BlockCursor`) n'aurait aucune hauteur.
    if job.sections.is_empty() {
        job.sections.push(egui::text::LayoutSection {
            leading_space: 0.0,
            byte_range: ByteIndex(0)..ByteIndex(0),
            format: plain,
        });
    }
    job.wrap.max_width = wrap_width;
    job
}

/// Décalage du gras : le texte est repassé un peu à droite de lui-même,
/// comme sur une machine à écrire (egui n'a pas de police grasse).
pub fn bold_offset(theme: &DocTheme) -> Vec2 {
    Vec2::new(theme.text_size * 0.06, 0.0)
}

/// Passages en gras, en caractères.
fn bold_ranges(marks: &[Mark]) -> Vec<(usize, usize)> {
    marks
        .iter()
        .filter(|m| m.style == Style::Bold)
        .map(|m| (m.start, m.end))
        .collect()
}

/// Repasse du gras : la même mise en page que `job` (mêmes sections, même
/// place pour chaque lettre), seuls les passages en gras visibles, sans
/// fond ni trait. À peindre par-dessus le texte, décalé de `bold_offset`.
/// `None` sans gras.
pub fn bold_galley(ctx: &egui::Context, job: &LayoutJob, marks: &[Mark]) -> Option<Arc<Galley>> {
    let bold = bold_ranges(marks);
    if bold.is_empty() {
        return None;
    }
    let byte = char_to_byte(&job.text);
    let bold: Vec<(usize, usize)> = bold
        .into_iter()
        .map(|(a, b)| (byte(a), byte(b)))
        .filter(|(a, b)| a < b)
        .collect();
    if bold.is_empty() {
        return None;
    }
    let mut job = job.clone();
    for section in &mut job.sections {
        let range = (section.byte_range.start.0, section.byte_range.end.0);
        let inside = bold.iter().any(|&(a, b)| a <= range.0 && range.1 <= b);
        let format = &mut section.format;
        format.background = Color32::TRANSPARENT;
        format.underline = Stroke::NONE;
        format.strikethrough = Stroke::NONE;
        if !inside {
            format.color = Color32::TRANSPARENT;
        }
    }
    Some(ctx.fonts_mut(|f| f.layout_job(job)))
}

/// Couleur d'une boîte (trait et titre) : celle des liens pour une
/// information, des priorités B (orange) et A (rouge) pour un
/// avertissement et un danger.
pub fn callout_color(callout: Callout, theme: &DocTheme) -> Color32 {
    match callout {
        Callout::Info => theme.link,
        Callout::Warning => theme.priorities[1].background,
        Callout::Danger => theme.priorities[0].background,
    }
}

/// Cadre d'une citation (un trait à gauche) ou d'une boîte (le fond du
/// code, un trait de sa couleur, son titre en haut), sur toute la largeur.
pub fn quote_frame(kind: Kind, theme: &DocTheme) -> Frame {
    let side = |f: f32| (theme.text_size * f).round().clamp(0.0, 127.0) as i8;
    match kind {
        Kind::Callout(_) => Frame::new()
            .fill(theme.code_background)
            .inner_margin(egui::Margin {
                left: side(QUOTE_BAR + 0.6),
                right: side(0.6),
                top: side(0.35 + CALLOUT_TITLE * 1.35),
                bottom: side(0.4),
            }),
        _ => Frame::new().inner_margin(egui::Margin {
            left: side(QUOTE_BAR + 0.7),
            right: 0,
            top: side(0.1),
            bottom: side(0.1),
        }),
    }
}

/// Largeur du trait d'une citation ou d'une boîte (en tailles de texte).
const QUOTE_BAR: f32 = 0.22;
/// Taille du titre d'une boîte (en tailles de texte).
const CALLOUT_TITLE: f32 = 0.75;

/// Largeur des marges intérieures d'une citation ou d'une boîte (à retirer
/// de celle du texte).
pub fn quote_margin(kind: Kind, theme: &DocTheme) -> f32 {
    quote_frame(kind, theme).inner_margin.sum().x
}

/// Trait à gauche du cadre `rect` d'une citation ou d'une boîte, et titre
/// d'une boîte (`Info`, `Attention`, `Danger`), en gras.
pub fn quote_decor(painter: &Painter, rect: Rect, kind: Kind, theme: &DocTheme) {
    let size = theme.text_size;
    let color = match kind {
        Kind::Callout(callout) => callout_color(callout, theme),
        _ => theme.done_text,
    };
    let bar = Rect::from_min_size(rect.min, Vec2::new(size * QUOTE_BAR, rect.height()));
    painter.rect_filled(bar, 0.0, color);
    if let Kind::Callout(callout) = kind {
        let font = FontId::proportional(size * CALLOUT_TITLE);
        let galley = painter
            .ctx()
            .fonts_mut(|f| f.layout_no_wrap(callout.label().to_owned(), font, color));
        let at = pos2(
            rect.left() + size * (QUOTE_BAR + 0.6),
            rect.top() + size * 0.3,
        );
        painter.galley(at, galley.clone(), color);
        painter.galley(at + bold_offset(theme), galley, color);
    }
}

/// Position en caractères → indice d'octet dans `text`, ramenée à la fin
/// du texte au-delà.
fn char_to_byte(text: &str) -> impl Fn(usize) -> usize {
    let bytes: Vec<usize> = text
        .char_indices()
        .map(|(i, _)| i)
        .chain([text.len()])
        .collect();
    move |at| bytes[at.min(bytes.len() - 1)]
}

/// Occurrences d'une recherche (Ctrl+D f), caractères `début..fin` de
/// `text`, mises en évidence dans `job` : fond de la sélection, et la
/// courante (vrai) en couleurs inversées, fond de lien et texte du fond.
pub fn highlight(job: &mut LayoutJob, found: &[(usize, usize, bool)], theme: &DocTheme) {
    if found.is_empty() {
        return;
    }
    let byte = char_to_byte(&job.text);
    let ranges: Vec<(usize, usize, bool)> = found
        .iter()
        .map(|&(a, b, current)| (byte(a), byte(b), current))
        .filter(|(a, b, _)| a < b)
        .collect();
    // Chaque section est coupée aux bornes des occurrences.
    let mut sections = Vec::with_capacity(job.sections.len() + ranges.len() * 2);
    for section in std::mem::take(&mut job.sections) {
        let (start, end) = (section.byte_range.start.0, section.byte_range.end.0);
        let mut cuts: Vec<usize> = ranges
            .iter()
            .flat_map(|&(a, b, _)| [a, b])
            .filter(|&c| c > start && c < end)
            .collect();
        cuts.push(start);
        cuts.push(end);
        cuts.sort_unstable();
        cuts.dedup();
        for pair in cuts.windows(2) {
            let mut piece = section.clone();
            piece.byte_range = ByteIndex(pair[0])..ByteIndex(pair[1]);
            if pair[0] != start {
                piece.leading_space = 0.0;
            }
            if let Some(&(_, _, current)) = ranges
                .iter()
                .find(|(a, b, _)| *a <= pair[0] && pair[1] <= *b)
            {
                if current {
                    piece.format.background = theme.link;
                    piece.format.color = theme.background;
                } else {
                    piece.format.background = theme.selection;
                }
            }
            sections.push(piece);
        }
    }
    job.sections = sections;
}

/// Caractère sous le point `at` d'une mise en page (relatif à son coin haut
/// gauche), pour savoir si un clic tombe sur un lien.
pub(crate) fn char_at(galley: &Galley, at: Vec2) -> Option<usize> {
    if !galley.rect.expand(1.0).contains(at.to_pos2()) {
        return None;
    }
    let cursor = galley.cursor_from_pos(at);
    let left = galley.pos_from_cursor(cursor).min.x;
    let index = cursor.index.0;
    // Le curseur le plus proche est avant ou après le caractère visé.
    Some(if at.x < left && index > 0 {
        galley
            .cursor_left_one_character(&CCursor::new(index))
            .index
            .0
    } else {
        index
    })
}

/// Lien sous le point `at` d'une mise en page.
pub fn link_at<'a>(galley: &Galley, links: &'a [Link], at: Vec2) -> Option<&'a Link> {
    let index = char_at(galley, at)?;
    links.iter().find(|l| l.start <= index && index < l.end)
}

/// Retrait à gauche du bloc. `section` : niveau du titre sous lequel il
/// se trouve. Tout bloc d'une section s'aligne sur le texte de son titre
/// (après la flèche), et un sous-titre aussi : on voit d'un coup d'œil à
/// quelle section appartient un paragraphe. `spacing` : écart d'egui entre
/// deux éléments d'une rangée (entre la flèche et le texte du titre).
pub fn indent(kind: Kind, section: Option<usize>, spacing: f32, theme: &DocTheme) -> f32 {
    let size = theme.text_size;
    let own = match kind {
        Kind::Heading(level) => {
            return heading_text_start(level.saturating_sub(1), spacing, theme);
        }
        Kind::Item { depth, .. } => depth as f32 * size * 1.6 + size * 0.2,
        // Une instruction locale, en retrait sous le bloc qu'elle concerne.
        Kind::Directive { local: true } => size * 1.2,
        _ => 0.0,
    };
    section.map_or(0.0, |level| heading_text_start(level, spacing, theme)) + own
}

/// Début du texte d'un titre de niveau `level` (0 : aucun titre, le bord).
fn heading_text_start(level: usize, spacing: f32, theme: &DocTheme) -> f32 {
    (1..=level).fold(0.0, |start, l| {
        start + marker_size(Kind::Heading(l), theme) + spacing
    })
}

/// Espace avant le bloc, selon ce qui le précède.
pub fn space_before(kind: Kind, previous: Option<Kind>, theme: &DocTheme) -> f32 {
    let size = theme.text_size;
    match (previous, kind) {
        (None, _) => 0.0,
        // Une instruction et ses dates restent collées à leur bloc.
        (_, Kind::Directive { local: true }) => 1.0,
        // Un peu d'air autour d'une image.
        (_, Kind::Image) | (Some(Kind::Image), _) => size * 0.9,
        // De l'air autour des titres : avant, plus qu'après.
        (_, Kind::Heading(1)) => size * 1.7,
        (_, Kind::Heading(_)) => size * 1.2,
        (Some(Kind::Heading(_)), _) => size * 0.6,
        (Some(Kind::Item { .. }), Kind::Item { .. }) => size * 0.3,
        _ => size * 0.75,
    }
}

/// Retrait de la ligne des dates d'un titre : sous son texte, après la
/// flèche (`spacing` : écart d'egui entre deux éléments d'une rangée).
pub fn planning_indent(kind: Kind, spacing: f32, theme: &DocTheme) -> f32 {
    indent(kind, None, spacing, theme) + marker_size(kind, theme) + spacing
}

/// Carré de la marge gauche d'un titre (flèche) ou d'une case.
pub fn marker_size(kind: Kind, theme: &DocTheme) -> f32 {
    font(kind, theme).size * 0.95
}

/// Taille affichée d'une image : `size` (points à la taille de texte par
/// défaut, voir `picture`) à l'échelle du texte du thème, réduite
/// proportionnellement à `max_width` de large.
pub fn image_size(size: [u32; 2], theme: &DocTheme, max_width: f32) -> Vec2 {
    let shown = Vec2::new(size[0] as f32, size[1] as f32) * image_scale(theme);
    if shown.x > max_width && max_width > 0.0 {
        shown * (max_width / shown.x)
    } else {
        shown
    }
}

/// Points affichés par point de `@image.size`.
pub fn image_scale(theme: &DocTheme) -> f32 {
    theme.text_size / TEXT_SIZE
}

/// Taille d'une image qui ne se charge pas (cadre et message).
pub fn missing_image_size(theme: &DocTheme, max_width: f32) -> Vec2 {
    Vec2::new(
        (theme.text_size * 24.0).min(max_width),
        theme.text_size * 4.0,
    )
}

/// Poignée de redimensionnement d'une image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    /// Bord droit : la largeur.
    Right,
    /// Bord bas : la hauteur.
    Bottom,
    /// Coin bas droit : les deux, proportions gardées.
    Corner,
}

impl Handle {
    pub const ALL: [Handle; 3] = [Handle::Right, Handle::Bottom, Handle::Corner];

    /// Pointeur de la souris au-dessus de la poignée.
    pub fn cursor(self) -> egui::CursorIcon {
        match self {
            Handle::Right => egui::CursorIcon::ResizeHorizontal,
            Handle::Bottom => egui::CursorIcon::ResizeVertical,
            Handle::Corner => egui::CursorIcon::ResizeNwSe,
        }
    }

    /// Carré de la poignée sur l'image `rect` : au milieu du bord droit,
    /// au milieu du bord bas, dans le coin bas droit.
    pub fn rect(self, rect: Rect, theme: &DocTheme) -> Rect {
        let side = theme.text_size * 0.6;
        let center = match self {
            Handle::Right => pos2(rect.right(), rect.center().y),
            Handle::Bottom => pos2(rect.center().x, rect.bottom()),
            Handle::Corner => rect.right_bottom(),
        };
        Rect::from_center_size(center, Vec2::splat(side))
    }

    /// Nouvelle taille affichée quand la poignée a bougé de `delta` depuis
    /// la taille `start`. `min` : côté le plus petit, `max_width` : la
    /// largeur de la page.
    pub fn resize(self, start: Vec2, delta: Vec2, min: f32, max_width: f32) -> Vec2 {
        let ratio = start.x / start.y.max(1.0);
        match self {
            Handle::Right => Vec2::new((start.x + delta.x).min(max_width).max(min), start.y),
            Handle::Bottom => Vec2::new(start.x, (start.y + delta.y).max(min)),
            Handle::Corner => {
                // Le plus grand des deux déplacements, ramené à la largeur.
                let by_height = delta.y * ratio;
                let dx = if delta.x.abs() >= by_height.abs() {
                    delta.x
                } else {
                    by_height
                };
                let width = (start.x + dx).min(max_width).max(min.max(min * ratio));
                Vec2::new(width, width / ratio)
            }
        }
    }
}

/// Cadre d'une image sélectionnée (le curseur est dessus) et ses poignées
/// (`handles` : faux en lecture seule).
pub fn image_selection(painter: &Painter, rect: Rect, handles: bool, theme: &DocTheme) {
    painter.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(2.0, theme.cursor),
        StrokeKind::Outside,
    );
    if !handles {
        return;
    }
    for handle in Handle::ALL {
        let r = handle.rect(rect, theme);
        painter.rect_filled(r, CornerRadius::ZERO, theme.cursor);
        painter.rect_stroke(
            r,
            CornerRadius::ZERO,
            Stroke::new(1.0, theme.background),
            StrokeKind::Inside,
        );
    }
}

/// Image qui ne se charge pas : un cadre et la raison.
pub fn missing_image(painter: &Painter, rect: Rect, message: &str, theme: &DocTheme) {
    painter.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, theme.done_text),
        StrokeKind::Inside,
    );
    let font = FontId::proportional(theme.text_size * 0.85);
    let job = LayoutJob::simple(
        format!("Image : {message}"),
        font,
        theme.done_text,
        (rect.width() - theme.text_size).max(MIN_TEXT_WIDTH),
    );
    let galley = painter.ctx().fonts_mut(|f| f.layout_job(job));
    let at = rect.left_top() + Vec2::splat(theme.text_size * 0.5);
    painter
        .with_clip_rect(rect)
        .galley(at, galley, theme.done_text);
}

/// Triangle ▸ (replié) ou ▾ (déplié).
pub fn fold_arrow(painter: &Painter, rect: Rect, folded: bool, color: Color32) {
    let r = rect.shrink(rect.width() * 0.25);
    let points = if folded {
        vec![r.left_top(), pos2(r.right(), r.center().y), r.left_bottom()]
    } else {
        vec![r.left_top(), r.right_top(), pos2(r.center().x, r.bottom())]
    };
    painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
}

/// Case ; `partial` : pas cochée, mais une case qui en dépend l'est (un
/// trait, comme `[-]` dans Org).
pub fn checkbox(
    painter: &Painter,
    rect: Rect,
    (checked, partial): (bool, bool),
    hovered: bool,
    theme: &DocTheme,
) {
    let r = rect.shrink(rect.width() * 0.12);
    painter.rect_stroke(
        r,
        CornerRadius::ZERO,
        Stroke::new(if hovered { 2.0 } else { 1.5 }, theme.checkbox),
        StrokeKind::Inside,
    );
    if checked {
        let m = r.shrink(r.width() * 0.2);
        let stroke = Stroke::new(2.0, theme.done);
        let a = pos2(m.left(), m.center().y);
        let b = pos2(m.left() + m.width() * 0.4, m.bottom());
        painter.line_segment([a, b], stroke);
        painter.line_segment([b, m.right_top()], stroke);
    } else if partial {
        let m = r.shrink(r.width() * 0.25);
        painter.line_segment(
            [pos2(m.left(), m.center().y), pos2(m.right(), m.center().y)],
            Stroke::new(2.0, theme.todo),
        );
    }
}

/// Marque d'un élément de liste qui n'est pas une case : une puce (disque,
/// cercle puis carré selon l'imbrication), son numéro (`3.`) ou le tiret
/// cadratin d'une réplique (`—`), aligné à droite dans sa place devant le
/// texte.
pub enum ListMark {
    Bullet { depth: usize, size: f32 },
    Number(Arc<Galley>),
    Dash(Arc<Galley>),
}

impl ListMark {
    /// `None` pour un bloc qui n'est ni puce ni numéro ; `number` : voir
    /// `Document::item_number`.
    pub fn new(ui: &Ui, kind: Kind, number: Option<usize>, theme: &DocTheme) -> Option<Self> {
        let Kind::Item { depth, marker, .. } = kind else {
            return None;
        };
        let size = marker_size(kind, theme);
        match marker {
            Marker::Check => None,
            Marker::Bullet => Some(ListMark::Bullet { depth, size }),
            Marker::Dialogue => {
                let galley = ui.ctx().fonts_mut(|f| {
                    f.layout_no_wrap("—".to_owned(), font(kind, theme), color(kind, theme))
                });
                Some(ListMark::Dash(galley))
            }
            Marker::Number => {
                let text = format!("{}.", number.unwrap_or(1));
                let galley = ui
                    .ctx()
                    .fonts_mut(|f| f.layout_no_wrap(text, font(kind, theme), color(kind, theme)));
                Some(ListMark::Number(galley))
            }
        }
    }

    /// Place prise devant le texte : celle d'une case, pour que puces,
    /// cases et numéros d'un même niveau alignent leur texte. Un long
    /// numéro (`10.`) déborde à gauche, dans la marge.
    pub fn size(&self, theme: &DocTheme) -> Vec2 {
        match self {
            ListMark::Bullet { size, .. } => Vec2::splat(*size),
            ListMark::Number(galley) | ListMark::Dash(galley) => {
                Vec2::new(marker_size(Kind::Paragraph, theme), galley.size().y)
            }
        }
    }

    pub fn paint(&self, painter: &Painter, rect: Rect, theme: &DocTheme) {
        match self {
            ListMark::Bullet { depth, size } => {
                let center = rect.center();
                let r = size * 0.17;
                let color = theme.checkbox;
                match depth % 3 {
                    0 => {
                        painter.circle_filled(center, r, color);
                    }
                    1 => {
                        painter.circle_stroke(center, r, Stroke::new(1.3, color));
                    }
                    _ => {
                        painter.rect_filled(
                            Rect::from_center_size(center, Vec2::splat(r * 1.7)),
                            CornerRadius::ZERO,
                            color,
                        );
                    }
                }
            }
            ListMark::Number(galley) | ListMark::Dash(galley) => {
                let at = pos2(rect.right() - galley.size().x, rect.top());
                painter.galley(at, galley.clone(), theme.text);
            }
        }
    }
}

/// « À FAIRE » puis la priorité en pastille devant un titre : sa lettre
/// sur le fond de sa couleur (`DocTheme::priorities` : A rouge, B orange,
/// C jaune), comme les badges des étiquettes.
pub struct TaskLabel {
    state: Option<Arc<Galley>>,
    pill: Option<(Arc<Galley>, Color32)>,
    /// Hauteur de la première ligne du titre, où la pastille se centre.
    line: f32,
    /// Écart entre l'état et la pastille.
    gap: f32,
}

/// Marge intérieure d'une pastille de priorité.
const PILL_PADDING: Vec2 = Vec2::new(5.0, 1.0);

impl TaskLabel {
    /// `None` pour un titre sans état ni priorité.
    pub fn new(ui: &egui::Ui, task: Task, kind: Kind, theme: &DocTheme) -> Option<Self> {
        if task.state.is_none() && task.priority.is_none() {
            return None;
        }
        let layout = |text: String, font: FontId, color: Color32| {
            ui.ctx().fonts_mut(|f| f.layout_no_wrap(text, font, color))
        };
        let state = task.state.map(|state| {
            let color = match state {
                TodoState::Todo => theme.todo_keyword,
                TodoState::Done => theme.done_keyword,
            };
            layout(state.label().to_owned(), font(kind, theme), color)
        });
        let pill = task.priority.map(|priority| {
            let pill = theme.pill(priority);
            let font = FontId::proportional(font(kind, theme).size * 0.7);
            (
                layout(priority.letter().to_string(), font, pill.text),
                pill.background,
            )
        });
        let line = ui
            .ctx()
            .fonts_mut(|f| f.row_height(&self::font(kind, theme)));
        Some(Self {
            state,
            pill,
            line,
            gap: theme.text_size * 0.4,
        })
    }

    /// Fond de la pastille : largeur au moins égale à sa hauteur (un
    /// rond pour une lettre).
    fn pill_size(&self) -> Option<Vec2> {
        self.pill.as_ref().map(|(galley, _)| {
            let height = galley.size().y + 2.0 * PILL_PADDING.y;
            Vec2::new((galley.size().x + 2.0 * PILL_PADDING.x).max(height), height)
        })
    }

    fn gap(&self) -> f32 {
        if self.state.is_some() && self.pill.is_some() {
            self.gap
        } else {
            0.0
        }
    }

    pub fn size(&self) -> Vec2 {
        let state = self.state.as_ref().map_or(Vec2::ZERO, |g| g.size());
        let pill = self.pill_size().unwrap_or(Vec2::ZERO);
        Vec2::new(
            state.x + self.gap() + pill.x,
            self.line.max(state.y).max(pill.y),
        )
    }

    /// Dessine l'état puis la pastille dans `rect` (de taille `size`).
    pub fn paint(self, painter: &Painter, rect: Rect) {
        let mut left = rect.left();
        let gap = self.gap();
        let pill_size = self.pill_size();
        if let Some(galley) = self.state {
            left += galley.size().x + gap;
            painter.galley(rect.min, galley, Color32::PLACEHOLDER);
        }
        if let (Some((galley, background)), Some(size)) = (self.pill, pill_size) {
            let center_y = rect.top() + self.line / 2.0;
            let pill = Rect::from_min_size(pos2(left, center_y - size.y / 2.0), size);
            let radius = CornerRadius::same((size.y / 2.0).round() as u8);
            painter.rect_filled(pill, radius, background);
            let at = pill.center() - galley.size() / 2.0;
            painter.galley(at, galley, Color32::PLACEHOLDER);
        }
    }
}

/// Ligne des dates d'un titre, sous lui : `PRÉVU mar. 8 déc. 2026 (dans
/// 1 j)   ÉCHÉANCE ven. 11 déc. 2026 (dans 4 j)`. Une échéance proche ou
/// dépassée (`Block::deadline_due`) est en couleur d'alerte ; tout est
/// éteint sur une tâche FAITE.
pub fn planning_job(block: &Block, today: Date, theme: &DocTheme) -> Option<LayoutJob> {
    let Planning {
        scheduled,
        deadline,
        closed,
    } = block.planning;
    if block.planning.is_empty() {
        return None;
    }
    let done = block.task.state == Some(TodoState::Done);
    let size = theme.text_size * 0.85;
    let format = |color: Color32| TextFormat::simple(FontId::proportional(size), color);
    let dim = |color: Color32| if done { theme.done_text } else { color };
    let mut job = LayoutJob::default();
    let mut part = |label: &str, time: Timestamp, note: Option<(String, Color32)>| {
        let gap = if job.is_empty() { 0.0 } else { size * 1.6 };
        job.append(label, gap, format(theme.directive));
        job.append(&time.display(), size * 0.4, format(dim(theme.priority)));
        if let Some((note, color)) = note {
            job.append(&format!("({note})"), size * 0.4, format(dim(color)));
        }
    };
    if let Some(time) = scheduled {
        let days = time.days_from(today);
        let note = (!done).then(|| match days {
            d if d < 0 => (format!("depuis {} j", -d), theme.priority),
            d => (date::relative(d), theme.directive),
        });
        part("PRÉVU", time, note);
    }
    if let Some(time) = deadline {
        let note = block.deadline_due(today).map(|days| match days {
            d if d < 0 => (format!("en retard de {} j", -d), theme.todo_keyword),
            0 => (date::relative(0), theme.todo_keyword),
            d => (date::relative(d), theme.priority),
        });
        part("ÉCHÉANCE", time, note);
    }
    if let Some(time) = closed {
        part("FAIT LE", time, None);
    }
    job.wrap.max_width = f32::INFINITY;
    Some(job)
}

/// `[2/5]` (ou `[40%]`) après un titre dont la section contient des tâches,
/// ou une case dont dépendent d'autres cases.
pub fn progress_job(
    progress: Progress,
    percent: bool,
    kind: Kind,
    theme: &DocTheme,
) -> Option<LayoutJob> {
    if progress.total == 0 {
        return None;
    }
    let color = if progress.is_complete() {
        theme.done
    } else {
        theme.todo
    };
    let size = font(kind, theme).size * 0.75;
    Some(LayoutJob::simple_singleline(
        if percent {
            format!("[{}%]", progress.percent())
        } else {
            format!("[{}/{}]", progress.done, progress.total)
        },
        FontId::proportional(size),
        color,
    ))
}

/// Étiquettes d'un titre, en badges avant son avancement (qui reste au
/// bord droit) : les siennes
/// pleines (fond `tag`, texte du fond du document), les héritées (`inherited`)
/// d'abord, cerclées et plus éteintes (`inherited_tag`).
pub struct Badges {
    /// Mise en page de chaque étiquette, et si elle est héritée.
    tags: Vec<(Arc<Galley>, bool)>,
    /// Hauteur de la première ligne du bloc, où les badges se centrent.
    line: f32,
}

/// Marge intérieure d'un badge, écart entre deux badges.
const BADGE_PADDING: Vec2 = Vec2::new(6.0, 1.0);
const BADGE_GAP: f32 = 4.0;

impl Badges {
    pub fn new(
        ui: &egui::Ui,
        inherited: &[String],
        own: &[String],
        kind: Kind,
        theme: &DocTheme,
    ) -> Self {
        let font = FontId::proportional(font(kind, theme).size * 0.7);
        let tags = inherited
            .iter()
            .map(|t| (t, true))
            .chain(own.iter().map(|t| (t, false)))
            .map(|(tag, inherited)| {
                let color = if inherited {
                    theme.inherited_tag
                } else {
                    theme.background
                };
                let galley = ui
                    .ctx()
                    .fonts_mut(|f| f.layout_no_wrap(tag.clone(), font.clone(), color));
                (galley, inherited)
            })
            .collect();
        let line = ui
            .ctx()
            .fonts_mut(|f| f.row_height(&self::font(kind, theme)));
        Self { tags, line }
    }

    /// Largeur de tous les badges, espacement d'egui devant compris (0
    /// sans étiquette).
    pub fn width(&self, ui: &egui::Ui) -> f32 {
        if self.tags.is_empty() {
            return 0.0;
        }
        ui.spacing().item_spacing.x + self.inner_width()
    }

    fn inner_width(&self) -> f32 {
        self.tags
            .iter()
            .map(|(g, _)| g.size().x + 2.0 * BADGE_PADDING.x + BADGE_GAP)
            .sum::<f32>()
            - BADGE_GAP
    }

    /// Place les badges à la suite, d'un seul tenant, dans une rangée
    /// horizontale.
    pub fn show(self, ui: &mut egui::Ui, theme: &DocTheme) {
        if self.tags.is_empty() {
            return;
        }
        let height = self
            .tags
            .iter()
            .map(|(g, _)| g.size().y)
            .fold(0.0, f32::max)
            + 2.0 * BADGE_PADDING.y;
        let (rect, _) = ui.allocate_exact_size(
            Vec2::new(self.inner_width(), self.line.max(height)),
            egui::Sense::hover(),
        );
        let painter = ui.painter();
        let mut left = rect.left();
        for (galley, inherited) in self.tags {
            let size = Vec2::new(galley.size().x + 2.0 * BADGE_PADDING.x, height);
            let badge = Rect::from_min_size(pos2(left, rect.center().y - height / 2.0), size);
            left += size.x + BADGE_GAP;
            let radius = CornerRadius::same((height / 2.0).round() as u8);
            if inherited {
                painter.rect_stroke(
                    badge,
                    radius,
                    Stroke::new(1.0, theme.inherited_tag),
                    StrokeKind::Inside,
                );
            } else {
                painter.rect_filled(badge, radius, theme.tag);
            }
            painter.galley(badge.min + BADGE_PADDING, galley, theme.text);
        }
    }
}

/// Clignotement du curseur (durées de `visuals.text_cursor`) : allumé dès
/// qu'il bouge ou que le texte change, puis éteint et rallumé tour à tour.
fn blink_on(
    ui: &egui::Ui,
    output: &egui::text_edit::TextEditOutput,
    range: egui::text::CCursorRange,
) -> bool {
    let style = &ui.visuals().text_cursor;
    if !style.blink {
        return true;
    }
    let now = ui.input(|i| i.time);
    let id = output.response.id.with("cracotte-clignotement");
    let key = (range.primary.index.0, range.secondary.index.0);
    let (last_key, since) = ui
        .data(|d| d.get_temp::<((usize, usize), f64)>(id))
        .unwrap_or((key, now));
    let since = if last_key != key || output.response.changed() {
        now
    } else {
        since
    };
    ui.data_mut(|d| d.insert_temp(id, (key, since)));
    let (on, off) = (style.on_duration, style.off_duration);
    let phase = ((now - since) % f64::from(on + off)) as f32;
    // Redessiner au prochain changement d'état.
    let lit = phase < on;
    let next = if lit { on - phase } else { on + off - phase };
    ui.ctx().request_repaint_after_secs(next);
    lit
}

/// Curseur plein, comme sur les vieux terminaux et dans Emacs : un pavé de
/// la couleur du curseur sur le caractère, redessiné dans la couleur du fond
/// (vidéo inverse), qui clignote. egui ne dessine qu'une barre : elle est rendue
/// invisible et le pavé est peint sous le texte, à une place réservée avant
/// le champ.
pub struct BlockCursor {
    shape: egui::layers::ShapeIdx,
    /// Passages en gras (caractères) et décalage de leur repasse : le
    /// caractère recouvert y est redessiné deux fois.
    bold: Vec<(usize, usize)>,
    offset: Vec2,
}

impl BlockCursor {
    /// À appeler juste avant d'ajouter le champ de saisie.
    pub fn before(ui: &mut egui::Ui) -> Self {
        ui.visuals_mut().text_cursor.stroke.color = Color32::TRANSPARENT;
        Self {
            shape: ui.painter().add(Shape::Noop),
            bold: Vec::new(),
            offset: Vec2::ZERO,
        }
    }

    /// Le texte du champ a du gras (`marks`), repassé (`bold_galley`).
    pub fn with_bold(mut self, marks: &[Mark], theme: &DocTheme) -> Self {
        self.bold = bold_ranges(marks);
        self.offset = bold_offset(theme);
        self
    }

    /// Peint le pavé si le champ a le clavier. `cursor` : couleur du pavé ;
    /// `under` : couleur du caractère qu'il recouvre (le fond, en général).
    pub fn paint(
        self,
        ui: &egui::Ui,
        output: &egui::text_edit::TextEditOutput,
        cursor: Color32,
        under: Color32,
    ) {
        if !output.response.has_focus() {
            return;
        }
        let Some(range) = output.cursor_range else {
            return;
        };
        if !blink_on(ui, output, range) {
            return;
        }
        let galley = &output.galley;
        let index = range.primary.index.0;
        let here = galley.pos_from_cursor(range.primary);
        let text = galley.text();
        // Une tabulation sépare deux cellules d'un tableau : le pavé ne
        // s'étend pas jusqu'à la cellule suivante.
        let under_cursor = text
            .char_indices()
            .nth(index)
            .filter(|(_, c)| *c != '\n' && *c != '\t');
        // Largeur du caractère recouvert ; en fin de ligne, une demi-hauteur.
        let next = galley.pos_from_cursor(CCursor::new(index + 1));
        let width = match under_cursor {
            Some(_) if next.min.y == here.min.y && next.min.x > here.min.x => {
                next.min.x - here.min.x
            }
            _ => (here.height() * 0.5).round(),
        };
        let rect = Rect::from_min_size(
            output.galley_pos + here.min.to_vec2(),
            egui::vec2(width, here.height()),
        );
        ui.painter()
            .set(self.shape, Shape::rect_filled(rect, 0.0, cursor));
        // Le caractère, redessiné par-dessus dans la couleur `under`.
        if let Some((byte, c)) = under_cursor {
            let section = galley
                .job
                .sections
                .iter()
                .find(|s| (s.byte_range.start.0..s.byte_range.end.0).contains(&byte));
            if let Some(section) = section {
                let mut format = section.format.clone();
                format.color = under;
                format.background = Color32::TRANSPARENT;
                let job = LayoutJob::single_section(c.to_string(), format);
                let glyph = ui.ctx().fonts_mut(|f| f.layout_job(job));
                if self.bold.iter().any(|&(a, b)| a <= index && index < b) {
                    ui.painter()
                        .galley(rect.min + self.offset, glyph.clone(), under);
                }
                ui.painter().galley(rect.min, glyph, under);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_block_keeps_the_height_of_a_line() {
        // Sans hauteur, le curseur d'un bloc vide serait invisible.
        let theme = DocTheme::paper();
        let ctx = egui::Context::default();
        let item = |marker| Kind::Item {
            marker,
            checked: false,
            depth: 0,
        };
        let kinds = [
            Kind::Paragraph,
            Kind::Heading(1),
            Kind::Heading(3),
            item(Marker::Check),
            item(Marker::Bullet),
            item(Marker::Number),
            item(Marker::Dialogue),
            Kind::Quote,
            Kind::Callout(Callout::Info),
        ];
        let mut output = ctx.run_pass(Default::default(), |ctx| {
            for kind in kinds {
                let job = job("", kind, Task::default(), (&[], &[], &[]), &theme, 400.0);
                let galley = ctx.fonts_mut(|f| f.layout_job(job));
                let here = galley.pos_from_cursor(CCursor::new(0));
                assert!(here.height() > 0.0, "{kind:?}");
            }
            let code = code_job("", "rust", &theme, 400.0);
            let galley = ctx.fonts_mut(|f| f.layout_job(code));
            assert!(galley.pos_from_cursor(CCursor::new(0)).height() > 0.0);
        });
        output.textures_delta.clear();
    }

    #[test]
    fn a_block_lines_up_with_the_text_of_its_heading() {
        let theme = DocTheme::paper();
        let gap = ITEM_SPACING.x;
        let text_of = |level| planning_indent(Kind::Heading(level), gap, &theme);
        // Un sous-titre commence sous le texte de son titre…
        assert_eq!(indent(Kind::Heading(1), None, gap, &theme), 0.0);
        assert_eq!(indent(Kind::Heading(2), None, gap, &theme), text_of(1));
        assert_eq!(indent(Kind::Heading(3), None, gap, &theme), text_of(2));
        // … et tout bloc d'une section aussi, avant comme sous un titre.
        assert_eq!(indent(Kind::Paragraph, None, gap, &theme), 0.0);
        assert_eq!(indent(Kind::Paragraph, Some(3), gap, &theme), text_of(3));
        let item = Kind::Item {
            marker: Marker::Check,
            checked: false,
            depth: 0,
        };
        assert!(indent(item, Some(2), gap, &theme) > text_of(2));
        assert!(indent(item, Some(2), gap, &theme) < text_of(3));
    }

    #[test]
    fn everything_follows_the_text_size() {
        let normal = DocTheme::paper();
        let small = DocTheme {
            text_size: normal.text_size / 2.0,
            ..normal.clone()
        };
        assert_eq!(normal.text_size, TEXT_SIZE);
        for kind in [Kind::Heading(1), Kind::Heading(3), Kind::Paragraph] {
            assert_eq!(font(kind, &small).size * 2.0, font(kind, &normal).size);
            assert_eq!(marker_size(kind, &small) * 2.0, marker_size(kind, &normal));
        }
        let item = Kind::Item {
            marker: Marker::Check,
            checked: false,
            depth: 2,
        };
        for section in [None, Some(1), Some(3)] {
            assert_eq!(
                indent(item, section, 3.0, &small) * 2.0,
                indent(item, section, 6.0, &normal)
            );
        }
        assert_eq!(title_font(&small).size * 2.0, title_font(&normal).size);
        assert_eq!(
            space_before(Kind::Heading(1), Some(Kind::Paragraph), &small) * 2.0,
            space_before(Kind::Heading(1), Some(Kind::Paragraph), &normal)
        );
    }
}
