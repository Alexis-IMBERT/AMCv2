use std::{path::Path, sync::Arc};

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
///
/// The values that are missing can come from the preferences of the user: see
/// [`Preferences`](crate::Preferences).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Options {
    entries: Vec<(String, Value)>,
    #[serde(skip)]
    preferences: Option<Arc<Options>>,
}

/// Options whose empty value stands for that of the preferences.
const FILLED: [&str; 3] = ["encodage_liste", "encodage_csv", "moteur_latex_b"];

/// Options that belong to each project, with those that begin with `export_`:
/// AMC does not read them in the preferences, except as `defaut_…`.
const OWN: [&str; 56] = [
    "add_corrected",
    "after_export",
    "allocate_ids",
    "annotate_dont_overwrite",
    "annote_position",
    "annote_rtl",
    "assoc_code",
    "auto_capture_mode",
    "build_dir",
    "code_examen",
    "cr",
    "data",
    "doc_catalog",
    "doc_indiv_solution",
    "doc_question",
    "doc_setting",
    "doc_solution",
    "email_col",
    "filter",
    "filtered_source",
    "format_export",
    "job_prefix",
    "liste_key",
    "listeetudiants",
    "maj_bareme",
    "modele_regroupement",
    "moteur_latex_b",
    "multi_scan_mode",
    "multiple_copies",
    "name_field_type",
    "nom_examen",
    "nombre_copies",
    "note_arrondi",
    "note_grain",
    "note_max",
    "note_max_plafond",
    "note_min",
    "note_null",
    "notes",
    "pdf_password",
    "pdf_password_key",
    "pdf_password_use",
    "pdfform",
    "postcorrect_copy",
    "postcorrect_set_multiple",
    "postcorrect_student",
    "regroupement_compose",
    "regroupement_copies",
    "regroupement_type",
    "seuil",
    "seuil_up",
    "texsrc",
    "uuid",
    "verdict",
    "verdict_q",
    "verdict_qc",
];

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
            if !is_name(key)
                || value
                    .chars()
                    .any(|c| c.is_control() && !matches!(c, '\t' | '\n'))
            {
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
        Self {
            entries: entries.collect(),
            preferences: None,
        }
    }

    pub(crate) fn set_preferences(&mut self, preferences: &Options) {
        self.preferences = Some(Arc::new(preferences.clone()));
    }

    /// Uses the same preferences as other options.
    pub(crate) fn share_preferences(&mut self, other: &Options) {
        self.preferences.clone_from(&other.preferences);
    }

    /// Content of the file, without the preferences.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.entries
            .iter()
            .map(|(key, value)| (key.as_str(), value))
    }

    /// First text value of `key`, or that of the preferences. An option can be
    /// present but empty.
    pub fn text(&self, key: &str) -> Option<&str> {
        let own = self.own_text(key);
        if own.is_some_and(|own| !own.is_empty() || !FILLED.contains(&key)) {
            return own;
        }
        // The first name is for what each project can choose.
        let preferences = self.preferences.as_ref();
        let preferred = preferences.and_then(|preferences| {
            let default = preferences.own_text(&format!("defaut_{key}"));
            let own = OWN.contains(&key) || key.starts_with("export_");
            default.or_else(|| preferences.own_text(key).filter(|_| !own))
        });
        preferred.or(own)
    }

    /// Text value of `key` in the preferences only, for what a project received
    /// from somebody else must not choose.
    pub fn preferred(&self, key: &str) -> Option<&str> {
        self.preferences.as_ref()?.own_text(key)
    }

    /// Group of options of the preferences, or that of the project if they have
    /// none.
    pub fn preferred_group(&self, key: &str) -> Option<&Options> {
        let preferences = self.preferences.as_ref();
        let preferred = preferences.and_then(|preferences| preferences.group(key));
        preferred.or_else(|| self.group(key))
    }

    /// Text values of `key` in a group: several for a list.
    pub fn group_texts(&self, group: &str, key: &str) -> Vec<&str> {
        let own = self.group(group).map(|group| group.own_texts(key));
        let own = own.filter(|own| !own.is_empty());
        let preferred = || {
            let preferences = self.preferences.as_ref()?;
            Some(preferences.own_texts(&format!("df_{group}_{key}")))
        };
        own.or_else(preferred).unwrap_or_default()
    }

    fn own_texts(&self, key: &str) -> Vec<&str> {
        let texts = self.iter().filter_map(|(k, value)| match value {
            Value::Text(text) if k == key => Some(text.as_str()),
            _ => None,
        });
        texts.collect()
    }

    /// The same as [`text`](Self::text), without the preferences.
    pub fn own_text(&self, key: &str) -> Option<&str> {
        self.iter().find_map(|(k, value)| match value {
            Value::Text(text) if k == key => Some(text.as_str()),
            _ => None,
        })
    }

    /// First group of options named `key`, or that of the preferences.
    pub fn group(&self, key: &str) -> Option<&Options> {
        let own = self.iter().find_map(|(k, value)| match value {
            Value::Group(group) if k == key => Some(group),
            _ => None,
        });
        own.or_else(|| self.preferences.as_ref()?.group(key))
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
    fn uses_the_preferences() {
        let mut options =
            Options::parse("<p><a>1</a><b/><encodage_csv/><mail><text>x</text></mail><c>2</c></p>")
                .unwrap();
        let preferences = Options::parse(
            "<p><defaut_a>3</defaut_a><b>4</b><defaut_encodage_csv>5</defaut_encodage_csv>
             <c>6</c><d>7</d><defaut_e>8</defaut_e><e>9</e>
             <annote_position>case</annote_position><export_sort>i</export_sort><print><n>2</n></print>
             <df_mail_text>y</df_mail_text><df_mail_file>f</df_mail_file>
             <df_mail_file>g</df_mail_file></p>",
        )
        .unwrap();
        let before = serde_json::json!(options);
        assert_eq!(options.text("d"), None);
        options.set_preferences(&preferences);
        for (key, value) in [
            ("a", Some("1")),
            ("b", Some("")),
            ("encodage_csv", Some("5")),
            ("c", Some("2")),
            ("d", Some("7")),
            ("e", Some("8")),
            ("f", None),
            // Only a project can choose them.
            ("annote_position", None),
            ("export_sort", None),
        ] {
            assert_eq!(options.text(key), value, "{key}");
        }
        assert_eq!(options.own_text("d"), None);
        assert_eq!(options.preferred("c"), Some("6"));
        assert_eq!(options.group_texts("mail", "text"), ["x"]);
        assert_eq!(options.group_texts("mail", "file"), ["f", "g"]);
        assert_eq!(options.group("print").unwrap().text("n"), Some("2"));
        assert_eq!(serde_json::json!(options), before);
    }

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
