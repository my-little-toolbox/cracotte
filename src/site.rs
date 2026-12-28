//! Site statique tiré d'un dossier de documents (`cracotte --site`,
//! Ctrl+F w) : chaque `.crac` devient une page HTML (`html`), au même
//! chemin. Voir `docs/site.md`.
//!
//! - `site.crac` : titre du site (`@title`), réglages (`@site.lang`,
//!   `@site.theme`, `@site.css`) ; son texte est le pied de page. Et où le
//!   mettre en ligne (`@site.deploy`, `@site.domain` : `deployment`).
//! - `index.crac` : l'accueil, `index.html`.
//! - `menu.crac` : la barre de navigation, un titre par entrée.
//! - `style.css` : règles ajoutées après la feuille de style produite, pour
//!   en changer ce qu'on veut (`@site.css` la remplace tout entière).
//! - `script.js` : facultatif, recopié et chargé par chaque page. Sans lui,
//!   aucun JavaScript.
//! - `favicon.svg`, `favicon.png`, `favicon.ico` : facultatifs, icône du
//!   site dans le navigateur.
//! - `@page.toc`, `@page.draft` dans une page : table des matières, page
//!   non publiée.
//!
//! - un lien vers un dossier (`crac://notes`) mène à `notes/index.html` :
//!   la liste de ses pages et sous-dossiers (titre, date), sous le texte de
//!   `notes/index.crac` s'il existe.
//!
//! Les images intégrées sortent en fichiers `images/<empreinte>.<ext>`,
//! octets d'origine ; les fichiers liés (images, `file://`) sont recopiés.
//! Rien n'est jamais supprimé du dossier de sortie, un fichier identique
//! n'est pas réécrit.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::io::{self, Write as _};
use std::path::{Component, Path, PathBuf};

use crate::date::{self, Date, Timestamp};
use crate::document::Document;
use crate::html::{self, Img, Resolve};
use crate::instruction::Instruction;
use crate::picture::{self, Picture, Source};
use crate::theme::Theme;

/// Réglages et pied de page du site.
pub const SITE: &str = "site.crac";
/// Accueil du site (`index.html`).
pub const INDEX: &str = "index.crac";
/// Barre de navigation.
pub const MENU: &str = "menu.crac";
/// Dossier de sortie par défaut, dans le dossier du site.
pub const OUTPUT: &str = "public";
/// Feuille de style produite ; dans le dossier du site, celle de
/// l'utilisateur, ajoutée à la suite.
pub const STYLE: &str = "style.css";
/// Script de l'utilisateur, dans le dossier du site : facultatif.
pub const SCRIPT: &str = "script.js";
/// Icônes du site, dans son dossier : facultatives. De la plus simple à la
/// meilleure : à choix égal, un navigateur prend la dernière.
pub const FAVICONS: [(&str, &str); 3] = [
    ("favicon.ico", "image/x-icon"),
    ("favicon.png", "image/png"),
    ("favicon.svg", "image/svg+xml"),
];
/// Dossier des images intégrées (et des images liées hors du site).
pub const IMAGES: &str = "images";

/// Ce qu'a fait une publication.
#[derive(Debug, Default)]
pub struct Report {
    /// Dossier de sortie.
    pub out: PathBuf,
    /// Pages produites.
    pub pages: usize,
    /// Fichiers écrits (pages, images, feuille de style…), sans ceux qui
    /// n'avaient pas changé.
    pub written: usize,
    /// Ce qui n'a pas pu se faire : lien cassé, image introuvable…
    pub warnings: Vec<String>,
}

/// Dossier du site qui contient `start` : le premier, en remontant, qui a
/// un `site.crac`.
pub fn find_root(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|dir| dir.join(SITE).is_file())
        .map(Path::to_path_buf)
}

/// Où mettre un site en ligne : `@site.deploy` et `@site.domain` de son
/// `site.crac`. L'envoi lui-même est l'affaire de l'application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deployment {
    /// Dossier du site.
    pub root: PathBuf,
    /// Dépôt git, `git@github.com:compte/depot.git` ou `https://…`.
    pub remote: String,
    /// Nom de domaine personnel.
    pub domain: Option<String>,
}

/// Lit où mettre en ligne le site du dossier `src`, tel qu'il est
/// enregistré.
pub fn deployment(src: &Path) -> Result<Deployment, String> {
    let root = fs::canonicalize(src).map_err(|e| format!("{} : {e}", src.display()))?;
    let mut warnings = Vec::new();
    let site = read_doc(&root, Path::new(SITE), &mut warnings).ok_or_else(|| {
        warnings
            .pop()
            .unwrap_or_else(|| format!("pas de {SITE} dans {}", root.display()))
    })?;
    let settings = Settings::read(&site);
    let remote = settings.deploy.ok_or_else(|| {
        format!("{SITE} ne dit pas où (Ctrl+D n : site.deploy git@github.com:compte/depot.git, puis enregistrer)")
    })?;
    check_remote(&remote)?;
    if let Some(domain) = &settings.domain
        && !is_domain(domain)
    {
        return Err(format!(
            "@site.domain : « {domain} » n'est pas un nom de domaine (exemple.org)"
        ));
    }
    Ok(Deployment {
        root,
        remote,
        domain: settings.domain,
    })
}

impl Deployment {
    /// Compte et dépôt, si le dépôt est sur GitHub.
    fn github(&self) -> Option<(&str, &str)> {
        let path = [
            "git@github.com:",
            "ssh://git@github.com/",
            "https://github.com/",
        ]
        .iter()
        .find_map(|p| self.remote.strip_prefix(p))?
        .trim_matches('/');
        let (owner, name) = path.strip_suffix(".git").unwrap_or(path).split_once('/')?;
        (!owner.is_empty() && !name.is_empty() && !name.contains('/')).then_some((owner, name))
    }

    /// Adresse du site en ligne, quand elle se déduit du dépôt.
    pub fn url(&self) -> Option<String> {
        if let Some(domain) = &self.domain {
            return Some(format!("https://{domain}/"));
        }
        let (owner, name) = self.github()?;
        let host = format!("{}.github.io", owner.to_lowercase());
        Some(if name.eq_ignore_ascii_case(&host) {
            format!("https://{host}/")
        } else {
            format!("https://{host}/{name}/")
        })
    }

    /// Page de GitHub où l'on active Pages.
    pub fn pages_settings(&self) -> Option<String> {
        let (owner, name) = self.github()?;
        Some(format!("https://github.com/{owner}/{name}/settings/pages"))
    }
}

/// Un dépôt distant, par SSH ou HTTPS, sans mot de passe ni jeton : ils
/// seraient en clair dans le document.
fn check_remote(remote: &str) -> Result<(), String> {
    let plain = !remote.starts_with('-') && !remote.contains(|c: char| c.is_whitespace());
    let known = if let Some(rest) = remote.strip_prefix("https://") {
        if rest
            .split('/')
            .next()
            .is_some_and(|host| host.contains('@'))
        {
            return Err(
                "@site.deploy : pas d'identifiant ni de jeton dans l'adresse, git les connaît"
                    .to_owned(),
            );
        }
        rest.contains('/')
    } else if let Some(rest) = remote.strip_prefix("ssh://") {
        rest.contains('/')
    } else {
        // `moi@serveur:chemin` ; `ext::…` et `/un/dossier` n'en sont pas.
        remote.split_once(':').is_some_and(|(host, path)| {
            host.contains('@') && !host.contains('/') && !path.is_empty() && !path.starts_with(':')
        })
    };
    if plain && known {
        Ok(())
    } else {
        Err(format!(
            "@site.deploy : « {remote} » n'est pas un dépôt distant (git@github.com:compte/depot.git)"
        ))
    }
}

fn is_domain(text: &str) -> bool {
    text.contains('.')
        && text.split('.').all(|part| {
            !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

/// Publie le dossier `src` dans `out` (créé au besoin), aux couleurs de
/// `current` sauf si le site choisit les siennes (`@site.theme`).
pub fn build(src: &Path, out: &Path, current: Theme) -> Result<Report, String> {
    let root = fs::canonicalize(src).map_err(|e| format!("{} : {e}", src.display()))?;
    if !root.is_dir() {
        return Err(format!("{} n'est pas un dossier", root.display()));
    }
    fs::create_dir_all(out).map_err(|e| format!("{} : {e}", out.display()))?;
    let out = fs::canonicalize(out).map_err(|e| format!("{} : {e}", out.display()))?;
    if out == root {
        return Err("le dossier de sortie doit être différent du dossier du site".to_owned());
    }
    let mut report = Report {
        out: out.clone(),
        ..Default::default()
    };

    let mut files = Vec::new();
    walk(&root, &root, &out, &mut files).map_err(|e| e.to_string())?;
    files.sort();
    let sources: Vec<PathBuf> = files
        .into_iter()
        .filter(|p| p != Path::new(SITE) && p != Path::new(MENU))
        .collect();
    if sources.is_empty() {
        return Err(format!("aucun document .crac dans {}", root.display()));
    }

    // Les pages, lues une fois : brouillons et documents chiffrés écartés.
    let mut docs: BTreeMap<PathBuf, Document> = BTreeMap::new();
    for source in &sources {
        if let Some(doc) = read_doc(&root, source, &mut report.warnings)
            && !PageOptions::read(&doc).draft
        {
            docs.insert(source.clone(), doc);
        }
    }
    let site =
        read_doc(&root, Path::new(SITE), &mut report.warnings).unwrap_or_else(Document::empty);
    let menu =
        read_doc(&root, Path::new(MENU), &mut report.warnings).unwrap_or_else(Document::empty);
    let settings = Settings::read(&site);
    let theme = match settings.theme.as_deref() {
        Some(id) => Theme::from_id(id).unwrap_or_else(|| {
            report
                .warnings
                .push(format!("{SITE} : thème « {id} » introuvable"));
            current
        }),
        None => current,
    };
    let nav = html::nav_items(&menu);
    // Dossiers liés, et leurs sous-dossiers : chacun a sa page de liste.
    let listed = listed_dirs(&root, &docs, &[&menu, &site]);
    let mut pages: HashSet<PathBuf> = docs.keys().cloned().collect();
    pages.extend(listed.iter().map(|d| d.join(INDEX)));
    if !pages.contains(Path::new(INDEX)) {
        report.warnings.push(format!(
            "pas de {INDEX} : le site n'a pas de page d'accueil (index.html)"
        ));
    }
    let mut footer_doc = site.clone();
    footer_doc.title.clear();

    let mut ctx = Ctx {
        root: root.clone(),
        out: out.clone(),
        pages,
        written: HashSet::new(),
        warnings: Vec::new(),
        count: 0,
    };

    // Feuille de style : celle de `@site.css`, ou produite, suivie du
    // `style.css` du site : à égalité, ses règles l'emportent.
    let css = match &settings.css {
        Some(path) => match ctx.copy_inside(Path::new(""), path, SITE) {
            Some(rel) => rel,
            None => STYLE.into(),
        },
        None => {
            let mut css = html::stylesheet(&theme.colors()).into_bytes();
            let own = root.join(STYLE);
            if own.is_file() {
                match fs::read(&own) {
                    Ok(rules) => {
                        css.extend_from_slice(b"\n/* style.css du site. */\n");
                        css.extend_from_slice(&rules);
                    }
                    Err(e) => ctx.warnings.push(format!("{STYLE} : {e}")),
                }
            }
            ctx.write(Path::new(STYLE), &css);
            STYLE.into()
        }
    };

    // Fichiers facultatifs de la racine, recopiés s'ils existent.
    let mut optional = |name: &str| {
        root.join(name)
            .is_file()
            .then(|| ctx.copy_inside(Path::new(""), name, SITE))
            .flatten()
    };
    let script = optional(SCRIPT);
    let icons: Vec<(PathBuf, &str)> = FAVICONS
        .iter()
        .filter_map(|&(name, mime)| Some((optional(name)?, mime)))
        .collect();

    // Les pages des documents, puis celles des dossiers listés qui n'ont
    // pas d'index.crac.
    let mut jobs: Vec<(PathBuf, Document)> = docs
        .iter()
        .map(|(rel, doc)| (rel.clone(), doc.clone()))
        .collect();
    for dir in &listed {
        let index = dir.join(INDEX);
        if !docs.contains_key(&index) {
            let mut doc = Document::empty();
            doc.title = match dir.file_name() {
                Some(name) => name.to_string_lossy().into_owned(),
                None => site.title.clone(),
            };
            jobs.push((index, doc));
        }
    }
    for (source, doc) in &jobs {
        let options = PageOptions::read(doc);
        let target = source.with_extension("html");
        let depth = target.components().count() - 1;
        let dir = source.parent().unwrap_or(Path::new("")).to_path_buf();
        let mut here = Here {
            ctx: &mut ctx,
            dir: dir.clone(),
            depth,
            page: source.clone(),
            name: source.display().to_string(),
        };
        let mut main = html::body(doc, options.toc, &mut here);
        // Page d'un dossier listé : son texte est le chapeau de la liste.
        if source.file_name() == Some(INDEX.as_ref()) && listed.contains(&dir) {
            let entries = listing(&root, &docs, &listed, &dir, depth);
            main.push_str(&html::listing(&entries));
        }
        here.dir = PathBuf::new();
        here.name = MENU.to_owned();
        let nav = html::nav(&nav, &mut here);
        here.name = SITE.to_owned();
        let footer = html::body(&footer_doc, false, &mut here);
        // Le titre du site mène toujours à l'accueil, même pas encore écrit
        // (un avertissement signale l'absence d'index.crac).
        let home = Some(href(depth, Path::new("index.html")));
        let css = href(depth, &css);
        let script = script.as_deref().map(|s| href(depth, s));
        let icons: Vec<(String, &str)> = icons
            .iter()
            .map(|(rel, mime)| (href(depth, rel), *mime))
            .collect();
        let title = if doc.title.is_empty() {
            source
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else {
            doc.title.clone()
        };
        let text = html::page(&html::Page {
            lang: &settings.lang,
            site_title: &site.title,
            home: home.as_deref(),
            title: &title,
            css: html::Css::Link(&css),
            script: script.as_deref(),
            icons: &icons,
            nav: &nav,
            main: &main,
            footer: &footer,
        });
        ctx.write(&target, text.as_bytes());
        report.pages += 1;
    }
    // Les avertissements du menu et du pied de page se répètent à chaque
    // page : une seule fois chacun.
    let mut seen = HashSet::new();
    report
        .warnings
        .extend(ctx.warnings.into_iter().filter(|w| seen.insert(w.clone())));
    report.written = ctx.count;
    Ok(report)
}

/// Ce que désigne `crac://path` lu dans un document du dossier `dir` :
/// le document, relatif à la racine, ou pour un dossier sa page
/// `index.crac` ; et si c'est un dossier. `None` : hors du site.
fn crac_target(root: &Path, dir: &Path, path: &str) -> Option<(PathBuf, bool)> {
    let home = match (path.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => Some(PathBuf::from(home).join(rest)),
        _ => None,
    };
    let path = home.as_deref().unwrap_or(Path::new(path));
    let rel = if path.is_absolute() {
        normalize(path)?.strip_prefix(root).ok()?.to_path_buf()
    } else {
        normalize(&dir.join(path))?
    };
    if root.join(&rel).is_dir() {
        Some((rel.join(INDEX), true))
    } else {
        Some((rel, false))
    }
}

/// Page de liste d'un dossier du site que désigne `target`, lien `crac://`
/// ou `file://` (Cracotte ouvre un dossier par `file://`) lu dans un
/// document du dossier `dir` : `dossier/index.crac`.
fn folder_target(root: &Path, dir: &Path, target: &str) -> Option<PathBuf> {
    let target = target.trim();
    let path = target
        .strip_prefix("crac://")
        .or_else(|| target.strip_prefix("file://"))?;
    match crac_target(root, dir, path)? {
        (index, true) => Some(index),
        _ => None,
    }
}

/// Dossiers qui ont une page de liste : ceux qu'un lien désigne (dans une
/// page, le menu ou le pied de page), et leurs sous-dossiers qui ont des
/// pages, de proche en proche (la liste d'un dossier mène aux siens).
fn listed_dirs(
    root: &Path,
    docs: &BTreeMap<PathBuf, Document>,
    shared: &[&Document],
) -> BTreeSet<PathBuf> {
    let mut listed = BTreeSet::new();
    let documents = docs
        .iter()
        .map(|(rel, doc)| (rel.parent().unwrap_or(Path::new("")), doc))
        .chain(shared.iter().map(|doc| (Path::new(""), *doc)));
    for (dir, doc) in documents {
        for block in &doc.blocks {
            for link in &block.links {
                if let Some(index) = folder_target(root, dir, &link.target) {
                    listed.insert(index.parent().unwrap_or(Path::new("")).to_path_buf());
                }
            }
        }
    }
    let mut queue: Vec<PathBuf> = listed.iter().cloned().collect();
    while let Some(dir) = queue.pop() {
        for page in docs.keys() {
            let Ok(inside) = page.strip_prefix(&dir) else {
                continue;
            };
            let mut parts = inside.components();
            if let (Some(first), Some(_)) = (parts.next(), parts.next()) {
                let sub = dir.join(first);
                if listed.insert(sub.clone()) {
                    queue.push(sub);
                }
            }
        }
    }
    listed
}

/// Date d'une page dans les listes : son `@page.date` (`2026-12-08`,
/// `<2026-12-08 Tue>`, `8/12/2026`…), sinon la date de modification de son
/// fichier. Une date écrite qui ne se lit pas est gardée telle quelle.
fn page_date(root: &Path, rel: &Path, doc: &Document) -> (Option<Date>, Option<String>) {
    if let Some((_, value)) = keys(doc, "page")
        .into_iter()
        .find(|(k, v)| k == "date" && !v.is_empty())
    {
        let read = Timestamp::parse(&value)
            .map(|(t, _)| t.date)
            .or_else(|| date::read_input(&value, Date::today()).ok().map(|t| t.date));
        return match read {
            Some(day) => (Some(day), None),
            None => (None, Some(value)),
        };
    }
    let modified = fs::metadata(root.join(rel))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| date::local_date(d.as_secs() as i64));
    (modified, None)
}

/// La liste du dossier `dir`, pour une page à `depth` dossiers de la
/// racine : ses sous-dossiers d'abord, par titre, puis ses pages, de la
/// plus récente à la plus ancienne.
fn listing(
    root: &Path,
    docs: &BTreeMap<PathBuf, Document>,
    listed: &BTreeSet<PathBuf>,
    dir: &Path,
    depth: usize,
) -> Vec<html::ListEntry> {
    let title = |rel: &Path, doc: &Document| {
        if doc.title.trim().is_empty() {
            rel.file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else {
            doc.title.clone()
        }
    };
    let mut folders = Vec::new();
    for sub in listed.iter().filter(|d| d.parent() == Some(dir)) {
        let index = sub.join(INDEX);
        let (date, note) = match docs.get(&index) {
            Some(doc) => page_date(root, &index, doc),
            // La plus récente de ses pages.
            None => (
                docs.iter()
                    .filter(|(rel, _)| rel.starts_with(sub))
                    .filter_map(|(rel, doc)| page_date(root, rel, doc).0)
                    .max(),
                None,
            ),
        };
        folders.push(html::ListEntry {
            title: match docs.get(&index) {
                Some(doc) if !doc.title.trim().is_empty() => doc.title.clone(),
                _ => sub
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            },
            href: href(depth, &sub.join("index.html")),
            date,
            note,
            folder: true,
        });
    }
    folders.sort_by_key(|e| e.title.to_lowercase());
    let mut pages: Vec<html::ListEntry> = docs
        .iter()
        .filter(|(rel, _)| rel.parent() == Some(dir) && rel.file_name() != Some(INDEX.as_ref()))
        .map(|(rel, doc)| {
            let (date, note) = page_date(root, rel, doc);
            html::ListEntry {
                title: title(rel, doc),
                href: href(depth, &rel.with_extension("html")),
                date,
                note,
                folder: false,
            }
        })
        .collect();
    pages.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| a.title.cmp(&b.title)));
    folders.extend(pages);
    folders
}

/// Réglages de `site.crac`.
struct Settings {
    lang: String,
    theme: Option<String>,
    css: Option<String>,
    deploy: Option<String>,
    domain: Option<String>,
}

impl Settings {
    fn read(site: &Document) -> Self {
        let mut out = Self {
            lang: "fr".to_owned(),
            theme: None,
            css: None,
            deploy: None,
            domain: None,
        };
        for (key, value) in keys(site, "site") {
            match key.as_str() {
                "lang" if !value.is_empty() => out.lang = value,
                "theme" if !value.is_empty() => out.theme = Some(value),
                "css" if !value.is_empty() => out.css = Some(value),
                "deploy" if !value.is_empty() => out.deploy = Some(value),
                "domain" if !value.is_empty() => out.domain = Some(value),
                _ => {}
            }
        }
        out
    }
}

/// `@page.toc`, `@page.draft`.
#[derive(Default)]
pub struct PageOptions {
    pub toc: bool,
    draft: bool,
}

impl PageOptions {
    pub fn read(doc: &Document) -> Self {
        let mut out = Self::default();
        for (key, value) in keys(doc, "page") {
            let on = !matches!(value.as_str(), "no" | "false" | "off");
            match key.as_str() {
                "toc" => out.toc = on,
                "draft" => out.draft = on,
                _ => {}
            }
        }
        out
    }
}

/// Clefs des instructions `@name.clef valeur` du document.
fn keys(doc: &Document, name: &str) -> Vec<(String, String)> {
    doc.blocks
        .iter()
        .filter(|b| matches!(b.kind, crate::document::Kind::Directive { .. }))
        .map(|b| Instruction::read(&b.text))
        .filter(|i| i.name == name)
        .flat_map(|i| i.keys)
        .collect()
}

/// Les `.crac` sous `dir`, relatifs à `root` ; ni dossiers cachés, ni le
/// dossier de sortie, ni liens symboliques vers des dossiers (boucles).
fn walk(root: &Path, dir: &Path, out: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if path != out {
                walk(root, &path, out, files)?;
            }
        } else if path.extension().is_some_and(|e| e == crate::EXTENSION)
            && path.is_file()
            && let Ok(rel) = path.strip_prefix(root)
        {
            files.push(rel.to_path_buf());
        }
    }
    Ok(())
}

/// Le document `rel` du site, s'il existe et se lit.
fn read_doc(root: &Path, rel: &Path, warnings: &mut Vec<String>) -> Option<Document> {
    let path = root.join(rel);
    if !path.is_file() {
        return None;
    }
    match fs::read_to_string(&path) {
        Ok(text) if crate::is_encrypted(&text) => {
            warnings.push(format!("{} : document chiffré, non publié", rel.display()));
            None
        }
        Ok(text) => Some(crate::parse(&text)),
        Err(e) => {
            warnings.push(format!("{} : {e}", rel.display()));
            None
        }
    }
}

/// État de la publication.
struct Ctx {
    root: PathBuf,
    out: PathBuf,
    /// Documents publiables, relatifs au dossier du site.
    pages: HashSet<PathBuf>,
    /// Fichiers déjà écrits (relatifs à la sortie) : une image de plusieurs
    /// pages ne s'écrit qu'une fois.
    written: HashSet<PathBuf>,
    warnings: Vec<String>,
    /// Fichiers réellement écrits (changés).
    count: usize,
}

impl Ctx {
    /// Écrit `data` en `rel` dans la sortie, une fois par publication, et
    /// seulement s'il a changé.
    fn write(&mut self, rel: &Path, data: &[u8]) {
        if !self.written.insert(rel.to_path_buf()) {
            return;
        }
        match write_if_changed(&self.out.join(rel), data) {
            Ok(true) => self.count += 1,
            Ok(false) => {}
            Err(e) => self.warnings.push(format!("{} : {e}", rel.display())),
        }
    }

    /// Recopie le fichier `path` (relatif au dossier `dir` d'un document du
    /// site) à la même place dans la sortie ; son chemin relatif au site, ou
    /// `None` s'il manque ou sort du site.
    fn copy_inside(&mut self, dir: &Path, path: &str, from: &str) -> Option<PathBuf> {
        let full = picture::resolve(path, Some(&self.root.join(dir)));
        let Ok(full) = fs::canonicalize(&full) else {
            self.warnings
                .push(format!("{from} : fichier introuvable : {path}"));
            return None;
        };
        let Some(rel) = full.strip_prefix(&self.root).ok().map(Path::to_path_buf) else {
            self.warnings
                .push(format!("{from} : fichier hors du site : {path}"));
            return None;
        };
        if !full.is_file() || full.starts_with(&self.out) {
            self.warnings
                .push(format!("{from} : pas un fichier du site : {path}"));
            return None;
        }
        match fs::read(&full) {
            Ok(data) => {
                self.write(&rel, &data);
                Some(rel)
            }
            Err(e) => {
                self.warnings.push(format!("{from} : {path} : {e}"));
                None
            }
        }
    }
}

/// Le site vu d'une page : cibles relatives au dossier `dir` du document
/// qui les contient, liens écrits pour une page à `depth` dossiers de la
/// racine.
struct Here<'a> {
    ctx: &'a mut Ctx,
    dir: PathBuf,
    depth: usize,
    /// Document de la page (menu : entrée en évidence).
    page: PathBuf,
    /// Document lu, pour les avertissements.
    name: String,
}

impl Here<'_> {
    fn warn(&mut self, message: String) {
        self.ctx.warnings.push(format!("{} : {message}", self.name));
    }

    /// Document du site que désigne `crac://chemin` (relatif à la racine).
    /// Un dossier désigne sa page de liste, `dossier/index.crac`.
    fn crac(&self, path: &str) -> Option<PathBuf> {
        crac_target(&self.ctx.root, &self.dir, path).map(|(rel, _)| rel)
    }
}

impl Resolve for Here<'_> {
    fn link(&mut self, target: &str) -> Option<String> {
        let target = target.trim();
        if ["http://", "https://", "mailto:"]
            .iter()
            .any(|p| target.starts_with(p))
        {
            return Some(target.to_owned());
        }
        if target.starts_with("doc://") {
            return None;
        }
        if let Some(path) = target.strip_prefix("crac://") {
            let Some(rel) = self.crac(path) else {
                self.warn(format!("lien hors du site : {target}"));
                return None;
            };
            if !self.ctx.pages.contains(&rel) {
                self.warn(format!("lien vers une page absente : {target}"));
            }
            return Some(href(self.depth, &rel.with_extension("html")));
        }
        if let Some(path) = target.strip_prefix("file://") {
            // Un dossier du site : sa page de liste, comme `crac://`.
            if let Some(index) = folder_target(&self.ctx.root, &self.dir, target) {
                return Some(href(self.depth, &index.with_extension("html")));
            }
            let dir = self.dir.clone();
            let name = self.name.clone();
            let rel = self.ctx.copy_inside(&dir, path, &name)?;
            return Some(href(self.depth, &rel));
        }
        self.warn(format!("lien non reconnu : {target}"));
        None
    }

    fn image(&mut self, doc: &Document, picture: &Picture) -> Option<Img> {
        let (rel, data) = match picture.source.as_ref()? {
            Source::Embedded(name) => {
                let Some(blob) = doc.blobs.get(name) else {
                    self.warn(format!("image intégrée sans données : {name}"));
                    return None;
                };
                let rel = image_name(&blob.data, &blob.mime);
                self.ctx.write(&rel, &blob.data);
                (rel, blob.data.to_vec())
            }
            Source::File(path) => {
                let full = picture::resolve(path, Some(&self.ctx.root.join(&self.dir)));
                match fs::canonicalize(&full).and_then(|f| fs::read(&f).map(|d| (f, d))) {
                    Ok((full, data)) => match full.strip_prefix(&self.ctx.root) {
                        // Dans le site : à la même place.
                        Ok(rel) if !full.starts_with(&self.ctx.out) => {
                            let rel = rel.to_path_buf();
                            self.ctx.write(&rel, &data);
                            (rel, data)
                        }
                        // Ailleurs : avec les images intégrées.
                        _ => {
                            let mime = picture::probe(&data).map(|(m, _)| m).unwrap_or("");
                            let rel = image_name(&data, mime);
                            self.ctx.write(&rel, &data);
                            (rel, data)
                        }
                    },
                    Err(e) => {
                        self.warn(format!("image introuvable : {path} ({e})"));
                        return None;
                    }
                }
            }
        };
        let size = picture
            .size
            .or_else(|| picture::probe(&data).ok().map(|(_, size)| size));
        Some(Img {
            src: href(self.depth, &rel),
            size,
        })
    }

    fn is_current(&mut self, target: &str) -> bool {
        let folder = folder_target(&self.ctx.root, &self.dir, target);
        folder
            .or_else(|| {
                target
                    .trim()
                    .strip_prefix("crac://")
                    .and_then(|p| self.crac(p))
            })
            .is_some_and(|rel| rel == self.page)
    }

    fn contains_current(&mut self, target: &str) -> bool {
        folder_target(&self.ctx.root, &self.dir, target)
            .and_then(|index| index.parent().map(Path::to_path_buf))
            // La racine contient tout : son entrée ne reste pas en gras.
            .is_some_and(|folder| !folder.as_os_str().is_empty() && self.page.starts_with(&folder))
    }
}

/// `images/<empreinte>.<ext>` : un nom tiré du contenu, le même d'une
/// publication à l'autre tant que l'image ne change pas, et qui ne mêle
/// pas deux `img1` de deux documents.
fn image_name(data: &[u8], mime: &str) -> PathBuf {
    let ext = match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        _ => "bin",
    };
    Path::new(IMAGES).join(format!("{:016x}.{ext}", fnv1a(data)))
}

/// Empreinte FNV-1a sur 64 bits : stable d'une version de Rust à l'autre
/// (ce que `DefaultHasher` ne promet pas).
fn fnv1a(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// `..` et `.` résolus sans toucher au disque ; `None` si l'on sort de la
/// racine (chemin relatif) .
fn normalize(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            other => out.push(other),
        }
    }
    Some(out)
}

/// Lien vers `rel` (relatif à la racine) depuis une page à `depth`
/// dossiers de la racine, encodé pour une URL.
fn href(depth: usize, rel: &Path) -> String {
    let path = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/");
    "../".repeat(depth) + &url_path(&path)
}

/// `path` encodé pour une URL (`/` gardés).
pub fn url_path(path: &str) -> String {
    let mut out = String::new();
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// Écrit `data` dans `path` s'il a changé (temporaire puis renommage) ;
/// `true` s'il a été écrit.
pub fn write_if_changed(path: &Path, data: &[u8]) -> io::Result<bool> {
    if fs::read(path).is_ok_and(|old| old == data) {
        return Ok(false);
    }
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    let temp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(data)?;
        file.sync_all()?;
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result.map(|()| true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dossier temporaire propre au test.
    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cracotte-site-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Un PNG d'un pixel, de la couleur `shade`.
    fn png(shade: u8) -> Vec<u8> {
        let mut data = Vec::new();
        image::RgbImage::from_pixel(1, 1, image::Rgb([shade, 0, 0]))
            .write_to(
                &mut std::io::Cursor::new(&mut data),
                image::ImageFormat::Png,
            )
            .unwrap();
        data
    }

    fn embedded(name: &str, data: &[u8]) -> String {
        format!(
            "@image.embed {name}\n\n@data {name} image/png\n{}\n",
            picture::encode_base64(data).join("\n")
        )
    }

    fn files_in(dir: &Path) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = fs::read_dir(dir)
            .map(|d| d.map(|e| e.unwrap().path()).collect())
            .unwrap_or_default();
        out.sort();
        out
    }

    #[test]
    fn the_site_says_where_it_goes_online() {
        let src = temp("deploy");
        let read = |text: &str| {
            fs::write(src.join(SITE), text).unwrap();
            deployment(&src)
        };
        assert!(read("@title Mon site").unwrap_err().contains("site.deploy"));
        let site = read("@title Mon site\n@site.deploy git@github.com:Moi/notes.git").unwrap();
        assert_eq!(site.url().unwrap(), "https://moi.github.io/notes/");
        assert_eq!(
            site.pages_settings().unwrap(),
            "https://github.com/Moi/notes/settings/pages"
        );
        let site = read("@site.deploy https://github.com/moi/moi.github.io").unwrap();
        assert_eq!(site.url().unwrap(), "https://moi.github.io/");
        let site =
            read("@site.deploy git@github.com:moi/notes.git\n@site.domain exemple.org").unwrap();
        assert_eq!(site.url().unwrap(), "https://exemple.org/");
        // Ailleurs que sur GitHub, l'adresse ne se devine pas.
        let site = read("@site.deploy moi@serveur:site.git").unwrap();
        assert_eq!((site.url(), site.pages_settings()), (None, None));
        for bad in [
            "ext::sh -c x",
            "ext::sh",
            "/tmp/depot.git",
            "file:///tmp/depot.git",
            "--upload-pack=x@y:z",
            "https://jeton@github.com/moi/notes.git",
        ] {
            assert!(read(&format!("@site.deploy {bad}")).is_err(), "{bad}");
        }
        assert!(read("@site.deploy a@b:c\n@site.domain pas/bon").is_err());
        let _ = fs::remove_dir_all(&src);
    }

    #[test]
    fn a_folder_becomes_a_site() {
        let src = temp("site");
        fs::write(
            src.join(SITE),
            "@title Mon site\n@site.lang en\n\nPied de [page](crac://index.crac).",
        )
        .unwrap();
        fs::write(
            src.join(MENU),
            "* [Accueil](crac://index.crac)\n* [Notes](crac://notes/une.crac)\n",
        )
        .unwrap();
        fs::write(
            src.join(INDEX),
            "@title Bienvenue\n\nVoir [une note](crac://notes/une.crac).",
        )
        .unwrap();
        fs::create_dir(src.join("notes")).unwrap();
        fs::write(
            src.join("notes/une.crac"),
            "Retour à [l'accueil](crac://../index.crac), [rien](crac://absent.crac).",
        )
        .unwrap();
        fs::write(
            src.join("notes/brouillon.crac"),
            "@page.draft\n\nPas encore.",
        )
        .unwrap();
        let out = src.join(OUTPUT);
        let report = build(&src, &out, Theme::Emacs).unwrap();
        assert_eq!(report.pages, 2);
        let index = fs::read_to_string(out.join("index.html")).unwrap();
        assert!(index.contains("<html lang=\"en\">"));
        assert!(index.contains("<title>Bienvenue — Mon site</title>"));
        assert!(index.contains("<a href=\"index.html\" aria-current=\"page\">Accueil</a>"));
        assert!(index.contains("<a href=\"notes/une.html\">une note</a>"));
        assert!(index.contains("<footer>\n<p>Pied de <a href=\"index.html\">page</a>.</p>"));
        assert!(index.contains("<p class=\"site\"><a href=\"index.html\">Mon site</a></p>"));
        let une = fs::read_to_string(out.join("notes/une.html")).unwrap();
        assert!(une.contains("<link rel=\"stylesheet\" href=\"../style.css\">"));
        assert!(une.contains("<a href=\"../index.html\">l'accueil</a>"));
        assert!(une.contains("<a href=\"../notes/une.html\" aria-current=\"page\">Notes</a>"));
        assert!(!out.join("notes/brouillon.html").exists());
        assert!(!out.join("site.html").exists() && !out.join("menu.html").exists());
        assert!(out.join(STYLE).is_file());
        assert_eq!(
            report.warnings,
            ["notes/une.crac : lien vers une page absente : crac://absent.crac"]
        );
        // Rien n'a changé : rien n'est réécrit, et la sortie n'est pas
        // publiée à son tour.
        let again = build(&src, &out, Theme::Emacs).unwrap();
        assert_eq!((again.pages, again.written), (2, 0));
        // Sans index.crac, pas d'accueil : on le dit.
        fs::remove_file(src.join(INDEX)).unwrap();
        let report = build(&src, &out, Theme::Emacs).unwrap();
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.starts_with("pas de index.crac"))
        );
        // Le titre du site mène quand même à l'accueil.
        let une = fs::read_to_string(out.join("notes/une.html")).unwrap();
        assert!(une.contains("<p class=\"site\"><a href=\"../index.html\">Mon site</a></p>"));
        let _ = fs::remove_dir_all(&src);
    }

    #[test]
    fn the_style_is_the_theme_then_the_site_rules() {
        let src = temp("style");
        fs::write(src.join(INDEX), "Accueil.").unwrap();
        let out = src.join(OUTPUT);
        let style = |theme| {
            let report = build(&src, &out, theme).unwrap();
            let css = fs::read_to_string(out.join(STYLE)).unwrap();
            (css, report.warnings)
        };
        let of = |theme: Theme| html::stylesheet(&theme.colors());
        // Le thème actuel, sauf si le site choisit le sien.
        assert_eq!(style(Theme::Solaris).0, of(Theme::Solaris));
        fs::write(src.join(SITE), "@site.theme cde/classic").unwrap();
        assert_eq!(style(Theme::Solaris).0, of(Theme::Classic));
        fs::write(src.join(SITE), "@site.theme fluo").unwrap();
        let (css, warnings) = style(Theme::Solaris);
        assert_eq!(css, of(Theme::Solaris));
        assert_eq!(warnings, ["site.crac : thème « fluo » introuvable"]);
        // `style.css` s'ajoute après les règles du thème.
        fs::write(src.join(SITE), "").unwrap();
        fs::write(src.join(STYLE), "a { color: red; }\n").unwrap();
        let (css, _) = style(Theme::Emacs);
        assert!(css.starts_with(&of(Theme::Emacs)));
        assert!(css.ends_with("a { color: red; }\n"));
        // `@site.css` remplace tout.
        fs::write(src.join(SITE), "@site.css style.css").unwrap();
        assert_eq!(style(Theme::Emacs).0, "a { color: red; }\n");
        let _ = fs::remove_dir_all(&src);
    }

    #[test]
    fn a_script_is_loaded_only_if_the_site_has_one() {
        let src = temp("script");
        fs::create_dir(src.join("notes")).unwrap();
        fs::write(src.join("notes/une.crac"), "Une.").unwrap();
        let out = src.join(OUTPUT);
        let page = || {
            build(&src, &out, Theme::Emacs).unwrap();
            fs::read_to_string(out.join("notes/une.html")).unwrap()
        };
        assert!(!page().contains("<script"));
        fs::write(src.join(SCRIPT), "let a = 1;\n").unwrap();
        assert!(page().contains("<script src=\"../script.js\"></script>\n"));
        assert_eq!(
            fs::read_to_string(out.join(SCRIPT)).unwrap(),
            "let a = 1;\n"
        );
        let _ = fs::remove_dir_all(&src);
    }

    #[test]
    fn a_favicon_is_linked_only_if_the_site_has_one() {
        let src = temp("favicon");
        fs::create_dir(src.join("notes")).unwrap();
        fs::write(src.join("notes/une.crac"), "Une.").unwrap();
        let out = src.join(OUTPUT);
        let page = || {
            build(&src, &out, Theme::Emacs).unwrap();
            fs::read_to_string(out.join("notes/une.html")).unwrap()
        };
        assert!(!page().contains("rel=\"icon\""));
        fs::write(src.join("favicon.png"), png(1)).unwrap();
        fs::write(src.join("favicon.svg"), "<svg/>").unwrap();
        assert!(page().contains(concat!(
            "<link rel=\"icon\" type=\"image/png\" href=\"../favicon.png\">\n",
            "<link rel=\"icon\" type=\"image/svg+xml\" href=\"../favicon.svg\">\n",
        )));
        assert_eq!(fs::read(out.join("favicon.png")).unwrap(), png(1));
        assert!(out.join("favicon.svg").is_file());
        let _ = fs::remove_dir_all(&src);
    }

    #[test]
    fn a_link_to_a_folder_lists_its_pages() {
        let src = temp("folders");
        fs::write(src.join(SITE), "@title Site").unwrap();
        fs::write(src.join(MENU), "* [Notes](crac://notes)\n").unwrap();
        fs::write(
            src.join(INDEX),
            "Voir [les autres](crac://autres/) et [une note](crac://notes/a.crac).",
        )
        .unwrap();
        fs::create_dir_all(src.join("notes/vieux")).unwrap();
        fs::create_dir_all(src.join("autres")).unwrap();
        fs::write(
            src.join("notes/index.crac"),
            "@title Mes notes\n\nLe chapeau des notes.",
        )
        .unwrap();
        fs::write(
            src.join("notes/a.crac"),
            "@title Note A\n@page.date 2026-12-01\n\nA.",
        )
        .unwrap();
        fs::write(
            src.join("notes/b.crac"),
            "@title Note B\n@page.date <2026-12-05 Sat>\n\nB.",
        )
        .unwrap();
        fs::write(
            src.join("notes/c.crac"),
            "@title Note C\n@page.date un jour\n\nC.",
        )
        .unwrap();
        fs::write(src.join("notes/brouillon.crac"), "@page.draft\n\nNon.").unwrap();
        fs::write(src.join("notes/vieux/d.crac"), "@title Note D").unwrap();
        fs::write(src.join("autres/e.crac"), "E.").unwrap();
        let out = src.join(OUTPUT);
        let report = build(&src, &out, Theme::Emacs).unwrap();
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);

        let notes = fs::read_to_string(out.join("notes/index.html")).unwrap();
        // Le texte d'index.crac, puis la liste : sous-dossier d'abord, puis
        // les pages de la plus récente à la plus ancienne.
        let order = [
            "<h1>Mes notes</h1>",
            "Le chapeau des notes.",
            "<li class=\"folder\"><a href=\"../notes/vieux/index.html\">vieux</a> <time",
            "<a href=\"../notes/b.html\">Note B</a> <time datetime=\"2026-12-05\">sam. 5 déc. 2026</time>",
            "<a href=\"../notes/a.html\">Note A</a> <time datetime=\"2026-12-01\">",
            "<a href=\"../notes/c.html\">Note C</a> <span class=\"date\">un jour</span>",
        ];
        let mut at = 0;
        for part in order {
            let found = notes[at..]
                .find(part)
                .unwrap_or_else(|| panic!("{part}\n{notes}"));
            at += found + part.len();
        }
        assert!(!notes.contains("brouillon"));
        assert!(notes.contains("<a href=\"../notes/index.html\" aria-current=\"page\">Notes</a>"));
        // Sous-dossier : sa liste aussi ; dossier sans index.crac : une page
        // titrée de son nom.
        let vieux = fs::read_to_string(out.join("notes/vieux/index.html")).unwrap();
        assert!(vieux.contains("<h1>vieux</h1>") && vieux.contains("Note D"));
        let autres = fs::read_to_string(out.join("autres/index.html")).unwrap();
        assert!(autres.contains("<a href=\"../autres/e.html\">e</a> <time"));
        let index = fs::read_to_string(out.join("index.html")).unwrap();
        assert!(index.contains("<a href=\"autres/index.html\">les autres</a>"));
        assert!(index.contains("<a href=\"notes/index.html\">Notes</a>"));
        let _ = fs::remove_dir_all(&src);
    }

    #[test]
    fn a_file_link_to_a_folder_lists_it_too() {
        // Comme l'éditeur l'écrit pour un dossier : `file://projets`.
        let src = temp("file-folder");
        fs::write(src.join(SITE), "@title Site").unwrap();
        fs::write(src.join(MENU), "* [Projets](file://projets)\n").unwrap();
        fs::write(src.join(INDEX), "Accueil.").unwrap();
        fs::create_dir(src.join("projets")).unwrap();
        fs::write(
            src.join("projets/cracotte.crac"),
            "@title Cracotte\n\nUn projet.",
        )
        .unwrap();
        let out = src.join(OUTPUT);
        let report = build(&src, &out, Theme::Emacs).unwrap();
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        let index = fs::read_to_string(out.join("index.html")).unwrap();
        assert!(index.contains("<a href=\"projets/index.html\">Projets</a>"));
        let projets = fs::read_to_string(out.join("projets/index.html")).unwrap();
        assert!(projets.contains("<h1>projets</h1>"));
        assert!(projets.contains("<a href=\"../projets/cracotte.html\">Cracotte</a> <time"));
        assert!(projets.contains("aria-current=\"page\">Projets</a>"));
        // Sur une page du dossier, l'entrée reste en évidence.
        let cracotte = fs::read_to_string(out.join("projets/cracotte.html")).unwrap();
        assert!(
            cracotte
                .contains("<li class=\"current\"><a href=\"../projets/index.html\">Projets</a>")
        );
        assert!(!index.contains("class=\"current\""));
        let _ = fs::remove_dir_all(&src);
    }

    #[test]
    fn embedded_images_come_out_as_files_named_after_their_content() {
        let src = temp("images");
        let (red, dark) = (png(255), png(10));
        // Deux documents, chacun son `img1`, différents ; la même image
        // dans deux pages.
        fs::write(src.join("a.crac"), embedded("img1", &red)).unwrap();
        fs::write(src.join("b.crac"), embedded("img1", &dark)).unwrap();
        fs::write(src.join("c.crac"), embedded("img7", &red)).unwrap();
        let out = src.join(OUTPUT);
        build(&src, &out, Theme::Emacs).unwrap();
        let images = files_in(&out.join(IMAGES));
        assert_eq!(images.len(), 2, "{images:?}");
        let red_file = out.join(image_name(&red, "image/png"));
        assert_eq!(fs::read(&red_file).unwrap(), red);
        assert_eq!(
            fs::read(out.join(image_name(&dark, "image/png"))).unwrap(),
            dark
        );
        let a = fs::read_to_string(out.join("a.html")).unwrap();
        let name = red_file.file_name().unwrap().to_string_lossy();
        assert!(a.contains(&format!(
            "<img src=\"images/{name}\" alt=\"\" width=\"1\" height=\"1\">"
        )));
        let _ = fs::remove_dir_all(&src);
    }

    #[test]
    fn linked_files_are_copied_but_never_from_outside() {
        let src = temp("files");
        fs::create_dir(src.join("photos")).unwrap();
        fs::write(src.join("photos/chat.png"), png(1)).unwrap();
        fs::write(src.join("doc.pdf"), "pdf").unwrap();
        fs::write(
            src.join("page.crac"),
            "@image.file photos/chat.png\n@image.size 20x10\n\n[le pdf](file://doc.pdf) [dehors](file://../../etc/passwd)",
        )
        .unwrap();
        let out = src.join(OUTPUT);
        let report = build(&src, &out, Theme::Emacs).unwrap();
        let index = fs::read_to_string(out.join("page.html")).unwrap();
        assert!(
            index.contains("<img src=\"photos/chat.png\" alt=\"\" width=\"20\" height=\"10\">")
        );
        assert!(index.contains("<a href=\"doc.pdf\">le pdf</a> dehors"));
        assert!(out.join("photos/chat.png").is_file() && out.join("doc.pdf").is_file());
        let outside: Vec<&String> = report
            .warnings
            .iter()
            .filter(|w| w.contains("hors du site"))
            .collect();
        assert_eq!(outside.len(), 1, "{:?}", report.warnings);
        let _ = fs::remove_dir_all(&src);
    }

    #[test]
    fn hrefs_are_relative_and_encoded() {
        assert_eq!(href(0, Path::new("index.html")), "index.html");
        assert_eq!(
            href(2, Path::new("été/a b.html")),
            "../../%C3%A9t%C3%A9/a%20b.html"
        );
        assert_eq!(normalize(Path::new("a/../../b")), None);
        assert_eq!(normalize(Path::new("a/./../b")), Some(PathBuf::from("b")));
    }

    #[test]
    fn the_fingerprint_does_not_change() {
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn the_site_is_found_upwards() {
        let src = temp("root");
        fs::create_dir_all(src.join("a/b")).unwrap();
        fs::write(src.join(SITE), "").unwrap();
        assert_eq!(find_root(&src.join("a/b")), Some(src.clone()));
        let _ = fs::remove_dir_all(&src);
    }
}
