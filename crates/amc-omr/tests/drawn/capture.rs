//! Photocopies, failures and previous scans.

use std::{fs, path::Path};

use amc_omr::{
    Error, Grouping, GroupingError, Outcome, Page, Problem, Settings, capture, diagnose,
};
use amc_project::Project;
use image::{GrayImage, Luma};
use rusqlite::Connection;

use crate::exam::*;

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

/// The pages are together only once their codes are read.
#[test]
fn separates_the_pages_that_have_a_code() {
    let exam = Exam::new();
    let layout = Connection::open(exam.path("data/layout.sqlite")).unwrap();
    let sql = "INSERT INTO layout_variables VALUES ('build:multi','id')";
    layout.execute(sql, []).unwrap();
    let settings = photocopies(Grouping::Strict);
    let scans = exam.scans(&[(1, 1), (1, 2), (1, 1), (2, 1)]);
    let readings = exam.capture(&settings, &scans).unwrap();
    let expected = [(1, 1, 1), (1, 2, 2), (1, 1, 3), (2, 1, 4)];
    assert_eq!(numbers(&readings), expected);

    // The image of a page that has another number now is kept.
    let capture = Connection::open(exam.path("data/capture.sqlite")).unwrap();
    let image = "SELECT layout_image FROM capture_page WHERE student=2 ORDER BY copy";
    let moved = "UPDATE capture_page SET copy=1 WHERE student=2";
    capture.execute(moved, []).unwrap();
    let settings = Settings {
        first_copy: Some(4),
        ..settings
    };
    let scan = exam.scan("later.png", (2, 1), 2);
    exam.capture(&settings, &[scan]).unwrap();
    let mut statement = capture.prepare(image).unwrap();
    let images = statement.query_map([], |row| row.get(0)).unwrap();
    let images: Vec<String> = images.collect::<Result<_, _>>().unwrap();
    assert_eq!(images, ["page-2-1-4.jpg", "page-2-1-4_2.jpg"]);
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

#[test]
fn reads_a_file_given_twice_only_once() {
    let exam = Exam::new();
    let scan = exam.path("a.png");
    let upright = draw(1, 1, 2);
    image::imageops::rotate180(&upright).save(&scan).unwrap();
    // Another name of the same file.
    let same = exam.path("data/../a.png");
    let readings = exam
        .capture(&single(), &[scan.clone(), same, scan.clone()])
        .unwrap();
    assert_eq!(numbers(&readings), [(1, 1, 0)]);
    assert!(!read(&readings[0]).replaced);
    assert!(image::open(&scan).unwrap().to_luma8() == upright);
}
