# Versions, branches et mise à jour

## Numéros

- Versionnage sémantique, `MAJEUR.MINEUR.CORRECTIF`, en `0.x` tant que
  Cracotte n'est pas dit stable. Une version avec des nouveautés monte
  MINEUR, une version de corrections seules CORRECTIF.
- Le numéro est celui de `Cargo.toml`. Dans `master`, c'est la version
  publiée ; dans `develop`, la plus petite qui puisse suivre.
- Une version est le commit de `master` étiqueté `vX.Y.Z`. C'est le workflow
  Release qui pose l'étiquette, jamais une personne.
- Toute autre construction se dit de développement : `0.2.0-dev+314c2c0` (le
  commit après `+`). Elle vient avant la `0.2.0`, qui lui est donc proposée.

`build.rs` donne au programme son commit et s'il est la version publiée,
d'après Git ou, sans lui (conteneur de l'AppImage), d'après `CRACOTTE_COMMIT`
et `CRACOTTE_TAG`. `src/app/version.rs` en tire le numéro montré par la page
d'accueil, « À propos » et `cracotte --version`.

## Branches

| Branche | Contenu | Reçoit |
|---|---|---|
| `master` | la version publiée | seulement `release/vX.Y.Z`, par pull request |
| `develop` | la prochaine version | toute autre branche, par pull request |
| `<type>/<issue>-<nom>` | un changement, fait depuis `develop` | des commits |

`master` et `develop` sont protégées sur GitHub : ni envoi direct, ni
suppression, et le CI doit être vert ([ci.md](ci.md)). Pour que Git le refuse
dès la machine, une fois par clone :

```bash
git config core.hooksPath .githooks
```

Les pull requests se fusionnent par un commit de fusion, jamais écrasées ni
rebasées : c'est là que `release.py` trouve ce que contient une version.

Tout changement a son issue. L'étiquette de la pull request choisit la
rubrique des nouveautés et le numéro de la version :

| Étiquette | Rubrique | Version |
|---|---|---|
| `enhancement` | Nouveautés | MINEUR |
| `bug` | Corrections | CORRECTIF |
| `documentation` | Documentation | CORRECTIF |
| aucune | Autres changements | CORRECTIF |

## Publier une version

1. `python3 packaging/release.py prepare` fait `release/vX.Y.Z` depuis
   `develop` et sa pull request vers `master` (`--dry-run` : montrer
   seulement).
2. La fusionner **publie** : le workflow Release construit l'AppImage, puis
   pose l'étiquette et publie la version avec ses nouveautés. Un échec de
   construction ne laisse rien derrière lui.
3. `python3 packaging/release.py finish` fait la pull request qui ramène
   `master` dans `develop`, au numéro suivant.

Les nouveautés sont le texte de la version sur GitHub : une ligne par pull
request, son titre. Il n'y a pas de fichier à tenir.

Ces pull requests sont faites avec le compte de l'utilisateur, pas par un
workflow : GitHub ne lance pas le CI sur celles qu'un workflow ouvre.

## AppImage

`packaging/linux/appimage/package.sh` la fait dans un conteneur (Docker),
dans `target/package/`. Elle tourne sur les distributions à glibc 2.34 ou
plus : RHEL 9, Debian 12, Ubuntu 22.04 et suivantes. Les licences de tout ce
qu'elle contient y sont jointes (`packaging/notices.py`, qui échoue s'il en
manque une).

## Dans le menu du bureau

`Ctrl+H i` (`src/app/desktop.rs`) écrit dans `$XDG_DATA_HOME` le lanceur, les
icônes et le type MIME que contient le programme, aux mêmes places
qu'`install.sh`. L'AppImage le propose quand on la lance sans document, tant
qu'on n'a pas répondu (`offer_launcher`).

- **Le lanceur porte son AppImage** (`X-Cracotte-AppImage`). Au démarrage, ses
  fichiers se mettent à jour avec elle ; si elle n'existe plus à cet endroit,
  il suit celle qui tourne. Une autre AppImage, qu'on essaie, n'y touche pas.
- **Sans cette marque, il n'est pas à nous** (`install.sh`, modifié à la
  main) : il n'est remplacé qu'après une question.
- **`install.sh --uninstall` retire les mêmes fichiers** : après lui,
  `Ctrl+H i` les remet.

## Mise à jour depuis l'application

`Ctrl+H m` (`src/app/update/`) demande à GitHub la dernière version publiée,
propose de l'installer, puis de redémarrer sur les mêmes documents.

- **Seule l'AppImage se remplace.** Compilé ou installé par `install.sh`,
  Cracotte ne fait qu'indiquer la version.
- **Le paquet se trouve par son nom**, que lui donne
  `packaging/linux/appimage/build.sh` : le changer empêcherait les versions
  déjà installées de se mettre à jour (un essai le vérifie).
- **Il est vérifié** par l'empreinte SHA-256 que GitHub publie, et ne vient
  qu'en HTTPS de ce dépôt. Cela trouve un fichier abîmé, pas une version
  faite par quelqu'un qui aurait pris le dépôt : il y faudrait une signature.
- **Il est préparé à côté du programme**, dans `.cracotte-update-…`, et le
  remplace par un renommage : tout échec laisse le programme tel qu'il était.
- **Rien ne part sans demande.** La recherche au démarrage (`Ctrl+H v`,
  `check_updates`) est désactivée par défaut. GitHub ne reçoit que la
  requête, sans rien sur l'utilisateur.
