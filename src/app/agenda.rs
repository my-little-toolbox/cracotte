//! Agenda dans le buffer du bas, comme `C-c a` dans Org : les jours de la
//! semaine (ou un seul) avec leurs rendez-vous, dates prévues et échéances,
//! la liste des tâches à faire, les titres qui portent des étiquettes, une
//! recherche de mots, et la liste des fichiers de l'agenda. Le calcul est
//! dans la bibliothèque (`cracotte::agenda`) ; ici, les documents d'où il
//! part et l'affichage.
//!
//! Ses documents : ceux qui sont ouverts (tels qu'à l'écran, même non
//! enregistrés), puis les fichiers de l'agenda (`agenda=` des préférences)
//! qui ne le sont pas, lus sur le disque. Une ligne mène à son entrée :
//! clic, ou ↑ ↓ puis Entrée.

use std::path::{Path, PathBuf};

use cracotte::Document;
use cracotte::agenda::{self, Found, TagMatch, When};
use cracotte::date::{Date, Time};
use cracotte::document::{BlockId, Kind, Priority, TodoState};
use cracotte::style;
use cracotte::theme::DocTheme;
use eframe::egui::text::LayoutJob;
use eframe::egui::{Color32, FontId, Galley, Label, Sense, Stroke, TextFormat, Ui, pos2, vec2};

use super::buffers::{Buffer, BufferId};
use super::files;

/// Période de l'agenda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Span {
    Day,
    Week,
}

impl Span {
    fn days(self) -> i64 {
        match self {
            Span::Day => 1,
            Span::Week => 7,
        }
    }

    /// Premier jour de la période qui contient `date`.
    pub fn start(self, date: Date) -> Date {
        match self {
            Span::Day => date,
            Span::Week => date.monday(),
        }
    }
}

/// Ce que montre l'agenda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    /// Les jours à partir de `start`.
    Days { start: Date, span: Span },
    /// Titres À FAIRE (Ctrl+R t).
    Todo,
    /// Titres qui répondent à une recherche par étiquettes (Ctrl+R g).
    Tags { input: String, wanted: TagMatch },
    /// Titres dont l'entrée contient ces mots (Ctrl+R r).
    Search(String),
    /// Fichiers de l'agenda (Ctrl+R l).
    Files,
    /// Ce qui fait l'objet d'un rappel aujourd'hui (Ctrl+R p, et au
    /// démarrage).
    Reminders,
    /// Calendrier du mois de `cursor`, le jour choisi (Ctrl+R m).
    Month { cursor: Date },
}

/// Premier jour de la grille du mois de `date` (le lundi de la semaine du
/// 1er) et nombre de cases (semaines entières jusqu'au dernier jour).
pub fn month_grid(date: Date) -> (Date, usize) {
    let first = Date { day: 1, ..date };
    let last = first.add_months(1).add_days(-1);
    let start = first.monday();
    let weeks = (last.days() - start.days()) / 7 + 1;
    (start, weeks as usize * 7)
}

/// Document d'où vient une ligne.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    Buffer(BufferId),
    File(PathBuf),
}

/// Où mène une ligne : le document, et le bloc (par son identifiant dans un
/// document ouvert, par son rang dans un fichier qui ne l'est pas).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub origin: Origin,
    pub spot: Spot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    Id(BlockId),
    Index(usize),
    /// Le début du document (liste des fichiers).
    Start,
}

pub struct AgendaPane {
    pub view: View,
    /// Ligne choisie, parmi celles qui mènent quelque part.
    pub selected: usize,
    pub files: AgendaFiles,
    /// Où mène chaque ligne qui se choisit, à la dernière image.
    targets: Vec<Target>,
}

/// Fichiers de l'agenda qui ne sont pas ouverts, lus sur le disque (ou
/// l'erreur de lecture).
#[derive(Default)]
pub struct AgendaFiles {
    disk: Vec<(PathBuf, Result<Document, String>)>,
}

/// Un document de l'agenda.
pub struct Source<'a> {
    pub origin: Origin,
    /// Catégorie, comme dans Org : le nom du fichier sans `.crac`.
    pub category: String,
    pub doc: &'a Document,
}

impl AgendaPane {
    pub fn new(view: View) -> Self {
        Self {
            view,
            selected: 0,
            files: AgendaFiles::default(),
            targets: Vec::new(),
        }
    }
}

impl AgendaFiles {
    /// Les fichiers seront relus (commande de l'agenda : ils ont pu changer).
    pub fn reload(&mut self) {
        self.disk.clear();
    }

    /// Lit les fichiers de l'agenda qui ne sont pas ouverts ; oublie ceux
    /// qui le sont devenus ou n'en font plus partie.
    pub fn sync(&mut self, files: &[PathBuf], buffers: &[Buffer]) {
        self.disk
            .retain(|(path, _)| files.contains(path) && !is_open(buffers, path));
        for path in files {
            if !is_open(buffers, path) && !self.disk.iter().any(|(p, _)| p == path) {
                let doc = files::read(path)
                    .map(|text| cracotte::parse(&text))
                    .map_err(|e| e.to_string());
                self.disk.push((path.clone(), doc));
            }
        }
    }

    /// Fichiers de l'agenda illisibles (ou disparus).
    pub fn unreadable(&self) -> impl Iterator<Item = (&Path, &str)> {
        self.disk
            .iter()
            .filter_map(|(p, d)| d.as_ref().err().map(|e| (p.as_path(), e.as_str())))
    }

    /// Les documents : ouverts, puis fichiers de l'agenda lus sur le disque.
    pub fn sources<'a>(&'a self, buffers: &'a [Buffer]) -> Vec<Source<'a>> {
        let open = buffers.iter().map(|b| Source {
            origin: Origin::Buffer(b.id),
            category: category(b.path.as_deref()),
            doc: &b.doc,
        });
        let disk = self.disk.iter().filter_map(|(path, doc)| {
            Some(Source {
                origin: Origin::File(path.clone()),
                category: category(Some(path)),
                doc: doc.as_ref().ok()?,
            })
        });
        open.chain(disk).collect()
    }
}

impl AgendaPane {
    /// ↑ ↓ : ligne précédente ou suivante ; dans le calendrier, semaine.
    pub fn move_by(&mut self, delta: i32) {
        if let View::Month { cursor } = &mut self.view {
            *cursor = cursor.add_days(7 * i64::from(delta));
            return;
        }
        let last = self.targets.len().saturating_sub(1) as i64;
        self.selected = (self.selected as i64 + i64::from(delta)).clamp(0, last) as usize;
    }

    /// ← → dans le calendrier : jour précédent ou suivant.
    pub fn move_day(&mut self, delta: i32) {
        if let View::Month { cursor } = &mut self.view {
            *cursor = cursor.add_days(i64::from(delta));
        }
    }

    /// Clic sur la ligne (ou, dans le calendrier, la case) n° `index`.
    pub fn pick(&mut self, index: usize) {
        match &mut self.view {
            View::Month { cursor } => *cursor = month_grid(*cursor).0.add_days(index as i64),
            _ => self.selected = index,
        }
    }

    /// Entrée dans le calendrier : la vue du jour choisi. Faux ailleurs.
    pub fn open_day(&mut self) -> bool {
        let View::Month { cursor } = self.view else {
            return false;
        };
        self.view = View::Days {
            start: cursor,
            span: Span::Day,
        };
        self.selected = 0;
        true
    }

    pub fn target(&self) -> Option<Target> {
        self.targets.get(self.selected).cloned()
    }

    /// Période suivante (`n` > 0) ou précédente ; faux hors des jours.
    pub fn shift(&mut self, n: i64) -> bool {
        if let View::Month { cursor } = &mut self.view {
            *cursor = cursor.add_months(n);
            return true;
        }
        let View::Days { start, span } = &mut self.view else {
            return false;
        };
        *start = start.add_days(n * span.days());
        self.selected = 0;
        true
    }

    /// Nom dans la ligne de mode.
    pub fn name(&self) -> &'static str {
        match self.view {
            View::Days { .. } => "*Agenda*",
            View::Todo => "*Tâches*",
            View::Tags { .. } => "*Étiquettes*",
            View::Search(_) => "*Recherche*",
            View::Files => "*Fichiers agenda*",
            View::Reminders => "*Rappels*",
            View::Month { .. } => "*Calendrier*",
        }
    }

    /// Mode, dans la ligne de mode : `Agenda semaine 50`.
    pub fn mode(&self) -> String {
        match &self.view {
            View::Days {
                start,
                span: Span::Week,
            } => format!("Agenda semaine {}", start.iso_week()),
            View::Days { .. } => "Agenda jour".to_owned(),
            View::Todo => "Agenda tâches".to_owned(),
            View::Tags { .. } => "Agenda étiquettes".to_owned(),
            View::Search(_) => "Agenda recherche".to_owned(),
            View::Files => "Agenda fichiers".to_owned(),
            View::Reminders => "Agenda rappels".to_owned(),
            View::Month { cursor } => format!("Agenda {}", month_title(*cursor)),
        }
    }
}

/// `décembre 2026`.
fn month_title(date: Date) -> String {
    let long = Date { day: 1, ..date }.long_display();
    // `mardi 1 décembre 2026` → `décembre 2026`.
    long.splitn(3, ' ').nth(2).unwrap_or_default().to_owned()
}

fn is_open(buffers: &[Buffer], path: &Path) -> bool {
    buffers.iter().any(|b| b.path.as_deref() == Some(path))
}

fn category(path: Option<&Path>) -> String {
    path.and_then(Path::file_stem).map_or_else(
        || "sans nom".to_owned(),
        |s| s.to_string_lossy().into_owned(),
    )
}

/// Une ligne de l'agenda.
enum Line {
    /// Titre de la vue.
    Title(String),
    /// En-tête d'un jour ; vrai : aujourd'hui.
    Day(Date, bool),
    Row(Row),
    /// L'heure qu'il est, parmi les rendez-vous d'aujourd'hui.
    Now(Time),
    /// Texte éteint (« Rien. », explications).
    Note(String),
}

/// Couleur de la deuxième colonne.
#[derive(Clone, Copy)]
enum Tone {
    /// Échéance du jour ou dépassée.
    Alert,
    /// Échéance qui approche, date prévue reportée.
    Warn,
    Plan,
    Stamp,
    Plain,
}

struct Row {
    category: String,
    time: String,
    label: (String, Tone),
    state: Option<TodoState>,
    priority: Option<Priority>,
    title: String,
    tags: Vec<String>,
    target: Target,
}

impl Row {
    /// Ligne du titre (ou du bloc) `index` de `source`.
    fn new(source: &Source, index: usize, time: String, label: (String, Tone)) -> Self {
        let block = &source.doc.blocks[index];
        let heading = matches!(block.kind, Kind::Heading(_));
        let spot = match source.origin {
            Origin::Buffer(_) => Spot::Id(block.id),
            Origin::File(_) => Spot::Index(index),
        };
        let mut title: String = block.text.lines().next().unwrap_or_default().to_owned();
        if title.chars().count() > 80 {
            title = title.chars().take(79).chain(['…']).collect();
        }
        Self {
            category: source.category.clone(),
            time,
            label,
            state: block.task.state.filter(|_| heading),
            priority: block.task.priority.filter(|_| heading),
            title,
            tags: if heading {
                source.doc.tags(index)
            } else {
                Vec::new()
            },
            target: Target {
                origin: source.origin.clone(),
                spot,
            },
        }
    }
}

/// `09:30–10:00`.
fn time_text(time: Option<Time>, end: Option<Time>) -> String {
    match (time, end) {
        (Some(t), Some(e)) => format!("{t}–{e}"),
        (Some(t), None) => t.to_string(),
        _ => String::new(),
    }
}

/// Texte et couleur de ce qui place l'entrée dans le jour.
fn when_label(when: When) -> (String, Tone) {
    match when {
        When::Appointment { of: 1, .. } => (String::new(), Tone::Stamp),
        When::Appointment { day, of } => (format!("({day}/{of})"), Tone::Stamp),
        When::Scheduled { late: 0 } => ("Prévu :".to_owned(), Tone::Plan),
        When::Scheduled { late } => (format!("Prévu depuis {late} j :"), Tone::Warn),
        When::Deadline { days: 0 } => ("Échéance :".to_owned(), Tone::Alert),
        When::Deadline { days } if days < 0 => (format!("En retard de {} j :", -days), Tone::Alert),
        When::Deadline { days } => (format!("Échéance dans {days} j :"), Tone::Warn),
    }
}

/// Lignes des entrées d'un jour ; `now` : aujourd'hui, la ligne «
/// maintenant » se place parmi elles.
fn entry_rows<'a>(
    lines: &mut Vec<Line>,
    sources: &[Source],
    entries: impl Iterator<Item = &'a agenda::Entry>,
    now: Option<Time>,
) {
    let mut now_shown = now.is_none();
    for entry in entries {
        if let Some(now) = now
            && !now_shown
            && entry.time.is_none_or(|t| t >= now)
        {
            lines.push(Line::Now(now));
            now_shown = true;
        }
        let index = match entry.when {
            When::Appointment { .. } => entry.heading.unwrap_or(entry.block),
            _ => entry.block,
        };
        lines.push(Line::Row(Row::new(
            &sources[entry.source],
            index,
            time_text(entry.time, entry.end_time),
            when_label(entry.when),
        )));
    }
    if let Some(now) = now.filter(|_| !now_shown) {
        lines.push(Line::Now(now));
    }
}

fn found_rows(sources: &[Source], found: Vec<Found>) -> Vec<Line> {
    found
        .into_iter()
        .map(|f| {
            Line::Row(Row::new(
                &sources[f.source],
                f.block,
                String::new(),
                (String::new(), Tone::Plain),
            ))
        })
        .collect()
}

fn titres(n: usize) -> String {
    match n {
        0 => "aucun titre".to_owned(),
        1 => "1 titre".to_owned(),
        n => format!("{n} titres"),
    }
}

impl AgendaPane {
    /// Les lignes de la vue, pour `today` à l'heure `now`.
    fn lines(&self, buffers: &[Buffer], files: &[PathBuf], today: Date, now: Time) -> Vec<Line> {
        let sources = self.files.sources(buffers);
        let docs: Vec<&Document> = sources.iter().map(|s| s.doc).collect();
        let mut lines = Vec::new();
        match &self.view {
            View::Days { start, span } => {
                let count = span.days() as usize;
                let last = start.add_days(count as i64 - 1);
                lines.push(Line::Title(match span {
                    Span::Week => format!(
                        "Semaine {} — du {} au {}",
                        start.iso_week(),
                        start.display(),
                        last.display()
                    ),
                    Span::Day => "Agenda du jour".to_owned(),
                }));
                for day in agenda::days(&docs, *start, count, today) {
                    let is_today = day.date == today;
                    lines.push(Line::Day(day.date, is_today));
                    if day.entries.is_empty() && !is_today && *span == Span::Day {
                        lines.push(Line::Note("Rien ce jour-là.".to_owned()));
                    }
                    let now = is_today.then_some(now);
                    entry_rows(&mut lines, &sources, day.entries.iter(), now);
                }
            }
            View::Reminders => {
                let day = agenda::days(&docs, today, 1, today).remove(0);
                lines.push(Line::Title(format!("Rappels — {}", today.long_display())));
                let recall: Vec<_> = day.to_recall(now).collect();
                if recall.is_empty() {
                    lines.push(Line::Note("Rien à rappeler aujourd'hui.".to_owned()));
                } else {
                    entry_rows(&mut lines, &sources, recall.into_iter(), Some(now));
                }
            }
            View::Todo => {
                let found = agenda::todos(&docs);
                lines.push(Line::Title(format!(
                    "Tâches à faire — {}",
                    titres(found.len())
                )));
                lines.extend(found_rows(&sources, found));
            }
            View::Tags { input, wanted } => {
                let found = agenda::tagged(&docs, wanted);
                lines.push(Line::Title(format!(
                    "Étiquettes « {} » — {}",
                    input.trim(),
                    titres(found.len())
                )));
                lines.push(Line::Note(wanted.describe()));
                lines.extend(found_rows(&sources, found));
            }
            View::Search(words) => {
                let found = agenda::search(&docs, words);
                lines.push(Line::Title(format!(
                    "Recherche « {} » — {}",
                    words.trim(),
                    titres(found.len())
                )));
                lines.extend(found_rows(&sources, found));
            }
            // Dessiné en grille par `month`.
            View::Month { .. } => {}
            View::Files => {
                lines.push(Line::Title("Fichiers de l'agenda".to_owned()));
                lines.push(Line::Note(
                    "Les documents ouverts en font aussi partie. Ctrl+R + ajoute le document courant, Ctrl+R - le retire.".to_owned(),
                ));
                for path in files {
                    let (note, tone) = if is_open(buffers, path) {
                        ("ouvert", Tone::Plan)
                    } else if self.files.unreadable().any(|(p, _)| p == path) {
                        ("illisible", Tone::Alert)
                    } else {
                        ("", Tone::Plain)
                    };
                    lines.push(Line::Row(Row {
                        category: category(Some(path)),
                        time: String::new(),
                        label: (note.to_owned(), tone),
                        state: None,
                        priority: None,
                        title: path.display().to_string(),
                        tags: Vec::new(),
                        target: Target {
                            origin: Origin::File(path.clone()),
                            spot: Spot::Start,
                        },
                    }));
                }
            }
        }
        if !lines.iter().any(|l| matches!(l, Line::Row(_)))
            && !matches!(self.view, View::Days { .. } | View::Reminders)
        {
            lines.push(Line::Note(match self.view {
                View::Files => {
                    "Aucun fichier : l'agenda ne montre que les documents ouverts.".to_owned()
                }
                _ => "Rien.".to_owned(),
            }));
        }
        lines
    }
}

/// Dessine l'agenda ; renvoie la ligne cliquée (rang parmi celles qui se
/// choisissent). `follow` : faire défiler jusqu'à la ligne choisie.
pub fn show(
    ui: &mut Ui,
    pane: &mut AgendaPane,
    buffers: &[Buffer],
    files: &[PathBuf],
    follow: bool,
    theme: &DocTheme,
) -> Option<usize> {
    let (today, now) = cracotte::date::now();
    if let View::Month { cursor } = pane.view {
        pane.targets.clear();
        return month(ui, pane, cursor, buffers, today, follow, theme);
    }
    let lines = pane.lines(buffers, files, today, now);
    pane.targets = lines
        .iter()
        .filter_map(|l| match l {
            Line::Row(row) => Some(row.target.clone()),
            _ => None,
        })
        .collect();
    pane.selected = pane.selected.min(pane.targets.len().saturating_sub(1));

    let font = FontId::proportional(style::TEXT_SIZE);
    let small = FontId::proportional(style::TEXT_SIZE * 0.85);
    let layout = |ui: &Ui, text: &str, font: &FontId, color: Color32| -> std::sync::Arc<Galley> {
        ui.ctx()
            .fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font.clone(), color))
    };
    let tone = |tone: Tone| match tone {
        Tone::Alert => theme.todo_keyword,
        Tone::Warn => theme.todo,
        Tone::Plan => theme.level(1),
        Tone::Stamp => style::stamp_color(true, theme),
        Tone::Plain => theme.done_text,
    };
    // Largeur des trois premières colonnes : la plus large de chacune.
    let mut widths = [0.0f32; 3];
    for line in &lines {
        if let Line::Row(row) = line {
            for (i, (text, f)) in [
                (&row.category, &small),
                (&row.time, &font),
                (&row.label.0, &font),
            ]
            .into_iter()
            .enumerate()
            {
                if !text.is_empty() {
                    widths[i] = widths[i].max(layout(ui, text, f, theme.text).size().x);
                }
            }
        }
    }
    let gap = style::TEXT_SIZE;
    // Une colonne vide (pas d'heure dans une liste de titres) ne prend pas
    // de place. L'heure garde la sienne : la ligne « maintenant » y va.
    let mut columns = [4.0f32; 4];
    for i in 0..3 {
        let width = if i == 1 && matches!(pane.view, View::Days { .. } | View::Reminders) {
            widths[i].max(layout(ui, "00:00", &font, theme.text).size().x)
        } else {
            widths[i]
        };
        columns[i + 1] = columns[i] + if width > 0.0 { width + gap } else { 0.0 };
    }

    let mut clicked = None;
    let mut row_index = 0;
    for line in &lines {
        match line {
            Line::Title(text) => {
                ui.add(Label::new(LayoutJob::simple_singleline(
                    text.clone(),
                    style::font(Kind::Heading(2)),
                    theme.title,
                )));
                ui.add_space(style::TEXT_SIZE * 0.3);
            }
            Line::Note(text) => {
                ui.add(Label::new(LayoutJob::simple(
                    text.clone(),
                    small.clone(),
                    theme.done_text,
                    ui.available_width(),
                )));
            }
            Line::Day(date, is_today) => {
                ui.add_space(style::TEXT_SIZE * 0.5);
                let mut job = LayoutJob::default();
                let color = if *is_today {
                    theme.title
                } else {
                    theme.level(1)
                };
                job.append(
                    &date.long_display(),
                    0.0,
                    TextFormat::simple(style::font(Kind::Heading(3)), color),
                );
                if *is_today {
                    job.append(
                        "aujourd'hui",
                        style::TEXT_SIZE,
                        TextFormat::simple(small.clone(), theme.todo),
                    );
                }
                ui.add(Label::new(job));
            }
            Line::Now(time) => {
                let galley = layout(ui, &time.to_string(), &font, theme.link);
                let (rect, _) = ui.allocate_exact_size(
                    vec2(ui.available_width(), galley.size().y + 2.0),
                    Sense::hover(),
                );
                let y = rect.center().y;
                ui.painter().galley(
                    pos2(rect.left() + columns[1], rect.top()),
                    galley,
                    theme.link,
                );
                let label = layout(ui, "maintenant", &small, theme.link);
                let label_x = rect.left() + columns[2];
                let right = label_x + label.size().x + gap * 0.5;
                ui.painter()
                    .galley(pos2(label_x, y - label.size().y / 2.0), label, theme.link);
                ui.painter().hline(
                    right..=rect.right() - 4.0,
                    y,
                    Stroke::new(1.0, theme.link.gamma_multiply(0.6)),
                );
            }
            Line::Row(row) => {
                let category = layout(ui, &row.category, &small, theme.done_text);
                let time = layout(ui, &row.time, &font, theme.text);
                let label = layout(ui, &row.label.0, &font, tone(row.label.1));
                let rest = rest_job(row, &font, &small, theme);
                let rest = ui.ctx().fonts_mut(|f| f.layout_job(rest));
                let height = rest.size().y.max(time.size().y) + 6.0;
                let (rect, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
                if row_index == pane.selected {
                    ui.painter().rect_filled(rect, 0.0, theme.selection);
                    if follow {
                        ui.scroll_to_rect(rect, None);
                    }
                } else if response.hovered() {
                    ui.painter()
                        .rect_filled(rect, 0.0, theme.selection.gamma_multiply(0.35));
                }
                let top = rect.top() + 3.0;
                let baseline = |g: &Galley| top + (time.size().y - g.size().y).max(0.0) * 0.7;
                let painter = ui.painter();
                painter.galley(
                    pos2(rect.left() + columns[0], baseline(&category)),
                    category,
                    theme.text,
                );
                for (galley, x) in [
                    (time.clone(), columns[1]),
                    (label, columns[2]),
                    (rest, columns[3]),
                ] {
                    painter.galley(pos2(rect.left() + x, top), galley, theme.text);
                }
                if response.clicked() {
                    clicked = Some(row_index);
                }
                row_index += 1;
            }
        }
    }
    clicked
}

/// Calendrier du mois, comme un calendrier de papier : une ligne par
/// semaine, du lundi au dimanche ; chaque case porte le numéro du jour et le
/// nombre d'éléments de l'agenda ce jour-là. Renvoie la case cliquée (rang
/// depuis le début de la grille).
fn month(
    ui: &mut Ui,
    pane: &AgendaPane,
    cursor: Date,
    buffers: &[Buffer],
    today: Date,
    follow: bool,
    theme: &DocTheme,
) -> Option<usize> {
    let (start, cells) = month_grid(cursor);
    let sources = pane.files.sources(buffers);
    let docs: Vec<&Document> = sources.iter().map(|s| s.doc).collect();
    let counts: Vec<usize> = agenda::days(&docs, start, cells, today)
        .iter()
        .map(|d| d.entries.len())
        .collect();

    let mut title = month_title(cursor);
    if let Some(first) = title.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    ui.add(Label::new(LayoutJob::simple_singleline(
        title,
        style::font(Kind::Heading(2)),
        theme.title,
    )));
    ui.add_space(style::TEXT_SIZE * 0.4);

    let small = FontId::proportional(style::TEXT_SIZE * 0.85);
    let width = ui.available_width();
    let cell_w = (width / 7.0).floor();
    let cell_h = (style::TEXT_SIZE * 3.6).round();
    let painter_text = |ui: &Ui, text: &str, font: FontId, color: Color32| {
        ui.ctx()
            .fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font, color))
    };
    // Jours de la semaine.
    let (header, _) =
        ui.allocate_exact_size(vec2(cell_w * 7.0, style::TEXT_SIZE * 1.4), Sense::hover());
    for (i, name) in ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."]
        .iter()
        .enumerate()
    {
        let galley = painter_text(ui, name, small.clone(), theme.done_text);
        let x = header.left() + cell_w * i as f32 + (cell_w - galley.size().x) / 2.0;
        ui.painter()
            .galley(pos2(x, header.top()), galley, theme.done_text);
    }

    let grid = theme.done_text.gamma_multiply(0.5);
    let mut clicked = None;
    for week in 0..cells / 7 {
        let (row, _) = ui.allocate_exact_size(vec2(cell_w * 7.0, cell_h), Sense::hover());
        for weekday in 0..7 {
            let index = week * 7 + weekday;
            let date = start.add_days(index as i64);
            let rect = eframe::egui::Rect::from_min_size(
                pos2(row.left() + cell_w * weekday as f32, row.top()),
                vec2(cell_w, cell_h),
            );
            let response = ui.interact(rect, ui.scope_id().with(("jour", index)), Sense::click());
            let painter = ui.painter();
            if date == cursor {
                painter.rect_filled(rect, 0.0, theme.selection);
                if follow {
                    ui.scroll_to_rect(rect, None);
                }
            } else if response.hovered() {
                painter.rect_filled(rect, 0.0, theme.selection.gamma_multiply(0.35));
            }
            painter.rect_stroke(
                rect,
                0.0,
                Stroke::new(1.0, grid),
                eframe::egui::StrokeKind::Inside,
            );
            if date == today {
                painter.rect_stroke(
                    rect.shrink(1.0),
                    0.0,
                    Stroke::new(2.0, theme.todo),
                    eframe::egui::StrokeKind::Inside,
                );
            }
            let in_month = date.month == cursor.month;
            let number_color = if date == today {
                theme.todo
            } else if in_month {
                theme.text
            } else {
                theme.done_text.gamma_multiply(0.6)
            };
            let number = painter_text(ui, &date.day.to_string(), small.clone(), number_color);
            painter.galley(rect.left_top() + vec2(6.0, 4.0), number, number_color);
            if counts[index] > 0 {
                let color = if in_month {
                    theme.level(1)
                } else {
                    theme.level(1).gamma_multiply(0.5)
                };
                let count = painter_text(
                    ui,
                    &counts[index].to_string(),
                    style::font(Kind::Heading(2)),
                    color,
                );
                let pos = rect.center() - count.size() / 2.0 + vec2(0.0, style::TEXT_SIZE * 0.3);
                painter.galley(pos, count, color);
            }
            if response.clicked() {
                clicked = Some(index);
            }
        }
    }
    ui.add_space(style::TEXT_SIZE * 0.4);
    ui.add(Label::new(LayoutJob::simple(
        "Le nombre d'une case : éléments de l'agenda ce jour-là. Entrée ou un clic ouvre le jour."
            .to_owned(),
        small,
        theme.done_text,
        width,
    )));
    clicked
}

/// État, priorité, titre et étiquettes d'une ligne.
fn rest_job(row: &Row, font: &FontId, small: &FontId, theme: &DocTheme) -> LayoutJob {
    let mut job = LayoutJob::default();
    let done = row.state == Some(TodoState::Done);
    if let Some(state) = row.state {
        let color = if done {
            theme.done_keyword
        } else {
            theme.todo_keyword
        };
        job.append(state.label(), 0.0, TextFormat::simple(font.clone(), color));
        job.append(" ", 0.0, TextFormat::simple(font.clone(), color));
    }
    if let Some(priority) = row.priority {
        job.append(
            &format!("[#{}] ", priority.letter()),
            0.0,
            TextFormat::simple(font.clone(), theme.priority),
        );
    }
    let color = if done { theme.done_text } else { theme.text };
    job.append(&row.title, 0.0, TextFormat::simple(font.clone(), color));
    if !row.tags.is_empty() {
        job.append(
            &format!(":{}:", row.tags.join(":")),
            style::TEXT_SIZE,
            TextFormat::simple(small.clone(), theme.inherited_tag),
        );
    }
    job
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_lead_to_their_entries_and_the_now_line_falls_in_place() {
        let mut buffer = Buffer::new(7, Some("/tmp/notes.crac".into()), Document::default());
        buffer.doc = cracotte::parse(
            "* TODO [#A] Rapport :projet:\nSCHEDULED: <2026-12-07 Mon 09:00>\n* Réunion\n<2026-12-07 Mon 15:00>\n",
        );
        let pane = AgendaPane::new(View::Days {
            start: Date::new(2026, 12, 7).unwrap(),
            span: Span::Day,
        });
        let today = Date::new(2026, 12, 7).unwrap();
        let now = Time::new(12, 0).unwrap();
        let lines = pane.lines(std::slice::from_ref(&buffer), &[], today, now);
        let shown: Vec<String> = lines
            .iter()
            .map(|l| match l {
                Line::Title(t) | Line::Note(t) => t.clone(),
                Line::Day(d, _) => d.long_display(),
                Line::Now(t) => format!("maintenant {t}"),
                Line::Row(r) => format!(
                    "{} {} {} {:?} {}",
                    r.category, r.time, r.label.0, r.tags, r.title
                ),
            })
            .collect();
        assert_eq!(
            shown,
            [
                "Agenda du jour",
                "lundi 7 décembre 2026",
                "notes 09:00 Prévu : [\"projet\"] Rapport",
                "maintenant 12:00",
                // Un rendez-vous dans le texte mène à son titre.
                "notes 15:00  [] Réunion",
            ]
        );
        let Line::Row(row) = &lines[2] else {
            panic!("ligne")
        };
        assert_eq!(row.target.origin, Origin::Buffer(7));
        assert_eq!(row.target.spot, Spot::Id(buffer.doc.blocks[0].id));
    }

    #[test]
    fn the_month_grid_holds_whole_weeks() {
        let date = |d| Date::new(2026, 12, d).unwrap();
        // Décembre 2026 : du lundi 30 novembre au dimanche 3 janvier.
        assert_eq!(month_grid(date(15)), (Date::new(2026, 11, 30).unwrap(), 35));
        // Février 2027 commence un lundi : quatre semaines.
        assert_eq!(
            month_grid(Date::new(2027, 2, 10).unwrap()),
            (Date::new(2027, 2, 1).unwrap(), 28)
        );
        let mut pane = AgendaPane::new(View::Month { cursor: date(7) });
        pane.move_by(1);
        pane.move_day(-1);
        assert_eq!(pane.view, View::Month { cursor: date(13) });
        pane.pick(3);
        assert_eq!(pane.view, View::Month { cursor: date(3) });
        assert!(pane.shift(1));
        assert_eq!(pane.mode(), "Agenda janvier 2027");
        assert!(pane.open_day());
        assert_eq!(
            pane.view,
            View::Days {
                start: Date::new(2027, 1, 3).unwrap(),
                span: Span::Day
            }
        );
        assert!(!pane.open_day());
    }

    #[test]
    fn days_move_by_their_period() {
        let monday = Date::new(2026, 12, 7).unwrap();
        let mut pane = AgendaPane::new(View::Days {
            start: monday,
            span: Span::Week,
        });
        assert!(pane.shift(-1));
        assert_eq!(
            pane.view,
            View::Days {
                start: Date::new(2026, 11, 30).unwrap(),
                span: Span::Week
            }
        );
        assert_eq!(pane.mode(), "Agenda semaine 49");
        assert!(!AgendaPane::new(View::Todo).shift(1));
        assert_eq!(Span::Week.start(Date::new(2026, 12, 10).unwrap()), monday);
    }
}
