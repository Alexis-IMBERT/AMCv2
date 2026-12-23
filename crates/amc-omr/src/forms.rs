//! Answers of PDF forms, filled in on a computer.

use std::collections::{BTreeMap, BTreeSet};

use amc_project::{Module, Project};
use hayro::hayro_syntax::{
    Pdf,
    object::{Array, Dict, Name, Object, Stream, String as PdfString},
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{
    Page, Result,
    store::{Store, Writer},
};

/// Page whose answers come from a form.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FormPage {
    #[serde(flatten)]
    pub page: Page,
    /// Number of the photocopy, or 0.
    pub copy: i64,
    /// Whether this page had already been read. The form replaces it.
    pub replaced: bool,
    /// Number of the subject of this page, if it is not the current one but one
    /// that was kept.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kept_subject: Option<u32>,
}

/// Field of a form made by AMC.
#[derive(Debug, PartialEq)]
enum Field {
    Box {
        student: i64,
        question: i64,
        answer: i64,
        ticked: bool,
    },
    Name {
        student: i64,
        value: String,
    },
}

/// Stores the answers of a form in the project. Returns no page if the file is
/// not a form of this project, or if nothing is ticked: it may have been
/// printed, filled in with a pen and scanned.
pub(crate) fn read(
    pdf: &Pdf,
    project: &Project,
    store: &mut Store,
    photocopied: bool,
) -> Result<Vec<FormPage>> {
    let fields: Vec<_> = fields(pdf);
    if !fields
        .iter()
        .any(|field| matches!(field, Field::Box { ticked: true, .. }))
    {
        return Ok(Vec::new());
    }
    let layout = project.current(Module::Layout)?;
    let mut located = Vec::new();
    for field in fields {
        if let Some(page) = locate(&layout, &field)? {
            located.push((page, field));
        }
    }
    if located.is_empty() {
        return Ok(Vec::new());
    }
    store.write(|writer| {
        let mut pages: BTreeMap<Page, FormPage> = BTreeMap::new();
        for (page, field) in located {
            let form = match pages.get(&page) {
                Some(form) => form,
                None => {
                    let copy = if photocopied {
                        writer.free_copy(page, None)?
                    } else {
                        0
                    };
                    let replaced = writer.form_page(page, copy)?;
                    pages.entry(page).or_insert(FormPage {
                        page,
                        copy,
                        replaced,
                        kept_subject: None,
                    })
                }
            };
            write(writer, form, &field)?;
        }
        writer.changed()?;
        Ok(pages.into_values().collect())
    })
}

fn write(writer: &Writer, form: &FormPage, field: &Field) -> Result<()> {
    match field {
        Field::Box {
            question,
            answer,
            ticked,
            ..
        } => writer.form_box(form.page, form.copy, (*question, *answer), *ticked),
        Field::Name { value, .. } => writer.form_name(form.page, form.copy, value),
    }
}

/// Sheets that have a field in a form.
pub(crate) fn sheets(pdf: &Pdf) -> BTreeSet<i64> {
    let sheets = fields(pdf).into_iter().map(|field| match field {
        Field::Box { student, .. } | Field::Name { student, .. } => student,
    });
    sheets.collect()
}

/// Page of a field, if it is in the subject.
fn locate(layout: &Connection, field: &Field) -> Result<Option<Page>> {
    let (student, page) = match field {
        Field::Box {
            student,
            question,
            answer,
            ..
        } => (
            student,
            layout
                .prepare_cached(
                    "SELECT page FROM layout_box \
                     WHERE student=? AND question=? AND answer=? AND role=1",
                )?
                .query_row(params![student, question, answer], |row| row.get(0))
                .optional()?,
        ),
        Field::Name { student, .. } => (
            student,
            layout
                .prepare_cached("SELECT page FROM layout_zone WHERE student=? AND zone='__n'")?
                .query_row([student], |row| row.get(0))
                .optional()?,
        ),
    };
    Ok(page.map(|page| Page {
        student: *student,
        page,
    }))
}

/// Fields made by AMC, in the order of the pages.
fn fields(pdf: &Pdf) -> Vec<Field> {
    let mut fields = Vec::new();
    for page in pdf.pages().iter() {
        let annotations = page.raw().get::<Array>("Annots");
        for widget in annotations.iter().flat_map(Array::iter::<Dict>) {
            let is_widget = widget.get::<Name>("Subtype");
            if is_widget.is_some_and(|name| name.as_ref() == b"Widget") {
                fields.extend(field(&widget));
            }
        }
    }
    fields
}

fn field(widget: &Dict) -> Option<Field> {
    let mut names = Vec::new();
    let mut kind = None;
    let mut value = None;
    let mut dict = Some(widget.clone());
    // The limit protects from fields that contain themselves.
    for _ in 0..32 {
        let Some(level) = dict else { break };
        // Attributes come from the closest level where they are set.
        kind = kind.or_else(|| level.get::<Name>("FT"));
        value = value.or_else(|| level.get::<Object>("V"));
        names.extend(level.get::<PdfString>("T").map(|name| text(&name)));
        dict = level.get::<Dict>("Parent");
    }
    names.reverse();
    let name = names.join(".");
    let (student, name) = name.split_once(':')?;
    let student = student.parse().ok()?;
    match kind?.as_ref() {
        b"Btn" => {
            // The name of the question may contain anything.
            let (_, answer) = name.strip_prefix("case:")?.rsplit_once(':')?;
            let (question, answer) = answer.split_once(',')?;
            let state = value
                .and_then(Object::into_name)
                .or_else(|| widget.get::<Name>("AS"));
            Some(Field::Box {
                student,
                question: question.parse().ok()?,
                answer: answer.parse().ok()?,
                ticked: state.is_some_and(|state| !matches!(state.as_ref(), b"Off" | b"")),
            })
        }
        b"Tx" if name == "namefield" => {
            let value = match value {
                Some(Object::String(value)) => text(&value),
                Some(Object::Stream(value)) => decoded(&value),
                _ => String::new(),
            };
            Some(Field::Name {
                student,
                // As in AMC, names have one line.
                value: value.lines().next().unwrap_or_default().to_owned(),
            })
        }
        _ => None,
    }
}

fn decoded(stream: &Stream) -> String {
    stream.decoded().map(|data| text(&data)).unwrap_or_default()
}

/// Decodes a text of a PDF file.
fn text(bytes: &[u8]) -> String {
    /// Characters 0x18 to 0x1f, then 0x80 to 0xa0, that are not those of
    /// Unicode.
    const LOW: [char; 8] = ['˘', 'ˇ', 'ˆ', '˙', '˝', '˛', '˚', '˜'];
    const HIGH: [char; 33] = [
        '•', '†', '‡', '…', '—', '–', 'ƒ', '⁄', '‹', '›', '−', '‰', '„', '“', '”', '‘', '’', '‚',
        '™', 'ﬁ', 'ﬂ', 'Ł', 'Œ', 'Š', 'Ÿ', 'Ž', 'ı', 'ł', 'œ', 'š', 'ž', '\u{fffd}', '€',
    ];

    let wide = |bytes: &[u8], join: fn([u8; 2]) -> u16| {
        let units = bytes.chunks_exact(2).map(|pair| join([pair[0], pair[1]]));
        char::decode_utf16(units)
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .filter(|c| *c != '\u{feff}')
            .collect()
    };
    match bytes {
        [0xfe, 0xff, text @ ..] => wide(text, u16::from_be_bytes),
        [0xff, 0xfe, text @ ..] => wide(text, u16::from_le_bytes),
        [0xef, 0xbb, 0xbf, text @ ..] => String::from_utf8_lossy(text).into_owned(),
        _ => bytes
            .iter()
            .map(|byte| match byte {
                0x18..=0x1f => LOW[usize::from(byte - 0x18)],
                0x80..=0xa0 => HIGH[usize::from(byte - 0x80)],
                _ => char::from(*byte),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_texts() {
        assert_eq!(text(b"Zo\xeb \x9cuvre"), "Zoë œuvre");
        assert_eq!(text(b"\xfe\xff\0Z\0o\0\xeb"), "Zoë");
        assert_eq!(text(b"\xff\xfeZ\0o\0\xeb\0"), "Zoë");
        assert_eq!(text("\u{feff}Zoë".as_bytes()), "Zoë");
    }
}
