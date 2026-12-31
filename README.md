# AMCv2

Réécriture d'[Auto Multiple Choice](https://gitlab.com/auto-multiple-choice/auto-multiple-choice) (AMC), le logiciel libre de QCM papier : création des sujets, lecture optique des copies et notation. **Vos projets AMC s'ouvrent tels quels, et plusieurs défauts d'AMC sont corrigés.**

[Site en français](https://alexis-imbert.github.io/AMCv2/) · [Website in English](https://alexis-imbert.github.io/AMCv2/en/)

**[Télécharger pour macOS, Windows ou Linux](https://alexis-imbert.github.io/AMCv2/#telechargement)**, avec l'aide au premier lancement (l'application n'est pas signée). Les fichiers sont aussi dans la [dernière version](https://github.com/Alexis-IMBERT/AMCv2/releases/latest).

> **Premières versions.** Travaillez sur une copie de vos projets. LaTeX est nécessaire pour créer un sujet, sauf s'il est écrit en Typst (à partir de la version 0.2.0).

![L'application montre une copie scannée, avec les cases lues comme cochées en rouge](site/images/pages-fr.webp)

## Compatible avec AMC

- **Pas d'import.** Les fichiers du projet sont lus et écrits directement. Si ses bases sont au format actuel d'AMC, le projet reste utilisable dans AMC.
- **Anciens projets.** Ils ne sont mis à niveau qu'à votre demande, après une sauvegarde.
- **Mêmes sources et mêmes réglages.** LaTeX et AMC-TXT sont acceptés sans changement (un sujet qui utilise LuaLaTeX, latexmk ou d'autres programmes demande votre accord) ; les préférences d'AMC sont lues, jamais modifiées.

Chaque partie est comparée au vrai AMC, sur sa suite de tests et sur des données tirées au hasard :

| Partie | Comparé à AMC | Résultat |
|---|---|---|
| Lecture des scans | 11 891 cases de sa suite de tests et 13 014 cases de scans en couleur déformés au hasard | aucun écart, au pixel près |
| Notes | 800 projets au hasard | mêmes scores et mêmes notes, hors du défaut de formule décrit plus bas |
| Sources AMC-TXT | 27 000 sources au hasard | même code LaTeX, ou refus aux mêmes lignes, hors écarts voulus |
| Sujets LaTeX | 65 cas de sa suite de tests | 55 identiques, 8 refusés par les deux, 2 différents et expliqués |
| Association des étudiants | 5 840 projets au hasard | 5 839 identiques |
| Export CSV | 5 315 projets au hasard, listes correctes | identiques octet par octet, hors étudiants absents aux identifiants douteux |

La méthode, les écarts et les cas exclus sont dans la [documentation technique](docs/architecture.md).

## Problèmes d'AMC déjà résolus

| Avec AMC | Avec AMCv2 |
|---|---|
| Environ 80 pages lues en 3,6 s (150 ppp, 4 cœurs) | 0,65 s |
| Perl, OpenCV, ImageMagick, poppler, Ghostscript… sont nécessaires | rien de tout cela, sauf Ghostscript pour le PostScript ; LaTeX reste nécessaire pour créer un sujet, sauf en Typst |
| Une formule `X*2` dont la variable n'a pas de valeur fausse les notes suivantes | les autres notes restent justes |
| Les anciens documents sont supprimés avant la compilation | ils ne sont remplacés qu'une fois tout compilé |
| Après un guillemet jamais fermé, l'association automatique ignore les étudiants suivants | la liste est refusée, avec le numéro de la ligne |
| Une copie annotée avant un changement de note peut être envoyée | elle est retenue, sauf demande contraire |
| Les commandes écrites dans un projet sont lancées sans demander | elles sont refusées sans votre accord |

**Ce qu'AMC ne permet pas :** refaire un sujet déjà distribué en gardant la correction automatique du premier (`prepare --keep-previous`, ou dans l'application). Les copies des deux sujets sont importées, notées et exportées ensemble.

## Avancement

- **Dans l'application** : créer ou ouvrir un projet, fabriquer le sujet, importer les scans, corriger les cases, noter, associer les étudiants, annoter les copies, exporter les notes, imprimer, envoyer les courriels, changer les réglages.
- **En ligne de commande seulement** : copies anonymes et scores externes, pages réunies par code.
- **Installateurs** : macOS, Linux et Windows, non signés, joints à chaque [version](https://github.com/Alexis-IMBERT/AMCv2/releases). Ils contiennent l'application, pas la ligne de commande.
- **À partir de la version 0.2.0** : [sujets écrits en Typst](docs/typst.md), sans installer LaTeX, et traduction des sujets LaTeX ou AMC-TXT, dans l'application ou avec `amcv2 convert`. Les questions d'un sujet en Typst se modifient dans l'application, avec la page dessinée à côté.

Limites connues :

- les formules de barème sont limitées à un sous-ensemble de Perl, les autres arrêtent le calcul avec une erreur visible ([#23](https://github.com/Alexis-IMBERT/AMCv2/issues/23)) ;
- les extensions d'AMC écrites en Perl ne fonctionnent pas ([#24](https://github.com/Alexis-IMBERT/AMCv2/issues/24)) ;
- les sujets LaTeX dépendent encore du paquet d'AMC, dont AMCv2 contient une copie ([#25](https://github.com/Alexis-IMBERT/AMCv2/issues/25)) ;
- aucune vraie imprimante n'a encore été essayée ; sous Windows, l'impression directe l'a été avec l'imprimante PDF du système ;
- l'application est compilée et testée automatiquement sur les trois systèmes, et a été essayée sous Linux et macOS, pas encore sous Windows.

## Compiler

Pour la ligne de commande, il faut [Rust](https://rustup.rs) et un compilateur C. Travaillez sur une copie de votre projet.

```sh
cargo build --release -p amc-cli   # crée target/release/amcv2
```

`PROJET` est le dossier d'un projet AMC :

```sh
amcv2 info PROJET                            # décrit un projet sans le modifier
amcv2 upgrade PROJET                         # met ses bases à niveau, après sauvegarde
amcv2 prepare PROJET                         # crée le sujet et le corrigé, avec LaTeX ou Typst
amcv2 convert PROJET                         # traduit le sujet LaTeX en Typst, à côté de l'original
amcv2 use-source PROJET sujet.typ            # utilise cette traduction pour les prochains documents
amcv2 mark PROJET                            # calcule les notes, avec les réglages du projet
amcv2 import PROJET copies.pdf               # lit des scans ou des formulaires (PDF, TIFF, images)
amcv2 capture PROJET copies/*.png            # lit des scans sur place, une page par fichier
amcv2 associate PROJET                       # associe les copies aux étudiants
amcv2 export PROJET                          # écrit les notes dans un tableur
amcv2 annotate PROJET                        # écrit les copies annotées en PDF
amcv2 anonymize PROJET                       # écrit les copies sans le nom, pour un autre correcteur
amcv2 print PROJET --folder sujets           # un PDF par copie du sujet
amcv2 mail PROJET                            # montre les courriels qui enverraient ces copies
amcv2 diagnose PROJET page.png resultat.png  # dessine ce qui est reconnu
```

`import` copie les pages dans le dossier `scans` du projet et ne modifie pas les fichiers donnés. `capture` retourne les fichiers scannés à l'envers, comme AMC : travailler sur des copies.

Pour l'application, il faut aussi [Node.js](https://nodejs.org) et, sous Linux, `libwebkit2gtk-4.1-dev` et `librsvg2-dev` :

```sh
cd app
npm install
npm run tauri dev
```

## Développement

```sh
(cd app && npm install && npm run build)   # les pages de l'application, à compiler une fois
cargo test --workspace
```

- [Architecture et comparaisons avec AMC](docs/architecture.md)
- [Sujets en Typst](docs/typst.md)
- [Inventaire des fonctionnalités d'AMC](docs/inventaire.md)
- Site : fichiers de `site/`, en français et en anglais. `tools/site.py` y met les liens de la dernière version. Il est publié quand ces fichiers changent sur `main`, et après chaque version.

## Contribuer

Les messages de commit suivent [Conventional Commits](https://www.conventionalcommits.org/fr/) (`feat:`, `fix:`, `docs:`…) : release-please en déduit le numéro de version et le journal des changements.

## Licence

GPL-3.0-or-later, voir [LICENSE](LICENSE). AMC est l'œuvre d'Alexis Bienvenüe et de ses contributeurs, sous GPL version 2 ou ultérieure.
