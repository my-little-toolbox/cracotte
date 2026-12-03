---
name: reglage-theme
description: Ajouter un réglage persistant ou une couleur de thème (tartan) à Cracotte.
---

# Réglages et couleurs

## Réglage persistant

1. Champ de `Settings` **et** `parse`/`serialize` dans
   `src/app/preferences.rs` (test dans le fichier).
2. Fichier : `$XDG_CONFIG_HOME/cracotte/` via `app/conf.rs` (écriture
   atomique, jamais de lien symbolique suivi). Sauvegarde : `save_settings`.
3. Documenter dans `manual/configuration.crac`.

## Couleur du document

1. Champ de `DocTheme` (`src/theme.rs`), valeurs egui clair/sombre, lu dans
   un composant `cracotte-*` (`color(...)`, `state(..., "selected")`).
2. Composant déclaré dans `tartan::COMPONENTS` (`../tartan`) et décrit dans
   les thèmes de `../tartan/themes` (cde/classic, cde/emacs).
3. Titre du composant dans `manual/configuration.crac` (test
   `the_manual_documents_every_component`).

## Habillage

Couleurs de l'interface : `Chrome` (`app/cde.rs`). Jamais de constante de
couleur. Toute zone qui défile : `app/scrollbar.rs`. Vérifier `cde/classic`,
`cde/emacs`, egui clair et sombre (skill `test-visuel`).
