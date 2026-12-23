//! Schema upgrades, equivalent to `version_upgrade` in `AMC::DataModule::*`.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use rusqlite::{Connection, Transaction, TransactionBehavior, params};
use serde::Serialize;

use crate::{
    Error, Module, Result,
    database::{open, version},
};

const ZONE_BOX: i64 = 4;

/// Result of the upgrade of one database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Upgraded {
    pub module: Module,
    pub from: u32,
    pub to: u32,
    /// Copy of the database. There was none if it was made from XML files, which
    /// are left as they are.
    pub backup: Option<PathBuf>,
}

pub(crate) fn run(module: Module, path: &Path) -> Result<Upgraded> {
    let mut connection = open(module, path, true)?;
    let backup = back_up(module, path, &connection)?;

    // All steps or none: an error rolls the whole upgrade back.
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(Error::sql(module))?;
    let from = version(module, &transaction)?;
    // AMC may have upgraded the database since the first check.
    if from > module.current_version() {
        return Err(Error::too_new(module, from));
    }
    for step in from..module.current_version() {
        upgrade_step(module, step, &transaction, path)?;
    }
    transaction
        .execute(
            &format!("INSERT OR REPLACE INTO {module}_variables (name,value) VALUES ('version',?)"),
            [module.current_version().to_string()],
        )
        .map_err(Error::sql(module))?;
    transaction.commit().map_err(Error::sql(module))?;

    Ok(Upgraded {
        module,
        from,
        to: module.current_version(),
        backup: Some(backup),
    })
}

pub(crate) fn back_up(module: Module, path: &Path, connection: &Connection) -> Result<PathBuf> {
    let directory = path.with_file_name("amcv2-backup");
    fs::create_dir_all(&directory).map_err(Error::io(&directory))?;
    let version = version(module, connection)?;
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let backup = directory.join(format!("{module}-v{version}-{time}.sqlite"));
    // Unlike a file copy, this is consistent even if AMC is writing.
    connection
        .execute("VACUUM INTO ?", [backup.to_string_lossy()])
        .map_err(Error::sql(module))?;
    Ok(backup)
}

fn upgrade_step(module: Module, from: u32, db: &Transaction, path: &Path) -> Result<()> {
    let sql = match (module, from) {
        (Module::Layout, 1) => "ALTER TABLE layout_box ADD COLUMN flags DEFAULT 0;",
        (Module::Layout, 2) => {
            "CREATE TABLE IF NOT EXISTS layout_association (student INTEGER, id TEXT);"
        }
        (Module::Layout, 3) => {
            "CREATE UNIQUE INDEX IF NOT EXISTS layout_index_box ON layout_box (student,question,answer);
             CREATE INDEX IF NOT EXISTS layout_index_box_studentpage ON layout_box (student,page);
             CREATE INDEX IF NOT EXISTS layout_index_namefield ON layout_namefield (student,page);
             CREATE UNIQUE INDEX IF NOT EXISTS layout_index_digit ON layout_digit (student,page,numberid,digitid);
             CREATE UNIQUE INDEX IF NOT EXISTS layout_index_mark ON layout_mark (student,page,corner);
             CREATE INDEX IF NOT EXISTS layout_index_association ON layout_association (student);"
        }
        (Module::Layout, 4) => {
            "CREATE TEMPORARY TABLE box_tmp AS
               SELECT student,page,question,answer,xmin,xmax,ymin,ymax,flags FROM layout_box;
             DROP TABLE layout_box;
             CREATE TABLE layout_box (student INTEGER, page INTEGER, role INTEGER DEFAULT 1, question INTEGER, answer INTEGER, xmin REAL, xmax REAL, ymin REAL, ymax REAL, flags INTEGER DEFAULT 0, PRIMARY KEY (student,role,question,answer));
             CREATE INDEX layout_index_box_studentpage ON layout_box (student,page,role);
             INSERT INTO layout_box (student,page,question,answer,xmin,xmax,ymin,ymax,flags)
               SELECT student,page,question,answer,xmin,xmax,ymin,ymax,flags FROM box_tmp;
             DROP TABLE box_tmp;"
        }
        (Module::Layout, 5) => "ALTER TABLE layout_box ADD COLUMN char TEXT;",
        (Module::Layout, 6) => {
            "CREATE TABLE IF NOT EXISTS layout_char (question INTEGER, answer INTEGER, char TEXT);
             CREATE UNIQUE INDEX IF NOT EXISTS layout_index_char ON layout_char (question,answer);"
        }
        (Module::Layout, 7) => "ALTER TABLE layout_association ADD COLUMN filename TEXT;",
        (Module::Layout, 8) => {
            // The name field becomes a zone called `__n`, with ZONE_FLAGS_ID.
            "CREATE TABLE IF NOT EXISTS layout_zone (student INTEGER, page INTEGER, zone TEXT, flags INTEGER DEFAULT 0, xmin REAL, xmax REAL, ymin REAL, ymax REAL);
             CREATE INDEX layout_index_zone ON layout_zone (student,page);
             INSERT INTO layout_zone (student,page,zone,flags,xmin,xmax,ymin,ymax)
               SELECT student,page,'__n',1,xmin,xmax,ymin,ymax FROM layout_namefield;
             DROP TABLE layout_namefield;"
        }
        (Module::Layout, 9) => {
            "CREATE TABLE IF NOT EXISTS layout_questionnum (student INTEGER, question INTEGER, number TEXT, PRIMARY KEY (student,question));"
        }
        (Module::Layout, 10) => {
            "CREATE TABLE IF NOT EXISTS layout_correctedpages (student INTEGER, page INTEGER);
             CREATE INDEX layout_index_cp_student ON layout_correctedpages (student);
             CREATE INDEX layout_index_cp_page ON layout_correctedpages (page);"
        }
        (Module::Layout, 11) => {
            "CREATE TABLE IF NOT EXISTS layout_defects (kind TEXT, h1 TEXT, h2 TEXT, class INTEGER, ok INTEGER);"
        }

        (Module::Capture, 1) => return include_zooms(db, path),
        (Module::Capture, 2) => {
            "CREATE UNIQUE INDEX IF NOT EXISTS capture_index_zone ON capture_zone (student,page,copy,type,id_a,id_b);"
        }
        (Module::Capture, 3) => {
            "CREATE INDEX IF NOT EXISTS capture_index_zone_nopage ON capture_zone (student,copy,type,id_a,id_b);"
        }
        (Module::Capture, 4) => {
            "ALTER TABLE capture_page ADD COLUMN overwritten INTEGER DEFAULT 0;"
        }
        (Module::Capture, 5) => {
            // SQLite cannot add a column with a computed default: rebuild the table.
            "ALTER TABLE capture_page RENAME TO capture_page_old;
             CREATE TABLE capture_page (src TEXT, student INTEGER, page INTEGER, copy INTEGER DEFAULT 0, timestamp_auto INTEGER DEFAULT 0, timestamp_manual INTEGER DEFAULT 0, a REAL, b REAL, c REAL, d REAL, e REAL, f REAL, mse REAL, layout_image TEXT, annotated TEXT, timestamp_annotate INTEGER, overwritten INTEGER DEFAULT 0, created_at INTEGER NOT NULL DEFAULT (unixepoch(current_timestamp)), PRIMARY KEY (student,page,copy));
             INSERT INTO capture_page (src,student,page,copy,timestamp_auto,timestamp_manual,a,b,c,d,e,f,mse,layout_image,annotated,timestamp_annotate,overwritten)
               SELECT src,student,page,copy,timestamp_auto,timestamp_manual,a,b,c,d,e,f,mse,layout_image,annotated,timestamp_annotate,overwritten FROM capture_page_old;
             DROP TABLE capture_page_old;
             UPDATE capture_page SET created_at=timestamp_manual WHERE timestamp_manual>0;
             UPDATE capture_page SET created_at=timestamp_auto WHERE timestamp_auto>0 AND timestamp_auto<created_at;"
        }

        (Module::Scoring, 1) => {
            "ALTER TABLE scoring_code ADD COLUMN direct INTEGER NOT NULL DEFAULT 0;"
        }
        (Module::Scoring, 2) => {
            "CREATE TABLE IF NOT EXISTS scoring_external (student INTEGER, copy INTEGER, question INTEGER, score REAL, PRIMARY KEY (student,copy,question));"
        }

        (Module::Association, 1) => {
            "CREATE TABLE IF NOT EXISTS association_anonymize (student INTEGER, copy INTEGER, anonymousid TEXT, PRIMARY KEY (student,copy));
             CREATE INDEX association_index_anonymous ON association_anonymize (anonymousid);"
        }

        (Module::Report, 1) => {
            "ALTER TABLE report_student ADD COLUMN mail_status INTEGER DEFAULT 0;
             ALTER TABLE report_student ADD COLUMN mail_timestamp INTEGER DEFAULT 0;
             ALTER TABLE report_student ADD COLUMN mail_message TEXT;"
        }
        (Module::Report, 2) => {
            // 4 is REPORT_ANONYMIZED_PDF.
            "INSERT OR REPLACE INTO report_directory (type,directory) VALUES (4,'anonymous');"
        }

        // AMC was stopped while it made the database.
        _ => {
            return Err(Error::NoUpgradePath {
                module,
                version: from,
            });
        }
    };
    db.execute_batch(sql).map_err(Error::sql(module))
}

/// Moves the images of the boxes from `cr/zooms` to the database.
fn include_zooms(db: &Transaction, path: &Path) -> Result<()> {
    let sql = Error::sql;
    let module = Module::Capture;
    db.execute_batch("ALTER TABLE capture_zone ADD COLUMN imagedata BLOB;")
        .map_err(sql(module))?;

    let mut statement = db
        .prepare("SELECT zoneid,image FROM capture_zone WHERE type=? AND image<>''")
        .map_err(sql(module))?;
    let images = statement
        .query_map([ZONE_BOX], |row| Ok((row.get(0)?, row.get(1)?)))
        .and_then(Iterator::collect::<rusqlite::Result<Vec<(i64, String)>>>)
        .map_err(sql(module))?;

    // `path` is `<project>/data/capture.sqlite`.
    let data = path.parent().unwrap_or(Path::new(""));
    let zooms = data.join("..").join("cr").join("zooms");
    for (zone, image) in images {
        let file = zooms.join(image);
        if !file.is_file() {
            continue;
        }
        let content = fs::read(&file).map_err(Error::io(&file))?;
        db.execute(
            "UPDATE capture_zone SET image='',imagedata=? WHERE zoneid=?",
            params![content, zone],
        )
        .map_err(sql(module))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_database_upgraded_by_a_newer_amc_is_left_unchanged() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("report.sqlite");
        let database = Connection::open(&path).unwrap();
        database
            .execute_batch(
                "CREATE TABLE report_variables (name TEXT UNIQUE, value TEXT);
                 INSERT INTO report_variables VALUES ('version','99');",
            )
            .unwrap();
        let error = run(Module::Report, &path).unwrap_err();
        assert!(matches!(error, Error::TooNew { found: 99, .. }), "{error}");
        assert_eq!(version(Module::Report, &database).unwrap(), 99);
    }
}
