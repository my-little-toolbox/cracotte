---
name: reglage-theme
description: Ajouter un réglage persistant ou une couleur de thème à Cracotte.
---

# Réglages et couleurs

## Réglage persistant

1. Champ de `Settings` **et** `parse`/`serialize` dans
   `src/app/preferences.rs` (test dans le fichier).
2. Fichier : `$XDG_CONFIG_HOME/cracotte/` via `app/conf.rs` (écriture
   atomique, jamais de lien symbolique suivi). Sauvegarde : `save_settings`.
3. Documenter dans `manual/configuration.crac`.

## Couleur du document

1. Champ de `DocTheme` (`src/theme.rs`), avec sa valeur dans `CLASSIC`,
   `EMACS`, `SOLARIS` (les trois thèmes) et `from_visuals` (couleurs d'une
   application qui intègre le rendu, comme Wasabi, et base du papier du
   PDF, `paper`).
2. Si elle sert au site, l'ajouter à `html::stylesheet`.

## Habillage

Marges de l'interface : `app/cde.rs` ; reliefs et flèches : `app/bevel.rs` ;
cadre de la fenêtre : `app/window_frame.rs`. Tous communs aux thèmes. Une
couleur est un champ de `cde::Palette`, à donner dans `DEFAULT` (Classic,
Emacs) et `SOLARIS`, lue par `cde::palette(ctx)`. Aucune couleur ailleurs.
Toute zone qui défile : `app/scrollbar.rs`. Vérifier `cde/classic`,
`cde/emacs` et `cde/solaris` (skill `test-visuel`).
