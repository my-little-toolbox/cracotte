# Tableaux

[Documentation](../README.md) › [Format `.crac`](README.md)

Un tableau s'écrit comme dans Org : une rangée par ligne, ses cellules
entre des `|`. L'enregistrement aligne les colonnes (à droite celles qui
contiennent surtout des nombres), pour que le fichier se lise tel quel ;
à la lecture, les espaces autour d'une cellule ne comptent pas.

```
| Fruit  | Prix | Quantité | Total |
|--------+------+----------+-------|
| Pommes |  2,5 |        4 |    10 |
| Poires |    3 |        2 |     6 |
|--------+------+----------+-------|
| Total  |      |          |    16 |
@formula $4=$2*$3
@formula @>$4=vsum(@I..@II)
```

| Ligne | Sens |
|---|---|
| `\| a \| b \|` | une rangée ; le `\|` final est facultatif ; une ligne qui commence par `\|` (espaces permises avant) est une rangée |
| `\|---+---\|` | un trait (toute ligne qui commence par `\|-`) : il sépare deux groupes de rangées ; au-dessus du premier, l'en-tête |
| `\| <l> \| <c> \| <r> \|` | alignement imposé des colonnes (gauche, centre, droite ; vide : automatique), une fois, en général en tête ; il ne compte pas comme une rangée |
| `\\\|` dans une cellule | un `\|` dans le texte de la cellule |
| `@formula …` collée sous le tableau | une formule (voir plus bas) : une instruction locale |

Les lignes qui se suivent forment un tableau ; une ligne vide, ou toute
autre ligne, le termine. Les rangées ont toutes le même nombre de
cellules : une rangée plus courte est complétée de cellules vides. Une
cellule peut porter des liens `[texte](cible)` et des dates
`<2026-12-08 Tue>`, comme un paragraphe. Un paragraphe dont une ligne
commence par `|` s'écrit précédé de `\` (`\| pas un tableau`).

Dans le modèle (`src/table.rs`), un tableau est un bloc `Kind::Table` dont
le texte réunit les cellules : une tabulation entre deux cellules, un
retour à la ligne entre deux rangées. Les traits et l'alignement imposé
sont à part (`Block::table`).

## Formules

Une formule (`@formula cible=expression`, une par instruction, ou
plusieurs séparées par `::` comme dans `#+TBLFM` d'Org) calcule des
cellules ; leur résultat est écrit dans le tableau, recalculé par Cracotte
à chaque modification. La syntaxe est un sous-ensemble de celle du
tableur d'Org.

| Cible | Cellules remplies |
|---|---|
| `$3` | la colonne 3, sauf l'en-tête (formule de colonne) |
| `@2$3` | la cellule de la rangée 2, colonne 3 |
| `@>$3`, `@>$>` | la dernière rangée (colonne 3, dernière colonne) |

Une formule de cellule l'emporte sur celle de sa colonne. Les rangées se
comptent à partir de 1, en-tête compris, sans les traits.

| Référence | Sens |
|---|---|
| `$2`, `$<`, `$>`, `$-1`, `$+1` | colonne (absolue, première, dernière, relative), dans la rangée calculée |
| `@3`, `@<`, `@>`, `@-1`, `@+1`, `@>-1` | rangée, dans la colonne calculée |
| `@3$2` | une cellule |
| `@I`, `@II`, `@-I`, `@+I` | le premier, le deuxième trait ; le trait au-dessus, au-dessous de la rangée calculée (dans une plage : les rangées après lui au début, avant lui à la fin) |
| `a..b` | plage : `@2..@-1`, `$1..$3`, `@2$1..@4$3`, `@I..@II` |

Opérations : `+ - * /`, `^`, parenthèses, `-` devant un nombre ; sur une
plage : `vsum`, `vmean`, `vmin`, `vmax`, `vcount`. Une cellule vide vaut 0 ;
dans une plage, les cellules vides ou sans nombre sont ignorées. Une
expression faite d'une seule référence recopie la cellule, texte compris.
Un nombre se lit `12`, `-3,5`, `3.5`, `1 000`, `2e3`.
Une expression a au plus 1000 signes, un numéro de rangée ou de colonne
au plus 1 000 000.

Après `;`, le format du résultat : `;%.2f` (deux décimales), `;%d`
(entier). Sans format, un entier s'écrit sans décimale, sinon avec dix au
plus, sans zéro final.

Une formule qui ne se calcule pas (référence hors du tableau, division par
zéro, texte là où il faut un nombre) écrit `#ERREUR` dans sa cellule. Une
formule illisible est ignorée. Quand on déplace, insère ou retire une
colonne ou une rangée (`Ctrl+L`), les références absolues (`$3`, `@2`) des
formules suivent.

## Dans le site

Un tableau devient un `<table class="table">` : l'en-tête en `<thead>`
(cellules `<th>`), chaque groupe de rangées entre deux traits dans son
`<tbody>`, colonnes alignées par les classes `r` et `c` de `style.css`. Les
formules ne s'y voient pas, seulement leurs résultats.
