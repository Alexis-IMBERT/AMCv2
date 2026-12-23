use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};

use amc_project::Project;
use clap::{Args, Parser, Subcommand, ValueEnum};

/// Auto Multiple Choice projects from the command line. Results are JSON.
#[derive(Parser)]
#[command(name = "amcv2", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Describe a project without modifying it
    Info { project: PathBuf },
    /// Upgrade databases written by an older AMC, after a backup
    Upgrade { project: PathBuf },
    /// Compute the marks, with the options of the project
    Mark { project: PathBuf },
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
        #[command(flatten)]
        options: LatexOptions,
    },
    /// Read the scoring strategies again, after a change in the source
    UpdateStrategy {
        project: PathBuf,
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

fn sheet(text: &str) -> Result<(i64, i64), std::num::ParseIntError> {
    let (student, copy) = text.split_once(':').unwrap_or((text, "0"));
    Ok((student.parse()?, copy.parse()?))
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
        settings.package_options = self.package_options.unwrap_or_default();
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

fn run(command: Command) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    Ok(match command {
        Command::Info { project } => serde_json::json!(Project::open(&project)?.summary()?),
        Command::Upgrade { project } => serde_json::json!(Project::open(&project)?.upgrade()?),
        Command::Mark { project } => {
            let project = Project::open(&project)?;
            let settings = amc_scoring::Settings::from_options(project.options())?;
            serde_json::json!(amc_scoring::mark(&project, &settings)?)
        }
        Command::Capture {
            project,
            scans,
            options,
        } => {
            let project = Project::open(&project)?;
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
            let project = Project::open(&project)?;
            let mut settings = options.settings(&project)?;
            settings.pdf_password = pdf_password.unwrap_or(settings.pdf_password);
            settings.pdf_density = pdf_density.map_or(settings.pdf_density, f64::from);
            serde_json::json!(amc_omr::import(&project, &settings, &files)?)
        }
        Command::Prepare {
            project,
            no_solution,
            no_catalog,
            individual_solution,
            erase_captures,
            options,
        } => {
            let project = Project::open(&project)?;
            let mut settings = options.settings(&project)?;
            settings.solution = !no_solution;
            settings.catalog = !no_catalog;
            settings.individual_solution = individual_solution;
            settings.erase_captures = erase_captures;
            let log = &mut |line: &str| eprintln!("{line}");
            serde_json::json!(amc_latex::prepare(&project, &settings, log)?)
        }
        Command::UpdateStrategy { project, options } => {
            let project = Project::open(&project)?;
            let settings = options.settings(&project)?;
            let log = &mut |line: &str| eprintln!("{line}");
            serde_json::json!(amc_latex::update_strategy(&project, &settings, log)?)
        }
        Command::ReadLatex { project, files } => files.store(&Project::open(&project)?)?,
        Command::Students { project, options } => {
            let settings = options.settings(&Project::open(&project)?);
            serde_json::json!(amc_association::Students::read(&settings)?)
        }
        Command::Associate {
            project,
            options,
            code,
        } => {
            let project = Project::open(&project)?;
            let mut settings = options.settings(&project);
            if let Some(code) = code {
                settings.code = Some(amc_association::Code::parse(&code));
            }
            serde_json::json!(amc_association::associate(&project, &settings)?)
        }
        Command::Associations { project, options } => {
            let project = Project::open(&project)?;
            let settings = options.settings(&project);
            serde_json::json!(amc_association::associations(&project, &settings)?)
        }
        Command::SetAssociation {
            project,
            sheet,
            target,
            options,
        } => {
            let project = Project::open(&project)?;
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
            let project = Project::open(&project)?;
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
            let project = Project::open(&project)?;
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
        Command::Diagnose {
            project,
            scan,
            output,
            options,
        } => {
            let project = Project::open(&project)?;
            let settings = options.settings(&project)?;
            let image = amc_omr::diagnose(&project, &settings, &scan)??;
            image.save_with_format(&output, amc_omr::ImageFormat::Png)?;
            serde_json::json!({ "image": output })
        }
    })
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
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
