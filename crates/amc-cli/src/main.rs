use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};

use amc_project::{Preferences, Project};
use clap::{Args, Parser, Subcommand, ValueEnum};

/// Auto Multiple Choice projects from the command line. Results are JSON.
#[derive(Parser)]
#[command(name = "amcv2", version)]
struct Cli {
    #[command(flatten)]
    user: User,
    #[command(subcommand)]
    command: Command,
}

/// The preferences of AMC are used for what the project does not choose.
#[derive(Args)]
struct User {
    /// Profile of AMC with the preferences to use, the last one by default
    #[arg(long, global = true)]
    profile: Option<String>,
    /// Do not use the preferences of AMC
    #[arg(long, global = true, conflicts_with = "profile")]
    no_preferences: bool,
}

impl User {
    fn preferences(&self) -> amc_project::Result<Option<Preferences>> {
        if self.no_preferences {
            return Ok(None);
        }
        Preferences::of_user(self.profile.as_deref())
    }

    fn open(&self, project: &Path) -> amc_project::Result<Project> {
        let project = Project::open(project)?;
        Ok(match self.preferences()? {
            Some(preferences) => project.with_preferences(preferences),
            None => project,
        })
    }
}

#[derive(Subcommand)]
enum Command {
    /// Describe a project without modifying it
    Info { project: PathBuf },
    /// Upgrade databases written by an older AMC, after a backup
    Upgrade { project: PathBuf },
    /// Compute the marks, with the options of the project
    Mark { project: PathBuf },
    /// Bring together the pages that have the same code, then compute the marks
    ///
    /// This is for subjects with a code on each page (`\\AMCcodeGrid[multi]`).
    Gather {
        project: PathBuf,
        /// If a page was scanned again with the same code, delete the former one
        #[arg(long)]
        replace: bool,
    },
    /// Read scans, one page per file, with the options of the project
    ///
    /// Files that are upside down are turned: work on copies.
    Capture {
        project: PathBuf,
        #[arg(required = true)]
        scans: Vec<PathBuf>,
        #[command(flatten)]
        options: CaptureOptions,
    },
    /// Read any files: images, PDF scans, PDF forms
    ///
    /// The pages are copied to the project, so the files do not change.
    Import {
        project: PathBuf,
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Password of the PDF files
        #[arg(long)]
        pdf_password: Option<String>,
        /// Pixels per inch for PDF pages that are not images
        #[arg(long, value_parser = clap::value_parser!(u32).range(72..=1200))]
        pdf_density: Option<u32>,
        #[command(flatten)]
        options: CaptureOptions,
    },
    /// Make a project from an example, a source or a ZIP archive
    Create {
        /// Folder of the project, which must not exist
        project: PathBuf,
        #[command(flatten)]
        origin: Origin,
    },
    /// Show the examples that can start a project
    Models,
    /// Make the documents with LaTeX, and store the layout of the subject
    Prepare {
        project: PathBuf,
        /// Do not make the solution. The previous one is removed
        #[arg(long)]
        no_solution: bool,
        /// Do not make the catalog of questions. The previous one is removed
        #[arg(long)]
        no_catalog: bool,
        /// Make the sheets of the students with the correct answers. Without
        /// this option, the previous ones are removed
        #[arg(long)]
        individual_solution: bool,
        /// Erase the scans and marks that were already read, after a backup
        #[arg(long)]
        erase_captures: bool,
        /// Keep the previous subject, whose sheets were handed out, with its
        /// scans and marks. The new sheets get the next numbers
        #[arg(long, conflicts_with = "erase_captures")]
        keep_previous: bool,
        #[command(flatten)]
        options: LatexOptions,
    },
    /// Write the source in Typst, next to the original one, which does not change.
    ///
    /// The result lists the passages to read again. The sheets of the new subject
    /// have another layout: those that were printed must be read with the original one.
    Convert {
        project: PathBuf,
        #[command(flatten)]
        options: LatexOptions,
    },
    /// Use another source of the project, such as its translation
    ///
    /// Without a name, lists these sources.
    UseSource {
        project: PathBuf,
        name: Option<String>,
    },
    /// Read the scoring strategies again, after a change in the source
    UpdateStrategy {
        project: PathBuf,
        /// The source that made the sheets has another name now
        #[arg(long)]
        renamed: bool,
        #[command(flatten)]
        options: LatexOptions,
    },
    /// Store the files that LaTeX wrote with the subject
    ReadLatex {
        project: PathBuf,
        #[command(flatten)]
        files: LatexFiles,
    },
    /// Show the list of students and the columns that can identify them
    Students {
        project: PathBuf,
        #[command(flatten)]
        options: StudentOptions,
    },
    /// Associate the sheets with the students, from the codes on the sheets
    ///
    /// Compute the marks first. What was chosen by hand does not change.
    Associate {
        project: PathBuf,
        #[command(flatten)]
        options: StudentOptions,
        /// Name of the code, or "<preassoc>" for sheets printed with names
        #[arg(long)]
        code: Option<String>,
    },
    /// Show the pages that were read, those that are missing and the scans that
    /// were not recognized
    Pages { project: PathBuf },
    /// Show the boxes of a page
    Boxes {
        project: PathBuf,
        /// Sheet and page, such as 12/1, or 12/1:3 for a photocopy
        #[arg(value_parser = sheet_page)]
        page: amc_omr::SheetPage,
    },
    /// Choose by hand which boxes of a page are ticked
    Tick {
        project: PathBuf,
        /// Sheet and page, such as 12/1, or 12/1:3 for a photocopy
        #[arg(value_parser = sheet_page)]
        page: amc_omr::SheetPage,
        /// Boxes to tick, such as 4.2 for the second answer of question 4. All
        /// others are left empty
        #[arg(value_parser = answer_box)]
        boxes: Vec<(i64, i64)>,
        /// Go back to what was read on the scan
        #[arg(long, conflicts_with = "boxes")]
        undo: bool,
    },
    /// Show the student of each scanned sheet
    Associations {
        project: PathBuf,
        #[command(flatten)]
        options: StudentOptions,
    },
    /// Choose the student of a sheet by hand
    SetAssociation {
        project: PathBuf,
        /// Number of the sheet, such as 12, or 12:3 for a photocopy
        #[arg(value_parser = sheet)]
        sheet: (i64, i64),
        #[command(flatten)]
        target: Target,
        #[command(flatten)]
        options: StudentOptions,
    },
    /// Write the marks to a spreadsheet or a CSV file, with the options of the
    /// project
    Export {
        project: PathBuf,
        /// That of the file to write by default, or that of the project
        #[arg(short, long)]
        format: Option<Format>,
        /// File to write, in the "exports" folder of the project by default
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Language of the titles, that of the system by default
        #[arg(long)]
        language: Option<Language>,
        #[command(flatten)]
        options: StudentOptions,
    },
    /// Write the sheets of the students with their scores, as PDF files, with
    /// the options of the project
    ///
    /// Compute the marks first.
    Annotate {
        project: PathBuf,
        /// Sheets to annotate, such as 12, or 12:3 for a photocopy. All by
        /// default
        #[arg(long = "sheet", value_parser = sheet)]
        sheets: Vec<(i64, i64)>,
        /// What to do with the files that are already there
        #[arg(long)]
        existing: Option<Existing>,
        /// Make one file for all the sheets
        #[arg(long)]
        single_file: Option<bool>,
        /// Language of the texts, that of the system by default
        #[arg(long)]
        language: Option<Language>,
        #[command(flatten)]
        options: StudentOptions,
    },
    /// Write the sheets without the name of the student, in the folder anonymous
    ///
    /// This is for the questions without boxes: fill external.csv with their
    /// scores, then read it with the command external.
    Anonymize {
        project: PathBuf,
        /// Sheets, such as 12, or 12:3 for a photocopy. All by default
        #[arg(long = "sheet", value_parser = sheet)]
        sheets: Vec<(i64, i64)>,
        /// Model of the identifiers, edddds by default: l is a letter, d a digit, e a digit other
        /// than 0, s and n a letter and a digit to check the others
        #[arg(long)]
        model: Option<String>,
        /// Text at the top of the pages, where %(aID) is the identifier
        #[arg(long)]
        header: Option<String>,
        /// Write the text on the first page only
        #[arg(long)]
        first_page: bool,
        /// Also write the sheets with a scan that is not located, where the
        /// name may be visible
        #[arg(long)]
        unlocated: bool,
        /// What to do with the files that are already there. Those in which
        /// somebody wrote are only replaced with "replace"
        #[arg(long, default_value = "update")]
        existing: Existing,
        #[command(flatten)]
        options: StudentOptions,
    },
    /// Read the scores of the questions without boxes, then compute the marks
    External {
        project: PathBuf,
        /// CSV file with a column aID and a column for each question
        #[arg(required_unless_present = "delete")]
        scores: Option<PathBuf>,
        /// Replace the scores that were read before
        #[arg(long, conflicts_with = "delete")]
        replace: bool,
        /// Delete all these scores instead
        #[arg(long, conflicts_with = "scores")]
        delete: bool,
    },
    /// Print the sheets of the subject one by one
    ///
    /// Files made for given students can then be sent with mail --subjects.
    Print(Box<PrintOptions>),
    /// Show the printers of this computer and their options
    Printers,
    /// Send the annotated sheets to the students by email
    ///
    /// Without --send, only show the emails. The sheets that were sent before
    /// are left out.
    Mail(Box<MailOptions>),
    /// Draw how a scan is understood, to find out why it is not recognized
    Diagnose {
        project: PathBuf,
        scan: PathBuf,
        /// PNG image to write
        output: PathBuf,
        #[command(flatten)]
        options: CaptureOptions,
    },
}

/// Settings that replace those of the project.
#[derive(Args)]
struct StudentOptions {
    /// List of students: a CSV file
    #[arg(long)]
    list: Option<PathBuf>,
    /// Column of the list that identifies the students
    #[arg(long)]
    key: Option<String>,
    /// Whether a student can have several sheets
    #[arg(long)]
    several_sheets: Option<bool>,
}

impl StudentOptions {
    fn settings(self, project: &Project) -> amc_association::Settings {
        let mut settings = amc_association::Settings::from_project(project);
        settings.list = self.list.or(settings.list);
        settings.key = self.key.or(settings.key);
        settings.several_sheets = self.several_sheets.unwrap_or(settings.several_sheets);
        settings
    }
}

#[derive(Args)]
#[group(required = true, multiple = false)]
struct Target {
    /// Identifier of the student in the list
    #[arg(long)]
    student: Option<String>,
    /// The student is not in the list
    #[arg(long)]
    unknown: bool,
    /// Go back to the automatic association
    #[arg(long)]
    automatic: bool,
}

impl From<Target> for amc_association::Target {
    fn from(target: Target) -> Self {
        match target.student {
            Some(identifier) => Self::Student(identifier),
            None if target.unknown => Self::Unknown,
            None => Self::Automatic,
        }
    }
}

#[derive(Args)]
#[group(required = true, multiple = false)]
struct Origin {
    /// Name of an example: see the command models
    #[arg(long)]
    model: Option<String>,
    /// Source (.tex, .typ or .txt), or ZIP archive of all its files. They are copied
    #[arg(long)]
    file: Option<PathBuf>,
}

fn sheet(text: &str) -> Result<(i64, i64), std::num::ParseIntError> {
    let (student, copy) = text.split_once(':').unwrap_or((text, "0"));
    Ok((student.parse()?, copy.parse()?))
}

fn sheet_page(text: &str) -> Result<amc_omr::SheetPage, String> {
    let (page, copy) = text.split_once(':').unwrap_or((text, "0"));
    let (student, page) = page.split_once('/').ok_or("expected SHEET/PAGE")?;
    let number = |text: &str| text.parse().map_err(|error| format!("{text:?}: {error}"));
    Ok(amc_omr::SheetPage {
        page: amc_omr::Page {
            student: number(student)?,
            page: number(page)?,
        },
        copy: number(copy)?,
    })
}

fn answer_box(text: &str) -> Result<(i64, i64), String> {
    let (question, answer) = text.split_once('.').ok_or("expected QUESTION.ANSWER")?;
    let number = |text: &str| text.parse().map_err(|error| format!("{text:?}: {error}"));
    Ok((number(question)?, number(answer)?))
}

fn thresholds(project: &Project) -> amc_scoring::Result<amc_omr::Thresholds> {
    let settings = amc_scoring::Settings::from_options(project.options())?;
    Ok(amc_omr::Thresholds {
        low: settings.threshold,
        high: settings.threshold_up,
    })
}

#[derive(Args)]
struct LatexOptions {
    /// LaTeX engine, such as "xelatex" or "latex+dvipdfmx"
    #[arg(long)]
    engine: Option<String>,
    /// Number of sheets, or 0 for the number written in the source
    #[arg(long)]
    sheets: Option<u32>,
    /// Language of the texts that an AMC-TXT source does not give, that of
    /// the system by default
    #[arg(long)]
    language: Option<Language>,
    /// Options added to those of the LaTeX package
    #[arg(long)]
    package_options: Option<String>,
    /// Accept programs that can run others or write any file, such as
    /// lualatex, latexmk or a preprocessor: only for projects that you trust
    #[arg(long)]
    allow_commands: bool,
}

#[derive(Args)]
struct MailOptions {
    project: PathBuf,
    /// Send the sheets of the subject, before the exam. They must be made for
    /// given students, and printed to files
    #[arg(long)]
    subjects: bool,
    /// Send the emails
    #[arg(long)]
    send: bool,
    /// Address of the sender, such as "Zoé <zoe@example.org>". That of the
    /// preferences by default
    #[arg(long)]
    from: Option<String>,
    /// Sheets to send, such as 12, or 12:3 for a photocopy. All by default
    #[arg(long = "sheet", value_parser = sheet)]
    sheets: Vec<(i64, i64)>,
    /// Column of the list of students with their addresses
    #[arg(long)]
    column: Option<String>,
    /// Subject of the emails, that of the project by default
    #[arg(long)]
    subject: Option<String>,
    /// File with the text of the emails, that of the project by default
    #[arg(long)]
    text: Option<PathBuf>,
    /// Whether the text is in HTML
    #[arg(long)]
    html: Option<bool>,
    /// File to add to each email, with those of the project
    #[arg(long = "attach")]
    attachments: Vec<PathBuf>,
    /// Addresses that also receive each email
    #[arg(long)]
    cc: Option<String>,
    /// The same, hidden from the students
    #[arg(long)]
    bcc: Option<String>,
    /// Seconds between two emails
    #[arg(long)]
    delay: Option<u32>,
    /// Also send the sheets that were sent before
    #[arg(long)]
    again: bool,
    /// Also send the files that are older than the marks or the associations.
    /// They can have the name of another student
    #[arg(long)]
    outdated: bool,
    /// SMTP server. By default, that of the preferences, or the program
    /// sendmail of this computer
    #[arg(long)]
    smtp: Option<String>,
    #[arg(long, requires = "smtp")]
    port: Option<u16>,
    #[arg(long, requires = "smtp", default_value = "starttls")]
    security: Security,
    /// Name for the SMTP server. The password is the variable
    /// AMCV2_SMTP_PASSWORD, or the first line of --password-file
    #[arg(long, requires = "smtp")]
    user: Option<String>,
    #[arg(long, requires = "user")]
    password_file: Option<PathBuf>,
    /// Path of the program sendmail
    #[arg(long, conflicts_with = "smtp")]
    sendmail: Option<PathBuf>,
    /// Language of the default texts, that of the system by default
    #[arg(long)]
    language: Option<Language>,
    #[command(flatten)]
    students: StudentOptions,
}

/// Encryption of the connection to the SMTP server.
#[derive(Clone, Copy, ValueEnum)]
enum Security {
    None,
    Tls,
    Starttls,
}

/// Emails, and the server that sends them.
#[derive(serde::Serialize)]
struct Mailed {
    /// Profile of AMC that was read.
    preferences: Option<PathBuf>,
    server: amc_report::ServerSummary,
    #[serde(flatten)]
    mails: amc_report::Mails,
}

impl MailOptions {
    /// Without `--send`, the server is only shown: the password is not needed.
    fn server(
        &self,
        user: &User,
        project: &Project,
    ) -> Result<amc_report::Server, Box<dyn std::error::Error>> {
        let Some(host) = &self.smtp else {
            if self.sendmail.is_some() {
                return Ok(amc_report::Server::Sendmail(self.sendmail.clone()));
            }
            let password = user.preferences()?.and_then(|p| p.smtp_password());
            let password = password.or_else(|| (!self.send).then(String::new));
            return Ok(amc_report::Server::from_project(project, password)?);
        };
        let password = || -> Result<_, Box<dyn std::error::Error>> {
            if !self.send {
                return Ok(String::new());
            }
            let Some(file) = &self.password_file else {
                let password = std::env::var("AMCV2_SMTP_PASSWORD");
                return Ok(password.map_err(|_| "no password for the SMTP server")?);
            };
            let content = std::fs::read_to_string(file)?;
            Ok(content.lines().next().unwrap_or_default().to_owned())
        };
        let user = match &self.user {
            Some(user) => Some((user.clone(), password()?)),
            None => None,
        };
        Ok(amc_report::Server::Smtp(amc_report::Smtp {
            host: host.clone(),
            port: self.port,
            security: match self.security {
                Security::None => amc_report::Security::None,
                Security::Tls => amc_report::Security::Tls,
                Security::Starttls => amc_report::Security::StartTls,
            },
            user,
        }))
    }

    fn run(self, user: &User) -> Result<Mailed, Box<dyn std::error::Error>> {
        let project = user.open(&self.project)?;
        let server = self.server(user, &project)?;
        let preferences = user.preferences()?.map(|p| p.path().to_owned());
        let mailed = |mails| Mailed {
            preferences,
            server: server.summary(),
            mails,
        };
        let mut settings = amc_report::Settings::from_project(&project)?;
        settings.students = self.students.settings(&project);
        let language = self.language.unwrap_or_else(Language::of_system).into();
        let kind = match self.subjects {
            true => amc_report::MailKind::Subject,
            false => amc_report::MailKind::Annotated,
        };
        let mut mailing = amc_report::Mailing::from_project(&project, kind, language);
        mailing.sender = self.from.clone().unwrap_or(mailing.sender);
        if self.send && mailing.sender.is_empty() {
            return Err("give the address of the sender with --from".into());
        }
        mailing.column = self.column.clone().or(mailing.column);
        mailing.subject = self.subject.clone().unwrap_or(mailing.subject);
        if let Some(text) = &self.text {
            mailing.text = std::fs::read_to_string(text)?;
        }
        mailing.html = self.html.unwrap_or(mailing.html);
        mailing.attachments.extend(self.attachments.iter().cloned());
        mailing.cc = self.cc.clone().unwrap_or(mailing.cc);
        mailing.bcc = self.bcc.clone().unwrap_or(mailing.bcc);
        if let Some(delay) = self.delay {
            mailing.delay = std::time::Duration::from_secs(delay.into());
        }
        mailing.again = self.again;
        mailing.outdated = self.outdated;
        let sheets = (!self.sheets.is_empty()).then_some(self.sheets.as_slice());
        let mails = amc_report::mails(&project, &settings, &mailing, sheets)?;
        if !self.send || mails.mails.is_empty() {
            return Ok(mailed(mails));
        }
        let progress = |mail: &amc_report::Mail| {
            let state = match &mail.state {
                amc_report::MailState::Failed { reason } => reason,
                _ => "ok",
            };
            eprintln!("{}: {state}", mail.to);
            std::ops::ControlFlow::Continue(())
        };
        let sent = amc_report::send(&project, &mailing, &server, mails, progress)?;
        Ok(mailed(sent))
    }
}

#[derive(Args)]
struct PrintOptions {
    project: PathBuf,
    #[command(flatten)]
    destination: PrintDestination,
    /// Option of the printer, such as number-up=2. See the command printers
    #[arg(long = "option", value_parser = printer_option, conflicts_with_all = ["folder", "command"])]
    options: Vec<(String, String)>,
    /// Sheets to print, such as 12 or 3-10. All by default
    #[arg(long = "sheet", value_parser = sheet_range)]
    sheets: Vec<std::ops::RangeInclusive<i64>>,
    /// What to do with the pages where the students answer
    #[arg(long)]
    answer_sheet: Option<AnswerSheet>,
    /// Replace the files of the folder that this project did not print. They
    /// can be the sheets of another exam
    #[arg(long, requires = "folder")]
    replace: bool,
    /// Start of the names of the files, that of the project by default
    #[arg(long)]
    prefix: Option<String>,
    /// Language of the names of the files, that of the system by default
    #[arg(long)]
    language: Option<Language>,
    #[command(flatten)]
    students: StudentOptions,
}

#[derive(Args)]
#[group(required = true, multiple = false)]
struct PrintDestination {
    /// Write a PDF file for each sheet in this folder
    #[arg(long)]
    folder: Option<PathBuf>,
    /// Print with this printer. By default, use that of the preferences with
    /// its options, or that of the system. Both sides are used, unless --option
    /// sides=one-sided is given
    #[arg(long, num_args = 0..=1)]
    printer: Option<Option<String>>,
    /// Print with a program, such as "lpr %f". %f is the file and %e the number
    /// of the sheet
    #[arg(long)]
    command: Option<String>,
}

#[derive(Clone, Copy, ValueEnum)]
enum AnswerSheet {
    /// Keep the order of the subject
    Standard,
    /// Print them first
    First,
    /// Print them separately
    Separate,
}

fn printer_option(text: &str) -> Result<(String, String), &'static str> {
    let (name, value) = text.split_once('=').ok_or("write NAME=VALUE")?;
    Ok((name.to_owned(), value.to_owned()))
}

fn sheet_range(text: &str) -> Result<std::ops::RangeInclusive<i64>, std::num::ParseIntError> {
    let (first, last) = text.split_once('-').unwrap_or((text, text));
    Ok(first.parse()?..=last.parse()?)
}

impl PrintOptions {
    fn run(self, user: &User) -> Result<amc_report::Printed, Box<dyn std::error::Error>> {
        let project = user.open(&self.project)?;
        let destination = match self.destination {
            PrintDestination {
                folder: Some(folder),
                ..
            } => amc_report::Destination::Folder {
                path: folder,
                replace: self.replace,
            },
            PrintDestination {
                command: Some(command),
                ..
            } => amc_report::Destination::Command(command),
            PrintDestination { printer, .. } => {
                let mut options = self.options;
                let mut name = printer.flatten();
                if name.is_none()
                    && let Some((preferred, chosen)) = amc_report::preferred_printer(&project)
                {
                    let given: Vec<_> = options.iter().map(|(name, _)| name.clone()).collect();
                    options.extend(chosen.into_iter().filter(|(name, _)| !given.contains(name)));
                    name = Some(preferred);
                }
                if !options.iter().any(|(name, _)| name == "sides") {
                    options.push(("sides".into(), "two-sided-long-edge".into()));
                }
                amc_report::Destination::Printer { name, options }
            }
        };
        let language = self.language.unwrap_or_else(Language::of_system).into();
        let mut printing = amc_report::Printing::from_project(&project, destination, language);
        if !self.sheets.is_empty() {
            printing.sheets = Some(self.sheets.into_iter().flatten().collect());
        }
        printing.answer_sheet = match self.answer_sheet {
            None => printing.answer_sheet,
            Some(AnswerSheet::Standard) => amc_report::AnswerSheet::Standard,
            Some(AnswerSheet::First) => amc_report::AnswerSheet::First,
            Some(AnswerSheet::Separate) => amc_report::AnswerSheet::Separate,
        };
        printing.prefix = self.prefix.unwrap_or(printing.prefix);
        printing.students = self.students.settings(&project);
        let printed = amc_report::print(&project, &printing, |sheet| {
            eprintln!("sheet {}: ok", sheet.student);
            std::ops::ControlFlow::Continue(())
        })?;
        Ok(printed)
    }
}

/// What to do with the files that are already there.
#[derive(Clone, Copy, ValueEnum)]
enum Existing {
    Replace,
    /// Replace those that are older than the marks
    Update,
    Keep,
}

impl From<Existing> for amc_report::Existing {
    fn from(existing: Existing) -> Self {
        match existing {
            Existing::Replace => Self::Replace,
            Existing::Update => Self::Update,
            Existing::Keep => Self::Keep,
        }
    }
}

/// Kind of file for the marks.
#[derive(Clone, Copy, clap::ValueEnum)]
enum Format {
    Csv,
    Ods,
    /// Names and marks, to print
    Pdf,
}

impl Format {
    fn of_file(file: &Path) -> Option<Self> {
        clap::ValueEnum::from_str(file.extension()?.to_str()?, true).ok()
    }

    fn of_project(project: &Project) -> Option<Self> {
        Some(match amc_report::Format::from_project(project)? {
            amc_report::Format::Csv => Self::Csv,
            amc_report::Format::Ods => Self::Ods,
            amc_report::Format::List => Self::Pdf,
        })
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum Language {
    En,
    Fr,
}

impl Language {
    fn of_system() -> Self {
        let mut locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(|name| std::env::var(name).ok());
        match locale.find(|locale| !locale.is_empty()) {
            Some(locale) if locale.starts_with("fr") => Self::Fr,
            _ => Self::En,
        }
    }
}

impl From<Language> for amc_report::Language {
    fn from(language: Language) -> Self {
        match language {
            Language::En => Self::English,
            Language::Fr => Self::French,
        }
    }
}

impl LatexOptions {
    fn settings(self, project: &Project) -> amc_latex::Result<amc_latex::Settings> {
        let mut settings = amc_latex::Settings::from_project(project)?;
        if let Some(engine) = self.engine {
            settings.engine = amc_latex::Engine::new(&engine);
        }
        settings.sheets = self.sheets.unwrap_or(settings.sheets);
        settings.language = match self.language.unwrap_or_else(Language::of_system) {
            Language::En => amc_latex::Language::English,
            Language::Fr => amc_latex::Language::French,
        };
        settings.package_options = self.package_options.unwrap_or(settings.package_options);
        settings.allow_commands = self.allow_commands;
        Ok(settings)
    }
}

#[derive(Args)]
#[group(required = true, multiple = true)]
struct LatexFiles {
    /// Positions of the boxes: `.xy` file of the subject
    #[arg(long)]
    layout: Option<PathBuf>,
    /// Questions and scoring strategies: `.amc` file made for the marks
    ///
    /// Nothing is stored if there are mistakes in the questions.
    #[arg(long)]
    strategy: Option<PathBuf>,
    /// Characters of the boxes: `.amc` file of the catalog
    #[arg(long)]
    characters: Option<PathBuf>,
    /// Pages of the individual solutions: `.xy` file of these solutions
    #[arg(long)]
    corrected_pages: Option<PathBuf>,
}

impl LatexFiles {
    fn store(self, project: &Project) -> amc_latex::Result<serde_json::Value> {
        let mut result = serde_json::Map::new();
        if let Some(path) = self.strategy {
            let strategy = amc_latex::store_strategy(project, &path)?;
            result.insert("strategy".into(), serde_json::json!(strategy));
        }
        if let Some(path) = self.layout {
            let layout = amc_latex::store_layout(project, &path)?;
            result.insert("layout".into(), serde_json::json!(layout));
        }
        if let Some(path) = self.characters {
            let count = amc_latex::store_characters(project, &path)?;
            result.insert("characters".into(), count.into());
        }
        if let Some(path) = self.corrected_pages {
            let count = amc_latex::store_corrected_pages(project, &path)?;
            result.insert("corrected_pages".into(), count.into());
        }
        Ok(result.into())
    }
}

/// Settings that replace those of the project.
#[derive(Args)]
struct CaptureOptions {
    /// Whether some sheets were photocopied
    #[arg(long)]
    photocopied: Option<bool>,
    /// How the pages of photocopied sheets are grouped
    #[arg(long, value_enum)]
    grouping: Option<Grouping>,
    /// Number of the first photocopy
    #[arg(long)]
    first_copy: Option<i64>,
    /// Accepted relative difference for the size of corner marks
    #[arg(long)]
    mark_tolerance: Option<f64>,
    /// Brightness below which a pixel is dark, from 0 to 1
    #[arg(long)]
    dark_threshold: Option<f64>,
    /// Whether red ink is considered as white
    #[arg(long)]
    ignore_red: Option<bool>,
    /// Save images of the pages with the boxes that were read
    #[arg(long)]
    report_images: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum Grouping {
    Strict,
    SkipUnrecognized,
    Increasing,
    File,
}

impl CaptureOptions {
    fn settings(self, project: &Project) -> amc_omr::Result<amc_omr::Settings> {
        let mut settings = amc_omr::Settings::from_options(project.options())?;
        settings.photocopied = self.photocopied.or(settings.photocopied);
        settings.first_copy = self.first_copy;
        settings.report_images |= self.report_images;
        if let Some(grouping) = self.grouping {
            settings.grouping = match grouping {
                Grouping::Strict => amc_omr::Grouping::Strict,
                Grouping::SkipUnrecognized => amc_omr::Grouping::SkipUnrecognized,
                Grouping::Increasing => amc_omr::Grouping::Increasing,
                Grouping::File => amc_omr::Grouping::File,
            };
        }
        if let Some(tolerance) = self.mark_tolerance {
            settings.mark_tolerance = (tolerance, tolerance);
        }
        if let Some(threshold) = self.dark_threshold {
            settings.dark_threshold = threshold;
        }
        if let Some(ignore_red) = self.ignore_red {
            settings.ignore_red = ignore_red;
        }
        Ok(settings)
    }
}

fn run(user: &User, command: Command) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    Ok(match command {
        Command::Info { project } => serde_json::json!(Project::open(&project)?.summary()?),
        Command::Upgrade { project } => serde_json::json!(Project::open(&project)?.upgrade()?),
        Command::Mark { project } => {
            let project = user.open(&project)?;
            let settings = amc_scoring::Settings::from_options(project.options())?;
            serde_json::json!(amc_scoring::mark(&project, &settings)?)
        }
        Command::Gather { project, replace } => {
            let project = user.open(&project)?;
            let settings = amc_scoring::Settings::from_options(project.options())?;
            let gathered = amc_scoring::gather(&project, &settings, replace)?;
            // The marks stay as they are if nothing changed.
            let marks = if gathered.changed() {
                Some(mark_again(&project, &settings)?)
            } else {
                None
            };
            serde_json::json!({ "gathered": gathered, "marks": marks })
        }
        Command::Capture {
            project,
            scans,
            options,
        } => {
            let project = user.open(&project)?;
            let settings = options.settings(&project)?;
            serde_json::json!(amc_omr::capture(&project, &settings, &scans)?)
        }
        Command::Import {
            project,
            files,
            pdf_password,
            pdf_density,
            options,
        } => {
            let project = user.open(&project)?;
            let mut settings = options.settings(&project)?;
            settings.pdf_password = pdf_password.unwrap_or(settings.pdf_password);
            settings.pdf_density = pdf_density.map_or(settings.pdf_density, f64::from);
            serde_json::json!(amc_omr::import(&project, &settings, &files)?)
        }
        Command::Create { project, origin } => {
            let origin = match (&origin.model, &origin.file) {
                (Some(model), _) => amc_latex::Origin::Model(model),
                (None, file) => amc_latex::Origin::File(file.as_deref().unwrap_or(Path::new(""))),
            };
            let project = amc_latex::create(&project, origin)?;
            let settings = amc_latex::Settings::from_project(&project)?;
            serde_json::json!({ "project": project.directory(), "source": settings.source })
        }
        Command::Models => serde_json::json!(amc_latex::models()),
        Command::Prepare {
            project,
            no_solution,
            no_catalog,
            individual_solution,
            erase_captures,
            keep_previous,
            options,
        } => {
            let project = user.open(&project)?;
            let mut settings = options.settings(&project)?;
            settings.solution &= !no_solution;
            settings.catalog &= !no_catalog;
            settings.individual_solution |= individual_solution;
            settings.erase_captures = erase_captures;
            settings.keep_previous = keep_previous;
            let log = &mut |line: &str| eprintln!("{line}");
            serde_json::json!(amc_latex::prepare(&project, &settings, log)?)
        }
        Command::Convert { project, options } => {
            let project = user.open(&project)?;
            let settings = options.settings(&project)?;
            let log = &mut |line: &str| eprintln!("{line}");
            serde_json::json!(amc_latex::convert(&project, &settings, log)?)
        }
        Command::UseSource { project, name } => {
            let mut project = user.open(&project)?;
            if let Some(name) = name {
                amc_latex::use_source(&mut project, &name)?;
            }
            let settings = amc_latex::Settings::from_project(&project)?;
            serde_json::json!({
                "source": settings.source,
                "others": amc_latex::other_sources(&project, &settings)?,
            })
        }
        Command::UpdateStrategy {
            project,
            renamed,
            options,
        } => {
            let project = user.open(&project)?;
            let mut settings = options.settings(&project)?;
            settings.renamed = renamed;
            let log = &mut |line: &str| eprintln!("{line}");
            serde_json::json!(amc_latex::update_strategy(&project, &settings, log)?)
        }
        Command::ReadLatex { project, files } => files.store(&user.open(&project)?)?,
        Command::Students { project, options } => {
            let settings = options.settings(&user.open(&project)?);
            serde_json::json!(amc_association::Students::read(&settings)?)
        }
        Command::Associate {
            project,
            options,
            code,
        } => {
            let project = user.open(&project)?;
            let mut settings = options.settings(&project);
            if let Some(code) = code {
                settings.code = Some(amc_association::Code::parse(&code));
            }
            serde_json::json!(amc_association::associate(&project, &settings)?)
        }
        Command::Associations { project, options } => {
            let project = user.open(&project)?;
            let settings = options.settings(&project);
            serde_json::json!(amc_association::associations(&project, &settings)?)
        }
        Command::Pages { project } => {
            let project = user.open(&project)?;
            serde_json::json!(amc_omr::read_pages(&project, thresholds(&project)?)?)
        }
        Command::Boxes { project, page } => {
            let project = user.open(&project)?;
            serde_json::json!(amc_omr::page_boxes(&project, page, thresholds(&project)?)?)
        }
        Command::Tick {
            project,
            page,
            boxes,
            undo,
        } => {
            let project = user.open(&project)?;
            if undo {
                amc_omr::undo_ticked(&project, page)?;
            } else {
                amc_omr::set_ticked(&project, page, &boxes)?;
            }
            serde_json::json!(amc_omr::page_boxes(&project, page, thresholds(&project)?)?)
        }
        Command::SetAssociation {
            project,
            sheet,
            target,
            options,
        } => {
            let project = user.open(&project)?;
            let settings = options.settings(&project);
            amc_association::set_association(&project, &settings, sheet, &target.into())?;
            serde_json::json!({ "student": sheet.0, "copy": sheet.1 })
        }
        Command::Export {
            project,
            format,
            output,
            language,
            options,
        } => {
            let project = user.open(&project)?;
            let format = format
                .or_else(|| Format::of_file(output.as_deref()?))
                .or_else(|| Format::of_project(&project))
                .ok_or("the project has another format of export: choose one with --format")?;
            let mut settings = amc_report::Settings::from_project(&project)?;
            settings.students = options.settings(&project);
            settings.language = language.unwrap_or_else(Language::of_system).into();
            let export = match format {
                Format::Csv => amc_report::export_csv,
                Format::Ods => amc_report::export_ods,
                Format::Pdf => amc_report::export_list,
            };
            serde_json::json!(export(&project, &settings, output.as_deref())?)
        }
        Command::Annotate {
            project,
            sheets,
            existing,
            single_file,
            language,
            options,
        } => {
            let project = user.open(&project)?;
            let mut settings = amc_report::Settings::from_project(&project)?;
            settings.students = options.settings(&project);
            settings.language = language.unwrap_or_else(Language::of_system).into();
            let mut annotation = amc_report::Annotation::from_project(&project, settings.language)?;
            annotation.existing = existing.map_or(annotation.existing, Into::into);
            annotation.single_file = single_file.unwrap_or(annotation.single_file);
            let sheets = (!sheets.is_empty()).then_some(sheets.as_slice());
            serde_json::json!(amc_report::annotate(
                &project,
                &settings,
                &annotation,
                sheets
            )?)
        }
        Command::Anonymize {
            project,
            sheets,
            model,
            header,
            first_page,
            unlocated,
            existing,
            options,
        } => {
            let project = user.open(&project)?;
            let mut settings = amc_report::Settings::from_project(&project)?;
            settings.students = options.settings(&project);
            let annotation = amc_report::Annotation::from_project(&project, settings.language)?;
            let preferred = amc_report::Anonymity::from_project(&project);
            let anonymity = amc_report::Anonymity {
                model: model.unwrap_or(preferred.model),
                header: header.unwrap_or(preferred.header),
                all_pages: preferred.all_pages && !first_page,
                unlocated,
                existing: existing.into(),
            };
            let sheets = (!sheets.is_empty()).then_some(sheets.as_slice());
            serde_json::json!(amc_report::anonymize(
                &project,
                &settings,
                &annotation,
                &anonymity,
                sheets
            )?)
        }
        Command::External {
            project,
            scores,
            replace,
            delete: _,
        } => {
            let project = user.open(&project)?;
            let settings = amc_scoring::Settings::from_options(project.options())?;
            let (mut result, changed) = match scores {
                Some(scores) => {
                    let external = amc_report::read_external(&project, &scores, replace)?;
                    let changed = external.scores > 0;
                    (serde_json::json!({ "external": external }), changed)
                }
                None => {
                    let deleted = amc_report::forget_external(&project)?;
                    (serde_json::json!({ "deleted": deleted }), deleted > 0)
                }
            };
            if changed {
                let marks = mark_again(&project, &settings)?;
                result["marks"] = serde_json::json!(marks);
            }
            result
        }
        Command::Print(options) => serde_json::json!(options.run(user)?),
        Command::Printers => serde_json::json!(amc_report::printers()?),
        Command::Mail(options) => serde_json::json!(options.run(user)?),
        Command::Diagnose {
            project,
            scan,
            output,
            options,
        } => {
            let project = user.open(&project)?;
            let settings = options.settings(&project)?;
            let image = amc_omr::diagnose(&project, &settings, &scan)??;
            image.save_with_format(&output, amc_omr::ImageFormat::Png)?;
            serde_json::json!({ "image": output })
        }
    })
}

/// Computes the marks after a change that is already stored. Doing the same
/// change again would not compute them.
fn mark_again(
    project: &Project,
    settings: &amc_scoring::Settings,
) -> Result<amc_scoring::Report, String> {
    amc_scoring::mark(project, settings).map_err(|error| {
        format!("the change is stored, but not the marks: use the command mark ({error})")
    })
}

fn main() -> ExitCode {
    let Cli { user, command } = Cli::parse();
    match run(&user, command) {
        Ok(result) => {
            println!("{result:#}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("amcv2: {error}");
            ExitCode::FAILURE
        }
    }
}
