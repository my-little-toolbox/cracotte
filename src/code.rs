//! Blocs de code : langages connus et coloration syntaxique, sans
//! affichage. Les grammaires sont celles de Sublime Text, lues par
//! `syntect`, dans le jeu étendu de `two-face` (celui de `bat` : plus de
//! deux cents langages, assembleurs x86_64 et ARM compris). Les portées
//! qu'elles posent (`keyword.control`, `string.quoted`…) se ramènent à six
//! natures (`Token`), que colore le thème du document : l'éditeur, le rendu
//! (`style::code_job`) et le site (`html`) s'en servent.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, OnceLock};

use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxReference, SyntaxSet};

/// Nature d'un passage de code, qui donne sa couleur.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Token {
    Keyword,
    /// Type, classe, registre, variable, clef (`"nom":`), attribut.
    Type,
    String,
    Comment,
    /// Nombre, ou constante (`true`, `None`…).
    Number,
    /// Fonction (appel ou définition), étiquette d'assembleur.
    Function,
}

impl Token {
    pub const ALL: [Token; 6] = [
        Token::Keyword,
        Token::Type,
        Token::String,
        Token::Comment,
        Token::Number,
        Token::Function,
    ];

    /// Fin du nom de son composant de thème (`cracotte-code-keyword`).
    pub fn component(self) -> &'static str {
        match self {
            Token::Keyword => "keyword",
            Token::Type => "type",
            Token::String => "string",
            Token::Comment => "comment",
            Token::Number => "number",
            Token::Function => "function",
        }
    }

    /// Classe CSS du passage dans le HTML (`<span class="k">`).
    pub fn class(self) -> &'static str {
        match self {
            Token::Keyword => "k",
            Token::Type => "t",
            Token::String => "s",
            Token::Comment => "c",
            Token::Number => "n",
            Token::Function => "f",
        }
    }
}

/// Portées des grammaires → natures, de la plus précise à la plus large :
/// la première qui préfixe une portée du passage (de la plus intérieure à
/// la plus extérieure) l'emporte. `None` : texte ordinaire (opérateurs).
const SCOPES: &[(&str, Option<Token>)] = &[
    ("comment", Some(Token::Comment)),
    ("keyword.operator.word", Some(Token::Keyword)),
    ("keyword.operator", None),
    ("keyword", Some(Token::Keyword)),
    ("storage", Some(Token::Keyword)),
    ("support.function.directive", Some(Token::Keyword)),
    ("entity.name.tag", Some(Token::Keyword)),
    ("markup.heading", Some(Token::Keyword)),
    ("constant.language.register", Some(Token::Type)),
    ("constant.character.escape", Some(Token::String)),
    ("constant", Some(Token::Number)),
    ("support.constant", Some(Token::Number)),
    ("string", Some(Token::String)),
    ("markup.raw", Some(Token::String)),
    ("entity.name.function", Some(Token::Function)),
    ("entity.name.constant", Some(Token::Function)),
    ("entity.name.label", Some(Token::Function)),
    ("support.function", Some(Token::Function)),
    ("variable.function", Some(Token::Function)),
    ("support.macro", Some(Token::Function)),
    ("entity.name", Some(Token::Type)),
    ("entity.other.inherited-class", Some(Token::Type)),
    ("entity.other.attribute-name", Some(Token::Type)),
    ("support.type", Some(Token::Type)),
    ("support.class", Some(Token::Type)),
    ("variable.language", Some(Token::Keyword)),
    ("variable.other.readwrite.shell", Some(Token::Type)),
    ("variable.other.php", Some(Token::Type)),
    ("variable.parameter", None),
];

/// Grammaires, chargées une fois, au premier bloc de code.
fn syntaxes() -> &'static SyntaxSet {
    static SET: OnceLock<SyntaxSet> = OnceLock::new();
    SET.get_or_init(two_face::syntax::extra_newlines)
}

fn scopes() -> &'static [(Scope, Option<Token>)] {
    static TABLE: OnceLock<Vec<(Scope, Option<Token>)>> = OnceLock::new();
    TABLE.get_or_init(|| {
        SCOPES
            .iter()
            .filter_map(|(s, t)| Some((Scope::new(s).ok()?, *t)))
            .collect()
    })
}

/// Anciens noms, ou noms courants qu'aucune grammaire ne porte.
const ALIASES: &[(&str, &str)] = &[
    ("shell", "sh"),
    ("bash", "sh"),
    ("zsh", "sh"),
    ("console", "sh"),
    ("golang", "go"),
    ("python3", "py"),
    ("assembler", "asm"),
    ("assembly", "asm"),
    ("x86", "asm"),
    ("text", "txt"),
];

/// Noms choisis à la main, quand celui de la grammaire ne va pas (une
/// extension d'une lettre).
const PREFERRED: &[(&str, &str)] = &[("ARM Assembly", "arm")];

/// Un langage : son nom dans le fichier et son libellé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Language {
    /// Nom dans le fichier (`@code rust`), un mot en minuscules.
    pub name: String,
    /// Nom affiché (`Rust`, `x86_64 Assembly`).
    pub label: String,
    /// Autres noms reconnus (extensions de fichier : `rs`, `asm`…).
    pub aliases: Vec<String>,
}

/// Les langages connus, chacun avec sa grammaire, par libellé.
fn table() -> &'static [(Language, &'static SyntaxReference)] {
    static TABLE: OnceLock<Vec<(Language, &'static SyntaxReference)>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let word = |w: &str| {
            !w.is_empty()
                && w.chars()
                    .all(|c| c.is_alphanumeric() || "+#._-".contains(c))
        };
        let shown: Vec<&'static SyntaxReference> =
            syntaxes().syntaxes().iter().filter(|s| !s.hidden).collect();
        // Nom dans le fichier : d'abord le nom de la grammaire s'il tient en
        // un mot (`rust`, `c++`), puis la plus courte de ses extensions
        // (`asm` pour « x86_64 Assembly »), sinon ses mots reliés par `-` ;
        // jamais deux fois le même.
        let mut names: Vec<Option<String>> = vec![None; shown.len()];
        let mut taken = std::collections::HashSet::new();
        for (slot, s) in names.iter_mut().zip(&shown) {
            let preferred = PREFERRED.iter().find(|(label, _)| *label == s.name);
            let name = preferred.map_or_else(|| s.name.to_lowercase(), |(_, n)| (*n).to_owned());
            if word(&name) && taken.insert(name.clone()) {
                *slot = Some(name);
            }
        }
        for (slot, s) in names.iter_mut().zip(&shown) {
            if slot.is_some() {
                continue;
            }
            let mut exts: Vec<String> = s
                .file_extensions
                .iter()
                .map(|e| e.to_lowercase())
                .filter(|e| word(e))
                .collect();
            exts.sort_by_key(String::len);
            let joined = s
                .name
                .to_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .collect::<Vec<_>>()
                .join("-");
            *slot = exts
                .into_iter()
                .chain([joined])
                .find(|n| taken.insert(n.clone()));
        }
        let mut list: Vec<(Language, &'static SyntaxReference)> = names
            .into_iter()
            .zip(shown)
            .filter_map(|(name, s)| {
                let language = Language {
                    name: name?,
                    label: s.name.clone(),
                    aliases: s.file_extensions.iter().map(|e| e.to_lowercase()).collect(),
                };
                Some((language, s))
            })
            .collect();
        list.sort_by_key(|(l, _)| l.label.to_lowercase());
        list
    })
}

/// Le langage et la grammaire d'un nom (`rust`, `rs`, `asm`…), sans
/// distinction de casse.
fn entry(name: &str) -> Option<&'static (Language, &'static SyntaxReference)> {
    let name = name.trim().to_lowercase();
    if name.is_empty() {
        return None;
    }
    let name = ALIASES
        .iter()
        .find(|(alias, _)| *alias == name)
        .map_or(name.as_str(), |(_, to)| *to);
    let table = table();
    table.iter().find(|(l, _)| l.name == name).or_else(|| {
        let found = syntaxes().find_syntax_by_token(name)?;
        table.iter().find(|(_, s)| std::ptr::eq(*s, found))
    })
}

/// Tous les langages connus, par libellé.
pub fn languages() -> Vec<&'static Language> {
    table().iter().map(|(l, _)| l).collect()
}

/// Le langage de ce nom (ou d'un autre de ses noms).
pub fn find(name: &str) -> Option<&'static Language> {
    entry(name).map(|(l, _)| l)
}

/// Langages dont un nom commence par `start` (saisie du langage), le nom
/// exact d'abord, puis ceux dont le nom, un mot du libellé ou une
/// extension commence par `start`.
pub fn complete(start: &str) -> Vec<&'static Language> {
    let start = start.trim().to_lowercase();
    // Le nom exact, puis ceux des noms courants qui commencent pareil
    // (`assem` : `assembly`, l'assembleur x86_64, avant celui d'ARM).
    let mut found: Vec<&'static Language> = Vec::new();
    let usual = ALIASES
        .iter()
        .filter(|(alias, _)| !start.is_empty() && alias.starts_with(&start))
        .map(|(alias, _)| *alias);
    for name in std::iter::once(start.as_str()).chain(usual) {
        if let Some(language) = find(name).filter(|l| !found.iter().any(|f| f.name == l.name)) {
            found.push(language);
        }
    }
    let starts = |l: &Language| {
        l.name.starts_with(&start)
            || l.aliases.iter().any(|a| a.starts_with(&start))
            || l.label
                .to_lowercase()
                .split(|c: char| !c.is_alphanumeric() && c != '+' && c != '#')
                .any(|w| w.starts_with(&start))
    };
    found.extend(
        table()
            .iter()
            .map(|(l, _)| l)
            .filter(|l| !found.iter().any(|f| f.name == l.name) && starts(l))
            .collect::<Vec<_>>(),
    );
    found
}

/// Nom de langage tel qu'il s'écrit dans le fichier : celui d'un langage
/// connu s'il est l'un de ses noms (`rs` → `rust`), sinon le mot saisi, en
/// minuscules, sans espace (un langage inconnu s'affiche sans couleurs).
pub fn normalize(name: &str) -> String {
    match find(name) {
        Some(language) => language.name.clone(),
        None => name
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_lowercase(),
    }
}

/// Libellé d'un langage (`Rust`), ou le nom tel quel s'il est inconnu ;
/// vide sans langage.
pub fn label(name: &str) -> String {
    find(name).map_or_else(|| name.to_owned(), |l| l.label.clone())
}

/// Ce qu'insère Tab dans le bloc de code `text` en langage `lang` : une
/// tabulation ou des espaces, comme les lignes déjà indentées du bloc ;
/// sans elles, l'usage du langage (tabulation en Go et dans un Makefile,
/// deux espaces en JavaScript, HTML, YAML…, quatre sinon).
pub fn indent_unit(text: &str, lang: &str) -> String {
    let mut spaces = usize::MAX;
    for line in text.lines() {
        if line.starts_with('\t') {
            return "\t".to_owned();
        }
        let n = line.chars().take_while(|c| *c == ' ').count();
        if n > 0 && n < line.len() {
            spaces = spaces.min(n);
        }
    }
    if (2..=8).contains(&spaces) {
        return " ".repeat(spaces);
    }
    let name = normalize(lang);
    if ["go", "makefile", "make"].contains(&name.as_str()) {
        "\t".to_owned()
    } else if [
        "js",
        "javascript",
        "ts",
        "typescript",
        "tsx",
        "jsx",
        "html",
        "xml",
        "svg",
        "css",
        "scss",
        "sass",
        "less",
        "yaml",
        "json",
        "lua",
        "ruby",
        "sh",
        "vue",
        "dart",
        "nix",
        "haskell",
        "elixir",
        "ocaml",
    ]
    .contains(&name.as_str())
    {
        "  ".to_owned()
    } else {
        "    ".to_owned()
    }
}

/// Passages colorés d'un texte : octets, dans l'ordre, sans chevauchement.
pub type Spans = Arc<Vec<(Range<usize>, Token)>>;

/// Colorations déjà faites : la page se redessine à chaque image, le code
/// ne s'analyse qu'à chaque changement.
fn cache() -> &'static Mutex<HashMap<(u64, String), Spans>> {
    static CACHE: OnceLock<Mutex<HashMap<(u64, String), Spans>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// Passages colorés de `text` ; le reste est du texte ordinaire. Rien pour
/// un langage inconnu.
pub fn highlight(text: &str, lang: &str) -> Spans {
    use std::hash::{Hash, Hasher};
    let Some((_, syntax)) = entry(lang) else {
        return Spans::default();
    };
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    let key = (hasher.finish(), syntax.name.clone());
    if let Some(found) = cache().lock().ok().and_then(|c| c.get(&key).cloned()) {
        return found;
    }
    let spans = Spans::new(analyse(text, syntax));
    if let Ok(mut cache) = cache().lock() {
        // Assez pour tous les blocs d'une page et la frappe en cours.
        if cache.len() > 512 {
            cache.clear();
        }
        cache.insert(key, spans.clone());
    }
    spans
}

fn analyse(text: &str, syntax: &SyntaxReference) -> Vec<(Range<usize>, Token)> {
    let set = syntaxes();
    let mut state = ParseState::new(syntax);
    let mut stack = ScopeStack::new();
    let mut out: Vec<(Range<usize>, Token)> = Vec::new();
    let mut push = |range: Range<usize>, token: Option<Token>| {
        let Some(token) = token.filter(|_| !range.is_empty()) else {
            return;
        };
        match out.last_mut() {
            Some((last, t)) if *t == token && last.end == range.start => last.end = range.end,
            _ => out.push((range, token)),
        }
    };
    let mut start = 0;
    'lines: for piece in text.split_inclusive('\n') {
        // La grammaire attend des lignes finies par `\n`.
        let owned;
        let line = if piece.ends_with('\n') {
            piece
        } else {
            owned = format!("{piece}\n");
            &owned
        };
        let Ok(ops) = state.parse_line(line, set) else {
            // Grammaire en échec : le reste sans couleurs.
            break;
        };
        let mut at = 0;
        for (i, op) in ops {
            let i = i.min(piece.len());
            push(start + at..start + i, classify(&stack));
            if stack.apply(&op).is_err() {
                break 'lines;
            }
            at = i;
        }
        push(start + at..start + piece.len(), classify(&stack));
        start += piece.len();
    }
    // Les fins de ligne ne sont pas colorées (fond d'une recherche…).
    let mut split = Vec::with_capacity(out.len());
    for (range, token) in out {
        let mut from = range.start;
        for (i, _) in text[range.clone()].match_indices('\n') {
            let at = range.start + i;
            if at > from {
                split.push((from..at, token));
            }
            from = at + 1;
        }
        if range.end > from {
            split.push((from..range.end, token));
        }
    }
    split
}

/// Portées qui l'emportent sur toutes les autres du passage : une clef
/// reste une clef, même entre guillemets.
const KEYS: &[&str] = &["meta.mapping.key", "support.type.property-name"];

/// Nature d'un passage d'après ses portées (voir `SCOPES`).
fn classify(stack: &ScopeStack) -> Option<Token> {
    static KEY_SCOPES: OnceLock<Vec<Scope>> = OnceLock::new();
    let keys = KEY_SCOPES.get_or_init(|| KEYS.iter().filter_map(|k| Scope::new(k).ok()).collect());
    let scopes_here = stack.as_slice();
    let comment = Scope::new("comment").ok();
    if scopes_here
        .iter()
        .any(|s| keys.iter().any(|k| k.is_prefix_of(*s)))
        && !scopes_here
            .iter()
            .any(|s| comment.is_some_and(|c| c.is_prefix_of(*s)))
    {
        return Some(Token::Type);
    }
    for scope in stack.as_slice().iter().rev() {
        if let Some((_, token)) = scopes().iter().find(|(s, _)| s.is_prefix_of(*scope)) {
            return *token;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Passages d'une coloration, en texte : `(mot, nature)`.
    fn tokens(text: &str, lang: &str) -> Vec<(String, Token)> {
        highlight(text, lang)
            .iter()
            .map(|(r, t)| (text[r.clone()].to_owned(), *t))
            .collect()
    }

    fn has(found: &[(String, Token)], word: &str, token: Token) -> bool {
        found.iter().any(|(w, t)| w == word && *t == token)
    }

    #[test]
    fn rust_is_colored() {
        let found = tokens(
            "// salut\nfn main() {\n    let s: String = \"é\";\n    println!(\"{}\", 42);\n}",
            "rust",
        );
        assert!(has(&found, "// salut", Token::Comment), "{found:?}");
        assert!(has(&found, "fn", Token::Keyword), "{found:?}");
        assert!(has(&found, "main", Token::Function), "{found:?}");
        assert!(has(&found, "\"é\"", Token::String), "{found:?}");
        assert!(has(&found, "42", Token::Number), "{found:?}");
    }

    #[test]
    fn assembly_is_colored() {
        let found = tokens(
            "section .text\nglobal _start\n_start:\n    mov rax, 60 ; sortie\n    syscall\n",
            "asm",
        );
        assert!(has(&found, "mov", Token::Keyword), "{found:?}");
        assert!(has(&found, "rax", Token::Type), "{found:?}");
        assert!(has(&found, "60", Token::Number), "{found:?}");
        assert!(has(&found, "; sortie", Token::Comment), "{found:?}");
        assert!(has(&found, "_start", Token::Function), "{found:?}");
        assert!(!tokens("ldr r0, =msg @ ARM\n", "arm").is_empty());
        assert_eq!(normalize("arm"), "arm");
    }

    #[test]
    fn json_keys_differ_from_values() {
        let found = tokens("{\"nom\": \"Cracotte\", \"ok\": true}", "json");
        assert!(
            found
                .iter()
                .any(|(w, t)| w.contains("nom") && *t == Token::Type),
            "{found:?}"
        );
        assert!(has(&found, "true", Token::Number), "{found:?}");
    }

    #[test]
    fn spans_stay_inside_the_text() {
        for lang in ["rust", "python", "asm", "html", "c", "sh", "sql"] {
            for text in [
                "\"abc",
                "/* abc",
                "<a href=\"x",
                "'",
                "é\"\n",
                "1e",
                "<",
                "&",
                "",
                "\n\n",
            ] {
                let mut end = 0;
                for (range, _) in highlight(text, lang).iter() {
                    assert!(range.start >= end && range.start < range.end);
                    assert!(range.end <= text.len());
                    assert!(text.is_char_boundary(range.start) && text.is_char_boundary(range.end));
                    assert!(!text[range.clone()].contains('\n'));
                    end = range.end;
                }
            }
        }
    }

    #[test]
    fn every_language_has_a_name_that_finds_it_again() {
        assert!(languages().len() > 150, "{}", languages().len());
        let mut names: Vec<&str> = languages().iter().map(|l| l.name.as_str()).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count, "noms en double");
        for language in languages() {
            assert_eq!(
                normalize(&language.name),
                language.name,
                "{}",
                language.label
            );
            assert!(!language.name.contains(' '), "{}", language.name);
        }
    }

    #[test]
    fn names_aliases_and_unknown_languages() {
        assert_eq!(normalize("RS"), "rust");
        assert_eq!(normalize("python"), "python");
        assert_eq!(normalize("shell"), normalize("sh"));
        assert_eq!(normalize("nasm"), "asm");
        assert_eq!(normalize("Cobolx 85"), "cobolx");
        assert_eq!(label("cobolx"), "cobolx");
        assert!(highlight("MOVE A TO B.", "cobolx").is_empty());
        assert_eq!(complete("py")[0].name, "python");
        assert_eq!(complete("assem")[0].name, "asm");
        assert!(complete("assem").iter().any(|l| l.name == "arm"));
        assert_eq!(complete("").len(), languages().len());
    }

    #[test]
    fn indentation_follows_the_block_then_the_language() {
        assert_eq!(indent_unit("", "go"), "\t");
        assert_eq!(indent_unit("", "js"), "  ");
        assert_eq!(indent_unit("", "rust"), "    ");
        assert_eq!(indent_unit("a\n  b\n    c", "rust"), "  ");
        assert_eq!(indent_unit("a\n\tb", "python"), "\t");
    }
}
