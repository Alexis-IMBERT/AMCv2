//! The files of positions and of questions, from the metadata of the document.

use std::{
    collections::{BTreeMap, HashMap},
    fmt::Write,
};

use serde_json::Value;
use typst::{
    foundations::{Label, Selector},
    introspection::{Introspector, MetadataElem},
    layout::Point,
    utils::PicoStr,
};
use typst_layout::PagedDocument;

use crate::{Error, Result};

/// Points of a PDF file in an inch.
const POINTS: f64 = 72.0;

/// Something that the library says about its place.
struct Item {
    x: f64,
    y: f64,
    value: Value,
}

impl Item {
    fn new(position: Point, value: &typst::foundations::Value) -> Self {
        let mut value = serde_json::to_value(value).unwrap_or_default();
        on_one_line(&mut value);
        Self {
            x: position.x.to_pt(),
            y: position.y.to_pt(),
            value,
        }
    }
    fn text(&self, key: &str) -> &str {
        self.value[key].as_str().unwrap_or_default()
    }
    fn number(&self, key: &str) -> f64 {
        self.value[key].as_f64().unwrap_or_default()
    }
    fn integer(&self, key: &str) -> i64 {
        self.value[key].as_i64().unwrap_or_default()
    }
}

/// Each line of the files is about one thing. As in LaTeX, the end of a line in a
/// text, such as a long scoring strategy, is a space.
fn on_one_line(value: &mut Value) {
    match value {
        Value::String(text) if text.contains(['\n', '\r']) => {
            *text = text
                .split(['\n', '\r'])
                .map(str::trim)
                .collect::<Vec<_>>()
                .join(" ");
        }
        Value::Array(values) => values.iter_mut().for_each(on_one_line),
        Value::Object(values) => values.values_mut().for_each(on_one_line),
        _ => {}
    }
}

/// Numbers of the questions, in the order where they appear, as in AMC.
#[derive(Default)]
struct Numbers(HashMap<String, usize>);

impl Numbers {
    /// Number of a question, and whether it is new.
    fn get(&mut self, name: &str) -> (usize, bool) {
        let next = self.0.len() + 1;
        let number = *self.0.entry(name.to_owned()).or_insert(next);
        (number, number == next)
    }
}

/// Content of the `.xy` and `.amc` files.
pub(crate) fn write(document: &PagedDocument) -> Result<(String, String)> {
    let label = Label::new(PicoStr::intern("amc")).expect("the name is not empty");
    let introspector = document.introspector();
    let mut positions = String::new();
    let mut description = String::new();
    let mut numbers = Numbers::default();
    let mut pages: BTreeMap<usize, Vec<Item>> = BTreeMap::new();
    let mut has_exam = false;
    for content in introspector.query(&Selector::Label(label)) {
        let (Some(metadata), Some(location)) =
            (content.to_packed::<MetadataElem>(), content.location())
        else {
            continue;
        };
        let Some(position) = introspector.position(location) else {
            continue;
        };
        let item = Item::new(position.point, &metadata.value);
        match item.text("kind") {
            "message" => message(&item, &mut numbers, &mut description, &mut positions),
            "position" => {
                has_exam |= item.text("command") == "with";
                command(&item, &mut numbers, &mut positions);
            }
            _ => pages.entry(position.page.get()).or_default().push(item),
        }
    }
    if !has_exam {
        return Err(Error::NoExam);
    }
    for (number, items) in &pages {
        let size = document.pages()[number - 1].frame.size();
        let size = (size.x.to_pt(), size.y.to_pt());
        page(items, size, &mut numbers, &mut positions, &mut description);
    }
    Ok((positions, description))
}

/// A line about the marking. `Q=` is followed by the number of the question.
fn message(item: &Item, numbers: &mut Numbers, description: &mut String, positions: &mut String) {
    let mut line = |text: &str| {
        // Writing to a text cannot fail.
        let _ = writeln!(description, "\\message{{{text}}}");
    };
    if let Some(name) = item.value["question"].as_str() {
        let (number, is_new) = numbers.get(name);
        if is_new {
            line(&format!("NUM={number}={name}"));
        }
        line(&format!("Q={number}"));
        let _ = writeln!(positions, "\\question{{{number}}}{{{name}}}");
    } else {
        line(item.text("text"));
    }
}

/// A line of the file of positions that is about no place.
fn command(item: &Item, numbers: &mut Numbers, positions: &mut String) {
    let _ = write!(positions, "\\{}", item.text("command"));
    for argument in item.value["arguments"].as_array().into_iter().flatten() {
        let text = match argument {
            Value::String(text) => text.clone(),
            // Number of a sheet and of a question, or of a question only.
            Value::Object(names) => {
                let number = numbers
                    .get(names["question"].as_str().unwrap_or_default())
                    .0;
                match names.get("copy") {
                    Some(copy) => format!("{copy},{number}"),
                    None => number.to_string(),
                }
            }
            other => other.to_string(),
        };
        let _ = write!(positions, "{{{text}}}");
    }
    positions.push('\n');
}

fn page(
    items: &[Item],
    (width, height): (f64, f64),
    numbers: &mut Numbers,
    positions: &mut String,
    description: &mut String,
) {
    let Some(page) = items.iter().find(|item| item.text("kind") == "page") else {
        return;
    };
    let name = format!("{}/{}", page.integer("copy"), page.integer("page"));
    let size = format!("{{{}in}}{{{}in}}", width / POINTS, height / POINTS);
    if page.value["positions"] == true {
        let check = page.integer("check");
        let _ = writeln!(positions, "\\page{{{name}/{check}}}{size}{size}");
    }
    for item in items.iter().filter(|item| item.text("kind") == "box") {
        let mut place = item.text("name").to_owned();
        if let Some(question) = item.value["question"].as_str() {
            let number = numbers.get(question).0;
            place = format!("{place}:{question}:{number},{}", item.integer("answer"));
        }
        let character = item.value["char"].as_str();
        if page.value["positions"] != true {
            // The catalog only tells what is written in the boxes.
            if let Some(character) = character {
                let _ = writeln!(description, "\\answer{{{name}:{place}}}{{{character}}}");
            }
            continue;
        }
        let shape = item.text("shape");
        for (x, y) in [
            (item.x, item.y),
            (
                item.x + item.number("width"),
                item.y + item.number("height"),
            ),
        ] {
            let (x, y) = (x / POINTS, (height - y) / POINTS);
            let _ = writeln!(
                positions,
                "\\tracepos{{{name}:{place}}}{{{x}in}}{{{y}in}}{{{shape}}}"
            );
        }
        if let Some(character) = character {
            let _ = writeln!(positions, "\\boxchar{{{name}:{place}}}{{{character}}}");
        }
    }
}
