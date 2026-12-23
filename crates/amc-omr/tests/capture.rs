//! Reads pages drawn for the test: photocopies, failures and previous scans.

use std::{
    fs,
    path::{Path, PathBuf},
};

use amc_omr::{
    Error, Grouping, GroupingError, Outcome, Page, Problem, Read, Reading, Settings, capture,
    diagnose,
};
use amc_project::{Module, Project};
use image::{GrayImage, Luma};
use rusqlite::Connection;

const WIDTH: u32 = 600;
const HEIGHT: u32 = 800;
const MARKS: [(u32, u32); 4] = [(40, 40), (560, 40), (560, 760), (40, 760)];
const RADIUS: i64 = 8;
/// Digits of the student, page and check numbers.
const DIGITS: [i64; 3] = [4, 3, 3];
const BOX: u32 = 20;

struct Exam {
    directory: tempfile::TempDir,
}

fn check_number(student: i64, page: i64) -> i64 {
    (student * 3 + page) % 8
}

fn digit_position(number: usize, digit: i64) -> (u32, u32) {
    (150 + digit as u32 * 24, 40 + number as u32 * 24)
}

fn answer_position(answer: i64) -> (u32, u32) {
    (100, 300 + answer as u32 * 50)
}

impl Exam {
    /// Three sheets of two pages, with one question of three answers per page.
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        fs::write(root.join("options.xml"), "<projetAMC></projetAMC>").unwrap();
        fs::create_dir(root.join("data")).unwrap();
        let db = Connection::open(root.join("data/layout.sqlite")).unwrap();
        db.execute_batch(
            "CREATE TABLE layout_variables (name TEXT, value TEXT);
             INSERT INTO layout_variables VALUES ('version','12');
             CREATE TABLE layout_page (student, page, checksum, width, height, markdiameter);
             CREATE TABLE layout_mark (student, page, corner, x, y);
             CREATE TABLE layout_digit (student, page, numberid, digitid, xmin, xmax, ymin, ymax);
             CREATE TABLE layout_box (student, page, role, question, answer, xmin, xmax, ymin, ymax, flags);
             CREATE TABLE layout_zone (student, page, zone, flags, xmin, xmax, ymin, ymax);",
        )
        .unwrap();
        for (student, page) in [(1, 1), (1, 2), (2, 1), (2, 2), (3, 1), (3, 2)] {
            db.execute(
                "INSERT INTO layout_page VALUES (?,?,?,?,?,?)",
                (
                    student,
                    page,
                    check_number(student, page),
                    WIDTH,
                    HEIGHT,
                    2 * RADIUS + 1,
                ),
            )
            .unwrap();
            for (corner, (x, y)) in (1..).zip(MARKS) {
                db.execute(
                    "INSERT INTO layout_mark VALUES (?,?,?,?,?)",
                    (student, page, corner, x, y),
                )
                .unwrap();
            }
            for (number, count) in DIGITS.into_iter().enumerate() {
                for digit in 1..=count {
                    let (x, y) = digit_position(number, digit);
                    db.execute(
                        "INSERT INTO layout_digit VALUES (?,?,?,?,?,?,?,?)",
                        (
                            student,
                            page,
                            number as i64 + 1,
                            digit,
                            x,
                            x + BOX,
                            y,
                            y + BOX,
                        ),
                    )
                    .unwrap();
                }
            }
            for answer in 1..=3 {
                let (x, y) = answer_position(answer);
                db.execute(
                    "INSERT INTO layout_box VALUES (?,?,1,?,?,?,?,?,?,0)",
                    (student, page, page, answer, x, x + BOX, y, y + BOX),
                )
                .unwrap();
            }
            db.execute(
                "INSERT INTO layout_zone VALUES (?,?,'__n',1,300,500,200,260)",
                (student, page),
            )
            .unwrap();
        }
        Self { directory }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    /// Draws a page where one answer is ticked.
    fn scan(&self, name: &str, (student, page): (i64, i64), ticked: i64) -> PathBuf {
        let path = self.path(name);
        draw(student, page, ticked).save(&path).unwrap();
        path
    }

    /// Scans of the first page of each number, in this order.
    fn scans(&self, pages: &[(i64, i64)]) -> Vec<PathBuf> {
        let scan = |(i, page): (usize, &(i64, i64))| self.scan(&format!("{i}.png"), *page, 1);
        pages.iter().enumerate().map(scan).collect()
    }

    fn capture(&self, settings: &Settings, scans: &[PathBuf]) -> amc_omr::Result<Vec<Reading>> {
        capture(&self.project(), settings, scans)
    }

    fn project(&self) -> Project {
        Project::open(self.directory.path()).unwrap()
    }

    fn database(&self) -> Connection {
        self.project().current(Module::Capture).unwrap()
    }

    fn failed(&self) -> Vec<String> {
        let db = self.database();
        let mut failed = db
            .prepare("SELECT filename FROM capture_failed ORDER BY filename")
            .unwrap();
        let names = failed.query_map([], |row| row.get(0)).unwrap();
        names.collect::<Result<_, _>>().unwrap()
    }
}

fn draw(student: i64, page: i64, ticked: i64) -> GrayImage {
    let mut image = GrayImage::from_pixel(WIDTH, HEIGHT, Luma([255]));
    for (x, y) in MARKS {
        for dy in -RADIUS..=RADIUS {
            for dx in -RADIUS..=RADIUS {
                if dx * dx + dy * dy <= RADIUS * RADIUS + RADIUS {
                    let (x, y) = (i64::from(x) + dx, i64::from(y) + dy);
                    image.put_pixel(x as u32, y as u32, Luma([0]));
                }
            }
        }
    }
    let mut square = |(left, top): (u32, u32), filled: bool| {
        for y in 0..=BOX {
            for x in 0..=BOX {
                if filled || x == 0 || y == 0 || x == BOX || y == BOX {
                    image.put_pixel(left + x, top + y, Luma([0]));
                }
            }
        }
    };
    let numbers = [student, page, check_number(student, page)];
    for (i, (number, count)) in numbers.into_iter().zip(DIGITS).enumerate() {
        for digit in 1..=count {
            square(digit_position(i, digit), number >> (count - digit) & 1 == 1);
        }
    }
    for answer in 1..=3 {
        square(answer_position(answer), answer == ticked);
    }
    image
}

fn photocopies(grouping: Grouping) -> Settings {
    Settings {
        photocopied: Some(true),
        grouping,
        ..Settings::default()
    }
}

fn single() -> Settings {
    Settings {
        photocopied: Some(false),
        ..Settings::default()
    }
}

fn read(reading: &Reading) -> &Read {
    match &reading.outcome {
        Outcome::Read(read) => read,
        Outcome::Failed(problem) => panic!("{}: {problem}", reading.scan.display()),
    }
}

/// Student, page and copy of all scans.
fn numbers(readings: &[Reading]) -> Vec<(i64, i64, i64)> {
    let numbers = readings.iter().map(read);
    numbers
        .map(|r| (r.page.student, r.page.page, r.copy))
        .collect()
}

#[test]
fn stores_what_is_ticked() {
    let exam = Exam::new();
    let scan = exam.scan("a.png", (2, 1), 3);
    let settings = Settings {
        report_images: true,
        ..single()
    };
    let readings = exam.capture(&settings, &[scan]).unwrap();
    assert_eq!(numbers(&readings), [(2, 1, 0)]);
    assert!(!read(&readings[0]).replaced);

    let db = exam.database();
    let mut ticked = db
        .prepare(
            "SELECT id_b,1.0*black/total,imagedata FROM capture_zone WHERE type=4 ORDER BY id_b",
        )
        .unwrap();
    let ticked: Vec<(i64, f64, Vec<u8>)> = ticked
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(ticked.len(), 3);
    for (answer, darkness, zoom) in ticked {
        assert_eq!(darkness, if answer == 3 { 1.0 } else { 0.0 });
        let zoom = image::load_from_memory(&zoom).unwrap();
        assert_eq!((zoom.width(), zoom.height()), (24, 24));
    }
    let (report, name): (String, String) = db
        .query_row(
            "SELECT layout_image,image FROM capture_page AS p, capture_zone AS z WHERE z.type=2",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(
        (report.as_str(), name.as_str()),
        ("page-2-1.jpg", "name-2.jpg")
    );
    let size = |name| image::image_dimensions(exam.path("cr").join(name)).unwrap();
    assert_eq!(size(&report), (WIDTH, HEIGHT));
    assert_eq!(size(&name), (200, 60));
}

#[test]
fn turns_scans_that_are_upside_down() {
    let exam = Exam::new();
    let upright = draw(3, 2, 1);
    let scan = exam.path("a.png");
    image::imageops::rotate180(&upright).save(&scan).unwrap();
    let readings = exam
        .capture(&single(), std::slice::from_ref(&scan))
        .unwrap();
    assert_eq!(numbers(&readings), [(3, 2, 0)]);
    assert!(read(&readings[0]).upside_down);
    assert!(image::open(&scan).unwrap().to_luma8() == upright);
    // The positions are those of the turned scan.
    let db = exam.database();
    let mut corners = db
        .prepare(
            "SELECT x,y FROM capture_position NATURAL JOIN \
             (SELECT zoneid,type AS zone FROM capture_zone WHERE type IN (1,3)) \
             WHERE corner=1 ORDER BY zone,zoneid LIMIT 2",
        )
        .unwrap();
    let corners: Vec<(f64, f64)> = corners
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let first_digit = digit_position(0, 1);
    for ((x, y), (left, top)) in corners.into_iter().zip([MARKS[0], first_digit]) {
        assert!((x - f64::from(left)).abs() < 1.0, "{x} {left}");
        assert!((y - f64::from(top)).abs() < 1.0, "{y} {top}");
    }
}

#[test]
fn a_new_scan_replaces_the_previous_one_but_not_manual_answers() {
    let exam = Exam::new();
    let scans = [exam.scan("a.png", (1, 1), 1), exam.scan("b.png", (1, 1), 2)];
    exam.capture(&single(), &scans[..1]).unwrap();
    Connection::open(exam.path("data/capture.sqlite"))
        .unwrap()
        .execute(
            "UPDATE capture_zone SET manual=1 WHERE type=4 AND id_b=3",
            [],
        )
        .unwrap();
    let readings = exam.capture(&single(), &scans[1..]).unwrap();
    assert!(read(&readings[0]).replaced);
    let (source, overwritten, black, manual): (String, i64, String, f64) = exam
        .database()
        .query_row(
            "SELECT src,overwritten,(SELECT group_concat(black>0) FROM \
             (SELECT black FROM capture_zone WHERE type=4 ORDER BY id_b)), \
             (SELECT manual FROM capture_zone WHERE type=4 AND id_b=3) FROM capture_page",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(source, "%PROJET/b.png");
    assert_eq!((overwritten, black.as_str(), manual), (1, "0,1,0", 1.0));
}

#[test]
fn explains_and_registers_failures() {
    let exam = Exam::new();
    let blank = exam.path("blank.png");
    GrayImage::from_pixel(WIDTH, HEIGHT, Luma([255]))
        .save(&blank)
        .unwrap();
    let text = exam.path("text.png");
    fs::write(&text, "not an image").unwrap();
    let scans = [
        blank,
        text,
        exam.scan("unknown.png", (5, 1), 1),
        exam.path("missing.png"),
    ];
    let readings = exam.capture(&single(), &scans).unwrap();
    let problems: Vec<_> = readings
        .iter()
        .map(|reading| match &reading.outcome {
            Outcome::Failed(problem) => problem,
            Outcome::Read(read) => panic!("{read:?}"),
        })
        .collect();
    assert_eq!(
        *problems[0],
        Problem::MissingMarks {
            found: 0,
            blank: true
        }
    );
    assert!(matches!(problems[1], Problem::Unreadable { .. }));
    let page = Page {
        student: 5,
        page: 1,
    };
    let check = check_number(5, 1);
    assert_eq!(*problems[2], Problem::UnknownPage { page, check });
    assert!(matches!(problems[3], Problem::Unreadable { .. }));
    assert_eq!(exam.failed().len(), 4);

    // A scan that is read later is not a failure any more.
    draw(1, 1, 1).save(&scans[0]).unwrap();
    exam.capture(&single(), &scans[..1]).unwrap();
    assert!(!exam.failed().contains(&"%PROJET/blank.png".into()));

    // A drawing tells what was found.
    let drawing = diagnose(&exam.project(), &single(), &scans[2])
        .unwrap()
        .unwrap();
    assert_eq!(drawing.dimensions(), (WIDTH, HEIGHT));
    assert!(
        diagnose(&exam.project(), &single(), &scans[1])
            .unwrap()
            .is_err()
    );
}

#[test]
fn photocopies_must_be_declared_once() {
    let exam = Exam::new();
    let scans = exam.scans(&[(1, 1), (1, 2)]);
    let unknown = Settings::default();
    assert!(matches!(
        exam.capture(&unknown, &scans),
        Err(Error::PhotocopyUnknown)
    ));
    exam.capture(&photocopies(Grouping::Strict), &scans)
        .unwrap();
    let readings = exam.capture(&unknown, &scans).unwrap();
    assert_eq!(numbers(&readings), [(1, 1, 2), (1, 2, 2)]);
}

#[test]
fn groups_the_pages_of_photocopies() {
    let exam = Exam::new();
    let settings = photocopies(Grouping::Strict);
    let scans = exam.scans(&[(1, 1), (1, 2), (1, 2), (1, 1), (2, 1), (2, 2)]);
    let expected = [
        (1, 1, 1),
        (1, 2, 1),
        (1, 2, 2),
        (1, 1, 2),
        (2, 1, 1),
        (2, 2, 1),
    ];
    assert_eq!(numbers(&exam.capture(&settings, &scans).unwrap()), expected);

    // Nothing is read if a copy is not complete.
    let scans = exam.scans(&[(1, 1), (1, 2), (1, 1)]);
    let result = exam.capture(&settings, &scans);
    let Err(Error::Grouping(error)) = result else {
        panic!("{result:?}");
    };
    assert_eq!(error, GroupingError::UnequalCopies(vec![1]));

    // Same if a page is not recognized, unless it is left out.
    let mut scans = exam.scans(&[(3, 1), (3, 2)]);
    scans.insert(1, exam.scan("unknown.png", (6, 1), 1));
    let result = exam.capture(&settings, &scans);
    let Err(Error::Grouping(error)) = result else {
        panic!("{result:?}");
    };
    assert_eq!(error, GroupingError::Unrecognized(vec![scans[1].clone()]));
    assert_eq!(exam.failed(), ["%PROJET/unknown.png"]);
    let readings = exam
        .capture(&photocopies(Grouping::SkipUnrecognized), &scans)
        .unwrap();
    assert!(matches!(readings[1].outcome, Outcome::Failed(_)));
    assert_eq!(
        numbers(&[readings[0].clone(), readings[2].clone()]),
        [(3, 1, 1), (3, 2, 1)]
    );
}

#[test]
fn numbers_photocopies_after_their_file() {
    let exam = Exam::new();
    let settings = photocopies(Grouping::File);
    let scans = [
        exam.scan("4_a.png", (1, 1), 1),
        exam.scan("4_b.png", (1, 2), 1),
        exam.scan("7_a.png", (1, 1), 1),
        exam.scan("7_b.png", (1, 1), 1),
    ];
    let readings = exam.capture(&settings, &scans).unwrap();
    assert_eq!(numbers(&readings[..3]), [(1, 1, 4), (1, 2, 4), (1, 1, 7)]);
    assert_eq!(readings[3].outcome, Outcome::Failed(Problem::Duplicate));
    let wrong = exam.scan("a.png", (1, 1), 1);
    assert!(matches!(
        exam.capture(&settings, &[wrong]),
        Err(Error::Grouping(GroupingError::NoFileNumber(_)))
    ));
}

#[test]
fn needs_a_prepared_project() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("options.xml"), "<projetAMC/>").unwrap();
    let project = Project::open(directory.path()).unwrap();
    let result = capture(&project, &single(), &[Path::new("a.png").into()]);
    assert!(matches!(result, Err(Error::Project(_))), "{result:?}");
    assert!(!directory.path().join("cr").exists());
}
