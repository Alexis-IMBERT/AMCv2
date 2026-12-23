# En français, « one » vaut aussi pour 0 : écrire le nombre, pas « 1 ».

open-project = Ouvrir un projet
open-hint = Choisissez le dossier d'un projet AMC existant. L'ouvrir ne le modifie pas.
recent-projects = Projets récents
close-project = Fermer
language = Langue
forget = Retirer de la liste
loading = Chargement…
busy = Un travail est déjà en cours sur ce projet : attendez la fin.
retry = Réessayer

tab-overview = Vue d'ensemble
tab-subject = Sujet
tab-pages = Pages lues
tab-marks = Notes

outdated = Ce projet vient d'une ancienne version d'AMC. Il doit d'abord être mis à niveau. Une sauvegarde est faite avant. Les anciennes versions d'AMC pourraient ensuite ne plus l'ouvrir.
upgrade = Mettre à niveau le projet
sheets = Copies du sujet
questions = Questions
pages-read = Pages lues
scans-unrecognized = Scans non reconnus
marks-computed = Notes calculées
students-associated = Copies avec un étudiant

filter-all = Toutes
filter-check = À vérifier
filter-corrected = Corrigées
filter-missing = Manquantes
import-scans = Importer des scans
import-hint = Images, fichiers PDF ou formulaires PDF remplis. Ils sont copiés : les fichiers ne changent pas.
importing = Lecture des scans…
import-result = { $read ->
    [one] { $read } page lue
   *[other] { $read } pages lues
}, dont { $replaced } en remplacement ; { $unrecognized ->
    [one] { $unrecognized } non reconnue
   *[other] { $unrecognized } non reconnues
}.
photocopies-question = Des copies ont-elles été photocopiées, si bien que plusieurs étudiants ont le même numéro de copie ?
photocopies-no = Non, chaque copie est différente
photocopies-yes = Oui, certaines ont été photocopiées
cancel = Annuler

source = Fichier source
open-source = Ouvrir la source
sheets-count = { $count ->
    [0] Le nombre de copies est écrit dans la source.
    [one] { $count } copie
   *[other] { $count } copies
}
documents = Documents
document-subject = Sujet
document-solution = Corrigé
document-individual_solution = Corrigé de chaque copie
document-catalog = Catalogue des questions
document-missing = pas encore créé
open = Ouvrir
prepare = Créer les documents
preparing = LaTeX travaille…
strategy-error = Les documents sont créés, mais leur barème n'a pas pu être lu : { $error }
prepared = Les documents sont prêts.
log = Messages de LaTeX
commands-question = Cette source doit lancer d'autres programmes sur votre ordinateur. N'acceptez que si vous faites confiance à la personne qui l'a écrite.
commands-yes = Lancer ces programmes
captured-question = Des scans ont déjà été lus pour ce sujet. Un nouveau sujet les efface, avec les notes. Une sauvegarde des bases est faite avant.
captured-yes = Effacer les scans et les notes

no-page = Aucune page ici.
no-scan = Aucun scan n'a encore été lu.
sheet = Copie { $sheet }
page = page { $page }
state-corrected = corrigée
state-doubtful = à vérifier
state-missing = manquante
unrecognized-title = { $count ->
    [one] { $count } scan non reconnu
   *[other] { $count } scans non reconnus
}
choose-page = Choisissez une page dans la liste.
correct-hint = Cliquez sur une case pour la cocher ou la vider. Le changement est enregistré aussitôt.
undo = Revenir au scan
undo-missing = Effacer cette page
not-scanned = Cette page n'a pas été scannée : le sujet est affiché. Vous pouvez quand même la remplir.
image-error = L'image ne peut pas être affichée : { $error }
box-label = { $question }, réponse { $answer }
previous = Page précédente
next = Page suivante

compute-marks = Calculer les notes
read-strategy = Relire le barème de la source
read-strategy-hint = Relire le barème lance LaTeX, puis calcule les notes. C'est utile si vous avez changé le barème après l'examen.
computing = Calcul en cours…
marks-stale = Des cases, des copies ou des réglages ont changé depuis ces notes : recalculez-les.
marks-unchecked = Impossible de savoir si ces notes sont à jour : { $error }
no-mark = Aucune note n'a encore été calculée.
names-error = La liste des étudiants ne peut pas être lue : { $error }
student = Étudiant
sheet-number = Copie
score = Points
mark = Note
average = Moyenne de { $count ->
    [one] { $count } copie
   *[other] { $count } copies
} : { $average }
