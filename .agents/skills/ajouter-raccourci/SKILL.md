---
name: ajouter-raccourci
description: Ajouter une commande à Cracotte avec son raccourci composé, son entrée de menu et sa page du manuel, sans casser les tests du clavier.
---

# Ajouter une commande et son raccourci

1. **Commande** : variante de `Command`, traitée dans `CracotteApp::run`
   (`src/app/command.rs`, qui ne fait qu'aiguiller) ; la méthode va dans le
   module de son sujet (liste en tête de `src/app/mod.rs`). Toute modification de la structure du document passe
   par `ops.rs` (fonction pure, positions en caractères, test dans le même
   fichier) ; `editor.rs` ne fait que lire le clavier et appeler `ops`.
2. **Raccourci** : une ligne `bind((préfixe, touche), "Libellé", Menu::…,
   Command::…)` dans `BINDINGS` (`src/app/keymap.rs`), **seul endroit** :
   les menus en sont tirés. Nouveau préfixe : `PREFIXES` (lettre, domaine,
   page du manuel) et une page `manual/<page>.crac` listée dans
   `index.crac`. Synonymes pour la recherche d'actions (Ctrl+Espace) :
   `KEYWORDS`, même fichier.
   Commande sur un bloc, un lien, une date : l'ajouter aussi à
   `src/app/context_actions.rs` (menu contextuel, et tête de la recherche
   d'actions).
3. **Interdits** : jamais de préfixe sur Ctrl+C, V, X, A, Z, Y ; pas de
   raccourci direct (Ctrl+S, Alt+flèche… ; seules exceptions, déjà prises :
   Ctrl+flèches et Ctrl+Espace) ; `h` est réservé à l'aide de
   chaque préfixe. Un préfixe peut reprendre une touche d'egui (Ctrl+K) :
   l'interception de `raw_input_hook` passe avant.
4. **Manuel** (même livraison) : dans la page du préfixe, un titre
   `** Ctrl+X y — Libellé` (libellé identique à `BINDINGS`) suivi de sa
   description en français. README : tableau des préfixes.
5. **Essai** : un scénario dans `src/app/tests/` (`bench.chord("x y")`, puis
   `bench.is(…)`). `every_shortcut_works_everywhere` essaie déjà la commande
   sur chaque sorte de bloc, sans juger du résultat.
6. Vérifier : `cargo test keymap` (`every_chord_is_unique…`,
   `every_keyword_entry_names_a_shortcut`,
   `the_manual_documents_every_shortcut`), puis le skill `verifier-livrer`.
