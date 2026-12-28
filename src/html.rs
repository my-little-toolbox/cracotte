//! Document → HTML, pour un site statique (`site`) ou une page seule
//! (`export`). Fonctions pures : rien
//! n'est lu ni écrit ici, les cibles des liens et des images passent par
//! `Resolve`, que fournit l'appelant (le site les recopie, les renomme…).
//!
//! Le HTML reste sobre : pas de JavaScript (sauf le `script.js` du site), une feuille de style courte
//! (`stylesheet`) dont les tailles viennent de `style` et les couleurs,
//! facultatives, d'un `DocTheme`. Sans feuille, la page se lit encore.

use std::fmt::Write as _;

use crate::document::{Block, Document, Kind, Marker};
use crate::instruction::Instruction;
use crate::picture::Picture;
use crate::theme::DocTheme;

/// Ce que deviennent les cibles d'un document dans le site.
pub trait Resolve {
    /// `href` d'un lien (`crac://…`, `https://…`…) ; `None` : le texte
    /// reste sans lien.
    fn link(&mut self, target: &str) -> Option<String>;
    /// Image à afficher ; `None` : rien (image introuvable).
    fn image(&mut self, doc: &Document, picture: &Picture) -> Option<Img>;
    /// La cible désigne la page en cours (entrée du menu en évidence).
    fn is_current(&mut self, _target: &str) -> bool {
        false
    }
    /// La cible est un dossier qui contient la page en cours, à
    /// n'importe quelle profondeur (son entrée reste en évidence).
    fn contains_current(&mut self, _target: &str) -> bool {
        false
    }
}

/// Une image placée dans le site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Img {
    pub src: String,
    /// Taille affichée, en pixels CSS.
    pub size: Option<[u32; 2]>,
}

/// Entrée du menu, tirée d'un titre de `menu.crac` : son texte, la cible
/// de son premier lien, ses sous-titres.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavItem {
    pub label: String,
    pub target: Option<String>,
    pub children: Vec<NavItem>,
}

/// Les entrées du menu, écrites comme on les pense :
/// - un titre de niveau 1 est une entrée, la cible de son premier lien (s'il
///   en a) la sienne ;
/// - sous lui, ses titres de niveau 2 et chaque lien de ses paragraphes et
///   cases forment son sous-menu (le texte du lien en est le libellé) ;
/// - un lien avant tout titre est une entrée à lui seul.
///
/// Titres plus profonds et texte sans lien sont ignorés.
pub fn nav_items(menu: &Document) -> Vec<NavItem> {
    let mut items: Vec<NavItem> = Vec::new();
    // Une entrée de niveau 1 est ouverte : ce qui suit va dans son
    // sous-menu.
    let mut open = false;
    for block in &menu.blocks {
        match block.kind {
            Kind::Heading(level) => {
                let item = NavItem {
                    label: block.text.trim().to_owned(),
                    target: block.links.first().map(|l| l.target.clone()),
                    children: Vec::new(),
                };
                match (level, items.last_mut()) {
                    (1, _) => {
                        items.push(item);
                        open = true;
                    }
                    (2, Some(parent)) if open => parent.children.push(item),
                    _ => {}
                }
            }
            kind if kind.is_text() => {
                let chars: Vec<char> = block.text.chars().collect();
                for link in &block.links {
                    let label: String = chars
                        [link.start.min(chars.len())..link.end.min(chars.len())]
                        .iter()
                        .collect();
                    let item = NavItem {
                        label: label.trim().to_owned(),
                        target: Some(link.target.clone()),
                        children: Vec::new(),
                    };
                    match items.last_mut() {
                        Some(parent) if open => parent.children.push(item),
                        _ => items.push(item),
                    }
                }
            }
            _ => {}
        }
    }
    items
}

/// Une ligne de la liste d'un dossier : une page, ou un sous-dossier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListEntry {
    /// Titre de la page (ou du sous-dossier), lien vers elle.
    pub title: String,
    pub href: String,
    /// Sa date, affichée en français à côté du titre.
    pub date: Option<crate::date::Date>,
    /// Date écrite à la main qui ne se lit pas comme une date : affichée
    /// telle quelle.
    pub note: Option<String>,
    /// Sous-dossier (sa page de liste).
    pub folder: bool,
}

/// Liste des pages d'un dossier, sous son chapeau.
pub fn listing(entries: &[ListEntry]) -> String {
    if entries.is_empty() {
        return "<p class=\"listing\">Aucune page.</p>\n".to_owned();
    }
    let mut out = String::from("<ul class=\"listing\">\n");
    for entry in entries {
        let class = if entry.folder {
            " class=\"folder\""
        } else {
            ""
        };
        let _ = write!(
            out,
            "<li{class}><a href=\"{}\">{}</a>",
            attr(&entry.href),
            text(&entry.title)
        );
        if let Some(d) = entry.date {
            let _ = write!(
                out,
                " <time datetime=\"{:04}-{:02}-{:02}\">{}</time>",
                d.year,
                d.month,
                d.day,
                text(&d.display())
            );
        } else if let Some(note) = &entry.note {
            let _ = write!(out, " <span class=\"date\">{}</span>", text(note));
        }
        out.push_str("</li>\n");
    }
    out.push_str("</ul>\n");
    out
}

/// Les éléments d'une page.
pub struct Page<'a> {
    /// `lang` de la page (`fr`).
    pub lang: &'a str,
    /// Titre du site (en-tête), peut être vide.
    pub site_title: &'a str,
    /// Lien vers l'accueil, pour le titre du site.
    pub home: Option<&'a str>,
    /// Titre de la page (`<title>`).
    pub title: &'a str,
    /// Feuille de style.
    pub css: Css<'a>,
    /// Script du site, chemin relatif à la page.
    pub script: Option<&'a str>,
    /// Icônes du site (onglet du navigateur) : chemin relatif à la page et
    /// type MIME.
    pub icons: &'a [(String, &'static str)],
    /// Menu (`nav`), corps (`body`) et pied de page (`body` de `site.crac`).
    pub nav: &'a str,
    pub main: &'a str,
    pub footer: &'a str,
}

/// Feuille de style d'une page.
#[derive(Debug, Clone, Copy)]
pub enum Css<'a> {
    /// Fichier, chemin relatif à la page (site).
    Link(&'a str),
    /// Intégrée à la page (`<style>`) : un fichier HTML autonome.
    Inline(&'a str),
}

/// La page complète.
pub fn page(p: &Page) -> String {
    let title = match (p.title.is_empty(), p.site_title.is_empty()) {
        (false, false) if p.title != p.site_title => format!("{} — {}", p.title, p.site_title),
        (false, _) => p.title.to_owned(),
        (true, _) => p.site_title.to_owned(),
    };
    let mut out = String::new();
    let _ = writeln!(out, "<!DOCTYPE html>");
    let _ = writeln!(out, "<html lang=\"{}\">", attr(p.lang));
    out.push_str("<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    let _ = writeln!(out, "<title>{}</title>", text(&title));
    match p.css {
        Css::Link(href) => {
            let _ = writeln!(out, "<link rel=\"stylesheet\" href=\"{}\">", attr(href));
        }
        // `</` fermerait l'élément `<style>` avant l'heure.
        Css::Inline(css) => {
            let _ = writeln!(out, "<style>\n{}</style>", css.replace("</", "<\\/"));
        }
    }
    for (href, mime) in p.icons {
        let _ = writeln!(
            out,
            "<link rel=\"icon\" type=\"{mime}\" href=\"{}\">",
            attr(href)
        );
    }
    // Avant le corps : il peut choisir un thème sans que la page clignote.
    if let Some(src) = p.script {
        let _ = writeln!(out, "<script src=\"{}\"></script>", attr(src));
    }
    out.push_str("<meta name=\"generator\" content=\"Cracotte\">\n</head>\n<body>\n");
    if !p.site_title.is_empty() || !p.nav.is_empty() {
        out.push_str("<header>\n");
        if !p.site_title.is_empty() {
            match p.home {
                Some(home) => {
                    let _ = writeln!(
                        out,
                        "<p class=\"site\"><a href=\"{}\">{}</a></p>",
                        attr(home),
                        text(p.site_title)
                    );
                }
                None => {
                    let _ = writeln!(out, "<p class=\"site\">{}</p>", text(p.site_title));
                }
            }
        }
        out.push_str(p.nav);
        out.push_str("</header>\n");
    }
    out.push_str("<main>\n");
    out.push_str(p.main);
    out.push_str("</main>\n");
    if !p.footer.is_empty() {
        out.push_str("<footer>\n");
        out.push_str(p.footer);
        out.push_str("</footer>\n");
    }
    out.push_str("</body>\n</html>\n");
    out
}

/// Le menu : une liste, un sous-menu par entrée qui a des sous-titres
/// (affiché au survol ou au clavier, sans JavaScript).
pub fn nav(items: &[NavItem], r: &mut dyn Resolve) -> String {
    if items.is_empty() {
        return String::new();
    }
    let mut out = String::from("<nav>\n");
    nav_list(&mut out, items, r);
    out.push_str("</nav>\n");
    out
}

fn nav_list(out: &mut String, items: &[NavItem], r: &mut dyn Resolve) {
    out.push_str("<ul>\n");
    for item in items {
        let current = item.target.as_deref().is_some_and(|t| r.is_current(t));
        let inside = item
            .children
            .iter()
            .any(|c| c.target.as_deref().is_some_and(|t| r.is_current(t)))
            || !current
                && item
                    .target
                    .as_deref()
                    .is_some_and(|t| r.contains_current(t));
        out.push_str(if inside {
            "<li class=\"current\">"
        } else {
            "<li>"
        });
        match item.target.as_deref().and_then(|t| r.link(t)) {
            Some(href) => {
                let aria = if current {
                    " aria-current=\"page\""
                } else {
                    ""
                };
                let _ = write!(
                    out,
                    "<a href=\"{}\"{aria}>{}</a>",
                    attr(&href),
                    text(&item.label)
                );
            }
            None => {
                let _ = write!(out, "<span>{}</span>", text(&item.label));
            }
        }
        if !item.children.is_empty() {
            out.push('\n');
            nav_list(out, &item.children, r);
        }
        out.push_str("</li>\n");
    }
    out.push_str("</ul>\n");
}

/// Le corps du document : son titre (`h1`), sa table des matières si
/// `toc`, puis ses blocs. Les instructions ne s'affichent pas.
pub fn body(doc: &Document, toc: bool, r: &mut dyn Resolve) -> String {
    let mut out = String::new();
    if !doc.title.is_empty() {
        let _ = writeln!(out, "<h1>{}</h1>", text(&doc.title));
    }
    let ids = anchors(doc);
    if toc {
        table_of_contents(&mut out, doc, &ids);
    }
    // Listes ouvertes, de la plus extérieure à la plus imbriquée.
    let mut open: Vec<Marker> = Vec::new();
    for (block, id) in doc.blocks.iter().zip(&ids) {
        if !matches!(block.kind, Kind::Item { .. }) {
            close_lists(&mut out, &mut open, 0);
        }
        match block.kind {
            Kind::Heading(level) => {
                // Le `h1` est le titre du document.
                let h = (level + 1).min(6);
                let _ = writeln!(
                    out,
                    "<h{h} id=\"{}\">{}</h{h}>",
                    attr(id.as_deref().unwrap_or_default()),
                    inline(block, r)
                );
            }
            Kind::Paragraph => {
                if !block.text.trim().is_empty() {
                    let _ = writeln!(out, "<p>{}</p>", inline(block, r).replace('\n', "<br>\n"));
                }
            }
            Kind::Quote => {
                let _ = writeln!(
                    out,
                    "<blockquote><p>{}</p></blockquote>",
                    inline(block, r).replace('\n', "<br>\n")
                );
            }
            Kind::Callout(callout) => {
                let _ = writeln!(
                    out,
                    "<div class=\"callout {}\" role=\"note\"><p class=\"callout-title\">{}</p><p>{}</p></div>",
                    callout.keyword(),
                    callout.label(),
                    inline(block, r).replace('\n', "<br>\n")
                );
            }
            Kind::Item {
                checked,
                depth,
                marker,
            } => {
                // Pas de saut de niveau : une liste s'ouvre dans la précédente.
                let depth = depth.min(open.len());
                if open.len() > depth + 1 {
                    close_lists(&mut out, &mut open, depth + 1);
                }
                // Une autre sorte de liste au même niveau : on en change.
                if open.get(depth).is_some_and(|&m| m != marker) {
                    close_lists(&mut out, &mut open, depth);
                }
                if open.len() == depth + 1 {
                    out.push_str("</li>\n");
                } else {
                    if depth > 0 && !out.ends_with('\n') {
                        out.push('\n');
                    }
                    out.push_str(match marker {
                        Marker::Check => "<ul class=\"checklist\">\n",
                        Marker::Bullet => "<ul>\n",
                        Marker::Number => "<ol>\n",
                        Marker::Dialogue => "<ul class=\"dialogue\">\n",
                    });
                    open.push(marker);
                }
                if marker == Marker::Check {
                    let class = if checked { " class=\"done\"" } else { "" };
                    let check = if checked { " checked" } else { "" };
                    let _ = write!(
                        out,
                        "<li{class}><input type=\"checkbox\" disabled{check}> {}",
                        inline(block, r)
                    );
                } else {
                    let _ = write!(out, "<li>{}", inline(block, r));
                }
            }
            Kind::Image => {
                let picture = Picture::read(&block.text);
                if let Some(img) = r.image(doc, &picture) {
                    let alt = Instruction::read(&block.text)
                        .keys
                        .into_iter()
                        .find(|(k, _)| k == "alt")
                        .map(|(_, v)| v)
                        .unwrap_or_default();
                    let size = img
                        .size
                        .map(|[w, h]| format!(" width=\"{w}\" height=\"{h}\""))
                        .unwrap_or_default();
                    let _ = writeln!(
                        out,
                        "<p class=\"image\"><img src=\"{}\" alt=\"{}\"{size}></p>",
                        attr(&img.src),
                        attr(&alt)
                    );
                }
            }
            Kind::Code => {
                let class = if block.lang.is_empty() {
                    String::new()
                } else {
                    format!(" class=\"language-{}\"", attr(&block.lang))
                };
                let _ = writeln!(
                    out,
                    "<pre class=\"code\"><code{class}>{}</code></pre>",
                    code(&block.text, &block.lang)
                );
            }
            Kind::Table => table(&mut out, block, r),
            Kind::Directive { .. } => {}
        }
    }
    close_lists(&mut out, &mut open, 0);
    out
}

/// Ferme les listes jusqu'à n'en garder que `keep` ouvertes.
fn close_lists(out: &mut String, open: &mut Vec<Marker>, keep: usize) {
    while open.len() > keep {
        out.push_str(match open.pop() {
            Some(Marker::Number) => "</li>\n</ol>\n",
            _ => "</li>\n</ul>\n",
        });
    }
}

/// Table des matières : les titres, liés à leur ancre.
fn table_of_contents(out: &mut String, doc: &Document, ids: &[Option<String>]) {
    let entries = crate::outline::entries(doc);
    if entries.is_empty() {
        return;
    }
    out.push_str("<nav class=\"toc\">\n<ul>\n");
    for entry in entries {
        let block = &doc.blocks[entry.index];
        let _ = writeln!(
            out,
            "<li class=\"level-{}\"><a href=\"#{}\">{}</a></li>",
            entry.level,
            attr(ids[entry.index].as_deref().unwrap_or_default()),
            text(&block.text)
        );
    }
    out.push_str("</ul>\n</nav>\n");
}

/// Ancre de chaque titre (`None` pour les autres blocs) : son texte en
/// minuscules, mots reliés par `-`, sans doublon (`-2`, `-3`…).
pub fn anchors(doc: &Document) -> Vec<Option<String>> {
    let mut seen = std::collections::HashSet::new();
    doc.blocks
        .iter()
        .map(|block| {
            if !matches!(block.kind, Kind::Heading(_)) {
                return None;
            }
            let base = slug(&block.text);
            let mut id = base.clone();
            let mut n = 2;
            while !seen.insert(id.clone()) {
                id = format!("{base}-{n}");
                n += 1;
            }
            Some(id)
        })
        .collect()
}

fn slug(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-').to_owned();
    if out.is_empty() {
        "section".to_owned()
    } else {
        out
    }
}

/// Texte d'un bloc, liens (`<a>`), dates (`<time>`) et mise en forme
/// (`<strong>`, `<em>`, `<u>`, `<s>`, `<code>`) compris.
fn inline(block: &Block, r: &mut dyn Resolve) -> String {
    use crate::document::Style;
    use crate::inline::Piece;
    let chars: Vec<char> = block.text.chars().collect();
    let slice = |a: usize, b: usize| text(&chars[a..b].iter().collect::<String>());
    let (links, stamps, marks) =
        crate::inline::written(&block.text, &block.links, &block.stamps, &block.marks);
    let tag = |s: Style| match s {
        Style::Bold => "strong",
        Style::Italic => "em",
        Style::Underline => "u",
        Style::Strike => "s",
        Style::Code => "code",
    };
    let rows = block.kind == Kind::Table;
    let mut out = String::new();
    // Un lien sans page (`doc://`…) ne s'écrit pas : son texte reste.
    let mut linked = false;
    for piece in crate::inline::pieces(&block.text, (&links, &stamps, &marks), rows) {
        match piece {
            Piece::Open(s) => {
                let _ = write!(out, "<{}>", tag(s));
            }
            Piece::Close(s) => {
                let _ = write!(out, "</{}>", tag(s));
            }
            Piece::LinkStart(target) => {
                linked = false;
                if let Some(href) = r.link(&target) {
                    let _ = write!(out, "<a href=\"{}\">", attr(&href));
                    linked = true;
                }
            }
            Piece::LinkEnd(_) => {
                if std::mem::take(&mut linked) {
                    out.push_str("</a>");
                }
            }
            Piece::Text(a, b) => out.push_str(&slice(a, b)),
            Piece::Code(a, b) => {
                let _ = write!(out, "<code>{}</code>", slice(a, b));
            }
            Piece::Stamp(t, a, b) => {
                let mut datetime =
                    format!("{:04}-{:02}-{:02}", t.date.year, t.date.month, t.date.day);
                if let Some(time) = t.time {
                    let _ = write!(datetime, "T{:02}:{:02}", time.hour, time.minute);
                }
                let _ = write!(out, "<time datetime=\"{datetime}\">{}</time>", slice(a, b));
            }
        }
    }
    out
}

/// Un tableau : `<table class="table">`, les rangées au-dessus du premier
/// trait en `<thead>`, chaque groupe de rangées entre deux traits dans son
/// `<tbody>` (comme l'export d'Org) ; colonnes alignées par les classes `r`
/// et `c`.
fn table(out: &mut String, block: &Block, r: &mut dyn Resolve) {
    use crate::table::{self, Align};
    let html = inline(block, r);
    let rows: Vec<Vec<&str>> = html
        .split(table::ROW)
        .map(|row| row.split(table::CELL).collect())
        .collect();
    let plain = table::grid(&block.text);
    let classes: Vec<&str> = (0..table::columns(&plain))
        .map(|c| match table::shown_align(&block.table, &plain, c) {
            Align::Right => " class=\"r\"",
            Align::Center => " class=\"c\"",
            _ => "",
        })
        .collect();
    let header = block.table.header_rows(rows.len());
    out.push_str("<table class=\"table\">\n");
    let mut open: Option<&str> = None;
    for (i, row) in rows.iter().enumerate() {
        let group = if i < header { "thead" } else { "tbody" };
        let new_group = i == 0 || i == header || (i > header && block.table.rules.contains(&i));
        if new_group {
            if let Some(tag) = open {
                let _ = writeln!(out, "</{tag}>");
            }
            let _ = writeln!(out, "<{group}>");
            open = Some(group);
        }
        let cell = if i < header { "th" } else { "td" };
        out.push_str("<tr>");
        for (c, text) in row.iter().enumerate() {
            let class = classes.get(c).copied().unwrap_or_default();
            let _ = write!(out, "<{cell}{class}>{}</{cell}>", text.trim());
        }
        out.push_str("</tr>\n");
    }
    if let Some(tag) = open {
        let _ = writeln!(out, "</{tag}>");
    }
    out.push_str("</table>\n");
}

/// Code coloré : chaque passage dans un `<span>` de sa classe
/// (`code::Token::class`), dont la feuille de style donne la couleur.
pub fn code(source: &str, lang: &str) -> String {
    let mut out = String::new();
    let mut written = 0;
    for (range, token) in crate::code::highlight(source, lang).iter() {
        out.push_str(&text(&source[written..range.start]));
        let _ = write!(
            out,
            "<span class=\"{}\">{}</span>",
            token.class(),
            text(&source[range.clone()])
        );
        written = range.end;
    }
    out.push_str(&text(&source[written..]));
    out
}

/// Texte échappé pour le contenu d'un élément.
pub fn text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Texte échappé pour une valeur d'attribut entre guillemets.
pub fn attr(s: &str) -> String {
    text(s).replace('"', "&quot;")
}

/// Feuille de style du site. Tailles relatives à celle du texte, comme
/// dans l'éditeur (`style::font`) ; couleurs de `t`.
pub fn stylesheet(t: &DocTheme) -> String {
    let em = |kind: Kind| crate::style::font(kind, t).size / t.text_size;
    let hex = |c: egui::Color32| format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b());
    let mut css = String::new();
    let _ = write!(
        css,
        "\
/* Feuille de style produite par Cracotte. */
html {{ font-family: sans-serif; line-height: 1.45; }}
body {{ max-width: 46em; margin: 0 auto; padding: 0 1em 2em; }}
header {{ border-bottom: 1px solid currentColor; padding: 0.6em 0; }}
header .site {{ font-size: {title}em; font-weight: bold; margin: 0.2em 0; }}
header .site a {{ color: inherit; text-decoration: none; }}
nav ul {{ list-style: none; margin: 0; padding: 0; }}
header nav > ul {{ display: flex; flex-wrap: wrap; gap: 0 1.2em; }}
header nav li {{ position: relative; }}
header nav li ul {{ display: none; position: absolute; z-index: 1; min-width: 12em;
  padding: 0.3em 0.6em; border: 1px solid currentColor; background: Canvas; }}
header nav li:hover > ul, header nav li:focus-within > ul {{ display: block; }}
header nav [aria-current=page], header nav .current > a {{ font-weight: bold; }}
h1 {{ font-size: {h0}em; }}
h2 {{ font-size: {h1}em; }}
h3 {{ font-size: {h2}em; }}
h4, h5, h6 {{ font-size: {h3}em; }}
ul.checklist {{ list-style: none; padding-left: 0.2em; }}
li > ul.checklist {{ padding-left: 1.6em; }}
ul.dialogue {{ list-style: none; padding-left: 1.6em; }}
ul.dialogue > li::before {{ content: '— '; margin-left: -1.3em; display: inline-block; width: 1.3em; }}
li.done {{ text-decoration: line-through; }}
img {{ max-width: 100%; height: auto; }}
nav.toc li.level-2 {{ padding-left: 1.5em; }}
nav.toc li.level-3, nav.toc li.level-4, nav.toc li.level-5, nav.toc li.level-6 {{ padding-left: 3em; }}
ul.listing {{ list-style: none; padding-left: 0; }}
ul.listing li {{ margin: 0.3em 0; }}
ul.listing li.folder > a::after {{ content: ' /'; }}
ul.listing time, ul.listing .date {{ margin-left: 0.6em; font-size: 0.9em; }}
footer {{ border-top: 1px solid currentColor; margin-top: 2em; font-size: 0.9em; }}
table.table {{ border-collapse: collapse; margin: 0.6em 0; }}
table.table th, table.table td {{ border: 1px solid rgba(127, 127, 127, 0.5); padding: 0.2em 0.6em; }}
table.table th {{ text-align: left; }}
table.table .r {{ text-align: right; }}
table.table .c {{ text-align: center; }}
table.table thead, table.table tbody + tbody {{ border-bottom: 2px solid currentColor; }}
table.table tbody + tbody {{ border-top: 2px solid currentColor; }}
pre.code {{ padding: 0.4em 0.6em; overflow-x: auto; font-size: {code}em; line-height: 1.35;
  background: rgba(127, 127, 127, 0.12); tab-size: 4; }}
:not(pre) > code {{ font-size: {code}em; padding: 0 0.2em; background: rgba(127, 127, 127, 0.12); }}
blockquote {{ margin: 0.6em 0; padding: 0 0 0 0.9em; border-left: 3px solid rgba(127, 127, 127, 0.5); }}
.callout {{ margin: 0.6em 0; padding: 0.3em 0.8em; border-left: 4px solid; background: rgba(127, 127, 127, 0.12); }}
.callout p {{ margin: 0.3em 0; }}
.callout-title {{ font-size: 0.8em; font-weight: bold; }}
.callout.info {{ border-color: {info}; }}
.callout.warning {{ border-color: {warning}; }}
.callout.danger {{ border-color: {danger}; }}
.callout.info .callout-title {{ color: {info}; }}
.callout.warning .callout-title {{ color: {warning}; }}
.callout.danger .callout-title {{ color: {danger}; }}
",
        title = crate::style::title_font(t).size / t.text_size,
        h0 = crate::style::title_font(t).size / t.text_size,
        h1 = em(Kind::Heading(1)),
        h2 = em(Kind::Heading(2)),
        h3 = em(Kind::Heading(3)),
        code = em(Kind::Code),
        info = hex(crate::style::callout_color(crate::document::Callout::Info, t)),
        warning = hex(crate::style::callout_color(crate::document::Callout::Warning, t)),
        danger = hex(crate::style::callout_color(crate::document::Callout::Danger, t)),
    );
    for token in crate::code::Token::ALL {
        let _ = writeln!(
            css,
            "pre.code .{} {{ color: {}; }}",
            token.class(),
            hex(t.token(token))
        );
    }
    let _ = writeln!(css, "pre.code .c {{ font-style: italic; }}");
    let _ = write!(
        css,
        "\
html {{ background: {bg}; color: {fg}; }}
header nav li ul {{ background: {bg}; }}
a {{ color: {link}; }}
h1 {{ color: {title}; }}
h2 {{ color: {l1}; }}
h3 {{ color: {l2}; }}
h4 {{ color: {l3}; }}
h5, h6 {{ color: {l4}; }}
li.done {{ color: {done}; }}
time {{ color: {stamp}; }}
pre.code, :not(pre) > code, .callout {{ background: {code_bg}; color: {code_fg}; }}
",
        bg = hex(t.background),
        fg = hex(t.text),
        link = hex(t.link),
        title = hex(t.title),
        l1 = hex(t.level(1)),
        l2 = hex(t.level(2)),
        l3 = hex(t.level(3)),
        l4 = hex(t.level(4)),
        done = hex(t.done_text),
        stamp = hex(crate::style::stamp_color(true, t)),
        code_bg = hex(t.code_background),
        code_fg = hex(t.code_text),
    );
    css
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Garde les cibles telles quelles ; images : `images/<nom>`.
    struct Plain;
    impl Resolve for Plain {
        fn link(&mut self, target: &str) -> Option<String> {
            (!target.starts_with("doc://"))
                .then(|| target.replace("crac://", "").replace(".crac", ".html"))
        }
        fn image(&mut self, _doc: &Document, picture: &Picture) -> Option<Img> {
            Some(Img {
                src: match picture.source.as_ref()? {
                    crate::picture::Source::File(p) => p.clone(),
                    crate::picture::Source::Embedded(n) => format!("images/{n}"),
                },
                size: picture.size,
            })
        }
        fn is_current(&mut self, target: &str) -> bool {
            target == "crac://ici.crac"
        }
    }

    fn body_of(source: &str) -> String {
        body(&crate::parse(source), false, &mut Plain)
    }

    #[test]
    fn text_is_escaped() {
        let html = body_of("@title A & B\n\n1 < 2 et \"x\" > y");
        assert!(html.contains("<h1>A &amp; B</h1>"));
        assert!(html.contains("<p>1 &lt; 2 et \"x\" &gt; y</p>"));
        assert_eq!(attr("\"<"), "&quot;&lt;");
    }

    #[test]
    fn tables_have_a_head_and_groups() {
        let html = body_of(
            "| Fruit | Prix |\n|-------+------|\n| [pomme](https://p.fr) | 2 |\n|---+---|\n| <b> | 3 |\n",
        );
        assert!(
            html.contains(
                "<table class=\"table\">\n<thead>\n<tr><th>Fruit</th><th class=\"r\">Prix</th></tr>\n</thead>\n<tbody>\n<tr><td><a href=\"https://p.fr\">pomme</a></td><td class=\"r\">2</td></tr>\n</tbody>\n<tbody>\n<tr><td>&lt;b&gt;</td><td class=\"r\">3</td></tr>\n</tbody>\n</table>"
            ),
            "{html}"
        );
    }

    #[test]
    fn code_is_colored_by_classes() {
        let html = body_of(
            "@code rust\nfn f() -> &str { \"<a>\" } // fin\n@end code\n\n@code\n<b>\n@end code",
        );
        assert!(
            html.contains(
                "<pre class=\"code\"><code class=\"language-rust\"><span class=\"k\">fn</span> <span class=\"f\">f</span>() -&gt; &amp;<span class=\"k\">str</span> { <span class=\"s\">\"&lt;a&gt;\"</span> } <span class=\"c\">// fin</span></code></pre>"
            ),
            "{html}"
        );
        assert!(
            html.contains("<pre class=\"code\"><code>&lt;b&gt;</code></pre>"),
            "{html}"
        );
        let css = stylesheet(&crate::theme::Theme::Emacs.colors());
        for token in crate::code::Token::ALL {
            assert!(css.contains(&format!("pre.code .{} {{ color: #", token.class())));
        }
    }

    #[test]
    fn paragraphs_keep_their_line_breaks() {
        let html = body_of("un\ndeux\n\ntrois");
        assert!(html.contains("<p>un<br>\ndeux</p>\n<p>trois</p>"));
    }

    #[test]
    fn headings_shift_below_the_title_and_get_unique_anchors() {
        let html = body_of("* Été 2026 !\n** Été 2026\n* Été 2026 !");
        assert!(html.contains("<h2 id=\"été-2026\">Été 2026 !</h2>"));
        assert!(html.contains("<h3 id=\"été-2026-2\">Été 2026</h3>"));
        assert!(html.contains("<h2 id=\"été-2026-3\">"));
    }

    #[test]
    fn nested_checkboxes_make_nested_lists() {
        let html = body_of("- [x] a\n  - [ ] b\n    - [x] c\n- [ ] d\n\nfin");
        let expected = "<ul class=\"checklist\">\n\
            <li class=\"done\"><input type=\"checkbox\" disabled checked> a\n<ul class=\"checklist\">\n\
            <li><input type=\"checkbox\" disabled> b\n<ul class=\"checklist\">\n\
            <li class=\"done\"><input type=\"checkbox\" disabled checked> c</li>\n</ul>\n\
            </li>\n</ul>\n</li>\n\
            <li><input type=\"checkbox\" disabled> d</li>\n</ul>\n<p>fin</p>";
        assert!(html.contains(expected), "{html}");
        assert_eq!(html.matches("<ul").count(), html.matches("</ul>").count());
        assert_eq!(html.matches("<li").count(), html.matches("</li>").count());
    }

    #[test]
    fn bullets_and_numbers_make_their_own_lists() {
        let html = body_of("1. un\n  - puce\n  - [ ] case\n2. deux\n- autre");
        let expected = "<ol>\n<li>un\n<ul>\n<li>puce</li>\n</ul>\n\
            <ul class=\"checklist\">\n<li><input type=\"checkbox\" disabled> case</li>\n</ul>\n\
            </li>\n<li>deux</li>\n</ol>\n<ul>\n<li>autre</li>\n</ul>\n";
        assert!(html.contains(expected), "{html}");
        assert_eq!(html.matches("<ol").count(), html.matches("</ol>").count());
        let html = body_of("— Qui va là ?\n— Moi.");
        assert!(
            html.contains("<ul class=\"dialogue\">\n<li>Qui va là ?</li>\n<li>Moi.</li>\n</ul>"),
            "{html}"
        );
    }

    #[test]
    fn a_skipped_level_does_not_break_the_list() {
        let html = body_of("- [ ] a\n      - [ ] b");
        assert_eq!(html.matches("<ul").count(), html.matches("</ul>").count());
        assert_eq!(html.matches("<li").count(), html.matches("</li>").count());
    }

    #[test]
    fn links_and_dates_are_cut_out_of_the_text() {
        let html = body_of(
            "Voir [la page](crac://autre.crac), [l'aide](doc://liens) et <2026-12-08 Tue 10:00> <b>",
        );
        assert!(html.contains("Voir <a href=\"autre.html\">la page</a>, l'aide et "));
        assert!(html.contains("<time datetime=\"2026-12-08T10:00\">"));
        assert!(html.ends_with(" &lt;b&gt;</p>\n"), "{html}");
    }

    #[test]
    fn directives_are_hidden_and_images_shown() {
        let html = body_of(
            "@cursor 1:0\n\ntexte\n@note cachée\n\n@image.embed img1\n@image.size 32x16\n@image.alt Un \"chat\"",
        );
        assert!(!html.contains("cachée") && !html.contains("cursor"));
        assert!(html.contains(
            "<img src=\"images/img1\" alt=\"Un &quot;chat&quot;\" width=\"32\" height=\"16\">"
        ));
    }

    #[test]
    fn table_of_contents_links_to_the_anchors() {
        let doc = crate::parse("* Un\n** Deux");
        let html = body(&doc, true, &mut Plain);
        assert!(html.contains("<li class=\"level-2\"><a href=\"#deux\">Deux</a></li>"));
    }

    #[test]
    fn the_menu_comes_from_the_headings() {
        let menu = crate::parse(
            "* [Accueil](crac://index.crac)\n* Écrits\n** [Ici](crac://ici.crac)\n*** trop profond\ntexte",
        );
        let items = nav_items(&menu);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].target.as_deref(), Some("crac://index.crac"));
        assert_eq!(items[1].children.len(), 1);
        let html = nav(&items, &mut Plain);
        assert!(html.contains("<li><a href=\"index.html\">Accueil</a></li>"));
        assert!(html.contains("<li class=\"current\"><span>Écrits</span>"));
        assert!(html.contains("<a href=\"ici.html\" aria-current=\"page\">Ici</a>"));
    }

    #[test]
    fn links_under_a_heading_make_its_submenu() {
        // Le menu tel qu'on l'écrit naturellement : un titre, ses liens dessous.
        let menu = crate::parse(
            "[Accueil](crac://index.crac)\n\n* Projets\n[Cracotte](crac://cracotte.crac)\n- [ ] [Ici](crac://ici.crac) et [là](https://exemple.org)\n* [Contact](crac://contact.crac)",
        );
        let items = nav_items(&menu);
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["Accueil", "Projets", "Contact"]);
        let children: Vec<(&str, Option<&str>)> = items[1]
            .children
            .iter()
            .map(|c| (c.label.as_str(), c.target.as_deref()))
            .collect();
        assert_eq!(
            children,
            [
                ("Cracotte", Some("crac://cracotte.crac")),
                ("Ici", Some("crac://ici.crac")),
                ("là", Some("https://exemple.org")),
            ]
        );
        let html = nav(&items, &mut Plain);
        assert!(html.contains("<li class=\"current\"><span>Projets</span>\n<ul>"));
    }

    #[test]
    fn a_folder_lists_its_pages_with_their_dates() {
        let entries = [
            ListEntry {
                title: "Archives".to_owned(),
                href: "archives/index.html".to_owned(),
                date: None,
                note: None,
                folder: true,
            },
            ListEntry {
                title: "Noël & co".to_owned(),
                href: "noel.html".to_owned(),
                date: crate::date::Date::new(2026, 12, 8),
                note: None,
                folder: false,
            },
            ListEntry {
                title: "Vieux".to_owned(),
                href: "vieux.html".to_owned(),
                date: None,
                note: Some("printemps 1999".to_owned()),
                folder: false,
            },
        ];
        let html = listing(&entries);
        assert!(
            html.contains("<li class=\"folder\"><a href=\"archives/index.html\">Archives</a></li>")
        );
        assert!(html.contains(
            "<li><a href=\"noel.html\">Noël &amp; co</a> <time datetime=\"2026-12-08\">mar. 8 déc. 2026</time></li>"
        ));
        assert!(html.contains("<span class=\"date\">printemps 1999</span>"));
        assert_eq!(listing(&[]), "<p class=\"listing\">Aucune page.</p>\n");
    }

    #[test]
    fn the_page_puts_everything_together() {
        let html = page(&Page {
            lang: "fr",
            site_title: "Site",
            home: Some("index.html"),
            title: "Page",
            css: Css::Link("style.css"),
            script: None,
            icons: &[],
            nav: "<nav></nav>\n",
            main: "<p>corps</p>\n",
            footer: "",
        });
        assert!(html.starts_with("<!DOCTYPE html>\n<html lang=\"fr\">"));
        assert!(html.contains("<title>Page — Site</title>"));
        assert!(html.contains("<main>\n<p>corps</p>\n</main>"));
        assert!(!html.contains("<footer>"));
    }

    #[test]
    fn the_stylesheet_follows_the_theme() {
        let theme = crate::theme::Theme::Emacs.colors();
        let css = stylesheet(&theme);
        let hex = format!(
            "#{:02x}{:02x}{:02x}",
            theme.link.r(),
            theme.link.g(),
            theme.link.b()
        );
        assert!(css.contains(&format!("a {{ color: {hex}; }}")));
    }
}
