open-project = Open a project
open-hint = Choose the folder of an existing AMC project. Opening it does not change it.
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

outdated = This project was made with an older version of AMC. It must be upgraded before anything else. A backup is made first. Older versions of AMC may then no longer open it.
upgrade = Upgrade the project
sheets = Sheets of the subject
questions = Questions
pages-read = Pages read
scans-unrecognized = Scans not recognized
marks-computed = Marks computed
students-associated = Sheets with a student

filter-all = All
filter-check = To check
filter-corrected = Corrected
filter-missing = Missing
import-scans = Import scans
import-hint = Images, PDF files or filled-in PDF forms. They are copied: the files do not change.
importing = Reading the scans…
import-result = { $read ->
    [one] 1 page read
   *[other] { $read } pages read
}, of which { $replaced } replaced; { $unrecognized } not recognized.
photocopies-question = Were some sheets photocopied, so that several students have the same sheet number?
photocopies-no = No, each sheet is different
photocopies-yes = Yes, some were photocopied
cancel = Cancel

source = Source file
open-source = Open the source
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
preparing = LaTeX is running…
strategy-error = The documents are made, but their scoring could not be read: { $error }
prepared = The documents are ready.
log = Output of LaTeX
commands-question = This source needs to run other programs on your computer. Accept only if you trust the person who wrote it.
commands-yes = Run these programs
captured-question = Scans were already read for this subject. A new subject erases them, with the marks. A backup of the databases is made first.
captured-yes = Erase the scans and the marks

no-page = No page here.
no-scan = No scan was read yet.
sheet = Sheet { $sheet }
page = page { $page }
state-corrected = corrected
state-doubtful = to check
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
read-strategy-hint = Reading the scoring again runs LaTeX, then computes the marks. It is useful if you changed the scoring after the exam.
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
