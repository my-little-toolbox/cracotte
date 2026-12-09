# Tâches

[Documentation](../README.md) › [Format `.crac`](README.md)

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
