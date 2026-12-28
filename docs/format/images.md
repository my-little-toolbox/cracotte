# Images

[Documentation](../README.md) › [Format `.crac`](README.md)

Une image est un **bloc** à part, entre deux autres, écrit comme une
instruction à clefs `@image` : elle s'affiche dans la page à sa place
(elle n'est pas cachée comme les autres instructions), le curseur s'y pose
et elle se déplace comme un bloc.

```
@image.file photos/chat.jpg
@image.size 320x240

@image.embed img1
@image.size 480x270
```

| Clef | Sens |
|---|---|
| `@image.file chemin` | image **liée** : un fichier ; relatif au dossier du document, `~/…` (dossier personnel) ou absolu ; `file://` accepté |
| `@image.embed nom` | image **intégrée** : ses données sont dans le document (`@data nom`, plus bas) |
| `@image.size LxH` | taille affichée, en points pour la taille de texte par défaut (15) ; sans elle, la taille naturelle en pixels |

`@image chemin` (sans clef) se lit comme `@image.file chemin`. Une autre
clef (`@image.alt …`) est gardée telle quelle. Une image ne dépasse
jamais la largeur de la page : plus large, elle s'affiche réduite, sans
que sa taille enregistrée change. Formats : PNG, JPEG, WebP, GIF (première
image). L'image est séparée des blocs voisins par une ligne vide ; deux
lignes `@image.file` qui se suivent sont deux images.

**Données intégrées** : à la fin du fichier, après une ligne vide, une
ligne `@data nom type` (type MIME : `image/png`, `image/jpeg`,
`image/webp`, `image/gif`) suivie des octets du fichier en **base64**
(alphabet standard, `=` de remplissage, lignes de 76 caractères), jusqu'à
la ligne vide suivante ou la fin du fichier.

```
@data img1 image/webp
UklGRuIAAABXRUJQVlA4TNUAAAAvH8AHEB8gEEjyn9wmZDLjv2zAUQRJcgSqF2NKsCJ+
…
```

- Un fichier d'image intégré est gardé **tel quel** : un PNG ou un JPEG
  est déjà compressé, rien ne le réduirait sans perte de qualité. Une
  image **collée**, qui arrive en pixels, est compressée sans perte en
  WebP ou en PNG, le plus petit des deux. Copiée d'un document ouvert à
  un autre, une image garde son fichier et ses clefs ; un lien relatif est
  réécrit pour le dossier du nouveau document.
- Les données ne sont écrites **qu'une fois** par image, même affichée
  plusieurs fois (`@image.embed` du même nom), et seulement si une image
  les affiche encore : retirer la dernière image les retire du fichier à
  l'enregistrement suivant.
- Rangées en fin de fichier, elles ne coupent pas la lecture du texte ni
  ses différences dans un outil de versions.
- Le base64 ajoute un tiers au poids du fichier d'image ; c'est le prix
  d'un document qui reste du texte. Pour un document léger, liez l'image.

Les noms (`img1`, `img2`…) sont donnés par l'éditeur. `@data` est réservé :
un texte qui commencerait ainsi s'écrit `\@data …`, comme toute ligne de
texte qui se lirait comme une instruction.
