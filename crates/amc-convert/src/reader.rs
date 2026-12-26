//! Reads tokens, arguments and the macros of the source.

use std::collections::HashMap;

use crate::lex::{self, Tok, Token};

/// How deep macros may replace each other: a macro that calls itself must stop.
const MOST_EXPANSIONS: u32 = 200_000;

#[derive(Debug, Clone, Default)]
pub struct Macro {
    /// Tokens before and between the arguments, for `\def`.
    pub delimiters: Vec<Vec<Token>>,
    pub arguments: usize,
    pub default: Option<Vec<Token>>,
    pub body: Vec<Token>,
}

impl Macro {
    /// A definition in LaTeX.
    pub fn source(&self, name: &str) -> String {
        let body = lex::source(&self.body);
        if let Some(default) = &self.default {
            let count = self.arguments;
            return format!(
                "\\providecommand{{\\{name}}}{{}}\\renewcommand{{\\{name}}}[{count}][{}]{{{body}}}%\n",
                lex::source(default)
            );
        }
        let mut arguments = self
            .delimiters
            .first()
            .map(|d| lex::source(d))
            .unwrap_or_default();
        for i in 1..=self.arguments {
            arguments += &format!("#{i}");
            arguments += &self
                .delimiters
                .get(i)
                .map(|d| lex::source(d))
                .unwrap_or_default();
        }
        format!("\\def\\{name}{arguments}{{{body}}}%\n")
    }
}

#[derive(Debug, Clone, Default)]
pub struct Environment {
    pub start: Macro,
    pub end: Vec<Token>,
    /// The body is given to the macro as `\BODY`.
    pub takes_body: bool,
}

#[derive(Debug, Default)]
pub struct Reader {
    /// The next token is the last one.
    stack: Vec<Token>,
    pub line: u32,
    /// Number of the calls of `swap` that wait for `restore`.
    pub group: usize,
    pub macros: HashMap<String, Macro>,
    pub environments: HashMap<String, Environment>,
    expansions: u32,
}

impl Reader {
    pub fn push(&mut self, tokens: Vec<Token>) {
        self.stack.extend(tokens.into_iter().rev());
    }

    /// Reads other tokens, then gives back what stays of the current ones.
    pub fn swap(&mut self, tokens: Vec<Token>) -> Vec<Token> {
        let mut stack = tokens;
        stack.reverse();
        std::mem::swap(&mut self.stack, &mut stack);
        self.group += 1;
        stack
    }

    pub fn restore(&mut self, stack: Vec<Token>) {
        self.stack = stack;
        self.group -= 1;
    }

    /// All the tokens that are left.
    pub fn take(&mut self) -> Vec<Token> {
        self.stack.drain(..).rev().collect()
    }

    pub fn peek(&self) -> Option<&Tok> {
        self.stack.last().map(|t| &t.tok)
    }

    pub fn peek_after_spaces(&self) -> Option<&Tok> {
        self.stack
            .iter()
            .rev()
            .map(|t| &t.tok)
            .find(|t| !matches!(t, Tok::Space(_)))
    }

    /// Some of the next tokens, which are not read.
    pub fn after_spaces(&self, count: usize) -> Vec<Token> {
        let tokens = self.stack.iter().rev();
        tokens
            .skip_while(|t| matches!(t.tok, Tok::Space(_)))
            .take(count)
            .cloned()
            .collect()
    }

    pub fn next(&mut self) -> Option<Tok> {
        let token = self.stack.pop()?;
        self.line = token.line;
        Some(token.tok)
    }

    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    pub fn skip_spaces(&mut self) {
        while matches!(self.peek(), Some(Tok::Space(_))) {
            self.next();
        }
    }

    /// Spaces and paragraphs, where only a command matters.
    pub fn skip_blank(&mut self) {
        while matches!(self.peek(), Some(Tok::Space(_) | Tok::Par)) {
            self.next();
        }
    }

    pub fn is_command(&self, name: &str) -> bool {
        matches!(self.peek(), Some(Tok::Cmd(n)) if n == name)
    }

    pub fn take_char(&mut self, c: char) -> bool {
        let found = self.peek_after_spaces() == Some(&Tok::Char(c));
        if found {
            self.skip_spaces();
            self.next();
        }
        found
    }

    /// An argument: a group without its braces, or one token.
    pub fn argument(&mut self) -> Vec<Token> {
        self.skip_blank();
        match self.peek() {
            Some(Tok::Open) => {
                self.next();
                self.group()
            }
            Some(Tok::Close) | None => vec![],
            Some(_) => self.stack.pop().into_iter().collect(),
        }
    }

    /// An argument only if it has braces.
    pub fn braced(&mut self) -> Option<Vec<Token>> {
        (self.peek_after_spaces() == Some(&Tok::Open)).then(|| self.argument())
    }

    /// Reads up to the brace that closes the current group.
    pub fn group(&mut self) -> Vec<Token> {
        let mut depth = 0;
        let mut out = vec![];
        while let Some(token) = self.stack.pop() {
            match token.tok {
                Tok::Open => depth += 1,
                Tok::Close if depth == 0 => break,
                Tok::Close => depth -= 1,
                _ => {}
            }
            out.push(token);
        }
        out
    }

    /// An argument in square brackets.
    pub fn optional(&mut self) -> Option<Vec<Token>> {
        if self.peek_after_spaces() != Some(&Tok::Char('[')) {
            return None;
        }
        self.skip_spaces();
        self.next();
        let (mut braces, mut brackets) = (0, 0);
        let mut out = vec![];
        while let Some(token) = self.stack.pop() {
            match token.tok {
                Tok::Open => braces += 1,
                Tok::Close => braces -= 1,
                Tok::Char('[') if braces == 0 => brackets += 1,
                Tok::Char(']') if braces == 0 && brackets == 0 => break,
                Tok::Char(']') if braces == 0 => brackets -= 1,
                _ => {}
            }
            out.push(token);
        }
        Some(out)
    }

    /// An argument as text, for names and numbers. Its macros are replaced.
    pub fn text_argument(&mut self) -> String {
        let tokens = self.argument();
        self.plain(tokens)
    }

    pub fn plain(&mut self, tokens: Vec<Token>) -> String {
        let rest = self.swap(tokens);
        let mut out = vec![];
        while !self.is_empty() {
            if !self.expand() {
                out.extend(self.stack.pop());
            }
        }
        self.restore(rest);
        lex::source(&out).trim().to_owned()
    }

    /// The tokens up to `\end{name}`, which is dropped.
    pub fn environment_body(&mut self, name: &str) -> Vec<Token> {
        let mut depth = 0;
        let mut out = vec![];
        while !self.is_empty() {
            let is_start = self.is_command("begin");
            if is_start || self.is_command("end") {
                let command = self.stack.pop().unwrap();
                let rest = self.stack.len();
                let argument = self.argument();
                if lex::source(&argument).trim() == name {
                    if is_start {
                        depth += 1;
                    } else if depth == 0 {
                        break;
                    } else {
                        depth -= 1;
                    }
                }
                debug_assert!(rest >= self.stack.len());
                let line = command.line;
                out.push(command);
                out.push(Token {
                    tok: Tok::Open,
                    line,
                });
                out.extend(argument);
                out.push(Token {
                    tok: Tok::Close,
                    line,
                });
                continue;
            }
            out.extend(self.stack.pop());
        }
        out
    }

    /// Replaces the next token if it is a macro of the source.
    pub fn expand(&mut self) -> bool {
        let Some(Tok::Cmd(name)) = self.peek() else {
            return false;
        };
        let Some(found) = self.macros.get(name).cloned() else {
            return false;
        };
        if self.expansions >= MOST_EXPANSIONS {
            return false;
        }
        self.expansions += 1;
        let line = self.stack.last().map_or(0, |t| t.line);
        self.stack.pop();
        let arguments = self.macro_arguments(&found);
        self.push(replace(&found.body, &arguments, line));
        true
    }

    pub fn macro_arguments(&mut self, found: &Macro) -> Vec<Vec<Token>> {
        let mut arguments = vec![];
        if found.delimiters.iter().any(|d| !d.is_empty()) {
            self.drop_prefix(&found.delimiters[0]);
            for i in 1..=found.arguments {
                match found.delimiters.get(i).filter(|d| !d.is_empty()) {
                    None => arguments.push(self.argument()),
                    Some(end) => arguments.push(self.up_to(end)),
                }
            }
            return arguments;
        }
        for i in 0..found.arguments {
            arguments.push(match (&found.default, i) {
                (Some(default), 0) => self.optional().unwrap_or_else(|| default.clone()),
                _ => self.argument(),
            });
        }
        arguments
    }

    fn drop_prefix(&mut self, prefix: &[Token]) {
        for token in prefix {
            if self.peek() == Some(&token.tok) {
                self.next();
            }
        }
    }

    fn up_to(&mut self, end: &[Token]) -> Vec<Token> {
        let mut out: Vec<Token> = vec![];
        let mut depth = 0;
        while let Some(token) = self.stack.pop() {
            match token.tok {
                Tok::Open => depth += 1,
                Tok::Close => depth -= 1,
                _ => {}
            }
            out.push(token);
            let is_end = depth == 0
                && out.len() >= end.len()
                && out[out.len() - end.len()..]
                    .iter()
                    .zip(end)
                    .all(|(a, b)| a.tok == b.tok);
            if is_end {
                out.truncate(out.len() - end.len());
                break;
            }
        }
        // Braces around the whole argument are dropped.
        let has_braces = out.first().is_some_and(|t| t.tok == Tok::Open)
            && out.last().is_some_and(|t| t.tok == Tok::Close);
        if has_braces {
            let mut inner = Reader {
                stack: out.iter().rev().cloned().collect(),
                ..Reader::default()
            };
            let argument = inner.argument();
            if inner.is_empty() {
                return argument;
            }
        }
        out
    }

    /// `\newcommand{\name}[2][default]{body}`, after the command. Returns the name.
    pub fn new_command(&mut self) -> Option<(String, Macro)> {
        self.take_char('*');
        let name = match self
            .argument()
            .into_iter()
            .find(|t| !matches!(t.tok, Tok::Space(_)))?
            .tok
        {
            Tok::Cmd(name) => name,
            _ => return None,
        };
        let arguments = self
            .optional()
            .map_or(0, |n| lex::source(&n).trim().parse().unwrap_or(0));
        let default = self.optional();
        let body = self.argument();
        Some((
            name,
            Macro {
                arguments,
                default,
                body,
                delimiters: vec![],
            },
        ))
    }

    /// `\def\name#1#2{body}`, after the command.
    pub fn definition(&mut self) -> Option<(String, Macro)> {
        self.skip_spaces();
        let Some(Tok::Cmd(name)) = self.next() else {
            return None;
        };
        let mut delimiters = vec![vec![]];
        while let Some(token) = self.stack.pop() {
            match token.tok {
                Tok::Open => break,
                Tok::Param(_) => delimiters.push(vec![]),
                _ => delimiters.last_mut().unwrap().push(token),
            }
        }
        let arguments = delimiters.len() - 1;
        let body = self.group();
        Some((
            name,
            Macro {
                delimiters,
                arguments,
                default: None,
                body,
            },
        ))
    }

    /// `\newenvironment{name}[1][default]{start}{end}`, after the command.
    pub fn new_environment(&mut self, takes_body: bool) -> (String, Environment) {
        self.take_char('*');
        let name = self.text_argument();
        let arguments = self
            .optional()
            .map_or(0, |n| lex::source(&n).trim().parse().unwrap_or(0));
        let default = self.optional();
        let body = self.argument();
        let end = if takes_body {
            self.optional().unwrap_or_default()
        } else {
            self.argument()
        };
        (
            name,
            Environment {
                start: Macro {
                    arguments,
                    default,
                    body,
                    delimiters: vec![],
                },
                end,
                takes_body,
            },
        )
    }

    /// Replaces an environment of the source by its definition, after `\begin{name}`.
    pub fn expand_environment(&mut self, name: &str) -> bool {
        let Some(found) = self.environments.get(name).cloned() else {
            return false;
        };
        if self.expansions >= MOST_EXPANSIONS {
            return false;
        }
        self.expansions += 1;
        let line = self.line;
        let arguments = self.macro_arguments(&found.start);
        let body = self.environment_body(name);
        let mut start = replace(&found.start.body, &arguments, line);
        let mut tokens = vec![];
        if found.takes_body {
            for token in start {
                if token.tok == Tok::Cmd("BODY".into()) {
                    tokens.extend(body.iter().cloned());
                } else {
                    tokens.push(token);
                }
            }
            start = vec![];
        } else {
            tokens = body;
        }
        let brace = |tok| Token { tok, line };
        let end = replace(&found.end, &arguments, line);
        self.push(
            [
                vec![brace(Tok::Open)],
                start,
                tokens,
                end,
                vec![brace(Tok::Close)],
            ]
            .concat(),
        );
        true
    }
}

/// The body of a macro, with its arguments.
pub fn replace(body: &[Token], arguments: &[Vec<Token>], line: u32) -> Vec<Token> {
    let mut out = vec![];
    let mut previous_is_mark = false;
    for token in body {
        let is_mark = token.tok == Tok::Char('#');
        match &token.tok {
            // `##1` in a macro that defines another one.
            Tok::Param(n) if previous_is_mark => {
                out.pop();
                out.push(Token {
                    tok: Tok::Param(*n),
                    line,
                });
            }
            Tok::Param(n) => {
                out.extend(arguments.get(*n as usize - 1).cloned().unwrap_or_default())
            }
            Tok::Raw(name, text) if text.contains('#') => {
                let mut text = text.clone();
                for (i, argument) in arguments.iter().enumerate() {
                    text = text.replace(&format!("#{}", i + 1), &lex::source(argument));
                }
                out.push(Token {
                    tok: Tok::Raw(name.clone(), text),
                    line,
                });
            }
            tok => out.push(Token {
                tok: tok.clone(),
                line,
            }),
        }
        previous_is_mark = is_mark;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expanded(source: &str) -> String {
        let mut reader = Reader::default();
        reader.push(lex::tokens(source, 1, &[]));
        let mut out = vec![];
        while !reader.is_empty() {
            if reader.is_command("newcommand") {
                reader.next();
                let (name, found) = reader.new_command().unwrap();
                reader.macros.insert(name, found);
            } else if reader.is_command("def") {
                reader.next();
                let (name, found) = reader.definition().unwrap();
                reader.macros.insert(name, found);
            } else if !reader.expand() {
                out.extend(reader.stack.pop());
            }
        }
        lex::source(&out)
    }

    #[test]
    fn macros_take_their_arguments() {
        assert_eq!(
            expanded("\\newcommand{\\p}[2][n]{#2 (#1)}\\p{a}\\p[b]c"),
            "a (n)c (b)"
        );
        assert_eq!(expanded("\\def\\p#1,#2;{#2#1}\\p a,{b;};c"), "b;ac");
        assert_eq!(expanded("\\def\\f{\\def\\g##1{[##1]}}\\f\\g{x}"), "[x]");
    }

    #[test]
    fn a_macro_that_calls_itself_stops() {
        assert!(expanded("\\def\\a{b\\a}\\a").len() > 1000);
    }
}
