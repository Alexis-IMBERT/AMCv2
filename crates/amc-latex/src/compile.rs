//! Runs LaTeX.

use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fmt, fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use serde::Serialize;
use tempfile::TempDir;

use crate::{Error, Result, files::regex, paths};

/// Engines that do not run any program, unless their arguments say so.
///
/// A document can still write files with `\openout`: TeX Live only accepts
/// those below the current folder if `openout_any` is `p`. The Lua code of a
/// document ignores this setting, so `lualatex` is not here.
const SAFE_ENGINES: [&str; 6] = [
    "latex",
    "pdflatex",
    "xelatex",
    "platex",
    "uplatex",
    "pdfplatex",
];
const SAFE_ARGUMENTS: [&str; 9] = [
    "8bit",
    "etex",
    "file-line-error",
    "halt-on-error",
    "interaction",
    "no-shell-escape",
    "output-directory",
    "recorder",
    "synctex",
];
/// Package of AMC for the sources, which are usually installed with it.
const PACKAGE: &str = include_str!("../tex/automultiplechoice.sty");

/// Tells `XeTeX` where to find the usual font of AMC-TXT.
const FONT: &str = include_str!("../tex/LinuxLibertineO.fontspec");
const PDF_CONVERTERS: [&str; 4] = ["dvipdfmx", "dvipdfm", "xdvipdfmx", "dvipdf"];
/// Files written by a compilation.
pub(crate) const OUTPUTS: [&str; 7] = ["pdf", "dvi", "ps", "xy", "amc", "fls", "log"];
/// Lines kept to explain an error.
const ERROR_LINES: usize = 3;

/// LaTeX engine of a project, such as `latex+dvipdfmx --shell-escape`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Engine {
    command: String,
    arguments: Vec<String>,
    /// Program that makes a PDF file from a DVI file.
    converter: Option<String>,
}

impl Engine {
    /// Splits the text as AMC does: arguments cannot contain spaces.
    pub fn new(text: &str) -> Self {
        let mut words = text.split_whitespace();
        let command = words.next().unwrap_or("pdflatex");
        let (command, converter) = match command.rsplit_once('+') {
            Some((command, converter)) => (command, Some(converter.to_owned())),
            None => (command, None),
        };
        Self {
            command: command.to_owned(),
            arguments: words.map(str::to_owned).collect(),
            converter,
        }
    }

    /// Whether it may run any program that the project asks for, or write any
    /// file. The settings of latexmk are programs too.
    pub fn runs_commands(&self) -> bool {
        let converter = self.converter.as_deref().unwrap_or(PDF_CONVERTERS[0]);
        !SAFE_ENGINES.contains(&self.command.as_str())
            || !PDF_CONVERTERS.contains(&converter)
            || self.arguments.iter().any(|argument| {
                let name = argument.trim_start_matches('-');
                let name = name.split('=').next().unwrap_or(name);
                argument.starts_with('-') && !SAFE_ARGUMENTS.contains(&name)
            })
    }

    /// Whether it accepts the arguments of LaTeX, unlike a script.
    fn is_latex(&self) -> bool {
        let name = Path::new(&self.command).file_stem().unwrap_or_default();
        name.to_string_lossy().contains("latex")
    }

    /// The program. Unless it is `trusted`, TeX Live lets the document write
    /// files only below the current folder, and run only a few safe programs.
    fn program(&self, trusted: bool) -> Command {
        let mut program = amc_project::command(&self.command);
        if !trusted {
            program.env("openout_any", "p");
            // A stricter choice must stay.
            if runs_any_program(&setting(&self.command, "shell_escape")) {
                program.env("shell_escape", "p");
            }
        }
        program
    }

    /// Folder that the arguments give for the files, instead of the current one.
    pub(crate) fn output_directory(&self) -> Option<&str> {
        let mut arguments = self.arguments.iter();
        let mut directory = None;
        while let Some(argument) = arguments.next() {
            let name = argument.trim_start_matches('-');
            directory = match name.split_once('=') {
                _ if !argument.starts_with('-') => directory,
                Some(("output-directory" | "outdir", value)) => Some(value),
                None if matches!(name, "output-directory" | "outdir") => {
                    arguments.next().map(String::as_str)
                }
                _ => directory,
            };
        }
        directory
    }
}

/// Value of a setting of TeX Live, or nothing with other distributions.
fn setting(engine: &str, name: &str) -> String {
    let output = amc_project::command("kpsewhich")
        .arg(format!("-progname={engine}"))
        .arg(format!("-var-value={name}"))
        .stdin(Stdio::null())
        .output();
    output.map_or_else(
        |_| String::new(),
        |output| String::from_utf8_lossy(&output.stdout).trim().to_owned(),
    )
}

/// Whether `shell_escape` lets a document run any program.
fn runs_any_program(shell_escape: &str) -> bool {
    shell_escape.starts_with(['t', 'y', '1'])
}

impl fmt::Display for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.command)?;
        if let Some(converter) = &self.converter {
            write!(f, "+{converter}")?;
        }
        self.arguments.iter().try_for_each(|a| write!(f, " {a}"))
    }
}

/// What LaTeX makes from the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Document {
    Subject,
    Solution,
    Catalog,
    /// The sheets of the students, with the correct answers.
    IndividualSolution,
    /// Description of the questions, to compute the marks.
    Strategy,
}

impl Document {
    /// Command read by the LaTeX package.
    fn definition(self) -> &'static str {
        match self {
            Self::Subject => "SujetExterne",
            Self::Solution => "CorrigeExterne",
            Self::Catalog => "CatalogExterne",
            Self::IndividualSolution => "CorrigeIndivExterne",
            Self::Strategy => "ScoringExterne",
        }
    }
}

impl fmt::Display for Document {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Subject => "question sheet",
            Self::Solution => "solution",
            Self::Catalog => "catalog",
            Self::IndividualSolution => "individual solution",
            Self::Strategy => "marking scale",
        })
    }
}

/// How to compile the source of a project.
pub(crate) struct Compiler<'a> {
    /// Folder of the source, where LaTeX runs.
    pub directory: PathBuf,
    pub source: String,
    pub job: String,
    /// Folder where the engine writes its files, if it is not `directory`.
    pub build_directory: PathBuf,
    pub engine: Engine,
    pub package: Package,
    /// Whether the document may write any file and run any program that the
    /// settings of TeX Live accept.
    pub trusted: bool,
    /// Definitions given to the LaTeX package.
    pub definitions: Vec<(&'static str, String)>,
    /// Number of the first sheet, if it is not the usual one.
    pub first_sheet: Option<i64>,
    pub log: &'a mut dyn FnMut(&str),
}

/// Languages whose names babel does not accept alone anymore, and those to use.
/// Its recent versions look for such a file first: old sources would fail.
const LANGUAGES: [(&str, &str); 3] = [
    ("francais", "french"),
    ("frenchb", "french"),
    ("canadien", "acadian"),
];

/// Copy of the LaTeX package, for computers without AMC, the place of the font
/// of AMC-TXT, and the former names of languages.
pub(crate) struct Package(TempDir);

impl Package {
    pub fn new() -> Result<Self> {
        let folder = tempfile::tempdir().map_err(Error::write(&std::env::temp_dir()))?;
        let languages = LANGUAGES.map(|(former, name)| {
            // As if the source had this name.
            let content =
                format!("\\def\\CurrentOption{{{name}}}%\n\\input{{babel-{name}.tex}}%\n");
            (format!("babel-{former}.tex"), content)
        });
        let files = [
            ("automultiplechoice.sty", PACKAGE),
            ("LinuxLibertineO.fontspec", FONT),
        ];
        let files = files.map(|(name, content)| (name.to_owned(), content.to_owned()));
        for (name, content) in files.into_iter().chain(languages) {
            let path = folder.path().join(name);
            fs::write(&path, content).map_err(Error::write(&path))?;
        }
        Ok(Self(folder))
    }

    /// Value of `TEXINPUTS` that adds this copy after the usual folders, so
    /// that an installed package or that of the project comes first.
    fn search_path(&self) -> OsString {
        let separator = if cfg!(windows) { ";" } else { ":" };
        // An empty part stands for the usual folders.
        let mut path = std::env::var_os("TEXINPUTS").unwrap_or_default();
        path.push(separator);
        path.push(self.0.path());
        path
    }
}

/// Folder of the files written by a compilation.
pub(crate) struct Output {
    directory: PathBuf,
    job: String,
    /// Version of the LaTeX package.
    pub package: Option<String>,
}

impl Output {
    pub fn file(&self, extension: &str) -> Result<PathBuf> {
        let path = self.directory.join(format!("{}.{extension}", self.job));
        if path.is_file() {
            Ok(path)
        } else {
            Err(Error::NoOutput(path))
        }
    }

    /// Letters that the fonts of the document do not have, from the log.
    ///
    /// Before 2021, or if the source says so, LaTeX does not show them.
    pub fn missing_letters(&self) -> Result<BTreeSet<String>> {
        let Ok(path) = self.file("log") else {
            return Ok(BTreeSet::new());
        };
        let log = fs::read(&path).map_err(|source| Error::Read { path, source })?;
        Ok(missing_letters(&log))
    }
}

fn missing_letters(log: &[u8]) -> BTreeSet<String> {
    let expression =
        regex(r"Missing character: There is no (.+?)( \(U\+[0-9A-F]+\))? in font (.+)");
    log.split(|byte| *byte == b'\n')
        .filter_map(|line| {
            let line = readable(line);
            let missing = expression.captures(line.trim_end())?;
            let font = missing[3].trim_end_matches('!');
            // Drawings use this empty font on purpose.
            if font == "nullfont" {
                return None;
            }
            let code = missing.get(2).map(|code| code.as_str().to_owned());
            // The options of the font follow its name.
            let name = font.split(['/', ':']).next().unwrap_or(font);
            let code = code.unwrap_or_else(|| format!(" ({})", name.trim_matches(['[', ']'])));
            Some(format!("{}{code}", &missing[1]))
        })
        .collect()
}

/// The text, where a byte that is not UTF-8 is written as TeX does: `^^e9`.
fn readable(line: &[u8]) -> String {
    let mut text = String::new();
    for chunk in line.utf8_chunks() {
        text += chunk.valid();
        for byte in chunk.invalid() {
            text += &format!("^^{byte:02x}");
        }
    }
    text
}

/// What one run of LaTeX says.
#[derive(Default)]
struct Run {
    errors: Vec<String>,
    rerun: bool,
    latexmk: bool,
    /// Path of the output, without its extension.
    output: Option<String>,
    package: Option<String>,
}

impl Compiler<'_> {
    /// Command line of the engine, for the filters.
    pub fn command_line(&self) -> Vec<String> {
        let mut command = vec![
            self.engine.command.clone(),
            format!("--jobname={}", self.job),
            "-interaction=nonstopmode".into(),
        ];
        command.extend(self.engine.arguments.iter().cloned());
        // LaTeX gives a meaning to names that start with `-`, `\\` or `&`.
        let plain = self.source.starts_with(char::is_alphanumeric);
        command.push(if plain { "" } else { "./" }.to_owned() + &self.source);
        command
    }

    /// Compiles a document, again if LaTeX asks for it.
    pub fn compile(&mut self, document: Document) -> Result<Output> {
        self.make(document, false)
    }

    /// Removes the files that LaTeX wrote.
    pub fn clean(&self) -> Result<()> {
        for directory in
            paths::output_directories(&self.directory, &self.build_directory, &self.engine)
        {
            for extension in OUTPUTS.into_iter().chain(["aux", "out", "xdv"]) {
                remove(&directory.join(format!("{}.{extension}", self.job)))?;
            }
        }
        Ok(())
    }

    /// Writes files as if LaTeX had made them, by their extensions.
    pub fn write(&self, files: &[(&str, &[u8])]) -> Result<Output> {
        self.clean()?;
        for (extension, content) in files {
            let path = self
                .build_directory
                .join(format!("{}.{extension}", self.job));
            fs::write(&path, content).map_err(Error::write(&path))?;
        }
        Ok(Output {
            directory: self.build_directory.clone(),
            job: self.job.clone(),
            package: None,
        })
    }

    /// Compiles a document of figures, even if some of them have errors.
    pub fn draw(&mut self) -> Result<Output> {
        self.make(Document::Subject, true)
    }

    fn make(&mut self, document: Document, accepts_errors: bool) -> Result<Output> {
        let directories =
            paths::output_directories(&self.directory, &self.build_directory, &self.engine);
        for directory in directories {
            for extension in OUTPUTS {
                remove(&directory.join(format!("{}.{extension}", self.job)))?;
            }
        }
        let settings = self.directory.join(format!("{}-config.tex", self.job));
        // It could be a link to another file.
        remove(&settings)?;
        fs::write(&settings, self.settings(document)).map_err(Error::write(&settings))?;
        let result = self.run_as_needed(document, accepts_errors);
        remove(&settings)?;
        let (run, directory) = result?;
        let output = Output {
            directory,
            job: self.job.clone(),
            package: run.package,
        };
        if document != Document::Strategy && !accepts_errors {
            self.make_pdf(&output)?;
        } else if accepts_errors {
            // Nothing may be drawn.
            self.make_pdf(&output).ok();
        }
        Ok(output)
    }

    fn settings(&self, document: Document) -> String {
        let common = [
            ("NoWatermarkExterne", "1"),
            ("NoHyperRef", "1"),
            (document.definition(), "1"),
        ];
        let definitions = self.definitions.iter().map(|(n, v)| (*n, v.as_str()));
        let mut settings: String = common
            .into_iter()
            .chain(definitions)
            .map(|(name, value)| format!("\\def\\{name}{{{value}}}"))
            .collect();
        if let Some(first) = self.first_sheet {
            // The package sets this counter after it reads this file.
            settings.push_str(&format!(
                "\\AtBeginDocument{{\\csname AMCid@etudstart\\endcsname={first}\\relax}}"
            ));
        }
        settings.push('\n');
        settings
    }

    fn run_as_needed(
        &mut self,
        document: Document,
        accepts_errors: bool,
    ) -> Result<(Run, PathBuf)> {
        let mut run = self.run(document)?;
        // latexmk does it by itself. The strategies do not need references.
        if run.rerun && !run.latexmk && document != Document::Strategy {
            run = self.run(document)?;
        }
        if !run.errors.is_empty() && !accepts_errors {
            let errors = run.errors;
            return Err(Error::Latex { document, errors });
        }
        let extensions = ["pdf", "dvi", "xdv", "amc"];
        let written = run
            .output
            .as_deref()
            .and_then(|output| output.rsplit_once('/'))
            .map(|(directory, _)| self.directory.join(directory));
        let directory = written
            .into_iter()
            .chain([self.directory.clone(), self.build_directory.clone()])
            .find(|directory| {
                extensions
                    .iter()
                    .any(|e| directory.join(format!("{}.{e}", self.job)).is_file())
            })
            .ok_or_else(|| Error::NoOutput(self.directory.join(format!("{}.pdf", self.job))))?;
        Ok((run, directory))
    }

    fn run(&mut self, document: Document) -> Result<Run> {
        let command = self.command_line();
        (self.log)(&format!("% {document}: {}", command.join(" ")));
        let mut child = self
            .engine
            .program(self.trusted)
            // LaTeX lists the files that it reads.
            .args(self.engine.is_latex().then_some("-recorder"))
            .args(&command[1..])
            .current_dir(&self.directory)
            // Keeps long paths on one line.
            .env("max_print_line", "10000")
            .env("TEXINPUTS", self.package.search_path())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|source| Error::Command {
                command: command[0].clone(),
                source,
            })?;
        let mut run = Run::default();
        let mut parser = Parser::new();
        if let Some(output) = child.stdout.take() {
            let mut output = BufReader::new(output);
            let mut line = Vec::new();
            while matches!(output.read_until(b'\n', &mut line), Ok(length) if length > 0) {
                let text = String::from_utf8_lossy(&line);
                let text = text.trim_end();
                (self.log)(text);
                parser.read(text, &mut run);
                line.clear();
            }
        }
        child.wait().map_err(|source| Error::Command {
            command: command[0].clone(),
            source,
        })?;
        Ok(run)
    }

    fn make_pdf(&mut self, output: &Output) -> Result<()> {
        if output.file("pdf").is_ok() {
            return Ok(());
        }
        let dvi = output.file("dvi").or_else(|_| output.file("xdv"))?;
        let pdf = dvi.with_extension("pdf");
        let chosen = self.engine.converter.as_deref();
        for converter in chosen.into_iter().chain(PDF_CONVERTERS) {
            (self.log)(&format!("% {converter}"));
            let mut command = amc_project::command(converter);
            if converter == "dvipdf" {
                command.args([&dvi, &pdf]);
            } else {
                command.arg("-o").args([&pdf, &dvi]);
            }
            let status = command
                .current_dir(&self.directory)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            match status {
                Ok(_) => return output.file("pdf").map(|_| ()),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(source) => {
                    return Err(Error::Command {
                        command: converter.into(),
                        source,
                    });
                }
            }
        }
        Err(Error::NoConverter)
    }
}

pub(crate) fn remove(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(Error::write(path)(error))
        }
        _ => Ok(()),
    }
}

/// Finds what matters in the output of LaTeX.
struct Parser {
    expressions: BTreeMap<&'static str, regex::Regex>,
    /// Lines that still belong to the last error.
    error_lines: usize,
}

impl Parser {
    fn new() -> Self {
        let expressions = [
            (
                "rerun",
                r"^LaTeX Warning:.*Rerun to get cross-references right|Warning: .*run twice",
            ),
            ("output", r"^Output written on (.*)\.[a-z]+ \("),
            ("log", r"^Latexmk:.*log file '(.*)'"),
            // With the option -file-line-error, errors do not start with `!`.
            ("error", r"^!|^[^\s:]+\.[a-zA-Z]+:[0-9]+: "),
            ("package", r"^AMC version: (.+)"),
        ];
        Self {
            expressions: expressions
                .into_iter()
                .map(|(name, expression)| (name, regex(expression)))
                .collect(),
            error_lines: 0,
        }
    }

    fn read(&mut self, line: &str, run: &mut Run) {
        let find = |name| {
            let captures = self.expressions[name].captures(line)?;
            Some(captures.get(1).map_or("", |c| c.as_str()).to_owned())
        };
        run.latexmk |= line.starts_with("Latexmk:");
        run.rerun |= find("rerun").is_some();
        run.package = find("package").or(run.package.take());
        run.output = find("output").or_else(|| find("log")).or(run.output.take());
        if self.error_lines > 0 {
            self.error_lines -= 1;
            if let Some(error) = run.errors.last_mut() {
                error.push('\n');
                error.push_str(line);
            }
        } else if find("error").is_some() {
            run.errors.push(line.to_owned());
            self.error_lines = ERROR_LINES - 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_the_files_of_the_document() {
        let engine = Engine::new("pdflatex");
        let limited = engine.program(false);
        let expected = ("openout_any".as_ref(), Some("p".as_ref()));
        assert!(limited.get_envs().any(|variable| variable == expected));
        for (value, any) in [("t", true), ("p", false), ("f", false), ("", false)] {
            assert_eq!(runs_any_program(value), any);
        }
        // On macOS, `PATH` is also given to it.
        let trusted = engine.program(true);
        assert!(
            trusted
                .get_envs()
                .all(|(name, _)| name != "openout_any" && name != "shell_escape")
        );
    }

    #[test]
    fn splits_engines() {
        for text in [
            "pdflatex",
            "latex+dvipdfmx",
            "latexmk -pdflua -outdir=_build",
        ] {
            assert_eq!(Engine::new(text).to_string(), text);
        }
        assert_eq!(Engine::new("  "), Engine::new("pdflatex"));
        let engine = Engine::new("latex+dvipdf  -a  -b");
        assert_eq!(engine.command, "latex");
        assert_eq!(engine.converter.as_deref(), Some("dvipdf"));
        assert_eq!(engine.arguments, ["-a", "-b"]);
    }

    #[test]
    fn recognizes_engines_that_run_commands() {
        for text in [
            "pdflatex",
            "latex+dvipdfmx -file-line-error -synctex=1",
            "pdflatex -output-directory _build",
        ] {
            assert!(!Engine::new(text).runs_commands(), "{text}");
        }
        for text in [
            "latexmk -pdf",
            "lualatex",
            "./pdflatex",
            "latex+./convert",
            "xelatex --shell-escape",
            "pdflatex -enable-write18",
            "pdflatex -fmt=other",
        ] {
            assert!(Engine::new(text).runs_commands(), "{text}");
        }
    }

    #[test]
    fn finds_the_output_directory() {
        for (text, expected) in [
            ("pdflatex", None),
            ("pdflatex -output-directory=.. -recorder", Some("..")),
            ("pdflatex --output-directory a", Some("a")),
            ("latexmk -pdflua -outdir=_build", Some("_build")),
            (
                "pdflatex -output-directory a -output-directory=/b",
                Some("/b"),
            ),
        ] {
            assert_eq!(Engine::new(text).output_directory(), expected, "{text}");
        }
    }

    #[test]
    fn reads_the_missing_letters() {
        let log = [
            "Missing character: There is no 中 (U+4E2D) in font Linux Libertine O/OT:script=latn;!",
            "Missing character: There is no 文 in font [lmroman10-regular]:mapping=tex-text;!",
            "Missing character: There is no 文 in font [lmroman10-regular]:mapping=tex-text;!",
            "Missing character: There is no ^^80 in font cmr10!",
            "Missing character: There is no ; in font nullfont!",
        ];
        let mut log = log.join("\r\n").into_bytes();
        log.extend(b"\nMissing character: There is no \xe9 in font cmr10!");
        let expected = [
            "^^80 (cmr10)",
            "^^e9 (cmr10)",
            "中 (U+4E2D)",
            "文 (lmroman10-regular)",
        ];
        assert!(missing_letters(&log).iter().eq(&expected));
    }

    #[test]
    fn reads_the_output_of_latex() {
        let mut run = Run::default();
        let mut parser = Parser::new();
        for line in [
            "AMC version: 1.7",
            "! Undefined control sequence.",
            "l.4 \\foo",
            "! not a second error",
            "",
            "./a.tex:12: Missing $ inserted.",
            "LaTeX Warning: Label(s) may have changed. Rerun to get cross-references right.",
            "",
            "Output written on _build/job.pdf (3 pages, 12 bytes).",
        ] {
            parser.read(line, &mut run);
        }
        assert_eq!(run.package.as_deref(), Some("1.7"));
        assert_eq!(run.output.as_deref(), Some("_build/job"));
        assert!(run.rerun && !run.latexmk);
        assert_eq!(run.errors.len(), 2);
        assert!(run.errors[0].ends_with("\n! not a second error"));
    }
}
