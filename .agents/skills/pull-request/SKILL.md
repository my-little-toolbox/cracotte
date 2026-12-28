---
name: pull-request
description: D'un changement à develop - issue, branche, commits, pull request et son étiquette, CI, fusion, hooks Git. À lire avant tout changement destiné à un commit, et pour « ouvre une issue », « fais une branche », « commite », « pousse », « ouvre la PR », « fusionne », « le CI est rouge ». Pour publier une version, skill release.
---

# D'un changement à develop

`master` = la version publiée. `develop` = tout ce qui a été fait depuis.
Jamais de commit ni d'envoi dessus : une branche depuis `develop`, puis une
pull request vers `develop`. Seules les branches `release/vX.Y.Z` vont dans
`master` (skill `release`). Le détail : `docs/versions.md`, `docs/ci.md`.

1. **Hooks**, une fois par clone : `git config core.hooksPath .githooks`. Ils
   refusent commits et envois sur `master` et `develop`, l'envoi d'une
   étiquette `v*` et du code non mis en forme. Jamais de `--no-verify`.
2. **Issue** pour tout changement, même petit : `gh issue create`, en
   français, sans donnée personnelle. Le dépôt est **public**.
3. **Branche** `<type>/<issue>-<nom>` (`feat/12-remplacer`,
   `fix/15-curseur-liste`, `docs/…`, `ci/…`) :
   `git fetch origin && git switch -c fix/15-curseur-liste origin/develop`.
   `release/` est réservé. Si l'utilisateur a des changements en cours, ne pas
   les emporter : `git worktree add` dans un autre dossier.
4. **Avant d'envoyer** : skill `verifier-livrer`.
5. **Pull request** : `gh pr create --base develop --label <étiquette>`, avec
   `Closes #15` dans son texte.
   - Son titre est la ligne des nouveautés : écrit pour l'utilisateur, en
     français (« Remplacer un texte »), pas pour le développeur.
   - Étiquette : `enhancement` (Nouveautés, monte MINEUR), `bug`
     (Corrections), `documentation`, ou aucune (Autres changements) ; ces
     trois-là montent CORRECTIF.
6. **CI** : `flow` et `test` doivent être verts, `Dépendances` aussi si
   `Cargo.lock` ou `deny.toml` change. Corriger ce qui est rouge ; ne relancer
   que si la machine de GitHub est en cause.
7. **Fusion**, quand l'utilisateur la demande :
   `gh pr merge <n> --merge --delete-branch`. Toujours un commit de fusion,
   jamais `--squash` ni `--rebase` : `packaging/release.py` y trouve ce que
   contient une version.
8. **Marquer les issues** que ferme la pull request, une fois fusionnée :
   `gh issue edit <n> --add-label "pending release"`. Elles restent ouvertes
   jusqu'à la version, qui les ferme. Ce qui reste à faire :
   `gh issue list --search '-label:"pending release"'`.

Ni commit, ni envoi, ni pull request sans demande de l'utilisateur
(`AGENTS.md`).
