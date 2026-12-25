//! Tokens of a LaTeX source.

use std::fmt::Write;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tok {
    /// A command, without its backslash.
    Cmd(String),
    Char(char),
    Open,
    Close,
    /// `$`, or `$$` when true.
    Dollar(bool),
    /// Spaces; true when they contain the end of a line.
    Space(bool),
    Par,
    Param(u8),
    /// A comment that has its own line.
    Comment(String),
    /// Text of `\verb` and `\lstinline`.
    Verb(String),
    /// An environment whose text is not LaTeX, with all its text.
    Raw(String, String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub tok: Tok,
    pub line: u32,
}

/// Environments that are not made of usual tokens, or that LaTeX must draw.
const RAW: &[&str] = &[
    "verbatim",
    "verbatim*",
    "Verbatim",
    "SaveVerbatim",
    "lstlisting",
    "minted",
    "comment",
    "tikzpicture",
    "pspicture",
    "circuitikz",
    "asy",
    "pycode",
    "filecontents",
    "filecontents*",
    "alltt",
    "algorithm",
    "algorithmic",
    "luacode",
    "luacode*",
    "tikzcd",
    "axis",
];

pub fn tokens(source: &str, line: u32, more_raw: &[String]) -> Vec<Token> {
    let mut lexer = Lexer {
        rest: source.chars().collect(),
        at: 0,
        line,
        letters_at: false,
        out: vec![],
    };
    lexer.run(more_raw);
    lexer.out
}

struct Lexer {
    rest: Vec<char>,
    at: usize,
    line: u32,
    letters_at: bool,
    out: Vec<Token>,
}

impl Lexer {
    fn peek(&self) -> Option<char> {
        self.rest.get(self.at).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at += 1;
        if c == '\n' {
            self.line += 1;
        }
        Some(c)
    }

    fn push(&mut self, tok: Tok, line: u32) {
        self.out.push(Token { tok, line });
    }

    fn starts_with(&self, text: &str) -> bool {
        text.chars()
            .enumerate()
            .all(|(i, c)| self.rest.get(self.at + i) == Some(&c))
    }

    /// Reads up to `end`, which is dropped. Without it, reads everything.
    fn until(&mut self, end: &str) -> String {
        let mut text = String::new();
        while self.peek().is_some() {
            if self.starts_with(end) {
                for _ in end.chars() {
                    self.next();
                }
                break;
            }
            text.extend(self.next());
        }
        text
    }

    /// Spaces, with at most one end of line. Two ends of line are a paragraph.
    fn spaces(&mut self) -> Option<Tok> {
        let mut ends = 0;
        let start = self.at;
        while let Some(c) = self.peek().filter(|c| c.is_whitespace() && *c != '\u{a0}') {
            ends += usize::from(c == '\n');
            self.next();
        }
        match (self.at > start, ends) {
            (false, _) => None,
            (_, 0) => Some(Tok::Space(false)),
            (_, 1) => Some(Tok::Space(true)),
            _ => Some(Tok::Par),
        }
    }

    fn run(&mut self, more_raw: &[String]) {
        while let Some(c) = self.peek() {
            let line = self.line;
            if c.is_whitespace() && c != '\u{a0}' {
                let tok = self.spaces().unwrap();
                self.push(tok, line);
                continue;
            }
            self.next();
            match c {
                '%' => self.comment(line),
                '\\' => self.command(line, more_raw),
                '{' => self.push(Tok::Open, line),
                '}' => self.push(Tok::Close, line),
                '$' => {
                    let double = self.peek() == Some('$');
                    if double {
                        self.next();
                    }
                    self.push(Tok::Dollar(double), line);
                }
                '#' => match self.peek().and_then(|c| c.to_digit(10)) {
                    Some(n) => {
                        self.next();
                        self.push(Tok::Param(n as u8), line);
                    }
                    None => self.push(Tok::Char('#'), line),
                },
                c => self.push(Tok::Char(c), line),
            }
        }
    }

    fn comment(&mut self, line: u32) {
        let own_line = match self.out.last().map(|t| &t.tok) {
            None | Some(Tok::Space(true) | Tok::Par | Tok::Comment(_)) => true,
            Some(_) => false,
        };
        let mut text = String::new();
        while let Some(c) = self.next() {
            if c == '\n' {
                break;
            }
            text.push(c);
        }
        let text = text.trim().to_owned();
        if own_line && !text.trim_matches('%').trim().is_empty() {
            self.push(Tok::Comment(text), line);
        }
        // The spaces that start a line do not count, but an empty line does.
        if matches!(self.spaces(), Some(Tok::Space(true) | Tok::Par)) {
            self.push(Tok::Par, self.line);
        }
    }

    fn command(&mut self, line: u32, more_raw: &[String]) {
        let mut name = String::new();
        while let Some(c) = self
            .peek()
            .filter(|c| c.is_ascii_alphabetic() || (*c == '@' && self.letters_at))
        {
            name.push(c);
            self.next();
        }
        if name.is_empty() {
            let c = self.next().unwrap_or(' ');
            let c = if c.is_whitespace() { ' ' } else { c };
            return self.push(Tok::Cmd(c.to_string()), line);
        }
        match name.as_str() {
            "makeatletter" => return self.letters_at = true,
            "makeatother" => return self.letters_at = false,
            "verb" | "lstinline" | "mintinline" => {
                let mut end = self.peek();
                if end == Some('*') {
                    self.next();
                    end = self.peek();
                }
                if end == Some('[') {
                    self.until("]");
                    end = self.peek();
                }
                if name == "mintinline" {
                    self.until("}");
                    end = self.peek();
                }
                self.next();
                let end = if end == Some('{') {
                    '}'
                } else {
                    end.unwrap_or('|')
                };
                let text = self.until(&end.to_string());
                return self.push(Tok::Verb(text), line);
            }
            "ExplSyntaxOn" => {
                let text = self.until("\\ExplSyntaxOff");
                return self.push(Tok::Raw("ExplSyntaxOn".into(), text), line);
            }
            "begin" if self.peek() == Some('{') => {
                let end = (self.at..self.rest.len())
                    .find(|&i| self.rest[i] == '}')
                    .unwrap_or(self.at);
                let env: String = self.rest[self.at + 1..end.max(self.at + 1)]
                    .iter()
                    .collect();
                if RAW.contains(&env.as_str()) || more_raw.contains(&env) {
                    self.until("}");
                    let text = self.until(&format!("\\end{{{env}}}"));
                    return self.push(Tok::Raw(env, text), line);
                }
            }
            _ => {}
        }
        self.push(Tok::Cmd(name), line);
        // Spaces after the name of a command are not shown, except an empty line.
        if let Some(Tok::Par) = self.spaces() {
            self.push(Tok::Par, line);
        }
    }
}

/// LaTeX for these tokens.
pub fn source(tokens: &[Token]) -> String {
    let mut text = String::new();
    for (i, token) in tokens.iter().enumerate() {
        match &token.tok {
            Tok::Cmd(name) => {
                text.push('\\');
                text += name;
                let is_word = name.starts_with(|c: char| c.is_ascii_alphabetic());
                let next = tokens.get(i + 1).map(|t| &t.tok);
                if is_word && matches!(next, Some(Tok::Char(c)) if c.is_ascii_alphabetic()) {
                    text.push(' ');
                }
            }
            Tok::Char(c) => text.push(*c),
            Tok::Open => text.push('{'),
            Tok::Close => text.push('}'),
            Tok::Dollar(double) => text += if *double { "$$" } else { "$" },
            Tok::Space(false) => text.push(' '),
            Tok::Space(true) => text.push('\n'),
            Tok::Par => text += "\n\n",
            Tok::Param(n) => write!(text, "#{n}").unwrap(),
            Tok::Comment(comment) => writeln!(text, "% {comment}").unwrap(),
            Tok::Verb(verb) => write!(text, "\\verb|{verb}|").unwrap(),
            Tok::Raw(name, body) if name == "ExplSyntaxOn" => {
                write!(text, "\\ExplSyntaxOn{body}\\ExplSyntaxOff ").unwrap()
            }
            Tok::Raw(name, body) => write!(text, "\\begin{{{name}}}{body}\\end{{{name}}}").unwrap(),
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<Tok> {
        tokens(text, 1, &[]).into_iter().map(|t| t.tok).collect()
    }

    #[test]
    fn comments_remove_the_end_of_their_line() {
        assert_eq!(kinds("a% b\n  c"), [Tok::Char('a'), Tok::Char('c')]);
        assert_eq!(kinds("a%\n\nc"), [Tok::Char('a'), Tok::Par, Tok::Char('c')]);
        assert_eq!(kinds("a\n% note\nc")[2], Tok::Comment("note".into()));
        assert_eq!(kinds("50\\%")[2], Tok::Cmd("%".into()));
    }

    #[test]
    fn drawings_and_code_keep_their_text() {
        let text = "\\begin{tikzpicture}[x=1cm] % a\n\\draw;\\end{tikzpicture}";
        assert_eq!(source(&tokens(text, 1, &[])), text);
        assert_eq!(kinds("\\verb|a%b|"), [Tok::Verb("a%b".into())]);
    }

    #[test]
    fn the_source_of_tokens_is_the_same_latex() {
        let text = "\\alpha x^{2} \\\\ {\\bf b}$$y$$";
        assert_eq!(
            source(&tokens(text, 1, &[])),
            "\\alpha x^{2} \\\\ {\\bf b}$$y$$"
        );
    }
}
