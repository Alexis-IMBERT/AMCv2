use std::collections::{BTreeMap, HashSet};

use encoding_rs::{Encoding, UTF_8, WINDOWS_1252};
use serde::Serialize;

use crate::{Error, Result, Settings, csv};

/// The list of students, sorted by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Students {
    pub columns: Vec<Column>,
    pub students: Vec<Student>,
    /// Encoding of the file. Not the requested one if it was not possible.
    pub encoding: &'static str,
}

/// A column of the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Column {
    pub name: String,
    /// Number of students whose value is missing or is that of another one. A
    /// column without any can identify the students.
    pub duplicates: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Student {
    /// Surname and first name. Empty if the list does not have these columns.
    pub name: String,
    /// Position in the list, from 1.
    pub line: usize,
    /// Value of each column. Absent if the line is too short.
    pub values: BTreeMap<String, String>,
}

impl Student {
    pub fn value(&self, column: &str) -> Option<&str> {
        self.values.get(column).map(String::as_str)
    }

    /// Value of the first of these columns that is not empty. The case of the
    /// names does not matter.
    fn first_value(&self, wanted: &[String], columns: &[String]) -> &str {
        let value = |wanted: &String| {
            let same = |name: &&String| name.to_lowercase() == wanted.to_lowercase();
            let mut values = columns.iter().filter(same).filter_map(|c| self.value(c));
            values.next_back().filter(|value| !value.is_empty())
        };
        wanted.iter().find_map(value).unwrap_or_default()
    }
}

impl Students {
    /// Reads the list of the project.
    pub fn read(settings: &Settings) -> Result<Self> {
        let path = settings.list.as_ref().ok_or(Error::NoList)?;
        let bytes = std::fs::read(path).map_err(|source| Error::Io {
            path: path.clone(),
            source,
        })?;
        Self::parse(&bytes, settings)
    }

    pub fn parse(bytes: &[u8], settings: &Settings) -> Result<Self> {
        let (text, encoding) = decode(bytes, &settings.encoding)?;
        let mut rest = text.as_str();
        let mut comments = 0;
        while rest.starts_with('#') {
            rest = rest.split_once('\n').map_or("", |(_, rest)| rest);
            comments += 1;
        }
        let mut rows = csv::rows(rest, csv::separator(rest), comments + 1)?.into_iter();
        let names = rows.next().unwrap_or_default();
        let filled = rows.filter(|row| {
            let mut fields = row.iter().take(names.len());
            fields.any(|field| !field.is_empty())
        });
        let mut students: Vec<_> = filled
            .zip(1..)
            .map(|(row, line)| {
                let mut student = Student {
                    name: String::new(),
                    line,
                    values: names.iter().cloned().zip(row).collect(),
                };
                let surname = student.first_value(&settings.surname_columns, &names);
                let name = student.first_value(&settings.name_columns, &names);
                student.name = format!("{surname} {name}").trim().to_owned();
                student
            })
            .collect();
        students.sort_by(|a, b| a.name.cmp(&b.name));
        let columns = names.into_iter().map(|name| {
            let values: HashSet<_> = students.iter().filter_map(|s| s.value(&name)).collect();
            Column {
                duplicates: students.len() - values.len(),
                name,
            }
        });
        Ok(Self {
            columns: columns.collect(),
            students,
            encoding: encoding.name(),
        })
    }

    pub fn has_column(&self, name: &str) -> bool {
        self.columns.iter().any(|column| column.name == name)
    }

    /// Checks the chosen column.
    pub fn key<'a>(&self, settings: &'a Settings) -> Result<&'a str> {
        let key = settings.key.as_deref().ok_or(Error::NoKey)?;
        if self.has_column(key) {
            Ok(key)
        } else {
            Err(Error::UnknownColumn(key.to_owned()))
        }
    }

    /// The only student with this identifier, up to the leading zeros.
    pub fn find(&self, key: &str, identifier: &str) -> Option<&Student> {
        let same = |student: &&Student| {
            let value = student.value(key);
            value.is_some_and(|value| same_identifier(value, identifier))
        };
        let mut found = self.students.iter().filter(same);
        found.next().filter(|_| found.next().is_none())
    }
}

/// Whether two identifiers are the same, up to the leading zeros of numbers:
/// a spreadsheet often removes them.
pub fn same_identifier(a: &str, b: &str) -> bool {
    same_number(a) == same_number(b)
}

/// An identifier, without its leading zeros if it is a number.
pub(crate) fn same_number(text: &str) -> &str {
    if text.bytes().all(|b| b.is_ascii_digit()) {
        text.trim_start_matches('0')
    } else {
        text
    }
}

/// A list that is not in UTF-8, although it should be, is read as a file of
/// Windows: this is what spreadsheets often write.
fn decode(bytes: &[u8], encoding: &str) -> Result<(String, &'static Encoding)> {
    let name = match encoding.to_ascii_lowercase().as_str() {
        "macroman" => "macintosh".into(),
        "utf-8-strict" => "utf-8".into(),
        name => name.to_owned(),
    };
    let wanted =
        Encoding::for_label(name.as_bytes()).ok_or_else(|| Error::Encoding(encoding.into()))?;
    let (text, used, malformed) = wanted.decode(bytes);
    if malformed && used == UTF_8 {
        let (text, used, _) = WINDOWS_1252.decode(bytes);
        return Ok((text.into_owned(), used));
    }
    Ok((text.into_owned(), used))
}
