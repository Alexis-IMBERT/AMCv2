//! Prepares subjects in Typst, and compares the boxes and the strategies of one of
//! them with those that AMC and LaTeX made from the same subject.

mod common;

use std::{collections::BTreeMap, fs, path::Path};

use amc_latex::{Error, Settings, convert, other_sources, prepare, update_strategy, use_source};
use amc_project::Project;
use common::{case, engine, rows};
use serde_json::{Map, Value as Json};

fn write_options(folder: &Path, source: &str) {
    let options = format!("<project><texsrc>%PROJET/{source}</texsrc><filter></filter></project>");
    fs::write(folder.join("options.xml"), options).unwrap();
}

/// The rows, without the columns from `limit` to the end.
fn starts(rows: &[Vec<Json>], limit: usize) -> Vec<String> {
    let start = |row: &Vec<Json>| format!("{:?}", &row[..limit.min(row.len())]);
    let mut starts: Vec<_> = rows.iter().map(start).collect();
    starts.sort();
    starts
}

#[test]
fn the_same_subject_as_with_latex() {
    let folder = tempfile::tempdir().unwrap();
    let source = case("exam").join("subject.typ");
    fs::copy(&source, folder.path().join("subject.typ")).unwrap();
    write_options(folder.path(), "subject.typ");
    let project = Project::open(folder.path()).unwrap();
    let mut settings = Settings::from_project(&project).unwrap();
    assert!(settings.is_typst());
    settings.individual_solution = true;
    prepare(&project, &settings, &mut |_| {}).unwrap();
    update_strategy(&project, &settings, &mut |_| {}).unwrap();
    for name in ["sujet", "corrige", "catalog", "indiv-solution"] {
        let document = fs::read(folder.path().join(format!("DOC-{name}.pdf"))).unwrap();
        assert!(document.starts_with(b"%PDF-"), "{name}");
    }

    let expected = fs::read_to_string(case("exam").join("expected.json")).unwrap();
    // AMC now writes the names of the digits of a code with square brackets.
    let expected = expected
        .replace("number.1", "number[1]")
        .replace("number.2", "number[2]");
    let expected: Map<String, Json> = serde_json::from_str(&expected).unwrap();
    let expected = |table: &str| -> Vec<Vec<Json>> {
        serde_json::from_value(expected[table].clone()).unwrap()
    };
    // The titles, the types and the strategies are the same, and the pages too.
    for (table, columns) in [
        ("scoring_title", 9),
        ("scoring_question", 9),
        ("scoring_answer", 9),
        ("scoring_default", 9),
        ("layout_question", 9),
        ("layout_char", 9),
        ("layout_page", 4),
        ("layout_digit", 4),
        ("layout_zone", 4),
    ] {
        let found = rows(&project, table);
        assert_eq!(
            starts(&found, columns),
            starts(&expected(table), columns),
            "{table}"
        );
    }
    // LaTeX also gives the number of the last question to the digits of the code.
    let mut numbers = expected("layout_questionnum");
    numbers.retain(|row| row[1].as_i64() < Some(6));
    let found = rows(&project, "layout_questionnum");
    assert_eq!(starts(&found, 9), starts(&numbers, 9));
    // Sheet, page, question, answer, role and letter, then the place.
    let boxes = |rows: Vec<Vec<Json>>| -> BTreeMap<String, Vec<f64>> {
        rows.into_iter()
            .map(|row| {
                let place = row.iter().filter(|v| v.is_f64()).filter_map(Json::as_f64);
                let name: Vec<String> = row
                    .iter()
                    .filter(|v| !v.is_f64())
                    .map(Json::to_string)
                    .collect();
                (name.join(" "), place.collect())
            })
            .collect()
    };
    let (found, expected) = (
        boxes(rows(&project, "layout_box")),
        boxes(expected("layout_box")),
    );
    assert!(
        found.keys().eq(expected.keys()),
        "{:?}\n{:?}",
        found.keys(),
        expected.keys()
    );
    for (name, place) in &found {
        for (a, b) in place.iter().zip(&expected[name]) {
            // 2 mm, in pixels.
            assert!(
                (a - b).abs() < 2.0 / 25.4 * 300.0,
                "{name}: {place:?}, not {:?}",
                expected[name]
            );
        }
    }
}

const NAMED: &str = r#"#import "amc.typ": *
#exam(students: csv("list.csv", row-type: dictionary), box: true, student => [
  #association(student.id)
  #name-field(id: student.id)[#student.name]
  #question("q", good[Yes], bad[No])[Is it you?]
])
"#;

#[test]
fn a_subject_in_latex_becomes_one_in_typst() {
    let folder = tempfile::tempdir().unwrap();
    let original = case("exam").join("subject.tex");
    fs::copy(&original, folder.path().join("subject.tex")).unwrap();
    write_options(folder.path(), "subject.tex");
    let project = Project::open(folder.path()).unwrap();
    let settings = Settings::from_project(&project).unwrap();
    let converted = convert(&project, &settings, &mut |_| {}).unwrap();
    assert_eq!(converted.source, project.directory().join("subject.typ"));
    assert!(converted.figures.is_none());
    assert!(converted.notes.is_empty(), "{:?}", converted.notes);
    let text = |path: &Path| fs::read_to_string(path).unwrap().replace("\r\n", "\n");
    let expected = text(&case("exam").join("subject.typ"));
    assert_eq!(text(&converted.source).trim_end(), expected.trim_end());
    let unchanged = text(&folder.path().join("subject.tex"));
    assert_eq!(unchanged, text(&original));
}

#[test]
fn a_new_subject_starts_again_with_the_first_student() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("list.csv"), "id,name\n12,Ada\n15,Emmy\n").unwrap();
    fs::write(folder.path().join("exam.typ"), NAMED).unwrap();
    write_options(folder.path(), "exam.typ");
    let project = Project::open(folder.path()).unwrap();
    let mut settings = Settings::from_project(&project).unwrap();
    for (sheets, keep) in [([1, 2], false), ([3, 4], true)] {
        settings.keep_previous = keep;
        prepare(&project, &settings, &mut |_| {}).unwrap();
        let students: Vec<_> = rows(&project, "layout_association")
            .iter()
            .map(|row| {
                (
                    row[0].as_i64().unwrap(),
                    row[1].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        let expected = [(sheets[0], "12".to_owned()), (sheets[1], "15".to_owned())];
        assert_eq!(students, expected);
    }
    assert!(folder.path().join("versions/1/list.csv").is_file());
}

#[test]
fn a_mistake_has_its_place_in_the_source() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(
        folder.path().join("exam.typ"),
        NAMED.replace("good[Yes]", "god[Yes]"),
    )
    .unwrap();
    fs::write(folder.path().join("list.csv"), "id,name\n12,Ada\n").unwrap();
    write_options(folder.path(), "exam.typ");
    let project = Project::open(folder.path()).unwrap();
    let settings = Settings::from_project(&project).unwrap();
    let error = prepare(&project, &settings, &mut |_| {}).unwrap_err();
    assert_eq!(error.to_string(), "exam.typ:5: unknown variable: god");
    assert!(!folder.path().join("DOC-sujet.pdf").exists());
}

#[test]
fn another_source_changes_nothing_until_the_subject_is_made_again() {
    let folder = tempfile::tempdir().unwrap();
    let file = |name: &str, content: &str| fs::write(folder.path().join(name), content).unwrap();
    file(
        "exam.typ",
        "#import \"amc.typ\": *\n#exam[#question(\"q\", good[1], bad[2])[?]]",
    );
    let latex = format!(
        "\\documentclass{{article}}\\usepackage{{automultiplechoice}}\nfiles={}\n",
        case("exam").display()
    );
    file("exam.tex", &latex);
    file("part.tex", "\\section{One}");
    file("students.txt", "id:name\n12:Ada");
    file("questions.txt", "* One?\n+ Yes\n- No\n");
    write_options(folder.path(), "exam.typ");
    let mut project = Project::open(folder.path()).unwrap();
    let settings = Settings::from_project(&project).unwrap();
    assert_eq!(
        other_sources(&project, &settings).unwrap(),
        ["exam.tex", "questions.txt"]
    );
    prepare(&project, &settings, &mut |_| {}).unwrap();
    update_strategy(&project, &settings, &mut |_| {}).unwrap();

    use_source(&mut project, "exam.tex").unwrap();
    assert_eq!(project.options().text("filter"), Some("latex"));
    let settings = Settings::from_project(&project).unwrap();
    assert_eq!(
        other_sources(&project, &settings).unwrap(),
        ["exam.typ", "questions.txt"]
    );
    // The scoring of the sheets is that of the source that made them.
    let error = update_strategy(&project, &settings, &mut |_| {}).unwrap_err();
    assert!(
        matches!(error, Error::OtherLanguage { typst: false }),
        "{error}"
    );

    for name in ["part.tex", "students.txt", "../exam.typ", "missing.tex"] {
        assert!(use_source(&mut project, name).is_err(), "{name}");
    }
    use_source(&mut project, "exam.typ").unwrap();
    let settings = Settings::from_project(&project).unwrap();
    update_strategy(&project, &settings, &mut |_| {}).unwrap();

    // A subject that was handed out keeps its own source. AMC does not remember it.
    for (number, new, old) in [(1, "exam.tex", "exam.typ"), (2, "exam.typ", "exam.tex")] {
        use_source(&mut project, new).unwrap();
        let mut settings = Settings::from_project(&project).unwrap();
        settings.keep_previous = true;
        settings.engine = engine("");
        settings.allow_commands = true;
        if number == 2 {
            fs::remove_dir_all(folder.path().join("versions/source")).unwrap();
        }
        prepare(&project, &settings, &mut |_| {}).unwrap();
        let kept = Project::open(&folder.path().join(format!("versions/{number}"))).unwrap();
        let mut settings = Settings::from_project(&kept).unwrap();
        settings.engine = engine("");
        settings.allow_commands = true;
        assert_eq!(settings.source, kept.directory().join(old));
        update_strategy(&kept, &settings, &mut |_| {}).unwrap();
    }
}
