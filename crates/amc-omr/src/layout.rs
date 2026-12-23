use std::{
    collections::{BTreeMap, HashSet},
    sync::Mutex,
};

use amc_project::{Module, Project};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::{
    Error, Result,
    geometry::{Area, Corners, Point},
};

/// Page of the subject.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub struct Page {
    pub student: i64,
    pub page: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    Rectangle,
    Oval,
}

/// Box to be ticked by the student.
#[derive(Debug, Clone)]
pub(crate) struct AnswerBox {
    pub question: i64,
    pub answer: i64,
    pub area: Area,
    pub shape: Shape,
    /// Whether the scans tell something about this box.
    pub scanned: bool,
}

/// Small box at the top of a page. Together they make three binary numbers:
/// the student, the page and a check.
#[derive(Debug, Clone)]
pub(crate) struct Digit {
    pub number: i64,
    pub digit: i64,
    pub area: Area,
}

#[derive(Debug, Clone)]
pub(crate) struct PageLayout {
    pub width: f64,
    pub height: f64,
    pub mark_diameter: f64,
    pub marks: Corners,
    pub digits: Vec<Digit>,
    pub boxes: Vec<AnswerBox>,
    pub name_field: Option<Area>,
}

/// Layout of the subject.
pub(crate) struct Layout {
    db: Mutex<Connection>,
    /// Any page: the marks and the digits have the same position on all pages.
    pub reference: PageLayout,
}

/// Direction of a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Orientation {
    Portrait,
    Landscape,
}

impl Orientation {
    /// `None` for a page that is nearly square.
    pub fn new(height: f64, width: f64) -> Option<Self> {
        if height > 1.1 * width {
            Some(Self::Portrait)
        } else if width > 1.1 * height {
            Some(Self::Landscape)
        } else {
            None
        }
    }
}

impl Layout {
    /// Direction of the pages of the subject, if it is the same for all.
    pub fn orientation(project: &Project) -> Result<Option<Orientation>> {
        let db = project.current(Module::Layout)?;
        let mut statement = db.prepare("SELECT DISTINCT height,width FROM layout_page")?;
        let pages = statement
            .query_map([], |row| Ok(Orientation::new(row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let first = pages.first().copied().flatten();
        Ok(first.filter(|first| pages.iter().all(|page| *page == Some(*first))))
    }

    /// Number and check of all the pages.
    pub fn codes(project: &Project) -> Result<HashSet<(Page, i64)>> {
        let db = project.current(Module::Layout)?;
        let mut statement = db.prepare("SELECT student,page,checksum FROM layout_page")?;
        let codes = statement.query_map([], |row| {
            let (student, page) = (row.get(0)?, row.get(1)?);
            Ok((Page { student, page }, row.get(2)?))
        })?;
        Ok(codes.collect::<rusqlite::Result<_>>()?)
    }

    pub fn open(project: &Project) -> Result<Self> {
        let db = project.current(Module::Layout)?;
        let reference = db
            .query_row(
                "SELECT student,page FROM layout_page WHERE markdiameter>0 LIMIT 1",
                [],
                |row| {
                    Ok(Page {
                        student: row.get(0)?,
                        page: row.get(1)?,
                    })
                },
            )
            .optional()?
            .ok_or(Error::NoLayout)?;
        Ok(Self {
            reference: read_page(&db, reference)?,
            db: Mutex::new(db),
        })
    }

    fn db(&self) -> std::sync::MutexGuard<'_, Connection> {
        // Queries do not leave the connection in an invalid state.
        self.db.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub fn exists(&self, page: Page, check: i64) -> Result<bool> {
        Ok(self.db().query_row(
            "SELECT EXISTS(SELECT 1 FROM layout_page WHERE student=? AND page=? AND checksum=?)",
            params![page.student, page.page, check],
            |row| row.get(0),
        )?)
    }

    pub fn page(&self, page: Page) -> Result<PageLayout> {
        read_page(&self.db(), page)
    }

    /// Whether a code on each page tells which ones belong together.
    pub fn has_page_codes(&self) -> Result<bool> {
        let code: Option<String> = self
            .db()
            .query_row(
                "SELECT value FROM layout_variables WHERE name='build:multi'",
                [],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        Ok(!matches!(code.as_deref(), None | Some("" | "0")))
    }

    /// Whether photocopies cannot be told apart from the scans alone: sheets
    /// have several pages to scan, and no code identifies the copies.
    pub fn needs_grouping(&self) -> Result<bool> {
        let pages: Option<i64> = self.db().query_row(
            "SELECT MAX(n) FROM (SELECT COUNT(*) AS n FROM \
             (SELECT student,page FROM layout_box WHERE role=1 \
              UNION SELECT student,page FROM layout_zone) GROUP BY student)",
            [],
            |row| row.get(0),
        )?;
        Ok(pages.unwrap_or(0) > 1 && !self.has_page_codes()?)
    }
}

fn area(row: &Row) -> rusqlite::Result<Area> {
    Ok(Area {
        left: row.get("xmin")?,
        right: row.get("xmax")?,
        top: row.get("ymin")?,
        bottom: row.get("ymax")?,
    })
}

fn read_page(db: &Connection, page: Page) -> Result<PageLayout> {
    const DO_NOT_SCAN: i64 = 0x1;
    const OVAL: i64 = 0x10;

    let key = params![page.student, page.page];
    let incomplete = || Error::IncompleteLayout {
        student: page.student,
        page: page.page,
    };
    let (width, height, mark_diameter) = db
        .query_row(
            "SELECT width,height,markdiameter FROM layout_page WHERE student=? AND page=?",
            key,
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?
        .ok_or_else(incomplete)?;
    let marks: BTreeMap<i64, Point> = db
        .prepare_cached("SELECT corner,x,y FROM layout_mark WHERE student=? AND page=?")?
        .query_map(key, |row| {
            // AMC rounds these positions, which moves pages by less than 0.01
            // pixel. With the same rounding, the results are the same.
            let round = |value: f64| (value * 100.0).round() / 100.0;
            Ok((
                row.get(0)?,
                Point::new(round(row.get(1)?), round(row.get(2)?)),
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mark = |corner| marks.get(&corner).copied().ok_or_else(incomplete);
    let digits = db
        .prepare_cached(
            "SELECT * FROM layout_digit WHERE student=? AND page=? ORDER BY numberid,digitid",
        )?
        .query_map(key, |row| {
            Ok(Digit {
                number: row.get("numberid")?,
                digit: row.get("digitid")?,
                area: area(row)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let boxes = db
        .prepare_cached("SELECT * FROM layout_box WHERE student=? AND page=? AND role=1")?
        .query_map(key, |row| {
            let flags: Option<i64> = row.get("flags")?;
            let flags = flags.unwrap_or(0);
            Ok(AnswerBox {
                question: row.get("question")?,
                answer: row.get("answer")?,
                area: area(row)?,
                shape: if flags & OVAL != 0 {
                    Shape::Oval
                } else {
                    Shape::Rectangle
                },
                scanned: flags & DO_NOT_SCAN == 0,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let name_field = db
        .prepare_cached("SELECT * FROM layout_zone WHERE student=? AND page=? AND zone='__n'")?
        .query_map(key, area)?
        .last()
        .transpose()?;
    Ok(PageLayout {
        width,
        height,
        mark_diameter,
        marks: [mark(1)?, mark(2)?, mark(3)?, mark(4)?],
        digits,
        boxes,
        name_field,
    })
}
