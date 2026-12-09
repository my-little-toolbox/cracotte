# Dates

[Documentation](../README.md) › [Format `.crac`](README.md)

Les dates d'Org (*timestamps*), dans un titre, un paragraphe ou une case :

```
<2026-12-08 Tue>                     active (rendez-vous, date qui compte)
[2026-12-08 Tue]                     inactive (simple mention)
<2026-12-08 Tue 10:00>               avec l'heure (HH:MM, 9:05 accepté)
<2026-12-08 Tue 10:00-12:00>         plage horaire
<2026-12-08 Tue>--<2026-12-10 Thu>   plage de jours (même activité, dans l'ordre)
<2026-12-08 Tue +1w -3d>             répétition, puis alerte
```

Le jour de la semaine, facultatif à la lecture et dans n'importe quelle
langue, est recalculé et écrit en anglais. Après l'heure viennent une
**répétition** (`+1w` : décalée d'une fois ; `++1w` : jusqu'à une date à
venir ; `.+1w` : à partir du jour où la tâche est faite) et une **alerte**
avant une échéance (`-3d` ; `--3d` : la première fois seulement). Unités :
`h` heure, `d` jour, `w` semaine, `m` mois, `y` an. Le moindre écart (date
impossible, double espace, mot inconnu) : ce n'est pas une date, le texte
reste tel quel.

Dans la page, une date est un passage du texte affiché en français
(`mar. 8 déc. 2026 10:00–12:00, chaque semaine, alerte 3 jours avant`) ;
elle ne se modifie que par les raccourcis (`Ctrl+J`), écrire dedans la
défait (son texte reste du texte). Un texte qui se lirait comme une date
s'écrit `\<2026-12-08 Tue>` ; une date inactive suivie de `(` s'écrit
`[2026-12-08 Tue]\(`, pour ne pas se lire comme un lien. L'enregistrement
les ajoute de lui-même.

**Dates d'un titre** : la ligne qui suit immédiatement un titre peut
porter son échéance, sa date prévue et sa date de fin, chacune au plus une
fois, dans n'importe quel ordre :

```
** TODO Rapport
DEADLINE: <2026-12-11 Fri -3d> SCHEDULED: <2026-12-08 Tue>
```

| Mot-clé | Sens |
|---|---|
| `SCHEDULED:` | date prévue, le jour où l'on compte s'y mettre (affichée « PRÉVU ») |
| `DEADLINE:` | échéance, la date limite (« ÉCHÉANCE ») ; signalée 14 jours avant, ou selon son alerte |
| `CLOSED:` | date de fin d'une tâche (« FAIT LE ») ; lue et gardée, retirée quand la tâche est rouverte |

L'enregistrement l'écrit dans l'ordre `CLOSED:`, `DEADLINE:`, `SCHEDULED:`.
Ailleurs (pas juste sous un titre), une telle ligne est du texte ; une
ligne de texte qui s'y lirait reçoit un `\` en tête. Un titre redevenu
texte perd ses dates.

Une tâche dont la date prévue ou l'échéance se répète, passée à `DONE`,
revient à `TODO` et ses dates répétées passent à la suivante, comme dans
Org.
