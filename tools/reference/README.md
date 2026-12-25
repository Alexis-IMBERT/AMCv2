# Résultats de référence d'AMC

`generate.sh` produit, avec le code Perl d'AMC, les fichiers de `crates/amc-project/tests/fixtures/expected/`. Les tests Rust s'y comparent.

```sh
tools/reference/generate.sh /chemin/vers/auto-multiple-choice
```

Dépendances (Debian, Ubuntu) : `sqlite3 libdbi-perl libdbd-sqlite3-perl libxml-simple-perl libxml-writer-perl libyaml-syck-perl libglib-perl libgtk3-perl liblocale-gettext-perl`.

## Notation

`expressions.pl` évalue des formules avec `AMC::ScoringEnv`. `marks.pl` note un projet avec `AMC-note.pl`, puis écrit en JSON ce qu'il a lu et calculé. Les deux ont besoin d'AMC installé, ou de ses modules Perl avec `perl -I`.

```sh
perl tools/reference/expressions.pl < formules.txt > crates/amc-scoring/tests/fixtures/formulas.jsonl
perl tools/reference/marks.pl /usr/lib/AMC/perl/AMC-note.pl PROJET/data --seuil 0.5 > crates/amc-scoring/tests/fixtures/marks/NOM.json
```

`marks/` contient des projets préparés et notés par la suite de tests d'AMC (GPL 2 ou ultérieure), sous le nom du test. `random-*.json` viennent de barèmes et de réponses tirés au hasard. Pour ces derniers, `AMC::ScoringEnv` a été modifié pour ne pas exécuter `undef*1` ni `undef*2`, qui faussent la suite du calcul (voir `docs/architecture.md`).

## Lecture optique

`scans.py` transforme une saisie automatique faite par AMC en cas de test pour `amc-omr`. Il garde la mise en page des pages lues, les pixels comptés et les scans.

```sh
python3 tools/reference/scans.py PROJET/data COPIE-DES-SCANS crates/amc-omr/tests/fixtures/NOM tolerance_marque_inf=0.4
```

Les cas présents viennent de la suite de tests d'AMC (GPL 2 ou ultérieure), sous le nom du test. `color-gray.png` contient les niveaux de gris que lit OpenCV (`cv::imread` avec `IMREAD_GRAYSCALE`) dans `color.jpg`, un dessin au hasard. Les fichiers `png/*-gray.png` font de même pour des PNG sans gamma, avec un gamma et en sRGB. Les fichiers de `tiff/` sont des dessins sans rapport avec AMC, encodés avec libtiff. `password.pdf` est une page vide, chiffrée avec qpdf.

## Préparation des sujets

`latex.py` compile `subject.tex` avec AMC, garde les fichiers écrits par LaTeX, puis enregistre le contenu des bases remplies par AMC. Sans `subject.tex`, il part de `subject.xy`.

```sh
python3 tools/reference/latex.py crates/amc-latex/tests/fixtures/exam
```

Les sujets `exam` et `odd` ont été écrits pour ces tests.

`text.pl` traduit des sources AMC-TXT en LaTeX avec AMC. Les sources ont été écrites pour ces tests.

```sh
perl tools/reference/text.pl crates/amc-txt/tests/fixtures/*.txt
```

`typst.py` compare des sujets LaTeX ou AMC-TXT avec leur traduction en Typst : pages, cases, barèmes et, avec `--marks`, notes de scans simulés. Il faut LaTeX, `pdftoppm`, Pillow et numpy, et `amcv2` compilé en `--release`.

```sh
python3 tools/reference/typst.py --marks --sheets 2 crates/amc-latex/models/*/*/*.tex
```

## Association et export

`students.sh` associe les copies du projet `exam` de `amc-report`, puis exporte ses notes avec plusieurs réglages, en CSV et en ODS. `cells.py` liste les cellules des fichiers ODS pour les comparer. `students.sh` a besoin d'AMC installé, de `libopenoffice-oodoc-perl` et de la langue `fr_FR.UTF-8`.

```sh
tools/reference/students.sh
```

Les étudiants et les notes sont inventés.

## Origine des données

- `mult-copies/` et les fichiers `options/2011.xml` et `options/1.7.xml` viennent des tests d'AMC (`mult-copies-upgrade` et `upgrade`), sous GPL 2 ou ultérieure. Les références actuelles ont été produites avec la branche `master` d'AMC, version de développement postérieure à 1.7.0.
- `seeds/` contient des bases en version 1. Leurs schémas sont **reconstitués** à partir du code de mise à niveau d'AMC, faute de projet réel aussi ancien.
