//! Compares this crate with results produced by AMC's own Perl code.
//! See `tools/reference`.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use amc_project::{Error, Module, Options, Project, Status, Value};
use rusqlite::{Connection, types::Value as Sql};
use serde_json::{Map, Value as Json, json};
use tempfile::TempDir;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(fixtures().join(path)).unwrap()
}

/// Copy of the project of AMC's `mult-copies-upgrade` test.
fn mult_copies() -> (TempDir, Project) {
    let directory = tempfile::tempdir().unwrap();
    let source = fixtures().join("mult-copies");
    fs::create_dir(directory.path().join("data")).unwrap();
    fs::copy(
        source.join("options.xml"),
        directory.path().join("options.xml"),
    )
    .unwrap();
    for module in Module::ALL {
        let file = format!("data/{module}.sqlite");
        fs::copy(source.join(&file), directory.path().join(&file)).unwrap();
    }
    let project = Project::open(directory.path()).unwrap();
    (directory, project)
}

/// Project whose databases are all in version 1.
fn version_1() -> (TempDir, Project) {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    fs::create_dir_all(root.join("data")).unwrap();
    fs::create_dir_all(root.join("cr/zooms/1-1")).unwrap();
    fs::write(root.join("cr/zooms/1-1/1-1.png"), "image").unwrap();
    fs::write(root.join("options.xml"), "<project/>").unwrap();
    for module in Module::ALL {
        Connection::open(root.join(format!("data/{module}.sqlite")))
            .unwrap()
            .execute_batch(&read(format!("seeds/{module}.sql")))
            .unwrap();
    }
    let project = Project::open(root).unwrap();
    (directory, project)
}

fn rows(db: &Connection, sql: &str) -> Vec<Vec<Sql>> {
    let mut statement = db.prepare(sql).unwrap();
    let columns = statement.column_count();
    statement
        .query_map([], |row| (0..columns).map(|i| row.get(i)).collect())
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// Columns, indexes and rows of every table, without the SQL formatting.
fn content(db: &Connection) -> BTreeMap<String, [Vec<Vec<Sql>>; 3]> {
    let mut statement = db
        .prepare("SELECT name FROM sqlite_schema WHERE type='table'")
        .unwrap();
    let tables = statement.query_map([], |row| row.get::<_, String>(0));
    tables
        .unwrap()
        .map(Result::unwrap)
        .map(|table| {
            let columns = rows(db, &format!("PRAGMA table_info({table})"));
            let indexes = rows(
                db,
                &format!(
                    "SELECT l.name, l.\"unique\", i.seqno, i.name
                     FROM pragma_index_list('{table}') l, pragma_index_info(l.name) i
                     ORDER BY l.name, i.seqno"
                ),
            );
            let mut lines = rows(db, &format!("SELECT * FROM {table}"));
            lines.sort_by_cached_key(|row| format!("{row:?}"));
            (table, [columns, indexes, lines])
        })
        .collect()
}

#[track_caller]
fn assert_same_as_amc(project: &Project, module: Module, expected: &str) {
    let reference = Connection::open_in_memory().unwrap();
    reference
        .execute_batch(&read(format!("expected/{expected}.sql")))
        .unwrap();
    let actual = content(&project.database(module).unwrap());
    let reference = content(&reference);
    assert!(!reference.is_empty());
    assert_eq!(
        actual.keys().collect::<Vec<_>>(),
        reference.keys().collect::<Vec<_>>()
    );
    for (table, expected) in &reference {
        assert_eq!(&actual[table], expected, "{table}");
    }
}

/// Same shape as `XML::Simple`: repeated keys and `docs` are lists.
fn like_xml_simple(options: &Options) -> Json {
    let mut result = Map::new();
    for (key, value) in options.iter() {
        let value = match value {
            Value::Text(text) => json!(text),
            Value::Group(group) => like_xml_simple(group),
        };
        match result.get_mut(key) {
            Some(Json::Array(list)) => list.push(value),
            Some(first) => *first = json!([first, value]),
            None if key == "docs" => {
                result.insert(key.into(), json!([value]));
            }
            None => {
                result.insert(key.into(), value);
            }
        }
    }
    result.into()
}

#[test]
fn options_are_read_like_amc() {
    for name in ["2011", "1.7", "special"] {
        let options = Options::parse(&read(format!("options/{name}.xml"))).unwrap();
        let expected: Json =
            serde_json::from_str(&read(format!("expected/options-{name}.json"))).unwrap();
        assert_eq!(like_xml_simple(&options), expected, "{name}");
    }
}

#[test]
fn describes_a_real_project() {
    let (_directory, project) = mult_copies();
    let summary = project.summary().unwrap();
    let modules: Vec<_> = summary
        .modules
        .iter()
        .map(|m| (m.module, m.version, m.status))
        .collect();
    assert_eq!(
        modules,
        [
            (Module::Layout, 12, Status::Current),
            (Module::Capture, 5, Status::Older),
            (Module::Scoring, 3, Status::Current),
            (Module::Association, 2, Status::Current),
            (Module::Report, 3, Status::Current),
        ]
    );
    assert_eq!(summary.sheets, 10);
    assert_eq!(summary.captured_pages, 4);
    assert_eq!(summary.marks, 4);
    // AMC's test runs the association after opening this project.
    assert_eq!(summary.associated, 0);
}

#[test]
fn an_empty_manual_association_cancels_the_automatic_one() {
    let (_directory, project) = version_1();
    assert_eq!(project.summary().unwrap().associated, 1);
}

#[test]
fn reading_does_not_modify_the_project() {
    let (directory, project) = mult_copies();
    project.summary().unwrap();
    for module in Module::ALL {
        let file = format!("data/{module}.sqlite");
        assert_eq!(
            fs::read(directory.path().join(&file)).unwrap(),
            fs::read(fixtures().join("mult-copies").join(&file)).unwrap(),
            "{module}"
        );
    }
    assert_eq!(
        fs::read_dir(directory.path().join("data")).unwrap().count(),
        5
    );
}

#[test]
fn upgrades_a_real_project_like_amc() {
    let (_directory, project) = mult_copies();
    let upgraded = project.upgrade().unwrap();
    assert_eq!(upgraded.len(), 1);
    assert_eq!((upgraded[0].from, upgraded[0].to), (5, 6));
    assert_same_as_amc(&project, Module::Capture, "mult-copies-capture");

    let original = Connection::open(fixtures().join("mult-copies/data/capture.sqlite")).unwrap();
    let backup = Connection::open(upgraded[0].backup.as_ref().unwrap()).unwrap();
    assert_eq!(content(&backup), content(&original));

    assert_eq!(project.upgrade().unwrap(), []);
}

#[test]
fn upgrades_version_1_like_amc() {
    let (_directory, project) = version_1();
    assert_eq!(project.upgrade().unwrap().len(), 5);
    for module in Module::ALL {
        assert_same_as_amc(&project, module, module.name());
    }
}

#[test]
fn failed_upgrade_leaves_the_database_unchanged() {
    let (_directory, project) = version_1();
    let path = project.database_path(Module::Layout);
    // Steps 1 to 7 succeed, then step 8 finds an existing index.
    Connection::open(&path)
        .unwrap()
        .execute_batch("CREATE INDEX layout_index_zone ON layout_page (student)")
        .unwrap();
    let before = content(&project.database(Module::Layout).unwrap());
    assert!(matches!(
        project.upgrade(),
        Err(Error::Sql {
            module: Module::Layout,
            ..
        })
    ));
    assert_eq!(content(&project.database(Module::Layout).unwrap()), before);
}

#[test]
fn never_modifies_a_newer_project() {
    let (_directory, project) = mult_copies();
    Connection::open(project.database_path(Module::Report))
        .unwrap()
        .execute_batch("UPDATE report_variables SET value='99' WHERE name='version'")
        .unwrap();
    assert!(matches!(
        project.upgrade(),
        Err(Error::TooNew {
            module: Module::Report,
            found: 99,
            ..
        })
    ));
    // The older capture database was not touched either.
    let capture = project.module(Module::Capture).unwrap().unwrap();
    assert_eq!(capture.version, 5);
}

#[test]
fn opens_a_project_without_databases() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("options.xml"), "<project/>").unwrap();
    let summary = Project::open(directory.path()).unwrap().summary().unwrap();
    assert!(summary.modules.is_empty());
    assert_eq!(summary.sheets, 0);
}

#[test]
fn rejects_other_folders() {
    let directory = tempfile::tempdir().unwrap();
    assert!(matches!(
        Project::open(directory.path()),
        Err(Error::NotAProject(_))
    ));
}

#[test]
fn changes_options_in_the_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("options.xml");
    std::fs::write(&path, "<project><!-- a --><b>1</b><c>2</c></project>").unwrap();
    let mut project = Project::open(directory.path()).unwrap();
    // Another program changes the file in the meantime.
    std::fs::write(&path, "<project><!-- a --><b>1</b><c>3</c></project>").unwrap();
    project.set_options(&[("b", "x & <y>"), ("d", "")]).unwrap();
    assert_eq!(project.options().text("b"), Some("x & <y>"));
    let written = Project::open(directory.path()).unwrap();
    assert_eq!(written.options(), project.options());
    assert_eq!(written.options().text("c"), Some("3"));
    let content = std::fs::read_to_string(&path).unwrap();
    assert!(content.contains("<!-- a -->"), "{content}");

    assert!(project.set_options(&[("b", "two\nlines")]).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), content);
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
}

#[test]
fn repairs_a_database_that_was_being_written() {
    let (_directory, project) = mult_copies();
    project.upgrade().unwrap();
    let path = project.database_path(Module::Capture);
    let journal = path.with_extension("sqlite-journal");
    let sql = "SELECT * FROM capture_page ORDER BY student,page,copy";
    let before = rows(&project.current(Module::Capture).unwrap(), sql);
    assert!(!before.is_empty());

    // The files, as they are if the program is killed before the end.
    let mut db = Connection::open(&path).unwrap();
    db.execute_batch("PRAGMA cache_size=1; PRAGMA cache_spill=1;")
        .unwrap();
    let writing = db.transaction().unwrap();
    writing
        .execute_batch("UPDATE capture_page SET src=hex(zeroblob(5000)); DELETE FROM capture_zone")
        .unwrap();
    let files = [&path, &journal].map(|file| fs::read(file).unwrap());
    drop(writing);
    drop(db);
    for (file, content) in [&path, &journal].into_iter().zip(files) {
        fs::write(file, content).unwrap();
    }

    let db = project.current(Module::Capture).unwrap();
    assert_eq!(rows(&db, sql), before);
    assert!(!journal.exists());
}
