//! Sends the annotated sheets or the subjects to the students, like `AMC-mailing`.

mod server;
mod settings;

use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::Read,
    ops::ControlFlow,
    path::{Path, PathBuf},
    thread::sleep,
    time::{SystemTime, UNIX_EPOCH},
};

use amc_association::{Stored, Students, associations};
use amc_project::{Module, Project, Subject};
use amc_scoring::Value;
use lettre::{
    Message,
    address::Envelope,
    message::{
        Attachment, Mailbox, Mailboxes, MultiPart, SinglePart,
        header::{ContentType, HeaderName, HeaderValue},
    },
};
use rusqlite::{Connection, params};
use serde::Serialize;

pub use server::{Security, Server, ServerSummary, Smtp};
pub use settings::{MailKind, Mailing};

use crate::{
    Error, Result, Settings,
    annotate::{files, texts, versions::Versions},
    marks::{Marks, Row, variable},
    print::{PRINTED, Registry},
    questions::code_values,
    topics,
};
use server::Transport;

/// Value of `mail_status` in the database.
const SENT: i64 = 1;
const FAILED: i64 = 100;

const STOPPED: &str = "the sending was stopped";
const CHANGED: &str = "the files of the project changed during the sending";

/// Digits of the marks in the texts.
const DIGITS: Option<usize> = Some(4);

/// How many annotated sheets were sent, for all the subjects of the project.
pub fn sent_sheets(project: &Project) -> Result<i64> {
    let mut count = 0;
    for subject in project.captured_subjects()? {
        if subject.module(Module::Report)?.is_some() {
            let sql = "SELECT COUNT(*) FROM report_student WHERE type=? AND mail_status=?";
            let key = [report_type(MailKind::Annotated), SENT];
            let db = subject.current(Module::Report)?;
            count += db.query_row(sql, key, |row| row.get::<_, i64>(0))?;
        }
    }
    Ok(count)
}

/// Emails to send, or the result of [`send`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Mails {
    pub sender: String,
    /// Other addresses that receive all the emails.
    pub cc: String,
    pub bcc: String,
    /// Column of the list of students with their addresses.
    pub column: String,
    /// Files that are added to each email.
    pub attachments: Vec<PathBuf>,
    pub mails: Vec<Mail>,
    pub not_sent: Vec<NotSent>,
    /// Why the last emails were not tried.
    pub stopped: Option<String>,
}

/// Email with the sheet of a student.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Mail {
    pub student: i64,
    pub copy: i64,
    /// Name of the student.
    pub name: String,
    pub to: String,
    pub subject: String,
    pub text: String,
    pub file: PathBuf,
    #[serde(flatten)]
    pub state: MailState,
    #[serde(skip)]
    identifier: String,
    /// When the file was registered in the project.
    #[serde(skip)]
    time: i64,
    /// Number of the subject, if it was kept after another one was made.
    #[serde(skip)]
    subject_number: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum MailState {
    Ready,
    Sent,
    Failed { reason: String },
}

/// Sheet that has no email.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NotSent {
    pub student: i64,
    pub copy: i64,
    #[serde(flatten)]
    pub reason: NotSentReason,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum NotSentReason {
    /// It was sent before.
    AlreadySent,
    /// Nobody in the list is associated with this sheet.
    UnknownStudent,
    /// The student has another sheet: one of them can be that of someone else.
    SeveralSheets,
    NoAddress,
    InvalidAddress {
        address: String,
    },
    NotAnnotated,
    /// Print the subject to files first.
    NotPrinted,
    /// The file was written again since the subject was printed, perhaps with
    /// that of another exam.
    Replaced,
    /// The marks, the associations, the list, the subject or the options changed
    /// since then: the file can have the name of another student.
    Outdated,
}

/// Prepares the emails without sending them, for all the sheets by default.
///
/// The annotated sheets are those of all the subjects. The subjects are those
/// of the current one: the others were handed out.
pub fn mails(
    project: &Project,
    settings: &Settings,
    mailing: &Mailing,
    sheets: Option<&[(i64, i64)]>,
) -> Result<Mails> {
    let list = Students::read(&settings.students)?;
    let column = column(&list, mailing)?;
    if let Some(missing) = mailing.attachments.iter().find(|file| !file.is_file()) {
        return Err(Error::MissingAttachment(missing.clone()));
    }
    let subjects = match mailing.kind {
        MailKind::Annotated => project.captured_subjects()?,
        MailKind::Subject => vec![Subject::Current(project)],
    };
    let mut mails = Mails {
        sender: mailing.sender.clone(),
        cc: mailing.cc.clone(),
        bcc: mailing.bcc.clone(),
        column,
        attachments: mailing.attachments.clone(),
        mails: Vec::new(),
        not_sent: Vec::new(),
        stopped: None,
    };
    for subject in &subjects {
        add_subject(&mut mails, subject, settings, mailing, &list, sheets)?;
    }
    if mailing.kind == MailKind::Annotated && !settings.students.several_sheets {
        leave_out_shared(&mut mails, project, settings)?;
    }
    Ok(mails)
}

/// Leaves out the sheets of the students who have several ones, unless this is
/// expected. AMC sends them all.
fn leave_out_shared(mails: &mut Mails, project: &Project, settings: &Settings) -> Result<()> {
    let mut students = settings.students.clone();
    if students.key.is_none() {
        students.key = Stored::read(project)?.key;
    }
    let sheets = associations(project, &students)?;
    let shared = sheets.into_iter().filter(|sheet| sheet.shared);
    let shared: HashSet<_> = shared.map(|sheet| (sheet.student, sheet.copy)).collect();
    let (left_out, ready) = std::mem::take(&mut mails.mails)
        .into_iter()
        .partition(|mail| shared.contains(&(mail.student, mail.copy)));
    mails.mails = ready;
    let left_out: Vec<Mail> = left_out;
    mails.not_sent.extend(left_out.iter().map(|mail| NotSent {
        student: mail.student,
        copy: mail.copy,
        reason: NotSentReason::SeveralSheets,
    }));
    Ok(())
}

/// Adds the emails for the sheets of a subject.
fn add_subject(
    mails: &mut Mails,
    project: &Subject,
    settings: &Settings,
    mailing: &Mailing,
    list: &Students,
    sheets: Option<&[(i64, i64)]>,
) -> Result<()> {
    let scoring = match mailing.kind {
        MailKind::Annotated => Some(project.current(Module::Scoring)?),
        MailKind::Subject => None,
    };
    let (rows, highest) = match &scoring {
        Some(scoring) => {
            let settings = Settings {
                absent: false,
                ..settings.clone()
            };
            let marks = Marks::read(project, &settings, false)?;
            (marks.rows, variable(scoring, "mark_max")?)
        }
        None => (receivers(project, settings, list)?, Value::Undef),
    };
    let files = Files::read(project, settings, mailing)?;

    for row in &rows {
        let Some(sheet) = row.sheet else { continue };
        if sheets.is_some_and(|sheets| !sheets.contains(&sheet)) {
            continue;
        }
        let ready = match recipient(row, &mails.column) {
            Ok(to) => files.find(sheet, mailing)?.map(|file| (to, file)),
            Err(reason) => Err(reason),
        };
        let (to, (file, time)) = match ready {
            Ok(ready) => ready,
            Err(reason) => {
                mails.not_sent.push(NotSent {
                    student: sheet.0,
                    copy: sheet.1,
                    reason,
                });
                continue;
            }
        };
        let codes = match &scoring {
            Some(scoring) => code_values(scoring, sheet)?,
            None => HashMap::new(),
        };
        let write = |model| {
            let code = |name: &str| codes.get(name).cloned().unwrap_or_default();
            texts::header_text(model, row, &highest, &mailing.title, code, DIGITS)
        };
        mails.mails.push(Mail {
            student: sheet.0,
            copy: sheet.1,
            name: row.name.clone(),
            to,
            subject: write(&mailing.subject).replace(['\r', '\n'], " "),
            text: write(&mailing.text),
            file,
            state: MailState::Ready,
            time,
            identifier: row.key.clone().unwrap_or_default(),
            subject_number: project.number(),
        });
    }
    Ok(())
}

/// Sends the emails of [`mails`], and writes in the project which ones were
/// accepted by the server. `progress` is called after each of them, and can stop
/// before the next one.
pub fn send(
    project: &Project,
    mailing: &Mailing,
    server: &Server,
    mut mails: Mails,
    mut progress: impl FnMut(&Mail) -> ControlFlow<()>,
) -> Result<Mails> {
    let headers = Headers::read(mailing)?;
    let attachments = mails.attachments.iter().map(|file| read(file));
    let attachments = attachments.collect::<Result<Vec<_>>>()?;
    // Nothing is sent if the result cannot be stored.
    let mut subjects = HashMap::new();
    for subject in project.subjects()? {
        let number = subject.number();
        if mails.mails.iter().any(|mail| mail.subject_number == number) {
            let db = subject.writable(Module::Report, &[])?;
            subjects.insert(number, (db, registry(&subject, mailing.kind)?));
        }
    }
    let transport = Transport::connect(server)?;
    let last = mails.mails.len().saturating_sub(1);
    for (index, mail) in mails.mails.iter_mut().enumerate() {
        if index > 0 {
            sleep(mailing.delay);
        }
        let message = message(&headers, mailing, mail, &attachments);
        let Some((db, registry)) = subjects.get(&mail.subject_number) else {
            mails.stopped = Some(CHANGED.into());
            break;
        };
        // The file was read just before: it can be that of another student if
        // the sheets were annotated again since the emails were prepared.
        if !is_current(db, registry.as_ref(), mailing.kind, mail)? {
            mails.stopped = Some(CHANGED.into());
            break;
        }
        let result = message.and_then(|message| {
            let sent = transport.send(&message);
            sent.map_err(Error::Mail)
        });
        mail.state = match result {
            Ok(()) => MailState::Sent,
            Err(error) => MailState::Failed {
                reason: error.to_string(),
            },
        };
        let stored = store(db, mailing.kind, mail)?;
        let next = progress(mail);
        if !stored {
            mails.stopped = Some(CHANGED.into());
            break;
        }
        if next.is_break() && index < last {
            mails.stopped = Some(STOPPED.into());
            break;
        }
        if matches!(mail.state, MailState::Failed { .. })
            && let Err(error) = transport.check()
        {
            mails.stopped = Some(error);
            break;
        }
    }
    Ok(mails)
}

/// Sends an email to its sender only, to try the server and see the result. The
/// project does not change.
pub fn send_test(mailing: &Mailing, server: &Server, mails: &Mails, mail: &Mail) -> Result<()> {
    let headers = Headers {
        cc: Vec::new(),
        bcc: Vec::new(),
        ..Headers::read(mailing)?
    };
    let attachments = mails.attachments.iter().map(|file| read(file));
    let attachments = attachments.collect::<Result<Vec<_>>>()?;
    let mail = Mail {
        to: mailing.sender.clone(),
        ..mail.clone()
    };
    let message = message(&headers, mailing, &mail, &attachments)?;
    let transport = Transport::connect(server)?;
    transport.send(&message).map_err(Error::Mail)
}

/// Column of the project, or the one with the most addresses.
fn column(list: &Students, mailing: &Mailing) -> Result<String> {
    if let Some(column) = &mailing.column {
        if !list.has_column(column) {
            return Err(amc_association::Error::UnknownColumn(column.clone()).into());
        }
        return Ok(column.clone());
    }
    let mut best = (0, None);
    for column in &list.columns {
        let values = list.students.iter().filter_map(|s| s.value(&column.name));
        let count = values.filter(|value| addresses(value).is_some()).count();
        if count > best.0 {
            best = (count, Some(column.name.clone()));
        }
    }
    best.1.ok_or(Error::NoAddresses)
}

fn recipient(row: &Row, column: &str) -> Result<String, NotSentReason> {
    let student = row.student.as_ref().ok_or(NotSentReason::UnknownStudent)?;
    let address = student.value(column).unwrap_or_default().trim();
    if address.is_empty() {
        Err(NotSentReason::NoAddress)
    } else if addresses(address).is_none() {
        Err(NotSentReason::InvalidAddress {
            address: address.into(),
        })
    } else {
        Ok(address.into())
    }
}

/// Reads one or more addresses, such as `Zoé <zoe@example.org>`.
fn addresses(text: &str) -> Option<Mailboxes> {
    let addresses: Mailboxes = text.trim().parse().ok()?;
    addresses.iter().next().is_some().then_some(addresses)
}

/// Students that the subject names, as rows without marks.
fn receivers(project: &Project, settings: &Settings, list: &Students) -> Result<Vec<Row>> {
    let key = list.key(&settings.students)?;
    let layout = project.current(Module::Layout)?;
    let mut statement = layout
        .prepare("SELECT student,id FROM layout_association WHERE id<>'' ORDER BY student")?;
    let rows = statement.query_map([], |row| {
        let identifier: String = row.get(1)?;
        let student = list.find(key, &identifier).cloned();
        Ok(Row {
            sheet: Some((row.get(0)?, 0)),
            name: student.as_ref().map_or("?".into(), |s| s.name.clone()),
            key: Some(identifier),
            student,
            version: None,
            mark: Value::Undef,
            total: Value::Undef,
            maximum: Value::Undef,
            creation: Value::Undef,
        })
    })?;
    let rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    if rows.is_empty() {
        return Err(Error::NoReceivers);
    }
    Ok(rows)
}

fn report_type(kind: MailKind) -> i64 {
    match kind {
        MailKind::Annotated => files::ANNOTATED,
        MailKind::Subject => PRINTED,
    }
}

struct Registered {
    file: String,
    time: i64,
    status: i64,
}

/// Files that can be sent.
struct Files {
    registered: HashMap<(i64, i64), Registered>,
    printed: Option<Registry>,
    /// Folder of the annotated sheets.
    directory: PathBuf,
    /// Older files are out of date.
    changed: i64,
    /// Topics of the annotated sheets.
    topics: Option<Versions>,
}

impl Files {
    fn read(project: &Project, settings: &Settings, mailing: &Mailing) -> Result<Self> {
        let list = settings.students.list.as_deref().map_or(0, files::seconds);
        let mut files = Self {
            registered: HashMap::new(),
            printed: registry(project, mailing.kind)?,
            directory: files::directory(project),
            changed: match mailing.kind {
                MailKind::Annotated => files::source_change(project)?.max(list),
                // The printed sheets are forgotten when the subject changes.
                MailKind::Subject => i64::MIN,
            },
            topics: match mailing.kind {
                MailKind::Annotated => Some(Versions::read(project, topics::version(project))?),
                MailKind::Subject => None,
            },
        };
        let db = match project.current(Module::Report) {
            Err(amc_project::Error::Missing(_)) => return Ok(files),
            db => db?,
        };
        let mut statement = db.prepare(
            "SELECT student,copy,file,IFNULL(timestamp,0),IFNULL(mail_status,0) \
             FROM report_student WHERE type=?",
        )?;
        let rows = statement.query_map([report_type(mailing.kind)], |row| {
            let registered = Registered {
                file: row.get(2)?,
                time: row.get(3)?,
                status: row.get(4)?,
            };
            Ok(((row.get(0)?, row.get(1)?), registered))
        })?;
        files.registered = rows.collect::<rusqlite::Result<_>>()?;
        Ok(files)
    }

    /// File of a sheet, with its time.
    fn find(
        &self,
        sheet: (i64, i64),
        mailing: &Mailing,
    ) -> Result<Result<(PathBuf, i64), NotSentReason>> {
        let missing = || match mailing.kind {
            MailKind::Annotated => NotSentReason::NotAnnotated,
            MailKind::Subject => NotSentReason::NotPrinted,
        };
        let Some(registered) = self.registered.get(&sheet) else {
            return Ok(Err(missing()));
        };
        let file = self.directory.join(&registered.file);
        let topics = self.topics.as_ref();
        let outdated = registered.time <= self.changed
            || topics.is_some_and(|topics| topics.changed(sheet, registered.time));
        let possible = match mailing.kind {
            MailKind::Annotated => is_name(&registered.file) && file.is_file(),
            // They can be in any folder.
            MailKind::Subject => Path::new(&registered.file).is_absolute() && is_pdf(&file),
        };
        Ok(if registered.status == SENT && !mailing.again {
            Err(NotSentReason::AlreadySent)
        } else if !possible {
            Err(missing())
        } else if is_replaced(self.printed.as_ref(), mailing.kind, &file, registered.time)? {
            Err(NotSentReason::Replaced)
        } else if outdated && !mailing.outdated {
            Err(NotSentReason::Outdated)
        } else {
            Ok((file, registered.time))
        })
    }
}

/// Fingerprints of the subjects. The annotated sheets do not have any.
fn registry(project: &Project, kind: MailKind) -> Result<Option<Registry>> {
    match kind {
        MailKind::Subject => Registry::read(project),
        MailKind::Annotated => Ok(None),
    }
}

/// Whether something else wrote the file of a subject. Its folder can be used by
/// several projects, unlike that of the annotated sheets.
fn is_replaced(printed: Option<&Registry>, kind: MailKind, file: &Path, time: i64) -> Result<bool> {
    if kind != MailKind::Subject {
        return Ok(false);
    }
    let same = match printed {
        Some(printed) => printed.is_same(file, Some(time))?,
        None => None,
    };
    // Only the date is known for the files that AMC printed.
    Ok(!same.unwrap_or_else(|| files::seconds(file) <= time))
}

/// Whether the content of a file is a PDF document: a project of someone else
/// must not send any file.
fn is_pdf(file: &Path) -> bool {
    let mut start = [0; 5];
    let read = File::open(file).and_then(|mut file| file.read_exact(&mut start));
    read.is_ok() && start == *b"%PDF-"
}

/// Whether this is the name of a file, and not a path to another folder: a
/// project of someone else must not send any file.
fn is_name(file: &str) -> bool {
    !file.contains('\\') && Path::new(file).file_name().is_some_and(|name| name == file)
}

/// What is the same in all the emails.
struct Headers {
    sender: Mailbox,
    cc: Vec<Mailbox>,
    bcc: Vec<Mailbox>,
}

impl Headers {
    fn read(mailing: &Mailing) -> Result<Self> {
        let invalid = |address: &str| Error::InvalidAddress(address.to_owned());
        let several = |text: &str| -> Result<_> {
            if text.trim().is_empty() {
                return Ok(Vec::new());
            }
            let addresses = addresses(text).ok_or_else(|| invalid(text))?;
            Ok(addresses.into_iter().collect())
        };
        let sender = mailing.sender.trim().parse();
        Ok(Self {
            sender: sender.map_err(|_| invalid(&mailing.sender))?,
            cc: several(&mailing.cc)?,
            bcc: several(&mailing.bcc)?,
        })
    }
}

fn message(
    headers: &Headers,
    mailing: &Mailing,
    mail: &Mail,
    attachments: &[(String, Vec<u8>)],
) -> Result<Message> {
    let to = addresses(&mail.to).ok_or_else(|| Error::InvalidAddress(mail.to.clone()))?;
    let everyone = to.iter().chain(&headers.cc).chain(&headers.bcc);
    let everyone = everyone.map(|mailbox| mailbox.email.clone()).collect();
    let envelope = Envelope::new(Some(headers.sender.email.clone()), everyone);
    let mut builder = Message::builder()
        .from(headers.sender.clone())
        .subject(&mail.subject)
        .date_now()
        .message_id(None)
        .user_agent("AMCv2".into())
        .raw_header(header("X-Project", &mailing.title))
        .raw_header(header("X-AMC-Student", &mail.identifier))
        .envelope(envelope.map_err(|error| Error::Mail(error.to_string()))?);
    for mailbox in to {
        builder = builder.to(mailbox);
    }
    for mailbox in &headers.cc {
        builder = builder.cc(mailbox.clone());
    }
    let text = if mailing.html {
        SinglePart::html(mail.text.clone())
    } else {
        SinglePart::plain(mail.text.clone())
    };
    let (_, sheet) = read(&mail.file)?;
    let name = match mailing.kind {
        MailKind::Annotated => "corrected.pdf",
        MailKind::Subject => "subject.pdf",
    };
    let sheet = Attachment::new(name.into()).body(sheet, content_type("pdf"));
    let mut parts = MultiPart::mixed().singlepart(text).singlepart(sheet);
    for (name, bytes) in attachments {
        let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
        let attachment = Attachment::new(name.clone());
        parts = parts.singlepart(attachment.body(bytes.clone(), content_type(extension)));
    }
    let message = builder.multipart(parts);
    message.map_err(|error| Error::Mail(error.to_string()))
}

fn header(name: &'static str, value: &str) -> HeaderValue {
    let value = value.replace(char::is_control, " ");
    HeaderValue::new(HeaderName::new_from_ascii_str(name), value)
}

fn content_type(extension: &str) -> ContentType {
    let name = match extension.to_ascii_lowercase().as_str() {
        "pdf" => "application/pdf",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "txt" => "text/plain",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "zip" => "application/zip",
        "odt" => "application/vnd.oasis.opendocument.text",
        "ods" => "application/vnd.oasis.opendocument.spreadsheet",
        _ => "application/octet-stream",
    };
    ContentType::parse(name).unwrap_or(ContentType::TEXT_PLAIN)
}

/// Name and content of a file.
fn read(file: &Path) -> Result<(String, Vec<u8>)> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let bytes = std::fs::read(file).map_err(|error| Error::Read {
        path: file.to_owned(),
        reason: error.to_string(),
    })?;
    Ok((name.into_owned(), bytes))
}

/// Whether the file of an email is still registered for the same sheet.
fn is_current(
    db: &Connection,
    printed: Option<&Registry>,
    kind: MailKind,
    mail: &Mail,
) -> Result<bool> {
    if is_replaced(printed, kind, &mail.file, mail.time)? {
        return Ok(false);
    }
    Ok(db.query_row(
        "SELECT EXISTS (SELECT 1 FROM report_student \
         WHERE type=? AND student=? AND copy=? AND IFNULL(timestamp,0)=?)",
        params![report_type(kind), mail.student, mail.copy, mail.time],
        |row| row.get(0),
    )?)
}

/// Returns whether the file is still the one that was sent.
fn store(db: &Connection, kind: MailKind, mail: &Mail) -> Result<bool> {
    let (status, reason) = match &mail.state {
        MailState::Failed { reason } => (FAILED, reason.as_str()),
        _ => (SENT, ""),
    };
    let time = SystemTime::now().duration_since(UNIX_EPOCH);
    let time = time.map_or(0, |time| time.as_secs() as i64);
    let count = db.execute(
        "UPDATE report_student SET mail_status=?,mail_message=?,mail_timestamp=? \
         WHERE type=? AND student=? AND copy=? AND IFNULL(timestamp,0)=?",
        params![
            status,
            reason,
            time,
            report_type(kind),
            mail.student,
            mail.copy,
            mail.time
        ],
    )?;
    Ok(count > 0)
}
