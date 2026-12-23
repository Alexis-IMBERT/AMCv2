use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use amc_project::{Module, Project};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use crate::{
    Error, Page, Result, Settings, geometry::Corners, measure::Darkness, read::PageReading,
};

/// Zones of a page, as numbered by AMC.
#[derive(Clone, Copy)]
enum Zone {
    Frame = 1,
    Name = 2,
    Digit = 3,
    Box = 4,
}

/// What the corners of a zone are.
#[derive(Clone, Copy)]
enum Position {
    Box = 1,
    Measure = 2,
}

/// Database and images of the captured pages.
pub(crate) struct Store<'a> {
    project: &'a Project,
    db: Connection,
    images: PathBuf,
}

impl<'a> Store<'a> {
    pub fn open(project: &'a Project) -> Result<Self> {
        project.create(Module::Capture)?;
        let images = project.report_directory();
        fs::create_dir_all(&images).map_err(write_error(&images))?;
        Ok(Self {
            db: project.writable(Module::Capture, &[])?,
            project,
            images,
        })
    }

    /// Whether sheets were photocopied. If the settings do not tell, it is the
    /// same as for the previous scans.
    pub fn is_photocopied(&self, settings: &Settings) -> Result<bool> {
        if let Some(photocopied) = settings.photocopied {
            return Ok(photocopied);
        }
        let previous: Option<bool> = self.db.query_row(
            "SELECT MAX(copy)>0 FROM capture_page WHERE timestamp_auto>0 OR timestamp_manual>0",
            [],
            |row| row.get(0),
        )?;
        previous.ok_or(Error::PhotocopyUnknown)
    }

    /// Whether the project refers to a scan, recognized or not.
    pub fn uses(&self, scan: &Path) -> Result<bool> {
        Ok(self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM capture_page WHERE src=?1) \
             OR EXISTS(SELECT 1 FROM capture_failed WHERE filename=?1)",
            [self.project.shortcuts().shorten(scan)],
            |row| row.get(0),
        )?)
    }

    /// Whether photocopies of a sheet were read.
    pub fn has_photocopy(&self, student: i64) -> Result<bool> {
        Ok(self.last_copy(student)?.is_some_and(|copy| copy > 0))
    }

    pub fn last_copy(&self, student: i64) -> Result<Option<i64>> {
        Ok(self.db.query_row(
            "SELECT MAX(copy) FROM capture_page WHERE student=?",
            [student],
            |row| row.get(0),
        )?)
    }

    pub fn highest_copy(&self) -> Result<i64> {
        let sql = "SELECT IFNULL(MAX(copy),0) FROM capture_page";
        Ok(self.db.query_row(sql, [], |row| row.get(0))?)
    }

    pub fn write<T>(&mut self, action: impl FnOnce(&Writer) -> Result<T>) -> Result<T> {
        let transaction = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let writer = Writer {
            db: &transaction,
            project: self.project,
            images: &self.images,
            now: i64::try_from(now).unwrap_or(i64::MAX),
        };
        let result = action(&writer)?;
        transaction.commit()?;
        Ok(result)
    }
}

pub(crate) struct Writer<'a> {
    db: &'a Transaction<'a>,
    project: &'a Project,
    images: &'a Path,
    now: i64,
}

impl Writer<'_> {
    /// Database being changed.
    pub fn database(&self) -> &Connection {
        self.db
    }

    /// Registers a scan that could not be read.
    pub fn failed(&self, scan: &Path) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO capture_failed (filename,timestamp) VALUES (?,?)",
            params![self.project.shortcuts().shorten(scan), self.now],
        )?;
        Ok(())
    }

    /// First free copy number of a page, from `first` if it is given.
    pub fn free_copy(&self, page: Page, first: Option<i64>) -> Result<i64> {
        let Page { student, page } = page;
        let Some(mut copy) = first else {
            let last: Option<i64> = self.db.query_row(
                "SELECT MAX(copy) FROM capture_page WHERE student=? AND page=?",
                [student, page],
                |row| row.get(0),
            )?;
            return Ok(last.unwrap_or(0) + 1);
        };
        let mut used = self.db.prepare_cached(
            "SELECT copy FROM capture_page WHERE student=? AND page=? AND copy>=? ORDER BY copy",
        )?;
        for value in used.query_map([student, page, copy], |row| row.get::<_, i64>(0))? {
            if value? != copy {
                break;
            }
            copy += 1;
        }
        Ok(copy)
    }

    /// Stores what was read on a scan. Returns whether it replaces a previous
    /// scan of the same page. Boxes ticked by hand are kept.
    pub fn page(&self, scan: &Path, copy: i64, reading: &PageReading) -> Result<bool> {
        let located = &reading.located;
        let Page { student, page } = located.page;
        let suffix = if copy > 0 {
            format!("-{copy}")
        } else {
            String::new()
        };
        // A page that has another number now can still use this image.
        let report = self.free_name(
            &format!("page-{student}-{page}{suffix}"),
            "SELECT EXISTS(SELECT 1 FROM capture_page WHERE layout_image=?1 \
             AND NOT (student=?2 AND page=?3 AND copy=?4))",
            [student, page, copy],
        )?;
        if let Some(image) = &reading.report {
            self.image(&report, image)?;
        }

        let source = self.project.shortcuts().shorten(scan);
        self.db.execute(
            "DELETE FROM capture_failed WHERE filename=?",
            [source.as_str()],
        )?;
        let replaced = self
            .db
            .query_row(
                "SELECT 1 FROM capture_page WHERE student=? AND page=? AND copy=?",
                [student, page, copy],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if !replaced {
            self.db.execute(
                "INSERT INTO capture_page (student,page,copy) VALUES (?,?,?)",
                [student, page, copy],
            )?;
        }
        let t = &located.placement.to_scan;
        self.db.execute(
            "UPDATE capture_page SET src=?,timestamp_auto=?,a=?,b=?,c=?,d=?,e=?,f=?,mse=?,\
             layout_image=?,overwritten=overwritten+? WHERE student=? AND page=? AND copy=?",
            params![
                source,
                self.now,
                t.a,
                t.b,
                t.c,
                t.d,
                t.e,
                t.f,
                located.error,
                report,
                // Photocopies always get a new number.
                replaced && copy == 0,
                student,
                page,
                copy
            ],
        )?;

        let zone = |zone, a, b| self.zone(located.page, copy, zone, a, b);
        self.corners(zone(Zone::Frame, 0, 0)?, Position::Box, &located.marks)?;
        for digit in &reading.digits {
            let id = zone(Zone::Digit, digit.number, digit.digit)?;
            self.darkness(id, digit.darkness, None)?;
            self.corners(id, Position::Box, &digit.corners)?;
        }
        for answer in &reading.boxes {
            let id = zone(Zone::Box, answer.question, answer.answer)?;
            self.corners(id, Position::Box, &answer.corners)?;
            match &answer.measure {
                Some(measure) => {
                    self.darkness(id, measure.darkness, measure.zoom.as_deref())?;
                    self.corners(id, Position::Measure, &measure.corners)?;
                }
                // Never ticked.
                None => self.darkness(id, Darkness { total: 1, black: 0 }, None)?,
            }
        }
        if let Some(name) = &reading.name_field {
            let file = self.free_name(
                &format!("name-{student}{suffix}"),
                "SELECT EXISTS(SELECT 1 FROM capture_zone WHERE type=2 AND image=?1 \
                 AND NOT (student=?2 AND page=?3 AND copy=?4))",
                [student, page, copy],
            )?;
            let id = zone(Zone::Name, 0, 0)?;
            self.corners(id, Position::Box, &name.corners)?;
            if let Some(image) = &name.image {
                self.image(&file, image)?;
            }
            self.db.execute(
                "UPDATE capture_zone SET total=-1,black=-1,image=?,imagedata=NULL WHERE zoneid=?",
                params![name.image.as_ref().map(|_| file), id],
            )?;
        }
        Ok(replaced)
    }

    /// Registers a page read from a form. Returns whether it replaces a previous
    /// one.
    pub fn form_page(&self, page: Page, copy: i64) -> Result<bool> {
        let key = params![page.student, page.page, copy, self.now];
        let replaced = self.db.execute(
            "UPDATE capture_page SET src=NULL,timestamp_auto=?4,\
             a=NULL,b=NULL,c=NULL,d=NULL,e=NULL,f=NULL,mse=0,overwritten=overwritten+1 \
             WHERE student=?1 AND page=?2 AND copy=?3",
            key,
        )? > 0;
        if !replaced {
            self.db.execute(
                "INSERT INTO capture_page (student,page,copy,timestamp_auto,mse) \
                 VALUES (?,?,?,?,0)",
                key,
            )?;
        }
        Ok(replaced)
    }

    pub fn form_box(&self, page: Page, copy: i64, id: (i64, i64), ticked: bool) -> Result<()> {
        let zone = self.zone(page, copy, Zone::Box, id.0, id.1)?;
        let black = if ticked { 100 } else { 0 };
        self.darkness(zone, Darkness { total: 100, black }, None)
    }

    pub fn form_name(&self, page: Page, copy: i64, name: &str) -> Result<()> {
        let zone = self.zone(page, copy, Zone::Name, 0, 0)?;
        self.db.execute(
            "UPDATE capture_zone SET total=-1,black=-1,image=?,imagedata=NULL WHERE zoneid=?",
            params![format!("text:{name}"), zone],
        )?;
        Ok(())
    }

    /// Registers a page whose boxes are ticked by hand.
    pub fn corrected(&self, page: Page, copy: i64) -> Result<()> {
        self.db.execute(
            "INSERT INTO capture_page (student,page,copy,timestamp_manual) VALUES (?1,?2,?3,?4) \
             ON CONFLICT (student,page,copy) \
             DO UPDATE SET timestamp_manual=?4,timestamp_annotate=0",
            params![page.student, page.page, copy, self.now],
        )?;
        Ok(())
    }

    pub fn tick(&self, page: Page, copy: i64, id: (i64, i64), ticked: bool) -> Result<()> {
        let zone = self.zone(page, copy, Zone::Box, id.0, id.1)?;
        self.db
            .prepare_cached("UPDATE capture_zone SET manual=? WHERE zoneid=?")?
            .execute(params![i64::from(ticked), zone])?;
        Ok(())
    }

    /// Forgets what was ticked by hand, and the page if nothing else is known.
    /// Returns whether something changed.
    pub fn uncorrected(&self, page: Page, copy: i64) -> Result<bool> {
        const PAGE: &str = "WHERE student=? AND page=? AND copy=?";
        let key = params![page.student, page.page, copy];
        // As in AMC, -1 means that there is no correction anymore.
        let corrected = self.db.execute(
            &format!(
                "UPDATE capture_page SET timestamp_manual=-1,timestamp_annotate=0 \
                 {PAGE} AND timestamp_manual>0"
            ),
            key,
        )? > 0;
        if !corrected {
            return Ok(false);
        }
        let sql = format!("UPDATE capture_zone SET manual=-1 {PAGE}");
        self.db.execute(&sql, key)?;
        let scanned: bool = self.db.query_row(
            &format!("SELECT EXISTS(SELECT 1 FROM capture_zone {PAGE} AND type=4 AND total>0)"),
            key,
            |row| row.get(0),
        )?;
        if !scanned {
            let positions = format!(
                "DELETE FROM capture_position WHERE zoneid IN \
                 (SELECT zoneid FROM capture_zone {PAGE})"
            );
            self.db.execute(&positions, key)?;
            for table in ["capture_zone", "capture_page"] {
                self.db
                    .execute(&format!("DELETE FROM {table} {PAGE}"), key)?;
            }
        }
        Ok(true)
    }

    /// Tells AMC that the annotated sheets are out of date.
    pub fn changed(&self) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO capture_variables (name,value) \
             VALUES ('annotate_source_change',?)",
            [self.now.to_string()],
        )?;
        Ok(())
    }

    /// Name of an image that no other page uses.
    fn free_name(&self, stem: &str, is_used: &str, page: [i64; 3]) -> Result<String> {
        let mut statement = self.db.prepare_cached(is_used)?;
        let mut name = format!("{stem}.jpg");
        for number in 2.. {
            let [student, page, copy] = page;
            let key = params![name, student, page, copy];
            if !statement.query_row(key, |row| row.get(0))? {
                break;
            }
            name = format!("{stem}_{number}.jpg");
        }
        Ok(name)
    }

    fn image(&self, name: &str, content: &[u8]) -> Result<()> {
        let path = self.images.join(name);
        fs::write(&path, content).map_err(write_error(&path))
    }

    /// Identifier of a zone, which is created if needed.
    fn zone(&self, page: Page, copy: i64, zone: Zone, a: i64, b: i64) -> Result<i64> {
        let key = params![page.student, page.page, copy, zone as i64, a, b];
        let id = self
            .db
            .prepare_cached(
                "SELECT zoneid FROM capture_zone \
                 WHERE student=? AND page=? AND copy=? AND type=? AND id_a=? AND id_b=?",
            )?
            .query_row(key, |row| row.get(0))
            .optional()?;
        if let Some(id) = id {
            return Ok(id);
        }
        Ok(self
            .db
            .prepare_cached(
                "INSERT INTO capture_zone (student,page,copy,type,id_a,id_b) VALUES (?,?,?,?,?,?)",
            )?
            .insert(key)?)
    }

    fn darkness(&self, zone: i64, darkness: Darkness, zoom: Option<&[u8]>) -> Result<()> {
        self.db
            .prepare_cached(
                "UPDATE capture_zone SET total=?,black=?,image=NULL,imagedata=? WHERE zoneid=?",
            )?
            .execute(params![darkness.total, darkness.black, zoom, zone])?;
        Ok(())
    }

    fn corners(&self, zone: i64, position: Position, corners: &Corners) -> Result<()> {
        let mut statement = self.db.prepare_cached(
            "INSERT OR REPLACE INTO capture_position (zoneid,corner,x,y,type) VALUES (?,?,?,?,?)",
        )?;
        for (corner, point) in (1..).zip(corners) {
            statement.execute(params![zone, corner, point.x, point.y, position as i64])?;
        }
        Ok(())
    }
}

fn write_error(path: &Path) -> impl FnOnce(std::io::Error) -> Error {
    move |source| Error::Write {
        path: path.to_owned(),
        source: source.into(),
    }
}
