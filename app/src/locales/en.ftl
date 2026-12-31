open-project = Open a project
open-hint = Choose the folder of an existing AMC project. Opening it does not change it.
new-project = New project
project-name = Name
project-folder = Folder
choose-folder = Choose the folder
source-from = Source
from-example = An example
from-file = One of my files
example = Example
choose-source = Choose the file
source-hint = A LaTeX (.tex), Typst (.typ) or AMC-TXT (.txt) file, or a ZIP archive if the source needs images or other files. It is copied to the project.
create-project = Create the project
cancel = Cancel
created-in = The project will be in { $path }.
error-there = This folder already exists and is not empty: choose another name.
error-name = A project cannot have this name. Avoid / \ : * ? " < > |, a dot at the start or at the end, and the names that Windows reserves, such as CON or NUL.
error-large = This archive is too large: its content must not exceed 1 GiB.
error-archive = This ZIP archive cannot be read. { $error }
error-several = Several files can be the source: leave only one at the first level of the archive. { $error }
error-source = This archive has no source: the .tex, .typ or .txt file must be at the first level, not in a subfolder.
recent-projects = Recent projects
close-project = Close
language = Language
forget = Remove from the list
loading = Loading…
busy = This project is already at work: wait for the end.
retry = Try again

tab-overview = Overview
tab-subject = Subject
tab-pages = Scanned pages
tab-marks = Marks
tab-students = Students
tab-results = Results

outdated = This project was made with an older version of AMC. It must be upgraded before anything else. A backup is made first. Older versions of AMC may then no longer open it.
upgrade = Upgrade the project

filter-all = All
filter-check = Doubtful
filter-corrected = Corrected
filter-missing = Missing
import-scans = Import scans
import-hint = Images, PDF files or filled-in PDF forms. They are copied: the files do not change.
importing = Reading the scans…
import-result = { $read ->
    [one] 1 page read
   *[other] { $read } pages read
}, of which { $replaced } replaced; { $unrecognized } not recognized.
import-kept = { $count ->
    [one] { $count } page is from a previous subject: it will be marked with that subject.
   *[other] { $count } pages are from a previous subject: they will be marked with that subject.
}
photocopies-question = Were some sheets photocopied, so that several students have the same sheet number?
photocopies-no = No, each sheet is different
photocopies-yes = Yes, some were photocopied
cancel = Cancel

source = Source file
open-source = Open the source
convert = Translate to Typst
convert-hint = With Typst, LaTeX is no longer needed to make the subject. The translation is a new file, and the original one stays.
converting = Translating…
converted = Translation written in { $name }. Read the subject that it makes before you print it.
note-lost = { $count ->
    [one] One passage to write again, framed in red in the subject
   *[other] { $count } passages to write again, framed in red in the subject
}
note-lost-hint = Typst has no known equivalent: write this passage yourself in the translation.
note-file = { $count ->
    [one] One file was not found
   *[other] { $count } files were not found
}
note-file-hint = Put it in the folder of the project, then translate again.
note-figure = { $count ->
    [one] One passage drawn by LaTeX: it is a picture in the subject
   *[other] { $count } passages drawn by LaTeX: they are pictures in the subject
}
note-figure-hint = Nothing to do if the picture is right. To change it, change the original and translate again.
note-option = { $count ->
    [one] One setting was ignored
   *[other] { $count } settings were ignored
}
note-option-hint = This setting has no equivalent. Check how the subject looks there.
note-copied = { $count ->
    [one] One file copied into the translation
   *[other] { $count } files copied into the translation
}
note-copied-hint = Nothing to do, unless this file changes: the translation does not read it, and must then be made again.
note-random = { $count ->
    [one] One random number drawn in another way
   *[other] { $count } random numbers drawn in another way
}
note-random-hint = Nothing to do: the computation is the same, but the sheets do not have the same numbers as with LaTeX.
note-changed = { $count ->
    [one] One passage with another font
   *[other] { $count } passages with another font
}
note-changed-hint = Nothing to do if it looks right: the sans serif font is not kept.
note-preamble = { $count ->
    [one] One command of the preamble was not kept
   *[other] { $count } commands of the preamble were not kept
}
note-preamble-hint = To check only if the subject looks different.
note-line = line { $line }:
other-sources = Other sources of the project
other-sources-hint = Another source changes neither the subject that is already made, nor its scans and marks, until you make the documents again.
use-source = Use
sheets-count = { $count ->
    [0] The number of sheets is written in the source.
    [one] 1 sheet
   *[other] { $count } sheets
}
documents = Documents
document-subject = Subject
document-solution = Solution
document-individual_solution = Solution of each sheet
document-catalog = Catalog of the questions
document-missing = not made yet
open = Open
prepare = Make the documents
preparing = Making the documents…
strategy-error = The documents are made, but their scoring could not be read: { $error }
prepared = The documents are ready.
missing-letters = { $count ->
        [one] A letter is
       *[other] { $count } letters are
    } missing from the subject, because its font does not have { $count ->
        [one] it
       *[other] them
    }: { $letters }. Do not print it before you change the font or the text.
log = Output of the compiler
commands-question = This source needs to run other programs on your computer. Accept only if you trust the person who wrote it.
commands-yes = Run these programs
previous-question = There is already a subject. If students received it, keep it: their sheets can still be marked, and the new sheets get other numbers.
previous-yes = Nobody received it: replace it
keep-subject = Students received it: keep it
captured-question = Scans were already read for this subject. Keep it with its scans and its marks, or erase them. The databases are saved before they are erased.
captured-yes = Erase the scans and the marks
same-subject =
    AMC made again a subject that was already kept, with the same sheet numbers, and they have different data. Nothing was changed. Open both subjects and compare their pages: if the current one has nothing useful, choose “Erase the scans and the marks”; otherwise, move the folder that was kept elsewhere.
    { $error }
kept-subjects = Previous subjects
kept-subject = Subject { $number }: sheets { $first } to { $last }
subject-number = Subject { $number }
kept-subject-hint = This subject was kept to mark its sheets. New documents are made from the project.
back-to-project = Back to the project

no-page = No page here.
no-scan = No scan was read yet.
sheet = Sheet { $sheet }
page = page { $page }
state-corrected = corrected
state-doubtful = doubtful
state-missing = missing
unrecognized-title = { $count ->
    [one] 1 scan not recognized
   *[other] { $count } scans not recognized
}
choose-page = Choose a page in the list.
correct-hint = Click a box to tick it or to clear it. The change is saved at once.
undo = Back to the scan
undo-missing = Clear this page
not-scanned = This page was not scanned: the subject is shown. You can still fill it in.
image-error = The image cannot be shown: { $error }
box-label = { $question }, answer { $answer }
previous = Previous page
next = Next page

compute-marks = Compute the marks
read-strategy = Read the scoring from the source again
other-source-error =
    The sheets were not made with the current source, but with { $name }. Choose that source again in the “Subject” step, or make the documents again.
missing-source-error =
    The sheets were made with { $name }, which is not in the project anymore. If the current source is the same subject, renamed and then corrected, you can read its strategy again. If not, the marks would be wrong: put { $name } back in the project.
missing-source-yes = It is the same subject: read the strategy again
read-strategy-hint = Reading the scoring again compiles the source, then computes the marks. It is useful if you changed the scoring after the exam.
computing = Computing…
marks-stale = Boxes, sheets or settings changed since these marks: compute them again.
marks-unchecked = It is not known whether these marks are up to date: { $error }
no-mark = No mark was computed yet.
names-error = The list of students cannot be read: { $error }
student = Student
sheet-number = Sheet
score = Score
mark = Mark
average = Average of { $count ->
    [one] 1 sheet
   *[other] { $count } sheets
}: { $average }

choose-list = Choose the list of students
change-list = Change the list
list-hint = A CSV file with one line per student. Its first line has the names of the columns.
read-list = Read again
key-column = Column that identifies the students
code = Code on the sheets
code-printed = Sheets printed with names
to-choose = To choose
several-sheets = A student can have several sheets
conflict-key =
    { $count ->
        [one] The student of { $count } sheet was chosen by hand with the column { $column }.
       *[other] The students of { $count } sheets were chosen by hand with the column { $column }.
    } With this change, these choices can no longer be used.
conflict-students =
    { $count ->
        [one] The new list does not give the same student for { $count } identifier chosen by hand.
       *[other] The new list does not give the same students for { $count } identifiers chosen by hand.
    }
moved-student = { $identifier }: { $before } → { $after }
change-nothing = Change nothing
keep-choices = Change, and keep these choices
erase-choices = Change, and erase all the choices made by hand
associate = Associate automatically
no-code = No code is known. If the students write a number on the sheet, compute the marks first. You can also choose each student by hand.
associated = { $count ->
    [one] 1 sheet associated
   *[other] { $count } sheets associated
}
problem-not-in-list = Sheet { $sheet }: the list has no student with the code { $code }.
problem-several-students = Sheet { $sheet }: { $students } students of the list have the code { $code }.
problem-several-sheets = The code { $code } is on { $sheets } sheets. Choose their students by hand.
only-to-check = Only without a sure student ({ $count })
student-automatic = automatic
student-by-hand = chosen by hand
student-unknown = not in the list
student-shared = student already on another sheet
student-unlisted = identifier missing from the list
student-none = no student
next-to-check = Next sheet to check
choose-sheet = Choose a sheet in the list.
search = Search a student
set-unknown = Not in the list
set-automatic = Go back to automatic
name-image = Name written on the sheet
no-name-image = There is no image of the name for this sheet.

export-marks = Export the marks
export-absent = Add the students without a sheet
export-ods = Spreadsheet (ODS)
export-csv = CSV
export-pdf = List in PDF
writing = Writing…
show-file = Show in the folder
export-replaced = Some characters do not exist in the encoding of the file: they were replaced with “?”.
export-open = LibreOffice still shows the former file: close it and open it again.
annotated-sheets = Annotated sheets
annotate-hint = Makes PDF files of the sheets with their scores, with the options of the project.
annotate = Annotate the sheets
annotating = Annotating…
annotated = { $count ->
    [one] 1 sheet ready
   *[other] { $count } sheets ready
}
former-files = These former files now have another name. They were kept:
    { $files }
annotation-missing_page = page { $page } has neither a scan nor a subject.
annotation-missing_source_page = page { $page } is missing from the subject or the solution.
annotation-unreadable_scan = { $file } cannot be read: { $reason }
annotation-unsupported_text = the text { $text } is not supported: { $reason }
annotation-missing_solution = its solution was not made.
annotation-not_written = the file could not be written: { $reason }

tab-mail = Email
mail-account = Email account
mail-by-server = From { $sender }, with the server { $host }.
mail-by-sendmail = From { $sender }, with the program sendmail of this computer.
mail-change = Change
mail-done = Done
mail-sender = Your address
mail-transport = Send with
mail-smtp = an SMTP server
mail-sendmail = the program sendmail
mail-host = Server
mail-security = Encryption
mail-security-starttls = STARTTLS
mail-security-tls = TLS
mail-security-none = None
mail-port = Port
mail-user = User name
mail-cc = Copy to
mail-bcc = Hidden copy to
mail-delay = Seconds between two emails
mail-password = Password
mail-password-hint = It is not stored. If it is empty, that of AMC is used if AMC has the same server.
mail-no-sender = Give your address.
mail-no-host = Give your SMTP server: your institution or your email provider tells its name.
mail-no-port = The port is a number from 1 to 65535.
mail-message = Message
mail-column = Column of the addresses
mail-column-auto = The one with the most addresses
mail-subject = Subject
mail-text = Text
mail-codes = %(ID): name of the student, %s: mark, %m: highest mark, %S and %M: points before the change of scale, %n: name of the exam, %(column): a column of the list.
mail-html = The text is in HTML
mail-again = Also send the sheets that were sent before
mail-prepare = Prepare the emails
mail-preparing = Preparing…
mail-prepare-hint = Nothing is sent at this step.
mail-result = Sending
mail-nothing = There is no email to send.
mail-changed = Your choices changed: prepare the emails again.
mail-files = Attached files:
    { $files }
mail-test = Send me this one as a test
mail-testing = Sending the test…
mail-tested = The test was sent to { $sender } only.
mail-send = { $count ->
    [one] Send { $count } email
   *[other] Send { $count } emails
}
mail-question = { $count ->
    [one] { $count } student will receive their annotated sheet from { $sender }. An email cannot be taken back.
   *[other] { $count } students will receive their annotated sheets from { $sender }. An email cannot be taken back.
}
mail-question-copies = A copy of each email will go to { $addresses }.
mail-sending = { $done } of { $count }
mail-stop = Stop
mail-sent-count = { $count ->
    [one] { $count } email accepted by the server.
   *[other] { $count } emails accepted by the server.
}
mail-failed-count = { $count } refused.
mail-stopped = You stopped the sending. Not sent yet: { $count }.
mail-stopped-error = The sending stopped: { $error }. Not sent yet: { $count }.
mail-state-sent = sent
mail-state-failed = refused
mail-reason-already_sent = Already sent: { $count }
mail-reason-unknown_student = Sheets without a known student: { $count }
mail-reason-several_sheets = Students with several sheets: { $count }. One can be that of someone else: check them in the students.
mail-reason-no_address = Students without an address: { $count }
mail-reason-invalid_address = Wrong addresses: { $count }
mail-reason-not_annotated = Sheets that are not annotated yet: { $count }. Annotate them in the results.
mail-reason-outdated = Sheets annotated before a change: { $count }. Annotate them again in the results.
mail-no-password = Give the password of this server.

print = Print
print-with = Print with
print-files = PDF files, one for each sheet
print-no-printer = No printer was found. You can make a PDF file for each sheet, then print them with another program.
print-first = From sheet
print-last = to sheet
print-sides = Sides
print-two-sided-long-edge = Two-sided, long edge
print-two-sided-short-edge = Two-sided, short edge
print-one-sided = One-sided
print-answers = Answer sheet
print-answers-standard = in the order of the subject
print-answers-first = first
print-answers-separate = printed separately
print-sheets = { $count ->
    [one] Print { $count } sheet…
   *[other] Print { $count } sheets…
}
print-choose-folder = { $count ->
    [one] Choose the folder of { $count } file…
   *[other] Choose the folder of the { $count } sheets…
}
print-question = Print the sheets { $first } to { $last } with { $printer }?
print-replace-question = This folder already has files with the same names, that do not come from this printing. They may be the sheets of another exam.
print-replace = Replace these files
print-progress = { $done } of { $count }
print-stop = Stop
print-done = { $count ->
    [one] { $count } sheet sent to the printer. Last one: { $last }.
   *[other] { $count } sheets sent to the printer. Last one: { $last }.
}
print-written = { $count ->
    [one] { $count } sheet written.
   *[other] { $count } sheets written.
}
print-stopped-by-user = You stopped before the last sheet.
print-stopped = The printing stopped at the sheet { $sheet }, which may be incomplete: { $error }

tab-settings = Settings
settings-hint = These settings belong to this project and AMC reads them too. Close the project in AMC before you change them.
settings-forgotten = * AMC removes these settings when it opens the project, and uses those of its own preferences.
settings-save = Save
settings-saving = Saving…
settings-cancel = Undo changes
settings-changed = { $count ->
    [one] { $count } change not saved.
   *[other] { $count } changes not saved.
}
settings-wrong = Wrong value: { $name }
settings-letters = The boxes of this subject contain letters, which make them darker. Ask students to fill the boxes, and use a threshold of about 0.5.
settings-letters-yes = Use 0.5
settings-order = No box can be ticked: the second threshold must be higher than the first one.
set-reading = Ticked boxes
set-seuil = Ticked from a darkness of
set-seuil-hint = From 0 to 1. About 0.15 for crosses, 0.5 if students fill the boxes.
set-seuil_up = Not ticked above
set-seuil_up-hint = Below 1, students can cancel a box by filling it completely.
set-marks = Marks
set-note_max = Mark of a perfect sheet
set-note_max-hint = 0 to keep the total of the scores as the mark.
set-note_max_plafond = No mark above this one
set-note_null = Mark for a score of 0
set-note_min = Lowest mark
set-note_min-hint = Leave empty for no limit.
set-note_grain = Marks are multiples of
set-note_arrondi = Rounding
set-note_arrondi-down = down
set-note_arrondi-nearest = to the nearest
set-note_arrondi-up = up
set-postcorrect_student = Sheet with the correct answers
set-postcorrect_student-hint = Number of the sheet that the teacher filled, or 0 if there is none.
set-postcorrect_copy = Its photocopy number
set-postcorrect_set_multiple = It also tells which questions have several answers
set-subject = Exam and subject
set-nom_examen = Name of the exam
set-code_examen = Short name of the exam
set-nombre_copies = Number of sheets
set-moteur_latex_b = LaTeX command
set-encodage_liste = Encoding of the student list
set-scans = Scans
set-try_three = Accept pages with only three corner marks
set-ignore_red = Ignore red ink
set-tolerance_marque_inf = Corner marks: accepted shrinking
set-tolerance_marque_inf-hint = From 0 to 1: 0.2 means 20 %. The settings of this section apply to the next imports.
set-tolerance_marque_sup = Corner marks: accepted growth
set-box_size_proportion = Part of the boxes that is measured
set-bw_threshold = Black and white threshold
set-bw_threshold-hint = 0 makes everything white, 1 everything black.
set-vector_scan_density = Resolution for PDF pages (dots per inch)
set-annotation = Annotated sheets
set-annote_position = Scores of the questions
set-annote_position-margins = in the nearest margin
set-annote_position-margin = in one margin
set-annote_position-boxes = next to the boxes
set-annote_position-areas = where the source says
set-annote_position-nowhere = not written
set-annote_ecart = Distance to the boxes
set-verdict = Text at the top
set-verdict-hint = %s mark, %m highest mark, %S score, %M highest score, %(ID) name, %(column) column of the student list.
set-verdict_q = Text for each question
set-verdict_q-hint = Between double quotes. %s score and %m highest score.
set-verdict_qc = Text for a cancelled question
set-verdict_qc-hint = Between double quotes.
set-annote_chsign = Significant digits
set-annote_font_name = Font and size
set-annote_color = Color of the texts
set-annote_rtl = Written from right to left
set-symbol-none = nothing
set-symbol-circle = circle
set-symbol-mark = cross
set-symbol-box = box
set-symbole_1_1_type = Correct box, ticked
set-symbole_1_1_color = Its color
set-symbole_0_1_type = Wrong box, ticked
set-symbole_0_1_color = Its color
set-symbole_1_0_type = Correct box, not ticked
set-symbole_1_0_color = Its color
set-symbole_0_0_type = Wrong box, not ticked
set-symbole_0_0_color = Its color
set-symboles_trait = Line width
set-symboles_indicatives = Also mark the questions without a score
set-regroupement_type = Files
set-regroupement_type-each = one per student
set-regroupement_type-all = one for all students
set-modele_regroupement = File names
set-modele_regroupement-hint = (N) sheet number, (ID) name of the student, (column) column of the student list.
set-ascii_filenames = No accents in file names
set-regroupement_compose = Add the pages of the subject that have no boxes
set-add_corrected = Add the solution
set-embedded_format = Format of the scans
set-embedded_format-jpeg = JPEG
set-embedded_format-png = PNG
set-embedded_jpeg_quality = JPEG quality (1 to 100)
set-embedded_max_size = Largest scan
set-embedded_max_size-hint = Width x height, in pixels.
set-export = Exports
set-export_sort = Order
set-export_sort-name = name
set-export_sort-sheet = sheet number
set-export_sort-line = student list
set-export_sort-lowest = lowest mark first
set-export_sort-highest = highest mark first
set-export_include_abs = Add absent students
set-delimiteur_decimal = Decimal separator
set-delimiteur_decimal-comma = comma
set-delimiteur_decimal-point = point
set-export_ods_columns = Spreadsheet: columns about the student
set-export_ods_columns-hint = Separated by commas: student.copy (sheet), student.key (code), student.name, or columns of the student list.
set-flow-none = no
set-flow-horizontal = horizontal
set-flow-vertical = vertical
set-export_ods_stats = Spreadsheet: statistics of the questions
set-export_ods_statsindic = Spreadsheet: statistics of the questions without a score
set-export_ods_group = Spreadsheet: total of each group of questions
set-export_ods_group-none = no
set-export_ods_group-sum = score
set-export_ods_group-percentage = percentage
set-export_ods_groupsep = Separator of the groups
set-export_ods_groupsep-hint = With “:”, the question “algebra:sum” is in the group “algebra”.
set-export_ods_filter = Spreadsheet: add a filter
set-export_csv_columns = CSV: columns about the student
set-export_csv_separateur = CSV: separator
set-export_csv_separateur-semicolon = semicolon
set-export_csv_separateur-comma = comma
set-export_csv_separateur-tab = tab
set-export_csv_ticked = CSV: ticked boxes
set-export_csv_ticked-none = no
set-export_csv_ticked-digits = 0 and 1
set-export_csv_ticked-letters = letters
set-encodage_csv = CSV: encoding
set-export_ncols = PDF list: number of columns
set-export_pagesize = PDF list: paper
set-export_pagesize-a4 = A4
set-export_pagesize-a3 = A3
set-export_pagesize-letter = Letter
set-export_pagesize-legal = Legal

close = Close
step-settings = Settings: { $step }
order = Order
order-hint = Least sure first: to check first the pages whose reading is the least certain.
order-sheet = sheet number
order-doubt = least sure first
sensitivity = Boxes { $value }
sensitivity-hint = Sensitivity, as in AMC: 10 if the darkness of a box is just at the threshold, 0 if all the boxes are far from it. To check above { $limit }.
marks-error = Corners { $value }
marks-error-hint = Mean square error of the corner marks, as in AMC: large if the page is distorted or badly located. To check above { $limit }.
box-darkness = darkness { $value }
box-by-hand = corrected by hand
round-marks = Round the marks
round-step = to a multiple of
students-keys = ↑ and ↓ change the sheet. Type a name, then Enter to choose the first student found; Enter again goes to the next sheet.
settings-all = Show all the settings
set-students = Students
whole-error = Show the whole error

journal-title = Debugging
journal = Keep a debugging journal
journal-hint = It has each action and each error, with names of students and files, but never a password. It stays on this computer and is never attached to feedback.
journal-default = It is on by default in versions 0.x, to find the cause of a problem faster. Untick the box to stop it.
help-title = Help improve AMCv2
help-text = AMCv2 is still young. A problem, an idea? “Send feedback” prepares a message that you read again before publishing it on GitHub or copying it.
file-names = Names of the files: { $model }
annotate-question = { $count ->
    [one] { $count } annotated sheet is already there. Its PDF file will be replaced if it changed.
   *[other] { $count } annotated sheets are already there. The PDF files of those that changed will be replaced.
} The former version is not kept.
annotate-yes = Replace
names-missing = The name of the files, “{ $model }”, does not tell whose sheet it is.
names-add = Use { $model }: sheet number and name

subject-outdated = The source changed since these documents were made: make them again before you print.
prepare-again = Make the documents again
print-open = Print…
print-first-make = Make the documents first.
print-preview = Print preview
print-page = Sheet { $sheet }, page { $index } of { $count }
print-wrong-range = These sheet numbers are not in the subject.
print-no-sheet = This subject has no sheet to print.
print-system = Open the whole PDF
print-system-hint = To print it with the window of the system. Print it at 100%, without fitting it to the page.
mail-step-configure = Configuration
mail-step-check = Check
mail-step-send = Sending
mail-check = { $count ->
    [one] 1 email is ready. Nothing is sent yet.
   *[other] { $count } emails are ready. Nothing is sent yet.
}
mail-ready = { $count ->
    [one] 1 email to send, from { $sender }.
   *[other] { $count } emails to send, from { $sender }.
}
mail-back = Back
mail-next = Continue to the sending
mail-password-later = The password is asked at the last step.
mail-duration = { $minutes ->
    [one] The sending will take about 1 minute.
   *[other] The sending will take about { $minutes } minutes.
}
sheets-unnamed = { $count ->
    [one] 1 sheet has no student: the name of its file will only have its number. Associate it first in “Students”.
   *[other] { $count } sheets have no student: the names of their files will only have their numbers. Associate them first in “Students”.
}
feedback = Send feedback
feedback-public = GitHub issues are public: do not write the name of a student. The application sends nothing; you publish it yourself.
feedback-title = Title
feedback-text = What did you want to do, and what happened?
feedback-details = Technical information attached
feedback-details-hint = Version, system, last actions, durations and kinds of errors. No name, mark, file nor error message. You can change or erase everything.
feedback-issue = Open a GitHub issue
feedback-copy = Copy the feedback
feedback-issue-hint = The issue opens in your browser, already filled in; a GitHub account is needed to publish it. Without one, copy the feedback and send it to the person who gave you the application.
feedback-copied = The feedback is copied.
feedback-opened = The issue is open in your browser. Read it again, then publish it.
feedback-too-long = The text is too long to be filled in. It is copied: paste it in the issue that is open in your browser.
feedback-not-copied = The text could not be copied. Select it and copy it by hand.
marks-no-subject = Make the documents first, in “Subject”: the marks need the questions and the marking scale.

need-documents = First make the documents of the subject.
need-scans = First import scans.
need-marks = First compute the marks.
need-students = First associate the sheets with the students.
need-annotated = First annotate the sheets, in “Results”.
todo-subject = Choose the number of sheets, then make and print the documents.
todo-pages = Import the scanned sheets and check how they were read.
todo-marks = Compute the marks with the scale of the source.
todo-students = Find the student of each sheet.
todo-results = Export the marks and annotate the sheets.
todo-mail = Send each student the annotated sheet.
step-do = Continue here
step-locked = “{ $step }” cannot be opened yet. { $reason }
step-previous = Previous
step-next = Next: { $step }
overview-subject = { $sheets ->
    [one] { $sheets } sheet
   *[other] { $sheets } sheets
}, { $questions ->
    [one] { $questions } question
   *[other] { $questions } questions
}
overview-pages = { $count ->
    [one] { $count } page read
   *[other] { $count } pages read
}
overview-unrecognized = { $count ->
    [one] { $count } scan not recognized
   *[other] { $count } scans not recognized
}
overview-doubtful = { $count ->
    [one] { $count } doubtful page is not verified.
   *[other] { $count } doubtful pages are not verified.
}
overview-marks = { $count ->
    [one] { $count } mark computed
   *[other] { $count } marks computed
}
overview-students = { $count ->
    [one] { $count } sheet with a student
   *[other] { $count } sheets with a student
}
overview-results = { $count ->
    [one] { $count } annotated sheet
   *[other] { $count } annotated sheets
}
overview-mail = { $count ->
    [one] { $count } email sent
   *[other] { $count } emails sent
}
kept-warning = You are in the previous subject { $number }, not in the project. To mark its sheets, import their scans in the project instead: it gathers all the subjects.
kept-subjects-hint = There is no need to open them to mark: the scans of their sheets are imported in this project, with the others.
sheets-hint = Leave empty to use the number written in the source.
sheets-changed = { $count ->
    [one] The current documents have { $count } sheet: make them again.
   *[other] The current documents have { $count } sheets: make them again.
}
settings-in-pages = The number of sheets and the rounding of the marks are chosen directly in “Subject” and “Marks”.
filter-verified = Verified
filter-unverified = Not verified
state-verified = verified
verified-count = { $done ->
    [one] { $done } page verified out of { $count }
   *[other] { $done } pages verified out of { $count }
}
verify = Page verified
unverify = Not verified anymore
pages-keys = Arrows: previous or next page. V: page verified, then the next one to verify. Page Up and Page Down (fn ↑ and fn ↓ on a Mac): scroll. Tab then Space: tick a box.
mail-keys = ↑ and ↓ change the email.
mail-password-amc = that of AMC
mail-testing-server = Sending the test through { $host }… A server that does not answer is given up after 30 seconds.
mail-unknown-host = The server { $host } is not found. Check its name and your connection.
feedback-opened-not-copied = The issue is open in your browser, but the text is too long to be filled in and could not be copied. Select it here and copy it by hand.
guide = Guide
guide-off = Do not show again
guide-previous = Previous
guide-next = Next
guide-skip = Skip this screen
guide-end = Got it
guide-home-start = Welcome to AMCv2. A short guide explains each screen the first time you open it. The “Guide” button shows it again whenever you want.
guide-home-open = A project is a folder, which can be anywhere. Open those of AMC here: they work without a conversion, except very old ones, which the application offers to upgrade.
guide-home-new = To try without any risk, make a project from an example.
guide-home-help = A problem or an idea? “Send feedback” prepares the message for you. The debugging journal helps find the cause of a problem; you can turn it off here.
guide-overview-start = This screen shows the progress of the project. An exam takes six steps, in this order.
guide-overview-steps = A checked step already has data. A gray step waits for another one, and tells which.
guide-overview-next = This is the next thing to do.
guide-overview-again = You can also go from one step to another here, and go back at any time.
guide-subject-start = Step 1. Here, the source of the exam becomes documents to print: the subject and its solution.
guide-subject-source = The source contains the questions and the marking scale. If it is in Typst, “Edit the questions” changes it here. Otherwise, it opens in your editor; save it before you make the documents.
guide-subject-sheets = Each sheet has another order of the questions and answers, and its own number. Plan at least one sheet for each student.
guide-subject-make = Makes the documents, with LaTeX or Typst depending on the source. If there is already a subject, the application asks whether students received it: if so, keep it, and it can still be marked.
guide-subject-print = Check the preview, then print at the real size. Do not change the subject anymore once it is handed out.
guide-subject-settings = The wheel opens the settings of the step where you are.
guide-subject-next = When this is ready, “Next” opens the following step. If it is gray, the reason is written beside it.
guide-pages-start = Step 2. After the exam, import the scanned sheets, then check what the application read.
guide-pages-import = Choose the images or the PDF files of the scanner, in any order: each page is recognized by its number.
guide-pages-filters = Start with the “Doubtful” pages, whose reading is uncertain. “Missing” shows the pages that were not scanned.
guide-pages-list = The arrow keys go from one page to another. The higher the “Boxes” value, the closer a box is to the limit between ticked and empty.
guide-pages-page = A box that was read as ticked has a red outline, the others a blue one. Click a box to correct the reading; a blue dot marks what you changed.
guide-pages-verify = When the page is right, mark it as verified, or press V: the next one to verify appears.
guide-marks-start = Step 3. The marks come from the boxes that were read and from the scale of the source.
guide-marks-compute = To do again after each correction of a box; the application tells when the marks are out of date.
guide-marks-strategy = If you change the scale in the source after the exam, read it again here. The subject itself does not change.
guide-marks-rounding = The marks are rounded or not, as you prefer. The wheel above has the other choices, such as the highest mark.
guide-students-start = Step 4. Each sheet is associated with a student of your list.
guide-students-list = The list is a CSV file, with at least a name and an identifier for each student. A column of addresses will be used to send the sheets.
guide-students-associate = If the students coded their number on the sheet, the association is automatic. First choose the column and the code.
guide-students-check = Tick this box to see only the sheets that are left to associate.
guide-students-choice = Compare the written name and the chosen name. To change it, type a few letters then Enter.
guide-results-start = Step 5. The marks can be exported, and each sheet can be annotated.
guide-results-export = For a spreadsheet, a marks application, or to display.
guide-results-annotate = Makes a PDF for each sheet, with the right and wrong boxes and the mark. It must be done before sending emails.
guide-mail-start = Step 6. Each student receives the annotated sheet. Nothing leaves without your confirmation.
guide-mail-steps = Configure your account, read the emails, then first send a test to yourself.
mail-test-abandoned = The test was given up. If it had already left, you will still receive it.

updates = Updates
updates-automatic = Look for a new version once a day
updates-hint = The application asks GitHub for the number of the last version, and sends nothing else. Nothing is downloaded without your consent.
updates-look = Look now
updates-looking = Looking…
updates-none = You have the last version.
updates-found = Version { $version } is available.
updates-download = Download
updates-downloading = Download: { $percent }%
updates-ready = Version { $version } is ready. The application will start again.
updates-install = Install and restart
updates-working = Some work is running in a project: wait for its end to install.
updates-page = See the version on GitHub
updates-error = Cannot update: { $error }
updates-move = This application was opened from its disk image or from the downloads, and cannot replace itself. Move it to the Applications folder, then open it from there.
updates-unpublished = The files of the last version are not online yet. Look again later.
updates-connection = The connection was cut. Try again.

# Visual editor
edit-open = Edit the questions
edit-title = Questions of the subject
edit-save = Save
edit-undo = Undo
edit-redo = Redo
edit-saved = Everything is saved
edit-unsaved = Unsaved changes
edit-view-questions = Questions
edit-view-source = Source code
edit-leave = Save the changes before closing?
edit-discard = Do not keep them
edit-stay = Continue
edit-conflict = Another program has changed the file since it was opened.
edit-conflict-replace = Keep my version
edit-conflict-read = Read the file again
edit-forgotten = Some changes were not saved the last time.
edit-restore = Take them back
edit-problem = Line { $line }: { $message }
edit-settings = Settings of the subject
edit-lang = Language
edit-lang-fr = French
edit-lang-en = English
edit-lang-de = German
edit-lang-es = Spanish
edit-lang-it = Italian
edit-lang-pt = Portuguese
edit-lang-nl = Dutch
edit-page-columns = Columns of the page
edit-scoring = Scoring
edit-scoring-short = scoring
edit-scoring-single = Scoring, one correct answer
edit-scoring-multiple = Scoring, several correct answers
edit-scoring-default = default
edit-scoring-hint = As in AMC: “b=1,m=-0.5” gives 1 point for a correct answer and takes 0.5 off for a wrong one.
edit-answer-scoring = Scoring of this answer, for instance “-1”
edit-text = Text
edit-question-text = Text of the question
edit-answer = Answer { $number }
edit-answer-code = Answers written with code: change them in the source code
edit-answers-inside = The answers are in the text of the question: click on them to change them.
edit-good = Correct answer
edit-add-answer = Answer
edit-remove-answer = Remove the answer
edit-add-choice = Multiple choice question
edit-add-open = Open question
edit-add-number = Numeric answer
edit-multiple = Several answers may be correct
edit-in-order = Keep the order of the answers
edit-layout = Layout
edit-layout-list = one per line
edit-layout-line = on the same line
edit-layout-columns = { $count } columns
edit-group = Group
edit-group-none = none
edit-group-new = new group…
edit-group-name = group
edit-name = Name
edit-name-hint = Name of the question in the marks and the exports. The students do not see it.
edit-target = Number to find
edit-approx = Accepted difference
edit-approx-hint = Accepted difference with the number to find
edit-digits = Digits
edit-sign = Box for the sign
edit-lines = Lines to answer
edit-scores = Possible scores
edit-scores-hint = The boxes that the teacher ticks, for instance 0 ; 0.5 ; 1
edit-shuffle = The questions of the group “{ $group }” are shuffled for each sheet.
edit-insert = Here: the questions of the group “{ $group }”
edit-count = Number
edit-count-all = all
edit-duplicate = Duplicate
edit-remove = Remove
edit-up = Move up
edit-down = Move down
edit-tools = Style
edit-bold = Bold
edit-bold-letter = B
edit-italic = Italic
edit-italic-letter = I
edit-math = Formula
edit-math-hint = Notation of Typst: x^2, a/b, sqrt(2), pi, <=
edit-math-display = On its own line
edit-code = Typst code
edit-code-hint = For instance #image("map.png", width: 50%)
edit-done = Done
edit-preview = Preview
edit-preview-hint = Sheet 1. Click on a question to change it.
edit-preview-answers = Show the correct answers
edit-page = Page { $number }
edit-mistakes = The subject cannot be drawn. The page shown is the last correct one.
edit-show = Show
edit-error-same-name = Another question already has this name.
edit-error-no-name = A name is needed.
edit-error-not-a-number = This is not a number.
edit-error-unwritable = This code cannot be written here: a parenthesis, a bracket or a quote may be missing. The subject keeps the former text.
edit-error-shared = This question is tied to other ones in the source: move it in the source code.
edit-new-text = New text
edit-chip-name-field = Name field
edit-chip-student-code = Student number
edit-chip-answer-sheet = Answer sheet
