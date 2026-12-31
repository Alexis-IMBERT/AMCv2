//! Whole subjects, from LaTeX to Typst.

use amc_convert::{Conversion, Reason, convert, outcomes};

const SUBJECT: &str = r"\documentclass[12pt]{article}
\usepackage[francais,bloc,completemulti]{automultiplechoice}
\usepackage{tikz}
\newcommand{\eau}[1]{H$_2$O (#1)}
\begin{document}
\element{chimie}{
  \begin{questionmult}{eau}\bareme{b=2}
    Que dire de \eau{liquide} ?
    \begin{reponses}
      \bonne{Elle bout à $100$ °C.}\bareme{b=3}
      \mauvaise{Elle brûle.}
    \end{reponses}
  \end{questionmult}
}
\exemplaire{4}{
  \begin{tikzpicture}\draw (0,0) -- (1,1);\end{tikzpicture}
  \foreach \i in {1,...,3}{\textbf{\i} }
  \input{suite}
  \shufflegroup{chimie}\insertgroup[2]{chimie}
  \zzz{a}
}
\end{document}
";

const TRANSLATION: &str = r##"#import "amc.typ": *

#show: exam.with(
  paper: "us-letter",
  size: 12pt,
  lang: "fr",
  box: true,
  complete-multiple: true,
  copies: 4,
  indent: 1.5em,
)

#element("chimie")[
  #question("eau", multiple: true, scoring: "b=2",
    good(scoring: "b=3")[Elle bout à $100$ °C.],
    bad[Elle brûle.],
  )[
    Que dire de H$""_2$O (liquide) ?
  ]
]

#latex-figure("exam.figures.pdf", 1, 72.00pt, 9.96pt, 1.99pt)
*1* *2* *3*
Merci.
#shuffle-group("chimie")
#insert-group("chimie", count: 2)
#todo("\\zzz{a}")
"##;

/// The translation of the body of an exam with a sheet.
fn body(latex: &str) -> Conversion {
    let source = format!(
        "\\documentclass{{article}}\\usepackage[lang=EN]{{automultiplechoice}}\\parindent=0pt\n\
         \\begin{{document}}\n\\onecopy{{1}}{{\n{latex}\n}}\\end{{document}}"
    );
    let mut conversion = convert(&source, &|_| None);
    let (_, body) = conversion.typst.split_once("#show: exam").unwrap();
    let (_, body) = body.split_once("\n\n").unwrap();
    conversion.typst = body.trim().to_owned();
    conversion
}

#[test]
fn a_whole_subject() {
    let load = |name: &str| (name == "suite.tex").then(|| "Merci.".to_owned());
    let mut conversion = convert(SUBJECT, &load);
    let lines: Vec<_> = conversion
        .notes
        .iter()
        .map(|n| (n.line, n.reason))
        .collect();
    assert_eq!(lines, [(16, Reason::Figure), (20, Reason::Figure)]);

    // LaTeX has drawn the first figure, and does not know the macro of the second one.
    let source = conversion.figures_source(&[0, 1]);
    assert!(source.starts_with(SUBJECT.split("\\begin{document}").next().unwrap()));
    assert!(source.contains("\\AMCfigure{1}{%\n\\zzz{a}%\n}"));
    let log = "AMCv2-figure:0\nAMCv2-figure:0:1:72.27pt:10.0pt:2.0pt:0\n\
               AMCv2-figure:1\n! Undefined control sequence.\nAMCv2-figure:1:0:0.0pt:0.0pt:0.0pt:0\n";
    conversion.place_figures("exam.figures.pdf", &outcomes(log));
    assert_eq!(conversion.typst.trim_end(), TRANSLATION.trim_end());
    let reasons: Vec<_> = conversion.notes.iter().map(|n| n.reason).collect();
    assert_eq!(reasons, [Reason::Figure, Reason::Lost]);
}

#[test]
fn a_question_is_never_a_picture() {
    // The marks say that the figure has a question: its boxes could not be read.
    let mut conversion = body(r"\begin{unknown}\answer{1}\end{unknown}");
    let log = "AMCv2-figure:0\nAMCv2-figure:0:1:72.27pt:10.0pt:2.0pt:1\n";
    conversion.place_figures("exam.figures.pdf", &outcomes(log));
    assert!(conversion.typst.contains("#todo("), "{}", conversion.typst);
    assert_eq!(conversion.notes[0].reason, Reason::Lost);
}

#[test]
fn macros_may_come_after_the_elements_that_use_them() {
    let source = r"\documentclass{article}\usepackage{automultiplechoice}
\begin{document}
\element{a}{\later}
\def\later{Here.}
\onecopy{1}{\insertgroup{a}}
\end{document}";
    let conversion = convert(source, &|_| None);
    assert!(conversion.notes.is_empty(), "{:?}", conversion.notes);
    assert!(
        conversion.typst.contains("#element(\"a\")[Here.]"),
        "{}",
        conversion.typst
    );
}

#[test]
fn passages() {
    for (latex, typst) in [
        (r"\AMCcode{id}{8}", r#"#student-code("id", digits: 8)"#),
        (r"\namefield{\fbox{Name}}", "#name-field[#frame[Name]]"),
        (
            r"\AMCformFilter{\AMCifcategory{plain} || \AMCifcategory{open}}",
            r#"#answer-sheet(only: ("plain", "open",))"#,
        ),
        (
            r"\AMCformFilter{!(\AMCifcategory{plain} || \AMCifcategory{open})}",
            r#"#answer-sheet(except: ("plain", "open",))"#,
        ),
        (
            r"\begin{questionmultx}{n}Two?\AMCnumericChoices{2}{digits=1,sign=false}\end{questionmultx}",
            "#numeric(\"n\", 2, digits: 1, sign: false)[\n  Two?\n]",
        ),
        ("Answer: -{}2 or -3", r"Answer: \-2 or \-3"),
        (r"5\,\textdollar", "5\u{202f}\\$"),
        (
            "\\begin{SaveVerbatim}{code}\na = [1]\n\\end{SaveVerbatim}\n\\UseVerbatim{code}",
            "```\na = [1]\n```",
        ),
    ] {
        let conversion = body(latex);
        assert_eq!(conversion.typst, typst, "{latex}");
        assert!(
            conversion.notes.is_empty(),
            "{latex}: {:?}",
            conversion.notes
        );
    }
}

fn subject(class: &str, preamble: &str, body: &str) -> Conversion {
    let source = format!(
        "\\documentclass[a4paper{class}]{{article}}{preamble}\n\
         \\usepackage[box]{{automultiplechoice}}\\parindent=0pt\n\
         \\begin{{document}}\n{body}\n\\end{{document}}"
    );
    let load = |name: &str| (name == "towns.csv").then(|| "Town,Rank\nA,1\nB,2\nC,3\n".to_owned());
    convert(&source, &load)
}

#[test]
fn what_is_out_of_the_sheets_is_printed_once() {
    let latex = "First.\n\\element{g}{Text.}\n\\onecopy{3}{Sheet.}\n\\newpage\nFor the teacher.";
    let conversion = subject("", "\\AtEndDocument{End.}", latex);
    let (_, body) = conversion.typst.split_once("\n\n").unwrap();
    let (_, body) = body.split_once("\n\n").unwrap();
    assert_eq!(
        body,
        "#element(\"g\")[Text.]\n\n#before-sheets[\n  First.\n]\n\nSheet.\n\n#after-sheets[\n  \
         #pagebreak(weak: true)\n  For the teacher.\n  End.\n]\n"
    );
    assert!(conversion.notes.is_empty(), "{:?}", conversion.notes);

    let conversion = subject(
        "",
        "",
        "\\onecopy{2}{A}\nBetween.\n\\onecopy{1}{B}\n\\newpage",
    );
    assert!(
        conversion
            .typst
            .contains("#only-sheets(from: 3, to: 3)[\n  Between.\n]")
    );
    assert!(!conversion.typst.contains("after-sheets"));
}

#[test]
fn boxed_answers_are_those_of_a_question() {
    let question = |name, before, after| {
        format!(
            "\\begin{{question}}{{{name}}}Q {before}\\begin{{choices}}\\correctchoice{{a}}\
             \\end{{choices}}{after}\\end{{question}}\n"
        )
    };
    let first = question(
        "a",
        "\\begin{multicols}{2}\\AMCBoxedAnswers",
        "\\end{multicols}",
    );
    let conversion = body(&(first + &question("b", "", "")));
    let typst = &conversion.typst;
    assert!(
        typst.contains("question(\"a\", boxed: true, columns: 2, down: true,"),
        "{typst}"
    );
    assert!(typst.contains("question(\"b\",\n"), "{typst}");
    let conversion = subject("", "\\AMCBoxedAnswers", "\\onecopy{1}{}");
    assert!(conversion.typst.contains("boxed-answers: true"));
}

#[test]
fn the_look_of_the_document() {
    let french = "\\usepackage[french]{babel}";
    for (class, preamble, expected) in [
        (",twocolumn", "", "columns: 2"),
        (
            "",
            "\\AtBeginDocument{\\scriptsize}",
            "\n#set text(size: 0.7em)\n",
        ),
        ("", french, "french-lists: true"),
        (
            "",
            &*format!("{french}\\usepackage{{enumitem}}"),
            "french-lists: \"spaced\"",
        ),
    ] {
        let conversion = subject(class, preamble, "\\onecopy{1}{Text.}");
        assert!(conversion.typst.contains(expected), "{}", conversion.typst);
        assert!(conversion.notes.is_empty(), "{:?}", conversion.notes);
    }
    for preamble in [
        "\\usepackage[french]{babel}\\frenchsetup{StandardLists=true}",
        "\\usepackage[french,english]{babel}",
    ] {
        let conversion = subject("", preamble, "\\onecopy{1}{Text.}");
        assert!(!conversion.typst.contains("french-lists"), "{preamble}");
    }
}

#[test]
fn nothing_disappears_around_groups() {
    for (latex, typst) in [
        (
            "\\raggedcolumns{\n\\AMCcodeH{id}{2}\n}",
            "#student-code(\"id\", digits: 2, vertical: false)",
        ),
        (
            "\\begin{itemize}\\em \\item a \\item b\\end{itemize}",
            "- _a_\n- _b_",
        ),
        ("\\begingroup\\ttfamily a\\endgroup b", "#typewriter[a]b"),
        ("Line.\\\\\n\nParagraph.", "Line. \\\n~\n\nParagraph."),
        (
            "\\begin{itemize}[noitemsep]\\item a\\end{itemize}",
            "#[\n  #set list(spacing: 0pt)\n  - a\n]",
        ),
        (
            "\\begin{tabular}{@{}l@{}}a\\\\[2pt]\\rowcolor{gray!20}b\\\\c\\end{tabular}",
            "#tabular(columns: 1, flush: true, skips: (2pt,), stroke: none,\n  [a],\n  \
             table.cell(fill: luma(90%))[b],\n  [c],\n)",
        ),
        ("\\fontsize{8}{9}\\selectfont a", "#text(size: 0.8em)[a]"),
    ] {
        let conversion = body(latex);
        assert_eq!(conversion.typst, typst, "{latex}");
        assert!(
            conversion.notes.is_empty(),
            "{latex}: {:?}",
            conversion.notes
        );
    }
    // babel adds no space in this font.
    let conversion = subject(
        "",
        "\\usepackage[french]{babel}",
        "\\onecopy{1}{\\texttt{f(x: Int): Int;} oui; {\\tt a: b} non!}",
    );
    let expected = "#typewriter[f(x: Int): Int;] oui~; #typewriter[a: b] non~!";
    assert!(conversion.typst.contains(expected), "{}", conversion.typst);
}

#[test]
fn rows_of_a_list() {
    let latex = "\\onecopy{1}{\\begin{tabular}{lr}Town&Rank\
                 \\DTLforeach*{t}{\\town=Town,\\rank=Rank}{\
                 \\DTLiffirstrow{\\\\\\hline}{\\\\}\\DTLifoddrow{\\rowcolor{gray!20}}{}\\town&\\rank}\
                 \\end{tabular}}";
    let conversion = subject("", "\\DTLloaddb{t}{towns.csv}", latex);
    let expected = "  table.hline(y: 1, stroke: 0.4pt),\n  [Town], [Rank],\n  \
                    table.cell(fill: luma(90%))[A], table.cell(fill: luma(90%))[1],\n  [B], [2],\n";
    assert!(conversion.typst.contains(expected), "{}", conversion.typst);
    // The translation does not follow the file any more.
    let reasons: Vec<_> = conversion.notes.iter().map(|n| n.reason).collect();
    assert_eq!(reasons, [Reason::Copied]);

    let conversion = subject("", "", latex);
    assert!(conversion.typst.contains("todo("), "{}", conversion.typst);
    assert_eq!(conversion.notes[0].reason, Reason::Lost);
}

#[test]
fn titles() {
    let preamble = "\\title{Exam}\\author{A}\\date{2026}";
    let conversion = subject("", preamble, "\\onecopy{1}{\\maketitle}");
    for text in ["[Exam]", "[A]", "[2026]"] {
        assert!(conversion.typst.contains(text), "{}", conversion.typst);
    }
    assert!(conversion.notes.is_empty());
    // LaTeX does not show them either, but somebody wrote them.
    let conversion = subject("", preamble, "\\onecopy{1}{}");
    let notes: Vec<_> = conversion.notes.iter().map(|n| &*n.latex).collect();
    assert_eq!(notes, ["\\author{A}", "\\date{2026}", "\\title{Exam}"]);
}

#[test]
fn what_changes_has_a_note() {
    let source = "\\usepackage[storebox]{automultiplechoice}";
    let conversion = subject("", source, "\\onecopy{1}{\\FPrandom\\x \\x}");
    let notes: Vec<_> = conversion.notes.iter().map(|n| n.reason).collect();
    assert_eq!(notes, [Reason::Option, Reason::Random]);
}

/// `\\begin{document}` goes back to the usual letters.
#[test]
fn letters_of_the_preamble() {
    let latex = "\\onecopy{1}{Text}";
    let plain = subject("", "", latex);
    for command in ["\\scriptsize", "\\bfseries", "\\sffamily", "{\\Large\\it}"] {
        let conversion = subject("", command, latex);
        assert_eq!(conversion.notes, [], "{command}");
        assert_eq!(conversion.typst, plain.typst, "{command}");
    }
    // Unless the source has other usual letters.
    let expected = subject("", "\\AtBeginDocument{\\small}", latex).typst;
    assert_ne!(expected, plain.typst);
    for command in [
        "\\renewcommand{\\normalsize}{\\small}",
        "\\let\\normalsize\\small",
        "\\let\\normalsize=\\small",
    ] {
        assert_eq!(subject("", command, latex).typst, expected, "{command}");
    }
    for (font, reasons) in [
        ("\\sfdefault", vec![Reason::Changed]),
        ("phv", vec![Reason::Preamble]),
        ("\\rmdefault", vec![]),
    ] {
        let command = format!("\\renewcommand{{\\familydefault}}{{{font}}}");
        let notes = subject("", &command, latex).notes;
        let found: Vec<_> = notes.iter().map(|n| n.reason).collect();
        assert_eq!(found, reasons, "{font}");
    }
    let conversion = subject("", "\\unknown", latex);
    assert_eq!(conversion.notes[0].reason, Reason::Preamble);
}

#[test]
fn an_indent_ends_with_its_group() {
    let inside = "#set par(first-line-indent: 9pt)";
    let after = "#set par(first-line-indent: 0pt)";
    for latex in ["{\\parindent9pt A\n\n}B\n\nC", "{\\parindent9pt A} b\n\nC"] {
        let conversion = subject("", "", &format!("\\onecopy{{1}}{{{latex}}}"));
        let start = conversion.typst.find(inside).expect(&conversion.typst);
        let end = conversion.typst.find(after).expect(&conversion.typst);
        let last = conversion.typst.find('C').unwrap();
        assert!(start < end && end < last, "{}", conversion.typst);
    }
}

#[test]
fn the_first_line_of_a_code_is_on_the_line_of_the_text() {
    let latex = "\\onecopy{1}{\\hbox{\\vtop{\\AMCcodeH{id}{3}}} text}";
    let expected = "student-code(\"id\", digits: 3, vertical: false, top: true)";
    let conversion = subject("", "", latex);
    assert!(conversion.typst.contains(expected), "{}", conversion.typst);
}

#[test]
fn the_text_after_a_list_with_a_style() {
    for count in 1..=4 {
        let items = "\\item one\n".repeat(count);
        let latex = format!("\\begin{{itemize}}\\em\n{items}\\end{{itemize}}\nWhat comes after.");
        let typst = body(&latex).typst;
        assert!(typst.ends_with("What comes after."), "{typst}");
        assert_eq!(typst.matches("one").count(), count, "{typst}");
    }
}

#[test]
fn spaces_where_latex_drops_or_moves_them() {
    assert_eq!(body("a\\\\\n\\hspace{2em}b").typst, "a \\\nb");
    assert_eq!(body("a\\\\\\hskip 2em b").typst, "a \\\nb");
    assert!(body("a\\\\\n\\hspace*{2em}b").typst.contains("#h(2em)b"));
    // Both rows of dots are on the same line.
    let dots = "\\vspace*{1cm}\\dotfill\n";
    let typst = body(&dots.repeat(2)).typst;
    assert!(typst.contains("#name-dots#name-dots"), "{typst}");
    let typst = body(&format!("{dots}\n{dots}")).typst;
    assert!(!typst.contains("#name-dots#name-dots"), "{typst}");
}

/// Without optimization, the program needs more stack than a test has.
#[test]
fn deep_sources() {
    let thread = std::thread::Builder::new().stack_size(64 << 20);
    let test = thread.spawn(what_is_too_deep_is_reported);
    test.unwrap().join().unwrap();
}

fn what_is_too_deep_is_reported() {
    let around = |open: &str, close: &str, n| format!("{}x{}", open.repeat(n), close.repeat(n));
    for (open, close) in [
        ("{", "}"),
        ("\\textbf{", "}"),
        ("\\begin{center}", "\\end{center}"),
        ("\\begin{itemize}\\item ", "\\end{itemize}"),
    ] {
        let notes = |n| body(&format!("{{{}}} after", around(open, close, n)));
        let lost = |c: &amc_convert::Conversion| c.notes.iter().any(|n| n.reason == Reason::Lost);
        assert!(!lost(&notes(30)), "{open}");
        let deep = notes(2000);
        assert!(lost(&deep), "{open}");
        assert!(deep.typst.ends_with("after"), "{open}");
    }
    for (open, close) in [
        ("{", "}"),
        ("\\frac{", "}{2}"),
        ("\\sqrt", ""),
        ("x^{", "}"),
        ("\\left(", "\\right)"),
        ("\\bf ", ""),
        ("1 \\over ", ""),
    ] {
        let formula = |n| body(&format!("${}$ after", around(open, close, n)));
        assert_eq!(formula(2000).figures.len(), 1, "{open}");
        assert!(formula(2000).typst.ends_with("after"), "{open}");
    }
}

#[test]
fn a_switch_ends_where_another_one_replaces_it() {
    let red = "#text(fill: rgb(\"#ff0000\"))[b]";
    for (latex, typst) in [
        (r"a {\bf b \it c} d", "a *b* _c_ d".to_owned()),
        (r"a {\bfseries b \itshape c} d", "a *b _c_* d".into()),
        (r"a {\bfseries b \mdseries c} d", "a *b* c d".into()),
        (r"a {\em b \em c} d", "a _b_ c d".into()),
        (r"a {\itshape b \slshape c} d", "a _b_ _c_ d".into()),
        (
            r"a {\bfseries b \itshape c \normalfont d} e",
            "a *b _c_* d e".into(),
        ),
        // What is inside goes on.
        (
            r"a {\bfseries\itshape b \mdseries c} d",
            "a *_b_* _c_ d".into(),
        ),
        (
            r"a {\color{red}b \color{black}c} d",
            format!("a {red} #text(fill: black)[c] d"),
        ),
        // Not beyond the group.
        (r"a {\em b {\em c} d} e", "a #emph[b _c_ d] e".into()),
        (
            r"a {\small b \normalsize c \small d} e",
            "a #text(size: 0.9em)[b] c #text(size: 0.9em)[d] e".into(),
        ),
        // The font of the text, in a group whose font is another one.
        (r"{\bf a {\rm b} c}", "*a #strong(delta: -300)[b] c*".into()),
        (r"\textit{a \textup{b} c}", "#emph[a _b_ c]".into()),
        (
            r"\textbf{a \textnormal{b}}",
            "*a #strong(delta: -300)[b]*".into(),
        ),
        // Typst would cancel an emphasis in another one.
        (
            r"{\it a {\it b} \textit{c} \emph{d}}",
            "#emph[a b c _d_]".into(),
        ),
    ] {
        assert_eq!(body(latex).typst, typst, "{latex}");
    }
    let many =
        r"\small a \color{red}b \normalsize c \color{black}\bfseries d \mdseries ".repeat(500);
    let conversion = body(&format!("{{{many}}}"));
    assert!(conversion.notes.is_empty(), "{:?}", conversion.notes);
    let depth = conversion.typst.chars().scan(0, |depth, c| {
        *depth += i32::from(c == '[') - i32::from(c == ']');
        Some(*depth)
    });
    assert!(depth.max() < Some(5));
}

#[test]
fn vertical_spaces_are_those_of_latex() {
    for (latex, typst) in [
        // A box of one line loses them, unless it holds paragraphs.
        (r"\fbox{\vspace*{3mm}a\vspace{1cm}}", "#frame[a]"),
        (r"a\vspace{2mm}\\b", "a\n#v(2mm)\nb"),
        ("a\n\\begin{center}b\\end{center}", "a\n#centered[b]"),
        (
            "a\n\n\\begin{center}b\\end{center}",
            "a\n\n#centered(space: 1em)[b]",
        ),
        (r"\hrule", "#separator"),
    ] {
        assert_eq!(body(latex).typst, typst, "{latex}");
    }
    for command in [
        r"\framebox[3cm]",
        r"\makebox[3cm][l]",
        r"\colorbox{red}",
        r"\fcolorbox{red}{blue}",
    ] {
        let typst = body(&format!(r"{command}{{\vspace{{3mm}}a}}")).typst;
        assert!(typst.contains("a]") && !typst.contains("#v("), "{typst}");
    }
    let nested = body(r"\fbox{\begin{minipage}{5cm}a\vspace{1cm}\end{minipage}}").typst;
    assert!(nested.contains("#v(1cm)"), "{nested}");
}
