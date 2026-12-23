//! Compares associations and exports with those of AMC.
//! See `tools/reference/students.sh`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use amc_project::{Module, Project};
use amc_report::{Order, Settings, Ticked, export_csv};
use rusqlite::Connection;
use tempfile::TempDir;

fn fixture(name: &str) -> PathBuf {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/exam");
    fixtures.join(name)
}

fn expected(name: &str) -> String {
    let text = fs::read_to_string(fixture(name)).unwrap();
    text.replace("\r\n", "\n")
}

fn project() -> (TempDir, Project) {
    let directory = tempfile::tempdir().unwrap();
    for file in ["options.xml", "students.csv"] {
        fs::copy(fixture(file), directory.path().join(file)).unwrap();
    }
    let project = Project::open(directory.path()).unwrap();
    let sql = expected("project.sql");
    for module in Module::ALL {
        project.create(module).unwrap();
        let db = Connection::open(project.database_path(module)).unwrap();
        for statement in sql.split_inclusive(";\n") {
            if statement.contains(&format!("INTO {module}_")) {
                db.execute_batch(statement).unwrap();
            }
        }
    }
    (directory, project)
}

fn associate(project: &Project) {
    let settings = amc_association::Settings::from_project(project);
    let report = amc_association::associate(project, &settings).unwrap();
    assert_eq!((report.associated, report.problems.len()), (2, 2));
}

#[test]
fn associates_like_amc() {
    let (_directory, project) = project();
    associate(&project);
    let db = project.database(Module::Association).unwrap();
    let sql = "SELECT student||','||copy||','||COALESCE(auto,'NULL')||','||\
               COALESCE(manual,'NULL')||'\n' FROM association_association ORDER BY student,copy";
    let mut statement = db.prepare(sql).unwrap();
    let rows = statement.query_map([], |row| row.get::<_, String>(0));
    let rows: String = rows.unwrap().map(Result::unwrap).collect();
    assert_eq!(rows, expected("association.csv"));
}

#[test]
fn exports_like_amc() {
    let (directory, project) = project();
    associate(&project);
    let project_settings = Settings::from_project(&project).unwrap();
    for (name, order, absent, ticked, decimal) in [
        ("name", Order::Name, true, None, ","),
        (
            "digits",
            Order::HighestMark,
            false,
            Some(Ticked::Digits),
            ".",
        ),
        ("letters", Order::Sheet, false, Some(Ticked::Letters), ","),
        ("lowest", Order::LowestMark, true, None, ","),
        ("line", Order::Line, true, None, ","),
    ] {
        let settings = Settings {
            order,
            absent,
            ticked,
            decimal_separator: decimal.into(),
            ..project_settings.clone()
        };
        let file = directory.path().join("new/marks.csv");
        let report = export_csv(&project, &settings, Some(&file)).unwrap();
        assert_eq!(
            (report.sheets, report.absent),
            (5, if absent { 4 } else { 0 })
        );
        let marks = fs::read_to_string(file).unwrap();
        assert_eq!(marks, expected(&format!("{name}.csv")), "{name}");
    }
}

#[test]
fn numbers_the_sheets_of_a_student() {
    let (_directory, project) = project();
    let mut settings = Settings::from_project(&project).unwrap();
    settings.students.several_sheets = true;
    settings.absent = false;
    settings.columns = vec!["student.copy".into()];
    amc_association::associate(&project, &settings.students).unwrap();
    let report = export_csv(&project, &settings, None).unwrap();
    let marks = fs::read_to_string(report.file).unwrap();
    let starts: Vec<_> = marks
        .lines()
        .map(|line| line.split(';').take(2).collect::<Vec<_>>().join(";"))
        .collect();
    // The sheet 4:2 was read before 4:1.
    let expected = [
        "\"Exam\";\"version\"",
        "\"3\";\"1\"",
        "\"1\";\"1\"",
        "\"2\";\"1\"",
        "\"4:2\";\"1\"",
        "\"4:1\";\"2\"",
    ];
    assert_eq!(starts, expected);
}

#[test]
fn writes_in_the_project_only() {
    let (directory, project) = project();
    let options = expected("options.xml")
        .replace("<project>", "<project><code_examen>../../a:b</code_examen>");
    fs::write(project.options_path(), options).unwrap();
    let project = Project::open(directory.path()).unwrap();
    let settings = Settings::from_project(&project).unwrap();
    let report = export_csv(&project, &settings, None).unwrap();
    assert_eq!(
        report.file,
        project.directory().join("exports/.._.._a_b.csv")
    );
    assert!(report.file.is_file());
}

#[test]
fn needs_marks() {
    let (_directory, project) = project();
    let db = Connection::open(project.database_path(Module::Scoring)).unwrap();
    db.execute("DELETE FROM scoring_mark", []).unwrap();
    let settings = Settings::from_project(&project).unwrap();
    let error = export_csv(&project, &settings, None).unwrap_err();
    assert!(matches!(error, amc_report::Error::NoMarks), "{error}");
}
