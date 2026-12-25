//! Prepares projects with a program that stands for LaTeX.

mod common;

use std::{fs, path::Path};

use amc_latex::{Document, Engine, Error, Settings, missing_letters, prepare, update_strategy};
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
fn remembers_the_letters_that_the_subject_misses() {
    let exam = Exam::new("missing=中");
    let settings = exam.settings();
    let prepared = exam.prepare(&settings).unwrap();
    assert!(prepared.missing_letters.iter().eq(["中 (U+4E2D)"]));
    assert_eq!(missing_letters(&exam.project()).unwrap(), ["中 (U+4E2D)"]);

    // The subject stays after an error.
    exam.source("error=SujetExterne");
    exam.prepare(&settings).unwrap_err();
    assert_eq!(missing_letters(&exam.project()).unwrap().len(), 1);

    exam.source("");
    exam.prepare(&settings).unwrap();
    assert!(missing_letters(&exam.project()).unwrap().is_empty());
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
fn prepares_a_source_in_another_format() {
    let exam = Exam::new("");
    let options = "<project><texsrc>%PROJET/exam.txt</texsrc><filter>plain</filter>\
                   <nombre_copies>3</nombre_copies></project>";
    fs::write(exam.path("options.xml"), options).unwrap();
    // The false LaTeX reads one line of the preamble.
    let source = |more: &str| {
        let source = format!(
            "LaTeXEngine: {}\nLaTeX-Preambule: %\nfiles={}\n%\n{more}* a\n+ b\n- c\n",
            engine(""),
            case("exam").display()
        );
        fs::write(exam.path("exam.txt"), source).unwrap();
    };

    source("");
    let error = prepare(
        &exam.project(),
        &Settings::from_project(&exam.project()).unwrap(),
        &mut |_| {},
    );
    assert!(matches!(error, Err(Error::CommandNotAllowed(_))));
    exam.prepare(&exam.settings()).unwrap();
    let latex = fs::read_to_string(exam.path("DOC-filtered.tex")).unwrap();
    assert!(latex.contains("\\begin{question}{Q001}\na\n"));
    let project = exam.project();
    let engine = engine("").to_string();
    assert_eq!(project.options().text("moteur_latex_b"), Some(&*engine));
    assert_eq!(project.options().text("nombre_copies"), Some("3"));
    assert!(exam.runs()[0].contains("AMCNombreCopies"));

    // One sheet for each student of a list.
    source("PreAssociation: students.csv\n");
    let before = exam.runs().len();
    exam.prepare(&exam.settings()).unwrap();
    assert_eq!(exam.project().options().text("nombre_copies"), Some("0"));
    assert!(!exam.runs()[before].contains("AMCNombreCopies"));

    source("Titre: a\n");
    let error = exam.prepare(&exam.settings()).unwrap_err();
    assert!(
        error.to_string().ends_with(":5: unknown option: Titre"),
        "{error}"
    );
}

#[test]
fn removes_the_documents_of_the_previous_subject() {
    let exam = Exam::new("");
    exam.prepare(&exam.settings()).unwrap();
    let others = [
        "DOC-corrige.pdf",
        "DOC-catalog.pdf",
        "DOC-indiv-solution.pdf",
    ];
    assert!(others.iter().all(|name| exam.path(name).exists()));
    let mut settings = exam.settings();
    settings.solution = false;
    settings.catalog = false;
    settings.individual_solution = false;
    exam.prepare(&settings).unwrap();
    assert!(exam.path("DOC-sujet.pdf").exists());
    assert!(!others.iter().any(|name| exam.path(name).exists()));
}

#[test]
fn stores_the_options_given_by_the_source() {
    let exam = Exam::new("");
    let read = || fs::read_to_string(exam.path("options.xml")).unwrap();
    exam.options("<!-- note --><annote_position>none</annote_position><pdfform>1</pdfform>");
    // An error changes nothing.
    exam.source("error=CorrigeIndivExterne");
    let before = read();
    exam.prepare(&exam.settings()).unwrap_err();
    assert_eq!(read(), before);

    let engine = exam.settings().engine;
    exam.source(&format!("%%AMC:latex_engine={engine}"));
    let prepared = exam.prepare(&exam.settings()).unwrap();
    assert_eq!(prepared.options.len(), 3);
    let project = exam.project();
    let options = project.options();
    assert_eq!(options.text("pdfform"), Some("0"));
    assert_eq!(options.text("annote_position"), Some("marges"));
    assert_eq!(options.text("moteur_latex_b"), Some(&*engine.to_string()));
    assert_eq!(options.text("texsrc"), Some("%PROJET/exam.tex"));
    let after = read();
    assert!(after.contains("<!-- note -->"));
    exam.prepare(&exam.settings()).unwrap();
    assert_eq!(read(), after);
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
fn finds_the_documents_of_an_interrupted_preparation() {
    let exam = Exam::new("");
    for name in [".amcv2-a", ".amcv2-b"] {
        fs::create_dir(exam.path(name)).unwrap();
    }
    fs::write(exam.path(".amcv2-b/previous-0-DOC-sujet.pdf"), "").unwrap();
    let prepared = exam.prepare(&exam.settings()).unwrap();
    assert_eq!(prepared.interrupted, [exam.path(".amcv2-b")]);
    assert!(exam.path(".amcv2-b/previous-0-DOC-sujet.pdf").exists());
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
    // A folder cannot be removed as an image: the subject is stored anyway.
    fs::create_dir(exam.path("cr/name-1.jpg")).unwrap();
    let prepared = exam.prepare(&settings).unwrap();
    assert_eq!(prepared.not_removed, [exam.path("cr/name-1.jpg")]);
    assert_eq!(rows(&project, "capture_page").len(), 0);
    assert!(!exam.path("cr/zooms").exists() && !exam.path("cr/page-1.jpg").exists());
    assert!(exam.path("cr/other.txt").exists());
    let backups = fs::read_dir(exam.path("data/amcv2-backup")).unwrap();
    assert_eq!(backups.count(), 5);
}

#[test]
fn keeps_images_out_of_the_project() {
    let (exam, other) = (Exam::new(""), tempfile::tempdir().unwrap());
    exam.prepare(&exam.settings()).unwrap();
    let db = exam.project().writable(Module::Capture, &[]).unwrap();
    let sql = "INSERT INTO capture_page (src,student,page) VALUES ('a',1,1)";
    db.execute(sql, []).unwrap();
    drop(db);
    let images = ["page-1.jpg", "zooms"].map(|name| other.path().join(name));
    fs::write(&images[0], "").unwrap();
    fs::create_dir(&images[1]).unwrap();
    exam.options(&format!("<cr>{}</cr>", other.path().display()));
    let mut settings = exam.settings();
    settings.erase_captures = true;
    let prepared = exam.prepare(&settings).unwrap();
    assert_eq!(prepared.not_removed, images);
    assert!(images.iter().all(|path| path.exists()));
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
fn never_replaces_other_files() {
    for options in [
        "<jobname>../job</jobname>",
        "<doc_question>%PROJETS/exam.pdf</doc_question>",
        "<doc_setting>%PROJET/../a.xy</doc_setting>",
        "<build_dir>%PROJETS</build_dir>",
        // The source, whatever the case.
        "<doc_question>%PROJET/exam.tex</doc_question>",
        "<filtered_source>%PROJET/Exam.tex</filtered_source>",
        // Another output.
        "<doc_catalog>DOC-sujet.pdf</doc_catalog>",
        "<doc_solution>data/layout.sqlite</doc_solution>",
        "<doc_solution>folder.pdf</doc_solution>",
        "<jobname>exam</jobname><texsrc>exam-config.tex</texsrc>",
        // Files that LaTeX writes.
        "<jobname>exam</jobname><doc_question>exam.pdf</doc_question>",
        "<jobname>Exam</jobname><doc_setting>exam.xy</doc_setting>",
        "<jobname>exam</jobname><build_dir>out</build_dir><doc_catalog>out/exam.pdf</doc_catalog>",
        "<jobname>exam</jobname><doc_solution>given/exam.pdf</doc_solution>",
        "<doc_solution>amc-compiled.pdf</doc_solution>",
    ] {
        let exam = Exam::new("");
        exam.options(options);
        fs::create_dir(exam.path("folder.pdf")).unwrap();
        fs::copy(exam.path("exam.tex"), exam.path("exam-config.tex")).unwrap();
        let mut settings = exam.settings();
        if options.contains("given") {
            settings.engine = engine("-output-directory=given");
        }
        if options.contains("exam-config") {
            settings.source = exam.path("exam-config.tex");
        }
        let error = exam.prepare(&settings).unwrap_err();
        assert!(
            matches!(error, Error::ForbiddenOutput(_)),
            "{options}: {error}"
        );
        assert!(exam.runs().is_empty());
        assert!(exam.path("exam-config.tex").exists());
    }

    // The name used beside a source that is not in the project.
    let (exam, other) = (Exam::new(""), Exam::new(""));
    exam.options("<jobname>thesis</jobname>");
    let mut settings = exam.settings();
    settings.source = other.path("exam.tex");
    let error = exam.prepare(&settings).unwrap_err();
    assert!(matches!(error, Error::ForbiddenOutput(_)), "{error}");
}

#[test]
fn asks_before_writing_elsewhere() {
    let elsewhere = std::env::temp_dir();
    for directory in ["..", "a/../..", elsewhere.to_str().unwrap()] {
        for separator in [' ', '='] {
            let exam = Exam::new("");
            let mut settings = exam.settings();
            settings.allow_commands = false;
            let engine = format!("pdflatex -output-directory{separator}{directory}");
            settings.engine = Engine::new(&engine);
            match exam.prepare(&settings) {
                Err(Error::CommandNotAllowed(command)) => assert_eq!(command, engine),
                result => panic!("{result:?}"),
            }
        }
    }
}

#[cfg(unix)]
#[test]
fn does_not_follow_links_out_of_the_project() {
    let outside = tempfile::tempdir().unwrap();
    let file = outside.path().join("a.pdf");
    fs::write(&file, "kept").unwrap();
    for (link, target) in [
        ("out", outside.path().to_owned()),
        ("DOC-sujet.pdf", file.clone()),
        ("DOC-sujet.pdf", outside.path().join("missing.pdf")),
    ] {
        let exam = Exam::new("");
        std::os::unix::fs::symlink(&target, exam.path(link)).unwrap();
        if link == "out" {
            exam.options("<doc_question>out/a.pdf</doc_question>");
        }
        let error = exam.prepare(&exam.settings()).unwrap_err();
        assert!(matches!(error, Error::ForbiddenOutput(_)), "{error}");
    }
    let exam = Exam::new("");
    std::os::unix::fs::symlink(&file, exam.path("amc-compiled-config.tex")).unwrap();
    exam.prepare(&exam.settings()).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "kept");
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 1);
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

/// Adds what a scan of the first sheet stores.
fn capture(project: &Project, sheet: i64) {
    let path = project.database_path(Module::Capture);
    let db = rusqlite::Connection::open(path).unwrap();
    let sql =
        "INSERT INTO capture_page (src,student,page,copy) VALUES ('%PROJET/scans/1.png',?,1,0)";
    db.execute(sql, [sheet]).unwrap();
    fs::create_dir_all(project.directory().join("scans")).unwrap();
    fs::write(project.directory().join("scans/1.png"), "scan").unwrap();
}

fn sheets(project: &Project) -> (i64, i64) {
    let db = project.current(Module::Layout).unwrap();
    let sql = "SELECT MIN(student),MAX(student) FROM layout_page";
    db.query_row(sql, [], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
}

#[test]
fn keeps_the_subjects_that_were_handed_out() {
    let exam = Exam::new("reads=part.tex");
    fs::write(exam.path("part.tex"), "first").unwrap();
    fs::write(exam.path("other.txt"), "other").unwrap();
    exam.options("<listeetudiants>%PROJETS/list &amp; co.csv</listeetudiants>");
    let mut settings = exam.settings();
    settings.keep_previous = true;
    // There is nothing to keep yet.
    assert_eq!(exam.prepare(&settings).unwrap().previous, None);
    let first = rows(&exam.project(), "layout_box");
    let source = fs::read_to_string(exam.path("exam.tex")).unwrap();
    capture(&exam.project(), 1);
    fs::write(exam.path("data/amcv2-verified.sqlite"), "verified").unwrap();

    // The source changes before the next subject is made.
    exam.source("reads=part.tex\nnew=1");
    fs::write(exam.path("part.tex"), "second").unwrap();
    let previous = exam.prepare(&settings).unwrap().previous.unwrap();
    assert_eq!(previous.directory, exam.path("versions").join("1"));
    assert!(previous.has_source);
    let read = |name| fs::read_to_string(previous.directory.join(name)).unwrap();
    assert_eq!(read("exam.tex"), source);
    assert_eq!(read("part.tex"), "first");
    assert_eq!(read("other.txt"), "other");
    assert_eq!(read("scans/1.png"), "scan");
    assert_eq!(read("data/amcv2-verified.sqlite"), "verified");
    assert!(!previous.directory.join("versions").exists());

    let versions = exam.project().versions().unwrap();
    let [version] = &versions[..] else {
        panic!("{versions:?}")
    };
    assert_eq!(rows(&version.project, "layout_box"), first);
    assert_eq!(rows(&version.project, "capture_page").len(), 1);
    assert_eq!(rows(&exam.project(), "capture_page").len(), 0);
    let list = version.project.options().text("listeetudiants").unwrap();
    let list = version.project.shortcuts().resolve(list);
    let parent = exam.directory.path().parent().unwrap();
    assert_eq!(list, parent.join("list & co.csv"));

    // Each number is used only once, even after a subject that is not kept.
    assert_eq!(sheets(&version.project), (1, 2));
    assert_eq!(sheets(&exam.project()), (3, 4));
    settings.keep_previous = false;
    assert_eq!(exam.prepare(&settings).unwrap().previous, None);
    assert_eq!(sheets(&exam.project()), (3, 4));
    settings.keep_previous = true;
    exam.prepare(&settings).unwrap();
    assert_eq!(sheets(&exam.project()), (5, 6));
    let versions = exam.project().versions().unwrap();
    let numbers: Vec<_> = versions.iter().map(|version| version.number).collect();
    assert_eq!(numbers, [1, 2]);

    // The strategies are read for the same sheets.
    update_strategy(&exam.project(), &settings, &mut |_| {}).unwrap();
    let last = exam.runs().pop().unwrap();
    assert!(last.contains("AMCid@etudstart\\endcsname=5\\"), "{last}");
    let marked = rows(&exam.project(), "scoring_question");
    assert!(marked.iter().all(|row| row[0].as_i64() >= Some(5)));

    // After an error, the subject is still the current one.
    settings.package_options = "x".into();
    exam.source("error=SujetExterne");
    exam.prepare(&settings).unwrap_err();
    assert_eq!(exam.project().versions().unwrap().len(), 2);
    assert_eq!(sheets(&exam.project()), (5, 6));
}

#[test]
fn does_not_keep_a_source_that_may_be_another_one() {
    let exam = Exam::new("");
    let mut settings = exam.settings();
    settings.keep_previous = true;
    exam.prepare(&settings).unwrap();
    // As if AMC had made another subject since.
    let positions = exam.path("DOC-calage.xy");
    let content = fs::read_to_string(&positions).unwrap();
    fs::write(&positions, content + "\n").unwrap();
    let date = |name: &str, seconds| {
        let file = fs::File::options().write(true).open(exam.path(name));
        let date = std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
        file.unwrap().set_modified(date).unwrap();
    };
    date("DOC-calage.xy", 1_000);
    date("exam.tex", 2_000);
    let previous = exam.prepare(&settings).unwrap().previous.unwrap();
    assert!(!previous.has_source);
    assert!(!previous.directory.join("exam.tex").exists());

    fs::write(&positions, "changed").unwrap();
    date("DOC-calage.xy", 3_000);
    let previous = exam.prepare(&settings).unwrap().previous.unwrap();
    assert!(previous.has_source);
}

#[test]
fn keeps_a_subject_once_after_an_interruption() {
    let exam = Exam::new("");
    let mut settings = exam.settings();
    settings.keep_previous = true;
    exam.prepare(&settings).unwrap();
    let pdf = exam.path("cr/corrections/pdf");
    fs::create_dir_all(&pdf).unwrap();
    fs::write(pdf.join("1.pdf"), "sheet").unwrap();
    exam.prepare(&settings).unwrap();
    // The annotated sheets go with their subject.
    assert!(!pdf.join("1.pdf").exists());
    let kept = exam.path("versions/1");
    assert!(kept.join("cr/corrections/pdf/1.pdf").is_file());

    // As if the program had been stopped before the subject was replaced.
    make_again(&exam, &Project::open(&kept).unwrap());
    assert_eq!(sheets(&exam.project()), (1, 2));
    capture(&exam.project(), 1);
    let previous = exam.prepare(&settings).unwrap().previous.unwrap();
    assert_eq!(previous.directory, kept);
    let version = Project::open(&kept).unwrap();
    assert_eq!(rows(&version, "capture_page").len(), 1);
    assert_eq!(sheets(&exam.project()), (3, 4));

    // A folder that is not a project is left alone.
    fs::create_dir(exam.path("versions/2")).unwrap();
    let previous = exam.prepare(&settings).unwrap().previous.unwrap();
    assert_eq!(previous.directory, exam.path("versions").join("3"));
}

/// Copies the databases of a subject that was kept to the project, as if AMC had
/// made the same subject again.
fn make_again(exam: &Exam, kept: &Project) {
    for entry in fs::read_dir(kept.directory()).unwrap() {
        let entry = entry.unwrap();
        if entry.path().is_file() {
            fs::copy(entry.path(), exam.path("").join(entry.file_name())).unwrap();
        }
    }
    for module in Module::ALL {
        let copy = exam.project().database_path(module);
        fs::remove_file(&copy).unwrap();
        kept.copy_database(module, &copy).unwrap();
    }
}

#[test]
fn never_replaces_the_scans_of_a_subject_that_was_kept() {
    let exam = Exam::new("");
    let mut settings = exam.settings();
    settings.keep_previous = true;
    exam.prepare(&settings).unwrap();
    capture(&exam.project(), 1);
    let previous = exam.prepare(&settings).unwrap().previous.unwrap();
    let kept = Project::open(&previous.directory).unwrap();
    make_again(&exam, &kept);
    let clear = || {
        let path = exam.project().database_path(Module::Capture);
        let db = rusqlite::Connection::open(path).unwrap();
        db.execute("DELETE FROM capture_page", []).unwrap();
    };
    clear();

    // An error leaves the subject that was kept.
    let source = fs::read_to_string(exam.path("exam.tex")).unwrap();
    let options = settings.clone();
    exam.source("error=SujetExterne");
    exam.prepare(&settings).unwrap_err();
    fs::write(exam.path("exam.tex"), source).unwrap();
    assert_eq!(rows(&kept, "capture_page").len(), 1);

    // The new one is empty: the former one is enough.
    let previous = exam.prepare(&options).unwrap().previous.unwrap();
    assert_eq!(previous.directory, kept.directory());
    assert_eq!(rows(&kept, "capture_page").len(), 1);
    assert_eq!(sheets(&exam.project()), (3, 4));

    // Both have scans: nothing tells which ones are the right ones.
    make_again(&exam, &kept);
    clear();
    capture(&exam.project(), 2);
    let error = exam.prepare(&options).unwrap_err();
    assert!(matches!(error, Error::SameSubject(_)), "{error}");
    assert_eq!(rows(&kept, "capture_page").len(), 1);
    assert_eq!(rows(&exam.project(), "capture_page").len(), 1);
}

#[test]
fn finds_any_subject_that_was_kept() {
    let exam = Exam::new("");
    let mut settings = exam.settings();
    settings.keep_previous = true;
    exam.prepare(&settings).unwrap();
    capture(&exam.project(), 1);
    let first = exam.prepare(&settings).unwrap().previous.unwrap();
    let second = exam.prepare(&settings).unwrap().previous.unwrap();
    assert_ne!(first.directory, second.directory);

    // AMC makes the first one again: it does not become a third one.
    make_again(&exam, &Project::open(&first.directory).unwrap());
    let previous = exam.prepare(&settings).unwrap().previous.unwrap();
    assert_eq!(previous.directory, first.directory);
    assert_eq!(exam.project().versions().unwrap().len(), 2);
    assert_eq!(sheets(&exam.project()), (5, 6));
}

#[test]
fn keeps_a_subject_once_if_its_files_were_already_replaced() {
    let exam = Exam::new("");
    let mut settings = exam.settings();
    settings.keep_previous = true;
    exam.prepare(&settings).unwrap();
    capture(&exam.project(), 1);
    let first = exam.prepare(&settings).unwrap().previous.unwrap();
    let kept = Project::open(&first.directory).unwrap();
    let positions = fs::read(first.directory.join("DOC-calage.xy")).unwrap();

    // The program was stopped before the databases were written: they are those
    // of the former subject, but the files are those of the next one.
    let interrupt = || {
        for module in Module::ALL {
            let copy = exam.project().database_path(module);
            fs::remove_file(&copy).unwrap();
            kept.copy_database(module, &copy).unwrap();
        }
    };
    interrupt();
    let previous = exam.prepare(&settings).unwrap().previous.unwrap();
    assert_eq!(previous.directory, first.directory);
    assert_eq!(exam.project().versions().unwrap().len(), 1);
    assert_eq!(sheets(&exam.project()), (3, 4));
    let now = fs::read(first.directory.join("DOC-calage.xy")).unwrap();
    assert_eq!(now, positions);
    assert_eq!(rows(&kept, "capture_page").len(), 1);

    // Scans were read since then: they are not lost.
    interrupt();
    capture(&exam.project(), 2);
    let error = exam.prepare(&settings).unwrap_err();
    assert!(matches!(error, Error::SameSubject(_)), "{error}");
    assert_eq!(rows(&exam.project(), "capture_page").len(), 2);
}
