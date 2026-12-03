# Format des documents Cracotte (`.crac`)

C'est le format d'**enregistrement** : l'utilisateur ne le voit pas, il édite
le document directement dans la page (WYSIWYG). Le fichier reste du texte
brut en UTF-8, lisible et versionnable, proche du mode Org d'Emacs sans
chercher à lui être fidèle. Rien n'est refusé à la lecture : une ligne non
reconnue est du texte.

Les mots-clés du fichier (directives `@…`) sont **en anglais**, quelle que
soit la langue du document.

| Ligne | Sens |
|---|---|
| `@title Mon document` | titre du document, **facultatif** (affiché en tête du rendu) |
| `@name value` | directive ; autre que `@title`, gardée mais non affichée (réservée aux blocs à venir) |
| `* Titre`, `** Sous-titre`, … | titre ; le nombre d'étoiles est le niveau ; une espace après les étoiles |
| `- [ ] à faire` / `- [x] fait` | élément de liste à cocher (`X` accepté) |
| `  - [ ] sous-élément` | deux espaces de retrait par niveau d'imbrication |
| ligne vide | sépare deux paragraphes ou deux listes |
| autre ligne | texte ; les lignes consécutives forment un paragraphe (retours à la ligne gardés) |
| `\` en début de ligne | retiré : la ligne est du texte (`\* pas un titre`) ; l'enregistrement l'ajoute de lui-même |

## Liens

Dans un titre, un paragraphe ou une case : `[texte](cible)`, comme en
Markdown. Le texte du lien ne peut pas contenir de retour à la ligne.

| Cible | Ouverture |
|---|---|
| `https://…`, `http://…` | navigateur du système (`xdg-open`) |
| `file://chemin` | application du système (`xdg-open`) ; le fichier doit exister |
| `crac://chemin` | document Cracotte, ouvert dans l'éditeur (créé s'il n'existe pas) |
| `doc://page` | page du manuel intégré (`manual/page.crac`) dans le buffer du bas |

Un chemin relatif part du dossier du document ; `~/` est le dossier
personnel. Échappements : `\\` et `\[` partout, `\]` dans le texte d'un lien,
`\)` dans sa cible ; une autre suite `\x` reste telle quelle.
L'enregistrement les ajoute de lui-même.

## Enregistrement

Le fichier est réécrit à partir du document : une ligne vide entre deux
blocs, sauf entre deux cases et après un titre ; paragraphes vides omis.
Écrire puis relire redonne le même document (test
`writing_then_reading_gives_the_same_document`).

## Sections

Chaque titre ouvre une section qui va jusqu'au titre suivant de même niveau
ou de niveau supérieur. Elle se replie d'un clic sur son triangle. Une
section qui contient des cases affiche son avancement, `[2/5]`, sous-sections
comprises.

## Réservé

Les directives (`@name value`) sont le point d'entrée prévu des blocs à
venir, par exemple des données lues par une API et affichées dans le
document. Un document qui en contient déjà reste lisible : elles sont
ignorées par le rendu.

## Exemple

Voir [`exemples/demo.crac`](../exemples/demo.crac).
