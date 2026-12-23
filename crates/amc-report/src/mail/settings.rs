use std::{path::PathBuf, time::Duration};

use amc_project::Project;

use crate::Language;

/// Files that the emails give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailKind {
    /// Annotated sheet of each student.
    Annotated,
    /// Printed sheet of the subject, when it was made for a given student.
    Subject,
}

/// Content of the emails, and who receives them.
///
/// In the subject and in the text, `%s`, `%m`, `%S` and `%M` are the mark, the
/// highest one and the same before the change of scale, `%n` is the name of
/// the exam, `%(ID)` is the name of the student and `%(column)` any column of
/// the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mailing {
    pub kind: MailKind,
    /// Such as `Zoé <zoe@example.org>`.
    pub sender: String,
    /// Column of the list of students with their addresses.
    pub column: Option<String>,
    /// Name of the exam.
    pub title: String,
    pub subject: String,
    pub text: String,
    /// Whether the text is in HTML.
    pub html: bool,
    /// Files that are added to each email.
    pub attachments: Vec<PathBuf>,
    /// Addresses that receive all the emails.
    pub cc: String,
    /// The same, but the students do not see them.
    pub bcc: String,
    /// Time between two emails: some servers refuse too many of them.
    pub delay: Duration,
    /// Whether to send the sheets that were sent before.
    pub again: bool,
    /// Whether to send the annotated sheets that are older than the marks or
    /// the associations.
    pub outdated: bool,
}

impl Mailing {
    /// Choices that AMC stores in the project, or in the preferences of the
    /// user.
    pub fn from_project(project: &Project, kind: MailKind, language: Language) -> Self {
        let options = project.options();
        let filled = |value: &&str| !value.is_empty();
        let group = match kind {
            MailKind::Annotated => "annotatedemail",
            MailKind::Subject => "subjectemail",
        };
        let texts = |name| options.group_texts(group, name).into_iter();
        let text = |name| texts(name).next().filter(filled);
        // A project from somebody else must not add a recipient.
        let general = |name| options.preferred(name).unwrap_or_default().trim();
        let (subject, content) = match (kind, language) {
            (MailKind::Annotated, Language::English) => (
                "Exam result",
                "Please find enclosed your annotated completed answer sheet.\nRegards.",
            ),
            (MailKind::Annotated, Language::French) => (
                "Résultat de l'examen",
                "Veuillez trouver ci-jointe votre copie corrigée.\nCordialement.",
            ),
            (MailKind::Subject, Language::English) => (
                "Exam question",
                "Please find enclosed your question sheet.\nRegards.",
            ),
            (MailKind::Subject, Language::French) => (
                "Votre sujet d'examen",
                "Veuillez trouver ci-joint votre sujet d'examen.\nCordialement.",
            ),
        };
        let attachments = texts("email_attachment").filter(filled);
        let attachments = attachments.map(|path| project.shortcuts().resolve(path));
        let title = ["nom_examen", "code_examen"];
        let title = title.into_iter().filter_map(|name| options.text(name));
        let title = title.filter(filled).map(str::to_owned).next();
        let delay = general("email_delay").replace(',', ".").parse().ok();
        let delay = delay.and_then(|delay| Duration::try_from_secs_f64(delay).ok());
        let directory = project.directory().file_name().unwrap_or_default();
        Self {
            kind,
            sender: general("email_sender").to_owned(),
            column: options.text("email_col").filter(filled).map(Into::into),
            title: title.unwrap_or_else(|| directory.to_string_lossy().into_owned()),
            subject: text("email_subject").unwrap_or(subject).into(),
            text: text("email_text").unwrap_or(content).into(),
            html: text("email_use_html").is_some_and(|value| value != "0"),
            attachments: attachments.collect(),
            cc: general("email_cc").to_owned(),
            bcc: general("email_bcc").to_owned(),
            delay: delay.unwrap_or_default(),
            again: false,
            outdated: false,
        }
    }
}
