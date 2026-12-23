//! OpenDocument spreadsheets, for LibreOffice, Excel and others.

use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    io::{Cursor, Write as _},
};

use zip::{CompressionMethod, ZipWriter, result::ZipResult, write::SimpleFileOptions};

const MIME_TYPE: &str = "application/vnd.oasis.opendocument.spreadsheet";
const NAMESPACES: &str = "\
    xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
    xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" \
    xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" \
    xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" \
    xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" \
    xmlns:of=\"urn:oasis:names:tc:opendocument:xmlns:of:1.2\" \
    xmlns:meta=\"urn:oasis:names:tc:opendocument:xmlns:meta:1.0\" \
    xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
    office:version=\"1.2\"";

pub struct Document {
    pub title: String,
    /// File `styles.xml`, with the styles that the cells name.
    pub styles: String,
    /// Styles that depend on the content of the cells.
    pub conditional_styles: String,
    pub sheets: Vec<Sheet>,
}

pub struct Sheet {
    pub name: String,
    /// Whether to print this sheet.
    pub printed: bool,
    rows: Vec<Vec<Cell>>,
    /// In centimetres.
    widths: BTreeMap<usize, f64>,
    heights: BTreeMap<usize, f64>,
    hidden: BTreeSet<usize>,
    /// First and last cells of the table to filter, as (row, column).
    pub filter: Option<((usize, usize), (usize, usize))>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cell {
    pub style: Cow<'static, str>,
    /// For a formula, its result: programs that do not compute formulas show
    /// it.
    pub content: Content,
    /// OpenFormula expression.
    pub formula: Option<String>,
    /// Number of the following columns that this cell covers.
    pub covers: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Content {
    #[default]
    Empty,
    Text(String),
    Number(f64),
    Percentage(f64),
}

impl Cell {
    pub fn new(style: impl Into<Cow<'static, str>>, content: Content) -> Self {
        Self {
            style: style.into(),
            content,
            ..Self::default()
        }
    }

    pub fn text(style: impl Into<Cow<'static, str>>, text: impl Into<String>) -> Self {
        Self::new(style, Content::Text(text.into()))
    }
}

impl Sheet {
    pub fn new(name: &str) -> Self {
        // LibreOffice and Excel refuse these characters.
        let special = |c: char| c.is_control() || r"[]*?:/\".contains(c);
        let name = name.replace(special, "_");
        let name = match name.trim_matches('\'') {
            "" => "_",
            name => name,
        };
        Self {
            name: name.to_owned(),
            printed: true,
            rows: Vec::new(),
            widths: BTreeMap::new(),
            heights: BTreeMap::new(),
            hidden: BTreeSet::new(),
            filter: None,
        }
    }

    pub fn set(&mut self, row: usize, column: usize, cell: Cell) {
        if self.rows.len() <= row {
            self.rows.resize_with(row + 1, Vec::new);
        }
        let cells = &mut self.rows[row];
        if cells.len() <= column {
            cells.resize_with(column + 1, Cell::default);
        }
        cells[column] = cell;
    }

    pub fn set_width(&mut self, column: usize, centimetres: f64) {
        self.widths.insert(column, centimetres);
    }

    pub fn hide(&mut self, column: usize) {
        self.hidden.insert(column);
    }

    /// Address of a cell in the document.
    pub fn address(&self, (row, column): (usize, usize)) -> String {
        let name = self.name.replace('\'', "''");
        format!("'{name}'.{}{}", column_name(column), row + 1)
    }

    pub fn set_height(&mut self, row: usize, centimetres: f64) {
        self.heights.insert(row, centimetres);
    }
}

/// Name of a column: `A` to `Z`, then `AA`...
pub fn column_name(column: usize) -> String {
    let mut name = Vec::new();
    let mut rest = column + 1;
    while rest > 0 {
        name.push(char::from(b'A' + ((rest - 1) % 26) as u8));
        rest = (rest - 1) / 26;
    }
    name.iter().rev().collect()
}

/// Digits that spreadsheets keep: 2.4999999999999996 is 2.5.
pub fn digits(number: f64) -> f64 {
    format!("{number:.14e}").parse().unwrap_or(number)
}

/// A cell in a formula.
pub fn reference(row: usize, column: usize) -> String {
    format!("[.{}{}]", column_name(column), row + 1)
}

/// A cell in a formula, which stays the same when the formula is copied.
pub fn fixed(row: usize, column: usize) -> String {
    format!("[.${}${}]", column_name(column), row + 1)
}

/// Cells of a row, for the arguments of a function. `columns` is sorted.
pub fn row_ranges(row: usize, columns: &[usize]) -> String {
    ranges(columns, |column| (row, column))
}

/// Cells of a column, for the arguments of a function. `rows` is sorted.
pub fn column_ranges(column: usize, rows: &[usize]) -> String {
    ranges(rows, |row| (row, column))
}

fn ranges(positions: &[usize], cell: impl Fn(usize) -> (usize, usize)) -> String {
    let name = |position| {
        let (row, column) = cell(position);
        format!(".{}{}", column_name(column), row + 1)
    };
    let groups = positions.chunk_by(|a, b| a + 1 == *b);
    let groups = groups.map(|group| match group {
        [one] => format!("[{}]", name(*one)),
        [first, .., last] => format!("[{}:{}]", name(*first), name(*last)),
        [] => String::new(),
    });
    groups.collect::<Vec<_>>().join(";")
}

impl Document {
    /// Contents of the file.
    pub fn to_bytes(&self) -> ZipResult<Vec<u8>> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        // The type comes first and is not compressed: programs read it at a
        // fixed position.
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zip.start_file("mimetype", stored)?;
        zip.write_all(MIME_TYPE.as_bytes())?;
        let files = [
            ("META-INF/manifest.xml", manifest()),
            ("content.xml", self.content()),
            ("styles.xml", self.styles.clone()),
            ("meta.xml", self.meta()),
        ];
        let compressed =
            SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        for (name, xml) in files {
            zip.start_file(name, compressed)?;
            zip.write_all(b"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n")?;
            zip.write_all(xml.as_bytes())?;
        }
        Ok(zip.finish()?.into_inner())
    }

    fn meta(&self) -> String {
        format!(
            "<office:document-meta {NAMESPACES}><office:meta>\
             <meta:generator>AMCv2/{}</meta:generator><dc:title>{}</dc:title>\
             </office:meta></office:document-meta>",
            env!("CARGO_PKG_VERSION"),
            escape(&self.title),
        )
    }

    fn content(&self) -> String {
        let mut sizes = Sizes::default();
        let mut tables = String::new();
        let mut filters = String::new();
        for sheet in &self.sheets {
            sheet.write(&mut tables, &mut sizes);
            if let Some((first, last)) = sheet.filter {
                let (first, last) = (sheet.address(first), sheet.address(last));
                let range = escape(&format!("{first}:{last}"));
                filters += &format!(
                    "<table:database-range table:name=\"filter\" \
                     table:display-filter-buttons=\"true\" \
                     table:target-range-address=\"{range}\"/>"
                );
            }
        }
        if !filters.is_empty() {
            filters = format!("<table:database-ranges>{filters}</table:database-ranges>");
        }
        format!(
            "<office:document-content {NAMESPACES}>\
             <office:automatic-styles>{}{}</office:automatic-styles>\
             <office:body><office:spreadsheet>{tables}{filters}</office:spreadsheet></office:body>\
             </office:document-content>",
            sizes.styles(),
            self.conditional_styles,
        )
    }
}

/// Widths and heights of the document. They need styles.
#[derive(Default)]
struct Sizes {
    widths: Vec<String>,
    heights: Vec<String>,
}

impl Sizes {
    fn index(sizes: &mut Vec<String>, size: f64) -> usize {
        let size = format!("{size:.2}cm");
        let known = sizes.iter().position(|known| *known == size);
        known.unwrap_or_else(|| {
            sizes.push(size);
            sizes.len() - 1
        })
    }

    fn styles(&self) -> String {
        let mut xml = String::new();
        for (index, width) in self.widths.iter().enumerate() {
            let _ = write!(
                xml,
                "<style:style style:name=\"co{index}\" style:family=\"table-column\">\
                 <style:table-column-properties style:column-width=\"{width}\"/></style:style>"
            );
        }
        for (index, height) in self.heights.iter().enumerate() {
            let _ = write!(
                xml,
                "<style:style style:name=\"ro{index}\" style:family=\"table-row\">\
                 <style:table-row-properties style:row-height=\"{height}\" \
                 style:use-optimal-row-height=\"false\"/></style:style>"
            );
        }
        xml
    }
}

impl Sheet {
    fn write(&self, xml: &mut String, sizes: &mut Sizes) {
        let name = escape(&self.name);
        let printed = self.printed;
        let _ = write!(
            xml,
            "<table:table table:name=\"{name}\" table:print=\"{printed}\">"
        );
        let ends = self.rows.iter().map(|row| match row.last() {
            Some(cell) => row.len() + cell.covers,
            None => 0,
        });
        let last_width = self.widths.keys().map(|column| column + 1);
        let columns = ends.chain(last_width).max().unwrap_or(0).max(1);
        for column in 0..columns {
            *xml += "<table:table-column";
            if let Some(width) = self.widths.get(&column) {
                let style = Sizes::index(&mut sizes.widths, *width);
                let _ = write!(xml, " table:style-name=\"co{style}\"");
            }
            if self.hidden.contains(&column) {
                *xml += " table:visibility=\"collapse\"";
            }
            *xml += "/>";
        }
        for (index, row) in self.rows.iter().enumerate() {
            *xml += "<table:table-row";
            if let Some(height) = self.heights.get(&index) {
                let style = Sizes::index(&mut sizes.heights, *height);
                let _ = write!(xml, " table:style-name=\"ro{style}\"");
            }
            *xml += ">";
            let mut covered = 0;
            for cell in row {
                if covered > 0 {
                    covered -= 1;
                    *xml += "<table:covered-table-cell/>";
                } else {
                    cell.write(xml);
                    covered = cell.covers;
                }
            }
            *xml += &"<table:covered-table-cell/>".repeat(covered);
            if row.is_empty() {
                *xml += "<table:table-cell/>";
            }
            *xml += "</table:table-row>";
        }
        if self.rows.is_empty() {
            *xml += "<table:table-row><table:table-cell/></table:table-row>";
        }
        *xml += "</table:table>";
    }
}

impl Cell {
    fn write(&self, xml: &mut String) {
        *xml += "<table:table-cell";
        if !self.style.is_empty() {
            let _ = write!(xml, " table:style-name=\"{}\"", self.style);
        }
        if self.covers > 0 {
            let _ = write!(
                xml,
                " table:number-columns-spanned=\"{}\" table:number-rows-spanned=\"1\"",
                self.covers + 1
            );
        }
        if let Some(formula) = &self.formula {
            let _ = write!(xml, " table:formula=\"of:={}\"", escape(formula));
        }
        let paragraphs = match &self.content {
            Content::Empty => String::new(),
            Content::Text(text) => {
                *xml += " office:value-type=\"string\"";
                paragraphs(text)
            }
            Content::Number(number) => {
                let _ = write!(
                    xml,
                    " office:value-type=\"float\" office:value=\"{number}\""
                );
                format!("<text:p>{number}</text:p>")
            }
            Content::Percentage(number) => {
                let _ = write!(
                    xml,
                    " office:value-type=\"percentage\" office:value=\"{number}\""
                );
                format!("<text:p>{:.0}%</text:p>", number * 100.0)
            }
        };
        let _ = write!(xml, ">{paragraphs}</table:table-cell>");
    }
}

/// Without this, spaces that follow each other become one.
fn paragraphs(text: &str) -> String {
    let mut xml = String::new();
    for line in text.lines() {
        xml += "<text:p>";
        let mut after_space = true;
        for c in line.chars() {
            match c {
                ' ' if after_space => xml += "<text:s/>",
                '\t' => xml += "<text:tab/>",
                _ => xml += &escape(c.encode_utf8(&mut [0; 4])),
            }
            after_space = c == ' ';
        }
        xml += "</text:p>";
    }
    xml
}

pub fn escape(text: &str) -> String {
    let mut xml = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => xml += "&amp;",
            '<' => xml += "&lt;",
            '>' => xml += "&gt;",
            '"' => xml += "&quot;",
            // XML cannot contain them.
            '\0'..='\x08' | '\x0b' | '\x0c' | '\x0e'..='\x1f' | '\u{fffe}' | '\u{ffff}' => {
                xml.push(char::REPLACEMENT_CHARACTER);
            }
            _ => xml.push(c),
        }
    }
    xml
}

fn manifest() -> String {
    let mut xml = String::from(
        "<manifest:manifest \
         xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" \
         manifest:version=\"1.2\">",
    );
    for (path, kind) in [
        ("/", MIME_TYPE),
        ("content.xml", "text/xml"),
        ("styles.xml", "text/xml"),
        ("meta.xml", "text/xml"),
    ] {
        let _ = write!(
            xml,
            "<manifest:file-entry manifest:full-path=\"{path}\" \
             manifest:media-type=\"{kind}\"/>"
        );
    }
    xml + "</manifest:manifest>"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_cells() {
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(701), "ZZ");
        assert_eq!(column_name(702), "AAA");
        assert_eq!(fixed(3, 27), "[.$AB$4]");
        assert_eq!(row_ranges(4, &[5, 7, 8, 9]), "[.F5];[.H5:.J5]");
        assert_eq!(column_ranges(0, &[1, 2]), "[.A2:.A3]");
    }

    #[test]
    fn keeps_texts_as_they_are() {
        assert_eq!(
            paragraphs(" a  <b>\0\n\tc"),
            "<text:p><text:s/>a <text:s/>&lt;b&gt;\u{fffd}</text:p><text:p><text:tab/>c</text:p>"
        );
    }

    #[test]
    fn corrects_names_of_sheets() {
        assert_eq!(Sheet::new("'Math: 1/2'").name, "Math_ 1_2");
        assert_eq!(Sheet::new("''").name, "_");
    }
}
