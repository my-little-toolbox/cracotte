---
name: release
description: Publier une version de Cracotte - packaging/release.py (numéro, nouveautés, branche release/vX.Y.Z et sa pull request vers master), workflow Release (AppImage, étiquette, version sur GitHub), retour à develop. Pour « publie une version », « prépare la release », « passe develop sur master », « quelles sont les nouveautés », « construis l'AppImage », « la release a échoué ».
---

# Publier une version

Deux pull requests, le reste est automatique. Fusionner la première
**publie** : seulement quand l'utilisateur le dit pour cette version. Le
détail : `docs/versions.md`.

1. **Regarder** : `python3 packaging/release.py prepare --dry-run` montre le
   numéro et les nouveautés, sans rien envoyer. Rubrique ou titre à revoir :
   corriger l'étiquette ou le titre de la pull request sur GitHub. Un autre
   numéro : le donner (`prepare 1.0.0`).
2. **Préparer** : la même commande sans `--dry-run`. Elle fait
   `release/vX.Y.Z` depuis `develop` (version de `Cargo.toml` et
   `Cargo.lock`, ligne `<release>` des métadonnées) et sa pull request vers
   `master`. Si `develop` bouge avant la fusion, supprimer la branche et
   recommencer.
3. **Fusionner**, CI vert et accord de l'utilisateur :
   `gh pr merge <n> --merge --delete-branch`.
4. **Suivre** le workflow Release (`gh run watch`), puis vérifier
   `gh release view vX.Y.Z` : l'AppImage y est, avec les nouveautés.
5. **Revenir à develop** : `python3 packaging/release.py finish` ouvre la pull
   request qui ramène `master` et monte le numéro. La fusionner de même :
   `prepare` refuse la version suivante sans elle.
6. **Issues** : fermées par la fusion ; retirer `pending release` n'est pas
   nécessaire.

`prepare` et `finish` travaillent dans une copie temporaire : la branche et
les changements de l'utilisateur ne bougent pas.

## En cas d'échec

- **L'AppImage échoue** : ni étiquette ni version encore. Machine de GitHub en
  cause : `gh run rerun <id> --failed`. Sinon, corriger par une pull request
  vers `develop` et relancer `prepare` : le numéro est resté libre.
- **La version publiée est mauvaise** : `gh release edit` pour son texte.
  Jamais déplacer ni réemployer une étiquette publiée : publier un nouveau
  CORRECTIF.
- **Licence manquante** (`packaging/notices.py`) : prendre le texte dans le
  dépôt de la crate, l'ajouter à `packaging/notices/` et à `SUPPLEMENTS`.

## L'AppImage seule

Sur la machine, avec Docker : `packaging/linux/appimage/package.sh`, résultat
dans `target/package/`. Sur GitHub, sans publier :
`gh workflow run release.yml --ref <branche>`, puis `gh run download <id>`.
