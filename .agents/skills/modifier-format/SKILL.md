---
name: modifier-format
description: Ajouter ou modifier une syntaxe du format .crac (bloc, directive, lien) en gardant l'aller-retour lecture/écriture.
---

# Modifier le format `.crac`

Le fichier n'est qu'un format d'enregistrement : l'utilisateur ne le voit
jamais (WYSIWYG). Mots-clés (`@title`…) **en anglais**.

1. Modèle : `src/document.rs` (`Kind`, `Block`). Un bloc est identifié par
   `BlockId`, jamais par son indice.
2. Reconnaissance d'une ligne : `syntax::classify` (`src/syntax.rs`).
3. Lecture et écriture : `src/parse.rs` (`parse`, `serialize`). Liens :
   `Block::links` (positions en caractères), `[texte](cible)` n'existe que
   dans le fichier (`inline.rs`) ; toute modification de texte les fait
   suivre (`inline::adjust` ou `ops`).
4. Test obligatoire : enrichir `writing_then_reading_gives_the_same_document`
   (et `links_survive_…` pour les liens), et ajouter la syntaxe aux listes
   de `src/random_tests.rs` (lecture, écriture et modifications au hasard).
5. Apparence : tout ce qui se voit dans `style.rs` (même rendu dans
   l'éditeur et `render.rs`), couleurs dans `DocTheme` (skill
   `reglage-theme`).
6. Un nouveau `Kind` se traite aussi dans l'éditeur (`editor.rs`), le HTML
   (`html.rs`) et le PDF (`app/pdf/markup.rs`).
7. Même livraison : la page concernée de `docs/format/` (une nouvelle
   page est listée dans `docs/README.md` et `docs/format/README.md`),
   `exemples/demo.crac`, la page du manuel concernée.
8. La bibliothèque reste sans eframe : `cargo build --lib --no-default-features`.
