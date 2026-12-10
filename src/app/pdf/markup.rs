//! Document → source Typst, comme `html::body` le fait en HTML : mêmes
//! blocs, mêmes liens (`export::Alone`, cibles `.pdf`), sur toute la
//! largeur du papier.
//!
//! Tout texte du document passe en **chaîne** Typst (`#"…"`), jamais en
//! balisage : rien de ce qu'on écrit ne peut être lu comme une commande.
//! Chaque morceau commence par `#`, jamais un texte nu qui se collerait au
//! précédent.

use std::fmt::Write as _;
use std::path::Path;

use eframe::egui;

use cracotte::document::{Block, Document, Kind, Marker};
use cracotte::export::{self, Alone};
use cracotte::html::Resolve;
use cracotte::instruction::Instruction;
use cracotte::picture::Picture;
use cracotte::style;
use cracotte::table::{self, Align};
use cracotte::theme::DocTheme;

use super::Paper;
use super::world::{CODE_FONT, TEXT_FONT, image_path};

/// Ce qu'il faut à Typst : la source, les images (octets, dans l'ordre de
/// `world::image_path`), et les avertissements de l'export.
pub struct Markup {
    pub source: String,
    pub images: Vec<Vec<u8>>,
    pub warnings: Vec<String>,
}

/// Le document `doc`, enregistré en `source`, au format `paper`.
pub fn markup(doc: &Document, source: &Path, paper: Paper) -> Markup {
    let theme = DocTheme::egui_light();
    let mut w = Writer {
        out: String::new(),
        images: Vec::new(),
        here: Alone::new(source, "pdf"),
    };
    w.preamble(&export::title(doc, source), paper, &theme);
    if !doc.title.is_empty() {
        w.out.push_str("#block(below: 1em, text(size: ");
        w.out.push_str(&em(style::title_font(&theme).size, &theme));
        w.out.push_str(")[");
        plain(&mut w.out, &doc.title);
        w.out.push_str("])\n\n");
    }
    if cracotte::site::PageOptions::read(doc).toc && !cracotte::outline::entries(doc).is_empty() {
        w.out.push_str("#outline(title: none)\n\n");
    }
    // Cases ouvertes : une case ne s'imbrique que d'un cran sous la
    // précédente, comme dans la page HTML.
    let mut open = 0;
    for (index, block) in doc.blocks.iter().enumerate() {
        if !matches!(block.kind, Kind::Item { .. }) {
            open = 0;
        }
        match block.kind {
            Kind::Heading(level) => {
                let _ = write!(w.out, "#heading(level: {})[", level.clamp(1, 6));
                w.inline(block, 0, block.text.chars().count());
                w.out.push_str("]\n\n");
            }
            Kind::Paragraph => {
                if !block.text.trim().is_empty() {
                    w.inline(block, 0, block.text.chars().count());
                    w.out.push_str("\n\n");
                }
            }
            Kind::Item {
                checked,
                depth,
                marker,
            } => {
                let depth = depth.min(open);
                open = depth + 1;
                let mark = match marker {
                    Marker::Check => format!("#check({checked})"),
                    Marker::Bullet => format!("#bullet({depth})"),
                    Marker::Dialogue => "#dash".to_owned(),
                    Marker::Number => format!("#num({})", doc.item_number(index).unwrap_or(1)),
                };
                w.item(block, &mark, checked, depth);
            }
            Kind::Image => w.image(doc, block),
            Kind::Code => w.code(block, &theme),
            Kind::Quote => w.quote(block),
            Kind::Callout(callout) => w.callout(block, callout, &theme),
            Kind::Table => w.table(block),
            Kind::Directive { .. } => {}
        }
    }
    Markup {
        source: w.out,
        images: w.images,
        warnings: w.here.into_warnings(),
    }
}

struct Writer {
    out: String,
    images: Vec<Vec<u8>>,
    here: Alone,
}

impl Writer {
    /// Page, polices, tailles des titres (celles de l'éditeur,
    /// `style::font`), couleur des liens, cases.
    fn preamble(&mut self, title: &str, paper: Paper, theme: &DocTheme) {
        let o = &mut self.out;
        let _ = writeln!(o, "#set document(title: {})", string(title));
        let _ = writeln!(
            o,
            "#set page(paper: \"{}\", margin: (x: 1.6cm, y: 1.8cm))",
            paper.typst()
        );
        let _ = writeln!(
            o,
            "#set text(font: \"{TEXT_FONT}\", lang: \"fr\", size: {TEXT_PT}pt)"
        );
        o.push_str("#set par(leading: 0.6em, spacing: 0.9em)\n");
        o.push_str("#show heading: set text(weight: \"regular\")\n");
        o.push_str("#show heading: set block(above: 1.3em, below: 0.7em)\n");
        // La règle générale d'abord (niveaux 4 et plus), puis les niveaux
        // 1 à 3, qui l'emportent.
        let size = |level| em(style::font(Kind::Heading(level), theme).size, theme);
        let _ = writeln!(o, "#show heading: set text(size: {})", size(4));
        for level in 1..=3 {
            let _ = writeln!(
                o,
                "#show heading.where(level: {level}): set text(size: {})",
                size(level)
            );
        }
        let _ = writeln!(
            o,
            "#show link: it => underline(text(fill: {}, it))",
            color(theme.link)
        );
        // Gras et italique : la police du texte n'a ni l'un ni l'autre
        // (comme dans l'éditeur, le gras est repassé, l'italique penché).
        o.push_str("#let bold(body) = context text(stroke: 0.025em + text.fill, body)\n");
        o.push_str("#let slant(body) = box(skew(ax: -11deg, reflow: false, body))\n");
        let _ = writeln!(
            o,
            "#let code(body) = box(fill: {}, inset: (x: 0.15em), outset: (y: 0.15em), text(font: \"{CODE_FONT}\", size: 0.9em, body))",
            color(theme.code_background)
        );
        // Cases : un carré, coché d'un trait.
        o.push_str(
            "#let check(done) = box(width: 1.3em, box(baseline: 0.1em, rect(width: 0.75em, height: 0.75em, \
             inset: 0pt, stroke: 0.6pt + luma(35%), if done { place(curve(stroke: 1pt + luma(20%), \
             curve.move((0.12em, 0.38em)), curve.line((0.3em, 0.6em)), curve.line((0.64em, 0.12em)))) })))\n",
        );
        // Puces (disque, cercle, carré selon l'imbrication) et numéros, à la
        // place d'une case.
        o.push_str(
            "#let bullet(depth) = box(width: 1.3em, box(baseline: -0.2em, inset: (left: 0.25em), \
             if calc.rem(depth, 3) == 0 { circle(radius: 0.14em, fill: luma(25%)) } \
             else if calc.rem(depth, 3) == 1 { circle(radius: 0.14em, stroke: 0.6pt + luma(25%)) } \
             else { square(size: 0.26em, fill: luma(25%)) }))\n",
        );
        o.push_str("#let num(n) = box(width: 1.3em)[#h(1fr)#n.#h(0.3em)]\n");
        // Tiret cadratin d'une réplique.
        o.push_str("#let dash = box(width: 1.3em)[—]\n\n");
    }

    /// Les caractères `from..to` du bloc, liens et mise en forme compris ;
    /// un retour à la ligne devient un saut de ligne.
    fn inline(&mut self, block: &Block, from: usize, to: usize) {
        use cracotte::document::Style;
        use cracotte::inline::{self, Piece};
        let (links, stamps, marks) =
            inline::written(&block.text, &block.links, &block.stamps, &block.marks);
        let (text, links, stamps, marks) =
            inline::slice(&block.text, (&links, &stamps, &marks), (from, to));
        let chars: Vec<char> = text.chars().collect();
        let slice = |a: usize, b: usize| chars[a..b].iter().collect::<String>();
        // Italique en cours : chaque mot est penché à part (il peut alors
        // passer à la ligne entre deux mots).
        let mut italic = false;
        // Lien sans page : son texte seul.
        let mut linked = false;
        for piece in inline::pieces(&text, (&links, &stamps, &marks), false) {
            match piece {
                Piece::Open(Style::Italic) => italic = true,
                Piece::Close(Style::Italic) => italic = false,
                Piece::Open(style) => self.out.push_str(match style {
                    Style::Bold => "#bold[",
                    Style::Underline => "#underline[",
                    _ => "#strike[",
                }),
                Piece::Close(_) => self.out.push(']'),
                Piece::LinkStart(target) => {
                    linked = false;
                    if let Some(href) = self.here.link(&target) {
                        let href = absolute(&href, self.here.dir());
                        let _ = write!(self.out, "#link({})[", string(&href));
                        linked = true;
                    }
                }
                Piece::LinkEnd(_) => {
                    if std::mem::take(&mut linked) {
                        self.out.push(']');
                    }
                }
                Piece::Text(a, b) | Piece::Stamp(_, a, b) if italic => {
                    slanted(&mut self.out, &slice(a, b))
                }
                Piece::Text(a, b) | Piece::Stamp(_, a, b) => plain(&mut self.out, &slice(a, b)),
                Piece::Code(a, b) => {
                    let code = slice(a, b).replace(' ', "\u{a0}");
                    let _ = write!(self.out, "#code({})", string(&code));
                }
            }
        }
    }

    /// Une citation : en retrait, derrière un trait.
    fn quote(&mut self, block: &Block) {
        self.out.push_str(
            "#block(above: 0.8em, below: 0.8em, inset: (left: 0.9em, y: 0.2em), stroke: (left: 2pt + luma(65%)))[",
        );
        self.inline(block, 0, block.text.chars().count());
        self.out.push_str("]\n\n");
    }

    /// Une boîte : sur le fond du code, un trait et son titre de sa
    /// couleur (`style::callout_color`).
    fn callout(&mut self, block: &Block, callout: cracotte::document::Callout, theme: &DocTheme) {
        let tone = color(style::callout_color(callout, theme));
        let _ = write!(
            self.out,
            "#block(width: 100%, above: 0.8em, below: 0.8em, fill: {}, inset: (left: 0.9em, rest: 0.6em), stroke: (left: 3pt + {tone}))[#text(size: 0.8em, fill: {tone}, bold({}))#linebreak()",
            color(theme.code_background),
            string(callout.label())
        );
        self.inline(block, 0, block.text.chars().count());
        self.out.push_str("]\n\n");
    }

    /// Un élément de liste, en retrait selon son imbrication, derrière sa
    /// marque (`#check(…)`, `#bullet(…)`, `#num(…)`) ; le texte qui passe
    /// à la ligne reste aligné après elle.
    fn item(&mut self, block: &Block, mark: &str, checked: bool, depth: usize) {
        let _ = write!(
            self.out,
            "#block(above: 0.45em, below: 0.45em, inset: (left: {}em))[#set par(hanging-indent: 1.3em);{mark}",
            depth as f32 * 1.6
        );
        if checked {
            self.out.push_str("#strike[");
        }
        self.inline(block, 0, block.text.chars().count());
        if checked {
            self.out.push(']');
        }
        self.out.push_str("]\n\n");
    }

    /// Une image, à sa taille enregistrée (pixels CSS : 0,75 pt), jamais
    /// plus large que la page.
    fn image(&mut self, doc: &Document, block: &Block) {
        let picture = Picture::read(&block.text);
        let Some((data, mime, size)) = self.here.image_data(doc, &picture) else {
            return;
        };
        // Typst lit les mêmes formats que Cracotte ; un fichier abîmé
        // ferait échouer tout l'export : il est seulement signalé.
        if !matches!(
            mime.as_str(),
            "image/png" | "image/jpeg" | "image/gif" | "image/webp"
        ) || cracotte::picture::probe(&data).is_err()
        {
            let name = picture.source.map(|s| format!("{s:?}")).unwrap_or_default();
            self.here.warn(format!("image illisible : {name}"));
            return;
        }
        let alt = Instruction::read(&block.text)
            .keys
            .into_iter()
            .find(|(k, _)| k == "alt")
            .map(|(_, v)| v)
            .unwrap_or_default();
        let path = string(&image_path(self.images.len()));
        self.images.push(data);
        let width = match size {
            Some([w, _]) => format!("calc.min({}pt, s.width)", w as f32 * 0.75),
            None => "s.width".to_owned(),
        };
        let _ = write!(
            self.out,
            "#block(layout(s => image({path}, width: {width}, alt: {})))\n\n",
            string(&alt)
        );
    }

    /// Code coloré par jeton (`cracotte::code`), en chasse fixe, sur un
    /// fond ; une ligne trop longue passe à la ligne.
    fn code(&mut self, block: &Block, theme: &DocTheme) {
        let source = block.text.replace('\t', "    ");
        // Fond : le gris léger de la page HTML (`pre.code`), sur blanc.
        let _ = write!(
            self.out,
            "#block(width: 100%, fill: luma(240), inset: (x: 0.6em, y: 0.45em), breakable: true)[#set text(font: \"{CODE_FONT}\", size: {});#set par(leading: 0.45em, justify: false);",
            em(style::code_font(theme).size, theme)
        );
        let mut written = 0;
        for (range, token) in cracotte::code::highlight(&source, &block.lang).iter() {
            code_text(&mut self.out, &source[written..range.start], None);
            code_text(
                &mut self.out,
                &source[range.clone()],
                Some(theme.token(*token)),
            );
            written = range.end;
        }
        code_text(&mut self.out, &source[written..], None);
        self.out.push_str("]\n\n");
    }

    /// Un tableau : rangées d'en-tête (répétées en haut de chaque page),
    /// traits entre les groupes, colonnes alignées comme dans l'éditeur.
    fn table(&mut self, block: &Block) {
        let rows = cells(&block.text);
        let plain_rows = table::grid(&block.text);
        let columns = table::columns(&plain_rows).max(1);
        let align: Vec<&str> = (0..columns)
            .map(|c| match table::shown_align(&block.table, &plain_rows, c) {
                Align::Right => "right",
                Align::Center => "center",
                _ => "left",
            })
            .collect();
        let header = block.table.header_rows(rows.len());
        let _ = writeln!(
            self.out,
            "#table(columns: {columns}, align: ({},), stroke: 0.5pt + luma(60%), inset: (x: 0.5em, y: 0.3em),",
            align.join(", ")
        );
        for (i, row) in rows.iter().enumerate() {
            if i == 0 && header > 0 {
                self.out.push_str("table.header(");
            }
            if i > header && block.table.rules.contains(&i) {
                self.out.push_str("table.hline(stroke: 1.2pt),\n");
            }
            for c in 0..columns {
                self.out.push('[');
                if let Some(&(start, end)) = row.get(c) {
                    self.inline(block, start, end);
                }
                self.out.push_str("], ");
            }
            self.out.push('\n');
            if header > 0 && i + 1 == header {
                self.out.push_str("),\ntable.hline(stroke: 1.2pt),\n");
            }
        }
        self.out.push_str(")\n\n");
    }
}

/// Cellules d'un tableau : positions en caractères (`start..end`) dans le
/// texte du bloc, espaces des bords retirés.
fn cells(text: &str) -> Vec<Vec<(usize, usize)>> {
    let chars: Vec<char> = text.chars().collect();
    let mut rows = vec![Vec::new()];
    let mut start = 0;
    let trimmed = |mut a: usize, mut b: usize| {
        while a < b && chars[a].is_whitespace() {
            a += 1;
        }
        while b > a && chars[b - 1].is_whitespace() {
            b -= 1;
        }
        (a, b)
    };
    for (i, &c) in chars.iter().enumerate() {
        if c == table::CELL || c == table::ROW {
            rows.last_mut().unwrap().push(trimmed(start, i));
            start = i + 1;
            if c == table::ROW {
                rows.push(Vec::new());
            }
        }
    }
    rows.last_mut().unwrap().push(trimmed(start, chars.len()));
    rows
}

/// Texte de code : espaces gardés (insécables, sinon Typst les réduit),
/// retours à la ligne en sauts de ligne.
fn code_text(out: &mut String, text: &str, fill: Option<egui::Color32>) {
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            out.push_str("#linebreak()");
        }
        if line.is_empty() {
            continue;
        }
        let line = line.replace(' ', "\u{a0}");
        match fill {
            Some(c) => {
                let _ = write!(out, "#text(fill: {}, {})", color(c), string(&line));
            }
            None => {
                let _ = write!(out, "#{}", string(&line));
            }
        }
    }
}

/// Texte en italique : chaque mot penché (`slant`), les blancs entre eux
/// gardés.
fn slanted(out: &mut String, text: &str) {
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            out.push_str("#linebreak()");
        }
        let mut word = String::new();
        let flush = |out: &mut String, word: &mut String| {
            if !word.is_empty() {
                let _ = write!(out, "#slant({})", string(word));
                word.clear();
            }
        };
        for c in line.chars() {
            if c.is_whitespace() {
                flush(out, &mut word);
                out.push_str("#\" \"");
            } else {
                word.push(c);
            }
        }
        flush(out, &mut word);
    }
}

/// Texte ordinaire : une chaîne par ligne, un saut de ligne entre elles.
fn plain(out: &mut String, text: &str) {
    for (n, line) in text.split('\n').enumerate() {
        if n > 0 {
            out.push_str("#linebreak()");
        }
        if !line.is_empty() {
            out.push('#');
            out.push_str(&string(line));
        }
    }
}

/// Chaîne Typst entre guillemets.
fn string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Taille du texte du PDF, en points.
const TEXT_PT: f32 = 11.0;

/// Taille en points, dans le même rapport au texte que dans l'éditeur
/// (absolue : Typst agrandit déjà les titres, une taille relative s'y
/// ajouterait).
fn em(size: f32, theme: &DocTheme) -> String {
    format!("{:.2}pt", TEXT_PT * size / theme.text_size)
}

fn color(c: egui::Color32) -> String {
    format!(
        "rgb(\"#{:02x}{:02x}{:02x}{:02x}\")",
        c.r(),
        c.g(),
        c.b(),
        c.a()
    )
}

/// Un lien du PDF est une adresse complète : un chemin relatif (document
/// ou fichier voisin) devient `file:///dossier/…`.
fn absolute(href: &str, dir: &Path) -> String {
    if href.contains("://") || href.starts_with("mailto:") {
        return href.to_owned();
    }
    let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    let base = cracotte::site::url_path(&dir.to_string_lossy());
    format!("file://{}/{href}", base.trim_end_matches('/'))
}
