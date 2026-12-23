//! Marks of all the sheets of a project, like `AMC-note.pl`.

use std::{
    collections::{BTreeMap, HashSet},
    time::{SystemTime, UNIX_EPOCH},
};

use amc_project::{Module, Project};
use rusqlite::{
    Connection, OptionalExtension, Transaction, TransactionBehavior, params,
    types::{FromSql, Value as Sql, ValueRef},
};
use serde::Serialize;

use crate::{
    Error, Result, Settings, Warning,
    engine::{Answer, Engine, Question, Reason, Score},
    marks::{Mark, stored_marks},
    value::{Value, stored},
};

const QUESTION_SIMPLE: i64 = 1;
const QUESTION_MULTIPLE: i64 = 2;
const ZONE_BOX: i64 = 4;
const BOX_ROLE_ANSWER: i64 = 1;

/// State of a box: the manual choice, or whether it is dark enough.
const TICKED: &str = "CASE WHEN manual>=0 THEN manual WHEN total<=0 THEN -1 \
    WHEN black>=?1*total AND black<=?2*total THEN 1 ELSE 0 END";

/// Result of [`mark`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    /// Number of sheets with a mark.
    pub sheets: usize,
    /// Whether no sheet was captured. The only mark is then that of a perfect
    /// sheet, as with AMC.
    pub fake: bool,
    /// Formulas without value.
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Clone, Copy)]
struct Sheet {
    student: i64,
    copy: i64,
}

/// Computes all the scores and marks of a project and stores them, for all its
/// subjects that have scans.
///
/// Previous marks of a subject are only replaced if everything succeeds.
pub fn mark(project: &Project, settings: &Settings) -> Result<Report> {
    let mut all: Option<Report> = None;
    for subject in project.captured_subjects()? {
        let report = settings
            .for_subject(&subject)
            .and_then(|settings| mark_subject(&subject, &settings))
            .map_err(Error::of(&subject))?;
        all = Some(match all {
            None => report,
            Some(all) => Report {
                sheets: all.sheets + report.sheets,
                fake: all.fake && report.fake,
                warnings: [all.warnings, report.warnings].concat(),
            },
        });
    }
    Ok(all.unwrap_or_default())
}

fn mark_subject(project: &Project, settings: &Settings) -> Result<Report> {
    let mut connection = project.writable(Module::Scoring, &[Module::Capture, Module::Layout])?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let report = compute(&transaction, settings)?;
    transaction.commit()?;
    Ok(report)
}

/// Whether the stored marks are not those that [`mark`] would store: a box was
/// corrected, for instance, or an option changed. Nothing is stored.
pub fn is_outdated(project: &Project, settings: &Settings) -> Result<bool> {
    for subject in project.captured_subjects()? {
        let outdated = settings
            .for_subject(&subject)
            .and_then(|settings| is_subject_outdated(&subject, &settings));
        if outdated.map_err(Error::of(&subject))? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn is_subject_outdated(project: &Project, settings: &Settings) -> Result<bool> {
    let mut connection = project.writable(Module::Scoring, &[Module::Capture, Module::Layout])?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = stored_marks(&transaction)?;
    compute(&transaction, settings)?;
    let computed = stored_marks(&transaction)?;
    transaction.rollback()?;
    let is_same = |a: &Mark, b: &Mark| {
        let values = [(a.total, b.total), (a.maximum, b.maximum), (a.mark, b.mark)];
        // AMC may have rounded its marks to fewer digits.
        let close = values.iter().all(|(a, b)| (a - b).abs() < 1e-6);
        (a.student, a.copy) == (b.student, b.copy) && close
    };
    let same = stored.iter().zip(&computed).all(|(a, b)| is_same(a, b));
    Ok(stored.len() != computed.len() || !same)
}

/// Whether the scoring strategy of a subject was read from its source.
pub fn has_strategy(project: &Project) -> Result<bool> {
    let db = project.writable(Module::Scoring, &[Module::Layout])?;
    Ok(!misses_strategy(&db)?)
}

fn misses_strategy(db: &Connection) -> Result<bool> {
    Ok(db.query_row(
        "SELECT NOT EXISTS(SELECT 1 FROM scoring_question) \
         AND EXISTS(SELECT 1 FROM layout.layout_box WHERE role=?)",
        [BOX_ROLE_ANSWER],
        |row| row.get(0),
    )?)
}

fn compute(db: &Transaction, settings: &Settings) -> Result<Report> {
    if misses_strategy(db)? {
        return Err(Error::NoStrategy);
    }
    let marking = Marking {
        db,
        settings,
        warnings: Vec::new(),
    };
    marking.run()
}

/// Reads the codes that tell which pages belong together, like `mark` with the
/// option `multiple_codes_only`. The correct answers do not change.
pub(crate) fn read_codes(db: &Transaction, settings: &Settings) -> Result<()> {
    let settings = Settings {
        multiple_codes_only: true,
        postcorrect_student: None,
        ..settings.clone()
    };
    let marking = Marking {
        db,
        settings: &settings,
        warnings: Vec::new(),
    };
    marking.run().map(|_| ())
}

struct Marking<'a> {
    db: &'a Transaction<'a>,
    settings: &'a Settings,
    warnings: Vec<Warning>,
}

impl Marking<'_> {
    fn run(mut self) -> Result<Report> {
        let mut sheets = self.captured_sheets()?;
        let fake = sheets.is_empty();
        if fake {
            sheets.push(Sheet {
                student: 1,
                copy: 0,
            });
        }
        self.reset(fake)?;
        if let Some(student) = self.settings.postcorrect_student {
            self.postcorrect(student)?;
        }
        let codes = CodeTitles::read(self.db)?;
        for sheet in &sheets {
            self.mark_sheet(*sheet, fake, &codes)?;
        }
        Ok(Report {
            sheets: sheets.len(),
            fake,
            warnings: self.warnings,
        })
    }

    fn captured_sheets(&self) -> Result<Vec<Sheet>> {
        let mut statement = self.db.prepare(
            "SELECT student,copy FROM capture_page \
             WHERE timestamp_auto>0 OR timestamp_manual>0 \
             GROUP BY student,copy ORDER BY student,copy",
        )?;
        let sheets = statement.query_map([], |row| {
            Ok(Sheet {
                student: row.get(0)?,
                copy: row.get(1)?,
            })
        })?;
        Ok(sheets.collect::<rusqlite::Result<_>>()?)
    }

    /// Deletes the previous marks and stores the settings.
    fn reset(&self, fake: bool) -> Result<()> {
        self.db.execute_batch(
            "DELETE FROM scoring_score; DELETE FROM scoring_mark; \
             DELETE FROM scoring_code WHERE direct=0;",
        )?;
        let mut variables = self.settings.variables();
        variables.push(("fake", u8::from(fake).to_string()));
        for (name, value) in variables {
            self.db.execute(
                "INSERT OR REPLACE INTO scoring_variables (name,value) VALUES (?,?)",
                [name, &value],
            )?;
        }
        // Tells AMC that the annotated sheets are out of date.
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        self.db.execute(
            "INSERT OR REPLACE INTO capture_variables (name,value) \
             VALUES ('annotate_source_change',?)",
            [now.to_string()],
        )?;
        Ok(())
    }

    /// Takes the correct answers from the sheet filled by the teacher.
    fn postcorrect(&self, student: i64) -> Result<()> {
        let settings = self.settings;
        self.db.execute_batch(
            "CREATE TEMPORARY TABLE IF NOT EXISTS pc_temp \
             (q INTEGER, a INTEGER, c REAL, PRIMARY KEY(q,a)); DELETE FROM pc_temp;",
        )?;
        self.db.execute(
            &format!(
                "INSERT INTO pc_temp (q,a,c) SELECT id_a,id_b,{TICKED} FROM capture_zone \
                 WHERE student=?3 AND copy=?4 AND type=?5"
            ),
            params![
                settings.threshold,
                settings.threshold_up,
                student,
                settings.postcorrect_copy,
                ZONE_BOX
            ],
        )?;
        if settings.postcorrect_set_multiple {
            self.db.execute(
                "UPDATE scoring_question SET type=CASE \
                 WHEN (SELECT sum(c) FROM pc_temp WHERE q=question)>1 THEN ? ELSE ? END",
                [QUESTION_MULTIPLE, QUESTION_SIMPLE],
            )?;
        }
        self.db.execute(
            "UPDATE scoring_answer SET correct=\
             (SELECT c FROM pc_temp WHERE q=question AND a=answer)",
            [],
        )?;
        Ok(())
    }

    fn mark_sheet(&mut self, sheet: Sheet, fake: bool, codes: &CodeTitles) -> Result<()> {
        let strategy_student = self.strategy_student(sheet.student)?;
        let mut engine = Engine::new(&self.main_strategy(strategy_student)?);
        let mut counted = Vec::new();
        let mut digits: BTreeMap<String, Vec<(u64, String)>> = BTreeMap::new();

        for question in self.questions(sheet, strategy_student)? {
            if self.settings.multiple_codes_only && !codes.is_multiple(&question.title) {
                continue;
            }
            let score = engine
                .score(&question, fake)
                .map_err(|source| Error::Unsupported {
                    student: sheet.student,
                    copy: sheet.copy,
                    question: question.title.clone(),
                    source,
                })?;
            self.warnings
                .extend(score.warnings.iter().map(|message| Warning {
                    student: sheet.student,
                    copy: sheet.copy,
                    question: question.title.clone(),
                    message: message.clone(),
                }));
            if let Some((code, digit)) = codes.digit(&question.title) {
                let value = match self.ticked_characters(sheet, question.id)? {
                    Some(characters) => characters,
                    None => score.score.to_string(),
                };
                digits.entry(code.into()).or_default().push((digit, value));
            }
            self.db
                .prepare_cached(
                    "INSERT INTO scoring_score (student,copy,question,score,max,why) \
                     VALUES (?,?,?,?,?,?)",
                )?
                .execute(params![
                    sheet.student,
                    sheet.copy,
                    question.id,
                    to_sql(&score.score),
                    to_sql(&score.maximum),
                    score.reason.code(),
                ])?;
            if !question.indicative {
                counted.push((question.id, score));
            }
        }

        if !self.settings.multiple_codes_only {
            self.store_mark(sheet, &mut engine, counted)?;
        }
        for (code, mut digits) in digits {
            digits.sort_by_key(|(position, _)| std::cmp::Reverse(*position));
            let value: String = digits.into_iter().map(|(_, value)| value).collect();
            self.db.execute(
                "INSERT OR REPLACE INTO scoring_code (student,copy,code,value,direct) \
                 VALUES (?,?,?,?,0)",
                params![sheet.student, sheet.copy, code, value],
            )?;
        }
        Ok(())
    }

    /// Sheet whose strategy is used: photocopied sheets refer to another one.
    fn strategy_student(&self, mut student: i64) -> Result<i64> {
        let mut seen = HashSet::new();
        while seen.insert(student) {
            let next: Option<i64> = self
                .db
                .prepare_cached("SELECT see FROM scoring_alias WHERE student=?")?
                .query_row([student], |row| row.get(0))
                .optional()?;
            match next {
                Some(next) => student = next,
                None => break,
            }
        }
        Ok(student)
    }

    fn main_strategy(&self, student: i64) -> Result<String> {
        let mut statement = self.db.prepare_cached(
            "SELECT strategy FROM scoring_main \
             WHERE student=? OR student=-1 OR student=0 ORDER BY student",
        )?;
        let strategies = statement.query_map([student], |row| text(row.get_ref(0)?))?;
        let strategies: Vec<String> = strategies.collect::<rusqlite::Result<_>>()?;
        Ok(strategies.join(","))
    }

    /// Questions of a sheet, sorted by title.
    fn questions(&self, sheet: Sheet, strategy_student: i64) -> Result<Vec<Question>> {
        let mut questions: BTreeMap<i64, Question> = BTreeMap::new();
        let mut students = vec![sheet.student];
        if strategy_student != sheet.student {
            students.push(strategy_student);
        }
        for student in students {
            let mut statement = self.db.prepare_cached(
                "SELECT q.question,q.type,q.indicative,q.strategy,t.title,d.strategy,\
                 (SELECT score FROM scoring_external AS e \
                  WHERE e.student=?2 AND e.copy=?3 AND e.question=q.question) \
                 FROM scoring_question AS q \
                 LEFT OUTER JOIN scoring_default AS d ON q.type=d.type \
                 LEFT OUTER JOIN scoring_title AS t ON q.question=t.question \
                 WHERE q.student=?1",
            )?;
            let rows = statement.query_map(params![student, sheet.student, sheet.copy], |row| {
                let kind: Option<i64> = row.get(1)?;
                let external = row.get::<_, Value>(6)?;
                Ok(Question {
                    id: row.get(0)?,
                    title: text(row.get_ref(4)?)?,
                    multiple: kind == Some(QUESTION_MULTIPLE),
                    simple: kind == Some(QUESTION_SIMPLE),
                    indicative: row.get::<_, Value>(2)?.is_true(),
                    default_strategy: text(row.get_ref(5)?)?,
                    strategy: text(row.get_ref(3)?)?,
                    answers: Vec::new(),
                    external: (!external.to_string().is_empty()).then_some(external),
                })
            })?;
            for question in rows {
                let question = question?;
                questions.insert(question.id, question);
            }

            let mut statement = self.db.prepare_cached(&format!(
                "SELECT question,answer,CAST(correct AS INTEGER),strategy,\
                 (SELECT CAST({TICKED} AS INTEGER) FROM capture_zone AS z \
                  WHERE z.student=?3 AND z.copy=?4 AND z.type=?5 \
                  AND z.id_a=a.question AND z.id_b=a.answer) \
                 FROM scoring_answer AS a WHERE student=?6"
            ))?;
            let mut rows = statement.query(params![
                self.settings.threshold,
                self.settings.threshold_up,
                sheet.student,
                sheet.copy,
                ZONE_BOX,
                student,
            ])?;
            while let Some(row) = rows.next()? {
                let Some(question) = questions.get_mut(&row.get(0)?) else {
                    continue;
                };
                question.answers.push(Answer {
                    id: row.get(1)?,
                    correct: row.get::<_, Option<i64>>(2)?.unwrap_or(0),
                    ticked: row.get(4)?,
                    strategy: text(row.get_ref(3)?)?,
                });
            }
        }
        let mut questions: Vec<_> = questions.into_values().collect();
        questions.sort_by(|a, b| a.title.cmp(&b.title));
        Ok(questions)
    }

    /// Characters of the ticked boxes, unless one of them has none.
    fn ticked_characters(&self, sheet: Sheet, question: i64) -> Result<Option<String>> {
        let mut statement = self.db.prepare_cached(
            "SELECT b.char FROM capture_zone AS z JOIN layout_box AS b ON z.id_b=b.answer \
             WHERE z.student=?3 AND z.copy=?4 AND z.id_a=?5 AND z.type=?6 \
             AND (z.manual=1 OR z.manual<0 AND z.black>=?1*z.total AND z.black<=?2*z.total) \
             AND b.student=?3 AND b.question=?5 AND b.role=?7 ORDER BY z.id_b",
        )?;
        let characters = statement.query_map(
            params![
                self.settings.threshold,
                self.settings.threshold_up,
                sheet.student,
                sheet.copy,
                question,
                ZONE_BOX,
                BOX_ROLE_ANSWER,
            ],
            |row| row.get::<_, Value>(0),
        )?;
        let mut result = String::new();
        for character in characters {
            match character? {
                Value::Undef => return Ok(None),
                character => result.push_str(&character.to_string()),
            }
        }
        Ok(Some(result))
    }

    fn store_mark(
        &self,
        sheet: Sheet,
        engine: &mut Engine,
        mut scores: Vec<(i64, Score)>,
    ) -> Result<()> {
        let unsupported = |source| Error::Unsupported {
            student: sheet.student,
            copy: sheet.copy,
            question: String::new(),
            source,
        };
        // `allowempty` ignores some empty questions, the most important first.
        let allowed = engine.sheet_directive("allowempty").map_err(unsupported)?;
        let mut allowed = allowed.map_or(0.0, |value| value.number());
        if allowed > 0.0 {
            scores.sort_by(|(_, a), (_, b)| {
                (a.reason != Reason::Empty)
                    .cmp(&(b.reason != Reason::Empty))
                    .then(b.maximum.number().total_cmp(&a.maximum.number()))
            });
            let mut canceled = 0;
            for (question, score) in &scores {
                if allowed <= 0.0 || score.reason != Reason::Empty {
                    break;
                }
                allowed -= 1.0;
                canceled += 1;
                self.db.execute(
                    "UPDATE scoring_score SET why='C' WHERE student=? AND copy=? AND question=?",
                    [sheet.student, sheet.copy, *question],
                )?;
            }
            scores.drain(..canceled);
        }

        let total: f64 = scores.iter().map(|(_, s)| s.score.number()).sum();
        let maximum = match engine.sheet_directive("SUF").map_err(unsupported)? {
            Some(maximum) => maximum,
            None => Value::Number(scores.iter().map(|(_, s)| s.maximum.number()).sum()),
        };
        let mark = self.settings.mark(total, maximum.number());
        self.db.execute(
            "INSERT INTO scoring_mark (student,copy,total,max,mark) VALUES (?,?,?,?,?)",
            params![
                sheet.student,
                sheet.copy,
                to_sql(&total.into()),
                to_sql(&maximum),
                to_sql(&mark.into()),
            ],
        )?;
        Ok(())
    }
}

/// How the title of a question tells that it is a digit of a code.
pub(crate) struct CodeTitles {
    /// `code[1]` instead of `code.1`, used before AMC 1.5.
    brackets: bool,
    /// Prefix of the codes of sheets with several students.
    multiple: String,
}

impl CodeTitles {
    pub fn read(db: &Connection) -> Result<Self> {
        let variable = |name: &str| -> Result<Option<String>> {
            Ok(db
                .query_row(
                    "SELECT value FROM layout_variables WHERE name=?",
                    [name],
                    |row| text(row.get_ref(0)?),
                )
                .optional()?)
        };
        Ok(Self {
            brackets: variable("build:codedigit")?.as_deref() == Some("squarebrackets"),
            multiple: variable("build:multi")?.unwrap_or_default(),
        })
    }

    /// Name of the code and position of the digit.
    fn digit<'a>(&self, title: &'a str) -> Option<(&'a str, u64)> {
        let (name, digit) = if self.brackets {
            title.strip_suffix(']')?.rsplit_once('[')?
        } else {
            title.rsplit_once('.')?
        };
        let valid = !digit.is_empty() && digit.bytes().all(|b| b.is_ascii_digit());
        valid
            .then(|| digit.parse().ok())
            .flatten()
            .map(|d| (name, d))
    }

    /// Whether the sheets have such codes.
    pub fn has_multiple(&self) -> bool {
        !matches!(self.multiple.as_str(), "" | "0")
    }

    fn is_multiple(&self, title: &str) -> bool {
        self.multiple_code(title).is_some()
    }

    /// Name of the code, if it tells which pages belong together.
    pub fn multiple_code<'a>(&self, title: &'a str) -> Option<&'a str> {
        let (name, _) = self.digit(title)?;
        let number = name.strip_prefix(&self.multiple)?.strip_prefix('*')?;
        let valid = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
        valid.then_some(name)
    }
}

/// Value as AMC writes it: numbers with 15 digits, anything else as is.
fn to_sql(value: &Value) -> Sql {
    match value {
        Value::Undef => Sql::Null,
        // Perl gives infinity to SQLite as a text.
        Value::Number(number) if !number.is_finite() => Sql::Text(value.to_string()),
        Value::Integer(_) | Value::Number(_) => Sql::Real(stored(value.number())),
        Value::False | Value::Text(_) => Sql::Text(value.to_string()),
    }
}

fn text(column: ValueRef) -> rusqlite::Result<String> {
    Ok(Value::column_result(column)?.to_string())
}
