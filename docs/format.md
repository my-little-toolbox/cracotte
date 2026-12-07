# Format des documents Cracotte (`.crac`)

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
| `@name value`, `@name.key value` | instruction, cachée dans la page (voir *Instructions*) |
| `* Titre`, `** Sous-titre`, … | titre ; le nombre d'étoiles est le niveau ; une espace après les étoiles |
| `* TODO Titre`, `* DONE Titre` | titre qui est une tâche, À FAIRE ou FAIT (voir *Tâches*) |
| `* Titre :projet:urgent:` | titre étiqueté (voir *Étiquettes*) |
| `DEADLINE: <…> SCHEDULED: <…>` | juste sous un titre : son échéance et sa date prévue (voir *Dates*) |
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
étiquettes (voir *Étiquettes*), `\<` devant un texte qui se lirait comme
une date, `\(` juste après une date inactive (voir *Dates*) ; une autre
suite `\x` reste telle quelle. L'enregistrement les ajoute de lui-même.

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

## Dates

Les dates d'Org (*timestamps*), dans un titre, un paragraphe ou une case :

```
<2026-12-08 Tue>                     active (rendez-vous, date qui compte)
[2026-12-08 Tue]                     inactive (simple mention)
<2026-12-08 Tue 10:00>               avec l'heure (HH:MM, 9:05 accepté)
<2026-12-08 Tue 10:00-12:00>         plage horaire
<2026-12-08 Tue>--<2026-12-10 Thu>   plage de jours (même activité, dans l'ordre)
<2026-12-08 Tue +1w -3d>             répétition, puis alerte
```

Le jour de la semaine, facultatif à la lecture et dans n'importe quelle
langue, est recalculé et écrit en anglais. Après l'heure viennent une
**répétition** (`+1w` : décalée d'une fois ; `++1w` : jusqu'à une date à
venir ; `.+1w` : à partir du jour où la tâche est faite) et une **alerte**
avant une échéance (`-3d` ; `--3d` : la première fois seulement). Unités :
`h` heure, `d` jour, `w` semaine, `m` mois, `y` an. Le moindre écart (date
impossible, double espace, mot inconnu) : ce n'est pas une date, le texte
reste tel quel.

Dans la page, une date est un passage du texte affiché en français
(`mar. 8 déc. 2026 10:00–12:00, chaque semaine, alerte 3 jours avant`) ;
elle ne se modifie que par les raccourcis (`Ctrl+J`), écrire dedans la
défait (son texte reste du texte). Un texte qui se lirait comme une date
s'écrit `\<2026-12-08 Tue>` ; une date inactive suivie de `(` s'écrit
`[2026-12-08 Tue]\(`, pour ne pas se lire comme un lien. L'enregistrement
les ajoute de lui-même.

**Dates d'un titre** : la ligne qui suit immédiatement un titre peut
porter son échéance, sa date prévue et sa date de fin, chacune au plus une
fois, dans n'importe quel ordre :

```
** TODO Rapport
DEADLINE: <2026-12-11 Fri -3d> SCHEDULED: <2026-12-08 Tue>
```

| Mot-clé | Sens |
|---|---|
| `SCHEDULED:` | date prévue, le jour où l'on compte s'y mettre (affichée « PRÉVU ») |
| `DEADLINE:` | échéance, la date limite (« ÉCHÉANCE ») ; signalée 14 jours avant, ou selon son alerte |
| `CLOSED:` | date de fin d'une tâche (« FAIT LE ») ; lue et gardée, retirée quand la tâche est rouverte |

L'enregistrement l'écrit dans l'ordre `CLOSED:`, `DEADLINE:`, `SCHEDULED:`.
Ailleurs (pas juste sous un titre), une telle ligne est du texte ; une
ligne de texte qui s'y lirait reçoit un `\` en tête. Un titre redevenu
texte perd ses dates.

Une tâche dont la date prévue ou l'échéance se répète, passée à `DONE`,
revient à `TODO` et ses dates répétées passent à la suivante, comme dans
Org.

## Instructions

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
  instructions locales peuvent se suivre.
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

`@fold` et `@cursor` sont **l'état d'affichage** : l'éditeur les tient à
jour (ils ne se modifient pas par formulaire). Replier une section ou
déplacer le curseur ne rend pas le document modifié ; si seul cet état a
changé, le fichier est réécrit sans question à la fermeture du document
ou de Cracotte, à moins qu'il n'ait changé sur le disque entre-temps. Une
section dépliée n'a pas de `@fold`.

Une autre instruction est gardée telle quelle, et s'affiche par Ctrl+D @ :
c'est le point d'entrée prévu des données lues par un outil externe.

## Exemple

Voir [`exemples/demo.crac`](../exemples/demo.crac).
