//! Pages that the students can use in any order, with a code on each one. Those
//! with the same code become one sheet, like `AMC-gathermulticode.pl`.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    path::PathBuf,
};

use amc_project::{Module, Project};
use rusqlite::{Connection, Transaction, TransactionBehavior, params};
use serde::Serialize;

use crate::{
    Error, Result, Settings,
    marking::{CodeTitles, read_codes},
};

const BOX_ROLE_ANSWER: i64 = 1;
/// Reports about one sheet that AMC knows: annotated, and anonymous.
const REPORTS: &str = "type IN (1,4)";

/// Result of [`gather`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Gathered {
    /// See [`Gathered::changed`].
    pub moves: Vec<Move>,
    /// Pages scanned several times with the same code. The pages with this
    /// code did not move, unless they replace each other.
    pub duplicates: Vec<Duplicate>,
    /// Pages that were deleted, because a later scan replaces them.
    pub deleted: Vec<SheetPage>,
    /// Pages whose code is not complete, or has several values.
    pub unread: Vec<SheetPage>,
    /// Former files of the sheets that changed. They are not removed, but
    /// cannot be sent to the students anymore.
    pub former_files: Vec<PathBuf>,
}

impl Gathered {
    /// If so, the marks were deleted: they must be computed again.
    pub fn changed(&self) -> bool {
        !self.moves.is_empty() || !self.deleted.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Move {
    #[serde(flatten)]
    pub page: SheetPage,
    /// New number of the copy.
    pub to: i64,
    pub code: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Duplicate {
    pub student: i64,
    pub page: i64,
    pub code: String,
    pub copies: Vec<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct SheetPage {
    pub student: i64,
    pub page: i64,
    pub copy: i64,
}

/// Gives the same copy number to the pages that have the same code. Nothing
/// changes if they are already together.
///
/// With `replace`, if a page was scanned several times with the same code, the
/// one with the highest copy number replaces the others, which are deleted.
pub fn gather(project: &Project, settings: &Settings, replace: bool) -> Result<Gathered> {
    project.create(Module::Association)?;
    project.create(Module::Report)?;
    let others = [
        Module::Capture,
        Module::Layout,
        Module::Association,
        Module::Report,
    ];
    let mut db = project.writable(Module::Scoring, &others)?;
    let db = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let titles = CodeTitles::read(&db)?;
    if !titles.has_multiple() {
        return Err(Error::NoPageCode);
    }
    let captured = captured(&db)?;
    if captured.is_empty() {
        return Ok(Gathered::default());
    }
    let questions = code_questions(&db, &titles)?;
    read_codes(&db, settings)?;
    let codes = page_codes(&db, &captured, &questions)?;

    let mut plan = Plan::default();
    for sheet in codes.chunk_by(|(a, _), (b, _)| a.student == b.student) {
        // Without photocopies, the number of the sheet is on its pages.
        if sheet.iter().any(|(page, _)| page.copy != 0) {
            plan.add(sheet, replace);
        }
    }
    let unread = codes.iter().filter(|(_, code)| code.is_none());
    let mut result = Gathered {
        unread: unread.map(|(page, _)| *page).collect(),
        deleted: plan.deleted.iter().map(|(page, _)| *page).collect(),
        moves: plan.moves,
        duplicates: plan.duplicates,
        former_files: Vec::new(),
    };
    if !result.changed() {
        // The marks are still there.
        db.rollback()?;
        return Ok(result);
    }
    apply(&db, &codes, &result.moves, &plan.deleted)?;
    let sheets = changed_sheets(&result.moves, &plan.deleted);
    result.former_files = forget_results(&db, project, &sheets)?;
    db.commit()?;
    Ok(result)
}

type Codes = Vec<(SheetPage, Option<String>)>;

fn captured(db: &Connection) -> Result<Vec<SheetPage>> {
    let mut statement = db.prepare(
        "SELECT student,page,copy FROM capture_page \
         WHERE timestamp_auto>0 OR timestamp_manual>0 ORDER BY student,copy,page",
    )?;
    let pages = statement.query_map([], |row| {
        Ok(SheetPage {
            student: row.get(0)?,
            page: row.get(1)?,
            copy: row.get(2)?,
        })
    })?;
    Ok(pages.collect::<rusqlite::Result<_>>()?)
}

/// Questions that are the digits of the codes, with the name of their code.
fn code_questions(db: &Connection, titles: &CodeTitles) -> Result<HashMap<i64, String>> {
    let mut statement = db.prepare("SELECT question,title FROM scoring_title")?;
    let mut rows = statement.query([])?;
    let mut questions = HashMap::new();
    while let Some(row) = rows.next()? {
        let title: Option<String> = row.get(1)?;
        if let Some(code) = titles.multiple_code(&title.unwrap_or_default()) {
            questions.insert(row.get(0)?, code.to_owned());
        }
    }
    if questions.is_empty() {
        return Err(Error::UnknownPageCode);
    }
    Ok(questions)
}

/// Codes that were read, or `None` if they are not complete. The pages without
/// a place for a code are left out.
fn page_codes(
    db: &Connection,
    captured: &[SheetPage],
    questions: &HashMap<i64, String>,
) -> Result<Codes> {
    let mut boxes = db.prepare(
        "SELECT DISTINCT question FROM layout_box WHERE student=? AND page=? AND role=? \
         ORDER BY question",
    )?;
    // Several boxes can be ticked for one digit: some codes have two letters.
    let mut digit = db.prepare(
        "SELECT EXISTS(SELECT 1 FROM scoring_score \
         WHERE student=? AND copy=? AND question=? AND why<>'V')",
    )?;
    let mut value =
        db.prepare("SELECT value FROM scoring_code WHERE student=? AND copy=? AND code=?")?;
    let mut codes = Vec::new();
    for page in captured {
        let key = params![page.student, page.page, BOX_ROLE_ANSWER];
        let found = boxes.query_map(key, |row| row.get::<_, i64>(0))?;
        let mut names = BTreeSet::new();
        let mut complete = true;
        for question in found {
            let question = question?;
            if let Some(name) = questions.get(&question) {
                names.insert(name);
                let key = [page.student, page.copy, question];
                complete &= digit.query_row(key, |row| row.get::<_, bool>(0))?;
            }
        }
        if names.is_empty() {
            continue;
        }
        let mut values = BTreeSet::new();
        for name in names.iter().filter(|_| complete) {
            let key = params![page.student, page.copy, name];
            values.insert(value.query_row(key, |row| row.get::<_, String>(0))?);
        }
        let value = values.pop_first().filter(|_| values.is_empty());
        codes.push((*page, value));
    }
    Ok(codes)
}

/// What to do with the pages of the project.
#[derive(Default)]
struct Plan {
    moves: Vec<Move>,
    /// With the page that replaces each one.
    deleted: Vec<(SheetPage, SheetPage)>,
    duplicates: Vec<Duplicate>,
}

impl Plan {
    /// Chooses a copy number for each code of a sheet, whose pages are sorted
    /// by copy.
    fn add(&mut self, sheet: &[(SheetPage, Option<String>)], replace: bool) {
        let mut groups: BTreeMap<&str, Vec<SheetPage>> = BTreeMap::new();
        // Copies that already have an owner.
        let mut used = HashSet::new();
        for (page, code) in sheet {
            match code {
                Some(code) => groups.entry(code).or_default().push(*page),
                None => {
                    used.insert(page.copy);
                }
            }
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_by_key(|(_, pages)| pages[0].copy);
        if !replace {
            groups.retain(|(code, pages)| {
                let duplicates = duplicates(code, pages);
                // Nothing tells which of the pages belong together.
                if !duplicates.is_empty() {
                    used.extend(pages.iter().map(|page| page.copy));
                }
                let is_clear = duplicates.is_empty();
                self.duplicates.extend(duplicates);
                is_clear
            });
        }
        let mut last = sheet.last().map_or(0, |(page, _)| page.copy);
        for (code, pages) in groups {
            let free = pages.iter().find(|page| !used.contains(&page.copy));
            let to = free.map_or_else(
                || {
                    last += 1;
                    last
                },
                |page| page.copy,
            );
            used.insert(to);
            for (index, page) in pages.iter().enumerate() {
                let mut later = pages[index + 1..].iter().rev();
                if let Some(later) = later.find(|other| other.page == page.page) {
                    self.deleted.push((*page, *later));
                } else if page.copy != to {
                    self.moves.push(Move {
                        page: *page,
                        to,
                        code: code.to_owned(),
                    });
                }
            }
        }
    }
}

/// Pages that are there several times.
fn duplicates(code: &str, pages: &[SheetPage]) -> Vec<Duplicate> {
    let mut copies: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
    for page in pages {
        copies.entry(page.page).or_default().push(page.copy);
    }
    copies.retain(|_, copies| copies.len() > 1);
    let duplicate = |(page, copies)| Duplicate {
        student: pages[0].student,
        page,
        code: code.to_owned(),
        copies,
    };
    copies.into_iter().map(duplicate).collect()
}

fn apply(
    db: &Transaction,
    codes: &Codes,
    moves: &[Move],
    deleted: &[(SheetPage, SheetPage)],
) -> Result<()> {
    let key = |page: &SheetPage| [page.student, page.page, page.copy];
    for (page, last) in deleted {
        db.execute(
            "DELETE FROM capture_position WHERE zoneid IN \
             (SELECT zoneid FROM capture_zone WHERE student=? AND page=? AND copy=?)",
            key(page),
        )?;
        for table in ["zone", "page"] {
            db.execute(
                &format!("DELETE FROM capture_{table} WHERE student=? AND page=? AND copy=?"),
                key(page),
            )?;
        }
        db.execute(
            "UPDATE capture_page SET overwritten=overwritten+1 \
             WHERE student=? AND page=? AND copy=?",
            key(last),
        )?;
    }
    associate(db, codes, moves, deleted)?;
    // Two sheets can exchange their pages.
    for table in ["capture_page", "capture_zone"] {
        for moved in moves {
            let page = moved.page;
            db.execute(
                &format!("UPDATE {table} SET copy=-1-? WHERE student=? AND page=? AND copy=?"),
                [moved.to, page.student, page.page, page.copy],
            )?;
        }
        db.execute(&format!("UPDATE {table} SET copy=-1-copy WHERE copy<0"), [])?;
    }
    Ok(())
}

/// Sheets that lost or received a page.
fn changed_sheets(moves: &[Move], deleted: &[(SheetPage, SheetPage)]) -> BTreeSet<(i64, i64)> {
    let moved = moves
        .iter()
        .flat_map(|m| [(m.page.student, m.page.copy), (m.page.student, m.to)]);
    let deleted = deleted.iter().flat_map(|(page, last)| [*page, *last]);
    moved
        .chain(deleted.map(|page| (page.student, page.copy)))
        .collect()
}

/// The students of the pages that move follow them, if they agree.
fn associate(
    db: &Transaction,
    codes: &Codes,
    moves: &[Move],
    deleted: &[(SheetPage, SheetPage)],
) -> Result<()> {
    let mut owners: HashMap<(i64, i64), BTreeSet<Option<&str>>> = HashMap::new();
    let mut targets: HashMap<(i64, &str), i64> = HashMap::new();
    for (page, code) in codes {
        let sheet = (page.student, page.copy);
        owners.entry(sheet).or_default().insert(code.as_deref());
        if let Some(code) = code {
            targets.insert((page.student, code), page.copy);
        }
    }
    for moved in moves {
        targets.insert((moved.page.student, &moved.code), moved.to);
    }
    let changed = changed_sheets(moves, deleted);
    let mut students: BTreeMap<(i64, i64), [BTreeSet<String>; 2]> = BTreeMap::new();
    for sheet in &changed {
        // The student of a sheet shared by several ones is not known.
        let owner = owners.get(sheet).filter(|owners| owners.len() == 1);
        if let Some(Some(code)) = owner.and_then(|owners| owners.first())
            && let Some(copy) = targets.get(&(sheet.0, code))
        {
            let mut statement = db.prepare_cached(
                "SELECT manual,auto FROM association_association WHERE student=? AND copy=?",
            )?;
            let mut rows = statement.query([sheet.0, sheet.1])?;
            while let Some(row) = rows.next()? {
                let found = students.entry((sheet.0, *copy)).or_default();
                for (column, found) in found.iter_mut().enumerate() {
                    found.extend(row.get::<_, Option<String>>(column)?);
                }
            }
        }
        for table in ["association", "anonymize"] {
            db.execute(
                &format!("DELETE FROM association_{table} WHERE student=? AND copy=?"),
                [sheet.0, sheet.1],
            )?;
        }
    }
    for ((student, copy), found) in students {
        let [manual, auto] = found.map(|mut found| found.pop_first().filter(|_| found.is_empty()));
        db.execute(
            "INSERT INTO association_association (student,copy,manual,auto) VALUES (?,?,?,?)",
            params![student, copy, manual, auto],
        )?;
    }
    Ok(())
}

/// Deletes the marks, and what was made from the sheets that changed. Returns
/// the former files.
fn forget_results(
    db: &Transaction,
    project: &Project,
    sheets: &BTreeSet<(i64, i64)>,
) -> Result<Vec<PathBuf>> {
    db.execute_batch(
        "DELETE FROM scoring_score; DELETE FROM scoring_mark; \
         DELETE FROM scoring_code WHERE direct=0;",
    )?;
    let mut files = Vec::new();
    for (student, copy) in sheets {
        let sheet = [student, copy];
        let mut statement = db.prepare_cached(&format!(
            "SELECT CASE type WHEN 1 THEN 'cr/corrections/pdf' ELSE 'anonymous' END,file \
             FROM report_student WHERE student=? AND copy=? AND {REPORTS}"
        ))?;
        let mut rows = statement.query(sheet)?;
        while let Some(row) = rows.next()? {
            let (directory, file): (String, String) = (row.get(0)?, row.get(1)?);
            let path = project.directory().join(directory).join(file);
            files.extend(path.is_file().then_some(path));
        }
        for source in [
            "scoring_code WHERE",
            "scoring_external WHERE",
            &format!("report_student WHERE {REPORTS} AND"),
        ] {
            let sql = format!("DELETE FROM {source} student=? AND copy=?");
            db.execute(&sql, sheet)?;
        }
    }
    files.sort();
    files.dedup();
    Ok(files)
}
