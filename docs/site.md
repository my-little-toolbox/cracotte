# Publier un site avec Cracotte

[Documentation](README.md)

Un dossier de documents Cracotte peut devenir un **site web statique**,
sobre (du texte, des titres, des listes, des images, une barre de
navigation, aucun JavaScript sauf le vôtre), dans l'esprit de
[stallman.org](https://stallman.org/). On écrit les pages dans Cracotte,
comme n'importe quel document ; le HTML n'est qu'un résultat, qu'on ne
modifie pas.

Dans l'application, la même aide est dans le manuel : `Ctrl+H s`.

- [En cinq minutes](#en-cinq-minutes)
- [Les trois documents du site](#les-trois-documents-du-site)
- [Écrire le menu](#écrire-le-menu)
- [Réglages du site](#réglages-du-site)
- [Couleurs et style](#couleurs-et-style)
- [Script](#script)
- [Icône du site](#icône-du-site)
- [Réglages d'une page](#réglages-dune-page)
- [Pages de dossier](#pages-de-dossier)
- [Publier](#publier)
- [Mettre en ligne](#mettre-en-ligne)
- [Ce que devient le document](#ce-que-devient-le-document)
- [Liens](#liens)
- [Images](#images)
- [Avertissements](#avertissements)
- [Exporter un document seul](#exporter-un-document-seul)

## En cinq minutes

1. Créez un dossier, par exemple `~/site`.
2. Dans Cracotte, `Ctrl+F n` puis `Ctrl+F a` : enregistrez dans ce dossier
   un document **`site.crac`**. Donnez-lui un titre (`Ctrl+T d`) : c'est
   le nom du site, affiché en tête de chaque page. Son texte sera le **pied
   de page** de toutes les pages.
3. Créez **`index.crac`** : la page d'accueil (`index.html`).
4. Créez les autres pages, autant de `.crac` que voulu, dans le dossier ou
   des sous-dossiers.
5. Créez **`menu.crac`** : la barre de navigation (voir
   [Écrire le menu](#écrire-le-menu)).
6. Dans n'importe lequel de ces documents, **`Ctrl+F w`** : le site est
   publié dans `~/site/public/`. Le buffer du bas donne le compte rendu et
   un lien qui ouvre le site dans le navigateur.

Un exemple complet : [`exemples/site/`](../exemples/site/).

```
~/site/
├── site.crac          titre du site, réglages, pied de page
├── menu.crac          barre de navigation
├── style.css          vos règles de style, facultatif
├── script.js          votre script, facultatif
├── favicon.svg        icône du site, facultative (ou .png, .ico)
├── index.crac         accueil              → public/index.html
├── a-propos.crac                           → public/a-propos.html
└── notes/
    ├── index.crac                          → public/notes/index.html
    └── 2026-12.crac                        → public/notes/2026-12.html
```

## Les trois documents du site

| Document | Rôle | Publié ? |
|---|---|---|
| `site.crac` | Marque le dossier du site. Son titre (`@title`) est le nom du site, en en-tête de chaque page et lien vers l'accueil (`index.html`) ; son texte est le pied de page commun ; ses instructions sont les [réglages du site](#réglages-du-site). | non |
| `menu.crac` | La barre de navigation. | non |
| `index.crac` | L'accueil, `index.html`, où mène le titre du site. Sans lui, ce lien ne mène nulle part : un avertissement le signale. | oui |

Tous les autres `.crac` du dossier et de ses sous-dossiers deviennent une
page au même chemin.

## Écrire le menu

`menu.crac` s'écrit comme un document ordinaire, avec des titres et des
liens (`Ctrl+N n`, cible `crac://` vers une page du site, ou `https://`).

- Un **titre de niveau 1** est une entrée de la barre. S'il contient un
  lien, l'entrée mène à sa cible ; sinon c'est un simple intitulé.
- **Sous ce titre**, ses titres de niveau 2 et chaque lien de ses
  paragraphes et cases forment son **sous-menu**, qui s'ouvre au survol
  ou au clavier. Le texte du lien est le libellé.
- Un lien placé **avant tout titre** est une entrée à lui seul.

Tel qu'on l'écrit naturellement :

```
* [Accueil](crac://index.crac)
* Projets
[Cracotte](crac://cracotte.crac)
[Wasabi](crac://wasabi.crac)
* [À propos](crac://a-propos.crac)
```

donne la barre *Accueil · Projets · À propos*, avec *Cracotte* et
*Wasabi* sous *Projets*. Même résultat avec des sous-titres :

```
* Projets
** [Cracotte](crac://cracotte.crac)
** [Wasabi](crac://wasabi.crac)
```

L'entrée de la page affichée est en gras, comme celle qui contient la
page dans son sous-menu, ou celle qui mène à un dossier quand la page est
dans ce dossier (ou un de ses sous-dossiers). Les titres plus profonds et le texte sans lien
sont ignorés.

## Réglages du site

Ce sont des **instructions** de `site.crac`, cachées dans la page. Pour en
ajouter une : `Ctrl+D n`, puis tapez-la sans le `@` (`site.lang fr`),
Entrée. `Ctrl+D @` les montre, `Ctrl+D i` modifie celle du curseur.

| Instruction | Effet |
|---|---|
| `@site.lang fr` | langue des pages (`fr` par défaut) |
| `@site.theme cde/emacs` | couleurs d'un thème de Cracotte (`cde/emacs`, `cde/classic` ou `cde/solaris`) ; sans lui, le thème actuel de Cracotte |
| `@site.css perso.css` | votre feuille de style, dans le dossier du site : recopiée et utilisée à la place de celle que produit Cracotte (voir [Couleurs et style](#couleurs-et-style)) |
| `@site.deploy git@github.com:compte/depot.git` | dépôt git où [mettre le site en ligne](#mettre-en-ligne) |
| `@site.domain exemple.org` | nom de domaine du site en ligne, facultatif (fichier `CNAME` de GitHub Pages) |

Dans le fichier, cela donne :

```
@title Mon site
@site.lang fr
@site.theme cde/emacs

Écrit avec Cracotte. [Contact](mailto:moi@exemple.org).
```

## Couleurs et style

Le site a les couleurs du **thème actuel** de Cracotte, celui du menu
*Affichage › Thème* ; avec `cracotte --site`, celui des préférences.
Changer de thème change donc le site à la publication suivante :
`@site.theme` le fixe une fois pour toutes.

Pour retoucher ce style, posez un fichier **`style.css` à la racine du
site**, à côté de `site.crac`. Ses règles sont ajoutées à la fin du
`style.css` publié, après celles du thème : à sélecteur égal elles
l'emportent, et tout ce qu'elles ne disent pas reste celui du thème.

```css
body { max-width: 60em; }
a { color: #c04000; }
```

- Pour ne rien garder du style de Cracotte, `@site.css perso.css` : votre
  feuille est seule employée, et le `style.css` de la racine est ignoré
  (sauf si c'est lui que `@site.css` désigne).
- `@import` n'a pas d'effet dans ce `style.css`, puisqu'il n'est pas en
  tête de la feuille publiée ; les fichiers qu'il cite (`url(…)`) ne sont
  pas recopiés.

## Script

Cracotte ne met aucun JavaScript dans les pages. Un fichier **`script.js`
à la racine du site** est pourtant recopié et chargé par toutes les pages,
s'il existe. Il l'est dans `<head>`, avant le corps : il peut choisir un
thème sans que la page clignote, mais doit attendre `DOMContentLoaded` pour
toucher au contenu. Gardez le site utilisable sans lui.

## Icône du site

Posez **`favicon.svg`, `favicon.png` ou `favicon.ico` à la racine du
site** : l'icône est recopiée, et chaque page la déclare au navigateur, qui
l'affiche dans l'onglet et les marque-pages. S'il y en a plusieurs, toutes
sont déclarées et le navigateur choisit.

## Réglages d'une page

Dans n'importe quelle page, par `Ctrl+D n` aussi :

| Instruction | Effet |
|---|---|
| `@page.toc` | table des matières en tête de la page, liée aux titres |
| `@page.draft` | brouillon : la page n'est pas publiée (`@page.draft no` la publie) |
| `@page.date 2026-12-08` | date de la page dans les [pages de dossier](#pages-de-dossier) ; sans elle, la date de modification du fichier |

## Pages de dossier

Un lien vers un **dossier** du site (`crac://notes`, ou `file://notes` tel
que Cracotte l'écrit pour un dossier ; dans une page ou le menu)
mène à une page qui **liste tout ce qu'il contient** : un blog ou des
archives sans rien maintenir à la main.

```
* [Notes](crac://notes)
```

- Chaque page du dossier y figure par son **titre**, lien vers elle, suivi
  de sa **date** : `@page.date` si la page en a une (`2026-12-08`,
  `<2026-12-08 Tue>`, `8/12/2026`… ; un autre texte s'affiche tel quel),
  sinon la date de modification de son fichier.
- Les **sous-dossiers** qui ont des pages viennent en tête de la liste,
  par titre, et ont à leur tour leur page de liste, sur le même modèle ;
  les pages suivent, de la plus récente à la plus ancienne.
- Si le dossier contient un **`index.crac`**, son titre est celui de la
  page et son texte le **chapeau**, au-dessus de la liste (il n'y figure
  pas lui-même). Sinon la page porte le nom du dossier. C'est aussi le
  titre du sous-dossier dans la liste de son parent.
- Brouillons et documents chiffrés n'y figurent pas.

La page est `notes/index.html` : un `index.crac` d'un dossier qu'aucun
lien ne désigne reste une page ordinaire, sans liste.

## Publier

- **Dans Cracotte** : `Ctrl+F w` (menu *Fichier › Publier le site*), dans
  n'importe quel document du dossier du site ou de ses sous-dossiers. Le
  site est publié dans le dossier `public/` du site. La barre d'état donne
  le nombre de pages ; le buffer du bas, le compte rendu, un lien qui ouvre
  le site et les avertissements.
- **Dans un terminal**, sans ouvrir de fenêtre :

  ```bash
  cracotte --site ~/site               # dans ~/site/public
  cracotte --site ~/site /tmp/apercu   # dans un autre dossier
  ```

  Code de sortie : 0 si tout va bien, 1 avec des avertissements (un par
  ligne), 2 en cas d'échec.

Le site vient des **fichiers enregistrés** : un document modifié et non
enregistré est publié tel qu'il est sur le disque (le compte rendu le
rappelle).

Rien n'est jamais supprimé de `public/` : une page renommée laisse
l'ancienne en place, à retirer à la main. Un fichier qui n'a pas changé
n'est pas réécrit.

## Mettre en ligne

### Sur GitHub Pages

**`Ctrl+F m`** (menu *Fichier › Mettre le site en ligne…*) refait le site à
neuf et le pousse, par `git`, sur la branche `gh-pages` du dépôt choisi.
Dans un terminal, sans question : `cracotte --deploy ~/site` (mêmes codes
de sortie que `--site`).

La première fois :

1. Créez un dépôt sur GitHub (public avec un compte gratuit). Il peut ne
   servir qu'au site : seules les pages produites y sont envoyées, jamais
   les `.crac`.
2. Dans `site.crac` : `Ctrl+D n`, puis
   `site.deploy git@github.com:compte/depot.git`, et enregistrez.
3. `Ctrl+F m`, puis `p`.
4. Suivez le lien du compte rendu vers les réglages du dépôt (*Settings ›
   Pages*) : *Deploy from a branch*, `gh-pages`, `/ (root)`.

Ensuite, `Ctrl+F m` puis `p` suffit. À savoir :

- `git` doit être installé et avoir accès au dépôt (clef SSH, ou
  identifiants HTTPS déjà retenus par git). Cracotte ne demande ni ne
  retient ni mot de passe ni jeton, et refuse une adresse qui en contient.
- Le site ne passe pas par `public/` : une page supprimée, renommée ou
  devenue brouillon disparaît aussi en ligne.
- La branche n'est qu'un résultat : un seul commit, signé « Cracotte »,
  remplacé à chaque envoi. Une branche `gh-pages` dont le dernier commit
  ne vient pas de Cracotte n'est **jamais** remplacée.
- Un nom de domaine se donne par `@site.domain`. Saisi seulement dans les
  réglages de GitHub, il ajouterait un commit à la branche, que Cracotte
  refuserait alors de remplacer.
- L'adresse du dépôt est en SSH ou en HTTPS. Un autre hébergeur que GitHub
  convient s'il sert la branche `gh-pages`.

### Ailleurs

`public/` est un site complet, en chemins relatifs : il s'ouvre tel quel
dans un navigateur et se copie sur n'importe quel hébergement de fichiers
statiques.

```bash
rsync -av ~/site/public/ moi@serveur:/var/www/site/
```

Comme seuls les fichiers changés sont réécrits, `rsync` n'envoie que ce
qui a changé.

## Ce que devient le document

| Dans Cracotte | Dans la page |
|---|---|
| titre du document | `<title>` et titre principal (`<h1>`) |
| titre de section | sous-titre (`<h2>` pour le niveau 1…), avec une ancre tirée de son texte |
| paragraphe | paragraphe, retours à la ligne gardés |
| mise en forme | `<strong>`, `<em>`, `<u>`, `<s>`, `<code>` (voir [mise en forme](format/mise-en-forme.md)) |
| citation, boîte | `<blockquote>` ; `<div class="callout info">` (`warning`, `danger`), titre en `<p class="callout-title">`, couleurs du thème (voir [citations](format/citations.md)) |
| listes | `<ul>` (puces), `<ol>` (numéros), cases cochées ou non (non modifiables), imbriquées |
| date | texte en français, balise `<time>` |
| image | image, à sa taille (`@image.size`), `@image.alt` comme texte de remplacement |
| tableau | `<table class="table">` : rangées d'en-tête (au-dessus du premier trait) en `<thead>` et `<th>`, chaque groupe entre deux traits dans son `<tbody>`, colonnes alignées par les classes `r` (à droite) et `c` (au centre) ; les formules n'apparaissent pas, seulement leurs résultats (voir [tableaux](format/tableaux.md)) |
| bloc de code | `<pre class="code"><code class="language-…">`, coloré par des `<span>` (classes `k` mots-clés, `t` types, `s` chaînes, `c` commentaires, `n` nombres, `f` fonctions) dont `style.css` donne les couleurs, celles du thème (voir [blocs de code](format/code.md)) |
| instructions, état des tâches, priorités, étiquettes, échéances | rien |

## Liens

| Cible | Dans le site |
|---|---|
| `crac://page.crac` | lien vers `page.html`, relatif ; une page absente du site est signalée |
| `crac://dossier`, `file://dossier` | dossier du site : lien vers sa [page de dossier](#pages-de-dossier), `dossier/index.html` |
| `https://…`, `http://…`, `mailto:…` | tel quel |
| `file://fichier` | le fichier est recopié dans le site, s'il est dans le dossier du site ; sinon le lien redevient du texte |
| `doc://…` (aide de Cracotte) | du texte |

## Images

- Une image **liée**, dans le dossier du site, est recopiée au même
  chemin.
- Une image **intégrée** au document sort en fichier dans `images/`,
  **telle quelle** (un PNG reste ce PNG), sous un nom tiré de son contenu
  (`images/b69eb1ed5d7ce35f.webp`). La même image dans plusieurs pages
  n'est écrite qu'une fois et garde son nom d'une publication à l'autre ;
  deux images `img1` de deux documents ne se mélangent pas.
- Une image liée **hors** du dossier du site est rangée de la même façon
  dans `images/`.

## Avertissements

La publication ne s'arrête pas pour un problème ; elle le signale :

| Message | Cause |
|---|---|
| `lien vers une page absente` | un `crac://` vers un document qui n'existe pas ou n'est pas publié |
| `fichier hors du site`, `fichier introuvable` | un `file://` ou une image hors du dossier du site, ou manquant |
| `image intégrée sans données` | document abîmé : l'image n'a plus ses données `@data` |
| `document chiffré, non publié` | un document chiffré n'est jamais publié |
| `pas de index.crac` | le site n'a pas de page d'accueil |
| `thème « … » introuvable` | `@site.theme` n'est ni `cde/emacs`, ni `cde/classic`, ni `cde/solaris` |

Ne sont pas publiés, sans avertissement : `site.crac`, `menu.crac`, les
brouillons (`@page.draft`), les dossiers cachés et le dossier de sortie.

## Exporter un document seul

Hors d'un site — pas de `site.crac` dans le dossier du document ni
au-dessus —, `Ctrl+F w` exporte **le document courant seul** :

- la page porte le même nom que le document et se trouve au même endroit
  (`~/notes/courses.crac` donne `~/notes/courses.html`) ;
- elle est **autonome** : la feuille de style est intégrée (`<style>`),
  les images aussi, intégrées au document ou liées (`data:`) ; aucun
  fichier annexe, la page s'envoie ou se copie seule ;
- le document exporté est celui de l'écran, même non enregistré (il doit
  seulement avoir un fichier, pour savoir où écrire) ; une page déjà à jour
  n'est pas réécrite ;
- le document devient la page comme [dans un site](#ce-que-devient-le-document)
  (`@page.toc` compris), sans en-tête, menu ni pied de page, en français,
  avec les couleurs du thème actuel (ni `@site.theme` ni `style.css`, qui
  sont ceux d'un site).

| Cible | Dans la page |
|---|---|
| `crac://autre.crac` | `autre.html`, à côté : il suffit de l'exporter à son tour |
| `file://fichier` | le fichier, là où il est (relatif, ou `file:///…` pour un chemin absolu ou `~/…`) |
| `https://…`, `http://…`, `mailto:…` | tel quel |
| `doc://…` (aide de Cracotte) | du texte |

Le buffer du bas donne un lien qui ouvre la page et les avertissements
(document lié absent, image introuvable…). Un **document chiffré** ne
s'exporte pas : la page serait en clair.
