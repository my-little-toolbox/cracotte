---
name: interaction-utilisateur
description: Poser une question, demander une confirmation ou une saisie à l'utilisateur de Cracotte (barre d'état ou buffer du bas, jamais de boîte de dialogue).
---

# Interagir avec l'utilisateur

Règle (demandée) : **aucune boîte de dialogue, aucun bouton**. Toute
interaction passe :

- par une **saisie dans la barre d'état** (`src/app/prompt.rs`, façon
  minibuffer d'Emacs) — en privilégiant la **réponse d'une seule lettre**
  (`prompt::Question`, `choices` et `answer`), lettre en évidence entre
  crochets (`[e]nregistrer, [n]e pas enregistrer, [o]ups`), Échap
  annulant toujours ;
- ou par le **buffer du bas** (`Pane` : aide, liste des documents, choix
  d'un fichier) pour un choix dans une liste ou un texte à lire.

## Recette

1. Variante de `prompt::Question` : son texte (`text`) et ses réponses
   (`choices` : lettre, libellé qui commence par elle, `Answer`) ;
   `prompt::show` affiche la question puis les lettres entre crochets,
   en évidence. Réponse traitée dans `CracotteApp::answer`. Test des
   lettres dans `prompt.rs`.
2. Touches : lues dans `raw_input_hook` (`src/app/mod.rs`) tant que la
   saisie est ouverte ; une question à une lettre retire **tous** les
   évènements clavier et texte (rien n'atteint le document) et pousse une
   `Command`.
3. Une question sur un document **affiche d'abord ce document**
   (`switch_to`) avant de la poser.
4. Une saisie libre (nom de fichier, lien) : `TextEdit` dans la barre
   d'état, curseur `style::BlockCursor`, Entrée valide, Échap abandonne.
5. Choisir un fichier : `browse(Purpose::…)` → `file_browser.rs`, puis le nom
   dans la barre d'état. Jamais de sélecteur du système.
6. Message simple ou erreur : `self.message` (barre d'état). Texte long ou
   riche : le buffer du bas.
7. Manuel : décrire la question et ses lettres dans la page concernée.

Données : écriture par `app/files.rs` uniquement ; toujours confirmer avant
d'abandonner des modifications ou de remplacer un fichier.
