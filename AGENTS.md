# AGENTS.md — Cracotte

Prise de notes **WYSIWYG** en Rust + egui (eframe 0.37), à la manière du mode
Org d'Emacs, habillée façon CDE. Le `README.md` décrit les fonctionnalités et
le clavier, `docs/` le reste (sommaire `docs/README.md`) : `docs/site.md`
le site statique, `docs/format/` le format d'enregistrement `.crac`, une
page par sujet. Une page courte par sujet, jamais un fourre-tout.

## Attentes de l'utilisateur

- Lui répondre **en français** ; interface, commentaires et README en
  français, identifiants du code en anglais.
- **WYSIWYG** : on édite dans la page, jamais un source balisé. Pas
  d'éditeur « façon Markdown », pas de vue source à côté. Le fichier n'est
  qu'un format d'enregistrement.
- Code bien découpé ; `cargo run` doit fonctionner du premier coup.
- Linux seulement. `Cargo.lock` versionné.
- Le **rendu** doit rester intégrable à Wasabi (`../wasabi`) : la
  bibliothèque (`src/lib.rs` et ses modules) ne dépend que d'`egui` (plus
  `image` pour les images des documents, `syntect` et `two-face` pour la
  coloration du code, demandée : le plus de langages possible, assembleur
  compris), jamais d'`eframe` ni de
  `src/app/`. L'export PDF (`app/pdf/`, Typst) est propre à
  l'application : ses dépendances suivent l'option `app`. Wasabi l'utilise pour l'aperçu des `.crac`
  (zone d'informations en texte réduit : `DocTheme::text_size`). Toute
  taille dans `style.rs` se déduit de `theme.text_size`, jamais de
  `TEXT_SIZE` directement (valeur par défaut seulement ; test
  `everything_follows_the_text_size`).
- Pas d'obligation de fidélité au format Org : le format est le nôtre.
  Tout mot-clé du fichier (directives `@title`, `@api`…) est **en
  anglais**, jamais en français.
- Le titre du document est **facultatif** : un nouveau document n'en a
  pas, aucun texte par défaut.
- **Ni barre d'outils ni boutons** : une commande passe par un menu ou un
  raccourci. Le document colle au cadre de la fenêtre.
- **Cadre de fenêtre de CDE** (demandé) : dessiné par `app/window_frame.rs`
  (dimensions relevées sur le CDE de Solaris), sans décoration du bureau.
  Seuls boutons admis : ceux de sa barre de titre. Un clic dessus ne prend
  pas le clavier au document.
- **Aucune boîte de dialogue** (demandé) : toute interaction passe par le
  buffer du bas ou par une saisie dans la barre d'état (`app/prompt.rs`),
  de préférence une réponse d'**une seule lettre** (`prompt::Question`),
  lettre en évidence entre crochets : `[e]nregistrer, [n]e pas
  enregistrer, [o]ups`. Échap y renonce. Une question sur un document
  l'affiche d'abord. Erreurs : message de la barre d'état.
- Fenêtre façon Emacs : document courant en haut, **pas d'onglets**
  (demandé). On change de document en anneau (Ctrl+F → / ←) ou par la
  liste des documents (Ctrl+F l). **Buffer du bas** (`Pane` : aide,
  `HelpPane` ; liste des documents, `buffer_list.rs` ; ou choix d'un fichier, `file_browser.rs` :
  Ouvrir et Enregistrer sous ne passent **jamais** par une boîte de
  dialogue, le nom à enregistrer se saisit dans la barre d'état ; ou agenda,
  `app/agenda.rs`, calcul dans `agenda.rs` ; ou plan du document,
  `app/outline.rs`, calcul dans `outline.rs`, filtré par la barre d'état ; ou formulaire d'une
  instruction, `app/form.rs`, seul modifiable) : texte riche en lecture seule,
  redimensionnable, fermable par Échap. L'aide passe par l'éditeur en
  **lecture seule** (`EditorState::read_only` : champs sur un `&str`,
  curseur et liens sans modification), pas par `render::show`. La zone qui
  a le clavier est `pane_focus`, décidé par les commandes et les clics puis
  imposé aux champs (`settle_focus`) : ne pas le déduire du champ focalisé.
  Toute page du manuel sauf `index` commence et finit par un lien
  `doc://index` (test). C'est l'endroit où afficher de
  l'aide ou tout texte riche non modifiable, pas la barre d'état. Il
  **prend le clavier à son ouverture** (`pane_focus` : flèches, pages,
  Début, Fin, et Entrée dans la liste, lus dans `raw_input_hook` ;
  défilement appliqué par `Scroll`), le rend au premier clic dans le
  document ou par Ctrl+D o. Zone sans le clavier : ligne de mode
  `mode_line_inactive` du thème.
- **Menu contextuel** (demandé) : le clic droit ouvre le même menu sur tout
  texte et sur les images : presse-papiers, puis ce qui a un sens pour le
  lien, la date et la sorte de bloc cliqués, et rien d'autre
  (`app/context_actions.rs` ; libellés et raccourcis tirés de `BINDINGS`).
  Une nouvelle commande sur un bloc y a sa place ; la recherche d'actions
  met les mêmes en tête (demandé). Tout nouveau champ de saisie
  passe par `context::field` après `TextEdit::show`, et son `ContextClick`
  par `open_context_menu`.
- **Raccourcis composés** (décidé avec l'utilisateur) : Ctrl+<préfixe
  mnémonique> puis une touche (`Ctrl+K k` coche, `Ctrl+T +` monte un titre).
  Ctrl+C, Ctrl+V, Ctrl+X restent au presse-papiers : jamais de préfixe
  sur ces lettres (ni sur Ctrl+A, Ctrl+Z, Ctrl+Y, utilisés par egui). Un
  préfixe peut prendre une touche d'édition d'egui (Ctrl+K efface jusqu'à
  la fin de ligne) : l'interception passe avant.
  Pas de raccourci direct (Ctrl+S, Alt+flèches…) en dehors des touches de
  frappe de l'éditeur (Entrée, Retour arrière, Suppr, ↑/↓), des
  **Ctrl+flèches** (d'un titre à l'autre, demandées pour les enchaîner sans
  préfixe ; entrées de menu `Ctrl+T` + flèche ; Alt+←/→ gardent le mot à
  mot d'egui) et de **Ctrl+Espace**, la recherche d'actions (demandée ; `app/actions.rs`,
  entrée de menu `Ctrl+H r`) : la frappe dans la barre d'état filtre
  toutes les actions (début de mot, mots clefs `keymap::KEYWORDS`, flou),
  proposées dans le buffer du bas avec leur raccourci. Le préfixe en
  attente s'affiche dans le buffer de raccourcis (première zone de la barre
  d'état) ; Échap l'annule. Tout raccourci est dans un menu, texte complet
  en face. `h` après tout préfixe ouvre son aide (descriptions de la
  table) dans le buffer d'aide.

## Commandes

```bash
cargo run -- exemples/demo.crac
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --lib --no-default-features   # la bibliothèque seule, sans eframe
tools/coverage.sh                         # couverture par fichier (ou : lignes jamais exécutées d'un fichier)
```

## Tests

Tout changement a le sien, au plus près de ce qu'il change (demandé : « on
doit se blinder là-dessus ») :

- **Fonction pure** : dans son fichier (`ops.rs`, `parse.rs`, `formula.rs`…).
- **Format et `ops`** au hasard, graines fixes : `src/random_tests.rs`. Un
  nouveau signe ou une nouvelle opération s'ajoute à ses listes.
- **Interface** : `src/app/tests/`, la vraie application sans fenêtre
  (`Bench` : `write`, `chord("k k")`, `click_on`, `sees`, `says`, `is`,
  `file`). `everything.rs` essaie toutes les commandes de `BINDINGS` sur
  chaque sorte de bloc, et des gestes au hasard.
- **Terminal** (`--site`, `--deploy`) : `tests/cli.rs`.

Les essais ne touchent jamais au bureau ni aux préférences de
l'utilisateur : fichiers donnés par `Places` (`CracotteApp::with_places`),
`xdg_open` et `notify` sans effet sous `cfg!(test)`. Tout nouveau programme
lancé par l'application, tout accès au réseau (`app/version.rs`,
`app/update/`) suit la même règle. Un bug corrigé laisse un essai
qui échouait avant lui.

## Règles

1. Toute modification de structure passe par `ops.rs` (fonctions pures,
   testées, positions en caractères) ; `editor.rs` ne fait que lire le
   clavier et appeler `ops`.
2. Éditeur et rendu ont la même apparence : tout ce qui se voit (police,
   couleur, retrait, espacement, cases, flèches) est dans `style.rs`.
   Curseur **plein et clignotant** (allumé dès qu'il bouge), comme sur les vieux terminaux (demandé) : tout champ
   de saisie passe par `style::BlockCursor` (`before` avant le champ,
   `paint` après `TextEdit::show`), jamais la barre d'egui.
3. Un bloc est identifié par `BlockId` (stable tant que le document est
   ouvert), jamais par son indice : repli, curseur et identifiants egui en
   dépendent.
4. Écrire puis relire redonne le même document : toute nouvelle syntaxe
   s'ajoute à `syntax::classify`, à `parse`/`serialize` et au test
   `writing_then_reading_gives_the_same_document`.
5. Configuration selon la norme freedesktop, comme Wasabi :
   `$XDG_CONFIG_HOME/cracotte/` (`app/conf.rs`, écriture atomique, jamais
   de lien symbolique suivi). Un réglage persistant s'ajoute à `Settings`
   **et** à `preferences.rs` (`parse` et `serialize`), et à la page
   `manual/configuration.crac`. Ce qui n'est pas un réglage (fichiers
   récents, `app/recent.rs`) va dans `$XDG_STATE_HOME/cracotte/`
   (`conf::state_dir`). Trois thèmes, CDE Classic, CDE Emacs et CDE Solaris
   (`Theme`, `src/theme.rs`), écrits dans le code et propres à Cracotte :
   ni feuille de style, ni thème partagé avec Wasabi, ni egui
   clair/sombre (demandé). Une couleur du document est un champ de
   `DocTheme`, à donner dans `CLASSIC`, `EMACS`, `SOLARIS` et `from_visuals`
   (employé par Wasabi, et par `paper` pour le PDF). Le site et l'export HTML prennent le
   thème actuel (sauf `@site.theme`) ; un `style.css` à la racine du site
   s'ajoute après lui, un `script.js` est chargé s'il existe (demandé) :
   aucun autre JavaScript dans les pages.
   L'habillage (`app/cde.rs`) a les mêmes formes dans tous les thèmes ; ses
   couleurs sont une `Palette` : `DEFAULT` (Classic, Emacs) ou `SOLARIS`,
   lue par `cde::palette(ctx)`. Les tests
   et les essais sous Xvfb utilisent un `XDG_CONFIG_HOME` et un
   `XDG_STATE_HOME` isolés, jamais celui de l'utilisateur.
6. Aucune perte de données : écriture par `app/files.rs` (temporaire puis
   renommage), confirmation avant d'abandonner des modifications ou de
   remplacer un fichier. Un document chiffré (`app/crypt.rs`, clef dans
   `Buffer`) : tout texte écrit passe par `Buffer::encode`, toute lecture
   teste `cracotte::is_encrypted` (mot de passe dans la barre d'état,
   masqué) ; la bibliothèque ne déchiffre jamais.
7. Couleurs : celles du document dans `theme.rs` (`DocTheme`), celles de
   l'habillage dans `app/cde.rs`, jamais de constante de couleur ailleurs.
   Reliefs et flèches : `app/bevel.rs`. Vérifier `cde/classic`,
   `cde/emacs` et `cde/solaris`.
   Toute zone qui défile passe par `app/scrollbar.rs` (barres de Motif
   dessinées par-dessus celles d'egui, rendues inertes ; mécanique reprise
   de Wasabi), jamais `ScrollArea::show` seul.
8. Toute modification du format met à jour sa page de `docs/format/`
   (nouvelle page : listée dans `docs/README.md` et `docs/format/README.md`)
   et `exemples/demo.crac` ; du site, `docs/site.md` et `exemples/site/`.
   Liens : `Block::links` (positions en caractères), jamais de balisage
   dans `Block::text`. `[texte](cible)` n'existe que dans le fichier
   (`inline.rs`). Toute modification du texte d'un bloc fait suivre ses
   liens (`inline::adjust`, ou dans `ops`). Les cibles s'ouvrent dans
   `app/links.rs` (`xdg-open` pour le web et les fichiers) ; une saisie
   de l'utilisateur passe par la barre d'état (`app/prompt.rs`).
9. Un raccourci s'ajoute **uniquement** dans `app/keymap.rs` (`BINDINGS`) :
   les menus en sont tirés.
10. **Le manuel suit le code** : `manual/*.crac` (intégré par `build.rs`) est
   l'aide de l'application. Tout raccourci a son entrée, un titre
   `Ctrl+K k — Libellé`, dans la page de son préfixe (`PREFIXES` : préfixe,
   domaine, page) ; toute modification visible y est décrite dans la même
   livraison. Le test `the_manual_documents_every_shortcut` vérifie les
   raccourcis, les `h` et les pages. `index.crac` est l'accueil et le
   sommaire (Ctrl+H h) : une nouvelle page y figure. Texte en français,
   mots-clés du fichier (`@title`) en anglais.
   Les tests de ce fichier vérifient qu'aucun raccourci n'est en double.
   Les touches sont interceptées dans `raw_input_hook`, avant egui.

## Skills

Lire le `SKILL.md` concerné avant de travailler (dossier `.agents/skills/`,
aussi visible sous `.claude/skills`) : `ajouter-raccourci`,
`interaction-utilisateur`, `modifier-format`, `pull-request`, `release`,
`reglage-theme`, `test-visuel`, `verifier-livrer`.

## Réseau

Cracotte ne se connecte que si l'utilisateur le demande : mise en ligne d'un
site (`git`), recherche d'une nouvelle version (Ctrl+H m, ou à chaque
démarrage si `check_updates` est activé ; non par défaut).

## Installation

`packaging/linux/` : `install.sh` (comme celui de Wasabi : `~/.local` sans
sudo, `/usr/local` en root, `--prefix`, `--uninstall`, `DESTDIR`),
`cracotte.desktop`, `cracotte.metainfo.xml`, `cracotte-mime.xml` (type
`application/x-cracotte`, `*.crac`, sous-type de `text/plain`). Le nom du
lanceur, de l'icône et `StartupWMClass` restent l'`APP_ID` de `main.rs`, et
le type MIME celui du paquet MIME : test
`desktop_entry_matches_the_window_app_id`. Essais d'installation : toujours
avec `--prefix` dans un dossier temporaire et `XDG_DATA_HOME`/`HOME`
isolés, jamais dans le `~/.local` de l'utilisateur.

## egui 0.37

Mêmes pièges que dans Wasabi (`../wasabi/.agents/skills/interface-themes-icones`) :
`eframe::App::ui`, `Panel::top/left/bottom`, `MenuBar::new().ui`,
`ui.close()`, `Id::unique`/`ui.scope_id()`, `CharIndex(usize)` pour les
curseurs. L'éditeur retire du flot d'entrée les touches qu'il traite
(`take_key`) **avant** d'afficher le champ, et place le curseur par
`TextEditState::load/store`. `consume_key` ignore Maj et Alt : comparer avec
`Modifiers::matches_exact`. En cas de doute, lire
`~/.cargo/registry/src/*/egui-0.37.*`.

## Test visuel

`Xvfb :97`, `xdotool` (donner le focus avec `xdotool windowfocus` avant une
touche : pas de gestionnaire de fenêtres ; `type --delay 40`),
`import -window root`. Travailler sur une copie de `exemples/demo.crac`.
**`cargo build` avant** : `clippy` et `test` ne recompilent pas
`target/debug/cracotte`. Arrêter les processus par leur numéro
(`kill $P`), jamais par `pkill` : il fermerait aussi la fenêtre de
l'utilisateur.

## Dépôt

`origin` : GitHub, `my-little-toolbox/cracotte`, **public**. `master` est la
version publiée, `develop` la prochaine ; toutes deux protégées, elles ne
changent que par des pull requests. Tout changement a son issue, sa branche
`<type>/<issue>-<nom>` faite depuis `develop` et sa pull request vers
`develop` (skill `pull-request`) ; `master` ne reçoit que des versions (skill
`release`). Numéros, branches, mise à jour : `docs/versions.md` ; CI :
`docs/ci.md`. Ni commit ni envoi sans demande.
