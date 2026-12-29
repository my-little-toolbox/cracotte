# Cracotte

Prise de notes **WYSIWYG** à la manière du mode Org d'Emacs, en Rust et
egui, habillée façon **CDE** (Common Desktop Environment), avec le thème
**CDE Emacs** (fond `DarkSlateGray`, texte `wheat`).

On écrit directement dans la page, comme dans un traitement de texte : pas
de balisage à taper. Le fichier `.crac` n'est que le format d'enregistrement
(texte brut, voir [le format](docs/format/README.md)).

Toute la documentation : [docs/](docs/README.md), dont le guide
**[Publier un site](docs/site.md)**.

## Lancer

```bash
cargo run -- exemples/demo.crac
```

Un chemin qui n'existe pas ouvre un document vide, créé au premier
enregistrement (comme `find-file`). Plusieurs fichiers peuvent être donnés.
Sans fichier, une **page d'accueil** s'affiche, comme celle de Vim : logo,
nom aux couleurs de l'arc-en-ciel (lisibles sur tout thème), version et les
cinq derniers fichiers ouverts, numérotés (leur chiffre ou un clic les
ouvre ; liste dans `$XDG_STATE_HOME/cracotte/recent-files`). Échap, et
elle seule, l'efface et laisse place à un nouveau document.

Publier un dossier de documents en site statique, sans ouvrir de fenêtre
(dans `exemples/site/public`, ou dans le dossier donné en second) :

```bash
cargo run -- --site exemples/site
```

## Installer

Le plus simple : l'**AppImage** de la
[dernière version](https://github.com/my-little-toolbox/cracotte/releases/latest),
un seul fichier à rendre exécutable et à lancer (glibc 2.34 ou plus : Debian
12, Ubuntu 22.04, RHEL 9 et suivantes). Elle se met à jour depuis Cracotte
(`Ctrl+H m`) et s'ajoute au menu du bureau, avec son icône et l'ouverture des
`.crac` : elle le propose au premier lancement (`Ctrl+H i` ensuite).

Depuis les sources, comme Wasabi, selon les emplacements freedesktop :

```bash
packaging/linux/install.sh                 # dans ~/.local, sans sudo
sudo packaging/linux/install.sh            # dans /usr/local
packaging/linux/install.sh --uninstall     # retire ces fichiers, et eux seuls
```

Le script compile (`cargo build --release --locked`) puis installe le
programme, le lanceur `cracotte.desktop` (menu des applications), l'icône
(`assets/icons/app.svg`), les métadonnées AppStream et le **type MIME des
documents** : `application/x-cracotte`, extension `.crac`, sous-type de
`text/plain` (`packaging/linux/cracotte-mime.xml`). Les `.crac` s'ouvrent
alors dans Cracotte depuis le gestionnaire de fichiers ; un éditeur de texte
reste proposé. Les préférences sont conservées à la
désinstallation.

Icône des documents : `assets/icons/document.svg` (page blanche et logo de
Cracotte), installée comme icône du type (`application-x-cracotte`) ; sans
elle, un `.crac` aurait l'icône d'un fichier texte. Wasabi a la même.

## Fonctionnalités

- Blocs : titres de niveau 1 à 6, paragraphes, cases à cocher imbriquées.
  Titre du document **facultatif** : absent d'un nouveau document, ajouté
  par `Ctrl+T d` (menu *Insertion*) ; vidé, il disparaît.
- **Tout passe par les menus ou les raccourcis** : pas de barre de boutons.
- Plusieurs documents ouverts, **sans onglets** : le document courant
  occupe la fenêtre d'un bord à l'autre. On passe de l'un à l'autre en
  anneau (`Ctrl+F →` / `Ctrl+F ←`) ou par la liste des documents
  (`Ctrl+F l`) dans le buffer du bas : un clic, ou ↑ ↓ puis Entrée.
- **Documents chiffrés** par un simple mot de passe (`Ctrl+F c`, retiré
  par `Ctrl+F d`) : Argon2id puis XChaCha20-Poly1305, fichier resté texte
  (`docs/format/chiffrement.md`). Le mot de passe se tape à l'ouverture, masqué, dans
  la barre d'état ; il n'est jamais enregistré.
- **Site web statique** (`Ctrl+F w`, ou `cracotte --site dossier`) : le
  dossier qui contient un `site.crac` devient un site sobre, sans
  JavaScript, une page HTML par document, avec une barre de navigation
  tirée de `menu.crac` (sous-menus au survol). Images intégrées sorties en
  fichiers sous un nom tiré de leur contenu, fichiers liés recopiés, liens
  entre documents récrits, couleurs du thème actuel ou d'un autre au
  choix, à retoucher par un `style.css` à la racine du site ; un
  `script.js` et une icône (`favicon.svg`, `.png` ou `.ico`), facultatifs,
  y sont pris en compte. Exemple :
  `exemples/site/` ; guide : [docs/site.md](docs/site.md). Hors d'un
  site, `Ctrl+F w` exporte le document seul : `notes.crac` donne
  `notes.html` à côté, page autonome (feuille de style et images dedans).
- **Mise en ligne du site** (`Ctrl+F m`, ou `cracotte --deploy dossier`) :
  poussé par `git` sur la branche `gh-pages` du dépôt que donne
  `@site.deploy` dans `site.crac`, pour GitHub Pages ; guide :
  [docs/site.md](docs/site.md#mettre-en-ligne).
- **Mise à jour depuis l'application** (`Ctrl+H m`) : cherche la dernière
  version publiée sur GitHub, remplace l'AppImage après vérification et
  redémarre sur les mêmes documents. `Ctrl+H v` la fait chercher à chaque
  démarrage ; sans cela, rien ne part sur le réseau
  ([docs/versions.md](docs/versions.md#mise-à-jour-depuis-lapplication)).
- **Export en PDF** (`Ctrl+F p`) : le document seul, mêmes règles que
  l'export en HTML, mais pleine largeur, au format A4 par défaut
  (`pdf_paper` dans les préférences) ; `notes.crac` donne `notes.pdf` à
  côté. Mis en page par Typst, intégré : aucun programme à installer.
  Guide : [docs/pdf.md](docs/pdf.md).
- **Buffer du bas**, sous le document, comme les fenêtres `*Help*` et
  `*Buffer List*` d'Emacs : texte riche en lecture seule, redimensionnable
  en faisant glisser la ligne de mode du document (comme dans Emacs ; hauteur retenue), fermé par Échap, `Ctrl+H f` ou le menu
  *Aide*. Il affiche l'aide (`h` après n'importe quel préfixe : ses
  commandes et ce qu'elles font), la liste des documents ouverts ou le
  choix d'un fichier.
- **Recherche d'actions** (`Ctrl+Espace`, ou `Ctrl+H r`), pour un
  raccourci oublié : la frappe, dans la barre d'état, filtre toutes les
  commandes (début de mot, mots clefs comme « sauver » pour Enregistrer,
  ou lettres dans l'ordre comme « enrsous »), sans égard aux accents ; le
  buffer du bas les propose avec leur raccourci, celles qui ont un sens
  au curseur d'abord (les mêmes que dans le menu contextuel). ↑ ↓ choisissent, Entrée
  ou un clic lance, Échap renonce.
- **Plan du document** (`Ctrl+T t`, menu *Aller*) pour les longs
  documents : les titres, en retrait et numérotés, dans le buffer du bas,
  celui de la section du curseur déjà choisi. La frappe, dans la barre
  d'état, filtre les titres (comme la recherche d'actions ; les titres
  parents restent pour le contexte) ; ↑ ↓ choisissent et le document montre
  le titre choisi, Entrée ou un clic y va (en dépliant), `Ctrl+T p` revient
  où l'on était. Tab replie une branche, Maj+Tab règle la profondeur ;
  Alt+↑ ↓ déplacent la section choisie, Alt+← → changent son niveau.
  **Ctrl+↑ / Ctrl+↓** vont au titre précédent / suivant, **Ctrl+← /
  Ctrl+→** à la section précédente (ou parente) / suivante de même niveau,
  sans préfixe pour les enchaîner.
- **Ouvrir et enregistrer sous passent par le buffer du bas**, pas par une
  boîte de dialogue : `..`, les dossiers, puis les seuls documents `.crac`.
  Un clic, ou ↑ ↓ puis Entrée, entre dans un dossier ou ouvre un document ;
  Retour arrière remonte. On part du dossier du document courant, sinon de
  celui du lancement (terminal) ou du dossier personnel (bureau). Pour
  enregistrer sous, `./` choisit le dossier affiché, puis le nom se tape
  dans la barre d'état.
  **Il prend le clavier à l'ouverture** : dans l'aide, un curseur plein se
  déplace comme dans un document (lecture seule) et Entrée suit un lien ;
  dans la liste, ↑ ↓ choisissent. Pg.préc / Pg.suiv défilent d'une page.
  Chaque page d'aide a un lien vers le sommaire en haut et en bas.
  Un clic dans le document lui rend le clavier, un clic dans le buffer le
  lui redonne ; `Ctrl+D o` passe de l'un à l'autre (comme `C-x o`). La
  ligne de mode de la zone qui n'a pas le clavier est grisée.
- Titres repliables (triangle, Tab et Maj+Tab comme dans Org), avancement `[2/5]` des sections.
  Le contenu d'une section (paragraphes, cases, sous-titres) s'aligne sur
  le texte de son titre, comme l'`org-indent-mode` d'Emacs.
- **Le document se rouvre comme on l'a laissé** : repli des sections et
  place du curseur sont enregistrés dans le fichier, en instructions
  cachées (`@fold closed` sous un titre, `@cursor 4:12` en tête). Cela ne
  rend pas le document modifié ; à la fermeture, un fichier dont seul cet
  état a changé est réécrit sans question.
- **Instructions** `@…` (comme les mots-clés d'Org) : cachées dans la page,
  `Ctrl+D @` les affiche, en lecture seule ; `Ctrl+D i` modifie celle du
  curseur par un **formulaire** dans le buffer du bas (une ligne par clef
  pour `@api.url …`, `@api.method …`). Collée sous un bloc, une instruction
  le concerne ; en tête ou après une ligne vide, elle concerne le document.
- **Recherche** dans le document (`Ctrl+D f`) : le texte se tape dans la
  barre d'état, qui compte les occurrences ; elles sont mises en évidence
  dans la page (sections repliées dépliées), ↑ ↓ passent de l'une à
  l'autre, Entrée y place le curseur, Échap le laisse où il était.
- **Tâches**, à la manière d'Org : un titre porte un état, À FAIRE ou FAIT
  (`* TODO …` dans le fichier ; un clic sur l'état le fait passer au
  suivant), et une priorité A à C, en pastille rouge, orange ou jaune
  (`[#A]` à `[#C]` dans le fichier). L'avancement d'une section
  compte ses cases et ses sous-titres qui sont des tâches (un sous-titre
  tâche compte pour un : on découpe une tâche en tâches plus petites), en
  fraction `[3/5]` ou en pourcentage `[60%]`. Tout coché, un titre À FAIRE
  passe à FAIT ; une case décochée, ajoutée vide ou déplacée dans sa section le remet à À FAIRE (de proche en proche). `Ctrl+E m` ne montre que le
  chemin des tâches à faire.
- **Listes** à cocher, à puces, numérotées ou de dialogue (`- [ ]`, `-`,
  `1.`, `—` dans le fichier), mélangées d'un niveau à l'autre, avec sous-listes : Tab et
  Maj+Tab imbriquent et désimbriquent, Entrée continue la liste, les
  numéros se recomptent d'eux-mêmes.
- Cases imbriquées comme dans Org : cocher une case coche celles qui en
  dépendent ; une case se coche d'elle-même quand toutes les siennes le
  sont, affiche leur avancement `[1/3]` et porte un trait si elle est en
  partie faite.
- **Liens** sur un passage du texte (`[texte](cible)` dans le fichier) :
  pages web, fichiers (`xdg-open`), autres documents Cracotte (`crac://`),
  pages de l'aide (`doc://`). Un clic ou Entrée (curseur sur le lien)
  l'ouvre. `Ctrl+N n` en crée un : son texte puis sa cible se tapent dans
  la barre d'état, comme dans le minibuffer d'Emacs (une sélection fournit
  le texte) ; `Ctrl+N e` le modifie, `Ctrl+N d` le retire.
- **Mise en forme** du texte : gras, italique, souligné, barré et code
  dans le texte (`Ctrl+M g`, `i`, `s`, `b`, `c` sur la sélection ou le mot
  du curseur ; de nouveau, le style est retiré). Dans le fichier, comme en
  Markdown : `**gras**`, `*italique*`, `++souligné++`, `~~barré~~`,
  `` `code` ``. egui n'ayant pas de police grasse, le gras est repassé,
  comme sur une machine à écrire.
- **Citations** (`> texte`) et **boîtes** d'information, d'avertissement
  ou de danger (`> [info]`, `> [warning]`, `> [danger]` en tête) : comme
  un bloc de code, Entrée y passe à la ligne et l'on en sort par les
  flèches (`Ctrl+P c`, `i`, `a`, `d`).
- **Images** (PNG, JPEG, WebP, GIF), blocs à part dans la page :
  `Ctrl+O i` en choisit une dans le buffer du bas, puis la barre d'état
  demande `[l]ier, [i]ntégrer, [o]ups` ; `Ctrl+V` colle une image copiée
  (capture d'écran), intégrée ; `Ctrl+C` et `Ctrl+X` copient et coupent
  l'image sélectionnée, collée telle quelle dans un autre document. Un clic sélectionne l'image ; ses poignées
  (bord droit, bord bas, coin bas droit) la redimensionnent, `Ctrl+O +` /
  `-` / `o` aussi au clavier ; sa taille s'enregistre (`@image.size`).
  Une image intégrée garde son fichier tel quel (une image collée est
  compressée sans perte, WebP ou PNG) ; ses données, en base64, sont
  rangées une seule fois en fin de fichier (`@data`), hors du texte.
- **Menu contextuel** (clic droit) sur tout texte et sur les images :
  couper, copier, coller, puis les actions de ce qui est cliqué : lien,
  date, mise en forme, section d'un titre, liste, rangée et colonne d'un
  tableau, langage du code, taille d'une image ; monter, descendre,
  transformer un bloc, insérer après lui.
- **Blocs de code** colorés selon leur langage, parmi deux cents environ
  (grammaires de Sublime Text par `syntect`, jeu de `bat` : assembleurs
  x86_64 et ARM, C, Rust, Python, SQL, Shell…) : `Ctrl+O c` demande le
  langage dans la barre d'état (son début ou son extension suffit : `py`,
  `asm`), puis on écrit comme dans un éditeur de programmes : chasse fixe,
  Entrée garde l'indentation (et ne sort jamais du bloc), Tab et Maj+Tab
  indentent ou désindentent (la sélection aussi) ; ↑ et ↓ en sortent. Les couleurs viennent du thème et suivent dans le site
  publié (classes CSS de `style.css`).
- **Tableaux** comme ceux d'Org (`| a | b |` dans le fichier), édités
  dans la page : colonnes à la largeur de leur plus large cellule, nombres
  à droite, traits entre des groupes de rangées (au-dessus du premier :
  l'en-tête). Tab et Maj+Tab passent d'une cellule à l'autre, Entrée à la
  rangée suivante (et en ajoutent une au bout) ; `Ctrl+L n` crée un
  tableau (taille dans la barre d'état) ou convertit le paragraphe du
  curseur (tableau collé, CSV) ; `Ctrl+L` insère, retire, déplace rangées
  et colonnes, pose des traits, aligne, trie (`[a]lphabétique,
  [n]umérique, [d]ate…`), additionne une colonne. Formules du tableur
  d'Org (`$4=$2*$3`, `@>$2=vsum(@I..@II)`, `;%.2f`), recalculées à chaque
  modification, rangées dans des instructions `@formula` ; liens et dates
  dans les cellules. Dans le site : `<table>`, en-tête `<thead>`.
- **Étiquettes** (les *tags* d'Org) sur les titres, affichées en badges
  (`:projet:bon à savoir:` en fin de ligne dans le fichier) : `Ctrl+G n` en
  ajoute (saisies dans la barre d'état, séparées par des virgules, espaces
  permises), `Ctrl+G d` en retire une (d'une lettre). Un sous-titre hérite
  des étiquettes des titres qui le contiennent ; elles s'affichent avant
  les siennes, en badges cerclés. L'agenda trie les titres par étiquettes
  (`Ctrl+R g`).
- **Dates** (les *timestamps* d'Org, `<2026-12-08 Tue 10:00 +1w>` dans le
  fichier) affichées en français dans la page (`mar. 8 déc. 2026 10:00,
  chaque semaine`) : `Ctrl+J .` en pose une au curseur (`Ctrl+J !` :
  inactive), saisie dans la barre d'état avec un aperçu immédiat (`demain
  10h`, `ven`, `+3`, `15/12`, `8 déc`, `8/12 au 10/12`, répétition `+1s`,
  alerte `-3j`). Un titre a une **date prévue** (`Ctrl+J p`, `SCHEDULED:`)
  et une **échéance** (`Ctrl+J e`, `DEADLINE:`), affichées sous lui avec le
  temps qui reste ; une échéance proche ou dépassée se signale, `Ctrl+J m`
  ne montre qu'elles. `Ctrl+J →` / `←` décalent d'un jour ; une tâche
  répétée passée à FAIT revient À FAIRE à sa date suivante.
- **Agenda** (celui d'Org, `C-c a`), dans le buffer du bas, tiré des
  documents ouverts et des fichiers de l'agenda (`Ctrl+R +` / `-`) :
  semaine (`Ctrl+R a`) ou jour (`Ctrl+R j`) avec rendez-vous, dates
  prévues, échéances, répétitions et plages, plus, aujourd'hui, les
  échéances qui approchent, les retards et l'heure qu'il est ; tâches à
  faire (`Ctrl+R t`), titres par étiquettes (`Ctrl+R g`, `projet+urgent-maison|perso`),
  recherche de mots (`Ctrl+R r`), calendrier du mois (`Ctrl+R m`, nombre
  d'éléments par jour, Entrée ouvre le jour). ↑ ↓ Entrée mènent à l'entrée, ← → changent
  de période. **Rappels** : un rendez-vous du jour s'annonce 10 minutes
  avant (barre d'état et `notify-send`) ; au démarrage, la barre d'état dit
  les échéances du jour et dépassées, et l'agenda s'ouvre de lui-même sur
  les rappels du jour s'il y en a (`Ctrl+R p`).
- Une ligne de mode façon Emacs sous chaque zone, en relief :
  `**  notes.crac   Top L12   (Titre 2)` — état (`--` non
  modifié, `**` modifié, `%%` lecture seule), nom, position dans la page
  (`All`, `Top`, `Bot`, `42%`), ligne du curseur (le titre, s'il y en a un, est la ligne 1,
  chaque bloc et chaque retour à la ligne d'un paragraphe en ajoutent
  une), style du bloc ; le nom du document est un bouton qui ouvre la liste
  des documents ; barre d'état dont la première zone est le **buffer de
  raccourcis** (préfixe en attente). Titre de fenêtre marqué `*` quand le
  document courant est modifié.
- Enregistrement sûr (fichier temporaire puis renommage ; à travers un
  lien symbolique, c'est le fichier désigné qui est écrit). Aucune boîte
  de dialogue : avant de fermer un document modifié, de quitter ou de
  remplacer un fichier, la barre d'état pose la question et l'on répond
  d'une lettre, mise en évidence entre crochets (`[e]nregistrer, [n]e pas
  enregistrer, [o]ups`) ; en quittant, chaque document modifié est
  affiché à son tour.
- Trois thèmes intégrés : « CDE Emacs » (par défaut), « CDE Classic »
  (sable et bleu canard) et « CDE Solaris » (gris-bleu, cadre rose et
  papier crème).
- Cadre de fenêtre de CDE, dessiné par Cracotte à la place de la
  décoration du bureau : barre de titre, menu de la fenêtre, réduire,
  agrandir, bordure à saisir pour redimensionner.

## Configuration

Selon la norme freedesktop, dans `$XDG_CONFIG_HOME/cracotte/` (par défaut
`~/.config/cracotte/`), comme Wasabi :

- `preferences.conf` : `clé=valeur` (`theme=`, `pane_height=`,
  `reminder_minutes=`, `pdf_paper=`, `check_updates=`, `agenda=` une ligne
  par fichier de l'agenda), écrit
  dès qu'un réglage change (écriture atomique). `theme=` vaut `cde/emacs`,
  `cde/classic` ou `cde/solaris`.

## Raccourcis composés

Tout commence par **Ctrl+lettre** (le préfixe, mnémonique), puis une seconde
touche. Le préfixe en attente s'affiche dans le buffer de raccourcis, en bas
à gauche, avec le rappel des suites possibles ; **Échap** l'annule.

| Préfixe | | Suite |
|---|---|---|
| Ctrl+F | Fichier | `n` nouveau, `o` ouvrir, `s` enregistrer, `a` enregistrer sous, `c` chiffrer par un mot de passe, `d` retirer le chiffrement, `w` publier en HTML (le site, ou le document seul sans `site.crac`), `m` mettre le site en ligne (GitHub Pages), `p` exporter en PDF, `f` fermer le document, `→` / `←` document suivant / précédent (en boucle), `l` liste des documents, `q` quitter |
| Ctrl+T | Titre | `d` titre du document, `n` nouveau titre, `1` `2` `3` titre 1/2/3, `+` monter d'un cran (Titre 2 → Titre 1), `-` descendre, `r` replier / déplier la section (comme Tab), `t` plan du document, `↓` / `↑` titre suivant / précédent (comme Ctrl+↓ / Ctrl+↑), `→` / `←` section suivante / précédente ou parente (comme Ctrl+→ / Ctrl+←), `p` revenir à la position d'avant le saut |
| Ctrl+K | Liste (« checK ») | `k` cocher / décocher, `n` nouvel élément de liste, `t` transformer en case, `p` en liste à puces, `o` en liste numérotée (« ordonnée »), `d` en dialogue (tiret cadratin), `+` imbriquer, `-` désimbriquer (comme Tab / Maj+Tab) |
| Ctrl+E | Tâche (« État ») | `e` changer d'état, `t` à faire, `f` fait, `s` sans état, `a` `b` `c` priorité A/B/C, `+` `-` monter / baisser la priorité, `p` sans priorité, `%` avancement en pourcentage / fraction, `m` montrer les tâches à faire |
| Ctrl+P | Paragraphe | `n` nouveau paragraphe, `t` transformer en texte, `c` en citation, `i` / `a` / `d` en boîte d'information / d'avertissement / de danger |
| Ctrl+M | Mise en forme | `g` gras, `i` italique, `s` souligné, `b` barré, `c` code dans le texte, `e` effacer la mise en forme (sur la sélection, ou le mot du curseur ; de nouveau : retiré) |
| Ctrl+B | Bloc | `↑` monter le bloc, `↓` descendre, `m` / `d` monter / descendre la section, `←` / `→` section un niveau plus haut / plus bas |
| Ctrl+N | Lien | `n` créer un lien, `e` le modifier, `d` le supprimer |
| Ctrl+O | Objet | `c` bloc de code (ou changer son langage), `i` insérer une image (liée ou intégrée), `e` intégrer l'image liée, `+` / `-` agrandir / réduire l'image, `o` taille d'origine |
| Ctrl+L | Tableau (« tabLeau ») | `n` nouveau tableau (ou convertir le paragraphe), `r` / `s` insérer une rangée au-dessus / au-dessous, `c` insérer une colonne à gauche, `d` supprimer la rangée, `x` supprimer la colonne, `↑` / `↓` monter / descendre la rangée, `←` / `→` déplacer la colonne, `-` trait sous la rangée, `a` alignement de la colonne, `v` vider la cellule, `t` trier les rangées, `+` somme de la colonne, `f` formule de la colonne, `:` formule de la cellule |
| Ctrl+G | Étiquette (« taG ») | `n` ajouter des étiquettes au titre, `d` en retirer une |
| Ctrl+J | Date (« Jour ») | `.` date au curseur (ou la modifier), `!` date inactive, `p` prévoir, `e` échéance, `r` retirer la date prévue ou l'échéance, `→` / `←` jour suivant / précédent, `a` active / inactive, `m` montrer les échéances proches |
| Ctrl+R | Agenda (« Rendez-vous ») | `a` semaine, `j` jour, `m` calendrier du mois, `→` / `←` période suivante / précédente, `.` aujourd'hui, `p` rappels du jour, `t` tâches à faire, `g` titres par étiquettes, `r` rechercher, `+` / `-` ajouter / retirer le document de l'agenda, `l` fichiers de l'agenda |
| Ctrl+D | Document | `f` rechercher (↑ ↓ d'une occurrence à l'autre, Entrée y va), `o` autre zone (document ↔ buffer du bas), `r` tout replier, `d` tout déplier, `c` vue d'ensemble → titres → tout (comme Maj+Tab), `t` thème suivant, `@` afficher ou cacher les instructions, `i` modifier l'instruction du curseur, `n` nouvelle instruction du document (`site.lang fr`) |
| Ctrl+H | Aide | `h` sommaire de l'aide, `a` à propos (logo, version), `e` écrire dans la page, `z` les zones de la fenêtre, `c` configuration et thèmes, `s` publier un site, `f` fermer le buffer du bas, `r` rechercher une action (comme Ctrl+Espace), `m` mettre Cracotte à jour, `v` chercher ou non une version au démarrage, `i` ajouter l'AppImage au menu du bureau ou l'en retirer |

Après **n'importe quel** préfixe, `h` affiche ses commandes dans le buffer
d'aide (`Ctrl+K h`). Les menus portent chaque raccourci en face de son
entrée (`Ouvrir…  Ctrl+F o`) ; *Insertion* regroupe les nouveaux blocs.

La seconde touche se tape avec ou sans Ctrl (`Ctrl+K k` = `Ctrl+K Ctrl+K`).
En AZERTY, `&` `é` `"` valent `1` `2` `3`.

Ctrl+C, Ctrl+V et Ctrl+X restent copier, coller et couper : aucun préfixe
ne les prend.

Touches de frappe (dans le texte) :

| Touche | Action |
|---|---|
| Entrée | nouveau bloc (coupe au curseur) ; sur un élément de liste vide : remonte d'un niveau, ou sort de la liste |
| Maj+Entrée | retour à la ligne dans un paragraphe |
| Retour arrière en début de bloc | élément de liste imbriqué → remonte d'un niveau ; titre ou élément → texte ; texte → rejoint le bloc précédent |
| Suppr en fin de bloc | rattache le bloc suivant |
| ↑ / ↓ en haut / en bas d'un bloc | bloc précédent / suivant |
| Tab / Maj+Tab dans une liste | imbriquer / désimbriquer l'élément |
| Tab / Maj+Tab dans un tableau | cellule suivante / précédente (Tab ajoute une rangée au bout) |
| Entrée dans un tableau | rangée suivante (en ajoute une au bout ; sur une dernière rangée vide : sort du tableau) |
| Tab | section repliée → sous-titres → dépliée (comme Org) |
| Maj+Tab | document : vue d'ensemble → tous les titres → tout déplié |
| Ctrl+↑ / Ctrl+↓ | titre précédent / suivant |
| Ctrl+← / Ctrl+→ | section précédente (ou parente) / suivante de même niveau (Alt+← / Alt+→ : mot à mot) |
| Ctrl+Espace | rechercher une action |

Ctrl+Espace et les Ctrl+flèches sont les seuls raccourcis directs.

## Manuel

L'aide est un manuel écrit en `.crac`, dans [`manual/`](manual) : une page
d'accueil avec le sommaire (`index.crac`, `Ctrl+H h`), une page par préfixe
(`Ctrl+<lettre> h`), et des pages générales (`Ctrl+H e`, `Ctrl+H z`).
`build.rs` l'intègre au programme : rien à installer à côté. Il s'affiche
dans le buffer du bas, en lecture seule ; on peut aussi l'ouvrir et le
modifier dans Cracotte comme n'importe quel document.

## Intégrer le rendu dans Wasabi

La bibliothèque `cracotte` ne dépend que d'egui (pas d'eframe ; plus
`syntect` et `two-face` pour colorer le code) : Wasabi peut
afficher un `.crac` en lecture seule, avec la même apparence que l'éditeur.

```toml
# Cargo.toml de Wasabi
cracotte = { path = "../cracotte", default-features = false }
```

```rust
let doc = cracotte::parse(&texte);
// Couleurs de l'interface de Wasabi ; ou celles d'un thème de Cracotte :
// cracotte::theme::Theme::Emacs.colors().
let theme = cracotte::theme::DocTheme::from_visuals(ui.visuals());
cracotte::style::frame(&theme).show(ui, |ui| {
    // etat : render::ViewState. Renvoie la cible d'un lien cliqué.
    if let Some(cible) = cracotte::render::show(ui, &doc, &theme, &mut etat) {
        // à ouvrir comme l'entend Wasabi
    }
});
```

`cracotte::editor::show` (même signature, `EditorState`) permettrait aussi
d'y éditer.

## Organisation

```
src/lib.rs              bibliothèque (sans eframe)
src/document.rs         modèle : blocs à identifiant stable, sections, avancement
src/ops.rs              opérations d'édition (couper, fusionner, style, niveau, déplacer, liens, dates)
src/syntax.rs           nature d'une ligne du fichier
src/parse.rs            fichier ↔ document (lecture et enregistrement)
src/inline.rs           liens, dates et mise en forme dans le texte : [texte](cible) ↔ Link, **gras** ↔ Mark, suivi pendant la frappe
src/instruction.rs      instructions @… ; état d'affichage (@fold, @cursor)
src/picture.rs          images (@image, données @data en base64), compression, textures
src/code.rs             blocs de code : langages, coloration syntaxique
src/table.rs            tableaux : cellules, alignement, tri, conversion d'un texte
src/formula.rs          formules des tableaux (tableur d'Org) : lecture, calcul
src/ops/tables.rs       opérations sur les tableaux (cellules, rangées, colonnes, formules)
src/fold.rs             repli des sections
src/search.rs           recherche dans le document
src/date.rs             dates : calendrier, répétitions, saisie en français
src/agenda.rs           agenda : jours, tâches à faire, étiquettes, recherche
src/editor.rs           éditeur WYSIWYG egui (clavier, curseur d'un bloc à l'autre)
src/render.rs           rendu en lecture seule (aperçu dans Wasabi)
src/html.rs             document → HTML (pages du site), feuille de style
src/site.rs             site statique d'un dossier : menu, liens, images, sortie
src/export.rs           un document seul → page HTML autonome, ou à imprimer en PDF
src/style.rs            apparence commune à l'éditeur et au rendu
src/context.rs          clic droit : champ ou image touché, sélection gardée
src/theme.rs            thèmes (CDE Classic, Emacs, Solaris) : couleurs des documents
src/icon.rs             logo (fenêtre, accueil, À propos)
src/main.rs             application de bureau (fonctionnalité `app`, par défaut)
src/app/mod.rs          fenêtre : état (CracotteApp), buffer du bas (Pane), image
src/app/command.rs      commandes (Command) et leur exécution
src/app/input.rs        clavier lu avant egui (raw_input_hook)
src/app/layout.rs       mise en page : document, accueil, buffer du bas
src/app/focus.rs        zone qui a le clavier (document ou buffer du bas)
src/app/session.rs      ouvrir, enregistrer, fermer, quitter, suivre un lien
src/app/prompts.rs      saisies sur le document : lien, étiquettes, dates, recherche
src/app/directives.rs   formulaire d'une instruction : ouverture et application
src/app/context_menu.rs menu contextuel (clic droit) : ouverture, commande choisie
src/app/context_actions.rs ce que le menu contextuel propose, selon ce qui est cliqué
src/app/images.rs       images : insérer, lier ou intégrer, copier, coller, taille au clavier
src/app/code.rs         blocs de code : saisie du langage (Ctrl+O c)
src/app/table.rs        tableaux : taille, formules, tri, somme (Ctrl+L)
src/app/agenda_actions.rs agenda : vues, entrées, fichiers de l'agenda
src/app/themes.rs       préférences et thème
src/app/list.rs         ce que partagent les listes du buffer du bas
src/app/keymap.rs       table des raccourcis composés (source des menus et de l'aide) et automate
src/app/menu.rs         barre de menus, tirée de keymap
src/app/cde.rs          habillage CDE : couleurs, marges, reliefs de la fenêtre
src/app/window_frame.rs cadre de la fenêtre : titre, boutons, redimensionnement
src/app/bevel.rs        dessin des reliefs et des flèches de Motif
src/app/mode_line.rs    lignes de mode et barre d'état
src/app/prompt.rs       questions et saisies dans la barre d'état
src/app/scrollbar.rs    barres de défilement de Motif
src/app/buffers.rs      documents ouverts
src/app/files.rs        lecture et écriture sûre des documents
src/app/links.rs        ouverture des liens (xdg-open, crac://, doc://)
src/app/help.rs         aide du buffer du bas : une page du manuel en lecture seule
src/app/manual.rs       pages de manual/ intégrées par build.rs
src/app/buffer_list.rs  liste des documents ouverts (buffer du bas)
src/app/file_browser.rs choix d'un fichier à ouvrir ou du dossier où enregistrer (buffer du bas)
src/app/form.rs         formulaire d'une instruction (buffer du bas)
src/app/agenda.rs       agenda dans le buffer du bas, fichiers de l'agenda
src/app/reminders.rs    rappels des rendez-vous du jour
src/app/welcome.rs      page d'accueil
src/app/recent.rs       fichiers récents ($XDG_STATE_HOME)
src/app/conf.rs         dossiers XDG, écriture atomique
src/app/publish.rs      publier en HTML (Ctrl+F w) : site ou document seul, compte rendu
src/app/deploy.rs       mettre le site en ligne (Ctrl+F m) : git, branche gh-pages
src/app/pdf/mod.rs      exporter en PDF (Ctrl+F p) : format du papier, mise en page dans un fil
src/app/pdf/markup.rs   document → source Typst (comme html.rs en HTML)
src/app/pdf/world.rs    ce que voit Typst : polices de l'éditeur, images en mémoire
src/app/version.rs      version du programme, dernière publiée sur GitHub
src/app/update/mod.rs   mettre à jour (Ctrl+H m) : questions, avancement, redémarrage
src/app/update/install.rs télécharger, vérifier et remplacer l'AppImage
src/app/desktop.rs      l'AppImage dans le menu du bureau (Ctrl+H i) : lanceur, icônes, type MIME
src/app/crypt.rs        documents chiffrés (Argon2id, XChaCha20-Poly1305)
src/app/preferences.rs  preferences.conf
manual/                 le manuel, en .crac (sommaire : index.crac)
packaging/linux/        installation : lanceur, type MIME, AppStream ; appimage/ : l'AppImage
packaging/release.py    publier une version (docs/versions.md)
packaging/notices.py    licences des crates, jointes à l'AppImage
```

## Contribuer au code

Les branches partent de `develop` et y reviennent par une pull request ;
`master` est la version publiée ([docs/versions.md](docs/versions.md)). Pour
que Git refuse les commits directs sur ces deux branches, une fois par clone :

```bash
git config core.hooksPath .githooks
```

## Limites

- Annuler (Ctrl+Z) n'agit qu'à l'intérieur d'un bloc, pas sur les
  opérations de structure (couper, fusionner, déplacer, changer de style).
- Pas de mise en forme dans le texte (gras, italique, code) : seuls les
  liens et les dates sont des passages à part.
- La recherche (`Ctrl+D f`) ne remplace pas.

## Pistes

Autres objets que les images, données lues par une API (instruction `@api`,
sur la base des instructions `@…`), annulation globale, mise en forme dans
le texte, déplacement d'une section entière, rechercher et remplacer,
flux Atom et archives par étiquette pour le site, changer l'état d'une tâche depuis l'agenda. La liste suivie
est [`todo.crac`](todo.crac).

## Licence

[MIT](LICENSE.md). Les licences des crates et des polices sont jointes à
l'AppImage, dans `usr/share/licenses/`.
