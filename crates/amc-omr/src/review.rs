//! What was read, page by page, and its correction by hand.

use std::{collections::BTreeMap, path::PathBuf};

use amc_project::{Module, Project};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::{
    Error, Page, Result,
    store::Store,
    verified::{self, Accepted},
};

/// Page of a sheet that was read or filled in by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub struct SheetPage {
    #[serde(flatten)]
    pub page: Page,
    /// Number of the photocopy, or 0.
    pub copy: i64,
}

/// Dark part from which a box is ticked, and above which it is not anymore:
/// it was blackened to cancel it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thresholds {
    pub low: f64,
    pub high: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ReadPages {
    pub pages: Vec<ReadPage>,
    /// Pages to scan, of the sheets that have at least another page.
    pub missing: Vec<SheetPage>,
    /// Scans that were not recognized.
    pub unrecognized: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReadPage {
    #[serde(flatten)]
    pub page: SheetPage,
    pub scan: Option<PathBuf>,
    /// Seconds since 1970.
    pub scanned_at: Option<i64>,
    /// Same, for the correction by hand.
    pub corrected_at: Option<i64>,
    /// Distance between the corner marks of the scan and the expected ones.
    pub error: Option<f64>,
    /// How close to a threshold the closest box is: 10 is on the threshold.
    pub sensitivity: Option<f64>,
    /// How many times another scan of this page replaced the previous one.
    pub overwritten: i64,
    /// Whether somebody accepted what was read, see [`crate::set_verified`].
    pub verified: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PageBoxes {
    /// Image that the positions refer to. Without it, they refer to the page of
    /// the subject.
    pub scan: Option<PathBuf>,
    /// Page of the subject, from 1, and its size.
    pub subject_page: i64,
    pub width: f64,
    pub height: f64,
    pub boxes: Vec<ReadBox>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReadBox {
    pub question: i64,
    pub answer: i64,
    /// Name of the question.
    pub name: Option<String>,
    /// Dark part of the box on the scan.
    pub darkness: Option<f64>,
    /// What was chosen by hand.
    pub by_hand: Option<bool>,
    pub ticked: bool,
    /// Top left, top right, bottom right and bottom left corners.
    pub corners: [(f64, f64); 4],
}

/// Image of the area where the student wrote a name, on a sheet that was read.
pub fn name_image(project: &Project, student: i64, copy: i64) -> Result<Option<PathBuf>> {
    let project = &*project.subject_of(student)?;
    let db = project.current(Module::Capture)?;
    let sql = "SELECT image FROM capture_zone WHERE student=? AND copy=? AND type=2 \
               AND image<>'' ORDER BY page LIMIT 1";
    let image: Option<String> = db
        .query_row(sql, [student, copy], |row| row.get(0))
        .optional()?;
    // The name comes from the project: it must not lead to another folder.
    let file = image.and_then(|image| Some(PathBuf::from(PathBuf::from(image).file_name()?)));
    let file = file.map(|file| project.report_directory().join(file));
    Ok(file.filter(|file| file.is_file()))
}

/// Pages that were read, those that are missing and the scans that were not
/// recognized, for all the subjects of the project.
pub fn read_pages(project: &Project, thresholds: Thresholds) -> Result<ReadPages> {
    let mut all = ReadPages::default();
    for subject in project.captured_subjects()? {
        let read = subject_pages(&subject, thresholds)?;
        all.pages.extend(read.pages);
        all.missing.extend(read.missing);
        all.unrecognized.extend(read.unrecognized);
    }
    Ok(all)
}

fn subject_pages(project: &Project, thresholds: Thresholds) -> Result<ReadPages> {
    if project.module(Module::Capture)?.is_none() {
        return Ok(ReadPages::default());
    }
    let db = project.writable(Module::Capture, &[Module::Layout])?;
    let verified = verified::read(project);
    let resolve = |path: String| project.shortcuts().resolve(&path);
    let nearest = |threshold: &str| {
        format!(
            "(SELECT MIN(ABS(1.0*black/total-{threshold})) FROM capture_zone AS z \
             WHERE z.student=p.student AND z.page=p.page AND z.copy=p.copy \
             AND z.type=4 AND total>0)"
        )
    };
    let pages = db
        .prepare(&format!(
            "SELECT student,page,copy,src,timestamp_auto,timestamp_manual,mse,overwritten,{},{} \
             FROM capture_page AS p WHERE timestamp_auto>0 OR timestamp_manual>0 \
             ORDER BY student,copy,page",
            nearest("?1"),
            nearest("?2")
        ))?
        .query_map([thresholds.low, thresholds.high], |row| {
            let time = |column| -> rusqlite::Result<_> {
                let time: Option<i64> = row.get(column)?;
                Ok(time.filter(|time| *time > 0))
            };
            let scan: Option<String> = row.get(3)?;
            let scanned_at = time(4)?;
            let page = sheet_page(row)?;
            Ok(ReadPage {
                page,
                verified: verified.get(&page)
                    == Some(&Accepted {
                        scanned_at: scanned_at.unwrap_or(0),
                        thresholds,
                    }),
                scan: scan.filter(|scan| !scan.is_empty()).map(resolve),
                scanned_at,
                corrected_at: time(5)?,
                error: scanned_at.and(row.get(6)?),
                overwritten: row.get::<_, Option<i64>>(7)?.unwrap_or(0),
                sensitivity: thresholds.sensitivity(row.get(8)?, row.get(9)?),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let missing = db
        .prepare(
            "SELECT enter.student,enter.page,sheet.copy FROM \
             (SELECT student,page FROM layout.layout_box WHERE role=1 \
              UNION SELECT student,page FROM layout.layout_zone) AS enter \
             JOIN capture_page AS sheet ON enter.student=sheet.student \
             EXCEPT SELECT student,page,copy FROM capture_page ORDER BY 1,3,2",
        )?
        .query_map([], sheet_page)?
        .collect::<rusqlite::Result<_>>()?;
    let unrecognized = db
        .prepare("SELECT filename FROM capture_failed ORDER BY filename")?
        .query_map([], |row| Ok(resolve(row.get(0)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(ReadPages {
        pages,
        missing,
        unrecognized,
    })
}

impl Thresholds {
    /// Same scale as AMC, from the smallest distances to both thresholds.
    fn sensitivity(self, low: Option<f64>, high: Option<f64>) -> Option<f64> {
        let scale = |distance: Option<f64>, threshold: f64| {
            distance
                .filter(|_| threshold > 0.0)
                .map(|distance| 10.0 * (threshold - distance) / threshold)
        };
        let low = scale(low, self.low);
        let high = scale(high, 1.0 - self.high);
        [low, high].into_iter().flatten().reduce(f64::max)
    }

    fn is_ticked(self, darkness: f64) -> bool {
        self.low <= darkness && darkness <= self.high
    }
}

/// Boxes of a page, whether it was scanned or not.
pub fn page_boxes(project: &Project, page: SheetPage, thresholds: Thresholds) -> Result<PageBoxes> {
    let project = &*project.subject_of(page.page.student)?;
    let layout = project.current(Module::Layout)?;
    let key = [page.page.student, page.page.page];
    let (subject_page, width, height) = layout
        .query_row(
            "SELECT subjectpage,width,height FROM layout_page WHERE student=? AND page=?",
            key,
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?
        .ok_or(Error::NotInSubject(page.page))?;
    let mut boxes = layout
        .prepare(
            "SELECT b.question,answer,name,xmin,xmax,ymin,ymax FROM layout_box AS b \
             LEFT JOIN layout_question AS q ON q.question=b.question \
             WHERE student=? AND page=? AND role=1 ORDER BY ymin,xmin",
        )?
        .query_map(key, |row| {
            let (left, right, top, bottom) = (row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?);
            Ok(ReadBox {
                question: row.get(0)?,
                answer: row.get(1)?,
                name: row.get(2)?,
                darkness: None,
                by_hand: None,
                ticked: false,
                corners: [(left, top), (right, top), (right, bottom), (left, bottom)],
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut scan = None;
    if project.module(Module::Capture)?.is_some() {
        let db = project.current(Module::Capture)?;
        let zones = zones(&db, page)?;
        for tick in &mut boxes {
            let Some(zone) = zones.get(&(tick.question, tick.answer)) else {
                continue;
            };
            tick.darkness = zone.darkness;
            tick.by_hand = zone.by_hand;
            tick.ticked = zone.is_ticked(thresholds);
        }
        scan = source(project, &db, page)?;
        if scan.is_some() {
            // Boxes that are not on the scan are not to be read.
            boxes.retain_mut(|tick| {
                let zone = zones.get(&(tick.question, tick.answer));
                let corners = zone.and_then(|zone| zone.corners);
                tick.corners = corners.unwrap_or(tick.corners);
                corners.is_some()
            });
        }
    }
    Ok(PageBoxes {
        scan,
        subject_page,
        width,
        height,
        boxes,
    })
}

/// Chooses by hand which boxes of a page are ticked, all others being empty.
/// The page may not have been scanned. The marks must then be computed again.
pub fn set_ticked(project: &Project, page: SheetPage, ticked: &[(i64, i64)]) -> Result<()> {
    correct(project, page, ticked, None, |_, id| ticked.contains(&id))
}

/// Chooses by hand whether a box is ticked. The others stay as they are now in
/// the project, even if they were shown before a change. If all the boxes are
/// then as they were read on the scan, the page is not corrected anymore.
pub fn set_box(
    project: &Project,
    page: SheetPage,
    chosen: (i64, i64),
    ticked: bool,
    thresholds: Thresholds,
) -> Result<()> {
    let state = |zones: &BTreeMap<_, Zone>, id| match zones.get(&id) {
        _ if id == chosen => ticked,
        Some(zone) => zone.is_ticked(thresholds),
        None => false,
    };
    correct(project, page, &[chosen], Some(thresholds), state)
}

/// Stores the state of all the boxes of a page. `ticked` receives what the
/// project contains, which cannot change in the meantime. With the thresholds,
/// nothing stays by hand if it is the same as what was read.
fn correct(
    project: &Project,
    page: SheetPage,
    named: &[(i64, i64)],
    reading: Option<Thresholds>,
    ticked: impl Fn(&BTreeMap<(i64, i64), Zone>, (i64, i64)) -> bool,
) -> Result<()> {
    let project = &*project.subject_of(page.page.student)?;
    let all = Thresholds {
        low: 0.0,
        high: 1.0,
    };
    let boxes = page_boxes(project, page, all)?.boxes;
    let boxes: Vec<_> = boxes.iter().map(|b| (b.question, b.answer)).collect();
    if let Some((question, answer)) = named.iter().find(|id| !boxes.contains(id)) {
        return Err(Error::UnknownBox {
            question: *question,
            answer: *answer,
        });
    }
    let mut store = Store::open(project)?;
    if page.copy == 0 && store.has_photocopy(page.page.student)? {
        return Err(Error::Photocopied(page.page.student));
    }
    store.write(|writer| {
        let zones = zones(writer.database(), page)?;
        let read = |id| Some(reading?.is_ticked(zones.get(id)?.darkness?));
        if boxes.iter().all(|id| read(id) == Some(ticked(&zones, *id))) {
            if writer.uncorrected(page.page, page.copy)? {
                writer.changed()?;
            }
            return Ok(());
        }
        writer.corrected(page.page, page.copy)?;
        for id in boxes {
            writer.tick(page.page, page.copy, id, ticked(&zones, id))?;
        }
        writer.changed()
    })
}

/// Goes back to what was read on the scan. A page that was not scanned is
/// removed.
pub fn undo_ticked(project: &Project, page: SheetPage) -> Result<()> {
    let project = &*project.subject_of(page.page.student)?;
    if project.module(Module::Capture)?.is_none() {
        return Ok(());
    }
    Store::open(project)?.write(|writer| {
        if writer.uncorrected(page.page, page.copy)? {
            writer.changed()?;
        }
        Ok(())
    })
}

struct Zone {
    darkness: Option<f64>,
    by_hand: Option<bool>,
    corners: Option<[(f64, f64); 4]>,
}

impl Zone {
    fn is_ticked(&self, thresholds: Thresholds) -> bool {
        let read = || self.darkness.is_some_and(|dark| thresholds.is_ticked(dark));
        self.by_hand.unwrap_or_else(read)
    }
}

fn zones(db: &Connection, page: SheetPage) -> Result<BTreeMap<(i64, i64), Zone>> {
    let mut corners = db.prepare(
        "SELECT x,y FROM capture_position WHERE zoneid=? AND type=1 \
         AND corner BETWEEN 1 AND 4 ORDER BY corner",
    )?;
    let mut statement = db.prepare(
        "SELECT zoneid,id_a,id_b,total,black,manual FROM capture_zone \
         WHERE student=? AND page=? AND copy=? AND type=4",
    )?;
    let key = [page.page.student, page.page.page, page.copy];
    let mut rows = statement.query(key)?;
    let mut zones = BTreeMap::new();
    while let Some(row) = rows.next()? {
        let corners = corners
            .query_map([row.get::<_, i64>(0)?], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let total: Option<f64> = row.get(3)?;
        let black: Option<f64> = row.get(4)?;
        let by_hand: Option<f64> = row.get(5)?;
        let zone = Zone {
            darkness: total
                .filter(|total| *total > 0.0)
                .and_then(|total| Some(black? / total)),
            by_hand: by_hand
                .filter(|value| *value >= 0.0)
                .map(|value| value > 0.0),
            corners: corners.try_into().ok(),
        };
        zones.insert((row.get(1)?, row.get(2)?), zone);
    }
    Ok(zones)
}

/// Scan of a page, if the file is still there.
fn source(project: &Project, db: &Connection, page: SheetPage) -> Result<Option<PathBuf>> {
    let scan: Option<String> = db
        .query_row(
            "SELECT src FROM capture_page WHERE student=? AND page=? AND copy=?",
            params![page.page.student, page.page.page, page.copy],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
    let scan = scan.filter(|scan| !scan.is_empty());
    let scan = scan.map(|scan| project.shortcuts().resolve(&scan));
    Ok(scan.filter(|scan| scan.is_file()))
}

fn sheet_page(row: &rusqlite::Row) -> rusqlite::Result<SheetPage> {
    Ok(SheetPage {
        page: Page {
            student: row.get(0)?,
            page: row.get(1)?,
        },
        copy: row.get(2)?,
    })
}
