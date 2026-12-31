//! Preparation of the documents of a project.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::Stdio,
};

use amc_project::{Module, Options, Project};
use rusqlite::{OptionalExtension, Transaction};
use serde::Serialize;

use crate::{
    Document, Engine, Error, Kept, Language, Layout, Result, Strategy, check,
    compile::{Compiler, Output, Package, remove},
    files::{self, Message, annotations_outdated, read, regex, update},
    paths, positions, store_strategy, versions,
};

/// Printed sheets, in the `report_student` table.
const PRINTED: i64 = 3;
/// Start of the names of the temporary folders, and of the previous documents
/// that they receive.
const KEPT: &str = ".amcv2-";
const PREVIOUS: &str = "previous-";
/// Name of the variable with the letters that the subject misses.
const MISSING_LETTERS: &str = "build:missingletters";

/// Name of the variable with the source of the subject, in the project.
const MADE_FROM: &str = "build:source";

/// Start of the names of the variables that are options of the project.
const OPTION: &str = "project:";
/// Options that the LaTeX package or the source may give. The others
/// could move the folders of the project, or make it unusable.
const SOURCE_OPTIONS: [&str; 3] = ["moteur_latex_b", "nombre_copies", "pdfform"];

/// Choices for the preparation of a project.
#[derive(Debug, Clone)]
pub struct Settings {
    pub source: PathBuf,
    pub engine: Engine,
    /// Number of sheets, or 0 for the number written in the source.
    pub sheets: u32,
    /// Options added to those of the LaTeX package.
    pub package_options: String,
    pub solution: bool,
    pub catalog: bool,
    pub individual_solution: bool,
    /// Accepts to run the programs that the project asks for.
    pub allow_commands: bool,
    /// Accepts to read the scoring from a source that has another name than that
    /// of the subject, whose file is missing: somebody knows that it is the same.
    pub renamed: bool,
    /// Accepts to erase the scans and the marks, after a backup.
    pub erase_captures: bool,
    /// Keeps the previous subject with its scans and its marks, for sheets that
    /// were handed out. The new sheets get other numbers.
    pub keep_previous: bool,
    /// Language of the texts that a source in AMC-TXT does not give.
    pub language: Language,
    format: Format,
    pub(crate) job: String,
    pub(crate) build_directory: PathBuf,
    pub(crate) filtered_source: PathBuf,
    pub(crate) documents: BTreeMap<Document, PathBuf>,
    pub(crate) positions: PathBuf,
}

/// How to read a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Latex,
    /// LaTeX that may start with options for AMC.
    LatexWithHeader,
    /// AMC-TXT.
    Text,
    Typst,
}

impl Settings {
    pub fn from_project(project: &Project) -> Result<Self> {
        let options = project.options();
        let text = |key| options.text(key).filter(|value| !value.is_empty());
        let path = |key, default| project.shortcuts().resolve(text(key).unwrap_or(default));
        let source = project
            .shortcuts()
            .resolve(text("texsrc").ok_or(Error::NoSource)?);
        let format = match text("filter").unwrap_or_default() {
            "" if is_typst(&source) => Format::Typst,
            "typst" => Format::Typst,
            "" => Format::Latex,
            "latex" => Format::LatexWithHeader,
            "plain" => Format::Text,
            filter => return Err(Error::UnsupportedFormat(filter.to_owned())),
        };
        let mut positions = "DOC-calage.xy";
        // Very old projects read the positions from a PDF file.
        if let Some(path) = text("doc_setting").filter(|path| !path.ends_with(".pdf")) {
            positions = path;
        }
        let documents = [
            (Document::Subject, path("doc_question", "DOC-sujet.pdf")),
            (Document::Solution, path("doc_solution", "DOC-corrige.pdf")),
            (Document::Catalog, path("doc_catalog", "DOC-catalog.pdf")),
            (
                Document::IndividualSolution,
                path("doc_indiv_solution", "DOC-indiv-solution.pdf"),
            ),
        ];
        // Same truth as in Perl.
        let boolean = |name, default| {
            let value = options.text(name);
            value.map_or(default, |value| !matches!(value, "" | "0"))
        };
        Ok(Self {
            source,
            engine: Engine::new(text("moteur_latex_b").unwrap_or("pdflatex")),
            sheets: sheets(options)?,
            package_options: text("add_package_options").unwrap_or_default().to_owned(),
            solution: boolean("prepare_solution", true),
            catalog: boolean("prepare_catalog", true),
            individual_solution: boolean("prepare_indiv_solution", false),
            allow_commands: false,
            renamed: false,
            erase_captures: false,
            keep_previous: false,
            language: Language::default(),
            format,
            job: text("jobname").unwrap_or(paths::DEFAULT_JOB).to_owned(),
            build_directory: path("build_dir", "."),
            filtered_source: path("filtered_source", "DOC-filtered.tex"),
            documents: documents.into(),
            positions: project.shortcuts().resolve(positions),
        })
    }
}

/// Whether this file has the usual extension of the sources in Typst.
pub(crate) fn is_typst(source: &Path) -> bool {
    source
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("typ"))
}

impl Settings {
    /// Whether the source is written in Typst, which needs no other program.
    pub fn is_typst(&self) -> bool {
        self.format == Format::Typst
    }

    /// Place of a document made from the source.
    pub fn document(&self, document: Document) -> Option<&Path> {
        self.documents.get(&document).map(PathBuf::as_path)
    }
}

fn sheets(options: &Options) -> Result<u32> {
    let value = options.text("nombre_copies").unwrap_or_default().trim();
    if value.is_empty() {
        return Ok(0);
    }
    value
        .parse()
        .map_err(|_| Error::InvalidNumber(value.to_owned()))
}

/// Folder where LaTeX runs, if no program changes the source.
fn source_directory(settings: &Settings) -> &Path {
    settings.source.parent().unwrap_or(Path::new(""))
}

/// The folder whose files a source in Typst can read.
pub(crate) fn root<'a>(project: &'a Project, settings: &'a Settings) -> &'a Path {
    if paths::is_inside(project, &settings.source) {
        project.directory()
    } else {
        source_directory(settings)
    }
}

/// Result of the preparation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Prepared {
    pub documents: BTreeMap<Document, PathBuf>,
    pub layout: Layout,
    /// Names that some systems may change, because of their accents.
    pub unusual_names: Vec<String>,
    /// Letters that are not printed in the subject, because its fonts do not
    /// have them.
    pub missing_letters: BTreeSet<String>,
    /// Values given by the source.
    pub variables: BTreeMap<String, String>,
    /// Options of the project that the source chooses.
    pub options: BTreeMap<String, String>,
    /// Images made from the previous scans that were not removed, as when
    /// they are not in the project.
    pub not_removed: Vec<PathBuf>,
    /// The previous subject, if it was kept.
    pub previous: Option<Kept>,
    /// Folders with the documents that an interrupted preparation was
    /// replacing.
    pub interrupted: Vec<PathBuf>,
}

/// What the source asks for, beside the documents.
#[derive(Default)]
struct Header {
    engine: Option<String>,
    /// Program that changes the source, and its arguments.
    preprocess: Vec<String>,
    /// Whether this program must run for each document.
    each_document: bool,
    /// LaTeX code of a source in another format.
    translation: Option<String>,
    /// Whether the source has one sheet for each student of a list.
    nominative: bool,
}

impl Header {
    fn new(settings: &Settings, log: &mut dyn FnMut(&str)) -> Result<Self> {
        match settings.format {
            Format::Latex | Format::Typst => Ok(Self::default()),
            Format::LatexWithHeader => Self::read(&settings.source),
            Format::Text => {
                let translation = amc_txt::translate(&settings.source, settings.language)?;
                for line in translation.ignored {
                    log(&format!(
                        "% The question at line {line} is not in any group: it is ignored"
                    ));
                }
                Ok(Self {
                    engine: Some(translation.engine),
                    translation: Some(translation.latex),
                    nominative: translation.nominative,
                    ..Self::default()
                })
            }
        }
    }

    /// Whether LaTeX compiles another file than the source.
    fn changes_source(&self) -> bool {
        self.translation.is_some() || !self.preprocess.is_empty()
    }

    fn read(source: &Path) -> Result<Self> {
        let option = regex(r"^%%AMC:\s*([a-zA-Z0-9_-]+)\s*=\s*(.*)");
        let content = read(source)?;
        let mut header = Self::default();
        for line in content.lines().take_while(|line| line.starts_with('%')) {
            let Some(c) = option.captures(line) else {
                continue;
            };
            let value = c[2].trim_end();
            match &c[1] {
                "latex_engine" => {
                    header.engine = Some(value.to_owned()).filter(|value| !value.is_empty());
                }
                "preprocess_command" => {
                    header.preprocess = shlex::split(value)
                        .ok_or_else(|| Error::InvalidCommand(value.to_owned()))?;
                }
                "jobspecific" => header.each_document = !matches!(value, "" | "0"),
                _ => {}
            }
        }
        Ok(header)
    }
}

/// Compiles the documents that a project needs.
pub(crate) struct Builder<'a> {
    settings: &'a Settings,
    header: Header,
    pub(crate) compiler: Compiler<'a>,
    /// Folder whose files a source in Typst can read.
    root: PathBuf,
    /// Whether the file that LaTeX compiles is ready.
    preprocessed: bool,
}

impl<'a> Builder<'a> {
    pub(crate) fn new(
        project: &Project,
        settings: &'a Settings,
        log: &'a mut dyn FnMut(&str),
    ) -> Result<Self> {
        if !settings.source.is_file() {
            return Err(Error::MissingSource(settings.source.clone()));
        }
        let header = Header::new(settings, log)?;
        let engine = header.engine.as_deref().map(Engine::new);
        let engine = engine.unwrap_or_else(|| settings.engine.clone());
        paths::check(project, settings, &engine)?;
        if !settings.allow_commands && !settings.is_typst() {
            if !header.preprocess.is_empty() {
                return Err(Error::CommandNotAllowed(header.preprocess.join(" ")));
            }
            let outside = engine.output_directory().is_some_and(|path| {
                !paths::is_inside(project, &source_directory(settings).join(path))
            });
            if engine.runs_commands() || outside {
                return Err(Error::CommandNotAllowed(engine.to_string()));
            }
        }
        let source = if header.changes_source() {
            &settings.filtered_source
        } else {
            &settings.source
        };
        let (Some(directory), Some(name)) = (source.parent(), source.file_name()) else {
            return Err(Error::MissingSource(source.clone()));
        };
        let mut definitions = Vec::new();
        if settings.sheets > 0 && !header.nominative {
            definitions.push(("AMCNombreCopies", settings.sheets.to_string()));
        }
        if !settings.package_options.is_empty() {
            let options = settings.package_options.clone();
            definitions.push(("AMCPackageOptionsExterne", options));
        }
        fs::create_dir_all(&settings.build_directory)
            .map_err(Error::write(&settings.build_directory))?;
        Ok(Self {
            settings,
            header,
            compiler: Compiler {
                directory: directory.to_owned(),
                source: name.to_string_lossy().into_owned(),
                job: settings.job.clone(),
                build_directory: settings.build_directory.clone(),
                engine,
                package: Package::new()?,
                trusted: settings.allow_commands,
                definitions,
                first_sheet: None,
                log,
            },
            root: root(project, settings).to_owned(),
            preprocessed: false,
        })
    }

    fn build(&mut self, document: Document) -> Result<Output> {
        if self.settings.is_typst() {
            return self.build_typst(document);
        }
        self.write_source()?;
        self.compiler.compile(document)
    }

    /// Writes the same files as LaTeX.
    fn build_typst(&mut self, document: Document) -> Result<Output> {
        let compiler = &mut self.compiler;
        (compiler.log)(&format!("% {document}: {}", self.settings.source.display()));
        let output = amc_typst::compile(&amc_typst::Job {
            root: &self.root,
            source: &self.settings.source,
            kind: match document {
                Document::Subject | Document::Strategy => amc_typst::Kind::Subject,
                Document::Solution => amc_typst::Kind::Solution,
                Document::Catalog => amc_typst::Kind::Catalog,
                Document::IndividualSolution => amc_typst::Kind::IndividualSolution,
            },
            sheets: (self.settings.sheets > 0).then_some(self.settings.sheets),
            first_sheet: compiler.first_sheet,
        })?;
        for warning in &output.warnings {
            (compiler.log)(warning);
        }
        let inputs = output.inputs.iter();
        let inputs: String = inputs
            .map(|path| format!("INPUT {}\n", path.display()))
            .collect();
        let inputs = format!("PWD {}\n{inputs}", compiler.directory.display());
        let files: [(&str, &[u8]); 4] = [
            ("pdf", &output.pdf),
            ("xy", output.positions.as_bytes()),
            ("amc", output.description.as_bytes()),
            ("fls", inputs.as_bytes()),
        ];
        compiler.write(&files)
    }

    /// The file that LaTeX compiles.
    pub(crate) fn latex_source(&mut self) -> Result<PathBuf> {
        self.write_source()?;
        Ok(self.compiler.directory.join(&self.compiler.source))
    }

    fn write_source(&mut self) -> Result<()> {
        if !self.preprocessed || self.header.each_document {
            if let Some(latex) = &self.header.translation {
                let path = &self.settings.filtered_source;
                fs::write(path, latex).map_err(Error::write(path))?;
            } else if !self.header.preprocess.is_empty() {
                self.preprocess()?;
            }
            self.preprocessed = true;
        }
        Ok(())
    }

    /// Makes a copy of the source, and runs the program that changes it.
    fn preprocess(&mut self) -> Result<()> {
        let (source, copy) = (&self.settings.source, &self.settings.filtered_source);
        fs::copy(source, copy).map_err(Error::write(copy))?;
        let command = &self.header.preprocess;
        (self.compiler.log)(&format!("% {}", command.join(" ")));
        let failure = |source| Error::Command {
            command: command[0].clone(),
            source,
        };
        // The system could look for a relative path in the current folder.
        let program = if command[0].contains('/') {
            self.compiler.directory.join(&command[0])
        } else {
            PathBuf::from(&command[0])
        };
        let output = amc_project::command(program)
            .args(&command[1..])
            .arg(&self.compiler.source)
            .current_dir(&self.compiler.directory)
            .env("AMC_JOBNAME", &self.compiler.job)
            .env("AMC_CMD", self.compiler.command_line().join(" "))
            .stdin(Stdio::null())
            .output()
            .map_err(failure)?;
        for text in [&output.stdout, &output.stderr] {
            for line in String::from_utf8_lossy(text).lines() {
                (self.compiler.log)(line);
            }
        }
        if output.status.success() {
            Ok(())
        } else {
            Err(failure(std::io::Error::other(output.status.to_string())))
        }
    }
}

/// Compiles the documents of a project, and stores their layout.
///
/// The previous documents and data are only replaced once everything is
/// compiled. `log` receives the output of the programs.
pub fn prepare(
    project: &Project,
    settings: &Settings,
    log: &mut dyn FnMut(&str),
) -> Result<Prepared> {
    let captured = has_captures(project)?;
    if captured && !settings.erase_captures && !settings.keep_previous {
        return Err(Error::AlreadyCaptured);
    }
    let current = versions::sheet_numbers(project)?.1;
    let keep_previous = settings.keep_previous && current > 0;
    // The number of a sheet tells to which subject it belongs.
    let mut last_kept = versions::last_kept(project)?;
    if keep_previous {
        last_kept = last_kept.max(current);
    }
    let mut builder = Builder::new(project, settings, log)?;
    builder.compiler.first_sheet = (last_kept > 0).then_some(last_kept + 1);
    let directory = project.directory();
    let interrupted = interrupted(directory);
    let kept = tempfile::Builder::new()
        .prefix(KEPT)
        .tempdir_in(directory)
        .map_err(Error::write(directory))?;
    // Next compilations use the same names.
    let keep = |output: &Output, extension: &str, name: &str| {
        let path = kept.path().join(name);
        move_file(&output.file(extension)?, &path)?;
        Ok::<_, Error>(path)
    };

    let mut files = BTreeMap::new();
    let output = builder
        .build(Document::Subject)
        .map_err(|error| match error {
            Error::Latex { errors, .. }
                if last_kept > 0 && errors.iter().any(|e| e.contains("Too low AMC@NCB")) =>
            {
                Error::TooManySheets
            }
            error => error,
        })?;
    let inputs = output.file("fls").map(|list| {
        let directory = &builder.compiler.directory;
        versions::inputs(project, directory, &list)
    });
    let subject = keep(&output, "amc", "subject.amc")?;
    let mistakes = check(&subject)?;
    if !mistakes.is_empty() {
        return Err(Error::Mistakes(mistakes));
    }
    files.insert(Document::Subject, keep(&output, "pdf", "subject.pdf")?);
    let positions = keep(&output, "xy", "subject.xy")?;
    let mut variables = variables(&subject)?;
    if let Some(engine) = &builder.header.engine {
        variables.insert(format!("{OPTION}moteur_latex_b"), engine.clone());
    }
    if builder.header.nominative {
        variables.insert(format!("{OPTION}nombre_copies"), "0".to_owned());
    }
    let missing_letters = output.missing_letters()?;
    variables.extend(output.package.map(|v| ("styversion".to_owned(), v)));

    if settings.solution {
        let output = builder.build(Document::Solution)?;
        files.insert(Document::Solution, keep(&output, "pdf", "solution.pdf")?);
    }
    let mut characters = None;
    if settings.catalog {
        let output = builder.build(Document::Catalog)?;
        files.insert(Document::Catalog, keep(&output, "pdf", "catalog.pdf")?);
        characters = Some(keep(&output, "amc", "catalog.amc")?);
    }
    let mut corrected = None;
    if settings.individual_solution {
        let output = builder.build(Document::IndividualSolution)?;
        let pdf = keep(&output, "pdf", "individual.pdf")?;
        files.insert(Document::IndividualSolution, pdf);
        corrected = Some(keep(&output, "xy", "individual.xy")?);
    }

    let unusual_names = unusual_names(&positions)?;
    let layout = positions::Positions::read(&positions)?;
    if last_kept > 0 && layout.first_sheet()? <= last_kept {
        return Err(Error::SameNumbers);
    }
    let previous = if keep_previous {
        Some(versions::store(project, settings)?)
    } else {
        if captured {
            project.back_up()?;
        }
        None
    };
    let others = [
        Module::Capture,
        Module::Scoring,
        Module::Association,
        Module::Report,
    ];
    let options = project_options(&variables);
    let mut replaced = Replaced::new(kept.path());
    let result = update(project, Module::Layout, &others, |db| {
        erase(db)?;
        let source = project.shortcuts().shorten(&settings.positions);
        let layout = layout.store(db, &source, files::modified(&positions))?;
        if let Some(path) = &characters {
            positions::write_characters(db, path)?;
        }
        if let Some(path) = &corrected {
            positions::write_corrected_pages(db, path)?;
        }
        for (name, value) in &variables {
            db.execute(
                "INSERT OR REPLACE INTO layout_variables (name,value) VALUES (?,?)",
                [&format!("tex:{name}"), value],
            )?;
        }
        write_missing_letters(db, &missing_letters)?;
        write_made_from(db, &versions::name_in_project(project, &settings.source))?;
        annotations_outdated(db)?;
        for (document, path) in &settings.documents {
            replaced.replace(path, files.get(document).map(PathBuf::as_path))?;
        }
        replaced.replace(&settings.positions, Some(&positions))?;
        store_options(project, &options, kept.path(), &mut replaced)?;
        Ok(layout)
    });
    // The files must stay with the data that match them.
    let layout = match result {
        Ok(layout) => layout,
        Err(error) => {
            // The subject is still there.
            if let Some(previous) = previous.as_ref().filter(|kept| kept.is_copy) {
                let _ = fs::remove_dir_all(&previous.directory);
            }
            if replaced.undo().is_err() {
                return Err(Error::NotRestored(kept.keep()));
            }
            return Err(error);
        }
    };
    // The new subject is already stored: this must not be an error.
    versions::remember_source(project, settings, &inputs.unwrap_or_default()).ok();
    let reports = project.report_directory();
    if let Some(previous) = &previous
        && paths::is_inside(project, &reports)
    {
        versions::remove_annotated(project, previous).ok();
    }
    let not_removed = if !captured {
        Vec::new()
    } else if paths::is_inside(project, &reports) {
        remove_reports(&reports)
    } else {
        // These files may belong to something else.
        report_images(&reports)
    };
    Ok(Prepared {
        documents: files
            .into_keys()
            .map(|document| (document, settings.documents[&document].clone()))
            .collect(),
        layout,
        unusual_names,
        missing_letters,
        variables,
        options,
        not_removed,
        previous,
        interrupted,
    })
}

/// Remembers the letters, for the next time the project is open. AMC does not
/// use this variable, and erases it when it makes the subject again.
fn write_missing_letters(db: &Transaction, letters: &BTreeSet<String>) -> Result<()> {
    if !letters.is_empty() {
        let letters: Vec<&str> = letters.iter().map(String::as_str).collect();
        db.execute(
            "INSERT INTO layout_variables (name,value) VALUES (?,?)",
            [MISSING_LETTERS, &letters.join("\n")],
        )?;
    }
    Ok(())
}

/// Letters that are not printed in the current subject, because its fonts do
/// not have them.
pub fn missing_letters(project: &Project) -> Result<Vec<String>> {
    let db = match project.database(Module::Layout) {
        Err(amc_project::Error::Missing(_)) => return Ok(Vec::new()),
        db => db?,
    };
    let sql = "SELECT value FROM layout_variables WHERE name=?";
    let letters = db
        .query_row(sql, [MISSING_LETTERS], |row| row.get::<_, String>(0))
        .optional()?;
    let letters = letters.unwrap_or_default();
    Ok(letters.lines().map(str::to_owned).collect())
}

fn write_made_from(db: &Transaction, name: &str) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO layout_variables (name,value) VALUES (?,?)",
        [MADE_FROM, name],
    )?;
    Ok(())
}

/// The source that made the current subject, relative to the project. It is not
/// known if AMC made the subject, and the source did not change since.
pub(crate) fn made_from(project: &Project) -> Result<Option<String>> {
    let db = match project.database(Module::Layout) {
        Err(amc_project::Error::Missing(_)) => return Ok(None),
        db => db?,
    };
    let sql = "SELECT value FROM layout_variables WHERE name=?";
    let name = db
        .query_row(sql, [MADE_FROM], |row| row.get(0))
        .optional()?;
    Ok(name)
}

/// Keeps the name of the source that made the current subject, before another
/// one takes its place in the options.
pub(crate) fn keep_made_from(project: &Project, settings: &Settings) -> Result<()> {
    if made_from(project)?.is_none() && has_sheets(project)? {
        let name = versions::name_in_project(project, &settings.source);
        update(project, Module::Layout, &[], |db| {
            write_made_from(db, &name)
        })?;
    }
    Ok(())
}

fn has_sheets(project: &Project) -> Result<bool> {
    let db = match project.database(Module::Layout) {
        Err(amc_project::Error::Missing(_)) => return Ok(false),
        db => db?,
    };
    let sql = "SELECT EXISTS (SELECT * FROM layout_page)";
    Ok(db.query_row(sql, [], |row| row.get(0))?)
}

/// Whether the current subject was made from another source than that of the
/// project.
pub fn is_other_source(project: &Project, settings: &Settings) -> Result<bool> {
    if !has_sheets(project)? {
        return Ok(false);
    }
    let Some(name) = made_from(project)? else {
        // AMC does not know Typst.
        return Ok(settings.is_typst());
    };
    Ok(name != versions::name_in_project(project, &settings.source)
        && !versions::is_renamed(project, settings, &name))
}

/// Options that the source gives to the project, chosen as AMC does.
fn project_options(variables: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let is_set = |name: &str| {
        let value = variables.get(name).map_or("", String::as_str);
        !matches!(value, "" | "0")
    };
    // Where to write the scores of the questions on the corrected sheets.
    let position = if is_set("scorezones") {
        "zones"
    } else {
        // For a separate answer sheet, AMC writes `cases`, which it does not
        // know, so it shows no score. Next to the boxes, they would hide some.
        "marges"
    };
    variables
        .iter()
        .filter_map(|(name, value)| Some((name.strip_prefix(OPTION)?, value.as_str())))
        .filter(|(name, _)| SOURCE_OPTIONS.contains(name))
        .chain([("annote_position", position)])
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}

/// Changes the options of the project, only if some values are different.
fn store_options(
    project: &Project,
    options: &BTreeMap<String, String>,
    directory: &Path,
    replaced: &mut Replaced,
) -> Result<()> {
    let changed: Vec<_> = options
        .iter()
        .filter(|(name, value)| project.options().own_text(name) != Some(value))
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    if changed.is_empty() {
        return Ok(());
    }
    let path = project.options_path();
    // The file may have changed since the project was opened.
    let content = fs::read_to_string(&path).map_err(|source| Error::Read {
        path: path.clone(),
        source,
    })?;
    let edited = Options::edit(&content, &changed).map_err(|source| {
        let path = path.clone();
        Error::Project(amc_project::Error::Xml { path, source })
    })?;
    let new = directory.join("options.xml");
    fs::write(&new, edited).map_err(Error::write(&new))?;
    replaced.overwrite(&path, &new)
}

/// Reads again the questions and the strategies of the source, which may
/// change after the exam.
pub fn update_strategy(
    project: &Project,
    settings: &Settings,
    log: &mut dyn FnMut(&str),
) -> Result<Strategy> {
    // Another source may not have the same questions, or the same answers.
    if is_other_source(project, settings)? {
        let name = made_from(project)?;
        let is_missing = name
            .as_ref()
            .is_some_and(|name| !project.directory().join(name).is_file());
        if !(is_missing && settings.renamed) {
            return Err(match name {
                Some(name) if is_missing => Error::MissingOriginal(name),
                name => Error::OtherSource { name },
            });
        }
    }
    let mut settings = settings.clone();
    // The code boxes and the number of sheets must be those of the subject.
    let mut digits = String::from("dot");
    match project.current(Module::Layout) {
        Ok(db) => {
            let variable = |name: &str| {
                let sql = "SELECT value FROM layout_variables WHERE name=?";
                db.query_row(sql, [name], |row| row.get::<_, Option<String>>(0))
                    .optional()
                    .map(|value| value.flatten().filter(|value| !value.is_empty()))
            };
            digits = variable("build:codedigit")?.unwrap_or(digits);
            match variable("build:ncopies")?.as_deref() {
                Some("default") => settings.sheets = 0,
                Some(sheets) => {
                    settings.sheets = sheets
                        .parse()
                        .map_err(|_| Error::InvalidNumber(sheets.to_owned()))?;
                }
                None => {}
            }
        }
        Err(amc_project::Error::Missing(_)) => {}
        Err(error) => return Err(error.into()),
    }
    let first = versions::sheet_numbers(project)?.0;
    let mut builder = Builder::new(project, &settings, log)?;
    builder.compiler.first_sheet = (first > 1).then_some(first);
    builder
        .compiler
        .definitions
        .push(("codeDigitExterne", digits));
    let output = builder.build(Document::Strategy)?;
    let inputs = output.file("fls").map(|list| {
        let directory = &builder.compiler.directory;
        versions::inputs(project, directory, &list)
    });
    let strategy = store_strategy(project, &output.file("amc")?)?;
    // This source is now the one of the current subject.
    update(project, Module::Layout, &[], |db| {
        write_made_from(db, &versions::name_in_project(project, &settings.source))
    })?;
    versions::remember_source(project, &settings, &inputs.unwrap_or_default()).ok();
    Ok(strategy)
}

fn has_captures(project: &Project) -> Result<bool> {
    match project.current(Module::Capture) {
        Ok(db) => Ok(db.query_row(
            "SELECT EXISTS (SELECT * FROM capture_page) OR EXISTS (SELECT * FROM capture_failed)",
            [],
            |row| row.get(0),
        )?),
        Err(amc_project::Error::Missing(_)) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

/// Erases what depends on the previous subject, as AMC does.
fn erase(db: &Transaction) -> Result<()> {
    db.execute_batch(
        "DELETE FROM capture_page;
         DELETE FROM capture_zone;
         DELETE FROM capture_position;
         DELETE FROM capture_failed;
         DELETE FROM scoring_external;
         DELETE FROM scoring_score;
         DELETE FROM scoring_mark;
         DELETE FROM scoring_code WHERE direct=0;
         DELETE FROM association_association;
         DELETE FROM layout_char;
         DELETE FROM layout_correctedpages;
         DELETE FROM layout_variables WHERE name LIKE 'tex:%';",
    )?;
    crate::strategy::clear(db)?;
    db.execute("DELETE FROM report_student WHERE type=?", [PRINTED])?;
    Ok(())
}

/// Removes the images made from the previous scans, not the scans. Returns
/// those that are still there.
fn remove_reports(directory: &Path) -> Vec<PathBuf> {
    let mut left = report_images(directory);
    left.retain(|path| {
        let removed = if path.ends_with("zooms") {
            fs::remove_dir_all(path).is_ok()
        } else {
            remove(path).is_ok()
        };
        !removed
    });
    left
}

fn report_images(directory: &Path) -> Vec<PathBuf> {
    let mut paths = entries(directory, &["name-", "page-"]);
    let zooms = directory.join("zooms");
    if zooms.symlink_metadata().is_ok() {
        paths.push(zooms);
    }
    paths
}

/// Finds the previous documents left by a preparation that was stopped.
fn interrupted(directory: &Path) -> Vec<PathBuf> {
    let mut folders = entries(directory, &[KEPT]);
    folders.retain(|folder| !entries(folder, &[PREVIOUS]).is_empty());
    folders
}

/// Files of a folder whose names start with one of the given texts.
fn entries(directory: &Path, prefixes: &[&str]) -> Vec<PathBuf> {
    let entries = fs::read_dir(directory).into_iter().flatten().flatten();
    let mut paths: Vec<_> = entries
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            prefixes.iter().any(|prefix| name.starts_with(prefix))
        })
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    paths
}

fn variables(path: &Path) -> Result<BTreeMap<String, String>> {
    let messages = files::messages(&read(path)?)?;
    Ok(messages
        .into_iter()
        .filter_map(|message| match message {
            Message::Variable(name, value) => Some((name, value)),
            _ => None,
        })
        .collect())
}

/// Names of questions that LaTeX did not write as plain UTF-8 text.
fn unusual_names(path: &Path) -> Result<Vec<String>> {
    let position = regex(r"\\tracepos\{[^:]*:[^:]*:(.+):[^:]*\}\{");
    let mut names: Vec<_> = read(path)?
        .lines()
        .filter(|line| line.contains(r"\IeC") || line.contains(char::REPLACEMENT_CHARACTER))
        .filter_map(|line| Some(position.captures(line)?[1].to_owned()))
        .collect();
    names.sort();
    names.dedup();
    Ok(names)
}

/// Files that were replaced, with the previous ones.
struct Replaced<'a> {
    directory: &'a Path,
    /// Each file, and its previous version if there was one.
    files: Vec<(PathBuf, Option<PathBuf>)>,
}

impl<'a> Replaced<'a> {
    /// `directory` receives the previous files.
    fn new(directory: &'a Path) -> Self {
        Self {
            directory,
            files: Vec::new(),
        }
    }

    /// Replaces a file by another one, or removes it.
    fn replace(&mut self, path: &Path, new: Option<&Path>) -> Result<()> {
        let exists = path.symlink_metadata().is_ok();
        let previous = exists.then(|| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let name = format!("{PREVIOUS}{}-{name}", self.files.len());
            self.directory.join(name)
        });
        if let Some(previous) = &previous {
            move_file(path, previous)?;
        }
        self.files.push((path.to_owned(), previous));
        new.map_or(Ok(()), |new| move_file(new, path))
    }

    /// Replaces a file that must exist at any time.
    fn overwrite(&mut self, path: &Path, new: &Path) -> Result<()> {
        let previous = self
            .directory
            .join(format!("{PREVIOUS}{}", self.files.len()));
        fs::copy(path, &previous).map_err(Error::write(&previous))?;
        self.files.push((path.to_owned(), Some(previous)));
        move_file(new, path)
    }

    /// Puts the previous files back.
    fn undo(self) -> Result<()> {
        for (path, previous) in self.files.into_iter().rev() {
            match previous {
                Some(previous) => move_file(&previous, &path)?,
                None => remove(&path)?,
            }
        }
        Ok(())
    }
}

fn move_file(from: &Path, to: &Path) -> Result<()> {
    if let Some(directory) = to.parent() {
        fs::create_dir_all(directory).map_err(Error::write(directory))?;
    }
    // Another disk needs a copy.
    fs::rename(from, to)
        .or_else(|_| fs::copy(from, to).and_then(|_| fs::remove_file(from)))
        .map_err(Error::write(to))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_some_options_from_the_source() {
        let names = [
            "pdfform",
            "moteur_latex_b",
            "data",
            "cr",
            "texsrc",
            "filter",
        ];
        let mut variables: BTreeMap<_, _> = names
            .iter()
            .map(|name| (format!("{OPTION}{name}"), "1".to_owned()))
            .collect();
        variables.insert("ensemble".to_owned(), "1".to_owned());
        variables.insert("scorezones".to_owned(), "0".to_owned());
        let options = project_options(&variables);
        let options: Vec<_> = options.iter().map(|(n, v)| (&**n, &**v)).collect();
        let expected = [
            ("annote_position", "marges"),
            ("moteur_latex_b", "1"),
            ("pdfform", "1"),
        ];
        assert_eq!(options, expected);
    }

    #[test]
    fn puts_files_back() {
        let directory = tempfile::tempdir().unwrap();
        let path = |name: &str| directory.path().join(name);
        let previous = tempfile::tempdir().unwrap();
        for name in ["replaced", "removed", "new"] {
            fs::write(path(name), name).unwrap();
        }
        let mut replaced = Replaced::new(previous.path());
        replaced
            .replace(&path("replaced"), Some(&path("new")))
            .unwrap();
        replaced.replace(&path("removed"), None).unwrap();
        fs::write(path("new"), "new").unwrap();
        replaced
            .replace(&path("created"), Some(&path("new")))
            .unwrap();
        // This one fails after the previous file was set aside.
        fs::write(path("last"), "last").unwrap();
        let error = replaced.replace(&path("last"), Some(&path("missing")));
        assert!(error.is_err());
        assert!(!path("removed").exists() && path("created").exists());

        replaced.undo().unwrap();
        for name in ["replaced", "removed", "last"] {
            assert_eq!(fs::read_to_string(path(name)).unwrap(), name);
        }
        assert!(!path("created").exists());
    }

    #[test]
    fn puts_the_options_back() {
        let (project, previous) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let path = project.path().join("options.xml");
        let before = "<project><pdfform>1</pdfform></project>";
        fs::write(&path, before).unwrap();
        let options = [("pdfform".to_owned(), "0".to_owned())].into();
        let mut replaced = Replaced::new(previous.path());
        let opened = Project::open(project.path()).unwrap();
        store_options(&opened, &options, previous.path(), &mut replaced).unwrap();
        assert!(fs::read_to_string(&path).unwrap().contains(">0<"));
        replaced.undo().unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), before);
    }
}
