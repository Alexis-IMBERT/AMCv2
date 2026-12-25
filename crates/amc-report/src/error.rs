use std::path::PathBuf;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Project(#[from] amc_project::Error),
    #[error(transparent)]
    Association(#[from] amc_association::Error),
    #[error("cannot read the marks: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("cannot write {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("cannot make the spreadsheet: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("cannot read {path}: {reason}")]
    Read { path: PathBuf, reason: String },
    #[error("cannot make the PDF file: {0}")]
    Pdf(String),
    #[error("the positions of the boxes are unknown: prepare the subject first")]
    NoLayout,
    #[error("no font is installed for the texts")]
    NoFont,
    #[error("the subject does not say which student receives each sheet")]
    NoReceivers,
    #[error("no email address in the list of students")]
    NoAddresses,
    #[error("invalid email address: {0:?}")]
    InvalidAddress(String),
    #[error("cannot attach {0}: this file does not exist")]
    MissingAttachment(PathBuf),
    #[error("the program sendmail is not installed: use an SMTP server")]
    NoSendmail,
    #[error("AMC did not store the password of the SMTP server: give the server and its user")]
    NoPassword,
    #[error("the password would be sent without encryption: use TLS or STARTTLS")]
    VisiblePassword,
    #[error("no server is found with the name {0}: check it, and the network")]
    UnknownHost(String),
    #[error("cannot send the email: {0}")]
    Mail(String),
    #[error("cannot print with {program}: {reason}")]
    Print { program: String, reason: String },
    #[error("the command must be a program with the file to print as %f: {0:?}")]
    InvalidCommand(String),
    #[error("sheet {0} is not in the subject")]
    UnknownSheet(i64),
    #[error(
        "{0} exists and is not a printed sheet of this project: choose another folder, or replace it"
    )]
    OtherFile(PathBuf),
    #[error("{0} does not have all the sheets: prepare the subject again")]
    OtherSubject(PathBuf),
    #[error("no sheet was scanned")]
    NoSheets,
    #[error("there are no marks: compute them first")]
    NoMarks,
    #[error("the marks of subject {0} were computed with other options: compute the marks again")]
    OtherMarking(u32),
    #[error(
        "the students of subject {0} are identified with another column of the list: associate \
         its sheets again"
    )]
    OtherColumn(u32),
    #[error(
        "sheet {0} is in several subjects of the project: their marks cannot be brought together"
    )]
    SharedSheet(i64),
    #[error("cannot draw random numbers: {0}")]
    Random(String),
    #[error("too few anonymous identifiers are possible with {0:?}")]
    ShortIdentifiers(String),
    #[error("{0} has no column aID with the anonymous identifiers")]
    NoIdentifiers(PathBuf),
    #[error("{0} has no column with the name of a question")]
    NoQuestions(PathBuf),
    #[error("text encoding {0:?} is unknown or cannot be written")]
    Encoding(String),
    #[error("invalid value for option {name}: {value:?}")]
    InvalidOption { name: &'static str, value: String },
}
