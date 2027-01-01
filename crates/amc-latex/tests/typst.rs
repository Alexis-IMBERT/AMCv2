//! Prepares subjects in Typst, and compares the boxes and the strategies of one of
//! them with those that AMC and LaTeX made from the same subject.

mod common;

use std::{collections::BTreeMap, fs, path::Path};

use amc_latex::{
    Error, Settings, convert, is_other_source, other_sources, prepare, preview, update_strategy,
    use_source,
};
use amc_project::{Module, Project};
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

/// Writes a source, as if it was `seconds` after now.
fn write_at(path: &Path, content: &str, seconds: i64) {
    fs::write(path, content).unwrap();
    let delay = std::time::Duration::from_secs(seconds.unsigned_abs());
    let now = std::time::SystemTime::now();
    let time = if seconds < 0 {
        now - delay
    } else {
        now + delay
    };
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(time).unwrap();
}

/// Makes the subject look like one that AMC made.
fn forget_source(project: &Project) {
    fs::remove_dir_all(project.directory().join("versions/source")).unwrap();
    let db = project.writable(Module::Layout, &[]).unwrap();
    let sql = "DELETE FROM layout_variables WHERE name='build:source'";
    assert_eq!(db.execute(sql, []).unwrap(), 1);
}

#[test]
fn two_sources_in_the_same_language_are_not_mixed_up() {
    for is_known in [true, false] {
        let folder = tempfile::tempdir().unwrap();
        let files = case("exam");
        let latex = |comment: &str| {
            format!(
                "\\documentclass{{article}}\\usepackage{{automultiplechoice}}% {comment}\nfiles={}\n",
                files.display()
            )
        };
        // Both are older than the subject.
        write_at(&folder.path().join("exam.tex"), &latex("exam"), -60);
        write_at(&folder.path().join("other.tex"), &latex("other"), -60);
        fs::write(folder.path().join("text.txt"), "* One?\n+ Yes\n- No\n").unwrap();
        write_options(folder.path(), "exam.tex");
        let mut project = Project::open(folder.path()).unwrap();
        let settings = |project: &Project| {
            let mut settings = Settings::from_project(project).unwrap();
            settings.engine = engine("");
            settings.allow_commands = true;
            settings
        };
        prepare(&project, &settings(&project), &mut |_| {}).unwrap();
        if !is_known {
            forget_source(&project);
        }

        for name in ["text.txt", "other.tex"] {
            use_source(&mut project, name).unwrap();
            assert!(is_other_source(&project, &settings(&project)).unwrap());
            let error = update_strategy(&project, &settings(&project), &mut |_| {}).unwrap_err();
            assert!(
                matches!(&error, Error::OtherSource { name: Some(name) } if name == "exam.tex"),
                "{error}"
            );
        }

        let mut next = settings(&project);
        next.keep_previous = true;
        prepare(&project, &next, &mut |_| {}).unwrap();
        assert!(!is_other_source(&project, &next).unwrap());
        update_strategy(&project, &next, &mut |_| {}).unwrap();
        let kept = Project::open(&folder.path().join("versions/1")).unwrap();
        let source = settings(&kept).source;
        assert_eq!(source, kept.directory().join("exam.tex"));
        assert_eq!(fs::read_to_string(source).unwrap(), latex("exam"));
        update_strategy(&kept, &settings(&kept), &mut |_| {}).unwrap();

        // The current source may have another name since.
        let rename = |from: &str, to: &str| {
            fs::rename(folder.path().join(from), folder.path().join(to)).unwrap();
        };
        rename("other.tex", "renamed.tex");
        use_source(&mut project, "renamed.tex").unwrap();
        update_strategy(&project, &settings(&project), &mut |_| {}).unwrap();

        // Another one must not take its place, unless somebody says that it is the same.
        fs::remove_file(folder.path().join("renamed.tex")).unwrap();
        use_source(&mut project, "exam.tex").unwrap();
        let mut settings = settings(&project);
        let error = update_strategy(&project, &settings, &mut |_| {}).unwrap_err();
        assert!(
            matches!(&error, Error::MissingOriginal(name) if name == "renamed.tex"),
            "{error}"
        );
        settings.renamed = true;
        update_strategy(&project, &settings, &mut |_| {}).unwrap();
        settings.renamed = false;
        update_strategy(&project, &settings, &mut |_| {}).unwrap();
    }
}

#[test]
fn a_source_that_changed_since_the_subject_is_not_kept() {
    let folder = tempfile::tempdir().unwrap();
    let source = |points: u32| {
        format!(
            "#import \"amc.typ\": *\n\
             #exam[#question(\"q\", scoring: \"b={points}\", good[1], bad[2])[?]]"
        )
    };
    for (name, points) in [("exam.typ", 1), ("other.typ", 3)] {
        write_at(&folder.path().join(name), &source(points), -60);
    }
    write_options(folder.path(), "exam.typ");
    let mut project = Project::open(folder.path()).unwrap();
    let settings = Settings::from_project(&project).unwrap();
    prepare(&project, &settings, &mut |_| {}).unwrap();
    forget_source(&project);
    use_source(&mut project, "other.typ").unwrap();
    write_at(&folder.path().join("exam.typ"), &source(2), 60);
    let mut next = Settings::from_project(&project).unwrap();
    next.keep_previous = true;
    prepare(&project, &next, &mut |_| {}).unwrap();
    let kept = folder.path().join("versions/1");
    // Neither of them is given to these sheets.
    let settings = Settings::from_project(&Project::open(&kept).unwrap()).unwrap();
    assert_eq!(settings.source, kept.join("exam.typ"));
    assert!(!settings.source.exists());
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
    file("questions.txt", "  * One?\n  + Yes\n  - No\n");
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
        matches!(&error, Error::OtherSource { name: Some(name) } if name == "exam.typ"),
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
        if number == 2 {
            forget_source(&project);
        }
        use_source(&mut project, new).unwrap();
        let mut settings = Settings::from_project(&project).unwrap();
        settings.keep_previous = true;
        settings.engine = engine("");
        settings.allow_commands = true;
        prepare(&project, &settings, &mut |_| {}).unwrap();
        let kept = Project::open(&folder.path().join(format!("versions/{number}"))).unwrap();
        let mut settings = Settings::from_project(&kept).unwrap();
        settings.engine = engine("");
        settings.allow_commands = true;
        assert_eq!(settings.source, kept.directory().join(old));
        update_strategy(&kept, &settings, &mut |_| {}).unwrap();
    }
}

/// The letters of the document are not written around its sheets.
#[test]
fn a_translation_with_other_letters_compiles() {
    let sheet = "\\element{g}{\\begin{question}{r}\\textbf{No} \\emph{it}?\
        \\begin{choices}\\correctchoice{a}\\wrongchoice{b}\\end{choices}\\end{question}}\n\
        \\onecopy{2}{Text {\\normalfont plain} \\emph{it}\\begin{question}{q}\\textbf{Yes}?\
        \\begin{choices}\\correctchoice{a}\\wrongchoice{b}\\end{choices}\\end{question}\n\n\
        \\insertgroup{g}}\n";
    for (preamble, start, rule) in [
        ("\\renewcommand{\\familydefault}{\\ttdefault}", "", "font: "),
        ("\\renewcommand{\\seriesdefault}{\\bfdefault}", "", "bold"),
        ("\\renewcommand{\\shapedefault}{\\itdefault}", "", "italic"),
        (
            "\\let\\oldn\\normalsize \\renewcommand{\\normalsize}{\\oldn\\bfseries}",
            "",
            "bold",
        ),
        ("\\AtBeginDocument{\\bfseries}", "", "bold"),
        ("", "\\itshape\\small", "italic"),
        ("", "\\sc", "smcp"),
        ("", "\\color{blue}\\centering", "align(center)"),
        ("", "Before \\bfseries the sheets", "bold"),
        ("", "{\\bfseries Before} the sheets", ""),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let source = format!(
            "\\documentclass{{article}}\n\\usepackage{{automultiplechoice}}\n{preamble}\n\
             \\begin{{document}}\n{start}\n{sheet}\\end{{document}}\n"
        );
        fs::write(folder.path().join("subject.tex"), source).unwrap();
        write_options(folder.path(), "subject.tex");
        let mut project = Project::open(folder.path()).unwrap();
        let settings = Settings::from_project(&project).unwrap();
        let converted = convert(&project, &settings, &mut |_| {}).unwrap();
        let text = fs::read_to_string(&converted.source).unwrap();
        let rules = text.lines().filter(|line| line.starts_with("#set "));
        let found = rules.filter(|line| line.contains(rule)).count();
        assert_eq!(found, usize::from(!rule.is_empty()), "{text}");
        use_source(&mut project, "subject.typ").unwrap();
        let settings = Settings::from_project(&project).unwrap();
        let shown = preview(&project, &settings, text.clone(), false).unwrap();
        assert_eq!(shown.mistakes.len(), 0, "{text}");
    }
}
