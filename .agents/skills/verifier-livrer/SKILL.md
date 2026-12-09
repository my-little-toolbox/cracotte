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

- **Manuel** (`manual/*.crac`) décrit tout changement visible, dans la même
  livraison ; une nouvelle page figure dans `index.crac` et commence et
  finit par un lien `doc://index`.
- README (fonctionnalités, tableau des préfixes) et la page de `docs/format/` si le
  format change ; `docs/site.md` si le site change.
- Interface en français, identifiants en anglais, mots-clés du fichier en
  anglais.
- Ni barre d'outils, ni bouton, ni boîte de dialogue (skill
  `interaction-utilisateur`).
- `src/lib.rs` et ses modules ne dépendent que d'egui (plus image,
  syntect et two-face, voir `AGENTS.md`).
- Changement visible : essai sous Xvfb (skill `test-visuel`).
- Ne pas committer sans demande ; `Cargo.lock` versionné.

Répondre à l'utilisateur en français : ce qui a changé, ce qui a été
vérifié, ce qui ne l'a pas été.
