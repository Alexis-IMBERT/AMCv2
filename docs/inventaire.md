# Inventaire des fonctionnalités d'AMC

Ce document fixe le périmètre à préserver. Une fonctionnalité est considérée comme reprise lorsque les tests cités donnent le même résultat dans AMCv2.

**Méthode.** Inventaire établi par lecture des sources d'AMC (branche `master`, version de développement postérieure à 1.7.0) : programmes `AMC-*.pl.in`, modules `AMC-perl/`, paquet `automultiplechoice.dtx.in` et tests. Les tests n'ont pas été exécutés à ce stade. La colonne « Tests » cite les dossiers de `tests/t/` dont la configuration vise la fonctionnalité ; « aucun » signifie qu'aucun test automatique dédié n'a été trouvé.

## 1. Sources et préparation

| Id | Fonctionnalité | Tests |
|---|---|---|
| S1 | Source LaTeX avec le paquet `automultiplechoice` | la plupart des tests |
| S2 | Source texte AMC-TXT : options d'en-tête, groupes, `IncludeFile`, `[verbatim]`, LaTeX intégré | `filter-plain`, `plain-simple`, `lettre-txt`, `verbatim`, `idaccents_txt` |
| S3 | Moteurs : pdflatex, xelatex, lualatex, latex+dvipdf(mx), platex+dvipdf, latexmk ; répertoire de compilation séparé | `luatex`, `khmer`, `images`, `dvips-height`, `builddir`, `builddir_auto`, `latexmk+pythontex` |
| S4 | Changement de moteur et commandes de prétraitement demandés par la source | `engine-change`, `preprocess` |
| S5 | Documents produits : sujet, corrigé, corrigé individuel, catalogue, mode `flat` | partiel : `horizo-scoring` compare la mise en page du sujet et du corrigé individuel |
| S6 | Nombre de copies, nombre de pages par copie | `npages`, `lettre-txt` |
| S7 | Contrôle des défauts de mise en page | `defect-position` |
| S8 | Modèles de projets et création de modèles | `models` |
| S9 | Langues de source, dont écriture de droite à gauche et japonais | `simple_ar` (échec toléré), `khmer` |

## 2. Questions et mise en page

| Id | Fonctionnalité | Tests |
|---|---|---|
| Q1 | Questions simples, multiples, indicatives ; réponse « aucune » automatique (`completemulti`) | `csv-ab-completemulti`, `scoring` |
| Q2 | Groupes et mélange : `element`, `shufflegroup`, `insertgroup`, `copygroup`, sélection partielle | `melange`, `grgr`, `zero-insert`, `tex_fromindex` |
| Q3 | Ordre des réponses : `lastchoices`, ordre fixe, plusieurs blocs de réponses | `lastchoices`, `ordered`, `answersloop` |
| Q4 | Réponses numériques : décimales, signe, exposant, bases, tolérance, cases vides | `numeric`, `numeric-array`, `numeric-zero`, `expo`, `sci-rounding`, `base2decimals`, `ignoreblank`, `mz+numeric` |
| Q5 | Questions ouvertes notées à la main sur la copie (`AMCOpen`) | `formS+open` |
| Q6 | Feuille de réponses séparée et variantes (`AMCform`, `AMCformS`, `AMCtableForm`, `AMCBoxOnly`) | `ensemble`, `ensemble-outside`, `formS+multicol`, `formS+rotate`, `boxonly` |
| Q7 | Forme, taille et position des cases ; tables à en-têtes verticaux | `formes`, `multicol_dims`, `storebox`, `tvhead`, `horizo-scoring` |
| Q8 | Énoncés aléatoires (paquet `fp`, pythontex) et arithmétique interne | `fp`, `latexmk+pythontex`, `tex_arithm` |
| Q9 | Références croisées aux questions | `filter-refs` |
| Q10 | Identifiants accentués | `idaccents_latex`, `idaccents_txt` |
| Q11 | Codes saisis par l'étudiant (`AMCcodeGrid`) et encodage des identifiants de page | `codegrid`, `code+scoring`, `version-id` |
| Q12 | Sondages et bulletins de vote | `survey`, `ballot` |
| Q13 | Formulaire PDF remplissable | `pdfform`, `pdfform-pages`, `pdfform+multiplesets` |

## 3. Diffusion

| Id | Fonctionnalité | Tests |
|---|---|---|
| D1 | Impression CUPS ou par commande, sélection de copies, options d'imprimante | aucun (script `tests/gui/dogtail/test-cups`, hors suite) |
| D2 | Extraction du sujet en un fichier par copie | par le banc de test |
| D3 | PDF protégés par mot de passe | `pdf-password` |
| D4 | Copies nominatives et préassociation | `preassociation`, `csv-ab-completemulti` |
| D5 | Envoi des sujets par courriel | aucun |

## 4. Lecture des copies

| Id | Fonctionnalité | Tests |
|---|---|---|
| L1 | Import de scans PDF et images, multipages, vectoriels ou matriciels | `overlay`, `pdf-password`, `answer-score-0`, `barcode` |
| L2 | Repérage par les quatre coins, repli sur trois coins, redressement affine, page à l'envers | `rotate`, `0assoc` |
| L3 | Identification de page par cases binaires et somme de contrôle | tous les tests avec scans |
| L4 | Taux de noirceur, seuils bas et haut, proportion mesurée, cases ovales | `formes`, `multiple` |
| L5 | Élimination du rouge, seuil noir et blanc | `ignore-red`, `ballot`, `numeric` |
| L6 | Photocopies d'un même sujet ; attribution stricte, croissante ou par fichier | `multiple`, `photocopy2pages`, `multi-scan-mode`, `ordered` |
| L7 | Regroupement de pages par code | `multicode` |
| L8 | Zones exclues de la lecture | `dontscan` |
| L9 | Saisie et correction manuelles, zooms des cases, scans non reconnus, pages manquantes, données écrasées | aucun (interface) |
| L10 | Capture automatique depuis un dossier surveillé | aucun |

## 5. Notation

| Id | Fonctionnalité | Tests |
|---|---|---|
| N1 | Directives `b m e v d p P mz haut auto MAX force bforce mforce` | `scoring`, `answer-score-0`, `code+scoring`, `mz+numeric`, `keepas` ; rien trouvé pour `auto`, `force`, `bforce`, `mforce` |
| N2 | Variables `default. set. setx. setglobal. requires.` et `INVALID` | `scoringenv`, `globalenv` |
| N3 | Formules (`formula`, réponses numériques dépendantes comme `alsocorrect=Nombre**2`), évaluées par Perl | `modulo`, `globalenv`, `scoringenv`, `keepas` |
| N4 | Barème global : `SUF`, `allowempty` | `allowempty`, `topics_allowempty` ; `SUF` figure dans `idaccents_latex`, sans vérification de note |
| N5 | Note finale : maximum, plancher, plafond, grain, arrondi | `rotate`, `multiple`, `stats` |
| N6 | Post-correction à partir d'une copie de l'enseignant | `postcorrect` |
| N7 | Thèmes (`topics.yml`) : agrégats, sous-thèmes, niveaux | `topics`, `topics_aggregate`, `topics_decimals`, `topics_subtopics`, `topics_allowempty` |
| N8 | Notes externes, y compris sur copies anonymes | aucun |

## 6. Étudiants, annotation et export

| Id | Fonctionnalité | Tests |
|---|---|---|
| E1 | Liste d'étudiants CSV : encodages, séparateurs, clé | `association-export`, `0assoc` |
| E2 | Association automatique par code, manuelle, multiple | `0assoc`, `association`, `mult-copies` |
| E3 | Association par code-barres dans le champ nom | `barcode` |
| E4 | Annotation des copies : position, symboles, verdicts, polices, ajout du corrigé | `multiple`, `topics`, `keepas`, `allowempty`, `formS+rotate` |
| E5 | Nommage des fichiers, regroupement en un ou plusieurs PDF | `multiple`, `postcorrect`, `formS+rotate` |
| E6 | Copies anonymisées | aucun |
| E7 | Envoi des copies annotées par courriel | aucun |
| E8 | Export ODS avec formules et statistiques | `stats` |
| E9 | Export CSV | nombreux (`export_full_csv`) |
| E10 | Export PDF de la liste des notes | aucun |

## 7. Projets et environnement

| Id | Fonctionnalité | Tests |
|---|---|---|
| P1 | Mise à niveau des anciens projets (XML, puis SQLite) | `upgrade`, `mult-copies-upgrade`, `0schemas` |
| P2 | Gestion : renommer, cloner, archiver, supprimer, nettoyer | aucun |
| P3 | Profils de préférences | aucun |
| P4 | Extensions en Perl | aucun |
| P5 | Utilisation en ligne de commande | par le banc de test |
| P6 | Notifications de fin de tâche | aucun |

## Conséquences pour AMCv2

- Les tests d'origine couvrent bien la chaîne de calcul (préparation, lecture, notation, export CSV).
- D1, D5, L9, L10, N8, E6, E7, E10, P2 à P4 et P6 n'ont pas de test dédié, pas plus que les directives `auto`, `force`, `bforce` et `mforce`. Il faudra en écrire avant de déclarer la parité.
- `pass-version` vérifie seulement la version du paquet ; `glade-objects-id` et `standard-directory-name` ne contiennent pas de script `test.pl`.
