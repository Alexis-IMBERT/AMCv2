use std::{
    collections::HashMap,
    time::{SystemTime, UNIX_EPOCH},
};

use amc_project::{Module, Project};
use rusqlite::{
    Connection, OptionalExtension, TransactionBehavior, params,
    types::{FromSql, FromSqlResult, ValueRef},
};
use serde::Serialize;

use crate::{Code, Error, Result, Settings, Students, students::same_number};

/// Manual association of a sheet whose student is not in the list.
const UNKNOWN: &str = "NONE";

/// Result of [`associate`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    /// Sheets associated automatically.
    pub associated: usize,
    /// Codes that could not be used.
    pub problems: Vec<Problem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum Problem {
    /// The list has no student with this code.
    NotInList {
        student: i64,
        copy: i64,
        code: String,
    },
    /// Several students of the list have this code. As in AMC, the sheet is
    /// associated with the identifier of one of them.
    SeveralStudents {
        student: i64,
        copy: i64,
        code: String,
        students: usize,
    },
    /// The same code was read on several sheets.
    SeveralSheets { code: String, sheets: i64 },
}

/// The student who filled a sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Association {
    pub student: i64,
    pub copy: i64,
    pub automatic: Option<String>,
    /// Replaces the automatic association. `NONE` if the student is unknown.
    pub manual: Option<String>,
    /// Name of the student, if the list has one with this identifier.
    pub name: Option<String>,
    /// Whether other sheets are associated with the same student.
    pub shared: bool,
}

/// Choice made by hand for a sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Student with this identifier.
    Student(String),
    /// The student is not in the list.
    Unknown,
    /// No choice: the automatic association is used.
    Automatic,
}

/// Associates the sheets of all the subjects with the students, from the codes
/// that were read.
///
/// The marks must be computed before: this is when the codes are read.
pub fn associate(project: &Project, settings: &Settings) -> Result<Report> {
    let students = Students::read(settings)?;
    if students.students.is_empty() {
        return Err(Error::EmptyList);
    }
    let key = students.key(settings)?;
    let code = settings.code.as_ref().ok_or(Error::NoCode)?;
    // As in AMC, zeros at the start do not count: spreadsheets remove them.
    let mut identifiers: HashMap<&str, Vec<&str>> = HashMap::new();
    for identifier in students.students.iter().filter_map(|s| s.value(key)) {
        if !identifier.is_empty() {
            let same = identifiers.entry(short(identifier));
            same.or_default().push(identifier);
        }
    }

    let mut databases = Vec::new();
    // On how many sheets each code was read. Unlike AMC, `5` and `05` are the
    // same one: they would give two sheets to the same student.
    let mut counts: HashMap<String, i64> = HashMap::new();
    for subject in project.captured_subjects()? {
        subject.create(Module::Association)?;
        let modules = [Module::Scoring, Module::Capture, Module::Layout];
        let db = subject.writable(Module::Association, &modules)?;
        for read in read_codes(&db, code, settings.several_sheets)? {
            *counts.entry(counted(&read.code).to_owned()).or_default() += read.sheets;
        }
        databases.push(db);
    }
    if settings.several_sheets {
        counts.clear();
    }

    let mut report = Report {
        associated: 0,
        problems: Vec::new(),
    };
    let mut transactions = Vec::new();
    for db in &mut databases {
        let db = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        outdate_annotations(&db)?;
        use_key(&db, key)?;
        db.execute("UPDATE association_association SET auto=NULL", [])?;
        set_variable(&db, "code", code.name())?;
        store_codes(&db, code, settings, &identifiers, &counts, &mut report)?;
        transactions.push(db);
    }
    // Nothing changes in any subject after an error.
    for db in transactions {
        db.commit()?;
    }
    Ok(report)
}

/// Zeros at the start do not count.
fn short(code: &str) -> &str {
    code.trim_start_matches('0')
}

/// Code under which a sheet is counted. No code at all is not zero.
fn counted(code: &str) -> &str {
    match short(code) {
        "" if !code.is_empty() => "0",
        short => short,
    }
}

/// Associates the sheets of a subject. `counts` tells on how many sheets of all
/// the subjects each code is, without the zeros at its start.
fn store_codes(
    db: &Connection,
    code: &Code,
    settings: &Settings,
    identifiers: &HashMap<&str, Vec<&str>>,
    counts: &HashMap<String, i64>,
    report: &mut Report,
) -> Result<()> {
    for read in read_codes(db, code, settings.several_sheets)? {
        let sheets = counts.get(counted(&read.code)).copied().unwrap_or(0);
        let sheets = sheets.max(read.sheets);
        if sheets > 1 {
            let problem = Problem::SeveralSheets {
                code: read.code,
                sheets,
            };
            // It may already be there for another subject.
            if !report.problems.contains(&problem) {
                report.problems.push(problem);
            }
            continue;
        }
        let (student, copy) = (read.student, read.copy);
        if read.code.is_empty() {
            continue;
        }
        let same = identifiers.get(short(&read.code));
        match same.and_then(|same| Some((same.last()?, same.len()))) {
            Some((identifier, students)) => {
                db.execute(
                    "INSERT INTO association_association (student,copy,auto) VALUES (?,?,?) \
                     ON CONFLICT (student,copy) DO UPDATE SET auto=excluded.auto",
                    params![student, copy, identifier],
                )?;
                report.associated += 1;
                if students > 1 {
                    report.problems.push(Problem::SeveralStudents {
                        student,
                        copy,
                        code: read.code,
                        students,
                    });
                }
            }
            None => report.problems.push(Problem::NotInList {
                student,
                copy,
                code: read.code,
            }),
        }
    }
    Ok(())
}

/// Associates a sheet by hand.
///
/// The student loses the other sheets, unless several are allowed.
pub fn set_association(
    project: &Project,
    settings: &Settings,
    (student, copy): (i64, i64),
    target: &Target,
) -> Result<()> {
    let students = Students::read(settings)?;
    let key = students.key(settings)?;
    let identifier = match target {
        Target::Student(identifier) => match students.find(key, identifier) {
            Some(student) => student.value(key),
            None => return Err(Error::NoSuchStudent(identifier.clone())),
        },
        Target::Unknown => Some(UNKNOWN),
        Target::Automatic => None,
    };

    let subject = project.subject_of(student)?;
    subject.create(Module::Association)?;
    let mut connection = subject.writable(Module::Association, &[Module::Capture])?;
    let db = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let scanned: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM capture_page WHERE student=? AND copy=?)",
        [student, copy],
        |row| row.get(0),
    )?;
    if !scanned {
        return Err(Error::UnknownSheet { student, copy });
    }
    outdate_annotations(&db)?;
    use_key(&db, key)?;
    let mut changed = vec![(student, copy)];
    if let (Target::Student(_), false) = (target, settings.several_sheets) {
        changed.extend(release(&db, identifier)?);
    }
    db.execute(
        "INSERT INTO association_association (student,copy,manual) VALUES (?,?,?) \
         ON CONFLICT (student,copy) DO UPDATE SET manual=excluded.manual",
        params![student, copy, identifier],
    )?;
    outdate_sheets(&db, &changed)?;
    let mut others = Vec::new();
    if let (Target::Student(_), false) = (target, settings.several_sheets) {
        for other in project.captured_subjects()? {
            let is_same = other.number() == subject.number();
            // Its identifiers may be those of another column.
            if !is_same && Stored::read(&other)?.key.as_deref() == Some(key) {
                others.push(other.writable(Module::Association, &[Module::Capture])?);
            }
        }
    }
    // Nothing changes in any subject after an error.
    let mut transactions = vec![db];
    for other in &mut others {
        let db = other.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changed = release(&db, identifier)?;
        if !changed.is_empty() {
            outdate_annotations(&db)?;
            outdate_sheets(&db, &changed)?;
        }
        transactions.push(db);
    }
    for db in transactions {
        db.commit()?;
    }
    Ok(())
}

/// Removes the sheets of a student, and returns them.
fn release(db: &Connection, identifier: Option<&str>) -> Result<Vec<(i64, i64)>> {
    let mut sheets = db.prepare(
        "SELECT student,copy FROM association_association WHERE COALESCE(manual,auto)=?",
    )?;
    let sheets = sheets.query_map([identifier], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let sheets = sheets.collect::<rusqlite::Result<_>>()?;
    db.execute(
        "UPDATE association_association \
         SET manual=CASE WHEN manual IS NULL OR auto=?1 THEN ?2 END \
         WHERE COALESCE(manual,auto)=?1",
        params![identifier, UNKNOWN],
    )?;
    Ok(sheets)
}

/// Same as [`outdate_annotations`], for older versions of AMC.
fn outdate_sheets(db: &Connection, sheets: &[(i64, i64)]) -> Result<()> {
    for (student, copy) in sheets {
        db.execute(
            "UPDATE capture_page SET timestamp_annotate=0 WHERE student=? AND copy=?",
            [student, copy],
        )?;
    }
    Ok(())
}

/// Erases the choices made by hand in all the subjects, if `change` succeeds.
pub(crate) fn erase_manual(
    project: &mut Project,
    change: impl FnOnce(&mut Project) -> Result<()>,
) -> Result<()> {
    let mut databases = Vec::new();
    for subject in project.subjects()? {
        if subject.module(Module::Association)?.is_some() {
            databases.push(subject.writable(Module::Association, &[Module::Capture])?);
        }
    }
    let mut transactions = Vec::new();
    for db in &mut databases {
        let db = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        outdate_annotations(&db)?;
        // Older versions of AMC read this instead.
        db.execute(
            "UPDATE capture_page SET timestamp_annotate=0 WHERE (student,copy) IN \
             (SELECT student,copy FROM association_association WHERE manual IS NOT NULL)",
            [],
        )?;
        db.execute("UPDATE association_association SET manual=NULL", [])?;
        transactions.push(db);
    }
    change(project)?;
    for db in transactions {
        db.commit()?;
    }
    Ok(())
}

/// Codes that can identify the students. Those of the sheets are known once the
/// marks are computed.
pub fn codes(project: &Project) -> Result<Vec<Code>> {
    let mut codes = Vec::new();
    for subject in project.captured_subjects()? {
        for code in subject_codes(&subject)? {
            if !codes.contains(&code) {
                codes.push(code);
            }
        }
    }
    Ok(codes)
}

fn subject_codes(project: &Project) -> Result<Vec<Code>> {
    let read = |module, sql: &str| -> Result<Vec<Text>> {
        if project.module(module)?.is_none() {
            return Ok(Vec::new());
        }
        let db = project.current(module)?;
        let mut statement = db.prepare(sql)?;
        let rows = statement.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    };
    let named = "SELECT DISTINCT code FROM scoring_code ORDER BY code";
    let named = read(Module::Scoring, named)?.into_iter();
    let printed = "SELECT id FROM layout_association WHERE id IS NOT NULL LIMIT 1";
    let printed = !read(Module::Layout, printed)?.is_empty();
    Ok(named
        .map(|name| Code::Named(name.0))
        .chain(printed.then_some(Code::Printed))
        .collect())
}

/// Student of each scanned sheet, for all the subjects.
pub fn associations(project: &Project, settings: &Settings) -> Result<Vec<Association>> {
    let students = Students::read(settings)?;
    let key = students.key(settings)?;
    let mut associations = Vec::new();
    for subject in project.captured_subjects()? {
        let stored = Stored::read(&subject)?;
        let capture = subject.current(Module::Capture)?;
        let sql = "SELECT DISTINCT student,copy FROM capture_page ORDER BY student,copy";
        let mut statement = capture.prepare(sql)?;
        let sheets = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        for sheet in sheets {
            let sheet = sheet?;
            let (automatic, manual) = stored.sheets.get(&sheet).cloned().unwrap_or_default();
            associations.push(Association {
                student: sheet.0,
                copy: sheet.1,
                automatic,
                manual,
                name: None,
                shared: false,
            });
        }
    }
    let mut counts: HashMap<String, usize> = HashMap::new();
    for identifier in associations.iter().filter_map(Association::identifier) {
        *counts
            .entry(same_number(identifier).to_owned())
            .or_default() += 1;
    }
    for sheet in &mut associations {
        let Some(identifier) = sheet.identifier() else {
            continue;
        };
        let shared = counts
            .get(same_number(identifier))
            .is_some_and(|count| *count > 1);
        let student = students.find(key, identifier);
        sheet.name = student.map(|student| student.name.clone());
        sheet.shared = shared;
    }
    Ok(associations)
}

/// Content of the database. Reading it does not create it.
#[derive(Debug, Default)]
pub struct Stored {
    /// Column of the list that contains the identifiers.
    pub key: Option<String>,
    /// Automatic and manual identifier of each sheet.
    pub sheets: HashMap<(i64, i64), (Option<String>, Option<String>)>,
}

impl Stored {
    pub fn read(project: &Project) -> Result<Self> {
        let db = match project.current(Module::Association) {
            Err(amc_project::Error::Missing(_)) => return Ok(Self::default()),
            db => db?,
        };
        let mut statement =
            db.prepare("SELECT student,copy,auto,manual FROM association_association")?;
        let rows = statement.query_map([], |row| {
            let automatic: Option<Text> = row.get(2)?;
            let manual: Option<Text> = row.get(3)?;
            let identifiers = (automatic.map(|text| text.0), manual.map(|text| text.0));
            Ok(((row.get(0)?, row.get(1)?), identifiers))
        })?;
        Ok(Self {
            key: stored_key(&db)?,
            sheets: rows.collect::<rusqlite::Result<_>>()?,
        })
    }

    /// Identifier of the student who filled a sheet, if known.
    pub fn identifier(&self, sheet: (i64, i64)) -> Option<&str> {
        let (automatic, manual) = self.sheets.get(&sheet)?;
        chosen(automatic.as_deref(), manual.as_deref())
    }
}

impl Association {
    /// Identifier of the student in the list.
    pub fn identifier(&self) -> Option<&str> {
        chosen(self.automatic.as_deref(), self.manual.as_deref())
    }
}

fn chosen<'a>(automatic: Option<&'a str>, manual: Option<&'a str>) -> Option<&'a str> {
    let identifier = manual.or(automatic);
    identifier.filter(|identifier| !matches!(*identifier, "" | UNKNOWN))
}

struct Read {
    student: i64,
    copy: i64,
    code: String,
    sheets: i64,
}

/// Codes read on the sheets, or student for whom they were printed.
fn read_codes(db: &Connection, code: &Code, several_sheets: bool) -> Result<Vec<Read>> {
    let sql = match code {
        // As in AMC, a photocopy (`copy` is not 0) has no student: anyone may
        // have filled it. The parameter is only there to have the same one in
        // the three requests.
        Code::Printed => {
            "SELECT m.student,m.copy,l.id,COUNT(*) FROM scoring_mark AS m \
             JOIN layout_association AS l ON m.student=l.student AND m.copy=0 \
             WHERE ?1 IS NOT NULL GROUP BY l.id"
        }
        Code::Named(_) if several_sheets => {
            "SELECT student,copy,value,1 FROM scoring_code WHERE code=?1 \
             ORDER BY student,copy"
        }
        Code::Named(_) => {
            "SELECT student,copy,value,COUNT(*) FROM scoring_code WHERE code=?1 GROUP BY value"
        }
    };
    let mut statement = db.prepare(sql)?;
    let rows = statement.query_map([code.name()], |row| {
        let code: Option<Text> = row.get(2)?;
        Ok(Read {
            student: row.get(0)?,
            copy: row.get(1)?,
            code: code.map(|text| text.0).unwrap_or_default(),
            sheets: row.get(3)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Prepares the database for identifiers of this column. Those of another one
/// are erased, unless some were chosen by hand.
fn use_key(db: &Connection, key: &str) -> Result<()> {
    let stored = stored_key(db)?;
    if stored.as_deref() == Some(key) {
        return Ok(());
    }
    let manual = db.query_row(
        "SELECT COUNT(manual) FROM association_association",
        [],
        |row| row.get(0),
    )?;
    if manual > 0 {
        return Err(Error::OtherKey {
            stored: stored.unwrap_or_default(),
            wanted: key.to_owned(),
            manual,
        });
    }
    db.execute("DELETE FROM association_association", [])?;
    set_variable(db, "key_in_list", key)
}

fn stored_key(db: &Connection) -> Result<Option<String>> {
    let key: Option<Option<Text>> = db
        .query_row(
            "SELECT value FROM association_variables WHERE name='key_in_list'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    Ok(key.flatten().map(|text| text.0))
}

fn set_variable(db: &Connection, name: &str, value: &str) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO association_variables (name,value) VALUES (?,?)",
        [name, value],
    )?;
    Ok(())
}

/// Tells AMC that the annotated sheets are out of date: they can contain the
/// name of the student.
fn outdate_annotations(db: &Connection) -> Result<()> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    db.execute(
        "INSERT OR REPLACE INTO capture_variables (name,value) \
         VALUES ('annotate_source_change',?)",
        [now.as_secs().to_string()],
    )?;
    Ok(())
}

/// Text of a column that can also contain integers.
struct Text(String);

impl FromSql for Text {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        Ok(Self(match value {
            ValueRef::Integer(number) => number.to_string(),
            ValueRef::Real(number) => number.to_string(),
            _ => String::from_utf8_lossy(value.as_bytes()?).into_owned(),
        }))
    }
}
