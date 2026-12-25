//! What is made from the marks of a project: CSV, ODS and PDF exports,
//! annotated sheets and their emails. Also prints the subject.

mod annotate;
mod csv;
mod error;
mod external;
mod list;
mod mail;
mod marks;
mod merged;
mod ods;
mod output;
mod print;
mod questions;
mod settings;
mod spreadsheet;
mod topics;

pub use annotate::{
    Annotated, Annotation, Anonymity, Anonymized, Color, Existing, Font, Position, Problem,
    ProblemKind, ScanFormat, Shape, Sheet, State, Symbol, Symbols, annotate, anonymize,
    existing_sheets,
};
pub use csv::export_csv;
pub use error::{Error, Result};
pub use external::{External, Score, forget_external, read_external};
pub use list::export_list;
pub use mail::{
    Mail, MailKind, MailState, Mailing, Mails, NotSent, NotSentReason, Security, Server,
    ServerSummary, Smtp, mails, send, send_test, sent_sheets,
};
pub use ods::export_ods;
pub use output::Report;
pub use print::{
    AnswerSheet, Destination, Printed, PrintedSheet, Printer, PrinterOption, Printing, Stopped,
    preferred_printer, print, printed_pages, printers,
};
pub use settings::{
    Csv, Flow, Format, GroupTotal, Language, List, Ods, Order, Paper, Settings, Ticked,
};
