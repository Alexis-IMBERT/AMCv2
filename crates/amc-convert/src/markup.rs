//! Typst markup in the making.

#[derive(Debug, Default, Clone)]
pub struct Markup {
    pub out: String,
    /// The last thing is code: some characters would continue it.
    after_code: bool,
    /// Where the last `*…*` or `_…_` starts.
    mark: Option<usize>,
}

impl Markup {
    pub fn is_empty(&self) -> bool {
        self.out.trim().is_empty()
    }

    fn is_line_start(&self) -> bool {
        let line = self.out.rsplit('\n').next().unwrap_or("");
        line.trim().is_empty()
    }

    fn end_code(&mut self, next: Option<char>) {
        if self.after_code && next.is_some_and(|c| "([.;".contains(c)) {
            self.out.push(';');
        }
        self.after_code = false;
    }

    /// A character of the text, escaped where it would mean something in Typst.
    pub fn char(&mut self, c: char, next: Option<char>) {
        self.end_code(Some(c));
        let previous = self.out.chars().last();
        if c.is_alphanumeric()
            && let Some(start) = self.mark.take()
        {
            let inside = self.out.split_off(start);
            let function = if inside.starts_with('*') {
                "strong"
            } else {
                "emph"
            };
            self.out += &format!("#{function}[{}]", &inside[1..inside.len() - 1]);
        }
        self.mark = None;
        let is_followed_by_space = next.is_none_or(char::is_whitespace);
        let escape = match c {
            '\\' | '#' | '*' | '_' | '$' | '<' | '@' | '[' | ']' | '"' | '~' => true,
            '/' => {
                matches!(previous, Some('/'))
                    || next == Some('*')
                    || self.is_line_start() && is_followed_by_space
            }
            '=' | '-' | '+' if self.is_line_start() && (is_followed_by_space || c == '=') => true,
            // Typst would show a minus sign.
            '-' if next.is_some_and(|c| c.is_ascii_digit()) => true,
            // Followed by an empty group, as in `-{}2`.
            '-' if next.is_none() && !previous.is_some_and(char::is_alphabetic) => true,
            '.' | ')' => {
                let line = self.out.rsplit('\n').next().unwrap_or("").trim();
                is_followed_by_space && !line.is_empty() && line.chars().all(|c| c.is_ascii_digit())
            }
            _ => false,
        };
        if escape {
            self.out.push('\\');
        }
        self.out.push(match c {
            '\'' if !previous.is_some_and(char::is_alphabetic) => '’',
            '`' => '‘',
            c => c,
        });
    }

    pub fn str(&mut self, text: &str) {
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\u{a0}' => self.space_char('~'),
                ' ' => self.space(false),
                c => self.char(c, chars.peek().copied()),
            }
        }
    }

    pub fn space_char(&mut self, c: char) {
        self.after_code = false;
        self.mark = None;
        self.out.push(c);
    }

    pub fn space(&mut self, is_line_end: bool) {
        self.after_code = false;
        self.mark = None;
        if is_line_end {
            self.line();
        } else if !self.out.ends_with([' ', '\n']) {
            self.out.push(' ');
        }
    }

    /// What comes next is a box, which LaTeX puts at the margin when it starts a
    /// paragraph.
    pub fn at_margin(&mut self) {
        let line = self
            .out
            .strip_suffix('\n')
            .map(|out| out.rsplit('\n').next());
        let starts = |start| line.flatten().is_some_and(|line| line.starts_with(start));
        if self.out.ends_with("\n\n") || starts("#answer-sheet-start") || starts("#v(") {
            self.code("no-indent");
        }
    }

    /// Goes to a new line, which is a space in Typst.
    pub fn line(&mut self) {
        self.after_code = false;
        self.mark = None;
        while self.out.ends_with(' ') {
            self.out.pop();
        }
        if !self.out.is_empty() && !self.out.ends_with('\n') {
            self.out.push('\n');
        }
    }

    pub fn paragraph(&mut self) {
        self.line();
        if !self.out.is_empty() && !self.out.ends_with("\n\n") {
            self.out.push('\n');
        }
    }

    /// Code in a line, without its `#`.
    pub fn code(&mut self, code: &str) {
        self.end_code(None);
        self.mark = None;
        self.out.push('#');
        self.out += code;
        self.after_code = true;
    }

    /// Code on its own lines.
    pub fn block(&mut self, code: &str) {
        self.line();
        self.code(code);
        self.line();
    }

    /// Markup that is already made.
    pub fn markup(&mut self, markup: &str) {
        let inside = markup.trim_matches(' ');
        if inside.len() < markup.len() && is_marked(inside) {
            if markup.starts_with(' ') {
                self.space(false);
            }
            self.markup(inside);
            if markup.ends_with(' ') {
                self.space(false);
            }
            return;
        }
        let first = markup.chars().next();
        self.end_code(first);
        let is_mark = is_marked(markup);
        if is_mark && self.out.chars().last().is_some_and(char::is_alphanumeric) {
            let function = if markup.starts_with('*') {
                "strong"
            } else {
                "emph"
            };
            self.code(&format!("{function}[{}]", &markup[1..markup.len() - 1]));
            return;
        }
        self.mark = is_mark.then_some(self.out.len());
        self.out += markup;
    }

    pub fn formula(&mut self, formula: &str) {
        self.after_code = false;
        self.mark = None;
        self.out += formula;
    }

    pub fn trim_spaces(&mut self) {
        while self.out.ends_with(' ') {
            self.out.pop();
        }
    }

    pub fn trim_end(&mut self) {
        let len = self.out.trim_end().len();
        self.out.truncate(len);
    }
}

/// Whether this is only `*…*` or `_…_`.
fn is_marked(markup: &str) -> bool {
    let Some(mark) = markup.chars().next().filter(|c| "*_".contains(*c)) else {
        return false;
    };
    let mut escaped = false;
    let end = markup.char_indices().skip(1).find(|(_, c)| {
        let found = *c == mark && !escaped;
        escaped = *c == '\\' && !escaped;
        found
    });
    end.is_some_and(|(i, _)| i + 1 == markup.len())
}

/// `[…]`, on several lines if the markup has several ones.
pub fn content(markup: &str) -> String {
    if markup.contains('\n') {
        return format!("[\n{}\n]", indent(markup.trim_matches('\n').trim_end()));
    }
    format!("[{}]", markup.trim())
}

pub fn indent(text: &str) -> String {
    let lines: Vec<_> = text
        .lines()
        .map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!("  {line}")
            }
        })
        .collect();
    lines.join("\n")
}

/// Puts a function around markup, and leaves the spaces outside.
pub fn wrap(markup: &str, function: &str) -> String {
    let inside = markup.trim();
    if inside.is_empty() {
        return markup.to_owned();
    }
    let start = &markup[..markup.len() - markup.trim_start().len()];
    let end = &markup[markup.trim_end().len()..];
    let mark = match function {
        "strong" => Some('*'),
        "emph" => Some('_'),
        _ => None,
    };
    if let Some(mark) = mark {
        let text = format!("{mark}{inside}{mark}");
        if is_marked(&text) && !inside.contains("\n\n") && !inside.starts_with([' ', '#']) {
            return format!("{start}{text}{end}");
        }
    }
    let is_start = start.is_empty() || start.ends_with([' ', '\n']);
    debug_assert!(is_start);
    let content = if inside.contains("\n") {
        content(inside)
    } else {
        format!("[{inside}]")
    };
    format!("{start}#{function}{content}{end}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(source: &str) -> String {
        let mut markup = Markup::default();
        markup.str(source);
        markup.out
    }

    #[test]
    fn special_characters_are_escaped() {
        assert_eq!(text("a_b #1 *x* [c]"), "a\\_b \\#1 \\*x\\* \\[c\\]");
        assert_eq!(text("- a"), "\\- a");
        assert_eq!(text("a - b"), "a - b");
        assert_eq!(text("1. a"), "1\\. a");
        assert_eq!(text("http://x"), "http:/\\/x");
        assert_eq!(text("l'eau"), "l'eau");
    }

    #[test]
    fn marks_do_not_touch_letters() {
        let mut markup = Markup::default();
        markup.markup("*a*");
        markup.char('b', None);
        assert_eq!(markup.out, "#strong[a]b");
        let mut markup = Markup::default();
        markup.char('b', None);
        markup.markup(&wrap("a ", "strong"));
        assert_eq!(markup.out, "b#strong[a] ");
    }

    #[test]
    fn code_does_not_take_the_text_after_it() {
        let mut markup = Markup::default();
        markup.code("h(1fr)");
        markup.char('(', None);
        assert_eq!(markup.out, "#h(1fr);(");
    }
}
