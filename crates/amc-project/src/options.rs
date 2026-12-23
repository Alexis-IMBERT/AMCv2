use std::path::Path;

use roxmltree::Node;
use serde::Serialize;

use crate::{Error, Result};

/// Value of a project option.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Value {
    Text(String),
    Group(Options),
}

/// Content of `options.xml`, in file order.
///
/// Every entry is kept, including those this version does not know. A key can
/// appear several times: AMC writes lists that way.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Options(Vec<(String, Value)>);

impl Options {
    pub fn read(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).map_err(Error::io(path))?;
        Self::parse(&text).map_err(|source| Error::Xml {
            path: path.to_owned(),
            source,
        })
    }

    pub fn parse(xml: &str) -> std::result::Result<Self, roxmltree::Error> {
        let document = roxmltree::Document::parse(xml)?;
        Ok(Self::from_node(document.root_element()))
    }

    /// Changes some text values of a file, or adds them, and leaves the other
    /// keys and the comments as they are. A key that was repeated keeps only
    /// the new value: do not use it for lists.
    ///
    /// Values that XML cannot contain are ignored.
    pub fn edit(
        xml: &str,
        values: &[(&str, &str)],
    ) -> std::result::Result<String, roxmltree::Error> {
        let document = roxmltree::Document::parse(xml)?;
        let root = document.root_element();
        let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();
        let mut added = String::new();
        for (key, value) in values {
            if !is_name(key) || value.chars().any(|c| c.is_control() && c != '\t') {
                continue;
            }
            let value = value.replace('&', "&amp;").replace('<', "&lt;");
            let mut element = format!("<{key}>{}</{key}>", value.replace('>', "&gt;"));
            let same = |node: &Node| node.is_element() && node.tag_name().name() == *key;
            let mut found = root.children().filter(same).peekable();
            if found.peek().is_none() {
                added += &format!("  {element}\n");
            }
            // The first one receives the value, the others would hide it.
            edits.extend(found.map(|node| (node.range(), std::mem::take(&mut element))));
        }
        if !added.is_empty() {
            let range = root.range();
            let text = &xml[range.clone()];
            edits.push(if text.ends_with("/>") {
                let name = text[1..].split(|c: char| c.is_whitespace() || c == '/');
                let name = name.into_iter().next().unwrap_or_default();
                (range.end - 2..range.end, format!(">\n{added}</{name}>"))
            } else {
                let end = range.start + text.rfind("</").unwrap_or(text.len());
                (end..end, added)
            });
        }
        edits.sort_by_key(|(range, _)| range.start);
        let mut edited = xml.to_owned();
        for (range, text) in edits.into_iter().rev() {
            edited.replace_range(range, &text);
        }
        Ok(edited)
    }

    fn from_node(node: Node) -> Self {
        let entries = node.children().filter(Node::is_element).map(|child| {
            let value = if child.children().any(|n| n.is_element()) {
                Value::Group(Self::from_node(child))
            } else {
                // A comment can split the text into several nodes.
                let text = child.children().filter(Node::is_text);
                Value::Text(text.filter_map(|n| n.text()).collect())
            };
            (child.tag_name().name().to_owned(), value)
        });
        Self(entries.collect())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.0.iter().map(|(key, value)| (key.as_str(), value))
    }

    /// First text value of `key`. An option can be present but empty.
    pub fn text(&self, key: &str) -> Option<&str> {
        self.iter().find_map(|(k, value)| match value {
            Value::Text(text) if k == key => Some(text.as_str()),
            _ => None,
        })
    }

    /// First group of options named `key`.
    pub fn group(&self, key: &str) -> Option<&Options> {
        self.iter().find_map(|(k, value)| match value {
            Value::Group(group) if k == key => Some(group),
            _ => None,
        })
    }
}

/// Whether an XML element can have this name, without a namespace.
fn is_name(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_unknown_and_repeated_options() {
        let options =
            Options::parse("<project><docs>a</docs><docs>b</docs><ext_x>1</ext_x></project>")
                .unwrap();
        let entries: Vec<_> = options.iter().map(|(key, _)| key).collect();
        assert_eq!(entries, ["docs", "docs", "ext_x"]);
    }

    #[test]
    fn distinguishes_empty_from_absent() {
        let options = Options::parse("<project><a></a><b/></project>").unwrap();
        assert_eq!(options.text("a"), Some(""));
        assert_eq!(options.text("b"), Some(""));
        assert_eq!(options.text("c"), None);
    }

    #[test]
    fn edits_only_the_given_values() {
        let xml = "<?xml version='1.0'?>\r\n<project a='1'>\r\n  <!-- <b>é</b> -->\n  \
                   <b>1</b> <c><b>2</b></c><b>3</b>\n  <d/>\n</project >\n<!-- end -->";
        let edited = Options::edit(xml, &[("b", "x<&>"), ("d", "y"), ("e", "é"), ("1", "z")]);
        assert_eq!(
            edited.unwrap(),
            "<?xml version='1.0'?>\r\n<project a='1'>\r\n  <!-- <b>é</b> -->\n  \
             <b>x&lt;&amp;&gt;</b> <c><b>2</b></c>\n  <d>y</d>\n  <e>é</e>\n</project >\n<!-- end -->"
        );
        assert_eq!(Options::edit(xml, &[("b", "\u{7}")]).unwrap(), xml);
    }

    #[test]
    fn adds_values_to_an_empty_file() {
        for xml in ["<p/>", "<p />", "<p></p>", "<p a='/' />"] {
            let edited = Options::edit(xml, &[("a", "1"), ("b", "")]).unwrap();
            let options = Options::parse(&edited).unwrap();
            assert_eq!(options.text("a"), Some("1"), "{edited}");
            assert_eq!(options.text("b"), Some(""), "{edited}");
        }
    }

    #[test]
    fn rejects_malformed_files() {
        assert!(Options::parse("<project><a></project>").is_err());
    }
}
