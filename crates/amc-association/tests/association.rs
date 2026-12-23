use std::fs;

use amc_association::{
    Association, Code, Error, Manual, Moved, Problem, Settings, Students, Target, associate,
    associations, choose, codes, set_association,
};
use amc_project::{Module, Project};
use rusqlite::Connection;
use tempfile::TempDir;

const LIST: &str = "id;name\n007;Ada\n42;Bob\n5;Cam\n";

/// Project with three scanned sheets, on which these codes were read.
fn project(codes: [&str; 3]) -> (TempDir, Project, Settings) {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("students.csv"), LIST).unwrap();
    let options = "<project><listeetudiants>%PROJET/students.csv</listeetudiants>\
                   <liste_key>id</liste_key><assoc_code>code</assoc_code></project>";
    fs::write(directory.path().join("options.xml"), options).unwrap();
    let project = Project::open(directory.path()).unwrap();
    for module in Module::ALL {
        project.create(module).unwrap();
    }
    for (code, student) in codes.into_iter().zip(1..) {
        let sql =
            "INSERT INTO capture_page (student,page,copy,timestamp_annotate) VALUES (?,1,0,9)";
        execute(&project, Module::Capture, sql, [student]);
        let sql = "INSERT INTO scoring_mark (student,copy,mark) VALUES (?,0,1)";
        execute(&project, Module::Scoring, sql, [student]);
        let sql = "INSERT INTO scoring_code (code,student,copy,value) VALUES ('code',?,0,?)";
        execute(&project, Module::Scoring, sql, (student, code));
    }
    let settings = Settings::from_project(&project);
    (directory, project, settings)
}

fn execute(project: &Project, module: Module, sql: &str, values: impl rusqlite::Params) {
    let db = Connection::open(project.database_path(module)).unwrap();
    db.execute(sql, values).unwrap();
}

fn names(project: &Project, settings: &Settings) -> Vec<Option<String>> {
    let sheets = associations(project, settings).unwrap();
    sheets.into_iter().map(|sheet| sheet.name).collect()
}

fn some(names: [&str; 3]) -> Vec<Option<String>> {
    let name = |name: &str| (!name.is_empty()).then(|| name.to_owned());
    names.into_iter().map(name).collect()
}

#[test]
fn associates_codes_without_their_zeros() {
    let (_directory, project, settings) = project(["7", "0042", "8"]);
    let report = associate(&project, &settings).unwrap();
    assert_eq!(report.associated, 2);
    let problem = Problem::NotInList {
        student: 3,
        copy: 0,
        code: "8".into(),
    };
    assert_eq!(report.problems, [problem]);
    assert_eq!(names(&project, &settings), some(["Ada", "Bob", ""]));
    // The identifier is that of the list, not the code.
    let sheets = associations(&project, &settings).unwrap();
    assert_eq!(sheets[0].identifier(), Some("007"));
}

#[test]
fn leaves_a_code_read_on_several_sheets() {
    let (_directory, project, mut settings) = project(["5", "42", "5"]);
    let report = associate(&project, &settings).unwrap();
    let problem = Problem::SeveralSheets {
        code: "5".into(),
        sheets: 2,
    };
    assert_eq!(report.problems, [problem]);
    assert_eq!(names(&project, &settings), some(["", "Bob", ""]));

    settings.several_sheets = true;
    let report = associate(&project, &settings).unwrap();
    assert_eq!((report.associated, report.problems.len()), (3, 0));
    let sheets = associations(&project, &settings).unwrap();
    let shared: Vec<_> = sheets.iter().map(|sheet| sheet.shared).collect();
    assert_eq!(shared, [true, false, true]);
}

#[test]
fn reports_a_code_of_several_students() {
    let (directory, project, settings) = project(["7", "42", ""]);
    let list = "id;name\n007;Ada\n42;Bob\n07;Cam\n000;Dan\n";
    fs::write(directory.path().join("students.csv"), list).unwrap();
    let report = associate(&project, &settings).unwrap();
    let problem = Problem::SeveralStudents {
        student: 1,
        copy: 0,
        code: "7".into(),
        students: 2,
    };
    // Without a code, the last sheet is not that of the student 000.
    assert_eq!((report.associated, report.problems), (2, vec![problem]));
    // Nothing tells which name is the right one.
    assert_eq!(names(&project, &settings), some(["", "Bob", ""]));
}

#[test]
fn uses_the_students_for_whom_sheets_were_printed() {
    let (_directory, project, mut settings) = project(["", "", ""]);
    let sql = "INSERT INTO layout_association (student,id) VALUES (2,'5')";
    execute(&project, Module::Layout, sql, []);
    settings.code = Some(Code::parse("<preassoc>"));
    assert_eq!(associate(&project, &settings).unwrap().associated, 1);
    assert_eq!(names(&project, &settings), some(["", "Cam", ""]));
}

#[test]
fn leaves_photocopies_of_the_sheet_of_a_student() {
    let (_directory, project, mut settings) = project(["", "", ""]);
    let sql = "INSERT INTO layout_association (student,id) VALUES (1,'42')";
    execute(&project, Module::Layout, sql, []);
    let sql = "UPDATE scoring_mark SET copy=1 WHERE student=1";
    execute(&project, Module::Scoring, sql, []);
    settings.code = Some(Code::Printed);
    let report = associate(&project, &settings).unwrap();
    assert_eq!((report.associated, report.problems), (0, vec![]));
}

#[test]
fn keeps_choices_made_by_hand() {
    let (_directory, project, settings) = project(["7", "42", "5"]);
    associate(&project, &settings).unwrap();
    let set = |sheet, target| set_association(&project, &settings, (sheet, 0), &target);

    // The other sheet of the student is no longer associated.
    set(1, Target::Student("42".into())).unwrap();
    set(3, Target::Unknown).unwrap();
    associate(&project, &settings).unwrap();
    assert_eq!(names(&project, &settings), some(["Bob", "", ""]));
    let sheets = associations(&project, &settings).unwrap();
    let expected = Association {
        student: 2,
        copy: 0,
        automatic: Some("42".into()),
        manual: Some("NONE".into()),
        name: None,
        shared: false,
    };
    assert_eq!(sheets[1], expected);

    set(1, Target::Automatic).unwrap();
    set(2, Target::Automatic).unwrap();
    assert_eq!(names(&project, &settings), some(["Ada", "Bob", ""]));

    let error = set(1, Target::Student("9".into())).unwrap_err();
    assert!(matches!(error, Error::NoSuchStudent(_)), "{error}");
    let error = set(4, Target::Unknown).unwrap_err();
    assert!(matches!(error, Error::UnknownSheet { .. }), "{error}");
}

#[test]
fn marks_annotated_sheets_as_out_of_date() {
    let (_directory, project, settings) = project(["7", "42", "5"]);
    associate(&project, &settings).unwrap();
    let target = Target::Student("42".into());
    set_association(&project, &settings, (1, 0), &target).unwrap();
    let db = project.database(Module::Capture).unwrap();
    let sql = "SELECT group_concat(timestamp_annotate) FROM capture_page";
    let times: String = db.query_row(sql, [], |row| row.get(0)).unwrap();
    assert_eq!(times, "0,0,9");
}

#[test]
fn does_not_erase_choices_for_another_column() {
    let (_directory, project, mut settings) = project(["7", "42", "5"]);
    associate(&project, &settings).unwrap();
    settings.key = Some("name".into());
    // Automatic associations can be computed again.
    assert_eq!(associate(&project, &settings).unwrap().associated, 0);
    let target = Target::Student("Bob".into());
    set_association(&project, &settings, (1, 0), &target).unwrap();

    settings.key = Some("id".into());
    let error = associate(&project, &settings).unwrap_err();
    assert!(
        matches!(error, Error::OtherKey { manual: 1, .. }),
        "{error}"
    );
    settings.key = Some("name".into());
    assert_eq!(names(&project, &settings), some(["Bob", "", ""]));
}

#[test]
fn refuses_missing_choices() {
    let (_directory, project, settings) = project(["7", "42", "5"]);
    let without = |change: fn(&mut Settings)| {
        let mut settings = settings.clone();
        change(&mut settings);
        associate(&project, &settings).unwrap_err()
    };
    assert!(matches!(without(|s| s.list = None), Error::NoList));
    assert!(matches!(without(|s| s.key = None), Error::NoKey));
    assert!(matches!(without(|s| s.code = None), Error::NoCode));
    let error = without(|s| s.key = Some("mail".into()));
    assert!(matches!(error, Error::UnknownColumn(_)));
}

#[test]
fn reads_lists() {
    let (_directory, _project, mut settings) = project(["", "", ""]);
    settings.surname_columns.push("Family".into());
    let list = "# comment\nid\tFAMILY\tname\n1\tMartin\tZoé\n\n2\tMartin\n1\t\tÉva\n";
    let read = |bytes: &[u8]| Students::parse(bytes, &settings).unwrap();
    let students = read(list.as_bytes());
    let names: Vec<_> = students
        .students
        .iter()
        .map(|s| (&*s.name, s.line))
        .collect();
    assert_eq!(names, [("Martin", 2), ("Martin Zoé", 1), ("Éva", 3)]);
    let duplicates: Vec<_> = students.columns.iter().map(|c| c.duplicates).collect();
    // The second student has no first name.
    assert_eq!(duplicates, [1, 1, 1]);
    assert!(students.find("id", "02").is_some());
    assert!(students.find("id", "1").is_none(), "two students");

    // Files that are not in the expected encoding.
    let windows = list.replace('é', "\u{1}").replace('É', "\u{2}");
    let windows = windows.bytes().map(|b| match b {
        1 => 0xe9,
        2 => 0xc9,
        b => b,
    });
    let read_again = read(&windows.collect::<Vec<_>>());
    assert_eq!(read_again.students, students.students);
    assert_eq!(read_again.encoding, "windows-1252");
    let marked = format!("\u{feff}{list}");
    assert_eq!(read(marked.as_bytes()), students);
}

#[test]
fn stores_the_choices_in_the_project() {
    let (directory, mut project, settings) = project(["7", "42", "5"]);
    assert_eq!(codes(&project).unwrap(), [Code::Named("code".into())]);
    let sql = "INSERT INTO layout_association (student,id) VALUES (1,'5')";
    execute(&project, Module::Layout, sql, []);
    assert_eq!(codes(&project).unwrap().last(), Some(&Code::Printed));

    let chosen = Settings {
        code: Some(Code::Printed),
        several_sheets: true,
        ..settings
    };
    choose(&mut project, &chosen, Manual::Check).unwrap();
    assert_eq!(Settings::from_project(&project), chosen);
    let again = Project::open(directory.path()).unwrap();
    assert_eq!(Settings::from_project(&again), chosen);
    let list = again.options().text("listeetudiants");
    assert_eq!(list, Some("%PROJET/students.csv"));

    // Another list may not have the column.
    let other = directory.path().join("other.csv");
    fs::write(&other, "number;name\n1;Ada\n").unwrap();
    let chosen = Settings {
        list: Some(other),
        ..chosen
    };
    choose(&mut project, &chosen, Manual::Check).unwrap();
    assert_eq!(Settings::from_project(&project).key, None);

    let missing = Settings {
        list: Some(directory.path().join("missing.csv")),
        ..chosen
    };
    let error = choose(&mut project, &missing, Manual::Check).unwrap_err();
    assert!(matches!(error, Error::Io { .. }), "{error}");
}

#[test]
fn keeps_the_column_of_the_manual_associations() {
    let (_directory, mut project, settings) = project(["7", "42", "5"]);
    set_association(&project, &settings, (1, 0), &Target::Student("42".into())).unwrap();
    let other = Settings {
        key: Some("name".into()),
        ..settings.clone()
    };
    let error = choose(&mut project, &other, Manual::Check).unwrap_err();
    assert!(
        matches!(error, Error::OtherKey { manual: 1, .. }),
        "{error}"
    );
    set_association(&project, &settings, (1, 0), &Target::Automatic).unwrap();
    choose(&mut project, &other, Manual::Check).unwrap();
    assert_eq!(Settings::from_project(&project).key, other.key);
}

#[test]
fn does_not_lose_manual_associations_with_another_list() {
    let (directory, mut project, settings) = project(["7", "42", "5"]);
    associate(&project, &settings).unwrap();
    for (sheet, identifier) in [(1, "42"), (2, "5")] {
        let target = Target::Student(identifier.into());
        set_association(&project, &settings, (sheet, 0), &target).unwrap();
    }
    set_association(&project, &settings, (3, 0), &Target::Unknown).unwrap();
    let list = |name: &str, content: &str| {
        let list = directory.path().join(name);
        fs::write(&list, content).unwrap();
        Some(list)
    };

    // Without the column, the choices could no longer be seen.
    let other = Settings {
        list: list("other.csv", "number;name\n1;Ada\n"),
        ..settings.clone()
    };
    for choices in [Manual::Check, Manual::Keep] {
        let error = choose(&mut project, &other, choices).unwrap_err();
        let expected =
            matches!(&error, Error::OtherKey { manual: 3, wanted, .. } if wanted == "id");
        assert!(expected, "{error}");
    }
    assert_eq!(Settings::from_project(&project), settings);

    // The same identifiers can be those of other students.
    let year = Settings {
        list: list("year.csv", "id;name\n7;Ada\n42;Dan\n"),
        key: None,
        ..settings.clone()
    };
    let error = choose(&mut project, &year, Manual::Check).unwrap_err();
    let Error::OtherStudents(moved) = error else {
        panic!("{error}")
    };
    let expected = [("42", "Bob", Some("Dan")), ("5", "Cam", None)];
    let expected = expected.map(|(identifier, before, after)| Moved {
        identifier: identifier.into(),
        before: Some(before.into()),
        after: after.map(Into::into),
    });
    assert_eq!(moved, expected);
    choose(&mut project, &year, Manual::Keep).unwrap();
    let year = Settings::from_project(&project);
    assert_eq!(year.key.as_deref(), Some("id"));
    assert_eq!(names(&project, &year), some(["Dan", "", ""]));

    // A list that cannot be read changes nothing.
    let missing = Settings {
        list: Some(directory.path().join("missing.csv")),
        ..settings
    };
    choose(&mut project, &missing, Manual::Erase).unwrap_err();
    assert_eq!(names(&project, &year), some(["Dan", "", ""]));

    choose(&mut project, &other, Manual::Erase).unwrap();
    let other = Settings {
        key: Some("number".into()),
        ..Settings::from_project(&project)
    };
    choose(&mut project, &other, Manual::Check).unwrap();
    assert_eq!(names(&project, &other), some(["", "", ""]));
}
