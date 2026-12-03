---
name: ajouter-raccourci
description: Ajouter une commande à Cracotte avec son raccourci composé, son entrée de menu et sa page du manuel, sans casser les tests du clavier.
---

# Ajouter une commande et son raccourci

1. **Commande** : variante de `Command` (`src/app/mod.rs`), traitée dans
   `CracotteApp::run`. Toute modification de la structure du document passe
   par `ops.rs` (fonction pure, positions en caractères, test dans le même
   fichier) ; `editor.rs` ne fait que lire le clavier et appeler `ops`.
2. **Raccourci** : une ligne `bind((préfixe, touche), "Libellé", Menu::…,
   Command::…)` dans `BINDINGS` (`src/app/keymap.rs`), **seul endroit** :
   les menus en sont tirés. Nouveau préfixe : `PREFIXES` (lettre, domaine,
   page du manuel) et une page `manual/<page>.crac` listée dans
   `index.crac`.
3. **Interdits** : jamais de préfixe sur Ctrl+C, V, X, A, Z, Y ; pas de
   raccourci direct (Ctrl+S, Alt+flèche…) ; `h` est réservé à l'aide de
   chaque préfixe. Un préfixe peut reprendre une touche d'egui (Ctrl+K) :
   l'interception de `raw_input_hook` passe avant.
4. **Manuel** (même livraison) : dans la page du préfixe, un titre
   `** Ctrl+X y — Libellé` (libellé identique à `BINDINGS`) suivi de sa
   description en français. README : tableau des préfixes.
5. Vérifier : `cargo test keymap` (`every_chord_is_unique…`,
   `the_manual_documents_every_shortcut`), puis le skill `verifier-livrer`.
