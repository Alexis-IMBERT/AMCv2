//! Prepares projects with a program that stands for LaTeX.

mod common;

use std::{fs, path::Path};

use amc_latex::{Document, Engine, Error, Settings, prepare, update_strategy};
use amc_project::{Module, Project};
use common::{case, compare, rows};
use tempfile::TempDir;

struct Exam {
    directory: TempDir,
}

impl Exam {
    /// `source` is added to the file read by the false LaTeX.
    fn new(source: &str) -> Self {
        let exam = Self {
            directory: tempfile::tempdir().unwrap(),
        };
        exam.options("");
        exam.source(source);
        exam
    }

    fn options(&self, options: &str) {
        let options = format!(
            "<project><texsrc>%PROJET/exam.tex</texsrc><filter>latex</filter>{options}</project>"
        );
        fs::write(self.path("options.xml"), options).unwrap();
    }

    fn source(&self, source: &str) {
        let source = format!("{source}\nfiles={}\n", case("exam").display());
        fs::write(self.path("exam.tex"), source).unwrap();
    }

    fn path(&self, name: &str) -> std::path::PathBuf {
        self.directory.path().join(name)
    }

    fn project(&self) -> Project {
        Project::open(self.directory.path()).unwrap()
    }

    fn settings(&self) -> Settings {
        let mut settings = Settings::from_project(&self.project()).unwrap();
        settings.engine = engine("");
        settings.allow_commands = true;
        settings.individual_solution = true;
        settings
    }

    fn prepare(&self, settings: &Settings) -> amc_latex::Result<amc_latex::Prepared> {
        prepare(&self.project(), settings, &mut |_| {})
    }

    /// Settings received by LaTeX, for each run.
    fn runs(&self) -> Vec<String> {
        let runs = fs::read_to_string(self.path("runs.txt")).unwrap_or_default();
        runs.lines().map(str::to_owned).collect()
    }
}

fn engine(arguments: &str) -> Engine {
    let tests = std::env::current_exe().unwrap();
    let name = format!("fake-latex{}", std::env::consts::EXE_SUFFIX);
    let path = tests
        .ancestors()
        .nth(2)
        .unwrap()
        .join("examples")
        .join(name);
    Engine::new(&format!("{} {arguments}", path.display()))
}

#[test]
fn prepares_a_project_as_amc() {
    for arguments in ["", "-output-directory=out"] {
        let exam = Exam::new("");
        let mut settings = exam.settings();
        settings.engine = engine(arguments);
        settings.sheets = 2;
        let prepared = exam.prepare(&settings).unwrap();
        assert_eq!(prepared.layout.defects, []);
        assert_eq!(prepared.variables["styversion"], "test");
        assert_eq!(prepared.documents.len(), 4);
        for (name, definition) in [
            ("DOC-sujet.pdf", "SujetExterne"),
            ("DOC-corrige.pdf", "CorrigeExterne"),
            ("DOC-catalog.pdf", "CatalogExterne"),
            ("DOC-indiv-solution.pdf", "CorrigeIndivExterne"),
        ] {
            let content = fs::read_to_string(exam.path(name)).unwrap();
            assert!(content.contains(definition), "{name}: {content}");
            assert!(content.contains(r"\def\AMCNombreCopies{2}"));
        }
        assert!(exam.path("DOC-calage.xy").is_file());
        assert!(!exam.path("amc-compiled-config.tex").exists());

        update_strategy(&exam.project(), &settings, &mut |_| {}).unwrap();
        compare(&exam.project(), &case("exam"));
        let runs = exam.runs();
        assert_eq!(runs.len(), 5);
        assert!(runs[4].contains(r"\def\ScoringExterne{1}"));
        assert!(runs[4].contains(r"\def\codeDigitExterne{squarebrackets}"));
    }
}

#[test]
fn runs_again_for_references() {
    let exam = Exam::new("references=");
    let mut settings = exam.settings();
    settings.solution = false;
    settings.catalog = false;
    settings.individual_solution = false;
    let prepared = exam.prepare(&settings).unwrap();
    let documents: Vec<_> = prepared.documents.into_keys().collect();
    assert_eq!(documents, [Document::Subject]);
    assert_eq!(exam.runs().len(), 2);
}

#[test]
fn keeps_the_previous_documents_after_an_error() {
    let exam = Exam::new("");
    exam.prepare(&exam.settings()).unwrap();
    let state = || {
        let mut files: Vec<_> = fs::read_dir(exam.directory.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.to_string_lossy().contains("DOC-"))
            .map(|path| (path.clone(), fs::read(path).unwrap()))
            .collect();
        files.sort();
        (files, rows(&exam.project(), "layout_box"))
    };
    let before = state();
    assert_eq!(before.0.len(), 5);

    // The last document cannot be made.
    exam.source("error=CorrigeIndivExterne");
    let error = exam.prepare(&exam.settings()).unwrap_err();
    let Error::Latex { document, errors } = error else {
        panic!("{error}");
    };
    assert_eq!(document, Document::IndividualSolution);
    assert_eq!(errors, ["! Undefined control sequence.\nl.1 \\foo\n"]);
    assert!(state() == before);

    let mut settings = exam.settings();
    settings.engine = Engine::new("no-such-latex");
    let error = exam.prepare(&settings).unwrap_err();
    assert!(matches!(error, Error::Command { .. }), "{error}");
    assert!(state() == before);
    let hidden = fs::read_dir(exam.directory.path()).unwrap();
    let hidden = hidden.filter(|e| {
        let name = e.as_ref().unwrap().file_name();
        name.to_string_lossy().starts_with(".amcv2")
    });
    assert_eq!(hidden.count(), 0);
}

#[test]
fn erases_scans_only_when_asked() {
    let exam = Exam::new("");
    exam.prepare(&exam.settings()).unwrap();
    let project = exam.project();
    let db = project.writable(Module::Capture, &[]).unwrap();
    db.execute(
        "INSERT INTO capture_page (src,student,page) VALUES ('a',1,1)",
        [],
    )
    .unwrap();
    drop(db);
    fs::create_dir_all(exam.path("cr/zooms")).unwrap();
    for name in ["cr/zooms/a.png", "cr/page-1.jpg", "cr/other.txt"] {
        fs::write(exam.path(name), "").unwrap();
    }

    let mut settings = exam.settings();
    let error = exam.prepare(&settings).unwrap_err();
    assert!(matches!(error, Error::AlreadyCaptured), "{error}");
    assert_eq!(rows(&project, "capture_page").len(), 1);

    settings.erase_captures = true;
    exam.prepare(&settings).unwrap();
    assert_eq!(rows(&project, "capture_page").len(), 0);
    assert!(!exam.path("cr/zooms").exists() && !exam.path("cr/page-1.jpg").exists());
    assert!(exam.path("cr/other.txt").exists());
    let backups = fs::read_dir(exam.path("data/amcv2-backup")).unwrap();
    assert_eq!(backups.count(), 5);
}

#[test]
fn asks_before_running_other_programs() {
    let refused = |source: &str, options: &str| {
        let exam = Exam::new(source);
        exam.options(options);
        let settings = Settings::from_project(&exam.project()).unwrap();
        match exam.prepare(&settings) {
            Err(Error::CommandNotAllowed(command)) => command,
            result => panic!("{result:?}"),
        }
    };
    let option = "<moteur_latex_b>pdflatex --shell-escape</moteur_latex_b>";
    assert_eq!(refused("", option), "pdflatex --shell-escape");
    let header = "%%AMC: latex_engine = latexmk -pdf";
    assert_eq!(refused(header, ""), "latexmk -pdf");
    let header = "% A title\n%%AMC: preprocess_command = \"./a b\" c";
    assert_eq!(refused(header, ""), "./a b c");
}

#[test]
fn writes_only_in_the_project() {
    for options in [
        "<jobname>../job</jobname>",
        "<doc_question>%HOME/exam.pdf</doc_question>",
        "<doc_setting>%PROJET/../a.xy</doc_setting>",
    ] {
        let exam = Exam::new("");
        exam.options(options);
        let error = Settings::from_project(&exam.project()).unwrap_err();
        assert!(matches!(error, Error::OutsideProject(_)), "{error}");
    }
}

#[cfg(unix)]
#[test]
fn changes_a_copy_of_the_source() {
    let exam = Exam::new("%%AMC:preprocess_command = \"./add me.sh\" references=");
    let script = exam.path("add me.sh");
    fs::write(&script, "#!/bin/sh\necho \"$1$AMC_JOBNAME\" >> \"$2\"\n").unwrap();
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    fs::set_permissions(&script, mode).unwrap();
    let before = fs::read(exam.path("exam.tex")).unwrap();
    exam.prepare(&exam.settings()).unwrap();
    // The line added by the script asks for a second run.
    assert_eq!(exam.runs().len(), 5);
    assert!(fs::read(exam.path("exam.tex")).unwrap() == before);
    let copy = fs::read_to_string(Path::new(&exam.path("DOC-filtered.tex"))).unwrap();
    assert_eq!(copy.matches("references=amc-compiled").count(), 1);
}
