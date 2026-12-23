//! Reads scans of the tests of AMC and compares the results with those of AMC.

use std::{collections::BTreeMap, fs, path::Path};

use amc_omr::{Outcome, Settings, capture};
use amc_project::{Module, Project};
use rusqlite::Connection;
use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    options: BTreeMap<String, String>,
    pages: Vec<CapturedPage>,
    failed: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct CapturedPage {
    scan: String,
    student: i64,
    page: i64,
    copy: i64,
    /// Transform and mean square error.
    transform: Vec<f64>,
    /// Question, answer, number of pixels and number of black pixels.
    boxes: Vec<(i64, i64, i64, i64)>,
}

fn check(name: &str) {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    let case = fs::read_to_string(fixture.join("expected.json")).unwrap();
    let case: Case = serde_json::from_str(&case).unwrap();

    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let options: String = case
        .options
        .iter()
        .map(|(name, value)| format!("<{name}>{value}</{name}>"))
        .collect();
    fs::write(
        root.join("options.xml"),
        format!("<projetAMC>{options}</projetAMC>"),
    )
    .unwrap();
    fs::create_dir(root.join("data")).unwrap();
    Connection::open(root.join("data/layout.sqlite"))
        .unwrap()
        .execute_batch(&fs::read_to_string(fixture.join("layout.sql")).unwrap())
        .unwrap();
    let mut scans = Vec::new();
    for entry in fs::read_dir(&fixture).unwrap() {
        let source = entry.unwrap().path();
        if !matches!(source.extension().unwrap().to_str(), Some("sql" | "json")) {
            let scan = root.join(source.file_name().unwrap());
            fs::copy(&source, &scan).unwrap();
            scans.push(scan);
        }
    }

    let project = Project::open(root).unwrap();
    let settings = Settings::from_options(project.options()).unwrap();
    let readings = capture(&project, &settings, &scans).unwrap();
    assert_eq!(readings.len(), scans.len());
    let failed = readings
        .iter()
        .filter(|r| matches!(r.outcome, Outcome::Failed(_)));
    assert_eq!(failed.count(), case.failed.len(), "{readings:?}");

    let db = project.current(Module::Capture).unwrap();
    let captured: i64 = db
        .query_row("SELECT COUNT(*) FROM capture_page", [], |row| row.get(0))
        .unwrap();
    assert_eq!(captured as usize, case.pages.len());
    for page in case.pages {
        let key = [page.student, page.page, page.copy];
        let (source, transform): (String, Vec<f64>) = db
            .query_row(
                "SELECT src,a,b,c,d,e,f,mse FROM capture_page WHERE student=? AND page=? AND copy=?",
                key,
                |row| Ok((row.get(0)?, (1..8).map(|i| row.get(i)).collect::<Result<_, _>>()?)),
            )
            .unwrap();
        assert_eq!(source, format!("%PROJET/{}", page.scan));
        for (value, expected) in transform.iter().zip(&page.transform) {
            // AMC stores 6 decimals.
            assert!((value - expected).abs() < 1e-6, "{key:?} {transform:?}");
        }
        let mut statement = db
            .prepare(
                "SELECT id_a,id_b,total,black FROM capture_zone \
                 WHERE student=? AND page=? AND copy=? AND type=4 ORDER BY id_a,id_b",
            )
            .unwrap();
        let boxes: Vec<(i64, i64, i64, i64)> = statement
            .query_map(key, |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(boxes, page.boxes, "{key:?}");
    }
}

/// Pages that are tilted or upside down, on group 4 faxes.
#[test]
fn rotate() {
    check("rotate");
}

/// Group 3 fax.
#[test]
fn code_scoring() {
    check("code+scoring");
}

/// Group 4 faxes with bytes written in reverse order.
#[test]
fn codegrid() {
    check("codegrid");
}

#[test]
fn dontscan() {
    check("dontscan");
}

/// Oval boxes.
#[test]
fn formes() {
    check("formes");
}

/// Red ink is ignored.
#[test]
fn ballot() {
    check("ballot");
}
