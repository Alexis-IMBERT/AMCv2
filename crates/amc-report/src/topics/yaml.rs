//! Reads YAML files like the parser of AMC, which follows YAML 1.0.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::LazyLock,
};

use amc_scoring::Value;
use regex::Regex;
use saphyr_parser::{Event, Parser, ScalarStyle};
use sha2::{Digest, Sha256};

/// Largest number of values, with those that are repeated by an alias.
const LARGEST: usize = 100_000;
/// Largest number of values that the configurations give to a topic, and how
/// many of them can use each other. [`LARGEST`] is for all the topics.
const LARGEST_CONFIGURATIONS: usize = 10_000;
const DEEPEST_CONFIGURATIONS: usize = 100;

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Null,
    /// Text without quotes: it can be a number.
    Plain(String),
    Quoted(String),
    List(Vec<Node>),
    Map(Vec<(String, Node)>),
}

impl Node {
    pub fn get(&self, key: &str) -> Option<&Node> {
        match self {
            Self::Map(entries) => {
                let entry = entries.iter().find(|(name, _)| name == key);
                entry.map(|(_, value)| value).filter(|v| **v != Self::Null)
            }
            _ => None,
        }
    }

    fn set(&mut self, key: &str, value: Node) {
        if let Self::Map(entries) = self {
            match entries.iter_mut().find(|(name, _)| name == key) {
                Some(entry) => entry.1 = value,
                None => entries.push((key.to_owned(), value)),
            }
        }
    }

    /// Items of a list, or this single value.
    pub fn items(&self) -> &[Node] {
        match self {
            Self::Null => &[],
            Self::List(items) => items,
            one => std::slice::from_ref(one),
        }
    }

    /// `None` for a list or for a map.
    pub fn value(&self) -> Option<Value> {
        match self {
            Self::Null => Some(Value::Undef),
            Self::Plain(text) => Some(typed(text)),
            Self::Quoted(text) => Some(Value::Text(text.clone())),
            Self::List(_) | Self::Map(_) => None,
        }
    }

    pub fn text(&self) -> Option<String> {
        self.value().map(|value| value.to_string())
    }

    pub fn number(&self) -> Option<f64> {
        let value = self.value()?;
        Value::is_numeric_text(&value.to_string()).then(|| value.number())
    }

    pub fn boolean(&self) -> Option<bool> {
        let text = self.text()?.to_ascii_lowercase();
        match text.as_str() {
            "1" | "y" | "yes" | "true" | "on" => Some(true),
            "" | "0" | "n" | "no" | "false" | "off" => Some(false),
            _ => None,
        }
    }

    /// Completes a value with those of another one, like the module
    /// `Hash::Merge` of Perl: this one comes first, and lists are joined.
    pub fn merge(self, other: &Node) -> Node {
        match (self, other) {
            (Self::Map(entries), Self::Map(others)) => {
                let mut merged = Self::Map(entries);
                for (key, other) in others {
                    let own = match &merged {
                        Self::Map(entries) => entries.iter().find(|(name, _)| name == key),
                        _ => None,
                    };
                    let value = match own {
                        Some((_, own)) => own.clone().merge(other),
                        None => other.clone(),
                    };
                    merged.set(key, value);
                }
                merged
            }
            (Self::List(mut items), Self::List(others)) => {
                items.extend(others.iter().cloned());
                Self::List(items)
            }
            (Self::List(mut items), Self::Plain(_) | Self::Quoted(_)) => {
                items.push(other.clone());
                Self::List(items)
            }
            (own, _) => own,
        }
    }
}

/// Number written without quotes. The parser of AMC ignores commas: `1,000`
/// is a thousand. `yes` and `no` stay texts, so that they can be codes.
fn typed(text: &str) -> Value {
    static DECIMAL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^[-+]?([0-9][0-9,]*\.[0-9]*([eE][-+][0-9]+)?|0|[1-9][0-9,]*)$")
            .expect("valid expression")
    });
    let digits = text.replace(',', "");
    let (sign, unsigned) = match digits.strip_prefix('-') {
        Some(unsigned) => (-1, unsigned),
        None => (1, digits.strip_prefix('+').unwrap_or(&digits)),
    };
    let integer = |digits: &str, base| {
        let number = i128::from_str_radix(digits, base).ok()?;
        (!digits.starts_with(['+', '-'])).then(|| Value::from_integer(sign * number))
    };
    if DECIMAL.is_match(text) {
        let number = integer(unsigned, 10);
        return number.unwrap_or_else(|| Value::Number(Value::Text(digits).number()));
    }
    let other_base = match unsigned.strip_prefix('0') {
        Some(rest) => match rest.strip_prefix('x') {
            Some(rest) => integer(rest, 16),
            None => integer(rest, 8),
        },
        None => None,
    };
    other_base.unwrap_or_else(|| Value::Text(text.to_owned()))
}

fn plain(text: &str) -> Node {
    match text {
        "" | "~" | "null" | "Null" | "NULL" => Node::Null,
        _ => Node::Plain(text.to_owned()),
    }
}

/// Reads the first document of a file.
fn parse(text: &str) -> Result<Node, String> {
    let first = match read(text) {
        Ok(node) => return Ok(node),
        Err(reason) => reason,
    };
    // `format: %{name}` is valid for AMC, but not in recent versions of YAML.
    static SPECIAL: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?m)^([ ]*(?:- +)*(?:[A-Za-z_]+: +)?)([%@`].*?)((?: +#.*)?\r?)$")
            .expect("valid expression")
    });
    let quoted = SPECIAL.replace_all(text, |captures: &regex::Captures| {
        let value = captures[2].trim_end().replace('\'', "''");
        format!("{}'{value}'{}", &captures[1], &captures[3])
    });
    read(&quoted).map_err(|_| first)
}

enum Open {
    List(Vec<Node>),
    /// With the key whose value is not read yet.
    Map(Vec<(String, Node)>, Option<String>),
}

fn read(text: &str) -> Result<Node, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut open: Vec<(Open, usize)> = Vec::new();
    let mut named: HashMap<usize, (Node, usize)> = HashMap::new();
    let mut count = 0;
    for event in Parser::new_from_str(text) {
        let (event, position) = event.map_err(|error| error.to_string())?;
        let (node, anchor) = match event {
            Event::Scalar(text, ScalarStyle::Plain, anchor, _) => (plain(&text), anchor),
            Event::Scalar(text, _, anchor, _) => (Node::Quoted(text.into_owned()), anchor),
            Event::SequenceStart(anchor, ..) => {
                open.push((Open::List(Vec::new()), anchor));
                continue;
            }
            Event::MappingStart(anchor, ..) => {
                open.push((Open::Map(Vec::new(), None), anchor));
                continue;
            }
            Event::SequenceEnd | Event::MappingEnd => match open.pop() {
                Some((Open::List(items), anchor)) => (Node::List(items), anchor),
                Some((Open::Map(entries, _), anchor)) => (Node::Map(entries), anchor),
                None => continue,
            },
            Event::Alias(anchor) => {
                let known = named.get(&anchor);
                let (node, size) = known.ok_or("an alias contains itself")?;
                count += size;
                if count > LARGEST {
                    return Err("too many values".into());
                }
                (node.clone(), 0)
            }
            Event::DocumentEnd => return Ok(Node::Null),
            _ => continue,
        };
        count += 1;
        if anchor > 0 {
            named.insert(anchor, (node.clone(), size(&node)));
        }
        match open.last_mut() {
            None => return Ok(node),
            Some((Open::List(items), _)) => items.push(node),
            Some((Open::Map(entries, key), _)) => match key.take() {
                None => {
                    let line = position.start.line();
                    let name = node.text();
                    let name = name.ok_or_else(|| format!("invalid name at line {line}"))?;
                    *key = Some(name);
                }
                Some(key) => {
                    // The last one replaces the others.
                    entries.retain(|(name, _)| *name != key);
                    entries.push((key, node));
                }
            },
        }
    }
    Ok(Node::Null)
}

fn size(node: &Node) -> usize {
    1 + match node {
        Node::List(items) => items.iter().map(size).sum(),
        Node::Map(entries) => entries.iter().map(|(_, value)| size(value)).sum(),
        _ => 0,
    }
}

/// Reads a file and those that it includes, which complete it.
#[derive(Default)]
pub struct Loader {
    /// All the files that were read.
    pub files: Vec<PathBuf>,
    pub problems: Vec<String>,
    content: Sha256,
}

impl Loader {
    /// Fingerprint of the content of all the files.
    pub fn fingerprint(&self) -> Vec<u8> {
        self.content.clone().finalize().to_vec()
    }

    pub fn load(&mut self, path: &Path) -> Node {
        self.load_from(path, &mut Vec::new())
    }

    fn load_from(&mut self, path: &Path, parents: &mut Vec<PathBuf>) -> Node {
        let name = path.display();
        let text = std::fs::read(path).map_err(|error| error.to_string());
        if let Ok(bytes) = &text {
            // The length separates the files.
            self.content.update((bytes.len() as u64).to_le_bytes());
            self.content.update(bytes);
        }
        let text = text.map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        self.files.push(path.to_owned());
        let mut node = match text.and_then(|text| parse(&text)) {
            Ok(node @ (Node::Map(_) | Node::Null)) => node,
            Ok(_) => {
                self.problems.push(format!("{name}: names are missing"));
                Node::Null
            }
            Err(reason) => {
                self.problems.push(format!("{name}: {reason}"));
                Node::Null
            }
        };
        let includes = node.get("include").cloned().unwrap_or(Node::Null);
        parents.push(path.to_owned());
        for include in includes.items() {
            let Some(include) = include.text() else {
                self.problems.push(format!("{name}: invalid include"));
                continue;
            };
            let file = path.parent().unwrap_or(Path::new("")).join(&include);
            if !file.is_file() {
                let problem = format!("{name}: {include} is not found");
                self.problems.push(problem);
            } else if parents.contains(&file) || self.files.len() > 100 {
                let problem = format!("{name}: {include} is included too many times");
                self.problems.push(problem);
            } else {
                let included = self.load_from(&file, parents);
                node = match node {
                    Node::Null => included,
                    node => node.merge(&included),
                };
            }
        }
        parents.pop();
        node
    }
}

/// Completes a topic with the configurations that it names. Fails if they are
/// too large. `total` counts the values that they give to all the topics.
pub fn with_configurations(
    topic: &Node,
    all: &Node,
    total: &mut usize,
    problems: &mut Vec<String>,
) -> Result<Node, String> {
    let mut configurations = Configurations {
        all,
        parents: Vec::new(),
        count: 0,
        allowed: LARGEST_CONFIGURATIONS.min(LARGEST.saturating_sub(*total)),
        problems,
    };
    let result = configurations.complete(topic);
    *total += configurations.count;
    result
}

struct Configurations<'a> {
    all: &'a Node,
    /// Those that are being completed.
    parents: Vec<String>,
    /// Number of values that were added.
    count: usize,
    allowed: usize,
    problems: &'a mut Vec<String>,
}

impl Configurations<'_> {
    fn complete(&mut self, topic: &Node) -> Result<Node, String> {
        let mut result = topic.clone();
        for name in topic.get("conf").map_or(&[][..], Node::items) {
            let name = name.text().unwrap_or_default();
            let configuration = self.all.get("conf").and_then(|all| all.get(&name));
            let Some(configuration) = configuration else {
                let problem = format!("configuration {name:?} is unknown");
                self.problems.push(problem);
                continue;
            };
            if self.parents.contains(&name) {
                let problem = format!("configuration {name:?} uses itself");
                self.problems.push(problem);
                continue;
            }
            let count = self.count + size(configuration);
            if count > self.allowed || self.parents.len() >= DEEPEST_CONFIGURATIONS {
                return Err("its configurations are too large".into());
            }
            // Only what is copied: a refused configuration takes no time.
            self.count = count;
            self.parents.push(name);
            let configuration = self.complete(configuration)?;
            self.parents.pop();
            result = result.merge(&configuration);
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(text: &str) -> Node {
        parse(&format!("k: {text}"))
            .unwrap()
            .get("k")
            .cloned()
            .unwrap_or(Node::Null)
    }

    /// The expected values are those of the module `YAML::Syck` of Perl.
    #[test]
    fn reads_values_like_amc() {
        for (text, expected) in [
            ("3,", "3"),
            ("1,000.5", "1000.5"),
            ("007", "7"),
            ("08", "08"),
            ("0x1F", "31"),
            ("1.50", "1.5"),
            ("1.", "1"),
            ("+3", "3"),
            ("-3", "-3"),
            ("1.5e+3", "1500"),
            ("1.5e3", "1.5e3"),
            ("1_000", "1_000"),
            ("0.10", "0.1"),
            ("\"3,\"", "3,"),
            ("'it''s'", "it's"),
            ("a#b", "a#b"),
            ("a #b", "a"),
            ("~", ""),
            ("%{name}: it's  # b", "%{name}: it's"),
            ("2+", "2+"),
        ] {
            assert_eq!(value(text).text().as_deref(), Some(expected), "{text}");
        }
        assert_eq!(value("yes").boolean(), Some(true));
        assert_eq!(value("N").text().as_deref(), Some("N"));
        assert_eq!(value("a").number(), None);
        assert_eq!(value("\".5\"").number(), Some(0.5));
    }

    #[test]
    fn merges_like_amc() {
        let left = parse("a: 1\nl: [1, 2]\nm: {x: 1}\ns: 1").unwrap();
        let right = parse("a: 2\nb: 3\nl: [3]\nm: {x: 2, y: 3}\ns: [4]").unwrap();
        let expected = parse("a: 1\nl: [1, 2, 3]\nm: {x: 1, y: 3}\ns: 1\nb: 3").unwrap();
        assert_eq!(left.merge(&right), expected);
    }

    #[test]
    fn limits_aliases() {
        let mut text = String::from("a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n");
        for i in 1..12 {
            let alias = format!("*a{}, ", i - 1).repeat(10);
            text += &format!("a{i}: &a{i} [{alias}]\n");
        }
        assert_eq!(parse(&text), Err("too many values".into()));
        assert!(parse("a: &a [*a]").is_err());
        assert_eq!(
            parse("a: &x {b: 1}\nd: *x").unwrap().get("d"),
            Some(&value("{b: 1}"))
        );
    }

    #[test]
    fn completes_with_nested_configurations() {
        let all = parse("conf:\n  a: {conf: b, x: 1}\n  b: {conf: a, y: 2}").unwrap();
        let mut problems = Vec::new();
        let topic = parse("conf: [a, c]").unwrap();
        let topic = with_configurations(&topic, &all, &mut 0, &mut problems).unwrap();
        assert_eq!(topic.get("y"), Some(&Node::Plain("2".into())));
        let expected = ["\"a\" uses itself", "\"c\" is unknown"];
        assert_eq!(problems, expected.map(|p| format!("configuration {p}")));
    }

    #[test]
    fn limits_configurations() {
        let complete = |count: usize, uses: &dyn Fn(usize) -> String| {
            let mut text = String::from("conf:\n");
            for i in 0..count {
                text += &format!("  c{i}: {{conf: {}}}\n", uses(i + 1));
            }
            text += &format!("  c{count}: {{x: 1}}\n");
            let topic = parse("conf: c0").unwrap();
            with_configurations(&topic, &parse(&text).unwrap(), &mut 0, &mut Vec::new())
        };
        let chain = |next: usize| format!("c{next}");
        assert!(complete(99, &chain).unwrap().get("x").is_some());
        assert!(complete(5000, &chain).is_err());
        // Each one uses the next one twice.
        let twice = |next: usize| format!("[c{next}, c{next}]");
        assert!(complete(5, &twice).unwrap().get("x").is_some());
        assert!(complete(26, &twice).is_err());

        // Many topics use the same configuration.
        let list = "x, ".repeat(9000);
        let all = parse(&format!("conf: {{a: {{levels: [{list}]}}}}")).unwrap();
        let topic = parse("conf: a").unwrap();
        let mut total = 0;
        let mut complete = || with_configurations(&topic, &all, &mut total, &mut Vec::new());
        let results: Vec<_> = (0..100).map(|_| complete().is_ok()).collect();
        assert_eq!(results.iter().filter(|ok| **ok).count(), 11);
    }
}
