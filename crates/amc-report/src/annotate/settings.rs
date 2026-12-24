use amc_project::Project;

use super::color::Color;
use crate::{Error, Language, Result};

/// How the sheets are annotated. AMC stores some of these choices in the
/// project, and the others in its preferences.
#[derive(Debug, Clone, PartialEq)]
pub struct Annotation {
    pub symbols: Symbols,
    /// Whether to annotate the questions that do not count in the mark.
    pub indicative: bool,
    /// Width of the lines, in points.
    pub line_width: f64,
    pub font: Font,
    /// Color of the texts.
    pub color: Color,
    /// Where the score of a question is written.
    pub position: Position,
    /// Between a box and the score of its question, in inches.
    pub box_distance: f64,
    /// Significant digits of the numbers.
    pub digits: Option<usize>,
    /// Whether the subject is written from right to left.
    pub right_to_left: bool,
    /// Text at the top of the first page.
    pub verdict: String,
    /// Score of a question: an expression of Perl.
    pub question_verdict: String,
    /// The same for a question that is cancelled.
    pub cancelled_verdict: String,
    /// Model for the names of the files.
    pub file_name: String,
    /// Whether the names of the files only have simple characters.
    pub ascii_names: bool,
    /// Whether to make one file for all the sheets.
    pub single_file: bool,
    pub existing: Existing,
    /// Whether to add the pages without boxes, which are not scanned.
    pub whole_subject: bool,
    /// Whether to add the pages of the individual solution.
    pub solution: bool,
    /// Largest width and height of the scans, in pixels.
    pub largest_scan: (Option<u32>, Option<u32>),
    pub scan_format: ScanFormat,
}

/// What to do with the files that are already there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Existing {
    #[default]
    Replace,
    /// Only replace the files that are older than the marks.
    Update,
    /// Never replace a file. A sheet has a new one if the file with its name
    /// is not known to be its own.
    Keep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanFormat {
    /// With a quality from 1 to 100.
    Jpeg(u8),
    Png,
}

/// Where the score of a question is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Position {
    /// In the margin where the lines begin.
    Margin,
    /// In the margin on the side of the boxes, for a text with two columns.
    Margins,
    /// Next to the boxes.
    Boxes,
    /// In the areas that the source defines.
    Areas,
    Nowhere,
}

/// Symbol drawn on a box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Symbol {
    pub shape: Shape,
    pub color: Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Nothing,
    Circle,
    /// A cross.
    Mark,
    Box,
}

/// Symbols of the four kinds of boxes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Symbols {
    /// Wrong answer, not ticked.
    pub wrong_empty: Symbol,
    pub wrong_ticked: Symbol,
    /// Correct answer, not ticked.
    pub correct_empty: Symbol,
    pub correct_ticked: Symbol,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Font {
    /// Names in order of preference, with commas between them.
    pub family: String,
    /// In points.
    pub size: f64,
    pub bold: bool,
    pub italic: bool,
}

impl Font {
    /// Reads a description such as `Linux Libertine O Bold 12`.
    fn parse(description: &str) -> Option<Self> {
        let mut words: Vec<_> = description.split_whitespace().collect();
        let size = words.last().and_then(|word| word.parse().ok());
        if size.is_some() {
            words.pop();
        }
        let mut font = Self {
            family: String::new(),
            size: size.unwrap_or(12.0),
            bold: false,
            italic: false,
        };
        while let Some(word) = words.last() {
            match word.to_ascii_lowercase().as_str() {
                "bold" => font.bold = true,
                "italic" | "oblique" => font.italic = true,
                "regular" | "normal" => {}
                _ => break,
            }
            words.pop();
        }
        font.family = words.join(" ").trim_end_matches(',').into();
        (font.size > 0.0 && font.size.is_finite()).then_some(font)
    }
}

impl Annotation {
    /// `language` is that of the default text at the top of the sheets.
    pub fn from_project(project: &Project, language: Language) -> Result<Self> {
        let options = project.options();
        let text = |name| options.text(name).filter(|value| !value.is_empty());
        let boolean = |name| text(name).is_some_and(|value| value != "0");
        let option = |name, default, parse: &dyn Fn(&str) -> Option<f64>| {
            let value = text(name).unwrap_or(default);
            parse(value)
                .filter(|number| number.is_finite() && *number >= 0.0)
                .ok_or_else(|| invalid(name, value))
        };
        let color = |name, default| {
            let value = text(name).unwrap_or(default);
            Color::parse(value).ok_or_else(|| invalid(name, value))
        };
        let symbol = |shape_option, default, color_option, default_color| {
            let shape = match text(shape_option).unwrap_or(default) {
                "none" => Shape::Nothing,
                "circle" => Shape::Circle,
                "mark" => Shape::Mark,
                "box" => Shape::Box,
                shape => return Err(invalid(shape_option, shape)),
            };
            let color = color(color_option, default_color)?;
            Ok(Symbol { shape, color })
        };
        let verdict = match language {
            Language::English => "%(ID)\nMark: %s/%m (total score: %S/%M)",
            Language::French => "%(ID)\nNote : %s/%m (score total : %S/%M)",
        };
        // An empty text is a choice.
        let written = |name, default| options.text(name).unwrap_or(default).to_owned();
        let font = text("annote_font_name").unwrap_or("Linux Libertine O 12");
        let digits = option("annote_chsign", "4", &|value| value.parse().ok())? as usize;
        let largest = text("embedded_max_size").unwrap_or("1000x1500");
        let (width, height) = largest
            .split_once(['x', 'X'])
            .ok_or_else(|| invalid("embedded_max_size", largest))?;
        let side = |value: &str| value.trim().parse().ok().filter(|side| *side > 0);
        let quality = option("embedded_jpeg_quality", "75", &|value| value.parse().ok())?;
        let position = text("annote_position").unwrap_or("marges");
        Ok(Self {
            symbols: Symbols {
                wrong_empty: symbol("symbole_0_0_type", "none", "symbole_0_0_color", "black")?,
                wrong_ticked: symbol("symbole_0_1_type", "circle", "symbole_0_1_color", "red")?,
                correct_empty: symbol("symbole_1_0_type", "mark", "symbole_1_0_color", "red")?,
                correct_ticked: symbol("symbole_1_1_type", "mark", "symbole_1_1_color", "blue")?,
            },
            indicative: boolean("symboles_indicatives"),
            line_width: option("symboles_trait", "2", &|value| value.parse().ok())?,
            font: Font::parse(font).ok_or_else(|| invalid("annote_font_name", font))?,
            color: color("annote_color", "red")?,
            position: match position.to_ascii_lowercase().as_str() {
                "marge" => Position::Margin,
                // AMC writes the second one for a separate answer sheet, then does
                // not know it. Next to the boxes, scores would hide some.
                "marges" | "cases" => Position::Margins,
                "case" => Position::Boxes,
                "zones" => Position::Areas,
                "none" => Position::Nowhere,
                _ => return Err(invalid("annote_position", position)),
            },
            box_distance: option("annote_ecart", "1cm", &inches)?,
            digits: Some(digits).filter(|digits| *digits > 0),
            right_to_left: boolean("annote_rtl"),
            verdict: written("verdict", verdict),
            question_verdict: written("verdict_q", "\"%s/%m\""),
            cancelled_verdict: written("verdict_qc", "\"X\""),
            file_name: text("modele_regroupement").unwrap_or("(N)-(ID)").into(),
            ascii_names: text("ascii_filenames").is_none() || boolean("ascii_filenames"),
            single_file: text("regroupement_type") == Some("ALL"),
            existing: match text("regroupement_copies") {
                Some("DONT_OVERWRITE") => Existing::Keep,
                _ => Existing::Replace,
            },
            whole_subject: boolean("regroupement_compose"),
            solution: boolean("add_corrected"),
            largest_scan: (side(width), side(height)),
            scan_format: match text("embedded_format").unwrap_or("jpeg") {
                "jpeg" => ScanFormat::Jpeg(quality.clamp(1.0, 100.0) as u8),
                "png" => ScanFormat::Png,
                format => return Err(invalid("embedded_format", format)),
            },
        })
    }
}

fn invalid(name: &'static str, value: &str) -> Error {
    Error::InvalidOption {
        name,
        value: value.to_owned(),
    }
}

/// Reads a length, in inches if it has no unit.
fn inches(length: &str) -> Option<f64> {
    const UNITS: [(&str, f64); 7] = [
        ("in", 1.0),
        ("ft", 12.0),
        ("yd", 36.0),
        ("pt", 1.0 / 72.0),
        ("cm", 1.0 / 2.54),
        ("mm", 1.0 / 25.4),
        ("m", 1000.0 / 25.4),
    ];
    let (number, factor) = UNITS
        .iter()
        .find_map(|(unit, factor)| Some((length.strip_suffix(unit)?, *factor)))
        .unwrap_or((length, 1.0));
    Some(number.trim().parse::<f64>().ok()? * factor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_lengths() {
        for (length, expected) in [
            ("1cm", 1.0 / 2.54),
            ("5 mm", 5.0 / 25.4),
            ("0.01m", 10.0 / 25.4),
            ("36pt", 0.5),
            ("0.5", 0.5),
        ] {
            assert!((inches(length).unwrap() - expected).abs() < 1e-12);
        }
        assert_eq!(inches("one cm"), None);
    }

    #[test]
    fn reads_the_position_that_amc_writes_for_a_separate_sheet() {
        let directory = tempfile::tempdir().unwrap();
        let options = "<project><annote_position>cases</annote_position></project>";
        std::fs::write(directory.path().join("options.xml"), options).unwrap();
        let project = Project::open(directory.path()).unwrap();
        let annotation = Annotation::from_project(&project, Language::French).unwrap();
        assert_eq!(annotation.position, Position::Margins);
    }

    #[test]
    fn reads_fonts() {
        let font = |family: &str, size, bold, italic| Font {
            family: family.into(),
            size,
            bold,
            italic,
        };
        for (description, expected) in [
            (
                "Linux Libertine O 12",
                font("Linux Libertine O", 12.0, false, false),
            ),
            ("Serif Bold Italic 10.5", font("Serif", 10.5, true, true)),
            ("Sans", font("Sans", 12.0, false, false)),
        ] {
            assert_eq!(Font::parse(description), Some(expected));
        }
        assert_eq!(Font::parse("Serif 0"), None);
    }
}
