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
| `* TODO Titre`, `* DONE Titre` | titre qui est une tâche, À FAIRE ou FAIT (voir *Tâches*) |
| `* Titre :projet:urgent:` | titre étiqueté (voir *Étiquettes*) |
| `- [ ] à faire` / `- [x] fait` | élément de liste à cocher (`X` accepté ; `[-]`, en partie fait, se lit `[ ]`) |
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
`\)` dans sa cible, `\:` devant un texte de titre qui finit comme des
étiquettes (voir *Étiquettes*) ; une autre suite `\x` reste telle quelle.
L'enregistrement les ajoute de lui-même.

## Enregistrement

Le fichier est réécrit à partir du document : une ligne vide entre deux
blocs, sauf entre deux cases et après un titre ; paragraphes vides omis.
Écrire puis relire redonne le même document (test
`writing_then_reading_gives_the_same_document`).

## Sections

Chaque titre ouvre une section qui va jusqu'au titre suivant de même niveau
ou de niveau supérieur. Elle se replie d'un clic sur son triangle. Une
section qui contient des tâches affiche son avancement, `[2/5]` : ses
cases, sous-sections comprises, et ses sous-titres qui ont un état ; un
sous-titre À FAIRE ou FAIT compte pour une tâche, sans ce qu'il contient.

## Tâches

Après les étoiles d'un titre, dans cet ordre, tous facultatifs :

```
** TODO [#A] Écrire le rapport [%]
```

| Élément | Sens |
|---|---|
| `TODO` / `DONE` | état : À FAIRE / FAIT (mot-clé en majuscules, suivi d'une espace ou de la fin de ligne) |
| `[#A]`, `[#B]`, `[#C]` | priorité, A la plus haute |
| `[%]` en fin de ligne | avancement affiché en pourcentage, `[60%]` ; `[/]` (fraction, la valeur par défaut) se lit mais ne s'écrit pas |

Un texte de titre qui commence par `TODO` ou `DONE` sans être un état
s'écrit `* \TODO …` ; un `[#A]` ou un `[%]` du texte a son `[` échappé
(`\[#A]`). L'enregistrement les ajoute de lui-même.

Les cases imbriquées dépendent de la case au-dessus d'elles, moins
imbriquée : l'éditeur coche une case quand toutes les siennes le sont et
affiche leur avancement. De même, il passe un titre tâche à `DONE` quand
tout ce qu'il compte est fait, et le remet à `TODO` sinon, après chaque
case cochée, ajoutée, retirée, imbriquée ou déplacée. Le fichier garde
simplement l'état obtenu.

## Étiquettes

Un titre peut porter des étiquettes (les *tags* d'Org), en fin de ligne,
après le marqueur d'avancement, en tête ou précédées d'une espace :

```
** TODO [#A] Écrire le rapport [%] :projet:urgent:
```

Une étiquette est faite de lettres (accents compris), de chiffres, de
`_`, `@`, `#`, `%` et d'espaces, une seule entre deux mots, ni en tête ni
en fin (`:bon à savoir:`) ; majuscules et minuscules comptent. Le groupe
commence au premier ` :` d'où la fin de la ligne est un groupe valide. Un
`:` vide (`::`) ou un autre caractère : ce n'est pas un groupe
d'étiquettes, la fin de la ligne reste du texte. Une même étiquette n'est
gardée qu'une fois. Dans la page, elles s'affichent en badges.

**Héritage**, comme dans Org : un titre hérite des étiquettes de tous les
titres qui le contiennent. Rien ne l'écrit dans le fichier, l'éditeur
l'affiche (badges hérités d'abord, cerclés et plus éteints). Seuls les titres
portent des étiquettes ; un titre redevenu texte perd les siennes.

Un texte de titre qui finit comme des étiquettes s'écrit avec un `\`
devant elles (`* Réunion \:ordre:du:jour:`) ; l'enregistrement l'ajoute de
lui-même.

## Réservé

Les directives (`@name value`) sont le point d'entrée prévu des blocs à
venir, par exemple des données lues par une API et affichées dans le
document. Un document qui en contient déjà reste lisible : elles sont
ignorées par le rendu.

## Exemple

Voir [`exemples/demo.crac`](../exemples/demo.crac).
