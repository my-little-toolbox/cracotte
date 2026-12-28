# Documentation de Cracotte

Le [README](../README.md) présente l'application, son installation et ses
raccourcis. Dans l'application, le manuel complet s'ouvre par `Ctrl+H h`.

## Guides

- **[Publier un site](site.md)** : faire d'un dossier de documents un site
  web statique, avec sa barre de navigation (`Ctrl+F w`,
  `cracotte --site`), le mettre en ligne sur GitHub Pages (`Ctrl+F m`) ; ou d'un document seul une page HTML autonome
  ([Exporter un document seul](site.md#exporter-un-document-seul)).
- **[Exporter en PDF](pdf.md)** : un document seul en PDF, pleine
  largeur, A4 par défaut (`Ctrl+F p`).

## Développement

- **[Versions, branches et mise à jour](versions.md)** : numéros, `develop`
  et `master`, publier une version, l'AppImage, `Ctrl+H m`.
- **[Intégration continue](ci.md)** : ce que vérifie GitHub, et les
  dépendances.

## Format des documents

Le format d'enregistrement des `.crac`, du texte brut : utile pour les
lire ou les produire avec un autre outil. [Vue d'ensemble](format/README.md),
puis une page par sujet :

| Page | Sujet |
|---|---|
| [Mise en forme](format/mise-en-forme.md) | `**gras**`, `*italique*`, `++souligné++`, `~~barré~~`, `` `code` `` |
| [Listes](format/listes.md) | `- [ ]` cases, `-` puces, `1.` numéros, `—` dialogues, sous-listes |
| [Citations et boîtes](format/citations.md) | `> texte`, `> [info]`, `> [warning]`, `> [danger]` |
| [Liens](format/liens.md) | `[texte](cible)`, cibles `https://`, `file://`, `crac://`, `doc://`, échappements |
| [Sections](format/sections.md) | sections, repli, avancement `[2/5]` |
| [Tâches](format/taches.md) | `TODO`, `DONE`, priorités `[#A]`, `[%]` |
| [Étiquettes](format/etiquettes.md) | `:projet:urgent:`, héritage |
| [Dates](format/dates.md) | `<2026-12-08 Tue>`, répétitions, `SCHEDULED:`, `DEADLINE:` |
| [Instructions](format/instructions.md) | lignes cachées `@nom valeur`, portée, clefs |
| [Images](format/images.md) | `@image.file`, `@image.embed`, données `@data` |
| [Tableaux](format/tableaux.md) | `\| a \| b \|`, traits `\|---+---\|`, alignement `<r>`, formules `@formula` |
| [Blocs de code](format/code.md) | `@code rust` … `@end code`, deux cents langages, coloration |
| [Documents chiffrés](format/chiffrement.md) | `@encrypted`, Argon2id, XChaCha20-Poly1305 |

Le format du site (`site.crac`, `menu.crac`, `@site.…`, `@page.…`) est
décrit dans [Publier un site](site.md).
