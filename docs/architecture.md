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
  Y[Typst, après la V1] -.-> F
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
| `amc-omr` | import des scans, repérage, mesure des cases | `AMC-getimages`, `AMC-analyse`, `AMC-detect` |
| `amc-scoring` | barèmes, formules, thèmes, association | `Scoring`, `ScoringEnv`, `Topics` |
| `amc-report` | annotation, ODS, CSV, courriel, impression | `Annotate`, `Export`, `AMC-mailing`, `AMC-imprime` |
| `amc-cli`, `app` | ligne de commande et application | `auto-multiple-choice`, `Gui` |

L'application et la ligne de commande n'ont aucune logique métier : tout passe par le noyau.

## 3. Format commun des langages

Aujourd'hui, LaTeX communique avec AMC par deux canaux : le fichier `.xy` (positions) et un fichier `.amc` de messages (questions, barèmes, variables). Un langage doit donc fournir :

- **les documents** : sujet, corrigé, corrigés individuels, catalogue ;
- **la géométrie** : pages, repères, cases d'identification, cases de réponse, zones ;
- **les questions** : identifiant, type, réponses, exactitude et barème, par copie ;
- **les métadonnées** : préassociation, codes, options de projet.

Chaque langage implémente un même trait Rust qui produit ces quatre éléments. Le reste du noyau ignore le langage d'origine. Le paquet LaTeX d'AMC est conservé tel quel en V1.

Pour Typst, un essai avec la version 0.15 a permis de lire la page et les coordonnées de trois cases par introspection. Le mélange, les barèmes et la feuille séparée restent à démontrer.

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

### Limites connues

- **Formules de barème.** AMC remplace les variables par leur valeur dans le texte, puis exécute le résultat comme du Perl. AMCv2 interprète un sous-ensemble sûr : nombres, chaînes, opérateurs arithmétiques, comparaisons, logique, ternaire, fonctions usuelles. Le remplacement textuel est reproduit : avec `X=-2`, `X**2` vaut `-4`, comme dans AMC. Il y a trois cas :
  - formule fausse pour Perl aussi (division par zéro, variable inconnue) : même note qu'AMC, plus un avertissement ;
  - formule hors du sous-ensemble (`N x 2`, listes, fonctions du système) : le calcul s'arrête avec une erreur et les notes précédentes sont conservées ;
  - sinon : même note qu'AMC.
- **Écart volontaire.** Dans AMC, une formule `X*2` ou `X*1` dont la variable `X` n'a pas de valeur devient `undef*2`, ce qui détruit une variable interne de Perl et fausse toutes les notes calculées ensuite. AMCv2 ne reproduit pas ce défaut.
- **Verdicts d'annotation.** Ils sont aussi évalués en Perl et suivront la même règle.
- **Extensions Perl.** Elles ne pourront pas être exécutées. C'est la principale exception à « tout projet AMC fonctionne ».
- **Projets antérieurs à SQLite.** Les tout premiers projets, au format XML, ne sont pas encore convertis.
- **LaTeX.** Il doit rester installé pour préparer un sujet, comme avec AMC. Il n'est pas nécessaire pour lire et noter des copies déjà préparées.

## 5. Lecture optique

La détection utilise peu d'opérations d'OpenCV : flou, seuillage, morphologie, contours, transformation affine. Proposition : les réécrire en Rust pour éviter de distribuer OpenCV sur trois systèmes, et garder OpenCV en solution de repli.

Critère d'acceptation, sur tous les scans des tests d'origine : mêmes pages identifiées, mêmes cases cochées, mêmes notes. Les écarts de comptage de pixels sont mesurés et rapportés.

## 6. Traductions

- Application : fichiers Fluent, un dossier par langue. L'anglais est la langue de repli.
- Les traductions d'AMC (dix fichiers `.po`) pourront être réutilisées après la V1.
- Un contrôle automatique signalera les clés manquantes en français ou en anglais.

## 7. Site

GitHub Pages est disponible, car le dépôt est public. Proposition **à valider** : un dossier `site/` avec Astro Starlight, qui gère nativement plusieurs langues, publié par GitHub Actions. Contenu initial, en français et en anglais : présentation, téléchargement, prise en main, passage depuis AMC. La mise en ligne attendra une première version utilisable.

## 8. Maintenance et versions

- **Dependabot** suit GitHub Actions et Cargo. npm sera ajouté avec l'application.
- **release-please** prépare une pull request de version à partir des commits, avec une version unique pour tous les composants.
- **Installateurs** : une compilation par système à chaque version. La signature pour macOS et Windows reste à décider ; sans elle, ces systèmes affichent un avertissement.

## 9. Suite : étape 2

Ordre proposé, chaque point étant comparé à AMC :

1. `amc-project` : ouvrir les projets des tests `upgrade` et `mult-copies-upgrade`.
2. `amc-scoring` : tests `scoring`, `scoringenv`, puis notes complètes.
3. `amc-omr` : tous les scans des tests, avec mesures de vitesse.
4. `amc-latex` et `amc-txt`.
5. `amc-report`.
