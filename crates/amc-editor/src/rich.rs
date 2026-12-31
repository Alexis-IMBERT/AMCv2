//! Texts with bold letters, formulas and passages of code.

use serde::{Deserialize, Serialize};
use typst_syntax::{SyntaxKind, SyntaxNode, ast, link_prefix, parse};

/// A piece of a text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Piece {
    /// The end of a line next to some code is kept, as it can end this code.
    /// Elsewhere, it is a space.
    Text {
        text: String,
        #[serde(default)]
        bold: bool,
        #[serde(default)]
        italic: bool,
    },
    /// A formula, without its dollars.
    Math {
        code: String,
        display: bool,
        #[serde(default)]
        bold: bool,
        #[serde(default)]
        italic: bool,
    },
    /// Something that is shown as it is written, such as `#image("map.png")`.
    Code {
        code: String,
        #[serde(default)]
        bold: bool,
        #[serde(default)]
        italic: bool,
    },
    Break,
    Paragraph,
}

impl Piece {
    pub fn text(text: impl Into<String>) -> Self {
        Self::styled(text, false, false)
    }

    fn styled(text: impl Into<String>, bold: bool, italic: bool) -> Self {
        Self::Text {
            text: text.into(),
            bold,
            italic,
        }
    }

    pub fn code(code: impl Into<String>) -> Self {
        Self::Code {
            code: code.into(),
            bold: false,
            italic: false,
        }
    }

    /// Whether it is bold, and in italics. None for a break, which has no style.
    fn style(&self) -> Option<Style> {
        match self {
            Self::Text { bold, italic, .. }
            | Self::Math { bold, italic, .. }
            | Self::Code { bold, italic, .. } => Some((*bold, *italic)),
            Self::Break | Self::Paragraph => None,
        }
    }

    fn with_style(mut self, style: Style) -> Self {
        if let Self::Text { bold, italic, .. }
        | Self::Math { bold, italic, .. }
        | Self::Code { bold, italic, .. } = &mut self
        {
            (*bold, *italic) = style;
        }
        self
    }
}

/// Bold, and italic.
type Style = (bool, bool);
const PLAIN: Style = (false, false);

/// Reads the nodes of some markup.
pub(crate) fn read<'a>(nodes: impl IntoIterator<Item = &'a SyntaxNode>) -> Vec<Piece> {
    let mut pieces = Vec::new();
    collect(nodes, PLAIN, &mut pieces);
    tidy(pieces)
}

fn collect<'a>(
    nodes: impl IntoIterator<Item = &'a SyntaxNode>,
    style: Style,
    pieces: &mut Vec<Piece>,
) {
    let mut nodes = nodes.into_iter().peekable();
    while let Some(node) = nodes.next() {
        if node.kind() == SyntaxKind::Hash
            && let Some(code) = nodes.next()
        {
            if let Some((body, more)) = style_call(code) {
                collect(body.children(), join(style, more), pieces);
            } else {
                let code = format!("#{}", code.full_text());
                pieces.push(Piece::code(code).with_style(style));
            }
            if nodes
                .peek()
                .is_some_and(|n| n.kind() == SyntaxKind::Semicolon)
            {
                nodes.next();
            }
            continue;
        }
        let source = node.full_text();
        let text = |text: String| Piece::text(text);
        let piece = match node.kind() {
            SyntaxKind::Strong | SyntaxKind::Emph => {
                let is_strong = node.kind() == SyntaxKind::Strong;
                if let Some(body) = node.children().find(|n| n.kind() == SyntaxKind::Markup) {
                    let style = join(style, (is_strong, !is_strong));
                    collect(body.children(), style, pieces);
                }
                continue;
            }
            SyntaxKind::Text | SyntaxKind::SmartQuote | SyntaxKind::Link | SyntaxKind::Colon => {
                text(source.into())
            }
            SyntaxKind::Space if source.contains(['\n', '\r']) => text("\n".into()),
            SyntaxKind::Space => text(" ".into()),
            SyntaxKind::Escape => match node.cast::<ast::Escape>() {
                Some(escape) => text(escape.get().into()),
                None => Piece::code(source),
            },
            SyntaxKind::Shorthand => match node.cast::<ast::Shorthand>() {
                Some(shorthand) => text(shorthand.get().into()),
                None => Piece::code(source),
            },
            SyntaxKind::Linebreak => Piece::Break,
            SyntaxKind::Parbreak => Piece::Paragraph,
            SyntaxKind::Equation => Piece::Math {
                code: source.trim_matches('$').trim().to_owned(),
                display: node.cast::<ast::Equation>().is_some_and(|e| e.block()),
                bold: false,
                italic: false,
            },
            _ => Piece::code(source),
        };
        pieces.push(piece.with_style(style));
    }
}

fn join(a: Style, b: Style) -> Style {
    (a.0 || b.0, a.1 || b.1)
}

/// The content of `#strong[…]` or `#emph[…]`, and its style.
fn style_call(node: &SyntaxNode) -> Option<(&SyntaxNode, Style)> {
    let call = node.cast::<ast::FuncCall>()?;
    let ast::Expr::Ident(name) = call.callee() else {
        return None;
    };
    let style = match name.as_str() {
        "strong" => (true, false),
        "emph" => (false, true),
        _ => return None,
    };
    let [ast::Arg::Pos(ast::Expr::ContentBlock(block))] =
        call.args().items().collect::<Vec<_>>()[..]
    else {
        return None;
    };
    use ast::AstNode;
    Some((block.body().to_untyped(), style))
}

/// Joins the texts, and leaves one space where there are several ones.
pub(crate) fn tidy(pieces: Vec<Piece>) -> Vec<Piece> {
    let mut tidy: Vec<Piece> = Vec::new();
    // Letters with the same style, first with all their spaces.
    for piece in pieces {
        if let Piece::Text { text, bold, italic } = &piece {
            if text.is_empty() {
                continue;
            }
            if let Some(Piece::Text {
                text: last,
                bold: b,
                italic: i,
            }) = tidy.last_mut()
                && (*b, *i) == (*bold, *italic)
            {
                last.push_str(text);
                continue;
            }
        }
        tidy.push(piece);
    }
    let mut result: Vec<Piece> = Vec::new();
    let mut space: Option<char> = None;
    let mut after_break = true;
    for piece in tidy {
        let is_code = matches!(piece, Piece::Code { .. });
        match piece {
            Piece::Text { text, bold, italic } => {
                let mut inside = String::new();
                for c in text.chars() {
                    if c != '\u{a0}' && c.is_whitespace() {
                        let is_end = c == '\n' || c == '\r';
                        space = Some(if is_end { '\n' } else { space.unwrap_or(' ') });
                        continue;
                    }
                    if let Some(space) = space.take().filter(|_| !after_break) {
                        let near_code =
                            inside.is_empty() && matches!(result.last(), Some(Piece::Code { .. }));
                        let space = if near_code { space } else { ' ' };
                        if inside.is_empty() {
                            push(&mut result, space, false, false);
                        } else {
                            inside.push(space);
                        }
                    }
                    after_break = false;
                    inside.push(c);
                }
                if !inside.is_empty() {
                    match result.last_mut() {
                        Some(Piece::Text {
                            text,
                            bold: b,
                            italic: i,
                        }) if (*b, *i) == (bold, italic) => text.push_str(&inside),
                        _ => result.push(Piece::styled(inside, bold, italic)),
                    }
                }
            }
            Piece::Break | Piece::Paragraph => {
                space = None;
                // A line break after the end of a paragraph would do nothing.
                if piece == Piece::Paragraph {
                    while matches!(result.last(), Some(Piece::Break | Piece::Paragraph)) {
                        result.pop();
                    }
                    if result.is_empty() {
                        continue;
                    }
                }
                after_break = true;
                result.push(piece);
            }
            Piece::Math { .. } | Piece::Code { .. } => {
                if let Some(space) = space.take().filter(|_| !after_break) {
                    let near_code = is_code || matches!(result.last(), Some(Piece::Code { .. }));
                    push(
                        &mut result,
                        if near_code { space } else { ' ' },
                        false,
                        false,
                    );
                }
                after_break = false;
                result.push(piece);
            }
        }
    }
    while matches!(result.last(), Some(Piece::Break | Piece::Paragraph)) {
        result.pop();
    }
    result
}

fn push(pieces: &mut Vec<Piece>, c: char, bold: bool, italic: bool) {
    match pieces.last_mut() {
        Some(Piece::Text {
            text,
            bold: b,
            italic: i,
        }) if (*b, *i) == (bold, italic) => text.push(c),
        _ => pieces.push(Piece::styled(c, bold, italic)),
    }
}

/// Typst markup that is read as these pieces, or None if some code cannot be there.
///
/// `indent` starts the new lines. With `is_straight`, the quotes are not those of
/// the language.
pub(crate) fn write(pieces: &[Piece], indent: &str, is_straight: bool) -> Option<String> {
    let pieces = on_lines(tidy(pieces.to_vec()));
    [false, true].into_iter().find_map(|with_functions| {
        let out = write_with(
            &pieces,
            Manner {
                indent,
                is_straight,
                with_functions,
            },
        );
        let root = parse(&out);
        let is_same = || read(root.children()) == pieces;
        (!root.diagnosis().errors && is_same()).then_some(out)
    })
}

/// Puts the titles, the items of lists and the comments on their own lines.
fn on_lines(pieces: Vec<Piece>) -> Vec<Piece> {
    let is_line = |piece: &Piece| {
        let starts = |c: char| "=-+/".contains(c) || c.is_ascii_digit();
        matches!(piece, Piece::Code { code, .. } if code.starts_with(starts) && !code.starts_with("/*"))
    };
    let mut lines: Vec<Piece> = Vec::new();
    for piece in pieces {
        let after_line = lines.last().is_some_and(is_line);
        let is_end = matches!(piece, Piece::Break | Piece::Paragraph);
        let starts_line = matches!(&piece, Piece::Text { text, .. } if text.starts_with('\n'));
        let is_comment = matches!(&piece, Piece::Code { code, .. } if code.starts_with("//"));
        let ends_line = match lines.last() {
            None | Some(Piece::Break | Piece::Paragraph) => true,
            Some(Piece::Text { text, .. }) => text.ends_with('\n'),
            Some(_) => false,
        };
        let before_line = is_line(&piece) && !is_comment && !ends_line;
        if after_line && !is_end && !starts_line || before_line {
            lines.push(Piece::text("\n"));
        }
        lines.push(piece);
    }
    tidy(lines)
}

/// How to write, besides the pieces.
#[derive(Clone, Copy)]
struct Manner<'a> {
    indent: &'a str,
    is_straight: bool,
    /// Writes `#strong[…]` rather than `*…*`, which letters around it could change.
    with_functions: bool,
}

/// The last piece of the run that starts at `start`: pieces with the same style, and
/// what is between them.
fn run_end(pieces: &[Piece], start: usize) -> usize {
    let style = pieces[start].style();
    let is_space =
        |piece: &Piece| matches!(piece, Piece::Text { text, .. } if text.trim().is_empty());
    let mut end = start;
    for (index, piece) in pieces.iter().enumerate().skip(start + 1) {
        if piece.style() == style {
            end = index;
        } else if !is_space(piece) && *piece != Piece::Break {
            break;
        }
    }
    end
}

fn write_with(pieces: &[Piece], manner: Manner) -> String {
    let mut runs = Vec::new();
    let mut start = 0;
    while start < pieces.len() {
        let styled = pieces[start].style().is_some_and(|style| style != PLAIN);
        let end = if styled {
            run_end(pieces, start)
        } else {
            start
        };
        runs.push(start..=end);
        start = end + 1;
    }
    // From the end: some code depends on what follows it.
    let mut out = String::new();
    for run in runs.into_iter().rev() {
        let previous = run.start().checked_sub(1).map(|index| &pieces[index]);
        let first = &pieces[*run.start()];
        let (bold, italic) = first.style().unwrap_or(PLAIN);
        let written = if bold || italic {
            let plain: Vec<_> = pieces[run]
                .iter()
                .map(|piece| piece.clone().with_style(PLAIN))
                .collect();
            let mut inside = write_with(&plain, manner);
            for (is_there, mark, name) in [(italic, '_', "emph"), (bold, '*', "strong")] {
                if is_there && manner.with_functions {
                    inside = format!("#{name}[{inside}]");
                } else if is_there {
                    inside = format!("{mark}{inside}{mark}");
                }
            }
            if manner.with_functions {
                end_code(inside, &out)
            } else {
                inside
            }
        } else {
            write_piece(first, previous, &out, manner)
        };
        out.insert_str(0, &written);
    }
    out
}

/// A piece without style, before what is in `next`.
fn write_piece(piece: &Piece, previous: Option<&Piece>, next: &str, manner: Manner) -> String {
    let indent = manner.indent;
    match piece {
        Piece::Text { text, .. } => {
            // Some code may end its line.
            let is_line_start = !matches!(previous, Some(Piece::Text { .. } | Piece::Math { .. }));
            let text = escaped(text, is_line_start, manner.is_straight);
            text.replace('\n', &format!("\n{indent}"))
        }
        Piece::Math { code, display, .. } => {
            let code = code.trim();
            if *display {
                format!("$ {code} $")
            } else {
                format!("${code}$")
            }
        }
        Piece::Code { code, .. } if code.starts_with('#') => end_code(code.clone(), next),
        Piece::Code { code, .. } => code.clone(),
        Piece::Break => format!("\\\n{indent}"),
        Piece::Paragraph => format!("\n\n{indent}"),
    }
}

/// Adds a semicolon if what follows would continue the code.
fn end_code(code: String, next: &str) -> String {
    let alone = parse(&code);
    let together = parse(&format!("{code}{next}"));
    let mut expected = alone.children();
    let mut found = together.children();
    let is_ended = loop {
        match (expected.next(), found.next()) {
            (None, _) => break true,
            (Some(a), Some(b)) if a.full_text() == b.full_text() => {}
            _ => break false,
        }
    };
    let more_errors = together.diagnosis().errors && !parse(next).diagnosis().errors;
    if next.is_empty() || is_ended && !more_errors {
        code
    } else {
        code + ";"
    }
}

/// Escapes what would mean something in Typst.
fn escaped(text: &str, is_start: bool, is_straight: bool) -> String {
    let mut out = String::new();
    let mut line_start = is_start;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if rest.starts_with("http://") || rest.starts_with("https://") {
            let (link, is_balanced) = link_prefix(rest);
            if is_balanced {
                out.push_str(link);
                rest = &rest[link.len()..];
                line_start = false;
                continue;
            }
        }
        rest = &rest[c.len_utf8()..];
        let next = rest.chars().next();
        let ends = next.is_none_or(char::is_whitespace);
        let escape = match c {
            '\\' | '#' | '*' | '_' | '$' | '<' | '@' | '[' | ']' | '~' | '`' => true,
            '/' => matches!(next, Some('/' | '*')) || line_start,
            '=' | '+' => line_start,
            // The item of a list, a longer dash, a soft hyphen or a minus sign.
            '-' => {
                line_start && ends
                    || matches!(next, Some('-' | '?'))
                    || next.is_some_and(char::is_numeric)
            }
            '.' if rest.starts_with("..") => true,
            '"' | '\'' => is_straight,
            '.' => {
                let line = out.rsplit('\n').next().unwrap_or_default().trim();
                ends && !line.is_empty() && line.bytes().all(|b| b.is_ascii_digit())
            }
            _ => false,
        };
        if escape {
            out.push('\\');
        }
        match c {
            '\u{a0}' => out.push('~'),
            '\u{ad}' => out.push_str("-?"),
            c => out.push(c),
        }
        line_start = c == '\n' || line_start && c == ' ';
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Piece, read};

    fn write(pieces: &[Piece]) -> Option<String> {
        super::write(pieces, "", false)
    }

    fn pieces(source: &str) -> Vec<Piece> {
        read(typst_syntax::parse(source).children())
    }

    #[test]
    fn what_is_typed_is_what_is_shown() {
        for text in [
            "100 % #1 $5 a*b*c _x_ <a> @b [c] \\ `d` ~ \"e\"",
            "= not a title",
            "- not a list",
            "+ 1",
            "1. first",
            "12.",
            "/ term: no",
            "// not a comment /* neither */",
            "see http://example.org/a_b, or https://example.org/(",
            "http://",
            "-1, a-1, 3 -- 4 --- 5... end",
            "l'eau, « ici » : non\u{a0}!",
            "a-?b",
            "…",
        ] {
            let written = write(&[Piece::text(text)]).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(
                pieces(&written),
                super::tidy(vec![Piece::text(text)]),
                "{written}"
            );
        }
    }

    #[test]
    fn styles() {
        let bold = |text| Piece::styled(text, true, false);
        let both = |text| Piece::styled(text, true, true);
        assert_eq!(
            write(&[Piece::text("a "), bold("b "), Piece::text("c")]).unwrap(),
            "a *b* c"
        );
        // In the middle of a word.
        assert_eq!(
            write(&[Piece::text("un"), bold("do"), Piece::text("(ing)")]).unwrap(),
            "un#strong[do];(ing)"
        );
        for all in [
            vec![bold("a"), both("b"), Piece::styled("c", false, true)],
            vec![both("a * b"), Piece::text(".5")],
        ] {
            assert_eq!(pieces(&write(&all).unwrap()), all);
        }
        assert_eq!(pieces("*a _b_* #strong[c]d"), {
            let space = Piece::text(" ");
            vec![
                bold("a"),
                space.clone(),
                both("b"),
                space,
                bold("c"),
                Piece::text("d"),
            ]
        });
    }

    #[test]
    fn styles_with_code() {
        for source in [
            "_The symbol #multiple-symbol is here, $x$ too._",
            "*a\\\nb* c",
            "#emph[a #x]b",
        ] {
            let read = pieces(source);
            assert_eq!(write(&read).as_deref(), Some(source), "{read:?}");
        }
        // Each paragraph has its style, and `x_` would be another name.
        let two = pieces("#emph[a #x\n\nb]");
        assert_eq!(write(&two).unwrap(), "#emph[a #x]\n\n#emph[b]");
    }

    #[test]
    fn code_stays_as_it_is() {
        for source in [
            "*Exam* #h(1fr) #name-field[Name]\n#v(1em)\nText.",
            "#let x = 1\n#let y = 2\nIt is #x.",
            "Before\n- one\n- two *b*\nafter",
            "= Title\nText\n\n== Other",
            "The area $x^2$ of\\\n$ integral x $",
            "a // comment\nb /* c */ d",
            "#x;.b and #y;(z)",
            "#if x [a] else [b] @ref <label> `raw #x`",
            "*bold with $x$ and #y*",
        ] {
            let read = pieces(source);
            let written = write(&read).unwrap_or_else(|| panic!("{read:?}"));
            assert_eq!(pieces(&written), read, "{written}");
            // Nothing is lost.
            let words = |text: &str| text.split_whitespace().collect::<String>();
            assert_eq!(words(&written), words(source));
        }
    }

    #[test]
    fn code_ends_where_it_did() {
        let code = |code: &str| Piece::code(code);
        let after = |first: &str, text| write(&[code(first), Piece::text(text)]).unwrap();
        assert_eq!(after("#x", " (a)"), "#x (a)");
        assert_eq!(after("#x", "(a)"), "#x;(a)");
        assert_eq!(after("#x", ".b"), "#x;.b");
        assert_eq!(after("#x", "b"), "#x;b");
        assert_eq!(after("#let x = 1", " b"), "#let x = 1; b");
        assert_eq!(after("#if x [a]", " else [b]"), "#if x [a]; else \\[b\\]");
        assert_eq!(after("- one", "two"), "- one\ntwo");
        // It would take what follows.
        assert_eq!(write(&[code("#f("), Piece::text("a")]), None);
        assert_eq!(write(&[code("#x]"), Piece::text("a")]), None);
        assert_eq!(write(&[code("/* a"), Piece::text("a")]), None);
        let math = Piece::Math {
            code: "x$ y".into(),
            display: false,
            bold: false,
            italic: false,
        };
        assert_eq!(write(&[math]), None);
    }

    #[test]
    fn spaces() {
        let text = "  a  b\nc ";
        assert_eq!(write(&[Piece::text(text)]).unwrap(), "a b c");
        let lines = [
            Piece::text("a"),
            Piece::Break,
            Piece::text("- b"),
            Piece::Paragraph,
            Piece::Paragraph,
            Piece::text("= c"),
            Piece::Paragraph,
        ];
        assert_eq!(write(&lines).unwrap(), "a\\\n\\- b\n\n\\= c");
        assert_eq!(write(&[]).unwrap(), "");
    }
}
