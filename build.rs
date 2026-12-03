//! Intègre le manuel (`manual/*.crac`) au programme : l'aide s'affiche sans
//! fichier installé à côté. Écrit dans `OUT_DIR` la table lue par
//! `src/app/manual.rs`.

use std::fmt::Write as _;
use std::path::Path;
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
