//! Marks of all the subjects of a project: the current one, and those that were
//! kept when another one was made.
//!
//! The numbers of the sheets are not the same, so the databases can be brought
//! together, in a temporary folder. Only the numbers of the questions change:
//! each subject has its own.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    ops::Deref,
};

use amc_project::{Module, Project};
use amc_scoring::Value;
use rusqlite::{Connection, OptionalExtension, params};
use tempfile::TempDir;

use crate::{
    Error, Language, Result,
    marks::{corrected, variable},
    questions::{Question, ZONE_BOX, strategy},
};

/// Modules that have something to export, the first one being the main database.
const MODULES: [Module; 4] = [
    Module::Layout,
    Module::Capture,
    Module::Scoring,
    Module::Association,
];
/// Tables that are copied.
const TABLES: [(Module, &str); 17] = [
    (Module::Layout, "layout_page"),
    (Module::Layout, "layout_box"),
    (Module::Layout, "layout_question"),
    (Module::Layout, "layout_questionnum"),
    (Module::Layout, "layout_char"),
    (Module::Layout, "layout_association"),
    (Module::Capture, "capture_page"),
    (Module::Capture, "capture_zone"),
    (Module::Scoring, "scoring_title"),
    (Module::Scoring, "scoring_question"),
    (Module::Scoring, "scoring_answer"),
    (Module::Scoring, "scoring_alias"),
    (Module::Scoring, "scoring_score"),
    (Module::Scoring, "scoring_code"),
    (Module::Scoring, "scoring_mark"),
    (Module::Association, "association_association"),
    (Module::Association, "association_anonymize"),
];
/// Options that the marks depend on, as `amc_scoring::Settings` stores them. The
/// other variables tell when the strategies were read, for instance: they differ
/// between subjects, and must not be compared.
const OPTIONS: [&str; 8] = [
    "darkness_threshold",
    "darkness_threshold_up",
    "mark_null",
    "mark_floor",
    "mark_max",
    "ceiling",
    "rounding",
    "granularity",
];

/// The project, with the marks of all its subjects.
pub struct Merged {
    project: Project,
    /// Questions of a subject that was kept, whose answers or strategies are
    /// not those of the other question with the same title.
    changed: HashMap<i64, u32>,
    _folder: TempDir,
}

impl Deref for Merged {
    type Target = Project;

    fn deref(&self) -> &Project {
        &self.project
    }
}

impl Merged {
    /// Returns nothing if the marks are only those of the current subject.
    pub fn read(project: &Project) -> Result<Option<Self>> {
        let versions = project.versions()?;
        let mut subjects = Vec::new();
        for version in &versions {
            if has_marks(&version.project)? {
                subjects.push((Some(version.number), &version.project));
            }
        }
        if subjects.is_empty() {
            return Ok(None);
        }
        if has_marks(project)? {
            subjects.insert(0, (None, project));
        }

        let folder = tempfile::tempdir().map_err(|source| Error::Io {
            path: std::env::temp_dir(),
            source,
        })?;
        let merged = project.with_data_directory(folder.path());
        for module in MODULES {
            merged.create(module)?;
        }
        let db = merged.writable(MODULES[0], &MODULES[1..])?;
        // It is deleted after the export.
        db.execute_batch("CREATE TEMP TABLE numbers (old INTEGER PRIMARY KEY, new INTEGER)")?;
        let mut merger = Merger {
            db: &db,
            questions: BTreeMap::new(),
            changed: HashMap::new(),
            sheets: HashSet::new(),
            settings: None,
            key: None,
        };
        for (number, subject) in subjects {
            merger.add(number, subject)?;
        }
        let changed = merger.changed;
        drop(db);
        Ok(Some(Self {
            project: merged,
            changed,
            _folder: folder,
        }))
    }

    /// Tells which subject has a question, if another one has the same title.
    pub fn label(&self, questions: &mut [Question], language: Language) {
        for question in questions {
            if let Some(number) = self.changed.get(&question.id) {
                let subject = match language {
                    Language::English => "subject",
                    Language::French => "sujet",
                };
                question.title += &format!(" ({subject} {number})");
            }
        }
    }
}

/// Whether some sheets were marked. The marks of a subject without any scan are
/// those of perfect sheets.
fn has_marks(project: &Project) -> Result<bool> {
    let scoring = match project.current(Module::Scoring) {
        Err(amc_project::Error::Missing(_)) => return Ok(false),
        scoring => scoring?,
    };
    let sql = "SELECT EXISTS (SELECT 1 FROM scoring_mark)";
    let marked: bool = scoring.query_row(sql, [], |row| row.get(0))?;
    Ok(marked && !variable(&scoring, "fake")?.is_true())
}

struct Merger<'a> {
    db: &'a Connection,
    /// New number of the questions, from their title and what they are.
    questions: BTreeMap<(String, String), i64>,
    changed: HashMap<i64, u32>,
    sheets: HashSet<i64>,
    /// How the marks were computed.
    settings: Option<Vec<String>>,
    /// Column of the list that identifies the students.
    key: Option<String>,
}

impl Merger<'_> {
    fn add(&mut self, number: Option<u32>, subject: &Project) -> Result<()> {
        let scoring = subject.current(Module::Scoring)?;
        let is_first = self.settings.is_none();
        self.check(number, subject, &scoring)?;
        self.number_questions(number, &scoring)?;
        for module in MODULES {
            match subject.current(module) {
                // The students may be unknown.
                Err(amc_project::Error::Missing(Module::Association)) => continue,
                db => drop(db?),
            }
            let path = subject.database_path(module);
            self.db
                .execute("ATTACH ? AS source", [path.to_string_lossy()])?;
            if is_first {
                self.db.execute_batch(&format!(
                    "INSERT OR REPLACE INTO {module}_variables SELECT * FROM source.{module}_variables"
                ))?;
            }
            for (_, table) in TABLES.iter().filter(|table| table.0 == module) {
                self.copy(table)?;
            }
            self.db.execute_batch("DETACH source")?;
        }
        // The first subject keeps the sheet filled by the teacher, which its
        // variables describe.
        if let (false, Some((student, copy))) = (is_first, corrected(&scoring)?) {
            let sql = "DELETE FROM scoring_mark WHERE student=? AND copy=?";
            self.db.execute(sql, [student, copy])?;
        }
        Ok(())
    }

    /// Checks that the marks can be compared.
    fn check(
        &mut self,
        number: Option<u32>,
        subject: &Project,
        scoring: &Connection,
    ) -> Result<()> {
        let settings = OPTIONS.map(|name| variable(scoring, name));
        let settings = settings.into_iter().map(|value| Ok(value?.to_string()));
        let settings: Vec<_> = settings.collect::<Result<_>>()?;
        if *self.settings.get_or_insert_with(|| settings.clone()) != settings {
            return Err(Error::OtherMarking(number.unwrap_or_default()));
        }
        if let Some(key) = amc_association::Stored::read(subject)?.key
            && *self.key.get_or_insert_with(|| key.clone()) != key
        {
            return Err(Error::OtherColumn(number.unwrap_or_default()));
        }
        let layout = subject.current(Module::Layout)?;
        let mut statement = layout.prepare("SELECT DISTINCT student FROM layout_page")?;
        for sheet in statement.query_map([], |row| row.get(0))? {
            let sheet = sheet?;
            if !self.sheets.insert(sheet) {
                return Err(Error::SharedSheet(sheet));
            }
        }
        Ok(())
    }

    /// Gives the same number to the questions that are the same.
    fn number_questions(&mut self, number: Option<u32>, scoring: &Connection) -> Result<()> {
        self.db.execute_batch("DELETE FROM temp.numbers")?;
        let mut statement = scoring.prepare("SELECT question,title FROM scoring_title")?;
        let questions = statement.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, Value>(1)?.to_string()))
        })?;
        for question in questions {
            let (old, title) = question?;
            let next = self.questions.len() as i64 + 1;
            let has_title = self.questions.keys().any(|(known, _)| *known == title);
            let question = (title, description(scoring, old)?);
            let new = *self.questions.entry(question).or_insert(next);
            if let (true, true, Some(number)) = (new == next, has_title, number) {
                self.changed.insert(new, number);
            }
            let sql = "INSERT INTO temp.numbers (old,new) VALUES (?,?)";
            self.db.execute(sql, [old, new])?;
        }
        Ok(())
    }

    fn copy(&self, table: &str) -> Result<()> {
        let columns = "SELECT name FROM pragma_table_info(?1,?2)";
        let mut columns = self.db.prepare(columns)?;
        let columns = columns.query_map([table, "source"], |row| row.get::<_, String>(0))?;
        let mut names = columns.collect::<rusqlite::Result<Vec<_>>>()?;
        // The images are large, and are not exported.
        names.retain(|name| !matches!(name.as_str(), "zoneid" | "imagedata"));
        let new =
            |old: &str| format!("(SELECT new FROM temp.numbers WHERE old=source.{table}.{old})");
        let values: Vec<_> = names
            .iter()
            .map(|name| match name.as_str() {
                "question" => new(name),
                "id_a" => format!("CASE WHEN type={ZONE_BOX} THEN {} ELSE id_a END", new(name)),
                _ => name.clone(),
            })
            .collect();
        // Questions that are the same are there once. Those that have no
        // number are not marked.
        let filter = if names.iter().any(|name| name == "question") {
            "WHERE question IN (SELECT old FROM temp.numbers)"
        } else {
            ""
        };
        let conflict = match table {
            "layout_question" | "layout_char" => "OR IGNORE",
            _ => "",
        };
        self.db.execute_batch(&format!(
            "INSERT {conflict} INTO {table} ({}) SELECT {} FROM source.{table} {filter}",
            names.join(","),
            values.join(",")
        ))?;
        if table == "scoring_title" {
            self.db.execute_batch(
                "DELETE FROM scoring_title WHERE rowid NOT IN \
                 (SELECT MIN(rowid) FROM scoring_title GROUP BY question)",
            )?;
        }
        Ok(())
    }
}

/// Type, answers and strategies of a question.
fn description(scoring: &Connection, question: i64) -> Result<String> {
    // The strategies for all the questions of a type and for the whole sheet
    // count too.
    let sql = "SELECT student,type||'/'||COALESCE(indicative,0)||'/'||COALESCE(strategy,'') \
               ||'/'||COALESCE((SELECT MAX(strategy) FROM scoring_default AS d \
                                WHERE d.type=q.type),'') \
               ||'/'||COALESCE((SELECT GROUP_CONCAT(strategy) FROM \
                                (SELECT strategy FROM scoring_main AS m \
                                 WHERE m.student IN (q.student,-1,0) ORDER BY m.student)),'') \
               FROM scoring_question AS q WHERE question=? ORDER BY student LIMIT 1";
    let first: Option<(i64, String)> = scoring
        .query_row(sql, [question], |row| Ok((row.get(0)?, row.get(1)?)))
        .optional()?;
    let Some((student, mut description)) = first else {
        return Ok(String::new());
    };
    let mut statement = scoring.prepare_cached(
        "SELECT '/'||answer||'='||COALESCE(correct,'')||':'||COALESCE(strategy,'') \
         FROM scoring_answer WHERE student=? AND question=? ORDER BY answer",
    )?;
    let answers = statement.query_map(params![strategy(scoring, student)?, question], |row| {
        row.get::<_, String>(0)
    })?;
    for answer in answers {
        description += &answer?;
    }
    Ok(description)
}
