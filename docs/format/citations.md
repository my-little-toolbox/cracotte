# Citations et boîtes

[Documentation](../README.md) › [Format `.crac`](README.md)

Une citation est un **bloc** dont chaque ligne commence par `>`, comme en
Markdown. Une boîte (information, avertissement, danger) est une citation
dont la première ligne donne sa nature entre crochets :

```
> Une citation,
> sur deux lignes.

> [info]
> Une information.

> [warning]
> Un avertissement, avec un **style** et un [lien](https://exemple.fr).

> [danger]
> Un danger.
```

| Ligne | Sens |
|---|---|
| `> texte` | une ligne de la citation (l'espace après `>` est retirée, une seule) |
| `>` | ligne vide dans la citation |
| `> [info]`, `> [warning]`, `> [danger]` | en première ligne : une boîte (minuscules ou majuscules à la lecture) |
| `> \[info]` | une citation dont la première ligne est `[info]` |
| `\> texte` | un paragraphe qui commence par `>` |

Les lignes `>` qui se suivent forment un seul bloc ; une ligne vide les
sépare d'une autre citation. Leur texte est celui d'un paragraphe (liens,
dates, [mise en forme](mise-en-forme.md)), retours à la ligne gardés ; une
ligne n'y est ni titre, ni case, ni instruction. Une boîte sans texte
s'écrit sur sa seule ligne `> [info]`. Une instruction collée en dessous la
concerne (instruction locale).

## Dans la page

Comme un bloc de code : Entrée y passe à la ligne, on en sort par les
flèches. Une citation est en retrait derrière un trait ; une boîte, sur le
fond du code, porte un trait et un titre (« Info », « Attention »,
« Danger ») de sa couleur : celle des liens, puis des priorités B et A du
thème.

Dans le [site](../site.md) : `<blockquote>`, et
`<div class="callout info">` (ou `warning`, `danger`) dont le titre est un
`<p class="callout-title">`.
