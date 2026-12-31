# Architecture proposée

Statut : noyau Rust, application Tauri et licence validés le 22 décembre 2026. Les choix marqués **à valider** restent ouverts.

## 1. Décisions

| Sujet | Proposition | Raison |
|---|---|---|
| Noyau | Rust | un seul binaire par système, parallélisme sûr, compilateur Typst disponible comme bibliothèque Rust |
| Application | Tauri 2, noyau lié directement | application de bureau Linux, macOS et Windows |
| Licence | GPL-3.0-or-later | compatible avec le code d'AMC (GPL 2 ou ultérieure) et avec Apache-2.0, licence de Typst, qui ne l'est pas avec la GPL 2 seule |
| Projets AMC | ouverts en place, au format d'origine | aucun import obligatoire |
| Langues de l'interface | français et anglais en V1 | textes hors du code dès le départ |

**Gain de vitesse attendu.** La détection d'AMC est déjà en C++. Le gain de Rust viendra surtout de la suppression des processus Perl et ImageMagick, et du traitement parallèle. La compilation LaTeX, elle, ne sera pas accélérée. Rien n'est encore mesuré : l'étape 2 comparera les deux chaînes sur les mêmes projets.

## 2. Vue d'ensemble

```mermaid
flowchart LR
  L[LaTeX] --> F[Format commun]
  T[AMC-TXT] --> L
  Y[Typst] --> F
  L -. traduction .-> Y
  F --> D[(Projet AMC)]
  S[Scans] --> O[Lecture optique] --> D
  D --> N[Notation et association] --> D
  D --> R[Annotation et exports]
  U[Application et ligne de commande] --- D
```

| Composant | Rôle | Remplace |
|---|---|---|
| `amc-project` | options, SQLite, migrations, chemins | `Data`, `DataModule`, `Config` |
| `amc-source` | interface des langages et format commun | aucun équivalent direct |
| `amc-latex`, `amc-txt` | compilation LaTeX, lecture des fichiers `.xy` et `.amc`, conversion AMC-TXT | `AMC-prepare`, `AMC-meptex`, `Filter` |
| `amc-typst`, `amc-convert` | sujets en Typst, traduction des sources LaTeX | aucun équivalent |
| `amc-editor` | modifications d'une source Typst par l'éditeur visuel | aucun équivalent |
| `amc-omr` | import des scans, repérage, mesure des cases | `AMC-getimages`, `AMC-analyse`, `AMC-detect` |
| `amc-scoring` | barèmes, formules | `Scoring`, `ScoringEnv` |
| `amc-association` | liste d'étudiants, association des copies | `NamesFile`, `AMC-association` |
| `amc-report` | thèmes, annotation, ODS, CSV, courriel, impression | `Topics`, `Annotate`, `Export`, `AMC-mailing`, `AMC-imprime` |
| `amc-cli`, `app` | ligne de commande et application | `auto-multiple-choice`, `Gui` |

L'application et la ligne de commande n'ont aucune logique métier : tout passe par le noyau.

## 3. Format commun des langages

Aujourd'hui, LaTeX communique avec AMC par deux canaux : le fichier `.xy` (positions) et un fichier `.amc` de messages (questions, barèmes, variables). Un langage doit donc fournir :

- **les documents** : sujet, corrigé, corrigés individuels, catalogue ;
- **la géométrie** : pages, repères, cases d'identification, cases de réponse, zones ;
- **les questions** : identifiant, type, réponses, exactitude et barème, par copie ;
- **les métadonnées** : préassociation, codes, options de projet.

Chaque langage implémente un même trait Rust qui produit ces quatre éléments. Le reste du noyau ignore le langage d'origine. Le paquet LaTeX d'AMC est conservé tel quel en V1.

Typst suit le même chemin. La bibliothèque `amc.typ` dessine le sujet et place des métadonnées dans le document : cases, marques, questions, barèmes. `amc-typst` lit leur position dans les pages et écrit les mêmes fichiers `.xy` et `.amc` que LaTeX. Le reste du noyau ne sait pas quel langage a servi.

**Éditeur visuel** (`amc-editor`) : il n'y a pas de modèle enregistré à part. `Outline::new` lit l'arbre syntaxique d'une source et en donne les parties (questions, textes, groupes) ; `apply` prend une source et un changement, et rend une nouvelle source où seul le passage concerné est remplacé, en vérifiant qu'elle se relit. Un texte réécrit est relu avant d'être accepté : s'il ne donne pas les mêmes morceaux, le changement est refusé. La fenêtre garde la suite des sources, ce qui donne « Annuler » sans autre mécanisme. L'aperçu compile la source en mémoire, pour une copie, en SVG.

## 4. Ouverture transparente des projets AMC

Un projet AMC contient `options.xml` et cinq bases SQLite dans `data/`. AMCv2 les lit et les écrit directement.

| Base | Version du schéma |
|---|---|
| `layout` | 12 |
| `capture` | 6 |
| `scoring` | 3 |
| `association` | 2 |
| `report` | 3 |

Règles :

1. Même version : ouverture directe, le projet reste utilisable dans AMC.
2. Version plus ancienne : lecture directe sans modification. La mise à niveau, identique à celle d'AMC, n'a lieu que sur demande et après une sauvegarde, car une version plus ancienne d'AMC pourrait ensuite ne plus gérer le projet.
3. Version plus récente : lecture seule, avec un message explicite.
4. Les options inconnues d'`options.xml` sont conservées à l'écriture.
5. Les données propres à AMCv2 vont dans un fichier séparé, qu'AMC ignore. AMC supprime à l'ouverture les options qu'il ne connaît pas, sauf celles préfixées par `ext_` ou `app_`.

### Préférences générales d'AMC

AMC garde des réglages communs à tous les projets dans `~/.AMC.d` (ou `$AMC_USERCONFDIR`), un fichier `cf.PROFIL.xml` par profil. AMCv2 les lit sans jamais les modifier : un réglage absent du projet vient du dernier profil utilisé par AMC, sinon de la valeur par défaut d'AMCv2.

```sh
amcv2 --profile lycee annotate PROJET     # un autre profil
amcv2 --no-preferences annotate PROJET    # le projet seul
```

- `info` et `upgrade` ne montrent et ne traitent que le projet.
- Comme dans AMC, un réglage propre au projet (place des scores, noms des fichiers, réglages d'export…) n'est pas lu dans les préférences, sauf sous son nom `defaut_…`.
- Le serveur de courriel, son mot de passe (enregistré par AMC en clair), l'expéditeur et les destinataires en copie viennent seulement des préférences ou de la ligne de commande : un projet reçu d'une autre personne ne peut pas les choisir.
- L'imprimante choisie dans AMC et ses options servent par défaut à `amcv2 print --printer`.

Vérifié en déplaçant au hasard des réglages du projet vers les préférences, avec des valeurs contraires de l'autre côté : 440 notes identiques à celles d'AMC sur 130 tirages, et copies annotées comparées sur 26 tirages, sans écart dû aux préférences.

Pas repris : le nombre de processus, les programmes pour ouvrir ou modifier les fichiers, les notifications et l'affichage. Un changement des préférences ne rend pas les copies annotées périmées pour `--existing update` : les refaire avec `--existing replace`.

### Limites connues

- **Formules de barème.** AMC remplace les variables par leur valeur dans le texte, puis exécute le résultat comme du Perl. AMCv2 interprète un sous-ensemble sûr : nombres, chaînes, opérateurs arithmétiques, comparaisons, logique, ternaire, `x`, listes, fonctions de calcul et de texte (`int`, `sprintf`, `join`, `substr`, `lc`…), avec ou sans parenthèses. Le remplacement textuel est reproduit : avec `X=-2`, `X**2` vaut `-4`, comme dans AMC. Il y a trois cas :
  - formule fausse pour Perl aussi (division par zéro, variable inconnue) : même note qu'AMC, plus un avertissement ;
  - formule hors du sous-ensemble (affectations, tableaux, expressions régulières, fonctions du système) : le calcul s'arrête avec une erreur et les notes précédentes sont conservées ;
  - sinon : même note qu'AMC.
- **Écart volontaire.** Dans AMC, une formule `X*2` ou `X*1` dont la variable `X` n'a pas de valeur devient `undef*2`, ce qui détruit une variable interne de Perl et fausse toutes les notes calculées ensuite. AMCv2 ne reproduit pas ce défaut.
- **Verdicts d'annotation.** Ils sont aussi évalués en Perl et suivent la même règle.
- **Extensions Perl.** Elles ne pourront pas être exécutées. C'est la principale exception à « tout projet AMC fonctionne ».
- **Projets antérieurs à SQLite.** `amcv2 upgrade` convertit les fichiers XML des premières versions (`mep/`, `cr/`, `bareme.xml`, `notes.xml`, `association.xml`) en bases, sans les modifier. D'ici là, les autres commandes demandent cette conversion. Aucun projet réel de cette époque n'était disponible : la comparaison porte sur 104 projets réécrits dans ce format, d'après le code qui les lit dans AMC. Bases et notes sont identiques à celles d'AMC, à deux choix près : les images des cases sont mises dans la base, et la date de saisie est celle des fichiers.
- **LaTeX.** Il doit rester installé pour préparer un sujet, comme avec AMC. Il n'est pas nécessaire pour lire et noter des copies déjà préparées. AMC, lui, n'a pas à être installé : AMCv2 contient une copie de son paquet LaTeX, utilisée si LaTeX n'en trouve pas d'autre.

## 5. Lecture optique

`amc-omr` lit des images d'une page (PNG, JPEG, TIFF…) et remplit la base `capture`. Les opérations d'OpenCV utilisées par AMC (flou, seuillage, morphologie, contours) sont réécrites en Rust : OpenCV n'est pas à distribuer. Les fax TIFF des groupes 3 et 4, courants sur les photocopieurs, et les palettes ont leur propre décodeur, car la bibliothèque `image` n'en lit qu'une partie.

Critère d'acceptation, sur tous les scans des tests d'origine : mêmes pages identifiées, mêmes cases cochées, mêmes notes. Résultats, comparés à AMC compilé avec OpenCV 4.6 :

| Scans | Pages lues | Écarts |
|---|---|---|
| Suite de tests d'AMC (sujets avec marques) | 212, soit 11 891 cases | aucun, au pixel près |
| Les mêmes, déformés au hasard (rotation, bruit, taches, coins effacés, JPEG…) | 1 759 sur 1 928, les mêmes qu'AMC, soit 100 322 cases | aucun pour la page reconnue ; nombre de pixels noirs différent pour 1,4 % des cases, de 13 pixels au plus (mesuré avant la conversion en gris de la PR 34) |

Notées par AMC, les saisies faites par `amc-omr` donnent les mêmes notes que celles d'AMC.

Ces écarts venaient de la conversion des couleurs en gris, qui dépend du format dans OpenCV : luminance enregistrée pour un JPEG, calcul de libpng (avec le gamma du fichier) pour un PNG, poids habituels sinon. `amc-omr` fait maintenant de même. Sur de nouvelles déformations de scans en couleur, comparées à AMC : aucun écart sur 13 014 cases (JPEG, PNG et TIFF). Le profil de couleur d'un PNG (`iCCP`) n'est pas pris en compte.

Vitesse sur 4 cœurs, pour environ 80 pages : 0,65 s contre 3,6 s à 150 ppp, 0,83 s contre 3,8 s à 250 ppp.

Différences voulues avec AMC :

- pour un scan à l'envers, les positions des marques et de l'identifiant sont enregistrées dans le sens du fichier retourné, comme celles des cases ; AMC garde les anciennes ;
- les photocopies d'un sujet d'une page sont numérotées dans l'ordre des scans ; avec AMC, l'ordre dépend du processus qui finit le premier ;
- si l'on ne sait pas si des copies ont été photocopiées, la lecture est refusée, car une copie pourrait en remplacer une autre.

### Pages réunies par code

```sh
amcv2 gather PROJET            # réunit les pages qui portent le même code, puis calcule les notes
amcv2 gather PROJET --replace  # une page scannée à nouveau remplace l'ancienne
```

Certains sujets (`\AMCcodeGrid[multi]`) ont un code à remplir sur chaque page : les pages photocopiées peuvent alors être scannées dans le désordre. `capture` donne un numéro de copie différent à chaque scan, puis `gather` donne le même numéro aux pages d'un même code, comme `AMC-gathermulticode`. La commande peut être relancée après chaque série de scans : si rien ne bouge, les notes restent telles quelles.

Comparaison avec AMC sur 80 tirages au hasard à partir de son test `multicode` (copies renumérotées, pages retirées, page scannée deux fois) : avec `--replace`, les pages, les cases, les codes et les notes sont identiques. Les scans du test, lus par `capture` puis réunis en deux fois, donnent aussi les notes d'AMC.

Différences voulues avec AMC :

- aucune page n'est supprimée sans `--replace`. Si une page a été scannée deux fois avec le même code, par exemple parce que deux étudiants ont écrit le même, rien ne dit quelles pages vont ensemble : elles sont signalées et les pages de ce code ne bougent pas. AMC garde la dernière et supprime l'autre ;
- une page dont un chiffre du code est vide est signalée et ne bouge pas. AMC réunit aussi les codes incomplets identiques ;
- si une copie contient des pages de plusieurs codes, ou une page sans code lisible, elles sont séparées ; AMC peut mélanger ou effacer des pages ;
- une page qui n'a pas de place pour un code ne bouge pas, et aucune autre copie ne prend son numéro. Elle est signalée : rien ne dit à qui elle est ;
- l'association faite à la main sur une page suit cette page. Si les pages d'une copie ne sont pas d'accord (deux étudiants pour un code, page au code illisible, deux codes sur une copie), elle est retirée et signalée ;
- l'image d'une page remplacée est supprimée du dossier `cr` ; le scan est gardé ;
- les fichiers annotés des copies modifiées ne sont plus enregistrés, donc plus envoyés, mais ils sont signalés au lieu d'être supprimés.

### Import des scans et des formulaires

`amcv2 import` accepte des images, des TIFF de plusieurs pages, des PDF (avec mot de passe si besoin) et du PostScript. Chaque page devient une image dans le dossier `scans` du projet, tournée si elle est couchée, puis elle est lue. Les fichiers donnés ne changent pas.

AMC appelle pour cela `pdfimages`, `qpdf`, `pdftk`, Ghostscript, ImageMagick et poppler. `amc-omr` utilise [`hayro`](https://github.com/LaurenzV/hayro), en Rust (Apache-2.0 ou MIT). Seul le PostScript demande encore Ghostscript, s'il est installé.

- Une page de PDF faite d'une seule image donne cette image, sans rééchantillonnage. Les autres sont dessinées à 250 ppp, comme dans l'interface d'AMC, avec au plus 40 millions de pixels par page.
- Les réponses et le nom d'un formulaire PDF sont lus directement. Si rien n'y est coché, le fichier est traité comme un scan, car il a pu être imprimé.

Comparaison avec AMC, à partir des fichiers d'origine de sa suite de tests (mêmes pages reconnues, mêmes échecs) :

| Origine des pages | Cases | Écarts |
|---|---|---|
| Images | 7 012 | aucun, au pixel près |
| Images contenues dans un PDF | 1 948 | aucun, au pixel près |
| PDF dessinés, sans scan | 2 755 | 1 433 cases n'ont pas le même nombre de pixels ; 176 changent d'état au seuil 0,15, aucune au seuil 0,5 |

Ce total omet les 176 cases d'un test sur des photocopies, qu'AMC numérote dans un ordre variable.

Pour les PDF dessinés, la lettre imprimée dans une case occupe environ 15 % de sa surface : au seuil 0,15, le résultat dépend de la façon de dessiner. Par rapport à un rendu à 1 000 ppp, sur cinq de ces fichiers, AMC se trompe en moyenne de −0,3 à −1,2 % de la surface et `amc-omr` de +0,4 à +1,0 %. Pour des copies remplies à l'écran, il faut donc un seuil nettement supérieur à la part de la lettre.

Lus par AMC et par `amc-omr`, 265 lots de formulaires tirés au hasard donnent les mêmes données. 4 224 PDF abîmés au hasard n'ont provoqué ni plantage ni blocage.

Différences voulues avec AMC :

- un fichier ou une page illisible n'arrête pas l'import des autres : le problème est signalé ;
- dans un PDF, le choix entre extraire et dessiner est fait page par page ; AMC dessine tout le fichier si une seule page n'est pas une image ;
- les miniatures contenues dans un TIFF ne sont pas prises pour des pages ;
- un champ de formulaire absent du sujet est ignoré ;
- le mot de passe du projet n'empêche pas de lire un PDF qui n'en demande pas.

### Correction à la main

```sh
amcv2 pages PROJET                 # pages lues, pages manquantes, scans non reconnus
amcv2 boxes PROJET 12/1            # cases de la page 1 de la copie 12
amcv2 tick PROJET 12/1 4.2 5.1     # seules ces cases sont cochées (question.réponse)
amcv2 tick PROJET 12/1 --undo      # retour à la lecture du scan
```

Une photocopie se note `12/1:3`. Une page jamais scannée peut aussi être remplie. Les notes sont à recalculer ensuite.

`sensitivity` indique si une case est proche d'un seuil, comme dans AMC : 10 veut dire qu'elle est dessus.

Comparaison avec le code d'AMC, sur les projets de sa suite de tests, après des corrections et des annulations au hasard (150 suites d'opérations, essai fait hors du dépôt) : mêmes bases, mêmes pages manquantes, même sensibilité et mêmes cases cochées. Un seul écart, voulu : annuler une page qui n'a pas été corrigée ne change rien, alors qu'AMC déclare sa copie annotée périmée.

Un autre écart voulu : une page scannée dont toutes les cases sont remises dans l'état lu n'est plus marquée comme corrigée à la main.

## 6. Préparation des sujets

`amc-latex` compile les documents d'un projet avec l'installation de LaTeX de l'ordinateur, puis remplit les bases :

```sh
amcv2 prepare PROJET --individual-solution   # sujet, corrigé, catalogue, corrigés individuels
amcv2 prepare PROJET --keep-previous         # autre sujet, en gardant celui qui a été distribué
amcv2 update-strategy PROJET                 # barème seul, s'il change après l'examen
```

Pendant la compilation, l'extension LaTeX `automultiplechoice` écrit deux fichiers à côté du PDF : `.xy`, la position des cases et des marques, et `.amc`, les questions et leur barème. `amc-latex` les vérifie et remplit les bases `layout` et `scoring`, créées si besoin. `amcv2 read-latex` fait seulement cette lecture, à partir de fichiers existants.

- S'il y a une erreur dans les questions (nombre de bonnes réponses d'une question simple, question ou réponse en double), rien n'est enregistré, comme avec AMC.
- Les défauts de mise en page (pas de champ pour le nom, case hors de la page, marques décalées…) sont signalés et enregistrés.
- LaTeX est relancé une fois si les références l'exigent. `latexmk` et les fichiers DVI sont acceptés.
- Les options en tête de la source (`%%AMC:latex_engine=…`, `preprocess_command`) sont suivies.

- Les documents qui ne sont pas demandés sont supprimés : ils ne correspondraient plus au nouveau sujet.
- Comme l'interface d'AMC, `amcv2 prepare` écrit dans `options.xml` les options que la source choisit : formulaire PDF, moteur LaTeX, place des notes sur les copies corrigées. Le reste du fichier ne change pas. Les autres options demandées par la source sont ignorées, alors qu'AMC les accepte toutes : elles pourraient déplacer les dossiers du projet.

### Créer un projet

`amcv2 create`, ou « Nouveau projet » dans l'application, part d'un des 18 exemples d'AMC en français et en anglais (copiés dans `crates/amc-latex/models`), d'un exemple en Typst, d'un fichier `.tex`, `.typ` ou `.txt`, ou d'une archive ZIP. Le projet a les mêmes dossiers et le même `options.xml` qu'avec AMC. Il est préparé dans un dossier temporaire, puis renommé : une erreur ne laisse rien.

Différences avec AMC :

- la source est toujours copiée dans le projet ;
- l'archive doit être en ZIP. Les chemins qui sortent du projet, les fichiers cachés et les liens sont écartés, et le contenu est limité à 1 Gio. Une source que `options.xml` place hors du projet est ignorée ;
- s'il y a plusieurs fichiers LaTeX, la source est le seul qui contient `\documentclass`. S'il y en a plusieurs, la création est refusée. AMC prend le dernier fichier `.tex` trouvé ;
- les exemples ne sont pas convertis dans un autre encodage : ils restent en UTF-8.

### Refaire un sujet déjà distribué

Avec AMC, un nouveau sujet remplace les positions et le barème du premier : ses copies ne peuvent plus être corrigées automatiquement. Le code imprimé sur une page (numéro de copie, page, contrôle) ne dit pas non plus de quel sujet elle vient : le contrôle ne dépend que du rang de la page. AMC peut donc lire une copie de l'ancien sujet avec les positions du nouveau, sans avertissement.

`amcv2 prepare --keep-previous` garde le sujet précédent, puis numérote les nouvelles copies à la suite :

- **`versions/1/`, `versions/2/`…** sont des projets AMC complets : bases, `options.xml`, documents, scans, corrections et notes du sujet remplacé. AMC les ouvre et les corrige. AMC ignore le dossier `versions` du projet principal.
- **Les numéros de copies ne servent qu'une fois** : après un sujet de 200 copies, le suivant commence à 201, par le compteur `\AMCid@etudstart` du paquet LaTeX d'AMC. Si les numéros obtenus sont quand même déjà pris, la préparation est refusée. Le numéro tient sur 12 cases : 4 095 copies au plus pour tous les sujets d'un projet.
- **`versions/source/`** contient les fichiers de la source du sujet actuel, copiés quand LaTeX les a lus (option `-recorder`). En effet, la source a en général déjà changé quand on refait le sujet. Si la source d'origine n'est pas connue (sujet fait par AMC, puis source modifiée), la version n'en contient pas : ses copies restent corrigibles, mais son barème ne peut plus être relu.

Si AMC refait exactement le même sujet, avec les mêmes numéros de copies, l'ancien sujet gardé n'est jamais remplacé tant qu'il contient des lectures, des associations ou des notes externes que le sujet actuel n'a pas. Si le sujet actuel n'a rien, l'ancien suffit ; si les deux ont des données différentes, `prepare` refuse et indique le dossier.

`amcv2 import` lit le numéro de chaque page et range la page, ou le formulaire, avec son sujet : même commande pour des copies mélangées. Si AMC a refait un sujet entre-temps, deux sujets peuvent avoir le même code ; ces pages ne sont alors pas lues, et le problème est signalé. `amcv2 capture`, sans copie des fichiers, ne lit que le sujet actuel.

La suite se fait dans le projet principal, pour toutes les copies à la fois. `mark`, `associate`, `associations`, `pages`, `boxes`, `tick`, `set-association`, `annotate` et `mail`, comme l'application, traitent chaque copie avec son sujet, mais avec les réglages (seuils, note maximale, liste des étudiants) du projet principal. Un étudiant n'a qu'une copie, tous sujets confondus, sauf avec `--several-sheets`. Seule la copie du professeur, qui donne les bonnes réponses, est propre à chaque sujet.

`export` réunit les notes dans un seul fichier. Deux questions de même titre partagent une colonne si leur type, leurs réponses et leur barème, y compris les barèmes par défaut et ceux de la copie entière, sont les mêmes. Sinon, la question de l'ancien sujet a sa propre colonne : « titre (sujet 1) ». L'export est refusé si les notes n'ont pas été calculées avec les mêmes réglages : il suffit de relancer `mark`.

Essayé avec un sujet nominatif (exemple `fr/Pre-remplies`, une copie par ligne de `liste.csv`), refait avec une liste dans un autre ordre, deux étudiants de plus et une autre bonne réponse. Les copies 1 à 4 puis 5 à 10 gardent chacune leur étudiant et leur barème : 72 cases lues sur 72 comme elles ont été noircies, 6 copies sur 6 associées au bon étudiant. Le barème de l'ancien sujet est relu avec sa propre liste, gardée dans `versions/1`.

Limites :

- les fichiers de la source placés hors du projet ne sont pas copiés, sauf le fichier principal ;
- `print`, `anonymize`, `external`, `gather` et `update-strategy` ne traitent que le sujet du dossier donné : `versions/1` pour le premier ;
- les copies annotées d'un ancien sujet sont déplacées dans le dossier `cr/corrections` de sa version, et y sont mises à jour.

### Sources Typst

La syntaxe, la traduction depuis LaTeX et les comparaisons sont dans [typst.md](typst.md). Choix techniques :

- `exam` parcourt d'abord le contenu, tire au hasard et numérote toutes les copies, puis les dessine. Il n'utilise pas les états de Typst, qui demanderaient plusieurs passes ;
- le générateur aléatoire est celui de pgf, que le paquet LaTeX utilise : même graine, même ordre ;
- les polices viennent du programme, puis du système. Une source sans police particulière donne donc le même sujet sur tous les ordinateurs ;
- le compilateur ne lit que le dossier du projet, liens symboliques compris, et ne télécharge rien ;
- `amc-convert` lit le LaTeX sans l'exécuter : il connaît les commandes d'AMC et les plus courantes, et développe les macros simples de la source. Les autres passages sont dessinés par LaTeX, une seule fois, avec le préambule de la source.

### Sources AMC-TXT

`amc-txt` traduit le format texte d'AMC en LaTeX. Le résultat est écrit dans le fichier `DOC-filtered.tex`, puis compilé comme les autres sources. Il est identique, octet par octet, à celui d'AMC :

- pour les 25 sources AMC-TXT de sa suite de tests et de ses modèles ;
- pour 27 000 sources tirées au hasard : même code LaTeX quand AMC l'accepte, refus aux mêmes lignes sinon.

Il y a quelques écarts voulus :

- `IncludeFile` fonctionne en début de ligne. AMC inclut le fichier, puis signale une option inconnue et refuse le sujet ;
- un fichier qui s'inclut lui-même est refusé ;
- la marque d'ordre des octets, que certains éditeurs de Windows ajoutent, est ignorée. Avec AMC, elle fait perdre la première ligne ;
- le paquet `fancyvrb` est toujours chargé s'il y a du texte `[verbatim]` ;
- les questions hors de tout groupe (après un `*)` de trop) sont absentes du sujet, comme avec AMC, mais elles sont signalées ;
- les polices ne sont pas vérifiées avant la compilation : LaTeX signale celles qui manquent.

La consigne du numéro d'étudiant, que la source peut omettre, est écrite dans la langue du système, en français ou en anglais (`--language`).

Ces sources utilisent la police « Linux Libertine O », cherchée par son nom : XeTeX ne la trouve que si le système la connaît, ce qui est rare sur macOS et Windows, et AMC s'arrête alors sur une erreur. AMCv2 donne à `fontspec` un fichier `LinuxLibertineO.fontspec` : si le système n'a pas la police, elle est prise dans l'extension LaTeX `libertine` ; si elle n'y est pas non plus, Latin Modern la remplace, avec un avertissement dans le journal ; une lettre qu'elle n'a pas (grecque, cyrillique) arrête alors la fabrication, au lieu de manquer dans le sujet. Le LaTeX obtenu ne change pas.

Avec n'importe quelle source, les lettres absentes de la police du sujet manquent dans le PDF, et LaTeX ne le dit que dans son journal. `prepare` lit ce journal et donne ces lettres dans `missing_letters`. Elles sont gardées avec le sujet (`build:missingletters` dans `layout_variables`, qu'AMC ignore et efface quand il refait le sujet), et l'application avertit de ne pas l'imprimer. La police vide de TikZ (`nullfont`) n'est pas comptée.

Les versions récentes de babel (26, dans TeX Live 2026) n'acceptent plus les anciens noms de langue `francais`, `frenchb` et `canadien` : une source qui les utilise ne se compile plus, même sans AMC. AMCv2 fournit à babel des fichiers `babel-francais.tex`, `babel-frenchb.tex` et `babel-canadien.tex` qui chargent la langue sous son nom actuel. La source n'est pas modifiée. Comparé avec babel 24.1 (aucun changement) et 26.17 (sept façons d'écrire l'option, aucune erreur).

### Sécurité

Un projet peut venir d'une autre personne. AMC lance sans demander tout ce que le projet indique. `amc-latex` refuse, sauf avec `--allow-commands`, ce qui peut lancer un programme ou écrire n'importe quel fichier :

- la commande de prétraitement, `--shell-escape`, un moteur ou une option inconnus ;
- `latexmk`, dont les réglages sont en Perl ;
- `lualatex` : le code Lua d'un document peut écrire hors du projet ;
- un dossier de sortie hors du projet.

`kpsewhich`, qui vient avec LaTeX, est lancé dans tous les cas : AMCv2 choisit ce programme et ses arguments, pas le projet.

Ce n'est pas un bac à sable. Un document compilé par `pdflatex` peut écrire des fichiers avec `\openout`. TeX Live n'accepte que le dossier courant et ses sous-dossiers quand `openout_any` vaut `p`. C'est sa valeur par défaut, et `amc-latex` l'impose sans `--allow-commands`. De même, si `shell_escape` permet tous les programmes sur la machine, il est ramené à la courte liste de TeX Live. Deux limites restent :

- un sous-dossier qui est un lien symbolique mène ailleurs, et TeX le suit ;
- avec les autres distributions, comme MiKTeX, les limites d'un document non approuvé (fichiers écrits, programmes lancés) n'ont pas été essayées.

Essais faits avec TeX Live 2023 et Ghostscript 10.02 : `lualatex` a créé un fichier hors du projet. `latex`, `pdflatex` et `xelatex` ne l'ont fait qu'à travers un tel lien, ou avec `openout_any=a`. `dvipdfmx`, `xdvipdfmx` et `dvipdf` ne l'ont fait que dans le dossier temporaire, que Ghostscript laisse ouvert. Aucun n'a lancé de programme donné par le document.

Les images tirées des scans précédents ne sont supprimées que dans le dossier du projet.

Les documents ne peuvent remplacer ni la source, ni un autre document, ni un fichier de travail de LaTeX, ni un fichier hors du dossier du projet, liens symboliques compris.

### Comparaison avec AMC

Les bases sont identiques, aux 15 chiffres près qu'AMC garde des positions.

| Fichiers | Position des cases | Barème | Catalogue | Corrigés |
|---|---|---|---|---|
| Suite de tests d'AMC | 67 sujets | 64 sur 65, le dernier à cause des accents | 65 | 46 |
| Les mêmes, modifiés au hasard | 2 100, dont 831 refusés par les deux | 1 800, dont 1 127 avec les mêmes erreurs trouvées par les deux | | |

Compilation complète, à partir des sources LaTeX de la suite de tests d'AMC (65 cas), avec comparaison du texte des quatre PDF et des bases `layout` et `scoring` :

| Résultat | Cas |
|---|---|
| Identique | 55 |
| Refusé par les deux (police ou extension LaTeX absente, réglage propre au test) | 8 |
| Différent | 2 |

Sur les 15 cas AMC-TXT, 14 sont identiques. Le dernier diffère par les accents (voir ci-dessous).

Les deux différences des sources LaTeX : les accents (voir ci-dessous), et un projet déjà noté, dont `amc-latex` efface les anciennes notes comme le fait l'interface d'AMC. La graine de pgf enregistrée avec le barème n'est pas comparée : elle vaut la minute du jour multipliée par l'année, donc elle change d'une compilation à l'autre.

Différences voulues avec AMC :

- les documents et les données ne sont remplacés qu'une fois tout compilé ; AMC supprime les anciens documents dès le début ; si un remplacement échoue, les anciens sont remis en place ; après un arrêt brutal, la préparation suivante indique le dossier où ils se trouvent ;
- si des scans ont déjà été lus, la préparation est refusée ; avec `--erase-captures`, les bases sont copiées avant d'être effacées ; avec `--keep-previous`, elles restent avec leur sujet ;
- les accents des noms de questions et des lettres des cases sont lus en UTF-8 ; dans la base du barème, AMC enregistre `dÃ©jÃ ` pour `déjà` ;
- la fin d'une question qui n'a pas commencé est ignorée ; AMC ajoute une question sans numéro.

## 7. Association et export des notes

```sh
amcv2 students PROJET                          # liste des étudiants, colonnes qui peuvent les identifier
amcv2 associate PROJET                         # association automatique, d'après les codes lus
amcv2 associations PROJET                      # étudiant de chaque copie
amcv2 set-association PROJET 12 --student 0042 # choix à la main
amcv2 export PROJET                            # notes en tableur, dans le dossier `exports`
amcv2 export PROJET --output notes.csv         # notes en CSV
amcv2 export PROJET --format pdf               # liste des noms et des notes, à imprimer
```

Les réglages sont ceux du projet. `--list`, `--key` et `--code` en donnent d'autres pour une commande, sans les enregistrer. Le format est celui du fichier demandé, sinon celui du projet (`format_export`, ODS par défaut) ; `--format` l'impose.

Comparaison avec AMC sur 6 000 projets tirés au hasard (listes, codes, notes, cases, réglages), avec des noms en français :

| Opération | Projets comparés | Identiques |
|---|---|---|
| Association automatique | 5 840 | 5 839 |
| Export CSV, octet par octet | 5 315 | 5 315 |

AMCv2 refuse les 160 autres listes, qui sont mal formées ou vides. L'unique association différente vient d'un identifiant vide dans la liste. Les 524 projets dont la liste contient un identifiant vide n'ont pas été comptés pour l'export. Pour 621 autres, où des identifiants manquent ou sont en double, les lignes des étudiants absents ne sont pas comparées (voir ci-dessous). L'association à la main donne aussi le même résultat qu'AMC après chacun des 150 choix essayés.

Différences voulues avec AMC :

- une liste mal formée (guillemet jamais fermé, par exemple) est refusée, avec le numéro de la ligne ; `AMC-association-auto` s'arrête à cette ligne et ignore les étudiants suivants, sans le dire ;
- une liste annoncée en UTF-8 qui ne l'est pas est lue comme un fichier de Windows ; AMC remplace les accents par des codes ;
- un étudiant sans identifiant n'est associé à aucune copie, et une copie sans code lu n'est associée à personne ; AMC l'associe à l'étudiant `000`, s'il existe ;
- un code qui peut être celui de plusieurs étudiants (`07` et `7`) est signalé ;
- une copie dont l'étudiant est déclaré absent de la liste (`NONE`) est exportée sans identifiant ; deux copies dans ce cas ne sont pas celles d'un même étudiant ;
- un étudiant absent garde son nom dans l'export, même si son identifiant est vide ou en double ; AMC écrit une ligne vide ;
- si des copies ont été associées à la main avec une autre colonne de la liste, l'association est refusée ; `AMC-association-auto` efface ces choix ;
- les noms sont triés de la même façon sur tous les systèmes, comme AMC le fait sous Linux en français : les accents, les espaces et la ponctuation ne servent qu'à départager.

### Tableur ODS

Le fichier contient les mêmes feuilles que celui d'AMC : notes, statistiques des questions, légende. Les totaux, les notes et les moyennes sont des formules. Comparaison cellule par cellule (style, texte, nombre, formule) avec AMC sur 1 692 projets tirés au hasard : questions indicatives, groupes, arrondis, note plancher, statistiques, filtre. 1 682 fichiers sont identiques, aux différences voulues près. Dans neuf autres, le total tiré au hasard ne correspondait pas aux scores : AMCv2 garde ce total. Dans le dernier, l'identifiant `0` compte comme vide pour AMC. Les projets où des étudiants absents ont un identifiant en double ou manquant n'ont pas été comparés.

LibreOffice recalcule les 1 564 formules de 55 de ces fichiers et trouve les résultats écrits par AMCv2.

Différences voulues avec AMC :

- le dernier étudiant n'est jamais oublié ; AMC l'omet quand le projet a une note nulle et une ligne de filtre ;
- sans arrondi, la note est une formule valide ; LibreOffice affiche `Err:509` pour celle d'AMC ;
- la note affichée est toujours celle du projet : si la formule en donne une autre, le nombre la remplace. C'est le cas des notes négatives arrondies vers le bas ou vers le haut, que `AMC-note` et son tableur n'arrondissent pas de la même façon ;
- les formules sans cellule (`SUM()`) et les divisions par zéro sont remplacées par des cellules vides ou par le nombre ;
- les résultats des formules sont dans le fichier : pandas et les aperçus les lisent sans LibreOffice ;
- un score de -0,5 sur fond coloré s'affiche -0,5 et non -1 ;
- les titres `note`, `total` et `max` sont traduits, et ceux des questions indicatives ont leur couleur dans les statistiques ;
- les colonnes de total des groupes de questions indicatives, toujours vides, sont retirées, comme les tableaux de statistiques vides des groupes ;
- au-delà de 702 colonnes, les formules désignent les bonnes cellules.

### Thèmes

Le fichier `topics.yml` du projet, et ceux qu'il inclut, regroupent des questions par thème. Les résultats sont ajoutés à la fin du CSV, dans le tableur (valeurs, niveaux et couleurs, avec leurs formules) et dans l'en-tête des copies annotées. Toutes les options d'AMC sont reprises. `topic_problems` donne les erreurs du fichier : un thème incompréhensible est laissé de côté, les autres sont gardés. Les sous-thèmes doivent être écrits avant le thème qui les réunit, comme pour AMC ; sinon ils sont ignorés et signalés.

Comparaison avec AMC sur 13 projets de sa suite de tests, avec des scores et des thèmes tirés au hasard :

- CSV : 260 tirages, environ 7 000 cellules de thèmes, identiques aux différences voulues près ;
- tableur : sur les mêmes tirages, LibreOffice recalcule toutes les formules et retrouve les valeurs du CSV (environ 3 000 cellules de thèmes) ;
- copies annotées : 86 tirages, mêmes textes et mêmes couleurs, aux différences voulues près. Excel n'a pas été essayé.

Différences voulues avec AMC :

- le tableur, le CSV et la copie donnent la même valeur arrondie et le même niveau. Dans le tableur d'AMC, 74,6 % s'affiche 75 % mais n'atteint pas un niveau qui commence à 75. Quand le tableur arrondirait autrement (12,5 % donne 12 pour AMC et 13 pour lui), le nombre remplace la formule ;
- un thème sans question notée n'a pas de résultat ; avec `minscore`, `minratio` ou `maxratio`, AMC écrit `Inf`, `NaN` ou 0 ;
- `maxscore` et `maxratio` peuvent être négatifs, comme dans le tableur d'AMC ; son CSV et ses copies donnent alors 0 ;
- dans un thème fait d'autres thèmes, le maximum suit l'échelle de chacun : 20 pour `ratio:20`, et 1 pour AMC. Un thème remplacé par un texte sur la copie compte quand même, comme dans le CSV d'AMC ;
- si plusieurs copies partagent le même sujet, leurs questions indicatives sont reconnues ; AMC les compte dans les thèmes et dans le total du tableur ;
- les nombres du CSV suivent le séparateur décimal choisi ;
- un thème sans nom porte son identifiant, un code `N` ou `Y` reste une lettre (AMC lit non et oui), et les configurations peuvent s'utiliser entre elles dans n'importe quel ordre ;
- un thème qui ne contient que les chiffres d'un code n'est pas exporté ; sa colonne est vide chez AMC ;
- un thème dont les configurations (`conf`) apportent plus de 10 000 valeurs (100 000 pour tout le fichier), ou s'appellent sur plus de 100 niveaux, est laissé de côté ;
- les expressions qui commencent par `^` ne peuvent pas regarder en avant ou en arrière (`(?=`, `(?<=`) : le thème est alors laissé de côté.

### Liste en PDF

La liste des noms et des notes reprend la mise en page d'AMC : colonnes, taille du papier, titre, sens de lecture. Comparaison sur 200 projets tirés au hasard (19 361 étudiants, 310 pages) : mêmes pages, mêmes lignes à 0,6 point près en hauteur, mêmes textes quand aucun nom n'est coupé, sauf un nom juste à la limite dont AMC retire une lettre. Les noms longs sont un peu moins larges, parce que Pango arrondit la largeur des lettres : l'écart atteint 11 points.

Différences voulues avec AMC : un nom trop long finit par « … » au lieu d'être coupé sans le dire, un titre trop long continue à la ligne, une note sans arrondi est écrite plus petit pour tenir dans sa cellule, et un nombre de colonnes trop grand pour le papier est refusé.

### Copies annotées

```sh
amcv2 annotate PROJET                          # toutes les copies notées, dans `cr/corrections/pdf`
amcv2 annotate PROJET --sheet 12 --sheet 15:2  # certaines copies
amcv2 annotate PROJET --existing update        # seulement celles dont le PDF n'est plus à jour
```

Chaque PDF contient les scans, avec les cases entourées ou barrées, les scores des questions et la note. Les pages sans scan viennent du sujet. Les réglages sont ceux du projet : symboles, couleurs, police, place des scores, textes, noms des fichiers, corrigé individuel, fichier unique. Aucun programme externe n'est utilisé ; le texte est écrit avec les polices du système, sans retouche des pages du sujet.

Comparaison avec AMC sur 13 projets de sa suite de tests, avec des réglages tirés au hasard : noms des fichiers, base `report`, nombre de pages, mots et positions, pixels colorés à 60 points par pouce.

Sur 290 tirages (957 fichiers, 1 382 pages), dont 130 avec le corrigé individuel, une zone réservée à la note ou un seuil haut quand le projet le permet :

- les noms des fichiers, la base et le nombre de pages sont toujours identiques ;
- les textes sont à moins de 2 points de ceux d'AMC. Seule la coupure des lignes de l'en-tête peut différer d'un mot, quand il touche le bord. Sur les pages du sujet, `pdftotext` ne relit pas toujours les PDF d'AMC : seuls les pixels y sont comparés ;
- les symboles et les couleurs concordent, à la coupure des lignes et à quelques pixels près. Le fond blanc de la note est un peu plus petit et cache moins le scan ;
- les traits du sujet sont ceux du PDF d'origine ; ils paraissent un peu plus fins que chez AMC, qui les redessine.

AMC a été corrigé pour cette comparaison sur les deux premiers points ci-dessous.

Différences voulues avec AMC :

- l'en-tête a toujours la taille demandée ; celle d'AMC dépend par erreur de l'échelle du scan ;
- un champ inconnu de la liste des étudiants (`%(ID)`, `(ID)`) est retiré du texte ou du nom du fichier ; AMC l'écrit tel quel ;
- les seuils des cases cochées sont ceux du calcul des notes, même si le réglage du projet a changé depuis ;
- si les associations de deux copies sont échangées, leurs noms de fichiers le sont aussi ; AMC ajoute `_0001`. Quand plusieurs copies veulent le même nom, celles qui ont déjà un numéro le gardent et les autres sont numérotées dans l'ordre des copies. Une copie n'est jamais enregistrée avec le fichier d'une autre, même si l'écriture est interrompue. Les noms qui ne diffèrent que par la casse, ou interdits sous Windows, sont évités ;
- `--existing keep` ne garde que les fichiers enregistrés pour la même copie. Si un autre fichier porte déjà ce nom, il n'est pas touché et la copie reçoit un nom en `_0001` ; AMC garde tout fichier qui porte le bon nom ;
- les anciens fichiers qui ne servent plus sont signalés, pas supprimés ;
- un scan illisible, une page absente, une formule non reconnue ou un fichier impossible à écrire est signalé et n'arrête pas les autres copies ;
- `--existing update` tient compte des changements des réglages, des thèmes et de la liste des étudiants. Un fichier inchangé garde son état d'envoi par courriel. AMCv2 garde une empreinte (SHA-256) des fichiers de thèmes de chaque copie dans `data/amcv2-annotated.sqlite`, qu'AMC ignore : un fichier de thèmes supprimé est donc remarqué. Si cette base est abîmée, toutes les copies sont à refaire et elle est recréée. Pour les copies annotées par AMC, seule la date des fichiers encore présents est connue.

Le corrigé individuel doit déjà exister (`amcv2 prepare --individual-solution`) ; sinon, son absence est signalée.

### Copies anonymes et scores externes

```sh
amcv2 anonymize PROJET                                # copies sans nom, dans `anonymous`
amcv2 anonymize PROJET --model lddn --header "Copie %(aID)" --first-page
amcv2 external PROJET anonymous/external.csv          # lit les scores saisis, puis calcule les notes
amcv2 external PROJET scores.csv --replace            # remplace les scores déjà lus
amcv2 external PROJET --delete                        # oublie tous les scores externes
```

Pour faire noter des questions sans cases par une autre personne : chaque copie scannée reçoit un identifiant au hasard, écrit en haut des pages et dans le nom du fichier. La zone du nom (`\namefield`, ou `\AMCzone[id]`) est remplacée par un rectangle blanc barré dans l'image elle-même : ce qu'elle cachait n'est pas dans le PDF. `external.csv` a une ligne par copie et une colonne par question sans case. Les notes ne sont pas nécessaires avant, et les identifiants ne changent plus.

Seules les zones prévues par le sujet sont cachées. Un nom écrit ailleurs, ou un numéro d'étudiant coché dans des cases hors de ces zones, reste visible, comme avec AMC.

Comparaison avec AMC sur les 13 mêmes projets, réglages tirés au hasard (46 tirages, une question sans case ajoutée) : mêmes copies, pages, textes, zones cachées, fichiers `external.csv` et scores lus.

Différences voulues avec AMC :

- une copie dont le sujet n'a pas de zone à cacher est signalée. Une copie dont un scan n'est pas repéré n'est pas écrite, car le nom pourrait rester visible (AMC l'écrit) ; `--unlocated` l'écrit quand même. Son ancien PDF, s'il existe, n'est pas supprimé mais signalé (`unsafe_file`). Une page sans scan d'un sujet imprimé au nom de l'étudiant est laissée de côté ;
- le nom du fichier n'a pas le suffixe `-v2` des étudiants qui ont plusieurs copies, qui donne un indice ;
- les thèmes, qui dépendent des scores, ne sont pas écrits en haut des copies ;
- une copie n'est refaite que si ses pages ont été lues à nouveau ou si le sujet a été préparé à nouveau : un PDF annoté par le correcteur n'est pas remplacé à chaque calcul des notes. S'il a été modifié depuis son écriture, il n'est jamais remplacé, mais signalé (`modified_file`) : son empreinte SHA-256 est gardée dans `data/amcv2-anonymous.sqlite`, qu'AMC ignore. Un fichier déjà présent dont on ne sait rien est aussi gardé et signalé. `--existing replace` refait toutes les copies, par exemple après un changement d'en-tête ;
- `external.csv` n'est jamais remplacé s'il contient un score : un autre fichier, `external-2.csv`, est écrit ;
- un score négatif garde son signe (AMC l'enlève), et une valeur qui n'est pas un nombre, comme `12/20`, est signalée (AMC lit 1220). Si une copie est deux fois dans le fichier, le premier score est gardé et l'autre est signalé. La casse des identifiants est ignorée. Les fichiers enregistrés par un tableur sont lus : points-virgules, virgules décimales, Windows-1252.

### Envoi par courriel

```sh
amcv2 mail PROJET                                    # aperçu : expéditeur, copies, serveur, destinataires, textes
amcv2 mail PROJET --send --from "Zoé <zoe@example.org>" --smtp smtp.example.org --user zoe
```

Sans `--send`, rien n'est envoyé. L'objet, le texte, les fichiers joints et la colonne des adresses sont ceux du projet, sinon ceux d'AMC par défaut. L'envoi passe par un serveur SMTP (STARTTLS par défaut, TLS ou sans chiffrement) ou par le programme `sendmail`. Le mot de passe est lu dans la variable `AMCV2_SMTP_PASSWORD` ou dans un fichier. L'état de chaque envoi est écrit dans la base du projet, où AMC le lit aussi.

Dans l'application, l'onglet « Courriel » a trois étapes : configuration, vérification, envoi (délai entre deux courriels, mot de passe, essai). Il montre d'abord les courriels ; seuls ceux qui ont été montrés sont envoyés, après une confirmation, et l'envoi peut être arrêté. Un essai peut être abandonné sans attendre la réponse du serveur ; s'il l'est trop tard, l'expéditeur le reçoit quand même. Le nom du serveur est cherché pendant 10 secondes au plus, et un serveur introuvable (réseau ou VPN coupé) est distingué des autres erreurs. Un essai part vers l'expéditeur seulement et ne change pas le projet. Le compte et le message restent dans l'application, pas dans `options.xml` : changer ce fichier rendrait les copies annotées périmées. Le mot de passe n'est jamais enregistré ; celui d'AMC ne sert que pour le serveur des préférences d'AMC.

Comparaison avec `AMC-mailing` sur 200 projets tirés au hasard et un serveur local (386 courriels reçus, 75 refusés) : mêmes destinataires, en-têtes, textes, fichiers joints et états dans la base.

Différences voulues avec AMC :

- une copie déjà envoyée est laissée de côté, sauf avec `--again` ; AMC la renvoie si elle reste sélectionnée ;
- une copie annotée avant le dernier changement des notes, des associations, de la liste, des thèmes ou des options n'est pas envoyée, sauf avec `--outdated` : elle peut porter le nom d'un autre étudiant. AMC ne note pas la date des associations faites à la main ; AMCv2 regarde donc aussi celle du fichier `association.sqlite`. Après une copie du projet, qui change ces dates, il peut falloir annoter à nouveau. Les dates sont en secondes : `annotate` attend si besoin la seconde qui suit le dernier changement ;
- les copies sans adresse, sans étudiant ou sans fichier sont signalées ; AMC les passe sans le dire ;
- le serveur et le mot de passe sont vérifiés avant le premier courriel, et l'envoi s'arrête si le serveur ne répond plus ou si les copies sont annotées à nouveau entre-temps ;
- un fichier joint absent arrête la commande avant l'envoi ; `AMC-mailing` l'ignore ;
- les copies d'un étudiant qui en a plusieurs ne sont pas envoyées, sauf si le projet le permet : l'une peut être celle de quelqu'un d'autre. AMC les envoie toutes. Pour la même raison, `associate` compte ensemble les codes `5` et `05`, qui désignent le même étudiant ;
- le mot de passe n'est jamais envoyé sans chiffrement, sauf à un serveur du même ordinateur ;
- le nom d'une copie dans la base ne peut pas désigner un fichier d'un autre dossier. Les fichiers joints du projet, eux, peuvent venir de n'importe où : les vérifier dans l'aperçu d'un projet reçu de quelqu'un.

L'expéditeur, le serveur et les adresses en copie viennent des préférences d'AMC, sauf s'ils sont donnés dans la commande. L'aperçu les montre tous, sans le mot de passe : les vérifier avant `--send`. Sans port dans les préférences, celui de la sécurité choisie est utilisé (465 pour TLS, 587 pour STARTTLS) ; AMC prend toujours 25. Pour l'envoi des sujets, voir la partie suivante.

### Impression du sujet

```sh
amcv2 print PROJET --folder sujets                    # un fichier PDF par copie
amcv2 print PROJET --printer --sheet 1-30             # imprimante du système, recto verso
amcv2 print PROJET --command "lpr %f"                 # autre programme
amcv2 printers                                        # imprimantes et options
amcv2 mail PROJET --subjects                          # envoi des sujets nominatifs, après --folder
```

Les pages de chaque copie sont extraites du sujet par AMCv2 (bibliothèque `lopdf`), sans `qpdf`, `pdftk` ni `gs`. Les formulaires PDF, les calques et la demande de ne pas changer l'échelle sont conservés. `--answer-sheet first` imprime la feuille de réponses en premier et `--answer-sheet separate` à part. Les fichiers sont enregistrés dans le projet, où AMC les retrouve. Sous Linux et macOS, l'imprimante passe par les commandes de CUPS (`lp`). Windows n'a pas de commande pour imprimer un PDF : AMCv2 dessine les pages (400 points par pouce) et les envoie avec PowerShell et `System.Drawing.Printing`, à leur taille réelle. Seule l'option `sides` y est connue, avec `output-file` pour une imprimante qui crée des fichiers ; un projet reçu ne peut pas choisir ce fichier. Une page plus grande que le papier est refusée. L'intégration continue imprime trois pages, dont une en paysage, avec « Microsoft Print to PDF » et vérifie leur position. Aucune vraie imprimante n'a été essayée.

Dans l'application, l'impression est dans l'onglet « Sujet » : copies, recto verso, feuille de réponses, imprimante ou fichiers PDF. Elle demande une confirmation et peut être arrêtée entre deux copies, sans arrêter celle d'un autre projet. Les autres options d'imprimante d'AMC sont reprises si l'imprimante est la même.

Comparaison avec `AMC-imprime`, avec `qpdf` puis `pdftk`, sur 5 sujets (simple, nominatif, formulaire PDF, feuille séparée à la fin puis au milieu) et les 3 ordres : pages identiques au pixel près à 60 points par pouce, même texte, mêmes noms et mêmes enregistrements, aux différences voulues près. Les courriels des sujets nominatifs sont aussi les mêmes, hors octets du PDF.

Différences voulues avec AMC :

- l'impression s'arrête à la première erreur et le dit ; AMC continue ;
- une copie demandée qui n'existe pas est une erreur ;
- avec des noms choisis par le sujet, deux copies n'ont jamais le même fichier, et les parties d'une copie imprimée séparément non plus : AMC écrase la première ;
- un fichier du dossier que ce projet n'a pas enregistré n'est pas écrasé, sauf avec `--replace` : ce peut être le sujet d'un autre examen. AMCv2 garde une empreinte (SHA-256) de ce qu'il imprime dans `data/amcv2-printed.sqlite`, qu'AMC ignore. La même impression peut donc être relancée, sauf si AMC a réécrit un de ces fichiers entre-temps ;
- un sujet dont le contenu a changé depuis l'impression n'est pas envoyé. Pour un fichier imprimé par AMC, seule la date est connue, à la seconde ;
- une partie de copie n'est pas enregistrée, pour ne pas l'envoyer à l'étudiant à la place du sujet entier ;
- le mot de passe du projet ne sert que pour les fichiers : une imprimante ne pourrait pas les ouvrir. Le chiffrement est toujours AES-256 ;
- dans le courriel d'un sujet, `%(nom)` vient de l'étudiant pour qui le sujet a été fait ; AMC ne le connaît pas avant l'association des copies ;
- l'adresse est cherchée dans la liste actuelle, avec l'identifiant écrit dans le sujet : une adresse corrigée après l'impression est donc utilisée, mais un identifiant ne doit pas changer d'étudiant ;
- seul un fichier PDF peut être envoyé. Son chemin peut être n'importe où : le vérifier dans l'aperçu d'un projet reçu de quelqu'un.

## 8. Application

`app/src-tauri` relie la fenêtre au noyau, sans logique métier : chaque appel rouvre le projet, qu'AMC ou la ligne de commande ont pu changer. `app/src` contient les écrans, en TypeScript et Svelte.

```sh
cd app
npm install
npm run tauri dev      # application, rechargée à chaque changement
npm run tauri build    # installateurs du système utilisé
npm run check && npm test
```

Sous Linux, il faut aussi `libwebkit2gtk-4.1-dev` et `librsvg2-dev`. Avant `cargo test --workspace`, les pages doivent avoir été compilées une fois (`npm run build`).

Première version : ouvrir un projet, le mettre à niveau, créer ses documents, importer des scans, voir les pages lues, manquantes ou douteuses, corriger les cases sur le scan, calculer et lire les notes, associer les copies aux étudiants, annoter les copies, exporter les notes. Une page est à vérifier au-delà des seuils choisis dans AMC (`seuil_sens`, `seuil_eqm`).

Les notes affichées sont comparées à celles qu'un nouveau calcul donnerait, sans l'enregistrer : un avertissement signale celles qui ne sont plus à jour. Si le barème n'a jamais été lu, `mark` refuse de noter, et l'application le lit d'abord dans la source, avec LaTeX.

La liste des étudiants, la colonne qui les identifie et le code des copies sont enregistrés dans `options.xml`, comme le fait AMC, sans toucher aux autres options. Si AMC a le projet ouvert au même moment, il peut ensuite réécrire ses propres valeurs. L'application refuse de changer de colonne tant que des copies sont associées à la main. Les exports et l'annotation suivent les options du projet.

La fenêtre « Réglages » change ces options, et une roue à côté du nom de chaque étape ouvre les siennes : seuils, notes, examen, lecture des scans, copies annotées et exports. Le nombre de copies et l'arrondi des notes sont directement dans leurs pages, et seulement là. La fenêtre montre les valeurs utilisées, préférences d'AMC comprises, et n'enregistre dans `options.xml` que celles qui changent. Une valeur que le noyau refuserait n'est pas enregistrée. Si les cases du sujet contiennent des lettres et que le seuil est inférieur à 0,4, l'application conseille 0,5, comme AMC. Les préférences générales d'AMC (`~/.AMC.d`) sont lues, jamais modifiées. AMC n'a que là 26 de ces options (lecture des scans, symboles, police et couleurs, image des scans, séparateur décimal) : quand il ouvre un projet, il les efface d'`options.xml`. La fenêtre les marque d'un astérisque.

Pour un sujet avec une feuille de réponses séparée, AMC écrit `annote_position=cases`, une valeur qu'il ne reconnaît pas ensuite : les points des questions n'apparaissent pas sur les copies annotées. AMCv2 les met dans la marge, et enregistre `marges`.

L'application demande avant de lancer d'autres programmes que LaTeX, avant d'effacer des scans déjà lus et, au premier import, si des copies ont été photocopiées. Les chemins des documents viennent du projet : seuls des fichiers `.pdf`, `.tex`, `.txt`, `.csv` et `.ods` sont ouverts avec le programme habituel du système, d'après l'extension du vrai fichier, une fois les liens suivis.

Une étape est verrouillée tant que ce dont elle a besoin manque (documents, scans, notes, étudiants, copies annotées), et l'application dit quoi. Une étape qui a déjà des données est ouverte, même dans un projet fait par AMC : seules les bases sont regardées (`app/src/lib/steps.ts`).

Un guide présente chaque écran la première fois qu'il est ouvert, une bulle par élément (`app/src/lib/guide.ts`). Il ne bloque pas la page, se passe, s'arrête ou se relance avec le bouton « Guide », et saute ce que le projet n'a pas encore. Ce qui a été vu est gardé dans l'application, pas dans le projet.

Une page lue peut être déclarée vérifiée, corrigée ou non. AMC n'a pas cette notion : elle est gardée dans `data/amcv2-verified.sqlite`, qu'il ignore, avec la date du scan et les seuils. Un nouveau scan ou d'autres seuils peuvent cocher d'autres cases : la page est alors à vérifier de nouveau.

Un clic sur une case ne change qu'elle : les autres gardent leur état dans la base, même si l'écran est en retard. Un seul travail long (documents, import, notes, association, annotation, exports) tourne à la fois sur un projet, et il continue si l'on change d'onglet.

Pour chaque page lue, l'application montre comme AMC la proximité des cases avec un seuil et l'écart des repères de coin, et peut mettre les pages les moins sûres en premier.

Un journal de débogage est tenu par défaut dans les versions 0.x (d'après `version.txt`), et se désactive ou s'active dans l'accueil ou dans les réglages ; ce choix est gardé. Il note chaque commande de l'application, ses valeurs, son résultat et ses erreurs dans `journal.jsonl`, dans le dossier des journaux de l'utilisateur. Il contient des noms d'étudiants et de fichiers, jamais de mot de passe, et n'est envoyé nulle part. Au-delà de 20 Mo, le fichier précédent est remplacé.

Le bouton « Envoyer un retour » prépare une issue GitHub et l'ouvre dans le navigateur, ou copie le même texte ; l'application n'envoie rien et n'a besoin d'aucun compte. Comme les issues sont publiques, le rapport joint n'est pas tiré du journal : il ne contient que ce que le programme écrit lui-même (version, système, noms des commandes et des onglets, durées, types des erreurs sans leurs messages). L'utilisateur le voit et peut le modifier.

La fenêtre n'a accès ni au réseau ni aux fichiers : elle passe par les commandes de `commands.rs` et par le sélecteur de dossier du système.

L'application cherche une nouvelle version une fois par jour, sauf si l'utilisateur le refuse dans l'accueil, et jamais à la toute première ouverture. `updates.rs` lit `latest.json` dans la dernière version de GitHub ; il n'envoie que son propre nom et sa version de module (`User-Agent`). Rien n'est téléchargé sans accord, et l'installation est un second accord, impossible pendant un travail sur un projet. Seuls l'application macOS, l'installateur Windows et l'AppImage se remplacent eux-mêmes ; un `.deb` ou un `.rpm` appartient au gestionnaire de paquets, et l'application mène alors à la page de la version. Le fichier reçu doit être signé avec la clé du projet, pour ce numéro de version précis.

## 9. Traductions

- Application : fichiers Fluent, un dossier par langue. L'anglais est la langue de repli.
- Les traductions d'AMC (dix fichiers `.po`) pourront être réutilisées après la V1.
- Un test signale les clés manquantes en français ou en anglais.

## 10. Site

Le dossier `site/` contient une page en français et la même en anglais (`site/en/`), en HTML et CSS. `.github/workflows/site.yml` les publie sur GitHub Pages quand ces fichiers changent sur `main`, et après chaque version, une fois ses installateurs ajoutés.

Les boutons de téléchargement mènent directement aux fichiers de la version. `tools/site.py` met leurs adresses, leurs tailles et le numéro de version dans une copie des pages, à partir de la dernière version qui a tous ses fichiers : pendant la fabrication des installateurs, le site garde donc les liens de la précédente. S'il n'y en a aucune, ou si l'API de GitHub ne répond pas, rien n'est publié et le site en ligne reste tel quel. Dans le navigateur, `download.js` met en avant le fichier du système utilisé. Sans JavaScript, sur un téléphone ou sur un système inconnu, tous sont au même niveau.

```sh
python3 tools/site.py /tmp/site   # le site tel qu'il sera publié
```

Un générateur comme Astro Starlight pourra être ajouté quand il y aura un mode d'emploi de plusieurs pages.

## 11. Maintenance et versions

- **Dependabot** suit GitHub Actions, Cargo et npm.
- **release-please** prépare une pull request de version à partir des commits, avec une version unique pour tous les composants.
- **MiKTeX** : `miktex.yml` l'installe sur une machine Windows et y fabrique cinq sujets d'exemple, deux fois chacun, et vérifie qu'ils ont autant de cases et de pages qu'avec TeX Live. Les limites données à un document non approuvé (`openout_any`, `shell_escape`) sont des réglages de TeX Live : avec MiKTeX, ce sont les siens qui s'appliquent, et `\write18` y est restreint par défaut. Le premier essai a échoué, un paquet LaTeX n'ayant pas été installé automatiquement ; les deux suivants ont réussi, et la cause n'est pas connue.
- **Installateurs** : quand release-please crée une version, `installers.yml` fabrique un `.dmg` pour les deux sortes de Mac, un `.deb`, un `.rpm` et un `.AppImage` pour Linux, et un `.exe` pour Windows. Le `.dmg`, le `.deb` et le `.exe` sont installés et l'application doit rester ouverte 20 secondes avant l'envoi des fichiers, avec leurs empreintes SHA-256, dans la version. Leurs noms n'ont pas de numéro de version (`AMCv2-macos-universal.dmg`, `AMCv2-windows-x64-setup.exe`, `AMCv2-linux-x86_64.AppImage`, `.deb` et `.rpm`), pour que `releases/latest/download/<nom>` donne toujours la dernière. Ce workflow peut aussi être lancé à la main, sans rien publier. LaTeX n'est pas dans les paquets : il faut l'installer à part (le `.deb` et le `.rpm` le recommandent). Sur macOS, les programmes sont aussi cherchés dans `/Library/TeX/texbin`, `/opt/homebrew/bin` et `/usr/local/bin`, car une application ouverte par le Finder ne reçoit pas le `PATH` du terminal. La signature pour macOS et Windows reste à décider : sans elle, ces systèmes affichent un avertissement à la première ouverture.
- **Mises à jour** : après les installateurs, le même workflow signe l'archive macOS, l'installateur Windows et l'AppImage avec les secrets `TAURI_SIGNING_PRIVATE_KEY` et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, puis `tools/updates.py` écrit `latest.json`. La signature se fait à part, sans compiler, pour que la clé ne soit pas à la portée des programmes de la compilation. `tools/check_signatures.sh` vérifie avant cela les signatures avec la clé publique, `plugins.updater.pubkey` dans `tauri.conf.json`. Sans signature, l'application signale les nouvelles versions sans les installer. `signing.yml` essaie les secrets et la clé publique ensemble sur de petits fichiers, sans rien publier. Une clé privée perdue empêche les applications déjà installées de se mettre à jour : en garder une copie hors de GitHub. Pour en créer une : `npx tauri signer generate -w <fichier>`.

## 12. Suite : étape 2

Ordre proposé, chaque point étant comparé à AMC :

1. `amc-project` : ouvrir les projets des tests `upgrade` et `mult-copies-upgrade`.
2. `amc-scoring` : tests `scoring`, `scoringenv`, puis notes complètes.
3. `amc-omr` : tous les scans des tests, avec mesures de vitesse, puis l'import des PDF et des formulaires. Fait.
4. `amc-latex` et `amc-txt`. Fait.
5. `amc-association`. Fait.
6. `amc-report` : exports CSV, ODS et PDF, copies annotées et leur envoi par courriel faits ; impression du sujet, envoi des sujets nominatifs et thèmes faits.
