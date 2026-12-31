# En français, « one » vaut aussi pour 0 : écrire le nombre, pas « 1 ».

open-project = Ouvrir un projet
open-hint = Choisissez le dossier d'un projet AMC existant. L'ouvrir ne le modifie pas.
new-project = Nouveau projet
project-name = Nom
project-folder = Dossier
choose-folder = Choisir le dossier
source-from = Source
from-example = Un exemple
from-file = Un de mes fichiers
example = Exemple
choose-source = Choisir le fichier
source-hint = Un fichier LaTeX (.tex), Typst (.typ) ou AMC-TXT (.txt), ou une archive ZIP si la source a besoin d'images ou d'autres fichiers. Il est copié dans le projet.
create-project = Créer le projet
cancel = Annuler
created-in = Le projet sera dans { $path }.
error-there = Ce dossier existe déjà et n'est pas vide : choisissez un autre nom.
error-name = Un projet ne peut pas avoir ce nom. Évitez / \ : * ? " < > |, un point au début ou à la fin, et les noms réservés de Windows, comme CON ou NUL.
error-large = Cette archive est trop grande : son contenu ne doit pas dépasser 1 Gio.
error-archive = Cette archive ZIP ne peut pas être lue. { $error }
error-several = Plusieurs fichiers peuvent être la source : n'en laissez qu'un seul au premier niveau de l'archive. { $error }
error-source = Cette archive n'a pas de source : le fichier .tex, .typ ou .txt doit être au premier niveau, pas dans un sous-dossier.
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
tab-students = Étudiants
tab-results = Résultats

outdated = Ce projet vient d'une ancienne version d'AMC. Il doit d'abord être mis à niveau. Une sauvegarde est faite avant. Les anciennes versions d'AMC pourraient ensuite ne plus l'ouvrir.
upgrade = Mettre à niveau le projet

filter-all = Toutes
filter-check = Douteuses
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
import-kept = { $count ->
    [one] { $count } page vient d'un sujet précédent : elle sera corrigée avec ce sujet.
   *[other] { $count } pages viennent d'un sujet précédent : elles seront corrigées avec ce sujet.
}
photocopies-question = Des copies ont-elles été photocopiées, si bien que plusieurs étudiants ont le même numéro de copie ?
photocopies-no = Non, chaque copie est différente
photocopies-yes = Oui, certaines ont été photocopiées
cancel = Annuler

source = Fichier source
open-source = Ouvrir la source
convert = Traduire en Typst
convert-hint = Avec Typst, LaTeX n'est plus nécessaire pour créer le sujet. La traduction est un nouveau fichier, l'original reste.
converting = Traduction en cours…
converted = Traduction écrite dans { $name }. Relisez le sujet qu'elle donne avant de l'imprimer.
note-lost = { $count ->
    [one] Un passage à réécrire, encadré en rouge dans le sujet
   *[other] { $count } passages à réécrire, encadrés en rouge dans le sujet
}
note-lost-hint = Typst n'a pas d'équivalent connu : écrivez ce passage vous-même dans la traduction.
note-file = { $count ->
    [one] Un fichier introuvable
   *[other] { $count } fichiers introuvables
}
note-file-hint = Placez-le dans le dossier du projet, puis refaites la traduction.
note-figure = { $count ->
    [one] Un passage que LaTeX a dessiné : c'est une image dans le sujet
   *[other] { $count } passages que LaTeX a dessinés : ce sont des images dans le sujet
}
note-figure-hint = Rien à faire si l'image vous convient. Pour la changer, modifiez l'original et refaites la traduction.
note-option = { $count ->
    [one] Un réglage ignoré
   *[other] { $count } réglages ignorés
}
note-option-hint = Ce réglage n'a pas d'équivalent. Vérifiez l'aspect du sujet à cet endroit.
note-copied = { $count ->
    [one] Un fichier recopié dans la traduction
   *[other] { $count } fichiers recopiés dans la traduction
}
note-copied-hint = Rien à faire, sauf si ce fichier change : la traduction ne le relit pas, il faudra la refaire.
note-random = { $count ->
    [one] Un nombre tiré au hasard autrement
   *[other] { $count } nombres tirés au hasard autrement
}
note-random-hint = Rien à faire : le calcul est le même, mais les copies n'ont pas les mêmes nombres qu'avec LaTeX.
note-changed = { $count ->
    [one] Un passage avec une autre police
   *[other] { $count } passages avec une autre police
}
note-changed-hint = Rien à faire si l'aspect vous convient : la police sans empattement n'est pas reprise.
note-preamble = { $count ->
    [one] Une commande du préambule non reprise
   *[other] { $count } commandes du préambule non reprises
}
note-preamble-hint = À vérifier seulement si l'aspect du sujet a changé.
note-line = ligne { $line } :
other-sources = Autres sources du projet
other-sources-hint = Changer de source ne touche ni au sujet déjà créé, ni à ses scans, ni à ses notes, tant que vous ne recréez pas les documents.
use-source = Utiliser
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
preparing = Création en cours…
strategy-error = Les documents sont créés, mais leur barème n'a pas pu être lu : { $error }
prepared = Les documents sont prêts.
missing-letters = { $count ->
        [one] Une lettre manque
       *[other] { $count } lettres manquent
    } dans le sujet, car sa police ne { $count ->
        [one] l'a
       *[other] les a
    } pas : { $letters }. Ne l'imprimez pas avant d'avoir changé la police ou le texte.
log = Messages de la compilation
commands-question = Cette source doit lancer d'autres programmes sur votre ordinateur. N'acceptez que si vous faites confiance à la personne qui l'a écrite.
commands-yes = Lancer ces programmes
previous-question = Il y a déjà un sujet. Si des étudiants l'ont reçu, gardez-le : leurs copies pourront encore être corrigées, et les nouvelles auront d'autres numéros.
previous-yes = Personne ne l'a reçu : le remplacer
keep-subject = Des étudiants l'ont reçu : le garder
captured-question = Des scans ont déjà été lus pour ce sujet. Vous pouvez le garder avec ses scans et ses notes, ou les effacer. Les bases sont sauvegardées avant d'être effacées.
captured-yes = Effacer les scans et les notes
same-subject =
    AMC a refait un sujet qui était déjà gardé, avec les mêmes numéros de copies, et les deux ont des données différentes. Rien n'a été changé. Ouvrez les deux sujets et comparez leurs pages : si le sujet actuel n'a rien d'utile, choisissez « Effacer les scans et les notes » ; sinon, déplacez ailleurs le dossier gardé.
    { $error }
kept-subjects = Sujets précédents
kept-subject = Sujet { $number } : copies { $first } à { $last }
subject-number = Sujet { $number }
kept-subject-hint = Ce sujet a été gardé pour corriger ses copies. Les nouveaux documents se créent depuis le projet.
back-to-project = Revenir au projet

no-page = Aucune page ici.
no-scan = Aucun scan n'a encore été lu.
sheet = Copie { $sheet }
page = page { $page }
state-corrected = corrigée
state-doubtful = douteuse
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
other-source-error =
    Les copies n'ont pas été créées avec la source actuelle, mais avec { $name }. Choisissez de nouveau cette source à l'étape « Sujet », ou recréez les documents.
missing-source-error =
    Les copies ont été créées avec { $name }, qui n'est plus dans le projet. Si la source actuelle est ce même sujet, renommé puis corrigé, vous pouvez relire son barème. Sinon, les notes seraient fausses : remettez { $name } dans le projet.
missing-source-yes = C'est le même sujet : relire le barème
read-strategy-hint = Relire le barème compile la source, puis calcule les notes. C'est utile si vous avez changé le barème après l'examen.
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

choose-list = Choisir la liste des étudiants
change-list = Changer de liste
list-hint = Un fichier CSV avec une ligne par étudiant. Sa première ligne donne le nom des colonnes.
read-list = Relire
key-column = Colonne qui identifie les étudiants
code = Code sur les copies
code-printed = Copies imprimées avec un nom
to-choose = À choisir
several-sheets = Un étudiant peut avoir plusieurs copies
conflict-key =
    { $count ->
        [one] L'étudiant de { $count } copie a été choisi à la main avec la colonne { $column }.
       *[other] Les étudiants de { $count } copies ont été choisis à la main avec la colonne { $column }.
    } Avec ce changement, ces choix ne peuvent plus servir.
conflict-students =
    { $count ->
        [one] La nouvelle liste ne donne pas le même étudiant pour { $count } identifiant choisi à la main.
       *[other] La nouvelle liste ne donne pas les mêmes étudiants pour { $count } identifiants choisis à la main.
    }
moved-student = { $identifier } : { $before } → { $after }
change-nothing = Ne rien changer
keep-choices = Changer et garder ces choix
erase-choices = Changer et effacer tous les choix faits à la main
associate = Associer automatiquement
no-code = Aucun code n'est connu. Si les étudiants écrivent un numéro sur la copie, calculez d'abord les notes. Vous pouvez aussi choisir chaque étudiant à la main.
associated = { $count ->
    [one] { $count } copie associée
   *[other] { $count } copies associées
}
problem-not-in-list = Copie { $sheet } : aucun étudiant de la liste n'a le code { $code }.
problem-several-students = Copie { $sheet } : { $students } étudiants de la liste ont le code { $code }.
problem-several-sheets = Le code { $code } est sur { $sheets } copies. Choisissez leurs étudiants à la main.
only-to-check = Seulement sans étudiant sûr ({ $count })
student-automatic = automatique
student-by-hand = choisi à la main
student-unknown = pas dans la liste
student-shared = étudiant déjà sur une autre copie
student-unlisted = identifiant absent de la liste
student-none = aucun étudiant
next-to-check = Copie suivante à vérifier
choose-sheet = Choisissez une copie dans la liste.
search = Chercher un étudiant
set-unknown = Pas dans la liste
set-automatic = Revenir à l'automatique
name-image = Nom écrit sur la copie
no-name-image = Il n'y a pas d'image du nom pour cette copie.

export-marks = Exporter les notes
export-absent = Ajouter les étudiants sans copie
export-ods = Tableur (ODS)
export-csv = CSV
export-pdf = Liste en PDF
writing = Écriture…
show-file = Montrer dans le dossier
export-replaced = Des caractères n'existent pas dans l'encodage du fichier : ils ont été remplacés par « ? ».
export-open = LibreOffice montre encore l'ancien fichier : fermez-le puis rouvrez-le.
annotated-sheets = Copies annotées
annotate-hint = Crée des fichiers PDF des copies avec leurs points, selon les options du projet.
annotate = Annoter les copies
annotating = Annotation en cours…
annotated = { $count ->
    [one] { $count } copie prête
   *[other] { $count } copies prêtes
}
former-files = Ces anciens fichiers ont maintenant un autre nom. Ils ont été gardés :
    { $files }
annotation-missing_page = la page { $page } n'a ni scan ni sujet.
annotation-missing_source_page = la page { $page } manque dans le sujet ou le corrigé.
annotation-unreadable_scan = { $file } ne peut pas être lu : { $reason }
annotation-unsupported_text = le texte { $text } n'est pas pris en charge : { $reason }
annotation-missing_solution = son corrigé n'a pas été créé.
annotation-not_written = le fichier n'a pas pu être écrit : { $reason }

tab-mail = Courriel
mail-account = Compte de courriel
mail-by-server = De { $sender }, par le serveur { $host }.
mail-by-sendmail = De { $sender }, par le programme sendmail de cet ordinateur.
mail-change = Changer
mail-done = Terminer
mail-sender = Votre adresse
mail-transport = Envoyer avec
mail-smtp = un serveur SMTP
mail-sendmail = le programme sendmail
mail-host = Serveur
mail-security = Chiffrement
mail-security-starttls = STARTTLS
mail-security-tls = TLS
mail-security-none = Aucun
mail-port = Port
mail-user = Nom d'utilisateur
mail-cc = Copie à
mail-bcc = Copie cachée à
mail-delay = Secondes entre deux courriels
mail-password = Mot de passe
mail-password-hint = Il n'est pas enregistré. S'il est vide, celui d'AMC est utilisé si AMC a le même serveur.
mail-no-sender = Indiquez votre adresse.
mail-no-host = Indiquez votre serveur SMTP : votre établissement ou votre messagerie donne son nom.
mail-no-port = Le port est un nombre de 1 à 65535.
mail-message = Message
mail-column = Colonne des adresses
mail-column-auto = Celle qui a le plus d'adresses
mail-subject = Objet
mail-text = Texte
mail-codes = %(ID) : nom de l'étudiant, %s : note, %m : note maximale, %S et %M : points avant la mise à l'échelle, %n : nom de l'examen, %(colonne) : une colonne de la liste.
mail-html = Le texte est en HTML
mail-again = Renvoyer aussi les copies déjà envoyées
mail-prepare = Préparer les courriels
mail-preparing = Préparation…
mail-prepare-hint = Rien n'est envoyé à cette étape.
mail-result = Envoi
mail-nothing = Il n'y a aucun courriel à envoyer.
mail-changed = Vos choix ont changé : préparez à nouveau les courriels.
mail-files = Pièces jointes :
    { $files }
mail-test = M'envoyer celui-ci pour essai
mail-testing = Envoi de l'essai…
mail-tested = L'essai a été envoyé à { $sender } seulement.
mail-send = { $count ->
    [one] Envoyer { $count } courriel
   *[other] Envoyer { $count } courriels
}
mail-question = { $count ->
    [one] { $count } étudiant recevra sa copie annotée, de la part de { $sender }. Un courriel envoyé ne peut pas être repris.
   *[other] { $count } étudiants recevront leur copie annotée, de la part de { $sender }. Un courriel envoyé ne peut pas être repris.
}
mail-question-copies = Une copie de chaque courriel ira à { $addresses }.
mail-sending = { $done } sur { $count }
mail-stop = Arrêter
mail-sent-count = { $count ->
    [one] { $count } courriel accepté par le serveur.
   *[other] { $count } courriels acceptés par le serveur.
}
mail-failed-count = { $count ->
    [one] { $count } refusé.
   *[other] { $count } refusés.
}
mail-stopped = Vous avez arrêté l'envoi. Pas encore envoyés : { $count }.
mail-stopped-error = L'envoi s'est arrêté : { $error }. Pas encore envoyés : { $count }.
mail-state-sent = envoyé
mail-state-failed = refusé
mail-reason-already_sent = Déjà envoyées : { $count }
mail-reason-unknown_student = Copies sans étudiant connu : { $count }
mail-reason-several_sheets = Étudiants avec plusieurs copies : { $count }. Une copie peut être celle de quelqu'un d'autre : vérifiez-les dans les étudiants.
mail-reason-no_address = Étudiants sans adresse : { $count }
mail-reason-invalid_address = Adresses incorrectes : { $count }
mail-reason-not_annotated = Copies pas encore annotées : { $count }. Annotez-les dans les résultats.
mail-reason-outdated = Copies annotées avant un changement : { $count }. Annotez-les à nouveau dans les résultats.
mail-no-password = Indiquez le mot de passe de ce serveur.

print = Imprimer
print-with = Imprimer avec
print-files = des fichiers PDF, un par copie
print-no-printer = Aucune imprimante n'a été trouvée. Vous pouvez créer un fichier PDF par copie, puis les imprimer avec un autre programme.
print-first = De la copie
print-last = à la copie
print-sides = Faces
print-two-sided-long-edge = Recto verso, bord long
print-two-sided-short-edge = Recto verso, bord court
print-one-sided = Recto
print-answers = Feuille de réponses
print-answers-standard = dans l'ordre du sujet
print-answers-first = en premier
print-answers-separate = imprimée à part
print-sheets = { $count ->
    [one] Imprimer { $count } copie…
   *[other] Imprimer { $count } copies…
}
print-choose-folder = { $count ->
    [one] Choisir le dossier de { $count } fichier…
   *[other] Choisir le dossier des { $count } copies…
}
print-question = Imprimer les copies { $first } à { $last } avec { $printer } ?
print-replace-question = Ce dossier contient déjà des fichiers de mêmes noms, qui ne viennent pas de cette impression. Ce sont peut-être les copies d'un autre examen.
print-replace = Remplacer ces fichiers
print-progress = { $done } sur { $count }
print-stop = Arrêter
print-done = { $count ->
    [one] { $count } copie envoyée à l'imprimante. Dernière : { $last }.
   *[other] { $count } copies envoyées à l'imprimante. Dernière : { $last }.
}
print-written = { $count ->
    [one] { $count } copie écrite.
   *[other] { $count } copies écrites.
}
print-stopped-by-user = Vous avez arrêté avant la dernière copie.
print-stopped = L'impression s'est arrêtée à la copie { $sheet }, qui peut être incomplète : { $error }

tab-settings = Réglages
settings-hint = Ces réglages sont ceux de ce projet, et AMC les lit aussi. Fermez le projet dans AMC avant de les changer.
settings-forgotten = * AMC efface ces réglages quand il ouvre le projet, et utilise ceux de ses préférences.
settings-save = Enregistrer
settings-saving = Enregistrement…
settings-cancel = Annuler les changements
settings-changed = { $count ->
    [one] { $count } changement pas encore enregistré.
   *[other] { $count } changements pas encore enregistrés.
}
settings-wrong = Valeur incorrecte : { $name }
settings-letters = Les cases de ce sujet contiennent des lettres, qui les rendent plus sombres. Demandez aux étudiants de noircir les cases, et choisissez un seuil d'environ 0,5.
settings-letters-yes = Choisir 0,5
settings-order = Aucune case ne peut être cochée : le deuxième seuil doit être plus grand que le premier.
set-reading = Cases cochées
set-seuil = Cochée à partir d'un noircissement de
set-seuil-hint = De 0 à 1. Environ 0,15 pour des croix, 0,5 si les étudiants noircissent les cases.
set-seuil_up = Pas cochée au-delà de
set-seuil_up-hint = En dessous de 1, un étudiant peut annuler une case en la noircissant entièrement.
set-marks = Notes
set-note_max = Note d'une copie parfaite
set-note_max-hint = 0 pour garder le total des points comme note.
set-note_max_plafond = Aucune note au-dessus
set-note_null = Note pour un score de 0
set-note_min = Note la plus basse
set-note_min-hint = Vide : pas de limite.
set-note_grain = Notes multiples de
set-note_arrondi = Arrondi
set-note_arrondi-down = vers le bas
set-note_arrondi-nearest = au plus proche
set-note_arrondi-up = vers le haut
set-postcorrect_student = Copie des bonnes réponses
set-postcorrect_student-hint = Numéro de la copie remplie par l'enseignant, ou 0 s'il n'y en a pas.
set-postcorrect_copy = Son numéro de photocopie
set-postcorrect_set_multiple = Elle dit aussi quelles questions ont plusieurs réponses
set-subject = Examen et sujet
set-nom_examen = Nom de l'examen
set-code_examen = Nom court de l'examen
set-nombre_copies = Nombre de copies
set-moteur_latex_b = Commande LaTeX
set-encodage_liste = Encodage de la liste des étudiants
set-scans = Scans
set-try_three = Accepter les pages avec seulement trois repères de coin
set-ignore_red = Ignorer l'encre rouge
set-tolerance_marque_inf = Repères de coin : rétrécissement accepté
set-tolerance_marque_inf-hint = De 0 à 1 : 0,2 signifie 20 %. Les réglages de cette partie servent aux prochains imports.
set-tolerance_marque_sup = Repères de coin : agrandissement accepté
set-box_size_proportion = Partie mesurée des cases
set-bw_threshold = Seuil de noir et blanc
set-bw_threshold-hint = 0 rend tout blanc, 1 rend tout noir.
set-vector_scan_density = Résolution pour les pages PDF (points par pouce)
set-annotation = Copies annotées
set-annote_position = Points des questions
set-annote_position-margins = dans la marge la plus proche
set-annote_position-margin = dans une seule marge
set-annote_position-boxes = à côté des cases
set-annote_position-areas = à l'endroit prévu par la source
set-annote_position-nowhere = pas écrits
set-annote_ecart = Distance aux cases
set-verdict = Texte en haut
set-verdict-hint = %s note, %m note maximale, %S score, %M score maximal, %(ID) nom, %(colonne) colonne de la liste des étudiants.
set-verdict_q = Texte pour chaque question
set-verdict_q-hint = Entre guillemets droits. %s points et %m points au maximum.
set-verdict_qc = Texte pour une question annulée
set-verdict_qc-hint = Entre guillemets droits.
set-annote_chsign = Chiffres significatifs
set-annote_font_name = Police et taille
set-annote_color = Couleur des textes
set-annote_rtl = Écrits de droite à gauche
set-symbol-none = rien
set-symbol-circle = cercle
set-symbol-mark = croix
set-symbol-box = carré
set-symbole_1_1_type = Bonne case cochée
set-symbole_1_1_color = Sa couleur
set-symbole_0_1_type = Mauvaise case cochée
set-symbole_0_1_color = Sa couleur
set-symbole_1_0_type = Bonne case pas cochée
set-symbole_1_0_color = Sa couleur
set-symbole_0_0_type = Mauvaise case pas cochée
set-symbole_0_0_color = Sa couleur
set-symboles_trait = Épaisseur des traits
set-symboles_indicatives = Marquer aussi les questions sans points
set-regroupement_type = Fichiers
set-regroupement_type-each = un par étudiant
set-regroupement_type-all = un seul pour tous
set-modele_regroupement = Noms des fichiers
set-modele_regroupement-hint = (N) numéro de copie, (ID) nom de l'étudiant, (colonne) colonne de la liste des étudiants.
set-ascii_filenames = Pas d'accents dans les noms de fichiers
set-regroupement_compose = Ajouter les pages du sujet qui n'ont pas de case
set-add_corrected = Ajouter le corrigé
set-embedded_format = Format des scans
set-embedded_format-jpeg = JPEG
set-embedded_format-png = PNG
set-embedded_jpeg_quality = Qualité JPEG (1 à 100)
set-embedded_max_size = Scan le plus grand
set-embedded_max_size-hint = Largeur x hauteur, en pixels.
set-export = Exports
set-export_sort = Ordre
set-export_sort-name = nom
set-export_sort-sheet = numéro de copie
set-export_sort-line = liste des étudiants
set-export_sort-lowest = de la note la plus basse à la plus haute
set-export_sort-highest = de la note la plus haute à la plus basse
set-export_include_abs = Ajouter les étudiants absents
set-delimiteur_decimal = Séparateur décimal
set-delimiteur_decimal-comma = virgule
set-delimiteur_decimal-point = point
set-export_ods_columns = Tableur : colonnes sur l'étudiant
set-export_ods_columns-hint = Séparées par des virgules : student.copy (copie), student.key (code), student.name (nom), ou des colonnes de la liste des étudiants.
set-flow-none = non
set-flow-horizontal = horizontales
set-flow-vertical = verticales
set-export_ods_stats = Tableur : statistiques des questions
set-export_ods_statsindic = Tableur : statistiques des questions sans points
set-export_ods_group = Tableur : total de chaque groupe de questions
set-export_ods_group-none = non
set-export_ods_group-sum = points
set-export_ods_group-percentage = pourcentage
set-export_ods_groupsep = Séparateur des groupes
set-export_ods_groupsep-hint = Avec « : », la question « algèbre:somme » est dans le groupe « algèbre ».
set-export_ods_filter = Tableur : ajouter un filtre
set-export_csv_columns = CSV : colonnes sur l'étudiant
set-export_csv_separateur = CSV : séparateur
set-export_csv_separateur-semicolon = point-virgule
set-export_csv_separateur-comma = virgule
set-export_csv_separateur-tab = tabulation
set-export_csv_ticked = CSV : cases cochées
set-export_csv_ticked-none = non
set-export_csv_ticked-digits = 0 et 1
set-export_csv_ticked-letters = lettres
set-encodage_csv = CSV : encodage
set-export_ncols = Liste PDF : nombre de colonnes
set-export_pagesize = Liste PDF : papier
set-export_pagesize-a4 = A4
set-export_pagesize-a3 = A3
set-export_pagesize-letter = Letter
set-export_pagesize-legal = Legal

close = Fermer
step-settings = Réglages : { $step }
order = Ordre
order-hint = Les moins sûres d'abord : pour vérifier en priorité les pages où la lecture est la plus incertaine.
order-sheet = numéro de copie
order-doubt = les moins sûres
sensitivity = Cases { $value }
sensitivity-hint = Sensibilité, comme dans AMC : 10 si le noircissement d'une case est juste au seuil, 0 si toutes les cases en sont loin. À vérifier au-dessus de { $limit }.
marks-error = Repères { $value }
marks-error-hint = Écart quadratique moyen des repères de coin, comme dans AMC : grand si la page est déformée ou mal repérée. À vérifier au-dessus de { $limit }.
box-darkness = noircissement { $value }
box-by-hand = corrigée à la main
round-marks = Arrondir les notes
round-step = à un multiple de
students-keys = ↑ et ↓ changent de copie. Tapez un nom, puis Entrée pour choisir le premier étudiant trouvé ; Entrée à nouveau passe à la copie suivante.
settings-all = Voir tous les réglages
set-students = Étudiants
whole-error = Voir toute l'erreur

journal-title = Débogage
journal = Tenir un journal de débogage
journal-hint = Il note chaque action et chaque erreur, avec des noms d'étudiants et de fichiers, mais jamais de mot de passe. Il reste sur cet ordinateur et n'est jamais joint à un retour.
journal-default = Il est activé par défaut dans les versions 0.x, pour trouver plus vite la cause d'un problème. Décochez la case pour l'arrêter.
help-title = Aider à améliorer AMCv2
help-text = AMCv2 est encore jeune. Un problème, une idée ? « Envoyer un retour » prépare un message que vous relisez avant de le publier sur GitHub ou de le copier.
file-names = Nom des fichiers : { $model }
annotate-question = { $count ->
    [one] { $count } copie annotée existe déjà. Son fichier PDF sera remplacé si elle a changé.
   *[other] { $count } copies annotées existent déjà. Les fichiers PDF de celles qui ont changé seront remplacés.
} L'ancienne version n'est pas gardée.
annotate-yes = Remplacer
names-missing = Le nom des fichiers, « { $model } », ne dit pas à quel étudiant est la copie.
names-add = Utiliser { $model } : numéro de copie et nom

subject-outdated = La source a changé depuis la création de ces documents : créez-les à nouveau avant d'imprimer.
prepare-again = Créer à nouveau les documents
print-open = Imprimer…
print-first-make = Créez d'abord les documents.
print-preview = Aperçu avant impression
print-page = Copie { $sheet }, page { $index } sur { $count }
print-wrong-range = Ces numéros de copies ne sont pas dans le sujet.
print-no-sheet = Ce sujet n'a pas de copie à imprimer.
print-system = Ouvrir le PDF entier
print-system-hint = Pour l'imprimer avec la fenêtre d'impression du système. Imprimez-le à 100 %, sans l'adapter à la page.
mail-step-configure = Configuration
mail-step-check = Vérification
mail-step-send = Envoi
mail-check = { $count ->
    [one] { $count } courriel est prêt. Rien n'est encore envoyé.
   *[other] { $count } courriels sont prêts. Rien n'est encore envoyé.
}
mail-ready = { $count ->
    [one] { $count } courriel à envoyer, de la part de { $sender }.
   *[other] { $count } courriels à envoyer, de la part de { $sender }.
}
mail-back = Retour
mail-next = Continuer vers l'envoi
mail-password-later = Le mot de passe est demandé à la dernière étape.
mail-duration = { $minutes ->
    [one] L'envoi durera environ { $minutes } minute.
   *[other] L'envoi durera environ { $minutes } minutes.
}
sheets-unnamed = { $count ->
    [one] { $count } copie n'a pas d'étudiant : le nom de son fichier n'aura que son numéro. Associez-la d'abord dans « Étudiants ».
   *[other] { $count } copies n'ont pas d'étudiant : le nom de leur fichier n'aura que leur numéro. Associez-les d'abord dans « Étudiants ».
}
feedback = Envoyer un retour
feedback-public = Les issues GitHub sont publiques : n'écrivez aucun nom d'étudiant. Rien n'est envoyé par l'application ; vous publiez vous-même.
feedback-title = Titre
feedback-text = Que vouliez-vous faire, et que s'est-il passé ?
feedback-details = Informations techniques jointes
feedback-details-hint = Version, système, dernières actions, durées et types d'erreurs. Ni nom, ni note, ni fichier, ni message d'erreur. Vous pouvez tout modifier ou effacer.
feedback-issue = Ouvrir une issue GitHub
feedback-copy = Copier le retour
feedback-issue-hint = L'issue s'ouvre déjà remplie dans votre navigateur ; il faut un compte GitHub pour la publier. Sans compte, copiez le retour et envoyez-le à la personne qui vous a donné l'application.
feedback-copied = Le retour est copié.
feedback-opened = L'issue est ouverte dans votre navigateur. Relisez-la, puis publiez-la.
feedback-too-long = Le texte est trop long pour être prérempli. Il est copié : collez-le dans l'issue ouverte dans votre navigateur.
feedback-not-copied = Le texte n'a pas pu être copié. Sélectionnez-le et copiez-le à la main.
marks-no-subject = Créez d'abord les documents, dans « Sujet » : les notes ont besoin des questions et du barème.

need-documents = Créez d'abord les documents du sujet.
need-scans = Importez d'abord des scans.
need-marks = Calculez d'abord les notes.
need-students = Associez d'abord les copies aux étudiants.
need-annotated = Annotez d'abord les copies, dans « Résultats ».
todo-subject = Choisir le nombre de copies, puis créer et imprimer les documents.
todo-pages = Importer les copies scannées et vérifier leur lecture.
todo-marks = Calculer les notes avec le barème de la source.
todo-students = Retrouver l'étudiant de chaque copie.
todo-results = Exporter les notes et annoter les copies.
todo-mail = Envoyer à chaque étudiant sa copie annotée.
step-do = Continuer ici
step-locked = « { $step } » n'est pas encore accessible. { $reason }
step-previous = Précédent
step-next = Suivant : { $step }
overview-subject = { $sheets ->
    [one] { $sheets } copie
   *[other] { $sheets } copies
}, { $questions ->
    [one] { $questions } question
   *[other] { $questions } questions
}
overview-pages = { $count ->
    [one] { $count } page lue
   *[other] { $count } pages lues
}
overview-unrecognized = { $count ->
    [one] { $count } scan non reconnu
   *[other] { $count } scans non reconnus
}
overview-doubtful = { $count ->
    [one] { $count } page douteuse n'est pas vérifiée.
   *[other] { $count } pages douteuses ne sont pas vérifiées.
}
overview-marks = { $count ->
    [one] { $count } note calculée
   *[other] { $count } notes calculées
}
overview-students = { $count ->
    [one] { $count } copie avec un étudiant
   *[other] { $count } copies avec un étudiant
}
overview-results = { $count ->
    [one] { $count } copie annotée
   *[other] { $count } copies annotées
}
overview-mail = { $count ->
    [one] { $count } courriel envoyé
   *[other] { $count } courriels envoyés
}
kept-warning = Vous êtes dans l'ancien sujet { $number }, pas dans le projet. Pour corriger ses copies, importez plutôt leurs scans dans le projet : il réunit tous les sujets.
kept-subjects-hint = Inutile de les ouvrir pour corriger : les scans de leurs copies s'importent dans ce projet, avec les autres.
sheets-hint = Laissez vide pour utiliser le nombre écrit dans la source.
sheets-changed = { $count ->
    [one] Les documents actuels ont { $count } copie : créez-les à nouveau.
   *[other] Les documents actuels ont { $count } copies : créez-les à nouveau.
}
settings-in-pages = Le nombre de copies et l'arrondi des notes se règlent directement dans « Sujet » et « Notes ».
filter-verified = Vérifiées
filter-unverified = Non vérifiées
state-verified = vérifiée
verified-count = { $done ->
    [one] { $done } page vérifiée sur { $count }
   *[other] { $done } pages vérifiées sur { $count }
}
verify = Page vérifiée
unverify = Ne plus la dire vérifiée
pages-keys = Flèches : page précédente ou suivante. V : page vérifiée, puis la prochaine à vérifier. Page préc. et Page suiv. (fn ↑ et fn ↓ sur Mac) : faire défiler. Tab puis Espace : cocher une case.
mail-keys = ↑ et ↓ changent de courriel.
mail-password-amc = celui d'AMC
mail-testing-server = Envoi de l'essai par { $host }… Un serveur qui ne répond pas est abandonné après 30 secondes.
mail-unknown-host = Le serveur { $host } est introuvable. Vérifiez son nom et votre connexion.
feedback-opened-not-copied = L'issue est ouverte dans votre navigateur, mais le texte est trop long pour être prérempli et n'a pas pu être copié. Sélectionnez-le ici et copiez-le à la main.
guide = Guide
guide-off = Ne plus montrer
guide-previous = Précédent
guide-next = Suivant
guide-skip = Passer cet écran
guide-end = Compris
guide-home-start = Bienvenue dans AMCv2. Un guide court explique chaque écran la première fois que vous l'ouvrez. Le bouton « Guide » le remontre quand vous voulez.
guide-home-open = Un projet est un dossier, qui peut être n'importe où. Ouvrez ici ceux d'AMC : ils marchent sans conversion, sauf les très anciens, que l'application propose de mettre à niveau.
guide-home-new = Pour essayer sans risque, créez un projet à partir d'un exemple.
guide-home-help = Un problème ou une idée ? « Envoyer un retour » prépare le message pour vous. Le journal de débogage aide à trouver la cause d'un problème ; vous pouvez le désactiver ici.
guide-overview-start = Cet écran montre où en est le projet. Un examen se fait en six étapes, dans cet ordre.
guide-overview-steps = Une étape cochée a déjà des données. Une étape grise attend une autre étape, et dit laquelle.
guide-overview-next = Voici la prochaine chose à faire.
guide-overview-again = Vous pouvez aussi passer d'une étape à l'autre ici, et revenir en arrière à tout moment.
guide-subject-start = Étape 1. Ici, la source du QCM devient des documents à imprimer : le sujet et son corrigé.
guide-subject-source = La source contient les questions et le barème. Si elle est en Typst, « Modifier les questions » permet de la changer ici. Sinon, elle s'ouvre dans votre éditeur ; enregistrez-la avant de créer les documents.
guide-subject-sheets = Chaque copie a un autre ordre des questions et des réponses, et son propre numéro. Prévoyez au moins une copie par étudiant.
guide-subject-make = Crée les documents, avec LaTeX ou Typst selon la source. Si un sujet existe déjà, l'application demande si des étudiants l'ont reçu : dans ce cas, gardez-le, il restera corrigeable.
guide-subject-print = Vérifiez l'aperçu, puis imprimez à la taille réelle. Ne changez plus le sujet après l'avoir distribué.
guide-subject-settings = La roue ouvre les réglages de l'étape où vous êtes.
guide-subject-next = Quand c'est prêt, « Suivant » ouvre l'étape d'après. S'il est gris, la raison est écrite à côté.
guide-pages-start = Étape 2. Après l'examen, importez les copies scannées, puis vérifiez ce que l'application a lu.
guide-pages-import = Choisissez les images ou les PDF du scanner, dans n'importe quel ordre : chaque page est reconnue par son numéro.
guide-pages-filters = Commencez par les pages « Douteuses », dont la lecture est incertaine. « Manquantes » montre les pages qui n'ont pas été scannées.
guide-pages-list = Les flèches du clavier passent d'une page à l'autre. Plus la valeur « Cases » est grande, plus une case est proche de la limite entre cochée et vide.
guide-pages-page = Une case lue comme cochée est entourée de rouge, les autres de bleu. Cliquez sur une case pour corriger la lecture ; un point bleu marque ce que vous avez changé.
guide-pages-verify = Quand la page est bonne, déclarez-la vérifiée, ou tapez V : la prochaine à vérifier s'affiche.
guide-marks-start = Étape 3. Les notes viennent des cases lues et du barème de la source.
guide-marks-compute = À refaire après chaque correction de case ; l'application prévient quand les notes ne sont plus à jour.
guide-marks-strategy = Si vous changez le barème dans la source après l'examen, relisez-le ici. Le sujet, lui, ne change pas.
guide-marks-rounding = Les notes sont arrondies ou non, comme vous préférez. La roue en haut contient les autres choix, comme la note maximale.
guide-students-start = Étape 4. Chaque copie est associée à un étudiant de votre liste.
guide-students-list = La liste est un fichier CSV, avec au moins un nom et un identifiant par étudiant. Une colonne d'adresses servira à l'envoi des copies.
guide-students-associate = Si les étudiants ont codé leur numéro sur la copie, l'association est automatique. Choisissez d'abord la colonne et le code.
guide-students-check = Cochez cette case pour ne voir que les copies qui restent à associer.
guide-students-choice = Comparez le nom écrit et le nom choisi. Pour en changer, tapez quelques lettres puis Entrée.
guide-results-start = Étape 5. Les notes s'exportent, et chaque copie peut être annotée.
guide-results-export = Pour un tableur, un logiciel de notes ou l'affichage.
guide-results-annotate = Crée un PDF par copie, avec les cases justes et fausses et la note. Il faut le faire avant l'envoi par courriel.
guide-mail-start = Étape 6. Chaque étudiant reçoit sa copie annotée. Rien ne part sans votre confirmation.
guide-mail-steps = Configurez votre compte, relisez les courriels, puis envoyez d'abord un essai à vous-même.
mail-test-abandoned = L'essai est abandonné. S'il était déjà parti, vous le recevrez quand même.

updates = Mises à jour
updates-automatic = Chercher une nouvelle version une fois par jour
updates-hint = L'application demande à GitHub le numéro de la dernière version, et n'envoie rien d'autre. Rien n'est téléchargé sans votre accord.
updates-look = Chercher maintenant
updates-looking = Recherche…
updates-none = Vous avez la dernière version.
updates-found = La version { $version } est disponible.
updates-download = Télécharger
updates-downloading = Téléchargement : { $percent } %
updates-ready = La version { $version } est prête. L'application va redémarrer.
updates-install = Installer et redémarrer
updates-working = Un travail est en cours dans un projet : attendez sa fin pour installer.
updates-page = Voir la version sur GitHub
updates-error = Impossible de mettre à jour : { $error }
updates-move = L'application est ouverte depuis son image disque ou depuis les téléchargements, et ne peut pas se remplacer. Mettez-la dans le dossier Applications, puis ouvrez-la de là.
updates-unpublished = Les fichiers de la dernière version ne sont pas encore en ligne. Cherchez de nouveau plus tard.
updates-connection = La connexion a été coupée. Essayez de nouveau.

# Éditeur visuel
edit-open = Modifier les questions
edit-title = Questions du sujet
edit-save = Enregistrer
edit-undo = Annuler
edit-redo = Rétablir
edit-saved = Tout est enregistré
edit-unsaved = Modifications non enregistrées
edit-view-questions = Questions
edit-view-source = Code source
edit-leave = Enregistrer les modifications avant de fermer ?
edit-discard = Ne pas les garder
edit-stay = Continuer
edit-conflict = Un autre programme a modifié le fichier depuis son ouverture.
edit-conflict-replace = Garder ma version
edit-conflict-read = Relire le fichier
edit-forgotten = Des modifications n'avaient pas été enregistrées la dernière fois.
edit-restore = Les reprendre
edit-problem = Ligne { $line } : { $message }
edit-settings = Réglages du sujet
edit-lang = Langue
edit-lang-fr = français
edit-lang-en = anglais
edit-lang-de = allemand
edit-lang-es = espagnol
edit-lang-it = italien
edit-lang-pt = portugais
edit-lang-nl = néerlandais
edit-page-columns = Colonnes de la page
edit-scoring = Barème
edit-scoring-short = barème
edit-scoring-single = Barème, une bonne réponse
edit-scoring-multiple = Barème, plusieurs bonnes réponses
edit-scoring-default = par défaut
edit-scoring-hint = Comme dans AMC : « b=1,m=-0.5 » donne 1 point pour une bonne réponse et en retire 0,5 pour une mauvaise.
edit-answer-scoring = Barème de cette réponse, par exemple « -1 »
edit-text = Texte
edit-question-text = Texte de la question
edit-answer = Réponse { $number }
edit-answer-code = Réponses écrites avec du code : à modifier dans le code source
edit-answers-inside = Les réponses sont dans le texte de la question : elles se modifient en cliquant dessus.
edit-good = Bonne réponse
edit-add-answer = Réponse
edit-remove-answer = Supprimer la réponse
edit-add-choice = Question à cocher
edit-add-open = Question ouverte
edit-add-number = Réponse numérique
edit-multiple = Plusieurs bonnes réponses possibles
edit-in-order = Garder l'ordre des réponses
edit-layout = Disposition
edit-layout-list = une par ligne
edit-layout-line = sur la même ligne
edit-layout-columns = { $count } colonnes
edit-group = Groupe
edit-group-none = aucun
edit-group-new = nouveau groupe…
edit-group-name = groupe
edit-name = Nom
edit-name-hint = Nom de la question dans les notes et les exports. Les étudiants ne le voient pas.
edit-target = Nombre à trouver
edit-approx = Écart accepté
edit-approx-hint = Écart accepté avec le nombre à trouver
edit-digits = Chiffres
edit-sign = Case pour le signe
edit-lines = Lignes pour répondre
edit-scores = Notes possibles
edit-scores-hint = Les cases que l'enseignant coche, par exemple 0 ; 0,5 ; 1
edit-shuffle = Les questions du groupe « { $group } » sont mélangées pour chaque copie.
edit-insert = Ici : les questions du groupe « { $group } »
edit-count = Nombre
edit-count-all = toutes
edit-duplicate = Dupliquer
edit-remove = Supprimer
edit-up = Monter
edit-down = Descendre
edit-tools = Mise en forme
edit-bold = Gras
edit-bold-letter = G
edit-italic = Italique
edit-italic-letter = I
edit-math = Formule
edit-math-hint = Notation de Typst : x^2, a/b, sqrt(2), pi, <=
edit-math-display = Sur sa propre ligne
edit-code = Code Typst
edit-code-hint = Par exemple #image("carte.png", width: 50%)
edit-done = Terminé
edit-preview = Aperçu
edit-preview-hint = Copie 1. Cliquez sur une question pour la modifier.
edit-preview-answers = Montrer les bonnes réponses
edit-page = Page { $number }
edit-mistakes = Le sujet ne peut pas être dessiné. La page montrée est la dernière correcte.
edit-show = Voir
edit-error-same-name = Une autre question a déjà ce nom.
edit-error-no-name = Il faut un nom.
edit-error-not-a-number = Ce n'est pas un nombre.
edit-error-unwritable = Ce code ne peut pas être écrit ici : il lui manque sans doute une parenthèse, un crochet ou un guillemet. Le sujet garde l'ancien texte.
edit-error-shared = Cette question est liée à d'autres dans la source : elle se déplace dans le code source.
edit-new-text = Nouveau texte
edit-chip-name-field = Champ du nom
edit-chip-student-code = Numéro de l'étudiant
edit-chip-answer-sheet = Feuille de réponses
