//! Compares associations and exports with those of AMC.
//! See `tools/reference/students.sh`.

use std::{
    fs,
    path::{Path, PathBuf},
};

use amc_project::{Module, Project};
use amc_report::{
    Csv, Flow, Format, GroupTotal, List, Ods, Order, Paper, Settings, Ticked, export_csv,
    export_list, export_ods,
};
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
            decimal_separator: decimal.into(),
            csv: Csv {
                ticked,
                ..project_settings.csv.clone()
            },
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
    settings.csv.columns = vec!["student.copy".into()];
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

/// Project with what the spreadsheets need, and settings for a file like that
/// of AMC.
fn spreadsheet_project() -> (TempDir, Project, Settings) {
    let (directory, project) = project();
    associate(&project);
    let db = Connection::open(project.database_path(Module::Scoring)).unwrap();
    db.execute_batch(&expected("spreadsheet.sql")).unwrap();
    let mut settings = Settings::from_project(&project).unwrap();
    settings.order = Order::Sheet;
    settings.absent = false;
    settings.ods.title = "Exam".into();
    (directory, project, settings)
}

const OFFICE: &str = "urn:oasis:names:tc:opendocument:xmlns:office:1.0";
const TABLE: &str = "urn:oasis:names:tc:opendocument:xmlns:table:1.0";

fn part(file: &Path, name: &str) -> String {
    let mut zip = zip::ZipArchive::new(fs::File::open(file).unwrap()).unwrap();
    std::io::read_to_string(zip.by_name(name).unwrap()).unwrap()
}

/// Cells of the file as `tools/reference/cells.py` writes them. `computed`
/// gives the results of the formulas instead.
fn cells(file: &Path, computed: bool) -> Vec<String> {
    let xml = part(file, "content.xml");
    let document = roxmltree::Document::parse(&xml).unwrap();
    let mut lines = Vec::new();
    let tables = document.descendants();
    for table in tables.filter(|node| node.has_tag_name((TABLE, "table"))) {
        let name = table.attribute((TABLE, "name")).unwrap();
        let rows = table.children();
        let rows = rows.filter(|node| node.has_tag_name((TABLE, "table-row")));
        for (y, row) in rows.enumerate() {
            for (x, cell) in row.children().enumerate() {
                let formula = cell.attribute((TABLE, "formula"));
                let content = match (formula, cell.attribute((OFFICE, "value"))) {
                    (Some(formula), _) if !computed => {
                        formula.strip_prefix("of:").unwrap().to_owned()
                    }
                    (_, Some(value)) => format!("{:.6}", value.parse::<f64>().unwrap()),
                    _ => {
                        let texts = cell.descendants().filter(|node| node.is_text());
                        texts.filter_map(|node| node.text()).collect()
                    }
                };
                let headers = y == 2 && name == "Marks";
                if !content.is_empty() && !headers {
                    lines.push(format!("{name}|{y}|{x}|{content}"));
                }
            }
        }
    }
    lines
}

#[test]
fn makes_spreadsheets_like_amc() {
    let (directory, project, settings) = spreadsheet_project();
    for (name, group_total, statistics) in [
        ("sums", Some(GroupTotal::Sum), None),
        ("percentages", Some(GroupTotal::Percentage), None),
        ("statistics", None, Some(Flow::Vertical)),
    ] {
        let settings = Settings {
            ods: Ods {
                group_total,
                statistics,
                indicative_statistics: statistics,
                ..settings.ods.clone()
            },
            ..settings.clone()
        };
        let file = directory.path().join("marks.ods");
        let report = export_ods(&project, &settings, Some(&file)).unwrap();
        assert_eq!((report.sheets, report.absent, report.open), (5, 0, false));
        let expected = expected(&format!("{name}.cells"));
        assert_eq!(
            cells(&file, false),
            expected.lines().collect::<Vec<_>>(),
            "{name}"
        );
    }
}

#[test]
fn stores_the_results_of_the_formulas() {
    let (_directory, project, mut settings) = spreadsheet_project();
    settings.ods.group_total = Some(GroupTotal::Percentage);
    let report = export_ods(&project, &settings, None).unwrap();
    assert!(report.file.starts_with(project.directory().join("exports")));
    let cells = cells(&report.file, true);
    for expected in [
        // Mark, total and groups of the first sheet.
        "Marks|6|3|11.000000",
        "Marks|6|4|2.083333",
        "Marks|6|10|0.416667",
        "Marks|6|12|0.000000",
        // Mean mark, and mean score of `g:a`.
        "Marks|5|3|10.600000",
        "Marks|5|8|0.200000",
    ] {
        assert!(
            cells.iter().any(|cell| cell == expected),
            "{expected}: {cells:#?}"
        );
    }
}

#[test]
fn keeps_the_marks_that_formulas_do_not_give() {
    let (_directory, project, settings) = spreadsheet_project();
    let db = Connection::open(project.database_path(Module::Scoring)).unwrap();
    db.execute_batch(
        "UPDATE scoring_mark SET total=2.5 WHERE student=1;
         UPDATE scoring_mark SET mark=12 WHERE student=2;",
    )
    .unwrap();
    let report = export_ods(&project, &settings, None).unwrap();
    let cells = cells(&report.file, false);
    for expected in ["Marks|6|4|2.500000", "Marks|7|3|12.000000"] {
        assert!(cells.iter().any(|cell| cell == expected), "{expected}");
    }
    assert!(cells.iter().any(|cell| cell.starts_with("Marks|7|4|=SUM(")));
}

#[test]
fn has_no_mean_for_groups_with_several_maxima() {
    let (_directory, project, mut settings) = spreadsheet_project();
    let db = Connection::open(project.database_path(Module::Scoring)).unwrap();
    db.execute(
        "UPDATE scoring_score SET max=3 WHERE student=4 AND question=7",
        [],
    )
    .unwrap();
    settings.ods.group_total = Some(GroupTotal::Sum);
    let report = export_ods(&project, &settings, None).unwrap();
    // AMC divides by an empty cell. The mean of the other group stays.
    let cells = cells(&report.file, false);
    assert!(!cells.iter().any(|cell| cell.contains("[.M5]")));
    assert!(cells.iter().any(|cell| cell.contains("/[.K5]")));
}

#[test]
fn adds_absent_students_and_a_filter() {
    let (_directory, project, mut settings) = spreadsheet_project();
    settings.absent = true;
    settings.ods.columns = vec!["student.name".into()];
    settings.ods.filter = true;
    // Also the name of another sheet of the file.
    settings.ods.sheet = "legend".into();
    let report = export_ods(&project, &settings, None).unwrap();
    assert_eq!((report.sheets, report.absent), (5, 4));
    let xml = part(&report.file, "content.xml");
    // Unlike AMC, the last student is there even with a null mark and a filter.
    assert!(xml.contains("table:target-range-address=\"'legend_'.A7:'legend_'.L16\""));
    assert_eq!(xml.matches(">ABS<").count(), 4);
    let lines = cells(&report.file, false);
    assert!(lines.iter().any(|cell| cell.starts_with("legend_|15|0|")));
    assert!(!lines.iter().any(|cell| cell.contains("()")), "{lines:#?}");
}

#[test]
fn chooses_the_format_of_the_project() {
    for (format, expected) in [
        ("", Some(Format::Ods)),
        ("<format_export>CSV</format_export>", Some(Format::Csv)),
        ("<format_export>List</format_export>", Some(Format::List)),
        ("<format_export>other</format_export>", None),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let options = format!("<project>{format}</project>");
        fs::write(directory.path().join("options.xml"), options).unwrap();
        let project = Project::open(directory.path()).unwrap();
        assert_eq!(Format::from_project(&project), expected, "{format}");
    }
}

#[test]
fn does_not_take_an_unknown_student_for_one() {
    let (_directory, project) = project();
    associate(&project);
    let db = Connection::open(project.database_path(Module::Association)).unwrap();
    db.execute_batch(
        "INSERT OR REPLACE INTO association_association (student,copy,manual) VALUES \
         (1,0,'NONE'), (2,0,'NONE')",
    )
    .unwrap();
    let mut settings = Settings::from_project(&project).unwrap();
    settings.absent = false;
    let report = export_csv(&project, &settings, None).unwrap();
    let marks = fs::read_to_string(report.file).unwrap();
    // They are not two sheets of the same student.
    assert!(
        !marks.contains("version") && !marks.contains("NONE"),
        "{marks}"
    );
}

#[test]
fn makes_a_list_to_print() {
    let (directory, project) = project();
    associate(&project);
    let settings = Settings::from_project(&project).unwrap();
    let report = export_list(&project, &settings, None).unwrap();
    assert_eq!(report.file.extension().unwrap(), "pdf");
    assert!(report.file.starts_with(directory.path().join("exports")));
    assert_eq!(report.sheets, 5);
    let pdf = hayro::hayro_syntax::Pdf::new(fs::read(&report.file).unwrap()).unwrap();
    assert_eq!(pdf.pages().len(), 1);
}

#[test]
fn reads_the_settings_of_the_list() {
    let directory = tempfile::tempdir().unwrap();
    let options = "<project><export_ncols>3</export_ncols><annote_rtl>1</annote_rtl>\
        <export_pagesize>letter</export_pagesize><nom_examen>Exam</nom_examen></project>";
    fs::write(directory.path().join("options.xml"), options).unwrap();
    let project = Project::open(directory.path()).unwrap();
    let list = Settings::from_project(&project).unwrap().list;
    let expected = List {
        title: "Exam".into(),
        columns: 3,
        paper: Paper::Letter,
        right_to_left: true,
        ..List::default()
    };
    assert_eq!(list, expected);
}

#[test]
fn only_the_list_needs_its_settings() {
    let (directory, _) = project();
    let options = "<project><export_ncols>abc</export_ncols></project>";
    fs::write(directory.path().join("options.xml"), options).unwrap();
    let project = Project::open(directory.path()).unwrap();
    let settings = Settings::from_project(&project).unwrap();
    assert!(export_csv(&project, &settings, None).is_ok());
    assert!(export_list(&project, &settings, None).is_err());
}

fn with_topics() -> (TempDir, Project, Settings) {
    let (directory, project, mut settings) = spreadsheet_project();
    for file in ["topics.yml", "topics-common.yml"] {
        fs::copy(fixture(file), directory.path().join(file)).unwrap();
    }
    settings.decimal_separator = ".".into();
    settings.csv.columns = vec!["student.copy".into()];
    settings.ods.columns = vec!["student.copy".into()];
    (directory, project, settings)
}

#[test]
fn exports_topics_like_amc() {
    let (_directory, project, settings) = with_topics();
    let report = export_csv(&project, &settings, None).unwrap();
    assert_eq!(report.topic_problems, [""; 0]);
    let marks = fs::read_to_string(report.file).unwrap();
    // AMC writes the results of the topics without quotes.
    let plain = |text: &str| text.replace('"', "");
    assert_eq!(plain(&marks), plain(&expected("topics.csv")));
}

#[test]
fn puts_topics_in_spreadsheets() {
    let (_directory, project, settings) = with_topics();
    let file = export_ods(&project, &settings, None).unwrap().file;
    let has = |computed, expected: &[&str]| {
        let cells = cells(&file, computed);
        for expected in expected {
            let found = cells.iter().any(|cell| cell == expected);
            assert!(found, "{expected}: {cells:#?}");
        }
    };
    // Topics, then the levels of `groups` and `total`, then the questions.
    has(
        false,
        &[
            "Marks|6|4|=ROUND(SUM([.N7:.O7])/3;3)",
            "Marks|6|5|=0.25*ROUND((MAX(0;20*SUM([.L7:.M7];[.P7:.Q7])/4))/0.25;0)",
            "Marks|6|6|=ROUND(MAX([.L7:.O7]);2)",
            "Marks|6|7|1.000000",
            "Marks|6|8|=ROUND(SUM([.G7];100*[.E7])/102;3)",
            "Marks|6|9|=IF([.E7]>=0.5;\"A\";IF([.E7]>=0.2;2;IF(TRUE();\"C\";\"?\")))",
            // The score of `g:a` is cancelled.
            "Marks|8|4|=ROUND(SUM([.O9])/2;3)",
        ],
    );
    has(
        true,
        &[
            "Marks|6|4|0.417000",
            "Marks|6|5|4.250000",
            "Marks|6|8|0.419000",
            "Marks|6|9|2.000000",
            "Marks|8|9|A",
        ],
    );
    let content = part(&file, "content.xml");
    assert!(content.contains("is-true-formula([.E7]&gt;=0.5)"));
    assert!(part(&file, "styles.xml").contains("fo:background-color=\"#00b935\""));
}

/// The scores of the other questions do not depend on the strategy.
#[test]
fn finds_the_indicative_questions_of_identical_sheets() {
    let (_directory, project, settings) = with_topics();
    let db = Connection::open(project.database_path(Module::Scoring)).unwrap();
    db.execute_batch(
        "DELETE FROM scoring_question WHERE student=3;
         INSERT INTO scoring_alias (student,see) VALUES (3,1);",
    )
    .unwrap();
    let report = export_csv(&project, &settings, None).unwrap();
    let marks = fs::read_to_string(report.file).unwrap();
    let plain = |text: &str| text.replace('"', "");
    assert_eq!(plain(&marks), plain(&expected("topics.csv")));
}

/// Moves the sheets 3 and 4 to a subject that was kept, where the questions
/// have other numbers.
fn split(project: &Project) -> Project {
    let kept = project.versions_directory().join("1");
    fs::create_dir_all(kept.join("data")).unwrap();
    for file in ["options.xml", "students.csv"] {
        fs::copy(fixture(file), kept.join(file)).unwrap();
    }
    let kept = Project::open(&kept).unwrap();
    for module in Module::ALL {
        let database = kept.database_path(module);
        project.copy_database(module, &database).unwrap();
        for (project, other_sheets) in [(project, "student>2"), (&kept, "student<=2")] {
            let db = Connection::open(project.database_path(module)).unwrap();
            let sql = "SELECT m.name,c.name FROM sqlite_master AS m, \
                       pragma_table_info(m.name) AS c WHERE m.type='table'";
            let mut columns = db.prepare(sql).unwrap();
            let columns = columns.query_map([], |row| Ok((row.get(0)?, row.get(1)?)));
            let columns: Vec<(String, String)> = columns.unwrap().map(Result::unwrap).collect();
            for (table, column) in columns {
                if column == "student" && !table.ends_with("_alias") {
                    let sql = format!("DELETE FROM {table} WHERE {other_sheets}");
                    db.execute(&sql, []).unwrap();
                }
                if column == "question" && other_sheets == "student<=2" {
                    let sql = format!("UPDATE {table} SET question=100-question");
                    db.execute(&sql, []).unwrap();
                }
            }
        }
    }
    let db = Connection::open(kept.database_path(Module::Capture)).unwrap();
    let sql = "UPDATE capture_zone SET id_a=100-id_a WHERE type=4";
    db.execute(sql, []).unwrap();
    kept
}

#[test]
fn brings_together_the_marks_of_all_the_subjects() {
    let (directory, project, mut settings) = spreadsheet_project();
    settings.absent = true;
    settings.csv.ticked = Some(Ticked::Letters);
    // Both subjects have all the questions.
    let db = Connection::open(project.database_path(Module::Scoring)).unwrap();
    db.execute_batch(
        "INSERT OR IGNORE INTO scoring_question (student,question,type,indicative) \
           SELECT 3,question,type,indicative FROM scoring_question WHERE student=1; \
         INSERT INTO scoring_answer (student,question,answer,correct) \
           SELECT 3,question,answer,correct FROM scoring_answer WHERE student=1;",
    )
    .unwrap();
    let export = || {
        let csv = directory.path().join("marks.csv");
        let report = export_csv(&project, &settings, Some(&csv)).unwrap();
        assert_eq!((report.sheets, report.absent), (5, 4));
        let ods = directory.path().join("marks.ods");
        export_ods(&project, &settings, Some(&ods)).unwrap();
        let ods = [cells(&ods, false), cells(&ods, true)];
        (fs::read_to_string(csv).unwrap(), ods)
    };
    let before = export();
    let kept = split(&project);
    let change = |sql: &str| {
        let db = Connection::open(kept.database_path(Module::Scoring)).unwrap();
        db.execute_batch(sql).unwrap();
    };
    // The subjects were not made at the same time, nor by the same program.
    change(
        "INSERT OR REPLACE INTO scoring_variables (name,value) \
         VALUES ('extracted','1700000000'),('project:pdfform','0')",
    );
    let after = export();
    assert_eq!(after.0, before.0);
    assert_eq!(after.1, before.1);

    // Another question with the same title has its own column.
    change("UPDATE scoring_question SET strategy='b=2' WHERE question=99");
    let titles = export().0.lines().next().unwrap().to_owned();
    assert!(
        titles.contains("\"10\";") && titles.contains("\"10 (subject 1)\";"),
        "{titles}"
    );
    assert_eq!(titles.matches("subject 1").count(), 2, "{titles}");

    // The strategies for the whole subject count too.
    change("UPDATE scoring_question SET strategy=NULL WHERE question=99");
    assert_eq!(export().0, before.0);
    for (sql, back) in [
        (
            "UPDATE scoring_default SET strategy='b=2' WHERE type=1",
            "UPDATE scoring_default SET strategy=''",
        ),
        (
            "INSERT INTO scoring_main (student,strategy) VALUES (-1,'haut=2')",
            "DELETE FROM scoring_main",
        ),
    ] {
        change(sql);
        let titles = export().0.lines().next().unwrap().to_owned();
        assert!(titles.contains("\"10 (subject 1)\";"), "{titles}");
        change(back);
    }

    // Marks out of 10 cannot be with marks out of 20.
    change("INSERT OR REPLACE INTO scoring_variables (name,value) VALUES ('mark_max','10')");
    let error = export_csv(&project, &settings, None).unwrap_err();
    assert!(
        matches!(error, amc_report::Error::OtherMarking(1)),
        "{error}"
    );
}
