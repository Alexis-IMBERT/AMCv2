//! Changes of a small subject, with the whole source after each one.

use amc_editor::{Change, Content, Error, Kind, Outline, Part, Piece, Question, Value, apply};

const SOURCE: &str = r#"#import "amc.typ": *

#show: exam.with(
  copies: 10,
  lang: "fr",
  scoring: (single: "b=1,m=-0.5"),
)

// The questions.
#element("geo")[
  #question("capital",
    good[Paris],
    bad(scoring: "-1")[Lyon *(no)*],
    ..more,
  )[What is the capital?]
]

#element("geo")[
  #question("river", multiple: true, layout: "horizontal",
    good[Lyon], bad[Nantes],
  )[
    Which towns?
  ]
]

*Geography* #h(1fr) Test

#shuffle-group("geo")
#insert-group("geo", count: 2)

#numeric("height", 4806, digits: 4, approx: 10)[How high?]
"#;

fn outline(source: &str) -> Outline {
    let outline = Outline::new(source);
    assert_eq!(outline.problems, []);
    outline
}

fn questions(source: &str) -> Vec<(usize, Question)> {
    let parts = outline(source).parts.into_iter().enumerate();
    parts
        .filter_map(|(index, part)| match part.content {
            Content::Question(question) => Some((index, question)),
            _ => None,
        })
        .collect()
}

fn names(source: &str) -> Vec<String> {
    let all = questions(source).into_iter();
    all.map(|(_, question)| match question.group {
        Some(group) => format!("{group}/{}", question.name),
        None => question.name,
    })
    .collect()
}

fn change(source: &str, change: Change) -> String {
    let (changed, _) = apply(source, &change).unwrap_or_else(|e| panic!("{change:?}: {e}"));
    outline(&changed);
    changed
}

/// Checks that a change only replaces `old`, which is there once.
fn replaces(what: Change, old: &str, new: &str) {
    assert_eq!(SOURCE.matches(old).count(), 1, "{old}");
    assert_eq!(change(SOURCE, what), SOURCE.replace(old, new));
}

fn text(text: &str) -> Vec<Piece> {
    if text.is_empty() {
        return vec![];
    }
    vec![Piece::text(text)]
}

#[test]
fn reads_the_parts() {
    let outline = outline(SOURCE);
    let kinds = outline.parts.iter().map(|part| match &part.content {
        Content::Text { .. } => "text",
        Content::Group { shuffle: true, .. } => "shuffle",
        Content::Group { .. } => "insert",
        Content::Question(question) => &question.name,
    });
    let kinds: Vec<_> = kinds.collect();
    assert_eq!(
        kinds,
        [
            "text", "capital", "river", "text", "shuffle", "insert", "height"
        ]
    );
    assert_eq!(outline.groups, ["geo"]);
    assert_eq!(
        (outline.parts[1].first_line, outline.parts[1].last_line),
        (10, 16)
    );
    let settings = outline.settings.unwrap();
    assert!(
        settings
            .values
            .contains(&("scoring.single".into(), Value::Text("b=1,m=-0.5".into())))
    );
    let (_, capital) = &questions(SOURCE)[0];
    assert_eq!(capital.answers.len(), 3);
    assert_eq!(capital.answers[1].good, Some(false));
    // Something that only Typst can read.
    assert_eq!(capital.answers[2].good, None);
    let (_, height) = &questions(SOURCE)[2];
    assert_eq!(
        (height.kind, height.target.as_deref()),
        (Kind::Number, Some("4806"))
    );
}

#[test]
fn changes_only_one_thing() {
    let body = text("Capital #1?");
    replaces(
        Change::Body { part: 1, body },
        "What is the capital?",
        "Capital \\#1?",
    );
    let body = text("Where?");
    replaces(Change::Body { part: 2, body }, "Which towns?", "Where?");
    let body = text("Lyon");
    replaces(
        Change::Answer {
            part: 1,
            answer: 1,
            body,
        },
        "Lyon *(no)*",
        "Lyon",
    );
    replaces(
        Change::Good {
            part: 1,
            answer: 1,
            good: true,
        },
        "bad(scoring",
        "good(scoring",
    );
    let scoring = |answer, scoring: Option<&str>| Change::AnswerScoring {
        part: 1,
        answer,
        scoring: scoring.map(Into::into),
    };
    replaces(
        scoring(0, Some("b=2")),
        "good[Paris]",
        "good(scoring: \"b=2\")[Paris]",
    );
    replaces(scoring(1, None), "(scoring: \"-1\")", "()");
    replaces(
        Change::Name {
            part: 1,
            name: "a\"b".into(),
        },
        "\"capital\"",
        "\"a\\\"b\"",
    );
    let option = |part, name: &str, value| Change::Option {
        part,
        name: name.into(),
        value,
    };
    replaces(option(2, "multiple", None), ", multiple: true", "");
    replaces(
        option(2, "columns", Some(Value::Number(2.0))),
        "\"horizontal\",",
        "\"horizontal\", columns: 2,",
    );
    replaces(
        option(1, "shuffle", Some(Value::Bool(false))),
        "\"capital\",",
        "\"capital\", shuffle: false,",
    );
    replaces(
        option(5, "count", Some(Value::Number(1.0))),
        "count: 2",
        "count: 1",
    );
    replaces(
        Change::Target {
            part: 6,
            target: "12,50".into(),
        },
        "4806",
        "\"12.50\"",
    );
    let decimals = option(6, "decimals", Some(Value::Number(1.0)));
    replaces(decimals, "approx: 10", "approx: 10, decimals: 1");
    let setting = |name: &str, value: Option<&str>| Change::Setting {
        name: name.into(),
        value: value.map(|text| Value::Text(text.into())),
    };
    replaces(setting("lang", Some("en")), "\"fr\"", "\"en\"");
    replaces(setting("lang", None), ",\n  lang: \"fr\"", "");
    replaces(
        setting("scoring.multiple", Some("haut=2")),
        "-0.5\")",
        "-0.5\", multiple: \"haut=2\")",
    );
    replaces(
        setting("scoring.single", None),
        ",\n  scoring: (single: \"b=1,m=-0.5\")",
        "",
    );
    replaces(
        setting("paper", Some("a5")),
        "copies: 10,",
        "copies: 10,\n  paper: \"a5\",",
    );
}

#[test]
fn changes_the_answers() {
    replaces(
        Change::AddAnswer {
            part: 2,
            good: false,
        },
        "bad[Nantes]",
        "bad[Nantes], bad[]",
    );
    replaces(
        Change::AddAnswer {
            part: 1,
            good: true,
        },
        "..more",
        "..more,\n    good[]",
    );
    replaces(
        Change::RemoveAnswer { part: 1, answer: 0 },
        ",\n    good[Paris]",
        "",
    );
    let moved = change(
        SOURCE,
        Change::MoveAnswer {
            part: 1,
            answer: 0,
            to: 1,
        },
    );
    assert!(moved.contains("    bad(scoring: \"-1\")[Lyon *(no)*],\n    good[Paris],\n    ..more"));
}

#[test]
fn moves_and_removes_parts() {
    let moved = change(SOURCE, Change::Move { part: 1, to: 2 });
    assert_eq!(names(&moved), ["geo/river", "geo/capital", "height"]);
    let removed = change(SOURCE, Change::Remove { part: 1 });
    assert_eq!(names(&removed), ["geo/river", "height"]);
    assert!(removed.contains("// The questions.\n\n#element(\"geo\")[\n  #question(\"river\""));
    let copied = change(
        SOURCE,
        Change::Duplicate {
            part: 1,
            name: "other".into(),
        },
    );
    assert_eq!(
        names(&copied),
        ["geo/capital", "geo/other", "geo/river", "height"]
    );
    let (_, other) = &questions(&copied)[1];
    assert_eq!(other.answers.len(), 3);
}

#[test]
fn adds_questions() {
    let add = |kind, name: &str, group: Option<&str>| {
        let name = name.into();
        let group = group.map(Into::into);
        change(SOURCE, Change::AddQuestion { kind, name, group })
    };
    let added = add(Kind::Choice, "new", Some("geo"));
    assert_eq!(
        names(&added),
        ["geo/capital", "geo/river", "geo/new", "height"]
    );
    assert!(added.contains(
        "\n\n#element(\"geo\")[\n  #question(\"new\",\n    good[],\n    bad[],\n  )[]\n]\n\n*Geo"
    ));
    assert_eq!(names(&add(Kind::Open, "new", None)).last().unwrap(), "new");
    // The questions of a new group are printed.
    let added = add(Kind::Number, "new", Some("other"));
    assert_eq!(
        names(&added),
        ["geo/capital", "geo/river", "other/new", "height"]
    );
    assert!(
        added.ends_with("#shuffle-group(\"other\")\n#insert-group(\"other\")\n"),
        "{added}"
    );
    // In a source with nothing else.
    let empty = "#import \"amc.typ\": *\n#show: exam.with()\n";
    let kind = Kind::Choice;
    let first = Change::AddQuestion {
        kind,
        name: "a".into(),
        group: Some("g".into()),
    };
    let added = change(empty, first);
    assert_eq!(names(&added), ["g/a"]);
    assert!(added.ends_with(")\n\n#element(\"g\")[\n  #question(\"a\",\n    good[],\n    bad[],\n  )[]\n]\n\n#shuffle-group(\"g\")\n#insert-group(\"g\")\n"), "{added}");
}

#[test]
fn changes_the_group() {
    let alone = change(
        SOURCE,
        Change::Group {
            part: 1,
            group: None,
        },
    );
    assert_eq!(names(&alone), ["geo/river", "height", "capital"]);
    assert!(
        alone.contains("\n\n#question(\"capital\",\n  good[Paris],\n"),
        "{alone}"
    );
    let back = change(
        &alone,
        Change::Group {
            part: 6,
            group: Some("geo".into()),
        },
    );
    assert_eq!(names(&back), ["geo/river", "geo/capital", "height"]);
    assert!(back.contains("#element(\"geo\")[\n  #question(\"capital\",\n    good[Paris],\n"));
}

#[test]
fn elements_with_several_questions() {
    let source = "#show: exam.with(copies: 1)\n#element(\"g\")[\n  Both:\n  #question(\"a\")[A]\n  #question(\"b\")[B]\n]\n#question(\"c\")[C]\n";
    let parts = outline(source).parts;
    let movable: Vec<_> = parts.iter().map(|part: &Part| part.movable).collect();
    assert_eq!(movable, [false, false, false, true]);
    let shared = Err(Error::Shared);
    assert_eq!(apply(source, &Change::Move { part: 3, to: 1 }), shared);
    let removed = change(source, Change::Remove { part: 1 });
    assert_eq!(names(&removed), ["g/b", "c"]);
    let kind = Kind::Choice;
    let add = Change::AddQuestion {
        kind,
        name: "d".into(),
        group: Some("g".into()),
    };
    assert_eq!(names(&change(source, add)), ["g/a", "g/b", "g/d", "c"]);
}

#[test]
fn refuses_what_would_break_the_source() {
    let code = |code: &str| Change::Body {
        part: 1,
        body: vec![Piece::code(code)],
    };
    for wrong in ["#x]", "#f(", "] #y [", "/*"] {
        assert_eq!(
            apply(SOURCE, &code(wrong)),
            Err(Error::Unwritable),
            "{wrong}"
        );
    }
    let name = |name: &str| Change::Name {
        part: 1,
        name: name.into(),
    };
    let same = Error::SameName("river".into());
    assert_eq!(apply(SOURCE, &name("river")), Err(same));
    assert_eq!(apply(SOURCE, &name(" ")), Err(Error::NoName));
    let target = |target: &str| Change::Target {
        part: 6,
        target: target.into(),
    };
    assert_eq!(apply(SOURCE, &target("1+panic()")), Err(Error::NotANumber));
    let name = "a: 1, b".into();
    let value = Some(Value::Bool(true));
    let option = Change::Option {
        part: 1,
        name,
        value,
    };
    assert_eq!(apply(SOURCE, &option), Err(Error::NoPart));
    assert_eq!(apply("#question(", &code("")), Err(Error::Syntax));
    assert_eq!(Outline::new("a\n#question(").problems[0].line, 2);
    // A comment would hide the bracket.
    let commented = change(SOURCE, code("// why"));
    assert_eq!(names(&commented), names(SOURCE));
}

#[test]
fn json() {
    let change: Change = serde_json::from_str(
        r#"{"change":"body","part":1,"body":[{"kind":"text","text":"a"},{"kind":"paragraph"}]}"#,
    )
    .unwrap();
    let body = vec![Piece::text("a"), Piece::Paragraph];
    assert_eq!(change, Change::Body { part: 1, body });
    let outline = serde_json::to_value(Outline::new(SOURCE)).unwrap();
    assert_eq!(outline["parts"][1]["part"], "question");
    assert_eq!(
        outline["parts"][1]["answers"][0]["body"][0]["text"],
        "Paris"
    );
}

/// Writes again all the texts of a subject: nothing changes for a reader.
fn writes_again(source: &str) {
    let expected = outline(source);
    let texts = |outline: &Outline| -> Vec<Content> {
        outline
            .parts
            .iter()
            .map(|part| part.content.clone())
            .collect()
    };
    for (part, content) in texts(&expected).into_iter().enumerate() {
        let mut changes = Vec::new();
        match content {
            Content::Text { body } => changes.push(Change::Body { part, body }),
            Content::Question(question) => {
                for (answer, content) in question.answers.into_iter().enumerate() {
                    if content.good.is_some() {
                        let body = content.body;
                        changes.push(Change::Answer { part, answer, body });
                    }
                }
                changes.push(Change::Body {
                    part,
                    body: question.body,
                });
            }
            Content::Group { .. } => {}
        }
        for one in changes {
            let changed = change(source, one.clone());
            assert_eq!(texts(&outline(&changed)), texts(&expected), "{one:?}");
            // The second time, everything is already as this program writes it.
            assert_eq!(change(&changed, one), changed);
        }
    }
}

#[test]
fn writes_the_same_texts() {
    writes_again(SOURCE);
    // As Windows ends the lines.
    writes_again(&SOURCE.replace('\n', "\r\n"));
    for file in [
        "models/fr/typst/typst.typ",
        "models/en/typst/typst.typ",
        "tests/fixtures/exam/subject.typ",
    ] {
        let path = format!("{}/../amc-latex/{file}", env!("CARGO_MANIFEST_DIR"));
        writes_again(&std::fs::read_to_string(path).unwrap());
    }
}

#[test]
#[ignore = "needs a folder of subjects, in AMC_SUBJECTS"]
fn writes_the_same_texts_in_other_subjects() {
    let folder = std::env::var("AMC_SUBJECTS").unwrap();
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        println!("{}", path.display());
        let source = std::fs::read_to_string(path).unwrap();
        writes_again(&source);
        moves_everything(&source);
    }
}

#[test]
fn adds_a_text() {
    let add = |part| {
        let text = "New #1".into();
        change(SOURCE, Change::AddText { part, text })
    };
    assert!(add(Some(2)).contains("  ]\n]\n\nNew \\#1\n\n*Geo"));
    assert!(add(None).ends_with("[How high?]\n\nNew \\#1\n"));
}

/// A source with one question, or several ones, after the usual start.
fn exam(parts: &str) -> String {
    format!("#show: exam.with(copies: 1)\n{parts}\n")
}

fn group(part: usize, name: Option<&str>) -> Change {
    let group = name.map(Into::into);
    Change::Group { part, group }
}

#[test]
fn moves_the_lines_of_a_question_without_its_code() {
    // The code is at the margin, and its question is not.
    let code = "```python\nif a:\n    x = 1\nelse:\n  y = 2\n```";
    let source = exam(&format!(
        "#element(\"h\")[\n  #question(\"cap\", good[a], bad[b])[\n    What does:\n{code}\n  ]\n]"
    ));
    let alone = change(&source, group(0, None));
    let text = format!("bad[b])[\n    What does:\n{code}\n  ]\n");
    assert!(alone.contains(&text), "{alone}");
    let moved = change(&alone, group(0, Some("g")));
    assert!(
        moved.contains("\n  ```python\nif a:\n    x = 1\nelse:\n  y = 2\n```\n"),
        "{moved}"
    );
    for code in [
        "#raw(\"if a:\n    x = 1\", block: true)",
        "`if a:\n    x = 1`",
        "/* if a:\n    x = 1 */",
    ] {
        let source = exam(&format!(
            "#question(\"cap\", good[a], bad[b])[\n  {code}\n]"
        ));
        let moved = change(&source, group(0, Some("g")));
        assert!(
            moved.contains(&format!("bad[b])[\n    {code}\n  ]\n]")),
            "{moved}"
        );
    }
    // Some lines cannot move as much as the others.
    let list = "#question(\"cap\", good[a], bad[b])[\n- one\n  - two\n]";
    let source = exam(&format!("#element(\"h\")[\n  {list}\n]"));
    let alone = change(&source, group(0, None));
    assert!(alone.contains(list), "{alone}");
}

#[test]
fn adds_a_question_after_the_whole_element() {
    let two = "#question(\"a\")[A]\n  #question(\"b\")[B]";
    for end in ["The end.", "#v(1cm)", "// ]"] {
        let element = format!("#element(\"g\")[\n  {two}\n  {end}\n]");
        let source = exam(&format!("{element}\n#insert-group(\"g\")"));
        let add = Change::AddQuestion {
            kind: Kind::Open,
            name: "c".into(),
            group: Some("g".into()),
        };
        let added = change(&source, add);
        assert!(
            added.contains(&format!("{element}\n\n#element(\"g\")[\n  #open(\"c\"")),
            "{added}"
        );
        assert_eq!(added.matches("#insert-group").count(), 1);
    }
}

#[test]
fn a_new_group_is_printed() {
    let one = "#question(\"one\")[A]";
    let prints = |parts: &str, name: &str| {
        let moved = change(&exam(parts), group(0, Some(name)));
        let shown = moved.matches(&format!("#insert-group(\"{name}\")")).count();
        (moved, shown)
    };
    // The same name as a question, or in a comment.
    assert_eq!(prints(&format!("{one}\n#question(\"g\")[B]"), "g").1, 1);
    assert_eq!(prints(&format!("{one}\n// see (\"g\")"), "g").1, 1);
    // Already printed, by some other code.
    for code in [
        "#columns(2, insert-group(\"g\"))",
        "#for name in (\"f\", \"g\") { insert-group(name) }",
    ] {
        let (moved, shown) = prints(&format!("{one}\n{code}"), "g");
        assert_eq!(shown, 0, "{moved}");
    }
    // Its questions come before.
    let (moved, _) = prints(&format!("{one}\n#columns(2, insert-group(\"g\"))\n"), "g");
    assert!(
        moved.find("#element(\"g\")") < moved.find("#columns"),
        "{moved}"
    );
}

#[test]
fn a_group_loses_only_what_came_before() {
    let filled = "#clear-group(\"h\")\n#copy-group(\"g\", \"h\")\n#shuffle-group(\"h\")";
    let source = exam(&format!(
        "#question(\"q\")[Q]\n#element(\"g\")[\n  #question(\"r\")[R]\n]\n{filled}\n#insert-group(\"h\")"
    ));
    let moved = change(&source, group(0, Some("h")));
    let start = "#clear-group(\"h\")\n\n#element(\"h\")[\n  #question(\"q\")[Q]\n]\n#copy-group";
    assert!(moved.contains(start), "{moved}");
    // With the question that is already at the right place.
    let add = Change::AddQuestion {
        kind: Kind::Open,
        name: "s".into(),
        group: Some("h".into()),
    };
    assert_eq!(names(&change(&moved, add)), ["g/r", "h/q", "h/s"]);
}

#[test]
fn tells_where_a_part_is() {
    let source = exam("One\n#question(\"q\")[Q]\n\nTwo\n#question(\"r\")[R]");
    let (moved, part) = apply(&source, &Change::Move { part: 1, to: 2 }).unwrap();
    // The two texts are now a single one.
    assert_eq!(names(&moved), ["q", "r"]);
    assert_eq!(part, Some(1), "{moved}");
}

#[test]
fn a_comment_does_not_take_what_follows() {
    let source = exam("// note\n#question(\"q\")[Q] next");
    let removed = change(&source, Change::Remove { part: 1 });
    assert!(removed.contains("// note\n next"), "{removed}");
    let moved = change(&source, Change::Move { part: 1, to: 0 });
    assert!(
        moved.contains("#question(\"q\")[Q]\n// note\n next"),
        "{moved}"
    );
    let source = exam("a #question(\"q\")[Q] b");
    let removed = change(&source, Change::Remove { part: 1 });
    assert!(removed.contains("a  b"), "{removed}");
}

/// Every question goes to a group and back, every part moves and goes away: `apply`
/// refuses to change the others.
fn moves_everything(source: &str) {
    let parts = outline(source).parts;
    let count = questions(source).len();
    let tries = |one: Change| match apply(source, &one) {
        Ok((changed, _)) => {
            outline(&changed);
            Some(changed)
        }
        Err(Error::Shared) => None,
        Err(error) => panic!("{one:?}: {error}"),
    };
    for (index, part) in parts.iter().enumerate() {
        let is_question = matches!(part.content, Content::Question(_));
        tries(Change::Remove { part: index });
        if index > 0 {
            tries(Change::Move {
                part: index,
                to: index - 1,
            });
            tries(Change::Move {
                part: index - 1,
                to: index,
            });
        }
        if is_question {
            for name in [None, Some("a new group")] {
                let changed = tries(group(index, name)).unwrap();
                assert_eq!(questions(&changed).len(), count);
            }
        }
    }
    let groups = outline(source).groups.into_iter().map(Some).chain([None]);
    for group in groups {
        let name = "a new question".into();
        let kind = Kind::Choice;
        let added = tries(Change::AddQuestion { kind, name, group }).unwrap();
        assert_eq!(questions(&added).len(), count + 1);
    }
}

#[test]
fn moves_the_parts_of_subjects() {
    moves_everything(SOURCE);
    moves_everything(&SOURCE.replace('\n', "\r\n"));
    for file in [
        "models/fr/typst/typst.typ",
        "tests/fixtures/exam/subject.typ",
    ] {
        let path = format!("{}/../amc-latex/{file}", env!("CARGO_MANIFEST_DIR"));
        moves_everything(&std::fs::read_to_string(path).unwrap());
    }
}
