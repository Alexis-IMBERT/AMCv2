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
error-name = A project cannot have this name. Avoid / \ : * ? " < > |, a dot at the start or at the end, and the names that Windows reserves, such as CON or NUL.
error-large = This archive is too large: its content must not exceed 1 GiB.
error-archive = This ZIP archive cannot be read. { $error }
error-several = Several files can be the source: leave only one at the first level of the archive. { $error }
error-source = This archive has no source: the .tex or .txt file must be at the first level, not in a subfolder.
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

tab-mail = Email
mail-account = Sending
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
mail-preview = To check before sending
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
print-stopped = The printing stopped at the sheet { $sheet }, which may be incomplete: { $error }
