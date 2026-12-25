//! Comparison with the databases of AMC.

use std::path::{Path, PathBuf};

use amc_latex::Engine;
use amc_project::{Module, Project};
use rusqlite::types::ValueRef;
use serde_json::{Value as Json, json};

pub fn case(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// The program that stands for LaTeX.
#[allow(dead_code)]
pub fn engine(arguments: &str) -> Engine {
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

pub fn rows(project: &Project, table: &str) -> Vec<Vec<Json>> {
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

#[allow(dead_code)]
pub fn compare(project: &Project, case: &Path) {
    let expected = std::fs::read_to_string(case.join("expected.json")).unwrap();
    let expected: serde_json::Map<String, Json> = serde_json::from_str(&expected).unwrap();
    assert!(expected.len() > 10);
    for (table, expected) in expected {
        let mut expected: Vec<Vec<Json>> = serde_json::from_value(expected).unwrap();
        let mut found = rows(project, &table);
        for rows in [&mut expected, &mut found] {
            // The date of the preparation, what the interface of AMC adds, and the
            // name of the source, that AMC does not write.
            rows.retain(|row| {
                let name = row[0].as_str().unwrap_or_default();
                name != "extracted" && name != "build:source" && !name.starts_with("tex:")
            });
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
