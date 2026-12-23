//! Compares the databases with those that AMC fills from the same files.
//! See `tools/reference`.

use std::path::{Path, PathBuf};

use amc_latex::{
    Defect, Error, Mistake, Page, check, store_characters, store_corrected_pages, store_layout,
    store_strategy,
};
use amc_project::{Module, Project};
use rusqlite::types::ValueRef;
use serde_json::{Value as Json, json};
use tempfile::TempDir;

fn case(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn project() -> (TempDir, Project) {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("options.xml"), "<project/>").unwrap();
    let project = Project::open(directory.path()).unwrap();
    (directory, project)
}

fn rows(project: &Project, table: &str) -> Vec<Vec<Json>> {
    let module = Module::ALL
        .into_iter()
        .find(|module| table.starts_with(module.name()))
        .unwrap();
    let db = project.current(module).unwrap();
    let mut statement = db.prepare(&format!("SELECT * FROM {table}")).unwrap();
    let columns = statement.column_count();
    let rows = statement.query_map([], |row| {
        (0..columns)
            .map(|column| {
                Ok(match row.get_ref(column)? {
                    ValueRef::Integer(value) => json!(value),
                    ValueRef::Real(value) => json!(value),
                    ValueRef::Text(value) => json!(String::from_utf8_lossy(value)),
                    _ => Json::Null,
                })
            })
            .collect()
    });
    rows.unwrap().collect::<Result<_, _>>().unwrap()
}

/// AMC writes numbers with 15 digits.
fn same(a: &Json, b: &Json) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => (a - b).abs() <= 1e-9 * a.abs().max(1.0),
        _ => a == b,
    }
}

fn compare(project: &Project, case: &Path) {
    let expected = std::fs::read_to_string(case.join("expected.json")).unwrap();
    let expected: serde_json::Map<String, Json> = serde_json::from_str(&expected).unwrap();
    assert!(expected.len() > 10);
    for (table, expected) in expected {
        let mut expected: Vec<Vec<Json>> = serde_json::from_value(expected).unwrap();
        let mut found = rows(project, &table);
        for rows in [&mut expected, &mut found] {
            // The date of the preparation.
            rows.retain(|row| row[0] != "extracted");
            // The order has no meaning.
            rows.sort_by_key(|row| {
                row.iter()
                    .filter(|value| !value.is_f64())
                    .map(Json::to_string)
                    .collect::<Vec<_>>()
            });
        }
        assert_eq!(expected.len(), found.len(), "{table}");
        for (expected, found) in expected.iter().zip(&found) {
            let equal = expected.iter().zip(found).all(|(a, b)| same(a, b));
            assert!(
                equal && expected.len() == found.len(),
                "{table}: {expected:?}, not {found:?}"
            );
        }
    }
}

#[test]
fn stores_the_same_data_as_amc() {
    let case = case("exam");
    let (_directory, project) = project();
    // The second time, everything is replaced.
    for _ in 0..2 {
        assert_eq!(check(&case.join("strategy.amc")).unwrap(), []);
        let strategy = store_strategy(&project, &case.join("strategy.amc")).unwrap();
        assert_eq!((strategy.sheets, strategy.questions), (2, 7));
        let layout = store_layout(&project, &case.join("subject.xy")).unwrap();
        assert_eq!(layout.defects, []);
        assert!(store_characters(&project, &case.join("catalog.amc")).unwrap() > 0);
        assert!(store_corrected_pages(&project, &case.join("solutions.xy")).unwrap() > 0);
        compare(&project, &case);
    }
    let outdated = rows(&project, "capture_variables");
    assert!(
        outdated
            .iter()
            .any(|row| row[0] == "annotate_source_change")
    );
}

#[test]
fn stores_unusual_layouts_as_amc() {
    let case = case("odd");
    let (_directory, project) = project();
    let layout = store_layout(&project, &case.join("subject.xy")).unwrap();
    compare(&project, &case);
    let page = |sheet, page| Page { sheet, page };
    assert_eq!(layout.pages, 4);
    assert_eq!(layout.boxes, 4);
    assert_eq!(
        layout.defects,
        [
            Defect::SeveralNames { sheets: vec![2] },
            Defect::NoBox { sheets: vec![2, 3] },
            Defect::OutOfPage {
                pages: vec![page(1, 2)]
            },
            Defect::IncompleteMulti {
                pages: vec![page(1, 2)]
            },
            Defect::DifferentPositions {
                first: page(2, 1),
                second: page(1, 2)
            },
        ]
    );
}

#[test]
fn changes_nothing_after_an_error() {
    let case = case("exam");
    let (directory, project) = project();
    store_layout(&project, &case.join("subject.xy")).unwrap();
    let boxes = rows(&project, "layout_box");
    let path = directory.path().join("bad.xy");
    let page = r"\page{1/1/2}{21cm}{29cm}";
    for (content, message) in [
        (
            r"\page{1/1}{21cm}{29cm}",
            r#"invalid page identifier: "1/1""#,
        ),
        (r"\page{1/1/2}{21m}{29cm}", r#"invalid length: "21m""#),
        (
            &format!("{page}\n\\tracepos{{1/1:positionHD}}{{1cm}}{{2cm}}"),
            "page 1/1/2 has some corner marks, but not positionHG",
        ),
    ] {
        std::fs::write(&path, content).unwrap();
        let error = store_layout(&project, &path).unwrap_err();
        assert_eq!(error.to_string(), message);
        assert_eq!(rows(&project, "layout_box"), boxes);
    }
    // The same page twice.
    std::fs::write(&path, format!("{page}\n{page}")).unwrap();
    let error = store_layout(&project, &path).unwrap_err();
    assert!(matches!(error, Error::Sql(_)), "{error}");
    assert_eq!(rows(&project, "layout_box"), boxes);
}

fn mistakes(messages: &[&str]) -> Vec<Mistake> {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("subject.amc");
    let content: String = messages
        .iter()
        .map(|message| format!("\\message{{{message}}}\n"))
        .collect();
    std::fs::write(&path, content).unwrap();
    check(&path).unwrap()
}

#[test]
fn finds_mistakes_in_questions() {
    let sheet = 1;
    let question = || "sum".to_owned();
    let start = ["ETU=1", "NUM=4=sum", "Q=4"];
    let check = |messages: &[&str]| mistakes(&[&start, messages].concat());

    let wrong = |correct, total| Mistake::WrongNumberOfCorrectAnswers {
        sheet,
        question: question(),
        correct,
        total,
    };
    assert_eq!(check(&["REP=1:B", "REP=2:M", "FQ"]), []);
    assert_eq!(check(&["REP=1:M", "REP=2:M", "FQ"]), [wrong(0, 2)]);
    assert_eq!(check(&["REP=1:B", "REP=2:B", "FQ", "ETU=2"]), [wrong(2, 2)]);
    for accepted in ["MULT", "INDIC", "BR=0", "VAR:postcorrect=1", "QPART"] {
        assert_eq!(check(&[accepted, "REP=1:M", "FQ"]), [], "{accepted}");
    }

    let repeated = Mistake::RepeatedQuestion {
        sheet,
        question: question(),
    };
    assert_eq!(
        check(&["REP=1:B", "FQ", "Q=4", "REP=1:B", "FQ"]),
        [repeated]
    );
    // Its answers are on a separate sheet.
    assert_eq!(check(&["QPART", "FQ", "Q=4", "REP=1:B", "FQ"]), []);

    let outside = Mistake::AnswerOutsideQuestion {
        sheet,
        question: question(),
    };
    assert_eq!(check(&["REP=1:B", "FQ", "REP=2:M"]), [outside]);

    let twice = Mistake::RepeatedAnswer {
        sheet,
        question: question(),
        answer: 1,
    };
    assert_eq!(check(&["REP=1:B", "REP=1:B", "FQ"]), [twice]);
}
