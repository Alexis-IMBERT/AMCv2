//! Sends the annotated sheets to the students, like `AMC-mailing`.

mod server;
mod settings;

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    thread::sleep,
    time::{SystemTime, UNIX_EPOCH},
};

use amc_association::Students;
use amc_project::{Module, Project};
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

pub use server::{Security, Server, Smtp};
pub use settings::Mailing;

use crate::{
    Error, Result, Settings,
    annotate::{files, texts},
    marks::{Marks, Row, variable},
    questions::code_values,
};
use server::Transport;

/// Value of `mail_status` in the database.
const SENT: i64 = 1;
const FAILED: i64 = 100;

/// Digits of the marks in the texts.
const DIGITS: Option<usize> = Some(4);

/// Emails to send, or the result of [`send`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Mails {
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
    NoAddress,
    InvalidAddress {
        address: String,
    },
    NotAnnotated,
    /// The marks, the associations, the list, the subject or the options changed
    /// since then: the file can have the name of another student.
    Outdated,
}

/// Prepares the emails without sending them, for all the sheets by default.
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
    let settings = Settings {
        absent: false,
        ..settings.clone()
    };
    let marks = Marks::read(project, &settings, false)?;
    let scoring = project.current(Module::Scoring)?;
    let highest = variable(&scoring, "mark_max")?;
    let annotated = annotated(project)?;
    let list = settings.students.list.as_deref().map_or(0, files::seconds);
    let changed = files::source_change(project)?.max(list);
    let directory = files::directory(project);

    let mut mails = Vec::new();
    let mut not_sent = Vec::new();
    for row in &marks.rows {
        let Some(sheet) = row.sheet else { continue };
        if sheets.is_some_and(|sheets| !sheets.contains(&sheet)) {
            continue;
        }
        let ready = recipient(row, &column).and_then(|to| {
            let known = annotated.get(&sheet);
            let known = known.filter(|known| is_name(&known.file));
            let known = known.ok_or(NotSentReason::NotAnnotated)?;
            let file = directory.join(&known.file);
            if known.status == SENT && !mailing.again {
                Err(NotSentReason::AlreadySent)
            } else if !file.is_file() {
                Err(NotSentReason::NotAnnotated)
            } else if known.time <= changed && !mailing.outdated {
                Err(NotSentReason::Outdated)
            } else {
                Ok((to, file, known.time))
            }
        });
        let (to, file, time) = match ready {
            Ok(ready) => ready,
            Err(reason) => {
                not_sent.push(NotSent {
                    student: sheet.0,
                    copy: sheet.1,
                    reason,
                });
                continue;
            }
        };
        let codes = code_values(&scoring, sheet)?;
        let write = |model| {
            let code = |name: &str| codes.get(name).cloned().unwrap_or_default();
            texts::header_text(model, row, &highest, &mailing.title, code, DIGITS)
        };
        mails.push(Mail {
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
        });
    }
    Ok(Mails {
        column,
        attachments: mailing.attachments.clone(),
        mails,
        not_sent,
        stopped: None,
    })
}

/// Sends the emails of [`mails`], and writes in the project which ones were
/// accepted by the server. `progress` is called after each of them.
pub fn send(
    project: &Project,
    mailing: &Mailing,
    server: &Server,
    mut mails: Mails,
    mut progress: impl FnMut(&Mail),
) -> Result<Mails> {
    let headers = Headers::read(mailing)?;
    let attachments = mails.attachments.iter().map(|file| read(file));
    let attachments = attachments.collect::<Result<Vec<_>>>()?;
    // Nothing is sent if the result cannot be stored.
    let db = project.writable(Module::Report, &[])?;
    let transport = Transport::connect(server)?;
    for (index, mail) in mails.mails.iter_mut().enumerate() {
        if index > 0 {
            sleep(mailing.delay);
        }
        let result = message(&headers, mailing, mail, &attachments).and_then(|message| {
            let sent = transport.send(&message);
            sent.map_err(Error::Mail)
        });
        mail.state = match result {
            Ok(()) => MailState::Sent,
            Err(error) => MailState::Failed {
                reason: error.to_string(),
            },
        };
        let stored = store(&db, mail)?;
        progress(mail);
        if !stored {
            mails.stopped = Some("the sheets were annotated again during the sending".into());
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

struct Annotated {
    file: String,
    time: i64,
    status: i64,
}

fn annotated(project: &Project) -> Result<HashMap<(i64, i64), Annotated>> {
    let db = match project.current(Module::Report) {
        Err(amc_project::Error::Missing(_)) => return Ok(HashMap::new()),
        db => db?,
    };
    let mut statement = db.prepare(
        "SELECT student,copy,file,IFNULL(timestamp,0),IFNULL(mail_status,0) \
         FROM report_student WHERE type=?",
    )?;
    let rows = statement.query_map([files::ANNOTATED], |row| {
        let annotated = Annotated {
            file: row.get(2)?,
            time: row.get(3)?,
            status: row.get(4)?,
        };
        Ok(((row.get(0)?, row.get(1)?), annotated))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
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
    let sheet = Attachment::new("corrected.pdf".into()).body(sheet, content_type("pdf"));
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

/// Returns whether the file is still the one that was sent.
fn store(db: &Connection, mail: &Mail) -> Result<bool> {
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
            files::ANNOTATED,
            mail.student,
            mail.copy,
            mail.time
        ],
    )?;
    Ok(count > 0)
}
