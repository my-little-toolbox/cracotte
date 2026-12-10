# Listes

Quatre sortes d'éléments de liste, qui se mélangent d'un niveau à l'autre :

| Fichier | Élément |
|---|---|
| `- [ ] à faire`, `- [x] fait` | case à cocher (`X` accepté ; `[-]`, en partie fait, se lit `[ ]`) |
| `- texte` ou `+ texte` | puce (s'écrit toujours `-`) |
| `1. texte` ou `1) texte` | numéro (s'écrit toujours `1.`) |
| `— texte` ou `– texte` | réplique d'un dialogue (tiret cadratin ; le demi-cadratin est lu, l'écriture donne toujours `—`) |

```
1. Premier point
  - un détail
  - [ ] une chose à vérifier
2. Second point
  1. première étape
  2. seconde étape
```

- **Imbrication** : deux espaces de retrait par niveau. Un élément ne
  s'imbrique que d'un niveau sous le précédent (un retrait plus grand est
  gardé dans le document, mais le HTML et le PDF le ramènent d'un cran).
- **Numéros** : celui du fichier n'est pas lu ; l'élément prend sa place
  dans la liste. Une liste numérotée court tant que se suivent, au même
  niveau, des éléments numérotés (les éléments plus imbriqués et les
  instructions `@…` locales ne la coupent pas). Un autre bloc, ou une
  puce ou une case au même niveau, la termine : la suivante repart de 1.
  L'enregistrement écrit les numéros recomptés.
- **Un élément tient sur une ligne** : un retour à la ligne de son texte
  s'écrit comme une espace.
- **Élément vide** : `-`, `1.`, `—` ou `- [ ]` seuls sur la ligne.
- **Cases** : seules les cases se cochent et comptent dans l'avancement
  (voir [sections](sections.md)) ; une puce ou un numéro entre deux
  niveaux de cases ne compte pas.

## Échappements

Une ligne de texte qui commence par `- `, `+ `, `1. `, `1) `, `— ` ou `– ` serait lue
comme un élément de liste : l'enregistrement la fait précéder de `\`
(`\- pas une puce`). De même, une puce dont le texte commence par `[ ]`
s'écrit `- \[ ] texte`, pour ne pas se relire case.

`-tiret`, `+1`, `3.14` ou `1.5 kg` restent du texte : la marque est suivie
d'une espace ou de la fin de la ligne.

## Export

HTML : `<ul>` pour les puces, `<ol>` pour les numéros, `<ul
class="checklist">` pour les cases, `<ul class="dialogue">` pour les
répliques (sans puce, « — » en tête de chaque élément) ; une liste change de balise quand la
sorte d'élément change au même niveau. PDF : disque, cercle puis carré
selon le niveau, numéros alignés à droite, « — » devant une réplique.
