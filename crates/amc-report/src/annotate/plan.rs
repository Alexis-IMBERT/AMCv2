//! What is drawn on the pages of a sheet.

use std::{
    collections::{BTreeSet, HashMap},
    path::PathBuf,
};

use amc_project::{Module, Project};
use amc_scoring::Value;
use rusqlite::{Connection, OptionalExtension, Row as SqlRow, params};

use super::{
    Annotation, Color, Position, ProblemKind, Shape,
    geometry::{Area, Matrix},
    texts::{self, Score},
};
use crate::{
    Error, Result,
    marks::{Marks, Row, Thresholds, variable},
    questions::{ZONE_BOX, code_values, strategy},
    topics::Topics,
};

/// Size of the pages of the subject. All have the same.
#[derive(Debug, Clone, Copy)]
pub struct Paper {
    pub width: f64,
    pub height: f64,
    /// Units of the layout in one inch.
    pub density: f64,
}

/// A page of an annotated sheet. Positions are those of the subject.
pub struct Page {
    pub background: Background,
    /// Hidden parts of the scan, which show who the student is.
    pub hidden: Vec<Area>,
    /// Drawn in this order.
    pub shapes: Vec<Drawn>,
    pub texts: Vec<Text>,
    pub header: Option<Header>,
}

pub enum Background {
    /// With the position of the subject on the scan, if it is known.
    Scan(PathBuf, Option<Matrix>),
    /// Page of the subject, from 1.
    Subject(i64),
    /// Page of the individual solution, from 1.
    Solution(i64),
}

pub struct Drawn {
    pub kind: DrawnKind,
    pub area: Area,
    pub color: Color,
}

pub enum DrawnKind {
    Circle,
    Cross,
    Outline,
    Filled,
}

/// Score of a question.
pub struct Text {
    pub content: String,
    /// By default, that of the other texts.
    pub color: Option<Color>,
    pub place: Place,
}

pub enum Place {
    /// At a height, against the left or the right margin.
    Margin(Side, f64),
    /// The left side of the text is there, and the middle of its height.
    At(f64, f64),
    /// As large as possible.
    Inside(Area),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

pub struct Header {
    /// Paragraphs, with their color if it is not that of the other texts.
    pub paragraphs: Vec<(String, Option<Color>)>,
    /// Area for the header on the page. By default, the top of the paper.
    pub area: Option<Area>,
}

/// What a sheet shows instead of the student and the scores.
pub struct Anonymous<'a> {
    pub header: &'a str,
    /// Whether the header is on all the pages.
    pub everywhere: bool,
    /// Questions without boxes: their name is where their score is written.
    pub questions: &'a [(i64, String)],
}

/// Reads what is drawn on the sheets.
pub struct Reader<'a> {
    project: &'a Project,
    annotation: &'a Annotation,
    layout: Connection,
    capture: Connection,
    scoring: Connection,
    thresholds: Thresholds,
    /// Highest mark.
    highest: Value,
    has_subject: bool,
    pub paper: Paper,
    pub topics: Topics,
    /// Colors of the scores.
    colors: HashMap<i64, Color>,
}

struct AnswerBox {
    question: i64,
    answer: i64,
    area: Area,
    flags: i64,
    ticked: bool,
}

/// Centers of the boxes of each question.
type Centers = HashMap<i64, Vec<(f64, f64)>>;

impl<'a> Reader<'a> {
    pub fn new(
        project: &'a Project,
        annotation: &'a Annotation,
        has_subject: bool,
    ) -> Result<Self> {
        let layout = project.current(Module::Layout)?;
        let scoring = project.current(Module::Scoring)?;
        let paper = layout
            .query_row(
                "SELECT width,height,dpi FROM layout_page WHERE markdiameter>0 LIMIT 1",
                [],
                |row| {
                    Ok(Paper {
                        width: row.get(0)?,
                        height: row.get(1)?,
                        density: row.get(2)?,
                    })
                },
            )
            .optional()?
            .filter(|paper| {
                [paper.width, paper.height, paper.density]
                    .iter()
                    .all(|x| *x > 0.0)
            })
            .ok_or(Error::NoLayout)?;
        let topics = Topics::read(project)?;
        Ok(Self {
            colors: topics.question_colors(),
            topics,
            project,
            annotation,
            capture: project.current(Module::Capture)?,
            thresholds: Thresholds::read(&scoring)?,
            highest: variable(&scoring, "mark_max")?,
            layout,
            scoring,
            has_subject,
            paper,
        })
    }

    /// Pages of a sheet. What cannot be drawn is added to the problems.
    pub fn pages(
        &self,
        row: &Row,
        anonymous: Option<&Anonymous>,
        problems: &mut Vec<ProblemKind>,
    ) -> Result<Vec<Page>> {
        let Some(sheet) = row.sheet else {
            return Ok(Vec::new());
        };
        let strategy = strategy(&self.scoring, sheet.0)?;
        let header = match anonymous {
            Some(anonymous) if anonymous.header.is_empty() => Vec::new(),
            Some(anonymous) => vec![(anonymous.header.to_owned(), None)],
            None => self.header(row, sheet)?,
        };
        let mut header = Some(header).filter(|header| !header.is_empty());
        // The subject has the name of the student.
        let named = anonymous.is_some() && self.has_name(sheet.0)?;
        let reserved: bool = self.layout.query_row(
            "SELECT EXISTS(SELECT 1 FROM layout_zone WHERE student=? AND zone='report')",
            [sheet.0],
            |row| row.get(0),
        )?;
        let mut pages = Vec::new();
        for (number, subject_page, has_fields) in self.subject_pages(sheet.0)? {
            let Some(background) = self.background(sheet, number, subject_page, has_fields)? else {
                if has_fields {
                    problems.push(ProblemKind::MissingPage { page: number });
                }
                continue;
            };
            if named && matches!(background, Background::Subject(_)) {
                problems.push(ProblemKind::NamedPage { page: number });
                continue;
            }
            let mut page = Page {
                background,
                hidden: Vec::new(),
                shapes: Vec::new(),
                texts: Vec::new(),
                header: None,
            };
            if let Some(anonymous) = anonymous {
                self.hide(&mut page, sheet.0, strategy, number, anonymous, problems)?;
            } else {
                let centers = self.symbols(&mut page, sheet, strategy, number)?;
                if self.annotation.position != Position::Nowhere {
                    self.scores(&mut page, sheet, strategy, number, &centers, problems)?;
                }
            }
            let area = if reserved {
                self.areas(
                    "SELECT xmin,xmax,ymin,ymax FROM layout_zone \
                     WHERE student=? AND page=? AND zone='report'",
                    params![sheet.0, number],
                )?
                .first()
                .copied()
            } else {
                None
            };
            if area.is_some() || !reserved {
                let again = !reserved && anonymous.is_some_and(|anonymous| anonymous.everywhere);
                let paragraphs = if again { header.clone() } else { header.take() };
                page.header = paragraphs.map(|paragraphs| Header { paragraphs, area });
            }
            pages.push(page);
        }
        if self.annotation.solution {
            let mut statement = self.layout.prepare_cached(
                "SELECT page FROM layout_correctedpages WHERE student=? ORDER BY page",
            )?;
            let solution = statement.query_map([sheet.0], |row| row.get(0))?;
            for number in solution {
                pages.push(Page {
                    background: Background::Solution(number?),
                    hidden: Vec::new(),
                    shapes: Vec::new(),
                    texts: Vec::new(),
                    header: None,
                });
            }
        }
        Ok(pages)
    }

    /// Whether a sheet was printed for a given student.
    fn has_name(&self, student: i64) -> Result<bool> {
        let sql = "SELECT EXISTS(SELECT 1 FROM layout_association WHERE student=?)";
        Ok(self.layout.query_row(sql, [student], |row| row.get(0))?)
    }

    /// Hides who the student is on a page, and adds the names of the questions
    /// without boxes.
    fn hide(
        &self,
        page: &mut Page,
        student: i64,
        strategy: i64,
        number: i64,
        anonymous: &Anonymous,
        problems: &mut Vec<ProblemKind>,
    ) -> Result<()> {
        if let Background::Scan(_, position) = &page.background {
            page.hidden = self.areas(
                "SELECT xmin,xmax,ymin,ymax FROM layout_zone \
                 WHERE student=? AND page=? AND flags&1=1",
                [student, number],
            )?;
            if position.is_none() && !page.hidden.is_empty() {
                problems.push(ProblemKind::UnlocatedPage { page: number });
            }
        }
        if self.annotation.position == Position::Nowhere {
            return Ok(());
        }
        for (question, name) in anonymous.questions {
            if self.is_indicative(strategy, *question)? {
                continue;
            }
            let places = self.places(student, number, *question, None)?;
            page.texts.extend(places.into_iter().map(|place| Text {
                content: name.clone(),
                color: self.colors.get(question).copied(),
                place,
            }));
        }
        Ok(())
    }

    fn header(&self, row: &Row, sheet: (i64, i64)) -> Result<Vec<(String, Option<Color>)>> {
        let codes = code_values(&self.scoring, sheet)?;
        let code = |name: &str| codes.get(name).cloned().unwrap_or_default();
        let verdict = texts::header_text(
            &self.annotation.verdict,
            row,
            &self.highest,
            "",
            code,
            self.annotation.digits,
        );
        let mut paragraphs = self.topics.lines(sheet)?;
        if !verdict.is_empty() {
            paragraphs.insert(0, (verdict, None));
        }
        Ok(paragraphs)
    }

    /// Number, page in the subject, and whether the student writes on it.
    fn subject_pages(&self, student: i64) -> Result<Vec<(i64, i64, bool)>> {
        let mut statement = self.layout.prepare_cached(
            "SELECT page,subjectpage, \
             EXISTS(SELECT 1 FROM layout_box AS b \
                    WHERE b.student=p.student AND b.page=p.page AND role=1) \
             OR EXISTS(SELECT 1 FROM layout_zone AS z \
                       WHERE z.student=p.student AND z.page=p.page) \
             FROM layout_page AS p WHERE student=? ORDER BY page",
        )?;
        let pages =
            statement.query_map([student], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        Ok(pages.collect::<rusqlite::Result<_>>()?)
    }

    fn background(
        &self,
        sheet: (i64, i64),
        page: i64,
        subject_page: i64,
        has_fields: bool,
    ) -> Result<Option<Background>> {
        let mut statement = self.capture.prepare_cached(
            "SELECT src,a,b,c,d,e,f FROM capture_page WHERE student=? AND page=? AND copy=?",
        )?;
        let scan = statement
            .query_row(params![sheet.0, page, sheet.1], |row| {
                let mut coefficients = [0.0; 6];
                for (i, coefficient) in coefficients.iter_mut().enumerate() {
                    *coefficient = row.get::<_, Option<f64>>(i + 1)?.unwrap_or(0.0);
                }
                Ok((row.get::<_, Option<String>>(0)?, Matrix::new(coefficients)))
            })
            .optional()?;
        if let Some((Some(path), matrix)) = scan
            && !path.is_empty()
        {
            let path = self.project.shortcuts().resolve(&path);
            if path.is_file() {
                return Ok(Some(Background::Scan(path, matrix)));
            }
        }
        let drawn = self.has_subject && (has_fields || self.annotation.whole_subject);
        Ok(drawn.then_some(Background::Subject(subject_page)))
    }

    fn is_indicative(&self, strategy: i64, question: i64) -> Result<bool> {
        let mut statement = self.scoring.prepare_cached(
            "SELECT indicative FROM scoring_question WHERE student=? AND question=?",
        )?;
        let indicative = statement
            .query_row([strategy, question], |row| row.get::<_, Value>(0))
            .optional()?;
        Ok(indicative.is_some_and(|value| value.is_true()))
    }

    /// Adds the symbols of a page.
    fn symbols(
        &self,
        page: &mut Page,
        sheet: (i64, i64),
        strategy: i64,
        number: i64,
    ) -> Result<Centers> {
        /// Box whose content is always drawn, because it is not on the paper.
        const TICK_AGAIN: i64 = 0x4;
        const DO_NOT_ANNOTATE: i64 = 0x2;

        let on_subject = !matches!(page.background, Background::Scan(..));
        // Questions of a subject with a separate answer sheet.
        let mut boxes: Vec<_> = if self.annotation.whole_subject {
            let boxes = self.boxes(
                "SELECT question,answer,xmin,xmax,ymin,ymax,flags FROM layout_box \
                 WHERE student=?1 AND page=?2 AND role=2",
                sheet,
                number,
            )?;
            boxes.into_iter().map(|b| (b, true)).collect()
        } else {
            Vec::new()
        };
        for captured in self.captured_boxes(sheet, number)? {
            boxes.push((captured, on_subject));
        }

        let mut correct = self.scoring.prepare_cached(
            "SELECT correct FROM scoring_answer WHERE student=? AND question=? AND answer=?",
        )?;
        let mut centers = Centers::new();
        for (drawn, tick) in boxes {
            let mut draw = |kind, color| {
                page.shapes.push(Drawn {
                    kind,
                    area: drawn.area,
                    color,
                });
            };
            if drawn.ticked && (tick || drawn.flags & TICK_AGAIN != 0) {
                // The student may have filled a box to cancel it.
                let kind = if self.thresholds.high < 1.0 {
                    DrawnKind::Cross
                } else {
                    DrawnKind::Filled
                };
                draw(kind, Color::BLACK);
            }
            if !self.annotation.indicative && self.is_indicative(strategy, drawn.question)? {
                continue;
            }
            let answer = params![strategy, drawn.question, drawn.answer];
            let is_correct: Option<Option<f64>> =
                correct.query_row(answer, |row| row.get(0)).optional()?;
            let symbols = &self.annotation.symbols;
            let symbol = match (is_correct.flatten(), drawn.ticked) {
                (Some(0.0), false) => Some(symbols.wrong_empty),
                (Some(0.0), true) => Some(symbols.wrong_ticked),
                (Some(1.0), false) => Some(symbols.correct_empty),
                (Some(1.0), true) => Some(symbols.correct_ticked),
                _ => None,
            };
            if let Some(symbol) = symbol
                && drawn.flags & DO_NOT_ANNOTATE == 0
            {
                match symbol.shape {
                    Shape::Nothing => {}
                    Shape::Circle => draw(DrawnKind::Circle, symbol.color),
                    Shape::Mark => draw(DrawnKind::Cross, symbol.color),
                    Shape::Box => draw(DrawnKind::Outline, symbol.color),
                }
            }
            let center = drawn.area.center();
            centers.entry(drawn.question).or_default().push(center);
        }
        Ok(centers)
    }

    fn boxes(&self, sql: &str, sheet: (i64, i64), page: i64) -> Result<Vec<AnswerBox>> {
        let mut statement = self.layout.prepare_cached(sql)?;
        let rows = statement.query_map(params![sheet.0, page], |row| {
            Ok(AnswerBox {
                question: row.get(0)?,
                answer: row.get(1)?,
                area: area(row, 2)?,
                flags: row.get::<_, Option<i64>>(6)?.unwrap_or(0),
                ticked: false,
            })
        })?;
        let mut boxes = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        for drawn in &mut boxes {
            drawn.ticked = self.is_ticked(sheet, drawn.question, drawn.answer)?;
        }
        Ok(boxes)
    }

    /// Boxes of a page that were read, with their position on the subject.
    fn captured_boxes(&self, sheet: (i64, i64), page: i64) -> Result<Vec<AnswerBox>> {
        let mut captured = self.capture.prepare_cached(
            "SELECT id_a,id_b FROM capture_zone WHERE student=? AND page=? AND copy=? AND type=?",
        )?;
        let captured = captured.query_map(params![sheet.0, page, sheet.1, ZONE_BOX], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?;
        let captured = captured.collect::<rusqlite::Result<Vec<(i64, i64)>>>()?;
        let boxes = self.boxes(
            "SELECT question,answer,xmin,xmax,ymin,ymax,flags FROM layout_box \
             WHERE student=?1 AND page=?2 AND role=1",
            sheet,
            page,
        )?;
        let mut boxes: HashMap<_, _> = boxes
            .into_iter()
            .map(|b| ((b.question, b.answer), b))
            .collect();
        Ok(captured
            .iter()
            .filter_map(|key| boxes.remove(key))
            .collect())
    }

    fn is_ticked(&self, sheet: (i64, i64), question: i64, answer: i64) -> Result<bool> {
        let mut statement = self.capture.prepare_cached(
            "SELECT CASE WHEN manual>=0 THEN manual WHEN total<=0 THEN 0 \
             ELSE black>=?1*total AND black<=?2*total END \
             FROM capture_zone WHERE student=?3 AND copy=?4 AND type=?5 AND id_a=?6 AND id_b=?7",
        )?;
        let (low, high) = (self.thresholds.low, self.thresholds.high);
        let key = params![low, high, sheet.0, sheet.1, ZONE_BOX, question, answer];
        let ticked: Option<f64> = statement.query_row(key, |row| row.get(0)).optional()?;
        Ok(ticked.is_some_and(|ticked| ticked != 0.0))
    }

    /// Adds the scores of the questions of a page.
    fn scores(
        &self,
        page: &mut Page,
        sheet: (i64, i64),
        strategy: i64,
        number: i64,
        centers: &Centers,
        problems: &mut Vec<ProblemKind>,
    ) -> Result<()> {
        let mut statement = self.layout.prepare_cached(
            "SELECT DISTINCT question FROM layout_box \
             WHERE role IN (1,100) AND student=? AND page=? ORDER BY question",
        )?;
        let questions = statement.query_map([sheet.0, number], |row| row.get(0))?;
        for question in questions {
            let question = question?;
            if self.is_indicative(strategy, question)? {
                continue;
            }
            let places = self.places(sheet.0, number, question, centers.get(&question))?;
            if places.is_empty() {
                continue;
            }
            let content = match self.score_text(sheet, question)? {
                Ok(content) => content,
                Err(problem) => {
                    if !problems.contains(&problem) {
                        problems.push(problem);
                    }
                    continue;
                }
            };
            page.texts.extend(places.into_iter().map(|place| Text {
                content: content.clone(),
                color: self.colors.get(&question).copied(),
                place,
            }));
        }
        Ok(())
    }

    fn score_text(
        &self,
        sheet: (i64, i64),
        question: i64,
    ) -> Result<std::result::Result<String, ProblemKind>> {
        let mut statement = self.scoring.prepare_cached(
            "SELECT score,max,why FROM scoring_score WHERE student=? AND copy=? AND question=?",
        )?;
        let score = statement
            .query_row([sheet.0, sheet.1, question], |row| {
                Ok(Score {
                    score: row.get(0)?,
                    maximum: row.get(1)?,
                    reason: row.get::<_, Value>(2)?.to_string(),
                })
            })
            .optional()?;
        // Without marks, there is nothing to write.
        let Some(score) = score else {
            return Ok(Ok(String::new()));
        };
        let model = if score.reason.to_ascii_lowercase().contains('c') {
            &self.annotation.cancelled_verdict
        } else {
            &self.annotation.question_verdict
        };
        let text = texts::question_text(model, &score, self.annotation.digits);
        Ok(text.map_err(|unsupported| ProblemKind::UnsupportedText {
            text: unsupported.formula,
            reason: unsupported.reason,
        }))
    }

    /// Where the score of a question is written on a page.
    fn places(
        &self,
        student: i64,
        page: i64,
        question: i64,
        centers: Option<&Vec<(f64, f64)>>,
    ) -> Result<Vec<Place>> {
        let right_to_left = self.annotation.right_to_left;
        let mean = |heights: &[f64]| heights.iter().sum::<f64>() / heights.len() as f64;
        let start = if right_to_left {
            Side::Right
        } else {
            Side::Left
        };
        let centers = match centers {
            Some(centers) if self.annotation.position != Position::Areas => centers,
            _ => {
                let areas = self.areas(
                    "SELECT xmin,xmax,ymin,ymax FROM layout_box \
                     WHERE student=? AND page=? AND question=? AND role BETWEEN 100 AND 101",
                    params![student, page, question],
                )?;
                return Ok(areas.into_iter().map(Place::Inside).collect());
            }
        };
        let heights: Vec<_> = centers.iter().map(|center| center.1).collect();
        Ok(vec![match self.annotation.position {
            Position::Nowhere | Position::Areas => return Ok(Vec::new()),
            Position::Margin => Place::Margin(start, mean(&heights)),
            Position::Margins => {
                let side = |x: f64| {
                    if x <= self.paper.width / 2.0 {
                        Side::Left
                    } else {
                        Side::Right
                    }
                };
                let near: Vec<_> = centers
                    .iter()
                    .filter(|center| side(center.0) == start)
                    .map(|center| center.1)
                    .collect();
                match (near.is_empty(), start) {
                    (false, _) => Place::Margin(start, mean(&near)),
                    (true, Side::Left) => Place::Margin(Side::Right, mean(&heights)),
                    (true, Side::Right) => Place::Margin(Side::Left, mean(&heights)),
                }
            }
            Position::Boxes => {
                let last = centers.iter().fold(0.0, |last, center| center.0.max(last));
                let distance = self.annotation.box_distance * self.paper.density;
                let x = if right_to_left {
                    last + distance
                } else {
                    (last - distance).max(0.0)
                };
                Place::At(x, mean(&heights))
            }
        }])
    }

    fn areas(&self, sql: &str, key: impl rusqlite::Params) -> Result<Vec<Area>> {
        let mut statement = self.layout.prepare_cached(sql)?;
        let areas = statement.query_map(key, |row| area(row, 0))?;
        Ok(areas.collect::<rusqlite::Result<_>>()?)
    }
}

/// Reads four columns: left, right, top and bottom.
fn area(row: &SqlRow, first: usize) -> rusqlite::Result<Area> {
    Ok(Area {
        left: row.get(first)?,
        right: row.get(first + 1)?,
        top: row.get(first + 2)?,
        bottom: row.get(first + 3)?,
    })
}

/// Sheets that were scanned or filled by hand, among those with a mark.
pub fn scanned<'a>(project: &Project, marks: &'a Marks) -> Result<Vec<&'a Row>> {
    let sheets = scanned_sheets(project)?;
    let read = |row: &&Row| row.sheet.is_some_and(|sheet| sheets.contains(&sheet));
    Ok(marks.rows.iter().filter(read).collect())
}

/// Sheets that were scanned or filled by hand.
pub fn scanned_sheets(project: &Project) -> Result<BTreeSet<(i64, i64)>> {
    let capture = project.current(Module::Capture)?;
    let mut statement = capture.prepare(
        "SELECT DISTINCT student,copy FROM capture_page \
         WHERE timestamp_auto>0 OR timestamp_manual>0",
    )?;
    let sheets = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(sheets.collect::<rusqlite::Result<_>>()?)
}
