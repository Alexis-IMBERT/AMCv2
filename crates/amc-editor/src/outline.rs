//! What a source has, in the order of the file.

use std::ops::Range;

use serde::{Deserialize, Serialize};
use typst_syntax::{
    LinkedNode, SyntaxKind, SyntaxNode,
    ast::{self, AstNode},
};

use crate::rich::{self, Piece};

/// The parts of a source.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Outline {
    /// Options of the exam. None if the source does not start one as usual.
    pub settings: Option<Options>,
    pub parts: Vec<Part>,
    /// Names of the groups, in the order where they appear.
    pub groups: Vec<String>,
    /// Mistakes in the syntax. The parts are then not reliable.
    pub problems: Vec<Problem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub line: usize,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Part {
    pub first_line: usize,
    pub last_line: usize,
    /// Whether it can change places with the others.
    pub movable: bool,
    #[serde(flatten)]
    pub content: Content,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "part", rename_all = "snake_case")]
pub enum Content {
    /// Anything that is not a question.
    Text {
        body: Vec<Piece>,
    },
    /// The place where the questions of a group are printed.
    Group {
        name: String,
        /// Whether this only shuffles the group.
        shuffle: bool,
        options: Options,
    },
    Question(Question),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Choice,
    Open,
    Number,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Question {
    pub kind: Kind,
    pub name: String,
    pub group: Option<String>,
    pub body: Vec<Piece>,
    pub answers: Vec<Answer>,
    /// The answers are somewhere in the text.
    pub answers_inside: bool,
    pub options: Options,
    /// The number to find, as it is written.
    pub target: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Answer {
    /// None if the answer is some code.
    pub good: Option<bool>,
    pub body: Vec<Piece>,
    pub options: Options,
}

/// The options that are written with a plain value, and the names of the others.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Options {
    pub values: Vec<(String, Value)>,
    pub others: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Bool(bool),
    Number(f64),
    Text(String),
    Numbers(Vec<f64>),
}

/// Places of the parts in the source.
pub(crate) struct Places<'a> {
    /// End of what starts the exam.
    pub start: usize,
    pub settings: Option<Call<'a>>,
    pub parts: Vec<Place<'a>>,
}

pub(crate) struct Place<'a> {
    /// Everything that goes with the part, such as the element of a question.
    pub range: Range<usize>,
    /// Whether nothing else is in this range.
    pub alone: bool,
    /// The whole element, if the part is in one.
    pub element: Option<Range<usize>>,
    pub kind: PlaceKind<'a>,
}

pub(crate) enum PlaceKind<'a> {
    /// The nodes of the text, without the spaces around them.
    Text(Vec<LinkedNode<'a>>),
    Group(Call<'a>, String),
    Question {
        call: Call<'a>,
        kind: Kind,
        /// Name of the group, and its place.
        group: Option<(String, Range<usize>)>,
    },
}

/// A call of a function.
#[derive(Clone)]
pub(crate) struct Call<'a> {
    pub node: LinkedNode<'a>,
    pub name: &'a str,
    pub arguments: Vec<Argument<'a>>,
}

#[derive(Clone)]
pub(crate) struct Argument<'a> {
    pub name: Option<&'a str>,
    /// With its name.
    pub node: LinkedNode<'a>,
    pub value: LinkedNode<'a>,
    /// Whether it is after the parentheses.
    pub trailing: bool,
}

impl<'a> Call<'a> {
    pub fn new(node: &LinkedNode<'a>) -> Option<Self> {
        let is_ident = |node: &LinkedNode| node.kind() == SyntaxKind::Ident;
        if node.kind() != SyntaxKind::FuncCall {
            return None;
        }
        let mut children = node.children();
        let name = children.next().filter(is_ident)?;
        let list = children.find(|child| child.kind() == SyntaxKind::Args)?;
        let mut arguments = Vec::new();
        let mut trailing = !list
            .children()
            .any(|child| child.kind() == SyntaxKind::LeftParen);
        for child in list.children() {
            let value = match child.kind() {
                SyntaxKind::RightParen => {
                    trailing = true;
                    continue;
                }
                SyntaxKind::LeftParen | SyntaxKind::Comma => continue,
                kind if kind.is_trivia() => continue,
                SyntaxKind::Named => {
                    let is_value = |child: &LinkedNode| !child.kind().is_trivia();
                    child.children().rfind(is_value)?
                }
                _ => child.clone(),
            };
            let named = child.get().cast::<ast::Named>();
            arguments.push(Argument {
                name: named.map(|named| named.name().as_str()),
                node: child,
                value,
                trailing,
            });
        }
        Some(Self {
            node: node.clone(),
            name: name.get().leaf_text(),
            arguments,
        })
    }

    pub fn positional(&self) -> impl Iterator<Item = &Argument<'a>> {
        self.arguments.iter().filter(|a| a.name.is_none())
    }

    pub fn named(&self, name: &str) -> Option<&Argument<'a>> {
        self.arguments.iter().find(|a| a.name == Some(name))
    }

    /// The last argument, if it is some content between brackets.
    pub fn body(&self) -> Option<Block<'a>> {
        self.positional().last().and_then(|a| Block::new(&a.value))
    }

    fn options(&self) -> Options {
        let mut options = Options::default();
        for argument in &self.arguments {
            let Some(name) = argument.name else {
                continue;
            };
            match value(argument.value.get()) {
                Some(value) => options.values.push((name.to_owned(), value)),
                None => options.others.push(name.to_owned()),
            }
        }
        options
    }
}

/// Some content between brackets.
#[derive(Clone)]
pub(crate) struct Block<'a> {
    pub range: Range<usize>,
    pub nodes: Vec<LinkedNode<'a>>,
}

impl<'a> Block<'a> {
    pub fn new(node: &LinkedNode<'a>) -> Option<Self> {
        if node.kind() != SyntaxKind::ContentBlock {
            return None;
        }
        let markup = node
            .children()
            .find(|child| child.kind() == SyntaxKind::Markup)?;
        Some(Self {
            range: node.range().start + 1..node.range().end - 1,
            nodes: markup.children().collect(),
        })
    }

    pub fn read(&self) -> Vec<Piece> {
        rich::read(self.nodes.iter().map(LinkedNode::get))
    }
}

/// Answers of a question, with their numbers among the arguments.
pub(crate) fn answers<'a, 'c>(
    call: &'c Call<'a>,
    kind: Kind,
) -> impl Iterator<Item = &'c Argument<'a>> {
    let count = if kind == Kind::Choice {
        call.positional().count().saturating_sub(2)
    } else {
        0
    };
    call.positional().skip(1).take(count)
}

/// The call of `good` or `bad`.
pub(crate) fn answer_call<'a>(argument: &Argument<'a>) -> Option<Call<'a>> {
    let call = Call::new(&argument.value)?;
    let is_usual = matches!(call.name, "good" | "bad")
        && call.positional().count() == 1
        && call.body().is_some();
    is_usual.then_some(call)
}

pub(crate) fn value(node: &SyntaxNode) -> Option<Value> {
    let number = |node: &SyntaxNode| {
        let text = node.full_text();
        let is_number = matches!(
            node.kind(),
            SyntaxKind::Int | SyntaxKind::Float | SyntaxKind::Unary
        );
        is_number.then(|| text.parse::<f64>().ok()).flatten()
    };
    match node.kind() {
        SyntaxKind::Bool => Some(Value::Bool(node.cast::<ast::Bool>()?.get())),
        SyntaxKind::Str => Some(Value::Text(node.cast::<ast::Str>()?.get().into())),
        SyntaxKind::Array => {
            let items = node.children().filter(|child| {
                !child.kind().is_trivia()
                    && !matches!(
                        child.kind(),
                        SyntaxKind::LeftParen | SyntaxKind::RightParen | SyntaxKind::Comma
                    )
            });
            items.map(number).collect::<Option<_>>().map(Value::Numbers)
        }
        _ => number(node).map(Value::Number),
    }
}

fn text_value(argument: &Argument) -> Option<String> {
    match value(argument.value.get())? {
        Value::Text(text) => Some(text),
        _ => None,
    }
}

/// The nodes with what `#` starts, and whether they are only spaces.
fn is_space(node: &LinkedNode) -> bool {
    matches!(
        node.kind(),
        SyntaxKind::Space | SyntaxKind::Parbreak | SyntaxKind::Semicolon
    )
}

/// The question that a node calls, if this program can change it.
fn question<'a>(node: &LinkedNode<'a>) -> Option<(Call<'a>, Kind)> {
    let call = Call::new(node)?;
    let (kind, count) = match call.name {
        "question" => (Kind::Choice, 2),
        "open" => (Kind::Open, 2),
        "numeric" => (Kind::Number, 3),
        _ => return None,
    };
    let given = call.positional().count();
    let is_right = if kind == Kind::Choice {
        given >= count
    } else {
        given == count
    };
    let has_name = call.positional().next().and_then(text_value).is_some();
    (is_right && has_name && call.body().is_some()).then_some((call, kind))
}

/// Finds the parts of a source.
pub(crate) fn places<'a>(root: &LinkedNode<'a>) -> Places<'a> {
    let mut places = Places {
        start: 0,
        settings: None,
        parts: Vec::new(),
    };
    let nodes: Vec<_> = root.children().collect();
    let settings = nodes.iter().position(|node| {
        if node.kind() == SyntaxKind::ShowRule {
            places.settings = settings_call(node);
        }
        places.settings.is_some()
    });
    let settings = settings.map_or(0, |index| index + 1);
    if let Some(node) = settings.checked_sub(1).and_then(|i| nodes.get(i)) {
        places.start = node.range().end;
    }
    split(&nodes[settings..], None, &mut places.parts);
    places
}

/// The call in `#show: exam.with(…)`.
fn settings_call<'a>(rule: &LinkedNode<'a>) -> Option<Call<'a>> {
    let node = rule.children().find(|n| n.kind() == SyntaxKind::FuncCall)?;
    let callee = node.children().next()?;
    if callee.get().full_text() != "exam.with" {
        return None;
    }
    let list = node.children().find(|n| n.kind() == SyntaxKind::Args)?;
    // The name is not that of a variable.
    let mut arguments = Vec::new();
    for child in list.children() {
        if let Some(named) = child.get().cast::<ast::Named>() {
            let value = child.children().rfind(|n| !n.kind().is_trivia())?;
            arguments.push(Argument {
                name: Some(named.name().as_str()),
                node: child.clone(),
                value,
                trailing: false,
            });
        }
    }
    Some(Call {
        node,
        name: "exam",
        arguments,
    })
}

type Group = (String, Range<usize>);

fn split<'a>(nodes: &[LinkedNode<'a>], group: Option<&Group>, parts: &mut Vec<Place<'a>>) {
    let mut text: Vec<LinkedNode<'a>> = Vec::new();
    let mut index = 0;
    while let Some(node) = nodes.get(index) {
        index += 1;
        if node.kind() == SyntaxKind::Hash
            && let Some(code) = nodes.get(index)
        {
            if let Some(mut found) = special(code, group, node.offset()) {
                end_text(&mut text, parts);
                parts.append(&mut found);
                index += 1;
                continue;
            }
            text.extend([node.clone(), code.clone()]);
            index += 1;
            continue;
        }
        text.push(node.clone());
    }
    end_text(&mut text, parts);
}

fn end_text<'a>(text: &mut Vec<LinkedNode<'a>>, parts: &mut Vec<Place<'a>>) {
    let is_end = |node: &LinkedNode| !is_space(node);
    if let Some(first) = text.iter().position(is_end)
        && let Some(last) = text.iter().rposition(is_end)
    {
        let nodes = text[first..=last].to_vec();
        parts.push(Place {
            range: nodes[0].range().start..text[last].range().end,
            alone: true,
            element: None,
            kind: PlaceKind::Text(nodes),
        });
    }
    text.clear();
}

/// The questions of an element, a question, or the place of a group.
fn special<'a>(
    code: &LinkedNode<'a>,
    group: Option<&Group>,
    start: usize,
) -> Option<Vec<Place<'a>>> {
    let range = start..code.range().end;
    if let Some((call, kind)) = question(code) {
        return Some(vec![Place {
            range,
            alone: true,
            element: None,
            kind: PlaceKind::Question {
                call,
                kind,
                group: group.cloned(),
            },
        }]);
    }
    let call = Call::new(code)?;
    let name = text_value(call.positional().next()?)?;
    match call.name {
        "insert-group" | "shuffle-group" if call.positional().count() == 1 => Some(vec![Place {
            range,
            alone: true,
            element: None,
            kind: PlaceKind::Group(call, name),
        }]),
        "element" if group.is_none() && call.positional().count() == 2 => {
            let body = call.body()?;
            let place = call.positional().next()?.value.range();
            let mut parts = Vec::new();
            split(&body.nodes, Some(&(name, place)), &mut parts);
            // Without a question, the element is some code as another one.
            let is_question = |p: &Place| matches!(p.kind, PlaceKind::Question { .. });
            if !parts.iter().any(is_question) {
                return None;
            }
            for part in &mut parts {
                part.element = Some(range.clone());
            }
            if let [part] = &mut parts[..] {
                part.range = range;
            } else {
                parts.iter_mut().for_each(|part| part.alone = false);
            }
            Some(parts)
        }
        _ => None,
    }
}

impl Outline {
    pub fn new(source: &str) -> Self {
        let root = typst_syntax::parse(source);
        let root = LinkedNode::new(&root);
        let places = places(&root);
        let line = |offset: usize| source[..offset].matches('\n').count() + 1;
        let mut groups: Vec<String> = Vec::new();
        let parts = places.parts.iter().map(|place| {
            let content = content(&place.kind);
            if let Content::Question(Question {
                group: Some(name), ..
            })
            | Content::Group { name, .. } = &content
                && !groups.contains(name)
            {
                groups.push(name.clone());
            }
            Part {
                first_line: line(place.range.start),
                last_line: line(place.range.end),
                movable: place.alone,
                content,
            }
        });
        let parts = parts.collect();
        let mut problems = Vec::new();
        errors(&root, &mut |offset, message| {
            problems.push(Problem {
                line: line(offset),
                message,
            });
        });
        Self {
            settings: places.settings.map(|call| settings(&call)),
            parts,
            groups,
            problems,
        }
    }
}

/// The scoring strategies are in a dictionary.
fn settings(call: &Call) -> Options {
    let mut options = call.options();
    if let Some(scoring) = call.named("scoring").and_then(|a| strategies(&a.value)) {
        options.others.retain(|name| name != "scoring");
        for (name, value) in scoring {
            options
                .values
                .push((format!("scoring.{name}"), Value::Text(value)));
        }
    }
    options
}

pub(crate) fn strategies(node: &LinkedNode) -> Option<Vec<(String, String)>> {
    let dictionary = node.get().cast::<ast::Dict>()?;
    let items = dictionary.items().map(|item| match item {
        ast::DictItem::Named(named) => match named.expr() {
            ast::Expr::Str(text) => Some((named.name().get().to_string(), text.get().into())),
            _ => None,
        },
        _ => None,
    });
    items.collect()
}

fn content(kind: &PlaceKind) -> Content {
    match kind {
        PlaceKind::Text(nodes) => Content::Text {
            body: rich::read(nodes.iter().map(LinkedNode::get)),
        },
        PlaceKind::Group(call, name) => Content::Group {
            name: name.clone(),
            shuffle: call.name == "shuffle-group",
            options: call.options(),
        },
        PlaceKind::Question { call, kind, group } => {
            let name = call.positional().next().and_then(text_value);
            let answers = answers(call, *kind).map(|argument| match answer_call(argument) {
                Some(call) => Answer {
                    good: Some(call.name == "good"),
                    body: call.body().map(|body| body.read()).unwrap_or_default(),
                    options: call.options(),
                },
                None => Answer {
                    good: None,
                    body: vec![Piece::code(argument.node.get().full_text())],
                    options: Options::default(),
                },
            });
            let answers: Vec<_> = answers.collect();
            let body = call.body().map(|body| body.read()).unwrap_or_default();
            let inside = ["#choices", "#open-answer", "#numeric-answer", "#box-only"];
            let answers_inside = body.iter().any(|piece| {
                matches!(piece, Piece::Code { code, .. } if inside.iter().any(|name| code.contains(name)))
            });
            let target = (*kind == Kind::Number)
                .then(|| call.positional().nth(1))
                .flatten();
            Content::Question(Question {
                kind: *kind,
                name: name.unwrap_or_default(),
                group: group.as_ref().map(|(name, _)| name.clone()),
                body,
                answers,
                answers_inside,
                options: call.options(),
                target: target.map(|argument| match text_value(argument) {
                    Some(text) => text,
                    None => argument.value.get().full_text().into(),
                }),
            })
        }
    }
}

fn errors(node: &LinkedNode, found: &mut impl FnMut(usize, String)) {
    if node.kind() == SyntaxKind::Error {
        let (errors, _) = node.get().errors_and_warnings();
        for error in errors {
            found(node.offset(), error.message.to_string());
        }
    } else if node.get().diagnosis().errors {
        for child in node.children() {
            errors(&child, found);
        }
    }
}

/// What a source does with a group.
#[derive(Default)]
pub(crate) struct Uses {
    /// Where its questions are printed, or shuffled, by the text itself.
    pub places: Vec<usize>,
    /// Where it loses the questions that it has, and whether the text itself does it.
    pub clears: Vec<(Range<usize>, bool)>,
    /// Whether some code may use it.
    pub is_known: bool,
}

/// Looks everywhere in the code for a group.
pub(crate) fn uses(root: &LinkedNode, group: &str) -> Uses {
    let mut uses = Uses::default();
    let (mut is_computed, mut is_written) = (false, false);
    let mut nodes = vec![(root.clone(), false, false)];
    while let Some((node, is_later, is_question)) = nodes.pop() {
        if let Some(text) = node.get().cast::<ast::Str>() {
            // The name of a question is not that of a group.
            is_written |= !is_question && text.get() == group;
        }
        let mut is_named = false;
        if let Some(call) = node.get().cast::<ast::FuncCall>() {
            let callee = call.callee().to_untyped().full_text();
            let function = callee.rsplit('.').next().unwrap_or_default();
            let prints = matches!(
                function,
                "insert-group" | "copy-group" | "shuffled" | "shuffle-group"
            );
            let first = call.args().items().find_map(|argument| match argument {
                ast::Arg::Pos(value) => Some(value),
                _ => None,
            });
            match first {
                Some(ast::Expr::Str(text)) if text.get() == group => {
                    uses.is_known |= prints || function == "element";
                    if prints && !is_later {
                        uses.places.push(node.offset());
                    }
                    if function == "clear-group" && !is_later {
                        let is_text = node.parent().is_some_and(|n| n.parent().is_none());
                        uses.clears.push((node.range(), is_text));
                    }
                }
                Some(ast::Expr::Str(_)) | None => {}
                Some(_) => is_computed |= prints,
            }
            is_named = matches!(function, "question" | "open" | "numeric");
        }
        // What a function has is only used where it is called.
        let is_later =
            is_later || matches!(node.kind(), SyntaxKind::LetBinding | SyntaxKind::Closure);
        let is_args = node.kind() == SyntaxKind::Args;
        let mut is_first = is_question && is_args;
        for child in node.children() {
            let is_name = if is_args {
                let is_value = child.get().cast::<ast::Expr>().is_some();
                is_value && std::mem::take(&mut is_first)
            } else {
                is_named && child.kind() == SyntaxKind::Args
            };
            nodes.push((child, is_later, is_name));
        }
    }
    uses.is_known |= is_computed && is_written;
    uses.places.sort_unstable();
    uses.clears.sort_unstable_by_key(|(range, _)| range.start);
    uses
}
