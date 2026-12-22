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
    fn rejects_malformed_files() {
        assert!(Options::parse("<project><a></project>").is_err());
    }
}
