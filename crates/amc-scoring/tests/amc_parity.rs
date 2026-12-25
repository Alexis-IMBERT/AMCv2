//! Compares the marks with those computed by AMC's own Perl code.
//! See `tools/reference`.

use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

use amc_project::{Module, Project};
use amc_scoring::{Error, Report, Settings, mark};
use rusqlite::{Connection, types::Value as Sql};
use serde_json::Value as Json;
use tempfile::TempDir;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Project with the tables of a reference file, or empty tables.
fn project(options: &str, tables: &Json) -> (TempDir, Project) {
    let directory = tempfile::tempdir().unwrap();
    let data = directory.path().join("data");
    fs::create_dir(&data).unwrap();
    fs::write(
        directory.path().join("options.xml"),
        format!("<project>{options}</project>"),
    )
    .unwrap();
    let schema = fs::read_to_string(fixtures().join("schema.sql")).unwrap();
    for module in [Module::Layout, Module::Capture, Module::Scoring] {
        let mut sql = String::from("BEGIN;");
        let created = format!("CREATE TABLE {module}_");
        sql.extend(schema.lines().filter(|line| line.starts_with(&created)));
        write!(
            sql,
            "INSERT INTO {module}_variables VALUES ('version','{}');",
            module.current_version()
        )
        .unwrap();
        for (table, content) in tables.as_object().into_iter().flatten() {
            if table.starts_with(module.name()) {
                let columns = content["columns"].as_str().unwrap();
                for row in content["rows"].as_array().unwrap() {
                    let row = row.as_str().unwrap();
                    write!(sql, "INSERT INTO {table} ({columns}) VALUES ({row});").unwrap();
                }
            }
        }
        sql.push_str("COMMIT;");
        Connection::open(data.join(format!("{module}.sqlite")))
            .unwrap()
            .execute_batch(&sql)
            .unwrap();
    }
    let project = Project::open(directory.path()).unwrap();
    (directory, project)
}

/// Content of `options.xml` equivalent to the options of `AMC-note.pl`.
fn options(arguments: &Json) -> String {
    let mut options = String::new();
    let mut arguments = arguments.as_array().unwrap().iter();
    while let Some(argument) = arguments.next() {
        let (key, value) = match argument.as_str().unwrap() {
            "--multi-only" => continue,
            "--plafond" => ("note_max_plafond", Some("1")),
            "--no-plafond" => ("note_max_plafond", Some("")),
            "--postcorrect-set-multiple" => ("postcorrect_set_multiple", Some("1")),
            "--seuil" => ("seuil", None),
            "--seuil-up" => ("seuil_up", None),
            "--grain" => ("note_grain", None),
            "--arrondi" => ("note_arrondi", None),
            "--notemax" => ("note_max", None),
            "--notemin" => ("note_min", None),
            "--notenull" => ("note_null", None),
            "--postcorrect-student" => ("postcorrect_student", None),
            "--postcorrect-copy" => ("postcorrect_copy", None),
            other => panic!("unknown option {other}"),
        };
        let value = value.unwrap_or_else(|| arguments.next().unwrap().as_str().unwrap());
        write!(options, "<{key}>{value}</{key}>").unwrap();
    }
    options
}

/// Rows as text, with numbers rounded to hide the last digits.
fn rows(db: &Connection, table: &str, columns: &str) -> Vec<String> {
    let mut statement = db
        .prepare(&format!("SELECT {columns} FROM {table} ORDER BY {columns}"))
        .unwrap();
    let count = statement.column_count();
    statement
        .query_map([], |row| {
            (0..count)
                .map(|i| {
                    Ok(match row.get(i)? {
                        Sql::Real(number) => format!("{:.9}", number + 0.0),
                        value => format!("{value:?}"),
                    })
                })
                .collect::<rusqlite::Result<Vec<_>>>()
                .map(|row| row.join(" "))
        })
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

/// Settings stored with the marks. AMC keeps them as they were typed.
fn variables(db: &Connection) -> BTreeMap<String, String> {
    let mut statement = db
        .prepare("SELECT name,value FROM scoring_variables")
        .unwrap();
    statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .map(|row| {
            let (name, value): (String, String) = row.unwrap();
            let value = match name.as_str() {
                "rounding" => value.chars().take(1).collect(),
                "mark_floor" if value.contains(char::is_alphabetic) => String::new(),
                "mark_floor" => value,
                _ => {
                    let number = value.replace(',', ".").parse().unwrap_or(0.0);
                    format!("{number:.9}")
                }
            };
            (name, value)
        })
        .collect()
}

fn check(name: &str) -> Report {
    let file = fixtures().join(format!("marks/{name}.json"));
    let reference: Json = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
    let (_directory, project) = project(&options(&reference["options"]), &reference["input"]);
    let arguments = reference["options"].as_array().unwrap();
    let settings = Settings {
        multiple_codes_only: arguments.iter().any(|a| a == "--multi-only"),
        ..Settings::from_options(project.options()).unwrap()
    };
    let report = mark(&project, &settings).unwrap();

    let (_directory, expected) = self::project("", &reference["expected"]);
    let expected = expected.database(Module::Scoring).unwrap();
    let marked = project.database(Module::Scoring).unwrap();
    for (table, columns) in [
        ("scoring_score", "student,copy,question,score,max,why"),
        ("scoring_mark", "student,copy,total,max,mark"),
        ("scoring_code", "student,copy,code,value,direct"),
    ] {
        assert_eq!(
            rows(&marked, table, columns),
            rows(&expected, table, columns),
            "{name}: {table}"
        );
    }
    // AMC has other variables there, which do not come from the marking.
    let expected = variables(&expected);
    for (variable, value) in variables(&marked) {
        assert_eq!(Some(&value), expected.get(&variable), "{name}: {variable}");
    }
    report
}

#[test]
fn marks_are_the_same_as_with_amc() {
    let mut names: Vec<_> = fs::read_dir(fixtures().join("marks"))
        .unwrap()
        .map(|file| file.unwrap().path())
        .map(|path| path.file_stem().unwrap().to_str().unwrap().to_owned())
        .collect();
    names.sort();
    assert!(names.len() >= 20);
    for name in names {
        check(&name);
    }
}

/// One sheet, one simple question with two answers, the first one is ticked.
fn small_project(strategy: &str, captured: bool) -> (TempDir, Project) {
    let (directory, project) = project("", &Json::Null);
    let db = |module| Connection::open(project.database_path(module)).unwrap();
    db(Module::Scoring)
        .execute_batch(
            "INSERT INTO scoring_title VALUES (1,'q');
             INSERT INTO scoring_default VALUES (1,''),(2,'');
             INSERT INTO scoring_answer VALUES (1,1,1,1,''),(1,1,2,0,'');
             INSERT INTO scoring_mark VALUES (9,0,1,1,1);",
        )
        .unwrap();
    db(Module::Scoring)
        .execute(
            "INSERT INTO scoring_question VALUES (1,1,1,0,?)",
            [strategy],
        )
        .unwrap();
    if captured {
        db(Module::Capture)
            .execute_batch(
                "INSERT INTO capture_page (student,page,timestamp_auto) VALUES (1,1,1);
                 INSERT INTO capture_zone (student,page,copy,type,id_a,id_b,total,black)
                 VALUES (1,1,0,4,1,1,100,90),(1,1,0,4,1,2,100,0);",
            )
            .unwrap();
    }
    (directory, project)
}

fn marks(project: &Project) -> Vec<String> {
    let db = project.database(Module::Scoring).unwrap();
    rows(&db, "scoring_mark", "student,mark")
}

#[test]
fn an_unsupported_formula_changes_nothing() {
    let (_directory, project) = small_project("formula=N & 2", true);
    let before = marks(&project);
    let error = mark(&project, &Settings::default()).unwrap_err();
    assert!(matches!(error, Error::Unsupported { .. }), "{error}");
    assert!(
        error.to_string().contains("sheet 1:0, question q"),
        "{error}"
    );
    assert_eq!(marks(&project), before);
}

#[test]
fn a_wrong_formula_gives_a_warning() {
    let (_directory, project) = small_project("formula=1/0", true);
    let report = mark(&project, &Settings::default()).unwrap();
    assert_eq!(report.warnings.len(), 1);
    assert!(report.warnings[0].message.contains("division by zero"));
}

#[test]
fn without_capture_the_only_mark_is_that_of_a_perfect_sheet() {
    let (_directory, project) = small_project("b=2", false);
    let report = mark(&project, &Settings::default()).unwrap();
    assert!(report.fake);
    assert_eq!(marks(&project), ["Integer(1) 20.000000000"]);
    assert_eq!(amc_scoring::marks(&project).unwrap(), []);
}

#[test]
fn an_old_database_is_refused() {
    let (_directory, project) = small_project("", true);
    Connection::open(project.database_path(Module::Capture))
        .unwrap()
        .execute(
            "UPDATE capture_variables SET value='5' WHERE name='version'",
            [],
        )
        .unwrap();
    let error = mark(&project, &Settings::default()).unwrap_err();
    assert!(error.to_string().contains("upgrade"), "{error}");
}

#[test]
fn tells_whether_the_marks_are_outdated() {
    let (_directory, project) = small_project("b=2", true);
    let settings = Settings::default();
    mark(&project, &settings).unwrap();
    let is_outdated = |settings| amc_scoring::is_outdated(&project, settings).unwrap();
    assert!(!is_outdated(&settings));

    let before = marks(&project);
    let capture = Connection::open(project.database_path(Module::Capture)).unwrap();
    let sql = "UPDATE capture_zone SET manual=1-id_b%2";
    capture.execute(sql, []).unwrap();
    assert!(is_outdated(&settings));
    assert_eq!(marks(&project), before);
    capture
        .execute("UPDATE capture_zone SET manual=-1", [])
        .unwrap();
    assert!(!is_outdated(&settings));
}

#[test]
fn marks_nothing_without_a_strategy() {
    let (_directory, project) = small_project("b=2", true);
    let db = |module| Connection::open(project.database_path(module)).unwrap();
    db(Module::Scoring)
        .execute("DELETE FROM scoring_question", [])
        .unwrap();
    db(Module::Layout)
        .execute(
            "INSERT INTO layout_box (student,page,question,answer) VALUES (1,1,1,1)",
            [],
        )
        .unwrap();
    let before = marks(&project);
    let error = mark(&project, &Settings::default()).unwrap_err();
    assert!(matches!(error, Error::NoStrategy), "{error}");
    assert_eq!(marks(&project), before);
}

#[test]
fn marks_the_sheets_of_all_the_subjects() {
    let (_directory, project) = small_project("b=2", true);
    let (kept, _) = small_project("b=1", true);
    let version = project.versions_directory().join("1");
    fs::create_dir_all(&version).unwrap();
    fs::rename(kept.path().join("data"), version.join("data")).unwrap();
    // The options of the project count, not these.
    fs::write(
        version.join("options.xml"),
        "<project><note_max>5</note_max></project>",
    )
    .unwrap();
    let kept = Project::open(&version).unwrap();
    let db = |module| Connection::open(kept.database_path(module)).unwrap();
    for table in ["scoring_question", "scoring_answer"] {
        db(Module::Scoring)
            .execute(&format!("UPDATE {table} SET student=11"), [])
            .unwrap();
    }
    for table in ["capture_page", "capture_zone"] {
        db(Module::Capture)
            .execute(&format!("UPDATE {table} SET student=11"), [])
            .unwrap();
    }

    let settings = Settings {
        maximum: 0.0,
        ..Settings::default()
    };
    assert_eq!(mark(&project, &settings).unwrap().sheets, 2);
    let marks = || -> Vec<_> {
        let marks = amc_scoring::marks(&project).unwrap().into_iter();
        marks.map(|mark| (mark.student, mark.mark)).collect()
    };
    assert_eq!(marks(), [(11, 1.0), (1, 2.0)]);
    assert!(!amc_scoring::is_outdated(&project, &settings).unwrap());
    db(Module::Capture)
        .execute("UPDATE capture_zone SET manual=1-id_b%2", [])
        .unwrap();
    assert!(amc_scoring::is_outdated(&project, &settings).unwrap());

    db(Module::Scoring)
        .execute("UPDATE scoring_question SET strategy='formula=N & 2'", [])
        .unwrap();
    let error = mark(&project, &settings).unwrap_err();
    assert!(
        matches!(error, Error::KeptSubject { number: 1, .. }),
        "{error}"
    );
}
