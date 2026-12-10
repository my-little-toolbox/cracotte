# Mise en forme du texte

[Documentation](../README.md) › [Format `.crac`](README.md)

Dans un titre, un paragraphe, une case, une citation, une boîte ou une
cellule de tableau, comme en Markdown :

| Fichier | Dans la page |
|---|---|
| `**gras**` | gras |
| `*italique*`, `_italique_` | italique (écrit `*…*`) |
| `++souligné++` | souligné |
| `~~barré~~` | barré |
| `` `code` `` | code dans le texte : chasse fixe, fond du code |

Les styles se combinent en s'emboîtant : `***gras et italique***`,
`**gras *et italique***`, `++~~souligné et barré~~++`. Ils se posent
autour d'un lien ou dans son texte : `**[lien](u)**`, `[*lien*](u)`. Un
style peut s'étendre sur plusieurs lignes d'un paragraphe ou d'une
citation, jamais d'une cellule à l'autre d'un tableau.

Dans le document, le texte est sans balisage ; chaque style est un passage
(`Mark` : début, fin en caractères, style), comme un lien.

## Lecture

Les délimiteurs se lisent à peu près comme en CommonMark :

- un délimiteur ouvre devant autre chose qu'un blanc, et ferme après :
  `2 * 3 * 4` reste du texte ;
- `_` ne s'ouvre ni ne se ferme au milieu d'un mot : `snake_case` reste
  du texte (`*` le peut : `un*e*` met le `e` en italique) ;
- `~~` et `++` vont par deux exactement : `C++` reste du texte ;
- une suite d'étoiles ouvre et ferme dans l'ordre : `***` ouvre le gras
  puis l'italique ; la « règle de trois » de CommonMark départage une
  suite qui pourrait ouvrir et fermer ;
- un délimiteur sans partenaire reste du texte.

## Code

Le code est pris tel quel : ni lien, ni date, ni style, ni échappement
dedans. Il s'ouvre par une suite d'accents graves et se ferme par une suite
d'exactement autant d'accents, sur la même ligne : ``` `` a`b `` ``` se lit
`` a`b ``. Une espace de chaque côté est retirée si les deux y sont (pour
écrire un code qui commence ou finit par un accent grave). Un code coupé
par un retour à la ligne devient deux codes.

## Écriture

L'enregistrement écrit chaque style par ses délimiteurs, au plus simple, et
vérifie en relisant. Un `*`, `_`, `` ` ``, `~` ou `+` du texte qui se lirait
comme un délimiteur est alors échappé d'un `\` (`\*`), avec tous ceux du
bloc. Écrire puis relire redonne le même document (test
`random_texts_survive_writing_and_reading`, sur des milliers de textes tirés
au hasard).

Markdown ne sait pas tout dire ; le document se plie à ce que le fichier
sait écrire (`inline::settle`), sans jamais toucher au texte :

- un blanc au bord d'un style ne le porte pas (`** mot**` ne se lirait pas) ;
- deux styles qui se chevauchent sans s'emboîter sont fermés puis rouverts :
  un blanc à cet endroit perd le style rouvert ;
- en plein mot, un enchevêtrement indicible de gras et d'italique perd le
  plus court des deux.

## Ailleurs

Dans le [site](../site.md) et l'export HTML : `<strong>`, `<em>`, `<u>`,
`<s>`, `<code>`. Dans le [PDF](../pdf.md), dont la police n'a ni gras ni
italique : gras repassé d'un trait, italique penché.
