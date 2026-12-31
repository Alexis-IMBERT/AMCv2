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

Dans `options.xml`, `texsrc` désigne le fichier `.typ` et `filter` vaut `typst`. `amcv2 create` et `amcv2 prepare` acceptent ces sources. Une source ne lit que les fichiers du projet, et ne lance aucun programme. « Nouveau projet » propose un exemple. Les paquets de Typst Universe ne sont pas encore acceptés.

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
| `\AMCBoxedAnswers` | `boxed: true` dans une question, ou `boxed-answers: true` pour toutes |
| texte avant ou après `\exemplaire` | `before-sheets[…]`, `after-sheets[…]` : imprimé une seule fois |
| `\documentclass[twocolumn]` | `columns: 2` |
| `[french]{babel}` | `french-lists: true` : listes serrées, avec des tirets |
| `datatool` (`\DTLforeach`) | les lignes du fichier CSV, écrites dans la traduction |

Les barèmes s'écrivent comme avec AMC. Avec la même graine, les questions et les réponses sont dans le même ordre qu'avec le paquet LaTeX. Les commentaires de [`amc.typ`](../crates/amc-typst/typst/amc.typ) décrivent toutes les fonctions et leurs options.

## Modifier les questions dans l'application

Pour un sujet en Typst, « Modifier les questions », à l'étape « Sujet », montre les questions et les réponses à gauche, et la première copie à droite, redessinée à chaque changement. On peut y ajouter, déplacer et supprimer des questions, écrire du texte en gras ou en italique, des formules, choisir les bonnes réponses, le barème, la disposition et le groupe. Un sujet LaTeX ou AMC-TXT doit d'abord être traduit.

- **Le fichier `.typ` est la seule référence.** Chaque changement ne réécrit que le passage concerné ; le reste, commentaires compris, ne bouge pas. Rien n'est écrit dans le fichier avant « Enregistrer ».
- **Le texte tapé est montré tel quel** : `#`, `$`, `*`… sont protégés automatiquement. Les formules (√x) et le code (#) s'écrivent avec la notation de Typst.
- **Ce que l'éditeur ne connaît pas reste du code**, montré à sa place et modifiable. Une boucle qui fabrique des questions, par exemple, ne se modifie que dans la vue « Code source ». Un changement qui casserait la syntaxe est refusé.
- Si un autre programme a modifié le fichier entre-temps, l'application demande quelle version garder. Des modifications non enregistrées sont proposées à l'ouverture suivante.

Une nouvelle question rejoint le groupe de la question choisie. Un nouveau groupe est mélangé et imprimé à la fin du sujet.

## Traduire un sujet LaTeX ou AMC-TXT

```sh
amcv2 convert PROJET
```

La commande écrit un fichier `.typ` à côté de la source, qui ne change pas, et donne la liste des passages à relire. `amcv2 use-source PROJET SUJET.typ` utilise la traduction pour les prochains documents, et `amcv2 use-source PROJET SUJET.tex` revient à l'original. Dans l'application, ces deux actions sont dans l'étape « Sujet ».

Le nom de la source qui a fait le sujet est gardé dans `layout.sqlite` (variable `build:source`, qu'AMC efface quand il refait un sujet). Après un changement de source, relire le barème est refusé tant que les documents ne sont pas recréés : l'autre source peut avoir d'autres réponses. Une source renommée est reconnue si son contenu n'a pas changé. Si elle a aussi été corrigée, l'application demande de confirmer que c'est le même sujet (`amcv2 update-strategy --renamed`).

**Les copies déjà imprimées doivent être lues avec le sujet d'origine** : la mise en page de la traduction est proche, pas identique, et les cases peuvent être déplacées de plusieurs millimètres.

Rien n'est perdu sans le dire. Chaque note indique la ligne et la raison :

- `figure` : LaTeX a dessiné le passage (TikZ, `\includegraphics` d'un fichier EPS, commande inconnue), et la traduction montre ce dessin, gardé dans `SUJET.figures.pdf` ;
- `lost` : passage à réécrire. Il apparaît encadré en rouge dans le sujet. C'est le cas quand LaTeX n'est pas installé, ou quand le passage contient des questions : un dessin n'aurait pas de cases à lire ;
- `option` : une option ou une longueur est ignorée ;
- `copied` : les valeurs d'un fichier CSV lu par `datatool` sont copiées. Si ce fichier change, il faut refaire la traduction ;
- `random` : les nombres tirés au hasard ne sont pas les mêmes qu'avec LaTeX ;
- `changed` : une police sans empattement est remplacée ;
- `preamble` : une commande du préambule est ignorée. Les commandes de taille et de police n'y sont pas signalées : `\begin{document}` les annule ;
- `file` : un fichier n'a pas été trouvé.

Ce qui reste à refaire à la main : les boucles et calculs écrits en TeX (`\loop`, `\tikzmath`), le code Lua ou Python, les questions construites par un autre paquet, les en-têtes redéfinis.

## Comparaison avec LaTeX

`tools/reference/typst.py` fabrique le sujet d'origine et sa traduction, compare leurs pages, leurs cases et leurs barèmes, montre les mots qui ne sont pas dans les deux PDF, puis noircit les mêmes cases sur des scans simulés (rotation, flou, bruit, JPEG) et compare les notes. Sur les 18 modèles et les sources de la suite de tests d'AMC, avec deux copies par sujet :

| Résultat | Sujets |
|---|---|
| Mêmes pages, mêmes cases, mêmes barèmes, mêmes notes | 82 |
| L'original ne se compile pas ici (paquet, police ou fichier absent, réglage propre au test) | 12 |
| Différent | 9 |

Les neuf différences :

- `fp`, `numeric` : LaTeX tire au hasard les nombres des énoncés ; ceux de Typst sont autres, avec des barèmes justes pour ces nombres ;
- `answersloop`, `survey` : questions construites par des boucles TikZ ou TeX, signalées ;
- `multicode`, `npages`, `version-id` : numéros de page et en-têtes calculés en TeX, signalés ;
- `pdfform-pages` : LaTeX laisse une page vide à la fin de certaines copies ;
- `base2decimals` : LaTeX serre les espaces autour de grandes grilles centrées pour mettre plus de questions sur chaque page ; la traduction garde ces espaces et prend six pages au lieu de quatre.

Dans ces 82 sujets, l'écart médian entre les cases des deux versions est de 2,2 points (0,8 mm). Il dépasse 20 points (7 mm) dans un seul sujet, `formes`. Il vient des polices et de deux choix :

- **Page pleine** : LaTeX serre ses espaces élastiques pour ajouter une ligne ou une question en bas de page. La traduction garde les espaces normaux et laisse la dernière ligne descendre un peu plus bas. Une question peut donc changer de page.
- **Texte collé à une question avec l'option `box`** : sans ligne vide entre les deux, LaTeX met le texte et la question sur la même ligne, et la question sort de la marge à droite. La traduction met le texte au-dessus de la question, comme s'il y avait une ligne vide.

**Sujets sur deux colonnes** (`\documentclass[twocolumn]`) : LaTeX étire les espaces pour que chaque colonne pleine descende jusqu'en bas de la page ; la traduction ne le fait pas. Les cases peuvent donc être décalées de quelques centimètres, et une question proche du bas d'une colonne peut passer dans l'autre.
