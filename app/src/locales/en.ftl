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
source-hint = A LaTeX (.tex) or AMC-TXT (.txt) file, or a ZIP archive if the source needs images or other files. It is copied to the project.
create-project = Create the project
cancel = Cancel
created-in = The project will be in { $path }.
error-there = This folder already exists and is not empty: choose another name.
error-name = A project cannot have this name. Avoid / \ : * ? " < > | and a dot at the start or at the end.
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
previous-question = There is already a subject. If students received it, keep it: their sheets can still be marked, and the new sheets get other numbers.
previous-yes = Replace it, no student has it
keep-subject = Keep it, students have it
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
