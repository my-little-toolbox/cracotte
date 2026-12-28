# Format des documents (`.crac`)

[Documentation](../README.md)

C'est le format d'**enregistrement** : l'utilisateur ne le voit pas, il édite
le document directement dans la page (WYSIWYG). Le fichier reste du texte
brut en UTF-8, lisible et versionnable, proche du mode Org d'Emacs sans
chercher à lui être fidèle. Rien n'est refusé à la lecture : une ligne non
reconnue est du texte.

Les mots-clés du fichier (instructions `@…`) sont **en anglais**, quelle
que soit la langue du document.

| Ligne | Sens |
|---|---|
| `@title Mon document` | titre du document, **facultatif** (affiché en tête du rendu) |
| `@name value`, `@name.key value` | instruction, cachée dans la page (voir [instructions](instructions.md)) |
| `@image.file chemin`, `@image.embed nom` | image, affichée à sa place (voir [images](images.md)) |
| `\| a \| b \|`, `\|---+---\|` | rangée et trait d'un tableau (voir [tableaux](tableaux.md)) |
| `> texte`, `> [info]` puis `> texte` | citation, boîte d'information, d'avertissement ou de danger (voir [citations](citations.md)) |
| `@code rust` … `@end code` | bloc de code, lignes prises telles quelles (voir [code](code.md)) |
| `@data nom type` puis du base64 | données d'une image intégrée, en fin de fichier (voir [images](images.md)) |
| `* Titre`, `** Sous-titre`, … | titre ; le nombre d'étoiles est le niveau ; une espace après les étoiles |
| `* TODO Titre`, `* DONE Titre` | titre qui est une tâche, À FAIRE ou FAIT (voir [tâches](taches.md)) |
| `* Titre :projet:urgent:` | titre étiqueté (voir [étiquettes](etiquettes.md)) |
| `DEADLINE: <…> SCHEDULED: <…>` | juste sous un titre : son échéance et sa date prévue (voir [dates](dates.md)) |
| `- [ ] à faire` / `- [x] fait` | élément de liste à cocher (`X` accepté ; `[-]`, en partie fait, se lit `[ ]`) |
| `- puce`, `1. numéro`, `— réplique` | élément d'une liste à puces, numérotée ou d'un dialogue, numéro recompté (voir [listes](listes.md)) |
| `  - [ ] sous-élément` | deux espaces de retrait par niveau d'imbrication |
| ligne vide | sépare deux paragraphes ou deux listes |
| autre ligne | texte ; les lignes consécutives forment un paragraphe (retours à la ligne gardés) |
| `\` en début de ligne | retiré : la ligne est du texte (`\* pas un titre`, `\- pas une puce`, `\| pas un tableau`, `\> pas une citation`) ; l'enregistrement l'ajoute de lui-même |

Dans le texte d'un bloc : `**gras**`, `*italique*`, `++souligné++`,
`~~barré~~`, `` `code` `` (voir [mise en forme](mise-en-forme.md)).

## Pages du format

- [Mise en forme](mise-en-forme.md)
- [Listes](listes.md)
- [Citations et boîtes](citations.md)
- [Liens](liens.md)
- [Sections et avancement](sections.md)
- [Tâches](taches.md)
- [Étiquettes](etiquettes.md)
- [Dates](dates.md)
- [Instructions `@…`](instructions.md)
- [Images](images.md)
- [Tableaux](tableaux.md)
- [Blocs de code](code.md)
- [Documents chiffrés](chiffrement.md)

Le site statique tiré d'un dossier de documents (`site.crac`, `menu.crac`,
`@site.…`, `@page.…`) a sa propre page : [Publier un site](../site.md).

## Enregistrement

Le fichier est réécrit à partir du document : une ligne vide entre deux
blocs, sauf entre deux éléments de liste et après un titre ; paragraphes vides
omis, sauf s'ils portent une instruction (ils s'écrivent `\`, voir
[instructions](instructions.md)).
Écrire puis relire redonne le même document (test
`writing_then_reading_gives_the_same_document`).

## Exemple

Voir [`exemples/demo.crac`](../../exemples/demo.crac).
