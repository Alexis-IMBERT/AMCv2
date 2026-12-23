//! Positions of the boxes and of the marks on the pages of the subject.

use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};

use amc_project::{Module, Project};
use regex::{Captures, Regex};
use rusqlite::{Transaction, params};
use serde::Serialize;

use crate::{
    Defect, Error, Result, defects,
    files::{annotations_outdated, integer, modified, read, regex, update},
};

/// Resolution of the positions in the database.
const DPI: f64 = 300.0;

/// Corner marks, in the order of their numbers in the database, from 1.
const MARKS: [&str; 4] = ["positionHG", "positionHD", "positionBD", "positionBG"];

/// Role of a box to tick.
const ANSWER: i64 = 1;
/// Flag of a zone that shows who the student is.
const IDENTIFIES: i64 = 1;

const DO_NOT_SCAN: i64 = 0x1;
const DO_NOT_ANNOTATE: i64 = 0x2;
const RETICK: i64 = 0x4;
const OVAL: i64 = 0x10;

/// What was stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Layout {
    pub pages: usize,
    pub boxes: usize,
    pub defects: Vec<Defect>,
}

/// Smallest and largest coordinates, in inches.
///
/// As in AMC, a coordinate equal to 0 is ignored.
#[derive(Default, Clone, Copy)]
struct Range(Option<(f64, f64)>);

impl Range {
    fn add(&mut self, value: f64) {
        if value != 0.0 {
            let (min, max) = self.0.unwrap_or((value, value));
            self.0 = Some((min.min(value), max.max(value)));
        }
    }
}

#[derive(Default)]
struct Element {
    x: Range,
    y: Range,
    oval: bool,
    has_shape: bool,
    character: Option<String>,
}

/// Limits of an element on the page, in pixels from the top left corner.
struct Limits {
    xmin: f64,
    xmax: f64,
    ymin: f64,
    ymax: f64,
}

impl Element {
    fn limits(&self, page_height: f64) -> Limits {
        let (left, right) = self.x.0.unwrap_or_default();
        let (bottom, top) = self.y.0.unwrap_or_default();
        Limits {
            xmin: left * DPI,
            xmax: right * DPI,
            ymin: DPI * (page_height - top),
            ymax: DPI * (page_height - bottom),
        }
    }
}

struct Page {
    name: String,
    width: f64,
    height: f64,
    /// Height of the paper, from which the positions are measured.
    paper_height: f64,
    elements: BTreeMap<String, Element>,
}

/// Content of a `.xy` file.
#[derive(Default)]
pub(crate) struct Positions {
    pages: Vec<Page>,
    /// Sheet, question, flags.
    flags: Vec<(i64, i64, i64)>,
    /// Sheet, student, file name.
    associations: Vec<(i64, String, String)>,
    /// Sheet, question, number printed on the sheet.
    numbers: Vec<(i64, i64, String)>,
    variables: BTreeMap<String, String>,
    questions: BTreeMap<i64, String>,
}

struct Expressions {
    page: Regex,
    position: Regex,
    character: Regex,
    flag: Regex,
    association: Regex,
    variable: Regex,
    question: Regex,
    number: Regex,
}

impl Expressions {
    fn new() -> Self {
        Self {
            page: regex(r"\\page\{([^}]+)\}\{([^}]+)\}\{([^}]+)\}(?:\{([^}]+)\}\{([^}]+)\})?"),
            position: regex(
                r"\\tracepos\{(.+?)\}\{([+-]?[0-9.]+[a-z]*)\}\{([+-]?[0-9.]+[a-z]*)\}(?:\{([a-zA-Z]*)\})?$",
            ),
            character: regex(r"\\boxchar\{(.+)\}\{(.*)\}$"),
            flag: regex(r"\\(dontscan|dontannotate|retick)\{([0-9]+),([0-9]+)\}"),
            association: regex(r"\\association\{([0-9]+)\}\{(.*)\}\{(.*)\}"),
            variable: regex(r"\\with\{(.+?)=(.*)\}"),
            question: regex(r"\\question\{([0-9]+)\}\{(.*)\}"),
            number: regex(r"\\questionnum\{([0-9]+)\}\{([0-9]+)\}\{(.*)\}"),
        }
    }
}

impl Positions {
    /// Lowest number of a sheet, or 0 without any page.
    pub fn first_sheet(&self) -> Result<i64> {
        let sheets = self.pages.iter().map(|page| {
            let sheet = page.name.split('/').next().unwrap_or_default();
            integer(sheet)
        });
        let sheets: Vec<_> = sheets.collect::<Result<_>>()?;
        Ok(sheets.into_iter().min().unwrap_or_default())
    }

    pub fn read(path: &Path) -> Result<Self> {
        Self::parse(&read(path)?)
    }

    /// Replaces the layout in the database.
    pub fn store(&self, db: &Transaction, source: &str, timestamp: i64) -> Result<Layout> {
        clear(db)?;
        db.execute(
            "INSERT INTO layout_source (src,timestamp) VALUES (?,?)",
            params![source, timestamp],
        )?;
        let boxes = store(db, self, db.last_insert_rowid())?;
        let defects = defects(db)?;
        crate::defects::store(db, &defects)?;
        Ok(Layout {
            pages: self.pages.len(),
            boxes,
            defects,
        })
    }

    fn parse(content: &str) -> Result<Self> {
        let expressions = Expressions::new();
        let mut positions = Self::default();
        for line in content.lines() {
            positions.add(line, &expressions)?;
        }
        Ok(positions)
    }

    fn add(&mut self, line: &str, expressions: &Expressions) -> Result<()> {
        if let Some(c) = expressions.page.captures(line) {
            self.pages.push(page(&c)?);
        } else if let Some(c) = expressions.position.captures(line) {
            let (x, y) = (inches(&c[2])?, inches(&c[3])?);
            if let Some(element) = self.element(&c[1]) {
                element.x.add(x);
                element.y.add(y);
                let shape = c.get(4).map_or("", |shape| shape.as_str());
                // The first shape is kept if they differ.
                if !element.has_shape {
                    element.has_shape = !shape.is_empty();
                    element.oval = shape == "oval";
                }
            }
        } else if let Some(c) = expressions.character.captures(line) {
            if let Some(element) = self.element(&c[1]) {
                element.character = Some(c[2].to_owned());
            }
        } else if let Some(c) = expressions.flag.captures(line) {
            let flag = match &c[1] {
                "dontscan" => DO_NOT_SCAN,
                "dontannotate" => DO_NOT_ANNOTATE,
                _ => RETICK,
            };
            self.flags.push((integer(&c[2])?, integer(&c[3])?, flag));
        } else if let Some(c) = expressions.association.captures(line) {
            let file = c[3].replace(['{', '}', '\\'], "");
            self.associations.push((integer(&c[1])?, c[2].into(), file));
        } else if let Some(c) = expressions.variable.captures(line) {
            self.variables.insert(c[1].into(), c[2].into());
        } else if let Some(c) = expressions.question.captures(line) {
            self.questions.insert(integer(&c[1])?, c[2].into());
        } else if let Some(c) = expressions.number.captures(line) {
            self.numbers
                .push((integer(&c[1])?, integer(&c[2])?, c[3].into()));
        }
        Ok(())
    }

    /// Element of the current page, without the sheet and the page that may
    /// come before its name.
    fn element(&mut self, name: &str) -> Option<&mut Element> {
        let name = match name.split_once(':') {
            Some((prefix, rest)) if is_page_prefix(prefix) => rest,
            _ => name,
        };
        let page = self.pages.last_mut()?;
        Some(page.elements.entry(name.to_owned()).or_default())
    }
}

fn is_page_prefix(text: &str) -> bool {
    let is_number = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    matches!(text.split_once('/'), Some((sheet, page)) if is_number(sheet) && is_number(page))
}

fn page(captures: &Captures) -> Result<Page> {
    // Some engines do not know the size of the paper.
    let paper_height = captures
        .get(5)
        .map(|height| height.as_str())
        .filter(|height| height.contains(|c| matches!(c, '1'..='9')))
        .unwrap_or(&captures[3]);
    Ok(Page {
        name: captures[1].to_owned(),
        width: inches(&captures[2])?,
        height: inches(&captures[3])?,
        paper_height: inches(paper_height)?,
        elements: BTreeMap::new(),
    })
}

/// Reads a length written by LaTeX.
fn inches(length: &str) -> Result<f64> {
    let invalid = || Error::InvalidLength(length.to_owned());
    let text = length.trim();
    let unit = text.trim_start_matches(|c: char| !c.is_ascii_alphabetic());
    let number = text[..text.len() - unit.len()].trim_end();
    let per_inch = match unit {
        "in" => 1.0,
        "cm" => 2.54,
        "mm" => 25.4,
        "pt" => 72.27,
        "sp" => 65536.0 * 72.27,
        _ => return Err(invalid()),
    };
    Ok(number.parse::<f64>().map_err(|_| invalid())? / per_inch)
}

/// Sheet, page, and check code, such as `+1/2/57+`.
fn page_numbers(name: &str) -> Result<[i64; 3]> {
    let invalid = || Error::InvalidPage(name.to_owned());
    let text = name.strip_prefix('+').unwrap_or(name);
    let text = text.strip_suffix('+').unwrap_or(text);
    let numbers = text
        .split('/')
        .map(|n| n.parse::<u32>().map(i64::from))
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|_| invalid())?;
    numbers.try_into().map_err(|_| invalid())
}

/// Replaces the layout of a project with the one of a `.xy` file, written by
/// LaTeX with the subject.
pub fn store_layout(project: &Project, path: &Path) -> Result<Layout> {
    let positions = Positions::read(path)?;
    let source = project.shortcuts().shorten(path);
    update(project, Module::Layout, &[Module::Capture], |db| {
        let layout = positions.store(db, &source, modified(path))?;
        annotations_outdated(db)?;
        Ok(layout)
    })
}

fn clear(db: &Transaction) -> Result<()> {
    db.execute_batch(
        "DELETE FROM layout_page;
         DELETE FROM layout_mark;
         DELETE FROM layout_zone;
         DELETE FROM layout_box;
         DELETE FROM layout_digit;
         DELETE FROM layout_source;
         DELETE FROM layout_question;
         DELETE FROM layout_questionnum;
         DELETE FROM layout_association;
         DELETE FROM layout_variables WHERE name LIKE 'build:%';",
    )?;
    Ok(())
}

/// Returns the number of boxes to tick.
fn store(db: &Transaction, positions: &Positions, source: i64) -> Result<usize> {
    for (name, value) in &positions.variables {
        db.execute(
            "INSERT INTO layout_variables (name,value) VALUES (?,?)",
            [&format!("build:{name}"), value],
        )?;
    }
    for association in &positions.associations {
        db.prepare_cached("INSERT INTO layout_association (student,id,filename) VALUES (?,?,?)")?
            .execute(params![association.0, association.1, association.2])?;
    }
    for (question, name) in positions.questions.iter().filter(|(_, n)| !n.is_empty()) {
        db.prepare_cached("INSERT INTO layout_question (question,name) VALUES (?,?)")?
            .execute(params![question, name])?;
    }
    let names = ElementNames {
        digit: regex(r"chiffre:([0-9]+),([0-9]+)$"),
        zone: regex(r"__zone:(.*):(.*)"),
        answer: regex(
            r"(case|casequestion|score|scorequestion|qtext|atext):(.*):([0-9]+),(-?[0-9]+)$",
        ),
    };
    let mut boxes = 0;
    for (position, page) in (1..).zip(&positions.pages) {
        boxes += store_page(db, page, position, source, &names)?;
    }
    // A question may have boxes on several pages.
    let mut flags: HashMap<(i64, i64), i64> = HashMap::new();
    for (sheet, question, flag) in &positions.flags {
        *flags.entry((*sheet, *question)).or_default() |= flag;
    }
    for ((sheet, question), flag) in flags {
        db.prepare_cached(
            "UPDATE layout_box SET flags=flags|? WHERE student=? AND question=? AND role=?",
        )?
        .execute([flag, sheet, question, ANSWER])?;
    }
    for (sheet, question, number) in &positions.numbers {
        db.prepare_cached(
            "INSERT OR REPLACE INTO layout_questionnum (student,question,number) VALUES (?,?,?)",
        )?
        .execute(params![sheet, question, number])?;
    }
    Ok(boxes)
}

struct ElementNames {
    digit: Regex,
    zone: Regex,
    answer: Regex,
}

fn store_page(
    db: &Transaction,
    page: &Page,
    position: i64,
    source: i64,
    names: &ElementNames,
) -> Result<usize> {
    let [sheet, number, check] = page_numbers(&page.name)?;
    let marks: Vec<_> = page
        .elements
        .iter()
        .filter(|(name, _)| MARKS.iter().any(|mark| name.ends_with(mark)))
        .map(|(_, element)| element.limits(page.paper_height))
        .collect();
    let sizes = marks
        .iter()
        .flat_map(|mark| [mark.xmax - mark.xmin, mark.ymax - mark.ymin]);
    let diameter = sizes.sum::<f64>() / (2 * marks.len().max(1)) as f64;
    db.prepare_cached(
        "INSERT INTO layout_page \
         (student,page,checksum,subjectpage,dpi,width,height,markdiameter,sourceid) \
         VALUES (?,?,?,?,?,?,?,?,?)",
    )?
    .execute(params![
        sheet,
        number,
        check,
        position,
        DPI,
        DPI * page.width,
        DPI * page.height,
        diameter,
        source
    ])?;
    // Pages without marks are not meant to be scanned.
    if marks.is_empty() {
        return Ok(0);
    }
    for (corner, mark) in (1..).zip(MARKS) {
        let element = page.elements.get(mark).ok_or_else(|| Error::MissingMark {
            page: page.name.clone(),
            mark,
        })?;
        let l = element.limits(page.paper_height);
        db.prepare_cached("INSERT INTO layout_mark (student,page,corner,x,y) VALUES (?,?,?,?,?)")?
            .execute(params![
                sheet,
                number,
                corner,
                f64::midpoint(l.xmin, l.xmax),
                f64::midpoint(l.ymin, l.ymax)
            ])?;
    }
    let mut boxes = 0;
    for (name, element) in &page.elements {
        let l = element.limits(page.paper_height);
        if let Some(c) = names.digit.captures(name) {
            db.prepare_cached(
                "INSERT INTO layout_digit (student,page,numberid,digitid,xmin,xmax,ymin,ymax) \
                 VALUES (?,?,?,?,?,?,?,?)",
            )?
            .execute(params![
                sheet,
                number,
                integer(&c[1])?,
                integer(&c[2])?,
                l.xmin,
                l.xmax,
                l.ymin,
                l.ymax
            ])?;
        } else if let Some(c) = names.zone.captures(name) {
            let identifies = c[1].split(',').any(|flag| flag.trim() == "id");
            db.prepare_cached(
                "INSERT INTO layout_zone (student,page,zone,flags,xmin,xmax,ymin,ymax) \
                 VALUES (?,?,?,?,?,?,?,?)",
            )?
            .execute(params![
                sheet,
                number,
                &c[2],
                if identifies { IDENTIFIES } else { 0 },
                l.xmin,
                l.xmax,
                l.ymin,
                l.ymax
            ])?;
        } else if let Some(c) = names.answer.captures(name) {
            let role = role(&c[1]);
            boxes += usize::from(role == ANSWER);
            db.prepare_cached(
                "INSERT INTO layout_box \
                 (student,page,role,question,answer,xmin,xmax,ymin,ymax,flags,char) \
                 VALUES (?,?,?,?,?,?,?,?,?,?,?)",
            )?
            .execute(params![
                sheet,
                number,
                role,
                integer(&c[3])?,
                integer(&c[4])?,
                l.xmin,
                l.xmax,
                l.ymin,
                l.ymax,
                if element.oval { OVAL } else { 0 },
                element.character
            ])?;
        }
    }
    Ok(boxes)
}

/// Number of a role in the database.
fn role(name: &str) -> i64 {
    match name {
        "case" => ANSWER,
        "casequestion" => 2,
        "score" => 100,
        "scorequestion" => 101,
        "qtext" => 102,
        _ => 103,
    }
}

/// Stores the characters of the boxes, from the `.amc` file written with the
/// catalog of questions. Returns their number.
pub fn store_characters(project: &Project, path: &Path) -> Result<usize> {
    update(project, Module::Layout, &[], |db| {
        write_characters(db, path)
    })
}

pub(crate) fn write_characters(db: &Transaction, path: &Path) -> Result<usize> {
    let content = read(path)?;
    let answer = regex(r"\\answer\{.*:([0-9]+),([0-9]+)\}\{(.*)\}$");
    db.execute("DELETE FROM layout_char", [])?;
    let mut count = 0;
    for c in content.lines().filter_map(|line| answer.captures(line)) {
        let sql = "INSERT OR IGNORE INTO layout_char (question,answer,char) VALUES (?,?,?)";
        count +=
            db.prepare_cached(sql)?
                .execute(params![integer(&c[1])?, integer(&c[2])?, &c[3]])?;
    }
    Ok(count)
}

/// Stores the sheet of each page of the individual solutions, from the `.xy`
/// file written with them. Returns the number of pages.
pub fn store_corrected_pages(project: &Project, path: &Path) -> Result<usize> {
    update(project, Module::Layout, &[Module::Capture], |db| {
        let count = write_corrected_pages(db, path)?;
        annotations_outdated(db)?;
        Ok(count)
    })
}

pub(crate) fn write_corrected_pages(db: &Transaction, path: &Path) -> Result<usize> {
    let content = read(path)?;
    let page = regex(r"^\\page\{([^}]+)\}");
    db.execute("DELETE FROM layout_correctedpages", [])?;
    let mut count = 0;
    let pages = content.lines().filter_map(|line| page.captures(line));
    for (number, c) in (1..).zip(pages) {
        let [sheet, ..] = page_numbers(&c[1])?;
        count += db
            .prepare_cached("INSERT INTO layout_correctedpages (student,page) VALUES (?,?)")?
            .execute([sheet, number])?;
    }
    Ok(count)
}
