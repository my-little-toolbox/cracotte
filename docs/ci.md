# Intégration continue

Linux seulement, dans `.github/workflows/`.

| Workflow | Quand | Quoi |
|---|---|---|
| `ci.yml` | chaque pull request ; `develop` après une fusion | `flow` : seules les branches de version vont dans `master`. `test` : mise en forme, licences, clippy, bibliothèque seule, tous les essais |
| `dependencies.yml` | dépendances changées ; chaque lundi | `cargo deny check` : failles connues, versions retirées, licences, provenance |
| `release.yml` | `master` après une fusion | AppImage, étiquette, version publiée ([versions.md](versions.md)) |

`flow` et `test` sont exigés pour fusionner dans `develop` et `master` : les
renommer demande de changer aussi la règle `protected` du dépôt.

## Cache

GitHub laisse une pull request lire ses propres caches et ceux de sa branche
de base, jamais ceux des autres. Seule `develop` en enregistre donc un, que
toutes lisent.

## Dépendances

- Les règles sont dans `deny.toml`. Une faille sans correction va dans son
  `ignore`, avec ce qu'elle peut faire à Cracotte et ce qu'on attend.
- Dependabot propose les nouvelles versions chaque semaine, groupées, vers
  `develop`. Il laisse de côté celles qui changent à la main : egui et
  eframe, avec Wasabi ; Typst, dont l'API change à chaque version.
- GitHub ne lit l'horaire et `.github/dependabot.yml` que dans `master` : un
  changement y prend effet à la version suivante.

## Essayer l'AppImage sans publier

```bash
gh workflow run release.yml --ref <branche>
```

Puis `gh run download <id>` : le fichier est gardé avec l'exécution, et le
programme se dit `X.Y.Z-dev+commit`. GitHub n'offre ce lancement qu'une fois
`release.yml` dans `master`, donc après la première version.
