//! Changes of a source. Only what changes is written again.

use std::ops::Range;

use serde::Deserialize;
use typst_syntax::LinkedNode;

use crate::{
    Content, Error, Kind, Outline, Piece, Result, Value,
    outline::{Argument, Block, Call, Place, PlaceKind, Places, answer_call, answers, places},
    rich,
};

/// A change of the part with this number, or of the whole source.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum Change {
    /// The text of a question, or of a part without one.
    Body {
        part: usize,
        body: Vec<Piece>,
    },
    Name {
        part: usize,
        name: String,
    },
    /// Without a value, the option is the usual one of the library.
    Option {
        part: usize,
        name: String,
        value: Option<Value>,
    },
    /// The number to find.
    Target {
        part: usize,
        target: String,
    },
    Group {
        part: usize,
        group: Option<String>,
    },
    Answer {
        part: usize,
        answer: usize,
        body: Vec<Piece>,
    },
    Good {
        part: usize,
        answer: usize,
        good: bool,
    },
    AnswerScoring {
        part: usize,
        answer: usize,
        scoring: Option<String>,
    },
    AddAnswer {
        part: usize,
        good: bool,
    },
    RemoveAnswer {
        part: usize,
        answer: usize,
    },
    MoveAnswer {
        part: usize,
        answer: usize,
        to: usize,
    },
    /// A new question in a group, or alone, after those that are there.
    AddQuestion {
        kind: Kind,
        name: String,
        group: Option<String>,
    },
    /// A text in its own paragraph, after a part or at the end.
    AddText {
        part: Option<usize>,
        text: String,
    },
    /// The copy has another name.
    Duplicate {
        part: usize,
        name: String,
    },
    Remove {
        part: usize,
    },
    /// Puts a part at the place of another one.
    Move {
        part: usize,
        to: usize,
    },
    /// An option of the exam.
    Setting {
        name: String,
        value: Option<Value>,
    },
}

/// Changes a source, and tells which part is then the one that changed.
pub fn apply(source: &str, change: &Change) -> Result<(String, Option<usize>)> {
    let root = typst_syntax::parse(source);
    if root.diagnosis().errors {
        return Err(Error::Syntax);
    }
    let root = LinkedNode::new(&root);
    let editor = Editor {
        source,
        places: places(&root),
    };
    let (changed, part) = editor.apply(change)?;
    // What the user writes must not change the other parts.
    if typst_syntax::parse(&changed).diagnosis().errors {
        return Err(Error::Unwritable);
    }
    Ok((changed, part))
}

struct Editor<'a> {
    source: &'a str,
    places: Places<'a>,
}

/// Number of the first part whose range has some place.
fn part_at(source: &str, place: usize) -> Option<usize> {
    let root = typst_syntax::parse(source);
    let places = places(&LinkedNode::new(&root));
    let has = |part: &Place| part.range.start <= place && place < part.range.end;
    places.parts.iter().position(has)
}

pub(crate) fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            '\n' | '\r' | '\t' => out.push(' '),
            c => out.push(c),
        }
    }
    out + "\""
}

fn written(value: &Value) -> Result<String> {
    let number = |number: &f64| {
        // Without exponent, for reasonable numbers.
        number.is_finite().then(|| number.to_string())
    };
    Ok(match value {
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => number(value).ok_or(Error::Unwritable)?,
        Value::Text(text) => quoted(text),
        Value::Numbers(values) => {
            let all: Option<Vec<_>> = values.iter().map(number).collect();
            let all = all.ok_or(Error::Unwritable)?;
            // An array of a single number needs the comma.
            let end = if all.len() == 1 { "," } else { "" };
            format!("({}{end})", all.join(", "))
        }
    })
}

fn is_option_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
}

impl<'a> Editor<'a> {
    fn apply(&self, change: &Change) -> Result<(String, Option<usize>)> {
        let same = |part: &usize, source: String| Ok((source, Some(*part)));
        match change {
            Change::Body { part, body } => {
                let block = match &self.place(*part)?.kind {
                    PlaceKind::Question { call, .. } => call.body().ok_or(Error::NoPart)?,
                    PlaceKind::Text(_) => return self.set_text(*part, body),
                    PlaceKind::Group(..) => return Err(Error::NoPart),
                };
                same(part, self.set_content(&block, body)?)
            }
            Change::Name { part, name } => {
                self.is_free(name, Some(*part))?;
                let (call, _) = self.question(*part)?;
                let argument = call.positional().next().ok_or(Error::NoPart)?;
                same(part, self.replace(argument.value.range(), &quoted(name)))
            }
            Change::Option { part, name, value } => {
                let call = match &self.place(*part)?.kind {
                    PlaceKind::Question { call, .. } | PlaceKind::Group(call, _) => call,
                    PlaceKind::Text(_) => return Err(Error::NoPart),
                };
                let value = value.as_ref().map(written).transpose()?;
                same(part, self.set_option(call, name, value.as_deref())?)
            }
            Change::Target { part, target } => {
                let (call, kind) = self.question(*part)?;
                let target = target.trim().replace(',', ".");
                let is_number = target.parse::<f64>().is_ok_and(f64::is_finite)
                    && target
                        .bytes()
                        .all(|b| b.is_ascii_digit() || b"+-.eE".contains(&b));
                if kind != Kind::Number || !is_number {
                    return Err(Error::NotANumber);
                }
                let argument = call.positional().nth(1).ok_or(Error::NoPart)?;
                // As a text, all its digits are kept.
                let is_short = target.len() < 15
                    && target.bytes().all(|b| b.is_ascii_digit())
                    && !(target.len() > 1 && target.starts_with('0'));
                let written = if is_short { target } else { quoted(&target) };
                same(part, self.replace(argument.value.range(), &written))
            }
            Change::Group { part, group } => self.set_group(*part, group.as_deref()),
            Change::Answer { part, answer, body } => {
                let call = answer_call(&self.answer(*part, *answer)?).ok_or(Error::NoPart)?;
                let block = call.body().ok_or(Error::NoPart)?;
                same(part, self.set_content(&block, body)?)
            }
            Change::Good { part, answer, good } => {
                let call = answer_call(&self.answer(*part, *answer)?).ok_or(Error::NoPart)?;
                let start = call.node.range().start;
                let name = if *good { "good" } else { "bad" };
                same(part, self.replace(start..start + call.name.len(), name))
            }
            Change::AnswerScoring {
                part,
                answer,
                scoring,
            } => {
                let call = answer_call(&self.answer(*part, *answer)?).ok_or(Error::NoPart)?;
                let scoring = scoring.as_deref().map(quoted);
                same(part, self.set_option(&call, "scoring", scoring.as_deref())?)
            }
            Change::AddAnswer { part, good } => {
                let (call, kind) = self.question(*part)?;
                if kind != Kind::Choice {
                    return Err(Error::NoPart);
                }
                let last = answers(&call, kind).last();
                let last = last.or(call.positional().next()).ok_or(Error::NoPart)?;
                let before = &self.source[..last.node.range().start];
                let line = before.rsplit('\n').next().unwrap_or_default();
                let new = if *good { "good[]" } else { "bad[]" };
                let new = if line.trim().is_empty() && before.contains('\n') {
                    format!(",\n{line}{new}")
                } else {
                    format!(", {new}")
                };
                // After an option of the question, it would be in the same order.
                let end = last.node.range().end;
                same(part, self.replace(end..end, &new))
            }
            Change::RemoveAnswer { part, answer } => {
                let argument = self.answer(*part, *answer)?;
                same(part, self.remove_argument(&argument))
            }
            Change::MoveAnswer { part, answer, to } => {
                let (call, kind) = self.question(*part)?;
                let ranges = answers(&call, kind).map(|a| a.node.range()).collect();
                same(part, self.reorder(ranges, *answer, *to)?)
            }
            Change::AddQuestion { kind, name, group } => {
                self.is_free(name, None)?;
                self.insert_question(&question_source(*kind, name), group.as_deref())
            }
            Change::AddText { part, text } => {
                let place = match part {
                    Some(part) if !self.place(*part)?.alone => return Err(Error::Shared),
                    Some(part) => self.place(*part)?.range.end,
                    None => self.free_place(None),
                };
                let text = rich::write(&[Piece::text(text)], "", false);
                let text = text.ok_or(Error::Unwritable)?;
                let source = self.replace(place..place, &format!("\n\n{text}"));
                let part = part_at(&source, place + 2);
                Ok((source, part))
            }
            Change::Duplicate { part, name } => {
                self.is_free(name, None)?;
                let place = self.place(*part)?;
                let (call, _) = self.question(*part)?;
                if !place.alone {
                    return Err(Error::Shared);
                }
                let named = call.positional().next().ok_or(Error::NoPart)?;
                let (range, name_range) = (&place.range, named.value.range());
                let copy = [
                    "\n\n",
                    &self.source[range.start..name_range.start],
                    &quoted(name),
                    &self.source[name_range.end..range.end],
                ];
                self.insert(range.end, &copy.concat())
            }
            Change::Remove { part } => Ok((self.without(*part)?, None)),
            Change::Move { part, to } => {
                if !self.place(*part)?.alone || !self.place(*to)?.alone {
                    return Err(Error::Shared);
                }
                self.move_part(*part, *to)
            }
            Change::Setting { name, value } => {
                let call = self.places.settings.as_ref().ok_or(Error::NoPart)?;
                let source = match name.strip_prefix("scoring.") {
                    Some(name) => self.set_strategy(call, name, value.as_ref())?,
                    None => {
                        let value = value.as_ref().map(written).transpose()?;
                        self.set_option(call, name, value.as_deref())?
                    }
                };
                Ok((source, None))
            }
        }
    }

    fn place(&self, part: usize) -> Result<&Place<'a>> {
        self.places.parts.get(part).ok_or(Error::NoPart)
    }

    fn question(&self, part: usize) -> Result<(Call<'a>, Kind)> {
        match &self.place(part)?.kind {
            PlaceKind::Question { call, kind, .. } => Ok((call.clone(), *kind)),
            _ => Err(Error::NoPart),
        }
    }

    fn answer(&self, part: usize, answer: usize) -> Result<Argument<'a>> {
        let (call, kind) = self.question(part)?;
        answers(&call, kind)
            .nth(answer)
            .cloned()
            .ok_or(Error::NoPart)
    }

    /// Two questions with the same name would be a single one in the results.
    fn is_free(&self, name: &str, part: Option<usize>) -> Result<()> {
        if name.trim().is_empty() {
            return Err(Error::NoName);
        }
        let outline = Outline::new(self.source);
        let is_taken = outline.parts.iter().enumerate().any(|(index, other)| {
            Some(index) != part
                && matches!(&other.content, Content::Question(other) if other.name == name)
        });
        if is_taken {
            return Err(Error::SameName(name.to_owned()));
        }
        Ok(())
    }

    fn replace(&self, range: Range<usize>, text: &str) -> String {
        let source = self.source;
        [&source[..range.start], text, &source[range.end..]].concat()
    }

    /// Inserts a part, and tells its number.
    fn insert(&self, place: usize, text: &str) -> Result<(String, Option<usize>)> {
        let source = self.replace(place..place, text);
        let start = place + text.find('#').unwrap_or_default();
        let part = part_at(&source, start);
        Ok((source, part))
    }

    fn indent(&self, place: usize) -> &'a str {
        let line = self.source[..place].rsplit('\n').next().unwrap_or_default();
        &line[..line.len() - line.trim_start().len()]
    }

    fn set_content(&self, block: &Block, body: &[Piece]) -> Result<String> {
        let inside = &self.source[block.range.clone()];
        let start = inside.len() - inside.trim_start().len();
        let end = inside.trim_end().len().max(start);
        let range = block.range.start + start..block.range.start + end;
        let on_lines = inside[..start].contains('\n') || inside.trim().is_empty() && start > 0;
        let indent = if on_lines {
            self.indent(range.start).to_owned()
        } else {
            self.indent(block.range.start).to_owned() + "  "
        };
        let mut written =
            rich::write(body, &indent, has_straight_quotes(inside)).ok_or(Error::Unwritable)?;
        // A comment, or the item of a list, would take the bracket.
        let last = written.rsplit('\n').next().unwrap_or_default().trim_start();
        let ends_line = last.contains("//") && !last.contains("://");
        if ends_line && !inside[end..].contains('\n') {
            written.push('\n');
        }
        Ok(self.replace(range, &written))
    }

    fn set_text(&self, part: usize, body: &[Piece]) -> Result<(String, Option<usize>)> {
        let place = self.place(part)?;
        let indent = self.indent(place.range.start);
        let old = &self.source[place.range.clone()];
        let written =
            rich::write(body, indent, has_straight_quotes(old)).ok_or(Error::Unwritable)?;
        if written.is_empty() {
            return Ok((self.without(part)?, None));
        }
        let source = self.replace(place.range.clone(), &written);
        let part = part_at(&source, place.range.start);
        Ok((source, part))
    }

    fn set_option(&self, call: &Call, name: &str, value: Option<&str>) -> Result<String> {
        if !is_option_name(name) {
            return Err(Error::NoPart);
        }
        match (call.named(name), value) {
            (Some(argument), Some(value)) => Ok(self.replace(argument.value.range(), value)),
            (Some(argument), None) => Ok(self.remove_argument(argument)),
            (None, None) => Ok(self.source.to_owned()),
            (None, Some(value)) => {
                // After the name and the options that are on the same line.
                let mut inside = call.arguments.iter().filter(|a| !a.trailing);
                if call.name == "numeric" {
                    // The number is after the name.
                    inside.next();
                }
                if let Some(first) = inside.next() {
                    let is_next = |argument: &&Argument| {
                        let between = first.node.range().end..argument.node.range().start;
                        argument.name.is_some() && !self.source[between].contains('\n')
                    };
                    let last = if call.name == "good" || call.name == "bad" {
                        first
                    } else {
                        inside.take_while(is_next).last().unwrap_or(first)
                    };
                    let start = first.node.range().start;
                    let before = &self.source[call.node.range().start..start];
                    let separator = if first.name.is_some() && before.contains('\n') {
                        format!(",\n{}", self.indent(start))
                    } else {
                        ", ".to_owned()
                    };
                    // `good([text])` has its content first.
                    let end = last.node.range().end;
                    return Ok(self.replace(end..end, &format!("{separator}{name}: {value}")));
                }
                // `good[…]` or `exam.with()`.
                let list = call.node.children().next_back().ok_or(Error::NoPart)?;
                let start = list.range().start;
                if self.source[start..].starts_with('(') {
                    return Ok(self.replace(start + 1..start + 1, &format!("{name}: {value}")));
                }
                Ok(self.replace(start..start, &format!("({name}: {value})")))
            }
        }
    }

    /// Removes an argument with one of the commas around it.
    fn remove_argument(&self, argument: &Argument) -> String {
        use typst_syntax::SyntaxKind::{Comma, LeftParen};
        let range = argument.node.range();
        let mut start = range.start;
        let mut previous = argument.node.prev_sibling_with_trivia();
        while let Some(node) = previous {
            match node.kind() {
                Comma => {
                    start = node.range().start;
                    return self.replace(start..range.end, "");
                }
                LeftParen => {
                    start = node.range().end;
                    break;
                }
                _ => previous = node.prev_sibling_with_trivia(),
            }
        }
        // The first one.
        let mut end = range.end;
        let mut next = argument.node.next_sibling_with_trivia();
        while let Some(node) = next {
            if !node.kind().is_trivia() && node.kind() != Comma {
                // Its line stays.
                let inside = &self.source[start..range.start];
                if inside.contains('\n') && end < node.range().start {
                    start = range.start;
                }
                end = if node.kind() == typst_syntax::SyntaxKind::RightParen {
                    end
                } else {
                    node.range().start
                };
                break;
            }
            if node.kind() == Comma {
                end = node.range().end;
            }
            next = node.next_sibling_with_trivia();
        }
        self.replace(start..end, "")
    }

    fn set_strategy(&self, call: &Call, name: &str, value: Option<&Value>) -> Result<String> {
        let value = match value {
            Some(Value::Text(text)) => Some(text.trim()).filter(|text| !text.is_empty()),
            None => None,
            _ => return Err(Error::Unwritable),
        };
        if !matches!(name, "single" | "multiple") {
            return Err(Error::NoPart);
        }
        let mut strategies = match call.named("scoring") {
            Some(argument) => crate::outline::strategies(&argument.value).ok_or(Error::NoPart)?,
            None => Vec::new(),
        };
        let known = strategies.iter_mut().find(|(other, _)| other == name);
        match (known, value) {
            (Some((_, old)), Some(value)) => value.clone_into(old),
            (None, Some(value)) => strategies.push((name.to_owned(), value.to_owned())),
            (_, None) => strategies.retain(|(other, _)| other != name),
        }
        let written: Vec<_> = strategies
            .iter()
            .map(|(name, value)| format!("{name}: {}", quoted(value)))
            .collect();
        let written = (!written.is_empty()).then(|| format!("({})", written.join(", ")));
        self.set_option(call, "scoring", written.as_deref())
    }

    /// The source without a part, nor the empty lines that were before it.
    fn without(&self, part: usize) -> Result<String> {
        let place = self.place(part)?;
        let start = self.source[..place.range.start].trim_end().len();
        let is_first = start < self.places.start;
        let start = if is_first { place.range.start } else { start };
        Ok(self.replace(start..place.range.end, ""))
    }

    fn reorder(&self, ranges: Vec<Range<usize>>, from: usize, to: usize) -> Result<String> {
        if from >= ranges.len() || to >= ranges.len() {
            return Err(Error::NoPart);
        }
        let mut texts: Vec<_> = ranges.iter().map(|r| &self.source[r.clone()]).collect();
        let moved = texts.remove(from);
        texts.insert(to, moved);
        let mut out = String::new();
        let mut end = 0;
        for (range, text) in ranges.into_iter().zip(texts) {
            out += &self.source[end..range.start];
            out += text;
            end = range.end;
        }
        Ok(out + &self.source[end..])
    }

    fn move_part(&self, part: usize, to: usize) -> Result<(String, Option<usize>)> {
        // The parts of an element that has several ones stay together: they are
        // a single place.
        let (first, last) = (part.min(to), part.max(to));
        if self.places.parts[first..=last].iter().any(|p| !p.alone) {
            return self.move_over(part, to);
        }
        let ranges = self.places.parts.iter().filter(|p| p.alone);
        let ranges = ranges.map(|p| p.range.clone()).collect();
        let number = |part: usize| self.places.parts[..part].iter().filter(|p| p.alone).count();
        let source = self.reorder(ranges, number(part), number(to))?;
        Ok((source, Some(to)))
    }

    /// Takes a part, and puts it before or after another one.
    fn move_over(&self, part: usize, to: usize) -> Result<(String, Option<usize>)> {
        let (moved, target) = (&self.place(part)?.range, &self.place(to)?.range);
        let text = &self.source[moved.clone()];
        let start = self.source[..moved.start].trim_end().len();
        let source = self.source;
        if part < to {
            let between = &source[moved.end..target.end];
            let new = [
                &source[..start],
                between,
                "\n\n",
                text,
                &source[target.end..],
            ];
            return Ok((new.concat(), Some(to)));
        }
        let between = &source[target.start..start];
        let before = &source[..target.start];
        let new = [before, text, "\n\n", between, &source[moved.end..]];
        Ok((new.concat(), Some(to)))
    }

    /// Where a new question goes, and what comes before it.
    fn free_place(&self, group: Option<&str>) -> usize {
        let parts = &self.places.parts;
        let group_of = |place: &Place| match &place.kind {
            PlaceKind::Question { group, .. } => Some(group.as_ref().map(|(name, _)| name.clone())),
            _ => None,
        };
        let is_element = |place: &Place| matches!(group_of(place), Some(Some(_)));
        let end_of = |index: usize| {
            let end = parts[index].range.end;
            if parts[index].alone {
                return end;
            }
            // After the whole element.
            let after = parts
                .get(index + 1)
                .map_or(self.source.len(), |p| p.range.start);
            let bracket = self.source[end..after].find(']');
            bracket.map_or(end, |bracket| end + bracket + 1)
        };
        if let Some(group) = group {
            let is_same = |p: &Place| group_of(p) == Some(Some(group.to_owned()));
            let last = parts.iter().rposition(is_same);
            // The elements are before the place where they are printed.
            return match last.or_else(|| parts.iter().rposition(is_element)) {
                Some(index) => end_of(index),
                None => self.places.start,
            };
        }
        let is_printed = |place: &Place| {
            group_of(place) == Some(None) || matches!(place.kind, PlaceKind::Group(..))
        };
        match parts.iter().rposition(is_printed) {
            Some(index) => end_of(index),
            None => {
                let is_sheet = |place: &&Place| {
                    matches!(place.kind, PlaceKind::Text(_))
                        && self.source[place.range.clone()].contains("#answer-sheet")
                };
                let sheet = parts.iter().find(is_sheet).map(|place| place.range.start);
                let end = sheet.unwrap_or(self.source.len());
                self.source[..end].trim_end().len()
            }
        }
    }

    fn insert_question(
        &self,
        question: &str,
        group: Option<&str>,
    ) -> Result<(String, Option<usize>)> {
        let place = self.free_place(group);
        let Some(group) = group else {
            return self.insert(place, &format!("\n\n{question}"));
        };
        if group.trim().is_empty() {
            return Err(Error::NoName);
        }
        let name = quoted(group);
        let question = indented(question, "  ");
        let element = format!("\n\n#element({name})[\n  {question}\n]");
        let (source, part) = self.insert(place, &element)?;
        let is_printed = |place: &Place| {
            matches!(&place.kind, PlaceKind::Group(call, other)
                if call.name == "insert-group" && other == group)
        };
        if self.places.parts.iter().any(is_printed) || self.source.contains(&format!("({name}")) {
            return Ok((source, part));
        }
        // The questions of a new group must be printed somewhere.
        let end = self.free_place(None).max(place) + element.len();
        let shows = format!("\n\n#shuffle-group({name})\n#insert-group({name})");
        let source = [&source[..end], &shows, &source[end..]].concat();
        Ok((source, part))
    }

    fn set_group(&self, part: usize, group: Option<&str>) -> Result<(String, Option<usize>)> {
        let place = self.place(part)?;
        let PlaceKind::Question {
            call, group: old, ..
        } = &place.kind
        else {
            return Err(Error::NoPart);
        };
        if old.as_ref().map(|(name, _)| &**name) == group {
            return Ok((self.source.to_owned(), Some(part)));
        }
        let start = call.node.range().start - 1;
        let question = &self.source[start..call.node.range().end];
        // Its lines go back to the margin.
        let indent = self.indent(start);
        let question = question.replace(&format!("\n{indent}"), "\n");
        let without = self.without(part)?;
        let root = typst_syntax::parse(&without);
        let editor = Editor {
            source: &without,
            places: places(&LinkedNode::new(&root)),
        };
        editor.insert_question(&question, group)
    }
}

/// The quotes of a text are all written in the same way.
fn has_straight_quotes(source: &str) -> bool {
    source.contains("\\\"") || source.contains("\\'")
}

fn indented(text: &str, indent: &str) -> String {
    let mut lines = text.split('\n');
    let mut out = lines.next().unwrap_or_default().to_owned();
    for line in lines {
        out.push('\n');
        if !line.is_empty() {
            out += indent;
            out += line;
        }
    }
    out
}

fn question_source(kind: Kind, name: &str) -> String {
    let name = quoted(name);
    match kind {
        Kind::Choice => format!("#question({name},\n  good[],\n  bad[],\n)[]"),
        Kind::Open => format!("#open({name}, scores: (0, 1), lines: 3)[]"),
        Kind::Number => format!("#numeric({name}, 0, digits: 2, sign: false)[]"),
    }
}
