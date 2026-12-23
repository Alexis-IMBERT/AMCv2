use std::{fs, path::PathBuf};

use amc_txt::{Error, Language, MistakeKind, Translation, translate};
use tempfile::TempDir;

fn fixture(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    folder.join(name)
}

/// Files of a source: the first one is translated.
fn files(files: &[(&str, &[u8])]) -> (TempDir, Result<Translation, Error>) {
    let folder = tempfile::tempdir().unwrap();
    for (name, content) in files {
        fs::write(folder.path().join(name), content).unwrap();
    }
    let result = translate(&folder.path().join(files[0].0), Language::English);
    (folder, result)
}

fn text(source: &str) -> Result<Translation, Error> {
    files(&[("source.txt", source.as_bytes())]).1
}

fn mistakes(source: &str) -> Vec<(usize, MistakeKind)> {
    match text(source) {
        Err(Error::Mistakes(mistakes)) => mistakes.into_iter().map(|m| (m.line, m.kind)).collect(),
        result => panic!("{result:?}"),
    }
}

#[test]
fn writes_the_same_code_as_amc() {
    for (name, engine, nominative) in [
        ("questions", "xelatex", false),
        ("sheet", "pdflatex", false),
        ("students", "platex+dvipdf", true),
    ] {
        let source = fixture(&format!("{name}.txt"));
        let translation = translate(&source, Language::English).unwrap();
        let expected = fs::read_to_string(fixture(&format!("{name}.tex"))).unwrap();
        let expected = expected.replace("\r\n", "\n");
        for (line, (ours, amc)) in translation.latex.lines().zip(expected.lines()).enumerate() {
            assert_eq!(ours, amc, "{name}, line {}", line + 1);
        }
        assert_eq!(translation.latex, expected);
        assert_eq!(translation.engine, engine);
        assert_eq!(translation.nominative, nominative);
    }
}

#[test]
fn uses_the_chosen_language() {
    let folder = tempfile::tempdir().unwrap();
    let source = folder.path().join("source.txt");
    fs::write(&source, "Code: 3\n* a\n+ b\n- c\n").unwrap();
    let french = translate(&source, Language::French).unwrap().latex;
    assert!(french.contains("Veuillez coder votre numéro d'étudiant ci-contre et écrire"));
    assert!(french.contains("la case ci-dessous."));
}

#[test]
fn finds_mistakes() {
    let question = "* a\n+ b\n- c\n";
    for (source, expected) in [
        ("- a\n", vec![(1, MistakeKind::AnswerOutsideQuestion)]),
        (
            "* a\n+ b\n* c\n+ d\n- e\n",
            vec![(3, MistakeKind::TooFewAnswers)],
        ),
        ("* a\n+ b\n+ c", vec![(3, MistakeKind::CorrectAnswers(2))]),
        (
            "Titel: a\n",
            vec![(1, MistakeKind::UnknownOption("Titel".into()))],
        ),
        (
            "a [verbatim]\nb\n",
            vec![(1, MistakeKind::VerbatimOutsideText)],
        ),
        (
            &format!("{question}Pages: two\n{question}"),
            vec![(4, MistakeKind::Pages("two".into()))],
        ),
    ] {
        assert_eq!(mistakes(source), expected, "{source}");
    }
    let (_folder, result) = files(&[("source.txt", b"Title: \xe9\n")]);
    let Err(Error::Mistakes(mistakes)) = result else {
        panic!("{result:?}");
    };
    assert_eq!(mistakes[0].kind, MistakeKind::Encoding);
}

#[test]
fn limits_nested_files() {
    let folder = tempfile::tempdir().unwrap();
    let path = |number: usize| folder.path().join(format!("{number}.txt"));
    let chain = |length: usize| {
        for number in 1..length {
            let next = format!("IncludeFile: {}.txt\n", number + 1);
            std::fs::write(path(number), next).unwrap();
        }
        std::fs::write(path(length), "* a\n+ b\n- c\n").unwrap();
        translate(&path(1), Language::English)
    };
    assert!(chain(50).is_ok());
    let Err(Error::Mistakes(mistakes)) = chain(5000) else {
        panic!("5000 nested files were accepted");
    };
    assert_eq!(mistakes[0].kind, MistakeKind::IncludeDepth(path(51)));
}

#[test]
fn includes_other_files() {
    let (_folder, result) = files(&[
        (
            "source.txt",
            b"* a\n+ b\n- c\nIncludeFile: part.txt \n* f\n+ g\n- h\n",
        ),
        ("part.txt", b"* included\n+ d\n- e\n"),
    ]);
    let latex = result.unwrap().latex;
    assert!(latex.contains("{Q002}\nincluded\n"));
    assert!(latex.contains("{Q003}\nf\n"));

    let (folder, result) = files(&[
        ("source.txt", b"IncludeFile: part.txt\n"),
        (
            "part.txt",
            b"\nIncludeFile: source.txt\nIncludeFile: missing.txt\n",
        ),
    ]);
    let Err(Error::Mistakes(mistakes)) = result else {
        panic!("{result:?}");
    };
    let path = |name| folder.path().join(name);
    assert_eq!(
        mistakes[0].kind,
        MistakeKind::IncludeLoop(path("source.txt"))
    );
    assert_eq!(
        mistakes[1].kind,
        MistakeKind::MissingFile(path("missing.txt"))
    );
    assert!(mistakes.iter().all(|m| m.file == path("part.txt")));
}

#[test]
fn reports_questions_that_amc_leaves_out() {
    let question = "* a\n+ b\n- c\n";
    let translation = text(&format!("{question}*)\n{question}")).unwrap();
    assert_eq!(translation.ignored, [5]);
    assert!(!translation.latex.contains("Q002"));
}

#[test]
fn reads_files_from_windows() {
    let (_folder, result) = files(&[(
        "source.txt",
        b"\xEF\xBB\xBFTitle: a\r\n* q\r\n+[A]{b=2} b\r\n- c\r\n",
    )]);
    let latex = result.unwrap().latex;
    assert!(latex.contains("\\bf\\large a\\end{center}"));
    assert!(latex.contains("\\correctchoice[A]{b}\\scoring{b=2}\n"));
}
