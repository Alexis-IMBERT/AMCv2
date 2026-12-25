# Sujets en Typst

Un sujet peut être écrit en [Typst](https://typst.app/docs) au lieu de LaTeX. Rien n'est à installer : le compilateur, les polices et la bibliothèque `amc.typ` sont dans AMCv2.

```typst
#import "amc.typ": *

#show: exam.with(
  copies: 30,
  lang: "fr",
  scoring: (single: "b=1,m=-0.5"),
)

#element("géo")[
  #question("capitale",
    good[Paris],
    bad[Lyon],
    bad[Marseille],
  )[Quelle est la capitale de la France ?]
]

#element("géo")[
  #question("rhône", multiple: true, layout: "horizontal",
    good[Lyon], bad[Nantes], good[Valence],
  )[Quelles villes sont au bord du Rhône ?]
]

= Contrôle de géographie
#h(1fr) #name-field(frame[#name-label #v(1em)])

#shuffle-group("géo")
#insert-group("géo")

#numeric("altitude", 4806, digits: 4, sign: false, approx: 10)[
  Quelle est l'altitude du mont Blanc, en mètres ?
]
#open("relief", scores: (0, 1, 2), lines: 4)[Décrire le relief du Jura.]
```

Dans `options.xml`, `texsrc` désigne le fichier `.typ` et `filter` vaut `typst`. `amcv2 create` et `amcv2 prepare` acceptent ces sources. Une source ne lit que les fichiers du projet, et ne lance aucun programme. Les paquets de Typst Universe ne sont pas encore acceptés.

Le nom `amc.typ` désigne la bibliothèque d'AMCv2, depuis n'importe quel dossier du projet. Un fichier de ce nom dans le projet passe avant elle, par exemple pour garder une version de la bibliothèque avec un sujet.

## Correspondances

| LaTeX | Typst |
|---|---|
| `\exemplaire{30}{…}` | `exam.with(copies: 30)` |
| `\begin{question}{nom}`, `questionmult` | `question("nom", …)[texte]`, `multiple: true` |
| `\bonne{…}\bareme{b=2}`, `\mauvaise{…}` | `good(scoring: "b=2")[…]`, `bad[…]` |
| `reponseshoriz`, `multicols` | `layout: "horizontal"`, `columns: 3` |
| `\begin{reponses}[o]`, `\lastchoices` | `shuffle: false`, `last: (…)` |
| `\element`, `\melangegroupe`, `\restituegroupe[5]` | `element`, `shuffle-group`, `insert-group(…, count: 5)` |
| `\setgroupmode` | `group-mode` |
| `\AMCnumericChoices`, `\AMCOpen` | `numeric`, `open`, ou `numeric-answer` et `open-answer` dans une question |
| `ensemble`, `\AMCformBegin`, `\AMCform` | `separate: true`, `answer-sheet-start()`, `answer-sheet()` |
| `\champnom`, `\AMCcode` | `name-field`, `student-code` |
| `\AMCassociation`, `csvreader` | `association`, `exam(students: csv(…), student => […])` |
| `\baremeDefautS`, `\baremeDefautM` | `scoring: (single: …, multiple: …)` |
| `\AMCrandomseed` | `seed` |

Les barèmes s'écrivent comme avec AMC. Avec la même graine, les questions et les réponses sont dans le même ordre qu'avec le paquet LaTeX. Les commentaires de [`amc.typ`](../crates/amc-typst/typst/amc.typ) décrivent toutes les fonctions et leurs options.

## Comparaison avec LaTeX

Le sujet `crates/amc-latex/tests/fixtures/exam` existe en LaTeX et en Typst. Un test vérifie que la version en Typst donne les mêmes questions, le même ordre, les mêmes barèmes et les mêmes cases sur les mêmes pages que ceux qu'AMC a enregistrés avec LaTeX. Les cases sont à moins de 2 mm de celles de LaTeX.
