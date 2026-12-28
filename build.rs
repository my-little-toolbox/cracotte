//! Intègre le manuel (`manual/*.crac`) au programme : l'aide s'affiche sans
//! fichier installé à côté. Écrit dans `OUT_DIR` la table lue par
//! `src/app/manual.rs`. Donne aussi au programme son commit, et s'il est une
//! version publiée (`src/app/version.rs`, `docs/versions.md`).

use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;
use std::{env, fs};

fn main() {
    let root =
        Path::new(&env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR")).join("manual");
    // Un dossier surveillé l'est avec tout son contenu.
    println!("cargo:rerun-if-changed={}", root.display());

    let mut out = String::from("pub static PAGES: &[(&str, &str)] = &[\n");
    for (name, path) in pages(&root) {
        writeln!(out, "    ({name:?}, include_str!({path:?})),").unwrap();
    }
    out.push_str("];\n");

    let target = Path::new(&env::var("OUT_DIR").expect("OUT_DIR")).join("manual.rs");
    fs::write(target, out).expect("écriture de manual.rs");

    // La bibliothèque seule (Wasabi) n'a pas à se recompiler à chaque commit.
    if env::var_os("CARGO_FEATURE_APP").is_some() {
        version();
    }
}

/// `CRACOTTE_COMMIT` : commit court, vide sans Git. `CRACOTTE_RELEASE` : `1`
/// si le commit porte l'étiquette `v` + version, vide sinon. Les mêmes
/// variables, données au lancement (`CRACOTTE_TAG` pour l'étiquette),
/// passent avant Git : l'AppImage se construit dans un conteneur sans lui.
fn version() {
    for name in ["CRACOTTE_COMMIT", "CRACOTTE_TAG"] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    // Un autre commit, une nouvelle étiquette. Un fichier absent
    // recompilerait à chaque fois.
    let watch = |file: &str| {
        let path = Path::new(".git").join(file);
        if path.exists() {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    };
    for file in ["HEAD", "packed-refs", "refs/tags"] {
        watch(file);
    }
    if let Some(head) = git(&["symbolic-ref", "-q", "HEAD"]) {
        watch(&head);
    }

    let given = |name| env::var(name).ok().filter(|v| !v.is_empty());
    let commit = given("CRACOTTE_COMMIT").or_else(|| git(&["rev-parse", "--short=7", "HEAD"]));
    let tag = given("CRACOTTE_TAG")
        .or_else(|| git(&["describe", "--exact-match", "--tags", "--match=v*", "HEAD"]));
    let version = env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    let release = tag.is_some_and(|tag| tag == format!("v{version}"));
    println!(
        "cargo:rustc-env=CRACOTTE_COMMIT={}",
        commit.unwrap_or_default()
    );
    println!(
        "cargo:rustc-env=CRACOTTE_RELEASE={}",
        if release { "1" } else { "" }
    );
}

/// Sortie d'une commande Git ; `None` sans Git, ou s'il échoue.
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    let text = String::from_utf8(out.stdout).ok()?.trim().to_owned();
    (out.status.success() && !text.is_empty()).then_some(text)
}

/// Pages `.crac` du dossier, triées : (nom sans extension, chemin absolu).
fn pages(dir: &Path) -> Vec<(String, String)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut pages: Vec<(String, String)> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && path.extension().is_some_and(|e| e == "crac"))
        .filter_map(|path| {
            let name = path.file_stem()?.to_str()?.to_owned();
            let full = path.canonicalize().ok()?.to_str()?.to_owned();
            Some((name, full))
        })
        .collect();
    pages.sort();
    pages
}
