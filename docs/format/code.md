# Blocs de code

[Documentation](../README.md) › [Format `.crac`](README.md)

Un bloc de code est un **bloc** à part, entre deux autres : il s'ouvre par
une ligne `@code` suivie du nom de son langage, et se ferme par une ligne
`@end code`. Entre les deux, les lignes sont prises **telles quelles** :
indentation, tabulations, lignes vides et caractères spéciaux compris ;
ni lien, ni date, ni titre, ni instruction n'y est reconnu.

```
@code rust
fn main() {
    println!("Bonjour !"); // [pas un lien](x)
}
@end code
```

| Ligne | Sens |
|---|---|
| `@code langage` | début du bloc ; `langage` en minuscules, un mot (`rust`, `python`…) |
| `@code` | bloc sans langage : sans couleurs |
| `@end code` | fin du bloc (exactement cette ligne) |
| `\@end code` | dans le bloc : la ligne `@end code` elle-même (un `\` de plus à chaque niveau : `\\@end code` se lit `\@end code`) |

Sans `@end code`, le bloc va jusqu'à la fin du fichier. Comme tout bloc, il
est séparé des blocs voisins par une ligne vide ; une instruction collée
sous `@end code` le concerne (instruction locale).

## Langages

Les grammaires sont celles de Sublime Text, lues par
[`syntect`](https://github.com/trishume/syntect), dans le jeu étendu de
[`two-face`](https://codeberg.org/CosmicHarper/two-face) (celui de `bat`) :
environ deux cents langages. Le nom écrit après `@code` est, pour chacun :

- son nom s'il tient en un mot, en minuscules : `rust`, `python`, `c++`,
  `c#`, `javascript`, `sql`, `makefile`, `latex`, `vhdl`… ;
- sinon sa plus courte extension de fichier : `asm` (x86_64 Assembly),
  `sh` (Bash) ;
- choisi à la main : `arm` (ARM Assembly).

À la lecture comme à la saisie, une extension (`rs`, `py`, `nasm`, `s`,
`yml`…) ou un nom courant (`shell`, `bash`, `golang`, `assembly`) sont
acceptés, puis réécrits sous ce nom. Un autre nom (`@code cobolx`) est gardé
tel quel ; le bloc s'affiche alors sans couleurs.

Tab insère l'indentation des lignes déjà indentées du bloc (tabulation ou
espaces) ; dans un bloc qui n'en a pas, une tabulation en Go et dans un
Makefile, deux espaces en JavaScript, HTML, CSS, YAML, JSON, Lua, Ruby,
Shell…, quatre sinon.

## Coloration

La coloration est calculée à l'affichage (`src/code.rs`), jamais écrite
dans le fichier. Les portées posées par la grammaire (`keyword.control`,
`string.quoted`, `constant.language.register`…) se ramènent à six natures
de passages, chacune sa couleur de thème
(composants `cracotte-code-*`, voir `manual/configuration.crac`) : mots-clés,
types (et registres, variables `$…`, clefs JSON ou YAML, attributs HTML),
chaînes, commentaires, nombres et constantes, fonctions (et étiquettes
d'assembleur).

Dans le [site](../site.md), le bloc devient
`<pre class="code"><code class="language-rust">`, chaque passage coloré un
`<span>` de classe `k`, `t`, `s`, `c`, `n` ou `f`, dont la feuille de style
`style.css` donne la couleur.
