//! Names and marks of the students to print, like `AMC::Export::List`.

use std::path::Path;

use amc_project::Project;
use krilla::{
    Document, geom::PathBuilder, metadata::Metadata, page::PageSettings, paint::Stroke,
    surface::Surface,
};

use crate::{
    Color, Error, Font, Language, List, Paper, Result, Settings,
    annotate::text::{Block, Writer, paint},
    marks::Marks,
    merged::Merged,
    output::{Report, default_file, write},
};

const BLACK: Color = Color {
    red: 0,
    green: 0,
    blue: 0,
};
/// Around the page.
const MARGIN: f64 = 30.0;
/// Between two columns of students.
const SEPARATION: f64 = 10.0;
/// Width for the mark.
const MARK_WIDTH: f64 = 50.0;
/// Above and under a text.
const PADDING: f64 = 2.0;
/// On the sides of a name.
const NAME_PADDING: f64 = 3.0 * PADDING;
/// Width that is needed for the names.
const SMALLEST_NAME: f64 = 30.0;
const LINE: f32 = 0.5;

/// Writes the list of the students with their marks to a PDF file, by default
/// in the `exports` folder of the project.
pub fn export_list(project: &Project, settings: &Settings, file: Option<&Path>) -> Result<Report> {
    let merged = Merged::read(project)?;
    let project = merged.as_deref().unwrap_or(project);
    let marks = Marks::read(project, settings, false)?;
    let list = &settings.list;
    let decimal = &settings.decimal_separator;
    let rows: Vec<_> = marks
        .rows
        .iter()
        .map(|row| {
            let mark = row.mark.to_string().replacen('.', decimal, 1);
            (row.name.as_str(), mark)
        })
        .collect();
    let bytes = draw(list, settings.language, &rows)?;
    let file = match file {
        Some(file) => file.to_owned(),
        None => default_file(project, marks.fake, "pdf"),
    };
    write(&file, &bytes)?;
    Ok(Report::new(&marks, file))
}

/// A text at the position of its top left corner.
struct Text {
    block: Block,
    x: f64,
    y: f64,
}

#[derive(Default)]
struct Page {
    texts: Vec<Text>,
    /// Ends of the lines.
    lines: Vec<[(f64, f64); 2]>,
}

fn draw(list: &List, language: Language, rows: &[(&str, String)]) -> Result<Vec<u8>> {
    let mut document = Document::new();
    let title = match (list.title.as_str(), language) {
        ("", Language::English) => "Marks",
        ("", Language::French) => "Notes",
        (title, _) => title,
    };
    document.set_metadata(Metadata::new().title(title.into()));
    let (width, height) = list.paper.size();
    let size = PageSettings::from_wh(width as f32, height as f32);
    let size = size.ok_or_else(|| Error::Pdf("wrong size of paper".into()))?;
    for content in pages(list, rows)? {
        let mut page = document.start_page_with(size.clone());
        let mut surface = page.surface();
        for text in &content.texts {
            text.block.draw(&mut surface, text.x, text.y, BLACK);
        }
        draw_lines(&mut surface, &content.lines);
        surface.finish();
        page.finish();
    }
    let bytes = document.finish();
    bytes.map_err(|error| Error::Pdf(error.to_string()))
}

fn draw_lines(surface: &mut Surface, lines: &[[(f64, f64); 2]]) {
    let mut path = PathBuilder::new();
    for [start, end] in lines {
        path.move_to(start.0 as f32, start.1 as f32);
        path.line_to(end.0 as f32, end.1 as f32);
    }
    if let Some(path) = path.finish() {
        surface.set_fill(None);
        surface.set_stroke(Some(Stroke {
            paint: paint(BLACK),
            width: LINE,
            ..Stroke::default()
        }));
        surface.draw_path(&path);
    }
}

/// Places the students in columns.
fn pages(list: &List, rows: &[(&str, String)]) -> Result<Vec<Page>> {
    let (width, height) = list.paper.size();
    let columns = f64::from(list.columns);
    let column_width = (width - 2.0 * MARGIN - (columns - 1.0) * SEPARATION) / columns;
    let name_width = column_width - MARK_WIDTH;
    if list.columns == 0 || name_width < SMALLEST_NAME {
        return Err(Error::InvalidOption {
            name: "export_ncols",
            value: list.columns.to_string(),
        });
    }

    let mut writer = Writer::new();
    let mut block = |text: &str, scale: f64, width| {
        let block = writer.block(text, &list.font, list.font.size * scale, width);
        if block.ink.is_none() && text.chars().any(char::is_alphanumeric) {
            return Err(Error::NoFont);
        }
        Ok(block)
    };
    // Where the start of a text of this width is, from the start of the line.
    let place = |from_start: f64, text: f64| {
        if list.right_to_left {
            width - from_start - text
        } else {
            from_start
        }
    };
    let mut pages: Vec<Page> = Vec::new();
    let mut column = 0;
    let mut y = 0.0;
    let mut top = MARGIN;
    for (index, (name, mark)) in rows.iter().enumerate() {
        // A mark that is not rounded can be longer than its cell.
        let whole = block(mark, 1.0, None)?;
        let scale = (MARK_WIDTH - 2.0 * PADDING) / whole.width;
        let mark = if scale < 1.0 {
            block(mark, scale, None)?
        } else {
            whole
        };
        let name = shorten(name, name_width - 2.0 * NAME_PADDING, |text| {
            block(text, 1.0, None)
        })?;
        // AMC has whole heights: a page has as many students as with it.
        let row = name.height.max(mark.height).floor() + 2.0 * PADDING;
        let full = y + row + MARGIN > height;
        if full {
            column += 1;
        }
        if index == 0 || (full && column >= list.columns) {
            column = 0;
            let mut page = Page::default();
            if !list.title.is_empty() {
                let block = block(&list.title, 1.0, Some(width - 2.0 * MARGIN))?;
                top = block.height.floor() + 2.0 * MARGIN;
                page.texts.push(Text {
                    x: place(MARGIN, block.width),
                    y: MARGIN,
                    block,
                });
            }
            pages.push(page);
        }
        let Some(page) = pages.last_mut() else {
            continue;
        };
        let start = MARGIN + f64::from(column) * (column_width + SEPARATION);
        let sides = [0.0, name_width, column_width].map(|x| place(start + x, 0.0));
        let [first, _, last] = sides;
        if index == 0 || full {
            y = top;
            page.lines.push([(first, y), (last, y)]);
        }
        let end = y + row;
        page.lines.push([(first, end), (last, end)]);
        page.lines.extend(sides.map(|x| [(x, y), (x, end)]));
        // The names are on the right in both directions.
        let from_start = if list.right_to_left {
            NAME_PADDING
        } else {
            name_width - NAME_PADDING - name.width
        };
        page.texts.push(Text {
            x: place(start + from_start, name.width),
            y: y + PADDING,
            block: name,
        });
        let space = (MARK_WIDTH - mark.width) / 2.0;
        page.texts.push(Text {
            x: place(start + name_width + space, mark.width),
            y: y + PADDING,
            block: mark,
        });
        y = end;
    }
    if pages.is_empty() {
        return Err(Error::NoSheets);
    }
    Ok(pages)
}

/// Removes the end of a text that is too long.
fn shorten(text: &str, width: f64, mut block: impl FnMut(&str) -> Result<Block>) -> Result<Block> {
    let whole = block(text)?;
    if whole.width <= width {
        return Ok(whole);
    }
    let ends: Vec<_> = text.char_indices().map(|(end, _)| end).collect();
    let mut cut = |count: usize| {
        let end = ends.get(count).copied().unwrap_or(text.len());
        block(&format!("{}…", text[..end].trim_end()))
    };
    // The number of letters to keep is between these ones.
    let (mut short, mut long) = (0, ends.len());
    while long - short > 1 {
        let middle = usize::midpoint(short, long);
        if cut(middle)?.width <= width {
            short = middle;
        } else {
            long = middle;
        }
    }
    cut(short)
}

impl Paper {
    /// Width and height, in points.
    fn size(self) -> (f64, f64) {
        let millimeter = 72.0 / 25.4;
        match self {
            Self::A3 => (297.0 * millimeter, 420.0 * millimeter),
            Self::A4 => (210.0 * millimeter, 297.0 * millimeter),
            Self::Letter => (612.0, 792.0),
            Self::Legal => (612.0, 1008.0),
        }
    }
}

impl Default for List {
    fn default() -> Self {
        Self {
            title: String::new(),
            columns: 2,
            paper: Paper::A4,
            right_to_left: false,
            font: Font {
                family: "FreeSans, sans-serif".into(),
                // AMC asks for 8 points, which it counts as 1/96 inch.
                size: 8.0 * 96.0 / 72.0,
                bold: false,
                italic: false,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(count: usize) -> Vec<(&'static str, String)> {
        vec![("Zoé Élan", "12,5".into()); count]
    }

    /// Horizontal positions of the first name and of its mark.
    fn first(page: &Page, title: bool) -> [f64; 2] {
        let texts = &page.texts[usize::from(title)..];
        [texts[0].x, texts[1].x]
    }

    #[test]
    fn fills_the_columns_of_the_pages() {
        let mut list = List::default();
        let one = pages(&list, &rows(1)).unwrap();
        // A line above the first row, then one under each, and three sides.
        assert_eq!((one.len(), one[0].lines.len()), (1, 5));
        assert_eq!(one[0].lines[0][0], (MARGIN, MARGIN));
        let height = one[0].lines[1][0].1 - MARGIN;
        let (_, paper) = list.paper.size();
        let by_column = ((paper - 2.0 * MARGIN) / height) as usize;

        let count = |list: &List, count| {
            let pages = pages(list, &rows(count)).unwrap();
            pages.iter().map(|p| p.texts.len()).collect::<Vec<_>>()
        };
        let by_page = 2 * by_column;
        assert_eq!(count(&list, by_page), [2 * by_page]);
        assert_eq!(count(&list, by_page + 1), [2 * by_page, 2]);
        // The title is on every page, and takes some space.
        list.title = "Exam".into();
        let titled = count(&list, by_page);
        assert_eq!(titled.len(), 2);
        assert_eq!(titled.iter().sum::<usize>(), 2 * by_page + 2);
    }

    #[test]
    fn places_the_marks_after_the_names() {
        let mut list = List {
            title: "Exam".into(),
            ..List::default()
        };
        let [name, mark] = first(&pages(&list, &rows(1)).unwrap()[0], true);
        assert!(name < mark);
        list.right_to_left = true;
        let page = &pages(&list, &rows(1)).unwrap()[0];
        let [name, mark] = first(page, true);
        assert!(name > mark);
        assert!(page.texts[0].x > 500.0);
    }

    #[test]
    fn reads_the_columns_from_right_to_left() {
        let mut list = List::default();
        let rows = rows(150);
        let left = pages(&list, &rows).unwrap();
        list.right_to_left = true;
        let right = pages(&list, &rows).unwrap();
        assert_eq!((left.len(), right.len()), (2, 2));
        let (width, _) = list.paper.size();
        for (left, right) in left.iter().zip(&right) {
            // The lines are mirrored.
            for (left, right) in left.lines.iter().zip(&right.lines) {
                for (left, right) in left.iter().zip(right) {
                    assert!((width - left.0 - right.0).abs() < 1e-6);
                    assert!((left.1 - right.1).abs() < 1e-6);
                }
            }
            // So are the marks, which are centered.
            for (left, right) in left.texts.iter().zip(&right.texts).skip(1).step_by(2) {
                assert!((width - left.x - left.block.width - right.x).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn keeps_the_marks_in_their_cells() {
        let rows = [("Zoé", "0,333333333333333".into())];
        let page = &pages(&List::default(), &rows).unwrap()[0];
        let [side, end] = [page.lines[3][0].0, page.lines[4][0].0];
        let mark = &page.texts[1];
        assert!(side < mark.x && mark.x + mark.block.width < end);
    }

    #[test]
    fn cuts_the_long_names() {
        let mut writer = Writer::new();
        let font = List::default().font;
        let mut block = |text: &str| Ok(writer.block(text, &font, font.size, None));
        let long = "Élan ".repeat(50);
        let whole = shorten("Élan", 100.0, &mut block).unwrap();
        let cut = shorten(&long, 100.0, &mut block).unwrap();
        assert!(whole.width < 50.0);
        assert!(cut.width <= 100.0 && cut.width > 70.0, "{}", cut.width);
    }

    #[test]
    fn refuses_columns_that_are_too_narrow() {
        for columns in [0, 7, u32::MAX] {
            let list = List {
                columns,
                ..List::default()
            };
            let result = pages(&list, &rows(1));
            assert!(matches!(result, Err(Error::InvalidOption { .. })));
        }
        let list = List {
            columns: 5,
            ..List::default()
        };
        assert!(pages(&list, &rows(1)).is_ok());
    }
}
