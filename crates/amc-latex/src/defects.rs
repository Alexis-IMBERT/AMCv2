//! Defects of the subject that would prevent AMC from reading the scans.

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::Result;

/// Boxes and marks may move by this many pixels, at 300 dpi, between pages.
const TOLERANCE: f64 = 0.1;

/// A page of a sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Page {
    pub sheet: i64,
    pub page: i64,
}

impl std::fmt::Display for Page {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}/{}", self.sheet, self.page)
    }
}

/// Problem in the layout of the subject. The lists are never empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Defect {
    #[error("{} sheets have no field for the name, such as sheet {}", .sheets.len(), .sheets[0])]
    NoName { sheets: Vec<i64> },
    #[error("{} sheets have several fields for the name, such as sheet {}", .sheets.len(), .sheets[0])]
    SeveralNames { sheets: Vec<i64> },
    #[error("{} sheets have no box to tick, such as sheet {}", .sheets.len(), .sheets[0])]
    NoBox { sheets: Vec<i64> },
    #[error("{} pages have boxes outside the paper, such as page {}", .pages.len(), .pages[0])]
    OutOfPage { pages: Vec<Page> },
    #[error("{} pages do not have the boxes that identify the sheet, such as page {}", .pages.len(), .pages[0])]
    IncompleteMulti { pages: Vec<Page> },
    #[error(
        "the corner marks or the page numbers are not at the same place on pages {first} and {second}"
    )]
    DifferentPositions { first: Page, second: Page },
}

/// Finds the defects of a subject, from its layout database.
pub fn defects(db: &Connection) -> Result<Vec<Defect>> {
    let mut defects = Vec::new();
    let without = |table: &str| {
        format!(
            "SELECT DISTINCT p.student FROM layout_page AS p WHERE p.student>0 \
             AND NOT EXISTS (SELECT * FROM {table} AND t.student=p.student)"
        )
    };
    let no_name = without("layout_zone AS t WHERE zone='__n'")
        + " AND NOT EXISTS (SELECT * FROM layout_association AS a WHERE a.student=p.student)";
    if let Some(sheets) = sheets(db, &no_name)? {
        defects.push(Defect::NoName { sheets });
    }
    let several =
        "SELECT student FROM layout_zone WHERE zone='__n' GROUP BY student HAVING COUNT(*)>1";
    if let Some(sheets) = sheets(db, several)? {
        defects.push(Defect::SeveralNames { sheets });
    }
    let extraction = variable(db, "build:extractonly")?.unwrap_or_default();
    if matches!(
        extraction.to_ascii_lowercase().as_str(),
        "" | "0" | "no" | "false" | "none"
    ) && let Some(sheets) = sheets(db, &without("layout_box AS t WHERE role=1"))?
    {
        defects.push(Defect::NoBox { sheets });
    }
    let outside = "SELECT DISTINCT b.student,b.page \
         FROM layout_box AS b JOIN layout_page AS p ON b.student=p.student AND b.page=p.page \
         WHERE xmin<0 OR ymin<0 OR xmax>width OR ymax>height ORDER BY b.student,b.page";
    if let Some(pages) = pages(db, outside, [])? {
        defects.push(Defect::OutOfPage { pages });
    }
    // Name of the code that identifies the sheet on each page.
    let multi = variable(db, "build:multi")?.filter(|name| !matches!(name.as_str(), "" | "0"));
    if let Some(name) = multi {
        let incomplete = "SELECT student,page \
             FROM layout_box AS b JOIN layout_question AS q ON b.question=q.question \
             WHERE role=1 GROUP BY student,page HAVING SUM(name LIKE ?)=0";
        if let Some(pages) = pages(db, incomplete, [format!("{name}*%")])? {
            defects.push(Defect::IncompleteMulti { pages });
        }
    }
    defects.extend(different_positions(db)?);
    Ok(defects)
}

/// Keeps a summary of the defects in the database, for AMC.
pub(crate) fn store(db: &Connection, defects: &[Defect]) -> Result<()> {
    db.execute("DELETE FROM layout_defects", [])?;
    for defect in defects {
        let (kind, class, first, second) = match defect {
            Defect::NoName { sheets } => ("NO_NAME", 2, sheets.len().to_string(), sheet(sheets)),
            Defect::SeveralNames { sheets } => {
                ("SEVERAL_NAMES", 3, sheets.len().to_string(), sheet(sheets))
            }
            Defect::NoBox { sheets } => ("NO_BOX", 3, sheets.len().to_string(), sheet(sheets)),
            Defect::OutOfPage { pages } => {
                let count = pages.len().to_string();
                ("OUT_OF_PAGE", 3, count, pages[0].to_string())
            }
            Defect::IncompleteMulti { pages } => {
                let count = pages.len().to_string();
                ("INCOMPLETE_MULTI", 3, count, pages[0].to_string())
            }
            Defect::DifferentPositions { first, second } => (
                "DIFFERENT_POSITIONS",
                3,
                first.to_string(),
                second.to_string(),
            ),
        };
        db.execute(
            "INSERT INTO layout_defects (kind,class,h1,h2) VALUES (?,?,?,?)",
            params![kind, class, first, second],
        )?;
    }
    Ok(())
}

fn sheet(sheets: &[i64]) -> String {
    sheets[0].to_string()
}

fn variable(db: &Connection, name: &str) -> Result<Option<String>> {
    let sql = "SELECT value FROM layout_variables WHERE name=?";
    let value = db.query_row(sql, [name], |row| row.get(0)).optional()?;
    Ok(value.flatten())
}

fn sheets(db: &Connection, sql: &str) -> Result<Option<Vec<i64>>> {
    let mut sheets = db
        .prepare(sql)?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    sheets.sort_unstable();
    Ok(Some(sheets).filter(|sheets| !sheets.is_empty()))
}

fn pages<const N: usize>(
    db: &Connection,
    sql: &str,
    values: [String; N],
) -> Result<Option<Vec<Page>>> {
    let pages = db
        .prepare(sql)?
        .query_map(rusqlite::params_from_iter(values), |row| page(row, 0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(Some(pages).filter(|pages| !pages.is_empty()))
}

fn page(row: &rusqlite::Row, column: usize) -> rusqlite::Result<Page> {
    Ok(Page {
        sheet: row.get(column)?,
        page: row.get(column + 1)?,
    })
}

/// Compares all the pages with the last one.
fn different_positions(db: &Connection) -> Result<Option<Defect>> {
    let last = "ROW_NUMBER() OVER (PARTITION BY %KEY ORDER BY student DESC,page DESC) AS rank";
    let digits = format!(
        "SELECT a.student,a.page,b.student,b.page \
         FROM (SELECT *,{} FROM layout_digit) AS a, layout_digit AS b \
         ON a.rank=1 AND a.digitid=b.digitid AND a.numberid=b.numberid \
            AND (abs(a.xmin-b.xmin)>?1 OR abs(a.xmax-b.xmax)>?1 \
                 OR abs(a.ymin-b.ymin)>?1 OR abs(a.ymax-b.ymax)>?1) \
         ORDER BY b.student,b.page LIMIT 1",
        last.replace("%KEY", "numberid,digitid")
    );
    let marks = format!(
        "SELECT a.student,a.page,b.student,b.page \
         FROM (SELECT *,{} FROM layout_mark) AS a, layout_mark AS b \
         ON a.rank=1 AND a.corner=b.corner AND (abs(a.x-b.x)>?1 OR abs(a.y-b.y)>?1) \
         ORDER BY b.student,b.page LIMIT 1",
        last.replace("%KEY", "corner")
    );
    for sql in [digits, marks] {
        let defect = db
            .query_row(&sql, [TOLERANCE], |row| {
                Ok(Defect::DifferentPositions {
                    first: page(row, 0)?,
                    second: page(row, 2)?,
                })
            })
            .optional()?;
        if defect.is_some() {
            return Ok(defect);
        }
    }
    Ok(None)
}
