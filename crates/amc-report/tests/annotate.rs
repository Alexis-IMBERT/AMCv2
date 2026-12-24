//! Annotates small sheets, and looks at the pages.

use std::{
    fs,
    path::{Path, PathBuf},
};

use amc_project::{Module, Project};
use amc_report::{
    Annotated, Annotation, Error, Existing, Language, MailKind, Mailing, NotSentReason, Position,
    ProblemKind, Settings, State, annotate, existing_sheets,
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
/// first sheet has a scan with half as many pixels, moved by 10 pixels. The
/// second one was filled by hand.
///
/// Question 1: the second answer is correct. The first sheet has the first and
/// the second one, the second sheet has nothing. Question 2 has an area for
/// its score, and no box. Question 3 is indicative.
const LAYOUT: &str = "
    INSERT INTO layout_page (student,page,checksum,subjectpage,dpi,width,height,markdiameter)
    VALUES (1,1,1,1,144,1000,1400,20), (1,2,2,2,144,1000,1400,0),
           (2,1,3,3,144,1000,1400,20), (2,2,4,4,144,1000,1400,0);
    INSERT INTO layout_box (student,page,role,question,answer,xmin,xmax,ymin,ymax) VALUES
    (1,1,1,1,1,200,240,400,440), (1,1,1,1,2,200,240,500,540), (1,1,1,1,3,200,240,600,640),
    (1,1,1,3,1,200,240,800,840), (1,1,100,2,0,600,800,1000,1100),
    (2,1,1,1,1,200,240,400,440), (2,1,1,1,2,200,240,500,540), (2,1,1,1,3,200,240,600,640),
    (2,1,1,3,1,200,240,800,840);
    INSERT INTO layout_correctedpages (student,page) VALUES (1,2);";
const CAPTURE: &str = "
    INSERT INTO capture_page (src,student,page,copy,timestamp_auto,timestamp_manual,a,b,c,d,e,f)
    VALUES ('%PROJET/scans/1.png',1,1,0,1,0,0.5,0,0,0.5,10,10),
           (NULL,2,1,0,0,1,NULL,NULL,NULL,NULL,NULL,NULL);
    INSERT INTO capture_zone (student,page,copy,type,id_a,id_b,total,black,manual) VALUES
    (1,1,0,4,1,1,100,90,-1), (1,1,0,4,1,2,100,90,-1), (1,1,0,4,1,3,100,10,-1),
    (1,1,0,4,3,1,100,90,-1),
    (2,1,0,4,1,1,-1,-1,0), (2,1,0,4,1,2,-1,-1,0), (2,1,0,4,1,3,-1,-1,1),
    (2,1,0,4,3,1,-1,-1,0);
    INSERT INTO capture_variables (name,value) VALUES ('annotate_source_change',1000);";
const SCORING: &str = "
    INSERT INTO scoring_variables (name,value) VALUES
    ('darkness_threshold','0.5'), ('darkness_threshold_up','1'), ('mark_max','20');
    INSERT INTO scoring_alias (student,see) VALUES (2,1);
    INSERT INTO scoring_question (student,question,type,indicative) VALUES
    (1,1,1,0), (1,2,1,0), (1,3,1,1);
    INSERT INTO scoring_answer (student,question,answer,correct) VALUES
    (1,1,1,0), (1,1,2,1), (1,1,3,0), (1,3,1,0);
    INSERT INTO scoring_score (student,copy,question,score,max,why) VALUES
    (1,0,1,0.5,1,''), (1,0,2,1,1,''), (1,0,3,0,1,''), (2,0,1,0,1,'');
    INSERT INTO scoring_mark (student,copy,total,max,mark) VALUES (1,0,1.5,2,15), (2,0,0,2,0);";
const ASSOCIATION: &str = "
    INSERT INTO association_association (student,copy,auto) VALUES (1,0,'17');";

/// The verdict covers what is behind it with white.
const OPTIONS: &str = "<project>
    <listeetudiants>%PROJET/students.csv</listeetudiants>
    <liste_key>id</liste_key>
    <verdict>%(ID) %s/%m</verdict>
</project>";

struct Exam {
    directory: TempDir,
    project: Project,
    settings: Settings,
    annotation: Annotation,
}

impl Exam {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = |name: &str| directory.path().join(name);
        fs::write(path("options.xml"), OPTIONS).unwrap();
        fs::write(path("students.csv"), "id;surname;name\n17;Élan;Zoé\n").unwrap();
        fs::write(path("DOC-sujet.pdf"), empty_pages(4)).unwrap();
        fs::create_dir(path("scans")).unwrap();
        // Light green, unlike what is drawn.
        let scan = RgbImage::from_pixel(500, 700, Rgb([200, 255, 200]));
        scan.save(path("scans/1.png")).unwrap();
        let project = Project::open(directory.path()).unwrap();
        for module in Module::ALL {
            project.create(module).unwrap();
        }
        for (module, sql) in [
            (Module::Layout, LAYOUT),
            (Module::Capture, CAPTURE),
            (Module::Scoring, SCORING),
            (Module::Association, ASSOCIATION),
        ] {
            let db = Connection::open(project.database_path(module)).unwrap();
            db.execute_batch(sql).unwrap();
        }
        Self {
            settings: Settings::from_project(&project).unwrap(),
            annotation: Annotation::from_project(&project, Language::English).unwrap(),
            directory,
            project,
        }
    }

    fn annotate(&self) -> Annotated {
        annotate(&self.project, &self.settings, &self.annotation, None).unwrap()
    }

    fn file(&self, name: &str) -> PathBuf {
        let reports = self.directory.path().join("cr/corrections/pdf");
        reports.join(name)
    }

    fn associate(&self, sql: &str) {
        let path = self.project.database_path(Module::Association);
        Connection::open(path).unwrap().execute(sql, []).unwrap();
    }

    fn registered(&self) -> Vec<String> {
        let db = self.project.database(Module::Report).unwrap();
        let sql = "SELECT type||' '||student||' '||copy||' '||file FROM report_student ORDER BY 1";
        let mut statement = db.prepare(sql).unwrap();
        let rows = statement.query_map([], |row| row.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    }
}

fn empty_pages(count: usize) -> Vec<u8> {
    let mut document = Document::new();
    for _ in 0..count {
        document.start_page_with(PageSettings::from_wh(500.0, 700.0).unwrap());
    }
    document.finish().unwrap()
}

/// Pages of a file, with one pixel for two units of the layout.
fn pages(file: &Path) -> Vec<Image> {
    let pdf = Pdf::new(fs::read(file).unwrap()).unwrap();
    let draw = |page| {
        let pixels = hayro::render(
            page,
            &RenderCache::new(),
            &InterpreterSettings::default(),
            &RenderSettings::default(),
            &PixmapSettings {
                bg_color: WHITE,
                ..Default::default()
            },
        );
        let (width, height) = (pixels.width().into(), pixels.height().into());
        assert_eq!((width, height), (500, 700));
        let data = pixels.data().iter().flat_map(|p| [p.r, p.g, p.b]);
        Image(RgbImage::from_raw(width, height, data.collect()).unwrap())
    };
    pdf.pages().iter().map(draw).collect()
}

struct Image(RgbImage);

#[derive(Debug, PartialEq)]
enum Ink {
    Red,
    Blue,
    Black,
    /// The color of the scan.
    Green,
    White,
}

impl Image {
    fn ink(&self, x: u32, y: u32) -> Option<Ink> {
        let Rgb([red, green, blue]) = *self.0.get_pixel(x, y);
        let (dark, light) = (|level: u8| level < 100, |level: u8| level > 240);
        Some(match (red, green, blue) {
            (r, g, b) if light(r) && dark(g) && dark(b) => Ink::Red,
            (r, g, b) if dark(r) && dark(g) && light(b) => Ink::Blue,
            (r, g, b) if dark(r) && dark(g) && dark(b) => Ink::Black,
            (r, g, b) if light(r) && light(g) && light(b) => Ink::White,
            (190..=210, 240.., 190..=210) => Ink::Green,
            _ => return None,
        })
    }

    /// Smallest rectangle with all the reddish pixels of an area.
    fn red(&self, xs: std::ops::Range<u32>, ys: std::ops::Range<u32>) -> Option<[u32; 4]> {
        let points = ys.flat_map(|y| xs.clone().map(move |x| (x, y)));
        let reddish = |(x, y): &(u32, u32)| {
            let Rgb([red, green, blue]) = *self.0.get_pixel(*x, *y);
            // The sides of the letters are not completely red.
            red > green.max(blue).saturating_add(30)
        };
        points.filter(reddish).fold(None, |area, (x, y)| {
            let [x1, y1, x2, y2] = area.unwrap_or([x, y, x, y]);
            Some([x1.min(x), y1.min(y), x2.max(x), y2.max(y)])
        })
    }
}

#[test]
fn draws_on_the_scan() {
    let mut exam = Exam::new();
    exam.annotation.position = Position::Margin;
    let result = exam.annotate();
    assert_eq!(result.problems, []);
    let sheets: Vec<_> = result.sheets.iter().map(|s| (&s.file, s.state)).collect();
    let files = [exam.file("0002.pdf"), exam.file("0001-Elan_Zoe.pdf")];
    let expected: Vec<_> = files.iter().map(|file| (file, State::Written)).collect();
    assert_eq!(sheets, expected);
    let expected = ["1 1 0 0001-Elan_Zoe.pdf", "1 2 0 0002.pdf"];
    assert_eq!(exam.registered(), expected);

    let pages = pages(&files[1]);
    assert_eq!(pages.len(), 1);
    let page = &pages[0];
    assert_eq!(page.ink(400, 600), Some(Ink::Green));
    // A circle for the wrong answer, a cross for the correct one: the center
    // of the first box is at (220, 420) on the subject.
    assert_eq!(page.ink(120, 220), Some(Ink::Green));
    let radius = 14;
    assert_eq!(page.ink(120 + radius, 220), Some(Ink::Red));
    assert_eq!(page.ink(120, 220 - radius), Some(Ink::Red));
    assert_eq!(page.ink(120, 270), Some(Ink::Blue));
    // Nothing on the others: not ticked, or indicative.
    for y in [320, 420] {
        assert_eq!(page.red(100..140, y - 20..y + 20), None);
    }
    // The score is 5 mm from the left side, at the height of the boxes.
    let [left, top, _, bottom] = page.red(0..100, 200..340).unwrap();
    assert!((14..=16).contains(&left), "{left}");
    assert!(
        (268..=272).contains(&((top + bottom) / 2)),
        "{top} {bottom}"
    );
    // The other score is as wide or as high as its area.
    let [left, top, right, bottom] = page.red(300..500, 400..700).unwrap();
    assert!(left >= 309 && right <= 411 && top >= 509 && bottom <= 561);
    assert!(right - left >= 96 || bottom - top >= 46);
    // The header is 3 mm from the corner, on a white rectangle.
    let [left, top, right, _] = page.red(0..500, 0..60).unwrap();
    assert!((7..=10).contains(&left) && (7..=10).contains(&top) && right > 60);
    assert_eq!(page.ink(left - 2, top + 5), Some(Ink::White));
}

#[test]
fn draws_on_the_subject() {
    let mut exam = Exam::new();
    exam.annotation.whole_subject = true;
    exam.annotation.position = Position::Nowhere;
    assert_eq!(exam.annotate().problems, []);
    let sheet = pages(&exam.file("0002.pdf"));
    assert_eq!(sheet.len(), 2);
    // The box chosen by hand is filled, and it is wrong.
    assert_eq!(sheet[0].ink(110, 310), Some(Ink::Black));
    assert_eq!(sheet[0].ink(124, 310), Some(Ink::Red));
    assert_eq!(sheet[0].ink(110, 260), Some(Ink::Red));
    assert_eq!(sheet[0].ink(110, 210), Some(Ink::White));
    // Neither scores nor header on the page without boxes.
    assert_eq!(sheet[1].red(0..500, 0..700), None);
    assert_eq!(pages(&exam.file("0001-Elan_Zoe.pdf")).len(), 2);
}

#[test]
fn adds_the_solution() {
    let mut exam = Exam::new();
    exam.annotation.solution = true;
    let result = exam.annotate();
    let kinds: Vec<_> = result.problems.iter().map(|p| &p.kind).collect();
    assert_eq!(kinds, [&ProblemKind::MissingSolution; 2]);

    let solution = exam.directory.path().join("DOC-indiv-solution.pdf");
    fs::write(&solution, empty_pages(2)).unwrap();
    assert_eq!(exam.annotate().problems, []);
    assert_eq!(pages(&exam.file("0001-Elan_Zoe.pdf")).len(), 2);
    assert_eq!(pages(&exam.file("0002.pdf")).len(), 1);

    fs::write(&solution, empty_pages(1)).unwrap();
    let problems = exam.annotate().problems;
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].kind, ProblemKind::MissingSourcePage { page: 2 });

    fs::write(&solution, "not a PDF").unwrap();
    let result = annotate(&exam.project, &exam.settings, &exam.annotation, None);
    assert!(matches!(result, Err(Error::Read { path, .. }) if path == solution));
}

#[test]
fn makes_one_file() {
    let mut exam = Exam::new();
    exam.annotation.single_file = true;
    let result = annotate(
        &exam.project,
        &exam.settings,
        &exam.annotation,
        Some(&[(1, 0)]),
    );
    let file = &result.unwrap().sheets[0].file;
    assert_eq!(*file, exam.file("Selected_students.pdf"));
    assert_eq!(pages(file).len(), 1);
    exam.annotate();
    assert_eq!(pages(&exam.file("All_students.pdf")).len(), 2);
    assert_eq!(exam.registered(), [""; 0]);
    let result = annotate(
        &exam.project,
        &exam.settings,
        &exam.annotation,
        Some(&[(9, 0)]),
    );
    assert!(matches!(result, Err(Error::NoSheets)));
}

#[test]
fn keeps_the_files_that_are_up_to_date() {
    let mut exam = Exam::new();
    // Files that are older than the marks.
    let past = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1000);
    for name in ["options.xml", "students.csv", "data/association.sqlite"] {
        let path = exam.directory.path().join(name);
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(past).unwrap();
    }
    let states = |exam: &Exam| {
        let sheets = exam.annotate().sheets;
        sheets.iter().map(|sheet| sheet.state).collect::<Vec<_>>()
    };
    exam.annotation.existing = Existing::Update;
    assert_eq!(states(&exam), [State::Written; 2]);
    let sent = "UPDATE report_student SET mail_status=1";
    let report = Connection::open(exam.project.database_path(Module::Report)).unwrap();
    report.execute(sent, []).unwrap();
    assert_eq!(states(&exam), [State::Unchanged; 2]);
    // What was sent by email is not forgotten.
    let sql = "SELECT SUM(mail_status) FROM report_student";
    let count: i64 = report.query_row(sql, [], |row| row.get(0)).unwrap();
    assert_eq!(count, 2);

    fs::remove_file(exam.file("0002.pdf")).unwrap();
    assert_eq!(states(&exam), [State::Written, State::Unchanged]);

    let capture = Connection::open(exam.project.database_path(Module::Capture)).unwrap();
    let change = "UPDATE capture_variables SET value=9999999999 WHERE name LIKE 'annotate%'";
    capture.execute(change, []).unwrap();
    assert_eq!(states(&exam), [State::Written; 2]);

    exam.annotation.existing = Existing::Keep;
    fs::write(exam.file("0002.pdf"), "written by the teacher").unwrap();
    assert_eq!(states(&exam), [State::Unchanged; 2]);
    let kept = fs::read_to_string(exam.file("0002.pdf")).unwrap();
    assert_eq!(kept, "written by the teacher");
}

#[test]
fn annotates_again_when_the_topics_change() {
    let mut exam = Exam::new();
    exam.annotation.existing = Existing::Update;
    let past = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1000);
    let path = |name: &str| exam.directory.path().join(name);
    let write = |name: &str, text: &str| {
        fs::write(path(name), text).unwrap();
        // Only the content can tell that the file changed.
        let file = fs::File::options().write(true).open(path(name)).unwrap();
        file.set_modified(past).unwrap();
    };
    write("students.csv", "id;name;email\n17;Zoé;zoe@example.org\n");
    for name in ["options.xml", "data/association.sqlite"] {
        let file = fs::File::options().write(true).open(path(name));
        file.unwrap().set_modified(past).unwrap();
    }
    let mailing = Mailing::from_project(&exam.project, MailKind::Annotated, Language::English);
    // Only the first sheet has a receiver.
    let outdated = || {
        let mails = amc_report::mails(&exam.project, &exam.settings, &mailing, None);
        let mails = mails.unwrap().not_sent.into_iter();
        let reasons = mails.map(|sheet| sheet.reason);
        reasons.filter(|r| *r == NotSentReason::Outdated).count()
    };
    let check = |change: &str| {
        assert_eq!(outdated(), 1, "{change}");
        for state in [State::Written, State::Unchanged] {
            let sheets = exam.annotate().sheets;
            let states: Vec<_> = sheets.iter().map(|sheet| sheet.state).collect();
            assert_eq!(states, [state; 2], "{change}");
        }
        assert_eq!(outdated(), 0, "{change}");
    };
    let states = exam.annotate().sheets;
    assert!(states.iter().all(|sheet| sheet.state == State::Written));

    write(
        "topics.yml",
        "include: more.yml\ntopics: [{id: a, questions: \"*\"}]",
    );
    check("no included file");
    write("more.yml", "topics: [{id: b, questions: \"*\"}]");
    check("new included file");
    write("more.yml", "topics: [{id: c, questions: \"*\"}]");
    check("changed file");
    fs::remove_file(path("more.yml")).unwrap();
    check("removed included file");
    fs::remove_file(path("topics.yml")).unwrap();
    check("removed topics");

    // The database is made again if it cannot be read.
    let damaged = exam.project.data_directory().join("amcv2-annotated.sqlite");
    for content in ["", &"this is not a database".repeat(50)] {
        fs::write(&damaged, content).unwrap();
        assert_eq!(outdated(), 1);
        // The other sheet is still out of date.
        let sheets = Some(&[(2, 0)][..]);
        annotate(&exam.project, &exam.settings, &exam.annotation, sheets).unwrap();
        assert_eq!(outdated(), 1);
        let sheets = exam.annotate().sheets;
        let states: Vec<_> = sheets.iter().map(|sheet| sheet.state).collect();
        // The second sheet comes first: it has no name.
        assert_eq!(states, [State::Unchanged, State::Written]);
        assert_eq!(outdated(), 0);
    }

    // AMC wrote the files again: what AMCv2 stored is not about them.
    write("topics.yml", "topics: []");
    assert_eq!(outdated(), 1);
    let report = Connection::open(exam.project.database_path(Module::Report)).unwrap();
    let change = "UPDATE report_student SET timestamp=timestamp+10";
    report.execute(change, []).unwrap();
    assert_eq!(outdated(), 0);
}

#[test]
fn gives_different_names() {
    let mut exam = Exam::new();
    assert_eq!(existing_sheets(&exam.project).unwrap(), 0);
    exam.annotate();
    assert_eq!(existing_sheets(&exam.project).unwrap(), 2);
    exam.annotation.file_name = "Exam".into();
    let result = exam.annotate();
    let expected = ["1 1 0 Exam.pdf", "1 2 0 Exam_0001.pdf"];
    assert_eq!(exam.registered(), expected);
    let former = ["0001-Elan_Zoe.pdf", "0002.pdf"].map(|name| exam.file(name));
    assert_eq!(result.former_files, former);
    // The second time, the names are the same.
    assert_eq!(exam.annotate().former_files, [""; 0].map(PathBuf::from));
    assert_eq!(exam.registered(), expected);

    // The names that AMC gave stay those of the same sheets.
    let report = Connection::open(exam.project.database_path(Module::Report)).unwrap();
    let change = "UPDATE report_student SET file=CASE student WHEN 1 THEN 'Exam_0002.pdf' \
                  ELSE 'Exam_0001.pdf' END";
    report.execute(change, []).unwrap();
    exam.annotate();
    let expected = ["1 1 0 Exam_0002.pdf", "1 2 0 Exam_0001.pdf"];
    assert_eq!(exam.registered(), expected);
}

/// Two students whose sheets were associated with each other by mistake.
fn swapped(exam: &mut Exam) {
    let list = "id;name\n17;Zoe\n18;Ali\n";
    fs::write(exam.directory.path().join("students.csv"), list).unwrap();
    exam.annotation.file_name = "(ID)".into();
    exam.associate("INSERT INTO association_association (student,copy,auto) VALUES (2,0,'18')");
    exam.annotate();
    assert_eq!(exam.registered(), ["1 1 0 Zoe.pdf", "1 2 0 Ali.pdf"]);
    exam.associate("UPDATE association_association SET auto=35-auto");
}

#[test]
fn never_gives_the_file_of_another_sheet() {
    let mut exam = Exam::new();
    swapped(&mut exam);
    let files = ["Zoe.pdf", "Ali.pdf"].map(|name| exam.file(name));
    let content = || files.each_ref().map(|file| fs::read(file).unwrap());
    let before = content();

    // The former files are kept, but they are not those of these students.
    exam.annotation.existing = Existing::Keep;
    let result = exam.annotate();
    assert!(result.sheets.iter().all(|s| s.state == State::Written));
    let expected = ["1 1 0 Ali_0001.pdf", "1 2 0 Zoe_0001.pdf"];
    assert_eq!(exam.registered(), expected);
    assert_eq!(content(), before);
    let result = exam.annotate();
    assert!(result.sheets.iter().all(|s| s.state == State::Unchanged));
    assert_eq!(exam.registered(), expected);

    exam.annotation.existing = Existing::Replace;
    exam.annotate();
    assert_eq!(exam.registered(), ["1 1 0 Ali.pdf", "1 2 0 Zoe.pdf"]);
    // Only the first sheet has a scan.
    assert_eq!(pages(&files[1])[0].ink(400, 600), Some(Ink::Green));
    assert_eq!(pages(&files[0])[0].ink(400, 600), Some(Ink::White));
}

#[test]
fn writes_the_other_sheets_after_an_error() {
    let mut exam = Exam::new();
    swapped(&mut exam);
    // A file cannot replace a directory.
    fs::remove_file(exam.file("Zoe.pdf")).unwrap();
    fs::create_dir_all(exam.file("Zoe.pdf").join("x")).unwrap();
    let result = exam.annotate();
    let states: Vec<_> = result.sheets.iter().map(|s| (s.student, s.state)).collect();
    assert!(states.contains(&(1, State::Written)));
    assert!(states.contains(&(2, State::Failed)));
    let mut problems = result.problems.iter();
    assert!(problems.any(|p| p.student == 2 && matches!(p.kind, ProblemKind::NotWritten { .. })));
    // The second sheet had `Ali.pdf`, which is now that of the first one.
    assert_eq!(exam.registered(), ["1 1 0 Ali.pdf"]);

    fs::create_dir_all(exam.file("0001-Ali.pdf").join("x")).unwrap();
    fs::create_dir_all(exam.file("0002-Zoe.pdf").join("x")).unwrap();
    exam.annotation.file_name = "(N)-(ID)".into();
    let result = annotate(&exam.project, &exam.settings, &exam.annotation, None);
    assert!(matches!(result, Err(Error::Io { .. })));
    assert_eq!(exam.registered(), ["1 1 0 Ali.pdf"]);
}

#[test]
fn reports_what_is_missing() {
    let mut exam = Exam::new();
    fs::write(exam.directory.path().join("scans/1.png"), "not an image").unwrap();
    fs::remove_file(exam.directory.path().join("DOC-sujet.pdf")).unwrap();
    exam.annotation.question_verdict = "join('/', %s, %m)".into();
    let result = exam.annotate();
    let state = |student| {
        let mut sheets = result.sheets.iter();
        sheets.find(|sheet| sheet.student == student).unwrap().state
    };
    assert_eq!((state(1), state(2)), (State::Empty, State::Empty));
    let has = |student, expected: fn(&ProblemKind) -> bool| {
        let mut problems = result.problems.iter();
        problems.any(|problem| problem.student == student && expected(&problem.kind))
    };
    assert!(has(1, |kind| matches!(
        kind,
        ProblemKind::UnreadableScan { .. }
    )));
    assert!(has(1, |kind| matches!(
        kind,
        ProblemKind::UnsupportedText { .. }
    )));
    assert!(has(2, |kind| matches!(
        kind,
        ProblemKind::MissingPage { page: 1 }
    )));
    assert_eq!(exam.registered(), [""; 0]);
    assert!(!exam.file("0002.pdf").exists());
}

#[test]
fn writes_the_topics() {
    let exam = Exam::new();
    let topics = exam.directory.path().join("topics.yml");
    let text = "topics:
  - {id: a, questions: \"*\", format: \"%{value} %{nums:c}\", annotate_color: \"#0000ff\",
     levels: [{min: 70, color: \"#0000ff\"}, {color: \"#ff0000\"}]}
  - {id: b, aggregate: mean}";
    fs::write(&topics, text).unwrap();
    let db = Connection::open(exam.project.database_path(Module::Scoring)).unwrap();
    db.execute_batch("INSERT INTO scoring_title (question,title) VALUES (1,'x'), (2,'y');")
        .unwrap();
    let result = exam.annotate();
    let problem = "topic b is left out: unknown aggregate \"mean\"";
    assert_eq!(result.topic_problems, [problem]);
    // The first sheet has 75 %, and the second one 0 %.
    let blue = |file: &str| {
        let page = &pages(&exam.file(file))[0].0;
        let pixels = page.enumerate_pixels();
        let blue = pixels.filter(|(_, _, p)| p[2] > 200 && p[0] < 80 && p[1] < 80);
        blue.map(|(_, y, _)| y).collect::<Vec<_>>()
    };
    let (first, second) = (blue("0001-Elan_Zoe.pdf"), blue("0002.pdf"));
    assert!(first.iter().any(|y| *y < 100), "header");
    assert!(first.iter().any(|y| *y > 200), "score of a question");
    assert!(
        !second.iter().any(|y| *y < 100),
        "header of the second sheet"
    );
}
