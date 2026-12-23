//! Makes small sheets anonymous, and reads the scores that come back.

use std::fs;

use amc_project::{Module, Project};
use amc_report::{
    Annotation, Anonymity, Anonymized, Error, Existing, Language, Problem, ProblemKind, Settings,
    State, anonymize, forget_external, read_external,
};
use hayro::{
    PixmapSettings, RenderCache, RenderSettings, hayro_interpret::InterpreterSettings,
    hayro_syntax::Pdf, vello_cpu::color::palette::css::WHITE,
};
use image::{Rgb, RgbImage};
use krilla::{Document, page::PageSettings};
use rusqlite::Connection;
use tempfile::TempDir;

/// The paper is 500 points by 700, with 144 units of the layout by inch. The
/// first sheet has two pages, with half as many pixels on the scans. The first
/// one is moved by 10 pixels, and has the name. The second sheet was filled by
/// hand, and the third one was printed for a given student.
///
/// Question 2 has no box, and an area for its score on the second page.
const LAYOUT: &str = "
    INSERT INTO layout_page (student,page,checksum,subjectpage,dpi,width,height,markdiameter)
    VALUES (1,1,1,1,144,1000,1400,20), (1,2,2,2,144,1000,1400,20),
           (2,1,3,3,144,1000,1400,20), (3,1,4,4,144,1000,1400,20);
    INSERT INTO layout_question (question,name) VALUES (1,'one'), (2,'essay, long');
    INSERT INTO layout_box (student,page,role,question,answer,xmin,xmax,ymin,ymax) VALUES
    (1,1,1,1,1,200,240,400,440), (2,1,1,1,1,200,240,400,440), (3,1,1,1,1,200,240,400,440),
    (1,2,1,1,2,200,240,400,440), (1,2,100,2,0,600,800,1000,1100);
    INSERT INTO layout_zone (student,page,zone,flags,xmin,xmax,ymin,ymax) VALUES
    (1,1,'__n',1,400,900,200,300), (2,1,'__n',1,400,900,200,300), (1,1,'other',0,0,100,500,600);
    INSERT INTO layout_association (student,id) VALUES (3,'17');";
const CAPTURE: &str = "
    INSERT INTO capture_page (src,student,page,copy,timestamp_auto,timestamp_manual,a,b,c,d,e,f)
    VALUES ('%PROJET/scans/1.png',1,1,0,1,0,0.5,0,0,0.5,10,10),
           ('%PROJET/scans/2.png',1,2,0,1,0,0.5,0,0,0.5,0,0),
           (NULL,2,1,0,0,1,NULL,NULL,NULL,NULL,NULL,NULL),
           (NULL,3,1,0,0,1,NULL,NULL,NULL,NULL,NULL,NULL);";
const GREEN: Rgb<u8> = Rgb([200, 255, 200]);

struct Exam {
    directory: TempDir,
    project: Project,
    settings: Settings,
    annotation: Annotation,
    anonymity: Anonymity,
}

impl Exam {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = |name: &str| directory.path().join(name);
        fs::write(path("options.xml"), "<project></project>").unwrap();
        let mut subject = Document::new();
        for _ in 0..4 {
            subject.start_page_with(PageSettings::from_wh(500.0, 700.0).unwrap());
        }
        fs::write(path("DOC-sujet.pdf"), subject.finish().unwrap()).unwrap();
        fs::create_dir(path("scans")).unwrap();
        for name in ["1", "2"] {
            let scan = RgbImage::from_pixel(500, 700, GREEN);
            scan.save(path(&format!("scans/{name}.png"))).unwrap();
        }
        let project = Project::open(directory.path()).unwrap();
        // The marks do not exist yet, nor do the associations.
        for (module, sql) in [(Module::Layout, LAYOUT), (Module::Capture, CAPTURE)] {
            project.create(module).unwrap();
            let db = Connection::open(project.database_path(module)).unwrap();
            db.execute_batch(sql).unwrap();
        }
        let past = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1000);
        let layout = project.database_path(Module::Layout);
        let layout = fs::File::options().write(true).open(layout).unwrap();
        layout.set_modified(past).unwrap();
        Self {
            settings: Settings::from_project(&project).unwrap(),
            annotation: Annotation::from_project(&project, Language::English).unwrap(),
            anonymity: Anonymity::default(),
            directory,
            project,
        }
    }

    fn anonymize(&self) -> Anonymized {
        let Self {
            project,
            settings,
            annotation,
            anonymity,
            ..
        } = self;
        anonymize(project, settings, annotation, anonymity, None).unwrap()
    }

    /// Identifiers of the sheets.
    fn identifiers(&self) -> Vec<String> {
        let db = self.project.database(Module::Association).unwrap();
        let sql = "SELECT anonymousid FROM association_anonymize ORDER BY student";
        let mut statement = db.prepare(sql).unwrap();
        let rows = statement.query_map([], |row| row.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    }

    fn external(&self) -> Vec<(i64, i64, f64)> {
        let db = self.project.database(Module::Scoring).unwrap();
        let sql = "SELECT student,question,score FROM scoring_external ORDER BY 1,2";
        let mut statement = db.prepare(sql).unwrap();
        let rows = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap();
        rows.map(Result::unwrap).collect()
    }
}

/// Pages of a file, with one pixel for two units of the layout.
fn pages(file: &[u8]) -> Vec<RgbImage> {
    let pdf = Pdf::new(file.to_vec()).unwrap();
    let draw = |page| {
        let settings = PixmapSettings {
            bg_color: WHITE,
            ..Default::default()
        };
        let pixels = hayro::render(
            page,
            &RenderCache::new(),
            &InterpreterSettings::default(),
            &RenderSettings::default(),
            &settings,
        );
        let data = pixels.data().iter().flat_map(|p| [p.r, p.g, p.b]);
        RgbImage::from_raw(500, 700, data.collect()).unwrap()
    };
    pdf.pages().iter().map(draw).collect()
}

fn is_near(image: &RgbImage, x: u32, y: u32, color: [u8; 3]) -> bool {
    let pixel = image.get_pixel(x, y).0;
    pixel.iter().zip(color).all(|(a, b)| a.abs_diff(b) < 20)
}

fn has_text(image: &RgbImage, xs: std::ops::Range<u32>, ys: std::ops::Range<u32>) -> bool {
    let mut points = ys.flat_map(|y| xs.clone().map(move |x| (x, y)));
    points.any(|(x, y)| {
        let [red, green, blue] = image.get_pixel(x, y).0;
        red > green.max(blue).saturating_add(100)
    })
}

#[test]
fn hides_the_name() {
    let exam = Exam::new();
    let result = exam.anonymize();
    let problem = |student, kind| Problem {
        student,
        copy: 0,
        kind,
    };
    let problems = [
        problem(3, ProblemKind::NothingHidden),
        problem(3, ProblemKind::NamedPage { page: 1 }),
    ];
    assert_eq!(result.annotated.problems, problems);
    let states: Vec<_> = result.annotated.sheets.iter().map(|s| s.state).collect();
    assert_eq!(states, [State::Written, State::Written, State::Empty]);

    let identifiers = exam.identifiers();
    let file = &result.annotated.sheets[0].file;
    let name = format!("anonymous/{}.pdf", identifiers[0]);
    assert_eq!(*file, exam.directory.path().join(name));
    let bytes = fs::read(file).unwrap();
    for word in ["/Title", "/Creator", "/Author", "/Subject"] {
        let found = bytes
            .windows(word.len())
            .any(|part| part == word.as_bytes());
        assert!(!found, "{word}");
    }
    let pages = pages(&bytes);
    assert_eq!(pages.len(), 2);
    // The name is at (400, 200)-(900, 300) on the subject.
    let (left, top, right, bottom) = (210, 110, 460, 160);
    for (x, y) in [(left + 5, top + 25), (right - 5, bottom - 25), (335, 115)] {
        assert!(is_near(&pages[0], x, y, [255; 3]), "{x} {y}");
    }
    assert!(is_near(&pages[0], (left + right) / 2, bottom, [0; 3]));
    for (x, y) in [
        (left - 5, top),
        (right + 5, top),
        (left, bottom + 5),
        (20, 280),
    ] {
        assert!(is_near(&pages[0], x, y, GREEN.0), "{x} {y}");
    }
    // The identifier is on all the pages, and the question on its own.
    for page in &pages {
        assert!(has_text(page, 0..150, 0..40));
        assert!(!has_text(page, 0..500, 40..490));
    }
    assert!(!has_text(&pages[0], 300..400, 500..550));
    assert!(has_text(&pages[1], 300..400, 500..550));
}

#[test]
fn keeps_what_the_teacher_wrote() {
    let mut exam = Exam::new();
    let first = exam.anonymize();
    let identifiers = exam.identifiers();
    let scores = first.scores.unwrap();
    assert_eq!(scores, exam.directory.path().join("anonymous/external.csv"));
    let mut sorted = identifiers.clone();
    sorted.sort();
    let expected = format!("aID,\"essay, long\"\n{},\n", sorted.join(",\n"));
    assert_eq!(fs::read_to_string(&scores).unwrap(), expected);

    // The files do not change, nor do the identifiers.
    fs::write(&first.annotated.sheets[0].file, "with remarks").unwrap();
    let second = exam.anonymize();
    assert_eq!(second.annotated.sheets[0].state, State::Unchanged);
    assert_eq!(second.scores.as_ref(), Some(&scores));
    assert_eq!(exam.identifiers(), identifiers);
    fs::write(&scores, format!("aID;essay, long\n{};2\n", identifiers[0])).unwrap();
    let third = exam.anonymize();
    let other = scores.with_file_name("external-2.csv");
    assert_eq!(third.scores, Some(other.clone()));
    assert_eq!(fs::read_to_string(other).unwrap(), expected);
    assert!(fs::read_to_string(&scores).unwrap().contains(";2"));

    // The layout has another time, as in a copy of the project.
    let layout = exam.project.database_path(Module::Layout);
    let layout = fs::File::options().write(true).open(layout).unwrap();
    let time = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    layout.set_modified(time).unwrap();
    let copied = exam.anonymize();
    let states = |result: &Anonymized| -> Vec<_> {
        let sheets = result.annotated.sheets.iter();
        sheets.map(|sheet| sheet.state).collect()
    };
    assert_eq!(
        states(&copied),
        [State::Unchanged, State::Written, State::Empty]
    );
    let modified = |result: &Anonymized| -> Vec<_> {
        let problems = result.annotated.problems.iter();
        let modified = problems.filter(|problem| problem.kind == ProblemKind::ModifiedFile);
        modified.map(|problem| problem.student).collect()
    };
    assert_eq!(modified(&copied), [1]);
    let file = &first.annotated.sheets[0].file;
    assert_eq!(fs::read_to_string(file).unwrap(), "with remarks");

    // The same without the fingerprints, as for the files of AMC.
    let fingerprints = layout_folder(&exam).join("amcv2-anonymous.sqlite");
    fs::remove_file(&fingerprints).unwrap();
    let opened = fs::File::options().write(true).open(file).unwrap();
    opened.set_modified(time).unwrap();
    // Windows does not replace a file that is open.
    drop(opened);
    assert_eq!(modified(&exam.anonymize()), [1]);
    fs::write(&fingerprints, "damaged").unwrap();
    assert_eq!(modified(&exam.anonymize()), [1]);
    fs::remove_file(&fingerprints).unwrap();

    exam.anonymity.existing = Existing::Replace;
    assert_eq!(states(&exam.anonymize())[0], State::Written);
    exam.anonymity.existing = Existing::Update;
    assert_eq!(states(&exam.anonymize())[0], State::Written);
    exam.anonymity.existing = Existing::Keep;
    assert_eq!(exam.anonymize().annotated.sheets[0].state, State::Unchanged);
}

fn layout_folder(exam: &Exam) -> std::path::PathBuf {
    exam.project.data_directory()
}

#[test]
fn leaves_out_the_sheets_where_the_name_may_be_visible() {
    let mut exam = Exam::new();
    let path = exam.project.database_path(Module::Capture);
    let sql = "UPDATE capture_page SET a=NULL WHERE student=1";
    Connection::open(path).unwrap().execute(sql, []).unwrap();
    let unlocated = ProblemKind::UnlocatedPage { page: 1 };
    let sheet = |result: &Anonymized| {
        let found = result.annotated.problems.iter();
        assert_eq!(found.filter(|p| p.kind == unlocated).count(), 1);
        result.annotated.sheets[0].clone()
    };
    let withheld = sheet(&exam.anonymize());
    assert_eq!(withheld.state, State::Withheld);
    assert!(!withheld.file.exists());
    exam.anonymity.unlocated = true;
    let written = sheet(&exam.anonymize());
    assert_eq!(written.state, State::Written);
    assert!(written.file.exists());

    // The file is not removed, but this is told.
    exam.anonymity.unlocated = false;
    for (existing, state) in [
        (Existing::Update, State::Unchanged),
        (Existing::Replace, State::Withheld),
    ] {
        exam.anonymity.existing = existing;
        let result = exam.anonymize();
        assert_eq!(sheet(&result).state, state);
        let file = written.file.clone();
        let kinds = result.annotated.problems.iter().map(|p| &p.kind);
        assert!(
            kinds
                .into_iter()
                .any(|kind| *kind == ProblemKind::UnsafeFile { file: file.clone() })
        );
    }
}

#[test]
fn needs_enough_identifiers() {
    let mut exam = Exam::new();
    exam.anonymity.model = "ABC".into();
    let result = anonymize(
        &exam.project,
        &exam.settings,
        &exam.annotation,
        &exam.anonymity,
        None,
    );
    assert!(matches!(result, Err(Error::ShortIdentifiers(model)) if model == "ABC"));
    assert_eq!(exam.identifiers(), [""; 0]);
}

#[test]
fn reads_the_scores() {
    let exam = Exam::new();
    exam.anonymize();
    let [a, b, c] = exam.identifiers().try_into().unwrap();
    let file = exam.directory.path().join("scores.csv");
    let read = |text: &str, replace| {
        fs::write(&file, text).unwrap();
        read_external(&exam.project, &file, replace)
    };
    // As a French spreadsheet writes it.
    let text = format!(
        "\u{feff}aID;\"essay, long\";one;note\r\n{a};1,5;;x\r\n{b};-1;2;\r\n{c};12/20;;\r\nZZ;3;;\r\n;;;\r\n"
    );
    let result = read(&text, false).unwrap();
    assert_eq!((result.scores, result.sheets), (3, 3));
    assert_eq!(result.unknown_identifiers, ["ZZ"]);
    assert_eq!(result.unknown_questions, ["note"]);
    assert_eq!(result.existing, []);
    assert_eq!(result.invalid.len(), 1);
    assert_eq!(result.invalid[0].score, "12/20");
    assert_eq!(exam.external(), [(1, 2, 1.5), (2, 1, 2.0), (2, 2, -1.0)]);

    // The case does not matter.
    let small = a.to_lowercase();
    let text = format!("aID,\"essay, long\"\n{small},2\n{b},-1\n{a},3\n");
    let result = read(&text, false).unwrap();
    assert_eq!((result.scores, result.existing.len()), (0, 2));
    let result = read(&text, true).unwrap();
    assert_eq!((result.scores, result.existing.len()), (1, 1));
    assert_eq!(result.existing[0].score, "3");
    assert_eq!(exam.external(), [(1, 2, 2.0), (2, 1, 2.0), (2, 2, -1.0)]);

    assert!(matches!(
        read("id;one\n1;2\n", false),
        Err(Error::NoIdentifiers(_))
    ));
    assert!(matches!(
        read("aID;two\n1;2\n", false),
        Err(Error::NoQuestions(_))
    ));
    assert_eq!(forget_external(&exam.project).unwrap(), 3);
}
