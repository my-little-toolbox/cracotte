# Exporter en PDF

`Ctrl+F p` (menu *Fichier › Exporter en PDF*) fait du document courant un
PDF. Dans l'application, la même aide est dans le manuel : `Ctrl+F h`.

## Les règles

Ce sont celles de l'[export en HTML d'un document seul](site.md#exporter-un-document-seul),
à trois différences près :

- le texte occupe **toute la largeur** de la page (marges de 1,8 cm en
  haut et en bas, 1,6 cm sur les côtés), pas la colonne étroite de l'écran ;
- le papier est au format **A4** par défaut ;
- l'export vaut **dans un site aussi** : seul le document courant devient
  un PDF.

Pour le reste :

- `~/notes/courses.crac` donne `~/notes/courses.pdf`, remplacé s'il existe
  (pas réécrit s'il est déjà à jour) ;
- le document exporté est celui de l'écran, même non enregistré (il doit
  seulement avoir un fichier, pour savoir où écrire) ;
- images (intégrées ou liées), tableaux et code coloré sont dans le PDF ;
  `@page.toc` y met une table des matières (avec les numéros de page) ; un
  titre ne reste pas seul en bas de page, l'en-tête d'un tableau se répète
  en haut de chaque page, une ligne de code trop longue passe à la ligne ;
- un **document chiffré** ne s'exporte pas : le PDF serait en clair.

| Cible | Dans le PDF |
|---|---|
| `crac://autre.crac` | `autre.pdf`, à côté (chemin complet) : il suffit de l'exporter à son tour |
| `file://fichier` | le fichier, là où il est |
| `https://…`, `http://…`, `mailto:…` | tel quel |
| `doc://…` (aide de Cracotte) | du texte |

Le buffer du bas donne un lien qui ouvre le PDF et les avertissements
(document lié absent, image introuvable…).

## Format du papier

Réglage `pdf_paper` de `~/.config/cracotte/preferences.conf` : `a4` (par
défaut), `a3`, `a5`, `letter` ou `legal`.

## Mise en page

Cracotte met le document en page lui-même, sans programme externe : il
le traduit en [Typst](https://typst.app) (comme il le traduit en HTML pour
le site), que la bibliothèque Typst, intégrée à l'application, met en page
et écrit en PDF, en mémoire. Rien n'est lu sur le disque à part les images
liées, et aucun fichier temporaire n'est créé ; le PDF prend sa place par
renommage. La mise en page se fait dans un fil à part : l'édition continue
pendant ce temps.

Le PDF emploie les **polices de l'éditeur**, intégrées (sous-ensemble) :
Ubuntu Light pour le texte, Hack pour le code. Ubuntu Light n'a qu'une
graisse : les titres sont plus grands, pas en gras. Le PDF ne porte pas de
date : un document qui n'a pas changé donne le même fichier, qui n'est pas
réécrit.

Seule l'application exporte en PDF : la bibliothèque (le rendu intégré à
Wasabi) ne dépend pas de Typst.
