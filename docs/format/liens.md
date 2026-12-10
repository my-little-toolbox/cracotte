# Liens

[Documentation](../README.md) › [Format `.crac`](README.md)

Dans un titre, un paragraphe ou une case : `[texte](cible)`, comme en
Markdown. Le texte du lien ne peut pas contenir de retour à la ligne.

| Cible | Ouverture |
|---|---|
| `https://…`, `http://…` | navigateur du système (`xdg-open`) |
| `file://chemin` | application du système (`xdg-open`) ; le fichier doit exister |
| `crac://chemin` | document Cracotte, ouvert dans l'éditeur (créé s'il n'existe pas) |
| `doc://page` | page du manuel intégré (`manual/page.crac`) dans le buffer du bas |

Un chemin relatif part du dossier du document ; `~/` est le dossier
personnel. Le texte d'un lien peut être mis en forme (`[**gras**](u)`,
voir [mise en forme](mise-en-forme.md)). Échappements : `\\`, `\[`, `\*`,
`\_`, `` \` ``, `\~`, `\+` partout, `\]` dans le texte d'un lien,
`\)` dans sa cible, `\:` devant un texte de titre qui finit comme des
étiquettes (voir [étiquettes](etiquettes.md)), `\<` devant un texte qui se lirait comme
une date, `\(` juste après une date inactive (voir [dates](dates.md)) ; une autre
suite `\x` reste telle quelle. L'enregistrement les ajoute de lui-même.
