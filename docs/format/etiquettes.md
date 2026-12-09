# Étiquettes

[Documentation](../README.md) › [Format `.crac`](README.md)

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
