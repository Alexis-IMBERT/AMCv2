//! Texts written on the sheets, and names of the files.

use amc_association::Student;
use amc_scoring::{Unsupported, Value};

use crate::marks::Row;

/// Name of a file without a model.
const ANONYMOUS: &str = "copy";

/// Score of a question.
pub struct Score {
    pub score: Value,
    pub maximum: Value,
    /// Why the score is not computed as usual.
    pub reason: String,
}

/// Rounds a number to some significant digits.
pub fn rounded(value: &Value, digits: Option<usize>) -> String {
    match digits {
        Some(digits) => value.rounded(digits),
        None => value.to_string(),
    }
}

/// Replaces each `%` followed by a letter, or by a name in parentheses, with
/// its value. What has no value does not change.
fn replace(
    text: &str,
    letter: impl Fn(char) -> Option<String>,
    field: impl Fn(&str) -> Option<String>,
) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('%') {
        result.push_str(before);
        let parentheses = || {
            let (name, rest) = after.strip_prefix('(')?.split_once(')')?;
            Some((field(name)?, rest))
        };
        let mut characters = after.chars();
        let single = characters.next().and_then(&letter);
        if let Some(value) = single {
            result.push_str(&value);
            rest = characters.as_str();
        } else if let Some((value, after)) = parentheses() {
            result.push_str(&value);
            rest = after;
        } else {
            result.push('%');
            rest = after;
        }
    }
    result + rest
}

/// Text for the score of a question: the value of a Perl expression, or the
/// expression itself if Perl rejects it.
pub fn question_text(
    model: &str,
    score: &Score,
    digits: Option<usize>,
) -> Result<String, Unsupported> {
    let letter = |c| {
        Some(match c {
            'S' => score.score.to_string(),
            'M' => score.maximum.to_string(),
            'W' => score.reason.clone(),
            's' => rounded(&score.score, digits),
            'm' => rounded(&score.maximum, digits),
            _ => return None,
        })
    };
    let text = replace(model, letter, |_| None);
    let value = amc_scoring::evaluate(&text)?;
    Ok(value.map_or(text, |value| value.to_string()))
}

/// Text at the top of a sheet or in an email, with the name of the exam. The
/// fields of an unknown student are empty.
pub fn header_text(
    model: &str,
    row: &Row,
    highest: &Value,
    title: &str,
    code: impl Fn(&str) -> String,
    digits: Option<usize>,
) -> String {
    let text = replace_fields(model, row, highest, title, code, digits);
    text.trim().to_owned()
}

/// Part of the text of a header.
pub fn replace_fields(
    model: &str,
    row: &Row,
    highest: &Value,
    title: &str,
    code: impl Fn(&str) -> String,
    digits: Option<usize>,
) -> String {
    let (student, copy) = row.sheet.unwrap_or_default();
    let letter = |c| {
        Some(match c {
            'S' => rounded(&row.total, digits),
            'M' => rounded(&row.maximum, digits),
            's' => rounded(&row.mark, digits),
            'm' => rounded(highest, digits),
            'I' => student.to_string(),
            'i' => copy.to_string(),
            'n' => title.to_owned(),
            _ => return None,
        })
    };
    let field = |name: &str| {
        Some(match name.strip_prefix("code:") {
            Some(name) => code(name),
            None => field(row.student.as_ref(), name),
        })
    };
    replace(model, letter, field)
}

/// Name of the file of a sheet, which can be in use already.
pub fn file_name(model: &str, row: &Row, has_list: bool, ascii: bool) -> String {
    let model = match model.len().checked_sub(4) {
        Some(end) if model.is_char_boundary(end) && model[end..].eq_ignore_ascii_case(".pdf") => {
            &model[..end]
        }
        _ => model,
    };
    let suffix = match row.version {
        Some(version) if version > 1 => format!("-v{version}"),
        _ => String::new(),
    };
    let number = match row.sheet.unwrap_or_default() {
        (student, 0) => format!("{student:04}"),
        (student, copy) => format!("{student:04}:{copy:04}"),
    };
    let student = row.student.as_ref();
    let mut name = String::new();
    let mut versioned = false;
    let mut rest = model;
    while let Some((before, after)) = rest.split_once('(') {
        name.push_str(before);
        let Some((field_name, after)) = after.split_once(')') else {
            name.push('(');
            rest = after;
            continue;
        };
        rest = after;
        match field_name {
            "N" | "n" => name.push_str(&number),
            "version" => {
                versioned = true;
                name.extend(row.version.map(|version| version.to_string()));
            }
            "versionsuffix" => {
                versioned = true;
                name.push_str(&suffix);
            }
            // Nothing is known about the student.
            _ if field_name.eq_ignore_ascii_case("id") && student.is_none() => {
                if name.ends_with('-') {
                    name.pop();
                }
            }
            _ if student.is_some() => name.push_str(&field(student, field_name)),
            _ if has_list => {}
            _ => {
                name.push('(');
                name.push_str(field_name);
                name.push(')');
            }
        }
    }
    name.push_str(rest);
    if !versioned {
        name.push_str(&suffix);
    }
    let name = clean(name.trim(), ascii);
    format!("{name}.pdf")
}

/// Removes what a file cannot have in its name on some systems.
pub fn clean(name: &str, ascii: bool) -> String {
    let name = if ascii {
        let name = deunicode::deunicode_with_tofu(name, "_");
        let simple = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-');
        let name: String = name
            .chars()
            .map(|c| if simple(c) { c } else { '_' })
            .collect();
        match name.chars().next() {
            Some(first) if !first.is_ascii_alphanumeric() => {
                format!("{ANONYMOUS}_{}", &name[1..])
            }
            _ => name,
        }
    } else {
        let special = |c: char| c.is_control() || r#"/\:*?"<>|"#.contains(c);
        name.replace(special, "_")
    };
    // Windows ignores the last ones.
    let name = name.trim_end_matches(['.', ' ']);
    if name.is_empty() {
        ANONYMOUS.into()
    } else if is_device(name) {
        format!("{ANONYMOUS}_{name}")
    } else {
        name.into()
    }
}

/// Whether Windows takes this name for a device, whatever its extension.
fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name);
    let stem = stem.trim_end().to_uppercase();
    let port = stem.strip_prefix("COM").or(stem.strip_prefix("LPT"));
    let numbers = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "¹", "²", "³"];
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || port.is_some_and(|number| numbers.contains(&number))
}

/// Value of the first column that is not empty: `surname|name`, or `id:8` for
/// a number of 8 digits. `ID` is the name of the student.
fn field(student: Option<&Student>, name: &str) -> String {
    let Some(student) = student else {
        return String::new();
    };
    if name == "ID" {
        let words: Vec<_> = student.name.split_whitespace().collect();
        return words.join(" ");
    }
    let column = |name: &str| {
        let mut values = student.values.iter();
        let found = values.find(|(column, _)| column.to_lowercase() == name.to_lowercase());
        found.map(|(_, value)| value.as_str())
    };
    let value = |name: &str| {
        if let Some(value) = column(name) {
            return Some(value.to_owned());
        }
        let (name, digits) = name.rsplit_once(':')?;
        // The name of a file cannot be much longer.
        let digits: usize = digits.parse().ok().filter(|digits| *digits < 100)?;
        let value = Value::Text(column(name)?.to_owned()).integer()?;
        Some(format!("{value:0digits$}"))
    };
    let mut values = name.split('|').filter_map(value);
    values.find(|value| !value.is_empty()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(student: bool) -> Row {
        let values = [("id", "42"), ("Group", "B")].map(|(k, v)| (k.into(), v.into()));
        Row {
            student: student.then(|| Student {
                name: "Éa  Œuf".into(),
                line: 1,
                values: values.into(),
            }),
            ..Row::test((3, 0))
        }
    }

    #[test]
    fn writes_scores() {
        let score = Score {
            score: Value::Number(1.0 / 3.0),
            maximum: Value::Integer(2),
            reason: "V".into(),
        };
        let text = |model| question_text(model, &score, Some(4)).unwrap();
        assert_eq!(text(r#""%s/%m""#), "0.3333/2");
        assert_eq!(text(r#""%S (%W)""#), "0.333333333333333 (V)");
        assert_eq!(text(r#"%s > 0 ? "+%s" : "0""#), "+0.3333");
        // Not Perl.
        assert_eq!(text("%s points"), "0.3333 points");
        assert_eq!(text(""), "");
    }

    #[test]
    fn writes_headers() {
        let header = |student, model: &str| {
            let code = |name: &str| format!("<{name}>");
            header_text(
                model,
                &row(student),
                &Value::Integer(20),
                "Exam",
                code,
                Some(3),
            )
        };
        assert_eq!(header(true, "%(ID)\n%s/%m 100%"), "Éa Œuf\n12.3/20 100%");
        assert_eq!(header(false, "%(ID)\n%s/%m"), "12.3/20");
        assert_eq!(header(true, "%I-%i %(code:a) %(group)"), "3-0 <a> B");
    }

    #[test]
    fn names_files() {
        let name = |student, model| file_name(model, &row(student), true, true);
        assert_eq!(name(true, "(N)-(ID)"), "0003-Ea_OEuf.pdf");
        assert_eq!(name(false, "(N)-(ID).PDF"), "0003.pdf");
        assert_eq!(name(true, "(id:5)(none|group)"), "00042B.pdf");
        assert_eq!(name(true, "/../(ID)"), "copy_.._Ea_OEuf.pdf");
        assert_eq!(name(false, "(ID)"), "copy.pdf");
        let long = Row {
            version: Some(2),
            key: Some("42".into()),
            ..Row::test((3, 12))
        };
        let name = |model, ascii| file_name(model, &long, false, ascii);
        assert_eq!(name("(N)", true), "0003_0012-v2.pdf");
        assert_eq!(name("é/(version)", false), "é_2.pdf");
        // Windows cannot create these ones.
        for device in ["CON", "nul", "Com1", "LPT9", "aux.x"] {
            let device = format!("{device}(none)");
            let name = |ascii| file_name(&device, &row(true), true, ascii);
            assert!(name(true).starts_with("copy_"), "{}", name(true));
            assert!(name(false).starts_with("copy_"), "{}", name(false));
        }
        for other in ["CONSTANT", "COM", "COM10", "x.con"] {
            let name = file_name(other, &row(true), true, true);
            assert_eq!(name, format!("{other}.pdf"));
        }
    }
}
