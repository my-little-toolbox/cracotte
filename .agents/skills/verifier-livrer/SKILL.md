---
name: verifier-livrer
description: Liste de contrôle avant de rendre un changement de Cracotte (vérifications, manuel, README, règles du dépôt).
---

# Vérifier avant de livrer

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --lib --no-default-features   # rendu intégrable à Wasabi, sans eframe
cargo build                               # avant tout test visuel
```

Contrôles :

- **Tests** : tout changement a le sien, au bon endroit (`AGENTS.md`,
  « Tests ») ; `tools/coverage.sh src/<fichier>.rs` montre les lignes
  qu'aucun n'exécute.
- **Manuel** (`manual/*.crac`) décrit tout changement visible, dans la même
  livraison ; une nouvelle page figure dans `index.crac` et commence et
  finit par un lien `doc://index`.
- README (fonctionnalités, tableau des préfixes) et la page de
  `docs/format/` si le format change ; `docs/site.md` si le site change,
  `docs/pdf.md` si l'export en PDF change.
- Interface en français, identifiants en anglais, mots-clés du fichier en
  anglais.
- Ni barre d'outils, ni bouton, ni boîte de dialogue (skill
  `interaction-utilisateur`).
- `src/lib.rs` et ses modules ne dépendent que d'egui (plus image,
  syntect et two-face, voir `AGENTS.md`).
- Code mort : le compilateur ne signale pas un `pub` inutilisé de la
  bibliothèque. Avant de laisser un `pub`, chercher son emploi dans `src/`
  **et** dans `../wasabi/src` ; sans emploi ailleurs, il est privé.
- Coût par image : l'éditeur, l'agenda et le plan se recalculent à chaque
  image. Rien qui parcoure tout le document pour chaque bloc
  (`entry_heading`, `index_of`, `Date::today` dans une boucle sur les blocs) :
  suivre la valeur au fil de la boucle, ou la calculer avant.
- Skills et `AGENTS.md` : les fichiers et fonctions qu'ils citent existent
  toujours là où ils le disent.
- Changement visible : essai sous Xvfb (skill `test-visuel`).
- Dépendance ajoutée : `python3 packaging/notices.py target/notices` trouve sa
  licence, `deny.toml` l'accepte.
- Ne pas committer sans demande ; `Cargo.lock` versionné. Branche et pull
  request : skill `pull-request`.

Répondre à l'utilisateur en français : ce qui a changé, ce qui a été
vérifié, ce qui ne l'a pas été.
