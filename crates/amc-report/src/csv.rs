//! Marks as a table of texts, like `AMC::Export::CSV`.

use std::{
    collections::HashMap,
    io::Write,
    path::{Path, PathBuf},
};

use amc_project::{Module, Project};
use amc_scoring::Value;
use encoding_rs::{Encoding, UTF_8};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{
    Error, Language, Result, Settings, Ticked,
    marks::{Marks, variable},
};

const ZONE_BOX: i64 = 4;

/// Result of [`export_csv`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub file: PathBuf,
    /// Sheets with a mark.
    pub sheets: usize,
    /// Students of the list who were added without a sheet.
    pub absent: usize,
    /// Characters that the encoding does not have, replaced with `?`.
    pub replaced: usize,
    /// Whether no sheet was scanned: the marks are those of perfect sheets.
    pub fake: bool,
    /// Whether the project has topics. They are not exported yet.
    pub topics_ignored: bool,
}

struct Question {
    id: i64,
    title: String,
}

/// Writes the marks of a project to `file`, by default in its `exports`
/// folder.
pub fn export_csv(project: &Project, settings: &Settings, file: Option<&Path>) -> Result<Report> {
    let encoding = encoding(&settings.encoding)?;
    let marks = Marks::read(project, settings, settings.ticked.is_some())?;
    let scoring = project.current(Module::Scoring)?;
    let capture = project.current(Module::Capture)?;
    let codes = codes(&scoring)?;
    let mut questions = questions(&scoring)?;
    if settings.ticked.is_none() {
        // The digits of the codes are only useful with the ticked boxes.
        let brackets = digits_in_brackets(project)?;
        questions.retain(|question| !is_digit(&question.title, &codes, brackets));
    }
    let thresholds = Thresholds::read(&scoring)?;

    let mut table = Table::new(settings);
    let mut columns = settings.columns.clone();
    if marks.several_sheets {
        columns.push("copy.version".into());
    }
    for column in &columns {
        table.text(&title(column, &marks.key, settings.language));
    }
    table.text(match settings.language {
        Language::English => "Mark",
        Language::French => "Note",
    });
    for question in &questions {
        table.text(&question.title);
        if settings.ticked.is_some() {
            table.text(&format!("TICKED:{}", question.title));
        }
    }
    for code in &codes {
        table.text(code);
    }
    table.end_row();

    for row in &marks.rows {
        for column in &columns {
            table.text(&row.column(column));
        }
        table.number(&row.mark);
        let (scores, values, boxes) = match row.sheet {
            Some(sheet) => (
                scores(&scoring, sheet)?,
                code_values(&scoring, sheet)?,
                match settings.ticked {
                    Some(_) => boxes(&capture, sheet, &thresholds)?,
                    None => HashMap::new(),
                },
            ),
            None => Default::default(),
        };
        for question in &questions {
            table.number(scores.get(&question.id).unwrap_or(&Value::Undef));
            if let Some(format) = settings.ticked {
                let boxes = boxes.get(&question.id).map_or(&[][..], Vec::as_slice);
                table.text(&ticked(boxes, format));
            }
        }
        for code in &codes {
            table.text(values.get(code).map_or("", String::as_str));
        }
        table.end_row();
    }

    let file = match file {
        Some(file) => file.to_owned(),
        None => default_file(project, marks.fake),
    };
    let (bytes, replaced) = encode(&table.content, encoding);
    write(&file, &bytes)?;
    let sheets = marks.rows.iter().filter(|row| row.sheet.is_some()).count();
    Ok(Report {
        file,
        sheets,
        absent: marks.rows.len() - sheets,
        replaced,
        fake: marks.fake,
        topics_ignored: project.directory().join("topics.yml").is_file(),
    })
}

/// Text of the file.
struct Table<'a> {
    settings: &'a Settings,
    content: String,
    /// Whether the current row is still empty.
    start: bool,
}

impl<'a> Table<'a> {
    fn new(settings: &'a Settings) -> Self {
        Self {
            settings,
            content: String::new(),
            start: true,
        }
    }

    fn text(&mut self, text: &str) {
        if !self.start {
            self.content += &self.settings.separator;
        }
        self.start = false;
        self.content.push('"');
        self.content += &text.replace('"', "\"\"");
        self.content.push('"');
    }

    fn number(&mut self, number: &Value) {
        let decimal = &self.settings.decimal_separator;
        self.text(&number.to_string().replacen('.', decimal, 1));
    }

    fn end_row(&mut self) {
        self.content.push('\n');
        self.start = true;
    }
}

fn title(column: &str, key: &str, language: Language) -> String {
    match (column, language) {
        ("student.key", _) => format!("A:{key}"),
        ("student.name", Language::English) => "Name".into(),
        ("student.name", Language::French) => "Nom".into(),
        ("student.copy", Language::English) => "Exam".into(),
        ("student.copy", Language::French) => "Copie".into(),
        ("copy.version", _) => "version".into(),
        _ => column.to_owned(),
    }
}

/// Codes that the students can write on the sheets.
fn codes(scoring: &Connection) -> Result<Vec<String>> {
    let mut statement =
        scoring.prepare("SELECT code FROM scoring_code GROUP BY code ORDER BY code")?;
    let codes = statement.query_map([], |row| Ok(row.get::<_, Value>(0)?.to_string()))?;
    Ok(codes.collect::<rusqlite::Result<_>>()?)
}

/// Questions sorted by title. Those whose title is a number are sorted by
/// number.
fn questions(scoring: &Connection) -> Result<Vec<Question>> {
    let mut statement =
        scoring.prepare("SELECT question,title FROM scoring_title ORDER BY title")?;
    let rows = statement.query_map([], |row| {
        Ok(Question {
            id: row.get(0)?,
            title: row.get::<_, Value>(1)?.to_string(),
        })
    })?;
    let is_number = |title: &str| {
        let digit = |c: char| c.is_ascii_digit() || c.is_whitespace();
        title.chars().all(digit)
    };
    let before = |a: &str, b: &str| {
        if is_number(a) && is_number(b) {
            let number = |title: &str| Value::Text(title.to_owned()).number();
            number(a) < number(b)
        } else {
            a < b
        }
    };
    // This is not a total order: 9 < 10 < 1a < 9. The sort of the standard
    // library could panic.
    let mut questions: Vec<Question> = Vec::new();
    for question in rows {
        let question = question?;
        let after = |other: &Question| !before(&question.title, &other.title);
        let position = questions.iter().rposition(after).map_or(0, |i| i + 1);
        questions.insert(position, question);
    }
    Ok(questions)
}

fn digits_in_brackets(project: &Project) -> Result<bool> {
    let layout = project.current(Module::Layout)?;
    let sql = "SELECT value FROM layout_variables WHERE name='build:codedigit'";
    let kind: Option<Value> = layout.query_row(sql, [], |row| row.get(0)).optional()?;
    Ok(kind.is_some_and(|kind| kind.to_string() == "squarebrackets"))
}

/// Whether a question is a digit of a code: `code[1]`, or `code.1` before AMC
/// 1.5.
fn is_digit(title: &str, codes: &[String], brackets: bool) -> bool {
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let end = |rest: &str| {
        let digit = if brackets {
            rest.strip_prefix('[').and_then(|r| r.strip_suffix(']'))
        } else {
            rest.strip_prefix('.')
        };
        digit.is_some_and(digits)
    };
    let mut rests = codes.iter().filter_map(|code| title.strip_prefix(code));
    rests.any(end)
}

fn scores(scoring: &Connection, sheet: (i64, i64)) -> Result<HashMap<i64, Value>> {
    let mut statement = scoring
        .prepare_cached("SELECT question,score FROM scoring_score WHERE student=? AND copy=?")?;
    let rows = statement.query_map([sheet.0, sheet.1], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn code_values(scoring: &Connection, sheet: (i64, i64)) -> Result<HashMap<String, String>> {
    let mut statement =
        scoring.prepare_cached("SELECT code,value FROM scoring_code WHERE student=? AND copy=?")?;
    let rows = statement.query_map([sheet.0, sheet.1], |row| {
        let (code, value): (Value, Value) = (row.get(0)?, row.get(1)?);
        Ok((code.to_string(), value.to_string()))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Darkness of the ticked boxes when the marks were computed.
struct Thresholds {
    low: f64,
    high: f64,
}

impl Thresholds {
    fn read(scoring: &Connection) -> Result<Self> {
        let high = variable(scoring, "darkness_threshold_up")?;
        Ok(Self {
            low: variable(scoring, "darkness_threshold")?.number(),
            high: if high.is_defined() {
                high.number()
            } else {
                1.0
            },
        })
    }
}

/// Number of each box of a sheet and whether it is ticked, for each question.
fn boxes(
    capture: &Connection,
    sheet: (i64, i64),
    thresholds: &Thresholds,
) -> Result<HashMap<i64, Vec<(i64, bool)>>> {
    let mut statement = capture.prepare_cached(
        "SELECT id_a,id_b,CASE WHEN manual>=0 THEN manual WHEN total<=0 THEN 0 \
         WHEN black>=?1*total AND black<=?2*total THEN 1 ELSE 0 END \
         FROM capture_zone WHERE student=?3 AND copy=?4 AND type=?5 ORDER BY id_a,id_b",
    )?;
    let mut rows = statement.query(params![
        thresholds.low,
        thresholds.high,
        sheet.0,
        sheet.1,
        ZONE_BOX
    ])?;
    let mut boxes: HashMap<_, Vec<_>> = HashMap::new();
    while let Some(row) = rows.next()? {
        let ticked = row.get::<_, Value>(2)?.is_true();
        boxes
            .entry(row.get(0)?)
            .or_default()
            .push((row.get(1)?, ticked));
    }
    Ok(boxes)
}

/// The box of number 0, "none of the above", comes last with the digits.
fn ticked(boxes: &[(i64, bool)], format: Ticked) -> String {
    let (none, others): (Vec<_>, Vec<_>) = boxes.iter().partition(|(number, _)| *number == 0);
    match format {
        Ticked::Digits => {
            let digits = others.iter().chain(&none);
            let digits: Vec<_> = digits.map(|(_, on)| if *on { "1" } else { "0" }).collect();
            digits.join(";")
        }
        Ticked::Letters => {
            let mut letters = String::new();
            if none.iter().any(|(_, on)| *on) {
                letters.push('0');
            }
            for (position, (_, on)) in others.iter().enumerate() {
                if *on {
                    letters += &letter(position);
                }
            }
            letters
        }
    }
}

/// `A` to `Z`, then `Aa`, `Ab`...
fn letter(position: usize) -> String {
    let mut letters = Vec::new();
    let mut rest = position + 1;
    while rest > 0 {
        letters.push(char::from(b'a' + ((rest - 1) % 26) as u8));
        rest = (rest - 1) / 26;
    }
    if let Some(first) = letters.last_mut() {
        first.make_ascii_uppercase();
    }
    letters.iter().rev().collect()
}

/// File with the code of the exam, or the name of the project.
fn default_file(project: &Project, fake: bool) -> PathBuf {
    let code = project.options().text("code_examen").unwrap_or_default();
    let directory = project.directory();
    let name = directory.file_name().unwrap_or_default().to_string_lossy();
    let name = if code.is_empty() { &name } else { code };
    // The code comes from the project: it must not lead to another folder.
    let special = |c: char| c.is_control() || r#"/\:*?"<>|"#.contains(c);
    let suffix = if fake { "_0" } else { "" };
    let file = format!("{}{suffix}.csv", name.replace(special, "_"));
    directory.join("exports").join(file)
}

fn encoding(name: &str) -> Result<&'static Encoding> {
    let label = match name.to_ascii_lowercase().as_str() {
        "macroman" => "macintosh".into(),
        label => label.to_owned(),
    };
    Encoding::for_label(label.as_bytes())
        .filter(|encoding| encoding.output_encoding() == *encoding)
        .ok_or_else(|| Error::Encoding(name.to_owned()))
}

fn encode(text: &str, encoding: &'static Encoding) -> (Vec<u8>, usize) {
    let (bytes, _, replaced) = encoding.encode(text);
    if encoding == UTF_8 || !replaced {
        return (bytes.into_owned(), 0);
    }
    let mut count = 0;
    let known: String = text
        .chars()
        .map(|c| {
            if encoding.encode(c.encode_utf8(&mut [0; 4])).2 {
                count += 1;
                '?'
            } else {
                c
            }
        })
        .collect();
    (encoding.encode(&known).0.into_owned(), count)
}

/// Replaces the file at once: it is never half written.
fn write(file: &Path, bytes: &[u8]) -> Result<()> {
    let error = |source| Error::Io {
        path: file.to_owned(),
        source,
    };
    let directory = match file.parent() {
        Some(parent) if parent != Path::new("") => parent,
        _ => Path::new("."),
    };
    std::fs::create_dir_all(directory).map_err(error)?;
    let mut temporary = tempfile::NamedTempFile::new_in(directory).map_err(error)?;
    temporary.write_all(bytes).map_err(error)?;
    temporary.persist(file).map_err(|e| error(e.error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_boxes_with_letters() {
        let letters = [0, 25, 26, 27, 52, 701, 702].map(letter);
        assert_eq!(letters, ["A", "Z", "Aa", "Ab", "Ba", "Zz", "Aaa"]);
    }

    #[test]
    fn writes_the_box_none_of_the_above() {
        let boxes = [(0, true), (1, false), (2, true)];
        assert_eq!(ticked(&boxes, Ticked::Digits), "0;1;1");
        assert_eq!(ticked(&boxes, Ticked::Letters), "0B");
    }

    #[test]
    fn replaces_missing_characters() {
        let encoding = encoding("ISO-8859-1").unwrap();
        assert_eq!(encode("é東", encoding), (vec![0xe9, b'?'], 1));
        assert!(super::encoding("UTF-16LE").is_err());
    }

    #[test]
    fn recognizes_digits_of_codes() {
        let codes = ["id".to_owned()];
        assert!(is_digit("id[12]", &codes, true));
        assert!(is_digit("id.1", &codes, false));
        for title in ["id.1", "id[a]", "id[]", "idea[1]"] {
            assert!(!is_digit(title, &codes, true), "{title}");
        }
    }
}
