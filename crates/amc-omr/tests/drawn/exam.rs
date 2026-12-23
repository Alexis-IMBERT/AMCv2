//! Project whose pages are drawn for the tests.

use std::{fs, path::PathBuf};

use amc_omr::{Grouping, Outcome, Read, Reading, Settings, capture};
use amc_project::{Module, Project};
use image::{GrayImage, Luma};
use rusqlite::Connection;

pub const WIDTH: u32 = 600;
pub const HEIGHT: u32 = 800;
pub const MARKS: [(u32, u32); 4] = [(40, 40), (560, 40), (560, 760), (40, 760)];
pub const RADIUS: i64 = 8;
/// Digits of the student, page and check numbers.
pub const DIGITS: [i64; 3] = [4, 3, 3];
pub const BOX: u32 = 20;

pub struct Exam {
    directory: tempfile::TempDir,
}

pub fn check_number(student: i64, page: i64) -> i64 {
    (student * 3 + page) % 8
}

pub fn digit_position(number: usize, digit: i64) -> (u32, u32) {
    (150 + digit as u32 * 24, 40 + number as u32 * 24)
}

pub fn answer_position(answer: i64) -> (u32, u32) {
    (100, 300 + answer as u32 * 50)
}

impl Exam {
    /// Three sheets of two pages, with one question of three answers per page.
    pub fn new() -> Self {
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

    pub fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    /// Draws a page where one answer is ticked.
    pub fn scan(&self, name: &str, (student, page): (i64, i64), ticked: i64) -> PathBuf {
        let path = self.path(name);
        draw(student, page, ticked).save(&path).unwrap();
        path
    }

    /// Scans of the first page of each number, in this order.
    pub fn scans(&self, pages: &[(i64, i64)]) -> Vec<PathBuf> {
        let scan = |(i, page): (usize, &(i64, i64))| self.scan(&format!("{i}.png"), *page, 1);
        pages.iter().enumerate().map(scan).collect()
    }

    pub fn capture(&self, settings: &Settings, scans: &[PathBuf]) -> amc_omr::Result<Vec<Reading>> {
        capture(&self.project(), settings, scans)
    }

    pub fn project(&self) -> Project {
        Project::open(self.directory.path()).unwrap()
    }

    pub fn database(&self) -> Connection {
        self.project().current(Module::Capture).unwrap()
    }

    pub fn failed(&self) -> Vec<String> {
        let db = self.database();
        let mut failed = db
            .prepare("SELECT filename FROM capture_failed ORDER BY filename")
            .unwrap();
        let names = failed.query_map([], |row| row.get(0)).unwrap();
        names.collect::<Result<_, _>>().unwrap()
    }
}

pub fn draw(student: i64, page: i64, ticked: i64) -> GrayImage {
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

pub fn photocopies(grouping: Grouping) -> Settings {
    Settings {
        photocopied: Some(true),
        grouping,
        ..Settings::default()
    }
}

pub fn single() -> Settings {
    Settings {
        photocopied: Some(false),
        ..Settings::default()
    }
}

pub fn read(reading: &Reading) -> &Read {
    match &reading.outcome {
        Outcome::Read(read) => read,
        Outcome::Failed(problem) => panic!("{}: {problem}", reading.scan.display()),
    }
}

/// Student, page and copy of all scans.
pub fn numbers(readings: &[Reading]) -> Vec<(i64, i64, i64)> {
    let numbers = readings.iter().map(read);
    numbers
        .map(|r| (r.page.student, r.page.page, r.copy))
        .collect()
}
