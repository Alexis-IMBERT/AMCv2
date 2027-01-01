//! What a source can and cannot do.

use std::{fs, path::Path};

use amc_typst::{Error, Job, Kind, Output, compile, preview};

fn make(folder: &Path, source: &str, kind: Kind) -> Result<Output, Error> {
    let project = folder.join("project");
    fs::create_dir_all(&project).unwrap();
    let path = project.join("exam.typ");
    fs::write(&path, source).unwrap();
    compile(&Job {
        root: &project,
        source: &path,
        kind,
        sheets: Some(2),
        first_sheet: None,
    })
}

#[test]
fn a_source_only_reads_its_folder() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("secret.txt"), "secret").unwrap();
    let read = |file: &str| {
        let source = format!("#import \"amc.typ\": *\n#exam[#read(\"{file}\")]");
        make(folder.path(), &source, Kind::Subject)
    };
    assert!(matches!(read("../secret.txt"), Err(Error::Compilation(_))));
    #[cfg(unix)]
    {
        let link = folder.path().join("project/link.txt");
        std::os::unix::fs::symlink(folder.path().join("secret.txt"), link).unwrap();
        assert!(matches!(read("link.txt"), Err(Error::Compilation(_))));
    }
    fs::write(folder.path().join("project/text.txt"), "text").unwrap();
    let output = read("text.txt").unwrap();
    let names = output.inputs.iter().filter_map(|path| path.file_name());
    assert_eq!(names.collect::<Vec<_>>(), ["exam.typ", "text.txt"]);
}

#[test]
fn nothing_is_downloaded() {
    let folder = tempfile::tempdir().unwrap();
    let source = "#import \"@preview/cetz:0.4.0\"";
    let error = make(folder.path(), source, Kind::Subject).unwrap_err();
    assert!(
        error.to_string().contains("packages cannot be used"),
        "{error}"
    );
}

#[test]
fn a_document_without_exam_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let error = make(folder.path(), "Hello.", Kind::Subject).unwrap_err();
    assert!(matches!(error, Error::NoExam), "{error}");
}

#[test]
fn texts_on_several_lines() {
    let folder = tempfile::tempdir().unwrap();
    let source = |name: &str| {
        format!(
            "#import \"amc.typ\": *\n#show: exam\n\
             #question(\"{name}\", scoring: \"b=2,\n  m=-1\", good[1], bad[2])[?]"
        )
    };
    let output = make(folder.path(), &source("a}{b"), Kind::Subject).unwrap();
    assert!(output.description.contains("\\message{B=b=2, m=-1}\n"));
    assert!(output.description.contains("\\message{NUM=1=a}{b}\n"));
    let error = make(folder.path(), &source("a\\nb"), Kind::Subject).unwrap_err();
    assert_eq!(
        error.to_string(),
        "exam.typ:3: assertion failed: the name of a question must be on one line"
    );
}

#[test]
fn the_same_seed_gives_the_same_sheets() {
    let folder = tempfile::tempdir().unwrap();
    let source = |seed: u32| {
        format!(
            "#import \"amc.typ\": *\n#show: exam.with(seed: {seed}, separate: true)\n\
             #for i in range(6) {{ element(\"g\", question(str(i), good[1], bad[2], bad[3])[?]) }}\n\
             #shuffle-group(\"g\")\n#insert-group(\"g\", count: 4)\n#answer-sheet-start()\n#answer-sheet()"
        )
    };
    let description = |seed| {
        make(folder.path(), &source(seed), Kind::Subject)
            .unwrap()
            .description
    };
    assert_eq!(description(5), description(5));
    assert_ne!(description(5), description(6));
    let sheet = description(5);
    assert_eq!(sheet.matches("ETU=").count(), 2);
    // The questions are on the sheet, then their boxes on the answer sheet.
    assert_eq!(sheet.matches("REP=").count(), 2 * 4 * 3);
}

#[test]
fn a_text_out_of_the_sheets_is_printed_once() {
    let folder = tempfile::tempdir().unwrap();
    let source = "#import \"amc.typ\": *\n#show: exam.with(columns: 2, french-lists: true)\n\
                  #before-sheets[#mark(\"start\")Read this.]\n\
                  #question(\"a\", boxed: true, columns: 2, down: true, good[1], bad[2], bad[3])[?]\n\
                  #after-sheets[For the teacher.]";
    let output = make(folder.path(), source, Kind::Subject).unwrap();
    assert_eq!(output.description.matches("ETU=").count(), 2);
    assert_eq!(output.description.matches("REP=").count(), 2 * 3);
    // On a page after those of the last sheet, whose number is not that of a sheet.
    let pages: Vec<_> = output
        .positions
        .lines()
        .filter_map(|line| line.strip_prefix("\\page{")?.split('}').next())
        .collect();
    assert_eq!(pages, ["1/1/60", "2/1/59", "3/2/58"]);
}

#[test]
fn the_boxes_of_a_digit_are_on_one_line() {
    let folder = tempfile::tempdir().unwrap();
    let source = "#import \"amc.typ\": *\n#show: exam.with()\n\
                  #minipage(3cm)[#student-code(\"id\", digits: 2, vertical: false)]\n\
                  #question(\"a\", good[1], bad[2])[?]";
    let output = make(folder.path(), source, Kind::Subject).unwrap();
    let mut rows: Vec<_> = output
        .positions
        .lines()
        .filter(|line| line.contains(":case:id["))
        .filter_map(|line| line.split("}{").nth(2))
        .collect();
    // Two corners for each of the 20 boxes of both sheets, then two heights
    // for each digit.
    assert_eq!(rows.len(), 2 * 2 * 2 * 10);
    rows.sort_unstable();
    rows.dedup();
    assert_eq!(rows.len(), 2 * 2, "{rows:?}");
}

#[test]
fn shows_a_text_that_is_not_saved() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    let source = root.join("exam.typ");
    fs::write(&source, "nothing").unwrap();
    let show = |text: &str| {
        let job = Job {
            root,
            source: &source,
            kind: Kind::Subject,
            sheets: Some(1),
            first_sheet: None,
        };
        preview(
            &job,
            format!("#import \"amc.typ\": *\n#show: exam.with(copies: 9)\n{text}"),
        )
        .unwrap()
    };
    let questions =
        "#question(\"a\", good[1])[A]\n#pagebreak()\n#v(5cm)\n#question(\"b\", bad[1])[B]";
    let shown = show(questions);
    assert!(shown.mistakes.is_empty(), "{:?}", shown.mistakes);
    assert_eq!(shown.pages.len(), 2);
    assert!(shown.pages[0].starts_with("<svg"));
    let names: Vec<_> = shown.spots.iter().map(|s| (&*s.question, s.page)).collect();
    assert_eq!(names, [("a", 0), ("b", 1)]);
    assert!(shown.spots[0].top < shown.spots[1].top && shown.spots[1].top < 0.5);
    let shown = show("\n#nothing");
    assert!(shown.pages.is_empty());
    assert_eq!(shown.mistakes[0].place, Some(("exam.typ".into(), 4)));
}
