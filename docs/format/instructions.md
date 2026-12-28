# Instructions `@…`

[Documentation](../README.md) › [Format `.crac`](README.md)

Une ligne `@name value` est une **instruction** : elle dit comment
afficher ou configurer le document, et ne s'affiche pas dans la page
(Ctrl+D @ les montre, en lecture seule ; Ctrl+D i modifie celle du curseur
par un formulaire, dans le buffer du bas). Le nom est fait de lettres, de
chiffres, de `_` et de `-` ; la valeur est le reste de la ligne. Une
ligne de texte qui commencerait ainsi s'écrit `\@…` ; l'enregistrement
l'ajoute de lui-même.

**Portée** : c'est la position qui décide.

- **Locale** : collée sous un bloc (titre, paragraphe, case), sans ligne
  vide entre eux, elle concerne ce bloc et le suit quand il se déplace.
  Sous un titre, elle vient après sa ligne de dates. Plusieurs
  instructions locales peuvent se suivre. Un paragraphe vide qui en porte
  une s'écrit `\`, seul sur sa ligne : sans lui, elle passerait au bloc
  précédent.
- **Du document** : en tête du fichier, ou après une ligne vide. Celles qui
  se suivent, sans ligne vide, le sont toutes.

```
@title Notes
@cursor 4:12

* Réunions
DEADLINE: <2026-12-11 Fri>
@fold closed
Ordre du jour.
@note à relire
```

**Clefs** : une instruction peut avoir plusieurs valeurs nommées, une
ligne par clef, `@name.key value`. Les lignes à clefs qui se suivent,
sous le même nom, forment **une seule** instruction (un seul formulaire,
une ligne par clef) ; une ligne `@name value` juste avant en est la valeur
principale.

```
@api.url http://localhost:8080/taches
@api.method GET
```

| Instruction | Portée | Sens |
|---|---|---|
| `@title Texte` | document | titre du document (toujours en tête, affiché en titre) |
| `@cursor 4:12` | document | curseur : 12 caractères dans le 4ᵉ bloc de texte (titres, paragraphes, cases, à partir de 1) ; omis au tout début |
| `@fold closed` | titre | section repliée à l'ouverture |
| `@fold children` | titre | seulement ses sous-titres (repliés) à l'ouverture |
| `@logo` | document | (manuel) le logo de l'application en tête de la page |
| `@image.…` | bloc | une image (voir [images](images.md)) : affichée dans la page, pas cachée |
| `@site.lang`, `@site.theme`, `@site.css`, `@site.deploy`, `@site.domain` | document | (`site.crac`) réglages du site statique (voir [Publier un site](../site.md)) |
| `@page.toc`, `@page.draft`, `@page.date` | document | (page d'un site) table des matières, page non publiée, date dans les listes de dossier (voir [Publier un site](../site.md)) |

`@fold` et `@cursor` sont **l'état d'affichage** : l'éditeur les tient à
jour (ils ne se modifient pas par formulaire). Replier une section ou
déplacer le curseur ne rend pas le document modifié ; si seul cet état a
changé, le fichier est réécrit sans question à la fermeture du document
ou de Cracotte, à moins qu'il n'ait changé sur le disque entre-temps. Une
section dépliée n'a pas de `@fold`.

Une autre instruction est gardée telle quelle, et s'affiche par Ctrl+D @ :
c'est le point d'entrée prévu des données lues par un outil externe.
