//! Files of the annotated sheets that AMC knows.

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use amc_project::{Module, Project};
use rusqlite::{Connection, OptionalExtension, params};

use super::{
    Sheet, State,
    fingerprints::{self, Fingerprints},
    versions::Versions,
};
use crate::{Result, topics::Version};

/// Types of the annotated and of the anonymous sheets among the reports.
pub const ANNOTATED: i64 = 1;
pub const ANONYMOUS: i64 = 4;

pub struct Files<'a> {
    project: &'a Project,
    directory: &'a Path,
    /// [`ANNOTATED`] or [`ANONYMOUS`].
    kind: i64,
    db: Connection,
    /// Name and time of the file of each sheet.
    registered: HashMap<(i64, i64), (String, i64)>,
    /// When what is on all the sheets last changed.
    changed: i64,
    /// The same for each sheet.
    own_changes: HashMap<(i64, i64), i64>,
    /// Only the annotated sheets have topics.
    topics: Option<Versions>,
    /// Only a teacher writes in the anonymous sheets.
    fingerprints: Option<Fingerprints>,
}

impl<'a> Files<'a> {
    /// The sheets are annotated with this version of the topics.
    pub fn annotated(project: &'a Project, directory: &'a Path, topics: Version) -> Result<Self> {
        Ok(Self {
            changed: source_change(project)?,
            topics: Some(Versions::read(project, topics)?),
            ..Self::open(project, directory, ANNOTATED)?
        })
    }

    /// The marks and the students are not on these sheets. A teacher can write
    /// in these files: they only change if a page was read again, or if the
    /// subject was prepared again.
    pub fn anonymous(project: &'a Project, directory: &'a Path) -> Result<Self> {
        let capture = project.current(Module::Capture)?;
        let mut statement = capture.prepare(
            "SELECT student,copy,CAST(MAX(MAX(ifnull(timestamp_auto,0),\
             ifnull(timestamp_manual,0))) AS INTEGER) FROM capture_page GROUP BY student,copy",
        )?;
        let times = statement.query_map([], |row| Ok(((row.get(0)?, row.get(1)?), row.get(2)?)))?;
        Ok(Self {
            changed: seconds(&project.database_path(Module::Layout)),
            own_changes: times.collect::<rusqlite::Result<_>>()?,
            fingerprints: Some(fingerprints::read(project)),
            ..Self::open(project, directory, ANONYMOUS)?
        })
    }

    fn open(project: &'a Project, directory: &'a Path, kind: i64) -> Result<Self> {
        project.create(Module::Report)?;
        let db = project.writable(Module::Report, &[])?;
        let registered = db
            .prepare("SELECT student,copy,file,timestamp FROM report_student WHERE type=?")?
            .query_map([kind], |row| {
                let sheet = (row.get(0)?, row.get(1)?);
                let time: Option<i64> = row.get(3)?;
                Ok((sheet, (row.get(2)?, time.unwrap_or(0))))
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Self {
            project,
            directory,
            kind,
            db,
            registered,
            changed: 0,
            own_changes: HashMap::new(),
            topics: None,
            fingerprints: None,
        })
    }

    /// Gives a different name to each sheet. If several sheets want the same
    /// one, each keeps the number that it already has: somebody may know it.
    /// The others get numbers in their own order. The names of the other sheets are
    /// already used. With `keep`, so are the names of all the files that are
    /// there, except for their own sheet: nothing else says whose they are.
    pub fn choose(&self, wanted: Vec<((i64, i64), String)>, keep: bool) -> Vec<String> {
        let sheets: HashSet<_> = wanted.iter().map(|(sheet, _)| *sheet).collect();
        // Some systems do not distinguish the case.
        let others = self.registered.iter();
        let others = others.filter(|(sheet, _)| !sheets.contains(sheet));
        let mut used: HashSet<_> = others.map(|(_, (name, _))| name.to_lowercase()).collect();
        let mut counts: HashMap<_, usize> = HashMap::new();
        for (_, name) in &wanted {
            *counts.entry(name.to_lowercase()).or_default() += 1;
        }
        let mut names: Vec<_> = wanted
            .iter()
            .map(|(sheet, name)| {
                let (former, _) = self.registered.get(sheet)?;
                let is_shared = counts[&name.to_lowercase()] > 1
                    || self.registered.iter().any(|(other, (file, _))| {
                        !sheets.contains(other) && is_numbered(file, name)
                    });
                let is_kept =
                    is_shared && is_numbered(former, name) && used.insert(former.to_lowercase());
                is_kept.then(|| former.clone())
            })
            .collect();
        let mut free = |sheet: (i64, i64), name: &str| {
            let stem = name.strip_suffix(".pdf").unwrap_or(name);
            let numbered = (1..).map(|i| format!("{stem}_{i:04}.pdf"));
            let mut names = std::iter::once(name.to_owned()).chain(numbered);
            names.find(|name| {
                let kept = keep && !self.has(sheet, name) && self.directory.join(name).exists();
                !kept && used.insert(name.to_lowercase())
            })
        };
        let mut others: Vec<_> = (0..wanted.len()).filter(|i| names[*i].is_none()).collect();
        others.sort_by_key(|i| wanted[*i].0);
        for index in others {
            let (sheet, name) = &wanted[index];
            names[index] = free(*sheet, name);
        }
        names.into_iter().flatten().collect()
    }

    /// Whether this is the name of the file of a sheet.
    fn has(&self, sheet: (i64, i64), name: &str) -> bool {
        let registered = self.registered.get(&sheet);
        registered.is_some_and(|(file, _)| file == name)
    }

    /// Whether the file of a sheet has this name, and is there.
    pub fn is_there(&self, sheet: (i64, i64), name: &str) -> bool {
        self.has(sheet, name) && self.directory.join(name).is_file()
    }

    /// Whether a file is there and may have been changed by somebody since it
    /// was written.
    pub fn is_modified(&self, sheet: (i64, i64), name: &str) -> bool {
        let path = self.directory.join(name);
        if !path.is_file() {
            return false;
        }
        let known = self.fingerprints.as_ref().and_then(|all| all.get(name));
        match (known, self.registered.get(&sheet)) {
            (Some(known), _) => fingerprints::of_file(&path).as_ref() != Some(known),
            // AMC registers its files after it wrote them.
            (None, Some((file, time))) if file == name => seconds(&path) > *time,
            _ => true,
        }
    }

    /// Whether the file of a sheet has this name and is up to date.
    pub fn is_recent(&self, sheet: (i64, i64), name: &str, list: Option<&Path>) -> bool {
        let own = self.own_changes.get(&sheet).copied().unwrap_or(0);
        let changed = self.changed.max(own).max(list.map_or(0, seconds));
        let registered = self.registered.get(&sheet);
        let topics = self.topics.as_ref();
        let recent =
            |time| time > changed && !topics.is_some_and(|topics| topics.changed(sheet, time));
        self.is_there(sheet, name) && registered.is_some_and(|(_, time)| recent(*time))
    }

    /// Forgets the files that will be replaced by those of other sheets. This
    /// is done before anything is written: whatever happens next, no sheet is
    /// registered with the file of another one.
    pub fn release(&mut self, sheets: &[Sheet]) -> Result<()> {
        let mut owners = HashMap::new();
        for sheet in sheets {
            owners.insert(sheet.name().to_lowercase(), (sheet.student, sheet.copy));
        }
        let db = self.db.transaction()?;
        for (sheet, (name, _)) in &self.registered {
            let owner = owners.get(&name.to_lowercase());
            if owner.is_some_and(|owner| owner != sheet) {
                db.execute(
                    "DELETE FROM report_student WHERE type=? AND student=? AND copy=?",
                    params![self.kind, sheet.0, sheet.1],
                )?;
            }
        }
        Ok(db.commit()?)
    }

    /// Registers the files that were written. Returns the former ones that are
    /// not used anymore.
    pub fn store(mut self, sheets: &[Sheet]) -> Result<Vec<PathBuf>> {
        let mut time = now();
        // The times are in seconds: files written in the second of the last
        // change would seem to be older.
        while time == self.changed && sheets.iter().any(|s| s.state == State::Written) {
            std::thread::sleep(Duration::from_millis(50));
            time = now();
        }
        let written = sheets.iter().filter(|sheet| sheet.state == State::Written);
        // If the files are not registered after that, this time is not theirs.
        let keys: Vec<_> = written.clone().map(|s| (s.student, s.copy)).collect();
        let others = self.registered.iter();
        let others = others.map(|(sheet, (_, time))| (*sheet, *time));
        if let Some(topics) = &self.topics {
            topics.store(self.project, &keys, time, others)?;
        }
        // Before they are registered: otherwise, after an error, these files
        // would seem to be changed by somebody.
        if self.fingerprints.is_some() {
            let files: Vec<_> = written.clone().map(|sheet| sheet.file.as_path()).collect();
            fingerprints::store(self.project, &files)?;
        }
        let db = self.db.transaction()?;
        let mut former = HashSet::new();
        for sheet in written {
            let (name, key) = (sheet.name(), (sheet.student, sheet.copy));
            // This also forgets that the former file was sent by email.
            db.execute(
                "INSERT OR REPLACE INTO report_student \
                 (type,student,copy,file,timestamp,mail_status,mail_message,mail_timestamp) \
                 VALUES (?,?,?,?,?,0,'',0)",
                params![self.kind, key.0, key.1, name, time],
            )?;
            if let Some((file, _)) = self.registered.insert(key, (name, time)) {
                former.insert(file);
            }
        }
        db.commit()?;
        for (name, _) in self.registered.values() {
            former.remove(name);
        }
        let former = former.into_iter().map(|name| self.directory.join(name));
        let mut former: Vec<_> = former.filter(|path| path.is_file()).collect();
        former.sort();
        Ok(former)
    }
}

/// Whether `name` is `wanted`, maybe with a number that makes it different.
fn is_numbered(name: &str, wanted: &str) -> bool {
    let stem = wanted.strip_suffix(".pdf").unwrap_or(wanted);
    let rest = name.strip_prefix(stem);
    let number = rest.and_then(|rest| rest.strip_suffix(".pdf")?.strip_prefix('_'));
    let is_number = |text: &str| text.len() >= 4 && text.bytes().all(|byte| byte.is_ascii_digit());
    name == wanted || number.is_some_and(is_number)
}

fn now() -> i64 {
    let time = SystemTime::now().duration_since(UNIX_EPOCH);
    time.map_or(0, |time| time.as_secs() as i64)
}

/// Number of annotated sheets that are in the folders of the project.
pub fn existing(project: &Project) -> Result<usize> {
    let mut names = HashSet::new();
    for subject in project.captured_subjects()? {
        if subject.module(Module::Report)?.is_none() {
            continue;
        }
        let directory = directory(&subject);
        let db = subject.current(Module::Report)?;
        let mut statement = db.prepare("SELECT file FROM report_student WHERE type=?")?;
        let files = statement.query_map([ANNOTATED], |row| row.get::<_, String>(0))?;
        for file in files {
            names.insert(directory.join(file?));
        }
    }
    Ok(names.iter().filter(|path| path.is_file()).count())
}

/// Where the annotated sheets are.
pub fn directory(project: &Project) -> PathBuf {
    project.report_directory().join("corrections").join("pdf")
}

/// When the marks, the associations, the subject or the options last changed.
/// See [`Versions`] for the topics.
///
/// AMC does not store the time of the associations made by hand. That of the
/// file can only be too recent, and the sheets are then annotated again.
pub fn source_change(project: &Project) -> Result<i64> {
    let changed = project
        .current(Module::Capture)?
        .query_row(
            "SELECT CAST(value AS INTEGER) FROM capture_variables \
             WHERE name='annotate_source_change'",
            [],
            |row| row.get::<_, Option<i64>>(0),
        )
        .optional()?;
    let associations = seconds(&project.database_path(Module::Association));
    let options = seconds(&project.options_path());
    Ok(changed
        .flatten()
        .unwrap_or(0)
        .max(associations)
        .max(options))
}

/// When a file was modified.
pub fn seconds(path: &Path) -> i64 {
    let time = std::fs::metadata(path).and_then(|metadata| metadata.modified());
    let time = time
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    time.map_or(0, |time| time.as_secs() as i64)
}
